//! 电量中枢 PowerHub 进程入口 —— G0 骨架：单实例 + 隐藏宿主窗口 + 一个 Tauri 窗口。
//!
//! # 现在有什么
//!
//! * 双击 = 单实例启动；第二次双击唤醒既有窗口后立即退出；
//! * 一个 Tauri 窗口（原生标题栏），关窗即退出（托盘接入后改为隐藏）；
//! * 托盘图标由主线程自己用 `Shell_NotifyIconW` 管：一台设备一枚，左键按设置动作、
//!   右键弹自绘 Win11 菜单；图标与低电量通知都不再经过 Tauri 的托盘 API（通知走 WinRT Toast）；
//! * 数据目录跟着程序走：源码运行时 `<仓库根>\data`，打包后 `<exe 目录>\data`；
//! * 旧版 1.x 的 `preferences.json` / `devices.json` 首次启动自动复制；
//! * `--version` / `--status` / `--help` 给脚本与验收用。
//!
//! # 退出码
//!
//! * `0` 正常（含第二实例激活后自行退出）；
//! * `2` 未知参数；
//! * `3` 运行时失败（宿主窗口创建不出来）。

// 窗口子系统：双击时不弹控制台；管道里的 stdout 仍可被脚本读到。
#![windows_subsystem = "windows"]

mod commands;
mod remote;
mod settings;
mod shared;
mod storage;
mod ui;
mod update;
mod worker;

use std::collections::HashMap;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ph_core::prefs::{TRAY_ACTION_NONE, TRAY_ACTION_PEEK};
use ph_shell::host::{self, Host, HostAction, HostHwnd, HostMessage};
use ph_shell::ipc::{self, ClientMessage, ReplyHandle, ServerMessage};
use ph_shell::menu::{MenuItem, MenuSpec, MenuTheme};
use ph_shell::tray::{Tray, TrayItem};
use ph_shell::{logging, single_instance};
use serde_json::Value;

use crate::shared::{PendingNotice, Shared};

/// 本 exe 的版本。唯一来源是本 crate 的 `Cargo.toml`。
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 软件图标 PNG（系统通知归属区图标）。
const APP_ICON_PNG: &[u8] = include_bytes!("../ui/dist/app-icon.png");

/// 宿主窗口类名。第二实例的 `FindWindowW` 按它找到既有实例。
const WINDOW_CLASS: &str = "PowerHub.MainWindow";

/// 菜单命令：退出。新命令只能追加编号，不要重排既有的。
pub(crate) const CMD_QUIT: u32 = 3;
/// 菜单命令：显示主界面。
pub(crate) const CMD_SHOW_WINDOW: u32 = 4;
/// 菜单命令：刷新。
pub(crate) const CMD_REFRESH: u32 = 5;
/// 菜单命令：打开设置页。
pub(crate) const CMD_SETTINGS: u32 = 6;
/// 托盘菜单：切换开机自启动。
pub(crate) const CMD_TOGGLE_AUTOSTART: u32 = 8;
/// 托盘左键动作：打开软件界面，保持上次的页面（不强行切回首页）。
pub(crate) const CMD_SHOW_LAST: u32 = 9;
/// 扫描线程送来一批新托盘图标，主线程刷到托盘上。
pub(crate) const CMD_APPLY_TRAYS: u32 = 10;
/// 扫描线程送来待弹的系统通知，主线程交给 Windows 通知中心。
pub(crate) const CMD_NOTIFY: u32 = 11;
/// 单击的延迟到期：主线程执行单击动作。
pub(crate) const CMD_TRAY_SINGLE: u32 = 13;

/// `WM_LBUTTONUP`：托盘左键抬起。
const WM_LBUTTONUP: u32 = 0x0202;
/// `WM_RBUTTONUP`：托盘右键抬起。
const WM_RBUTTONUP: u32 = 0x0205;

/// 占位图标的 id（一台设备都不可见时的那枚灰图标）。
const PLACEHOLDER_ID: &str = "placeholder";

/// 界面进程刚被拉起后的保护期：这段时间内再点托盘不再拉第二个。
const UI_START_GUARD: Duration = Duration::from_secs(3);

/// 上一次左键点击（设备 id + 时间），用来区分单击与双击。
static LAST_CLICK: Mutex<Option<(Instant, String)>> = Mutex::new(None);
/// 点击代号：第二次点击到来时把还在等的那次单击作废。
static CLICK_GENERATION: AtomicU64 = AtomicU64::new(0);
/// 托盘单击要等到双击间隔过期的设备与点击坐标，先寄存在这里。
static SINGLE_CLICK: Mutex<Option<(String, (i32, i32))>> = Mutex::new(None);

/// 启动后要显示的页面。第二实例也用它表达“跳设置页”。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StartPage {
    Devices,
    Settings,
}

impl StartPage {
    /// 传给第二实例激活消息的 `WPARAM`，必须稳定。
    fn code(self) -> u32 {
        match self {
            Self::Devices => 0,
            Self::Settings => 1,
        }
    }

    fn from_code(code: u32) -> Self {
        match code {
            1 => Self::Settings,
            _ => Self::Devices,
        }
    }

    /// 传给界面进程的页面名（与前端 `switchPage` 用的是同一套词）。
    fn as_str(self) -> &'static str {
        match self {
            Self::Devices => "devices",
            Self::Settings => "settings",
        }
    }

    /// 从 `--page` 后面的值解析；不认识的一律当首页。
    fn from_name(name: &str) -> Self {
        if name == "settings" {
            Self::Settings
        } else {
            Self::Devices
        }
    }
}

/// 未知参数。
const EXIT_USAGE: u8 = 2;
/// 运行时失败（宿主窗口创建不出来）。
const EXIT_RUNTIME: u8 = 3;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // 更新助手先于单实例处理：它带着 --apply-update，必须等主进程退出后干活。
    if let Some(code) = update::run_helper_if_requested(&update::POLICY, &args) {
        return code;
    }
    let first = args.first().map(String::as_str);
    match first {
        // 无参数 = 用户手动启动；`--autostart` 才允许按偏好只留托盘。
        None => run_app(false, StartPage::Devices),
        Some("--autostart") => run_app(true, StartPage::Devices),
        Some("--main") => run_app(false, StartPage::Devices),
        Some("--settings") => run_app(false, StartPage::Settings),
        // 界面进程：由主进程按需拉起，不占单实例、不碰配置。
        // `--hidden` = 这次只为弹一张设备卡片，主窗口先藏着。
        Some("--ui") => run_ui_process(page_arg(&args), !args.iter().any(|arg| arg == "--hidden")),
        Some("--version" | "-V") => {
            println!("{}", version_line());
            ExitCode::SUCCESS
        }
        Some("--status") => {
            let prepared = storage::prepare();
            for line in status_lines(&prepared.dir) {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Some("--help" | "-h") => {
            println!("{}", help_text());
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("未知参数：{other}");
            eprintln!();
            eprintln!("{}", help_text());
            ExitCode::from(EXIT_USAGE)
        }
    }
}

/// 解析 `--ui --page settings` 里的页面。
fn page_arg(args: &[String]) -> StartPage {
    args.iter()
        .position(|item| item == "--page")
        .and_then(|index| args.get(index + 1))
        .map_or(StartPage::Devices, |name| StartPage::from_name(name))
}

/// 界面进程：连上主进程，跑窗口，直到关窗或主进程要求退出。
fn run_ui_process(start_page: StartPage, show_main: bool) -> ExitCode {
    // 数据目录不用在这儿迁移（主进程已经做过），但日志得跟着它走。
    if let Ok(dir) = ph_core::paths::resolve_data_dir() {
        ph_core::paths::set_current(&dir);
    }
    logging::install_panic_hook(ph_core::LOG_FILE_NAME);
    logging::note(
        ph_core::LOG_FILE_NAME,
        "界面",
        &format!(
            "界面进程启动（{start_page:?}{}）",
            if show_main { "" } else { "，只弹卡片" }
        ),
    );
    match ui::run(start_page.as_str(), show_main) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            logging::note(ph_core::LOG_FILE_NAME, "界面", &format!("界面进程退出：{error}"));
            ExitCode::from(EXIT_RUNTIME)
        }
    }
}

/// 常驻形态：单实例守卫 → 隐藏宿主窗口 → 托盘 / 界面通道 / 扫描线程 → 消息循环。
fn run_app(autostart: bool, start_page: StartPage) -> ExitCode {
    // 守卫必须活到消息循环结束；提前 drop 等于放弃单实例。
    let Some(_guard) = single_instance::acquire(ph_core::MUTEX_NAME) else {
        // 第二实例：唤醒既有界面后立即退出。界面可能尚未建好，投递失败也照常退出。
        let _ = single_instance::activate_existing(
            WINDOW_CLASS,
            host::ACTIVATE_MSG,
            start_page.code(),
        );
        return ExitCode::SUCCESS;
    };

    // 数据目录必须在读配置、写日志之前定好：后面所有落盘都跟着它。
    let prepared = storage::prepare();
    // 日志超上限就归档（只在启动做：运行中换文件会让预览的实时跟随断掉）。
    logging::rotate_on_start(ph_core::LOG_FILE_NAME);
    // 崩溃留证据：release 是 panic=abort，钩子是崩溃前唯一能写日志的地方。
    logging::install_panic_hook(ph_core::LOG_FILE_NAME);
    // 预热菜单的 COM / 图形工厂 / 窗口类 / 字体，第一次右键不再付初始化开销。
    ph_shell::menu::warm_up();
    let mut app = App::new(&prepared);

    let Some(host) = Host::create(WINDOW_CLASS) else {
        logging::note(ph_core::LOG_FILE_NAME, "启动", "宿主窗口创建失败，退出");
        return ExitCode::from(EXIT_RUNTIME);
    };
    app.attach(host.hwnd());

    // 开机自启 + 「启动时最小化」= 只留托盘，等用户从托盘点开再拉界面。
    if autostart && app.shared.prefs_snapshot().start_minimized {
        note("启动", "按设置只留托盘，界面等托盘点击再拉起");
    } else {
        app.open_ui(Some(start_page.as_str()));
    }

    // 处理函数接管 App 的所有权；消息循环结束时一并释放。
    let code = host.run(Box::new(move |message| app.handle(message)));
    // 便携版 / 源码运行正常退出不留通知身份注册表；安装版常驻，由卸载钩子清理。
    if code == 0 && !crate::update::is_installed() {
        ph_shell::toast::unregister_app_identity();
    }
    if code == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_RUNTIME)
    }
}

/// 主线程上的运行期状态。
///
/// 主进程**不建窗口**：界面是独立进程（`--ui`），这里只管托盘、监测与那条界面通道。
struct App {
    hwnd: Option<HostHwnd>,
    /// 托盘图标（主线程独占，随消息循环一起释放）。
    tray: Option<Tray>,
    /// 界面通道（界面进程连上来之后才有连接）。
    server: Option<ipc::Server>,
    shared: Arc<Shared>,
    /// 界面进程最近一次被拉起的时间：保护期内不再拉第二个。
    ui_started: Option<Instant>,
}

/// 扫描线程的出口：托盘与通知寄存到 [`Shared`]，由主线程取走后落到托盘和系统通知上。
struct MainSink {
    shared: Arc<Shared>,
    hwnd: isize,
}

impl worker::Sink for MainSink {
    fn trays(&self, items: Vec<TrayItem>) {
        self.shared.set_trays(items);
        host::post_command_raw(self.hwnd, CMD_APPLY_TRAYS);
    }

    fn scanned(&self) {
        // 扫描完成：推进扫描序号（界面靠它停掉刷新动画）并让状态缓存过期，下一轮轮询重建。
        self.shared.note_scan_finished();
    }

    fn notify(&self, notice: &ph_monitor::Notice, device_type: &str, color: &str) {
        self.shared.push_notice(PendingNotice {
            device_id: notice.device_id.clone(),
            device_type: device_type.to_string(),
            color: color.to_string(),
            title: notice.title.clone(),
            message: notice.message.clone(),
        });
        host::post_command_raw(self.hwnd, CMD_NOTIFY);
    }
}

impl App {
    /// 写启动日志。此时还没有窗口。
    fn new(prepared: &storage::Prepared) -> Self {
        note(
            "启动",
            &format!(
                "{} v{}，数据目录 {}",
                ph_core::full_name(),
                VERSION,
                prepared.dir.display()
            ),
        );
        if !prepared.copied.is_empty() {
            note(
                "数据",
                &format!("已从旧目录复制：{}", prepared.copied.join("、")),
            );
        }

        // 配置先读一遍：设备清单的协议刷新可能顺手写回用户层，偏好只做校验。
        let registry = ph_core::config::DeviceRegistry::load_from(&prepared.dir);
        let prefs = ph_core::prefs::Preferences::load(
            &prepared.dir.join("preferences.json"),
            &registry,
        );
        note(
            "配置",
            &format!(
                "设备 {} 台（启用 {}），内置版本 {}，刷新 {} 秒，提醒阈值 {}%",
                registry.devices().len(),
                registry.enabled_devices().len(),
                registry.version(),
                prefs.refresh_seconds,
                prefs.low_battery_threshold
            ),
        );
        if registry.protocol_refreshed() {
            note("配置", "用户层的协议段已按最新内置版本刷新并写回");
        }

        // 旧版开机自启项名（PowerHub / PeripheralBattery）统一迁移到中文显示名，保留原命令行。
        ph_shell::autostart::migrate_legacy_names();

        // 系统通知归属区：软件图标 + 中文显示名「电量中枢PowerHub」。
        if let Err(error) = ph_shell::toast::register_app_identity(&prepared.dir, APP_ICON_PNG) {
            note("提醒", &format!("注册系统通知应用身份失败：{error}"));
        }

        // 开机自启默认开启：偏好要开、注册表却没有时补写一次（老配置已是开的不重复写）。
        if prefs.autostart && !ph_shell::autostart::is_enabled() {
            if ph_shell::autostart::apply(true) {
                note("启动", "已按偏好开启开机自启动");
            } else {
                note("启动", "开机自启动写注册表失败（可在设置里重试）");
            }
        }

        Self {
            hwnd: None,
            tray: None,
            server: None,
            ui_started: None,
            shared: Arc::new(Shared::new(registry, prefs, prepared.dir.clone())),
        }
    }

    /// 托盘、界面通道与扫描线程一起就位。
    fn attach(&mut self, hwnd: HostHwnd) {
        self.hwnd = Some(hwnd);
        self.install_tray(hwnd);
        self.start_server(hwnd);
        self.start_scan(hwnd);
    }

    /// 监听界面通道。界面进程连上来之前，管道上不会有任何消息。
    fn start_server(&mut self, hwnd: HostHwnd) {
        let reply: Arc<OnceLock<ReplyHandle>> = Arc::new(OnceLock::new());
        let shared = self.shared.clone();
        let reply_in_handler = reply.clone();
        let raw = hwnd.0 as isize;
        match ipc::Server::start(move |message| handle_ipc(&shared, raw, &reply_in_handler, message))
        {
            Ok(server) => {
                let _ = reply.set(server.handle());
                note("界面", "界面通道已就绪");
                self.server = Some(server);
            }
            Err(error) => note(
                "界面",
                &format!("界面通道起不来（界面将打不开）：{error}"),
            ),
        }
    }

    /// 起扫描线程（托盘与提醒都由它驱动）。
    fn start_scan(&mut self, hwnd: HostHwnd) {
        let sink = Arc::new(MainSink {
            shared: self.shared.clone(),
            hwnd: hwnd.0 as isize,
        });
        let scan = worker::spawn(self.shared.clone(), sink);
        self.shared.set_worker(scan);
    }

    /// 处理一条窗口消息。
    fn handle(&mut self, message: HostMessage) -> HostAction {
        match message {
            HostMessage::Command(CMD_QUIT) => {
                note("退出", "收到退出命令：通知界面并退出主进程");
                if let Some(server) = &self.server {
                    let _ = server.send(ServerMessage::Quit);
                }
                // 让「退出」这条消息真的写到管道上，界面不至于走着走着被断开。
                std::thread::sleep(Duration::from_millis(150));
                HostAction::Exit
            }
            HostMessage::Command(CMD_SHOW_WINDOW) => {
                self.open_ui(Some(StartPage::Devices.as_str()));
                HostAction::Continue
            }
            HostMessage::Command(CMD_SHOW_LAST) => {
                self.show_last();
                HostAction::Continue
            }
            HostMessage::Command(CMD_SETTINGS) => {
                self.open_ui(Some(StartPage::Settings.as_str()));
                HostAction::Continue
            }
            HostMessage::Command(CMD_REFRESH) => {
                self.shared.trigger_refresh();
                note("刷新", "收到手动刷新命令");
                HostAction::Continue
            }
            HostMessage::Command(CMD_TOGGLE_AUTOSTART) => {
                self.toggle_autostart();
                HostAction::Continue
            }
            HostMessage::Command(CMD_APPLY_TRAYS) => {
                self.apply_trays();
                HostAction::Continue
            }
            HostMessage::Command(CMD_NOTIFY) => {
                self.pop_notices();
                HostAction::Continue
            }
            HostMessage::Command(CMD_TRAY_SINGLE) => {
                self.run_single_click();
                HostAction::Continue
            }
            HostMessage::Command(other) => {
                note("菜单", &format!("未知命令 {other}，已忽略"));
                HostAction::Continue
            }
            HostMessage::Activate(page) => {
                self.open_ui(Some(StartPage::from_code(page).as_str()));
                HostAction::Continue
            }
            HostMessage::Tray { id, mouse } => {
                self.tray_click(id, mouse);
                HostAction::Continue
            }
            // explorer 重启后托盘图标全丢，按内存里的内容重新挂上。
            HostMessage::TaskbarCreated => {
                if let Some(tray) = &self.tray {
                    tray.re_add();
                    note("托盘", "资源管理器重启，托盘图标已重新挂载");
                }
                HostAction::Continue
            }
        }
    }

    /// 建托盘并把首批图标挂上。
    fn install_tray(&mut self, hwnd: HostHwnd) {
        let mut tray = Tray::new(hwnd, host::TRAY_MSG);
        let items = worker::tray_items(
            &self.shared.registry_snapshot(),
            &self.shared.prefs_snapshot(),
            &HashMap::new(),
        );
        let registered = tray.apply(&items);
        note(
            "托盘",
            &format!("托盘已就绪：{registered}/{} 枚", items.len()),
        );
        self.tray = Some(tray);
    }

    /// 把扫描线程送来的一批图标刷到托盘上。
    fn apply_trays(&mut self) {
        let items = self.shared.take_trays();
        if items.is_empty() {
            return;
        }
        let count = items.len();
        if let Some(tray) = &mut self.tray {
            let registered = tray.apply(&items);
            note("托盘", &format!("托盘已更新：{registered}/{count} 枚"));
        }
    }

    /// 把扫描线程记下的提醒交给 Windows 通知中心：每台设备各一条，图标按设备类型和配色生成。
    fn pop_notices(&mut self) {
        let notices = self.shared.take_notices();
        for notice in notices {
            let icon = ph_shell::toast::device_icon(
                &self.shared.data_dir,
                &notice.device_type,
                &notice.color,
            );
            if let Err(error) =
                ph_shell::toast::show(&notice.title, &notice.message, icon.as_deref())
            {
                note(
                    "提醒",
                    &format!("系统通知没弹出来：{}（{error}）", notice.title),
                );
            }
        }
    }

    /// 托盘图标被点击：左键分单击 / 双击，右键弹菜单。
    fn tray_click(&mut self, uid: u32, mouse: u32) {
        let Some(device) = self
            .tray
            .as_ref()
            .and_then(|tray| tray.id_of(uid))
            .map(str::to_string)
        else {
            return;
        };
        match mouse {
            WM_LBUTTONUP => self.tray_left_click(&device),
            WM_RBUTTONUP => self.open_tray_menu(),
            _ => {}
        }
    }

    /// 左键：按系统双击间隔区分单击与双击。
    ///
    /// 单击动作最多等一个双击间隔再执行（默认 500ms），这样双击不会被误判成两次单击；
    /// 第二次点击到来时用代号把还在等的那次单击作废，立刻走双击动作。
    /// 双击动作设为「无操作」时不用等双击间隔，单击直接执行。
    fn tray_left_click(&mut self, device: &str) {
        let Some(hwnd) = self.hwnd.map(|handle| handle.0 as isize) else {
            return;
        };
        // 位置锚点必须在点击当下取：等双击间隔或界面渲染时鼠标可能已经移走。
        let anchor = ph_shell::cursor::point();
        let now = Instant::now();
        let interval = ph_shell::cursor::double_click_ms();
        let generation = CLICK_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        let repeated = {
            let last = LAST_CLICK
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            is_double_click(last.as_ref(), device, now, interval)
        };

        if repeated {
            *LAST_CLICK
                .lock()
                .unwrap_or_else(|error| error.into_inner()) = None;
            self.run_tray_action(device, anchor, true);
            return;
        }

        *LAST_CLICK
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some((now, device.to_string()));
        let double_action = self.shared.prefs_snapshot().tray_action(true).to_string();
        if !should_defer_single_click(&double_action) {
            self.run_tray_action(device, anchor, false);
            return;
        }
        let device = device.to_string();
        let _ = std::thread::Builder::new()
            .name(String::from("ph-tray-click"))
            .spawn(move || {
                std::thread::sleep(Duration::from_millis(u64::from(interval)));
                if CLICK_GENERATION.load(Ordering::SeqCst) != generation {
                    return;
                }
                *SINGLE_CLICK
                    .lock()
                    .unwrap_or_else(|error| error.into_inner()) = Some((device, anchor));
                host::post_command_raw(hwnd, CMD_TRAY_SINGLE);
                *LAST_CLICK
                    .lock()
                    .unwrap_or_else(|error| error.into_inner()) = None;
            });
    }

    /// 执行被推迟到双击间隔之后的单击动作。
    fn run_single_click(&mut self) {
        let Some((device, anchor)) = SINGLE_CLICK
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
        else {
            return;
        };
        self.run_tray_action(&device, anchor, false);
    }

    /// 执行托盘动作：无操作 / 打开主界面 / 弹该设备的卡片。
    fn run_tray_action(&mut self, device: &str, anchor: (i32, i32), double: bool) {
        let action = self.shared.prefs_snapshot().tray_action(double).to_string();
        if action == TRAY_ACTION_NONE {
            return;
        }
        if action == TRAY_ACTION_PEEK && device != PLACEHOLDER_ID {
            self.peek_device(device, anchor);
            return;
        }
        // 占位图标没有对应设备，浮层也要不回来，一律退回软件界面（保留上次页面）。
        self.show_last();
    }

    /// 打开软件界面，页面保持上次的样子。
    fn show_last(&mut self) {
        self.open_ui(None);
    }

    /// 弹指定设备的卡片；界面进程不在就先把它拉起来，连上后补弹这张卡片。
    fn peek_device(&mut self, device: &str, anchor: (i32, i32)) {
        if let Some(server) = &self.server {
            if server.connected() {
                let _ = server.send(ServerMessage::Peek {
                    device: device.to_string(),
                    point: Some(anchor),
                });
                return;
            }
        }
        // 卡片要有自己的窗口才画得出来：把界面拉起来，但**不显示主窗口**，
        // 卡片等界面首帧画好（`Ready`）后再补发。
        note("界面", "界面进程没在跑，先拉起界面再补弹设备卡片");
        self.shared.set_pending_peek(device, anchor);
        self.open_ui_with(None, false);
    }

    /// 打开界面：已经在跑就让它切页 / 显示；没跑就新起一个界面进程。
    ///
    /// `page` 为 `None` 表示「保持上次页面」——活着时不动它，新开时按主进程记下的页面恢复。
    fn open_ui(&mut self, page: Option<&str>) {
        self.open_ui_with(page, true);
    }

    /// 同上，但可以要求「新起的进程先藏着主窗口」（只为弹卡片时用）。
    fn open_ui_with(&mut self, page: Option<&str>, show_main: bool) {
        if let Some(server) = &self.server {
            if server.connected() {
                let _ = server.send(ServerMessage::Show {
                    page: page.map(ToString::to_string),
                });
                return;
            }
        }
        if let Some(started) = self.ui_started {
            if started.elapsed() < UI_START_GUARD {
                // 上一个界面还在建窗口：别连开第二个。
                return;
            }
        }
        let start = page.map_or_else(|| self.shared.page(), ToString::to_string);
        if self.spawn_ui(&start, show_main) {
            self.ui_started = Some(Instant::now());
        }
    }

    /// 起一个界面进程（同一个 exe 的 `--ui`），失败只写日志。
    fn spawn_ui(&self, page: &str, show_main: bool) -> bool {
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(error) => {
                note("界面", &format!("取不到本程序路径：{error}"));
                return false;
            }
        };
        let mut command = std::process::Command::new(exe);
        command.arg("--ui").arg("--page").arg(page);
        if !show_main {
            command.arg("--hidden");
        }
        match command.spawn() {
            Ok(_) => {
                note(
                    "界面",
                    &format!("已拉起界面进程（{page}{}）", if show_main { "" } else { "，只弹卡片" }),
                );
                true
            }
            Err(error) => {
                note("界面", &format!("界面进程启动失败：{error}"));
                false
            }
        }
    }

    /// 右键托盘：弹出 Win11 风格自绘菜单。
    fn open_tray_menu(&self) {
        let Some(hwnd) = self.hwnd else {
            return;
        };
        let prefs = self.shared.prefs_snapshot();
        ph_shell::menu::open_at_cursor(hwnd.0 as isize, tray_menu_spec(&prefs));
    }

    /// 托盘菜单里切换开机自启动；失败只写日志，不改偏好。
    fn toggle_autostart(&mut self) {
        let enabled = !self.shared.prefs_snapshot().autostart;
        match self.shared.set_autostart(enabled) {
            Ok(()) => {
                note(
                    "托盘",
                    if enabled {
                        "开机自启动已开启"
                    } else {
                        "开机自启动已关闭"
                    },
                );
                // 界面下一轮轮询就会看到开关的新状态。
                self.shared.mark_state_dirty();
            }
            Err(error) => note("托盘", &format!("切换开机自启动失败：{error}")),
        }
    }
}

/// 处理界面进程发来的一条消息。
///
/// 返回 `Some` 表示立刻回；`None` 表示这条不用回（或稍后由慢线程回）。
fn handle_ipc(
    shared: &Arc<Shared>,
    hwnd: isize,
    reply: &Arc<OnceLock<ReplyHandle>>,
    message: ClientMessage,
) -> Option<ServerMessage> {
    match message {
        ClientMessage::Hello => Some(ServerMessage::Welcome {
            version: VERSION.to_string(),
        }),
        ClientMessage::Poll => Some(ServerMessage::State {
            state: shared.cached_state(),
            quit: false,
        }),
        // 界面首帧画好了：这时候补发「待弹的卡片」才不会被丢掉。
        ClientMessage::Ready => {
            if let Some(handle) = reply.get() {
                if let Some((device, point)) = shared.take_pending_peek() {
                    let _ = handle.send(ServerMessage::Peek {
                        device,
                        point: Some(point),
                    });
                }
            }
            None
        }
        ClientMessage::Page { page } => {
            shared.set_page(&page);
            None
        }
        ClientMessage::Command { id, name, args } => {
            if remote::is_slow(&name) {
                // 联网 / 等文件的命令另开线程：管道上的读线程不能跟着卡住，
                // 否则轮询停摆，界面看起来就是卡死。
                let shared = shared.clone();
                let reply = reply.clone();
                let spawned = std::thread::Builder::new()
                    .name(String::from("ph-ipc-slow"))
                    .spawn(move || {
                        let message =
                            result_message(id, remote::dispatch(&shared, hwnd, &name, &args));
                        if let Some(handle) = reply.get() {
                            let _ = handle.send(message);
                        }
                    });
                return match spawned {
                    Ok(_) => None,
                    Err(error) => Some(result_message(
                        id,
                        Err(format!("命令线程起不来：{error}")),
                    )),
                };
            }
            Some(result_message(id, remote::dispatch(shared, hwnd, &name, &args)))
        }
    }
}

/// 把命令结果包成一条回复。
fn result_message(id: u64, result: Result<Option<Value>, String>) -> ServerMessage {
    match result {
        Ok(value) => ServerMessage::Result {
            id,
            ok: true,
            error: None,
            value,
        },
        Err(error) => ServerMessage::Result {
            id,
            ok: false,
            error: Some(error),
            value: None,
        },
    }
}

/// 托盘单击是否要等一个双击间隔：只有双击动作是「无操作」时才不用等。
fn should_defer_single_click(double_action: &str) -> bool {
    double_action != TRAY_ACTION_NONE
}

/// 第二次点击是否算双击：必须是同一枚图标，且距上次不超过系统双击间隔。
fn is_double_click(
    last: Option<&(Instant, String)>,
    device: &str,
    now: Instant,
    interval: u32,
) -> bool {
    last.is_some_and(|(stamp, id)| {
        id == device && now.duration_since(*stamp).as_millis() <= u128::from(interval)
    })
}

/// 构造托盘菜单：开关 / 分隔线 / 主界面 / 设置 / 版本 / 退出。
///
/// 纯函数，便于测试锁住顺序、文案与命令号；`open_tray_menu` 只做宿主查找。
fn tray_menu_spec(prefs: &ph_core::prefs::Preferences) -> MenuSpec {
    let theme = match prefs.theme.as_str() {
        ph_core::prefs::THEME_LIGHT | ph_core::prefs::THEME_CUSTOM => MenuTheme::Light,
        ph_core::prefs::THEME_DARK => MenuTheme::Dark,
        _ => MenuTheme::System,
    };
    let accent = if prefs.theme == ph_core::prefs::THEME_CUSTOM {
        Some(accent_argb(&prefs.accent))
    } else {
        None
    };
    let items = vec![
        MenuItem {
            label: String::from("开机自启动"),
            icon: None,
            command: CMD_TOGGLE_AUTOSTART,
            enabled: true,
            checked: prefs.autostart,
            separator_before: false,
        },
        MenuItem {
            separator_before: true,
            ..MenuItem::action("主界面", "\u{E80F}", CMD_SHOW_WINDOW)
        },
        MenuItem::action("设置", "\u{E713}", CMD_SETTINGS),
        MenuItem::readonly(&format!("版本 v{VERSION}"), "\u{E946}"),
        MenuItem::action("退出", "\u{E7E8}", CMD_QUIT),
    ];
    MenuSpec {
        theme,
        accent,
        items,
    }
}

/// 主题色名 → 菜单勾选态强调色（ARGB）。
///
/// 非自定义主题不把强调色传给菜单，菜单按明暗使用 Windows 蓝。
fn accent_argb(accent: &str) -> u32 {
    match accent {
        "pink" => 0xFFD6_336C,
        "green" => 0xFF15_803D,
        "blue" => 0xFF25_63EB,
        "purple" => 0xFF7C_5CD6,
        _ => 0xFFE8_730C,
    }
}

/// 写一行运行日志。日志文件名统一从 [`ph_core::LOG_FILE_NAME`] 取，避免分叉。
fn note(tag: &str, line: &str) {
    logging::note(ph_core::LOG_FILE_NAME, tag, line);
}

/// `--version` 的一行输出：`电量中枢PowerHub v2.8.0`。
///
/// 纯函数：不碰 stdout，便于单测锁死格式。
fn version_line() -> String {
    format!("{} v{}", ph_core::full_name(), VERSION)
}

/// `--status` 的输出行。
///
/// 输出的资源名是验收用的：数据目录 / 互斥体 / 窗口类必须与 Python 版、
/// 与其它实例拉开，逐行打出来就能直接比对。
fn status_lines(dir: &Path) -> Vec<String> {
    vec![
        format!("产品        : {}", ph_core::full_name()),
        format!("版本        : v{VERSION}"),
        String::from("启动形态    : 单实例 + 隐藏宿主窗口 + 每设备一枚托盘图标（关窗行为见设置）"),
        format!("数据目录    : {}", with_trailing_separator(dir)),
        format!("单实例互斥体: {}", ph_core::MUTEX_NAME),
        format!("窗口类      : {WINDOW_CLASS}"),
        format!("日志文件    : {}", ph_core::LOG_FILE_NAME),
    ]
}

/// 目录展示形态：统一以 `\` 结尾，脚本与文档的写法不会分叉。
fn with_trailing_separator(dir: &Path) -> String {
    let shown = dir.display().to_string();
    if shown.ends_with('\\') {
        shown
    } else {
        format!("{shown}\\")
    }
}

/// `--help` 的全文。纯函数，便于测试断言"用法里列出了所有支持的参数"。
fn help_text() -> String {
    format!(
        "{name} v{version}\n\
         \n\
         2.4G 无线外设电量监测工具（常驻托盘）。\n\
         \n\
         用法:\n\
         \x20 powerhub              启动并打开主界面\n\
         \x20 powerhub --main       同上，显式指定主界面\n\
         \x20 powerhub --settings   启动并打开设置页\n\
         \x20 powerhub --autostart  由开机自启调用（按设置只留托盘）\n\
         \x20 powerhub --version    打印产品名与版本\n\
         \x20 powerhub --status     打印数据目录 / 互斥体 / 窗口类\n\
         \x20 powerhub --help       打印本说明",
        name = ph_core::full_name(),
        version = VERSION,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_line_uses_full_name_and_own_crate_version() {
        assert_eq!(version_line(), format!("电量中枢PowerHub v{VERSION}"));
    }

    /// 托盘菜单固定五项，文案、命令号与只读行不能漂移。
    #[test]
    fn tray_menu_shape_and_commands_are_stable() {
        use ph_core::prefs::Preferences;

        let mut prefs = Preferences {
            autostart: true,
            ..Preferences::default()
        };
        let spec = tray_menu_spec(&prefs);
        assert_eq!(spec.items.len(), 5, "开关 + 分隔线后的四行");
        let labels: Vec<String> = spec.items.iter().map(|item| item.label.clone()).collect();
        assert_eq!(
            labels,
            vec![
                String::from("开机自启动"),
                String::from("主界面"),
                String::from("设置"),
                format!("版本 v{VERSION}"),
                String::from("退出"),
            ]
        );
        let commands: Vec<u32> = spec.items.iter().map(|item| item.command).collect();
        assert_eq!(
            commands,
            [CMD_TOGGLE_AUTOSTART, CMD_SHOW_WINDOW, CMD_SETTINGS, 0, CMD_QUIT]
        );
        assert!(spec.items[0].checked, "开机自启动开启时要画勾");
        assert!(spec.items[1].separator_before, "开关与命令组之间要有分隔线");
        assert!(!spec.items[3].enabled, "版本行只读");
        assert_eq!(spec.theme, MenuTheme::System);
        assert_eq!(spec.accent, None);

        prefs.theme = String::from(ph_core::prefs::THEME_CUSTOM);
        prefs.accent = String::from("pink");
        let custom = tray_menu_spec(&prefs);
        assert_eq!(custom.theme, MenuTheme::Light);
        assert_eq!(custom.accent, Some(0xFFD6_336C));

        prefs.theme = String::from(ph_core::prefs::THEME_DARK);
        prefs.accent = String::from("blue");
        prefs.autostart = false;
        let dark = tray_menu_spec(&prefs);
        assert_eq!(dark.theme, MenuTheme::Dark);
        assert_eq!(dark.accent, None, "非自定义主题不传主题色");
        assert!(!dark.items[0].checked, "关闭自启时不画勾");

        for (name, argb) in [
            ("orange", 0xFFE8_730C),
            ("pink", 0xFFD6_336C),
            ("green", 0xFF15_803D),
            ("blue", 0xFF25_63EB),
            ("purple", 0xFF7C_5CD6),
            ("system", 0xFFE8_730C),
        ] {
            assert_eq!(accent_argb(name), argb, "主题色映射：{name}");
        }
    }

    /// 窗口类名是第二实例的检索键，改了就等于单实例失效。
    #[test]
    fn window_class_is_stable() {
        assert_eq!(WINDOW_CLASS, "PowerHub.MainWindow");
    }

    #[test]
    fn status_lines_expose_runtime_resources() {
        let lines =
            status_lines(Path::new(r"C:\Apps\PowerHub\data")).join("\n");
        assert!(lines.contains("电量中枢PowerHub"), "{lines}");
        assert!(lines.contains(&format!("版本        : v{VERSION}")), "{lines}");
        assert!(
            lines.contains(r"数据目录    : C:\Apps\PowerHub\data\"),
            "数据目录行必须补尾部分隔符：{lines}"
        );
        assert!(
            lines.contains(r"单实例互斥体: Local\PowerHub.SingleInstance"),
            "{lines}"
        );
        assert!(lines.contains("窗口类      : PowerHub.MainWindow"), "{lines}");
        assert!(lines.contains("日志文件    : app.log"), "{lines}");
    }

    #[test]
    fn help_text_lists_every_supported_flag() {
        let help = help_text();
        for flag in ["--main", "--settings", "--autostart", "--version", "--status", "--help"] {
            assert!(help.contains(flag), "用法里缺少 {flag}：{help}");
        }
        assert!(help.contains("电量中枢PowerHub"), "{help}");
    }

    #[test]
    fn start_page_codes_are_stable() {
        assert_eq!(StartPage::Devices.code(), 0);
        assert_eq!(StartPage::Settings.code(), 1);
        assert_eq!(StartPage::from_code(0), StartPage::Devices);
        assert_eq!(StartPage::from_code(1), StartPage::Settings);
        assert_eq!(StartPage::from_code(99), StartPage::Devices);
    }

    /// 数据目录展示形态：已带分隔符时不再重复补。
    #[test]
    fn trailing_separator_is_idempotent() {
        assert_eq!(
            with_trailing_separator(Path::new(r"D:\Data\PowerHub\")),
            r"D:\Data\PowerHub\"
        );
    }

    /// 版本号必须与 Tauri 清单一致，否则安装包、exe 属性与关于页会互相矛盾。
    #[test]
    fn tauri_conf_version_matches_crate() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("解析 tauri.conf.json");
        assert_eq!(conf["version"].as_str(), Some(VERSION));
        assert_eq!(conf["productName"].as_str(), Some("PowerHub"));
        assert_eq!(
            conf["identifier"].as_str(),
            Some(ph_core::APP_USER_MODEL_ID),
            "Windows 通知的 AppUserModelID 必须与 Tauri 标识一致"
        );
        assert_eq!(conf["bundle"]["active"], true);
    }

    /// 界面契约：关键节、控件与状态事件必须在产物里，改版时先跑这条再验收。
    #[test]
    fn ui_asset_contract_is_intact() {
        let html = include_str!("../ui/dist/index.html");
        for needle in [
            "data-tauri-drag-region",
            "page-devices",
            "page-settings",
            "device-grid",
            "btn-reset-devices",
            "id=\"settings-body\"",
            "id=\"section-nav\"",
            "id=\"search-empty\"",
        ] {
            assert!(html.contains(needle), "界面缺少契约元素：{needle}");
        }
        assert!(
            !html.contains("data-pref="),
            "设置项必须由后端模型生成，不能在 HTML 里写死"
        );
        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "powerhub:state",
            "renderSettings",
            "renderControl",
            "invokeAction",
            "conditionMatches",
            "reset_section",
            "toggleMaximize",
        ] {
            assert!(js.contains(needle), "脚本缺少契约调用：{needle}");
        }
        let css = include_str!("../ui/dist/styles.css");
        for needle in ["--seg-track", "grid-template-columns: 186px", "prefers-reduced-motion"] {
            assert!(css.contains(needle), "样式缺少契约规则：{needle}");
        }
    }

    /// 控件与键盘：自绘开关、分段控件语义、路径两行式与焦点环都在产物里。
    #[test]
    fn close_behavior_and_dialog_contract_is_intact() {
        let html = include_str!("../ui/dist/index.html");
        for needle in ["id=\"modal\"", "id=\"modal-ok\"", "id=\"btn-close\""] {
            assert!(html.contains(needle), "关闭确认对话框缺少：{needle}");
        }
        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "close_behavior",
            "requestClose",
            "openQuitConfirm",
            "openCloseBehaviorConfirm",
            "quit_app",
            "powerhub:close-exit",
        ] {
            assert!(js.contains(needle), "关闭行为脚本缺少：{needle}");
        }
        let css = include_str!("../ui/dist/styles.css");
        assert!(css.contains(".btn.danger"), "退出按钮必须用危险色");
    }

    /// 控件与键盘：自绘开关、分段控件语义、路径两行式与焦点环都在产物里。
    #[test]
    fn controls_and_keyboard_contract_is_intact() {
        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "COLOR_DEBOUNCE_MS",
            "350",
            "queueColor",
            "flushColor",
            "role=\"radiogroup\"",
            "role=\"radio\"",
            "tabIndex",
            "aria-busy",
            "ArrowLeft",
            "case \"select\"",
            "select.value = String(control.value)",
        ] {
            assert!(js.contains(needle), "脚本缺少控件契约：{needle}");
        }
        assert!(
            js.contains("class=\"value\">${escapeHtml(formatControlValue(control))}"),
            "滑块数值必须用正文 Text 字体，不再混入等宽字体"
        );
        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            ".toggle.busy",
            ".toggle:focus-visible",
            ".seg:has(button:focus-visible)",
            ".row.path-row",
            ".row.path-row .path",
            "outline-offset: -2px",
            "width: 40px",
            "height: 23px",
            "translateX(17px)",
            "height: 32px;",
            "font-size: 14px;",
            ".btn.compact { height: 24px;",
            "font-size: 12px;",
            "border-radius: var(--radius-ctl);",
            ".icon-btn {\n  width: 24px;",
            "@media (prefers-reduced-motion: reduce)",
            ".select-wrap { position: relative;",
            ".select {\n  height: 28px;",
        ] {
            assert!(css.contains(needle), "样式缺少控件契约：{needle}");
        }
        for banned in ["filter: brightness", "font-weight: 500", "border-radius: 8px"] {
            assert!(!css.contains(banned), "控件旧口径残留：{banned}");
        }
    }

    /// 截一段静态文本：从 `start` 到其后第一个 `end`，把断言锁在单条规则内部。
    fn slice_between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let from = text
            .find(start)
            .unwrap_or_else(|| panic!("缺少片段起点：{start}"));
        let rest = &text[from..];
        let to = rest
            .find(end)
            .unwrap_or_else(|| panic!("缺少片段终点：{end}"));
        &rest[..to]
    }

    /// 卡片配色只跟「能不能用」有关：充电与低电不许再盖掉设备色（2.6.0）。
    #[test]
    fn card_color_only_follows_availability() {
        let js = include_str!("../ui/dist/app.js");
        assert!(
            js.contains(
                r#"const picked = disabled || kind === "offline" ? "var(--ink-3)" : device.color;"#
            ),
            "设备卡配色只用设备色：停用与断连走灰，充电与低电只改状态文字"
        );
        for banned in ["var(--ok)", "var(--danger)"] {
            assert!(!js.contains(banned), "卡片不再借用状态色：{banned}");
        }
    }

    /// 设备弹窗：关闭按钮的叉居中、颜色整块着色、不再重复 HEX（2.6.0）。
    #[test]
    fn device_dialog_close_and_color_controls_stay_fixed() {
        let css = include_str!("../ui/dist/styles.css");
        let close = slice_between(css, ".icon-btn {", "}");
        assert!(
            close.contains("padding: 0;"),
            "关闭按钮必须清零内边距：浏览器默认 1px 6px 会把 14px 图标挤到右边"
        );
        let swatch = slice_between(css, "input[type=\"color\"] {", "}");
        assert!(swatch.contains("padding: 0;"), "色块控件不能留内边距");
        assert!(
            css.contains("input[type=\"color\"]::-webkit-color-swatch-wrapper { padding: 0; }")
                && css
                    .contains("input[type=\"color\"]::-webkit-color-swatch { border: 0; border-radius: 0; }"),
            "原生色块必须铺满整个控件，不能只显示中间一小块"
        );
        let js = include_str!("../ui/dist/app.js");
        let control = slice_between(js, "case \"color\":", "case \"tiles\":");
        assert!(!control.contains("mono"), "设备颜色右侧不再显示 HEX");
    }

    /// 托盘样式的顺序与默认值：从左到右「数字-环-条」，默认数字（2.6.0）。
    #[test]
    fn tray_style_choices_run_from_number_to_bar() {
        let js = include_str!("../ui/dist/app.js");
        let row = slice_between(js, "row(\"style\", \"托盘样式\"", "row(\"color\"");
        let number = row.find("value: \"number\"").expect("缺少「数字」档");
        let ring = row.find("value: \"ring\"").expect("缺少「环」档");
        let bar = row.find("value: \"bar\"").expect("缺少「条」档");
        assert!(
            number < ring && ring < bar,
            "托盘样式必须从左到右是「数字 - 环 - 条」"
        );
    }

    /// 二次确认必须盖在设备弹窗之上，否则看不见也点不到（2.6.0）。
    #[test]
    fn device_reset_confirm_stays_above_the_device_dialog() {
        let css = include_str!("../ui/dist/styles.css");
        assert!(
            css.contains("#modal { z-index: 60; }"),
            "二次确认要显式抬到设备弹窗之上，不能只靠 DOM 顺序"
        );
        let js = include_str!("../ui/dist/app.js");
        assert!(
            js.contains("首页的排列顺序不变"),
            "恢复默认的确认文案要说明顺序不受影响"
        );
    }

    /// 设备色和卡片底色撞在一起时必须自动加深，别让电量条与曲线消失（2.6.0）。
    #[test]
    fn device_color_is_kept_readable_on_the_card() {
        let js = include_str!("../ui/dist/app.js");
        assert!(
            js.contains("const CARD_CONTRAST_MIN = 3;"),
            "图形元素的对比度下限固定为 3:1"
        );
        assert!(
            js.contains("contrastRatio(mixed, card) >= CARD_CONTRAST_MIN"),
            "达不到下限就朝墨色继续混合"
        );
        assert!(
            js.contains(r##"const color = picked.startsWith("#") ? readableOnCard(picked) : picked;"##),
            "卡片上的设备色必须先过可读性处理"
        );
        // 十六进制必须能解析，否则纯白 / 纯黑这类值会被原样放行。
        let parse = slice_between(js, "function rgbOf(value) {", "function luminance");
        assert!(
            parse.contains(r##"text.startsWith("#")"##) && parse.contains("Number.parseInt"),
            "rgbOf 必须支持 #RRGGBB"
        );
        // 探针缓存要跟着主题走，否则换主题后仍按旧底色判断。
        assert!(
            js.contains("cardPaint.signature !== `${theme}/${accent}`"),
            "换主题或主题色要让探针缓存失效"
        );
    }

    /// 设备名可自定义：弹窗里一行文本框，长度上限与后端常量一致（2.6.0）。
    #[test]
    fn device_name_can_be_edited_in_the_dialog() {
        let js = include_str!("../ui/dist/app.js");
        assert!(
            js.contains(r#"row("name", "设备名称", { kind: "text""#),
            "设备弹窗第一行是设备名称"
        );
        assert!(
            js.contains(r#"action: action("rename_device")"#),
            "改名要打到 rename_device 命令"
        );
        assert!(
            js.contains(&format!(
                "const MAX_DEVICE_NAME = {};",
                ph_core::config::MAX_DISPLAY_NAME_CHARS
            )),
            "前端名字上限必须与 ph-core 的 MAX_DISPLAY_NAME_CHARS 一致"
        );
        assert!(
            js.contains("async function commitDeviceName("),
            "失焦与回车要提交改名"
        );
        let css = include_str!("../ui/dist/styles.css");
        assert!(
            slice_between(css, ".text-input {", "}").contains("height: 32px;"),
            "输入框按 32px 控件档"
        );
    }

    /// 设备状态浮层：同一份页面切浮层模式，隐藏外壳只留一张卡片（2.6.0）。
    #[test]
    fn peek_overlay_reuses_the_main_card() {
        let js = include_str!("../ui/dist/app.js");
        assert!(
            js.contains("const PEEK_MODE = Boolean(window.__POWERHUB_PEEK__);"),
            "浮层靠初始化脚本标记，不另开页面"
        );
        assert!(
            js.contains("if (PEEK_MODE)") && js.contains("await initPeek();"),
            "浮层模式要走独立初始化，不能绑主界面的交互"
        );
        let peek = slice_between(js, "function renderPeek(snapshot) {", "/* ---------- 窗口与导航");
        assert!(
            peek.contains("deviceCard(device)"),
            "浮层卡片必须复用主界面那一个渲染函数"
        );
        let css = include_str!("../ui/dist/styles.css");
        let rules = slice_between(css, "body.peek {", "/* 设备颜色");
        assert!(
            rules.contains(".device-card .drag-handle { display: none; }"),
            "浮层卡片不带给拖动手柄"
        );
        assert!(
            rules.contains(".sidebar"),
            "浮层要藏起侧栏"
        );
        let caps = include_str!("../capabilities/default.json");
        assert!(
            caps.contains("\"peek\""),
            "浮层窗口也要在权限名单里：不在名单内 core:event 的 listen 会被拒绝，卡片就只剩白板"
        );
    }

    /// 浮层只是那张卡片：窗口透明、页面底色让开、也不留「打开设备设置」的悬停提示。
    #[test]
    fn peek_overlay_drops_the_window_shell() {
        let src = include_str!("ui.rs");
        let builder = slice_between(src, "fn build_peek_window(", "match built");
        assert!(
            builder.contains(".transparent(true)"),
            "浮层窗口必须透明，否则卡片外面会多一圈窗口底色"
        );
        assert!(
            !builder.contains(".shadow(true)"),
            "透明窗再叠原生阴影会在卡片边缘留一道壳"
        );
        let css = include_str!("../ui/dist/styles.css");
        assert!(
            css.contains("html.peek,\nbody.peek { background: transparent; }"),
            "html 和 body 都要透明：底色挂在 html 上，只清 body 仍会看到一层壳"
        );
        assert!(
            css.contains("body.peek .card-hint { display: none; }"),
            "浮层卡片不该出现「打开设备设置 ›」"
        );
        let js = include_str!("../ui/dist/app.js");
        assert!(
            js.contains("document.documentElement.classList.add(\"peek\");"),
            "浮层要给 html 也打上 peek 标记"
        );
    }

    /// 安装包的内部名仍是 PowerHub，但桌面 / 开始菜单的快捷方式要显示「电量中枢PowerHub」。
    #[test]
    fn installer_shortcuts_carry_the_chinese_name() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json"))
            .expect("tauri.conf.json 不是合法 JSON");
        assert_eq!(
            conf["productName"],
            serde_json::json!("PowerHub"),
            "内部名变了要同步 hooks.nsh 的快捷方式与卸载注册表键"
        );
        let nsis = &conf["bundle"]["windows"]["nsis"];
        assert_eq!(
            nsis["installerHooks"],
            serde_json::json!("nsis/hooks.nsh"),
            "hooks 没接进 NSIS，快捷方式不会用中文名"
        );
        assert!(
            nsis.get("startMenuFolder").is_none(),
            "开始菜单不能配子目录：hooks 里的创建与卸载按平铺路径写"
        );
        let hooks = include_str!("../nsis/hooks.nsh");
        for needle in [
            "!define SHORTCUT_NAME \"电量中枢PowerHub\"",
            "!define PRODUCT_DISPLAY_NAME \"电量中枢PowerHub\"",
            "!macro NSIS_HOOK_PREINSTALL",
            "StrCpy $NoShortcutMode 1",
            "!macro NSIS_HOOK_POSTINSTALL",
            "CreateShortcut \"$DESKTOP\\${SHORTCUT_NAME}.lnk\" \"$INSTDIR\\${MAINBINARYNAME}.exe\"",
            "CreateShortcut \"$SMPROGRAMS\\${SHORTCUT_NAME}.lnk\" \"$INSTDIR\\${MAINBINARYNAME}.exe\"",
            "WriteRegStr SHCTX \"${UNINSTKEY}\" \"DisplayName\" \"${PRODUCT_DISPLAY_NAME}\"",
            "!macro NSIS_HOOK_PREFINISHPAGE",
            "!undef MUI_FINISHPAGE_SHOWREADME_FUNCTION",
            "!define MUI_FINISHPAGE_SHOWREADME_FUNCTION PH_CreateDesktopShortcut",
            "!macro NSIS_HOOK_PREUNINSTALL",
            "DeleteRegValue HKCU \"Software\\Microsoft\\Windows\\CurrentVersion\\Run\" \"${PRODUCT_DISPLAY_NAME}\"",
            "DeleteRegKey HKCU \"Software\\Classes\\AppUserModelId\\${BUNDLEID}\"",
            "DeleteRegKey HKCU \"Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\\${BUNDLEID}\"",
        ] {
            assert!(hooks.contains(needle), "hooks.nsh 缺少：{needle}");
        }
        let raw = include_bytes!("../nsis/hooks.nsh");
        assert_eq!(
            &raw[..3],
            &[0xEF, 0xBB, 0xBF],
            "hooks.nsh 必须存成 UTF-8 BOM，否则 makensis 会把中文名读成乱码"
        );
    }

    /// 安装 / 更新不能再借道英文名 PowerHub.lnk：模板的 CreateShortcut 不检查同名文件，
    /// 会直接覆盖用户自己的 PowerHub 快捷方式（2.7.1 及更早版本踩过这个坑）。
    #[test]
    fn installer_shortcuts_never_clobber_user_shortcuts() {
        let hooks = include_str!("../nsis/hooks.nsh");
        for banned in [
            "SHORTCUT_OLD",
            "Call CreateOrUpdateDesktopShortcut",
            "Rename \"$DESKTOP\\",
            "Rename \"$SMPROGRAMS\\",
        ] {
            assert!(
                !hooks.contains(banned),
                "hooks.nsh 不能借道 PowerHub.lnk 改名（会覆盖用户同名快捷方式）：{banned}"
            );
        }
        // 卸载段必须先用 IsShortcutTarget 核对目标，只删指向本程序 exe 的那一枚。
        for needle in [
            "!insertmacro IsShortcutTarget \"$DESKTOP\\${SHORTCUT_NAME}.lnk\" \"$INSTDIR\\${MAINBINARYNAME}.exe\"",
            "!insertmacro IsShortcutTarget \"$SMPROGRAMS\\${SHORTCUT_NAME}.lnk\" \"$INSTDIR\\${MAINBINARYNAME}.exe\"",
        ] {
            assert!(hooks.contains(needle), "卸载前缺少目标核对：{needle}");
        }
        let pre = hooks
            .split_once("!macro NSIS_HOOK_PREUNINSTALL")
            .map(|(_, rest)| rest)
            .expect("缺少 PREUNINSTALL");
        for target in [
            "$DESKTOP\\${SHORTCUT_NAME}.lnk",
            "$SMPROGRAMS\\${SHORTCUT_NAME}.lnk",
        ] {
            let check = format!("IsShortcutTarget \"{target}\"");
            let del = format!("Delete \"{target}\"");
            let check_at = pre.find(&check).expect("卸载段缺少目标核对");
            let del_at = pre.find(&del).expect("卸载段缺少删除");
            assert!(check_at < del_at, "{target} 要先核对目标再删除");
        }
    }

    /// 主题四档磁贴与五套主题色色块：预览用 CSS 画，色块不显示文字。
    #[test]
    fn theme_tiles_and_swatches_contract_is_intact() {
        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            ".tiles {",
            "grid-template-columns: repeat(4, minmax(0, 1fr))",
            ".theme-tile",
            ".tile-preview",
            "height: 46px",
            ".accent-swatch",
            "width: 44px",
            "height: 26px",
        ] {
            assert!(css.contains(needle), "主题样式缺少契约：{needle}");
        }
        assert!(
            !css.contains("data-background"),
            "柔光玻璃/纯白材质必须退役"
        );
        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "case \"tiles\"",
            "case \"swatches\"",
            "data-preview",
            "data-accent-value",
            "dataset.accentDot",
            "case \"color\"",
        ] {
            assert!(js.contains(needle), "主题脚本缺少契约：{needle}");
        }
        assert!(
            !js.contains("dataset.background"),
            "脚本不能继续读取旧背景模式"
        );
        let theme = include_str!("../ui/dist/theme.css");
        for needle in [
            "--preview-light-bg",
            "--preview-dark-bg",
            "--custom-tile-bg",
            "--accent-dot",
            "[data-accent-dot=\"pink\"]",
        ] {
            assert!(theme.contains(needle), "主题令牌缺少：{needle}");
        }
    }

    /// 窗口壳与两态左栏：功能页品牌区、底部设置入口；设置页返回、搜索、节列表。
    #[test]
    fn shell_and_rail_contract_is_intact() {
        let html = include_str!("../ui/dist/index.html");
        for needle in [
            "id=\"side-devices\"",
            "id=\"side-settings\"",
            "class=\"side-brand\"",
            "id=\"btn-open-settings\"",
            "id=\"btn-back\"",
            "id=\"section-nav\"",
            "id=\"nav-empty\"",
            "id=\"settings-body\"",
        ] {
            assert!(html.contains(needle), "左栏契约缺少：{needle}");
        }
        assert!(
            !html.contains("data-page=\"settings\""),
            "设置页不能再作为顶部导航项"
        );
        assert!(
            !html.contains("class=\"settings-section\""),
            "设置节必须由后端模型生成"
        );

        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            ".side-mode {",
            ".side-brand {",
            ".settings-entry {",
            "#side-settings .search",
            ".section-nav {",
            ".nav-empty {",
            "padding: 0 17px;",
            ".nav-item.active::before",
            "width: 2px;",
        ] {
            assert!(css.contains(needle), "左栏样式缺少：{needle}");
        }
        assert!(
            !css.contains("border-left-color"),
            "选中竖条要用伪元素，不能再用 border-left 被圆角裁切"
        );
        assert!(
            !css.contains("gap: 10px"),
            "间距必须落在 4px 网格上，10px 只允许用于控件水平内边距"
        );
        assert!(
            !css.contains(".page-head p::after"),
            "副标题必须自带句号，不能靠伪元素补"
        );

        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "currentSection",
            "selectSection",
            "btn-open-settings",
            "btn-back",
            "nav-empty",
        ] {
            assert!(js.contains(needle), "左栏脚本缺少：{needle}");
        }
    }

    /// 窗口三按钮与「恢复默认设置」按参考项目定尺寸：热区 46×40 不变，
    /// 图标画在 16 格、1.3 描边（24 格缩到 16px 只剩 0.8px，看着像没画）。
    /// 重置按钮从 24px 紧凑档回到 32px 标准白底按钮。
    #[test]
    fn window_buttons_and_reset_match_reference_geometry() {
        let html = include_str!("../ui/dist/index.html");
        for id in ["ico-win-min", "ico-win-max", "ico-win-restore", "ico-win-close"] {
            let opening = format!("<symbol id=\"{id}\" viewBox=\"0 0 16 16\"");
            assert!(html.contains(&opening), "窗口图标必须画在 16 格上：{id}");
        }
        assert!(
            html.contains("stroke-width=\"1.3\""),
            "窗口图标线宽必须是 1.3px，与 BarWright 一致"
        );
        let css = include_str!("../ui/dist/styles.css");
        assert!(
            css.contains(".tb-btn {\n  width: 46px;\n  height: 100%;"),
            "窗口按钮热区保持 46×40，不随图标改动"
        );

        assert!(
            !html.contains("btn ghost compact"),
            "设备页「恢复默认设置」必须是 32px 实心按钮"
        );
        assert!(
            html.contains("class=\"btn\" id=\"btn-reset-devices\""),
            "设备页重置按钮改用标准白底按钮"
        );
        let js = include_str!("../ui/dist/app.js");
        assert!(
            !js.contains("btn ghost compact"),
            "设置节「恢复默认设置」必须是 32px 实心按钮"
        );
        assert!(
            js.contains("`<button class=\"btn\" data-reset-section="),
            "设置节重置按钮改用标准白底按钮"
        );
    }

    /// 左栏每一项都要有图标：主界面首页 + 设置页六节，统一 16 格、1.5 描边。
    /// 图标几何与 BarWright / Barline 同风格，节 id 到图标的映射不许漏键。
    #[test]
    fn rail_navigation_has_icons_for_every_item() {
        let html = include_str!("../ui/dist/index.html");
        for id in [
            "ico-home",
            "ico-activity",
            "ico-devices",
            "ico-palette",
            "ico-power",
            "ico-database",
            "ico-info",
            "ico-back",
            "ico-search",
        ] {
            let opening = format!("<symbol id=\"{id}\" viewBox=\"0 0 16 16\"");
            assert!(html.contains(&opening), "左栏图标必须画在 16 格上：{id}");
        }
        assert!(
            html.contains("<svg><use href=\"#ico-home\"/></svg>"),
            "主界面导航项必须用首页图标"
        );

        let js = include_str!("../ui/dist/app.js");
        for (section, icon) in [
            ("monitor", "ico-activity"),
            ("display", "ico-palette"),
            ("startup", "ico-power"),
            ("data", "ico-database"),
            ("about", "ico-info"),
        ] {
            let line = format!("  {section}: \"{icon}\",");
            assert!(js.contains(&line), "节图标映射缺少：{line}");
        }
        assert!(
            js.contains("<svg><use href=\"#${SECTION_ICONS[section.id]}\"/></svg>"),
            "设置页导航项必须渲染图标"
        );

        let css = include_str!("../ui/dist/styles.css");
        assert!(
            css.contains(".nav-item svg { width: 16px; height: 16px; flex: none; opacity: 0.85; }"),
            "导航图标必须固定 16px，未选中略淡"
        );
        assert!(
            css.contains(".nav-item[aria-current=\"page\"] svg { opacity: 1; color: var(--accent); }"),
            "选中项图标恢复不透明并取强调色"
        );
    }

    /// 左栏两个入口（设置 / 返回）是白底描边按钮，设置图标用 BarWright 的齿轮。
    #[test]
    fn rail_entries_are_filled_and_use_reference_gear() {
        let html = include_str!("../ui/dist/index.html");
        assert!(
            html.contains(
                "<symbol id=\"ico-settings\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\""
            ),
            "设置图标必须是 24 格、1.8 描边的齿轮"
        );
        assert!(html.contains("<circle cx=\"12\" cy=\"12\" r=\"3\"/>"), "齿轮中心圆缺失");
        assert!(
            html.contains("M19.4 15a1.65"),
            "齿轮齿廓必须与 BarWright / Barline 同款"
        );
        assert!(
            !html.contains("M12 3.6v1.7"),
            "设置图标不能再用太阳式刻度造型"
        );
        assert!(html.contains("class=\"settings-entry\" id=\"btn-open-settings\""), "设置入口类名变了");
        assert!(html.contains("class=\"settings-entry back\" id=\"btn-back\""), "返回入口类名变了");

        let css = include_str!("../ui/dist/styles.css");
        assert!(
            css.contains(
                ".settings-entry {\n  display: inline-flex;\n  align-items: center;\n  gap: 8px;\n  height: 32px;\n  padding: 0 8px;\n  border: 1px solid var(--line-strong);\n  border-radius: var(--radius-ctl);\n  background: var(--card);"
            ),
            "设置 / 返回入口必须是白底 + 1px 描边"
        );
        assert!(
            css.contains(".settings-entry:hover { background: var(--btn-hover); color: var(--ink); }"),
            "入口悬停必须是浅白填充，不是半透明遮罩"
        );
    }

    /// 主界面导航与页头统一叫「首页」；首页重置确认仍用「设备」名，别被顺手改掉。
    #[test]
    fn main_page_is_named_home_in_nav_and_heading() {
        let html = include_str!("../ui/dist/index.html");
        assert!(
            html.contains("<svg><use href=\"#ico-home\"/></svg><span>首页</span>"),
            "主界面导航项必须叫「首页」"
        );
        assert!(html.contains("<h1>首页</h1>"), "页头大标题必须叫「首页」");
        assert!(!html.contains("<span>设备</span>"), "导航项里不能再出现「设备」");
        assert!(!html.contains("<h1>设备</h1>"), "页头里不能再出现「设备」");

        // 设置设备节已退役；SECTION_NAMES.devices 只服务首页「恢复默认设置」的确认标题。
        let js = include_str!("../ui/dist/app.js");
        assert!(
            js.contains("  devices: \"设备\","),
            "首页重置确认仍要用「设备」名"
        );
        assert!(
            html.contains("设备清单为空，请检查数据目录里的 devices.json"),
            "空态不能再指向已删除的「设置 → 设备」"
        );
    }

    /// 界面上所有产品名统一为无空格的「电量中枢PowerHub」；旧英文名与空格写法不再出现。
    #[test]
    fn visible_product_name_is_unified_without_space() {
        let html = include_str!("../ui/dist/index.html");
        for needle in [
            "<title>电量中枢PowerHub</title>",
            "<span class=\"tb-name\">电量中枢<b>PowerHub</b></span>",
            "<span class=\"brand-name\">电量中枢PowerHub</span>",
        ] {
            assert!(html.contains(needle), "界面显示名未统一：{needle}");
        }
        let js = include_str!("../ui/dist/app.js");
        assert!(
            js.contains("退出 电量中枢PowerHub？"),
            "退出确认弹窗必须显示完整中文名"
        );
        for text in [html, js] {
            for banned in ["电量中枢 PowerHub", "退出 PowerHub"] {
                assert!(!text.contains(banned), "仍有旧显示名残留：{banned}");
            }
        }

        let source = include_str!("main.rs");
        assert!(
            source.contains("ph_shell::autostart::migrate_legacy_names()"),
            "启动时必须迁移旧的开机自启项名"
        );
        let ui_source = include_str!("ui.rs");
        assert!(
            !ui_source.contains(".title(\"PowerHub\")"),
            "隐藏浮层窗标题也不能只写英文名"
        );
    }

    /// 预览脚本由右键「使用 PowerShell 运行」启动：UTF-8 带 BOM、CRLF，5.1 / 7 都能跑。
    #[test]
    fn preview_script_is_utf8_bom_and_crlf() {
        fn lf_only(text: &str) -> usize {
            text.match_indices('\n')
                .filter(|(index, _)| *index == 0 || text.as_bytes()[index - 1] != b'\r')
                .count()
        }

        let ps1 = include_bytes!("../../../../1. 一键启动预览.ps1");
        assert!(
            ps1.starts_with(&[0xEF, 0xBB, 0xBF]),
            "preview 脚本必须带 UTF-8 BOM，否则 Windows PowerShell 5.1 读不出中文"
        );
        let ps1_text = std::str::from_utf8(ps1).expect("preview 脚本必须保存为 UTF-8");
        assert_eq!(lf_only(ps1_text), 0, "preview 脚本必须用 CRLF 换行");
        for needle in [
            "cargo build -p ph-app --bin powerhub",
            "关闭本窗口即可结束电量中枢PowerHub",
            "电量中枢PowerHub 已退出",
            "不打包安装包或便携版",
            "Read-Host",
            "Get-Process -Name powerhub",
            "PowerHubPreviewJob",
            "CreateKillOnCloseJob",
            "Show-PowerHubLog",
            "app.log",
            "Start-Process",
        ] {
            assert!(ps1_text.contains(needle), "预览脚本缺少：{needle}");
        }
        assert_eq!(
            ps1_text.matches("-ForegroundColor Cyan").count(),
            5,
            "四个步骤标题（[1/4]～[4/4]）与启动中提示统一用青色"
        );
        assert!(
            !ps1_text.contains("PSVersionTable"),
            "脚本不再拦截 PowerShell 5.1，右键「使用 PowerShell 运行」可直接启动"
        );
        assert!(
            !ps1_text.contains("Get-Content -Wait"),
            "日志跟随必须轮询读取，不能用阻塞的 Get-Content -Wait"
        );
        assert!(
            !ps1_text.contains("explorer.exe"),
            "预览脚本不再重启资源管理器"
        );
        assert!(
            !ps1_text.contains("powershell.exe"),
            "脚本通过右键 PowerShell 运行，不自己转手到 5.1"
        );
    }

    /// 关于页与标题栏更新入口：三组两列、版本通道、胶囊只在有新版本时显示。
    #[test]
    fn about_and_update_capsule_contract_is_intact() {
        let html = include_str!("../ui/dist/index.html");
        for needle in [
            "id=\"titlebar-update\"",
            "id=\"tb-update-pill\"",
            "id=\"tb-update-button\"",
            "class=\"titlebar-update hidden\"",
        ] {
            assert!(html.contains(needle), "标题栏更新入口缺少：{needle}");
        }

        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "syncUpdateUI",
            "runUpdateAction",
            "case \"update\"",
            "renderInfoValue",
            "about-update-notes-text",
            "info-icon",
            "check_update",
            "apply_update",
            "titlebar-update",
        ] {
            assert!(js.contains(needle), "更新脚本缺少：{needle}");
        }
        assert!(
            js.contains("event.target.closest(\".titlebar-update\")"),
            "更新胶囊和按钮必须排除在拖动区之外"
        );

        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            ".titlebar-update",
            ".update-pill",
            "height: 20px",
            ".update-cta",
            ".row.info-row",
            "grid-template-columns: 84px minmax(0, 1fr)",
            ".update-notes",
            "max-height: 240px",
            "line-height: 20px;",
            ".info-icon { width: 16px; height: 16px;",
        ] {
            assert!(css.contains(needle), "关于页/更新样式缺少：{needle}");
        }
    }

    /// 主题令牌只在一处定义：四档主题、五套主题色、字体栈与语义色。
    #[test]
    fn theme_tokens_are_single_source() {
        let html = include_str!("../ui/dist/index.html");
        assert!(html.contains("href=\"theme.css\""), "主题令牌必须在主样式之前加载");
        assert!(html.contains("href=\"styles.css\""));

        let theme = include_str!("../ui/dist/theme.css");
        for needle in [
            "--font-display: \"Segoe UI Variable Display\", \"Segoe UI Variable Text\"",
            "--font-text: \"Segoe UI Variable Text\"",
            "--font-small: \"Segoe UI Variable Small\", \"Segoe UI Variable Text\"",
            "--on-danger: #ffffff",
            "[data-theme=\"dark\"]",
            "--accent: #e8730c",
            "--raw-orange: #ff8000",
            "--raw-pink: #ff99ff",
            "--raw-green: #00ff00",
            "--raw-blue: #00ffff",
            "--raw-purple: #b266ff",
        ] {
            assert!(theme.contains(needle), "主题令牌缺少：{needle}");
        }
        assert!(
            !theme.contains("font-family: \"Segoe UI Variable\""),
            "裸名 Segoe UI Variable 在浏览器里解析不到，必须用带后缀的三档族名"
        );
        for accent in ["orange", "pink", "green", "blue", "purple"] {
            let selector = format!("[data-theme=\"custom\"][data-accent=\"{accent}\"]");
            assert!(theme.contains(&selector), "缺少自定义主题选择器：{selector}");
        }
        // 色块亮色只写一次；实际强调色用另一套柔和值，也各写一次。
        for color in [
            "#ff8000", "#ff99ff", "#00ff00", "#00ffff", "#b266ff",
            "#e8730c", "#d6336c", "#15803d", "#2563eb", "#7c5cd6",
        ] {
            assert_eq!(theme.matches(color).count(), 1, "{color} 必须只出现一次");
        }
        assert!(
            !theme.contains("--accent: var(--raw-"),
            "不能把色块亮色直接当界面强调色"
        );

        let css = include_str!("../ui/dist/styles.css");
        assert!(
            !css.contains("@media (prefers-color-scheme: dark)"),
            "明暗必须由 data-theme 驱动，不能再用媒体查询抢主题"
        );
        let js = include_str!("../ui/dist/app.js");
        for needle in ["applyTheme", "dataset.theme", "dataset.accent"] {
            assert!(js.contains(needle), "脚本缺少主题应用：{needle}");
        }
    }

    /// 发布资产命名：更新器与打包脚本必须用同一套「英文名-v版本-架构-形态」命名。
    #[test]
    fn release_asset_names_are_locked() {
        let update = include_str!("update.rs");
        for needle in [
            "format!(\"{}-v{version}-{}-setup.exe\", self.asset_stem, self.arch)",
            "format!(\"{}_v{version}_Setup.exe\", self.asset_stem)",
        ] {
            assert!(update.contains(needle), "更新器命名缺少：{needle}");
        }
        assert!(
            !update.contains("asset_suffix"),
            "下划线后缀已退役，不能再从 Policy 拼旧名"
        );

        let script = include_str!("../../../../build.ps1");
        for needle in [
            "$arch = \"x64\"",
            "${cnName}-v${version}-${arch}-setup.exe",
            "${cnName}-v${version}-${arch}-portable.zip",
            "${cnName}-v${version}-setup.exe",
            "-CompatSetup",
            "Compress-Archive",
            "\"powerhub.exe\"",
            "GitHub Release 资产自带的 digest",
        ] {
            assert!(script.contains(needle), "打包脚本缺少：{needle}");
        }
        assert!(
            !script.contains("Set-Content"),
            "不再生成 .sha256 旁车文件，哈希用 GitHub digest"
        );
    }

    /// 原生窗口外观必须跟随页面：标题栏明暗 + 窗口底色（换主题时不能闪白）。
    #[test]
    fn native_window_appearance_follows_the_page_theme() {
        let commands = include_str!("commands.rs");
        assert!(
            commands.contains("pub fn set_window_theme"),
            "缺少同步窗口外观的命令"
        );
        let ui = include_str!("ui.rs");
        assert!(
            ui.contains("crate::commands::set_window_theme"),
            "命令必须注册进 invoke_handler"
        );
        let chrome = include_str!("../../ph-shell/src/chrome.rs");
        assert!(
            chrome.contains("DWMWA_USE_IMMERSIVE_DARK_MODE"),
            "标题栏明暗要用 DWM 沉浸式属性"
        );
        assert!(
            commands.contains("set_background_color"),
            "窗口与网页底色也要同步，否则重绘那一瞬会露出系统白底"
        );
        let app = include_str!("../ui/dist/app.js");
        assert!(
            app.contains(r#"invoke("set_window_theme", { dark: isDark, background })"#),
            "applyTheme 每次换肤后都要同步标题栏与底色"
        );
        assert!(
            app.contains("getPropertyValue(\"--bg\")"),
            "底色要取页面的 --bg，不能写死"
        );
        assert!(
            app.contains("const background = PEEK_MODE"),
            "透明浮层不能设底色，否则卡片外面会多一层实心"
        );
        let declared = app.find("let nativeDark").expect("缺少 nativeDark 声明");
        let started = app.find("\ninit();").expect("缺少 init 调用");
        assert!(
            declared < started,
            "nativeDark 必须在 init() 之前声明，否则 applyTheme 会撞 TDZ"
        );
    }

    /// 软件图标统一：界面三处（标题栏 18px、左栏 26px、关于页产品行 16px）都用同一枚
    /// `app-icon.png`，旧的 `ico-battery` 内联符号彻底删除。
    #[test]
    fn app_icon_contract_is_intact() {
        let html = include_str!("../ui/dist/index.html");
        assert!(
            html.contains("<img class=\"app-mark\" src=\"app-icon.png\""),
            "标题栏必须用新软件图标"
        );
        assert!(
            html.contains("<img class=\"brand-mark\" src=\"app-icon.png\""),
            "左栏品牌区必须用新软件图标"
        );
        assert!(
            !html.contains("ico-battery"),
            "旧电池图标必须彻底删除，不能留符号或引用"
        );

        let bytes = include_bytes!("../ui/dist/app-icon.png");
        assert!(
            bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "app-icon.png 必须是有效 PNG"
        );
        assert!(bytes.len() > 1024, "app-icon.png 体积过小，多半是空白图");

        let js = include_str!("../ui/dist/app.js");
        for needle in ["control.icon === \"app\"", "src=\"app-icon.png\""] {
            assert!(js.contains(needle), "关于页产品图标缺少：{needle}");
        }

        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            ".app-mark {\n  width: 18px;\n  height: 18px;",
            ".brand-mark { width: 26px; height: 26px;",
            ".info-icon { width: 16px; height: 16px;",
        ] {
            assert!(css.contains(needle), "图标尺寸契约缺少：{needle}");
        }
    }

    /// 安装程序与卸载程序都要用软件图标（icon.ico）；只配 installerIcon 时
    /// NSIS 的卸载程序会落回默认卸载图标。
    #[test]
    fn installer_and_uninstaller_use_the_app_icon() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json"))
            .expect("tauri.conf.json 不是合法 JSON");
        let bundle = &conf["bundle"];
        assert!(
            bundle["icon"]
                .as_array()
                .is_some_and(|list| list.iter().any(|item| item == "icons/icon.ico")),
            "bundle.icon 必须包含软件图标 icon.ico"
        );
        let nsis = &bundle["windows"]["nsis"];
        for key in ["installerIcon", "uninstallerIcon"] {
            assert_eq!(
                nsis[key],
                serde_json::json!("icons/icon.ico"),
                "NSIS {key} 必须指向软件图标 icon.ico"
            );
        }
        let icon = include_bytes!("../icons/icon.ico");
        assert_eq!(
            &icon[..6],
            &[0, 0, 1, 0, 9, 0],
            "icon.ico 必须是九档尺寸的 ICO（0 号文件、1 号图标类型、9 帧）"
        );
    }

    /// 降噪：页头计数小字与侧栏「最后同步」常驻文案退役，改页内 3–5 秒临时提示；
    /// 关闭按钮悬停只留一条规则，刷新图标回到 16 格、1.5 描边。
    #[test]
    fn header_noise_and_titlebar_contract_is_intact() {
        let html = include_str!("../ui/dist/index.html");
        for needle in [
            "id=\"toast\"",
            "role=\"status\"",
            "id=\"ico-refresh\" viewBox=\"0 0 16 16\"",
        ] {
            assert!(html.contains(needle), "界面缺少：{needle}");
        }
        for banned in [
            "id=\"sync-line\"",
            "id=\"device-subtitle\"",
            "最后同步",
            "台在线",
            "台可读电量",
        ] {
            assert!(!html.contains(banned), "常驻小字已删除，不能残留：{banned}");
        }

        let js = include_str!("../ui/dist/app.js");
        for needle in ["function showToast", "function hideToast", "kind === \"error\" ? 5000"] {
            assert!(js.contains(needle), "临时提示脚本缺少：{needle}");
        }
        for banned in [
            "sync-line",
            "device-subtitle",
            "最后同步",
            "function updateSyncLine",
            "function renderCounts",
            "setInterval(updateSyncLine",
        ] {
            assert!(!js.contains(banned), "常驻小字脚本已删除，不能残留：{banned}");
        }

        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            ".toast {",
            "top: 48px;",
            ".tb-btn:not(.close):hover",
            ".tb-btn.close { transition: none; }",
            ".tb-btn svg { width: 16px; height: 16px; pointer-events: none; }",
            ".tb-name b { font-weight: 600; color: var(--ink); }",
            ".brand-name { font-size: 14px; font-weight: 600; letter-spacing: 0; }",
        ] {
            assert!(css.contains(needle), "样式缺少：{needle}");
        }
        assert!(
            !css.contains(".brand-en"),
            "侧栏品牌名已统一为一行，不再保留英文副行样式"
        );
        assert_eq!(
            css.matches(".tb-btn.close:hover").count(),
            1,
            "关闭按钮悬停只能有一条规则，避免两条叠着闪两次"
        );
        assert!(
            !css.contains(".tb-btn:hover {"),
            "关闭与普通按钮的悬停不能再共用同一条规则"
        );
        assert!(
            !css.contains(".sync {"),
            "「最后同步」样式已随常驻行退役"
        );

        let update_at = css.find(".row.update-row {").expect("更新行样式必须存在");
        let update_end = update_at + css[update_at..].find('}').expect("更新行样式必须闭合");
        assert!(
            css[update_at..update_end].contains("align-items: center;"),
            "关于页更新行：状态、状态值与按钮必须垂直居中"
        );

        // 关于页只读行：标签 12px、值 14px，字号不同时按盒居中会看着一高一低，
        // 必须走同一条基线；内容整体仍要在行内居中（align-content）。
        let info_at = css.find(".row.info-row {").expect("信息行样式必须存在");
        let info_end = info_at + css[info_at..].find('}').expect("信息行样式必须闭合");
        let info_block = &css[info_at..info_end];
        assert!(
            info_block.contains("align-items: baseline;"),
            "关于页信息行：标签与值必须同基线对齐，不能按盒居中"
        );
        assert!(
            info_block.contains("align-content: center;"),
            "关于页信息行：对齐后的内容仍要在行内垂直居中"
        );
    }

    /// 历史曲线的前端口径：`(时间戳, 电量)` 序列化成 `[[t, level], ...]`，
    /// 单点也要能画（值不变时一路平到当前）。
    #[test]
    fn history_point_serializes_as_pair() {
        let mut snapshot = ph_monitor::Snapshot::empty("mouse");
        snapshot.history = vec![(100_i64, 80_u8), (220, 79)];
        assert_eq!(
            serde_json::to_value(&snapshot.history).unwrap(),
            serde_json::json!([[100, 80], [220, 79]])
        );
    }

    /// 设备页：卡片、三种电量样式、趋势与空态都由渲染契约锁住。
    /// 页头动作区改为「刷新 + 恢复默认设置」，状态胶囊退役后由副标题承担状态。
    #[test]
    fn device_page_contract_is_intact() {
        let html = include_str!("../ui/dist/index.html");
        for needle in ["id=\"device-grid\"", "id=\"devices-empty\""] {
            assert!(html.contains(needle), "设备页缺少：{needle}");
        }

        // 页头动作区：刷新在左，恢复默认设置固定最右，用户明确要求它优先。
        let actions_at = html
            .find("class=\"head-actions\"")
            .expect("首页页头必须有 .head-actions 动作区");
        let actions_end = actions_at
            + html[actions_at..]
                .find("</div>")
                .expect("head-actions 必须正常闭合");
        let actions = &html[actions_at..actions_end];
        let refresh_at = actions
            .find("id=\"btn-refresh\"")
            .expect("「刷新」必须从侧栏底部移到页头动作区");
        let reset_at = actions
            .find("id=\"btn-reset-devices\"")
            .expect("「恢复默认设置」必须留在页头动作区");
        assert!(
            refresh_at < reset_at,
            "刷新按钮必须在「恢复默认设置」左侧，恢复默认设置固定最右"
        );
        assert!(
            !html.contains("id=\"chip\""),
            "「X 台暂无电量」胶囊与页头计数小字都已删除，状态只靠设备卡表达"
        );
        assert_eq!(
            html.matches("id=\"btn-refresh\"").count(),
            1,
            "「刷新」只能有一处：已从侧栏底部移到页头，不能两边都在"
        );
        assert!(
            html.contains("<span>刷新</span>") && !html.contains("立即刷新"),
            "页头按钮文案必须是「刷新」，「立即刷新」已改名"
        );

        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "function deviceCard(device)",
            "function typeIconFor",
            "device.device_type",
            "ico-type-mouse",
            "class=\"battery-track\"",
            "card-hint",
            "function chart",
            "HISTORY_WINDOW_SECONDS",
            "24 小时前",
            "暂无电量记录",
        ] {
            assert!(js.contains(needle), "设备渲染缺少：{needle}");
        }
        assert!(
            !js.contains("function sparkline"),
            "旧的按下标画法已退役，曲线必须按 24 小时时间轴画"
        );
        assert!(
            !js.contains("--i:"),
            "卡片错峰入场已退役，渲染里不能再写 --i"
        );
        assert!(
            !js.contains("gauge-dash") && !js.contains("device.style === \"bar\""),
            "卡片环 / 条 / 数字三态已退役，样式选择只作用于托盘"
        );

        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            "grid-template-columns: repeat(auto-fill, minmax(300px, 1fr))",
            ".device-card {",
            "height: 192px;",
            ".device-name {",
            "font-size: 20px;",
            "line-height: 28px;",
            ".battery-track",
            ".chart-line .area",
            "opacity: 0.08;",
            ".chart-axis",
            ".device-card:focus-visible",
            ".device-card.disabled",
            ".card-hint",
            ".empty-state strong",
            ".device-card.offline { opacity: 0.58; }",
        ] {
            assert!(css.contains(needle), "设备页样式缺少：{needle}");
        }
        assert!(
            !css.contains(".gauge {"),
            "旧 88px 环表样式已退役，不能残留 .gauge 规则"
        );
        assert!(
            !css.contains(".device-card:hover { transform"),
            "卡片悬停不能位移，Win11 卡片不做上浮"
        );
        assert!(
            !css.contains("head-chip"),
            "页头状态胶囊样式已删除，不能残留 .head-chip 规则"
        );
    }

    /// 刷新按钮：文案叫「刷新」，点击后图标旋转，等主进程扫完一轮（scan_seq 前进）才停。
    #[test]
    fn refresh_button_contract_is_intact() {
        let html = include_str!("../ui/dist/index.html");
        assert!(html.contains("<span>刷新</span>"), "页头刷新按钮文案必须是「刷新」");
        assert!(!html.contains("立即刷新"), "「立即刷新」已改名，不能残留");

        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "function startRefresh",
            "function checkRefreshDone",
            "function stopRefreshSpin",
            "classList.add(\"spinning\")",
            "classList.remove(\"spinning\")",
            "scan_seq",
            "refresh_now",
        ] {
            assert!(js.contains(needle), "刷新按钮脚本缺少：{needle}");
        }
        assert!(
            js.contains("checkRefreshDone(next);"),
            "每次收到新状态（render）都要检查刷新是否完成"
        );

        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            ".btn.spinning svg { animation: spin 0.8s linear infinite; }",
            "@keyframes spin {",
        ] {
            assert!(css.contains(needle), "刷新按钮旋转样式缺少：{needle}");
        }

        let shared = include_str!("shared.rs");
        assert!(
            shared.contains("pub fn note_scan_finished") && shared.contains("\"scan_seq\""),
            "状态里要带扫描序号，扫描完成时推进"
        );
        let main = include_str!("main.rs");
        let sink = slice_between(main, "impl worker::Sink for MainSink {", "impl App {");
        assert!(
            sink.contains("note_scan_finished()"),
            "扫描线程每轮结束要推进扫描序号，界面才停得下刷新动画"
        );
    }

    /// 设备弹窗：卡片可点、四行设置 + 单台恢复默认、焦点圈禁与 Esc / 遮罩关闭。
    #[test]
    fn device_dialog_contract_is_intact() {
        let html = include_str!("../ui/dist/index.html");
        for needle in [
            "id=\"device-modal\"",
            "id=\"device-modal-rows\"",
            "id=\"device-modal-reset\"",
            "id=\"device-modal-done\"",
            "id=\"device-modal-close\"",
            "aria-labelledby=\"device-modal-title\"",
        ] {
            assert!(html.contains(needle), "设备弹窗缺少：{needle}");
        }
        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "function openDeviceModal",
            "function closeDeviceModal",
            "function syncDeviceModal",
            "function deviceDialogRows",
            "function bindRowControls",
            "function hasDeviceOverrides",
            "reset_device",
            "role=\"button\" tabindex=\"0\" data-device-id=",
            "aria-haspopup=\"dialog\"",
            "set_device_enabled\" && !next",
        ] {
            assert!(js.contains(needle), "设备弹窗脚本缺少：{needle}");
        }
        // 首页「恢复默认设置」改读 prefs 三个覆盖键，不再依赖设置设备节；排序不参与覆盖判断。
        assert!(
            !js.contains("deviceSection"),
            "设备节已删除，首页重置按钮不能再找 deviceSection"
        );
        let overrides_from = js
            .find("function hasDeviceOverrides")
            .expect("缺少首页设备覆盖判断函数");
        let overrides_end = overrides_from
            + js[overrides_from..]
                .find("\n}\n")
                .expect("hasDeviceOverrides 必须闭合")
            + 3;
        assert!(
            !js[overrides_from..overrides_end].contains("device_order"),
            "首页「恢复默认设置」不能把 device_order 当成可清覆盖项"
        );
        assert!(
            js.contains("会清除设备颜色、样式与托盘显示设置；设备排序与设备清单不受影响。"),
            "首页恢复默认的确认文案要写明排序不受影响"
        );
        // 排序已搬到首页卡片手柄，弹窗里不能再留排序行。
        assert!(
            !js.contains("\"order\", \"排序\""),
            "设备弹窗的排序行应已删除"
        );
        let css = include_str!("../ui/dist/styles.css");
        for needle in [".device-modal { width: 480px; }", ".device-modal-foot", ".device-card[role=\"button\"]"] {
            assert!(css.contains(needle), "设备弹窗样式缺少：{needle}");
        }
        let commands = include_str!("commands.rs");
        assert!(commands.contains("pub fn reset_device"), "缺少单台恢复默认命令");
        let ui = include_str!("ui.rs");
        assert!(ui.contains("crate::commands::reset_device"), "reset_device 必须注册进 invoke_handler");
    }

    /// 拖动排序：卡片左缘六点手柄按住才拖动，顺序整份提交；旧的上移 / 下移按钮彻底退役。
    #[test]
    fn device_drag_order_contract_is_intact() {
        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "class=\"drag-handle\"",
            "#ico-grip",
            "function bindDeviceGrid",
            "pointerdown",
            "pointermove",
            "function nearestSlot",
            "function startSlotBox",
            "function applyDropPreview",
            "function cacheSlots",
            "drop-slot",
            "drag-layer",
            "drag-origin",
            "command: \"set_device_order\"",
            "set_device_order\", { order: value }",
            "insertBefore",
        ] {
            assert!(js.contains(needle), "拖动排序脚本缺少：{needle}");
        }
        assert!(
            !js.contains("move_device") && !js.contains("data-order") && !js.contains("swapCards"),
            "上移 / 下移按钮、move_device 与两张卡互换的旧逻辑都已退役，不能残留"
        );
        let html = include_str!("../ui/dist/index.html");
        assert!(html.contains("id=\"ico-grip\""), "缺少六点手柄图标");
        assert!(
            !html.contains("id=\"ico-up\"") && !html.contains("id=\"ico-down\""),
            "上移 / 下移图标已退役，不能残留"
        );
        let css = include_str!("../ui/dist/styles.css");
        assert!(css.contains(".drag-handle {"), "缺少手柄样式");
        assert!(css.contains(".drag-ghost {"), "缺少拖动副本样式");
        assert!(css.contains(".device-card.drag-origin {"), "缺少占位让开样式");
        assert!(css.contains(".drop-slot {"), "缺少落点预览框样式");
        assert!(
            !css.contains(".move-group"),
            "排序按钮组的样式已退役，不能残留"
        );
        let shared = include_str!("shared.rs");
        assert!(shared.contains("pub fn set_device_order"), "缺少整份写入顺序的方法");
        assert!(!shared.contains("pub fn move_device"), "move_device 已退役");
        let ui = include_str!("ui.rs");
        assert!(
            ui.contains("crate::commands::set_device_order"),
            "set_device_order 必须注册进 invoke_handler"
        );
        assert!(!ui.contains("crate::commands::move_device"), "move_device 已退役");
    }

    /// 手柄链路：XInput 手柄的 HID 接口不给序列号，要靠 VID:PID 兜底查端口；
    /// 读不到手柄时按休眠处理，卡片不能就此消失。
    #[test]
    fn gamepad_link_contract_is_intact() {
        let port = include_str!("../../ph-hid/src/usb_port.rs");
        for needle in [
            "pub fn location_from_vid_pid",
            "pub fn usb_class_key",
            "RegEnumKeyW",
        ] {
            assert!(port.contains(needle), "端口读取缺少：{needle}");
        }
        let protocol = include_str!("../../ph-hid/src/protocol.rs");
        assert!(
            protocol.contains("usb_port::location_from_vid_pid("),
            "没有序列号时必须回退到按 VID:PID 查端口"
        );
        let xinput = include_str!("../../ph-hid/src/xinput.rs");
        assert!(
            xinput.contains("Reading::offline(detail)"),
            "读不到手柄要明确判成已断开"
        );
        let presence = include_str!("../../ph-monitor/src/presence.rs");
        assert!(
            presence.contains("fn tray_present") && presence.contains("filter_tray_visible"),
            "托盘图标必须按统一的断连收起规则过滤"
        );
        assert!(
            !presence.contains("fn keep_visible"),
            "旧的 keep_visible 例外已退役；所有设备统一按断连时长收起托盘图标"
        );
        let worker = include_str!("worker.rs");
        assert!(
            worker.contains("presence::filter_tray_visible"),
            "生成托盘图标时要走统一的托盘过滤函数"
        );
        let js = include_str!("../ui/dist/app.js");
        for needle in ["snap.state_label", "等待首次扫描"] {
            assert!(js.contains(needle), "卡片状态行缺少：{needle}");
        }
        assert!(
            !js.contains("device.hidden"),
            "首页卡片始终保留，不许再按 hidden 过滤"
        );
        assert!(
            js.contains("const devices = state.devices || [];"),
            "首页应直接渲染 state.devices"
        );
    }

    /// 设备状态：后端给状态词，前端只负责显示，不再自己按字段猜优先级。
    #[test]
    fn device_state_words_are_unified() {
        let js = include_str!("../ui/dist/app.js");
        for needle in ["snap.state", "snap.state_label", "等待首次扫描"] {
            assert!(js.contains(needle), "卡片没有使用后端状态：{needle}");
        }
        assert!(
            !js.contains("low_battery_threshold"),
            "卡片状态不应再由前端阈值推断"
        );
        let model = include_str!("../../ph-monitor/src/model.rs");
        for needle in ["已断开", "休眠中", "充电中", "低电", "在线", "正常"] {
            assert!(model.contains(needle), "统一状态词缺少：{needle}");
        }

        // 「正常」「在线」走固定的语义蓝（不跟自定义主题色变）；其余状态色保持原口径。
        let theme = include_str!("../ui/dist/theme.css");
        for needle in [
            "--info: #0067c0;",
            "--info-ink: #005a9e;",
            "--info: #4cc2ff;",
            "--info-ink: #6cd0ff;",
        ] {
            assert!(theme.contains(needle), "主题令牌缺少语义蓝：{needle}");
        }
        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            ".meta-status.normal { color: var(--info-ink); }",
            ".meta-status.normal .dot { background: var(--info); }",
            ".meta-status.online { color: var(--info-ink); }",
            ".meta-status.online .dot { background: var(--info); }",
        ] {
            assert!(css.contains(needle), "状态蓝样式缺少：{needle}");
        }
    }

    /// 托盘菜单：窗口类与 WM_SETCURSOR 都把光标设回箭头；菜单在宿主线程创建，
    /// 入场每帧只调一次 UpdateLayeredWindow（pptDst 同时移动窗口），不逐帧 SetWindowPos。
    #[test]
    fn tray_menu_cursor_and_entrance_contract_is_intact() {
        let menu = include_str!("../../ph-shell/src/menu.rs");
        for needle in [
            "LoadCursorW(None, IDC_ARROW)",
            "hCursor: arrow.unwrap_or_default()",
            "set_arrow_cursor",
            "SetCursor(arrow)",
            "WM_SETCURSOR",
            "CreateWicBitmapRenderTarget",
            "D2D1_ANTIALIAS_MODE_PER_PRIMITIVE",
            "FillRoundedRectangle",
            "DrawRoundedRectangle",
            "let steps = 7;",
            "radius + grow",
            "fn present_at",
            "self.present_at",
            "measure_widths",
            "菜单入场",
            "pub fn warm_up",
        ] {
            assert!(menu.contains(needle), "托盘菜单缺少：{needle}");
        }
        assert!(
            !menu.contains("ph-tray-menu") && !menu.contains("GetMessageW(&mut msg"),
            "菜单必须在宿主消息循环线程上创建，不许每次右键新建线程和自建消息循环"
        );
        assert!(
            !menu.contains("GdipFillPath") && !menu.contains("GdipDrawPath"),
            "菜单形状必须由 Direct2D 绘制，与 Barline 使用同一套圆角与抗锯齿"
        );
        assert_eq!(
            menu.matches("SetWindowPos(").count(),
            1,
            "动画帧只走 UpdateLayeredWindow 的 pptDst，SetWindowPos 只在首尾调用一次"
        );
        assert!(
            include_str!("main.rs").contains("ph_shell::menu::warm_up()"),
            "启动时要预热菜单资源，避免第一次右键才初始化图形工厂"
        );
    }

    /// 开机自启默认开启：偏好默认值、启动时补写注册表、设置页默认态三处要一致。
    #[test]
    fn autostart_defaults_to_on() {
        let prefs = include_str!("../../ph-core/src/prefs.rs");
        assert!(prefs.contains("autostart: true,"), "偏好默认值必须是开启");
        let main = include_str!("main.rs");
        assert!(
            main.contains("已按偏好开启开机自启动"),
            "启动时要按偏好把注册表补齐"
        );
        let settings = include_str!("settings.rs");
        assert!(
            settings.contains(".at_defaults(autostart)"),
            "开机自启开关「开」才算在默认态"
        );
        let shared = include_str!("shared.rs");
        assert!(
            shared.contains("prefs.autostart = defaults.autostart;"),
            "恢复默认设置必须把开机自启恢复到默认的「开」"
        );
    }

    /// 署名单一写法「毅One」：关于页、包元数据、发布者/版权、LICENSE 五处必须一致。
    #[test]
    fn author_name_is_the_same_everywhere() {
        let settings = include_str!("settings.rs");
        assert!(
            settings.contains("value(\"作者\", \"about.author\", \"毅One\", false)"),
            "关于页的作者必须写「毅One」"
        );
        let cargo = include_str!("../../../Cargo.toml");
        assert!(
            cargo.contains("authors = [\"毅One\"]"),
            "workspace 包元数据里的作者必须写「毅One」"
        );
        let tauri = include_str!("../tauri.conf.json");
        assert!(
            tauri.contains("\"publisher\": \"毅One\""),
            "安装包发布者必须写「毅One」"
        );
        assert!(
            tauri.contains("\"copyright\": \"© 2026 毅One\""),
            "版权声明必须写「毅One」"
        );
        let license = include_str!("../../../../LICENSE");
        assert!(
            license.contains("Copyright (c) 2026 毅One"),
            "LICENSE 的版权人必须写「毅One」"
        );
    }

    /// 托盘左键「打开软件界面」：不带页面参数，回到上次停留的界面；
    /// 托盘菜单的「主界面」仍固定回首页。
    #[test]
    fn tray_open_action_keeps_the_last_page() {
        let main = include_str!("main.rs");
        let click = slice_between(main, "fn tray_left_click(", "fn run_single_click(");
        assert!(
            click.contains("host::post_command_raw(hwnd, CMD_TRAY_SINGLE)"),
            "延迟到双击间隔之后的单击必须投回主线程执行，不能在子线程里动窗口"
        );
        assert!(
            click.contains("ph_shell::cursor::point()"),
            "点击锚点必须在点击当下取，不能等界面显示时再读鼠标：{click}"
        );
        assert!(
            click.contains("should_defer_single_click(&double_action)"),
            "双击动作是否有操作决定单击要不要等双击间隔：{click}"
        );
        let action = slice_between(main, "fn run_tray_action(", "fn show_last(");
        assert!(
            action.contains("self.show_last()"),
            "「打开软件界面」必须走「不指定页面」的入口"
        );

        let last = slice_between(main, "fn show_last(", "fn peek_device(");
        assert!(
            last.contains("self.open_ui(None)"),
            "只显示界面、不指定页面，才能记住上次界面"
        );
        assert!(!last.contains("Some("), "show_last 不许指定页面");

        let menu_handler = slice_between(
            main,
            "HostMessage::Command(CMD_SHOW_WINDOW) => {",
            "HostAction::Continue",
        );
        assert!(
            menu_handler.contains("open_ui(Some(StartPage::Devices.as_str()))"),
            "托盘菜单的「主界面」语义不变，仍回首页"
        );

        let page_arg = slice_between(main, "fn open_ui(", "fn spawn_ui(");
        assert!(
            page_arg.contains("self.shared.page()"),
            "新拉起的界面进程要按主进程记下的页面恢复"
        );
        assert!(
            page_arg.contains("UI_START_GUARD"),
            "界面进程还在建窗口时不能再拉第二个"
        );
    }

    /// 双击动作是「无操作」时单击立即执行；双击有动作时仍等双击间隔保证双击优先。
    #[test]
    fn single_click_waits_only_when_double_click_has_an_action() {
        assert!(!should_defer_single_click(TRAY_ACTION_NONE));
        assert!(should_defer_single_click("open"));
        assert!(should_defer_single_click(TRAY_ACTION_PEEK));
        let main = include_str!("main.rs");
        let click = slice_between(main, "fn tray_left_click(", "fn run_single_click(");
        let immediate = click
            .find("if !should_defer_single_click(&double_action)")
            .expect("缺少双击为无操作时立即执行的判断");
        let deferred = click
            .find("std::thread::sleep(Duration::from_millis")
            .expect("缺少等待双击间隔的分支");
        assert!(
            immediate < deferred,
            "无操作分支必须在推迟分支之前直接执行单击：{click}"
        );
    }

    /// 生命周期口径：启动形态、待补弹的卡片、退出链路。
    #[test]
    fn lifecycle_semantics_are_locked() {
        let main = include_str!("main.rs");

        // 「启动时最小化」只在开机自启时生效：手动启动必须建窗口，否则像没启动。
        let startup = slice_between(
            main,
            "// 开机自启 + 「启动时最小化」",
            "// 处理函数接管 App",
        );
        assert!(
            startup.contains("autostart && app.shared.prefs_snapshot().start_minimized"),
            "「启动时最小化」只能和开机自启一起判断：{startup}"
        );
        assert!(
            startup.contains("app.open_ui(Some(start_page.as_str()))"),
            "其余情况都要把界面建出来：{startup}"
        );

        // 界面没开时点「查看设备状态」：先记住卡片，再拉一个**不显示主窗口**的界面。
        let peek = slice_between(main, "fn peek_device(", "fn open_ui(");
        assert!(
            peek.contains("set_pending_peek(device, anchor)"),
            "卡片要先挂到「待补弹」上并记住点击锚点：{peek}"
        );
        assert!(
            peek.contains("ServerMessage::Peek")
                && peek.contains("point: Some(anchor)"),
            "界面已在跑时也要把点击锚点随卡片一起发过去：{peek}"
        );
        assert!(
            peek.contains("self.open_ui_with(None, false)"),
            "只为弹卡片时不能显示主窗口：{peek}"
        );
        let ready = slice_between(main, "ClientMessage::Ready => {", "ClientMessage::Command {");
        assert!(
            ready.contains("take_pending_peek()") && ready.contains("ServerMessage::Peek"),
            "界面报「画好了」时才补发卡片，早了会被丢：{ready}"
        );
        let poll = slice_between(main, "ClientMessage::Poll =>", "ClientMessage::Ready => {");
        assert!(
            !poll.contains("ServerMessage::Peek"),
            "轮询第一轮就来发卡片会被前端丢掉：{poll}"
        );

        // 退出：先通知界面，再结束主进程，别让界面活得比主进程久。
        let quit = slice_between(
            main,
            "HostMessage::Command(CMD_QUIT) => {",
            "HostAction::Exit",
        );
        assert!(
            quit.contains("ServerMessage::Quit"),
            "退出时要通知界面自己走：{quit}"
        );
    }

    /// 单击 / 双击的分辨只看「同一枚图标 + 在间隔内」。
    #[test]
    fn double_click_needs_same_icon_inside_the_interval() {
        let start = Instant::now();
        let last = (start, String::from("mchose-g98pro"));
        assert!(is_double_click(
            Some(&last),
            "mchose-g98pro",
            start + Duration::from_millis(120),
            500
        ));
        assert!(
            !is_double_click(
                Some(&last),
                "mchose-g98pro",
                start + Duration::from_millis(700),
                500
            ),
            "超过双击间隔就是两次单击"
        );
        assert!(
            !is_double_click(
                Some(&last),
                "logitech-gpx-superlight",
                start + Duration::from_millis(120),
                500
            ),
            "不同图标的点击不能拼成双击"
        );
        assert!(!is_double_click(None, "mchose-g98pro", start, 500));
    }

    /// 托盘图标归主线程管：Tauri 侧不能再建托盘（关窗后要能只留托盘）。
    #[test]
    fn tray_lives_in_the_main_process() {
        let main = include_str!("main.rs");
        for needle in [
            "app.install_tray(host.hwnd())",
            "ph_shell::tray::{Tray, TrayItem}",
            "tray.apply(&items)",
            "tray.re_add()",
            "ph_shell::toast::show(&notice.title, &notice.message, icon.as_deref())",
            "host::TRAY_MSG",
        ] {
            assert!(main.contains(needle), "主进程托盘缺少：{needle}");
        }
        assert!(
            !main.contains(concat!("tray.", "balloon(")),
            "系统通知已改 WinRT Toast，不能再走托盘气泡"
        );
        assert!(
            main.contains("ph_shell::toast::unregister_app_identity()"),
            "便携版 / 源码运行退出时要清理通知应用身份注册表"
        );
        let ui = include_str!("ui.rs");
        for banned in [
            "TrayIconBuilder",
            "apply_trays",
            "remove_tray_by_id",
            "tray_by_id",
        ] {
            assert!(!ui.contains(banned), "界面侧不能继续管托盘：{banned}");
        }
    }

    /// 设置页搜索框：聚焦蓝框要包住整个搜索框（含图标和内边距），内部输入框不再单独画框；
/// 占位文字只保留快捷键提示。
    #[test]
    fn settings_search_focus_ring_wraps_the_whole_box() {
        let html = include_str!("../ui/dist/index.html");
        assert!(
            html.contains(r#"<input id="search" type="search" placeholder="Ctrl+F" autocomplete="off">"#),
            "搜索框占位文字必须只保留 Ctrl+F"
        );
        assert!(
            !html.contains("搜索设置   Ctrl+F"),
            "旧的「搜索设置   Ctrl+F」占位文案必须移除"
        );
        let css = include_str!("../ui/dist/styles.css");
        assert!(
            css.contains(".search:focus-within { outline: 2px solid var(--accent); outline-offset: 2px; }"),
            "蓝色聚焦框必须画在整个 .search 容器上"
        );
        assert!(
            css.contains(".search input:focus-visible { outline: 0; }"),
            "内部 input 要压掉全局 input:focus-visible 蓝框，否则会出现框里套框"
        );
    }

    /// 设置页：组、行、信息行、更新面板与搜索都要落在 4px 网格上。
    #[test]
    fn settings_page_contract_is_intact() {
        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            ".group { margin-bottom: 12px; }",
            ".group-head h2 { margin: 0; font-size: 14px; line-height: 20px; font-weight: 600; }",
            "min-height: 56px;",
            ".row-label span { font-size: 14px; line-height: 20px; font-weight: 400; }",
            ".info-value { font-size: 14px; color: var(--ink); line-height: 20px;",
            ".value { flex: none; width: 44px; font-size: 14px; line-height: 20px; font-family: var(--font-text);",
            "text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }",
            "grid-template-columns: 84px minmax(0, 1fr)",
            ".update-status { flex: 1; min-width: 0; font-size: 14px;",
            "border-radius: var(--radius-ctl);",
        ] {
            assert!(css.contains(needle), "设置页样式缺少：{needle}");
        }
        for gone in [".device-setting", ".about-row", ".ds-name"] {
            assert!(!css.contains(gone), "废弃样式未清理：{gone}");
        }
        assert!(
            !css.contains(".value { font-size: 12px"),
            "滑块数值不能退回 12px；必须与行标签同为 14/20"
        );

        let js = include_str!("../ui/dist/app.js");
        assert!(
            !js.contains(".device-setting, .about-row"),
            "搜索选择器还在引用已删除的行类型"
        );
        assert!(
            js.contains("control.extras"),
            "路径行与缓存行的附加按钮必须在同一行内渲染"
        );
        assert!(
            css.contains(".row.update-row .row-label span { color: var(--ink-3); font-weight: 400; font-size: 12px;"),
            "关于页更新行的 key 必须是 12/16 Small"
        );

        let settings = include_str!("settings.rs");
        for needle in [
            "\"隐藏\"",
            "\"退出\"",
            "隐藏到托盘可继续监测",
            "Control::button(\"data.change\", \"更改\"",
            "\"立刻\"",
        ] {
            assert!(settings.contains(needle), "设置文案缺少：{needle}");
        }
    }

    /// 关于页只读行（信息行 / 更新行）只有单行文字，最小高度收到 44px
    /// （12px 上下内边距 + 20px 文字），不再沿用通用行的 56px 最小高。
    #[test]
    fn about_readonly_rows_use_compact_height() {
        let css = include_str!("../ui/dist/styles.css");
        for selector in [".row.info-row {", ".row.update-row {"] {
            let start = css.find(selector).expect("关于页行样式必须存在");
            let end = start + css[start..].find('}').expect("关于页行样式必须闭合");
            assert!(
                css[start..end].contains("min-height: 44px;"),
                "{selector} 必须收到 44px 最小高"
            );
        }
        assert!(
            css.contains(".row {\n  display: flex;\n  align-items: center;\n  justify-content: space-between;\n  gap: 16px;\n  padding: 12px 16px;\n  border-top: 1px solid var(--line);\n  min-height: 56px;\n}"),
            "其他设置页的行仍保持 56px 最小高"
        );
    }

    /// 关于页「仓库与许可」：打开仓库 / 问题反馈按钮必须走固定页面命令，
    /// 前端点击走 `open_about_page`，后端注册进 invoke_handler。
    #[test]
    fn about_repo_and_feedback_buttons_are_wired() {
        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "\"open_repo\", \"open_issues\"",
            "invoke(\"open_about_page\", { page: \"repo\" })",
            "invoke(\"open_about_page\", { page: \"issues\" })",
        ] {
            assert!(js.contains(needle), "关于页按钮事件缺少：{needle}");
        }
        let commands = include_str!("commands.rs");
        assert!(commands.contains("pub fn open_about_page"));
        assert!(commands.contains("crate::update::open_in_browser(about_page_url(&page)?)"));
        let ui = include_str!("ui.rs");
        assert!(
            ui.contains("crate::commands::open_about_page"),
            "open_about_page 必须注册进 invoke_handler"
        );
        let css = include_str!("../ui/dist/styles.css");
        assert!(
            css.contains(".row.info-row .row-control { min-width: 0; justify-content: space-between; }"),
            "信息行的附加按钮必须靠行最右"
        );
    }

    /// 滑块统一标准（三项目共用，2026-12-16）：滑轨 120×20、间距 6、数值列 44、控件块 170。
    #[test]
    fn slider_standard_contract_is_intact() {
        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            "/* 滑块统一标准（三项目共用，2026-12-16）：滑轨 120 + 间距 6 + 数值列 44 = 控件块 170。",
            ".range-ctl { display: inline-flex; align-items: center; gap: 6px; flex: none; width: 170px; }",
            "input[type=\"range\"] {\n  width: 120px;\n  accent-color: var(--accent);\n  height: 20px;\n  flex: none;\n}",
            ".value { flex: none; width: 44px; font-size: 14px; line-height: 20px; font-family: var(--font-text);",
            "text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }",
            "min-width: 170px;",
        ] {
            assert!(css.contains(needle), "滑块标准样式缺少：{needle}");
        }
        assert!(
            !css.contains("width: 168px"),
            "旧滑轨宽度 168px 必须清掉，统一到 120px"
        );
        let js = include_str!("../ui/dist/app.js");
        assert!(
            js.contains("<span class=\"range-ctl\"><input type=\"range\""),
            "滑块与数值列必须包在 .range-ctl 里（间距 6px、控件块 170px）"
        );
    }

    /// 外观主题：色块用 Barline 的亮色，实际强调色仍用柔和值；悬停反馈与行距对齐。
    #[test]
    fn appearance_theme_matches_barline_contract() {
        let theme = include_str!("../ui/dist/theme.css");
        for needle in [
            "--raw-orange: #ff8000;",
            "--raw-pink: #ff99ff;",
            "--raw-green: #00ff00;",
            "--raw-blue: #00ffff;",
            "--raw-purple: #b266ff;",
            "--accent: #e8730c;",
            "--nav-hover: rgba(232, 115, 12, 0.08);",
        ] {
            assert!(theme.contains(needle), "主题令牌缺少：{needle}");
        }
        assert!(
            !theme.contains("--accent: var(--raw-"),
            "色块亮色与实际强调色必须分开，不能把霓虹色直接用到界面"
        );

        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            ".theme-tile:hover { background: var(--nav-hover);",
            ".accent-swatch:not(:disabled):hover { transform: scale(1.06); }",
            ".accent-swatch:disabled { opacity: 0.35;",
            ".row.tiles-row + .row { border-top: 0; }",
            ".row.swatches-row { min-height: 48px; }",
        ] {
            assert!(css.contains(needle), "主题样式缺少：{needle}");
        }

        let settings = include_str!("settings.rs");
        assert!(settings.contains("\"外观\""), "设置节标题必须改为「外观」");
    }

    /// 可点内容控件统一手型；窗口标题栏按钮保持系统箭头。
    #[test]
    fn interactive_controls_use_pointer_cursor() {
        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            "button:not(:disabled):not(.tb-btn)",
            "[role=\"button\"]:not([aria-disabled=\"true\"])",
            "input[type=\"range\"]:not(:disabled)",
            "input[type=\"color\"]:not(:disabled)",
            ".drag-handle:active { cursor: grabbing; }",
            "cursor: text;",
        ] {
            assert!(css.contains(needle), "手型光标规则缺少：{needle}");
        }
        assert!(
            css.contains(".tb-btn {") && css.contains("cursor: default;"),
            "窗口标题栏按钮必须保持系统箭头"
        );
    }

    /// 2.2.0 设计基线：字号梯度、圆角三档、间距与去玻璃都必须锁住。
    #[test]
    fn design_tokens_and_shell_geometry_are_locked() {
        let theme = include_str!("../ui/dist/theme.css");
        for needle in [
            "--radius-card: 12px",
            "--radius-dialog: 8px",
            "--radius-ctl: 6px",
            "--radius-inset: 4px",
            "--shadow-rgb",
            "--shadow-overlay",
        ] {
            assert!(theme.contains(needle), "设计令牌缺少：{needle}");
        }
        assert!(
            !theme.contains("--shadow-card"),
            "卡片阴影已退役，令牌里不能残留"
        );

        let css = include_str!("../ui/dist/styles.css");
        for needle in [
            "font-size: 14px;\n  line-height: 20px;",
            "font-family: var(--font-display);",
            "font-size: 20px;\n  line-height: 28px;",
            "cursor: default;",
            "grid-template-columns: 186px",
            "height: 40px;",
            "height: 32px;",
            ".content::-webkit-scrollbar-thumb",
            "border: 3px solid var(--bg);",
            "border-radius: var(--radius-ctl);",
            "border-radius: var(--radius-card);",
            "border-radius: var(--radius-dialog);",
        ] {
            assert!(css.contains(needle), "窗口壳/基线缺少：{needle}");
        }
        for banned in [
            "backdrop-filter",
            "--shadow-card",
            "@keyframes page-in",
            "@keyframes card-in",
        ] {
            assert!(
                !css.contains(banned),
                "旧口径残留：{banned}；先确认是否登记为例外"
            );
        }

        // 字号与字重白名单：Fluent 梯度只有 12/14/18/20/28，字重只有 400/600。
        let mut sizes = Vec::new();
        let mut weights = Vec::new();
        for line in css.lines() {
            if let Some(pos) = line.find("font-size:") {
                let value = line[pos + "font-size:".len()..]
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim();
                let px = value.strip_suffix("px").unwrap_or_else(|| {
                    panic!("字号必须写 px：{line}");
                });
                sizes.push(px.parse::<u32>().unwrap_or_else(|_| panic!("字号无法解析：{line}")));
            }
            if let Some(pos) = line.find("font-weight:") {
                let value = line[pos + "font-weight:".len()..]
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim();
                weights.push(
                    value
                        .parse::<u32>()
                        .unwrap_or_else(|_| panic!("字重无法解析：{line}")),
                );
            }
        }
        // 28/36 是 Fluent 梯度档，网页当前不使用（环表退役后无 28px 字号），只留在允许清单里备用。
        for size in [12, 14, 18, 20] {
            assert!(sizes.contains(&size), "字号梯度缺少 {size}px");
        }
        assert!(
            sizes.iter().all(|size| [12, 14, 18, 20, 28].contains(size)),
            "出现梯度外字号：{sizes:?}"
        );
        assert!(
            weights.iter().all(|weight| [400, 600].contains(weight)),
            "出现非 400/600 字重：{weights:?}"
        );
    }

    /// 12px 是 Small 光学尺寸：除等宽文本外，必须挂 `--font-small` 并配 16px 行高。
    #[test]
    fn twelve_px_rules_use_small_and_sixteen_px_line_height() {
        let css = include_str!("../ui/dist/styles.css");
        let mut rest = css;
        let mut checked = 0;
        while let Some(open) = rest.find('{') {
            let selector = rest[..open].trim();
            let after = &rest[open + 1..];
            let Some(close) = after.find('}') else {
                break;
            };
            let body = &after[..close];
            if body.contains("font-size: 12px") {
                checked += 1;
                assert!(
                    body.contains("font-family: var(--font-small)")
                        || body.contains("font-family: var(--mono)"),
                    "12px 规则必须使用 Small 或等宽字体：{selector}"
                );
                assert!(
                    body.contains("line-height: 16px"),
                    "12px 规则必须配 16px 行高：{selector}"
                );
            }
            rest = &after[close + 1..];
        }
        assert!(checked >= 20, "12px 规则数量异常，只检查到 {checked} 条");
    }

    /// 版本号是界面元信息，不是代码：标题栏和侧栏都用正文那套 Small 字形，等宽只留给序列号。
    #[test]
    fn version_labels_stay_on_the_ui_small_face() {
        let html = include_str!("../ui/dist/index.html");
        let css = include_str!("../ui/dist/styles.css");
        for id in ["tb-version", "side-version"] {
            let marker = format!("id=\"{id}\"");
            let at = html
                .find(&marker)
                .unwrap_or_else(|| panic!("找不到版本号节点：{id}"));
            let open = html[..at].rfind('<').expect("版本号节点缺少起始标签");
            let tag = &html[open..at];
            assert!(
                !tag.contains("mono"),
                "版本号不应挂等宽类：{id} 的标签是 {tag}"
            );
        }
        for selector in [".tb-version {", ".brand-version {"] {
            let body = slice_between(css, selector, "}");
            assert!(
                body.contains("font-family: var(--font-small)"),
                "{selector} 必须使用 Small 字形"
            );
            assert!(
                !body.contains("var(--mono)"),
                "{selector} 不应再落到等宽字体"
            );
        }
    }

    /// 所有外阴影必须引用主题阴影令牌，深色/自定义主题才能一起变化。
    #[test]
    fn box_shadows_use_the_theme_token() {
        let css = include_str!("../ui/dist/styles.css");
        for line in css.lines() {
            let Some(pos) = line.find("box-shadow:") else {
                continue;
            };
            let value = line[pos + "box-shadow:".len()..].trim();
            if value.contains("inset") {
                continue;
            }
            assert!(
                value.contains("var(--shadow-rgb)") || value.contains("var(--shadow-overlay)"),
                "外阴影必须走主题令牌：{line}"
            );
        }
    }

    /// 静态壳版本必须跟 crate 版本一致，JS 未加载时不能露出旧版本。
    #[test]
    fn static_shell_version_matches_the_crate() {
        let html = include_str!("../ui/dist/index.html");
        let version = format!("v{}", env!("CARGO_PKG_VERSION"));
        assert_eq!(
            html.matches(&version).count(),
            2,
            "标题栏与侧栏必须各有一个当前版本号"
        );
        assert!(!html.contains("v2.1.0"), "静态壳不能残留旧版本号");
    }

    /// 最大化按钮必须有还原态；关闭行为切到退出时必须先确认。
    #[test]
    fn maximize_restore_and_close_behavior_confirmation_are_wired() {
        let html = include_str!("../ui/dist/index.html");
        assert!(html.contains("ico-win-restore"), "标题栏缺少还原图标");
        let js = include_str!("../ui/dist/app.js");
        for needle in [
            "isMaximized",
            "onResized",
            "ico-win-restore",
            "setMaxButton",
            "openCloseBehaviorConfirm",
            "modalMode = \"close-exit\"",
        ] {
            assert!(js.contains(needle), "窗口状态脚本缺少：{needle}");
        }
    }
}

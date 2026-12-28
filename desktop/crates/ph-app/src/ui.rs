//! 界面进程：只负责窗口与网页，数据全在主进程。
//!
//! # 为什么单独一个进程
//!
//! 常驻内存的大头是 WebView2。界面独立成进程后，关窗 = 这个进程退出，
//! 网页内核随之释放；托盘与设备监测留在主进程，常驻只剩纯 Rust 那一档。
//!
//! # 与主进程怎么说话
//!
//! 一条命名管道（[`ph_shell::ipc`]）：命令转发过去、状态每 300ms 拉一次；
//! 主进程反过来能要求切页、弹设备卡片或退出。界面这边**不碰任何配置文件**，
//! 也就不可能在退出时留下写了一半的偏好。
//!
//! # 读与轮询分开
//!
//! 收消息单独一条线程（阻塞读，收到就处理），发轮询是另一条线程。
//! 合成一条的话，点托盘后的卡片要等当前这轮轮询睡醒才处理，最长拖 300ms。
//!
//! # 「先画好再显示」
//!
//! 新起的窗口如果先显示再加载网页，用户会看到一块白底。所以主窗口与设备卡片
//! 都先建成隐藏的，等前端报「画好了」（`ui_ready` / `peek_ready`）再显示。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use ph_shell::ipc::{Client, ClientMessage, ServerMessage};
use ph_shell::logging;

/// 主窗口标签。
const LABEL: &str = "main";

/// 设备状态浮层的窗口标签。
const PEEK_LABEL: &str = "peek";

/// 浮层尺寸就是那张卡片本身的大小（窗口透明，四周不留边距）。
const PEEK_WIDTH: u32 = 360;
const PEEK_HEIGHT: u32 = 210;

/// 拉状态的间隔。设置改完要能「立刻」看到，太快又会白烧 CPU。
const POLL_INTERVAL: Duration = Duration::from_millis(300);

/// 等主进程开好管道的上限（主进程要先建宿主窗口再监听）。
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// 等一条命令结果的上限。
const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);

/// 前端这么久还没报「画好了」就强制显示窗口：宁可闪一下，也不能留个看不见的进程。
const READY_FALLBACK: Duration = Duration::from_secs(8);

/// 卡片收起后再等这么久才退出：期间可能又点了另一台设备。
const CARD_LINGER: Duration = Duration::from_millis(900);

/// 只弹卡片的进程，卡片一直没弹出来时的兜底时长（WebView2 冷启动要一两秒）。
const CARD_TIMEOUT: Duration = Duration::from_secs(20);

/// 一条命令的回复：`Ok(None)` 表示命令没有返回值。
type Reply = Result<Option<Value>, String>;

/// 正在等回复的命令表（请求编号 → 回信通道）。
type Pending = Mutex<HashMap<u64, mpsc::Sender<Reply>>>;

/// 浮层当前要显示的设备与点击锚点。
struct PeekTarget {
    device: String,
    point: Option<(i32, i32)>,
}

/// 与主进程的连接。
///
/// 一条连接上混着三类消息：轮询回来的状态、命令的回复、主进程的要求（切页 / 浮层 / 退出）。
/// 所以读只在收消息线程里做，回复按请求编号分发回各自的等待者。
pub struct Link {
    client: Client,
    /// 最近一次轮询拿到的状态。
    state: Mutex<Value>,
    /// 浮层当前要显示的设备与点击锚点（主进程要求弹哪台就写哪台）。
    peek: Mutex<Option<PeekTarget>>,
    /// 等待回复的命令：请求编号 → 回信通道。
    pending: Pending,
    /// 请求编号。
    seq: AtomicU64,
}

impl Link {
    fn new(client: Client) -> Self {
        Self {
            client,
            state: Mutex::new(Value::Null),
            peek: Mutex::new(None),
            pending: Mutex::new(HashMap::new()),
            seq: AtomicU64::new(1),
        }
    }

    /// 最近一次状态（命令的返回值都从主进程来，这里只给兜底）。
    #[must_use]
    pub fn state(&self) -> Value {
        self.state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    /// 浮层要显示的设备 id。
    #[must_use]
    pub fn peek_id(&self) -> Option<String> {
        self.peek
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .as_ref()
            .map(|target| target.device.clone())
    }

    /// 浮层的点击锚点（屏幕物理像素）。
    #[must_use]
    pub fn peek_point(&self) -> Option<(i32, i32)> {
        self.peek
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .as_ref()
            .and_then(|target| target.point)
    }

    /// 转发一条命令并等回复；`Ok(None)` 表示命令没有返回值。
    ///
    /// # Errors
    ///
    /// 管道断开、主进程报错或超时。
    pub fn invoke(&self, name: &str, args: Value) -> Reply {
        let id = self.seq.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        {
            let mut pending = self
                .pending
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            pending.insert(id, tx);
        }
        let sent = self.send(&ClientMessage::Command {
            id,
            name: name.to_string(),
            args,
        });
        if let Err(error) = sent {
            self.forget(id);
            return Err(error);
        }
        let reply = rx.recv_timeout(COMMAND_TIMEOUT);
        self.forget(id);
        match reply {
            Ok(result) => result,
            Err(_) => Err(format!("主进程 {COMMAND_TIMEOUT:?} 内没有回复：{name}")),
        }
    }

    /// 上报当前页面（主进程记下来，下次新开界面就从这一页开始）。
    pub fn report_page(&self, page: &str) {
        let _ = self.send(&ClientMessage::Page {
            page: page.to_string(),
        });
    }

    /// 告诉主进程「界面已经画好了，可以把待补弹的卡片发过来了」。
    pub fn announce_ready(&self) {
        let _ = self.send(&ClientMessage::Ready);
    }

    /// 拉一轮状态。
    fn poll(&self) -> Result<(), String> {
        self.send(&ClientMessage::Poll)
    }

    /// 不再等某个请求的回复（退出与超时路径用）。
    fn forget(&self, id: u64) {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        pending.remove(&id);
    }

    /// 发一条消息。
    fn send(&self, message: &ClientMessage) -> Result<(), String> {
        self.client.send(message)
    }

    /// 阻塞读一条消息；主进程关闭管道返回 `Ok(None)`。
    fn next(&self) -> Result<Option<ServerMessage>, String> {
        self.client.recv()
    }

    /// 收下最新状态；和上一份一样就返回 `false`（不必再让前端重画）。
    ///
    /// 轮询 3 次/秒，但状态只在扫描完或改过设置时才变：不比较的话，
    /// 页面会每秒被重绘三遍，拖卡片、改名字这种手头操作都会被掀掉。
    fn set_state(&self, state: Value) -> bool {
        let mut slot = self
            .state
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if *slot == state {
            return false;
        }
        *slot = state;
        true
    }

    /// 记下浮层要显示的设备与点击锚点。
    fn set_peek(&self, device: &str, point: Option<(i32, i32)>) {
        let mut slot = self.peek.lock().unwrap_or_else(|error| error.into_inner());
        *slot = Some(PeekTarget {
            device: device.to_string(),
            point,
        });
    }

    /// 把一条命令的回复交给等待者。
    fn resolve(&self, id: u64, result: Reply) {
        let sender = {
            let mut pending = self
                .pending
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            pending.remove(&id)
        };
        if let Some(sender) = sender {
            let _ = sender.send(result);
        }
    }
}

/// 界面进程的进程级状态。
///
/// 除了连接，还要记住「这个进程是被叫来干什么的」：正常打开时显示主窗口；
/// 只为了弹一张卡片时（`--hidden`）只建浮层窗口，卡片收起后就该退出。
/// 冷启动只建当前角色需要的那个窗口，另一个窗口等真的用到时再按需创建。
pub struct Ui {
    /// 与主进程的连接。
    link: Link,
    /// 拉起时的页面名：隐藏卡片进程后来收到 `Show` 时，用它作为新主窗口的起始页。
    start_page: String,
    /// 这个进程是否要显示主窗口（隐藏卡片进程收到 `Show` 后也会置位）。
    show_main: AtomicBool,
    /// 主窗口是否已经显示过。
    main_shown: AtomicBool,
    /// 主窗口是否已经建好（避免重复创建）。
    main_built: AtomicBool,
    /// 浮层窗口是否已经建好（避免重复创建）。
    peek_built: AtomicBool,
    /// 浮层页面是否加载完（没加载完先发事件会丢）。
    peek_loaded: AtomicBool,
    /// 卡片是否成功显示过。
    card_seen: AtomicBool,
    /// 卡片收起的时间；`None` 表示当前没在收起状态。
    card_hidden_at: Mutex<Option<Instant>>,
    /// 进程启动时间（卡片一直没弹出来时的兜底参考）。
    started: Instant,
}

impl Ui {
    fn new(link: Link, show_main: bool, start_page: &str) -> Self {
        Self {
            link,
            start_page: start_page.to_string(),
            show_main: AtomicBool::new(show_main),
            main_shown: AtomicBool::new(false),
            main_built: AtomicBool::new(false),
            peek_built: AtomicBool::new(false),
            peek_loaded: AtomicBool::new(false),
            card_seen: AtomicBool::new(false),
            card_hidden_at: Mutex::new(None),
            started: Instant::now(),
        }
    }

    /// 与主进程的连接。
    #[must_use]
    pub const fn link(&self) -> &Link {
        &self.link
    }

    /// 主窗口首帧画好了：该显示就显示，永远不显示的就什么都不做。
    pub fn main_ready(&self, app: &AppHandle) {
        if !self.show_main.load(Ordering::SeqCst) {
            return;
        }
        self.show_main_window(app);
    }

    /// 显示主窗口并置前（托盘「打开软件界面」也走这里）。
    pub fn show_main_window(&self, app: &AppHandle) {
        self.show_main.store(true, Ordering::SeqCst);
        self.main_shown.store(true, Ordering::SeqCst);
        let app = app.clone();
        let _ = app.clone().run_on_main_thread(move || {
            let Some(window) = app.get_webview_window(LABEL) else {
                logging::note(ph_core::LOG_FILE_NAME, "界面", "主窗口不存在，忽略显示请求");
                return;
            };
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        });
    }

    /// 主窗口是否已经显示过。
    fn main_shown(&self) -> bool {
        self.main_shown.load(Ordering::SeqCst)
    }

    /// 确保主窗口存在：隐藏卡片进程收到 `Show` 时按需建一个，等前端报 `ui_ready` 再显示。
    pub fn ensure_main_window(self: &Arc<Self>, app: &AppHandle, page: Option<String>) {
        self.show_main.store(true, Ordering::SeqCst);
        if self.main_built.swap(true, Ordering::SeqCst) {
            return;
        }
        let start = page.unwrap_or_else(|| self.start_page.clone());
        let app = app.clone();
        let ui = self.clone();
        let _ = app.clone().run_on_main_thread(move || {
            match build_main_window(&app, &start, ui.clone()) {
                Ok(_) => logging::note(
                    ph_core::LOG_FILE_NAME,
                    "界面",
                    "按需建好主窗口，等前端画好后显示",
                ),
                Err(error) => {
                    ui.main_built.store(false, Ordering::SeqCst);
                    logging::note(
                        ph_core::LOG_FILE_NAME,
                        "界面",
                        &format!("按需创建主窗口失败：{error}"),
                    );
                }
            }
        });
    }

    /// 确保浮层窗口存在：正常界面进程第一次弹卡片时按需建一个。
    pub fn ensure_peek_window(self: &Arc<Self>, app: &AppHandle) {
        if self.peek_built.load(Ordering::SeqCst) {
            self.deliver_peek(app);
            return;
        }
        if self.peek_built.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        let ui = self.clone();
        let _ = app.clone().run_on_main_thread(move || {
            if build_peek_window(&app) {
                logging::note(ph_core::LOG_FILE_NAME, "界面", "按需建好设备状态浮层");
            } else {
                ui.peek_built.store(false, Ordering::SeqCst);
            }
        });
    }

    /// 浮层页面加载完了：之前没送出去的那张卡片现在可以送了。
    pub fn peek_loaded(&self, app: &AppHandle) {
        self.peek_loaded.store(true, Ordering::SeqCst);
        // 隐藏卡片进程没有主窗口，主进程等不到主窗口的 `ui_ready`；浮层页面就绪同样算界面就绪。
        self.link.announce_ready();
        self.deliver_peek(app);
    }

    /// 有卡片要弹且浮层页面就绪时，通知前端去画。
    pub fn deliver_peek(&self, app: &AppHandle) {
        if !self.peek_loaded.load(Ordering::SeqCst) {
            return;
        }
        let Some(device) = self.link.peek_id() else {
            return;
        };
        let _ = app.emit("powerhub:peek", device);
    }

    /// 卡片画好了：按点击时的锚点定位并显示。前端渲染完才调这里，所以不会露出旧内容。
    pub fn card_ready(&self, app: &AppHandle) {
        self.card_seen.store(true, Ordering::SeqCst);
        *self
            .card_hidden_at
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = None;
        let anchor = self
            .link
            .peek_point()
            .unwrap_or_else(ph_shell::cursor::point);
        let app = app.clone();
        let _ = app.clone().run_on_main_thread(move || {
            let Some(window) = app.get_webview_window(PEEK_LABEL) else {
                logging::note(ph_core::LOG_FILE_NAME, "浮层", "设备状态浮层窗口不存在，已跳过");
                return;
            };
            let (left, top, right, bottom) = ph_shell::cursor::work_area_at(anchor.0, anchor.1);
            let size = window
                .outer_size()
                .unwrap_or(PhysicalSize::new(PEEK_WIDTH, PEEK_HEIGHT));
            let width = i32::try_from(size.width).unwrap_or(i32::try_from(PEEK_WIDTH).unwrap_or(340));
            let height =
                i32::try_from(size.height).unwrap_or(i32::try_from(PEEK_HEIGHT).unwrap_or(214));
            let (x, y) = place_card(anchor, width, height, (left, top, right, bottom), 12);
            let _ = window.set_position(PhysicalPosition::new(x, y));
            let _ = window.show();
            let _ = window.set_focus();
        });
    }

    /// 卡片收起了（失焦或主动隐藏）。
    fn card_hidden(&self) {
        *self
            .card_hidden_at
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(Instant::now());
    }

    /// 只弹卡片的进程该不该退出：主窗口没显示过、卡片收起超过 [`CARD_LINGER`]。
    ///
    /// 留这段等待是为了「点 A 再点 B」：点第二枚图标时卡片先收起，
    /// 新的卡片要一两百毫秒才渲染好，不能在这中间把进程送走。
    fn should_quit(&self) -> bool {
        if self.show_main.load(Ordering::SeqCst) || self.main_shown() {
            return false;
        }
        if !self.card_seen.load(Ordering::SeqCst) {
            // 卡片一次都没弹出来：给足冷启动时间，超时才退。
            return self.started.elapsed() >= CARD_TIMEOUT;
        }
        let hidden = *self
            .card_hidden_at
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        hidden.is_some_and(|at| at.elapsed() >= CARD_LINGER)
    }
}

/// 按点击锚点算卡片左上角：默认在锚点右下 `gap`，右边或下边放不开就翻到对侧，
/// 最后夹进锚点所在显示器的可用区。
fn place_card(
    anchor: (i32, i32),
    width: i32,
    height: i32,
    work_area: (i32, i32, i32, i32),
    gap: i32,
) -> (i32, i32) {
    let (anchor_x, anchor_y) = anchor;
    let (left, top, right, bottom) = work_area;
    let mut x = anchor_x + gap;
    let mut y = anchor_y + gap;
    if x + width > right {
        x = anchor_x - width - gap;
    }
    if y + height > bottom {
        y = anchor_y - height - gap;
    }
    (
        x.clamp(left, (right - width).max(left)),
        y.clamp(top, (bottom - height).max(top)),
    )
}

/// 关窗时该做什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CloseAction {
    /// 结束界面进程（托盘留在主进程，网页内核随之退出）。
    ExitProcess,
    /// 让界面先弹确认，确认后退出整个程序。
    ConfirmExit,
}

/// 按状态里的偏好决定关窗动作；读不到状态时按「隐藏到托盘」处理。
fn close_action(state: &Value) -> CloseAction {
    if state["prefs"]["close_behavior"] == ph_core::prefs::CLOSE_EXIT {
        CloseAction::ConfirmExit
    } else {
        CloseAction::ExitProcess
    }
}

/// 跑起界面进程。返回即事件循环结束（关窗或主进程要求退出）。
///
/// `show_main = false`（`--hidden`）表示这次只为弹一张卡片，主窗口先藏着。
///
/// # Errors
///
/// 连不上主进程的管道，或窗口建不出来。
pub fn run(start_page: &str, show_main: bool) -> Result<(), String> {
    let client = Client::connect(CONNECT_TIMEOUT)?;
    let ui = Arc::new(Ui::new(Link::new(client), show_main, start_page));
    let ui_in_setup = ui.clone();
    let start = start_page.to_string();

    tauri::Builder::default()
        .manage(ui)
        .invoke_handler(tauri::generate_handler![
            crate::commands::get_state,
            crate::commands::peek_state,
            crate::commands::update_pref,
            crate::commands::set_window_theme,
            crate::commands::set_device_enabled,
            crate::commands::set_device_color,
            crate::commands::rename_device,
            crate::commands::set_device_style,
            crate::commands::set_device_tray_visible,
            crate::commands::set_device_order,
            crate::commands::reset_device,
            crate::commands::refresh_now,
            crate::commands::set_autostart,
            crate::commands::reset_section,
            crate::commands::open_data_dir,
            crate::commands::check_update,
            crate::commands::apply_update,
            crate::commands::open_update_page,
            crate::commands::open_about_page,
            crate::commands::quit_app,
            crate::commands::choose_data_dir,
            crate::commands::reset_data_dir,
            crate::commands::clear_cache,
            crate::commands::report_page,
            crate::commands::ui_ready,
            crate::commands::peek_loaded,
            crate::commands::peek_ready,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            // 冷启动只建这个角色真正需要的窗口：
            // 正常打开 = 只建主窗口；只弹卡片 = 只建浮层窗口。另一个窗口等用到时再按需建。
            let primary = if ui_in_setup.show_main.load(Ordering::SeqCst) {
                match build_main_window(&handle, &start, ui_in_setup.clone()) {
                    Ok(_) => {
                        ui_in_setup.main_built.store(true, Ordering::SeqCst);
                        logging::note(
                            ph_core::LOG_FILE_NAME,
                            "界面",
                            "窗口已建好，等前端画好后显示",
                        );
                        Ok(())
                    }
                    Err(message) => Err(message),
                }
            } else if build_peek_window(&handle) {
                ui_in_setup.peek_built.store(true, Ordering::SeqCst);
                logging::note(
                    ph_core::LOG_FILE_NAME,
                    "界面",
                    "窗口已建好（只为弹卡片），等前端画好后弹卡片",
                );
                Ok(())
            } else {
                Err(String::from("设备状态浮层窗口创建失败"))
            };
            match primary {
                Ok(()) => {
                    spawn_reader(handle.clone(), ui_in_setup.clone());
                    spawn_poller(handle.clone(), ui_in_setup.clone());
                    spawn_ready_guard(handle, ui_in_setup.clone());
                    Ok(())
                }
                Err(message) => Err(message.into()),
            }
        })
        // 关窗 = 界面进程退出（隐藏档）或先让前端确认（退出档）。
        .on_window_event(move |window, event| {
            let WindowEvent::CloseRequested { api, .. } = event else {
                return;
            };
            if window.label() != LABEL {
                return;
            }
            api.prevent_close();
            let app = window.app_handle();
            let ui = app.state::<Arc<Ui>>().inner().clone();
            match close_action(&ui.link().state()) {
                CloseAction::ConfirmExit => {
                    logging::note(
                        ph_core::LOG_FILE_NAME,
                        "界面",
                        "关闭请求：退出程序，等待界面确认",
                    );
                    let _ = app.emit("powerhub:close-exit", ());
                }
                CloseAction::ExitProcess => {
                    logging::note(
                        ph_core::LOG_FILE_NAME,
                        "界面",
                        "关闭请求：界面进程退出，网页内核随进程释放",
                    );
                    app.exit(0);
                }
            }
        })
        .build(tauri::generate_context!())
        .map_err(|error| format!("界面窗口建不起来：{error}"))?
        .run(|_app, _event| {});
    Ok(())
}

/// 建主窗口。**先建成隐藏的**：网页画好之后由 `ui_ready` 显示，避免露白底。
fn build_main_window(
    app: &AppHandle,
    start_page: &str,
    ui: Arc<Ui>,
) -> Result<WebviewWindow, String> {
    let script = format!(
        "window.__POWERHUB_START_PAGE__ = {};",
        serde_json::to_string(start_page).unwrap_or_else(|_| "\"devices\"".into())
    );
    let window = WebviewWindowBuilder::new(
        app,
        LABEL,
        WebviewUrl::App(String::from("index.html").into()),
    )
    .title(ph_core::full_name())
    .initialization_script(script)
    .inner_size(880.0, 620.0)
    .min_inner_size(720.0, 520.0)
    .center()
    .decorations(false)
    .visible(false)
    .build()
    .map_err(|error| format!("窗口创建失败：{error}"))?;

    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Focused(true)) {
            ui.check_update_quietly();
        }
    });
    Ok(window)
}

impl Ui {
    /// 后台查一次更新；失败不弹任何东西。
    fn check_update_quietly(self: &Arc<Self>) {
        let ui = self.clone();
        let _ = std::thread::Builder::new()
            .name(String::from("ph-ui-update"))
            .spawn(move || {
                let _ = ui.link.invoke("check_update", json!({"force": false}));
            });
    }
}

/// 建一个隐藏的设备状态浮层：与主界面同一份页面，靠初始化脚本切成浮层模式。
/// 返回是否创建成功。
fn build_peek_window(app: &AppHandle) -> bool {
    let built = WebviewWindowBuilder::new(
        app,
        PEEK_LABEL,
        WebviewUrl::App(String::from("index.html").into()),
    )
    .title(ph_core::full_name())
    .initialization_script("window.__POWERHUB_PEEK__ = true;")
    .inner_size(f64::from(PEEK_WIDTH), f64::from(PEEK_HEIGHT))
    .resizable(false)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    /* 透明窗 + 无原生阴影：浮层里只该出现那张卡片，不要窗口底和窗口边。 */
    .transparent(true)
    .shadow(false)
    .visible(false)
    .build();
    match built {
        Ok(window) => {
            let handle = window.clone();
            // 失焦即收起：与系统气泡提示的手感一致，不需要额外点关闭。
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Focused(false)) {
                    let _ = handle.hide();
                    if let Some(ui) = handle.try_state::<Arc<Ui>>() {
                        ui.card_hidden();
                    }
                }
            });
            true
        }
        Err(error) => {
            logging::note(
                ph_core::LOG_FILE_NAME,
                "浮层",
                &format!("设备状态浮层创建失败：{error}"),
            );
            false
        }
    }
}

/// 收消息线程：阻塞读，收到就处理。点托盘后的卡片靠它立刻反应。
fn spawn_reader(app: AppHandle, ui: Arc<Ui>) {
    let _ = std::thread::Builder::new()
        .name(String::from("ph-ui-read"))
        .spawn(move || loop {
            let message = match ui.link.next() {
                Ok(Some(message)) => message,
                Ok(None) => {
                    logging::note(ph_core::LOG_FILE_NAME, "界面", "主进程已关闭管道，界面进程退出");
                    app.exit(0);
                    return;
                }
                Err(error) => {
                    logging::note(
                        ph_core::LOG_FILE_NAME,
                        "界面",
                        &format!("读主进程消息失败（{error}），界面进程退出"),
                    );
                    app.exit(0);
                    return;
                }
            };
            if let Err(reason) = handle_message(&app, &ui, message) {
                logging::note(
                    ph_core::LOG_FILE_NAME,
                    "界面",
                    &format!("{reason}，界面进程退出"),
                );
                app.exit(0);
                return;
            }
        });
}

/// 处理主进程发来的一条消息；`Err` 表示该退出了。
fn handle_message(app: &AppHandle, ui: &Arc<Ui>, message: ServerMessage) -> Result<(), String> {
    match message {
        ServerMessage::State { state, quit } => {
            if ui.link.set_state(state.clone()) {
                let _ = app.emit("powerhub:state", state);
            }
            if quit {
                return Err(String::from("主进程要求退出"));
            }
        }
        ServerMessage::Welcome { .. } => {}
        ServerMessage::Result {
            id,
            ok,
            error,
            value,
        } => {
            let result = if ok {
                Ok(value)
            } else {
                Err(error.unwrap_or_else(|| String::from("命令执行失败")))
            };
            ui.link.resolve(id, result);
        }
        ServerMessage::Show { page } => {
            if ui.main_built.load(Ordering::SeqCst) {
                ui.show_main_window(app);
                if let Some(page) = page {
                    let _ = app.emit("powerhub:page", page);
                }
            } else {
                // 隐藏卡片进程：主窗口按需再建；目标页交给新窗口的启动参数。
                ui.ensure_main_window(app, page);
            }
        }
        ServerMessage::Peek { device, point } => {
            ui.link.set_peek(&device, point);
            ui.ensure_peek_window(app);
        }
        ServerMessage::Quit => return Err(String::from("主进程要求退出")),
    }
    Ok(())
}

/// 轮询线程：每 `POLL_INTERVAL` 拉一次状态；只弹卡片的进程在这里收尾。
fn spawn_poller(app: AppHandle, ui: Arc<Ui>) {
    let _ = std::thread::Builder::new()
        .name(String::from("ph-ui-poll"))
        .spawn(move || loop {
            if ui.should_quit() {
                logging::note(
                    ph_core::LOG_FILE_NAME,
                    "界面",
                    "卡片已收起且没有别的窗口，界面进程退出",
                );
                app.exit(0);
                return;
            }
            if let Err(error) = ui.link.poll() {
                logging::note(
                    ph_core::LOG_FILE_NAME,
                    "界面",
                    &format!("与主进程的连接断了（{error}），界面进程退出"),
                );
                app.exit(0);
                return;
            }
            std::thread::sleep(POLL_INTERVAL);
        });
}

/// 兜底：前端迟迟不报「画好了」时也把主窗口显示出来。
fn spawn_ready_guard(app: AppHandle, ui: Arc<Ui>) {
    let _ = std::thread::Builder::new()
        .name(String::from("ph-ui-guard"))
        .spawn(move || {
            std::thread::sleep(READY_FALLBACK);
            if ui.show_main.load(Ordering::SeqCst) && !ui.main_shown() {
                logging::note(
                    ph_core::LOG_FILE_NAME,
                    "界面",
                    "前端迟迟没报就绪，强制显示窗口",
                );
                ui.show_main_window(&app);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_action_follows_the_preference() {
        let hide = json!({"prefs": {"close_behavior": ph_core::prefs::CLOSE_HIDE}});
        assert_eq!(
            close_action(&hide),
            CloseAction::ExitProcess,
            "隐藏到托盘 = 界面进程退出，网页内核一起释放"
        );
        let quit = json!({"prefs": {"close_behavior": ph_core::prefs::CLOSE_EXIT}});
        assert_eq!(
            close_action(&quit),
            CloseAction::ConfirmExit,
            "退出程序仍要先确认"
        );
        let unknown = json!({});
        assert_eq!(
            close_action(&unknown),
            CloseAction::ExitProcess,
            "读不到偏好时按默认的「隐藏到托盘」处理"
        );
    }

    /// 界面进程不许再自己读配置：状态只能来自主进程的那一份。
    #[test]
    fn ui_process_never_touches_config_files() {
        let ui = include_str!("ui.rs");
        // 拼接出不连续的字符串：直接写字面量会把测试自己也匹配上。
        for banned in [
            format!("{}::config", "ph_core"),
            format!("{}::load", "Preferences"),
            format!("{}_legacy", "migrate"),
        ] {
            assert!(!ui.contains(&banned), "界面进程不能自己读写配置：{banned}");
        }
        for needle in [
            "Client::connect(CONNECT_TIMEOUT)",
            "ClientMessage::Poll",
            "ServerMessage::Show",
            "ServerMessage::Peek",
            "ServerMessage::Quit",
            "app.exit(0)",
        ] {
            assert!(ui.contains(needle), "界面进程缺少：{needle}");
        }
        assert!(
            !ui.contains(&format!("{}::ExitRequested", "RunEvent")),
            "界面进程不再拦退出：没有托盘要照顾，关窗就该退出"
        );
    }

    /// 窗口先建成隐藏，等前端画好再显示：否则新进程必然露一块白底。
    #[test]
    fn windows_are_shown_only_after_the_first_paint() {
        let ui = include_str!("ui.rs");
        let build = slice_between(ui, "fn build_main_window(", "impl Ui {");
        assert!(
            build.contains(".visible(false)"),
            "主窗口必须建成隐藏的：等 ui_ready 再显示"
        );
        assert!(
            !build.contains(".visible(true)"),
            "主窗口不能一建出来就显示"
        );
        assert!(
            ui.contains("crate::commands::ui_ready")
                && ui.contains("crate::commands::peek_ready")
                && ui.contains("crate::commands::peek_loaded"),
            "三个就绪回执必须注册进 invoke_handler"
        );
        let ready = slice_between(ui, "pub fn main_ready(", "pub fn show_main_window(");
        assert!(
            ready.contains("if !self.show_main"),
            "只为弹卡片拉起的进程不该显示主窗口"
        );
    }

    /// 冷启动只建当前角色需要的窗口：正常打开只建主窗口，隐藏卡片进程只建浮层；
    /// 另一个窗口等 `Show` / `Peek` 真的用到时再按需创建，且都通过主线程排队。
    #[test]
    fn cold_start_creates_only_the_window_it_needs() {
        let ui = include_str!("ui.rs");
        let setup = slice_between(ui, ".setup(move |app| {", "match primary {");
        assert!(
            setup.contains("if ui_in_setup.show_main.load(Ordering::SeqCst) {")
                && setup.contains("} else if build_peek_window(&handle) {"),
            "启动时按角色二选一建窗口：{setup}"
        );
        let main_branch = slice_between(
            setup,
            "if ui_in_setup.show_main.load(Ordering::SeqCst) {",
            "} else if build_peek_window(&handle) {",
        );
        assert!(
            main_branch.contains("build_main_window(&handle, &start, ui_in_setup.clone())")
                && !main_branch.contains("build_peek_window"),
            "正常打开只建主窗口，不能顺带建浮层：{main_branch}"
        );
        let peek_branch = slice_between(
            setup,
            "} else if build_peek_window(&handle) {",
            "} else {\n                Err(String::from(\"设备状态浮层窗口创建失败\"))",
        );
        assert!(
            peek_branch.contains("peek_built.store(true")
                && !peek_branch.contains("build_main_window"),
            "隐藏卡片进程只建浮层，不能顺带建主窗口：{peek_branch}"
        );

        let show = slice_between(
            ui,
            "ServerMessage::Show { page } => {",
            "ServerMessage::Peek { device, point } => {",
        );
        assert!(
            show.contains("ensure_main_window(app, page)"),
            "隐藏卡片进程收到 Show 要按需建主窗口：{show}"
        );
        let peek = slice_between(
            ui,
            "ServerMessage::Peek { device, point } => {",
            "ServerMessage::Quit",
        );
        assert!(
            peek.contains("ensure_peek_window(app)"),
            "正常界面进程第一次弹卡片要按需建浮层：{peek}"
        );
        let ensure_main =
            slice_between(ui, "pub fn ensure_main_window(", "pub fn ensure_peek_window(");
        assert!(
            ensure_main.contains("run_on_main_thread")
                && ensure_main.contains("main_built.swap(true"),
            "主窗口按需创建要防重复并在主线程建：{ensure_main}"
        );
        let ensure_peek =
            slice_between(ui, "pub fn ensure_peek_window(", "pub fn peek_loaded(");
        assert!(
            ensure_peek.contains("run_on_main_thread")
                && ensure_peek.contains("peek_built.swap(true"),
            "浮层按需创建要防重复并在主线程建：{ensure_peek}"
        );
        let loaded = slice_between(ui, "pub fn peek_loaded(", "pub fn deliver_peek(");
        assert!(
            loaded.contains("announce_ready()"),
            "隐藏卡片进程没有主窗口，浮层页面就绪也要向主进程报到：{loaded}"
        );
    }

    /// 卡片：页面加载完才发事件，渲染完才显示；只弹卡片的进程收起后退出。
    #[test]
    fn card_is_rendered_before_it_is_shown() {
        let ui = include_str!("ui.rs");
        let deliver = slice_between(ui, "pub fn deliver_peek(", "pub fn card_ready(");
        assert!(
            deliver.contains("peek_loaded"),
            "浮层页面没加载完就发事件会丢，必须先记住再补发"
        );
        let message = slice_between(ui, "ServerMessage::Peek { device, point } =>", "ServerMessage::Quit");
        assert!(
            !message.contains("window.show()"),
            "收到 Peek 不许直接显示窗口：那时卡片还是上一台的内容"
        );
        let ready = slice_between(ui, "pub fn card_ready(", "pub fn card_hidden(");
        assert!(
            ready.contains("peek_point()") && ready.contains("work_area_at("),
            "卡片位置必须用点击时记下的锚点与它所在显示器的可用区，不能在显示时才读鼠标：{ready}"
        );
        let quit = slice_between(ui, "fn should_quit(", "/// 关窗时该做什么");
        for needle in ["CARD_LINGER", "CARD_TIMEOUT", "main_shown()"] {
            assert!(quit.contains(needle), "卡片收起后的退出条件缺少：{needle}");
        }
    }

    /// 卡片定位用点击锚点：右下默认、越界翻转、尺寸超可用区时夹回左上。
    #[test]
    fn place_card_follows_click_anchor_and_flips_at_edges() {
        let area = (0, 0, 1920, 1040);
        assert_eq!(place_card((100, 100), 360, 210, area, 12), (112, 112));
        assert_eq!(place_card((1900, 1000), 360, 210, area, 12), (1528, 778));
        assert_eq!(
            place_card((10, 10), 2000, 1200, area, 12),
            (0, 0),
            "卡片比可用区还大时贴左上，不能算出负坐标"
        );
        assert_eq!(
            place_card((-50, -80), 360, 210, (0, 0, 1280, 720), 12),
            (0, 0)
        );
    }

    /// 截一段静态文本：从 `start` 到其后第一个 `end`，把断言锁在单个函数里。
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
}

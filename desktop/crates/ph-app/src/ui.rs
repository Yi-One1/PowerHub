//! 界面进程：只负责窗口与网页，数据全在主进程。
//!
//! # 为什么单独一个进程
//!
//! 常驻内存的大头是 WebView2。界面独立成进程后，关窗 = 这个进程退出，
//! 网页内核随之全部释放；托盘与设备监测留在主进程，常驻只剩纯 Rust 那一档。
//!
//! # 与主进程怎么说话
//!
//! 一条命名管道（[`ph_shell::ipc`]）：命令转发过去、状态每 300ms 拉一次；
//! 主进程反过来能要求切页、弹设备卡片或退出。界面这边**不碰任何配置文件**，
//! 也就不可能在退出时留下写了一半的偏好。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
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

/// 等一条命令的结果上限。
const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);

/// 一条命令的回复：`Ok(None)` 表示命令没有返回值。
type Reply = Result<Option<Value>, String>;

/// 正在等回复的命令表（请求编号 → 回信通道）。
type Pending = Mutex<HashMap<u64, mpsc::Sender<Reply>>>;

/// 与主进程的连接。
///
/// 一条连接上混着三类消息：轮询回来的状态、命令的回复、主进程的要求（切页 / 浮层 / 退出）。
/// 所以读只在轮询线程里做，回复按请求编号分发回各自的等待者。
pub struct Link {
    client: Client,
    /// 最近一次轮询拿到的状态。
    state: Mutex<Value>,
    /// 浮层当前要显示的设备（主进程要求弹哪台就写哪台）。
    peek: Mutex<Option<String>>,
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

    /// 最近一次状态（界面上所有命令的返回值都从主进程来，这里只给兜底）。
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
            .clone()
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

    /// 断开与主进程的连接标记（退出时不再等回复）。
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
        let mut slot = self.state.lock().unwrap_or_else(|error| error.into_inner());
        if *slot == state {
            return false;
        }
        *slot = state;
        true
    }

    /// 记下浮层要显示的设备。
    fn set_peek(&self, device: &str) {
        let mut slot = self.peek.lock().unwrap_or_else(|error| error.into_inner());
        *slot = Some(device.to_string());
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
/// # Errors
///
/// 连不上主进程的管道，或窗口建不出来。
pub fn run(start_page: &str) -> Result<(), String> {
    let client = Client::connect(CONNECT_TIMEOUT)?;
    let link = Arc::new(Link::new(client));
    let link_in_setup = link.clone();
    let start = start_page.to_string();

    tauri::Builder::default()
        .manage(link)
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
            crate::commands::quit_app,
            crate::commands::choose_data_dir,
            crate::commands::reset_data_dir,
            crate::commands::clear_cache,
            crate::commands::report_page,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            match build_main_window(&handle, &start, link_in_setup.clone()) {
                Ok(_) => {
                    build_peek_window(&handle);
                    spawn_poller(handle, link_in_setup.clone());
                    logging::note(
                        ph_core::LOG_FILE_NAME,
                        "界面",
                        "窗口已建好，开始轮询主进程",
                    );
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
            let link = app.state::<Arc<Link>>().inner().clone();
            match close_action(&link.state()) {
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

/// 建主窗口；`link` 用于窗口获得焦点时静默查一次更新。
fn build_main_window(
    app: &AppHandle,
    start_page: &str,
    link: Arc<Link>,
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
    .visible(true)
    .build()
    .map_err(|error| format!("窗口创建失败：{error}"))?;

    let _ = window.set_focus();
    let link_for_focus = link.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Focused(true)) {
            check_update_quietly(link_for_focus.clone());
        }
    });
    check_update_quietly(link);
    Ok(window)
}

/// 后台检查更新。窗口打开/获得焦点时调用，失败不会弹任何东西。
fn check_update_quietly(link: Arc<Link>) {
    let _ = std::thread::Builder::new()
        .name(String::from("ph-ui-update"))
        .spawn(move || {
            let _ = link.invoke("check_update", json!({"force": false}));
        });
}

/// 建一个隐藏的设备状态浮层：与主界面同一份页面，靠初始化脚本切成浮层模式。
fn build_peek_window(app: &AppHandle) {
    let built = WebviewWindowBuilder::new(
        app,
        PEEK_LABEL,
        WebviewUrl::App(String::from("index.html").into()),
    )
    .title("PowerHub")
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
                }
            });
        }
        Err(error) => logging::note(
            ph_core::LOG_FILE_NAME,
            "浮层",
            &format!("设备状态浮层创建失败：{error}"),
        ),
    }
}

/// 轮询线程：每 `POLL_INTERVAL` 拉一次状态，顺带处理插进来的消息。
fn spawn_poller(app: AppHandle, link: Arc<Link>) {
    let _ = std::thread::Builder::new()
        .name(String::from("ph-ui-poll"))
        .spawn(move || loop {
            let round = Instant::now();
            if let Err(error) = poll_once(&app, &link) {
                logging::note(
                    ph_core::LOG_FILE_NAME,
                    "界面",
                    &format!("与主进程的连接结束（{error}），界面进程退出"),
                );
                app.exit(0);
                return;
            }
            let spent = round.elapsed();
            if spent < POLL_INTERVAL {
                std::thread::sleep(POLL_INTERVAL - spent);
            }
        });
}

/// 拉一轮状态，并处理这一轮里混进来的消息。
fn poll_once(app: &AppHandle, link: &Link) -> Result<(), String> {
    link.send(&ClientMessage::Poll)?;
    loop {
        match link.next()? {
            None => return Err(String::from("主进程已关闭管道")),
            Some(ServerMessage::State { state, quit }) => {
                if link.set_state(state.clone()) {
                    let _ = app.emit("powerhub:state", state);
                }
                if quit {
                    return Err(String::from("主进程要求退出"));
                }
                return Ok(());
            }
            Some(ServerMessage::Welcome { .. }) => {}
            Some(ServerMessage::Result {
                id,
                ok,
                error,
                value,
            }) => {
                let result = if ok {
                    Ok(value)
                } else {
                    Err(error.unwrap_or_else(|| String::from("命令执行失败")))
                };
                link.resolve(id, result);
            }
            Some(ServerMessage::Show { page }) => focus_main_window(app, page),
            Some(ServerMessage::Peek { device }) => show_peek(app, link, &device),
            Some(ServerMessage::Quit) => return Err(String::from("主进程要求退出")),
        }
    }
}

/// 把主窗口叫到前面；`page` 有值再切页。
///
/// 托盘点「打开软件界面」时窗口往往被别的窗口挡着：只发一条切页消息，
/// 用户会觉得「点了没反应」。所以这里先显示、取消最小化、置前，最后才切页。
fn focus_main_window(app: &AppHandle, page: Option<String>) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        let Some(window) = app.get_webview_window(LABEL) else {
            logging::note(
                ph_core::LOG_FILE_NAME,
                "界面",
                "主窗口不存在，忽略显示请求",
            );
            return;
        };
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        if let Some(page) = page {
            let _ = app.emit("powerhub:page", page);
        }
    });
}

/// 在光标旁弹出某台设备的卡片。
fn show_peek(app: &AppHandle, link: &Link, device: &str) {
    link.set_peek(device);
    let app = app.clone();
    let device = device.to_string();
    let _ = app.clone().run_on_main_thread(move || {
        let Some(window) = app.get_webview_window(PEEK_LABEL) else {
            logging::note(
                ph_core::LOG_FILE_NAME,
                "浮层",
                "设备状态浮层窗口不存在，已跳过",
            );
            return;
        };
        let _ = window.emit("powerhub:peek", device);

        let (cursor_x, cursor_y) = ph_shell::cursor::point();
        let (left, top, right, bottom) = ph_shell::cursor::work_area();
        let size = window
            .outer_size()
            .unwrap_or(PhysicalSize::new(PEEK_WIDTH, PEEK_HEIGHT));
        let width = i32::try_from(size.width).unwrap_or(i32::try_from(PEEK_WIDTH).unwrap_or(340));
        let height =
            i32::try_from(size.height).unwrap_or(i32::try_from(PEEK_HEIGHT).unwrap_or(214));
        let gap = 12;
        // 默认出现在光标右下；右边或下边放不开就翻到反方向，最后再夹进可用区。
        let mut x = cursor_x + gap;
        let mut y = cursor_y + gap;
        if x + width > right {
            x = cursor_x - width - gap;
        }
        if y + height > bottom {
            y = cursor_y - height - gap;
        }
        let x = x.clamp(left, (right - width).max(left));
        let y = y.clamp(top, (bottom - height).max(top));
        let _ = window.set_position(PhysicalPosition::new(x, y));
        let _ = window.show();
        let _ = window.set_focus();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 点托盘要真的把窗口叫到前面：只发切页消息，窗口被挡着就等于没反应。
    #[test]
    fn show_brings_the_window_to_front() {
        let ui = include_str!("ui.rs");
        let show = slice_between(ui, "fn focus_main_window(", "/// 在光标旁弹出某台设备的卡片");
        for needle in [
            "window.show()",
            "window.unminimize()",
            "window.set_focus()",
        ] {
            assert!(show.contains(needle), "叫到前面必须包含：{needle}");
        }
        assert!(
            show.contains("if let Some(page) = page"),
            "页面是可选的：没指定页面也要把窗口置前"
        );
        let poll = slice_between(
            ui,
            "Some(ServerMessage::Show { page }) =>",
            "Some(ServerMessage::Peek",
        );
        assert!(
            poll.contains("focus_main_window(app, page)"),
            "显示请求必须走置前，而不是只发一条切页事件"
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

    /// 状态轮询有节奏，且状态没变就不重画（否则拖卡片会被每秒三次的重绘掀掉）。
    #[test]
    fn polling_is_paced_and_deduplicated() {
        assert_eq!(POLL_INTERVAL, Duration::from_millis(300));
        let ui = include_str!("ui.rs");
        assert!(
            ui.contains("std::thread::sleep(POLL_INTERVAL - spent)"),
            "两轮轮询之间要补足间隔"
        );
        assert!(
            ui.contains("if link.set_state(state.clone())"),
            "状态和上一份一样时不能再去重画前端"
        );
    }
}

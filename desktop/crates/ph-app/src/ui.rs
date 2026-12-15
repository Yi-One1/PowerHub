//! Tauri 窗口。
//!
//! # 线程模型
//!
//! 主线程在跑 Win32 消息循环（第二实例激活、托盘菜单命令）。
//! Tauri 的事件循环会独占一条线程，所以这里**新开一条**：
//! 窗口在那条线程上创建，主线程只通过 `AppHandle` 投递操作。
//!
//! # 托盘
//!
//! 托盘图标由主线程自己管（`ph_shell::tray`）：关窗、断连、设备顺序变化都发生在
//! 主线程，图标也就在主线程同步，不再经过 Tauri 的托盘 API。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, RunEvent, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use ph_shell::logging;

use crate::shared::Shared;

/// 窗口标签。只有一个窗口，标签写成常量避免前后端各写一份字符串。
const LABEL: &str = "main";

/// 设备状态浮层的窗口标签。
const PEEK_LABEL: &str = "peek";

/// 浮层尺寸就是那张卡片本身的大小（窗口透明，四周不留边距）。
const PEEK_WIDTH: u32 = 360;
const PEEK_HEIGHT: u32 = 210;

/// 等窗口建好的上限。超过就认定窗口起不来，主线程不能无限等。
const READY_TIMEOUT: Duration = Duration::from_secs(30);

/// 交给 Tauri 托管的窗口状态。
///
/// 主窗口可以「按需重建」：关窗时 WebView 会被销毁（省下几百 MB），
/// 点托盘时再用同一个标签建回来，所以这里要留住建窗所需的信息。
#[derive(Clone)]
pub struct Window {
    app: AppHandle,
    /// 建窗用的标题（重建时复用）。
    title: String,
    /// 重建窗口后要恢复到的页面。
    page: Arc<Mutex<String>>,
    /// 重建窗口时要用到的后端状态。
    shared: Arc<Shared>,
}

/// 起窗口线程、建窗口，并等它就绪。
///
/// # Errors
///
/// 窗口建不出来（WebView2 缺失、资源损坏）、或 30 秒内没就绪。
pub fn open(
    title: &str,
    visible: bool,
    start_page: &str,
    shared: Arc<Shared>,
) -> Result<Window, String> {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<AppHandle, String>>();
    let tx_in_setup = ready_tx.clone();
    let title = title.to_string();
    let page = Arc::new(Mutex::new(start_page.to_string()));
    let page_in_setup = page.clone();
    let shared_in_thread = shared.clone();
    let update_shared = shared.clone();
    let close_shared = shared.clone();
    let build_title = title.clone();

    let spawned = std::thread::Builder::new()
        .name(String::from("ph-ui-window"))
        .spawn(move || {
            let result = tauri::Builder::default()
                .manage(shared_in_thread)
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
                ])
                // **必须调**：tao 默认拒绝在主线程之外创建事件循环。
                .any_thread()
                .setup(move |app| {
                    let start_page = page_in_setup
                        .lock()
                        .unwrap_or_else(|error| error.into_inner())
                        .clone();
                    match build_main_window(
                        app.handle(),
                        &build_title,
                        visible,
                        &start_page,
                        update_shared.clone(),
                    ) {
                        Ok(_) => {
                            build_peek_window(app.handle());
                            let _ = tx_in_setup.send(Ok(app.handle().clone()));
                            Ok(())
                        }
                        Err(message) => {
                            let _ = tx_in_setup.send(Err(message.clone()));
                            Err(message.into())
                        }
                    }
                })
                // 关闭 = 销毁窗口或退出程序，由设置决定；退出先让前端确认。
                .on_window_event(move |window, event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        match close_action(&close_shared.prefs_snapshot().close_behavior) {
                            CloseAction::ConfirmExit => {
                                logging::note(
                                    ph_core::LOG_FILE_NAME,
                                    "窗口",
                                    "关闭请求：退出程序，等待界面确认",
                                );
                                let _ = window.app_handle().emit("powerhub:close-exit", ());
                            }
                            CloseAction::Destroy => {
                                // 真销毁：WebView2 进程随之退出，常驻内存回到纯后端那一档。
                                match window.destroy() {
                                    Ok(()) => logging::note(
                                        ph_core::LOG_FILE_NAME,
                                        "窗口",
                                        "窗口已销毁，网页内核已退出（点托盘图标重建；退出请用托盘菜单）",
                                    ),
                                    Err(error) => logging::note(
                                        ph_core::LOG_FILE_NAME,
                                        "窗口",
                                        &format!("窗口销毁失败：{error}"),
                                    ),
                                }
                            }
                        }
                    }
                })
                .build(tauri::generate_context!());

            match result {
                Ok(app) => app.run(|_app, event| {
                    // 主窗口销毁后可能一个窗口都不剩；托盘还在，不能让事件循环顺带退出。
                    if let RunEvent::ExitRequested { api, .. } = event {
                        api.prevent_exit();
                    }
                }),
                Err(error) => {
                    let _ = ready_tx.send(Err(format!("窗口线程退出：{error}")));
                }
            }
        });

    if let Err(error) = spawned {
        return Err(format!("窗口线程创建失败：{error}"));
    }

    match ready_rx.recv_timeout(READY_TIMEOUT) {
        Ok(Ok(app)) => Ok(Window {
            app,
            title,
            page,
            shared,
        }),
        Ok(Err(message)) => Err(message),
        Err(_) => Err(String::from("窗口 30 秒内没有就绪")),
    }
}

/// 关窗时该做什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CloseAction {
    /// 销毁窗口与网页内核，只留托盘。
    Destroy,
    /// 让界面先弹确认，确认后退出整个程序。
    ConfirmExit,
}

/// 按偏好决定关窗动作；非法值一律按「销毁到托盘」处理（与默认值一致）。
fn close_action(behavior: &str) -> CloseAction {
    if behavior == ph_core::prefs::CLOSE_EXIT {
        CloseAction::ConfirmExit
    } else {
        CloseAction::Destroy
    }
}

/// 重建窗口时要用哪一页：明确要求优先，否则回到上次的页面。
fn resolve_page(requested: Option<&str>, last: &str) -> String {
    match requested {
        Some(page) if !page.is_empty() => page.to_string(),
        _ => last.to_string(),
    }
}

/// 建主窗口并挂上「获得焦点就静默检查更新」。首次启动与按需重建都走这里。
fn build_main_window(
    app: &AppHandle,
    title: &str,
    visible: bool,
    start_page: &str,
    shared: Arc<Shared>,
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
    .title(title)
    .initialization_script(script)
    .inner_size(880.0, 620.0)
    .min_inner_size(720.0, 520.0)
    .center()
    .decorations(false)
    .visible(visible)
    .build()
    .map_err(|error| format!("窗口创建失败：{error}"))?;

    if visible {
        let _ = window.set_focus();
    }
    let handle = app.clone();
    let shared_for_focus = shared.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Focused(true)) {
            check_update_quietly(handle.clone(), shared_for_focus.clone());
        }
    });
    check_update_quietly(app.clone(), shared);
    Ok(window)
}

/// 后台检查更新。窗口打开/获得焦点时调用，失败不会弹任何东西。
fn check_update_quietly(app: AppHandle, shared: Arc<Shared>) {
    std::thread::spawn(move || {
        let _ = shared.update.check(false);
        // 后台检查完成后把新状态送给前端；失败时 manager 保留旧状态。
        let _ = app.emit("powerhub:state", shared.state());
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

impl Window {
    /// 在光标旁弹出某台设备的卡片（托盘单击动作）。
    ///
    /// 定位全部交给主线程：窗口句柄、显示器可用区都只在那个线程上安全。
    pub fn show_peek(&self, device_id: &str) {
        self.shared.set_peek_target(device_id);
        let device = device_id.to_string();
        let app = self.app.clone();
        let inner = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(window) = inner.get_webview_window(PEEK_LABEL) else {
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

    /// 把窗口叫到前面；已被销毁就按需重建，再显示。
    pub fn show(&self) {
        self.ensure_window(None);
    }

    /// 显示窗口并切到指定页面（托盘菜单用）。窗口已销毁时直接以该页重建。
    pub fn show_page(&self, page: &str) {
        {
            let mut last = self
                .page
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            *last = page.to_string();
        }
        self.ensure_window(Some(page.to_string()));
    }

    /// 确保窗口存在并显示。`page` 为 `None` 表示保持上次页面。
    ///
    /// 关窗时窗口连同 WebView 一起销毁，所以「打开软件界面」必须先判断重建：
    /// 这一步必须回到 Tauri 的事件线程上做，不能在宿主消息线程里直接建窗。
    fn ensure_window(&self, page: Option<String>) {
        let app = self.app.clone();
        let inner = app.clone();
        let title = self.title.clone();
        let shared = self.shared.clone();
        let last = self.page.clone();
        let requested = page.clone();
        let _ = app.run_on_main_thread(move || {
            let target = {
                let last = last.lock().unwrap_or_else(|error| error.into_inner());
                resolve_page(requested.as_deref(), &last)
            };
            if let Some(window) = inner.get_webview_window(LABEL) {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
                if let Some(page) = requested {
                    let _ = inner.emit("powerhub:page", page);
                }
                return;
            }
            match build_main_window(&inner, &title, true, &target, shared) {
                Ok(window) => {
                    let _ = window.set_focus();
                    logging::note(
                        ph_core::LOG_FILE_NAME,
                        "窗口",
                        "窗口已按需重建（网页内核重新加载）",
                    );
                }
                Err(error) => logging::note(
                    ph_core::LOG_FILE_NAME,
                    "窗口",
                    &format!("窗口重建失败：{error}"),
                ),
            }
        });
    }

    /// 把最新状态推给前端。
    pub fn emit_state(&self, state: serde_json::Value) {
        let _ = self.app.emit("powerhub:state", state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_action_follows_the_preference() {
        assert_eq!(
            close_action(ph_core::prefs::CLOSE_HIDE),
            CloseAction::Destroy,
            "隐藏到托盘 = 销毁窗口省内存"
        );
        assert_eq!(
            close_action(ph_core::prefs::CLOSE_EXIT),
            CloseAction::ConfirmExit,
            "退出程序仍要先确认"
        );
        assert_eq!(
            close_action("bogus"),
            CloseAction::Destroy,
            "非法值按默认的「隐藏到托盘」处理，不能让关窗变成什么都不发生"
        );
    }

    #[test]
    fn rebuild_keeps_the_requested_page_or_the_last_one() {
        assert_eq!(resolve_page(Some("settings"), "devices"), "settings");
        assert_eq!(resolve_page(None, "settings"), "settings", "没指定就回到上次页面");
        assert_eq!(resolve_page(Some(""), "devices"), "devices", "空串不算指定");
    }
}
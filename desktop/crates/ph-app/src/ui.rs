//! Tauri 窗口与托盘。
//!
//! # 线程模型
//!
//! 主线程在跑 Win32 消息循环（第二实例激活、托盘菜单命令）。
//! Tauri 的事件循环会独占一条线程，所以这里**新开一条**：
//! 窗口与托盘都在那条线程上创建，主线程只通过 `AppHandle` 投递操作。
//!
//! # 托盘
//!
//! 每台可见设备一枚图标（与主界面同序），全部隐藏时留一枚灰色占位图标；
//! 左键单击切换主界面，右键菜单提供 显示 / 立即刷新 / 设置 / 退出。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use ph_shell::host;
use ph_shell::logging;

use crate::shared::Shared;
use crate::{
    CMD_QUIT, CMD_REFRESH, CMD_SETTINGS, CMD_SHOW_WINDOW, TRAY_MENU_QUIT, TRAY_MENU_REFRESH,
    TRAY_MENU_SETTINGS, TRAY_MENU_SHOW,
};

/// 窗口标签。只有一个窗口，标签写成常量避免前后端各写一份字符串。
const LABEL: &str = "main";

/// 等窗口建好的上限。超过就认定窗口起不来，主线程不能无限等。
const READY_TIMEOUT: Duration = Duration::from_secs(30);

/// 一枚托盘图标的完整渲染结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayItem {
    /// 设备 id；占位图标用 `placeholder`。
    pub id: String,
    /// 悬停提示。
    pub tooltip: String,
    /// RGBA8 像素。
    pub rgba: Vec<u8>,
    /// 边长。
    pub size: u32,
}

/// 交给 Tauri 托管的窗口与托盘状态。
#[derive(Clone)]
pub struct Window {
    app: AppHandle,
    /// 当前托盘图标 id（按显示顺序）。
    ids: Arc<Mutex<Vec<String>>>,
    /// 隐藏宿主窗口句柄（跨线程只传整数）。
    hwnd: isize,
}

/// 起窗口线程、建窗口与首批托盘图标，并等它就绪。
///
/// # Errors
///
/// 窗口建不出来（WebView2 缺失、资源损坏）、或 30 秒内没就绪。
pub fn open(
    hwnd: isize,
    title: &str,
    initial: Vec<TrayItem>,
    visible: bool,
    start_page: &str,
    shared: Arc<Shared>,
) -> Result<Window, String> {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<AppHandle, String>>();
    let tx_in_setup = ready_tx.clone();
    let title = title.to_string();
    let initial_script = format!(
        "window.__POWERHUB_START_PAGE__ = {};",
        serde_json::to_string(start_page).unwrap_or_else(|_| "\"devices\"".into())
    );
    let ids = Arc::new(Mutex::new(Vec::new()));
    let ids_in_setup = ids.clone();
    let update_shared = shared.clone();
    let close_shared = update_shared.clone();

    let spawned = std::thread::Builder::new()
        .name(String::from("ph-ui-window"))
        .spawn(move || {
            let setup_title = title;
            let startup_script = initial_script;
            let result = tauri::Builder::default()
                .plugin(tauri_plugin_notification::init())
                .manage(shared)
                .invoke_handler(tauri::generate_handler![
                    crate::commands::get_state,
                    crate::commands::update_pref,
                    crate::commands::set_device_enabled,
                    crate::commands::set_device_color,
                    crate::commands::set_device_style,
                    crate::commands::set_device_tray_visible,
                    crate::commands::move_device,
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
                    let built = WebviewWindowBuilder::new(
                        app,
                        LABEL,
                        WebviewUrl::App(String::from("index.html").into()),
                    )
                    .title(&setup_title)
                    .initialization_script(startup_script)
                    .inner_size(880.0, 620.0)
                    .min_inner_size(720.0, 520.0)
                    .center()
                    .decorations(false)
                    .visible(visible)
                    .build();
                    match built {
                        Ok(window) => {
                            if visible {
                                let _ = window.set_focus();
                            }
                            let shared_for_focus = update_shared.clone();
                            let handle_for_focus = app.handle().clone();
                            window.on_window_event(move |event| {
                                if matches!(event, WindowEvent::Focused(true)) {
                                    check_update_quietly(
                                        handle_for_focus.clone(),
                                        shared_for_focus.clone(),
                                    );
                                }
                            });
                            check_update_quietly(app.handle().clone(), update_shared.clone());
                            apply_trays(app.handle(), &ids_in_setup, &initial, hwnd);
                            let _ = tx_in_setup.send(Ok(app.handle().clone()));
                            Ok(())
                        }
                        Err(error) => {
                            let message = format!("窗口创建失败：{error}");
                            let _ = tx_in_setup.send(Err(message.clone()));
                            Err(message.into())
                        }
                    }
                })
                // 关闭 = 隐藏到托盘或退出程序，由设置决定；退出先让前端确认。
                .on_window_event(move |window, event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        if close_shared.prefs_snapshot().close_behavior
                            == ph_core::prefs::CLOSE_EXIT
                        {
                            logging::note(
                                ph_core::LOG_FILE_NAME,
                                "窗口",
                                "关闭请求：退出程序，等待界面确认",
                            );
                            let _ = window.app_handle().emit("powerhub:close-exit", ());
                        } else {
                            let _ = window.hide();
                            logging::note(
                                ph_core::LOG_FILE_NAME,
                                "窗口",
                                "窗口已关闭，隐藏到托盘（退出请用托盘菜单）",
                            );
                        }
                    }
                })
                .run(tauri::generate_context!());

            if let Err(error) = result {
                let _ = ready_tx.send(Err(format!("窗口线程退出：{error}")));
            }
        });

    if let Err(error) = spawned {
        return Err(format!("窗口线程创建失败：{error}"));
    }

    match ready_rx.recv_timeout(READY_TIMEOUT) {
        Ok(Ok(app)) => Ok(Window { app, ids, hwnd }),
        Ok(Err(message)) => Err(message),
        Err(_) => Err(String::from("窗口 30 秒内没有就绪")),
    }
}

/// 后台检查更新。窗口打开/获得焦点时调用，失败不会弹任何东西。
fn check_update_quietly(app: AppHandle, shared: Arc<Shared>) {
    std::thread::spawn(move || {
        let _ = shared.update.check(false);
        // 后台检查完成后把新状态送给前端；失败时 manager 保留旧状态。
        let _ = app.emit("powerhub:state", shared.state());
    });
}

impl Window {
    /// 把窗口叫到前面（已隐藏则先显示）。
    pub fn show(&self) {
        let app = self.app.clone();
        let inner = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(window) = inner.get_webview_window(LABEL) {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        });
    }

    /// 显示窗口并切到指定页面（托盘菜单用）。
    pub fn show_page(&self, page: &str) {
        self.show();
        let _ = self.app.emit("powerhub:page", page.to_string());
    }

    /// 按顺序刷新托盘图标（多余图标会被移除）。
    pub fn update_trays(&self, items: Vec<TrayItem>) {
        let app = self.app.clone();
        let inner = app.clone();
        let ids = self.ids.clone();
        let hwnd = self.hwnd;
        let _ = inner.run_on_main_thread(move || {
            apply_trays(&app, &ids, &items, hwnd);
        });
    }

    /// 把最新状态推给前端。
    pub fn emit_state(&self, state: serde_json::Value) {
        let _ = self.app.emit("powerhub:state", state);
    }

    /// 弹一条系统通知；失败只写日志，不影响下一轮扫描。
    pub fn notify(&self, title: &str, message: &str) {
        let app = self.app.clone();
        let inner = app.clone();
        let title = title.to_string();
        let message = message.to_string();
        let _ = inner.run_on_main_thread(move || {
            if let Err(error) = app
                .notification()
                .builder()
                .title(&title)
                .body(&message)
                .show()
            {
                logging::note(
                    ph_core::LOG_FILE_NAME,
                    "提醒",
                    &format!("气泡提示失败：{error}"),
                );
            }
        });
    }
}

/// 同步托盘与目标序列：先删多余的，再补新的，最后更新提示与图标。
fn apply_trays(app: &AppHandle, ids: &Arc<Mutex<Vec<String>>>, items: &[TrayItem], hwnd: isize) {
    let wanted: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    let previous: Vec<String> = {
        let guard = ids.lock().unwrap_or_else(|error| error.into_inner());
        guard.clone()
    };
    for id in previous {
        if !wanted.contains(&id) {
            app.remove_tray_by_id(&id);
        }
    }

    for item in items {
        let image = Image::new_owned(item.rgba.clone(), item.size, item.size);
        match app.tray_by_id(&item.id) {
            Some(tray) => {
                let _ = tray.set_icon(Some(image));
                let _ = tray.set_tooltip(Some(item.tooltip.as_str()));
            }
            None => {
                let menu = match build_menu(app) {
                    Ok(menu) => menu,
                    Err(error) => {
                        logging::note(
                            ph_core::LOG_FILE_NAME,
                            "托盘",
                            &format!("菜单创建失败：{error}"),
                        );
                        continue;
                    }
                };
                let built = TrayIconBuilder::with_id(item.id.clone())
                    .icon(image)
                    .tooltip(item.tooltip.as_str())
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(move |_app, event| {
                        let command = match event.id().as_ref() {
                            TRAY_MENU_SHOW => CMD_SHOW_WINDOW,
                            TRAY_MENU_REFRESH => CMD_REFRESH,
                            TRAY_MENU_SETTINGS => CMD_SETTINGS,
                            TRAY_MENU_QUIT => CMD_QUIT,
                            _ => return,
                        };
                        host::post_command_raw(hwnd, command);
                    })
                    .on_tray_icon_event(move |_tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            host::post_command_raw(hwnd, CMD_SHOW_WINDOW);
                        }
                    })
                    .build(app);
                if let Err(error) = built {
                    logging::note(
                        ph_core::LOG_FILE_NAME,
                        "托盘",
                        &format!("图标创建失败：{error}"),
                    );
                }
            }
        }
    }

    let mut guard = ids.lock().unwrap_or_else(|error| error.into_inner());
    *guard = wanted;
    logging::note(
        ph_core::LOG_FILE_NAME,
        "托盘",
        &format!("托盘已更新：{} 枚", guard.len()),
    );
}

/// 构建右键菜单。
fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let show = MenuItem::with_id(app, TRAY_MENU_SHOW, "显示主界面", true, None::<&str>)?;
    let refresh = MenuItem::with_id(app, TRAY_MENU_REFRESH, "立即刷新", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, TRAY_MENU_SETTINGS, "设置…", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, TRAY_MENU_QUIT, "退出", true, None::<&str>)?;
    Menu::with_items(app, &[&show, &refresh, &settings, &separator, &quit])
}

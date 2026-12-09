//! Tauri 窗口的装配。
//!
//! # 为什么起在独立线程
//!
//! 主线程在跑 Win32 消息循环（第二实例激活、以后的托盘回调）。
//! Tauri 的事件循环会独占一条线程，所以这里**新开一条**：
//! 消息循环的既有行为一行不用改，窗口出问题也拖不垮主线程。
//!
//! # 骨架阶段的关闭行为
//!
//! 还没有托盘，点 × 就是退出：拦下关闭后向宿主窗口投递 `CMD_QUIT`，
//! 由消息循环正常收尾。G5 接入托盘后改成"关闭=隐藏"，退出只走托盘菜单。

use std::sync::mpsc;
use std::time::Duration;

use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use ph_shell::host;

/// 窗口标签。只有一个窗口，标签写成常量避免前后端各写一份字符串。
const LABEL: &str = "main";

/// 等窗口建好的上限。超过就认定窗口起不来，主线程不能无限等。
const READY_TIMEOUT: Duration = Duration::from_secs(30);

/// 交给 Tauri 托管的窗口。
pub struct Window {
    app: tauri::AppHandle,
}

/// 起窗口线程并等它把窗口建好。
///
/// `hwnd` 是隐藏宿主窗口的整数句柄（跨线程只能传 `isize`）：
/// 用户点关闭时，窗口线程通过它让主线程退出。
///
/// # Errors
///
/// 窗口建不出来（WebView2 缺失、资源损坏）、或 30 秒内没就绪。
pub fn open(hwnd: isize, title: &str) -> Result<Window, String> {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<tauri::AppHandle, String>>();
    let tx_in_setup = ready_tx.clone();
    let title = title.to_string();

    let spawned = std::thread::Builder::new()
        .name(String::from("ph-ui-window"))
        .spawn(move || {
            let setup_title = title;
            let result = tauri::Builder::default()
                // **必须调**：tao 默认拒绝在主线程之外创建事件循环，
                // 不调就是窗口线程 panic、release 下 `panic=abort` 直接把进程带走。
                .any_thread()
                .setup(move |app| {
                    let built = WebviewWindowBuilder::new(
                        app,
                        LABEL,
                        WebviewUrl::App(String::from("index.html").into()),
                    )
                    .title(&setup_title)
                    .inner_size(760.0, 560.0)
                    .min_inner_size(560.0, 420.0)
                    .center()
                    .visible(true)
                    .build();
                    match built {
                        Ok(window) => {
                            let _ = window.set_focus();
                            let _ = tx_in_setup.send(Ok(app.handle().clone()));
                            Ok(())
                        }
                        Err(e) => {
                            let message = format!("窗口创建失败：{e}");
                            let _ = tx_in_setup.send(Err(message.clone()));
                            Err(message.into())
                        }
                    }
                })
                // 骨架阶段：关窗 = 退出。拦下默认关闭，把决定权交回主线程。
                .on_window_event(move |window, event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window.hide();
                        host::post_command_raw(hwnd, crate::CMD_QUIT);
                    }
                })
                .run(tauri::generate_context!());

            // 事件循环结束（正常退出或启动失败）。没发过就绪信号的话补一个，
            // 否则主线程会干等到超时。
            if let Err(e) = result {
                let _ = ready_tx.send(Err(format!("窗口线程退出：{e}")));
            }
        });

    if let Err(e) = spawned {
        return Err(format!("窗口线程创建失败：{e}"));
    }

    match ready_rx.recv_timeout(READY_TIMEOUT) {
        Ok(Ok(app)) => Ok(Window { app }),
        Ok(Err(message)) => Err(message),
        Err(_) => Err(String::from("窗口 30 秒内没有就绪")),
    }
}

impl Window {
    /// 把窗口叫到前面（已隐藏则先显示）。重复调用无副作用。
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
}

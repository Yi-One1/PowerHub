//! 前端可调用的 Tauri 命令：读写设置、设备开关与刷新。

use std::sync::{Arc, Once};

use serde_json::Value;
use tauri::State;

use crate::shared::Shared;

/// 取当前界面状态。
#[tauri::command]
pub fn get_state(shared: State<'_, Arc<Shared>>) -> Value {
    static FIRST_CALL: Once = Once::new();
    FIRST_CALL.call_once(|| {
        ph_shell::logging::note(
            ph_core::LOG_FILE_NAME,
            "界面",
            "前端已连接并读取状态",
        );
    });
    shared.state()
}

/// 修改一个偏好项。
#[tauri::command]
pub fn update_pref(
    key: String,
    value: Value,
    shared: State<'_, Arc<Shared>>,
) -> Result<Value, String> {
    shared.apply_pref(&key, &value)?;
    shared.trigger_refresh();
    Ok(shared.state())
}

/// 启用 / 停用设备。
#[tauri::command]
pub fn set_device_enabled(
    id: String,
    enabled: bool,
    shared: State<'_, Arc<Shared>>,
) -> Result<Value, String> {
    shared.set_device_enabled(&id, enabled)?;
    shared.trigger_refresh();
    Ok(shared.state())
}

/// 设置单台设备的颜色。
#[tauri::command]
pub fn set_device_color(
    id: String,
    color: String,
    shared: State<'_, Arc<Shared>>,
) -> Result<Value, String> {
    shared.set_device_color(&id, &color)?;
    shared.trigger_refresh();
    Ok(shared.state())
}

/// 设置单台设备的样式。
#[tauri::command]
pub fn set_device_style(
    id: String,
    style: String,
    shared: State<'_, Arc<Shared>>,
) -> Result<Value, String> {
    shared.set_device_style(&id, &style)?;
    shared.trigger_refresh();
    Ok(shared.state())
}

/// 设置设备是否在托盘显示。
#[tauri::command]
pub fn set_device_tray_visible(
    id: String,
    visible: bool,
    shared: State<'_, Arc<Shared>>,
) -> Result<Value, String> {
    shared.set_device_tray_visible(&id, visible)?;
    shared.trigger_refresh();
    Ok(shared.state())
}

/// 调整设备顺序（`delta` = -1 上移，1 下移）。
#[tauri::command]
pub fn move_device(
    id: String,
    delta: i32,
    shared: State<'_, Arc<Shared>>,
) -> Result<Value, String> {
    shared.move_device(&id, delta)?;
    shared.trigger_refresh();
    Ok(shared.state())
}

/// 立即刷新。
#[tauri::command]
pub fn refresh_now(shared: State<'_, Arc<Shared>>) {
    shared.trigger_refresh();
}

/// 开启 / 关闭开机自启。
#[tauri::command]
pub fn set_autostart(enabled: bool, shared: State<'_, Arc<Shared>>) -> Result<Value, String> {
    shared.set_autostart(enabled)?;
    Ok(shared.state())
}

/// 恢复某一节的默认值。
#[tauri::command]
pub fn reset_section(section: String, shared: State<'_, Arc<Shared>>) -> Result<Value, String> {
    shared.reset_section(&section)?;
    shared.trigger_refresh();
    Ok(shared.state())
}

/// 检查更新。`force=true` 绕过 10 分钟节流（用户主动点「检查」）。
#[tauri::command]
pub async fn check_update(
    force: bool,
    shared: State<'_, Arc<Shared>>,
) -> Result<Value, String> {
    let shared = shared.inner().clone();
    let info = tauri::async_runtime::spawn_blocking(move || shared.update.check(force))
        .await
        .map_err(|error| format!("检查更新线程失败：{error}"))?;
    serde_json::to_value(info)
        .map_err(|error| format!("更新状态序列化失败：{error}"))
}

/// 执行更新：安装版下载并拉起更新助手，便携版打开对应发布页。
#[tauri::command]
pub async fn apply_update(
    app: tauri::AppHandle,
    shared: State<'_, Arc<Shared>>,
) -> Result<String, String> {
    let shared = shared.inner().clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || shared.update.apply())
        .await
        .map_err(|error| format!("更新线程失败：{error}"))??;
    match outcome {
        crate::update::ApplyOutcome::Started => {
            // 先让命令把结果送回前端，再退出主进程；助手会等它退出后安装。
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(600));
                app.exit(0);
            });
            Ok(String::from("started"))
        }
        crate::update::ApplyOutcome::PageOpened => Ok(String::from("page-opened")),
    }
}

/// 打开更新发布页。只允许本产品的 GitHub 地址，避免把任意 URL 交给 `cmd start`。
#[tauri::command]
pub fn open_update_page(url: Option<String>) -> Result<(), String> {
    let page = url.unwrap_or_else(|| crate::update::RELEASE_PAGE.to_string());
    if page != crate::update::RELEASE_PAGE
        && !page.starts_with("https://github.com/Yi-One1/PowerHub/releases/")
    {
        return Err(String::from("不是本产品的发布页"));
    }
    crate::update::open_release_page(&page)
}

/// 用户确认后退出程序（关闭窗口设置为「退出程序」时使用）。
#[tauri::command]
pub fn quit_app(app: tauri::AppHandle) {
    ph_shell::logging::note(ph_core::LOG_FILE_NAME, "退出", "用户确认退出程序");
    app.exit(0);
}

/// 在资源管理器里打开数据目录。
#[tauri::command]
pub fn open_data_dir(shared: State<'_, Arc<Shared>>) -> Result<(), String> {
    std::process::Command::new("explorer")
        .arg(&shared.data_dir)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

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

/// 在资源管理器里打开数据目录。
#[tauri::command]
pub fn open_data_dir(shared: State<'_, Arc<Shared>>) -> Result<(), String> {
    std::process::Command::new("explorer")
        .arg(&shared.data_dir)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

//! 前端可调用的 Tauri 命令。
//!
//! 界面进程里**没有**配置文件、没有设备清单、没有更新器：这些都在主进程。
//! 所以这里几乎全部是「转发一条命令，把结果或错误原样回给前端」，
//! 只有少数纯窗口操作（标题栏明暗、打开发布页）留在本地。

use std::sync::Arc;

use serde_json::{json, Value};
use tauri::{Manager, State};

use crate::ui::Link;

/// 转发一条命令并取出它回的状态。
fn state_of(link: &Link, name: &str, args: Value) -> Result<Value, String> {
    link.invoke(name, args)?
        .ok_or_else(|| format!("{name} 没有返回状态"))
}

/// 取当前界面状态。
#[tauri::command]
pub fn get_state(link: State<'_, Arc<Link>>) -> Result<Value, String> {
    static FIRST_CALL: std::sync::Once = std::sync::Once::new();
    FIRST_CALL.call_once(|| {
        ph_shell::logging::note(ph_core::LOG_FILE_NAME, "界面", "前端已连接并读取状态");
    });
    state_of(&link, "get_state", json!({}))
}

/// 设备状态浮层用：整份状态 + 当前要显示的设备 id。
#[tauri::command]
pub fn peek_state(link: State<'_, Arc<Link>>) -> Result<Value, String> {
    let mut snapshot = state_of(&link, "get_state", json!({}))?;
    if let Value::Object(ref mut map) = snapshot {
        map.insert(
            "peek_id".into(),
            link.peek_id().map_or(Value::Null, Value::String),
        );
    }
    Ok(snapshot)
}

/// 修改一个偏好项。
#[tauri::command]
pub fn update_pref(
    link: State<'_, Arc<Link>>,
    key: String,
    value: Value,
) -> Result<Value, String> {
    state_of(&link, "update_pref", json!({ "key": key, "value": value }))
}

/// 同步原生标题栏明暗；界面每次换肤（含跟随系统变化）后调用。
///
/// 这是唯一必须留在界面进程的命令：动的是本进程的窗口。
#[tauri::command]
pub fn set_window_theme(window: tauri::Window, dark: bool) {
    if let Ok(hwnd) = window.hwnd() {
        ph_shell::chrome::set_dark_title_bar(hwnd.0 as isize, dark);
    }
}

/// 启用 / 停用设备。
#[tauri::command]
pub fn set_device_enabled(
    link: State<'_, Arc<Link>>,
    id: String,
    enabled: bool,
) -> Result<Value, String> {
    state_of(
        &link,
        "set_device_enabled",
        json!({ "id": id, "enabled": enabled }),
    )
}

/// 设置单台设备的颜色。
#[tauri::command]
pub fn set_device_color(
    link: State<'_, Arc<Link>>,
    id: String,
    color: String,
) -> Result<Value, String> {
    state_of(
        &link,
        "set_device_color",
        json!({ "id": id, "color": color }),
    )
}

/// 改设备显示名。
#[tauri::command]
pub fn rename_device(
    link: State<'_, Arc<Link>>,
    id: String,
    name: String,
) -> Result<Value, String> {
    state_of(&link, "rename_device", json!({ "id": id, "name": name }))
}

/// 设置单台设备的样式。
#[tauri::command]
pub fn set_device_style(
    link: State<'_, Arc<Link>>,
    id: String,
    style: String,
) -> Result<Value, String> {
    state_of(
        &link,
        "set_device_style",
        json!({ "id": id, "style": style }),
    )
}

/// 设置设备是否在托盘显示。
#[tauri::command]
pub fn set_device_tray_visible(
    link: State<'_, Arc<Link>>,
    id: String,
    visible: bool,
) -> Result<Value, String> {
    state_of(
        &link,
        "set_device_tray_visible",
        json!({ "id": id, "visible": visible }),
    )
}

/// 整份提交设备顺序（首页卡片拖动排序）。
#[tauri::command]
pub fn set_device_order(link: State<'_, Arc<Link>>, order: Vec<String>) -> Result<Value, String> {
    state_of(&link, "set_device_order", json!({ "order": order }))
}

/// 恢复单台设备的默认（弹窗底部按钮）。
#[tauri::command]
pub fn reset_device(link: State<'_, Arc<Link>>, id: String) -> Result<Value, String> {
    state_of(&link, "reset_device", json!({ "id": id }))
}

/// 立即刷新。
#[tauri::command]
pub fn refresh_now(link: State<'_, Arc<Link>>) -> Result<(), String> {
    link.invoke("refresh_now", json!({}))?;
    Ok(())
}

/// 开启 / 关闭开机自启。
#[tauri::command]
pub fn set_autostart(link: State<'_, Arc<Link>>, enabled: bool) -> Result<Value, String> {
    state_of(&link, "set_autostart", json!({ "enabled": enabled }))
}

/// 恢复某一节的默认值。
#[tauri::command]
pub fn reset_section(link: State<'_, Arc<Link>>, section: String) -> Result<Value, String> {
    state_of(&link, "reset_section", json!({ "section": section }))
}

/// 在资源管理器里打开数据目录。
#[tauri::command]
pub fn open_data_dir(link: State<'_, Arc<Link>>) -> Result<(), String> {
    link.invoke("open_data_dir", json!({}))?;
    Ok(())
}

/// 检查更新。`force=true` 绕过 10 分钟节流（用户主动点「检查」）。
///
/// 联网要时间，命令本身是 async：界面线程与轮询线程都不该被它占住。
#[tauri::command]
pub async fn check_update(link: State<'_, Arc<Link>>, force: bool) -> Result<Value, String> {
    let link = link.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        link.invoke("check_update", json!({ "force": force }))
    })
    .await
    .map_err(|error| format!("检查更新线程失败：{error}"))?
    .map(|value| value.unwrap_or(Value::Null))
}

/// 执行更新：安装版下载并拉起更新助手，便携版打开对应发布页。
#[tauri::command]
pub async fn apply_update(link: State<'_, Arc<Link>>) -> Result<String, String> {
    let link = link.inner().clone();
    let value = tauri::async_runtime::spawn_blocking(move || link.invoke("apply_update", json!({})))
        .await
        .map_err(|error| format!("更新线程失败：{error}"))??;
    Ok(value
        .and_then(|value| value.as_str().map(ToString::to_string))
        .unwrap_or_else(|| String::from("page-opened")))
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
///
/// 主进程收到后会结束整个程序；本进程随之退出，这里不自己先走，
/// 免得更新助手还没拿到「主进程已退出」的信号。
#[tauri::command]
pub fn quit_app(app: tauri::AppHandle, link: State<'_, Arc<Link>>) {
    ph_shell::logging::note(ph_core::LOG_FILE_NAME, "退出", "用户确认退出程序");
    let _ = link.invoke("quit_app", json!({}));
    app.exit(0);
}

/// 选择新的数据目录：目录在本进程挑（对话框得挂在本窗口上），
/// 校验、复制与落盘交给主进程。
///
/// 返回选中的路径；用户取消返回 `None`。
#[tauri::command]
pub fn choose_data_dir(
    app: tauri::AppHandle,
    link: State<'_, Arc<Link>>,
) -> Result<Option<String>, String> {
    let owner = app
        .get_webview_window("main")
        .and_then(|window| window.hwnd().ok())
        .map_or(0, |hwnd| hwnd.0 as isize);
    let Some(path) = ph_shell::folder_picker::pick_folder(owner) else {
        return Ok(None);
    };
    let value = link.invoke("choose_data_dir", json!({ "path": path }))?;
    Ok(value.and_then(|value| value.as_str().map(ToString::to_string)))
}

/// 删除外部覆盖文件，下次启动回到默认位置。
#[tauri::command]
pub fn reset_data_dir(link: State<'_, Arc<Link>>) -> Result<Value, String> {
    state_of(&link, "reset_data_dir", json!({}))
}

/// 清空当前日志与归档，只动缓存文件。
#[tauri::command]
pub fn clear_cache(link: State<'_, Arc<Link>>) -> Result<Value, String> {
    state_of(&link, "clear_cache", json!({}))
}

/// 上报当前页面（主进程记下来，下次新开界面就从这一页开始）。
#[tauri::command]
pub fn report_page(link: State<'_, Arc<Link>>, page: String) {
    link.report_page(&page);
}

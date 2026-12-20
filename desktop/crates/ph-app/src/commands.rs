//! 前端可调用的 Tauri 命令。
//!
//! 界面进程里**没有**配置文件、没有设备清单、没有更新器：这些都在主进程。
//! 所以这里几乎全部是「转发一条命令，把结果或错误原样回给前端」，
//! 只有少数纯窗口操作（标题栏明暗、窗口底色、打开发布页）与「画好了」回执留在本地。

use std::sync::Arc;

use serde_json::{json, Value};
use tauri::{Manager, State};

use crate::ui::Ui;

/// 转发一条命令并取出它回的状态。
fn state_of(ui: &Ui, name: &str, args: Value) -> Result<Value, String> {
    ui.link()
        .invoke(name, args)?
        .ok_or_else(|| format!("{name} 没有返回状态"))
}

/// 取当前界面状态。
#[tauri::command]
pub fn get_state(ui: State<'_, Arc<Ui>>) -> Result<Value, String> {
    static FIRST_CALL: std::sync::Once = std::sync::Once::new();
    FIRST_CALL.call_once(|| {
        ph_shell::logging::note(ph_core::LOG_FILE_NAME, "界面", "前端已连接并读取状态");
    });
    state_of(&ui, "get_state", json!({}))
}

/// 设备状态浮层用：整份状态 + 当前要显示的设备 id。
#[tauri::command]
pub fn peek_state(ui: State<'_, Arc<Ui>>) -> Result<Value, String> {
    let mut snapshot = state_of(&ui, "get_state", json!({}))?;
    if let Value::Object(ref mut map) = snapshot {
        map.insert(
            "peek_id".into(),
            ui.link().peek_id().map_or(Value::Null, Value::String),
        );
    }
    Ok(snapshot)
}

/// 主窗口首帧画好了：该显示就显示，并告诉主进程可以补发待弹的卡片了。
///
/// 必须在页面真正渲染之后调用——先显示再加载，用户会先看到一块白底。
#[tauri::command]
pub fn ui_ready(app: tauri::AppHandle, ui: State<'_, Arc<Ui>>) {
    ui.link().announce_ready();
    ui.main_ready(&app);
}

/// 设备卡片页面加载完了：现在发 `powerhub:peek` 不会再丢。
#[tauri::command]
pub fn peek_loaded(app: tauri::AppHandle, ui: State<'_, Arc<Ui>>) {
    ui.peek_loaded(&app);
}

/// 设备卡片画好了：按点击锚点定位并显示。渲染完才调，所以不会露出上一台的内容。
#[tauri::command]
pub fn peek_ready(app: tauri::AppHandle, ui: State<'_, Arc<Ui>>) {
    ui.card_ready(&app);
}

/// 修改一个偏好项。
#[tauri::command]
pub fn update_pref(
    ui: State<'_, Arc<Ui>>,
    key: String,
    value: Value,
) -> Result<Value, String> {
    state_of(&ui, "update_pref", json!({ "key": key, "value": value }))
}

/// 同步原生窗口外观：标题栏明暗（无边框窗口只剩边框）+ 窗口/网页底色。
///
/// 底色必须跟着页面走：系统默认是白的，换主题、窗口重绘时那一瞬间就会闪白。
/// 透明浮层没有底色，前端传 `None`。
#[tauri::command]
pub fn set_window_theme(window: tauri::WebviewWindow, dark: bool, background: Option<String>) {
    if let Ok(hwnd) = window.hwnd() {
        ph_shell::chrome::set_dark_title_bar(hwnd.0 as isize, dark);
    }
    if let Some(color) = background.as_deref().and_then(color_of) {
        let _ = window.set_background_color(Some(color));
    }
}

/// `#rrggbb` → 窗口底色；写法不认识就当作没传。
fn color_of(text: &str) -> Option<tauri::window::Color> {
    let hex = text.trim().strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some(tauri::window::Color(
        ((value >> 16) & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        (value & 0xFF) as u8,
        255,
    ))
}

/// 启用 / 停用设备。
#[tauri::command]
pub fn set_device_enabled(
    ui: State<'_, Arc<Ui>>,
    id: String,
    enabled: bool,
) -> Result<Value, String> {
    state_of(
        &ui,
        "set_device_enabled",
        json!({ "id": id, "enabled": enabled }),
    )
}

/// 设置单台设备的颜色。
#[tauri::command]
pub fn set_device_color(
    ui: State<'_, Arc<Ui>>,
    id: String,
    color: String,
) -> Result<Value, String> {
    state_of(
        &ui,
        "set_device_color",
        json!({ "id": id, "color": color }),
    )
}

/// 改设备显示名。
#[tauri::command]
pub fn rename_device(
    ui: State<'_, Arc<Ui>>,
    id: String,
    name: String,
) -> Result<Value, String> {
    state_of(&ui, "rename_device", json!({ "id": id, "name": name }))
}

/// 设置单台设备的样式。
#[tauri::command]
pub fn set_device_style(
    ui: State<'_, Arc<Ui>>,
    id: String,
    style: String,
) -> Result<Value, String> {
    state_of(
        &ui,
        "set_device_style",
        json!({ "id": id, "style": style }),
    )
}

/// 设置设备是否在托盘显示。
#[tauri::command]
pub fn set_device_tray_visible(
    ui: State<'_, Arc<Ui>>,
    id: String,
    visible: bool,
) -> Result<Value, String> {
    state_of(
        &ui,
        "set_device_tray_visible",
        json!({ "id": id, "visible": visible }),
    )
}

/// 整份提交设备顺序（首页卡片拖动排序）。
#[tauri::command]
pub fn set_device_order(ui: State<'_, Arc<Ui>>, order: Vec<String>) -> Result<Value, String> {
    state_of(&ui, "set_device_order", json!({ "order": order }))
}

/// 恢复单台设备的默认（弹窗底部按钮）。
#[tauri::command]
pub fn reset_device(ui: State<'_, Arc<Ui>>, id: String) -> Result<Value, String> {
    state_of(&ui, "reset_device", json!({ "id": id }))
}

/// 刷新。
#[tauri::command]
pub fn refresh_now(ui: State<'_, Arc<Ui>>) -> Result<(), String> {
    ui.link().invoke("refresh_now", json!({}))?;
    Ok(())
}

/// 开启 / 关闭开机自启。
#[tauri::command]
pub fn set_autostart(ui: State<'_, Arc<Ui>>, enabled: bool) -> Result<Value, String> {
    state_of(&ui, "set_autostart", json!({ "enabled": enabled }))
}

/// 恢复某一节的默认值。
#[tauri::command]
pub fn reset_section(ui: State<'_, Arc<Ui>>, section: String) -> Result<Value, String> {
    state_of(&ui, "reset_section", json!({ "section": section }))
}

/// 在资源管理器里打开数据目录。
#[tauri::command]
pub fn open_data_dir(ui: State<'_, Arc<Ui>>) -> Result<(), String> {
    ui.link().invoke("open_data_dir", json!({}))?;
    Ok(())
}

/// 检查更新。`force=true` 绕过 10 分钟节流（用户主动点「检查」）。
///
/// 联网要时间，命令本身是 async：界面线程与轮询线程都不该被它占住。
#[tauri::command]
pub async fn check_update(ui: State<'_, Arc<Ui>>, force: bool) -> Result<Value, String> {
    let ui = ui.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        ui.link()
            .invoke("check_update", json!({ "force": force }))
    })
    .await
    .map_err(|error| format!("检查更新线程失败：{error}"))?
    .map(|value| value.unwrap_or(Value::Null))
}

/// 执行更新：安装版下载并拉起更新助手，便携版打开对应发布页。
#[tauri::command]
pub async fn apply_update(ui: State<'_, Arc<Ui>>) -> Result<String, String> {
    let ui = ui.inner().clone();
    let value = tauri::async_runtime::spawn_blocking(move || {
        ui.link().invoke("apply_update", json!({}))
    })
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
    crate::update::open_in_browser(&page)
}

/// 打开关于页里的产品网页：`repo` 仓库主页、`issues` 问题反馈。
/// 只认这两个固定值，不接受任意 URL，避免把任意地址交给 `cmd start`。
#[tauri::command]
pub fn open_about_page(page: String) -> Result<(), String> {
    crate::update::open_in_browser(about_page_url(&page)?)
}

/// 关于页两个固定外链：只认 `repo` / `issues`，其余拒绝。
fn about_page_url(page: &str) -> Result<&'static str, String> {
    match page {
        "repo" => Ok(ph_core::REPO_URL),
        "issues" => Ok(ph_core::ISSUES_URL),
        _ => Err(String::from("未知页面")),
    }
}

/// 用户确认后退出程序（关闭窗口设置为「退出程序」时使用）。
///
/// 主进程收到后会结束整个程序；本进程随之退出，这里不自己先走，
/// 免得更新助手还没拿到「主进程已退出」的信号。
#[tauri::command]
pub fn quit_app(app: tauri::AppHandle, ui: State<'_, Arc<Ui>>) {
    ph_shell::logging::note(ph_core::LOG_FILE_NAME, "退出", "用户确认退出程序");
    let _ = ui.link().invoke("quit_app", json!({}));
    app.exit(0);
}

/// 选择新的数据目录：目录在本进程挑（对话框得挂在本窗口上），
/// 校验、复制与落盘交给主进程。
///
/// 返回选中的路径；用户取消返回 `None`。
#[tauri::command]
pub fn choose_data_dir(
    app: tauri::AppHandle,
    ui: State<'_, Arc<Ui>>,
) -> Result<Option<String>, String> {
    let owner = app
        .get_webview_window("main")
        .and_then(|window| window.hwnd().ok())
        .map_or(0, |hwnd| hwnd.0 as isize);
    let Some(path) = ph_shell::folder_picker::pick_folder(owner) else {
        return Ok(None);
    };
    let value = ui
        .link()
        .invoke("choose_data_dir", json!({ "path": path }))?;
    Ok(value.and_then(|value| value.as_str().map(ToString::to_string)))
}

/// 删除外部覆盖文件，下次启动回到默认位置。
#[tauri::command]
pub fn reset_data_dir(ui: State<'_, Arc<Ui>>) -> Result<Value, String> {
    state_of(&ui, "reset_data_dir", json!({}))
}

/// 清空当前日志与归档，只动缓存文件。
#[tauri::command]
pub fn clear_cache(ui: State<'_, Arc<Ui>>) -> Result<Value, String> {
    state_of(&ui, "clear_cache", json!({}))
}

/// 上报当前页面（主进程记下来，下次新开界面就从这一页开始）。
#[tauri::command]
pub fn report_page(ui: State<'_, Arc<Ui>>, page: String) {
    ui.link().report_page(&page);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 窗口底色只认 `#rrggbb`，其余写法当作没传（透明浮层就是这样）。
    #[test]
    fn window_background_parses_hex_only() {
        let color = color_of(" #101418 ").expect("带空格也要认");
        assert_eq!((color.0, color.1, color.2, color.3), (0x10, 0x14, 0x18, 255));
        assert!(color_of("#fff").is_none());
        assert!(color_of("rgb(1,2,3)").is_none());
        assert!(color_of("").is_none());
    }

    /// 关于页外链只认两个固定页面，任意 URL 或未知页面一律拒绝。
    #[test]
    fn about_page_urls_are_fixed_and_unknown_pages_are_rejected() {
        assert_eq!(about_page_url("repo").unwrap(), ph_core::REPO_URL);
        assert_eq!(about_page_url("issues").unwrap(), ph_core::ISSUES_URL);
        assert!(about_page_url("https://example.com").is_err());
        assert!(about_page_url("").is_err());
    }
}

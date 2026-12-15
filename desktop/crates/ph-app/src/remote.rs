//! 界面进程转来的命令在这里落地。
//!
//! 界面进程只认「名字 + 参数」（与旧前端的 `invoke` 完全一致），
//! 真正的读写都在主进程：设备清单、偏好、开机自启、数据目录、更新检查。
//! 这样界面进程退出时不会有半个事务卡在配置文件上，常驻那份状态也永远是唯一一份。

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use ph_shell::{host, logging};

use crate::shared::Shared;
use crate::update::ApplyOutcome;
use crate::CMD_QUIT;

/// 执行一条命令；成功时返回要回给界面的值。
///
/// # Errors
///
/// 参数缺失、校验不通过或写盘失败。
pub fn dispatch(
    shared: &Shared,
    hwnd: isize,
    name: &str,
    args: &Value,
) -> Result<Option<Value>, String> {
    match name {
        // 取状态：界面每次读数都要最新的一份，不走轮询缓存。
        "get_state" => Ok(Some(shared.state())),

        "update_pref" => {
            let key = text(args, "key")?;
            let value = args.get("value").cloned().unwrap_or(Value::Null);
            shared.apply_pref(&key, &value)?;
            shared.trigger_refresh();
            Ok(Some(shared.state()))
        }

        "set_device_enabled" => {
            let id = text(args, "id")?;
            let enabled = flag(args, "enabled")?;
            shared.set_device_enabled(&id, enabled)?;
            shared.trigger_refresh();
            Ok(Some(shared.state()))
        }

        "set_device_color" => {
            let id = text(args, "id")?;
            let color = text(args, "color")?;
            shared.set_device_color(&id, &color)?;
            shared.trigger_refresh();
            Ok(Some(shared.state()))
        }

        "rename_device" => {
            let id = text(args, "id")?;
            let device_name = text(args, "name")?;
            shared.rename_device(&id, &device_name)?;
            shared.trigger_refresh();
            Ok(Some(shared.state()))
        }

        "set_device_style" => {
            let id = text(args, "id")?;
            let style = text(args, "style")?;
            shared.set_device_style(&id, &style)?;
            shared.trigger_refresh();
            Ok(Some(shared.state()))
        }

        "set_device_tray_visible" => {
            let id = text(args, "id")?;
            let visible = flag(args, "visible")?;
            shared.set_device_tray_visible(&id, visible)?;
            shared.trigger_refresh();
            Ok(Some(shared.state()))
        }

        "set_device_order" => {
            let order = list(args, "order")?;
            shared.set_device_order(order)?;
            shared.trigger_refresh();
            Ok(Some(shared.state()))
        }

        "reset_device" => {
            let id = text(args, "id")?;
            shared.reset_device(&id)?;
            shared.trigger_refresh();
            Ok(Some(shared.state()))
        }

        "refresh_now" => {
            shared.trigger_refresh();
            note("刷新", "收到手动刷新命令");
            Ok(None)
        }

        "set_autostart" => {
            let enabled = flag(args, "enabled")?;
            shared.set_autostart(enabled)?;
            Ok(Some(shared.state()))
        }

        "reset_section" => {
            let section = text(args, "section")?;
            shared.reset_section(&section)?;
            shared.trigger_refresh();
            Ok(Some(shared.state()))
        }

        "choose_data_dir" => choose_data_dir(shared, args).map(Some),

        "reset_data_dir" => {
            if !ph_core::paths::clear_pointer(&ph_core::paths::pointer_file()) {
                return Err(String::from("删除数据目录覆盖文件失败"));
            }
            note("数据", "数据目录覆盖已删除，重启后回到默认位置");
            Ok(Some(shared.state()))
        }

        "clear_cache" => {
            let freed = logging::clear_cache(Path::new(&shared.data_dir), ph_core::LOG_FILE_NAME)
                .map_err(|error| format!("清空缓存失败：{error}"))?;
            note("缓存", &format!("已清空 {freed} 字节日志缓存"));
            Ok(Some(shared.state()))
        }

        "open_data_dir" => {
            std::process::Command::new("explorer")
                .arg(&shared.data_dir)
                .spawn()
                .map_err(|error| error.to_string())?;
            Ok(None)
        }

        "check_update" => {
            let force = args.get("force").and_then(Value::as_bool).unwrap_or(false);
            let info = shared.update.check(force);
            let value = serde_json::to_value(info)
                .map_err(|error| format!("更新状态序列化失败：{error}"))?;
            Ok(Some(value))
        }

        "apply_update" => match shared.update.apply()? {
            ApplyOutcome::Started => {
                // 更新助手会等主进程退出后替换文件：回复先发出去，再让主进程收尾。
                note("更新", "已拉起更新助手，主进程准备退出");
                host::post_command_raw(hwnd, CMD_QUIT);
                Ok(Some(json!("started")))
            }
            ApplyOutcome::PageOpened => Ok(Some(json!("page-opened"))),
        },

        "quit_app" => {
            note("退出", "界面确认退出程序");
            host::post_command_raw(hwnd, CMD_QUIT);
            Ok(None)
        }

        other => Err(format!("未知命令：{other}")),
    }
}

/// 慢命令：要联网或等文件，不能堵住管道上的读线程（轮询会跟着卡住）。
#[must_use]
pub fn is_slow(name: &str) -> bool {
    matches!(name, "check_update" | "apply_update")
}

/// 选数据目录：界面已经让用户挑好了路径，这里只做校验、迁移与落盘。
fn choose_data_dir(shared: &Shared, args: &Value) -> Result<Value, String> {
    let target = PathBuf::from(text(args, "path")?);
    apply_data_dir(shared, &target, &ph_core::paths::pointer_file())
}

/// 校验目录 → 复制现有配置 → 写指针。指针路径单独传，测试才不会改到真实配置。
fn apply_data_dir(shared: &Shared, target: &Path, pointer: &Path) -> Result<Value, String> {
    if !ph_core::paths::is_writable(target) {
        return Err(format!("这个目录不可写：{}", target.display()));
    }
    let copied =
        ph_core::paths::migrate_legacy_files(Path::new(&shared.data_dir), target, &ph_core::LEGACY_FILES);
    if !ph_core::paths::write_pointer(pointer, target) {
        return Err(String::from("写入数据目录覆盖文件失败"));
    }
    note(
        "数据",
        &format!(
            "数据目录更改为 {}（复制 {} 个配置文件），重启后生效",
            target.display(),
            copied.len()
        ),
    );
    Ok(json!(target.display().to_string()))
}

/// 取字符串参数。
fn text(args: &Value, key: &str) -> Result<String, String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .ok_or_else(|| format!("缺少参数：{key}"))
}

/// 取布尔参数。
fn flag(args: &Value, key: &str) -> Result<bool, String> {
    args.get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| format!("缺少参数：{key}"))
}

/// 取字符串数组参数。
fn list(args: &Value, key: &str) -> Result<Vec<String>, String> {
    let items = args
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("缺少参数：{key}"))?;
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(ToString::to_string)
                .ok_or_else(|| format!("{key} 需要字符串数组"))
        })
        .collect()
}

/// 写一行运行日志。
fn note(tag: &str, line: &str) {
    logging::note(ph_core::LOG_FILE_NAME, tag, line);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ph_core::config::BUNDLED_DEVICES_JSON;
    use ph_core::prefs::Preferences;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    fn shared() -> Shared {
        let registry = ph_core::config::DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, None);
        let unique = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("ph-remote-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("建临时目录");
        Shared::new(registry, Preferences::default(), dir)
    }

    #[test]
    fn unknown_command_is_rejected_by_name() {
        let shared = shared();
        let error = dispatch(&shared, 0, "move_device", &json!({})).unwrap_err();
        assert!(error.contains("move_device"), "{error}");
    }

    /// 改设置必须回全量状态：界面拿到就当新状态渲染。
    #[test]
    fn mutating_commands_return_the_whole_state() {
        let shared = shared();
        let value = dispatch(
            &shared,
            0,
            "update_pref",
            &json!({"key": "refresh_seconds", "value": 30}),
        )
        .unwrap()
        .expect("要回状态");
        assert_eq!(value["prefs"]["refresh_seconds"], 30);
        assert_eq!(value["devices"].as_array().unwrap().len(), 4);
    }

    /// 缺参数要报得清楚，不能静默成功。
    #[test]
    fn missing_arguments_are_reported() {
        let shared = shared();
        let error = dispatch(&shared, 0, "update_pref", &json!({})).unwrap_err();
        assert!(error.contains("key"), "{error}");
        let error = dispatch(&shared, 0, "set_device_enabled", &json!({"id": "x"})).unwrap_err();
        assert!(error.contains("enabled"), "{error}");
    }

    /// 只有联网 / 等文件的两条走慢通道，其余命令都必须即时回。
    #[test]
    fn only_network_commands_are_slow() {
        for name in ["check_update", "apply_update"] {
            assert!(is_slow(name), "{name} 必须走慢通道");
        }
        for name in [
            "get_state",
            "update_pref",
            "reset_device",
            "quit_app",
            "choose_data_dir",
        ] {
            assert!(!is_slow(name), "{name} 不该堵住轮询");
        }
    }

    /// 清缓存只清日志内容，不动配置。
    #[test]
    fn clear_cache_keeps_configuration() {
        let shared = shared();
        let log = shared.data_dir.join(ph_core::LOG_FILE_NAME);
        std::fs::write(&log, b"abc").unwrap();
        let value = dispatch(&shared, 0, "clear_cache", &json!({}))
            .unwrap()
            .expect("要回状态");
        assert_eq!(value["prefs"]["refresh_seconds"], 60);
        let left = std::fs::read(&log).unwrap_or_default();
        assert!(
            !left.windows(3).any(|window| window == b"abc"),
            "旧日志内容必须清掉"
        );
    }

    /// 选目录：路径必须挑好，不可写要拦住；可写时才写指针。
    #[test]
    fn choose_data_dir_needs_a_writable_path() {
        let shared = shared();
        let error = dispatch(&shared, 0, "choose_data_dir", &json!({})).unwrap_err();
        assert!(error.contains("path"), "{error}");

        // 拿一个已存在的文件当父目录：建子目录必然失败。
        let blocker = std::env::temp_dir().join(format!("ph-remote-file-{}", std::process::id()));
        std::fs::write(&blocker, b"x").unwrap();
        let pointer = shared.data_dir.join("pointer.txt");
        let error = apply_data_dir(&shared, &blocker.join("child"), &pointer).unwrap_err();
        assert!(error.contains("不可写"), "{error}");
        assert!(!pointer.exists(), "不可写的目录不能留下指针文件");
    }

    /// 可写目录：复制现有配置并写指针，返回新路径。
    #[test]
    fn choose_data_dir_moves_the_pointer() {
        let shared = shared();
        std::fs::write(shared.data_dir.join("preferences.json"), b"{}").unwrap();
        let target = shared.data_dir.join("moved");
        let pointer = shared.data_dir.join("pointer.txt");
        let value = apply_data_dir(&shared, &target, &pointer).expect("可写目录应当成功");
        assert_eq!(value.as_str(), Some(target.display().to_string().as_str()));
        assert!(pointer.exists(), "要写下指针文件");
        assert!(
            target.join("preferences.json").exists(),
            "现有配置要复制过去"
        );
    }
}

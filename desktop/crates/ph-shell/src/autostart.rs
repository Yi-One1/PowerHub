//! 开机自启动：写 HKCU 的 Run 项，无需管理员权限。
//!
//! 与 Python 版 `autostart.py` 对齐：值名使用软件显示名 `电量中枢PowerHub`；
//! 改名前的旧值 `PowerHub`、`PeripheralBattery` 视为"已开启"，写入或迁移时
//! 保留原命令行并删掉旧值。

use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE,
    REG_SZ, REG_VALUE_TYPE,
};

use crate::logging;
use crate::win::{last_error_code, wide};

/// 自启动注册表键。
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// 当前使用的值名（与软件显示名一致）。
pub const VALUE_NAME: &str = "电量中枢PowerHub";
/// 改名前的旧值名（读到视为已开启，写入时删除）。
pub const LEGACY_VALUE_NAMES: [&str; 2] = ["PowerHub", "PeripheralBattery"];
/// 自启动时交给主程序的参数。
pub const AUTOSTART_ARG: &str = "--autostart";

/// 自启动命令行：`"<exe>" --autostart`。
#[must_use]
pub fn command_line(exe: &Path) -> String {
    format!("\"{}\" {AUTOSTART_ARG}", exe.display())
}

/// 当前 exe 的路径；取不到时退回当前目录。
#[must_use]
pub fn current_exe() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."))
}

/// 是否已开启自启动（含旧值名）。
#[must_use]
pub fn is_enabled() -> bool {
    let Some(key) = open_run_key(KEY_READ.0) else {
        return false;
    };
    let mut enabled = false;
    for name in std::iter::once(VALUE_NAME).chain(LEGACY_VALUE_NAMES) {
        if read_string(key, name).is_some() {
            enabled = true;
            break;
        }
    }
    close(key);
    enabled
}

/// 开启或关闭自启动；返回是否写出成功。
pub fn apply(enabled: bool) -> bool {
    let exe = current_exe();
    apply_for(&exe, enabled)
}

/// 用指定 exe 开启 / 关闭自启动（测试与排查用）。
pub fn apply_for(exe: &Path, enabled: bool) -> bool {
    let Some(key) = create_run_key() else {
        return false;
    };
    let mut ok = true;
    if enabled {
        ok = write_string(key, VALUE_NAME, &command_line(exe));
        if ok {
            logging::note(ph_core::LOG_FILE_NAME, "自启", &format!("已开启：{}", command_line(exe)));
            for name in LEGACY_VALUE_NAMES {
                delete_value(key, name);
            }
        }
    } else {
        for name in std::iter::once(VALUE_NAME).chain(LEGACY_VALUE_NAMES) {
            delete_value(key, name);
        }
        logging::note(ph_core::LOG_FILE_NAME, "自启", "已关闭");
    }
    close(key);
    ok
}

/// 把旧值名迁移成当前中文名：保留原来的命令行（不改成当前进程路径），
/// 让源码预览运行时不会把安装版的开机自启路径改到调试 exe 上。
///
/// 有当前值就只清掉旧值；没有当前值才把扫到的第一条旧值改名搬过来。
/// 返回是否改动过注册表。
pub fn migrate_legacy_names() -> bool {
    let Some(key) = create_run_key() else {
        return false;
    };
    let mut changed = false;
    if read_string(key, VALUE_NAME).is_none() {
        for name in LEGACY_VALUE_NAMES {
            if let Some(command) = read_string(key, name) {
                if write_string(key, VALUE_NAME, &command) {
                    changed = true;
                    logging::note(
                        ph_core::LOG_FILE_NAME,
                        "自启",
                        &format!("已把开机自启动项名从「{name}」迁移为「{VALUE_NAME}」"),
                    );
                }
                break;
            }
        }
    }
    if read_string(key, VALUE_NAME).is_some() {
        for name in LEGACY_VALUE_NAMES {
            if read_string(key, name).is_some() {
                delete_value(key, name);
                changed = true;
            }
        }
    }
    close(key);
    changed
}

/// 打开 Run 键（只读）。
fn open_run_key(access: u32) -> Option<HKEY> {
    let subkey = wide(RUN_KEY);
    let mut key = HKEY::default();
    // SAFETY: 子键名是有效 UTF-16；成功后由调用方 CloseKey。
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            windows::Win32::System::Registry::REG_SAM_FLAGS(access),
            &mut key,
        )
    };
    if status == ERROR_SUCCESS {
        Some(key)
    } else {
        None
    }
}

/// 打开或创建 Run 键（可写）。
fn create_run_key() -> Option<HKEY> {
    let subkey = wide(RUN_KEY);
    let mut key = HKEY::default();
    // SAFETY: 子键名是有效 UTF-16；成功后由调用方 CloseKey。
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if status == ERROR_SUCCESS {
        Some(key)
    } else {
        None
    }
}

/// 关闭键。
fn close(key: HKEY) {
    // SAFETY: key 由本模块打开，且只关闭一次。
    unsafe {
        let _ = RegCloseKey(key);
    }
}

/// 读一个字符串值。
fn read_string(key: HKEY, name: &str) -> Option<String> {
    let value_name = wide(name);
    let mut buffer = vec![0u16; 2048];
    let mut size = (buffer.len() * std::mem::size_of::<u16>()) as u32;
    let mut kind = REG_VALUE_TYPE::default();
    // SAFETY: 缓冲长度按字节传入；RegQueryValueExW 只写这块缓冲。
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(value_name.as_ptr()),
            None,
            Some(&mut kind),
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS || kind != REG_SZ {
        return None;
    }
    let units = (size as usize / std::mem::size_of::<u16>()).min(buffer.len());
    let len = buffer[..units]
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units);
    if len == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buffer[..len]))
}

/// 写一个 `REG_SZ` 值。
fn write_string(key: HKEY, name: &str, value: &str) -> bool {
    let value_name = wide(name);
    let data = wide(value);
    let bytes = (data.len() * std::mem::size_of::<u16>()) as u32;
    // SAFETY: data 在调用期间有效，长度按字节传入。
    let status = unsafe {
        RegSetValueExW(
            key,
            PCWSTR(value_name.as_ptr()),
            0,
            REG_SZ,
            Some(std::slice::from_raw_parts(
                data.as_ptr().cast::<u8>(),
                bytes as usize,
            )),
        )
    };
    if status != ERROR_SUCCESS {
        logging::note(
            ph_core::LOG_FILE_NAME,
            "自启",
            &format!("写注册表失败：错误码 {}", last_error_code()),
        );
    }
    status == ERROR_SUCCESS
}

/// 删除一个值；不存在不算失败。
fn delete_value(key: HKEY, name: &str) -> bool {
    let value_name = wide(name);
    // SAFETY: 键有效，值名是有效 UTF-16。
    let status = unsafe { RegDeleteValueW(key, PCWSTR(value_name.as_ptr())) };
    status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line_quotes_path_and_passes_autostart() {
        let line = command_line(Path::new(r"C:\Apps\PowerHub\powerhub.exe"));
        assert_eq!(
            line,
            r#""C:\Apps\PowerHub\powerhub.exe" --autostart"#
        );
        assert!(line.ends_with(AUTOSTART_ARG));
    }

    #[test]
    fn constants_match_python_version() {
        assert_eq!(RUN_KEY, r"Software\Microsoft\Windows\CurrentVersion\Run");
        assert_eq!(VALUE_NAME, "电量中枢PowerHub");
        assert_eq!(LEGACY_VALUE_NAMES, ["PowerHub", "PeripheralBattery"]);
    }

    /// 只读探测：不写注册表，验证调用链不崩。
    #[test]
    fn is_enabled_does_not_panic() {
        let _ = is_enabled();
    }
}

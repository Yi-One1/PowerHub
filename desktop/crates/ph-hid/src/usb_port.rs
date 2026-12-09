//! 从 Windows 注册表读取 USB 设备节点的物理端口信息。
//!
//! 某些 Xbox 兼容手柄的 2.4G 接收器与有线手柄共用同一个 USB 设备实例 ID
//! （相同的 VID/PID/序列号），无法通过描述符区分。Windows 用同一个注册表键
//! 承载两者，但会更新键里的 `LocationInformation`（USB 端口），因此可以用
//! 端口作为"无线 / 有线"的判据。

use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ,
    REG_VALUE_TYPE,
};

use crate::util::wide;

/// USB 设备实例的注册表键路径。
#[must_use]
pub fn usb_instance_key(vid: u16, pid: u16, serial: &str) -> String {
    format!(r"SYSTEM\CurrentControlSet\Enum\USB\VID_{vid:04X}&PID_{pid:04X}\{serial}")
}

/// 读取指定 USB 设备实例的 `LocationInformation`。
///
/// 返回值示例：`Port_#0011.Hub_#0001`；键不存在或读取出错返回 `None`。
#[must_use]
pub fn location_from_vid_pid_serial(vid: u16, pid: u16, serial: &str) -> Option<String> {
    if serial.is_empty() {
        return None;
    }
    let path = usb_instance_key(vid, pid, serial);
    let path = wide(&path);
    let mut key = HKEY::default();
    // SAFETY: 键路径是有效 UTF-16；成功后由本函数关闭。
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(path.as_ptr()),
            0,
            KEY_READ,
            &mut key,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let value = read_string(key, "LocationInformation");
    // SAFETY: key 由本函数打开，且只关闭一次。
    unsafe {
        let _ = RegCloseKey(key);
    }
    value
}

/// 读一个字符串值。
fn read_string(key: HKEY, name: &str) -> Option<String> {
    let value_name = wide(name);
    let mut buffer = vec![0u16; 512];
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_key_matches_windows_layout() {
        assert_eq!(
            usb_instance_key(0x045E, 0x0B13, "3036478A"),
            r"SYSTEM\CurrentControlSet\Enum\USB\VID_045E&PID_0B13\3036478A"
        );
    }

    #[test]
    fn empty_serial_returns_none() {
        assert_eq!(location_from_vid_pid_serial(1, 2, ""), None);
    }
}

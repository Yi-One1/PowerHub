//! HID 设备枚举（SetupAPI + hid.dll）。
//!
//! 对应 Python 的 `app/core/hidapi_io.py` 里 `enumerate_devices` 与
//! `HidDeviceInfo` 的职责；这里不依赖 hidapi 的 C 库，全部走系统 API。

use std::ffi::c_void;

use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_GetAttributes, HidD_GetHidGuid, HidD_GetManufacturerString, HidD_GetProductString,
    HidD_GetSerialNumberString, HIDD_ATTRIBUTES,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, HWND};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

use crate::native;
use crate::util::wide;

/// 一条 HID 设备接口信息（含多接口设备里的每一个接口）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidDeviceInfo {
    /// 设备接口路径（`\\?\hid#vid_...`），打开句柄用。
    pub path: String,
    /// USB 厂商号。
    pub vid: u16,
    /// USB 产品号。
    pub pid: u16,
    /// 产品名。
    pub product: String,
    /// 厂商名。
    pub manufacturer: String,
    /// 序列号。
    pub serial: String,
    /// HID Usage Page。
    pub usage_page: u16,
    /// HID Usage。
    pub usage: u16,
    /// USB 接口号；路径里没有时是 -1。
    pub interface: i32,
    /// 设备版本号。
    pub release: u16,
}

impl HidDeviceInfo {
    /// `046D:C547` 形态的键。
    #[must_use]
    pub fn key(&self) -> String {
        format!("{:04X}:{:04X}", self.vid, self.pid)
    }

    /// 展示名：产品名 → 厂商名 → VID:PID。
    #[must_use]
    pub fn title(&self) -> String {
        if !self.product.is_empty() {
            self.product.clone()
        } else if !self.manufacturer.is_empty() {
            self.manufacturer.clone()
        } else {
            self.key()
        }
    }

    /// 优先尝试厂商自定义 Usage Page（0xFF00 及以上）的接口。
    #[must_use]
    pub fn is_vendor_page(&self) -> bool {
        self.usage_page >= 0xFF00
    }
}

/// 枚举当前系统全部 HID 设备（含多接口）。
#[must_use]
pub fn enumerate_devices() -> Vec<HidDeviceInfo> {
    let mut result = Vec::new();
    // SAFETY: 全部调用都按 Win32 文档传入有效缓冲；句柄在函数内成对释放。
    unsafe {
        let guid = HidD_GetHidGuid();
        let flags = DIGCF_PRESENT | DIGCF_DEVICEINTERFACE;
        let Ok(set) = SetupDiGetClassDevsW(Some(&guid), PCWSTR::null(), HWND::default(), flags)
        else {
            return result;
        };

        let mut index = 0u32;
        loop {
            let mut interface = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(set, None, &guid, index, &mut interface).is_err() {
                break;
            }
            index += 1;

            let Some(path) = interface_path(set, &interface) else {
                continue;
            };
            if let Some(info) = describe(&path) {
                result.push(info);
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    result
}

/// 取一个接口的设备路径。
///
/// # Safety
/// `set` / `interface` 必须是本函数所在枚举流程里的有效值。
unsafe fn interface_path(
    set: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
    interface: &SP_DEVICE_INTERFACE_DATA,
) -> Option<String> {
    let mut required = 0u32;
    let _ = SetupDiGetDeviceInterfaceDetailW(
        set,
        interface,
        None,
        0,
        Some(&mut required),
        None,
    );
    if required == 0 {
        return None;
    }
    // u64 缓冲保证与结构体对齐；detail 的 cbSize 只算头部，x64 上是 8。
    let words = (required as usize).div_ceil(8);
    let mut buffer = vec![0u64; words];
    let detail = buffer
        .as_mut_ptr()
        .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
    if SetupDiGetDeviceInterfaceDetailW(
        set,
        interface,
        Some(detail),
        required,
        None,
        None,
    )
    .is_err()
    {
        return None;
    }

    let max_units = (required as usize).saturating_sub(4) / 2;
    let units = std::slice::from_raw_parts((*detail).DevicePath.as_ptr(), max_units);
    let len = units.iter().position(|unit| *unit == 0).unwrap_or(max_units);
    if len == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&units[..len]))
}

/// 打开接口并读出属性、字符串与能力。
fn describe(path: &str) -> Option<HidDeviceInfo> {
    let handle = open_query_handle(path)?;
    let info = unsafe {
        let mut attributes = HIDD_ATTRIBUTES {
            Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        if !HidD_GetAttributes(handle, &mut attributes).as_bool() {
            let _ = CloseHandle(handle);
            return None;
        }
        let product = read_string(|buffer, len| {
            HidD_GetProductString(handle, buffer, len)
        });
        let manufacturer = read_string(|buffer, len| {
            HidD_GetManufacturerString(handle, buffer, len)
        });
        let serial = read_string(|buffer, len| {
            HidD_GetSerialNumberString(handle, buffer, len)
        });
        let caps = native::caps_from_handle(handle);
        let _ = CloseHandle(handle);

        let caps = caps?;
        HidDeviceInfo {
            path: path.to_string(),
            vid: attributes.VendorID,
            pid: attributes.ProductID,
            product,
            manufacturer,
            serial,
            usage_page: caps.usage_page,
            usage: caps.usage,
            interface: parse_interface_number(path),
            release: attributes.VersionNumber,
        }
    };
    Some(info)
}

/// 打开一个只用于查询的句柄：先要读写权限，被拒再退到 0 权限。
fn open_query_handle(path: &str) -> Option<HANDLE> {
    let wide_path = wide(path);
    // SAFETY: 路径是有效的 UTF-16 缓冲，句柄由调用方负责关闭。
    unsafe {
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let attempt = |access: u32| {
            CreateFileW(
                PCWSTR(wide_path.as_ptr()),
                access,
                share,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                HANDLE::default(),
            )
            .ok()
        };
        attempt(GENERIC_READ.0 | GENERIC_WRITE.0).or_else(|| attempt(0))
    }
}

/// 读取 HID 字符串（宽字符，最多 128 个单位）。
fn read_string(getter: impl Fn(*mut c_void, u32) -> windows::Win32::Foundation::BOOLEAN) -> String {
    let mut buffer = [0u16; 128];
    let bytes = (buffer.len() * std::mem::size_of::<u16>()) as u32;
    // SAFETY: buffer 是足够长的可写缓冲，长度按字节传入。
    if !getter(buffer.as_mut_ptr().cast(), bytes).as_bool() {
        return String::new();
    }
    let len = buffer.iter().position(|unit| *unit == 0).unwrap_or(0);
    String::from_utf16_lossy(&buffer[..len]).trim().to_string()
}

/// 从 HID 接口路径里解析 USB 接口号（`&mi_02` → 2）。
#[must_use]
pub fn parse_interface_number(path: &str) -> i32 {
    let lower = path.to_ascii_lowercase();
    let Some(position) = lower.find("&mi_") else {
        return -1;
    };
    let rest = &lower[position + 4..];
    let digits: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
    if digits.is_empty() {
        return -1;
    }
    i32::from_str_radix(&digits, 16).unwrap_or(-1)
}

/// 取得 HID 接口类 GUID（暴露给需要枚举同类设备的模块）。
#[must_use]
pub fn hid_guid() -> GUID {
    // SAFETY: HidD_GetHidGuid 只写一个 GUID 到栈上。
    unsafe { HidD_GetHidGuid() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(vid: u16, pid: u16, page: u16, interface: i32) -> HidDeviceInfo {
        HidDeviceInfo {
            path: String::from(r"\\?\hid#vid_0000&pid_0000&mi_00"),
            vid,
            pid,
            product: String::new(),
            manufacturer: String::new(),
            serial: String::new(),
            usage_page: page,
            usage: 0,
            interface,
            release: 0,
        }
    }

    #[test]
    fn key_and_title_fall_back() {
        let mut item = info(0x046D, 0xC547, 0xFF00, 2);
        assert_eq!(item.key(), "046D:C547");
        assert_eq!(item.title(), "046D:C547");
        item.manufacturer = String::from("Logitech");
        assert_eq!(item.title(), "Logitech");
        item.product = String::from("USB Receiver");
        assert_eq!(item.title(), "USB Receiver");
    }

    #[test]
    fn vendor_page_detection_matches_python() {
        assert!(info(1, 2, 0xFF00, 0).is_vendor_page());
        assert!(info(1, 2, 0xFF01, 0).is_vendor_page());
        assert!(!info(1, 2, 0x0001, 0).is_vendor_page());
    }

    #[test]
    fn interface_number_is_parsed_from_path() {
        assert_eq!(
            parse_interface_number(r"\\?\hid#vid_046d&pid_c547&mi_02&col01#7&2a"),
            2
        );
        assert_eq!(
            parse_interface_number(r"\\?\hid#vid_046d&pid_c547&mi_1a"),
            0x1A
        );
        assert_eq!(parse_interface_number(r"\\?\hid#vid_046d&pid_c547"), -1);
        assert_eq!(parse_interface_number(r"\\?\hid#vid_046d&pid_c547&mi_"), -1);
    }
}

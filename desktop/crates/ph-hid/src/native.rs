//! HID 原生能力：预解析数据、能力摘要、标准 Battery Strength。
//!
//! 对应 Python 的 `app/core/hidnative.py`。关键点：`HIDP_VALUE_CAPS` 不暴露位偏移，
//! 但 `HidP_GetUsageValue` 会按预解析数据自动定位字段，所以直接把原始报文交给它。

use windows::core::PCWSTR;
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetPreparsedData, HidP_GetCaps, HidP_GetUsageValue,
    HidP_GetValueCaps, HidP_Input, HIDP_CAPS, HIDP_STATUS_SUCCESS, HIDP_VALUE_CAPS,
    PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

use crate::util::wide;

/// Generic Device Controls 页。
const USAGE_PAGE_GENERIC_DEVICE_CONTROLS: u16 = 0x06;
/// Battery Strength 用法。
const USAGE_BATTERY_STRENGTH: u16 = 0x20;

/// 设备的 HID 能力摘要（报告长度按字节，含 Report ID）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeviceCaps {
    /// HID Usage Page。
    pub usage_page: u16,
    /// HID Usage。
    pub usage: u16,
    /// 输入报告长度。
    pub input_length: u16,
    /// 输出报告长度。
    pub output_length: u16,
    /// Feature 报告长度。
    pub feature_length: u16,
}

/// 取一个已打开句柄的能力摘要。
///
/// # Safety
/// `handle` 必须是有效的 HID 设备句柄。
pub(crate) unsafe fn caps_from_handle(handle: HANDLE) -> Option<DeviceCaps> {
    let mut preparsed = PHIDP_PREPARSED_DATA::default();
    if !HidD_GetPreparsedData(handle, &mut preparsed).as_bool() {
        return None;
    }
    let mut caps = HIDP_CAPS::default();
    let status = HidP_GetCaps(preparsed, &mut caps);
    let _ = HidD_FreePreparsedData(preparsed);
    if !is_success(status.0) {
        return None;
    }
    Some(DeviceCaps {
        usage_page: caps.UsagePage,
        usage: caps.Usage,
        input_length: caps.InputReportByteLength,
        output_length: caps.OutputReportByteLength,
        feature_length: caps.FeatureReportByteLength,
    })
}

/// 按路径取能力摘要（打不开或没有预解析数据时返回 `None`）。
#[must_use]
pub fn device_caps(path: &str) -> Option<DeviceCaps> {
    let handle = open_query_handle(path)?;
    // SAFETY: handle 是刚打开的有效句柄，读完立刻关闭。
    let caps = unsafe { caps_from_handle(handle) };
    // SAFETY: 句柄由本函数独占。
    unsafe {
        let _ = CloseHandle(handle);
    }
    caps
}

/// 从一条输入报文里按标准 HID Battery Strength（0x06/0x20）取值。
#[must_use]
pub fn read_battery_strength(path: &str, report: &[u8]) -> Option<u8> {
    if report.is_empty() {
        return None;
    }
    let handle = open_query_handle(path)?;
    let value = read_strength_from_handle(handle, report);
    // SAFETY: 句柄由本函数独占。
    unsafe {
        let _ = CloseHandle(handle);
    }
    value
}

/// 在已打开的句柄上读取电量值。
fn read_strength_from_handle(handle: HANDLE, report: &[u8]) -> Option<u8> {
    // SAFETY: 所有结构体都在栈上初始化；HidP_* 只读预解析数据。
    unsafe {
        let mut preparsed = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(handle, &mut preparsed).as_bool() {
            return None;
        }
        let result = (|| {
            let mut caps = HIDP_CAPS::default();
            if !is_success(HidP_GetCaps(preparsed, &mut caps).0) {
                return None;
            }
            let count = caps.NumberInputValueCaps;
            if count == 0 {
                return None;
            }
            let mut buffer = vec![HIDP_VALUE_CAPS::default(); count as usize];
            let mut length = count;
            if !is_success(
                HidP_GetValueCaps(HidP_Input, buffer.as_mut_ptr(), &mut length, preparsed).0,
            ) {
                return None;
            }
            buffer.truncate(length as usize);

            let candidates: Vec<&HIDP_VALUE_CAPS> = buffer
                .iter()
                .filter(|cap| {
                    cap.UsagePage == USAGE_PAGE_GENERIC_DEVICE_CONTROLS
                        && usage_contains(cap, USAGE_BATTERY_STRENGTH)
                })
                .collect();
            if candidates.is_empty() {
                return None;
            }
            let current_id = report[0];
            let mut preferred: Vec<&HIDP_VALUE_CAPS> = candidates
                .iter()
                .copied()
                .filter(|cap| cap.ReportID == 0 || cap.ReportID == current_id)
                .collect();
            if preferred.is_empty() {
                preferred = candidates;
            }
            for cap in preferred {
                let mut links = vec![0u16];
                if cap.LinkCollection != 0 {
                    links.push(cap.LinkCollection);
                }
                for link in links {
                    let mut value = 0u32;
                    let status = HidP_GetUsageValue(
                        HidP_Input,
                        USAGE_PAGE_GENERIC_DEVICE_CONTROLS,
                        link,
                        USAGE_BATTERY_STRENGTH,
                        &mut value,
                        preparsed,
                        report,
                    );
                    if is_success(status.0) {
                        let logical_max = if cap.LogicalMax > 0 {
                            cap.LogicalMax as u32
                        } else {
                            100
                        };
                        let scaled = if logical_max == 100 {
                            value
                        } else {
                            ((u64::from(value) * 100 + u64::from(logical_max) / 2)
                                / u64::from(logical_max)) as u32
                        };
                        return Some(scaled.min(100) as u8);
                    }
                }
            }
            None
        })();
        let _ = HidD_FreePreparsedData(preparsed);
        result
    }
}

/// caps 的 Usage 是否包含目标用法（单值或范围）。
fn usage_contains(cap: &HIDP_VALUE_CAPS, usage: u16) -> bool {
    // SAFETY: 联合体按 IsRange 读取对应成员，与 C 侧定义一致。
    unsafe {
        if cap.IsRange.as_bool() {
            let range = cap.Anonymous.Range;
            range.UsageMin <= usage && usage <= range.UsageMax
        } else {
            cap.Anonymous.NotRange.Usage == usage
        }
    }
}

/// NTSTATUS 风格的成功判断：高 16 位等于 0x0011。
fn is_success(status: i32) -> bool {
    (status as u32 & 0xFFFF_0000) == (HIDP_STATUS_SUCCESS.0 as u32 & 0xFFFF_0000)
}

/// 打开查询句柄：先读写，再退到 0 权限。
fn open_query_handle(path: &str) -> Option<HANDLE> {
    let wide_path = wide(path);
    // SAFETY: 路径是有效的 UTF-16 缓冲，句柄由调用方关闭。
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn success_mask_matches_ntstatus_style() {
        assert!(is_success(HIDP_STATUS_SUCCESS.0));
        assert!(is_success(0x0011_0000));
        // 与 Python 的 `_hid_ok` 一致：只比高 16 位。
        assert!(is_success(0x0011_0001));
        assert!(!is_success(0x0012_0000));
        assert!(!is_success(0));
    }

    #[test]
    fn device_caps_default_is_zero() {
        let caps = DeviceCaps::default();
        assert_eq!(caps.input_length, 0);
    }
}

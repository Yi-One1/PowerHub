//! XInput 手柄电量（Windows 原生 API，四档）。
//!
//! XInput 只给四档电量，精度有限但零开销、无需抓包，适合手柄类设备兜底。

use std::collections::HashSet;
use std::sync::OnceLock;

use windows::core::{s, PCWSTR};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

use crate::model::Reading;
use crate::util::wide;

/// 电池类型：未连接。
pub const BATTERY_TYPE_DISCONNECTED: u8 = 0;
/// 电池类型：有线供电。
pub const BATTERY_TYPE_WIRED: u8 = 1;
/// 2.4G 手柄的四档电量折算成百分比。
const LEVEL_PERCENT: [(u8, u8, &str); 4] = [
    (0, 5, "空"),
    (1, 25, "低"),
    (2, 60, "中"),
    (3, 100, "满"),
];

/// XInput 的电池信息结构。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct BatteryInformation {
    battery_type: u8,
    battery_level: u8,
}

/// XInput 的手柄状态结构（只用于探测连接）。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct XInputState {
    packet_number: u32,
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

type GetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
type GetBatteryFn = unsafe extern "system" fn(u32, u8, *mut BatteryInformation) -> u32;

/// 已加载的 XInput 函数表。
struct XInputApi {
    get_state: GetStateFn,
    get_battery: GetBatteryFn,
}

/// 加载 XInput 运行库（按新到旧依次尝试）。
fn api() -> Option<&'static XInputApi> {
    static API: OnceLock<Option<XInputApi>> = OnceLock::new();
    API.get_or_init(load_api).as_ref()
}

/// 真正加载 DLL 并取函数地址。
fn load_api() -> Option<XInputApi> {
    for name in ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"] {
        let wide_name = wide(name);
        // SAFETY: DLL 名是有效 UTF-16；函数地址拿到后立即转成固定签名，
        // 与 XInput 的 C 声明一致。
        let Ok(module) = (unsafe { LoadLibraryW(PCWSTR(wide_name.as_ptr())) }) else {
            continue;
        };
        let Some(get_state) = (unsafe { GetProcAddress(module, s!("XInputGetState")) }) else {
            continue;
        };
        let Some(get_battery) =
            (unsafe { GetProcAddress(module, s!("XInputGetBatteryInformation")) })
        else {
            continue;
        };
        // SAFETY: 两个导出函数的 C 签名与上面的类型别名一致。
        let (get_state, get_battery) = unsafe {
            (
                std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    GetStateFn,
                >(get_state),
                std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    GetBatteryFn,
                >(get_battery),
            )
        };
        return Some(XInputApi {
            get_state,
            get_battery,
        });
    }
    None
}

/// 已连接的手柄槽位（0..4）。
#[must_use]
pub fn connected_slots() -> Vec<u32> {
    let Some(api) = api() else {
        return Vec::new();
    };
    let mut slots = Vec::new();
    for slot in 0..4u32 {
        let mut state = XInputState::default();
        // SAFETY: state 是本函数栈上的有效缓冲。
        if unsafe { (api.get_state)(slot, &mut state) } == 0 {
            slots.push(slot);
        }
    }
    slots
}

/// 读不到手柄时的统一读数。
///
/// 手柄闲置会自动休眠（飞智这类 2.4G 手柄拿起来才连），这跟"关机"在
/// XInput 上无法区分，因此按休眠处理：卡片继续保留，只是没有实时读数。
fn missing_pad(slot: Option<u32>) -> Reading {
    let detail = match slot {
        Some(slot) => format!("手柄 {slot} · 未连接（可能已休眠）"),
        None => String::from("未检测到 XInput 手柄（可能已休眠）"),
    };
    Reading::fail_sleeping(detail)
}

/// 按槽位读电量。
#[must_use]
pub fn read_slot(slot: u32) -> Reading {
    let Some(api) = api() else {
        return Reading::fail("系统缺少 XInput 运行库");
    };
    let mut state = XInputState::default();
    // SAFETY: state 是本函数栈上的有效缓冲。
    if unsafe { (api.get_state)(slot, &mut state) } != 0 {
        return missing_pad(Some(slot));
    }
    let mut info = BatteryInformation::default();
    // SAFETY: info 是本函数栈上的有效缓冲；0 = BATTERY_DEVTYPE_GAMEPAD。
    if unsafe { (api.get_battery)(slot, 0, &mut info) } != 0 {
        return Reading::fail("XInput 未提供电池信息");
    }
    reading_from_battery(slot, info.battery_type, info.battery_level)
}

/// 把 XInput 的电池类型 / 档位转成读数（纯函数，便于单测）。
#[must_use]
pub fn reading_from_battery(slot: u32, battery_type: u8, battery_level: u8) -> Reading {
    if battery_type == BATTERY_TYPE_WIRED {
        // 2.4G 接收器会把自己伪装成"有线供电"的 Xbox 手柄，Windows 固定报"满"档。
        // 既没有充电的证据，也没有可用的电量档位 —— 两个字段都留空。
        let mut reading = Reading::success(
            0,
            None,
            "xinput",
            format!("手柄 {slot} · XInput 不提供电量档位（四档仅在无线时才有）"),
        );
        reading.level = None;
        return reading;
    }
    if battery_type == BATTERY_TYPE_DISCONNECTED {
        return missing_pad(Some(slot));
    }
    let Some((_, percent, text)) = LEVEL_PERCENT
        .iter()
        .find(|(level, _, _)| *level == battery_level)
    else {
        // 超出四档：宁可没有数字，也不要编一个 100。
        let mut reading = Reading::success(
            0,
            Some(false),
            "xinput",
            format!("手柄 {slot} · XInput 返回了未知电量档位 0x{battery_level:02X}"),
        );
        reading.level = None;
        return reading;
    };
    Reading::success(
        *percent,
        Some(false),
        "xinput",
        format!("手柄 {slot} · XInput 电量「{text}」四档折算"),
    )
}

/// 读一台手柄：`slot_setting` 为空表示自动取第一个未占用的已连接槽位。
#[must_use]
pub fn read_device(slot_setting: Option<u32>, used_slots: &mut HashSet<u32>) -> Reading {
    let slots = connected_slots();
    if slots.is_empty() {
        return missing_pad(None);
    }
    if let Some(slot) = slot_setting {
        return read_slot(slot);
    }
    for slot in slots {
        if used_slots.insert(slot) {
            return read_slot(slot);
        }
    }
    Reading::fail("所有手柄槽位都已被占用")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wired_reports_no_level() {
        let reading = reading_from_battery(0, BATTERY_TYPE_WIRED, 3);
        assert!(reading.ok);
        assert_eq!(reading.level, None);
        assert_eq!(reading.charging, None);
    }

    #[test]
    fn disconnected_is_failure() {
        let reading = reading_from_battery(1, BATTERY_TYPE_DISCONNECTED, 0);
        assert!(!reading.ok);
    }

    #[test]
    fn levels_map_to_four_steps() {
        assert_eq!(reading_from_battery(0, 2, 0).level, Some(5));
        assert_eq!(reading_from_battery(0, 2, 1).level, Some(25));
        assert_eq!(reading_from_battery(0, 2, 2).level, Some(60));
        assert_eq!(reading_from_battery(0, 2, 3).level, Some(100));
        assert_eq!(reading_from_battery(0, 2, 0).charging, Some(false));
    }

    #[test]
    fn unknown_level_keeps_device_online_without_number() {
        let reading = reading_from_battery(0, 2, 9);
        assert!(reading.ok);
        assert_eq!(reading.level, None);
        assert_eq!(reading.charging, Some(false));
    }

    #[test]
    fn missing_pad_reads_as_sleeping() {
        let reading = missing_pad(None);
        assert!(!reading.ok);
        assert!(reading.sleeping, "读不到手柄时按休眠处理，卡片要留下");
        assert!(!reading.offline, "不能当成已关闭");
        let reading = reading_from_battery(2, BATTERY_TYPE_DISCONNECTED, 0);
        assert!(reading.sleeping);
    }
}

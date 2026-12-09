//! 通用 HID 设备：标准电量页 + 配置驱动的厂商报文监听。
//!
//! 对应 Python 的 `read_generic_hid`：先试标准 HID Battery Strength，
//! 读不到再按 `protocol.parse` 的规则在被动上报里找电量。

use std::thread::sleep;
use std::time::{Duration, Instant};

use ph_core::config::DeviceConfig;
use serde_json::{Map, Value};

use crate::handle::HidHandle;
use crate::info::HidDeviceInfo;
use crate::model::Reading;
use crate::native;
use crate::util::{decode_hex, hex_upper, int_field, value_list};

/// 报文是否命中 `prefix` / `mask` 规则。
#[must_use]
pub fn rule_matches(data: &[u8], prefix: &str, mask: &str) -> bool {
    let Some(prefix) = decode_hex(prefix) else {
        return false;
    };
    let Some(mask) = decode_hex(mask) else {
        return false;
    };
    if prefix.is_empty() {
        return true;
    }
    if data.len() < prefix.len() {
        return false;
    }
    for (index, expected) in prefix.iter().enumerate() {
        let mask_byte = mask.get(index).copied().unwrap_or(0xFF);
        if (data[index] & mask_byte) != (expected & mask_byte) {
            return false;
        }
    }
    true
}

/// 按 `rule` 从报文里取电量。
#[must_use]
pub fn extract_level(data: &[u8], rule: &Map<String, Value>) -> Option<u8> {
    let offset = int_field(rule, "offset").unwrap_or(-1);
    if offset < 0 || offset as usize >= data.len() {
        return None;
    }
    let mut raw = data[offset as usize];
    if let Some(bit) = int_field(rule, "bit") {
        if (0..=7).contains(&bit) {
            raw = (raw >> bit) & 0x01;
        }
    }
    let scale = rule
        .get("scale")
        .and_then(Value::as_f64)
        .filter(|value| *value != 0.0)
        .unwrap_or(1.0);
    let mut value = f64::from(raw) * scale;
    if is_truthy(rule.get("invert")) {
        value = 100.0 - value;
    }
    Some(py_round(value).clamp(0, 100) as u8)
}

/// 按 `rule` 从报文里取充电位。
#[must_use]
pub fn extract_charging(data: &[u8], rule: &Map<String, Value>) -> Option<bool> {
    let byte_index = int_field(rule, "charging_byte")?;
    let bit_index = int_field(rule, "charging_bit").unwrap_or(0);
    if byte_index < 0 || byte_index as usize >= data.len() {
        return None;
    }
    let byte = data[byte_index as usize];
    Some((byte >> (bit_index & 0x07)) & 0x01 != 0)
}

/// 读一台通用 HID 设备。
#[must_use]
pub fn read_generic_hid(cfg: &DeviceConfig, info: &HidDeviceInfo) -> Reading {
    let proto = &cfg.protocol;
    let rule = proto
        .get("parse")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let init_packets: Vec<String> = value_list(proto.get("init"))
        .into_iter()
        .filter_map(|item| item.as_str().map(ToString::to_string))
        .collect();

    let handle = HidHandle::opened(info);
    if !handle.is_open() {
        return Reading::fail("设备被占用或已拔出");
    }

    // ① 标准电量页
    for _ in 0..3 {
        let Some(report) = handle.read(64, 120) else {
            continue;
        };
        if let Some(level) = native::read_battery_strength(&info.path, &report) {
            return Reading::success(
                level,
                None,
                "hid-battery",
                format!("HID 电量页 · {}B 报文", report.len()),
            );
        }
    }

    if rule.is_empty() {
        return Reading::detected(
            "该 dongle 不暴露标准电量页，需在 devices.json 配置厂商报文规则（见 README 的接入流程）",
        );
    }

    // ② 厂商私有报文
    handle.drain(64, 30, 12);
    for packet in &init_packets {
        let Some(bytes) = decode_hex(packet) else {
            continue;
        };
        if handle.write(&bytes, 260).is_none() {
            continue;
        }
        sleep(Duration::from_millis(20));
    }

    let prefix = rule
        .get("prefix")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mask = rule.get("mask").and_then(Value::as_str).unwrap_or_default();
    let deadline = Instant::now() + Duration::from_millis(600);
    while Instant::now() < deadline {
        let Some(data) = handle.read(64, 120) else {
            continue;
        };
        if !rule_matches(&data, prefix, mask) {
            continue;
        }
        let Some(level) = extract_level(&data, &rule) else {
            continue;
        };
        let head = hex_upper(&data[..data.len().min(6)]);
        return Reading::success(
            level,
            extract_charging(&data, &rule),
            "vendor",
            format!("厂商报文 {head}"),
        );
    }
    Reading::detected("未捕获到电量报文")
}

/// Python 真值语义：非零数字、非空字符串 / 数组 / 对象、true。
#[must_use]
pub(crate) fn is_truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|value| value != 0.0),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
    }
}

/// Python `round` 的语义：恰好 .5 时取偶。
fn py_round(value: f64) -> i64 {
    let floor = value.floor();
    let fraction = value - floor;
    if (fraction - 0.5).abs() < f64::EPSILON {
        let floor = floor as i64;
        if floor % 2 == 0 {
            floor
        } else {
            floor + 1
        }
    } else if fraction < 0.5 {
        floor as i64
    } else {
        floor as i64 + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rule(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn prefix_and_mask_filter_reports() {
        assert!(rule_matches(&[0xD0, 0x35, 0xBB], "D0 35", ""));
        assert!(rule_matches(&[0xD1, 0x35, 0xBB], "D0 35", "F0 FF"));
        assert!(!rule_matches(&[0xE0, 0x35], "D0", "F0"));
        assert!(!rule_matches(&[0xD0], "D0 35", ""));
        assert!(rule_matches(&[0x01], "", ""));
        assert!(!rule_matches(&[0x01], "zz", ""));
    }

    #[test]
    fn level_supports_offset_bit_scale_and_invert() {
        let data = [0x00, 0x30, 0x83, 0x00];
        assert_eq!(extract_level(&data, &rule(json!({"offset": 1}))), Some(48));
        assert_eq!(
            extract_level(&data, &rule(json!({"offset": 2, "bit": 7}))),
            Some(1)
        );
        assert_eq!(
            extract_level(&data, &rule(json!({"offset": 1, "scale": 0.5}))),
            Some(24)
        );
        assert_eq!(
            extract_level(&data, &rule(json!({"offset": 1, "invert": true}))),
            Some(52)
        );
        assert_eq!(extract_level(&data, &rule(json!({"offset": -1}))), None);
        assert_eq!(extract_level(&data, &rule(json!({"offset": 9}))), None);
    }

    #[test]
    fn level_clamps_to_percent_range() {
        let data = [0xFA];
        assert_eq!(extract_level(&data, &rule(json!({"offset": 0}))), Some(100));
        let data = [0x00];
        assert_eq!(
            extract_level(&data, &rule(json!({"offset": 0, "scale": 0}))),
            Some(0)
        );
    }

    #[test]
    fn charging_reads_requested_bit() {
        let data = [0x00, 0b0000_0100];
        assert_eq!(
            extract_charging(&data, &rule(json!({"charging_byte": 1, "charging_bit": 2}))),
            Some(true)
        );
        assert_eq!(
            extract_charging(&data, &rule(json!({"charging_byte": 1, "charging_bit": 1}))),
            Some(false)
        );
        assert_eq!(extract_charging(&data, &rule(json!({}))), None);
        assert_eq!(
            extract_charging(&data, &rule(json!({"charging_byte": 9}))),
            None
        );
    }

    #[test]
    fn truthy_matches_python() {
        assert!(is_truthy(Some(&json!(true))));
        assert!(is_truthy(Some(&json!(1))));
        assert!(is_truthy(Some(&json!("x"))));
        assert!(!is_truthy(Some(&json!(false))));
        assert!(!is_truthy(Some(&json!(0))));
        assert!(!is_truthy(Some(&json!(""))));
        assert!(!is_truthy(None));
    }
}

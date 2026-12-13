//! 按协议名分发读数请求，返回统一的 [`Reading`]。
//!
//! 对应 Python 的 `read_device`：同一台设备可能暴露多个接口，
//! 罗技优先有线通道，其余协议按候选顺序取第一个成功的结果。

use std::collections::HashSet;

use ph_core::config::DeviceConfig;
use serde_json::Value;

use crate::generic::{is_truthy, read_generic_hid};
use crate::info::HidDeviceInfo;
use crate::logitech::read_logitech;
use crate::model::{Reading, LINK_WIRED, LINK_WIRELESS};
use crate::rules::{info_matches, sort_preferred};
use crate::usb_port;
use crate::util::{string_field, value_to_int};
use crate::vendor::read_vendor_query;
use crate::xinput;

/// 配置里的协议名（缺省为 `hid`，统一小写）。
#[must_use]
pub fn protocol_name(cfg: &DeviceConfig) -> String {
    string_field(&cfg.protocol, "name")
        .unwrap_or("hid")
        .to_lowercase()
}

/// 命中 `match` 规则的接口，并按"厂商页优先"排序。
#[must_use]
pub fn candidate_infos(infos: &[HidDeviceInfo], cfg: &DeviceConfig) -> Vec<HidDeviceInfo> {
    let matched: Vec<HidDeviceInfo> = infos
        .iter()
        .filter(|info| info_matches(info, &cfg.match_rules))
        .cloned()
        .collect();
    sort_preferred(matched)
}

/// 读一台设备。
#[must_use]
pub fn read_device(
    cfg: &DeviceConfig,
    infos: &[HidDeviceInfo],
    used_slots: &mut HashSet<u32>,
) -> Reading {
    let mut reading = dispatch(cfg, infos, used_slots);
    // 接收器与有线手柄共享 USB 实例 ID 的设备，用端口判别链路。
    apply_port_link(&mut reading, cfg, infos);
    // 协议自己不知道链路时，才用配置里的静态声明兜底。
    if reading.link.is_empty() {
        if let Some(link) = string_field(&cfg.protocol, "link") {
            reading.link = link.to_string();
        }
    }
    reading
}

/// 用 USB 端口判别链路（飞智 / 迈从类"接收器与有线手柄同实例"的设备）。
///
/// 配置示例：
///
/// ```json
/// "link": {
///   "mode": "port",
///   "wireless_port": "Port_#0011.Hub_#0001",
///   "wired_charging": true
/// }
/// ```
fn apply_port_link(reading: &mut Reading, cfg: &DeviceConfig, infos: &[HidDeviceInfo]) {
    if !reading.ok || !reading.link.is_empty() {
        return;
    }
    let Some(link_cfg) = cfg.protocol.get("link").and_then(Value::as_object) else {
        return;
    };
    if link_cfg.get("mode").and_then(Value::as_str) != Some("port") {
        return;
    }
    let Some(info) = candidate_infos(infos, cfg).into_iter().next() else {
        return;
    };
    // Xbox 兼容手柄的 HID 接口不暴露序列号，此时按 VID:PID 列注册表子键兜底。
    let Some(location) = usb_port::location_from_vid_pid_serial(info.vid, info.pid, &info.serial)
        .or_else(|| usb_port::location_from_vid_pid(info.vid, info.pid))
    else {
        return;
    };
    let wireless_port = link_cfg.get("wireless_port").and_then(Value::as_str);
    if port_is_wireless(&location, wireless_port) {
        reading.link = LINK_WIRELESS.to_string();
    } else {
        reading.link = LINK_WIRED.to_string();
        if is_truthy(link_cfg.get("wired_charging")) {
            // 插线即由 USB 供电，官方驱动也显示充电图标。
            reading.charging = Some(true);
        }
    }
}

/// 端口命中 `wireless_port` 即判为 2.4G；否则是有线。
#[must_use]
fn port_is_wireless(location: &str, wireless_port: Option<&str>) -> bool {
    wireless_port.is_some_and(|port| port == location)
}

/// 按协议名分发；链路兜底在 [`read_device`] 里统一处理。
fn dispatch(
    cfg: &DeviceConfig,
    infos: &[HidDeviceInfo],
    used_slots: &mut HashSet<u32>,
) -> Reading {
    match protocol_name(cfg).as_str() {
        "logitech_hidpp" => read_logitech_device(cfg, infos),
        "xinput" => {
            let slot = cfg
                .protocol
                .get("slot")
                .and_then(value_to_int)
                .and_then(|value| u32::try_from(value).ok());
            xinput::read_device(slot, used_slots)
        }
        "hid" => {
            let mut last = Reading::fail("未检测到设备");
            for info in candidate_infos(infos, cfg).iter().take(4) {
                let reading = read_generic_hid(cfg, info);
                if reading.ok {
                    return reading;
                }
                last = reading;
            }
            last
        }
        "vendor_query" => {
            let mut last = Reading::fail("未检测到设备");
            let candidates: Vec<HidDeviceInfo> = candidate_infos(infos, cfg)
                .into_iter()
                .filter(|info| info.usage_page >= 0xFF00)
                .take(12)
                .collect();
            for info in &candidates {
                let reading = read_vendor_query(cfg, info);
                if reading.ok {
                    return reading;
                }
                last = reading;
            }
            last
        }
        other => Reading::fail(format!("未知协议 {other}")),
    }
}

/// 罗技：多接口依次尝试，有线通道优先。
fn read_logitech_device(cfg: &DeviceConfig, infos: &[HidDeviceInfo]) -> Reading {
    let mut sleeping: Option<Reading> = None;
    let mut detected: Option<Reading> = None;
    let mut wireless_ok: Option<Reading> = None;
    for info in candidate_infos(infos, cfg).iter().take(4) {
        let reading = read_logitech(cfg, info);
        if reading.ok {
            // 同时存在无线接收器和有线接口时优先有线，避免插线充电仍显示 2.4G。
            if reading.link == LINK_WIRED {
                return reading;
            }
            if wireless_ok.is_none() {
                wireless_ok = Some(reading);
            }
            continue;
        }
        if reading.sleeping {
            // 这一路休眠不代表别的路不行：插线时鼠标应答在索引 0xFF 上。
            if sleeping.is_none() {
                sleeping = Some(reading);
            }
            continue;
        }
        if detected.is_none() {
            detected = Some(reading);
        }
    }
    wireless_ok
        .or(sleeping)
        .or(detected)
        .unwrap_or_else(|| Reading::fail("未找到可用的 HID++ 接口"))
}

/// 配置里的 `protocol` 段是否为演示协议。
#[must_use]
pub fn is_demo(cfg: &DeviceConfig) -> bool {
    matches!(cfg.protocol.get("name"), Some(Value::String(name)) if name.eq_ignore_ascii_case("demo"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn info(vid: u16, pid: u16, page: u16, interface: i32) -> HidDeviceInfo {
        HidDeviceInfo {
            path: String::new(),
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

    fn device(protocol: Value, rules: Value) -> DeviceConfig {
        DeviceConfig {
            id: String::from("test"),
            device_type: String::from("mouse"),
            display_name: String::from("测试"),
            subtitle: String::new(),
            enabled: true,
            match_rules: rules.as_object().cloned().unwrap_or_default(),
            protocol: protocol.as_object().cloned().unwrap_or_default(),
            options: Default::default(),
            notes: String::new(),
            source: String::from("builtin"),
            based_on: String::new(),
        }
    }

    #[test]
    fn protocol_name_defaults_to_hid() {
        assert_eq!(protocol_name(&device(json!({}), json!({}))), "hid");
        assert_eq!(
            protocol_name(&device(json!({"name": "Vendor_Query"}), json!({}))),
            "vendor_query"
        );
    }

    #[test]
    fn candidates_filter_and_sort() {
        let cfg = device(json!({"name": "hid"}), json!({"vid": 0x046D}));
        let infos = vec![
            info(0x046D, 1, 0x0001, 0),
            info(0x046D, 2, 0xFF00, 3),
            info(0x1234, 3, 0xFF00, 1),
            info(0x046D, 4, 0xFF00, 2),
        ];
        let candidates = candidate_infos(&infos, &cfg);
        assert_eq!(candidates.len(), 3);
        assert_eq!(candidates[0].pid, 4);
        assert_eq!(candidates[1].pid, 2);
        assert_eq!(candidates[2].pid, 1);
    }

    #[test]
    fn unknown_protocol_fails_clearly() {
        let cfg = device(json!({"name": "bluetooth"}), json!({"vid": 1}));
        let reading = read_device(&cfg, &[], &mut HashSet::new());
        assert!(!reading.ok);
        assert!(reading.detail.contains("未知协议"), "{}", reading.detail);
    }

    #[test]
    fn static_link_is_applied_only_when_protocol_has_no_answer() {
        let cfg = device(
            json!({"name": "xinput", "link": "wired"}),
            json!({}),
        );
        // 没有手柄时是失败读数，但静态链路仍应落到结果上（与 Python 一致）。
        let reading = read_device(&cfg, &[], &mut HashSet::new());
        assert_eq!(reading.link, "wired");
    }

    #[test]
    fn demo_protocol_is_recognized() {
        assert!(is_demo(&device(json!({"name": "demo"}), json!({}))));
        assert!(!is_demo(&device(json!({"name": "hid"}), json!({}))));
    }

    #[test]
    fn port_wireless_decision() {
        assert!(port_is_wireless(
            "Port_#0011.Hub_#0001",
            Some("Port_#0011.Hub_#0001")
        ));
        assert!(!port_is_wireless(
            "Port_#0012.Hub_#0001",
            Some("Port_#0011.Hub_#0001")
        ));
        assert!(!port_is_wireless("Port_#0011.Hub_#0001", None));
    }

    #[test]
    fn port_link_without_infos_leaves_reading_untouched() {
        let cfg = device(
            json!({"name": "hid", "link": {"mode": "port", "wireless_port": "x"}}),
            json!({"vid": 1}),
        );
        let mut reading = Reading::success(50, None, "hid", "");
        apply_port_link(&mut reading, &cfg, &[]);
        assert!(reading.link.is_empty());
        assert_eq!(reading.charging, None);
    }

    #[test]
    fn port_link_ignores_other_modes() {
        let cfg = device(
            json!({"name": "hid", "link": {"mode": "static", "wireless_port": "x"}}),
            json!({"vid": 1}),
        );
        let mut reading = Reading::success(50, None, "hid", "");
        apply_port_link(&mut reading, &cfg, &[]);
        assert!(reading.link.is_empty());
    }

    #[test]
    fn port_link_does_not_override_existing_link() {
        let cfg = device(
            json!({"name": "hid", "link": {"mode": "port", "wireless_port": "x"}}),
            json!({"vid": 1}),
        );
        let mut reading = Reading::success(50, None, "hid", "");
        reading.link = LINK_WIRED.to_string();
        apply_port_link(&mut reading, &cfg, &[]);
        assert_eq!(reading.link, LINK_WIRED);
    }
}

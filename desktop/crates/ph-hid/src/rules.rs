//! 配置匹配与接口排序（对应 Python 的 `DeviceRegistry.matches` / `sort_preferred`）。

use serde_json::{Map, Value};

use crate::info::HidDeviceInfo;
use crate::util::{int_list, string_list};

/// 按 `match` 规则判断一条 HID 设备信息是否命中。
///
/// 规则为空时返回 `false` —— 与 Python 版一致：没有匹配条件的设备不会被误认。
#[must_use]
pub fn info_matches(info: &HidDeviceInfo, rules: &Map<String, Value>) -> bool {
    if rules.is_empty() {
        return false;
    }
    let vids = int_list(rules.get("vid"));
    let pids = int_list(rules.get("pid"));
    let pages = int_list(rules.get("usage_page"));
    let names = string_list(rules.get("product_contains"));

    if !vids.is_empty() && !vids.contains(&i64::from(info.vid)) {
        return false;
    }
    if !pids.is_empty() && !pids.contains(&i64::from(info.pid)) {
        return false;
    }
    if !pages.is_empty() && !pages.contains(&i64::from(info.usage_page)) {
        return false;
    }
    if !names.is_empty() {
        let haystack = format!("{} {}", info.product, info.manufacturer).to_lowercase();
        let hit = names
            .iter()
            .filter(|name| !name.is_empty())
            .any(|name| haystack.contains(&name.to_lowercase()));
        if !hit {
            return false;
        }
    }
    true
}

/// 优先厂商自定义 Usage Page，其次按接口号升序。
#[must_use]
pub fn sort_preferred(mut infos: Vec<HidDeviceInfo>) -> Vec<HidDeviceInfo> {
    infos.sort_by_key(|info| (u8::from(!info.is_vendor_page()), info.interface));
    infos
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn info(vid: u16, pid: u16, page: u16, product: &str) -> HidDeviceInfo {
        HidDeviceInfo {
            path: String::new(),
            vid,
            pid,
            product: product.to_string(),
            manufacturer: String::from("Logitech"),
            serial: String::new(),
            usage_page: page,
            usage: 0,
            interface: 0,
            release: 0,
        }
    }

    fn rules(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn empty_rules_never_match() {
        assert!(!info_matches(&info(1, 2, 0, ""), &rules(json!({}))));
    }

    #[test]
    fn vid_pid_and_page_match() {
        let item = info(0x046D, 0xC547, 0xFF00, "USB Receiver");
        assert!(info_matches(&item, &rules(json!({"vid": 0x046D}))));
        assert!(info_matches(&item, &rules(json!({"pid": "0xC547"}))));
        assert!(info_matches(
            &item,
            &rules(json!({"vid": [0x1234, 0x046D], "usage_page": 0xFF00}))
        ));
        assert!(!info_matches(&item, &rules(json!({"vid": 0x1234}))));
        assert!(!info_matches(&item, &rules(json!({"pid": [0x1111]}))));
        assert!(!info_matches(&item, &rules(json!({"usage_page": 1}))));
    }

    #[test]
    fn product_contains_searches_product_and_manufacturer() {
        let item = info(1, 2, 0, "USB Receiver");
        assert!(info_matches(&item, &rules(json!({"product_contains": "receiver"}))));
        assert!(info_matches(&item, &rules(json!({"product_contains": "logi"}))));
        assert!(!info_matches(&item, &rules(json!({"product_contains": "keyboard"}))));
    }

    #[test]
    fn vendor_pages_sort_first_then_interface() {
        let items = vec![
            info(1, 2, 0x0001, "a"),
            info(1, 3, 0xFF00, "b"),
            info(1, 4, 0xFF00, "c"),
        ];
        let mut items = items;
        items[1].interface = 5;
        items[2].interface = 1;
        let sorted = sort_preferred(items);
        assert_eq!(sorted[0].pid, 4);
        assert_eq!(sorted[1].pid, 3);
        assert_eq!(sorted[2].pid, 2);
    }
}

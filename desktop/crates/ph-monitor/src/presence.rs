//! 在线判定：断连多久之后，这台设备的托盘图标就不该再占坑位。
//!
//! 首页卡片始终保留，不按断连收起；只有托盘图标按这套规则自动收起。
//! 刻意做成纯函数：托盘与测试共用同一套规则，可脱离硬件单测
//! （喂几个 [`Snapshot`] 就能验收）。

use std::collections::HashMap;

use ph_core::config::DeviceConfig;
use ph_core::prefs::Preferences;

use crate::model::Snapshot;

/// 距最后一次"看见"这台设备过了多少秒；从未见过返回无穷大。
#[must_use]
pub fn offline_seconds(snapshot: &Snapshot, now: f64) -> f64 {
    let anchor = if snapshot.last_seen != 0.0 {
        snapshot.last_seen
    } else {
        snapshot.updated_at
    };
    if anchor == 0.0 {
        return f64::INFINITY;
    }
    (now - anchor).max(0.0)
}

/// 这台设备是否还应出现在界面上。
///
/// `last_seen` 是偏好里持久化的"最后一次看见"时间，只在还没有快照时
/// （刚启动、首轮扫描未完成）兜底使用 —— 否则重启会把断连计时清零。
#[must_use]
pub fn is_present(
    snapshot: Option<&Snapshot>,
    now: f64,
    hide_seconds: i64,
    last_seen: Option<f64>,
) -> bool {
    let anchor = match snapshot {
        Some(snapshot) => {
            if snapshot.online || snapshot.sleeping {
                return true;
            }
            if snapshot.last_seen != 0.0 {
                snapshot.last_seen
            } else {
                snapshot.updated_at
            }
        }
        None => last_seen.unwrap_or(0.0),
    };
    if hide_seconds < 0 {
        return true;
    }
    if anchor == 0.0 {
        return true;
    }
    (now - anchor).max(0.0) < hide_seconds as f64
}

/// 实际生效的收起时长（秒）；关闭自动收起时返回 `-1`（永不收起）。
///
/// `0` 是合法值，表示断连后立刻收起 —— 与「永不收起」必须区分开，
/// 所以关开关用负数表达，而不是复用 0。
#[must_use]
pub fn effective_hide_seconds(prefs: &Preferences) -> i64 {
    if !prefs.auto_hide_offline {
        return -1;
    }
    prefs.offline_hide_seconds
}

/// 这台设备的托盘图标是否还在：在线 / 休眠始终在，其余按「断连多久后收起」判定。
#[must_use]
pub fn tray_present(
    device: &DeviceConfig,
    snapshot: Option<&Snapshot>,
    prefs: &Preferences,
    now: f64,
) -> bool {
    is_present(
        snapshot,
        now,
        effective_hide_seconds(prefs),
        prefs.last_seen.get(&device.id).copied(),
    )
}

/// 按「自动收起断连设备」规则过滤出仍应在托盘显示的已启用设备。
#[must_use]
pub fn filter_tray_visible<'a>(
    devices: &'a [DeviceConfig],
    snapshots: &HashMap<String, Snapshot>,
    prefs: &Preferences,
    now: f64,
) -> Vec<&'a DeviceConfig> {
    devices
        .iter()
        .filter(|device| {
            device.enabled && tray_present(device, snapshots.get(&device.id), prefs, now)
        })
        .collect()
}

/// 按用户自定义顺序排列设备；未列出的保持原有相对顺序。
#[must_use]
pub fn ordered_devices<'a>(
    devices: &[&'a DeviceConfig],
    prefs: &Preferences,
) -> Vec<&'a DeviceConfig> {
    if prefs.device_order.is_empty() {
        return devices.to_vec();
    }
    let rank: HashMap<&str, usize> = prefs
        .device_order
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect();
    let fallback = rank.len();
    let mut ranked: Vec<(usize, usize, &DeviceConfig)> = devices
        .iter()
        .copied()
        .enumerate()
        .map(|(index, device)| {
            (
                rank.get(device.id.as_str()).copied().unwrap_or(fallback),
                index,
                device,
            )
        })
        .collect();
    ranked.sort_by_key(|(rank, index, _)| (*rank, *index));
    ranked.into_iter().map(|(_, _, device)| device).collect()
}

/// 托盘可见设备：剔除被用户隐藏的设备（首页始终显示，不受此影响）。
#[must_use]
pub fn tray_visible_devices<'a>(
    devices: &[&'a DeviceConfig],
    prefs: &Preferences,
) -> Vec<&'a DeviceConfig> {
    devices
        .iter()
        .copied()
        .filter(|device| !prefs.tray_hidden_devices.contains(&device.id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ph_core::config::{BUNDLED_DEVICES_JSON, DeviceRegistry};

    fn device(id: &str, enabled: bool) -> DeviceConfig {
        DeviceConfig {
            id: id.to_string(),
            device_type: String::from("mouse"),
            display_name: id.to_string(),
            subtitle: String::new(),
            enabled,
            match_rules: Default::default(),
            protocol: Default::default(),
            options: Default::default(),
            notes: String::new(),
            source: String::from("builtin"),
            based_on: String::new(),
        }
    }

    fn online(id: &str, last_seen: f64) -> Snapshot {
        Snapshot {
            device_id: id.to_string(),
            online: true,
            last_seen,
            ..Snapshot::empty(id)
        }
    }

    fn offline(id: &str, last_seen: f64) -> Snapshot {
        Snapshot {
            device_id: id.to_string(),
            online: false,
            last_seen,
            ..Snapshot::empty(id)
        }
    }

    #[test]
    fn offline_seconds_uses_last_seen_then_updated_at() {
        let mut item = offline("d", 100.0);
        assert_eq!(offline_seconds(&item, 160.0), 60.0);
        item.last_seen = 0.0;
        item.updated_at = 120.0;
        assert_eq!(offline_seconds(&item, 160.0), 40.0);
        item.updated_at = 0.0;
        assert!(offline_seconds(&item, 160.0).is_infinite());
    }

    #[test]
    fn online_and_sleeping_always_stay_visible() {
        assert!(is_present(Some(&online("d", 1.0)), 9999.0, 10, None));
        let mut sleeping = online("d", 1.0);
        sleeping.sleeping = true;
        assert!(is_present(Some(&sleeping), 9999.0, 10, None));
    }

    #[test]
    fn offline_devices_expire_after_hide_seconds() {
        let item = offline("d", 100.0);
        assert!(is_present(Some(&item), 105.0, 10, None));
        assert!(!is_present(Some(&item), 111.0, 10, None));
        // 关闭自动收起用 -1（永不收起）；0 是「立刻收起」，两者不能混。
        assert!(is_present(Some(&offline("d", 0.0)), 9999.0, -1, None));
    }

    #[test]
    fn missing_snapshot_falls_back_to_persisted_last_seen() {
        assert!(is_present(None, 100.0, 10, None));
        assert!(is_present(None, 100.0, 10, Some(95.0)));
        assert!(!is_present(None, 100.0, 10, Some(80.0)));
    }

    #[test]
    fn future_timestamps_do_not_go_negative() {
        assert!(is_present(Some(&offline("d", 100.0)), 50.0, 10, None));
    }

    #[test]
    fn effective_hide_seconds_respects_switch() {
        let mut prefs = Preferences::default();
        assert_eq!(effective_hide_seconds(&prefs), 600);
        prefs.offline_hide_seconds = 0;
        assert_eq!(effective_hide_seconds(&prefs), 0, "0 = 立刻收起");
        prefs.auto_hide_offline = false;
        assert_eq!(
            effective_hide_seconds(&prefs),
            -1,
            "关掉自动收起时用 -1 表达「永不收起」，不能和立刻收起混成一个值"
        );
    }

    /// 「立刻」：一断开（同一时刻也算）就不在托盘显示；关掉开关才永不收起。
    #[test]
    fn zero_seconds_hides_the_icon_as_soon_as_it_disconnects() {
        let item = offline("d", 100.0);
        assert!(
            !is_present(Some(&item), 100.0, 0, None),
            "0 秒必须立刻收起，不能等价于永不收起"
        );
        assert!(is_present(Some(&online("d", 100.0)), 100.0, 0, None), "在线仍要显示");
        assert!(is_present(Some(&item), 9999.0, -1, None), "-1 才是永不收起");
    }

    #[test]
    fn tray_filter_follows_expiry_and_enabled() {
        let devices = vec![device("a", true), device("b", true), device("c", false)];
        let mut snapshots = HashMap::new();
        snapshots.insert("a".to_string(), online("a", 100.0));
        snapshots.insert("b".to_string(), offline("b", 100.0));
        let prefs = Preferences {
            offline_hide_seconds: 10,
            ..Preferences::default()
        };

        let visible = filter_tray_visible(&devices, &snapshots, &prefs, 105.0);
        assert_eq!(
            visible.iter().map(|device| device.id.as_str()).collect::<Vec<_>>(),
            vec!["a", "b"]
        );
        let visible = filter_tray_visible(&devices, &snapshots, &prefs, 120.0);
        assert_eq!(
            visible.iter().map(|device| device.id.as_str()).collect::<Vec<_>>(),
            vec!["a"]
        );
    }

    #[test]
    fn legacy_keep_visible_option_no_longer_keeps_tray_icon() {
        let mut pad = device("pad", true);
        pad.options
            .insert("keep_visible".into(), serde_json::Value::Bool(true));
        let devices = vec![pad, device("b", true)];
        let mut snapshots = HashMap::new();
        snapshots.insert("pad".to_string(), offline("pad", 100.0));
        snapshots.insert("b".to_string(), offline("b", 100.0));
        let prefs = Preferences {
            offline_hide_seconds: 10,
            ..Preferences::default()
        };

        let visible = filter_tray_visible(&devices, &snapshots, &prefs, 500.0);
        assert!(
            visible.is_empty(),
            "所有设备都按断连时长收起托盘图标；首页卡片保留不靠这个旧选项"
        );
    }

    #[test]
    fn ordering_follows_device_order_then_original_position() {
        let devices = [device("a", true), device("b", true), device("c", true)];
        let refs: Vec<&DeviceConfig> = devices.iter().collect();
        let prefs = Preferences {
            device_order: vec!["c".into(), "a".into()],
            ..Preferences::default()
        };
        let ordered = ordered_devices(&refs, &prefs);
        assert_eq!(
            ordered.iter().map(|device| device.id.as_str()).collect::<Vec<_>>(),
            vec!["c", "a", "b"]
        );

        let prefs = Preferences::default();
        let ordered = ordered_devices(&refs, &prefs);
        assert_eq!(
            ordered.iter().map(|device| device.id.as_str()).collect::<Vec<_>>(),
            vec!["a", "b", "c"]
        );
    }

    #[test]
    fn tray_hides_only_explicitly_hidden_devices() {
        let devices = [device("a", true), device("b", false)];
        let refs: Vec<&DeviceConfig> = devices.iter().collect();
        let prefs = Preferences {
            tray_hidden_devices: vec!["a".into()],
            ..Preferences::default()
        };
        let visible = tray_visible_devices(&refs, &prefs);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, "b");
    }

    #[test]
    fn bundled_registry_still_parses() {
        let registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, None);
        assert!(!registry.devices().is_empty());
    }
}

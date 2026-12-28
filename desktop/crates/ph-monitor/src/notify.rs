//! 低电量提醒的计划与冷却。
//!
//! 规则与 Python 版 `panel._maybe_notify` 一致：
//!
//! * 提醒总开关关闭时不提醒；
//! * 全屏时直接跳过，**不**写冷却时间戳 —— 退出全屏后的下一轮会补上；
//! * 只提醒"在线、读得到电量、未充电、且不高于阈值"的设备；
//! * 同一台设备 30 分钟内只提醒一次。

use std::collections::HashMap;

use ph_core::config::DeviceRegistry;
use ph_core::prefs::Preferences;

use crate::model::Snapshot;

/// 同一台设备的提醒冷却（秒）。
pub const NOTIFY_COOLDOWN: f64 = 1800.0;

/// 一条待显示的提醒。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// 设备 id。
    pub device_id: String,
    /// 标题。
    pub title: String,
    /// 正文。
    pub message: String,
}

/// 提醒计划器：记录每台设备上次提醒的时间。
#[derive(Debug, Clone)]
pub struct Notifier {
    /// 设备 id → 上次提醒的时间戳。
    notified: HashMap<String, f64>,
    /// 冷却时长（秒）。
    cooldown: f64,
}

impl Default for Notifier {
    fn default() -> Self {
        Self::new(NOTIFY_COOLDOWN)
    }
}

impl Notifier {
    /// 用指定冷却时长构造。
    #[must_use]
    pub fn new(cooldown: f64) -> Self {
        Self {
            notified: HashMap::new(),
            cooldown,
        }
    }

    /// 本轮应发出的提醒；会顺手记录时间戳。
    #[must_use]
    pub fn plan(
        &mut self,
        snapshots: &HashMap<String, Snapshot>,
        registry: &DeviceRegistry,
        prefs: &Preferences,
        now: f64,
        muted: bool,
    ) -> Vec<Notice> {
        if !prefs.notifications || muted {
            return Vec::new();
        }
        let threshold = prefs.low_battery_threshold;
        let mut notices = Vec::new();
        for (device_id, snapshot) in snapshots {
            if !snapshot.online || snapshot.sleeping {
                continue;
            }
            let Some(level) = snapshot.level else {
                continue;
            };
            if snapshot.charging == Some(true) {
                continue;
            }
            if i64::from(level) > threshold {
                continue;
            }
            let last = self.notified.get(device_id).copied().unwrap_or(0.0);
            if now - last < self.cooldown {
                continue;
            }
            let Some(cfg) = registry.get(device_id) else {
                continue;
            };
            self.notified.insert(device_id.clone(), now);
            notices.push(Notice {
                device_id: device_id.clone(),
                title: format!("{} 电量偏低", cfg.display_name),
                message: format!("当前 {level}%，建议及时充电。"),
            });
        }
        // 按设备清单顺序发出，多台设备同时低电量时通知顺序与界面上的一致。
        let order: HashMap<&str, usize> = registry
            .devices()
            .iter()
            .enumerate()
            .map(|(index, device)| (device.id.as_str(), index))
            .collect();
        notices.sort_by_key(|notice| {
            order
                .get(notice.device_id.as_str())
                .copied()
                .unwrap_or(usize::MAX)
        });
        notices
    }

    /// 清掉已经不在清单里的设备的冷却记录。
    pub fn prune(&mut self, registry: &DeviceRegistry) {
        self.notified
            .retain(|device_id, _| registry.get(device_id).is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Snapshot;
    use ph_core::config::{DeviceRegistry, BUNDLED_DEVICES_JSON};

    fn registry() -> DeviceRegistry {
        DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, None)
    }

    fn snapshot(level: Option<u8>, charging: Option<bool>, online: bool) -> Snapshot {
        Snapshot {
            online,
            level,
            charging,
            ..Snapshot::empty("logitech-gpx-superlight")
        }
    }

    fn snapshots(item: Snapshot) -> HashMap<String, Snapshot> {
        let mut map = HashMap::new();
        map.insert("logitech-gpx-superlight".to_string(), item);
        map
    }

    #[test]
    fn low_battery_notifies_once_then_cools_down() {
        let registry = registry();
        let prefs = Preferences::default();
        let mut notifier = Notifier::default();
        let map = snapshots(snapshot(Some(15), Some(false), true));

        let first = notifier.plan(&map, &registry, &prefs, 1_700_000_000.0, false);
        assert_eq!(first.len(), 1);
        assert!(first[0].title.contains("罗技 GPW2"));
        assert!(first[0].message.contains("15%"));

        let again = notifier.plan(&map, &registry, &prefs, 1_700_000_100.0, false);
        assert!(again.is_empty());

        let after = notifier.plan(&map, &registry, &prefs, 1_700_000_000.0 + NOTIFY_COOLDOWN, false);
        assert_eq!(after.len(), 1);
    }

    #[test]
    fn charging_online_and_threshold_are_respected() {
        let registry = registry();
        let prefs = Preferences::default();
        let mut notifier = Notifier::default();
        let mut map = snapshots(snapshot(Some(10), Some(true), true));
        assert!(notifier.plan(&map, &registry, &prefs, 1_700_000_000.0, false).is_empty());

        map = snapshots(snapshot(Some(10), Some(false), false));
        assert!(notifier.plan(&map, &registry, &prefs, 1_700_000_000.0, false).is_empty());

        map = snapshots(snapshot(None, Some(false), true));
        assert!(notifier.plan(&map, &registry, &prefs, 1_700_000_000.0, false).is_empty());

        map = snapshots(snapshot(Some(21), Some(false), true));
        assert!(notifier.plan(&map, &registry, &prefs, 1_700_000_000.0, false).is_empty());

        map = snapshots(snapshot(Some(20), Some(false), true));
        assert_eq!(notifier.plan(&map, &registry, &prefs, 1_700_000_000.0, false).len(), 1);
    }

    #[test]
    fn global_switch_and_fullscreen_mute() {
        let registry = registry();
        let mut notifier = Notifier::default();
        let map = snapshots(snapshot(Some(5), Some(false), true));

        let prefs = Preferences {
            notifications: false,
            ..Preferences::default()
        };
        assert!(notifier.plan(&map, &registry, &prefs, 1_700_000_000.0, false).is_empty());

        let prefs = Preferences::default();
        assert!(notifier.plan(&map, &registry, &prefs, 1_700_000_000.0, true).is_empty());
        // 静音不消耗冷却：解除静音后立刻能补上。
        assert_eq!(notifier.plan(&map, &registry, &prefs, 1_700_000_010.0, false).len(), 1);
    }

    #[test]
    fn sleeping_devices_are_skipped() {
        let registry = registry();
        let prefs = Preferences::default();
        let mut notifier = Notifier::default();
        let mut item = snapshot(Some(5), Some(false), true);
        item.sleeping = true;
        let map = snapshots(item);
        assert!(notifier.plan(&map, &registry, &prefs, 1_700_000_000.0, false).is_empty());
    }

    /// 多台设备同时低电量时每台都要有一条提醒（不能合并或漏掉），顺序跟设备清单一致。
    #[test]
    fn simultaneous_low_battery_devices_each_get_a_notice_in_registry_order() {
        let registry = registry();
        let prefs = Preferences::default();
        let mut notifier = Notifier::default();
        let mut map = HashMap::new();
        for device in registry.devices() {
            map.insert(
                device.id.clone(),
                Snapshot {
                    online: true,
                    level: Some(10),
                    charging: Some(false),
                    ..Snapshot::empty(&device.id)
                },
            );
        }
        let notices = notifier.plan(&map, &registry, &prefs, 1_700_000_000.0, false);
        assert_eq!(notices.len(), registry.devices().len());
        let expected: Vec<&str> = registry
            .devices()
            .iter()
            .map(|device| device.id.as_str())
            .collect();
        let actual: Vec<&str> = notices
            .iter()
            .map(|notice| notice.device_id.as_str())
            .collect();
        assert_eq!(actual, expected);
        for notice in &notices {
            assert!(notice.title.ends_with(" 电量偏低"));
            assert!(notice.message.contains("10%"));
        }
    }

    #[test]
    fn prune_drops_unknown_devices() {
        let registry = registry();
        let prefs = Preferences::default();
        let mut notifier = Notifier::default();
        let map = snapshots(snapshot(Some(5), Some(false), true));
        assert_eq!(notifier.plan(&map, &registry, &prefs, 1_700_000_000.0, false).len(), 1);

        let empty = DeviceRegistry::from_json(
            r#"{"version":"1","devices":[],"types":{}}"#,
            None,
        );
        notifier.prune(&empty);
        assert_eq!(notifier.notified.len(), 0);
    }
}

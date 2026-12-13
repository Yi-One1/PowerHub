//! 后台监测状态机：单轮扫描、失败去抖、离线判定、历史曲线与 `last_seen`。
//!
//! 与 Python 版 `monitor.py` 对齐的要点：
//!
//! * 单轮串行扫描，只打开命中配置的设备，读完立刻关闭（句柄生命周期在 [`ph_hid`] 里）；
//! * 失败两次才判离线；明确"已关闭"（`offline`）立刻离线；
//! * 休眠不是离线：保留上一次电量与链路，只把状态标成休眠；
//! * `last_seen` 在读成功 / 检测到 / 休眠时前进，失败时保持原值；
//! * 历史曲线带时间戳、只记变化值，窗口 24 小时；单点也留，界面靠步进画满整段。

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::Path;

use ph_core::config::{DeviceConfig, DeviceRegistry};
use ph_core::prefs::Preferences;
use ph_hid::info::HidDeviceInfo;
use ph_hid::protocol::{candidate_infos, protocol_name, read_device};
use ph_hid::Reading;

use crate::model::{HistoryPoint, Snapshot};

/// 历史曲线的保留窗口：24 小时。
pub const HISTORY_WINDOW_SECS: i64 = 86_400;

/// 历史曲线的硬上限，防止高频抖动把点数堆爆（24h × 每分钟一次）。
pub const HISTORY_MAX_POINTS: usize = 1_440;

/// 监测状态机。
#[derive(Debug, Clone)]
pub struct Monitor {
    registry: DeviceRegistry,
    prefs: Preferences,
    snapshots: HashMap<String, Snapshot>,
    misses: HashMap<String, u32>,
    history: HashMap<String, VecDeque<HistoryPoint>>,
    last_seen: BTreeMap<String, f64>,
}

impl Monitor {
    /// 从设备清单与偏好构造；`last_seen` 从偏好恢复，重启不当成"刚断开"。
    #[must_use]
    pub fn new(registry: DeviceRegistry, prefs: Preferences) -> Self {
        let last_seen = prefs.last_seen.clone();
        Self {
            registry,
            prefs,
            snapshots: HashMap::new(),
            misses: HashMap::new(),
            history: HashMap::new(),
            last_seen,
        }
    }

    /// 当前设备清单。
    #[must_use]
    pub fn registry(&self) -> &DeviceRegistry {
        &self.registry
    }

    /// 当前偏好。
    #[must_use]
    pub fn prefs(&self) -> &Preferences {
        &self.prefs
    }

    /// 最近一轮扫描的结果。
    #[must_use]
    pub fn snapshots(&self) -> &HashMap<String, Snapshot> {
        &self.snapshots
    }

    /// 某台设备的 `last_seen`（调试与测试用）。
    #[must_use]
    pub fn last_seen_of(&self, device_id: &str) -> Option<f64> {
        self.last_seen.get(device_id).copied()
    }

    /// 更新偏好；`last_seen` 只补缺，不覆盖监测过程中已经前进的值。
    pub fn set_prefs(&mut self, prefs: Preferences) {
        for (device_id, seen) in &prefs.last_seen {
            self.last_seen.entry(device_id.clone()).or_insert(*seen);
        }
        self.prefs = prefs;
    }

    /// 替换设备清单（设置页改完开关后由扫描线程每轮同步）。
    pub fn set_registry(&mut self, registry: DeviceRegistry) {
        self.registry = registry;
    }

    /// 扫一轮：对每台启用设备读数并合并成快照。
    pub fn scan_once(
        &mut self,
        infos: &[HidDeviceInfo],
        now: f64,
    ) -> HashMap<String, Snapshot> {
        let devices: Vec<DeviceConfig> = self
            .registry
            .enabled_devices()
            .into_iter()
            .cloned()
            .collect();
        let mut used_slots = HashSet::new();
        let mut result = HashMap::new();
        for device in &devices {
            let reading = self.read_one(device, infos, &mut used_slots);
            let snapshot = self.merge_reading(device, reading, now);
            result.insert(device.id.clone(), snapshot);
        }
        self.prune_seen(&result);
        self.snapshots = result.clone();
        result
    }

    /// 读一台设备；XInput 不依赖 HID 枚举，其余协议先确认接口在。
    fn read_one(
        &mut self,
        cfg: &DeviceConfig,
        infos: &[HidDeviceInfo],
        used_slots: &mut HashSet<u32>,
    ) -> Reading {
        if protocol_name(cfg) != "xinput"
            && candidate_infos(infos, cfg).is_empty()
        {
            return Reading::fail("未检测到设备（检查 2.4G 接收器是否插入）");
        }
        read_device(cfg, infos, used_slots)
    }

    /// 把一次读数合并进状态；这是整层最关键的规则集合。
    pub fn merge_reading(
        &mut self,
        cfg: &DeviceConfig,
        reading: Reading,
        now: f64,
    ) -> Snapshot {
        let previous = self.snapshots.get(&cfg.id).cloned();
        let device_id = cfg.id.clone();
        let seen = self.touch(&device_id, &reading, now);

        if reading.sleeping {
            self.misses.insert(device_id.clone(), 0);
            let history = self.history_list(&device_id);
            return self.store(Snapshot {
                device_id,
                level: previous.as_ref().and_then(|item| item.level),
                charging: previous.as_ref().and_then(|item| item.charging),
                online: true,
                source: previous
                    .as_ref()
                    .map_or_else(|| String::from("none"), |item| item.source.clone()),
                detail: reading.detail,
                updated_at: previous.as_ref().map_or(0.0, |item| item.updated_at),
                history,
                sleeping: true,
                last_seen: seen,
                // 休眠不影响"走哪条链路"，沿用上一次的判断。
                link: previous
                    .as_ref()
                    .map_or_else(String::new, |item| item.link.clone()),
            });
        }

        if reading.ok {
            self.misses.insert(device_id.clone(), 0);
            if let Some(level) = reading.level {
                let at = now as i64;
                let history = self.history.entry(device_id.clone()).or_default();
                if history.back().map(|point| point.1) != Some(level) {
                    history.push_back((at, level));
                }
                // 窗口只留 24h；值一直不变时最老的那一点是"锚"，必须保留
                // （界面从它平铺到当前时刻，这样长期不变的电量也有曲线）。
                while history.len() > HISTORY_MAX_POINTS
                    || (history.len() > 1
                        && history
                            .front()
                            .is_some_and(|point| point.0 < at - HISTORY_WINDOW_SECS))
                {
                    history.pop_front();
                }
            }
            let history = self.history_list(&device_id);
            return self.store(Snapshot {
                device_id,
                level: reading.level,
                charging: reading.charging,
                online: true,
                source: reading.source,
                detail: reading.detail,
                updated_at: now,
                history,
                sleeping: false,
                last_seen: seen,
                link: reading.link,
            });
        }

        if reading.detected {
            // 设备在，但协议读不到电量：保持在线，只是没有数值。
            self.misses.insert(device_id.clone(), 0);
            let link = if reading.link.is_empty() {
                previous.as_ref().map_or_else(String::new, |item| item.link.clone())
            } else {
                reading.link
            };
            let history = self.history_list(&device_id);
            return self.store(Snapshot {
                device_id,
                level: None,
                charging: reading.charging,
                online: true,
                source: String::from("none"),
                detail: reading.detail,
                updated_at: previous.as_ref().map_or(0.0, |item| item.updated_at),
                history,
                sleeping: false,
                last_seen: seen,
                link,
            });
        }

        if reading.offline {
            // 明确判定为"设备已关闭"：立刻置为未连接，不走连续两次失败的去抖。
            self.misses.insert(device_id.clone(), 0);
            let history = self.history_list(&device_id);
            return self.store(Snapshot {
                device_id,
                level: None,
                charging: None,
                online: false,
                source: String::from("none"),
                detail: reading.detail,
                updated_at: previous.as_ref().map_or(0.0, |item| item.updated_at),
                history,
                sleeping: false,
                last_seen: seen,
                link: String::new(),
            });
        }

        // 普通失败：第一次失败先保持上一次状态，连续两次才判离线。
        let misses = self.misses.get(&device_id).copied().unwrap_or(0) + 1;
        self.misses.insert(device_id.clone(), misses);
        let online = misses < 2
            && previous
                .as_ref()
                .is_some_and(|item| item.level.is_some());
        let history = self.history_list(&device_id);
        // 失败时链路沿用上一次的判断（与 Python 一致：失败读数里的静态 link 不作数）。
        let link = previous
            .as_ref()
            .map_or_else(String::new, |item| item.link.clone());
        self.store(Snapshot {
            device_id,
            level: previous.as_ref().and_then(|item| item.level),
            charging: previous.as_ref().and_then(|item| item.charging),
            online,
            source: String::from("none"),
            detail: if reading.detail.is_empty() {
                previous.as_ref().map_or_else(String::new, |item| item.detail.clone())
            } else {
                reading.detail
            },
            updated_at: previous.as_ref().map_or(0.0, |item| item.updated_at),
            history,
            sleeping: false,
            last_seen: seen,
            link,
        })
    }

    /// 维护 `last_seen`：读成功 / 设备在但读不到 / 休眠都算"看见"。
    fn touch(&mut self, device_id: &str, reading: &Reading, now: f64) -> f64 {
        let mut seen = self.last_seen.get(device_id).copied().unwrap_or(now);
        if reading.ok || reading.detected || reading.sleeping {
            seen = now;
        }
        self.last_seen.insert(device_id.to_string(), seen);
        seen
    }

    /// 把快照写进本轮状态并返回。
    fn store(&mut self, snapshot: Snapshot) -> Snapshot {
        self.snapshots.insert(snapshot.device_id.clone(), snapshot.clone());
        snapshot
    }

    /// 取历史曲线的拷贝。
    fn history_list(&self, device_id: &str) -> Vec<HistoryPoint> {
        self.history
            .get(device_id)
            .map(|history| history.iter().copied().collect())
            .unwrap_or_default()
    }

    /// 设备被删掉后，它的"最后出现时间"与历史曲线都没必要一直留着。
    fn prune_seen(&mut self, result: &HashMap<String, Snapshot>) {
        self.last_seen
            .retain(|device_id, _| result.contains_key(device_id));
        self.history
            .retain(|device_id, _| result.contains_key(device_id));
    }

    /// 把离线设备的最后出现时间写进偏好，供下次启动延续断连计时。
    ///
    /// 只记 `online=false` 且非休眠的设备：在线设备重启后会被首轮扫描重新看见。
    /// 内容没变化时不写盘；返回是否发生了写入。
    pub fn remember_offline(&mut self, prefs_path: &Path) -> bool {
        let mut offline = BTreeMap::new();
        for (device_id, snapshot) in &self.snapshots {
            if snapshot.last_seen == 0.0 {
                continue;
            }
            if snapshot.online || snapshot.sleeping {
                continue;
            }
            offline.insert(device_id.clone(), snapshot.last_seen);
        }
        if offline == self.prefs.last_seen {
            return false;
        }
        self.prefs.last_seen = offline;
        // 与 Python 一致：写盘失败不改变"内容已变化"的返回值。
        let _ = self.prefs.save(prefs_path);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ph_core::config::DeviceRegistry;
    use ph_hid::LINK_WIRELESS;

    fn registry() -> DeviceRegistry {
        DeviceRegistry::from_json(
            r#"{"version":"1.0","devices":[],"types":{}}"#,
            None,
        )
    }

    fn device(id: &str) -> DeviceConfig {
        DeviceConfig {
            id: id.to_string(),
            device_type: String::from("mouse"),
            display_name: id.to_string(),
            subtitle: String::new(),
            enabled: true,
            match_rules: Default::default(),
            protocol: Default::default(),
            options: Default::default(),
            notes: String::new(),
            source: String::from("builtin"),
            based_on: String::new(),
        }
    }

    fn monitor() -> Monitor {
        Monitor::new(registry(), Preferences::default())
    }

    fn ok(level: u8) -> Reading {
        let mut reading = Reading::success(level, Some(false), "hidpp", "ok");
        reading.link = String::from(LINK_WIRELESS);
        reading
    }

    #[test]
    fn successful_reading_updates_snapshot_and_history() {
        let mut monitor = monitor();
        let cfg = device("mouse");
        let snapshot = monitor.merge_reading(&cfg, ok(80), 100.0);
        assert!(snapshot.online);
        assert_eq!(snapshot.level, Some(80));
        assert_eq!(snapshot.updated_at, 100.0);
        assert_eq!(snapshot.last_seen, 100.0);
        assert_eq!(snapshot.history, vec![(100, 80)]);
        assert_eq!(snapshot.link, LINK_WIRELESS);
    }

    #[test]
    fn history_only_records_changes_and_keeps_order() {
        let mut monitor = monitor();
        let cfg = device("mouse");
        monitor.merge_reading(&cfg, ok(80), 100.0);
        monitor.merge_reading(&cfg, ok(80), 160.0);
        let snapshot = monitor.merge_reading(&cfg, ok(79), 220.0);
        assert_eq!(snapshot.history, vec![(100, 80), (220, 79)]);
        assert_eq!(snapshot.updated_at, 220.0);
    }

    #[test]
    fn history_keeps_24h_window_and_anchor() {
        let mut monitor = monitor();
        let cfg = device("mouse");
        monitor.merge_reading(&cfg, ok(90), 1_000.0);
        // 24 小时内电量不变：不新增点，最老的一点作为锚继续留着。
        let snapshot = monitor.merge_reading(&cfg, ok(90), 87_000.0);
        assert_eq!(snapshot.history, vec![(1_000, 90)]);
        // 超过 24 小时后开始掉电：旧锚点被丢，新点接管整段。
        let snapshot = monitor.merge_reading(&cfg, ok(88), 91_000.0);
        assert_eq!(snapshot.history, vec![(91_000, 88)]);
    }

    #[test]
    fn history_caps_runaway_points() {
        let mut monitor = monitor();
        let cfg = device("mouse");
        for index in 0..(HISTORY_MAX_POINTS as u32 + 10) {
            let level = 60 + u8::try_from(index % 40).unwrap();
            monitor.merge_reading(&cfg, ok(level), 1_000.0 + f64::from(index));
        }
        let snapshot = monitor.snapshots().get("mouse").unwrap();
        assert_eq!(snapshot.history.len(), HISTORY_MAX_POINTS);
    }

    #[test]
    fn sleeping_keeps_previous_values_and_link() {
        let mut monitor = monitor();
        let cfg = device("mouse");
        monitor.merge_reading(&cfg, ok(80), 100.0);
        let mut sleeping = Reading::fail_sleeping("睡");
        sleeping.link = String::new();
        let snapshot = monitor.merge_reading(&cfg, sleeping, 160.0);
        assert!(snapshot.online);
        assert!(snapshot.sleeping);
        assert_eq!(snapshot.level, Some(80));
        assert_eq!(snapshot.updated_at, 100.0);
        assert_eq!(snapshot.last_seen, 160.0);
        assert_eq!(snapshot.link, LINK_WIRELESS);
        assert_eq!(snapshot.history, vec![(100, 80)]);
    }

    #[test]
    fn detected_device_stays_online_without_level() {
        let mut monitor = monitor();
        let cfg = device("mouse");
        monitor.merge_reading(&cfg, ok(80), 100.0);
        let mut detected = Reading::detected("在但读不到");
        detected.charging = Some(true);
        detected.link = String::from(LINK_WIRELESS);
        let snapshot = monitor.merge_reading(&cfg, detected, 160.0);
        assert!(snapshot.online);
        assert_eq!(snapshot.level, None);
        assert_eq!(snapshot.charging, Some(true));
        assert_eq!(snapshot.source, "none");
        // 读不到电量的这一轮不清历史：曲线留着，界面照常能画上一段。
        assert_eq!(snapshot.history, vec![(100, 80)]);
        assert_eq!(snapshot.last_seen, 160.0);
    }

    #[test]
    fn offline_reading_is_immediate() {
        let mut monitor = monitor();
        let cfg = device("mouse");
        monitor.merge_reading(&cfg, ok(80), 100.0);
        let snapshot = monitor.merge_reading(&cfg, Reading::offline("已关闭"), 160.0);
        assert!(!snapshot.online);
        assert_eq!(snapshot.level, None);
        assert_eq!(snapshot.history, vec![(100, 80)]);
    }

    #[test]
    fn generic_failure_needs_two_misses_before_offline() {
        let mut monitor = monitor();
        let cfg = device("mouse");
        monitor.merge_reading(&cfg, ok(80), 100.0);

        let first = monitor.merge_reading(&cfg, Reading::fail("没读到"), 160.0);
        assert!(first.online);
        assert_eq!(first.level, Some(80));
        assert_eq!(first.last_seen, 100.0);

        let second = monitor.merge_reading(&cfg, Reading::fail("没读到"), 220.0);
        assert!(!second.online);
        assert_eq!(second.level, Some(80));
    }

    #[test]
    fn four_misses_keep_history_anchor() {
        let mut monitor = monitor();
        let cfg = device("mouse");
        monitor.merge_reading(&cfg, ok(80), 100.0);
        for index in 0..4 {
            monitor.merge_reading(&cfg, Reading::fail("没读到"), 160.0 + index as f64);
        }
        let snapshot = monitor.snapshots().get("mouse").unwrap();
        // 连续四次失败不再清历史：设备回来时曲线能接着看，不用从零开始。
        assert_eq!(snapshot.history, vec![(100, 80)]);
    }

    #[test]
    fn first_failure_uses_now_as_last_seen_baseline() {
        let mut monitor = monitor();
        let cfg = device("mouse");
        let snapshot = monitor.merge_reading(&cfg, Reading::fail("没读到"), 500.0);
        assert!(!snapshot.online);
        assert_eq!(snapshot.last_seen, 500.0);
        assert_eq!(monitor.last_seen_of("mouse"), Some(500.0));
    }

    #[test]
    fn scan_prunes_last_seen_of_removed_devices() {
        let mut monitor = monitor();
        monitor.last_seen.insert("gone".into(), 1.0);
        let result = monitor.scan_once(&[], 100.0);
        assert!(result.is_empty());
        assert_eq!(monitor.last_seen_of("gone"), None);
    }

    #[test]
    fn remember_offline_persists_only_offline_devices() {
        let mut monitor = monitor();
        let dir = std::env::temp_dir().join(format!(
            "ph-monitor-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).expect("建临时目录");
        let path = dir.join("preferences.json");

        let online_cfg = device("online");
        let offline_cfg = device("offline");
        monitor.merge_reading(&online_cfg, ok(90), 100.0);
        monitor.merge_reading(&offline_cfg, Reading::offline("已关闭"), 100.0);

        assert!(monitor.remember_offline(&path));
        assert_eq!(monitor.prefs().last_seen.get("offline"), Some(&100.0));
        assert!(!monitor.prefs().last_seen.contains_key("online"));

        let loaded = Preferences::load(&path, monitor.registry());
        assert_eq!(loaded.last_seen.get("offline"), Some(&100.0));

        // 内容没变化时不再写盘。
        assert!(!monitor.remember_offline(&path));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_prefs_does_not_rewind_seen_timestamps() {
        let mut monitor = monitor();
        let cfg = device("mouse");
        monitor.merge_reading(&cfg, ok(80), 500.0);

        let mut prefs = Preferences::default();
        prefs.last_seen.insert("mouse".into(), 100.0);
        monitor.set_prefs(prefs);
        assert_eq!(monitor.last_seen_of("mouse"), Some(500.0));
    }
}

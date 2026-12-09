//! 后台扫描线程：定时枚举设备 → 合并成快照 → 刷新托盘与提醒。
//!
//! 与 Python 的 `Monitor(QThread)` 对应，但把"界面更新"交给 [`crate::ui`]：
//! 本模块只产出数据，不直接碰窗口。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ph_core::config::{DeviceConfig, DeviceRegistry};
use ph_core::prefs::Preferences;
use ph_hid::info::enumerate_devices;
use ph_monitor::presence;
use ph_monitor::{Monitor, Snapshot};
use ph_shell::icon::{render_battery_icon, IconSpec};
use ph_shell::{fullscreen, logging};

use crate::shared::Shared;
use crate::ui::{TrayItem, Window};

/// 托盘图标尺寸（Windows 会按 DPI 缩放）。
pub const TRAY_ICON_SIZE: u32 = 32;

/// 扫描线程的控制句柄。
#[derive(Debug, Clone)]
pub struct ScanWorker {
    /// 手动刷新标志。
    refresh: Arc<AtomicBool>,
    /// 唤醒用的条件变量。
    wake: Arc<Condvar>,
    /// 唤醒锁。
    lock: Arc<Mutex<()>>,
}

impl ScanWorker {
    /// 立即触发一次刷新（与托盘菜单"立即刷新"对应）。
    pub fn refresh(&self) {
        // 先拿锁再置标志：wait_next 在同一把锁下复查，避免丢唤醒。
        let _guard = self.lock.lock().unwrap_or_else(|error| error.into_inner());
        self.refresh.store(true, Ordering::SeqCst);
        self.wake.notify_all();
    }
}

/// 启动扫描线程。
pub fn spawn(shared: Arc<Shared>, window: Window) -> ScanWorker {
    let refresh = Arc::new(AtomicBool::new(false));
    let lock = Arc::new(Mutex::new(()));
    let wake = Arc::new(Condvar::new());

    let thread_refresh = refresh.clone();
    let thread_lock = lock.clone();
    let thread_wake = wake.clone();
    let _ = std::thread::Builder::new()
        .name(String::from("ph-scan"))
        .spawn(move || run_loop(shared, window, thread_refresh, thread_lock, thread_wake));

    ScanWorker {
        refresh,
        wake,
        lock,
    }
}

/// 线程主体：先扫一轮，然后按刷新间隔等待（可被手动刷新立即唤醒）。
fn run_loop(
    shared: Arc<Shared>,
    window: Window,
    refresh: Arc<AtomicBool>,
    lock: Arc<Mutex<()>>,
    wake: Arc<Condvar>,
) {
    let mut monitor = Monitor::new(shared.registry_snapshot(), shared.prefs_snapshot());
    let mut notifier = ph_monitor::Notifier::default();

    loop {
        let started = std::time::Instant::now();
        let now = unix_seconds();
        let registry = shared.registry_snapshot();
        let prefs = shared.prefs_snapshot();
        monitor.set_registry(registry.clone());
        monitor.set_prefs(prefs.clone());

        let infos = enumerate_devices();
        let snapshots = monitor.scan_once(&infos, now);
        {
            let mut slot = shared
                .snapshots
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            *slot = snapshots.clone();
        }
        let items = tray_items(&registry, &prefs, &snapshots);
        let count = items.len();
        window.update_trays(items);
        window.emit_state(shared.state());

        let muted = prefs.mute_in_fullscreen && fullscreen::foreground_is_fullscreen();
        let notices = notifier.plan(&snapshots, &registry, &prefs, now, muted);
        for notice in &notices {
            logging::note(
                ph_core::LOG_FILE_NAME,
                "提醒",
                &format!("{}：{}", notice.title, notice.message),
            );
            window.notify(&notice.title, &notice.message);
        }
        notifier.prune(&registry);

        let read = snapshots
            .values()
            .filter(|snapshot| snapshot.level.is_some())
            .count();
        logging::note(
            ph_core::LOG_FILE_NAME,
            "扫描",
            &format!(
                "{} 台设备，{} 台读到电量，托盘 {} 枚，耗时 {} ms",
                snapshots.len(),
                read,
                count,
                started.elapsed().as_millis()
            ),
        );

        wait_next(&refresh, &lock, &wake, prefs.refresh_seconds);
    }
}

/// 等待下一轮：手动刷新立即返回，否则最多等 `refresh_seconds`。
fn wait_next(
    refresh: &Arc<AtomicBool>,
    lock: &Arc<Mutex<()>>,
    wake: &Arc<Condvar>,
    refresh_seconds: i64,
) {
    if refresh.swap(false, Ordering::SeqCst) {
        return;
    }
    let guard = lock.lock().unwrap_or_else(|error| error.into_inner());
    // 拿锁后复查，堵住"置标志与进入等待之间"的竞态。
    if refresh.swap(false, Ordering::SeqCst) {
        return;
    }
    let _ = wake.wait_timeout(guard, Duration::from_secs(refresh_seconds.max(1) as u64));
}

/// 当前时间（秒级，带小数）。
#[must_use]
pub fn unix_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |duration| duration.as_secs_f64())
}

/// 按偏好与快照生成托盘图标序列（顺序与主界面一致）。
#[must_use]
pub fn tray_items(
    registry: &DeviceRegistry,
    prefs: &Preferences,
    snapshots: &HashMap<String, Snapshot>,
) -> Vec<TrayItem> {
    let now = unix_seconds();
    let devices = registry.enabled_devices();
    let devices: Vec<DeviceConfig> = devices.into_iter().cloned().collect();
    let visible = presence::filter_visible(&devices, snapshots, prefs, now);
    let visible = presence::tray_visible_devices(&visible, prefs);
    let ordered = presence::ordered_devices(&visible, prefs);

    if ordered.is_empty() {
        let gray = IconSpec {
            level: None,
            color: "#66666D",
            charging: false,
            show_percent: false,
            offline: true,
        };
        return vec![TrayItem {
            id: String::from("placeholder"),
            tooltip: format!("{} · 未检测到设备", ph_core::full_name()),
            rgba: render_battery_icon(&gray, TRAY_ICON_SIZE),
            size: TRAY_ICON_SIZE,
        }];
    }

    ordered
        .into_iter()
        .map(|device| {
            let color = prefs.color_for_device(&device.id, &device.device_type);
            match snapshots.get(&device.id) {
                Some(snapshot) => {
                    let spec = IconSpec {
                        level: snapshot.display_level(),
                        color: &color,
                        charging: snapshot.display_charging() == Some(true),
                        show_percent: prefs.tray_show_percent,
                        offline: !snapshot.online,
                    };
                    TrayItem {
                        id: device.id.clone(),
                        tooltip: format!(
                            "{}  {}  {}",
                            device.display_name,
                            snapshot
                                .display_level()
                                .map_or_else(|| String::from("--"), |level| format!("{level}%")),
                            snapshot.status_text(prefs.low_battery_threshold)
                        ),
                        rgba: render_battery_icon(&spec, TRAY_ICON_SIZE),
                        size: TRAY_ICON_SIZE,
                    }
                }
                None => {
                    let spec = IconSpec {
                        level: None,
                        color: &color,
                        charging: false,
                        show_percent: prefs.tray_show_percent,
                        offline: true,
                    };
                    TrayItem {
                        id: device.id.clone(),
                        tooltip: format!("{}  --  等待首次扫描", device.display_name),
                        rgba: render_battery_icon(&spec, TRAY_ICON_SIZE),
                        size: TRAY_ICON_SIZE,
                    }
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ph_core::config::BUNDLED_DEVICES_JSON;

    fn registry() -> DeviceRegistry {
        DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, None)
    }

    #[test]
    fn every_enabled_device_gets_a_tray_slot() {
        let registry = registry();
        let prefs = Preferences::default();
        let items = tray_items(&registry, &prefs, &HashMap::new());
        assert_eq!(items.len(), 4, "内置四台设备都应占槽位");
        assert!(items.iter().all(|item| item.rgba.len() == (TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4) as usize));
    }

    #[test]
    fn hidden_devices_are_excluded_from_tray() {
        let registry = registry();
        let prefs = Preferences {
            tray_hidden_devices: vec![String::from("logitech-gpx-superlight")],
            ..Preferences::default()
        };
        let items = tray_items(&registry, &prefs, &HashMap::new());
        assert_eq!(items.len(), 3);
        assert!(!items.iter().any(|item| item.id == "logitech-gpx-superlight"));
    }

    #[test]
    fn offline_device_tooltip_waits_for_first_scan() {
        let registry = registry();
        let prefs = Preferences::default();
        let items = tray_items(&registry, &prefs, &HashMap::new());
        assert!(items[0].tooltip.contains("等待首次扫描"));
        assert_eq!(items[0].id, "logitech-gpx-superlight");
    }

    #[test]
    fn unix_seconds_is_reasonable() {
        assert!(unix_seconds() > 1_700_000_000.0);
    }
}

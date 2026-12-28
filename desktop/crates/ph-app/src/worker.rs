//! 后台扫描线程：定时枚举设备 → 合并成快照 → 刷新托盘与提醒。
//!
//! 与 Python 的 `Monitor(QThread)` 对应，但把"界面更新"交给 [`crate::ui`]：
//! 本模块只产出数据，不直接碰窗口。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ph_core::config::{DeviceConfig, DeviceRegistry};
use ph_core::prefs::{Preferences, THEME_DARK, THEME_SYSTEM};
use ph_hid::info::enumerate_devices;
use ph_monitor::presence;
use ph_monitor::{DeviceState, Monitor, Snapshot};
use ph_shell::icon::{render_battery_icon, tray_style_from, IconSpec, TrayStyle};
use ph_shell::menu::system_is_dark;
use ph_shell::tray::TrayItem;
use ph_shell::{fullscreen, logging};

use crate::shared::Shared;

/// 托盘图标尺寸（Windows 会按 DPI 缩放）。
pub const TRAY_ICON_SIZE: u32 = 32;

/// 扫描结果的去处：托盘、界面、系统提示。
///
/// 主进程实现三个出口：把图标交给托盘、把状态标脏以便界面轮询、把提醒交给系统通知。
pub trait Sink: Send + Sync + 'static {
    /// 本轮托盘图标。
    fn trays(&self, items: Vec<TrayItem>);
    /// 一轮扫描结束：状态已变，界面下一轮轮询就能拿到。
    fn scanned(&self);
    /// 一条系统提示：标题 / 正文之外还要带设备类型与配色，通知图标按设备类型绘制。
    fn notify(&self, notice: &ph_monitor::Notice, device_type: &str, color: &str);
}

/// 任务栏是否为深色（决定状态角标外框反色）。
///
/// `dark` 恒真，`system` 跟随系统，其余（`light` / `custom`）一律按浅色 ——
/// `custom` 是用户自选底色，默认按浅色任务栏处理，白框在浅底上会消失。
#[must_use]
pub fn tray_on_dark(theme: &str) -> bool {
    match theme {
        THEME_DARK => true,
        THEME_SYSTEM => system_is_dark(),
        _ => false,
    }
}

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
    /// 立即触发一次刷新（手动刷新）。
    pub fn refresh(&self) {
        // 先拿锁再置标志：wait_next 在同一把锁下复查，避免丢唤醒。
        let _guard = self.lock.lock().unwrap_or_else(|error| error.into_inner());
        self.refresh.store(true, Ordering::SeqCst);
        self.wake.notify_all();
    }
}

/// 启动扫描线程。
pub fn spawn(shared: Arc<Shared>, sink: Arc<dyn Sink>) -> ScanWorker {
    let refresh = Arc::new(AtomicBool::new(false));
    let lock = Arc::new(Mutex::new(()));
    let wake = Arc::new(Condvar::new());

    let thread_refresh = refresh.clone();
    let thread_lock = lock.clone();
    let thread_wake = wake.clone();
    let _ = std::thread::Builder::new()
        .name(String::from("ph-scan"))
        .spawn(move || run_loop(shared, sink, thread_refresh, thread_lock, thread_wake));

    ScanWorker {
        refresh,
        wake,
        lock,
    }
}

/// 线程主体：先扫一轮，然后按刷新间隔等待（可被手动刷新立即唤醒）。
fn run_loop(
    shared: Arc<Shared>,
    sink: Arc<dyn Sink>,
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
        sink.trays(items);
        sink.scanned();

        let muted = prefs.mute_in_fullscreen && fullscreen::foreground_is_fullscreen();
        let notices = notifier.plan(&snapshots, &registry, &prefs, now, muted);
        for notice in &notices {
            let device_type = registry
                .get(&notice.device_id)
                .map_or("unknown", |cfg| cfg.device_type.as_str());
            let color = prefs.color_for_device(&notice.device_id, device_type);
            logging::note(
                ph_core::LOG_FILE_NAME,
                "提醒",
                &format!("{}：{}", notice.title, notice.message),
            );
            sink.notify(notice, device_type, &color);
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
    let visible = presence::filter_tray_visible(&devices, snapshots, prefs, now);
    let visible = presence::tray_visible_devices(&visible, prefs);
    let ordered = presence::ordered_devices(&visible, prefs);
    let on_dark = tray_on_dark(&prefs.theme);

    if ordered.is_empty() {
        let gray = IconSpec {
            level: None,
            color: "#767676",
            charging: false,
            offline: true,
            // 一台设备都没有时没有"属于谁"的样式，按默认环形的「—」占位。
            style: TrayStyle::Ring,
            on_dark,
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
            // 样式：设备级覆盖 > 类型默认（设备清单）> 数字（口径与偏好层一致）。
            let style = tray_style_from(&prefs.style_for_device(
                &device.id,
                &registry.type_of(device).style,
            ));
            match snapshots.get(&device.id) {
                Some(snapshot) => {
                    let spec = IconSpec {
                        level: snapshot.display_level(),
                        color: &color,
                        // 图标与状态词共用同一优先级：休眠中的旧充电位不再画充电标记。
                        charging: snapshot.state(prefs.low_battery_threshold) == DeviceState::Charging,
                        offline: !snapshot.online,
                        style,
                        on_dark,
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
                        offline: true,
                        style,
                        on_dark,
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
    use ph_core::prefs::{THEME_CUSTOM, THEME_LIGHT};
    use ph_shell::icon::TrayStyle;
    use std::collections::BTreeMap;

    fn registry() -> DeviceRegistry {
        DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, None)
    }

    /// 一台"刚扫过、在线、73%"的设备快照。
    fn online_snapshot(id: &str, level: u8) -> Snapshot {
        let mut snapshot = Snapshot::empty(id);
        snapshot.level = Some(level);
        snapshot.charging = Some(false);
        snapshot.online = true;
        snapshot.last_seen = unix_seconds();
        snapshot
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
    fn tray_icon_auto_hides_offline_device_after_configured_time() {
        let registry = registry();
        let id = "logitech-gpx-superlight";
        let mut snapshots = HashMap::new();
        let mut offline = Snapshot::empty(id);
        offline.online = false;
        offline.last_seen = unix_seconds() - 5.0;
        snapshots.insert(id.to_string(), offline.clone());
        let prefs = Preferences {
            offline_hide_seconds: 10,
            ..Preferences::default()
        };
        let items = tray_items(&registry, &prefs, &snapshots);
        assert!(items.iter().any(|item| item.id == id), "还没到收起时间，图标保留");

        offline.last_seen = unix_seconds() - 60.0;
        snapshots.insert(id.to_string(), offline);
        let items = tray_items(&registry, &prefs, &snapshots);
        assert!(
            !items.iter().any(|item| item.id == id),
            "断连超过设置时长后托盘图标自动收起"
        );

        let mut keep = snapshots.clone();
        let mut online = online_snapshot(id, 50);
        online.online = false;
        online.last_seen = unix_seconds() - 60.0;
        keep.insert(id.to_string(), online);
        let disabled_hide = Preferences {
            auto_hide_offline: false,
            ..prefs
        };
        let items = tray_items(&registry, &disabled_hide, &keep);
        assert!(
            items.iter().any(|item| item.id == id),
            "关闭自动收起后，断连设备也保留托盘图标"
        );
    }

    #[test]
    fn tray_tooltip_uses_unified_state_words() {
        let registry = registry();
        let prefs = Preferences::default();
        let id = "logitech-gpx-superlight";

        let mut low = online_snapshot(id, 8);
        low.link = ph_hid::LINK_WIRELESS.to_string();
        let mut snapshots = HashMap::new();
        snapshots.insert(id.to_string(), low);
        let items = tray_items(&registry, &prefs, &snapshots);
        let item = items.iter().find(|item| item.id == id).unwrap();
        assert!(item.tooltip.contains("低电"), "{}", item.tooltip);
        assert!(!item.tooltip.contains("电量偏低"), "{}", item.tooltip);

        let mut offline = Snapshot::empty(id);
        offline.online = false;
        snapshots.insert(id.to_string(), offline);
        let items = tray_items(&registry, &prefs, &snapshots);
        let item = items.iter().find(|item| item.id == id).unwrap();
        assert!(item.tooltip.contains("已断开"), "{}", item.tooltip);
        assert!(!item.tooltip.contains("未连接"), "{}", item.tooltip);
    }

    #[test]
    fn unix_seconds_is_reasonable() {
        assert!(unix_seconds() > 1_700_000_000.0);
    }

    #[test]
    fn tray_on_dark_maps_every_theme() {
        assert!(tray_on_dark(THEME_DARK), "dark 必须判为深色任务栏");
        assert!(!tray_on_dark(THEME_LIGHT), "light 必须判为浅色");
        assert!(
            !tray_on_dark(THEME_CUSTOM),
            "custom 是用户自选底色，按浅色处理（白框在浅底上会消失）"
        );
        assert_eq!(
            tray_on_dark(THEME_SYSTEM),
            system_is_dark(),
            "system 必须问系统，不许写死"
        );
    }

    #[test]
    fn style_from_prefs_reaches_the_icon_spec() {
        let registry = registry();
        let mouse = "logitech-gpx-superlight";
        // 没设过覆盖：走设备清单里的类型默认（内置为数字）。主题钉成 light，避免依赖本机任务栏明暗。
        let prefs = Preferences {
            theme: String::from(THEME_LIGHT),
            ..Preferences::default()
        };
        let mut snapshots = HashMap::new();
        snapshots.insert(String::from(mouse), online_snapshot(mouse, 73));

        let items = tray_items(&registry, &prefs, &snapshots);
        assert_eq!(items[0].id, mouse, "鼠标排在第一枚");

        let color = prefs.color_for_device(mouse, "mouse");
        let expected = IconSpec {
            level: Some(73),
            color: &color,
            charging: false,
            offline: false,
            style: TrayStyle::Number,
            on_dark: false,
        };
        assert_eq!(
            items[0].rgba,
            render_battery_icon(&expected, TRAY_ICON_SIZE),
            "默认必须是清单里的数字，而不是偏好文件里遗留的旧画法"
        );
        let ring = IconSpec {
            style: TrayStyle::Ring,
            ..expected
        };
        assert_ne!(
            items[0].rgba,
            render_battery_icon(&ring, TRAY_ICON_SIZE),
            "number 与 ring 画出的像素必须不同，否则说明 style 没接线"
        );

        // 设备级覆盖优先于类型默认：这台设备单独设成 bar。
        let overridden = Preferences {
            device_styles: BTreeMap::from([(String::from(mouse), String::from("bar"))]),
            ..prefs.clone()
        };
        let items = tray_items(&registry, &overridden, &snapshots);
        let bar = IconSpec {
            style: TrayStyle::Bar,
            ..expected
        };
        assert_eq!(
            items[0].rgba,
            render_battery_icon(&bar, TRAY_ICON_SIZE),
            "device_styles 必须盖过类型默认"
        );

        // 覆盖值非法时回落到类型默认，而不是停在环形。
        let broken = Preferences {
            device_styles: BTreeMap::from([(String::from(mouse), String::from("spiral"))]),
            ..prefs.clone()
        };
        let items = tray_items(&registry, &broken, &snapshots);
        assert_eq!(
            items[0].rgba,
            render_battery_icon(&expected, TRAY_ICON_SIZE),
            "非法覆盖值要被滤掉，回落到数字"
        );
    }
}

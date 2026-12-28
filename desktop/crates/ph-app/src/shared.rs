//! 主进程这边共享的状态，以及界面转来的设置操作。
//!
//! 分工：
//!
//! * 扫描线程每轮从这里取设备清单与偏好，扫完把快照写回来；
//! * 界面进程的命令在这里改偏好 / 设备清单并落盘，然后唤醒扫描线程；
//! * 状态按需重建：扫描一轮或改过一次设置才重算，轮询本身不烧 CPU。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use ph_core::config::{DeviceRegistry, STYLES};
use ph_core::prefs::{
    Preferences, ACCENT_SYSTEM, BACKGROUND_LIVE_GLASS, BACKGROUND_WHITE, THEME_SYSTEM,
};
use ph_monitor::{presence, Snapshot};
use ph_shell::tray::TrayItem;
use serde_json::{json, Value};

use crate::update::UpdateManager;
use crate::worker::{unix_seconds, ScanWorker};

/// 一条待弹出的系统通知：带上设备类型与配色，通知左侧据此画高清设备图标。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingNotice {
    /// 设备 id。
    pub device_id: String,
    /// 设备类型（mouse / keyboard / headset / gamepad）。
    pub device_type: String,
    /// 设备当前配色（#RRGGBB）。
    pub color: String,
    /// 通知标题。
    pub title: String,
    /// 通知正文。
    pub message: String,
}

/// 共享状态。
pub struct Shared {
    /// 设备清单。
    pub registry: Mutex<DeviceRegistry>,
    /// 用户偏好。
    pub prefs: Mutex<Preferences>,
    /// 最近一轮快照。
    pub snapshots: Mutex<HashMap<String, Snapshot>>,
    /// 数据目录（偏好落盘位置）。
    pub data_dir: PathBuf,
    /// 扫描线程句柄（主进程启动后就有）。
    pub worker: Mutex<Option<ScanWorker>>,
    /// 更新检查状态（节流与下载都在这里）。
    pub update: UpdateManager,
    /// 最近一轮托盘图标：扫描线程写入，主线程取走后交给托盘。
    pub trays: Mutex<Vec<TrayItem>>,
    /// 待弹出的系统通知：扫描线程写入，主线程取走后交给 Windows 通知中心。
    pub notices: Mutex<Vec<PendingNotice>>,
    /// 界面当前页面（界面进程每次切页上报）。
    pub page: Mutex<String>,
    /// 界面还没连上时要补弹的设备卡片（设备 id + 点击时的屏幕坐标）。
    pending_peek: Mutex<Option<(String, (i32, i32))>>,
    /// 状态缓存。轮询每 300ms 一次，每轮重算整份 JSON 太浪费：
    /// 只有扫描完或改过设置（[`Shared::mark_state_dirty`]）才重建。
    state_cache: Mutex<Option<Value>>,
    /// 状态是否已过期。
    state_dirty: AtomicBool,
    /// 已完成的扫描轮数：只增不减，界面靠它判断手动刷新是否已经完成。
    scan_seq: AtomicU64,
}

impl Shared {
    /// 构造。
    #[must_use]
    pub fn new(registry: DeviceRegistry, prefs: Preferences, data_dir: PathBuf) -> Self {
        let installed = crate::update::is_installed();
        Self {
            registry: Mutex::new(registry),
            prefs: Mutex::new(prefs),
            snapshots: Mutex::new(HashMap::new()),
            data_dir,
            worker: Mutex::new(None),
            update: UpdateManager::new(env!("CARGO_PKG_VERSION"), installed),
            trays: Mutex::new(Vec::new()),
            notices: Mutex::new(Vec::new()),
            page: Mutex::new(String::from("devices")),
            pending_peek: Mutex::new(None),
            state_cache: Mutex::new(None),
            state_dirty: AtomicBool::new(true),
            scan_seq: AtomicU64::new(0),
        }
    }

    /// 记下界面当前页面（供新开的界面进程恢复）。
    pub fn set_page(&self, page: &str) {
        let mut slot = self.page.lock().unwrap_or_else(|error| error.into_inner());
        *slot = page.to_string();
    }

    /// 界面上次停留的页面。
    #[must_use]
    pub fn page(&self) -> String {
        self.page
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    /// 记下「界面进程拉起后要补弹的卡片」以及点击时的屏幕坐标。
    ///
    /// 界面没在跑时点「查看设备状态」，卡片没有窗口画不出来：只能先把界面拉起来，
    /// 等它连上并开始轮询（说明窗口已就绪）再把这张卡片补给它。
    pub fn set_pending_peek(&self, device: &str, point: (i32, i32)) {
        let mut slot = self
            .pending_peek
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *slot = Some((device.to_string(), point));
    }

    /// 取走待弹的卡片（设备 id + 点击坐标）；没有就返回 `None`。
    #[must_use]
    pub fn take_pending_peek(&self) -> Option<(String, (i32, i32))> {
        self.pending_peek
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
    }

    /// 状态过期：下一轮轮询重建整份 JSON。
    pub fn mark_state_dirty(&self) {
        self.state_dirty.store(true, Ordering::SeqCst);
    }

    /// 扫描线程扫完一轮：推进扫描序号并让状态缓存过期。
    ///
    /// 界面点「刷新」后转到序号越过点击前的值为止，对应的是「这一轮真的扫完了」。
    pub fn note_scan_finished(&self) {
        self.scan_seq.fetch_add(1, Ordering::SeqCst);
        self.state_dirty.store(true, Ordering::SeqCst);
    }

    /// 取状态：过期就重建，否则直接用上次那份。
    #[must_use]
    pub fn cached_state(&self) -> Value {
        if !self.state_dirty.swap(false, Ordering::SeqCst) {
            let cached = self
                .state_cache
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .clone();
            if let Some(state) = cached {
                return state;
            }
        }
        let state = self.state();
        let mut slot = self
            .state_cache
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *slot = Some(state.clone());
        state
    }

    /// 写入本轮托盘图标（扫描线程调用，主线程取走后交给托盘）。
    pub fn set_trays(&self, items: Vec<TrayItem>) {
        let mut slot = self
            .trays
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *slot = items;
    }

    /// 取走本轮托盘图标。
    #[must_use]
    pub fn take_trays(&self) -> Vec<TrayItem> {
        let mut slot = self
            .trays
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        std::mem::take(&mut *slot)
    }

    /// 记一条待弹的通知（扫描线程调用）。
    pub fn push_notice(&self, notice: PendingNotice) {
        let mut slot = self
            .notices
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        slot.push(notice);
    }

    /// 取走全部待弹通知。
    #[must_use]
    pub fn take_notices(&self) -> Vec<PendingNotice> {
        let mut slot = self
            .notices
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        std::mem::take(&mut *slot)
    }

    /// 设备清单快照。
    #[must_use]
    pub fn registry_snapshot(&self) -> DeviceRegistry {
        self.registry
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    /// 偏好快照。
    #[must_use]
    pub fn prefs_snapshot(&self) -> Preferences {
        self.prefs
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    /// 安装扫描线程句柄。
    pub fn set_worker(&self, worker: ScanWorker) {
        let mut slot = self.worker.lock().unwrap_or_else(|error| error.into_inner());
        *slot = Some(worker);
    }

    /// 唤醒扫描线程（设置改完后立即生效）。
    pub fn trigger_refresh(&self) {
        let worker = self
            .worker
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        if let Some(worker) = worker {
            worker.refresh();
        }
    }

    /// 保存偏好；写不进去返回 `false`。
    fn save_prefs(&self) -> bool {
        let prefs = self.prefs_snapshot();
        prefs.save(&self.data_dir.join("preferences.json"))
    }

    /// 保存设备清单用户层。
    fn save_registry(&self) -> bool {
        let registry = self.registry_snapshot();
        registry.save_to(&self.data_dir)
    }

    /// 当前界面状态（序列化成前端直接消费的 JSON）。
    #[must_use]
    pub fn state(&self) -> Value {
        let registry = self.registry_snapshot();
        let prefs = self.prefs_snapshot();
        let snapshots = self
            .snapshots
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        let now = unix_seconds();
        let devices = registry.devices();
        let data_dir = self.data_dir.display().to_string();
        let autostart = ph_shell::autostart::is_enabled();
        let device_refs: Vec<&ph_core::config::DeviceConfig> = devices.iter().collect();
        let ordered_devices = presence::ordered_devices(&device_refs, &prefs);

        let views: Vec<Value> = ordered_devices
            .iter()
            .map(|device| {
                let type_config = registry.type_of(device);
                json!({
                    "id": device.id,
                    "display_name": device.display_name,
                    "subtitle": device.subtitle,
                    "type_label": type_config.label,
                    "device_type": device.device_type,
                    "enabled": device.enabled,
                    "color": prefs.color_for_device(&device.id, &device.device_type),
                    "style": prefs.style_for_device(&device.id, &type_config.style),
                    "tray_visible": !prefs.tray_hidden_devices.contains(&device.id),
                    "snapshot": snapshots.get(&device.id).map(|snapshot| snapshot_view(snapshot, &prefs, now)),
                })
            })
            .collect();

        let online = snapshots.values().filter(|snapshot| snapshot.online).count();
        let readable = snapshots
            .values()
            .filter(|snapshot| snapshot.level.is_some())
            .count();
        let last_sync = snapshots
            .values()
            .map(|snapshot| snapshot.updated_at)
            .fold(0.0, f64::max);

        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "product": ph_core::full_name(),
            "data_dir": data_dir.clone(),
            "autostart": autostart,
            "settings": crate::settings::model(
                &prefs,
                &data_dir,
                autostart,
                env!("CARGO_PKG_VERSION"),
                self.update.info().installed,
            ),
            "prefs": prefs_view(&prefs),
            "update": self.update.info(),
            "devices": views,
            "counts": {
                "total": devices.len(),
                "enabled": devices.iter().filter(|device| device.enabled).count(),
                "online": online,
                "readable": readable,
            },
            "last_sync": last_sync,
            "now": now,
            "scan_seq": self.scan_seq.load(Ordering::SeqCst),
        })
    }

    /// 修改一个偏好项；成功返回 `Ok`。
    pub fn apply_pref(&self, key: &str, value: &Value) -> Result<(), String> {
        let mut prefs = self
            .prefs
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        match key {
            "refresh_seconds" => {
                prefs.refresh_seconds = int_value(value, key)?.clamp(10, 600);
            }
            "low_battery_threshold" => {
                prefs.low_battery_threshold = int_value(value, key)?.clamp(0, 90);
            }
            "offline_hide_seconds" => {
                prefs.offline_hide_seconds = int_value(value, key)?.clamp(0, 3600);
            }
            "notifications" => prefs.notifications = bool_value(value, key)?,
            "mute_in_fullscreen" => prefs.mute_in_fullscreen = bool_value(value, key)?,
            "auto_hide_offline" => prefs.auto_hide_offline = bool_value(value, key)?,
            "start_minimized" => prefs.start_minimized = bool_value(value, key)?,
            "close_behavior" => {
                let behavior = value
                    .as_str()
                    .ok_or_else(|| format!("{key} 需要字符串"))?;
                if !ph_core::prefs::CLOSE_BEHAVIORS.contains(&behavior) {
                    return Err(format!("不认识的关闭行为：{behavior}"));
                }
                prefs.close_behavior = behavior.to_string();
            }
            "background_mode" => {
                let mode = value
                    .as_str()
                    .ok_or_else(|| format!("{key} 需要字符串"))?;
                if ![BACKGROUND_LIVE_GLASS, BACKGROUND_WHITE].contains(&mode) {
                    return Err(format!("不认识的背景模式：{mode}"));
                }
                prefs.background_mode = mode.to_string();
            }
            "theme" => {
                let mode = value
                    .as_str()
                    .ok_or_else(|| format!("{key} 需要字符串"))?;
                if !ph_core::prefs::THEMES.contains(&mode) {
                    return Err(format!("不认识的主题：{mode}"));
                }
                prefs.theme = mode.to_string();
            }
            "accent" => {
                let accent = value
                    .as_str()
                    .ok_or_else(|| format!("{key} 需要字符串"))?;
                if !ph_core::prefs::ACCENTS.contains(&accent) {
                    return Err(format!("不认识的主题色：{accent}"));
                }
                prefs.accent = accent.to_string();
            }
            "device_order" => prefs.device_order = string_vec(value, key)?,
            "tray_hidden_devices" => prefs.tray_hidden_devices = string_vec(value, key)?,
            "tray_click_action" | "tray_double_click_action" => {
                let action = value
                    .as_str()
                    .ok_or_else(|| format!("{key} 需要字符串"))?;
                if !ph_core::prefs::TRAY_ACTIONS.contains(&action) {
                    return Err(format!("不认识的托盘动作：{action}"));
                }
                if key == "tray_click_action" {
                    prefs.tray_click_action = action.to_string();
                } else {
                    prefs.tray_double_click_action = action.to_string();
                }
            }
            other => return Err(format!("未知设置项：{other}")),
        }
        drop(prefs);
        if !self.save_prefs() {
            return Err(String::from("偏好保存失败"));
        }
        Ok(())
    }

    /// 启用 / 停用设备。
    pub fn set_device_enabled(&self, device_id: &str, enabled: bool) -> Result<(), String> {
        let changed = {
            let mut registry = self
                .registry
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            registry.set_enabled(device_id, enabled)
        };
        if !changed {
            return Err(format!("设备不存在：{device_id}"));
        }
        if !self.save_registry() {
            return Err(String::from("设备清单保存失败"));
        }
        Ok(())
    }

    /// 改设备显示名（写进用户层 `devices.json` 的覆盖条目）。
    ///
    /// 名字空白或超过 [`ph_core::config::MAX_DISPLAY_NAME_CHARS`] 一律拒绝，
    /// 由界面提示后回退，不做静默截断。
    pub fn rename_device(&self, device_id: &str, name: &str) -> Result<(), String> {
        let renamed = {
            let mut registry = self
                .registry
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            registry.set_display_name(device_id, name)
        };
        if !renamed {
            return Err(format!(
                "设备名不能为空，且不超过 {} 个字",
                ph_core::config::MAX_DISPLAY_NAME_CHARS
            ));
        }
        if !self.save_registry() {
            return Err(String::from("设备清单保存失败"));
        }
        Ok(())
    }

    /// 设置单台设备的颜色。
    pub fn set_device_color(&self, device_id: &str, color: &str) -> Result<(), String> {
        if !color.starts_with('#') || color.len() != 7 {
            return Err(String::from("颜色必须是 #RRGGBB"));
        }
        {
            let mut prefs = self
                .prefs
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            prefs
                .device_colors
                .insert(device_id.to_string(), color.to_string());
        }
        if !self.save_prefs() {
            return Err(String::from("偏好保存失败"));
        }
        Ok(())
    }

    /// 设置单台设备的样式。
    pub fn set_device_style(&self, device_id: &str, style: &str) -> Result<(), String> {
        if !STYLES.contains(&style) {
            return Err(format!("未知样式：{style}"));
        }
        {
            let mut prefs = self
                .prefs
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            prefs
                .device_styles
                .insert(device_id.to_string(), style.to_string());
        }
        if !self.save_prefs() {
            return Err(String::from("偏好保存失败"));
        }
        Ok(())
    }

    /// 单台设备是否在托盘显示。
    pub fn set_device_tray_visible(&self, device_id: &str, visible: bool) -> Result<(), String> {
        {
            let mut prefs = self
                .prefs
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            prefs.tray_hidden_devices.retain(|id| id != device_id);
            if !visible {
                prefs.tray_hidden_devices.push(device_id.to_string());
            }
        }
        if !self.save_prefs() {
            return Err(String::from("偏好保存失败"));
        }
        Ok(())
    }

    /// 整份写入设备顺序（首页卡片拖动排序）：只认清单里的设备，重复去掉，
    /// 没提交的补在末尾；结果与清单自然顺序一致时按「未自定义」处理，清空记录。
    pub fn set_device_order(&self, order: Vec<String>) -> Result<(), String> {
        let registry = self.registry_snapshot();
        let known: Vec<String> = registry
            .devices()
            .iter()
            .map(|device| device.id.clone())
            .collect();
        let mut next: Vec<String> = Vec::with_capacity(known.len());
        for id in order {
            if known.contains(&id) && !next.contains(&id) {
                next.push(id);
            }
        }
        for id in &known {
            if !next.contains(id) {
                next.push(id.clone());
            }
        }
        let stored = if next == known { Vec::new() } else { next };
        {
            let mut prefs = self
                .prefs
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            if prefs.device_order == stored {
                return Ok(());
            }
            prefs.device_order = stored;
        }
        if !self.save_prefs() {
            return Err(String::from("偏好保存失败"));
        }
        Ok(())
    }

    /// 恢复单台设备的默认：清掉颜色 / 样式 / 托盘隐藏，并重新启用。
    ///
    /// **不动排序**：顺序是用户在首页拖出来的布局，不属于设备弹窗里的四项设置。
    pub fn reset_device(&self, device_id: &str) -> Result<(), String> {
        let exists = {
            let mut registry = self
                .registry
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            registry.set_enabled(device_id, true)
        };
        if !exists {
            return Err(format!("设备不存在：{device_id}"));
        }
        {
            let mut prefs = self
                .prefs
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            prefs.device_colors.remove(device_id);
            prefs.device_styles.remove(device_id);
            prefs.tray_hidden_devices.retain(|id| id != device_id);
        }
        if !self.save_prefs() {
            return Err(String::from("偏好保存失败"));
        }
        if !self.save_registry() {
            return Err(String::from("设备清单保存失败"));
        }
        Ok(())
    }

    /// 开启 / 关闭开机自启（写注册表 + 落盘偏好）。
    pub fn set_autostart(&self, enabled: bool) -> Result<(), String> {
        if !ph_shell::autostart::apply(enabled) {
            return Err(String::from("写开机自启注册表失败"));
        }
        {
            let mut prefs = self
                .prefs
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            prefs.autostart = enabled;
        }
        if !self.save_prefs() {
            return Err(String::from("偏好保存失败"));
        }
        Ok(())
    }

    /// 恢复某一节的默认值。
    pub fn reset_section(&self, section: &str) -> Result<(), String> {
        if section == "data" {
            if !ph_core::paths::clear_pointer(&ph_core::paths::pointer_file()) {
                return Err(String::from("删除数据目录覆盖文件失败"));
            }
            ph_shell::logging::note(
                ph_core::LOG_FILE_NAME,
                "数据",
                "数据目录覆盖已删除，重启后回到默认位置",
            );
            return Ok(());
        }
        let mut next = self.prefs_snapshot();
        reset_prefs_section(&mut next, section)?;
        if section == "startup" {
            let current = ph_shell::autostart::is_enabled();
            if next.autostart != current && !ph_shell::autostart::apply(next.autostart) {
                return Err(String::from("写开机自启注册表失败"));
            }
        }
        {
            let mut prefs = self
                .prefs
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            *prefs = next;
        }
        if !self.save_prefs() {
            return Err(String::from("偏好保存失败"));
        }
        Ok(())
    }
}

/// 只改偏好副本；注册表等外部副作用由调用方处理，便于单测。
fn reset_prefs_section(prefs: &mut Preferences, section: &str) -> Result<(), String> {
    match section {
        "monitor" => {
            prefs.refresh_seconds = 60;
            prefs.low_battery_threshold = 20;
            prefs.notifications = true;
            prefs.mute_in_fullscreen = true;
            prefs.auto_hide_offline = true;
            prefs.offline_hide_seconds = 600;
        }
        "display" => {
            prefs.background_mode = BACKGROUND_LIVE_GLASS.to_string();
            prefs.theme = THEME_SYSTEM.to_string();
            prefs.accent = ACCENT_SYSTEM.to_string();
        }
        "startup" => {
            let defaults = Preferences::default();
            prefs.start_minimized = defaults.start_minimized;
            prefs.autostart = defaults.autostart;
            prefs.close_behavior = defaults.close_behavior;
            prefs.tray_click_action = defaults.tray_click_action;
            prefs.tray_double_click_action = defaults.tray_double_click_action;
        }
        "devices" => {
            // 排序不动：和设备弹窗的「恢复默认」同一口径，用户拖出来的顺序不因恢复默认丢掉。
            prefs.device_colors.clear();
            prefs.device_styles.clear();
            prefs.tray_hidden_devices.clear();
        }
        other => return Err(format!("未知设置节：{other}")),
    }
    Ok(())
}

/// 快照的前端视图。
fn snapshot_view(snapshot: &Snapshot, prefs: &Preferences, now: f64) -> Value {
    json!({
        "level": snapshot.display_level(),
        "charging": snapshot.display_charging(),
        "online": snapshot.online,
        "sleeping": snapshot.sleeping,
        "state": snapshot.state(prefs.low_battery_threshold).as_str(),
        "state_label": snapshot.state_label(prefs.low_battery_threshold),
        "link": snapshot.link_label(),
        "source": snapshot.source_label(),
        "detail": snapshot.detail,
        "status": snapshot.status_text(prefs.low_battery_threshold),
        "updated_at": snapshot.updated_at,
        "age": snapshot.age_text(now),
        "history": snapshot.history,
    })
}

/// 偏好视图。
fn prefs_view(prefs: &Preferences) -> Value {
    json!({
        "refresh_seconds": prefs.refresh_seconds,
        "low_battery_threshold": prefs.low_battery_threshold,
        "notifications": prefs.notifications,
        "mute_in_fullscreen": prefs.mute_in_fullscreen,
        "auto_hide_offline": prefs.auto_hide_offline,
        "offline_hide_seconds": prefs.offline_hide_seconds,
        "background_mode": prefs.background_mode,
        "theme": prefs.theme,
        "accent": prefs.accent,
        "start_minimized": prefs.start_minimized,
        "close_behavior": prefs.close_behavior,
        "autostart": prefs.autostart,
        "device_order": prefs.device_order,
        "tray_hidden_devices": prefs.tray_hidden_devices,
        "device_styles": prefs.device_styles,
        "device_colors": prefs.device_colors,
    })
}

/// 取整数值。
fn int_value(value: &Value, key: &str) -> Result<i64, String> {
    value
        .as_i64()
        .ok_or_else(|| format!("{key} 需要整数"))
}

/// 取布尔值。
fn bool_value(value: &Value, key: &str) -> Result<bool, String> {
    value
        .as_bool()
        .ok_or_else(|| format!("{key} 需要布尔值"))
}

/// 取字符串数组。
fn string_vec(value: &Value, key: &str) -> Result<Vec<String>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| format!("{key} 需要字符串数组"))?;
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(ToString::to_string)
                .ok_or_else(|| format!("{key} 需要字符串数组"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ph_core::config::BUNDLED_DEVICES_JSON;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    /// 每个测试独立的数据目录：并发落盘到同一临时文件会让原子改名互相踩。
    fn shared() -> Shared {
        let registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, None);
        let unique = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ph-shared-{}-{}",
            std::process::id(),
            unique
        ));
        std::fs::create_dir_all(&dir).expect("建临时目录");
        Shared::new(registry, Preferences::default(), dir)
    }

    /// 待弹通知要把设备类型与配色一起交给主线程，通知图标才能按设备区分。
    #[test]
    fn notices_keep_device_type_and_color_for_toast_icons() {
        let shared = shared();
        shared.push_notice(PendingNotice {
            device_id: String::from("edifier-g3max"),
            device_type: String::from("headset"),
            color: String::from("#2FC48A"),
            title: String::from("漫步者 G3 MAX 电量偏低"),
            message: String::from("当前 80%，建议及时充电。"),
        });
        let notices = shared.take_notices();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].device_type, "headset");
        assert_eq!(notices[0].color, "#2FC48A");
        assert_eq!(notices[0].title, "漫步者 G3 MAX 电量偏低");
        assert!(shared.take_notices().is_empty(), "取走之后不能重复弹出");
    }

    #[test]
    fn state_has_all_devices_and_counts() {
        let shared = shared();
        let state = shared.state();
        assert_eq!(state["devices"].as_array().unwrap().len(), 4);
        assert_eq!(state["counts"]["total"], 4);
        assert!(state["product"].as_str().unwrap().contains("PowerHub"));
        // 卡片类型图标按 device_type 选图，每台设备都必须带上类型键。
        let types: std::collections::BTreeSet<&str> = state["devices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["device_type"].as_str().expect("设备视图必须带 device_type"))
            .collect();
        assert!(types.contains("mouse"));
        assert!(types.contains("keyboard"));
        assert!(types.contains("headset"));
        assert!(types.contains("gamepad"));
    }

    #[test]
    fn snapshot_view_exposes_unified_state() {
        use ph_hid::LINK_WIRELESS;

        let prefs = Preferences::default();
        let mut snapshot = Snapshot::empty("d");
        snapshot.online = true;
        snapshot.level = Some(80);
        snapshot.link = LINK_WIRELESS.to_string();

        let view = snapshot_view(&snapshot, &prefs, 100.0);
        assert_eq!(view["state"], "normal");
        assert_eq!(view["state_label"], "正常");
        assert_eq!(view["status"], "2.4G · 正常");

        snapshot.level = Some(8);
        let view = snapshot_view(&snapshot, &prefs, 100.0);
        assert_eq!(view["state"], "low");
        assert_eq!(view["state_label"], "低电");
        assert_eq!(view["status"], "2.4G · 低电");
    }

    #[test]
    fn reset_startup_section_restores_autostart_default() {
        let mut prefs = Preferences {
            autostart: false,
            start_minimized: false,
            close_behavior: ph_core::prefs::CLOSE_EXIT.to_string(),
            ..Preferences::default()
        };
        reset_prefs_section(&mut prefs, "startup").unwrap();
        let defaults = Preferences::default();
        assert!(prefs.autostart, "2.4.0 起开机自启默认是开");
        assert_eq!(prefs.autostart, defaults.autostart);
        assert_eq!(prefs.start_minimized, defaults.start_minimized);
        assert_eq!(prefs.close_behavior, defaults.close_behavior);
    }

    #[test]
    fn prefs_are_validated_and_clamped() {
        let shared = shared();
        assert!(shared.apply_pref("refresh_seconds", &json!(2)).is_ok());
        assert_eq!(shared.prefs_snapshot().refresh_seconds, 10);
        assert!(shared
            .apply_pref("background_mode", &json!("neon"))
            .is_err());
        assert!(shared.apply_pref("theme", &json!("neon")).is_err());
        assert!(shared.apply_pref("accent", &json!("teal")).is_err());
        assert!(shared.apply_pref("close_behavior", &json!("minimize")).is_err());
        assert_eq!(shared.prefs_snapshot().theme, THEME_SYSTEM);
        assert_eq!(shared.prefs_snapshot().accent, ACCENT_SYSTEM);
        assert!(shared.apply_pref("unknown", &json!(1)).is_err());
        assert_eq!(shared.prefs_snapshot().background_mode, BACKGROUND_LIVE_GLASS);
    }

    #[test]
    fn device_actions_update_registry_and_prefs() {
        let shared = shared();
        shared
            .set_device_enabled("logitech-gpx-superlight", false)
            .unwrap();
        assert!(!shared
            .registry_snapshot()
            .get("logitech-gpx-superlight")
            .unwrap()
            .enabled);

        shared
            .set_device_color("logitech-gpx-superlight", "#123456")
            .unwrap();
        assert_eq!(
            shared
                .prefs_snapshot()
                .device_colors
                .get("logitech-gpx-superlight")
                .map(String::as_str),
            Some("#123456")
        );

        shared
            .set_device_style("logitech-gpx-superlight", "bar")
            .unwrap();
        assert!(shared
            .set_device_style("logitech-gpx-superlight", "pie")
            .is_err());
    }

    #[test]
    fn reset_monitor_section_restores_defaults() {
        let shared = shared();
        shared.apply_pref("refresh_seconds", &json!(20)).unwrap();
        shared.reset_section("monitor").unwrap();
        let prefs = shared.prefs_snapshot();
        assert_eq!(prefs.refresh_seconds, 60);
        assert_eq!(prefs.low_battery_threshold, 20);
    }

    #[test]
    fn reset_devices_section_clears_overrides_but_keeps_order() {
        let shared = shared();
        let id = "logitech-gpx-superlight";
        let mut flipped: Vec<String> = shared
            .registry_snapshot()
            .devices()
            .iter()
            .map(|device| device.id.clone())
            .collect();
        flipped.swap(0, 1);
        shared.set_device_order(flipped.clone()).unwrap();
        shared.set_device_color(id, "#123456").unwrap();
        shared.set_device_style(id, "bar").unwrap();
        shared.set_device_tray_visible(id, false).unwrap();
        shared.reset_section("devices").unwrap();
        let prefs = shared.prefs_snapshot();
        assert!(!prefs.device_colors.contains_key(id));
        assert!(!prefs.device_styles.contains_key(id));
        assert!(!prefs.tray_hidden_devices.contains(&id.to_string()));
        assert_eq!(
            prefs.device_order, flipped,
            "首页「恢复默认设置」也只清颜色 / 样式 / 托盘显示，拖动出来的顺序必须保留"
        );
    }

    #[test]
    fn scan_finished_advances_scan_seq_and_dirties_state() {
        let shared = shared();
        assert_eq!(shared.state()["scan_seq"], 0);
        assert_eq!(shared.cached_state()["scan_seq"], 0);
        shared.note_scan_finished();
        assert_eq!(shared.state()["scan_seq"], 1);
        assert_eq!(
            shared.cached_state()["scan_seq"],
            1,
            "扫描完成要让缓存失效，界面下一轮轮询才能看到新序号"
        );
    }

    #[test]
    fn close_behavior_is_validated() {
        let shared = shared();
        assert_eq!(
            shared.prefs_snapshot().close_behavior,
            ph_core::prefs::CLOSE_HIDE
        );
        shared
            .apply_pref("close_behavior", &json!(ph_core::prefs::CLOSE_EXIT))
            .unwrap();
        assert_eq!(
            shared.prefs_snapshot().close_behavior,
            ph_core::prefs::CLOSE_EXIT
        );
        assert!(shared
            .apply_pref("close_behavior", &json!("minimize"))
            .is_err());
    }

    #[test]
    fn settings_model_is_in_state_and_tracks_at_defaults() {
        let shared = shared();
        let state = shared.state();
        let sections = state["settings"]["sections"].as_array().unwrap();
        assert_eq!(sections.len(), 5);
        assert_eq!(sections[0]["id"], "monitor");
        assert_eq!(sections[0]["atDefaults"], true);

        shared.apply_pref("refresh_seconds", &json!(30)).unwrap();
        let changed = shared.state();
        assert_eq!(changed["settings"]["sections"][0]["atDefaults"], false);

        shared.reset_section("monitor").unwrap();
        let restored = shared.state();
        assert_eq!(restored["settings"]["sections"][0]["atDefaults"], true);
    }

    #[test]
    fn theme_and_accent_are_validated_and_reset() {
        let shared = shared();
        shared.apply_pref("theme", &json!("custom")).unwrap();
        shared.apply_pref("accent", &json!("pink")).unwrap();
        let state = shared.state();
        assert_eq!(state["prefs"]["theme"], "custom");
        assert_eq!(state["prefs"]["accent"], "pink");
        shared.reset_section("display").unwrap();
        assert_eq!(shared.prefs_snapshot().theme, THEME_SYSTEM);
        assert_eq!(shared.prefs_snapshot().accent, ACCENT_SYSTEM);
    }

    #[test]
    fn set_device_order_pins_known_ids_and_appends_the_rest() {
        let shared = shared();
        shared
            .set_device_order(vec![
                String::from("edifier-g3max"),
                String::from("ghost-device"),
                String::from("edifier-g3max"),
                String::from("logitech-gpx-superlight"),
            ])
            .unwrap();
        let order = shared.prefs_snapshot().device_order;
        assert_eq!(order[0], "edifier-g3max");
        assert_eq!(order[1], "logitech-gpx-superlight");
        assert_eq!(order.len(), 4);
        assert!(!order.contains(&String::from("ghost-device")));
        let state = shared.state();
        assert_eq!(state["devices"][0]["id"], "edifier-g3max");
    }

    #[test]
    fn set_device_order_back_to_natural_clears_the_pin() {
        let shared = shared();
        let natural: Vec<String> = shared
            .registry_snapshot()
            .devices()
            .iter()
            .map(|device| device.id.clone())
            .collect();
        shared
            .set_device_order(vec![natural[1].clone(), natural[0].clone()])
            .unwrap();
        assert!(!shared.prefs_snapshot().device_order.is_empty());
        shared.set_device_order(natural).unwrap();
        assert!(shared.prefs_snapshot().device_order.is_empty());
    }

    #[test]
    fn rename_device_trims_and_rejects_bad_names() {
        let shared = shared();
        let id = "mchose-g98pro";
        shared.rename_device(id, "  我的键盘  ").unwrap();
        assert_eq!(
            shared.registry_snapshot().get(id).unwrap().display_name,
            "我的键盘"
        );
        assert!(shared.rename_device(id, "   ").is_err(), "空名字要报错");
        assert!(
            shared.rename_device(id, &"名".repeat(ph_core::config::MAX_DISPLAY_NAME_CHARS + 1)).is_err(),
            "超长名字要报错"
        );
        assert!(shared.rename_device("no-such-device", "随便").is_err());
        assert_eq!(
            shared.registry_snapshot().get(id).unwrap().display_name,
            "我的键盘",
            "失败的改名不能污染现有名字"
        );
    }

    #[test]
    fn reset_device_clears_overrides_and_reenables() {
        let shared = shared();
        let id = "logitech-gpx-superlight";
        let mut flipped: Vec<String> = shared
            .registry_snapshot()
            .devices()
            .iter()
            .map(|device| device.id.clone())
            .collect();
        flipped.swap(0, 1);
        shared.set_device_order(flipped.clone()).unwrap();
        shared.set_device_enabled(id, false).unwrap();
        shared.set_device_color(id, "#123456").unwrap();
        shared.set_device_style(id, "bar").unwrap();
        shared.set_device_tray_visible(id, false).unwrap();
        shared.reset_device(id).unwrap();
        let prefs = shared.prefs_snapshot();
        assert!(!prefs.device_colors.contains_key(id));
        assert!(!prefs.device_styles.contains_key(id));
        assert!(!prefs.tray_hidden_devices.contains(&id.to_string()));
        assert_eq!(
            prefs.device_order, flipped,
            "恢复默认只复位弹窗四项，首页拖动出来的顺序必须原样保留"
        );
        assert!(shared.registry_snapshot().get(id).unwrap().enabled);
        let state = shared.state();
        let view = state["devices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|device| device["id"] == id)
            .expect("恢复默认后设备仍在");
        assert_eq!(
            view["style"], "number",
            "恢复默认要落回清单默认的数字，不能落回偏好文件里的旧值"
        );
        assert!(shared.reset_device("no-such-device").is_err());
    }

    #[test]
    fn prefs_view_exposes_device_override_maps() {
        let shared = shared();
        shared
            .set_device_color("logitech-gpx-superlight", "#123456")
            .unwrap();
        let state = shared.state();
        assert_eq!(
            state["prefs"]["device_colors"]["logitech-gpx-superlight"],
            "#123456"
        );
        assert!(state["prefs"]["device_styles"].is_object());
    }

    #[test]
    fn home_keeps_all_devices_after_tray_auto_hide_expires() {
        let shared = shared();
        {
            let mut prefs = shared.prefs.lock().unwrap();
            prefs.auto_hide_offline = true;
            prefs.offline_hide_seconds = 10;
            prefs
                .last_seen
                .insert("logitech-gpx-superlight".into(), 1.0);
        }
        let state = shared.state();
        let devices = state["devices"].as_array().unwrap();
        assert_eq!(devices.len(), 4, "首页卡片始终保留全部设备，不按断连收起");
        assert!(devices.iter().any(|item| item["id"] == "logitech-gpx-superlight"));
        assert!(devices.iter().all(|item| item.get("hidden").is_none()));
        assert!(state["counts"].get("hidden").is_none());
    }
}

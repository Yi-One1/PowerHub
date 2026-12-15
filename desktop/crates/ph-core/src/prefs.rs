//! 偏好设置：默认值、容错读取、范围收敛与原子落盘。
//!
//! 读取规则与 Python 版 `Preferences.from_dict` 一致：
//!
//! * 不认识的键直接忽略；类型不对的项退回默认值，绝不因为一个坏字段拒绝启动；
//! * `refresh_seconds` 收敛到 10~600，`low_battery_threshold` 到 0~90，
//!   `offline_hide_seconds` 到 0~3600（0 = 断连后立刻收起）；
//! * 老字段迁移：`live_glass` → `background_mode`，`offline_hide_minutes` → 秒；
//! * `demo` 一律不认：历史残留的 `"demo": true` 不该让正式启动进演示模式；
//! * 退役键 `tray_show_percent` 同样不认也不再写回：托盘画法改由按设备的样式决定；
//! * 按类型/按设备的颜色与样式在读取后清洗，非法值丢弃并回落到类型默认。

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Map, Value};

use crate::config::{DeviceRegistry, STYLES};
use crate::store::write_atomic;

/// 断连多久后收起：默认 10 分钟。
pub const DEFAULT_OFFLINE_HIDE_SECONDS: i64 = 600;
/// 收起时间的下限（秒）：0 表示断连后立刻收起。
pub const MIN_OFFLINE_HIDE_SECONDS: i64 = 0;
/// 收起时间的上限（秒）。
pub const MAX_OFFLINE_HIDE_SECONDS: i64 = 3600;

/// 柔光玻璃背景（1.x 遗留，2.1 起退役，只用于旧配置迁移）。
pub const BACKGROUND_LIVE_GLASS: &str = "live_glass";
/// 纯白背景（1.x 遗留，2.1 起退役，只用于旧配置迁移）。
pub const BACKGROUND_WHITE: &str = "white";
/// 背景模式白名单（旧字段，只读兼容）。
pub const BACKGROUND_MODES: [&str; 2] = [BACKGROUND_LIVE_GLASS, BACKGROUND_WHITE];

/// 主题：跟随系统。
pub const THEME_SYSTEM: &str = "system";
/// 主题：浅色。
pub const THEME_LIGHT: &str = "light";
/// 主题：深色。
pub const THEME_DARK: &str = "dark";
/// 主题：自定义（固定浅色底 + 五套主题色）。
pub const THEME_CUSTOM: &str = "custom";
/// 四档主题白名单。
pub const THEMES: [&str; 4] = [THEME_SYSTEM, THEME_LIGHT, THEME_DARK, THEME_CUSTOM];

/// 主题色：系统蓝（非自定义主题一律用它）。
pub const ACCENT_SYSTEM: &str = "system";
/// 五套自定义主题色。
pub const ACCENTS: [&str; 6] = [
    ACCENT_SYSTEM,
    "orange",
    "pink",
    "green",
    "blue",
    "purple",
];

/// 关闭窗口：隐藏到托盘。
pub const CLOSE_HIDE: &str = "hide";
/// 关闭窗口：退出程序。
pub const CLOSE_EXIT: &str = "exit";
/// 关闭行为白名单。
pub const CLOSE_BEHAVIORS: [&str; 2] = [CLOSE_HIDE, CLOSE_EXIT];

/// 托盘点击动作：不做任何事。
pub const TRAY_ACTION_NONE: &str = "none";
/// 托盘点击动作：打开软件界面（保持上次的页面）。
pub const TRAY_ACTION_OPEN: &str = "open";
/// 托盘点击动作：在光标旁弹出该设备的卡片。
pub const TRAY_ACTION_PEEK: &str = "peek";
/// 托盘点击动作白名单。
pub const TRAY_ACTIONS: [&str; 3] = [TRAY_ACTION_NONE, TRAY_ACTION_OPEN, TRAY_ACTION_PEEK];

/// 用户偏好。字段与 `preferences.json` 的键一一对应。
#[derive(Debug, Clone, PartialEq)]
pub struct Preferences {
    /// 按外设类型的颜色。
    pub colors: BTreeMap<String, String>,
    /// 按单台设备的颜色覆盖（空 = 跟随类型）。
    pub device_colors: BTreeMap<String, String>,
    /// 按单台设备的样式覆盖。
    pub device_styles: BTreeMap<String, String>,
    /// 刷新间隔（秒），10~600。
    pub refresh_seconds: i64,
    /// 开机自启。
    pub autostart: bool,
    /// 开机自启时只留托盘。
    pub start_minimized: bool,
    /// 关闭窗口时的行为（[`CLOSE_BEHAVIORS`] 之一）。
    pub close_behavior: String,
    /// 托盘图标单击动作（[`TRAY_ACTIONS`] 之一）。
    pub tray_click_action: String,
    /// 托盘图标双击动作（[`TRAY_ACTIONS`] 之一）。
    pub tray_double_click_action: String,
    /// 低电量提醒阈值（%），0~90。
    pub low_battery_threshold: i64,
    /// 是否提醒。
    pub notifications: bool,
    /// 全屏时压住低电量提醒。
    pub mute_in_fullscreen: bool,
    /// 自动发现并加入新设备。
    pub auto_add: bool,
    /// 主界面设备顺序（未列出的排在后面）。
    pub device_order: Vec<String>,
    /// 不在托盘显示的设备 id。
    pub tray_hidden_devices: Vec<String>,
    /// 背景模式（[`BACKGROUND_MODES`] 之一；1.x 遗留，只读兼容）。
    pub background_mode: String,
    /// 主题四档（[`THEMES`] 之一）。
    pub theme: String,
    /// 主题色（[`ACCENTS`] 之一；只在自定义主题生效）。
    pub accent: String,
    /// 断连后自动收起。
    pub auto_hide_offline: bool,
    /// 断连多久后收起（秒），0~3600；0 = 立刻。
    pub offline_hide_seconds: i64,
    /// 离线设备最后一次被看见的时间（秒级时间戳）。
    pub last_seen: BTreeMap<String, f64>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            colors: BTreeMap::new(),
            device_colors: BTreeMap::new(),
            device_styles: BTreeMap::new(),
            refresh_seconds: 60,
            autostart: true,
            start_minimized: true,
            close_behavior: String::from(CLOSE_HIDE),
            tray_click_action: String::from(TRAY_ACTION_PEEK),
            tray_double_click_action: String::from(TRAY_ACTION_OPEN),
            low_battery_threshold: 20,
            notifications: true,
            mute_in_fullscreen: true,
            auto_add: true,
            device_order: Vec::new(),
            tray_hidden_devices: Vec::new(),
            background_mode: String::from(BACKGROUND_LIVE_GLASS),
            theme: String::from(THEME_SYSTEM),
            accent: String::from(ACCENT_SYSTEM),
            auto_hide_offline: true,
            offline_hide_seconds: DEFAULT_OFFLINE_HIDE_SECONDS,
            last_seen: BTreeMap::new(),
        }
    }
}

impl Preferences {
    /// 从磁盘读取；文件缺失或损坏时退回默认值（并完成同样的清洗）。
    #[must_use]
    pub fn load(path: &Path, registry: &DeviceRegistry) -> Self {
        let raw = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .unwrap_or(Value::Null);
        Self::from_json(&raw, registry)
    }

    /// 纯函数：从 JSON 值构造并清洗（不碰磁盘）。
    #[must_use]
    pub fn from_json(raw: &Value, registry: &DeviceRegistry) -> Self {
        let mut prefs = Self::default();
        let Some(obj) = raw.as_object() else {
            prefs.finish(registry);
            return prefs;
        };

        if let Some(value) = obj.get("colors") {
            prefs.colors = string_map(value);
        }
        if let Some(value) = obj.get("device_colors") {
            prefs.device_colors = string_map(value);
        }
        if let Some(value) = obj.get("device_styles") {
            prefs.device_styles = string_map(value);
        }
        if let Some(value) = obj.get("refresh_seconds").and_then(int_value) {
            prefs.refresh_seconds = value;
        }
        if let Some(value) = obj.get("autostart").and_then(Value::as_bool) {
            prefs.autostart = value;
        }
        if let Some(value) = obj.get("start_minimized").and_then(Value::as_bool) {
            prefs.start_minimized = value;
        }
        if let Some(value) = obj.get("close_behavior").and_then(Value::as_str) {
            prefs.close_behavior = value.to_string();
        }
        if let Some(value) = obj.get("tray_click_action").and_then(Value::as_str) {
            prefs.tray_click_action = value.to_string();
        }
        if let Some(value) = obj.get("tray_double_click_action").and_then(Value::as_str) {
            prefs.tray_double_click_action = value.to_string();
        }
        if let Some(value) = obj.get("low_battery_threshold").and_then(int_value) {
            prefs.low_battery_threshold = value;
        }
        if let Some(value) = obj.get("notifications").and_then(Value::as_bool) {
            prefs.notifications = value;
        }
        if let Some(value) = obj.get("mute_in_fullscreen").and_then(Value::as_bool) {
            prefs.mute_in_fullscreen = value;
        }
        if let Some(value) = obj.get("auto_add").and_then(Value::as_bool) {
            prefs.auto_add = value;
        }
        if let Some(value) = obj.get("device_order") {
            prefs.device_order = string_list(value);
        }
        if let Some(value) = obj.get("tray_hidden_devices") {
            prefs.tray_hidden_devices = string_list(value);
        }
        if let Some(value) = obj.get("background_mode").and_then(Value::as_str) {
            prefs.background_mode = value.to_string();
        }
        if let Some(value) = obj.get("theme").and_then(Value::as_str) {
            prefs.theme = value.to_string();
        }
        if let Some(value) = obj.get("accent").and_then(Value::as_str) {
            prefs.accent = value.to_string();
        }
        if let Some(value) = obj.get("auto_hide_offline").and_then(Value::as_bool) {
            prefs.auto_hide_offline = value;
        }
        if let Some(value) = obj.get("offline_hide_seconds").and_then(int_value) {
            prefs.offline_hide_seconds = value;
        }
        if let Some(value) = obj.get("last_seen") {
            prefs.last_seen = float_map(value);
        }

        // 老字段迁移：live_glass=true → 柔光玻璃。
        if let Some(value) = obj.get("live_glass").and_then(Value::as_bool) {
            prefs.background_mode = if value {
                BACKGROUND_LIVE_GLASS.to_string()
            } else {
                BACKGROUND_WHITE.to_string()
            };
        }
        // 老字段迁移：没有 theme 时按 background_mode 映射一次。
        // `theme` 键本身就是迁移标记：写过之后不再看旧字段。
        if !obj.contains_key("theme") {
            prefs.theme = if prefs.background_mode == BACKGROUND_WHITE {
                THEME_LIGHT.to_string()
            } else {
                THEME_SYSTEM.to_string()
            };
        }
        // 老字段迁移：offline_hide_minutes（分钟）→ 秒；显式给了秒就不迁移。
        if !obj.contains_key("offline_hide_seconds") {
            if let Some(minutes) = obj.get("offline_hide_minutes").and_then(int_value) {
                prefs.offline_hide_seconds = minutes * 60;
            }
        }

        prefs.finish(registry);
        prefs
    }

    /// 收敛范围并清洗非法值。
    fn finish(&mut self, registry: &DeviceRegistry) {
        if !BACKGROUND_MODES.contains(&self.background_mode.as_str()) {
            self.background_mode = String::from(BACKGROUND_LIVE_GLASS);
        }
        if !THEMES.contains(&self.theme.as_str()) {
            self.theme = String::from(THEME_SYSTEM);
        }
        if !CLOSE_BEHAVIORS.contains(&self.close_behavior.as_str()) {
            self.close_behavior = String::from(CLOSE_HIDE);
        }
        if !ACCENTS.contains(&self.accent.as_str()) {
            self.accent = String::from(ACCENT_SYSTEM);
        }
        if !TRAY_ACTIONS.contains(&self.tray_click_action.as_str()) {
            self.tray_click_action = String::from(TRAY_ACTION_PEEK);
        }
        if !TRAY_ACTIONS.contains(&self.tray_double_click_action.as_str()) {
            self.tray_double_click_action = String::from(TRAY_ACTION_OPEN);
        }
        self.refresh_seconds = self.refresh_seconds.clamp(10, 600);
        self.low_battery_threshold = self.low_battery_threshold.clamp(0, 90);
        self.offline_hide_seconds = self
            .offline_hide_seconds
            .clamp(MIN_OFFLINE_HIDE_SECONDS, MAX_OFFLINE_HIDE_SECONDS);
        self.sanitize_last_seen();
        self.sanitize_types(registry);
        self.sanitize_devices();
    }

    /// 丢掉非法时间戳：只接受有限正数。
    fn sanitize_last_seen(&mut self) {
        self.last_seen
            .retain(|_, stamp| stamp.is_finite() && *stamp > 0.0);
    }

    /// 给每个类型补齐默认色，非法值回落。托盘样式不再存类型级默认：改由设备清单的
    /// `types[].style` 提供，偏好层只记按设备的覆盖（避免旧默认值被反复写回而冒充「默认」）。
    fn sanitize_types(&mut self, registry: &DeviceRegistry) {
        for type_config in registry.types() {
            let color = self
                .colors
                .get(&type_config.key)
                .filter(|value| value.starts_with('#'))
                .cloned()
                .unwrap_or_else(|| type_config.color.clone());
            self.colors.insert(type_config.key.clone(), color);
        }
    }

    /// 丢掉非法的按设备覆盖项（丢了自动回落到类型默认）。
    fn sanitize_devices(&mut self) {
        self.device_colors.retain(|_, color| color.starts_with('#'));
        self.device_styles
            .retain(|_, style| STYLES.contains(&style.as_str()));
    }

    /// 所属类型的颜色；类型缺失时用默认蓝。
    #[must_use]
    pub fn color_for(&self, type_key: &str) -> &str {
        self.colors
            .get(type_key)
            .map(String::as_str)
            .unwrap_or("#0A84FF")
    }

    /// 托盘点击动作的取值：`double = true` 取双击，否则取单击。
    #[must_use]
    pub fn tray_action(&self, double: bool) -> &str {
        if double {
            &self.tray_double_click_action
        } else {
            &self.tray_click_action
        }
    }

    /// 设备自己的颜色优先，没设过就跟随所属类型。
    #[must_use]
    pub fn color_for_device(&self, device_id: &str, type_key: &str) -> String {
        self.device_colors
            .get(device_id)
            .filter(|color| color.starts_with('#'))
            .cloned()
            .unwrap_or_else(|| self.color_for(type_key).to_string())
    }

    /// 设备自己的样式优先，没设过就用所属类型的默认样式（来自设备清单）。
    ///
    /// 「恢复默认」清掉设备覆盖后走这里，落到的必须是清单里的默认值（内置为数字），
    /// 不能是偏好文件里遗留的旧值。
    #[must_use]
    pub fn style_for_device(&self, device_id: &str, type_style: &str) -> String {
        self.device_styles
            .get(device_id)
            .filter(|style| STYLES.contains(&style.as_str()))
            .cloned()
            .unwrap_or_else(|| {
                if STYLES.contains(&type_style) {
                    type_style.to_string()
                } else {
                    String::from("number")
                }
            })
    }

    /// 序列化成 `preferences.json` 的形态。
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("colors".into(), serde_json::to_value(&self.colors).unwrap_or_default());
        obj.insert(
            "device_colors".into(),
            serde_json::to_value(&self.device_colors).unwrap_or_default(),
        );
        obj.insert(
            "device_styles".into(),
            serde_json::to_value(&self.device_styles).unwrap_or_default(),
        );
        obj.insert("refresh_seconds".into(), Value::from(self.refresh_seconds));
        obj.insert("autostart".into(), Value::Bool(self.autostart));
        obj.insert(
            "start_minimized".into(),
            Value::Bool(self.start_minimized),
        );
        obj.insert(
            "close_behavior".into(),
            Value::String(self.close_behavior.clone()),
        );
        obj.insert(
            "tray_click_action".into(),
            Value::String(self.tray_click_action.clone()),
        );
        obj.insert(
            "tray_double_click_action".into(),
            Value::String(self.tray_double_click_action.clone()),
        );
        obj.insert(
            "low_battery_threshold".into(),
            Value::from(self.low_battery_threshold),
        );
        obj.insert("notifications".into(), Value::Bool(self.notifications));
        obj.insert(
            "mute_in_fullscreen".into(),
            Value::Bool(self.mute_in_fullscreen),
        );
        obj.insert("auto_add".into(), Value::Bool(self.auto_add));
        obj.insert(
            "device_order".into(),
            Value::Array(self.device_order.iter().cloned().map(Value::String).collect()),
        );
        obj.insert(
            "tray_hidden_devices".into(),
            Value::Array(
                self.tray_hidden_devices
                    .iter()
                    .cloned()
                    .map(Value::String)
                    .collect(),
            ),
        );
        obj.insert(
            "background_mode".into(),
            Value::String(self.background_mode.clone()),
        );
        obj.insert("theme".into(), Value::String(self.theme.clone()));
        obj.insert("accent".into(), Value::String(self.accent.clone()));
        obj.insert(
            "auto_hide_offline".into(),
            Value::Bool(self.auto_hide_offline),
        );
        obj.insert(
            "offline_hide_seconds".into(),
            Value::from(self.offline_hide_seconds),
        );
        obj.insert(
            "last_seen".into(),
            serde_json::to_value(&self.last_seen).unwrap_or_default(),
        );
        Value::Object(obj)
    }

    /// 原子保存；写不进去返回 `false`。
    #[must_use]
    pub fn save(&self, path: &Path) -> bool {
        match serde_json::to_string_pretty(&self.to_json()) {
            Ok(text) => write_atomic(path, &text),
            Err(_) => false,
        }
    }
}

fn string_map(value: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(obj) = value.as_object() {
        for (key, item) in obj {
            if let Some(text) = item.as_str() {
                out.insert(key.clone(), text.to_string());
            }
        }
    }
    out
}

fn float_map(value: &Value) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    if let Some(obj) = value.as_object() {
        for (key, item) in obj {
            let parsed = match item {
                Value::Number(number) => number.as_f64(),
                Value::String(text) => text.trim().parse::<f64>().ok(),
                _ => None,
            };
            if let Some(stamp) = parsed {
                out.insert(key.clone(), stamp);
            }
        }
    }
    out
}

fn string_list(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| match item {
                    Value::String(text) => Some(text.clone()),
                    Value::Number(number) => Some(number.to_string()),
                    Value::Bool(flag) => Some(flag.to_string()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn int_value(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|f| f as i64)),
        Value::String(text) => text.trim().parse::<i64>().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BUNDLED_DEVICES_JSON, DeviceRegistry};

    fn registry() -> DeviceRegistry {
        DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, None)
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ph-prefs-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).expect("建临时目录");
        dir
    }

    #[test]
    fn defaults_match_python_version() {
        let prefs = Preferences::default();
        assert_eq!(prefs.refresh_seconds, 60);
        assert_eq!(prefs.low_battery_threshold, 20);
        assert_eq!(prefs.offline_hide_seconds, 600);
        assert!(prefs.start_minimized);
        assert_eq!(prefs.close_behavior, CLOSE_HIDE);
        assert!(prefs.notifications);
        assert!(prefs.mute_in_fullscreen);
        assert!(prefs.auto_add);
        assert!(prefs.auto_hide_offline);
        assert!(prefs.autostart);
        assert_eq!(prefs.background_mode, BACKGROUND_LIVE_GLASS);
        assert_eq!(prefs.theme, THEME_SYSTEM);
        assert_eq!(prefs.accent, ACCENT_SYSTEM);
        assert_eq!(prefs.tray_action(false), TRAY_ACTION_PEEK);
        assert_eq!(prefs.tray_action(true), TRAY_ACTION_OPEN);
    }

    /// 托盘动作用三档白名单：认不出的值一律退回默认。
    #[test]
    fn tray_actions_fall_back_to_defaults() {
        let reg = registry();
        let raw = serde_json::json!({
            "tray_click_action": "explode",
            "tray_double_click_action": 42
        });
        let prefs = Preferences::from_json(&raw, &reg);
        assert_eq!(prefs.tray_click_action, TRAY_ACTION_PEEK);
        assert_eq!(prefs.tray_double_click_action, TRAY_ACTION_OPEN);

        let kept = serde_json::json!({
            "tray_click_action": "none",
            "tray_double_click_action": "peek"
        });
        let prefs = Preferences::from_json(&kept, &reg);
        assert_eq!(prefs.tray_action(false), TRAY_ACTION_NONE);
        assert_eq!(prefs.tray_action(true), TRAY_ACTION_PEEK);
        let round_trip = Preferences::from_json(&prefs.to_json(), &reg);
        assert_eq!(round_trip, prefs, "新键必须原样写回并读回");
    }

    #[test]
    fn empty_or_broken_input_still_gets_type_defaults() {
        let reg = registry();
        for raw in [Value::Null, serde_json::json!("garbage")] {
            let prefs = Preferences::from_json(&raw, &reg);
            assert_eq!(prefs.colors.get("mouse").map(String::as_str), Some("#0A84FF"));
            assert_eq!(prefs.style_for_device("any", "mouse"), "number");
        }
    }

    #[test]
    fn legacy_type_style_key_is_ignored() {
        let reg = registry();
        // 2.5.0 及更早会把类型默认样式写进偏好文件；它只是旧默认值的副本，
        // 不能反过来冒充「默认」——「恢复默认」要落到清单里的数字。
        let raw = serde_json::json!({
            "styles": { "mouse": "ring", "keyboard": "bar" },
            "device_styles": { "logitech-gpx-superlight": "bar" }
        });
        let prefs = Preferences::from_json(&raw, &reg);
        assert_eq!(
            prefs.style_for_device("logitech-gpx-superlight", "mouse"),
            "bar",
            "按设备设过的样式仍要生效"
        );
        assert_eq!(
            prefs.style_for_device("my-keyboard", "mouse"),
            "number",
            "没设过的设备走清单默认（数字），不能被旧 styles 键拖回环形"
        );
        assert!(
            prefs.to_json().get("styles").is_none(),
            "退役的键不再写回偏好文件"
        );
    }

    #[test]
    fn numeric_ranges_are_clamped() {
        let reg = registry();
        let raw = serde_json::json!({
            "refresh_seconds": 2, "low_battery_threshold": 200,
            "offline_hide_seconds": 99999
        });
        let prefs = Preferences::from_json(&raw, &reg);
        assert_eq!(prefs.refresh_seconds, 10);
        assert_eq!(prefs.low_battery_threshold, 90);
        assert_eq!(prefs.offline_hide_seconds, 3600);

        let raw = serde_json::json!({
            "refresh_seconds": 9999, "low_battery_threshold": -5,
            "offline_hide_seconds": -30
        });
        let prefs = Preferences::from_json(&raw, &reg);
        assert_eq!(prefs.refresh_seconds, 600);
        assert_eq!(prefs.low_battery_threshold, 0);
        assert_eq!(prefs.offline_hide_seconds, 0, "0 = 立刻收起，负值收敛到 0");

        // 0 是合法值（立刻收起），不能再被抬回 1 秒。
        let raw = serde_json::json!({"offline_hide_seconds": 0});
        assert_eq!(
            Preferences::from_json(&raw, &reg).offline_hide_seconds,
            0
        );
    }

    #[test]
    fn numeric_strings_are_accepted() {
        let reg = registry();
        let raw = serde_json::json!({"refresh_seconds": "120", "low_battery_threshold": "15"});
        let prefs = Preferences::from_json(&raw, &reg);
        assert_eq!(prefs.refresh_seconds, 120);
        assert_eq!(prefs.low_battery_threshold, 15);
    }

    #[test]
    fn legacy_live_glass_and_hide_minutes_are_migrated() {
        let reg = registry();
        let raw = serde_json::json!({"live_glass": false, "offline_hide_minutes": 10});
        let prefs = Preferences::from_json(&raw, &reg);
        assert_eq!(prefs.background_mode, BACKGROUND_WHITE);
        assert_eq!(prefs.offline_hide_seconds, 600);

        // 显式给了秒就不看分钟。
        let raw = serde_json::json!({"offline_hide_minutes": 30, "offline_hide_seconds": 5});
        let prefs = Preferences::from_json(&raw, &reg);
        assert_eq!(prefs.offline_hide_seconds, 5);
    }

    #[test]
    fn legacy_background_maps_to_theme_once() {
        let reg = registry();
        let white = Preferences::from_json(
            &serde_json::json!({"background_mode": "white"}),
            &reg,
        );
        assert_eq!(white.theme, THEME_LIGHT);

        let glass = Preferences::from_json(
            &serde_json::json!({"background_mode": "live_glass"}),
            &reg,
        );
        assert_eq!(glass.theme, THEME_SYSTEM);

        // theme 键存在时以 theme 为准，不再看旧字段。
        let explicit = Preferences::from_json(
            &serde_json::json!({"background_mode": "white", "theme": "dark"}),
            &reg,
        );
        assert_eq!(explicit.theme, THEME_DARK);

        // 以前只有 live_glass 布尔值时也能迁移。
        let legacy_bool = Preferences::from_json(
            &serde_json::json!({"live_glass": false}),
            &reg,
        );
        assert_eq!(legacy_bool.theme, THEME_LIGHT);
    }

    #[test]
    fn invalid_theme_and_accent_fall_back() {
        let reg = registry();
        let prefs = Preferences::from_json(
            &serde_json::json!({"theme": "neon", "accent": "teal", "close_behavior": "minimize"}),
            &reg,
        );
        assert_eq!(prefs.theme, THEME_SYSTEM);
        assert_eq!(prefs.accent, ACCENT_SYSTEM);
        assert_eq!(prefs.close_behavior, CLOSE_HIDE);
    }

    #[test]
    fn theme_and_accent_roundtrip() {
        let reg = registry();
        let dir = temp_dir("theme-roundtrip");
        let path = dir.join("preferences.json");
        let prefs = Preferences {
            theme: THEME_CUSTOM.to_string(),
            accent: String::from("purple"),
            ..Preferences::default()
        };
        assert!(prefs.save(&path));
        let loaded = Preferences::load(&path, &reg);
        assert_eq!(loaded.theme, THEME_CUSTOM);
        assert_eq!(loaded.accent, "purple");
        assert_eq!(loaded.to_json().get("theme").and_then(Value::as_str), Some("custom"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_background_mode_falls_back_to_live_glass() {
        let reg = registry();
        let raw = serde_json::json!({"background_mode": "neon"});
        assert_eq!(
            Preferences::from_json(&raw, &reg).background_mode,
            BACKGROUND_LIVE_GLASS
        );
    }

    /// demo 字段一律不认，序列化也不再写它。
    #[test]
    fn demo_flag_is_ignored_and_not_written_back() {
        let reg = registry();
        let raw = serde_json::json!({"demo": true});
        let prefs = Preferences::from_json(&raw, &reg);
        assert!(prefs.to_json().get("demo").is_none());
    }

    /// 退役的 `tray_show_percent` 开关：旧 JSON 里的键像 `demo` 一样被忽略，
    /// 序列化也不再写回 —— 否则用户会看到自己改不了、也删不掉的旧设置被"复活"。
    #[test]
    fn retired_tray_show_percent_is_ignored_and_not_written_back() {
        let reg = registry();
        let raw = serde_json::json!({"tray_show_percent": true, "refresh_seconds": 30});
        let prefs = Preferences::from_json(&raw, &reg);
        assert_eq!(prefs.refresh_seconds, 30, "同文件里的其它键照常生效");
        assert!(
            prefs.to_json().get("tray_show_percent").is_none(),
            "退役键不许再写回 preferences.json"
        );
    }

    #[test]
    fn last_seen_keeps_only_finite_positive_numbers() {
        let reg = registry();
        let raw = serde_json::json!({
            "last_seen": {"a": 1.5, "b": -3, "c": "7.25", "d": "abc", "e": null}
        });
        let prefs = Preferences::from_json(&raw, &reg);
        assert_eq!(prefs.last_seen.get("a"), Some(&1.5));
        assert_eq!(prefs.last_seen.get("c"), Some(&7.25));
        assert!(!prefs.last_seen.contains_key("b"));
        assert!(!prefs.last_seen.contains_key("d"));
        assert!(!prefs.last_seen.contains_key("e"));
    }

    #[test]
    fn invalid_device_overrides_are_dropped() {
        let reg = registry();
        let raw = serde_json::json!({
            "device_colors": {"a": "#112233", "b": "red"},
            "device_styles": {"a": "bar", "b": "pie"}
        });
        let prefs = Preferences::from_json(&raw, &reg);
        assert_eq!(prefs.device_colors.len(), 1);
        assert_eq!(prefs.device_colors.get("a").map(String::as_str), Some("#112233"));
        assert_eq!(prefs.device_styles.len(), 1);
        assert_eq!(prefs.device_styles.get("a").map(String::as_str), Some("bar"));
    }

    #[test]
    fn color_and_style_lookup_prefers_device_override() {
        let reg = registry();
        let raw = serde_json::json!({
            "colors": {"mouse": "#111111"},
            "device_colors": {"logitech-gpx-superlight": "#222222"}
        });
        let prefs = Preferences::from_json(&raw, &reg);
        assert_eq!(prefs.color_for("mouse"), "#111111");
        assert_eq!(
            prefs.color_for_device("logitech-gpx-superlight", "mouse"),
            "#222222"
        );
        assert_eq!(prefs.color_for_device("unknown", "mouse"), "#111111");
        assert_eq!(prefs.style_for_device("unknown", "number"), "number");
        assert_eq!(
            prefs.style_for_device("unknown", "spiral"),
            "number",
            "清单给了非法样式时也走数字"
        );
    }

    #[test]
    fn save_and_load_roundtrip() {
        let reg = registry();
        let dir = temp_dir("roundtrip");
        let path = dir.join("preferences.json");
        let mut prefs = Preferences {
            refresh_seconds: 30,
            close_behavior: CLOSE_EXIT.to_string(),
            background_mode: BACKGROUND_WHITE.to_string(),
            device_order: vec!["b".into(), "a".into()],
            ..Preferences::default()
        };
        prefs.last_seen.insert("a".into(), 123.5);
        assert!(prefs.save(&path));

        let loaded = Preferences::load(&path, &reg);
        assert_eq!(loaded.refresh_seconds, 30);
        assert_eq!(loaded.close_behavior, CLOSE_EXIT);
        assert_eq!(loaded.background_mode, BACKGROUND_WHITE);
        assert_eq!(loaded.device_order, ["b", "a"]);
        assert_eq!(loaded.last_seen.get("a"), Some(&123.5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_returns_defaults() {
        let reg = registry();
        let prefs = Preferences::load(Path::new(r"Z:\definitely\missing\preferences.json"), &reg);
        assert_eq!(prefs.refresh_seconds, 60);
    }
}

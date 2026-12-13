//! 设置页的节 / 组 / 行 / 控件模型。
//!
//! 前端不再写死设置项：它只按这里的顺序渲染，并根据 `action` 调用对应命令。
//! 这样“恢复默认”“联动禁用”“单设备一组”都由后端一处定义。

use ph_core::config::{DeviceRegistry, STYLES};
use ph_core::prefs::{
    Preferences, ACCENT_SYSTEM, ACCENTS, CLOSE_EXIT, CLOSE_HIDE, THEME_CUSTOM, THEME_DARK,
    THEME_LIGHT, THEME_SYSTEM, THEMES,
};
use ph_monitor::presence;
use serde::Serialize;
use serde_json::{json, Value};

/// 恢复默认按钮的二次确认文案由前端按节名拼，这里只给数据。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsModel {
    /// 从左栏导航到页面正文，顺序完全由这里决定。
    pub sections: Vec<Section>,
}

/// 一个设置节。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub resettable: bool,
    pub at_defaults: bool,
    pub groups: Vec<Group>,
}

/// 节内的一组行，通常对应一张卡片。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub title: String,
    pub at_defaults: bool,
    pub rows: Vec<Row>,
}

/// 一行设置。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub label: String,
    pub description: String,
    pub hide_label: bool,
    pub at_defaults: bool,
    pub enabled_when: Option<Condition>,
    pub choice_when: Option<Condition>,
    pub visible_when: Option<Condition>,
    pub control: Control,
}

/// 简单的状态条件：`path` 解析出的值等于 `equals` 时成立。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Condition {
    pub path: String,
    pub equals: Value,
}

/// 控件种类。新增种类时前端必须同时支持，测试会穷举。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Control {
    pub kind: String,
    pub value: Value,
    pub key: String,
    pub action: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
    /// 只读值是否用等宽字体（版本、仓库地址为 true；作者、许可为 false）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mono: Option<bool>,
    /// 只读值前的单色图标名（sprite 里的 `ico-*`）；多数行没有。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// 控件自身是否可用（例如没有缓存时禁用「清空」）；多数控件由行条件决定。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// 按钮文字；只有 `button` 控件用。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// 行内主控件右侧的附加按钮（路径行的「复制 / 更改」、缓存行的「清空」）。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extras: Vec<Control>,
}

/// 分段 / 磁贴的一个选项。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub value: Value,
    pub label: String,
}

impl Control {
    fn new(kind: &str, key: &str, value: Value, action: Value) -> Self {
        Self {
            kind: kind.to_string(),
            value,
            key: key.to_string(),
            action,
            min: None,
            max: None,
            step: None,
            unit: None,
            choices: Vec::new(),
            mono: None,
            icon: None,
            enabled: None,
            text: None,
            extras: Vec::new(),
        }
    }

    fn range(mut self, min: i64, max: i64, step: i64, unit: &str) -> Self {
        self.min = Some(min);
        self.max = Some(max);
        self.step = Some(step);
        self.unit = Some(unit.to_string());
        self
    }

    fn choices(mut self, choices: &[(Value, &str)]) -> Self {
        self.choices = choices
            .iter()
            .map(|(value, label)| Choice {
                value: value.clone(),
                label: (*label).to_string(),
            })
            .collect();
        self
    }

    fn mono(mut self) -> Self {
        self.mono = Some(true);
        self
    }

    fn icon(mut self, name: &str) -> Self {
        self.icon = Some(name.to_string());
        self
    }

    fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = Some(enabled);
        self
    }

    fn text(mut self, text: &str) -> Self {
        self.text = Some(text.to_string());
        self
    }

    fn button(key: &str, text: &str, action: Value) -> Self {
        Self::new("button", key, Value::Null, action).text(text)
    }

    fn extras(mut self, extras: Vec<Control>) -> Self {
        self.extras = extras;
        self
    }
}

impl Row {
    fn new(id: &str, label: &str, description: &str, control: Control) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            description: description.to_string(),
            hide_label: false,
            at_defaults: false,
            enabled_when: None,
            choice_when: None,
            visible_when: None,
            control,
        }
    }

    fn at_defaults(mut self, value: bool) -> Self {
        self.at_defaults = value;
        self
    }

    fn enabled_when(mut self, condition: Option<Condition>) -> Self {
        self.enabled_when = condition;
        self
    }

    fn choice_when(mut self, condition: Option<Condition>) -> Self {
        self.choice_when = condition;
        self
    }

    fn hide_label(mut self, value: bool) -> Self {
        self.hide_label = value;
        self
    }
}

impl Group {
    fn new(id: &str, title: &str, rows: Vec<Row>) -> Self {
        let at_defaults = rows.iter().all(|row| row.at_defaults);
        Self {
            id: id.to_string(),
            title: title.to_string(),
            at_defaults,
            rows,
        }
    }
}

impl Section {
    fn new(id: &str, title: &str, subtitle: &str, resettable: bool, groups: Vec<Group>) -> Self {
        let at_defaults = groups.iter().all(|group| group.at_defaults);
        Self {
            id: id.to_string(),
            title: title.to_string(),
            subtitle: subtitle.to_string(),
            resettable,
            at_defaults,
            groups,
        }
    }
}

fn pref_action(key: &str) -> Value {
    json!({ "command": "update_pref", "key": key })
}

fn device_action(command: &str, id: &str) -> Value {
    json!({ "command": command, "id": id })
}

fn open_data_action() -> Value {
    json!({ "command": "open_data_dir" })
}

fn when(path: &str, equals: Value) -> Option<Condition> {
    Some(Condition {
        path: path.to_string(),
        equals,
    })
}

fn toggle(key: &str, value: bool) -> Control {
    Control::new("toggle", key, json!(value), pref_action(key))
}

fn segment(key: &str, value: Value, choices: &[(Value, &str)]) -> Control {
    Control::new("segment", key, value, pref_action(key)).choices(choices)
}

fn tiles(key: &str, value: Value, choices: &[(Value, &str)]) -> Control {
    Control::new("tiles", key, value, pref_action(key)).choices(choices)
}

fn swatches(key: &str, value: Value, choices: &[(Value, &str)]) -> Control {
    Control::new("swatches", key, value, pref_action(key)).choices(choices)
}

fn theme_choices() -> Vec<(Value, &'static str)> {
    THEMES
        .iter()
        .map(|id| {
            let label = match *id {
                THEME_SYSTEM => "跟随系统",
                THEME_LIGHT => "浅色",
                THEME_DARK => "深色",
                THEME_CUSTOM => "自定义",
                _ => "主题",
            };
            (json!(id), label)
        })
        .collect()
}

fn accent_choices() -> Vec<(Value, &'static str)> {
    ACCENTS
        .iter()
        .filter(|id| **id != ACCENT_SYSTEM)
        .map(|id| {
            let label = match *id {
                "orange" => "橙色",
                "pink" => "粉色",
                "green" => "绿色",
                "blue" => "蓝色",
                "purple" => "紫色",
                _ => "主题色",
            };
            (json!(id), label)
        })
        .collect()
}

/// 构造完整设置模型。
#[must_use]
pub fn model(
    registry: &DeviceRegistry,
    prefs: &Preferences,
    data_dir: &str,
    autostart: bool,
    version: &str,
    installed: bool,
) -> SettingsModel {
    let defaults = Preferences::default();
    let sections = vec![
        monitor_section(prefs, &defaults),
        display_section(prefs, &defaults),
        startup_section(prefs, &defaults, autostart),
        devices_section(registry, prefs),
        data_section(data_dir),
        about_section(version, installed),
    ];
    SettingsModel { sections }
}

fn monitor_section(prefs: &Preferences, defaults: &Preferences) -> Section {
    let monitor = Group::new(
        "monitor",
        "监测",
        vec![
            Row::new(
                "refresh_seconds",
                "刷新间隔",
                "两次扫描之间等待的时间",
                Control::new(
                    "range",
                    "refresh_seconds",
                    json!(prefs.refresh_seconds),
                    pref_action("refresh_seconds"),
                )
                .range(10, 600, 10, "秒"),
            )
            .at_defaults(prefs.refresh_seconds == defaults.refresh_seconds),
            Row::new(
                "low_battery_threshold",
                "低电量阈值",
                "低于或等于此值时提醒",
                Control::new(
                    "range",
                    "low_battery_threshold",
                    json!(prefs.low_battery_threshold),
                    pref_action("low_battery_threshold"),
                )
                .range(0, 90, 1, "%"),
            )
            .at_defaults(prefs.low_battery_threshold == defaults.low_battery_threshold),
        ],
    );
    let notify = Group::new(
        "notify",
        "提醒",
        vec![
            Row::new(
                "notifications",
                "低电量气泡提醒",
                "仅在跌破阈值时提醒一次，同设备 30 分钟内不重复",
                toggle("notifications", prefs.notifications),
            )
            .at_defaults(prefs.notifications == defaults.notifications),
            Row::new(
                "mute_in_fullscreen",
                "全屏时暂停提醒",
                "全屏游戏或视频结束后补上",
                toggle("mute_in_fullscreen", prefs.mute_in_fullscreen),
            )
            .at_defaults(prefs.mute_in_fullscreen == defaults.mute_in_fullscreen),
            Row::new(
                "auto_hide_offline",
                "自动收起断连设备",
                "长时间读不到的设备不再占面板与托盘",
                toggle("auto_hide_offline", prefs.auto_hide_offline),
            )
            .at_defaults(prefs.auto_hide_offline == defaults.auto_hide_offline),
            Row::new(
                "offline_hide_seconds",
                "断连多久后收起",
                "从最后一次被看见开始计时",
                segment(
                    "offline_hide_seconds",
                    json!(prefs.offline_hide_seconds),
                    &[
                        (json!(60), "1 分钟"),
                        (json!(300), "5 分钟"),
                        (json!(600), "10 分钟"),
                        (json!(1800), "30 分钟"),
                    ],
                ),
            )
            .at_defaults(prefs.offline_hide_seconds == defaults.offline_hide_seconds)
            .enabled_when(when("prefs.auto_hide_offline", json!(true))),
        ],
    );
    let groups = vec![monitor, notify];
    Section::new(
        "monitor",
        "监测与提醒",
        "扫描节奏、低电量阈值与提醒行为。",
        true,
        groups,
    )
}

fn display_section(prefs: &Preferences, defaults: &Preferences) -> Section {
    let theme_choices = theme_choices();
    let accent_choices = accent_choices();
    let effective_accent = if prefs.theme == THEME_CUSTOM {
        if prefs.accent == ACCENT_SYSTEM {
            "orange"
        } else {
            prefs.accent.as_str()
        }
    } else {
        ACCENT_SYSTEM
    };
    let tray = Group::new(
        "tray",
        "托盘",
        vec![Row::new(
            "tray_show_percent",
            "托盘图标显示电量数字",
            "关闭后使用电池外壳画法",
            toggle("tray_show_percent", prefs.tray_show_percent),
        )
        .at_defaults(prefs.tray_show_percent == defaults.tray_show_percent)],
    );
    let theme_row = Row::new(
        "theme",
        "主题",
        "跟随系统会随 Windows 明暗切换。",
        tiles("theme", json!(prefs.theme), &theme_choices),
    )
    .hide_label(true)
    .at_defaults(prefs.theme == defaults.theme);
    let accent_row = Row::new(
        "accent",
        "主题色",
        "仅在自定义主题下生效，其余三档使用系统蓝。",
        swatches("accent", json!(effective_accent), &accent_choices),
    )
    .at_defaults(effective_accent == defaults.accent.as_str())
    .choice_when(when("prefs.theme", json!(THEME_CUSTOM)));
    let theme = Group::new("theme", "主题", vec![theme_row, accent_row]);

    Section::new(
        "display",
        "显示与主题",
        "托盘数字与窗口主题。",
        true,
        vec![tray, theme],
    )
}

fn startup_section(prefs: &Preferences, defaults: &Preferences, autostart: bool) -> Section {
    let row_autostart = Row::new(
        "autostart",
        "开机自启动",
        "写入当前用户的启动项，无需管理员权限",
        Control::new(
            "toggle",
            "autostart",
            json!(autostart),
            json!({ "command": "set_autostart" }),
        ),
    )
    .at_defaults(!autostart);
    let row_minimized = Row::new(
        "start_minimized",
        "启动时最小化",
        "只在开机自启动时生效；手动启动不受影响",
        toggle("start_minimized", prefs.start_minimized),
    )
    .at_defaults(prefs.start_minimized == defaults.start_minimized)
    .enabled_when(when("autostart", json!(true)));
    let row_close = Row::new(
        "close_behavior",
        "关闭窗口时",
        "隐藏到托盘可继续监测；退出会结束监测，下次启动再恢复",
        segment(
            "close_behavior",
            json!(close_behavior_of(prefs)),
            &[
                (json!(CLOSE_HIDE), "隐藏"),
                (json!(CLOSE_EXIT), "退出"),
            ],
        ),
    )
    .at_defaults(prefs.close_behavior == defaults.close_behavior);
    let groups = vec![Group::new(
        "startup",
        "启动与退出",
        vec![row_autostart, row_minimized, row_close],
    )];
    let at_defaults = !autostart
        && prefs.start_minimized == defaults.start_minimized
        && prefs.close_behavior == defaults.close_behavior;
    Section {
        id: "startup".to_string(),
        title: "启动与关闭".to_string(),
        subtitle: "开机自启、启动时最小化与关闭行为。".to_string(),
        resettable: true,
        at_defaults,
        groups,
    }
}

/// 旧配置没有 `close_behavior` 时默认隐藏；模型里再兜底一次。
fn close_behavior_of(prefs: &Preferences) -> &str {
    if ph_core::prefs::CLOSE_BEHAVIORS.contains(&prefs.close_behavior.as_str()) {
        prefs.close_behavior.as_str()
    } else {
        CLOSE_HIDE
    }
}

fn devices_section(registry: &DeviceRegistry, prefs: &Preferences) -> Section {
    let device_refs: Vec<&ph_core::config::DeviceConfig> = registry.devices().iter().collect();
    let devices = presence::ordered_devices(&device_refs, prefs);
    let groups = devices
        .iter()
        .enumerate()
        .map(|(index, device)| {
            let id = device.id.as_str();
            let style = prefs.style_for_device(id, &device.device_type);
            let color = prefs.color_for_device(id, &device.device_type);
            let enabled_condition = when(&format!("devices.{id}.enabled"), json!(true));
            let rows = vec![
                Row::new(
                    "enabled",
                    "启用",
                    "停用后不再扫描，也不占托盘",
                    Control::new(
                        "toggle",
                        &format!("devices.{id}.enabled"),
                        json!(device.enabled),
                        device_action("set_device_enabled", id),
                    ),
                )
                .at_defaults(true),
                Row::new(
                    "tray_visible",
                    "托盘显示",
                    "每台设备可以单独隐藏托盘图标",
                    Control::new(
                        "toggle",
                        &format!("devices.{id}.tray_visible"),
                        json!(!prefs.tray_hidden_devices.contains(&device.id)),
                        device_action("set_device_tray_visible", id),
                    ),
                )
                .at_defaults(!prefs.tray_hidden_devices.contains(&device.id))
                .enabled_when(enabled_condition.clone()),
                Row::new(
                    "style",
                    "样式",
                    "环、条或纯数字",
                    Control::new(
                        "segment",
                        &format!("devices.{id}.style"),
                        json!(style),
                        device_action("set_device_style", id),
                    )
                    .choices(
                        &STYLES
                            .iter()
                            .map(|style| {
                                let label = match *style {
                                    "ring" => "环",
                                    "bar" => "条",
                                    "number" => "数字",
                                    other => other,
                                };
                                (json!(style), label)
                            })
                            .collect::<Vec<_>>(),
                    ),
                )
                .at_defaults(!prefs.device_styles.contains_key(id))
                .enabled_when(enabled_condition.clone()),
                Row::new(
                    "color",
                    "颜色",
                    "每台设备单独取色",
                    Control::new(
                        "color",
                        &format!("devices.{id}.color"),
                        json!(color),
                        device_action("set_device_color", id),
                    ),
                )
                .at_defaults(!prefs.device_colors.contains_key(id))
                .enabled_when(enabled_condition.clone()),
                Row::new(
                    "order",
                    "排序",
                    "调整面板与托盘中的顺序",
                    Control {
                        kind: "order".to_string(),
                        value: json!(index),
                        key: format!("devices.{id}.order"),
                        action: device_action("move_device", id),
                        min: Some(0),
                        max: Some(devices.len().saturating_sub(1) as i64),
                        step: None,
                        unit: None,
                        choices: Vec::new(),
                        mono: None,
                        icon: None,
                        enabled: None,
                        text: None,
                        extras: Vec::new(),
                    },
                )
                .at_defaults(prefs.device_order.is_empty())
                .enabled_when(enabled_condition),
            ];
            Group::new(&format!("device.{id}"), &device.display_name, rows)
        })
        .collect::<Vec<_>>();
    let at_defaults = prefs.device_colors.is_empty()
        && prefs.device_styles.is_empty()
        && prefs.device_order.is_empty()
        && prefs.tray_hidden_devices.is_empty();
    Section {
        id: "devices".to_string(),
        title: "设备".to_string(),
        subtitle: "启用设备，并调整颜色、样式与顺序。".to_string(),
        resettable: true,
        at_defaults,
        groups,
    }
}

fn data_section(data_dir: &str) -> Section {
    let has_override = ph_core::paths::has_override();
    let cache = ph_shell::logging::cache_bytes(
        std::path::Path::new(data_dir),
        ph_core::LOG_FILE_NAME,
    );
    let group = Group::new(
        "data",
        "位置与缓存",
        vec![
            Row::new(
                "data_dir",
                "数据目录",
                if has_override {
                    "当前使用外部覆盖目录；点击路径打开，更改后重启生效"
                } else {
                    "默认在程序同级 data 文件夹；点击路径打开"
                },
                Control::new("path", "data_dir", json!(data_dir), open_data_action()).extras(vec![
                    Control::button("data.copy", "复制路径", copy_data_action()),
                    Control::button("data.change", "更改", choose_data_action()),
                ]),
            )
            .at_defaults(!has_override),
            Row::new(
                "data_cache",
                "缓存占用",
                "日志与归档占用；清空只删日志，不动配置",
                Control::new(
                    "value",
                    "data.cache",
                    json!(format_bytes(cache)),
                    Value::Null,
                )
                .extras(vec![
                    Control::button("data.clear", "清空", clear_cache_action()).enabled(cache > 0),
                ]),
            )
            .at_defaults(true),
        ],
    );
    Section::new(
        "data",
        "数据与缓存",
        "数据目录、外部覆盖与日志缓存。",
        true,
        vec![group],
    )
}

fn choose_data_action() -> Value {
    json!({ "command": "choose_data_dir" })
}

fn copy_data_action() -> Value {
    json!({ "command": "copy_data_dir" })
}

fn clear_cache_action() -> Value {
    json!({ "command": "clear_cache" })
}

/// 缓存显示用；保持一位小数，0 直接显示 `0 B`。
fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return String::from("0 B");
    }
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    if bytes < 1024 * 1024 {
        return format!("{:.1} KB", bytes as f64 / 1024.0);
    }
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

fn about_section(version: &str, installed: bool) -> Section {
    let value = |label: &str, key: &str, text: &str, mono: bool| {
        let control = Control::new("value", key, json!(text), Value::Null);
        let control = if mono { control.mono() } else { control };
        Row::new(label, label, "", control).at_defaults(true)
    };
    let channel = if installed { "安装版" } else { "便携版" };
    let product = Row::new(
        "产品",
        "产品",
        "",
        Control::new(
            "value",
            "about.product",
            json!(ph_core::full_name()),
            Value::Null,
        )
        .icon("battery"),
    )
    .at_defaults(true);
    let profile = Group::new(
        "about-profile",
        "版本与作者",
        vec![
            product,
            value(
                "版本",
                "about.version",
                &format!("v{version}（{channel}）"),
                true,
            ),
            value("作者", "about.author", "毅One", false),
        ],
    );
    let legal = Group::new(
        "about-legal",
        "仓库与许可",
        vec![
            value(
                "仓库",
                "about.repo",
                "https://github.com/Yi-One1/PowerHub",
                true,
            ),
            value("许可", "about.license", "MIT", false),
        ],
    );
    let update = Group::new(
        "about-update",
        "更新",
        vec![
            Row::new(
                "update",
                "状态",
                "",
                Control::new(
                    "update",
                    "about.update",
                    Value::Null,
                    json!({ "command": "check_update" }),
                ),
            )
            .at_defaults(true),
        ],
    );
    Section {
        id: "about".to_string(),
        title: "关于".to_string(),
        subtitle: "版本、作者、仓库、许可与更新。".to_string(),
        resettable: false,
        at_defaults: true,
        groups: vec![profile, legal, update],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ph_core::config::BUNDLED_DEVICES_JSON;

    fn registry() -> DeviceRegistry {
        DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, None)
    }

    fn model_default() -> SettingsModel {
        model(
            &registry(),
            &Preferences::default(),
            "C:/PowerHub/data",
            false,
            "2.0.0",
            false,
        )
    }

    #[test]
    fn sections_are_ordered_and_cover_six_ids() {
        let model = model_default();
        let ids: Vec<&str> = model.sections.iter().map(|section| section.id.as_str()).collect();
        assert_eq!(
            ids,
            ["monitor", "display", "startup", "devices", "data", "about"]
        );
        for section in &model.sections {
            assert!(!section.title.is_empty());
            assert!(section.subtitle.ends_with('。'), "副标题必须成句");
        }
    }

    #[test]
    fn every_device_has_its_own_group_with_five_rows() {
        let model = model_default();
        let devices = model
            .sections
            .iter()
            .find(|section| section.id == "devices")
            .expect("设备节");
        assert_eq!(devices.groups.len(), 4);
        for group in &devices.groups {
            assert_eq!(group.rows.len(), 5, "每台设备必须有五行");
            let labels: Vec<&str> = group.rows.iter().map(|row| row.label.as_str()).collect();
            assert_eq!(labels, ["启用", "托盘显示", "样式", "颜色", "排序"]);
        }
    }

    #[test]
    fn control_kinds_are_exhaustive() {
        let model = model_default();
        let mut kinds: Vec<String> = Vec::new();
        for section in &model.sections {
            for group in &section.groups {
                for row in &group.rows {
                    kinds.push(row.control.kind.clone());
                    kinds.extend(row.control.extras.iter().map(|extra| extra.kind.clone()));
                }
            }
        }
        for kind in [
            "toggle", "range", "segment", "tiles", "swatches", "color", "order", "path", "value",
            "update", "button",
        ] {
            assert!(kinds.iter().any(|item| item == kind), "缺少控件：{kind}");
        }
    }

    #[test]
    fn every_control_kind_is_rendered_by_the_frontend() {
        let js = include_str!("../ui/dist/app.js");
        let model = model_default();
        let mut kinds: Vec<String> = Vec::new();
        for section in &model.sections {
            for group in &section.groups {
                for row in &group.rows {
                    kinds.push(row.control.kind.clone());
                    kinds.extend(row.control.extras.iter().map(|extra| extra.kind.clone()));
                }
            }
        }
        kinds.sort();
        kinds.dedup();
        for kind in kinds {
            assert!(
                js.contains(&format!("case \"{kind}\"")),
                "前端缺少控件分支：{kind}"
            );
        }
    }

    #[test]
    fn about_has_three_groups_and_version_channel() {
        let default_model = model_default();
        let about = default_model
            .sections
            .iter()
            .find(|s| s.id == "about")
            .unwrap();
        let titles: Vec<&str> = about.groups.iter().map(|group| group.title.as_str()).collect();
        assert_eq!(titles, ["版本与作者", "仓库与许可", "更新"]);
        let product = about.groups[0]
            .rows
            .iter()
            .find(|row| row.control.key == "about.product")
            .unwrap();
        assert_eq!(product.control.icon.as_deref(), Some("battery"), "关于页必须有产品图标");
        let version = about.groups[0]
            .rows
            .iter()
            .find(|row| row.control.key == "about.version")
            .unwrap();
        assert_eq!(version.control.kind, "value");
        assert!(version.control.value.as_str().unwrap().contains("（便携版）"));
        assert_eq!(version.control.mono, Some(true));

        let installed = super::model(
            &registry(),
            &Preferences::default(),
            "data",
            false,
            "2.0.0",
            true,
        );
        let installed_version = installed.sections.last().unwrap().groups[0]
            .rows
            .iter()
            .find(|row| row.control.key == "about.version")
            .unwrap();
        assert_eq!(
            installed_version.control.value.as_str(),
            Some("v2.0.0（安装版）")
        );

        let update = about.groups[2].rows[0].control.kind.as_str();
        assert_eq!(update, "update", "更新组必须用更新控件");
        assert_eq!(about.groups[2].rows[0].label, "状态");
        assert_ne!(
            about.groups[2].rows[0].label, about.groups[2].title,
            "行标签不得与组标题重复"
        );
    }

    #[test]
    fn display_has_theme_tiles_and_accent_swatches() {
        let default_model = model_default();
        let display = default_model
            .sections
            .iter()
            .find(|section| section.id == "display")
            .expect("显示节");
        assert_eq!(display.title, "显示与主题");
        let titles: Vec<&str> = display.groups.iter().map(|group| group.title.as_str()).collect();
        assert_eq!(titles, ["托盘", "主题"], "托盘和主题必须单独成组");
        assert!(
            !display
                .groups
                .iter()
                .flat_map(|group| group.rows.iter())
                .any(|row| row.control.key == "background_mode"),
            "柔光玻璃/纯白背景必须从设置页退役"
        );

        let theme = display.groups[1]
            .rows
            .iter()
            .find(|row| row.id == "theme")
            .expect("主题行");
        assert_eq!(theme.control.kind, "tiles");
        assert_eq!(theme.control.choices.len(), 4);
        assert!(theme.hide_label, "组标题已经叫主题，行标签只留给读屏");
        let theme_values: Vec<&str> = theme
            .control
            .choices
            .iter()
            .filter_map(|choice| choice.value.as_str())
            .collect();
        assert_eq!(theme_values, ["system", "light", "dark", "custom"]);

        let accent = display.groups[1]
            .rows
            .iter()
            .find(|row| row.id == "accent")
            .expect("主题色行");
        assert_eq!(accent.control.kind, "swatches");
        assert_eq!(accent.control.choices.len(), 5, "只有五套自定义主题色");
        assert_eq!(
            accent.choice_when.as_ref().map(|condition| condition.path.as_str()),
            Some("prefs.theme")
        );

        let custom = Preferences {
            theme: THEME_CUSTOM.to_string(),
            ..Preferences::default()
        };
        let custom_model = model(&registry(), &custom, "data", false, "2.0.0", false);
        let custom_accent = custom_model.sections[1].groups[1]
            .rows
            .iter()
            .find(|row| row.id == "accent")
            .expect("主题色行");
        assert_eq!(
            custom_accent.control.value.as_str(),
            Some("orange"),
            "自定义主题尚未选色时必须回落到第一套主题色"
        );
        assert!(!custom_accent.at_defaults);
    }

    #[test]
    fn defaults_mark_sections_and_rows() {
        let model = model_default();
        let monitor = model.sections.iter().find(|s| s.id == "monitor").unwrap();
        assert!(monitor.at_defaults);
        let display = model.sections.iter().find(|s| s.id == "display").unwrap();
        assert!(display.at_defaults);
        let startup = model.sections.iter().find(|s| s.id == "startup").unwrap();
        assert!(startup.at_defaults);
        let devices = model.sections.iter().find(|s| s.id == "devices").unwrap();
        assert!(devices.at_defaults);
        let data = model.sections.iter().find(|s| s.id == "data").unwrap();
        assert!(data.resettable);
        let about = model.sections.iter().find(|s| s.id == "about").unwrap();
        assert!(!about.resettable);
    }

    #[test]
    fn startup_section_has_close_behavior_choices() {
        let model = model_default();
        let startup = model
            .sections
            .iter()
            .find(|section| section.id == "startup")
            .unwrap();
        assert_eq!(startup.title, "启动与关闭");
        assert_eq!(startup.groups.len(), 1);
        assert_eq!(startup.groups[0].title, "启动与退出");
        let labels: Vec<&str> = startup.groups[0]
            .rows
            .iter()
            .map(|row| row.label.as_str())
            .collect();
        assert_eq!(labels, ["开机自启动", "启动时最小化", "关闭窗口时"]);
        let close = startup.groups[0]
            .rows
            .iter()
            .find(|row| row.id == "close_behavior")
            .unwrap();
        assert_eq!(close.control.kind, "segment");
        assert_eq!(close.control.value, json!(CLOSE_HIDE));
        let choices: Vec<&str> = close
            .control
            .choices
            .iter()
            .map(|choice| choice.label.as_str())
            .collect();
        assert_eq!(choices, ["隐藏", "退出"]);
        assert_eq!(
            close
                .control
                .choices
                .iter()
                .map(|choice| choice.value.clone())
                .collect::<Vec<_>>(),
            [json!(CLOSE_HIDE), json!(CLOSE_EXIT)]
        );
    }

    #[test]
    fn data_section_keeps_actions_on_the_row() {
        let model = model_default();
        let data = model
            .sections
            .iter()
            .find(|section| section.id == "data")
            .unwrap();
        assert_eq!(data.title, "数据与缓存");
        assert!(data.resettable);
        assert_eq!(data.groups[0].title, "位置与缓存");
        let labels: Vec<&str> = data.groups[0]
            .rows
            .iter()
            .map(|row| row.label.as_str())
            .collect();
        assert_eq!(labels, ["数据目录", "缓存占用"], "单个动作不能独占整行");

        let path = &data.groups[0].rows[0].control;
        assert_eq!(path.kind, "path");
        assert_eq!(path.action["command"], "open_data_dir");
        let path_extras: Vec<&str> = path
            .extras
            .iter()
            .map(|extra| extra.action["command"].as_str().unwrap())
            .collect();
        assert_eq!(path_extras, ["copy_data_dir", "choose_data_dir"]);
        assert!(path.extras.iter().all(|extra| extra.kind == "button"));

        let cache = &data.groups[0].rows[1].control;
        assert_eq!(cache.kind, "value");
        assert!(cache.value.as_str().unwrap().ends_with('B'));
        assert_eq!(cache.extras.len(), 1);
        assert_eq!(cache.extras[0].action["command"], "clear_cache");
        assert_eq!(cache.extras[0].enabled, Some(false), "没有缓存时不能点清空");
    }

    #[test]
    fn cache_size_format_is_readable() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1023), "1023 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
    }

    #[test]
    fn changed_prefs_clear_at_defaults() {
        let prefs = Preferences {
            refresh_seconds: 30,
            tray_show_percent: true,
            start_minimized: false,
            device_order: vec!["edifier-g3max".into()],
            ..Preferences::default()
        };
        let model = model(&registry(), &prefs, "data", true, "2.0.0", false);
        for id in ["monitor", "display", "startup", "devices"] {
            assert!(
                !model.sections.iter().find(|s| s.id == id).unwrap().at_defaults,
                "{id} 改动后不应再是默认"
            );
        }
    }

    #[test]
    fn offline_choice_is_disabled_when_auto_hide_is_off() {
        let prefs = Preferences {
            auto_hide_offline: false,
            ..Preferences::default()
        };
        let model = model(&registry(), &prefs, "data", false, "2.0.0", false);
        let monitor = model.sections.iter().find(|s| s.id == "monitor").unwrap();
        let row = monitor.groups[1]
            .rows
            .iter()
            .find(|row| row.id == "offline_hide_seconds")
            .unwrap();
        assert_eq!(
            row.enabled_when.as_ref().map(|c| c.path.as_str()),
            Some("prefs.auto_hide_offline")
        );
    }

    #[test]
    fn reset_section_restores_model_defaults() {
        // 这里只验证 UI 依赖的 atDefaults 与 reset 的对应关系，落盘由 shared 测试覆盖。
        let prefs = Preferences {
            refresh_seconds: 30,
            ..Preferences::default()
        };
        let before = model(&registry(), &prefs, "data", false, "2.0.0", false);
        assert!(!before
            .sections
            .iter()
            .find(|s| s.id == "monitor")
            .unwrap()
            .at_defaults);
        let restored = Preferences {
            refresh_seconds: 60,
            low_battery_threshold: 20,
            ..Preferences::default()
        };
        let after = model(&registry(), &restored, "data", false, "2.0.0", false);
        assert!(after
            .sections
            .iter()
            .find(|s| s.id == "monitor")
            .unwrap()
            .at_defaults);
    }
}

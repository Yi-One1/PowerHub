//! 设置页的节 / 组 / 行 / 控件模型。
//!
//! 前端不再写死设置项：它只按这里的顺序渲染，并根据 `action` 调用对应命令。
//! 这样“恢复默认”“联动禁用”“单设备一组”都由后端一处定义。

use ph_core::prefs::{
    Preferences, ACCENT_SYSTEM, ACCENTS, CLOSE_EXIT, CLOSE_HIDE, THEME_CUSTOM, THEME_DARK,
    THEME_LIGHT, THEME_SYSTEM, THEMES, TRAY_ACTION_NONE, TRAY_ACTION_OPEN, TRAY_ACTION_PEEK,
};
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

/// 选项多到分段控件放不下时用下拉：外观与分段同高，交互走原生 `<select>`。
fn select(key: &str, value: Value, choices: &[(Value, &str)]) -> Control {
    Control::new("select", key, value, pref_action(key)).choices(choices)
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

/// 构造完整设置模型。设备四项（启用 / 托盘 / 样式 / 颜色）已移入首页卡片弹窗，排序改在卡片手柄拖动，设置页不再有设备节。
#[must_use]
pub fn model(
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
                "低于或等于阈值时，同设备每 30 分钟提醒一次",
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
                "长时间读不到的设备从托盘收起；首页卡片始终保留",
                toggle("auto_hide_offline", prefs.auto_hide_offline),
            )
            .at_defaults(prefs.auto_hide_offline == defaults.auto_hide_offline),
            Row::new(
                "offline_hide_seconds",
                "断连多久后收起",
                "从最后一次被看见开始计时，只影响托盘图标",
                select(
                    "offline_hide_seconds",
                    json!(prefs.offline_hide_seconds),
                    &[
                        (json!(0), "立刻"),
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
    let theme_row = Row::new(
        "theme",
        "主题",
        "",
        tiles("theme", json!(prefs.theme), &theme_choices),
    )
    .hide_label(true)
    .at_defaults(prefs.theme == defaults.theme);
    let accent_row = Row::new(
        "accent",
        "主题色",
        "",
        swatches("accent", json!(effective_accent), &accent_choices),
    )
    .at_defaults(effective_accent == defaults.accent.as_str())
    .choice_when(when("prefs.theme", json!(THEME_CUSTOM)));
    let theme = Group::new("theme", "主题", vec![theme_row, accent_row]);

    Section::new(
        "display",
        "外观",
        "窗口明暗与主题色。",
        true,
        vec![theme],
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
    .at_defaults(autostart);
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
    let tray_choices = || {
        vec![
            (json!(TRAY_ACTION_NONE), "无操作"),
            (json!(TRAY_ACTION_OPEN), "打开软件界面"),
            (json!(TRAY_ACTION_PEEK), "查看设备状态"),
        ]
    };
    let row_tray_click = Row::new(
        "tray_click_action",
        "左键单击托盘图标",
        "",
        segment(
            "tray_click_action",
            json!(prefs.tray_click_action),
            &tray_choices(),
        ),
    )
    .at_defaults(prefs.tray_click_action == defaults.tray_click_action);
    let row_tray_double = Row::new(
        "tray_double_click_action",
        "左键双击托盘图标",
        "",
        segment(
            "tray_double_click_action",
            json!(prefs.tray_double_click_action),
            &tray_choices(),
        ),
    )
    .at_defaults(prefs.tray_double_click_action == defaults.tray_double_click_action);
    let groups = vec![
        Group::new(
            "startup",
            "启动与退出",
            vec![row_autostart, row_minimized, row_close],
        ),
        Group::new(
            "tray-clicks",
            "托盘图标",
            vec![row_tray_click, row_tray_double],
        ),
    ];
    let at_defaults = autostart
        && prefs.start_minimized == defaults.start_minimized
        && prefs.close_behavior == defaults.close_behavior
        && prefs.tray_click_action == defaults.tray_click_action
        && prefs.tray_double_click_action == defaults.tray_double_click_action;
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
        .icon("app"),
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
            Row::new(
                "GitHub仓库",
                "GitHub仓库",
                "",
                Control::new("value", "about.repo", json!(ph_core::REPO_URL), Value::Null)
                    .mono()
                    .extras(vec![Control::button(
                        "about.open_repo",
                        "打开仓库",
                        json!({ "command": "open_repo" }),
                    )]),
            )
            .at_defaults(true),
            Row::new(
                "问题反馈",
                "问题反馈",
                "",
                Control::new("value", "about.issues", json!(ph_core::ISSUES_URL), Value::Null)
                    .mono()
                    .extras(vec![Control::button(
                        "about.open_issues",
                        "问题反馈",
                        json!({ "command": "open_issues" }),
                    )]),
            )
            .at_defaults(true),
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

    fn model_default() -> SettingsModel {
        // 开机自启现在默认开启，模型默认值跟着传 true，否则「启动」节永远不是默认态。
        model(&Preferences::default(), "C:/PowerHub/data", true, "2.0.0", false)
    }

    #[test]
    fn sections_are_ordered_and_cover_five_ids() {
        let model = model_default();
        let ids: Vec<&str> = model.sections.iter().map(|section| section.id.as_str()).collect();
        assert_eq!(ids, ["monitor", "display", "startup", "data", "about"]);
        for section in &model.sections {
            assert!(!section.title.is_empty());
            assert!(section.subtitle.ends_with('。'), "副标题必须成句");
        }
    }

    #[test]
    fn devices_section_is_retired_to_the_card_dialog() {
        let model = model_default();
        assert!(
            !model.sections.iter().any(|section| section.id == "devices"),
            "设备五项已移入首页卡片弹窗，设置页不再保留设备节"
        );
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
            "toggle", "range", "segment", "tiles", "swatches", "path", "value",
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
        assert_eq!(product.control.icon.as_deref(), Some("app"), "关于页必须用新软件图标");
        let version = about.groups[0]
            .rows
            .iter()
            .find(|row| row.control.key == "about.version")
            .unwrap();
        assert_eq!(version.control.kind, "value");
        assert!(version.control.value.as_str().unwrap().contains("（便携版）"));
        assert_eq!(version.control.mono, Some(true));

        let installed = super::model(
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

    /// 低电量提醒说明必须写清「每 30 分钟一次」：实际是持续低于阈值期间重复提醒，不是只响一次。
    #[test]
    fn low_battery_reminder_copy_matches_thirty_minute_repeat() {
        let model = model_default();
        let monitor = model.sections.iter().find(|s| s.id == "monitor").unwrap();
        let row = monitor
            .groups
            .iter()
            .flat_map(|group| group.rows.iter())
            .find(|row| row.control.key == "notifications")
            .expect("缺少低电量气泡提醒行");
        assert_eq!(row.label, "低电量气泡提醒");
        assert_eq!(
            row.description,
            "低于或等于阈值时，同设备每 30 分钟提醒一次"
        );
        assert!(
            !row.description.contains("仅在跌破阈值时提醒一次"),
            "实际是每 30 分钟重复提醒，文案不能写成只提醒一次"
        );
    }

    /// 关于页「仓库与许可」：仓库改名 GitHub仓库并带「打开仓库」按钮；
    /// 下方新增「问题反馈」行与同名按钮；按钮只发固定动作，不携带 URL。
    #[test]
    fn about_legal_group_has_repo_and_feedback_actions() {
        let model = model_default();
        let about = model.sections.iter().find(|s| s.id == "about").unwrap();
        let legal = about
            .groups
            .iter()
            .find(|group| group.id == "about-legal")
            .unwrap();
        let labels: Vec<&str> = legal.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, ["GitHub仓库", "问题反馈", "许可"]);

        let repo = &legal.rows[0];
        assert_eq!(repo.control.kind, "value");
        assert_eq!(repo.control.key, "about.repo");
        assert_eq!(repo.control.value.as_str(), Some(ph_core::REPO_URL));
        assert_eq!(repo.control.mono, Some(true));
        assert_eq!(repo.control.extras.len(), 1);
        assert_eq!(repo.control.extras[0].kind, "button");
        assert_eq!(repo.control.extras[0].text.as_deref(), Some("打开仓库"));
        assert_eq!(repo.control.extras[0].action["command"], "open_repo");

        let issues = &legal.rows[1];
        assert_eq!(issues.control.kind, "value");
        assert_eq!(issues.control.key, "about.issues");
        assert_eq!(
            issues.control.value.as_str(),
            Some(ph_core::ISSUES_URL),
            "问题反馈行必须显示 Issues 地址，否则信息行的基线对齐会让标签偏上"
        );
        assert_eq!(issues.control.mono, Some(true));
        assert_eq!(issues.control.extras.len(), 1);
        assert_eq!(issues.control.extras[0].kind, "button");
        assert_eq!(issues.control.extras[0].text.as_deref(), Some("问题反馈"));
        assert_eq!(issues.control.extras[0].action["command"], "open_issues");

        assert_eq!(legal.rows[2].control.key, "about.license");
    }

    #[test]
    fn display_has_theme_tiles_and_accent_swatches() {
        let default_model = model_default();
        let display = default_model
            .sections
            .iter()
            .find(|section| section.id == "display")
            .expect("显示节");
        assert_eq!(display.title, "外观");
        let titles: Vec<&str> = display.groups.iter().map(|group| group.title.as_str()).collect();
        assert_eq!(
            titles,
            ["主题"],
            "托盘数字开关已随三态样式退役，显示节只剩主题组"
        );
        assert!(
            !display
                .groups
                .iter()
                .flat_map(|group| group.rows.iter())
                .any(|row| row.control.key == "background_mode"),
            "柔光玻璃/纯白背景必须从设置页退役"
        );

        let theme = display.groups[0]
            .rows
            .iter()
            .find(|row| row.id == "theme")
            .expect("主题行");
        assert_eq!(theme.control.kind, "tiles");
        assert_eq!(theme.control.choices.len(), 4);
        assert!(theme.hide_label, "组标题已经叫主题，行标签只留给读屏");
        assert!(theme.description.is_empty(), "主题组按 Barline 不显示说明小字");
        let theme_values: Vec<&str> = theme
            .control
            .choices
            .iter()
            .filter_map(|choice| choice.value.as_str())
            .collect();
        assert_eq!(theme_values, ["system", "light", "dark", "custom"]);

        let accent = display.groups[0]
            .rows
            .iter()
            .find(|row| row.id == "accent")
            .expect("主题色行");
        assert_eq!(accent.control.kind, "swatches");
        assert_eq!(accent.control.choices.len(), 5, "只有五套自定义主题色");
        assert!(accent.description.is_empty(), "主题色行也不带说明小字");
        assert_eq!(
            accent.choice_when.as_ref().map(|condition| condition.path.as_str()),
            Some("prefs.theme")
        );

        let custom = Preferences {
            theme: THEME_CUSTOM.to_string(),
            ..Preferences::default()
        };
        let custom_model = model(&custom, "data", false, "2.0.0", false);
        let custom_accent = custom_model.sections[1].groups[0]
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
        assert_eq!(startup.groups.len(), 2);
        assert_eq!(startup.groups[0].title, "启动与退出");
        assert_eq!(startup.groups[1].title, "托盘图标");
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

    /// 托盘单击 / 双击：三档选项一致，默认单击「查看设备状态」、双击「打开软件界面」。
    #[test]
    fn tray_click_rows_default_to_peek_and_open() {
        let model = model_default();
        let tray = model
            .sections
            .iter()
            .find(|section| section.id == "startup")
            .unwrap()
            .groups
            .iter()
            .find(|group| group.id == "tray-clicks")
            .unwrap();
        let labels: Vec<&str> = tray.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, ["左键单击托盘图标", "左键双击托盘图标"]);
        // 两行都不带说明小字：单击/双击的等待行为不该在界面上解释一遍。
        assert!(
            tray.rows.iter().all(|row| row.description.is_empty()),
            "托盘动作两行不应再有说明小字"
        );
        let choices: Vec<&str> = tray.rows[0]
            .control
            .choices
            .iter()
            .map(|choice| choice.label.as_str())
            .collect();
        assert_eq!(choices, ["无操作", "打开软件界面", "查看设备状态"]);
        assert_eq!(tray.rows[0].control.value, json!(TRAY_ACTION_PEEK));
        assert_eq!(tray.rows[1].control.value, json!(TRAY_ACTION_OPEN));
        assert_eq!(
            tray.rows[1]
                .control
                .choices
                .iter()
                .map(|choice| choice.value.clone())
                .collect::<Vec<_>>(),
            [
                json!(TRAY_ACTION_NONE),
                json!(TRAY_ACTION_OPEN),
                json!(TRAY_ACTION_PEEK)
            ]
        );
        assert!(tray.rows.iter().all(|row| row.at_defaults));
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
            theme: ph_core::prefs::THEME_DARK.to_string(),
            start_minimized: false,
            ..Preferences::default()
        };
        let model = model(&prefs, "data", true, "2.0.0", false);
        for id in ["monitor", "display", "startup"] {
            assert!(
                !model.sections.iter().find(|s| s.id == id).unwrap().at_defaults,
                "{id} 改动后不应再是默认"
            );
        }
    }

    /// 「断连多久后收起」选项变多：改成下拉，「立刻」（0 秒）排在最前，默认仍是 10 分钟。
    #[test]
    fn offline_hide_choices_run_from_immediately_to_thirty_minutes() {
        let model = model_default();
        let monitor = model.sections.iter().find(|s| s.id == "monitor").unwrap();
        let row = monitor.groups[1]
            .rows
            .iter()
            .find(|row| row.id == "offline_hide_seconds")
            .unwrap();
        assert_eq!(
            row.control.kind, "select",
            "选项过多时要用下拉，不能再挤成分段控件"
        );
        let labels: Vec<&str> = row
            .control
            .choices
            .iter()
            .map(|choice| choice.label.as_str())
            .collect();
        assert_eq!(labels, ["立刻", "1 分钟", "5 分钟", "10 分钟", "30 分钟"]);
        assert_eq!(row.control.choices[0].value, json!(0));
        assert_eq!(row.control.value, json!(600), "默认仍是 10 分钟");
    }

    #[test]
    fn offline_choice_is_disabled_when_auto_hide_is_off() {
        let prefs = Preferences {
            auto_hide_offline: false,
            ..Preferences::default()
        };
        let model = model(&prefs, "data", false, "2.0.0", false);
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
        let before = model(&prefs, "data", false, "2.0.0", false);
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
        let after = model(&restored, "data", false, "2.0.0", false);
        assert!(after
            .sections
            .iter()
            .find(|s| s.id == "monitor")
            .unwrap()
            .at_defaults);
    }
}

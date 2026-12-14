//! 设备清单：内置模板 + 用户层 + 墓碑，运行时合并成一份视图。
//!
//! 三层：
//!
//! 1. **内置模板**：编译期嵌入仓库根的 `config/devices.json`，改协议只用改那一处。
//! 2. **用户层**：`<数据目录>\devices.json`，程序写入；`devices` 里是用户新增的设备、
//!    被用户改过的内置设备整份快照（`source = builtin` + `based_on`）、`types` 外观覆盖、
//!    `removed` 墓碑列表。
//! 3. **运行时视图**：[`DeviceRegistry::devices`] —— 前两层合并、剔除墓碑后的结果。
//!
//! 关键规则：
//!
//! * 深度合并**只覆盖不删键**：用户改过的字段保留，内置新增字段自动继承；
//! * `protocol` 段不参与用户覆盖：内置 `version` 变了就整体换成内置的，
//!   避免用户副本里残留已被内置删除的旧键；
//! * 墓碑只记 id，用户设备被删后定义仍留在文件里，可恢复。

use std::path::Path;

use serde_json::{Map, Value};

use crate::store::write_atomic;

/// 内置设备清单（仓库根 `config/devices.json`，编译期嵌入）。
pub const BUNDLED_DEVICES_JSON: &str = include_str!("../../../../config/devices.json");

/// 外观样式白名单；顺序即界面从左到右的顺序（2.6.0 改为「数字-环-条」）。
pub const STYLES: [&str; 3] = ["number", "ring", "bar"];

/// 内置设备。
pub const SOURCE_BUILTIN: &str = "builtin";
/// 用户新增。
pub const SOURCE_USER: &str = "user";
/// 自动发现后入册。
pub const SOURCE_AUTO: &str = "auto";

/// 用户层配置的格式版本（写进 `"version"` 字段）。
pub const USER_SCHEMA_VERSION: &str = "1";

/// 设备显示名上限（字符数）：卡片名 20px 单行省略，超过就没法从卡片认出设备。
pub const MAX_DISPLAY_NAME_CHARS: usize = 24;

/// 一条设备配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceConfig {
    /// 稳定 id（也是墓碑与排序的键）。
    pub id: String,
    /// 所属类型（对应 `types` 的键）。
    pub device_type: String,
    /// 界面显示名。
    pub display_name: String,
    /// 副标题（型号名）。
    pub subtitle: String,
    /// 是否参与监测。
    pub enabled: bool,
    /// HID 匹配规则（原样保留，G2 解释）。
    pub match_rules: Map<String, Value>,
    /// 读数协议（原样保留，G2 解释）。
    pub protocol: Map<String, Value>,
    /// 杂项选项（如 `demo_level`）。
    pub options: Map<String, Value>,
    /// 维护备注，不参与运行。
    pub notes: String,
    /// 来源：builtin / user / auto。
    pub source: String,
    /// 用户副本基于哪个内置版本（仅 builtin 来源有值）。
    pub based_on: String,
}

impl DeviceConfig {
    /// 序列化回 devices.json 的条目形态（省略空字段，便于人读）。
    #[must_use]
    pub fn to_raw_value(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("id".into(), Value::String(self.id.clone()));
        obj.insert("type".into(), Value::String(self.device_type.clone()));
        obj.insert(
            "display_name".into(),
            Value::String(self.display_name.clone()),
        );
        if !self.subtitle.is_empty() {
            obj.insert("subtitle".into(), Value::String(self.subtitle.clone()));
        }
        obj.insert("enabled".into(), Value::Bool(self.enabled));
        obj.insert("match".into(), Value::Object(self.match_rules.clone()));
        obj.insert("protocol".into(), Value::Object(self.protocol.clone()));
        obj.insert("options".into(), Value::Object(self.options.clone()));
        if !self.notes.is_empty() {
            obj.insert("notes".into(), Value::String(self.notes.clone()));
        }
        obj.insert("source".into(), Value::String(self.source.clone()));
        if !self.based_on.is_empty() {
            obj.insert("based_on".into(), Value::String(self.based_on.clone()));
        }
        Value::Object(obj)
    }
}

/// 设备类型的外观定义。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeConfig {
    /// 键（mouse / keyboard / …）。
    pub key: String,
    /// 中文标签。
    pub label: String,
    /// 主色（`#RRGGBB`）。
    pub color: String,
    /// 样式（[`STYLES`] 之一）。
    pub style: String,
}

impl TypeConfig {
    fn fallback(key: &str) -> Self {
        Self {
            key: key.to_string(),
            label: key.to_string(),
            color: String::from("#0A84FF"),
            style: String::from("number"),
        }
    }
}

/// 设备清单：加载、合并、查询与用户层落盘。
#[derive(Debug, Clone)]
pub struct DeviceRegistry {
    version: String,
    bundled_devices: Vec<DeviceConfig>,
    bundled_types: Vec<TypeConfig>,
    /// 用户层原始条目（保留 `based_on` 等未建模字段，写盘时原样写回）。
    user_raw: Vec<(String, Value)>,
    user_types: Map<String, Value>,
    removed: Vec<String>,
    devices: Vec<DeviceConfig>,
    types: Vec<TypeConfig>,
    protocol_refreshed: bool,
}

impl DeviceRegistry {
    /// 从数据目录加载：内置模板 + `<dir>\devices.json`。
    ///
    /// 加载时若刷新了协议段，会顺手把用户层写回（`based_on` 更新），
    /// 避免每次启动重复刷新。
    #[must_use]
    pub fn load_from(dir: &Path) -> Self {
        let user = std::fs::read_to_string(dir.join("devices.json")).ok();
        let registry = Self::from_json(BUNDLED_DEVICES_JSON, user.as_deref());
        if registry.protocol_refreshed {
            let _ = registry.save_to(dir);
        }
        registry
    }

    /// 按当前进程的数据目录加载。
    #[must_use]
    pub fn load() -> Self {
        Self::load_from(&crate::paths::current())
    }

    /// 纯函数：从两段 JSON 文本构造（测试与排查用，不碰磁盘）。
    #[must_use]
    pub fn from_json(bundled_text: &str, user_text: Option<&str>) -> Self {
        let bundled_root = serde_json::from_str::<Value>(bundled_text).unwrap_or(Value::Null);
        let version = bundled_root
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("0")
            .to_string();
        let bundled_types = parse_types(&bundled_root);
        let bundled_devices = parse_devices(&bundled_root);

        let user_root = user_text
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .unwrap_or(Value::Null);
        let user_types = user_root
            .get("types")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let removed = string_list(user_root.get("removed"));
        let mut user_raw: Vec<(String, Value)> = Vec::new();
        if let Some(items) = user_root.get("devices").and_then(Value::as_array) {
            for item in items {
                let Some(id) = item.get("id").and_then(value_to_string) else {
                    continue;
                };
                if id.is_empty() {
                    continue;
                }
                // Python 的 dict 语义：同 id 后者覆盖前者，位置保留第一次出现处。
                match user_raw.iter_mut().find(|(key, _)| key == &id) {
                    Some(slot) => slot.1 = item.clone(),
                    None => user_raw.push((id, item.clone())),
                }
            }
        }

        let mut registry = Self {
            version,
            bundled_devices,
            bundled_types,
            user_raw,
            user_types,
            removed,
            devices: Vec::new(),
            types: Vec::new(),
            protocol_refreshed: false,
        };
        registry.rebuild();
        registry
    }

    /// 把「内置 + 用户 - 墓碑」合成为运行时视图，不碰磁盘。
    fn rebuild(&mut self) {
        self.types = merge_types(&self.bundled_types, &self.user_types);

        let mut devices: Vec<DeviceConfig> = self
            .bundled_devices
            .iter()
            .filter(|device| !self.removed.contains(&device.id))
            .cloned()
            .collect();

        let mut refreshed_updates: Vec<(usize, Value)> = Vec::new();
        let mut refreshed_any = false;
        for (index, (device_id, raw)) in self.user_raw.iter().enumerate() {
            if self.removed.contains(device_id) {
                continue;
            }
            let mut raw = raw.clone();
            if let Some(bundled) = self.bundled_devices.iter().find(|d| &d.id == device_id) {
                if source_of(&raw).unwrap_or(SOURCE_USER) == SOURCE_BUILTIN {
                    // 用户副本是整份快照：先与最新内置深度合并，再决定协议段是否刷新。
                    raw = deep_merge(&bundled.to_raw_value(), &raw);
                    if let Some(updated) = refresh_protocol(bundled, &raw, &self.version) {
                        refreshed_updates.push((index, updated.clone()));
                        refreshed_any = true;
                        raw = updated;
                    }
                }
            }
            let Some(config) = parse_device(&raw, SOURCE_USER) else {
                continue;
            };
            match devices.iter().position(|d| d.id == config.id) {
                Some(position) => devices[position] = config,
                None => devices.push(config),
            }
        }

        for (index, updated) in refreshed_updates {
            if let Some(slot) = self.user_raw.get_mut(index) {
                slot.1 = updated;
            }
        }
        self.protocol_refreshed = refreshed_any;
        self.devices = devices;
    }

    /// 内置配置的 `version`（协议刷新的判断依据）。
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// 合并后的设备清单。
    #[must_use]
    pub fn devices(&self) -> &[DeviceConfig] {
        &self.devices
    }

    /// 启用的设备。
    #[must_use]
    pub fn enabled_devices(&self) -> Vec<&DeviceConfig> {
        self.devices.iter().filter(|d| d.enabled).collect()
    }

    /// 按 id 取设备。
    #[must_use]
    pub fn get(&self, device_id: &str) -> Option<&DeviceConfig> {
        self.devices.iter().find(|d| d.id == device_id)
    }

    /// 类型外观表（含用户覆盖）。
    #[must_use]
    pub fn types(&self) -> &[TypeConfig] {
        &self.types
    }

    /// 设备所属类型；类型缺失时返回一个中性默认值。
    #[must_use]
    pub fn type_of(&self, device: &DeviceConfig) -> TypeConfig {
        self.types
            .iter()
            .find(|t| t.key == device.device_type)
            .cloned()
            .unwrap_or_else(|| TypeConfig::fallback(&device.device_type))
    }

    /// 是否内置设备。
    #[must_use]
    pub fn is_builtin(&self, device_id: &str) -> bool {
        self.bundled_devices.iter().any(|d| d.id == device_id)
    }

    /// 是否在墓碑里。
    #[must_use]
    pub fn is_removed(&self, device_id: &str) -> bool {
        self.removed.iter().any(|id| id == device_id)
    }

    /// 墓碑 id 列表。
    #[must_use]
    pub fn removed_ids(&self) -> &[String] {
        &self.removed
    }

    /// 是否认识这台设备（含墓碑里的内置设备）。
    #[must_use]
    pub fn exists(&self, device_id: &str) -> bool {
        self.get(device_id).is_some() || self.is_builtin(device_id)
    }

    /// 含墓碑条目的全量清单：判断"这台硬件我们到底认不认识"用。
    #[must_use]
    pub fn known_devices(&self) -> Vec<DeviceConfig> {
        let mut out = self.bundled_devices.clone();
        for (_, raw) in &self.user_raw {
            if let Some(config) = parse_device(raw, SOURCE_USER) {
                out.push(config);
            }
        }
        out
    }

    /// 删除设备（写墓碑）。调用方决定何时 [`Self::save_user_config`]。
    pub fn remove_device(&mut self, device_id: &str) -> bool {
        if !self.exists(device_id) {
            return false;
        }
        if !self.is_removed(device_id) {
            self.removed.push(device_id.to_string());
        }
        self.rebuild();
        true
    }

    /// 启用 / 停用一台设备（写入用户层覆盖）。调用方决定何时保存。
    pub fn set_enabled(&mut self, device_id: &str, enabled: bool) -> bool {
        let Some(device) = self.get(device_id).cloned() else {
            return false;
        };
        let mut raw = device.to_raw_value();
        raw["enabled"] = Value::Bool(enabled);
        if self.is_builtin(device_id) && source_of(&raw).unwrap_or(SOURCE_USER) == SOURCE_BUILTIN
        {
            raw["based_on"] = Value::String(self.version.clone());
        }
        match self.user_raw.iter_mut().find(|(id, _)| id == device_id) {
            Some(slot) => slot.1 = raw,
            None => self.user_raw.push((device_id.to_string(), raw)),
        }
        self.rebuild();
        true
    }

    /// 撤销删除。返回是否真的恢复了。
    pub fn restore_device(&mut self, device_id: &str) -> bool {
        let Some(position) = self.removed.iter().position(|id| id == device_id) else {
            return false;
        };
        self.removed.remove(position);
        self.rebuild();
        true
    }

    /// 改设备显示名（写入用户层覆盖）。空白或超长返回 `false`。调用方决定何时保存。
    pub fn set_display_name(&mut self, device_id: &str, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_DISPLAY_NAME_CHARS {
            return false;
        }
        let Some(device) = self.get(device_id).cloned() else {
            return false;
        };
        let mut raw = device.to_raw_value();
        raw["display_name"] = Value::String(name.to_string());
        if self.is_builtin(device_id) && source_of(&raw).unwrap_or(SOURCE_USER) == SOURCE_BUILTIN
        {
            raw["based_on"] = Value::String(self.version.clone());
        }
        match self.user_raw.iter_mut().find(|(id, _)| id == device_id) {
            Some(slot) => slot.1 = raw,
            None => self.user_raw.push((device_id.to_string(), raw)),
        }
        self.rebuild();
        true
    }

    /// 彻底移除：内置设备留墓碑（否则内置模板会把它加回来），
    /// 用户/自动设备连定义一起删掉。
    pub fn permanent_remove(&mut self, device_id: &str) -> bool {
        if !self.is_removed(device_id) && !self.exists(device_id) {
            return false;
        }
        let is_builtin = self.is_builtin(device_id);
        self.user_raw.retain(|(id, _)| id != device_id);
        if is_builtin {
            if !self.is_removed(device_id) {
                self.removed.push(device_id.to_string());
            }
        } else {
            self.removed.retain(|id| id != device_id);
        }
        self.rebuild();
        true
    }

    /// 是否在本次加载中刷新过协议段（调用方写日志用）。
    #[must_use]
    pub fn protocol_refreshed(&self) -> bool {
        self.protocol_refreshed
    }

    /// 用户层路径：`<数据目录>\devices.json`。
    #[must_use]
    pub fn user_config_path(dir: &Path) -> std::path::PathBuf {
        dir.join("devices.json")
    }

    /// 按当前进程的数据目录保存用户层。
    #[must_use]
    pub fn save_user_config(&self) -> bool {
        self.save_to(&crate::paths::current())
    }

    /// 保存用户层到指定目录；写不进去返回 `false`。
    #[must_use]
    pub fn save_to(&self, dir: &Path) -> bool {
        let payload = self.user_payload();
        match serde_json::to_string_pretty(&payload) {
            Ok(text) => write_atomic(&Self::user_config_path(dir), &text),
            Err(_) => false,
        }
    }

    fn user_payload(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("schema".into(), Value::from(1));
        obj.insert(
            "version".into(),
            Value::String(USER_SCHEMA_VERSION.to_string()),
        );
        obj.insert(
            "devices".into(),
            Value::Array(self.user_raw.iter().map(|(_, raw)| raw.clone()).collect()),
        );
        obj.insert("types".into(), Value::Object(self.user_types.clone()));
        let mut deduped: Vec<String> = Vec::new();
        for id in &self.removed {
            if !deduped.contains(id) {
                deduped.push(id.clone());
            }
        }
        obj.insert(
            "removed".into(),
            Value::Array(deduped.into_iter().map(Value::String).collect()),
        );
        Value::Object(obj)
    }
}

/// 从整份配置解析 `types`（保持文件里的顺序）。
fn parse_types(root: &Value) -> Vec<TypeConfig> {
    root.get("types")
        .and_then(Value::as_object)
        .map(|map| map.iter().map(|(key, value)| parse_type(key, value)).collect())
        .unwrap_or_default()
}

fn parse_type(key: &str, value: &Value) -> TypeConfig {
    let fallback = TypeConfig::fallback(key);
    let Some(obj) = value.as_object() else {
        return fallback;
    };
    let style = obj
        .get("style")
        .and_then(Value::as_str)
        .filter(|s| STYLES.contains(s))
        .unwrap_or(&fallback.style)
        .to_string();
    TypeConfig {
        key: key.to_string(),
        label: obj
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or(&fallback.label)
            .to_string(),
        color: obj
            .get("color")
            .and_then(Value::as_str)
            .unwrap_or(&fallback.color)
            .to_string(),
        style,
    }
}

/// 把内置类型与用户覆盖合成一份：用户只覆盖给出了的字段，非法样式回退内置。
fn merge_types(bundled: &[TypeConfig], user: &Map<String, Value>) -> Vec<TypeConfig> {
    let mut out = bundled.to_vec();
    for (key, value) in user {
        let base = out
            .iter()
            .find(|t| &t.key == key)
            .cloned()
            .unwrap_or_else(|| TypeConfig::fallback(key));
        let obj = value.as_object();
        let style = obj
            .and_then(|o| o.get("style"))
            .and_then(Value::as_str)
            .filter(|s| STYLES.contains(s))
            .unwrap_or(&base.style)
            .to_string();
        let merged = TypeConfig {
            key: key.clone(),
            label: obj
                .and_then(|o| o.get("label"))
                .and_then(Value::as_str)
                .unwrap_or(&base.label)
                .to_string(),
            color: obj
                .and_then(|o| o.get("color"))
                .and_then(Value::as_str)
                .unwrap_or(&base.color)
                .to_string(),
            style,
        };
        match out.iter().position(|t| &t.key == key) {
            Some(position) => out[position] = merged,
            None => out.push(merged),
        }
    }
    out
}

fn parse_devices(root: &Value) -> Vec<DeviceConfig> {
    root.get("devices")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| parse_device(item, SOURCE_BUILTIN))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_device(item: &Value, default_source: &str) -> Option<DeviceConfig> {
    let obj = item.as_object()?;
    let id = obj.get("id").and_then(value_to_string)?;
    if id.is_empty() {
        return None;
    }
    let mut source = obj
        .get("source")
        .and_then(value_to_string)
        .unwrap_or_else(|| default_source.to_string());
    if ![SOURCE_BUILTIN, SOURCE_USER, SOURCE_AUTO].contains(&source.as_str()) {
        source = default_source.to_string();
    }
    Some(DeviceConfig {
        device_type: obj
            .get("type")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("mouse")
            .to_string(),
        display_name: obj
            .get("display_name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(&id)
            .to_string(),
        subtitle: obj
            .get("subtitle")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        enabled: obj.get("enabled").and_then(Value::as_bool).unwrap_or(true),
        match_rules: as_object(obj.get("match")),
        protocol: as_object(obj.get("protocol")),
        options: as_object(obj.get("options")),
        notes: obj
            .get("notes")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        source,
        based_on: obj
            .get("based_on")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        id,
    })
}

/// 内置版本变了就整体刷新用户副本的 `protocol` 段；返回更新后的原始条目。
///
/// 深合并只覆盖不删键，内置删掉的键会永远留在用户层；所以 `protocol` 不参与
/// 用户覆盖，只按内置走。`based_on` 与当前内置 `version` 一致时不动。
fn refresh_protocol(bundled: &DeviceConfig, raw: &Value, version: &str) -> Option<Value> {
    let based_on = raw
        .get("based_on")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if based_on == version {
        return None;
    }
    let mut obj = raw.as_object().cloned().unwrap_or_default();
    obj.insert("protocol".into(), Value::Object(bundled.protocol.clone()));
    obj.insert("based_on".into(), Value::String(version.to_string()));
    Some(Value::Object(obj))
}

/// 深度合并：`over` 非空字段优先，`base` 提供默认值；数组整体替换。
fn deep_merge(base: &Value, over: &Value) -> Value {
    match (base, over) {
        (Value::Object(base_map), Value::Object(over_map)) => {
            let mut out = base_map.clone();
            for (key, value) in over_map {
                if value.is_null() {
                    continue;
                }
                let merged = match out.get(key) {
                    Some(existing) => deep_merge(existing, value),
                    None => value.clone(),
                };
                out.insert(key.clone(), merged);
            }
            Value::Object(out)
        }
        _ => over.clone(),
    }
}

fn source_of(raw: &Value) -> Option<&str> {
    raw.get("source").and_then(Value::as_str)
}

fn as_object(value: Option<&Value>) -> Map<String, Value> {
    value.and_then(Value::as_object).cloned().unwrap_or_default()
}

fn value_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(value_to_string).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundled() -> DeviceRegistry {
        DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, None)
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ph-config-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).expect("建临时目录");
        dir
    }

    #[test]
    fn bundled_config_parses_all_devices_and_types() {
        let registry = bundled();
        assert_eq!(registry.version(), "1.4.0");
        assert_eq!(registry.devices().len(), 4);
        assert_eq!(registry.types().len(), 4);
        let logitech = registry.get("logitech-gpx-superlight").expect("罗技必须存在");
        assert_eq!(logitech.display_name, "罗技 GPW2");
        assert_eq!(logitech.device_type, "mouse");
        assert!(logitech.enabled);
        assert_eq!(logitech.protocol.get("name").and_then(Value::as_str), Some("logitech_hidpp"));
        assert!(!registry.protocol_refreshed(), "首次加载不该触发刷新");
    }

    #[test]
    fn user_only_device_is_appended() {
        let user = r#"{
            "schema": 1, "version": "1",
            "devices": [{
                "id": "my-keyboard", "type": "keyboard", "display_name": "我的键盘",
                "enabled": false, "source": "user",
                "match": {"vid": 1234}, "protocol": {"name": "hid"},
                "options": {}, "notes": ""
            }],
            "types": {}, "removed": []
        }"#;
        let registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, Some(user));
        assert_eq!(registry.devices().len(), 5);
        let added = registry.get("my-keyboard").expect("用户设备必须出现");
        assert_eq!(added.source, SOURCE_USER);
        assert!(!added.enabled);
        assert_eq!(registry.enabled_devices().len(), 4);
        assert_eq!(registry.devices().last().map(|d| d.id.as_str()), Some("my-keyboard"));
    }

    #[test]
    fn tombstone_hides_builtin_and_restore_brings_it_back() {
        let user = r#"{"devices": [], "types": {}, "removed": ["mchose-g98pro"]}"#;
        let mut registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, Some(user));
        assert!(registry.get("mchose-g98pro").is_none());
        assert!(registry.is_removed("mchose-g98pro"));
        assert!(registry.exists("mchose-g98pro"), "墓碑里的内置设备仍算认识");
        assert_eq!(registry.devices().len(), 3);

        assert!(registry.restore_device("mchose-g98pro"));
        assert_eq!(registry.devices().len(), 4);
        assert!(!registry.is_removed("mchose-g98pro"));
    }

    #[test]
    fn builtin_snapshot_merges_new_fields_but_keeps_user_edits() {
        let user = r#"{
            "devices": [{
                "id": "logitech-gpx-superlight", "source": "builtin",
                "display_name": "我的鼠标", "enabled": true,
                "match": {"vid": 1133}, "protocol": {},
                "based_on": "1.4.0"
            }],
            "types": {}, "removed": []
        }"#;
        let registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, Some(user));
        let device = registry.get("logitech-gpx-superlight").expect("必须存在");        assert_eq!(device.display_name, "我的鼠标", "用户改过的名字必须保留");
        assert_eq!(
            device.match_rules.get("product_contains").and_then(Value::as_array).map(Vec::len),
            Some(2),
            "内置新增字段必须继承"
        );
        assert_eq!(
            device.protocol.get("name").and_then(Value::as_str),
            Some("logitech_hidpp"),
            "based_on 与服务端一致时协议段照原样合并"
        );
    }

    #[test]
    fn stale_protocol_is_replaced_and_based_on_updated() {
        let user = r#"{
            "devices": [{
                "id": "edifier-g3max", "source": "builtin",
                "display_name": "我的耳机", "enabled": false,
                "match": {}, "protocol": {"name": "hid", "legacy_key": 1},
                "based_on": "1.0.0"
            }],
            "types": {}, "removed": []
        }"#;
        let registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, Some(user));
        assert!(registry.protocol_refreshed());
        let device = registry.get("edifier-g3max").expect("必须存在");
        assert_eq!(device.display_name, "我的耳机", "显示名保留");
        assert!(!device.enabled, "启用状态保留");
        assert_eq!(
            device.protocol.get("name").and_then(Value::as_str),
            Some("vendor_query"),
            "协议段必须整体换成内置的"
        );
        assert!(device.protocol.get("legacy_key").is_none(), "旧键不得残留");
        assert_eq!(device.based_on, "1.4.0");

        let dir = temp_dir("refresh");
        assert!(registry.save_to(&dir));
        let text = std::fs::read_to_string(dir.join("devices.json")).expect("写出的用户层可读");
        assert!(text.contains("\"based_on\": \"1.4.0\""), "{text}");
        assert!(!text.contains("legacy_key"), "旧协议键不该写回：{text}");
        // 重新加载不应再次刷新
        let reloaded = DeviceRegistry::load_from(&dir);
        assert!(!reloaded.protocol_refreshed());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn removing_user_device_writes_tombstone_but_keeps_definition() {
        let user = r#"{
            "devices": [{"id": "x1", "source": "user", "display_name": "X1",
                         "match": {}, "protocol": {}, "options": {}}],
            "types": {}, "removed": []
        }"#;
        let mut registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, Some(user));
        assert!(registry.remove_device("x1"));
        assert!(registry.get("x1").is_none());
        assert!(registry.is_removed("x1"));
        // 定义仍在，所以恢复得回来。
        assert!(registry.restore_device("x1"));
        assert!(registry.get("x1").is_some());

        // 彻底移除：用户设备连定义一起删，墓碑也清掉。
        assert!(registry.remove_device("x1"));
        assert!(registry.permanent_remove("x1"));
        assert!(!registry.is_removed("x1"));
        assert!(registry.get("x1").is_none());
    }

    #[test]
    fn permanent_remove_of_builtin_keeps_tombstone() {
        let mut registry = bundled();
        assert!(registry.permanent_remove("edifier-g3max"));
        assert!(registry.is_builtin("edifier-g3max"));
        assert!(registry.is_removed("edifier-g3max"));
        assert!(registry.get("edifier-g3max").is_none());
    }

    #[test]
    fn malformed_user_json_falls_back_to_bundled() {
        let registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, Some("{ not json"));
        assert_eq!(registry.devices().len(), 4);
        assert_eq!(registry.version(), "1.4.0");
    }

    #[test]
    fn user_types_override_and_unknown_style_falls_back() {
        let user = r##"{
            "devices": [],
            "types": {"mouse": {"label": "鼠标改", "color": "#123456", "style": "xx"},
                      "pad": {"label": "鼠标垫"}},
            "removed": []
        }"##;
        let registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, Some(user));
        let mouse = registry.types().iter().find(|t| t.key == "mouse").expect("mouse");
        assert_eq!(mouse.label, "鼠标改");
        assert_eq!(mouse.color, "#123456");
        assert_eq!(mouse.style, "number", "非法样式回退内置");
        let pad = registry.types().iter().find(|t| t.key == "pad").expect("pad");
        assert_eq!(pad.label, "鼠标垫");
        assert_eq!(pad.style, "number");
    }

    /// 2.6.0 起内置模板的默认托盘样式改为「数字」，白名单也以数字打头。
    #[test]
    fn bundled_types_default_to_number_style() {
        assert_eq!(STYLES, ["number", "ring", "bar"], "样式白名单按界面顺序排");
        let registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, None);
        for kind in registry.types() {
            assert_eq!(kind.style, "number", "{} 的默认样式必须是数字", kind.key);
        }
        let unknown = TypeConfig::fallback("pad");
        assert_eq!(unknown.style, "number", "未知类型也走数字");
    }

    #[test]
    fn display_name_override_reaches_the_user_layer() {
        let mut registry = bundled();
        let id = "logitech-gpx-superlight";
        assert!(registry.set_display_name(id, "  我的主力鼠  "));
        assert_eq!(registry.get(id).expect("设备还在").display_name, "我的主力鼠");
        assert!(!registry.set_display_name(id, "   "), "空白名字必须拒绝");
        assert!(
            !registry.set_display_name(id, &"名".repeat(MAX_DISPLAY_NAME_CHARS + 1)),
            "超长名字必须拒绝"
        );
        assert!(!registry.set_display_name("no-such-device", "随便"));

        let dir = temp_dir("rename");
        assert!(registry.save_to(&dir));
        let written = std::fs::read_to_string(DeviceRegistry::user_config_path(&dir)).expect("读用户层");
        assert!(written.contains("我的主力鼠"), "改名要落进用户层：{written}");

        let reloaded = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, Some(&written));
        assert_eq!(reloaded.get(id).expect("设备还在").display_name, "我的主力鼠");
    }

    #[test]
    fn duplicate_user_ids_keep_last_value_in_first_position() {
        let user = r#"{
            "devices": [
                {"id": "a", "source": "user", "display_name": "旧"},
                {"id": "b", "source": "user", "display_name": "B"},
                {"id": "a", "source": "user", "display_name": "新"}
            ],
            "types": {}, "removed": []
        }"#;
        let registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, Some(user));
        assert_eq!(registry.devices().len(), 6);
        let names: Vec<&str> = registry.devices()[4..].iter().map(|d| d.display_name.as_str()).collect();
        assert_eq!(names, ["新", "B"]);
    }

    #[test]
    fn known_devices_includes_tombstoned_builtin() {
        let user = r#"{"devices": [], "types": {}, "removed": ["flydigi-apex4"]}"#;
        let registry = DeviceRegistry::from_json(BUNDLED_DEVICES_JSON, Some(user));
        assert!(registry.known_devices().iter().any(|d| d.id == "flydigi-apex4"));
    }
}

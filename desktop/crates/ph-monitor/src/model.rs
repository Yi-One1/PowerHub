//! 面向界面的设备快照（对应 Python 的 `app/core/model.py`）。
//!
//! [`Snapshot`] 是"这一轮扫描之后，界面上该显示什么"的唯一依据：
//! 面板、托盘、设置页都读它，不再各自解释 [`ph_hid::Reading`]。

use ph_hid::Reading;

/// 数据来源的中文名。
fn source_label(source: &str) -> String {
    match source {
        "hidpp" => String::from("HID++"),
        "hid-battery" => String::from("HID 电量页"),
        "vendor" => String::from("厂商报文"),
        "demo" => String::from("演示数据"),
        "none" => String::from("未读取"),
        other => other.to_string(),
    }
}

/// 链路的中文名。
fn link_label(link: &str) -> String {
    match link {
        ph_hid::LINK_WIRED => String::from("有线"),
        ph_hid::LINK_WIRELESS => String::from("2.4G"),
        _ => String::new(),
    }
}

/// 历史曲线上的一个点：`(秒级时间戳, 电量百分比)`。
pub type HistoryPoint = (i64, u8);

/// 界面上显示的设备状态。
///
/// 优先级固定为：已断开 > 休眠中 > 充电中 > 低电 > 在线（无电量）> 正常。
/// 硬件能报什么由协议决定，但同一状态在卡片、托盘与日志里必须用同一个词。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceState {
    /// 未连接 / 已关闭。
    Offline,
    /// 设备在，但当前不应答（罗技 HID++ 超时等）。
    Sleeping,
    /// 正在充电；充电时的 50% 占位符也归到这里。
    Charging,
    /// 电量不高于阈值。
    Low,
    /// 设备在线，但协议不给电量数字。
    Online,
    /// 在线且电量正常。
    Normal,
}

impl DeviceState {
    /// 稳定的机器名，供前端 CSS / 脚本判断。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Offline => "offline",
            Self::Sleeping => "sleeping",
            Self::Charging => "charging",
            Self::Low => "low",
            Self::Online => "online",
            Self::Normal => "normal",
        }
    }

    /// 用户看到的中文状态词。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Offline => "已断开",
            Self::Sleeping => "休眠中",
            Self::Charging => "充电中",
            Self::Low => "低电",
            Self::Online => "在线",
            Self::Normal => "正常",
        }
    }
}

/// 一台设备的当前状态。
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// 设备 id。
    pub device_id: String,
    /// 电量百分比；`None` 表示没有可用数字。
    pub level: Option<u8>,
    /// 原始充电状态；`None` 表示协议没给结论。
    pub charging: Option<bool>,
    /// 是否在线。
    pub online: bool,
    /// 数据来源。
    pub source: String,
    /// 给用户看的说明。
    pub detail: String,
    /// 最后一次读到电量的时间（秒级时间戳）。
    pub updated_at: f64,
    /// 历史曲线：`(秒级时间戳, 电量百分比)`，只记变化值，窗口 24 小时。
    /// 单点也保留：界面按「步进」画线，值不变就一路平到当前时刻。
    pub history: Vec<HistoryPoint>,
    /// 是否休眠。
    pub sleeping: bool,
    /// 最后一次"看见"这台设备的时间（读成功 / 检测到 / 休眠都算）。
    pub last_seen: f64,
    /// 链路。
    pub link: String,
}

impl Snapshot {
    /// 空快照（首轮扫描前占位用）。
    #[must_use]
    pub fn empty(device_id: &str) -> Self {
        Self {
            device_id: device_id.to_string(),
            level: None,
            charging: None,
            online: false,
            source: String::from("none"),
            detail: String::new(),
            updated_at: 0.0,
            history: Vec::new(),
            sleeping: false,
            last_seen: 0.0,
            link: String::new(),
        }
    }

    /// 由一次读数构造（只用于没有历史与上下文的场景）。
    #[must_use]
    pub fn from_reading(device_id: &str, reading: &Reading) -> Self {
        Self {
            device_id: device_id.to_string(),
            level: reading.level,
            charging: reading.charging,
            online: reading.ok || reading.detected || reading.sleeping,
            source: reading.source.clone(),
            detail: reading.detail.clone(),
            updated_at: 0.0,
            history: Vec::new(),
            sleeping: reading.sleeping,
            last_seen: 0.0,
            link: reading.link.clone(),
        }
    }

    /// 数据来源的中文名。
    #[must_use]
    pub fn source_label(&self) -> String {
        source_label(&self.source)
    }

    /// 链路的中文名。
    #[must_use]
    pub fn link_label(&self) -> String {
        link_label(&self.link)
    }

    /// 界面实际应显示的充电状态。
    ///
    /// 迈从 G98 PRO 在充电时固定把电量位报告成 50% 作为占位符，
    /// 且有些通道不给出充电位；当协议没有明确充电位、但读到 50% 时按充电处理。
    #[must_use]
    pub fn display_charging(&self) -> Option<bool> {
        if self.charging == Some(true) {
            return Some(true);
        }
        if self.charging.is_none() && self.level == Some(50) && self.online {
            return Some(true);
        }
        self.charging
    }

    /// 界面实际应显示的电量：充电中的 50% 视为占位符，不显示数字。
    #[must_use]
    pub fn display_level(&self) -> Option<u8> {
        if self.level == Some(50) && self.display_charging() == Some(true) {
            return None;
        }
        self.level
    }

    /// 当前状态；优先级见 [`DeviceState`]。
    #[must_use]
    pub fn state(&self, low_threshold: i64) -> DeviceState {
        if !self.online {
            return DeviceState::Offline;
        }
        if self.sleeping {
            return DeviceState::Sleeping;
        }
        if self.display_charging() == Some(true) {
            return DeviceState::Charging;
        }
        match self.level {
            Some(level) if i64::from(level) <= low_threshold => DeviceState::Low,
            Some(_) => DeviceState::Normal,
            None => DeviceState::Online,
        }
    }

    /// 当前状态的中文词。
    #[must_use]
    pub fn state_label(&self, low_threshold: i64) -> &'static str {
        self.state(low_threshold).label()
    }

    /// 一行状态文案：链路 + 统一状态词。断开时不带链路，避免残留旧链路。
    #[must_use]
    pub fn status_text(&self, low_threshold: i64) -> String {
        let state = self.state(low_threshold);
        if state == DeviceState::Offline {
            return state.label().to_string();
        }
        let link = self.link_label();
        if link.is_empty() {
            state.label().to_string()
        } else {
            format!("{link} · {}", state.label())
        }
    }

    /// 距离上次读到电量多久。
    #[must_use]
    pub fn age_text(&self, now: f64) -> String {
        if self.updated_at == 0.0 {
            return String::from("未同步");
        }
        let delta = (now - self.updated_at).max(0.0) as i64;
        if delta < 10 {
            String::from("刚刚同步")
        } else if delta < 60 {
            format!("{delta} 秒前")
        } else if delta < 3600 {
            format!("{} 分钟前", delta / 60)
        } else {
            format!("{} 小时前", delta / 3600)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ph_hid::LINK_WIRELESS;

    fn snapshot(level: Option<u8>, charging: Option<bool>) -> Snapshot {
        Snapshot {
            device_id: String::from("d"),
            level,
            charging,
            online: true,
            link: String::from(LINK_WIRELESS),
            ..Snapshot::empty("d")
        }
    }

    #[test]
    fn charging_placeholder_only_applies_to_50_percent() {
        let mut item = snapshot(Some(50), None);
        assert_eq!(item.display_charging(), Some(true));
        assert_eq!(item.display_level(), None);

        item.level = Some(49);
        assert_eq!(item.display_charging(), None);
        assert_eq!(item.display_level(), Some(49));
    }

    #[test]
    fn explicit_charging_wins_over_placeholder() {
        let item = snapshot(Some(50), Some(false));
        assert_eq!(item.display_charging(), Some(false));
        assert_eq!(item.display_level(), Some(50));
    }

    #[test]
    fn state_priority_is_offline_sleeping_charging_low_online_normal() {
        use DeviceState::{Charging, Low, Normal, Offline, Online, Sleeping};

        let mut item = snapshot(Some(80), Some(true));
        assert_eq!(item.state(20), Charging);
        assert_eq!(item.state_label(20), "充电中");

        // 休眠优先于充电：休眠时保留的充电位可能是上一次的旧值。
        item.sleeping = true;
        assert_eq!(item.state(20), Sleeping);

        item.sleeping = false;
        item.online = false;
        assert_eq!(item.state(20), Offline);

        item.online = true;
        item.charging = Some(false);
        item.level = Some(8);
        assert_eq!(item.state(20), Low);
        assert_eq!(item.state_label(20), "低电");

        item.level = None;
        assert_eq!(item.state(20), Online);
        assert_eq!(item.state_label(20), "在线");

        item.level = Some(80);
        assert_eq!(item.state(20), Normal);
        assert_eq!(item.state_label(20), "正常");
    }

    #[test]
    fn status_text_uses_unified_state_words() {
        let mut item = snapshot(Some(80), Some(true));
        assert_eq!(item.status_text(20), "2.4G · 充电中");

        item.charging = Some(false);
        assert_eq!(item.status_text(20), "2.4G · 正常");
        assert_eq!(item.status_text(90), "2.4G · 低电");

        item.level = None;
        item.charging = None;
        assert_eq!(item.status_text(20), "2.4G · 在线");

        item.sleeping = true;
        assert_eq!(item.status_text(20), "2.4G · 休眠中");

        item.sleeping = false;
        item.online = false;
        assert_eq!(item.status_text(20), "已断开");
    }

    #[test]
    fn status_text_without_link_is_short() {
        let mut item = snapshot(None, None);
        item.link = String::new();
        assert_eq!(item.status_text(20), "在线");
        item.level = Some(90);
        assert_eq!(item.status_text(20), "正常");
    }

    #[test]
    fn charging_placeholder_state_is_charging_without_number() {
        let item = snapshot(Some(50), None);
        assert_eq!(item.state(20), DeviceState::Charging);
        assert_eq!(item.display_level(), None);
        assert_eq!(item.status_text(20), "2.4G · 充电中");
    }

    #[test]
    fn age_text_buckets() {
        let mut item = snapshot(Some(10), Some(false));
        assert_eq!(item.age_text(100.0), "未同步");
        item.updated_at = 100.0;
        assert_eq!(item.age_text(105.0), "刚刚同步");
        assert_eq!(item.age_text(130.0), "30 秒前");
        assert_eq!(item.age_text(400.0), "5 分钟前");
        assert_eq!(item.age_text(100.0 + 7200.0), "2 小时前");
    }

    #[test]
    fn labels_cover_known_sources_and_links() {
        assert_eq!(source_label("hidpp"), "HID++");
        assert_eq!(source_label("vendor"), "厂商报文");
        assert_eq!(source_label("xinput"), "xinput");
        assert_eq!(link_label(ph_hid::LINK_WIRED), "有线");
        assert_eq!(link_label(""), "");
    }
}

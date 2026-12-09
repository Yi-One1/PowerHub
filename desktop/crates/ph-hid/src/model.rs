//! 单次读数模型（对应 Python 的 `app/core/model.py`）。
//!
//! 协议层只负责回答"这一次读到了什么"，在线 / 断连 / 休眠的判定在 G3 的监测循环里。

/// 有线链路。
pub const LINK_WIRED: &str = "wired";
/// 2.4G 链路。
pub const LINK_WIRELESS: &str = "wireless";

/// 一次协议读取的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// 电量百分比；`None` 表示"设备在但没给数字"。
    pub level: Option<u8>,
    /// 是否充电；`None` 表示协议没给出结论。
    pub charging: Option<bool>,
    /// 给人看的说明（协议、状态字节、原始报文等）。
    pub detail: String,
    /// 数据来源：hidpp / hid-battery / vendor / vendor-query / xinput / none。
    pub source: String,
    /// 是否读到了有效电量。
    pub ok: bool,
    /// 设备休眠：不是离线，动一下即可刷新。
    pub sleeping: bool,
    /// 设备存在但读不到电量（用于区分"未连接"）。
    pub detected: bool,
    /// 明确判定为"设备已关闭"：立刻显示未连接。
    pub offline: bool,
    /// 链路：wired / wireless / 空（不知道就不猜）。
    pub link: String,
}

impl Reading {
    /// 一次失败读数。
    #[must_use]
    pub fn fail(detail: impl Into<String>) -> Self {
        Self {
            level: None,
            charging: None,
            detail: detail.into(),
            source: String::from("none"),
            ok: false,
            sleeping: false,
            detected: false,
            offline: false,
            link: String::new(),
        }
    }

    /// 设备休眠导致的失败读数。
    #[must_use]
    pub fn fail_sleeping(detail: impl Into<String>) -> Self {
        Self {
            sleeping: true,
            ..Self::fail(detail)
        }
    }

    /// 设备在，但读不到电量。
    #[must_use]
    pub fn detected(detail: impl Into<String>) -> Self {
        Self {
            detected: true,
            ..Self::fail(detail)
        }
    }

    /// 明确判定为设备已关闭。
    #[must_use]
    pub fn offline(detail: impl Into<String>) -> Self {
        Self {
            offline: true,
            ..Self::fail(detail)
        }
    }

    /// 成功读数。
    #[must_use]
    pub fn success(
        level: u8,
        charging: Option<bool>,
        source: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            level: Some(level),
            charging,
            detail: detail.into(),
            source: source.into(),
            ok: true,
            sleeping: false,
            detected: false,
            offline: false,
            link: String::new(),
        }
    }

    /// 追加链路（已有值时不覆盖）。
    pub fn set_link(&mut self, link: &str) {
        if self.link.is_empty() {
            self.link = link.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fail_has_no_side_flags() {
        let reading = Reading::fail("x");
        assert!(!reading.ok);
        assert!(!reading.sleeping);
        assert!(!reading.detected);
        assert!(!reading.offline);
        assert_eq!(reading.source, "none");
    }

    #[test]
    fn sleeping_and_detected_are_distinct() {
        assert!(Reading::fail_sleeping("x").sleeping);
        assert!(Reading::detected("x").detected);
        assert!(Reading::offline("x").offline);
    }

    #[test]
    fn set_link_does_not_overwrite() {
        let mut reading = Reading::success(50, None, "hidpp", "");
        reading.set_link(LINK_WIRED);
        reading.set_link(LINK_WIRELESS);
        assert_eq!(reading.link, LINK_WIRED);
    }
}

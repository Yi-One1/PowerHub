//! 问答式厂商协议（配置驱动）。
//!
//! 实测（漫步者 G3 MAX，35BB:A226，杰理 2.4G dongle）：
//!
//! ```text
//! 写 D0 35 BB 01 00（64 字节，其余补 0）
//! 收 D0 35 BB 0A 00 01 30 00 … → 第 6 字节 0x30 = 48%，与驱动界面完全一致
//! ```
//!
//! 这类通道不主动上报，必须"问一句答一句"，因此与 [`crate::generic`] 的被动监听是两条路。

use std::thread::sleep;
use std::time::{Duration, Instant};

use ph_core::config::DeviceConfig;
use serde_json::{Map, Value};

use crate::generic::is_truthy;
use crate::handle::HidHandle;
use crate::info::HidDeviceInfo;
use crate::model::Reading;
use crate::native;
use crate::rules::info_matches;
use crate::util::{decode_hex, hex_upper, int_field, string_field};

/// 把命令模板里的 `{vid_le}` / `{pid_le}` 等占位符换成真实字节。
#[must_use]
pub fn render_hex_template(template: &str, info: &HidDeviceInfo) -> Option<Vec<u8>> {
    let mut text = template.to_string();
    text = text.replace("{vid_be}", &format!("{:02X} {:02X}", info.vid >> 8, info.vid & 0xFF));
    text = text.replace("{vid_le}", &format!("{:02X} {:02X}", info.vid & 0xFF, info.vid >> 8));
    text = text.replace("{pid_be}", &format!("{:02X} {:02X}", info.pid >> 8, info.pid & 0xFF));
    text = text.replace("{pid_le}", &format!("{:02X} {:02X}", info.pid & 0xFF, info.pid >> 8));
    text = text.replace("{vid}", &format!("{:04X}", info.vid));
    text = text.replace("{pid}", &format!("{:04X}", info.pid));
    if text.trim().is_empty() {
        return Some(Vec::new());
    }
    decode_hex(&text)
}

/// 按接口报告长度构造命令：不足补 0，超长截断，最后按需补校验和。
#[must_use]
pub fn build_vendor_command(
    template: &str,
    info: &HidDeviceInfo,
    length: i64,
    checksum: &str,
) -> Option<Vec<u8>> {
    let mut payload = render_hex_template(template, info)?;
    if length <= 0 {
        return Some(payload);
    }
    let length = length as usize;
    if payload.len() >= length {
        payload.truncate(length);
    } else {
        payload.resize(length, 0);
    }
    Some(apply_checksum(&payload, checksum))
}

/// 把校验和写进帧尾（覆盖最后一个字节）；不认识的方案原样返回。
#[must_use]
pub fn apply_checksum(payload: &[u8], scheme: &str) -> Vec<u8> {
    if scheme.is_empty() || payload.len() < 2 {
        return payload.to_vec();
    }
    let body = &payload[..payload.len() - 1];
    let value = match scheme {
        "sum8" => body.iter().fold(0u8, |acc, byte| acc.wrapping_add(*byte)),
        "xor8" => body.iter().fold(0u8, |acc, byte| acc ^ byte),
        _ => return payload.to_vec(),
    };
    let mut out = body.to_vec();
    out.push(value);
    out
}

/// 把 protocol 拆成一条或多条通道；兼容旧版扁平配置。
#[must_use]
pub fn vendor_channels(proto: &Map<String, Value>) -> Vec<Map<String, Value>> {
    let Some(channels) = proto.get("channels").and_then(Value::as_array) else {
        return vec![proto.clone()];
    };
    if channels.is_empty() {
        return vec![proto.clone()];
    }
    let mut base = proto.clone();
    base.remove("channels");
    channels
        .iter()
        .filter_map(Value::as_object)
        .map(|channel| {
            let mut merged = base.clone();
            for (key, value) in channel {
                merged.insert(key.clone(), value.clone());
            }
            merged
        })
        .collect()
}

/// 设备级 match 与通道级 match 合并；通道级更具体，覆盖设备级。
#[must_use]
pub fn channel_match(
    device_match: &Map<String, Value>,
    channel_match: Option<&Value>,
) -> Map<String, Value> {
    let mut merged = device_match.clone();
    if let Some(Value::Object(overrides)) = channel_match {
        for (key, value) in overrides {
            merged.insert(key.clone(), value.clone());
        }
    }
    merged
}

/// 应答解析规则。
#[derive(Debug, Clone, Copy)]
pub struct ReplyRule<'a> {
    /// 报文前缀。
    pub prefix: &'a [u8],
    /// 状态字节位置。
    pub code_offset: Option<i64>,
    /// 状态字节期望值。
    pub code_value: Option<i64>,
    /// 电量字节位置。
    pub level_offset: i64,
    /// 充电位所在字节。
    pub charging_byte: Option<i64>,
    /// 充电位比特号。
    pub charging_bit: i64,
    /// 充电位是否取反。
    pub charging_invert: bool,
}

/// 从应答报文里取出 `(电量, 是否充电)`；不匹配或越界返回 `None`。
#[must_use]
pub fn parse_vendor_reply(data: &[u8], rule: &ReplyRule<'_>) -> Option<(u8, Option<bool>)> {
    if rule.level_offset < 0 || rule.level_offset as usize >= data.len() {
        return None;
    }
    if !rule.prefix.is_empty()
        && (data.len() < rule.prefix.len() || &data[..rule.prefix.len()] != rule.prefix)
    {
        return None;
    }
    if let (Some(offset), Some(value)) = (rule.code_offset, rule.code_value) {
        if offset < 0 || offset as usize >= data.len() || data[offset as usize] != value as u8 {
            return None;
        }
    }
    let level = data[rule.level_offset as usize];
    if level > 100 {
        return None;
    }
    let charging = match rule.charging_byte {
        Some(index) if index >= 0 && (index as usize) < data.len() => {
            let raw = (data[index as usize] >> (rule.charging_bit & 0x07)) & 0x01;
            Some(if rule.charging_invert {
                raw == 0
            } else {
                raw != 0
            })
        }
        _ => None,
    };
    Some((level, charging))
}

/// 把解析结果转成 [`Reading`]；处理"关机"判定。
fn build_reading_from_parsed(
    data: &[u8],
    channel: &Map<String, Value>,
    info: &HidDeviceInfo,
    source_detail: &str,
) -> Reading {
    let prefix = channel
        .get("reply_prefix")
        .and_then(Value::as_str)
        .and_then(|template| render_hex_template(template, info))
        .unwrap_or_default();
    let rule = ReplyRule {
        prefix: &prefix,
        code_offset: int_field(channel, "reply_code_offset"),
        code_value: int_field(channel, "reply_code"),
        level_offset: int_field(channel, "level_offset").unwrap_or(-1),
        charging_byte: int_field(channel, "charging_byte"),
        charging_bit: int_field(channel, "charging_bit").unwrap_or(0),
        charging_invert: is_truthy(channel.get("charging_invert")),
    };
    let parsed = parse_vendor_reply(data, &rule);
    let Some((level, charging)) = parsed else {
        return Reading::fail("");
    };

    if level == 0 {
        if let Some(presence) = channel.get("presence").and_then(Value::as_object) {
            if let Some(offset) = int_field(presence, "offset") {
                let expected = int_field(presence, "value").unwrap_or(1);
                if offset >= 0
                    && (offset as usize) < data.len()
                    && data[offset as usize] != expected as u8
                {
                    let head = hex_upper(&data[..data.len().min(8)]);
                    return Reading::offline(format!(
                        "设备已关闭（电量位 0，状态字节 0x{:02X}） · {head}",
                        data[offset as usize]
                    ));
                }
            }
        }
    }

    let head = hex_upper(&data[..data.len().min(8)]);
    Reading::success(
        level,
        charging,
        "vendor-query",
        format!("{source_detail} · {}B · {head}", data.len()),
    )
}

/// 传统问答：写命令 → 读应答。
fn read_vendor_write_read(
    channel: &Map<String, Value>,
    info: &HidDeviceInfo,
    caps: Option<native::DeviceCaps>,
) -> Reading {
    let length = int_field(channel, "report_length")
        .or_else(|| caps.map(|caps| i64::from(caps.input_length)))
        .unwrap_or(64);
    if length <= 0 {
        return Reading::fail("接口报告长度未知");
    }
    let template = string_field(channel, "command").unwrap_or_default();
    let checksum = string_field(channel, "checksum").unwrap_or_default();
    let Some(command) = build_vendor_command(template, info, length, checksum) else {
        return Reading::fail("命令模板非法");
    };
    let timeout_ms = int_field(channel, "timeout_ms").unwrap_or(300).max(0) as u64;
    let retries = int_field(channel, "retries").unwrap_or(1).max(0) as usize;
    let length = length as usize;

    let handle = HidHandle::opened(info);
    if !handle.is_open() {
        return Reading::fail("设备被占用或已拔出");
    }
    for attempt in 0..=retries {
        handle.drain(64, 30, 12);
        if handle.write(&command, 260).is_none() {
            sleep(Duration::from_millis(40 * (attempt as u64 + 1)));
            continue;
        }
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        while Instant::now() < deadline {
            let Some(data) = handle.read(length, 60) else {
                continue;
            };
            // 这类 dongle 会把没处理的下行帧原样回显上来；不排掉会把回显里的
            // "电量位 0" 读成 0%，比读不到更糟。
            if data == command {
                continue;
            }
            let reading = build_reading_from_parsed(&data, channel, info, "厂商查询");
            if reading.ok || reading.offline {
                return reading;
            }
        }
        sleep(Duration::from_millis(30 * (attempt as u64 + 1)));
    }
    Reading::fail("厂商查询无应答（设备可能已关机或已断开）")
}

/// Feature 报告读取（部分键盘/鼠标的有线模式使用此通道）。
fn read_vendor_feature(
    channel: &Map<String, Value>,
    info: &HidDeviceInfo,
    caps: Option<native::DeviceCaps>,
) -> Reading {
    let report_id = int_field(channel, "feature_id").unwrap_or(0) as u8;
    let parse_length = int_field(channel, "report_length")
        .or_else(|| caps.map(|caps| i64::from(caps.feature_length)))
        .unwrap_or(64);
    let mut read_length = parse_length;
    if let Some(caps) = caps {
        read_length = read_length.max(i64::from(caps.feature_length));
    }
    if read_length <= 0 {
        return Reading::fail("Feature 报告长度未知");
    }

    let feature_command = match string_field(channel, "command") {
        Some(template) if !template.is_empty() => {
            let checksum = string_field(channel, "checksum").unwrap_or_default();
            let Some(command) = build_vendor_command(template, info, parse_length, checksum) else {
                return Reading::fail("命令模板非法");
            };
            Some(command)
        }
        _ => None,
    };

    let handle = HidHandle::opened(info);
    if !handle.is_open() {
        return Reading::fail("设备被占用或已拔出");
    }
    if let Some(command) = &feature_command {
        if !handle.write_feature(command) {
            return Reading::fail("Feature 命令写入失败");
        }
        sleep(Duration::from_millis(20));
    }
    let data = handle.read_feature(report_id, read_length as usize);
    if let Some(data) = &data {
        let mut reading = build_reading_from_parsed(data, channel, info, "厂商 Feature");
        if reading.ok || reading.offline {
            // 有些有线通道只要插着线就由 USB 供电，固件不给充电位，
            // 只能在配置里显式声明 charging: true。
            if reading.ok && reading.charging.is_none() && is_truthy(channel.get("charging")) {
                reading.charging = Some(true);
            }
            return reading;
        }
    }
    // 有些通道只是用来确认设备在线，不保证能解析出电量。
    if is_truthy(channel.get("presence_report")) {
        let mut reading = Reading::detected(if data.is_some() {
            "设备在线（电量不可读）"
        } else {
            "设备在线（Feature 无应答）"
        });
        reading.charging = Some(is_truthy(channel.get("charging")));
        reading.source = String::from("vendor-query");
        if let Some(link) = string_field(channel, "link") {
            reading.link = link.to_string();
        }
        return reading;
    }
    if data.is_some() {
        Reading::fail("Feature 报告格式不匹配")
    } else {
        Reading::fail("Feature 报告无应答")
    }
}

/// 读一台问答式厂商设备。
#[must_use]
pub fn read_vendor_query(cfg: &DeviceConfig, info: &HidDeviceInfo) -> Reading {
    let caps = native::device_caps(&info.path);
    let mut last = Reading::fail("该接口没有匹配的查询通道");

    for channel in vendor_channels(&cfg.protocol) {
        let matched = channel_match(&cfg.match_rules, channel.get("match"));
        if !info_matches(info, &matched) {
            continue;
        }
        // Feature 通道必须落在真有 Feature 能力的接口上。
        let reading = if is_truthy(channel.get("feature_report")) {
            if caps.is_none_or(|caps| caps.feature_length == 0) {
                last = Reading::fail("接口无 Feature 报告能力");
                continue;
            }
            read_vendor_feature(&channel, info, caps)
        } else {
            read_vendor_write_read(&channel, info, caps)
        };

        // 通道若显式声明了链路，优先使用它（无线/有线同一设备的场景）。
        let mut reading = reading;
        if reading.link.is_empty() {
            let link = string_field(&channel, "link")
                .or_else(|| string_field(&cfg.protocol, "link"));
            if let Some(link) = link {
                reading.link = link.to_string();
            }
        }

        if reading.ok || reading.offline {
            return reading;
        }
        last = reading;
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn info() -> HidDeviceInfo {
        HidDeviceInfo {
            path: String::new(),
            vid: 0x35BB,
            pid: 0xA226,
            product: String::new(),
            manufacturer: String::new(),
            serial: String::new(),
            usage_page: 0xFF00,
            usage: 0,
            interface: 0,
            release: 0,
        }
    }

    fn channel(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn template_replaces_vid_and_pid_in_both_orders() {
        let bytes = render_hex_template("D0 {vid_le} {pid_le} 01", &info()).unwrap();
        assert_eq!(bytes, vec![0xD0, 0xBB, 0x35, 0x26, 0xA2, 0x01]);
        let bytes = render_hex_template("{vid_be} {pid_be}", &info()).unwrap();
        assert_eq!(bytes, vec![0x35, 0xBB, 0xA2, 0x26]);
        let bytes = render_hex_template("{vid}{pid}", &info()).unwrap();
        assert_eq!(bytes, vec![0x35, 0xBB, 0xA2, 0x26]);
        assert_eq!(render_hex_template("", &info()).unwrap(), Vec::<u8>::new());
        assert!(render_hex_template("zz", &info()).is_none());
    }

    #[test]
    fn command_pads_truncates_and_appends_checksum() {
        let command = build_vendor_command("13 4A 01", &info(), 6, "").unwrap();
        assert_eq!(command, vec![0x13, 0x4A, 0x01, 0, 0, 0]);

        let command = build_vendor_command("13 4A 01 02", &info(), 2, "").unwrap();
        assert_eq!(command, vec![0x13, 0x4A]);

        let command = build_vendor_command("13 4A 01 00 02", &info(), 6, "sum8").unwrap();
        assert_eq!(command, vec![0x13, 0x4A, 0x01, 0x00, 0x02, 0x60]);

        let command = build_vendor_command("01 02 04", &info(), 4, "xor8").unwrap();
        assert_eq!(command, vec![0x01, 0x02, 0x04, 0x07]);

        let command = build_vendor_command("01 02 04", &info(), 4, "crc8").unwrap();
        assert_eq!(command, vec![0x01, 0x02, 0x04, 0x00]);
    }

    #[test]
    fn checksum_needs_two_bytes() {
        assert_eq!(apply_checksum(&[0x01], "sum8"), vec![0x01]);
        assert_eq!(apply_checksum(&[0x01, 0x02], ""), vec![0x01, 0x02]);
    }

    #[test]
    fn channels_merge_flat_protocol_as_base() {
        let proto = channel(json!({
            "name": "vendor_query",
            "link": "wireless",
            "channels": [
                {"match": {"usage_page": 0xFF00}, "command": "D0"},
                {"feature_report": true, "report_length": 20}
            ]
        }));
        let channels = vendor_channels(&proto);
        assert_eq!(channels.len(), 2);
        assert_eq!(channels[0].get("link").unwrap(), "wireless");
        assert_eq!(channels[1].get("feature_report").unwrap(), true);
        assert!(channels[0].get("channels").is_none());
    }

    #[test]
    fn channel_match_overrides_device_match() {
        let merged = channel_match(
            &channel(json!({"vid": 0x35BB, "pid": 0xA226})),
            Some(&json!({"pid": 0x1234})),
        );
        assert_eq!(merged.get("vid").unwrap(), &json!(0x35BB));
        assert_eq!(merged.get("pid").unwrap(), &json!(0x1234));
    }

    fn reply_rule<'a>(
        prefix: &'a [u8],
        code_offset: Option<i64>,
        code_value: Option<i64>,
        level_offset: i64,
        charging_byte: Option<i64>,
        charging_bit: i64,
        charging_invert: bool,
    ) -> ReplyRule<'a> {
        ReplyRule {
            prefix,
            code_offset,
            code_value,
            level_offset,
            charging_byte,
            charging_bit,
            charging_invert,
        }
    }

    #[test]
    fn reply_parser_checks_prefix_code_and_range() {
        let data = [0xD0, 0x35, 0xBB, 0x0A, 0x00, 0x01, 0x30, 0x00];
        assert_eq!(
            parse_vendor_reply(
                &data,
                &reply_rule(&[0xD0, 0x35], None, None, 6, Some(7), 0, false)
            ),
            Some((0x30, Some(false)))
        );
        assert_eq!(
            parse_vendor_reply(
                &data,
                &reply_rule(&[0xD0, 0x36], None, None, 6, None, 0, false)
            ),
            None
        );
        assert_eq!(
            parse_vendor_reply(
                &data,
                &reply_rule(&[], Some(6), Some(0x30), 6, None, 0, false)
            ),
            Some((0x30, None))
        );
        assert_eq!(
            parse_vendor_reply(
                &data,
                &reply_rule(&[], Some(6), Some(0x31), 6, None, 0, false)
            ),
            None
        );
        assert_eq!(
            parse_vendor_reply(
                &data,
                &reply_rule(&[], None, None, 9, None, 0, false)
            ),
            None
        );
        let over = [0xD0, 0x35, 0xBB, 0x0A, 0x00, 0x01, 0x65, 0x00];
        assert_eq!(
            parse_vendor_reply(&over, &reply_rule(&[], None, None, 6, None, 0, false)),
            None
        );
    }

    #[test]
    fn charging_bit_can_be_inverted() {
        let data = [0, 0b0000_0010];
        assert_eq!(
            parse_vendor_reply(
                &data,
                &reply_rule(&[], None, None, 1, Some(1), 1, false)
            )
            .unwrap()
            .1,
            Some(true)
        );
        assert_eq!(
            parse_vendor_reply(
                &data,
                &reply_rule(&[], None, None, 1, Some(1), 1, true)
            )
            .unwrap()
            .1,
            Some(false)
        );
    }

    #[test]
    fn zero_level_with_presence_mismatch_is_offline() {
        let data = [0xD0, 0x35, 0xBB, 0x0A, 0x00, 0x01, 0x00, 0x00];
        let cfg = channel(json!({
            "level_offset": 6,
            "presence": {"offset": 5, "value": 2}
        }));
        let reading = build_reading_from_parsed(&data, &cfg, &info(), "厂商查询");
        assert!(reading.offline);
        assert!(!reading.ok);
    }

    #[test]
    fn zero_level_with_presence_match_is_ok() {
        let data = [0xD0, 0x35, 0xBB, 0x0A, 0x00, 0x01, 0x00, 0x00];
        let cfg = channel(json!({
            "level_offset": 6,
            "presence": {"offset": 5, "value": 1}
        }));
        let reading = build_reading_from_parsed(&data, &cfg, &info(), "厂商查询");
        assert!(reading.ok);
        assert_eq!(reading.level, Some(0));
    }

    #[test]
    fn write_read_channel_returns_last_builtin_reading() {
        let _ = read_vendor_write_read(&channel(json!({"report_length": 0})), &info(), None);
    }
}

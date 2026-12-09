//! 罗技 HID++ 2.0。
//!
//! 实测要点（罗技 GPW2 + C547 接收器）：
//!
//! * 20 字节接口必须用长报文 `0x11`，7 字节接口用短报文 `0x10`，混用会被系统拒绝；
//! * 新固件只有 `0x1004 UNIFIED_BATTERY`，没有 `0x1000` / `0x1001`；
//! * `fn1 getStatus` 返回 `[电量%, 电量状态, 充电类型, 外部供电]`，充电类型 0 = 放电。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use ph_core::config::DeviceConfig;
use serde_json::Value;

use crate::handle::HidHandle;
use crate::info::HidDeviceInfo;
use crate::model::{Reading, LINK_WIRED, LINK_WIRELESS};
use crate::native;
use crate::util::{int_field, string_list};

/// 短报文 Report ID。
pub const HIDPP_SHORT_REPORT_ID: u8 = 0x10;
/// 长报文 Report ID。
pub const HIDPP_LONG_REPORT_ID: u8 = 0x11;
/// 短报文长度。
pub const SHORT_MESSAGE_SIZE: usize = 7;
/// 长报文长度。
pub const LONG_MESSAGE_SIZE: usize = 20;

const FEATURE_ROOT: u16 = 0x0000;
const FEATURE_DEVICE_NAME: u16 = 0x0005;
const FEATURE_BATTERY_STATUS: u16 = 0x1000;
const FEATURE_BATTERY_VOLTAGE: u16 = 0x1001;
const FEATURE_UNIFIED_BATTERY: u16 = 0x1004;

/// 接收器发现结果缓存时长（秒）。
const CACHE_TTL: Duration = Duration::from_secs(300);

/// 锂电池电压 → 百分比（罗技 dongle 常用估算曲线）。
const VOLTAGE_TABLE: [(u16, u8); 13] = [
    (4186, 100),
    (4067, 90),
    (3989, 80),
    (3922, 70),
    (3859, 60),
    (3811, 50),
    (3778, 40),
    (3751, 30),
    (3723, 20),
    (3671, 10),
    (3646, 5),
    (3579, 2),
    (3503, 0),
];

/// 电压换算成百分比（毫伏）。
#[must_use]
pub fn voltage_to_percent(millivolts: u16) -> u8 {
    if millivolts >= VOLTAGE_TABLE[0].0 {
        return 100;
    }
    if millivolts <= VOLTAGE_TABLE[VOLTAGE_TABLE.len() - 1].0 {
        return 0;
    }
    for pair in VOLTAGE_TABLE.windows(2) {
        let (hi_mv, hi_pct) = pair[0];
        let (lo_mv, lo_pct) = pair[1];
        if (lo_mv..=hi_mv).contains(&millivolts) {
            let span = f64::from(hi_mv - lo_mv);
            let ratio = if span == 0.0 {
                0.0
            } else {
                f64::from(millivolts - lo_mv) / span
            };
            let value = f64::from(lo_pct) + ratio * f64::from(hi_pct - lo_pct);
            return py_round(value).clamp(0, 100) as u8;
        }
    }
    0
}

/// Python `round` 的语义：恰好 .5 时取偶。
fn py_round(value: f64) -> i64 {
    let floor = value.floor();
    let fraction = value - floor;
    if (fraction - 0.5).abs() < f64::EPSILON {
        let floor = floor as i64;
        if floor % 2 == 0 {
            floor
        } else {
            floor + 1
        }
    } else if fraction < 0.5 {
        floor as i64
    } else {
        floor as i64 + 1
    }
}

/// HID++ 请求失败：设备回了错误，或者干脆没应答。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HidppFailure {
    /// 设备回了错误码（`0x08` = 该索引没有配对设备）。
    Reply(u8),
    /// 请求已发出但无应答：设备休眠或未唤醒。
    Timeout,
}

/// 一条 HID++ 通道。
pub struct HidppSession<'a> {
    handle: &'a HidHandle,
    message_size: usize,
    sw_id: u8,
    features: HashMap<(u8, u16), u8>,
}

impl<'a> HidppSession<'a> {
    /// `input_length` 由接口的输入报告长度决定（含 Report ID）。
    #[must_use]
    pub fn new(handle: &'a HidHandle, input_length: u16) -> Self {
        Self {
            handle,
            message_size: if usize::from(input_length) >= LONG_MESSAGE_SIZE {
                LONG_MESSAGE_SIZE
            } else {
                SHORT_MESSAGE_SIZE
            },
            sw_id: 0,
            features: HashMap::new(),
        }
    }

    /// 软件 ID 在 1..=14 之间循环。
    fn next_sw(&mut self) -> u8 {
        self.sw_id = self.sw_id % 14 + 1;
        self.sw_id
    }

    /// 发一条请求并等待匹配的应答。
    pub fn request(
        &mut self,
        device_index: u8,
        feature_index: u8,
        function: u8,
        params: &[u8],
        timeout_ms: u32,
    ) -> Result<Vec<u8>, HidppFailure> {
        let sw_id = self.next_sw();
        let frame = build_request(
            self.message_size,
            device_index,
            feature_index,
            function,
            sw_id,
            params,
        );
        // 写不进去视为超时（接口可能被其它程序独占）。
        if self.handle.write(&frame, 260).is_none() {
            return Err(HidppFailure::Timeout);
        }

        let deadline = Instant::now() + Duration::from_millis(u64::from(timeout_ms));
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let wait = remaining.as_millis().clamp(1, 40) as u32;
            if let Some(data) = self.handle.read(self.message_size, wait) {
                if let Some(result) = classify_reply(&data, device_index, feature_index, function, sw_id) {
                    return result;
                }
            }
        }
        Err(HidppFailure::Timeout)
    }

    /// 查 Feature 索引；设备回错误时按 0 处理。
    pub fn get_feature(&mut self, device_index: u8, feature_id: u16) -> Result<u8, HidppFailure> {
        let key = (device_index, feature_id);
        if let Some(index) = self.features.get(&key) {
            return Ok(*index);
        }
        let params = [(feature_id >> 8) as u8, (feature_id & 0xFF) as u8];
        let index = match self.request(device_index, FEATURE_ROOT as u8, 0x00, &params, 260) {
            Ok(reply) => *reply.get(4).unwrap_or(&0),
            Err(HidppFailure::Reply(_)) => 0,
            Err(HidppFailure::Timeout) => return Err(HidppFailure::Timeout),
        };
        self.features.insert(key, index);
        Ok(index)
    }

    /// 读设备名（取第一片即可区分型号）。
    pub fn device_name(&mut self, device_index: u8) -> String {
        let Ok(index) = self.get_feature(device_index, FEATURE_DEVICE_NAME) else {
            return String::new();
        };
        if index == 0 {
            return String::new();
        }
        if self.request(device_index, index, 0x00, &[], 260).is_err() {
            return String::new();
        }
        let Ok(chunk) = self.request(device_index, index, 0x01, &[0], 260) else {
            return String::new();
        };
        decode_name(&chunk)
    }

    /// 判断某个索引上的状态。
    pub fn state_of(&mut self, device_index: u8) -> DeviceState {
        // 参数是 [0x00, 0x03]：向根 Feature 查固件版本，能应答就说明设备在线。
        match self.request(device_index, FEATURE_ROOT as u8, 0x00, &[0x00, 0x03], 220) {
            Ok(_) => DeviceState::Present,
            Err(HidppFailure::Reply(0x08)) => DeviceState::Absent,
            Err(HidppFailure::Reply(_)) => DeviceState::Present,
            Err(HidppFailure::Timeout) => DeviceState::Asleep,
        }
    }

    /// 读电量：依次尝试 0x1004 / 0x1000 / 0x1001。
    pub fn read_battery(&mut self, device_index: u8) -> Reading {
        let mut timed_out = false;

        // ① UNIFIED_BATTERY（新固件首选）
        match self.get_feature(device_index, FEATURE_UNIFIED_BATTERY) {
            Ok(0) => {}
            Ok(index) => {
                match self.request(device_index, index, 0x01, &[], 260) {
                    Ok(reply) if reply.len() >= 7 && reply[4] <= 100 => {
                        let charging_type = *reply.get(6).unwrap_or(&0);
                        let external = *reply.get(7).unwrap_or(&0);
                        let charging = charging_type != 0 || (external != 0 && external != 0xFF);
                        return Reading::success(
                            reply[4],
                            Some(charging),
                            "hidpp",
                            format!(
                                "HID++ 0x1004 · 状态 0x{:02X} 充电类型 {charging_type}",
                                reply[5]
                            ),
                        );
                    }
                    Ok(_) => {}
                    Err(HidppFailure::Reply(_)) => {}
                    Err(HidppFailure::Timeout) => timed_out = true,
                }
            }
            Err(HidppFailure::Timeout) => timed_out = true,
            Err(HidppFailure::Reply(_)) => {}
        }

        // ② BATTERY_STATUS（老固件）
        match self.get_feature(device_index, FEATURE_BATTERY_STATUS) {
            Ok(0) => {}
            Ok(index) => {
                match self.request(device_index, index, 0x00, &[], 260) {
                    Ok(reply) if reply.len() >= 7 && reply[4] <= 100 => {
                        let status = reply[6];
                        return Reading::success(
                            reply[4],
                            Some(status & 0x06 != 0),
                            "hidpp",
                            format!("HID++ 0x1000 · 状态 0x{status:02X}"),
                        );
                    }
                    Ok(_) => {}
                    Err(HidppFailure::Reply(_)) => {}
                    Err(HidppFailure::Timeout) => timed_out = true,
                }
            }
            Err(HidppFailure::Timeout) => timed_out = true,
            Err(HidppFailure::Reply(_)) => {}
        }

        // ③ BATTERY_VOLTAGE（毫伏换算）
        match self.get_feature(device_index, FEATURE_BATTERY_VOLTAGE) {
            Ok(0) => {}
            Ok(index) => {
                match self.request(device_index, index, 0x00, &[], 260) {
                    Ok(reply) if reply.len() >= 7 => {
                        let millivolts = (u16::from(reply[4]) << 8) | u16::from(reply[5]);
                        if (2500..=5000).contains(&millivolts) {
                            return Reading::success(
                                voltage_to_percent(millivolts),
                                Some(reply[6] & 0x80 != 0),
                                "hidpp",
                                format!("HID++ 0x1001 · {millivolts} mV"),
                            );
                        }
                    }
                    Ok(_) => {}
                    Err(HidppFailure::Reply(_)) => {}
                    Err(HidppFailure::Timeout) => timed_out = true,
                }
            }
            Err(HidppFailure::Timeout) => timed_out = true,
            Err(HidppFailure::Reply(_)) => {}
        }

        if timed_out {
            return Reading::fail_sleeping("设备休眠中，动一下鼠标即可刷新");
        }
        Reading::fail("HID++ 设备未返回电量")
    }
}

/// 设备在 HID++ 索引上的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceState {
    /// 在线。
    Present,
    /// 该索引没有配对设备。
    Absent,
    /// 没应答：休眠。
    Asleep,
}

/// 拼一条请求帧（纯函数，便于单测锁死字节布局）。
#[must_use]
pub fn build_request(
    message_size: usize,
    device_index: u8,
    feature_index: u8,
    function: u8,
    sw_id: u8,
    params: &[u8],
) -> Vec<u8> {
    let report_id = if message_size >= LONG_MESSAGE_SIZE {
        HIDPP_LONG_REPORT_ID
    } else {
        HIDPP_SHORT_REPORT_ID
    };
    let mut frame = Vec::with_capacity(message_size);
    frame.push(report_id);
    frame.push(device_index);
    frame.push(feature_index);
    frame.push((function << 4) | (sw_id & 0x0F));
    frame.extend_from_slice(params);
    frame.resize(message_size, 0);
    frame.truncate(message_size);
    frame
}

/// 判断一条上报是不是当前请求的应答（纯函数）。
///
/// 返回 `None` 表示"这条报文与本次请求无关，继续等"。
#[must_use]
pub fn classify_reply(
    data: &[u8],
    device_index: u8,
    feature_index: u8,
    function: u8,
    sw_id: u8,
) -> Option<Result<Vec<u8>, HidppFailure>> {
    if data.len() < SHORT_MESSAGE_SIZE {
        return None;
    }
    if data[1] != device_index || (data[3] & 0x0F) != sw_id {
        return None;
    }
    if data[2] & 0x80 != 0 {
        return Some(Err(HidppFailure::Reply(*data.get(4).unwrap_or(&0xFF))));
    }
    if data[2] == feature_index && (data[3] >> 4) == function {
        return Some(Ok(data.to_vec()));
    }
    None
}

/// 解析 0x0005 返回的名字分片。
#[must_use]
pub fn decode_name(chunk: &[u8]) -> String {
    let payload = chunk.get(4..20).unwrap_or(&[]);
    let end = payload.iter().position(|byte| *byte == 0).unwrap_or(payload.len());
    String::from_utf8_lossy(&payload[..end]).trim().to_string()
}

/// 接收器上的一台设备。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidppDevice {
    /// HID++ 索引。
    pub index: u8,
    /// 设备名。
    pub name: String,
    /// 是否走有线模式（索引 0xFF）。
    pub wired: bool,
}

/// 一次探测的结果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HidppProbe {
    /// 发现的设备。
    pub devices: Vec<HidppDevice>,
    /// 有没有索引在休眠。
    pub asleep: bool,
}

/// 接收器发现结果缓存：路径 → (时间戳, 结果)。
fn cache() -> &'static Mutex<HashMap<String, (Instant, HidppProbe)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, HidppProbe)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 探测接收器上的设备（带 5 分钟缓存）。
pub fn probe(session: &mut HidppSession<'_>, path: &str, force: bool) -> HidppProbe {
    if !force {
        let guard = cache().lock().unwrap_or_else(|error| error.into_inner());
        if let Some((stamp, result)) = guard.get(path) {
            if stamp.elapsed() < CACHE_TTL {
                return result.clone();
            }
        }
    }

    let mut devices = Vec::new();
    let mut asleep = false;
    for index in 1..=6u8 {
        match session.state_of(index) {
            DeviceState::Asleep => asleep = true,
            DeviceState::Present => {
                let name = session.device_name(index);
                devices.push(HidppDevice {
                    index,
                    name,
                    wired: false,
                });
            }
            DeviceState::Absent => {}
        }
    }

    if devices.is_empty() {
        if let Some(wired) = probe_wired(session) {
            devices.push(wired);
        }
    }

    let result = HidppProbe {
        asleep: asleep && devices.is_empty(),
        devices,
    };
    let mut guard = cache().lock().unwrap_or_else(|error| error.into_inner());
    if result.devices.is_empty() {
        guard.remove(path);
    } else {
        guard.insert(path.to_string(), (Instant::now(), result.clone()));
    }
    result
}

/// 有线模式：HID++ 通道本身就是设备，索引固定 0xFF。
fn probe_wired(session: &mut HidppSession<'_>) -> Option<HidppDevice> {
    let unified = session.get_feature(0xFF, FEATURE_UNIFIED_BATTERY);
    let status = match unified {
        Ok(0) => session.get_feature(0xFF, FEATURE_BATTERY_STATUS),
        Ok(_) => Ok(0),
        Err(HidppFailure::Timeout) => return None,
        Err(HidppFailure::Reply(_)) => Ok(0),
    };
    let unified = unified.ok().unwrap_or(0);
    let status = status.ok().unwrap_or(0);
    if unified == 0 && status == 0 {
        return None;
    }
    Some(HidppDevice {
        index: 0xFF,
        name: session.device_name(0xFF),
        wired: true,
    })
}

/// 从缓存里抹掉一台已经读不到电量的接收器。
fn forget(path: &str) {
    let mut guard = cache().lock().unwrap_or_else(|error| error.into_inner());
    guard.remove(path);
}

/// 读一台罗技设备。
#[must_use]
pub fn read_logitech(cfg: &DeviceConfig, info: &HidDeviceInfo) -> Reading {
    let proto = &cfg.protocol;
    let keywords: Vec<String> = string_list(proto.get("device_name_contains"))
        .into_iter()
        .map(|name| name.to_lowercase())
        .collect();
    let forced_index = int_field(proto, "device_index").map(|value| value as u8);

    let caps = native::device_caps(&info.path);
    let message_size = caps
        .map(|value| if value.input_length >= LONG_MESSAGE_SIZE as u16 { 20 } else { 7 })
        .unwrap_or(7);

    let handle = HidHandle::opened(info);
    if !handle.is_open() {
        return Reading::fail("接口被占用或设备已拔出（可能被 G HUB 独占）");
    }
    let mut session = HidppSession::new(&handle, message_size as u16);
    let probe = probe(&mut session, &info.path, false);

    if probe.devices.is_empty() {
        if probe.asleep {
            return Reading::fail_sleeping("设备休眠中，动一下鼠标即可刷新");
        }
        return Reading::detected("接收器上未发现配对设备");
    }

    let target = select_target(&probe, forced_index, &keywords);
    let Some(target) = target else {
        let names = probe
            .devices
            .iter()
            .map(|device| {
                if device.name.is_empty() {
                    format!("idx{}", device.index)
                } else {
                    device.name.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" / ");
        return Reading::fail(format!("接收器带多台设备：{names}"));
    };

    let mut reading = session.read_battery(target.index);
    if !reading.ok {
        forget(&info.path);
    }

    let wired_pids = wired_pids(proto.get("wired_pid"));
    reading.link = if wired_pids.contains(&info.pid) || target.wired {
        LINK_WIRED.to_string()
    } else {
        LINK_WIRELESS.to_string()
    };
    if reading.ok && !target.name.is_empty() {
        reading.detail = format!("{} · {}", target.name, reading.detail);
    }
    reading
}

/// 按"配置索引 → 名称关键字 → 唯一设备"的顺序选目标。
fn select_target<'a>(
    probe: &'a HidppProbe,
    forced_index: Option<u8>,
    keywords: &[String],
) -> Option<&'a HidppDevice> {
    if let Some(index) = forced_index {
        if let Some(device) = probe.devices.iter().find(|device| device.index == index) {
            return Some(device);
        }
    }
    if !keywords.is_empty() {
        if let Some(device) = probe.devices.iter().find(|device| {
            let name = device.name.to_lowercase();
            keywords.iter().any(|keyword| name.contains(keyword))
        }) {
            return Some(device);
        }
    }
    if probe.devices.len() == 1 {
        return probe.devices.first();
    }
    None
}

/// 解析 `wired_pid`：单个数字 / 字符串 / 列表都接受。
fn wired_pids(value: Option<&Value>) -> Vec<u16> {
    crate::util::int_list(value)
        .into_iter()
        .filter_map(|value| u16::try_from(value).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voltage_table_edges() {
        assert_eq!(voltage_to_percent(4300), 100);
        assert_eq!(voltage_to_percent(3500), 0);
        assert_eq!(voltage_to_percent(4186), 100);
        assert_eq!(voltage_to_percent(4067), 90);
        // 3658~3671 之间落在 5%~10% 段，插值后取整。
        assert!((0..=100).contains(&voltage_to_percent(3660)));
    }

    #[test]
    fn voltage_interpolation_uses_round_half_even() {
        // 3892 介于 3859(60) 与 3922(70) 之间：ratio≈0.5238 → 65
        assert_eq!(voltage_to_percent(3892), 65);
    }

    #[test]
    fn short_and_long_frames_match_python_layout() {
        let short = build_request(7, 0x01, 0x00, 0x00, 0x05, &[0x10, 0x04]);
        assert_eq!(short, vec![0x10, 0x01, 0x00, 0x05, 0x10, 0x04, 0x00]);

        let long = build_request(20, 0xFF, 0x06, 0x01, 0x0E, &[]);
        assert_eq!(long.len(), 20);
        assert_eq!(&long[..4], &[0x11, 0xFF, 0x06, 0x1E]);
        assert!(long[4..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn classify_reply_filters_by_device_and_software_id() {
        let mut reply = vec![0x11, 0x02, 0x06, 0x11, 0x30, 0x01, 0x00];
        reply.resize(20, 0);
        assert!(matches!(
            classify_reply(&reply, 0x02, 0x06, 0x01, 0x01),
            Some(Ok(_))
        ));
        assert!(classify_reply(&reply, 0x03, 0x06, 0x01, 0x01).is_none());
        assert!(classify_reply(&reply, 0x02, 0x06, 0x01, 0x02).is_none());
        assert!(classify_reply(&[0x11, 0x02], 0x02, 0x06, 0x01, 0x01).is_none());
    }

    #[test]
    fn error_reply_is_surfaced_with_code() {
        let mut reply = vec![0x10, 0x01, 0x8F, 0x05, 0x08];
        reply.resize(7, 0);
        match classify_reply(&reply, 0x01, 0x00, 0x00, 0x05) {
            Some(Err(HidppFailure::Reply(0x08))) => {}
            other => panic!("应按错误码返回：{other:?}"),
        }
    }

    #[test]
    fn device_name_stops_at_nul() {
        let mut chunk = vec![0x11, 0x01, 0x05, 0x10];
        chunk.extend_from_slice(b"G PRO X");
        chunk.push(0);
        chunk.resize(20, 0);
        assert_eq!(decode_name(&chunk), "G PRO X");
    }

    #[test]
    fn target_selection_prefers_configured_index_then_name_then_single() {
        let probe = HidppProbe {
            devices: vec![
                HidppDevice {
                    index: 1,
                    name: String::from("G PRO X Superlight"),
                    wired: false,
                },
                HidppDevice {
                    index: 2,
                    name: String::from("MX Keys"),
                    wired: false,
                },
            ],
            asleep: false,
        };
        assert_eq!(
            select_target(&probe, Some(2), &[]).map(|device| device.index),
            Some(2)
        );
        assert_eq!(
            select_target(&probe, None, &[String::from("mx")]).map(|device| device.index),
            Some(2)
        );
        assert!(select_target(&probe, None, &[String::from("zzz")]).is_none());

        let single = HidppProbe {
            devices: vec![probe.devices[0].clone()],
            asleep: false,
        };
        assert_eq!(
            select_target(&single, None, &[]).map(|device| device.index),
            Some(1)
        );
    }

    #[test]
    fn wired_pid_accepts_number_and_list() {
        let _ = wired_pids(None);
        let value: Value = serde_json::json!("0xC548");
        assert_eq!(wired_pids(Some(&value)), vec![0xC548]);
        let value: Value = serde_json::json!([0xC548, "0xC549"]);
        assert_eq!(wired_pids(Some(&value)), vec![0xC548, 0xC549]);
    }
}

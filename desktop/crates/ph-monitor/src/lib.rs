//! 电量中枢 PowerHub 的监测状态机。
//!
//! 对应 Python 的 `model.py` / `monitor.py` / `presence.py` 三块：
//!
//! * [`model`] —— 面向界面的只读快照 [`model::Snapshot`]；
//! * [`monitor`] —— 单轮扫描、失败去抖、休眠、历史曲线与 `last_seen`；
//! * [`presence`] —— "断连多久后收起"的纯函数，面板/托盘/设置页共用一套口径。
//!
//! 本层不依赖窗口与托盘，也不直接开线程：G5/G6 由壳来驱动扫描节奏。

#![warn(missing_docs)]

pub mod model;
pub mod monitor;
pub mod notify;
pub mod presence;

pub use model::{DeviceState, HistoryPoint, Snapshot};
pub use monitor::{Monitor, HISTORY_MAX_POINTS, HISTORY_WINDOW_SECS};
pub use notify::{Notice, Notifier, NOTIFY_COOLDOWN};

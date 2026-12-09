//! 电量中枢 PowerHub 的 HID 层。
//!
//! 分工与 Python 版一一对应：
//!
//! * [`info`] / [`handle`] / [`native`] —— 设备枚举、句柄读写、HID 原生能力；
//! * [`logitech`] —— 罗技 HID++ 2.0（Lightspeed / Unifying 接收器，也兼容有线）；
//! * [`generic`] / [`vendor`] —— 标准电量页、被动监听与问答式厂商报文；
//! * [`xinput`] —— Xbox 兼容手柄的 Windows 原生四档电量；
//! * [`protocol`] —— 按配置里的协议名分发，返回统一的 [`model::Reading`]。
//!
//! 本层不碰窗口、托盘与 UI，也不落盘；监测循环在 G3 里接上它。

#![warn(missing_docs)]

pub mod generic;
pub mod handle;
pub mod info;
pub mod logitech;
pub mod model;
pub mod native;
pub mod protocol;
pub mod rules;
pub mod usb_port;
pub mod util;
pub mod vendor;
pub mod xinput;

pub use info::HidDeviceInfo;
pub use model::{Reading, LINK_WIRED, LINK_WIRELESS};

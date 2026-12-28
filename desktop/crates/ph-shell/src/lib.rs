//! 电量中枢的壳：日志、单实例、隐藏宿主窗口、托盘图标、系统通知。
//!
//! 边界：本层**不认识任何功能**，也不出现产品名；数据目录一律取
//! [`ph_core::paths::current`]，窗口类名与互斥体名由调用方传入。

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
#![deny(unsafe_op_in_unsafe_fn)]
#![warn(missing_docs)]

pub mod autostart;
pub mod chrome;
pub mod cursor;
pub mod folder_picker;
pub mod fullscreen;
pub mod host;
pub mod icon;
pub mod ipc;
pub mod logging;
pub mod menu;
pub mod net;
pub mod sha256;
pub mod single_instance;
pub mod toast;
pub mod tray;
pub(crate) mod win;

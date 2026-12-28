//! 电量中枢 PowerHub 的核心骨架。
//!
//! 这一层**不认识任何窗口、托盘与 UI**，只回答三个问题：
//! 我是谁（[`APP_CN_NAME`] 等常量）、数据住在哪（[`paths`]）、旧数据怎么搬。

#![warn(missing_docs)]

pub mod config;
pub mod paths;
pub mod prefs;

mod store;

/// 中文名。
pub const APP_CN_NAME: &str = "电量中枢";
/// 英文名。
pub const APP_EN_NAME: &str = "PowerHub";
/// 软件显示名：中文在前、英文在后，不留空格。
pub const APP_DISPLAY_NAME: &str = "电量中枢PowerHub";
/// Windows 通知用的 AppUserModelID（必须与 `tauri.conf.json` 的 `identifier` 一致）。
pub const APP_USER_MODEL_ID: &str = "cn.yi-one1.powerhub";
/// 稳定应用标识（清单、注册表、安装包用）。
pub const APP_ID: &str = "Yi-One1.PowerHub";
/// 单实例互斥体名（`Local\` 前缀让多用户会话互不影响）。
pub const MUTEX_NAME: &str = r"Local\PowerHub.SingleInstance";
/// 数据目录名：放在 exe 旁边时叫 `data`。
pub const DATA_DIR_NAME: &str = "data";
/// 强制指定数据目录的环境变量。
pub const DATA_DIR_ENV: &str = "POWERHUB_DATA_DIR";
/// 旧版（Python）配置目录名：`%APPDATA%\BatteryGlass`。
pub const LEGACY_DIR_NAME: &str = "BatteryGlass";
/// 日志文件名。
pub const LOG_FILE_NAME: &str = "app.log";
/// 从旧目录只复制这两份文件（日志不搬）。
pub const LEGACY_FILES: [&str; 2] = ["preferences.json", "devices.json"];
/// GitHub 仓库主页（关于页「GitHub仓库」显示并打开）。
pub const REPO_URL: &str = "https://github.com/Yi-One1/PowerHub";
/// GitHub Issues 页面（关于页「问题反馈」按钮打开）。
pub const ISSUES_URL: &str = "https://github.com/Yi-One1/PowerHub/issues";

/// 软件显示名：`电量中枢PowerHub`（不留空格）。
#[must_use]
pub fn full_name() -> String {
    String::from(APP_DISPLAY_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_name_joins_both_names_without_space() {
        assert_eq!(full_name(), "电量中枢PowerHub");
        assert_eq!(APP_DISPLAY_NAME, "电量中枢PowerHub");
        assert_eq!(APP_USER_MODEL_ID, "cn.yi-one1.powerhub");
    }

    /// 互斥体必须带 `Local\` 前缀，否则多用户会话会互踢。
    #[test]
    fn mutex_is_session_local() {
        assert!(MUTEX_NAME.starts_with(r"Local\"));
    }

    /// 旧目录名是用户既有数据的唯一入口，改一个字就等于丢配置。
    #[test]
    fn legacy_constants_are_stable() {
        assert_eq!(LEGACY_DIR_NAME, "BatteryGlass");
        assert_eq!(LEGACY_FILES, ["preferences.json", "devices.json"]);
    }

    /// 关于页的两个外链是固定地址，不接受任意 URL。
    #[test]
    fn product_urls_point_at_the_repository_and_its_issues() {
        assert_eq!(REPO_URL, "https://github.com/Yi-One1/PowerHub");
        assert_eq!(ISSUES_URL, "https://github.com/Yi-One1/PowerHub/issues");
    }
}

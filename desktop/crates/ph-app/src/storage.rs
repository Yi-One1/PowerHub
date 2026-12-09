//! 数据目录准备：解析 → 设为进程级 → 复制旧数据。
//!
//! 与 Python 版 ``app/core/paths.py`` 的启动引导对齐：
//! 环境变量 → 手选指针 → exe 旁边的 `data`；都写不进去时退回旧目录
//! `%APPDATA%\BatteryGlass`，保证软件至少能启动。
//! 「写不进去就弹窗选目录」留到 G4（那时才有设置页与交互）。

use std::path::PathBuf;

use ph_core::paths;

/// 启动准备的结果。
pub struct Prepared {
    /// 本次运行的数据目录。
    pub dir: PathBuf,
    /// 从旧目录实际复制过来的文件名（只补缺，不覆盖）。
    pub copied: Vec<String>,
}

/// 解析并设定本次运行的数据目录，然后复制旧数据。
pub fn prepare() -> Prepared {
    let dir = match paths::resolve_data_dir() {
        Ok(dir) => dir,
        Err(failed) => {
            // 默认位置写不进去：退回旧目录；旧目录也不行就硬着头皮用默认位置
            // （日志会静默失败，但软件还能跑，比直接退不出来强）。
            let legacy = paths::legacy_data_dir_for_current();
            if paths::is_writable(&legacy) {
                legacy
            } else {
                failed.path
            }
        }
    };
    paths::set_current(&dir);
    let copied = paths::migrate_legacy(&dir);
    Prepared { dir, copied }
}

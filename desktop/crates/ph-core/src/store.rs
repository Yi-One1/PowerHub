//! 落盘小工具：原子写（先写 `.json.tmp` 再改名）。

use std::path::Path;

/// 原子写文本文件：目录建不出来、写不进去或改名失败都返回 `false`。
///
/// 改名失败时顺手删掉临时文件，避免留下误导人的半截文件。
pub(crate) fn write_atomic(path: &Path, text: &str) -> bool {
    let Some(dir) = path.parent() else {
        return false;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, text).is_err() {
        return false;
    }
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_leaves_no_tmp_file() {
        let dir = std::env::temp_dir().join(format!(
            "ph-store-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let path = dir.join("devices.json");
        assert!(write_atomic(&path, "{\"a\":1}"));
        assert_eq!(std::fs::read_to_string(&path).expect("文件可读"), "{\"a\":1}");
        assert!(!path.with_extension("json.tmp").exists(), "不得残留 .tmp");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

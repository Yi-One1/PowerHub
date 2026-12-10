//! 数据目录：默认跟着程序走，旧数据只复制不移动。
//!
//! 规则与 Python 版一致：
//!
//! * **打包后**：`<exe 所在目录>\data\`；
//! * **源码运行**：`<仓库根>\data\`（cargo 产物在 `desktop\target\...` 下，
//!   构建时已由 `build.rs` 把仓库根写进 `PH_DEV_ROOT`）；
//! * 环境变量 `POWERHUB_DATA_DIR` 可强制指定（测试、排查用）；
//! * exe 旁边写不进去时，退回 `%APPDATA%\BatteryGlass`，保证软件还能启动；
//! * 首次启动把旧目录的 `preferences.json` / `devices.json` **复制**过来，
//!   只补缺、不覆盖，旧文件原样保留（可回退）。
//!
//! 本模块不写日志、不弹窗，失败只返回 [`DataDirUnavailable`] 或空结果，
//! 由启动流程决定怎么提示。

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use crate::{DATA_DIR_ENV, DATA_DIR_NAME, LEGACY_DIR_NAME, LEGACY_FILES};

/// 候选目录全都写不进去。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDirUnavailable {
    /// 最后尝试的目录（提示用户时用）。
    pub path: PathBuf,
}

impl core::fmt::Display for DataDirUnavailable {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "数据目录不可写：{}", self.path.display())
    }
}

impl std::error::Error for DataDirUnavailable {}

/// 构建时写进编译产物的仓库根（见 `build.rs`）。
#[must_use]
pub fn dev_root() -> PathBuf {
    PathBuf::from(env!("PH_DEV_ROOT"))
}

/// 当前 exe 的路径；取不到时退回当前目录。
#[must_use]
pub fn exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."))
}

/// 默认数据目录：源码运行跟仓库根，打包后跟 exe。
///
/// `exe` 与 `dev_root` 都显式传入，测试因此不依赖真实机器布局。
#[must_use]
pub fn default_data_dir(exe: &Path, dev_root: &Path) -> PathBuf {
    if is_under_dev_target(exe, dev_root) {
        return dev_root.join(DATA_DIR_NAME);
    }
    exe.parent()
        .unwrap_or_else(|| Path::new("."))
        .join(DATA_DIR_NAME)
}

/// 按当前进程的真实 exe 算默认数据目录。
#[must_use]
pub fn default_data_dir_for_current() -> PathBuf {
    default_data_dir(&exe_path(), &dev_root())
}

/// exe 是否位于 cargo 的 `desktop\target\` 下（即"源码运行"）。
#[must_use]
pub fn is_under_dev_target(exe: &Path, dev_root: &Path) -> bool {
    comparable(exe).starts_with(comparable(&dev_root.join("desktop").join("target")))
}

/// 旧版（Python）数据目录：`%APPDATA%\BatteryGlass`。
///
/// `appdata` 由调用方传入，测试不读真实环境变量。
#[must_use]
pub fn legacy_data_dir(appdata: Option<&OsStr>) -> PathBuf {
    match appdata {
        Some(base) => PathBuf::from(base).join(LEGACY_DIR_NAME),
        None => PathBuf::from(".").join(LEGACY_DIR_NAME),
    }
}

/// 按当前进程环境算旧数据目录。
#[must_use]
pub fn legacy_data_dir_for_current() -> PathBuf {
    legacy_data_dir(std::env::var_os("APPDATA").as_deref())
}

/// 「用户手选目录」指针文件：只在默认位置写不进去时才产生。
#[must_use]
pub fn pointer_file() -> PathBuf {
    legacy_data_dir_for_current().join("data_dir.txt")
}

/// 目录能否写入：建得出来，且探针文件写得进去。
///
/// 探针文件名带进程号，两个进程同时探测也不会互删。
#[must_use]
pub fn is_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".ph-write-probe-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// 读指针文件；不存在、读不出或内容为空都返回 `None`。
#[must_use]
pub fn read_pointer(path: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(path).ok()?;
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(PathBuf::from(text))
    }
}

/// 写指针文件；写不进去返回 `false`（下次启动再问一次，不致命）。
#[must_use]
pub fn write_pointer(path: &Path, target: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    std::fs::write(path, target.display().to_string()).is_ok()
}

/// 删除指针文件，回到默认数据目录；不存在也算成功。
#[must_use]
pub fn clear_pointer(path: &Path) -> bool {
    match std::fs::remove_file(path) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(_) => false,
    }
}

/// 当前是否使用外部覆盖目录。
#[must_use]
pub fn has_override() -> bool {
    read_pointer(&pointer_file()).is_some()
}

/// 按顺序挑第一个可写的候选目录。
///
/// # Errors
///
/// 所有候选都写不进去时返回 [`DataDirUnavailable`]，`path` 是最后一个候选。
pub fn pick_data_dir(candidates: &[PathBuf]) -> Result<PathBuf, DataDirUnavailable> {
    for candidate in candidates {
        if is_writable(candidate) {
            return Ok(candidate.clone());
        }
    }
    Err(DataDirUnavailable {
        path: candidates
            .last()
            .cloned()
            .unwrap_or_else(default_data_dir_for_current),
    })
}

/// 启动时解析数据目录：环境变量 → 手选指针 → 默认位置。
///
/// # Errors
///
/// 三个位置都写不进去时返回 [`DataDirUnavailable`]。
pub fn resolve_data_dir() -> Result<PathBuf, DataDirUnavailable> {
    let mut candidates = Vec::new();
    if let Some(env) = std::env::var_os(DATA_DIR_ENV) {
        if !env.is_empty() {
            candidates.push(PathBuf::from(env));
        }
    }
    if let Some(pointer) = read_pointer(&pointer_file()) {
        candidates.push(pointer);
    }
    candidates.push(default_data_dir_for_current());
    pick_data_dir(&candidates)
}

/// 把旧目录的数据**复制**到新目录：只补缺、不覆盖，失败项直接跳过。
///
/// 返回实际复制过去的文件名，便于写日志。
#[must_use]
pub fn migrate_legacy_files(legacy: &Path, target: &Path, names: &[&str]) -> Vec<String> {
    if comparable(legacy) == comparable(target) {
        return Vec::new();
    }
    let mut copied = Vec::new();
    for name in names {
        let source = legacy.join(name);
        let destination = target.join(name);
        if destination.exists() || !source.is_file() {
            continue;
        }
        if std::fs::create_dir_all(target).is_err() {
            return copied;
        }
        if std::fs::copy(&source, &destination).is_ok() {
            copied.push((*name).to_string());
        }
    }
    copied
}

/// 按当前环境把旧数据复制进 `target`。
#[must_use]
pub fn migrate_legacy(target: &Path) -> Vec<String> {
    migrate_legacy_files(&legacy_data_dir_for_current(), target, &LEGACY_FILES)
}

/// 进程级「当前数据目录」。
static CURRENT: OnceLock<RwLock<Option<PathBuf>>> = OnceLock::new();

fn slot() -> &'static RwLock<Option<PathBuf>> {
    CURRENT.get_or_init(|| RwLock::new(None))
}

/// 取本次运行的数据目录；尚未设置时按默认规则现算（不落盘）。
#[must_use]
pub fn current() -> PathBuf {
    let guard = slot().read().unwrap_or_else(|e| e.into_inner());
    guard
        .clone()
        .unwrap_or_else(default_data_dir_for_current)
}

/// 设定本次运行的数据目录（启动流程调用一次）。
pub fn set_current(dir: &Path) {
    let mut guard = slot().write().unwrap_or_else(|e| e.into_inner());
    *guard = Some(dir.to_path_buf());
}

/// 路径的可比较形态：存在就 canonicalize，不存在就原样返回。
fn comparable(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 每个用例独占一个临时目录，避免并行测试互踩。
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let dir = std::env::temp_dir().join(format!(
                "ph-paths-{tag}-{}-{nanos}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).expect("建临时目录");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// 源码运行（exe 在 desktop\target 下）时数据落仓库根，与 Python 版一致。
    #[test]
    fn dev_build_puts_data_at_repo_root() {
        let root = TempDir::new("dev-root");
        let exe = root
            .path()
            .join("desktop")
            .join("target")
            .join("x86_64-pc-windows-msvc")
            .join("debug")
            .join("powerhub.exe");
        assert_eq!(
            default_data_dir(&exe, root.path()),
            root.path().join(DATA_DIR_NAME)
        );
    }

    /// 打包后数据跟着 exe：便携版=exe 旁，安装版=安装目录。
    #[test]
    fn packaged_build_puts_data_beside_exe() {
        let root = TempDir::new("packaged");
        let exe = root.path().join("PowerHub").join("powerhub.exe");
        assert_eq!(
            default_data_dir(&exe, root.path()),
            root.path().join("PowerHub").join(DATA_DIR_NAME)
        );
    }

    /// 普通目录（不在 target 下）不得被误判成源码运行。
    #[test]
    fn exe_outside_target_is_treated_as_packaged() {
        let root = TempDir::new("outside");
        let exe = root.path().join("desktop").join("my-target").join("a.exe");
        assert!(!is_under_dev_target(&exe, root.path()));
    }

    /// 指针文件读写的往返；空文件当作没有指针。
    #[test]
    fn pointer_roundtrip_and_empty_file() {
        let dir = TempDir::new("pointer");
        let file = dir.path().join("data_dir.txt");
        assert_eq!(read_pointer(&file), None);
        std::fs::write(&file, "   ").expect("写空指针");
        assert_eq!(read_pointer(&file), None);

        let target = dir.path().join("chosen");
        assert!(write_pointer(&file, &target));
        assert_eq!(read_pointer(&file), Some(target.clone()));
        assert!(clear_pointer(&file));
        assert_eq!(read_pointer(&file), None);
        assert!(clear_pointer(&file), "重复删除也必须成功");
    }

    /// 候选按顺序取第一个可写的。
    #[test]
    fn pick_takes_first_writable_candidate() {
        let dir = TempDir::new("pick");
        let first = dir.path().join("first");
        let second = dir.path().join("second");
        let picked = pick_data_dir(&[first.clone(), second.clone()]).expect("必须挑得出来");
        assert_eq!(picked, first);
        assert!(first.is_dir(), "候选目录必须被建出来");
    }

    /// 全都写不进去时报错，错误里带最后一个候选。
    #[test]
    fn pick_reports_last_candidate_when_none_writable() {
        let dir = TempDir::new("blocked");
        // 用「文件路径下的子目录」制造必然失败：文件不能当目录。
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"x").expect("写阻塞文件");
        let bad = blocker.join("sub");
        let err = pick_data_dir(std::slice::from_ref(&bad)).expect_err("必须失败");
        assert_eq!(err.path, bad);
        assert!(err.to_string().contains("数据目录不可写"));
    }

    /// 可写探测要建目录并清掉探针，不能留下垃圾。
    #[test]
    fn writable_probe_cleans_up() {
        let dir = TempDir::new("probe").path().join("nested");
        assert!(is_writable(&dir));
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .expect("可读")
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert!(leftovers.is_empty(), "探针必须被清掉：{leftovers:?}");
    }

    /// 旧数据只补缺、不覆盖，且只搬约定的两份文件。
    #[test]
    fn migration_copies_missing_files_only() {
        let legacy = TempDir::new("legacy");
        let target = TempDir::new("target");
        std::fs::write(legacy.path().join("preferences.json"), "old").expect("写偏好");
        std::fs::write(legacy.path().join("devices.json"), "old-devices").expect("写设备");
        std::fs::write(legacy.path().join("app.log"), "log").expect("写日志");
        std::fs::write(target.path().join("preferences.json"), "new").expect("写新偏好");

        let copied = migrate_legacy_files(legacy.path(), target.path(), &LEGACY_FILES);
        assert_eq!(copied, vec!["devices.json".to_string()]);
        assert_eq!(
            std::fs::read_to_string(target.path().join("preferences.json")).expect("读偏好"),
            "new",
            "已有文件绝不能被旧数据覆盖"
        );
        assert!(target.path().join("devices.json").is_file());
        assert!(
            !target.path().join("app.log").exists(),
            "日志不在迁移清单里"
        );
        assert!(
            legacy.path().join("preferences.json").is_file(),
            "旧文件必须留着，可回退"
        );
    }

    /// 同一个目录（规范化后相同）不复制。
    #[test]
    fn migration_to_same_dir_is_a_no_op() {
        let dir = TempDir::new("same");
        std::fs::write(dir.path().join("preferences.json"), "x").expect("写偏好");
        let copied = migrate_legacy_files(dir.path(), dir.path(), &LEGACY_FILES);
        assert!(copied.is_empty());
    }

    /// 旧目录名固定为 BatteryGlass，不能跟着对外改名漂移。
    #[test]
    fn legacy_dir_name_is_batteryglass() {
        let base = std::ffi::OsString::from(r"C:\Users\me\AppData\Roaming");
        assert_eq!(
            legacy_data_dir(Some(base.as_os_str())),
            PathBuf::from(r"C:\Users\me\AppData\Roaming\BatteryGlass")
        );
    }
}

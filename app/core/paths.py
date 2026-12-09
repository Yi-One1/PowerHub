"""路径与运行环境：区分源码运行 / PyInstaller 打包运行，并决定「数据住哪」。

数据位置规则（v1.10.0 起）：

- **打包后**：``<exe 所在目录>\\data\\`` —— 便携版就是 exe 旁边，安装版就是安装目录里；
- **源码运行**：``<项目根>\\data\\``（已进 .gitignore），不污染仓库；
- 环境变量 ``POWERHUB_DATA_DIR`` 可强制指定（测试、排查用）；
- exe 所在位置**写不进去**时（只读 U 盘、受保护目录），启动时弹窗让用户选一个可写目录，
  选择记在 ``%APPDATA%\\BatteryGlass\\data_dir.txt``，下次沿用；
- 老的 ``%APPDATA%\\BatteryGlass`` 里的 ``preferences.json`` / ``devices.json``
  在首次启动时**复制**（不是移动）到新位置，旧文件原样留着，新版出问题还能回退。
"""
from __future__ import annotations

import os
import shutil
import sys
from pathlib import Path
from typing import Callable, Optional

# APP_NAME 是历史配置目录名（%APPDATA%\BatteryGlass），保持原样以免丢失用户
# 已有的设备清单与偏好；对外展示名请使用 APP_DISPLAY_NAME / APP_EN_NAME。
APP_NAME = "BatteryGlass"
APP_DISPLAY_NAME = "电量中枢"
APP_EN_NAME = "PowerHub"
# 版本号：跟随每次功能/修复/协议变更递增，并作为打包产物文件名的一部分
# （电量中枢PowerHub_v1.4.0_Portable.exe）。语义：修 bug +1 末位，加功能 +1 中位，不兼容 +1 首位。
APP_VERSION = "1.10.1"

# 数据目录（偏好 / 设备清单 / 日志）在 exe 旁边的名字
DATA_DIR_NAME = "data"
# 强制指定数据目录的环境变量（测试与排查用）
DATA_DIR_ENV = "POWERHUB_DATA_DIR"
# 从旧位置搬过来的文件：只搬这两份，日志不搬
LEGACY_FILES = ("preferences.json", "devices.json")


class DataDirUnavailable(RuntimeError):
    """默认数据目录写不进去，需要让用户另选一个。"""

    def __init__(self, path: Path) -> None:
        super().__init__(f"数据目录不可写：{path}")
        self.path = Path(path)


def is_frozen() -> bool:
    return bool(getattr(sys, "frozen", False))


def resource_root() -> Path:
    """只读资源根目录（打包后位于 _MEIPASS）。"""
    if is_frozen():
        return Path(getattr(sys, "_MEIPASS"))
    return Path(__file__).resolve().parents[1]


def project_root() -> Path:
    if is_frozen():
        return Path(sys.executable).resolve().parent
    return Path(__file__).resolve().parents[2]


def bundled_config_dir() -> Path:
    return resource_root() / "config"


# -- 数据位置 ---------------------------------------------------------------


def _appdata_root() -> Path:
    return Path(os.environ.get("APPDATA") or os.path.expanduser("~"))


def legacy_data_dir() -> Path:
    """v1.9.2 及以前固定使用的目录（旧数据与「手选目录」的指针都放这里）。"""
    return _appdata_root() / APP_NAME


def default_data_dir() -> Path:
    """默认数据目录：打包后跟着 exe，源码运行跟着项目。"""
    if is_frozen():
        return Path(sys.executable).resolve().parent / DATA_DIR_NAME
    return project_root() / DATA_DIR_NAME


def pointer_file() -> Path:
    """记住「用户手选的目录」。只在默认位置写不进去时才会产生。"""
    return legacy_data_dir() / "data_dir.txt"


def is_writable(path: Path) -> bool:
    """能不能在这个目录里建文件（不存在就先建，建完用探针文件试写一次）。"""
    path = Path(path)
    try:
        path.mkdir(parents=True, exist_ok=True)
        probe = path / ".write-probe"
        probe.write_text("ok", encoding="utf-8")
        probe.unlink(missing_ok=True)
        return True
    except OSError:
        return False


def read_pointer() -> Optional[Path]:
    """读「手选目录」指针；文件不存在或内容为空时返回 None。"""
    try:
        raw = pointer_file().read_text(encoding="utf-8").strip()
    except OSError:
        return None
    return Path(raw) if raw else None


def write_pointer(path: Path) -> bool:
    """写下「手选目录」指针。写不进去也不致命（下次启动再问一次）。"""
    try:
        target = pointer_file()
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(str(Path(path)), encoding="utf-8")
        return True
    except OSError:
        return False


def clear_pointer() -> None:
    try:
        pointer_file().unlink(missing_ok=True)
    except OSError:
        pass


_data_dir: Optional[Path] = None


def set_data_dir(path: Optional[Path]) -> None:
    """直接指定（或清空）本次运行的数据目录；测试与排查用。"""
    global _data_dir
    _data_dir = Path(path) if path is not None else None


def resolve_data_dir(preferred: Optional[Path] = None) -> Path:
    """按「环境变量 → 手选目录 → 默认位置」解析出可写的数据目录。

    都写不进去时抛 ``DataDirUnavailable``，由启动流程弹窗让用户另选。
    """
    candidates: list[Path] = []
    env = os.environ.get(DATA_DIR_ENV)
    if env:
        candidates.append(Path(env))
    if preferred is not None:
        candidates.append(Path(preferred))
    pointer = read_pointer()
    if pointer is not None:
        candidates.append(pointer)
    candidates.append(default_data_dir())

    for candidate in candidates:
        if is_writable(candidate):
            set_data_dir(candidate)
            return candidate
    raise DataDirUnavailable(candidates[-1] if candidates else default_data_dir())


def user_data_dir() -> Path:
    """本次运行的数据目录（解析过就直接用缓存）。"""
    if _data_dir is not None:
        return _data_dir
    return resolve_data_dir()


def ensure_data_dir(
    ask_directory: Callable[[str], Optional[Path]],
    warn: Callable[[str], None] = lambda message: None,
) -> Optional[Path]:
    """启动时的数据目录引导：默认不行就反复问，问到可写为止。

    ``ask_directory(原因)`` 返回用户选的目录，返回 None 表示放弃。
    放弃后如果旧的 ``%APPDATA%\\BatteryGlass`` 还能写，就退回去——**不能因为选不出目录就用不了**。
    """
    try:
        return resolve_data_dir()
    except DataDirUnavailable as exc:
        reason = str(exc.path)

    while True:
        chosen = ask_directory(reason)
        if chosen is None:
            break
        if is_writable(chosen):
            write_pointer(chosen)
            set_data_dir(chosen)
            return chosen
        warn(f"{chosen} 也写不进去，换一个吧")

    fallback = legacy_data_dir()
    if is_writable(fallback):
        warn(f"未选择新目录，数据继续放在 {fallback}")
        clear_pointer()
        set_data_dir(fallback)
        return fallback
    return None


def migrate_legacy(target: Path) -> list[str]:
    """把旧位置的数据**复制**到新位置：只补缺、不覆盖、失败不致命。

    返回实际复制过去的文件名，便于写日志。
    """
    target = Path(target)
    legacy = legacy_data_dir()
    try:
        if target.resolve() == legacy.resolve():
            return []
    except OSError:
        pass

    copied: list[str] = []
    for name in LEGACY_FILES:
        source = legacy / name
        destination = target / name
        if destination.exists() or not source.is_file():
            continue
        try:
            shutil.copy2(source, destination)
            copied.append(name)
        except OSError:
            continue
    return copied


def log_path() -> Path:
    return user_data_dir() / "app.log"


def executable_command() -> list[str]:
    """返回可用于开机自启的启动命令。"""
    if is_frozen():
        return [str(Path(sys.executable).resolve())]
    python = Path(sys.executable)
    pythonw = python.with_name("pythonw.exe")
    exe = pythonw if pythonw.exists() else python
    entry = project_root() / "main.py"
    return [str(exe), str(entry)]

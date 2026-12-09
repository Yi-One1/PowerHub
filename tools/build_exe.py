"""打包：一次产出两件产物 —— Setup（安装版）+ Portable（免安装单文件）。

产物命名 = 中文名 + 英文名 + ``_v版本号`` + ``_后缀``：

    dist/电量中枢PowerHub_v1.9.2_Portable.exe   双击即用，不写注册表
    dist/电量中枢PowerHub_v1.9.2_Setup.exe      安装程序：开始菜单快捷方式 + 「应用和功能」卸载项

版本号只来自 ``app/core/paths.py`` 的 ``APP_VERSION``，本文件里不出现任何版本字面量
（``tests/test_version_source.py`` 会用 AST 扫一遍，模块 docstring 举例除外）。

    python tools/build_exe.py                  # 两份都打（发版用这个）
    python tools/build_exe.py --portable-only  # 只打免安装单文件（改代码时够用）
    python tools/build_exe.py --setup-only     # 只打安装程序
    python tools/build_exe.py --keep-build     # 保留 build/ 中间目录（排查打包问题时用）

Setup 由 Inno Setup 编译，模板见 ``tools/installer.iss``；模板里不写死任何版本号或应用名，
全部通过 ``/D`` 传入。ISCC.exe 依次在 ``ISCC_PATH`` 环境变量、用户级与全局安装目录里找。

注意：安装版内置的是目录版（``--onedir``），冷启动比单文件快 1~3 秒，
且装到 ``%LOCALAPPDATA%\\Programs\\PowerHub``，不需要管理员权限。
"""
from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from app.core.paths import APP_DISPLAY_NAME, APP_EN_NAME, APP_VERSION  # noqa: E402

SUFFIX_PORTABLE = "Portable"
SUFFIX_SETUP = "Setup"

# PyInstaller 以纯 ASCII 名构建（规避非 ASCII 路径在部分工具链上的编码问题），
# 打完再重命名成「中文名英文名_v版本_后缀」。
BUILD_NAME = f"{APP_EN_NAME}_v{APP_VERSION}"
PORTABLE_STEM = f"{APP_DISPLAY_NAME}{APP_EN_NAME}_v{APP_VERSION}_{SUFFIX_PORTABLE}"
SETUP_STEM = f"{APP_DISPLAY_NAME}{APP_EN_NAME}_v{APP_VERSION}_{SUFFIX_SETUP}"
# 安装到本地目录后的主程序名（快捷方式、卸载项都指向它）
INSTALLED_EXE_NAME = f"{APP_DISPLAY_NAME}{APP_EN_NAME}.exe"

ICON = ROOT / "app" / "assets" / "app.ico"
ISS_TEMPLATE = ROOT / "tools" / "installer.iss"
LICENSE_FILE = ROOT / "LICENSE"


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=f"打包{APP_DISPLAY_NAME}（v{APP_VERSION}）：Setup + Portable 两份"
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--portable-only", action="store_true", help="只打免安装单文件（跳过安装程序）"
    )
    mode.add_argument(
        "--setup-only", action="store_true", help="只打安装程序（跳过免安装单文件）"
    )
    parser.add_argument("--keep-build", action="store_true", help="保留 build 中间目录")
    return parser.parse_args(argv)


def iscc_candidates() -> list[Path]:
    """ISCC.exe 的可能位置，按优先级排列（只用文件存在性判断，不碰注册表）。"""
    found: list[Path] = []
    env = os.environ.get("ISCC_PATH")
    if env:
        found.append(Path(env))

    roots = [os.environ.get("LOCALAPPDATA"), os.environ.get("ProgramFiles(x86)"), os.environ.get("ProgramFiles")]
    for root in roots:
        if not root:
            continue
        base = Path(root)
        # 用户级安装：%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe
        found.extend(sorted((base / "Programs").glob("Inno Setup */ISCC.exe"), reverse=True))
        # 全局安装：C:\Program Files (x86)\Inno Setup 6\ISCC.exe
        found.extend(sorted(base.glob("Inno Setup */ISCC.exe"), reverse=True))
    return found


def find_iscc(candidates: list[Path] | None = None) -> Path:
    for path in iscc_candidates() if candidates is None else candidates:
        if Path(path).is_file():
            return Path(path)
    raise SystemExit(
        "× 没找到 Inno Setup 的编译器 ISCC.exe，无法生成安装版。\n"
        "  两种办法：① 只打免安装版（--portable-only）；\n"
        "           ② 装 Inno Setup 6（https://jrsoftware.org/isdl.php），"
        "或用 ISCC_PATH 环境变量指向已有的 ISCC.exe。"
    )


def _remove(path: Path) -> None:
    if path.is_dir():
        shutil.rmtree(path, ignore_errors=True)
    elif path.exists():
        path.unlink(missing_ok=True)


def _pyinstaller_command(name: str, *, onefile: bool, distpath: Path) -> list[str]:
    add_data = f"{ROOT / 'app' / 'config'}{os.pathsep}config"
    command = [
        sys.executable,
        "-m",
        "PyInstaller",
        str(ROOT / "main.py"),
        "--noconfirm",
        "--clean",
        "--windowed",
        "--name",
        name,
        "--icon",
        str(ICON),
        "--add-data",
        add_data,
        "--collect-submodules",
        "app",
        "--distpath",
        str(distpath),
        "--workpath",
        str(ROOT / "build" / "work"),
        "--specpath",
        str(ROOT / "build"),
    ]
    command.append("--onefile" if onefile else "--onedir")
    return command


def _run(command: list[str], label: str) -> None:
    print(f"· {label}：", " ".join(command))
    result = subprocess.run(command, cwd=ROOT)
    if result.returncode != 0:
        raise SystemExit(f"× {label} 失败（退出码 {result.returncode}），请检查上面的输出")


def build_portable(dist: Path) -> Path:
    """免安装单文件：PyInstaller --onefile → dist/中文名英文名_v版本_Portable.exe"""
    ascii_target = dist / f"{BUILD_NAME}.exe"
    final_target = dist / f"{PORTABLE_STEM}.exe"
    for stale in (ascii_target, final_target):
        if stale.exists():
            print("· 重建同版本产物：", stale.name)
            _remove(stale)

    _run(_pyinstaller_command(BUILD_NAME, onefile=True, distpath=dist), "打包免安装单文件")
    ascii_target.rename(final_target)
    print(f"· 已重命名：{ascii_target.name} → {final_target.name}")
    return final_target


def build_appdir() -> Path:
    """安装版的内层：目录版，成果放在 build/appdir（中间目录，不进 dist）"""
    appdir_root = ROOT / "build" / "appdir"
    shutil.rmtree(appdir_root, ignore_errors=True)
    appdir_root.mkdir(parents=True, exist_ok=True)

    _run(_pyinstaller_command(BUILD_NAME, onefile=False, distpath=appdir_root), "打包安装版内层目录")
    appdir = appdir_root / BUILD_NAME
    built_exe = appdir / f"{BUILD_NAME}.exe"
    if not built_exe.exists():
        raise SystemExit(f"× 目录版里没有主程序：{built_exe}")
    # 装到用户机器上之后 exe 用中文名，快捷方式与卸载项都指向它
    installed_exe = appdir / INSTALLED_EXE_NAME
    built_exe.rename(installed_exe)
    print(f"· 主程序改名：{built_exe.name} → {installed_exe.name}")
    return appdir


def _iscc_argv(
    iscc: Path,
    *,
    iss: Path,
    source_dir: Path,
    output_dir: Path,
    output_base: str,
) -> list[str]:
    """ISCC 命令行。纯函数，便于测试：版本与名称必须全部来自常量。"""
    return [
        str(iscc),
        f"/DAppVersion={APP_VERSION}",
        f"/DAppDisplayName={APP_DISPLAY_NAME}",
        f"/DAppEnglishName={APP_EN_NAME}",
        f"/DAppExeName={INSTALLED_EXE_NAME}",
        f"/DSourceDir={source_dir}",
        f"/DOutputDir={output_dir}",
        f"/DOutputBaseFilename={output_base}",
        f"/DLicenseFile={LICENSE_FILE}",
        f"/DSetupIconFile={ICON}",
        str(iss),
    ]


def build_setup(appdir: Path, dist: Path) -> Path:
    """安装程序：Inno Setup 编译 → dist/中文名英文名_v版本_Setup.exe"""
    iscc = find_iscc()
    # 先让 ISCC 用 ASCII 产物名，编完再重命名成中文名（同 PyInstaller 的处理方式）
    ascii_stem = f"{APP_EN_NAME}_v{APP_VERSION}_{SUFFIX_SETUP}"
    ascii_target = dist / f"{ascii_stem}.exe"
    final_target = dist / f"{SETUP_STEM}.exe"
    for stale in (ascii_target, final_target):
        if stale.exists():
            print("· 重建同版本产物：", stale.name)
            _remove(stale)

    argv = _iscc_argv(
        iscc, iss=ISS_TEMPLATE, source_dir=appdir, output_dir=dist, output_base=ascii_stem
    )
    _run(argv, "编译安装程序")
    if not ascii_target.exists():
        raise SystemExit(f"× ISCC 报成功但没看到产物：{ascii_target}")
    ascii_target.rename(final_target)
    print(f"· 已重命名：{ascii_target.name} → {final_target.name}")
    return final_target


def _describe(path: Path) -> str:
    return f"{path.name}（{path.stat().st_size / 1024 / 1024:.1f} MiB）"


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)

    if not ICON.exists():
        print("· 未发现图标，先生成 app.ico")
        subprocess.run([sys.executable, str(ROOT / "tools" / "make_icon.py")], check=True)

    dist = ROOT / "dist"
    dist.mkdir(parents=True, exist_ok=True)

    print(f"· 版本：{APP_DISPLAY_NAME} {APP_EN_NAME} v{APP_VERSION}")
    artifacts: list[Path] = []
    if not args.setup_only:
        artifacts.append(build_portable(dist))
    if not args.portable_only:
        artifacts.append(build_setup(build_appdir(), dist))

    if not args.keep_build:
        # 中间目录只是缓存：删不掉也要把结果说完，不能因为清理失败就当成打包失败
        try:
            shutil.rmtree(ROOT / "build", ignore_errors=True)
        except Exception as exc:  # noqa: BLE001
            print(f"· build/ 没清干净（不影响产物，可手动删）：{exc}")

    print("\n✓ 完成，本次产物：")
    for artifact in artifacts:
        print("   ", _describe(artifact))
    kept = sorted(p.name for p in dist.iterdir() if p.name not in {a.name for a in artifacts})
    if kept:
        print("  同目录下的历史产物（未删除）：" + "、".join(kept))
    print("  首次运行若被 Windows Defender / SmartScreen 拦截，选择「仍要运行」即可。")
    return 0


if __name__ == "__main__":
    sys.exit(main())

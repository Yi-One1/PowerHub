"""打包脚本与安装程序模板的规则守卫（G2：一次出 Setup + Portable 两份）。

为什么不用「真跑一次打包」来测：一次打包 40 秒起步、还要 PyInstaller + Inno Setup 两套工具链，
放进单元测试会让每次 `pytest` 都变成几分钟。所以这里只钉**规则**——
产物名怎么拼、参数怎么传、模板里有没有写死版本；真正的打包验证放在交付说明里手工做一次。

守五件事：
1. 两份产物名都等于「中文名英文名_v版本_后缀」，后缀是 `_Portable` / `_Setup`；
2. 默认（不带参数）就是两份都打，不能悄悄只打一份；
3. `--portable-only` 与 `--setup-only` 互斥，同给要报错而不是随便选一个；
4. 传给 Inno Setup 的 `/D` 参数里，版本号来自常量而不是写死；
5. `tools/installer.iss` 里不许出现版本字面量，关键指令必须用 `{#}` 占位符。
"""
from __future__ import annotations

import re
from pathlib import Path

import pytest

from app.core.paths import APP_DISPLAY_NAME, APP_EN_NAME, APP_VERSION
from tools import build_exe

# 三段的版本字面量（1.9.2 这种）；不匹配 10.0、x64 这类两段写法
VERSION_LITERAL = re.compile(r"\d+\.\d+\.\d+")
NAMING_RULE = re.compile(
    rf"^{re.escape(APP_DISPLAY_NAME)}{re.escape(APP_EN_NAME)}_v\d+\.\d+\.\d+_(Portable|Setup)$"
)


def _iss_text() -> str:
    # 模板可能带 BOM，utf-8-sig 两种都能读
    return build_exe.ISS_TEMPLATE.read_text(encoding="utf-8-sig")


def test_two_artifacts_follow_naming_rule():
    """产物名 = 中文名英文名_v版本_后缀，两份各自带 Portable / Setup。"""
    assert NAMING_RULE.match(build_exe.PORTABLE_STEM), build_exe.PORTABLE_STEM
    assert NAMING_RULE.match(build_exe.SETUP_STEM), build_exe.SETUP_STEM
    assert build_exe.PORTABLE_STEM.endswith("_Portable")
    assert build_exe.SETUP_STEM.endswith("_Setup")
    assert build_exe.PORTABLE_STEM != build_exe.SETUP_STEM


def test_installed_exe_name_is_chinese():
    """装到用户机器上的主程序用中文名（快捷方式、卸载项都指向它）。"""
    assert build_exe.INSTALLED_EXE_NAME == f"{APP_DISPLAY_NAME}{APP_EN_NAME}.exe"


def test_default_mode_builds_both():
    """不带参数时两份都要打——「始终打包两份」是需求，不是选项。"""
    args = build_exe.parse_args([])
    assert args.portable_only is False
    assert args.setup_only is False


def test_mode_flags_are_mutually_exclusive():
    """两个 only 同时给必须报错，不能默默只打一份。"""
    with pytest.raises(SystemExit):
        build_exe.parse_args(["--portable-only", "--setup-only"])


def test_iscc_argv_takes_version_from_constant(monkeypatch):
    """版本号来自 APP_VERSION：换掉常量，命令行必须跟着变。"""
    monkeypatch.setattr(build_exe, "APP_VERSION", "9.9.9")
    argv = build_exe._iscc_argv(
        Path("ISCC.exe"),
        iss=Path("installer.iss"),
        source_dir=Path("appdir"),
        output_dir=Path("dist"),
        output_base="PowerHub_v9.9.9_Setup",
    )
    assert "/DAppVersion=9.9.9" in argv
    assert f"/DAppDisplayName={APP_DISPLAY_NAME}" in argv
    assert f"/DAppExeName={build_exe.INSTALLED_EXE_NAME}" in argv


def test_iscc_argv_passes_paths_and_script():
    """源目录、输出目录、图标、许可证都要传进去，最后一项是模板路径。"""
    argv = build_exe._iscc_argv(
        Path("ISCC.exe"),
        iss=Path("tpl.iss"),
        source_dir=Path("C:/tmp/appdir"),
        output_dir=Path("C:/tmp/dist"),
        output_base="out",
    )
    assert any(arg.startswith("/DSourceDir=") for arg in argv)
    assert any(arg.startswith("/DOutputDir=") for arg in argv)
    assert any(arg.startswith("/DOutputBaseFilename=out") for arg in argv)
    assert any(arg.startswith("/DSetupIconFile=") for arg in argv)
    assert any(arg.startswith("/DLicenseFile=") for arg in argv)
    assert argv[-1] == "tpl.iss"


def test_find_iscc_returns_existing_file(tmp_path):
    fake = tmp_path / "ISCC.exe"
    fake.write_text("", encoding="utf-8")
    assert build_exe.find_iscc([tmp_path / "nope.exe", fake]) == fake


def test_find_iscc_explains_when_missing(tmp_path):
    """找不到编译器时要给「怎么办」，不是抛个看不懂的异常。"""
    with pytest.raises(SystemExit) as excinfo:
        build_exe.find_iscc([tmp_path / "nope.exe"])
    message = str(excinfo.value)
    assert "Inno Setup" in message
    assert "--portable-only" in message


def test_installer_template_has_no_version_literal():
    """模板里不许写版本号——否则改版本要改两处，迟早对不上。"""
    offenders = [
        line.strip()
        for line in _iss_text().splitlines()
        if VERSION_LITERAL.search(line)
    ]
    assert not offenders, f"installer.iss 里出现版本字面量：{offenders}"


def test_installer_template_uses_placeholders():
    """关键指令必须用 {#} 占位符，由 build_exe.py 注入。"""
    text = _iss_text()
    for placeholder in (
        "{#AppVersion}",
        "{#AppDisplayName}",
        "{#AppEnglishName}",
        "{#AppExeName}",
        "{#SourceDir}",
        "{#OutputDir}",
        "{#OutputBaseFilename}",
    ):
        assert placeholder in text, f"模板缺少占位符 {placeholder}"

    # 逐条看「该占位的地方没有写死」：这些指令的等号右边必须是 {#...}
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith(";"):
            continue
        for key in ("AppName=", "AppVersion=", "AppVerName=", "OutputDir=", "OutputBaseFilename="):
            if stripped.startswith(key):
                assert "{#" in stripped, f"模板把 {key} 写死了：{stripped}"


def test_installer_has_stable_app_id():
    """AppId 必须固定：它决定同系列版本互相覆盖升级，跟着版本变会多出卸载项。"""
    app_id = [
        line.strip()
        for line in _iss_text().splitlines()
        if line.strip().startswith("AppId=")
    ]
    assert len(app_id) == 1, f"AppId 应当只出现一次，实际：{app_id}"
    assert re.fullmatch(r"AppId=\{\{[0-9A-F-]{36}\}", app_id[0]), app_id[0]


# --------------------------------------------------------------------------- #
# 安装向导必须是中文（验收问题：装的时候全是英文）
# --------------------------------------------------------------------------- #
LANGUAGE_FILE = build_exe.ISS_TEMPLATE.parent / "languages" / "ChineseSimplified.isl"


def test_installer_declares_chinese_language():
    """模板必须声明简体中文，并且指向随仓库携带的语言包。"""
    text = _iss_text()
    assert "[Languages]" in text
    assert 'Name: "chinesesimp"' in text
    assert 'MessagesFile: "languages\\ChineseSimplified.isl"' in text


def test_chinese_language_file_ships_with_repo():
    """语言包要在仓库里，不能指望本机 Inno Setup 装没装中文。"""
    assert LANGUAGE_FILE.is_file(), f"缺少语言包：{LANGUAGE_FILE}"
    text = LANGUAGE_FILE.read_text(encoding="utf-8-sig")
    for entry in (
        "LanguageName=简体中文",
        "LanguageID=$0804",
        "ButtonNext=",
        "WelcomeLabel1=",
        "LicenseAccepted=",
        "FinishedLabel=",
        "UninstallStatusLabel=",
    ):
        assert entry in text, f"语言包缺少条目：{entry}"


def test_language_file_path_matches_declaration():
    """模板里写的相对路径必须能在磁盘上找到（防目录写错）。"""
    declared = "languages/ChineseSimplified.isl"
    resolved = build_exe.ISS_TEMPLATE.parent / declared
    assert resolved.is_file(), f"模板声明的语言包路径不存在：{resolved}"

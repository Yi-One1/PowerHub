"""数据目录「跟着程序走」（v1.10.0）。

规则：打包后数据放 ``<exe 目录>\\data``（便携版就是 exe 旁边，安装版就是安装目录），
源码运行放 ``<项目根>\\data``；写不进去时让人另选一个，并记住选择；老数据自动复制过来。

不好好测的后果很具体：**用户的设备清单和偏好在升级后"消失"**，或者测试把仓库写脏。
所以这里覆盖五段：默认位置、解析优先级、写不进去时的引导、老数据迁移、界面展示。
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest
from PySide6.QtWidgets import QLabel

from app.core import paths
from app.core.config import DeviceRegistry, SettingsStore
from app.ui.settings import SettingsPane


@pytest.fixture()
def world(tmp_path, monkeypatch):
    """把 APPDATA 与数据目录缓存都换成临时环境，别碰真机。"""
    appdata = tmp_path / "appdata"
    monkeypatch.setenv("APPDATA", str(appdata))
    monkeypatch.setattr(paths, "_data_dir", None)
    monkeypatch.delenv(paths.DATA_DIR_ENV, raising=False)
    return tmp_path


# --------------------------------------------------------------------------- #
# 一、默认位置
# --------------------------------------------------------------------------- #
def test_source_run_puts_data_beside_project(world, monkeypatch):
    monkeypatch.setattr(paths, "is_frozen", lambda: False)
    assert paths.default_data_dir() == paths.project_root() / "data"


def test_frozen_run_puts_data_beside_exe(world, monkeypatch, tmp_path):
    exe_dir = tmp_path / "U盘" / "PowerHub"
    exe_dir.mkdir(parents=True)
    monkeypatch.setattr(paths, "is_frozen", lambda: True)
    monkeypatch.setattr(sys, "executable", str(exe_dir / "电量中枢PowerHub.exe"))

    assert paths.default_data_dir() == exe_dir / "data"


# --------------------------------------------------------------------------- #
# 二、解析优先级：环境变量 > 手选目录 > 默认位置
# --------------------------------------------------------------------------- #
def test_env_override_wins(world, monkeypatch, tmp_path):
    forced = tmp_path / "forced"
    monkeypatch.setenv(paths.DATA_DIR_ENV, str(forced))

    assert paths.resolve_data_dir() == forced
    assert forced.is_dir()


def test_pointer_wins_over_default(world, tmp_path):
    chosen = tmp_path / "my-data"
    paths.write_pointer(chosen)

    assert paths.resolve_data_dir() == chosen


def test_broken_pointer_falls_back_to_default(world, monkeypatch, tmp_path):
    """指针指向一个建不出来的位置（拿文件当目录）时，不能因此起不来。"""
    blocker = tmp_path / "blocker"
    blocker.write_text("not a dir", encoding="utf-8")
    paths.write_pointer(blocker / "data")

    fallback = tmp_path / "fallback"
    monkeypatch.setattr(paths, "default_data_dir", lambda: fallback)
    assert paths.resolve_data_dir() == fallback


def test_everything_unwritable_raises(world, monkeypatch, tmp_path):
    blocker = tmp_path / "blocker"
    blocker.write_text("x", encoding="utf-8")
    monkeypatch.setattr(paths, "default_data_dir", lambda: blocker / "data")

    with pytest.raises(paths.DataDirUnavailable) as excinfo:
        paths.resolve_data_dir()
    assert "data" in str(excinfo.value.path)


def test_is_writable_rejects_file_path(world, tmp_path):
    blocker = tmp_path / "file"
    blocker.write_text("x", encoding="utf-8")

    assert paths.is_writable(tmp_path / "ok") is True
    assert paths.is_writable(blocker) is False


# --------------------------------------------------------------------------- #
# 三、写不进去时的引导：问到可写为止，取消则退回旧目录
# --------------------------------------------------------------------------- #
def test_ensure_does_not_ask_when_default_works(world, monkeypatch, tmp_path):
    monkeypatch.setattr(paths, "default_data_dir", lambda: tmp_path / "fine")
    asked: list[str] = []

    result = paths.ensure_data_dir(lambda reason: asked.append(reason) or None)

    assert result == tmp_path / "fine"
    assert asked == []


def test_ensure_asks_and_remembers_choice(world, monkeypatch, tmp_path):
    blocker = tmp_path / "blocker"
    blocker.write_text("x", encoding="utf-8")
    monkeypatch.setattr(paths, "default_data_dir", lambda: blocker / "data")
    chosen = tmp_path / "chosen"

    result = paths.ensure_data_dir(lambda reason: chosen)

    assert result == chosen
    assert paths.read_pointer() == chosen
    assert paths.user_data_dir() == chosen  # 本次运行立刻生效


def test_ensure_retries_when_chosen_dir_is_also_bad(world, monkeypatch, tmp_path):
    blocker = tmp_path / "blocker"
    blocker.write_text("x", encoding="utf-8")
    monkeypatch.setattr(paths, "default_data_dir", lambda: blocker / "data")
    good = tmp_path / "good"
    answers = iter([blocker, good])
    warnings: list[str] = []

    result = paths.ensure_data_dir(lambda reason: next(answers), warnings.append)

    assert result == good
    assert warnings and "写不进去" in warnings[0]


def test_ensure_cancel_falls_back_to_legacy(world, monkeypatch, tmp_path):
    blocker = tmp_path / "blocker"
    blocker.write_text("x", encoding="utf-8")
    monkeypatch.setattr(paths, "default_data_dir", lambda: blocker / "data")

    result = paths.ensure_data_dir(lambda reason: None)

    assert result == paths.legacy_data_dir()
    assert result.is_dir()


def test_ensure_returns_none_when_nothing_works(world, monkeypatch, tmp_path):
    blocker = tmp_path / "blocker"
    blocker.write_text("x", encoding="utf-8")
    monkeypatch.setattr(paths, "default_data_dir", lambda: blocker / "data")
    monkeypatch.setattr(paths, "legacy_data_dir", lambda: blocker / "legacy")

    assert paths.ensure_data_dir(lambda reason: None) is None


# --------------------------------------------------------------------------- #
# 四、老数据迁移：只补缺、不覆盖、失败不致命
# --------------------------------------------------------------------------- #
def _seed_legacy(payload: dict[str, str]) -> Path:
    legacy = paths.legacy_data_dir()
    legacy.mkdir(parents=True, exist_ok=True)
    for name, text in payload.items():
        (legacy / name).write_text(text, encoding="utf-8")
    return legacy


def test_migrate_copies_missing_files(world, tmp_path):
    legacy = _seed_legacy(
        {"preferences.json": json.dumps({"refresh_seconds": 90}), "devices.json": "{}"}
    )
    target = tmp_path / "data"
    target.mkdir()

    copied = paths.migrate_legacy(target)

    assert sorted(copied) == ["devices.json", "preferences.json"]
    assert json.loads((target / "preferences.json").read_text(encoding="utf-8"))["refresh_seconds"] == 90
    assert (legacy / "preferences.json").exists()  # 老文件保留，能回退


def test_migrate_never_overwrites_newer_files(world, tmp_path):
    _seed_legacy({"preferences.json": "old"})
    target = tmp_path / "data"
    target.mkdir()
    (target / "preferences.json").write_text("new", encoding="utf-8")

    assert paths.migrate_legacy(target) == []
    assert (target / "preferences.json").read_text(encoding="utf-8") == "new"


def test_migrate_is_noop_in_legacy_dir(world):
    legacy = _seed_legacy({"preferences.json": "old"})
    assert paths.migrate_legacy(legacy) == []


def test_migrate_without_legacy_data_is_quiet(world, tmp_path):
    target = tmp_path / "data"
    target.mkdir()
    assert paths.migrate_legacy(target) == []


# --------------------------------------------------------------------------- #
# 五、日志与界面
# --------------------------------------------------------------------------- #
def test_log_lives_in_data_dir(world, tmp_path):
    target = tmp_path / "data"
    target.mkdir()
    paths.set_data_dir(target)

    assert paths.log_path() == target / "app.log"


def test_settings_shows_data_location(qapp, world, tmp_path):
    data_dir = tmp_path / "data"
    data_dir.mkdir()
    paths.set_data_dir(data_dir)
    registry = DeviceRegistry(user_dir=data_dir)
    store = SettingsStore(registry, path=data_dir / "preferences.json")

    pane = SettingsPane(registry, store)

    texts = [label.text() for label in pane.findChildren(QLabel)]
    assert any("数据位置" in text for text in texts)
    assert any(str(data_dir) in text for text in texts)

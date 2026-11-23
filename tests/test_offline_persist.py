"""重启后延续断连计时：离线设备的 last_seen 必须持久化。

背景：Monitor 的断连计时原来只存在内存里。重启后首轮扫描把每台设备都
当成"刚断开"，已经收起的老设备会重新冒出来一个 offline_hide_seconds 周期；
首轮扫描完成前面板/托盘拿到的是空快照，也会先把它们画出来。
"""
from __future__ import annotations

import json
import time

import pytest

from app.core.config import DeviceConfig, DeviceRegistry, Preferences, SettingsStore
from app.core.model import Snapshot
from app.core.presence import filter_visible, hidden_devices, is_present

NOW = 1_700_000_000.0


def device(device_id: str, enabled: bool = True) -> DeviceConfig:
    return DeviceConfig(id=device_id, type="mouse", display_name=device_id, enabled=enabled)


def snap(device_id: str, *, online: bool, last_seen: float, sleeping: bool = False) -> Snapshot:
    return Snapshot(
        device_id=device_id,
        level=None,
        online=online,
        updated_at=last_seen,
        last_seen=last_seen,
        sleeping=sleeping,
    )


@pytest.fixture()
def registry(tmp_path):
    return DeviceRegistry(user_dir=tmp_path)


@pytest.fixture()
def prefs():
    return Preferences()


# --------------------------------------------------------------------------- #
# 偏好读写
# --------------------------------------------------------------------------- #
def test_last_seen_survives_roundtrip(registry):
    raw = Preferences(last_seen={"mouse": NOW}).to_dict()
    assert Preferences.from_dict(raw, registry).last_seen == {"mouse": NOW}


def test_invalid_last_seen_is_dropped(registry):
    loaded = Preferences.from_dict(
        {"last_seen": {"ok": "123.5", "bad": "abc", "neg": -1, "zero": 0, "inf": "inf"}},
        registry,
    )
    assert loaded.last_seen == {"ok": 123.5}


def test_remember_offline_only_persists_offline(tmp_path, registry):
    store = SettingsStore(registry, tmp_path / "preferences.json")
    snapshots = {
        "on": snap("on", online=True, last_seen=NOW),
        "asleep": snap("asleep", online=True, last_seen=NOW, sleeping=True),
        "off": snap("off", online=False, last_seen=NOW - 120),
        "never": Snapshot(device_id="never"),
    }

    assert store.remember_offline(snapshots) is True
    assert store.prefs.last_seen == {"off": NOW - 120}
    # 内容没变化不重复写盘
    assert store.remember_offline(snapshots) is False
    raw = json.loads((tmp_path / "preferences.json").read_text(encoding="utf-8"))
    assert raw["last_seen"] == {"off": NOW - 120}

    # 设备重新连上后，条目要清掉，避免下次启动被旧时间戳误伤
    reconnected = {"off": snap("off", online=True, last_seen=NOW + 10)}
    assert store.remember_offline(reconnected) is True
    assert store.prefs.last_seen == {}
    assert store.load().last_seen == {}


# --------------------------------------------------------------------------- #
# 启动首帧：还没有快照时用持久化时间兜底
# --------------------------------------------------------------------------- #
def test_startup_without_snapshots_hides_long_offline(prefs):
    prefs.offline_hide_seconds = 600
    prefs.last_seen = {"stale": NOW - 3600, "recent": NOW - 60}
    devices = [device("stale"), device("recent"), device("unknown")]

    visible = [d.id for d in filter_visible(devices, {}, prefs, now=NOW)]
    hidden = [d.id for d in hidden_devices(devices, {}, prefs, now=NOW)]
    assert visible == ["recent", "unknown"]
    assert hidden == ["stale"]


def test_is_present_boundary_with_persisted_fallback():
    assert is_present(None, now=NOW, hide_seconds=600, last_seen=NOW - 599) is True
    assert is_present(None, now=NOW, hide_seconds=600, last_seen=NOW - 600) is False
    # 没有持久化记录仍然保留占位，避免首次启动空一片
    assert is_present(None, now=NOW, hide_seconds=600) is True


def test_auto_hide_off_ignores_persisted(prefs):
    prefs.auto_hide_offline = False
    prefs.last_seen = {"stale": NOW - 30 * 86400}
    devices = [device("stale")]
    assert filter_visible(devices, {}, prefs, now=NOW) == devices
    assert hidden_devices(devices, {}, prefs, now=NOW) == []


# --------------------------------------------------------------------------- #
# 监测线程：首扫基线来自持久化值，而不是当前时间
# --------------------------------------------------------------------------- #
def test_monitor_resumes_from_persisted_last_seen(qapp, tmp_path):
    from app.core.model import Reading
    from app.core.monitor import Monitor

    registry = DeviceRegistry(user_dir=tmp_path)
    cfg = registry.devices[0]
    prefs = Preferences(last_seen={cfg.id: NOW - 7200})
    monitor = Monitor(registry, prefs)

    snapshot = monitor._merge(cfg, Reading.fail("未检测到设备"))
    assert snapshot.online is False
    assert snapshot.last_seen == pytest.approx(NOW - 7200)


def test_monitor_without_persisted_starts_from_now(qapp, tmp_path):
    from app.core.model import Reading
    from app.core.monitor import Monitor

    registry = DeviceRegistry(user_dir=tmp_path)
    cfg = registry.devices[0]
    monitor = Monitor(registry, Preferences())

    before = time.time()
    snapshot = monitor._merge(cfg, Reading.fail("未检测到设备"))
    after = time.time()
    assert before <= snapshot.last_seen <= after

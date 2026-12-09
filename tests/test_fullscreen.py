"""全屏时压住低电量提醒（问题：游戏里弹通知）。

四层都要验，缺一层就会"看着做了其实没生效"：
1. 几何判定 ``covers_monitor``：铺满才算，留任务栏不算，差 1~2 像素仍算；
2. 状态判定 ``should_mute``：自己的窗口、桌面/任务栏、最小化窗口都不算全屏；
3. 偏好与设置页：默认开启、能关、关掉后真的生效；
4. 面板接线：压住时不写"已提醒"时间戳，所以退出全屏后还会补上。
"""
from __future__ import annotations

import sys
from types import SimpleNamespace

import pytest
from PySide6.QtWidgets import QLabel

from app.core import fullscreen
from app.core.config import DeviceRegistry, Preferences, SettingsStore
from app.core.fullscreen import WindowState, covers_monitor, should_mute
from app.core.model import Snapshot
from app.ui.panel import Panel
from app.ui.settings import SettingsPane

MONITOR = (0, 0, 1920, 1080)


# --------------------------------------------------------------------------- #
# 一、几何：什么样才算"铺满"
# --------------------------------------------------------------------------- #
def test_exact_monitor_rect_is_fullscreen():
    assert covers_monitor(MONITOR, MONITOR)


def test_maximized_window_above_taskbar_is_not_fullscreen():
    """最大化窗口让出任务栏（约 48px），不该压住提醒。"""
    assert not covers_monitor((0, 0, 1920, 1032), MONITOR)


def test_borderless_window_one_pixel_inset_still_counts():
    """无边框全屏常比显示器小 1~2 像素，这是容差的用途。"""
    assert covers_monitor((1, 1, 1919, 1079), MONITOR)


def test_window_smaller_than_monitor_is_not_fullscreen():
    assert not covers_monitor((100, 100, 1200, 800), MONITOR)


def test_window_larger_than_monitor_counts():
    """某些全屏实现会比显示器略大。"""
    assert covers_monitor((-8, -8, 1928, 1088), MONITOR)


def test_zero_sized_window_is_not_fullscreen():
    assert not covers_monitor((0, 0, 0, 0), MONITOR)


def test_second_monitor_window_uses_its_own_monitor():
    right = (1920, 0, 3840, 1080)
    assert covers_monitor(right, right)
    assert not covers_monitor(right, MONITOR)  # 跨屏比：不是同一块屏就不算


# --------------------------------------------------------------------------- #
# 二、状态：哪些窗口不算"游戏全屏"
# --------------------------------------------------------------------------- #
def _state(**overrides) -> WindowState:
    base = dict(
        hwnd=100,
        pid=4321,
        class_name="UnityWndClass",
        iconic=False,
        window_rect=MONITOR,
        monitor_rect=MONITOR,
    )
    base.update(overrides)
    return WindowState(**base)


def test_fullscreen_game_is_muted():
    assert should_mute(_state(), self_pid=999)


def test_own_window_is_not_muted():
    """自己的面板哪怕被拖到全屏，也不该把提醒掐了。"""
    assert not should_mute(_state(pid=999), self_pid=999)


@pytest.mark.parametrize("cls", sorted(fullscreen.SHELL_CLASSES))
def test_shell_windows_are_not_muted(cls):
    assert not should_mute(_state(class_name=cls), self_pid=999)


def test_iconic_window_is_not_muted():
    assert not should_mute(_state(iconic=True), self_pid=999)


def test_missing_rect_is_not_muted():
    assert not should_mute(_state(window_rect=None), self_pid=999)
    assert not should_mute(_state(monitor_rect=None), self_pid=999)


def test_no_foreground_window_is_not_muted():
    assert not should_mute(None, self_pid=999)


def test_query_foreground_returns_none_off_windows(monkeypatch):
    monkeypatch.setattr(sys, "platform", "linux")
    assert fullscreen.query_foreground() is None
    assert fullscreen.foreground_is_fullscreen() is False


def test_foreground_is_fullscreen_delegates(monkeypatch):
    monkeypatch.setattr(fullscreen, "query_foreground", lambda: _state())
    assert fullscreen.foreground_is_fullscreen() is True


# --------------------------------------------------------------------------- #
# 三、偏好与设置页
# --------------------------------------------------------------------------- #
def test_preference_defaults_to_muted():
    assert Preferences().mute_in_fullscreen is True


def test_preference_roundtrip_with_registry(tmp_path):
    registry = DeviceRegistry(user_dir=tmp_path)
    prefs = Preferences.from_dict({"mute_in_fullscreen": False}, registry)
    assert prefs.mute_in_fullscreen is False


def test_old_config_without_field_keeps_default(tmp_path):
    """老配置里没有这个字段，读进来必须是"开启"，不能变成 False。"""
    registry = DeviceRegistry(user_dir=tmp_path)
    assert Preferences.from_dict({"notifications": True}, registry).mute_in_fullscreen is True


@pytest.fixture()
def env(qapp, tmp_path):
    registry = DeviceRegistry(user_dir=tmp_path)
    store = SettingsStore(registry, path=tmp_path / "preferences.json")
    return registry, store


def test_settings_page_has_fullscreen_toggle(env):
    registry, store = env
    pane = SettingsPane(registry, store)

    assert pane.fullscreen_toggle.isChecked() is True
    texts = [label.text() for label in pane.findChildren(QLabel)]
    assert any("全屏时暂停提醒" in text for text in texts)


def test_settings_toggle_persists(env):
    registry, store = env
    pane = SettingsPane(registry, store)

    pane.fullscreen_toggle.setChecked(False)

    assert store.prefs.mute_in_fullscreen is False
    assert store.path.exists()


# --------------------------------------------------------------------------- #
# 四、面板接线：压住 → 不提醒且不记"已提醒"；关掉 → 照常提醒
# --------------------------------------------------------------------------- #
class _Tray:
    def __init__(self) -> None:
        self.calls: list[tuple[str, str]] = []

    def notify(self, title: str, message: str) -> None:
        self.calls.append((title, message))


def _notify_once(monkeypatch, *, muted: bool, fullscreen_hit: bool) -> _Tray:
    tray = _Tray()
    prefs = SimpleNamespace(notifications=True, mute_in_fullscreen=muted, low_battery_threshold=20)
    stub = SimpleNamespace(
        store=SimpleNamespace(prefs=prefs),
        registry=SimpleNamespace(get=lambda _id: SimpleNamespace(display_name="测试鼠标")),
        tray=tray,
        _notified={},
    )
    monkeypatch.setattr(fullscreen, "foreground_is_fullscreen", lambda: fullscreen_hit)
    snapshot = Snapshot(device_id="mouse-1", level=15, charging=False, online=True)
    Panel._maybe_notify(stub, {"mouse-1": snapshot})
    return tray


def test_fullscreen_suppresses_notification(monkeypatch):
    tray = _notify_once(monkeypatch, muted=True, fullscreen_hit=True)
    assert tray.calls == []


def test_notification_resumes_after_leaving_fullscreen(monkeypatch):
    """压住时不写时间戳，所以同一台设备退出全屏后还会提醒。"""
    tray = _notify_once(monkeypatch, muted=True, fullscreen_hit=False)
    assert len(tray.calls) == 1


def test_toggle_off_ignores_fullscreen(monkeypatch):
    tray = _notify_once(monkeypatch, muted=False, fullscreen_hit=True)
    assert len(tray.calls) == 1

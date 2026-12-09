"""前台全屏检测：全屏游戏 / 全屏视频时把低电量提醒压住，别打扰。

为什么要单独一层：真正的判定要用 Win32，混进 ``panel.py`` 就没法测。
这里切成两段：

- ``should_mute(window, self_pid)`` —— 纯函数，输入一份窗口状态，输出"该不该压住"，可测；
- ``query_foreground()`` —— 唯一碰 Win32 的地方，任何异常都当成"拿不到"。

失败一律返回"不是全屏"：**宁可多提醒一次，也不要漏掉该提醒的**。
"""
from __future__ import annotations

import ctypes
import os
import sys
from typing import NamedTuple

Rect = tuple[int, int, int, int]  # (left, top, right, bottom)

# 桌面/任务栏这类窗口也会铺满屏幕，但它们不是游戏
SHELL_CLASSES = frozenset({"Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"})
# 无边框全屏窗口常比显示器小 1~2 像素，留一点余量；任务栏有 40px 左右，不会被误判
TOLERANCE = 2


class WindowState(NamedTuple):
    hwnd: int
    pid: int
    class_name: str
    iconic: bool
    window_rect: Rect | None
    monitor_rect: Rect | None


def covers_monitor(window: Rect, monitor: Rect, tolerance: int = TOLERANCE) -> bool:
    """窗口矩形是否铺满显示器矩形（含容差）。纯几何，可用任意坐标构造测试。"""
    left, top, right, bottom = window
    m_left, m_top, m_right, m_bottom = monitor
    if right <= left or bottom <= top:  # 空窗口 / 最小化后残留的 0 尺寸
        return False
    return (
        left <= m_left + tolerance
        and top <= m_top + tolerance
        and right >= m_right - tolerance
        and bottom >= m_bottom - tolerance
    )


def should_mute(state: WindowState | None, self_pid: int) -> bool:
    """按窗口状态判断"要不要压住提醒"。"""
    if state is None:
        return False
    if state.pid == self_pid:  # 自己的面板 / 设置页
        return False
    if state.class_name in SHELL_CLASSES:
        return False
    if state.iconic:  # 最小化的窗口不可能是全屏
        return False
    if state.window_rect is None or state.monitor_rect is None:
        return False
    return covers_monitor(state.window_rect, state.monitor_rect)


# -- Win32 取值（唯一碰系统的一层）-----------------------------------------


class _RECT(ctypes.Structure):
    _fields_ = [
        ("left", ctypes.c_long),
        ("top", ctypes.c_long),
        ("right", ctypes.c_long),
        ("bottom", ctypes.c_long),
    ]


class _MONITORINFO(ctypes.Structure):
    _fields_ = [
        ("cbSize", ctypes.c_ulong),
        ("rcMonitor", _RECT),
        ("rcWork", _RECT),
        ("dwFlags", ctypes.c_ulong),
    ]


def _user32():
    if sys.platform != "win32":
        return None
    try:
        return ctypes.windll.user32
    except Exception:  # noqa: BLE001
        return None


def query_foreground() -> WindowState | None:
    """取前台窗口的状态；取不到就返回 None（非 Windows、无前台窗口、调用失败）。"""
    user32 = _user32()
    if user32 is None:
        return None
    try:
        hwnd = user32.GetForegroundWindow()
        if not hwnd:
            return None

        pid = ctypes.c_ulong()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))

        buffer = ctypes.create_unicode_buffer(80)
        user32.GetClassNameW(hwnd, buffer, len(buffer))

        rect = _RECT()
        has_rect = bool(user32.GetWindowRect(hwnd, ctypes.byref(rect)))

        monitor_rect: _RECT | None = None
        info = _MONITORINFO()
        info.cbSize = ctypes.sizeof(_MONITORINFO)
        monitor = user32.MonitorFromWindow(hwnd, 2)  # MONITOR_DEFAULTTONEAREST
        if monitor and user32.GetMonitorInfoW(monitor, ctypes.byref(info)):
            monitor_rect = info.rcMonitor

        return WindowState(
            hwnd=hwnd,
            pid=pid.value,
            class_name=buffer.value,
            iconic=bool(user32.IsIconic(hwnd)),
            window_rect=(rect.left, rect.top, rect.right, rect.bottom) if has_rect else None,
            monitor_rect=(
                (monitor_rect.left, monitor_rect.top, monitor_rect.right, monitor_rect.bottom)
                if monitor_rect is not None
                else None
            ),
        )
    except Exception:  # noqa: BLE001
        return None


def foreground_is_fullscreen() -> bool:
    """前台是否被一个铺满屏幕的窗口占着（全屏游戏、全屏视频）。"""
    return should_mute(query_foreground(), os.getpid())

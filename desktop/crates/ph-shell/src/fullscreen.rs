//! 前台全屏检测：全屏游戏 / 全屏视频时把低电量提醒压住，别打扰。
//!
//! 切成两段，便于测试：
//!
//! * [`should_mute`] —— 纯函数，输入一份窗口状态，输出"该不该压住"；
//! * [`query_foreground`] —— 唯一碰 Win32 的地方，取不到一律当作"不是全屏"。
//!
//! 失败一律返回"不是全屏"：**宁可多提醒一次，也不要漏掉该提醒的**。

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic,
};

/// 屏幕坐标矩形：`(left, top, right, bottom)`。
pub type Rect = (i32, i32, i32, i32);

/// 桌面/任务栏这类窗口也会铺满屏幕，但它们不是游戏。
const SHELL_CLASSES: [&str; 4] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];

/// 无边框全屏窗口常比显示器小 1~2 像素；任务栏有 40px 左右，不会被误判。
const TOLERANCE: i32 = 2;

/// 一份前台窗口状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowState {
    /// 窗口句柄（调试用）。
    pub hwnd: isize,
    /// 所属进程号。
    pub pid: u32,
    /// 窗口类名。
    pub class_name: String,
    /// 是否最小化。
    pub iconic: bool,
    /// 窗口矩形。
    pub window_rect: Option<Rect>,
    /// 窗口所在显示器的矩形。
    pub monitor_rect: Option<Rect>,
}

/// 窗口矩形是否铺满显示器矩形（含容差）。纯几何。
#[must_use]
pub fn covers_monitor(window: Rect, monitor: Rect, tolerance: i32) -> bool {
    let (left, top, right, bottom) = window;
    let (m_left, m_top, m_right, m_bottom) = monitor;
    if right <= left || bottom <= top {
        return false;
    }
    left <= m_left + tolerance
        && top <= m_top + tolerance
        && right >= m_right - tolerance
        && bottom >= m_bottom - tolerance
}

/// 按窗口状态判断"要不要压住提醒"。
#[must_use]
pub fn should_mute(state: Option<&WindowState>, self_pid: u32) -> bool {
    let Some(state) = state else {
        return false;
    };
    if state.pid == self_pid {
        // 自己的面板 / 设置页。
        return false;
    }
    if SHELL_CLASSES.contains(&state.class_name.as_str()) {
        return false;
    }
    if state.iconic {
        // 最小化的窗口不可能是全屏。
        return false;
    }
    let (Some(window), Some(monitor)) = (state.window_rect, state.monitor_rect) else {
        return false;
    };
    covers_monitor(window, monitor, TOLERANCE)
}

/// 取前台窗口的状态；取不到就返回 `None`。
#[must_use]
pub fn query_foreground() -> Option<WindowState> {
    // SAFETY: 所有 Win32 调用只读窗口状态，缓冲都在栈上且长度正确。
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));

        let mut class_buffer = [0u16; 80];
        let class_len = GetClassNameW(hwnd, &mut class_buffer);
        let class_name = if class_len > 0 {
            String::from_utf16_lossy(&class_buffer[..class_len as usize])
        } else {
            String::new()
        };

        let mut rect = RECT::default();
        let window_rect = if GetWindowRect(hwnd, &mut rect).is_ok() {
            Some((rect.left, rect.top, rect.right, rect.bottom))
        } else {
            None
        };

        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor_rect = if !monitor.0.is_null() && GetMonitorInfoW(monitor, &mut info).as_bool() {
            Some((
                info.rcMonitor.left,
                info.rcMonitor.top,
                info.rcMonitor.right,
                info.rcMonitor.bottom,
            ))
        } else {
            None
        };

        Some(WindowState {
            hwnd: hwnd.0 as isize,
            pid,
            class_name,
            iconic: IsIconic(hwnd).as_bool(),
            window_rect,
            monitor_rect,
        })
    }
}

/// 前台是否被一个铺满屏幕的窗口占着（全屏游戏、全屏视频）。
#[must_use]
pub fn foreground_is_fullscreen() -> bool {
    should_mute(query_foreground().as_ref(), std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(class_name: &str) -> WindowState {
        WindowState {
            hwnd: 1,
            pid: 2,
            class_name: class_name.to_string(),
            iconic: false,
            window_rect: Some((0, 0, 1920, 1080)),
            monitor_rect: Some((0, 0, 1920, 1080)),
        }
    }

    #[test]
    fn exact_and_near_full_cover_are_accepted() {
        assert!(covers_monitor((0, 0, 1920, 1080), (0, 0, 1920, 1080), 2));
        assert!(covers_monitor((1, 0, 1918, 1078), (0, 0, 1920, 1080), 2));
        assert!(!covers_monitor((0, 0, 1919, 1000), (0, 0, 1920, 1080), 2));
    }

    #[test]
    fn empty_or_zero_sized_window_is_not_fullscreen() {
        assert!(!covers_monitor((0, 0, 0, 0), (0, 0, 1920, 1080), 2));
        assert!(!covers_monitor((100, 100, 50, 50), (0, 0, 1920, 1080), 2));
    }

    #[test]
    fn own_window_and_shell_classes_never_mute() {
        assert!(!should_mute(Some(&state("Chrome_WidgetWin_1")), 2));
        assert!(!should_mute(Some(&state("Progman")), 1));
        assert!(!should_mute(Some(&state("Shell_TrayWnd")), 1));
    }

    #[test]
    fn iconic_window_is_not_fullscreen() {
        let mut item = state("GameWindow");
        item.iconic = true;
        assert!(!should_mute(Some(&item), 1));
    }

    #[test]
    fn missing_rects_are_not_fullscreen() {
        let mut item = state("GameWindow");
        item.window_rect = None;
        assert!(!should_mute(Some(&item), 1));
        assert!(!should_mute(None, 1));
    }

    #[test]
    fn fullscreen_foreign_window_mutes() {
        assert!(should_mute(Some(&state("GameWindow")), 1));
    }

    #[test]
    fn query_foreground_does_not_panic() {
        // 结果取决于当前桌面，只验证调用链不崩。
        let _ = query_foreground();
        let _ = foreground_is_fullscreen();
    }
}

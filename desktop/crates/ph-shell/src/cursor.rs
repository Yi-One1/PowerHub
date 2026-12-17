//! 光标位置、所在显示器的可用区与系统双击间隔。
//!
//! 托盘单击 / 双击分发靠 [`double_click_ms`] 判断间隔，设备状态浮层靠
//! [`point`] 与 [`work_area`] 定位；两者都不认识产品概念。

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
};

/// 双击间隔的合理区间（毫秒）：系统值异常时兜底。
const MIN_DOUBLE_CLICK_MS: u32 = 200;
const MAX_DOUBLE_CLICK_MS: u32 = 1000;

/// 光标当前位置（物理像素）。取不到时返回主屏中心。
#[must_use]
pub fn point() -> (i32, i32) {
    let mut point = POINT::default();
    // SAFETY: point 是值类型，由系统写回。
    if unsafe { GetCursorPos(&mut point) }.is_ok() {
        return (point.x, point.y);
    }
    // SAFETY: 无参数，返回主屏尺寸（像素）。
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
    // SAFETY: 同上。
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
    (width / 2, height / 2)
}

/// 指定屏幕坐标所在显示器的可用区（去掉任务栏），返回 `(left, top, right, bottom)`。
#[must_use]
pub fn work_area_at(x: i32, y: i32) -> (i32, i32, i32, i32) {
    let cursor = POINT { x, y };
    // SAFETY: cursor 是值类型；MonitorFromPoint 失败返回空句柄，随后由 GetMonitorInfoW 校验。
    let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: monitor 由系统返回；info 已给出 cbSize，函数写回工作区。
    if !monitor.is_invalid() && unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return (
            info.rcWork.left,
            info.rcWork.top,
            info.rcWork.right,
            info.rcWork.bottom,
        );
    }
    // SAFETY: 无参数，返回主屏尺寸（像素）。
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
    // SAFETY: 同上。
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
    (0, 0, width, height)
}

/// 光标所在显示器的可用区（去掉任务栏），返回 `(left, top, right, bottom)`。
#[must_use]
pub fn work_area() -> (i32, i32, i32, i32) {
    let (x, y) = point();
    work_area_at(x, y)
}

/// 系统双击间隔（毫秒），钳到 200~1000；用户把系统设成极端值时也不至于卡死单击。
#[must_use]
pub fn double_click_ms() -> u32 {
    // SAFETY: 无参数，返回当前用户的双击间隔毫秒数。
    unsafe { GetDoubleClickTime() }.clamp(MIN_DOUBLE_CLICK_MS, MAX_DOUBLE_CLICK_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_stay_inside_sane_bounds() {
        let interval = double_click_ms();
        assert!(
            (MIN_DOUBLE_CLICK_MS..=MAX_DOUBLE_CLICK_MS).contains(&interval),
            "双击间隔必须落在 200~1000ms：{interval}"
        );
        let (left, top, right, bottom) = work_area();
        assert!(right > left && bottom > top, "可用区必须非空");
        let (x, y) = point();
        assert!(x.abs() < 100_000 && y.abs() < 100_000, "光标坐标必须合理");
        let (left, top, right, bottom) = work_area_at(x, y);
        assert!(right > left && bottom > top, "指定点的可用区必须非空");
    }
}
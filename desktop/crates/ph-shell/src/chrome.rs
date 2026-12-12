//! 原生窗口边框外观：让系统标题栏跟随应用内明暗，避免深色页面顶着白标题栏。
//!
//! Win11 用 `DWMWA_USE_IMMERSIVE_DARK_MODE` 控制标题栏与系统按钮的明暗；
//! 该属性不会读 HTML 的 `data-theme`，必须由界面在每次换肤后显式同步。

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};

/// 设置标题栏明暗；返回系统是否接受。
///
/// `hwnd` 传 0（窗口尚未就绪）时直接返回 `false`，不调用系统。
pub fn set_dark_title_bar(hwnd: isize, dark: bool) -> bool {
    if hwnd == 0 {
        return false;
    }
    let value: i32 = i32::from(dark);
    // SAFETY: hwnd 来自 Tauri 的有效顶层窗口；value 是 4 字节 i32，
    // 长度与 DWMWA_USE_IMMERSIVE_DARK_MODE 要求的 BOOL 一致。
    unsafe {
        DwmSetWindowAttribute(
            HWND(hwnd as *mut _),
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&value as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        )
        .is_ok()
    }
}

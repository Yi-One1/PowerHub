//! 原生文件夹选择框。
//!
//! 用 Windows Shell 的 `SHBrowseForFolderW`（带新样式），不引入额外插件。
//! 对话框是模态的；调用方应在界面线程外调用，避免窗口假死。

use std::ffi::c_void;

use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    SHBrowseForFolderW, SHGetPathFromIDListW, BROWSEINFOW, BIF_NEWDIALOGSTYLE,
    BIF_RETURNONLYFSDIRS,
};

/// 弹出选择文件夹对话框，返回用户选中的绝对路径；取消返回 `None`。
///
/// `owner` 是父窗口句柄，传 0 表示不绑定父窗口。
#[must_use]
pub fn pick_folder(owner: isize) -> Option<String> {
    let title = HSTRING::from("选择数据目录");
    let mut display = [0u16; 260];
    let info = BROWSEINFOW {
        hwndOwner: HWND(owner as *mut c_void),
        // SAFETY: `BROWSEINFOW` 只保存指针，不取得所有权；缓冲区在调用期间存活。
        pidlRoot: std::ptr::null_mut(),
        pszDisplayName: PWSTR(display.as_mut_ptr()),
        lpszTitle: PCWSTR(title.as_ptr()),
        ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        lpfn: None,
        lParam: LPARAM(0),
        iImage: 0,
    };
    // SAFETY: 结构体与缓冲区在调用期间有效；对话框返回的 PIDL 由 Shell 分配。
    let pidl = unsafe { SHBrowseForFolderW(&info) };
    if pidl.is_null() {
        return None;
    }

    let mut path = [0u16; 260];
    // SAFETY: pidl 是刚返回的有效 PIDL；path 缓冲区大小符合 API 要求。
    let ok = unsafe { SHGetPathFromIDListW(pidl.cast(), &mut path) };
    // SAFETY: PIDL 必须用 CoTaskMemFree 释放；无论转换成功与否都要释放。
    unsafe { CoTaskMemFree(Some(pidl.cast::<c_void>())) };
    if !ok.as_bool() {
        return None;
    }
    let end = path.iter().position(|&unit| unit == 0).unwrap_or(path.len());
    Some(String::from_utf16_lossy(&path[..end]))
}

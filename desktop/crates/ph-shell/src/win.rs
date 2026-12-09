//! Win32 小工具：只放跨模块共用的薄封装。

/// 读上一次 Win32 调用的错误码。
///
/// 必须紧跟在目标调用之后读取——中间再插任何 Win32 调用都会覆盖它。
#[must_use]
pub(crate) fn last_error_code() -> u32 {
    // SAFETY: GetLastError 无参数，只读当前线程的错误码。
    unsafe { windows::Win32::Foundation::GetLastError().0 }
}

/// 把字符串补成以 0 结尾的 UTF-16 缓冲。
#[must_use]
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

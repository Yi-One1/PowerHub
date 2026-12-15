//! 隐藏宿主窗口与消息循环：单实例激活与（后续的）托盘回调的落脚点。
//!
//! 需要一个真实窗口来接消息：第二实例靠 `FindWindowW` 按窗口类名找到既有实例，
//! 托盘图标也需要一个窗口接收 `Shell_NotifyIcon` 的回调消息。本模块提供一个
//! **永不显示**的顶层窗口，并把窗口消息翻译成一组中性的 [`HostMessage`]。
//!
//! 本模块不认识任何产品与功能：窗口类名、菜单项、提示文案全部由调用方提供。
//! 由于窗口不可见，`WM_CLOSE` / `WM_DESTROY` 只会在进程退出路径上出现。

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU32, Ordering};

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetWindowLongPtrW,
    PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetWindowLongPtrW,
    TranslateMessage, GWLP_USERDATA, HMENU, MSG, WM_APP, WM_COMMAND, WM_DESTROY, WNDCLASSW,
};

use crate::win::last_error_code;

pub use windows::Win32::Foundation::HWND as HostHwnd;

/// 第二实例激活消息号（`WM_APP + 1`）。
///
/// 调用方在 [`crate::single_instance::activate_existing`] 时传同一个值，
/// 本模块收到后翻译成 [`HostMessage::Activate`]。
pub const ACTIVATE_MSG: u32 = WM_APP + 1;

/// 托盘回调消息号（`WM_APP + 2`）。注册图标时写进 `NOTIFYICONDATAW::uCallbackMessage`。
pub const TRAY_MSG: u32 = WM_APP + 2;

/// `ERROR_CLASS_ALREADY_EXISTS`（1410）：同一进程重复注册窗口类不算错误。
const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;

/// explorer 重启后向所有顶层窗口广播的系统消息 ID（`RegisterWindowMessageW` 分配）。
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

/// 窗口消息的中性形式，调用方只关心这些语义。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostMessage {
    /// `WM_COMMAND`：菜单项被点击，带命令 ID。
    Command(u32),
    /// 托盘回调：`id` 是图标编号（`Shell_NotifyIconW` 的 uID），
    /// `mouse` 是鼠标事件（如 `WM_LBUTTONUP`）。
    Tray {
        /// 图标编号。
        id: u32,
        /// 鼠标事件。
        mouse: u32,
    },
    /// 第二实例请求激活；`u32` 是目标页（0 主界面，1 设置页）。
    Activate(u32),
    /// explorer 重启（`TaskbarCreated` 广播）：托盘图标需要重新挂载。
    TaskbarCreated,
}

/// 处理完一条消息后是否继续。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostAction {
    /// 继续消息循环。
    Continue,
    /// 销毁窗口并退出：消息循环返回 0。
    Exit,
}

/// 宿主窗口的事件处理函数。
///
/// 处理函数在窗口线程上被调用；panic 会被捕获并当作 [`HostAction::Exit`]，
/// 绝不把异常抛回系统（跨 FFI 边界 unwind 是未定义行为）。
pub type Handler = Box<dyn FnMut(HostMessage) -> HostAction>;

/// 隐藏宿主窗口。
///
/// 生命周期：先 [`Host::create`]，拿到句柄后启动业务，再 [`Host::run`] 进消息循环。
pub struct Host {
    hwnd: HWND,
}

impl Host {
    /// 注册窗口类并创建隐藏窗口。失败返回 `None`（调用方记日志后退出）。
    ///
    /// `class_name` 同时是 `FindWindowW` 的检索键，产品间必须互不相同。
    #[must_use]
    pub fn create(class_name: &str) -> Option<Self> {
        // SAFETY: 无参数；返回本模块句柄，不涉及所有权转移。
        let instance = unsafe { GetModuleHandleW(None) }.ok()?;
        let class = HSTRING::from(class_name);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        // SAFETY: wc 已完整初始化；class 在调用期间存活。
        if unsafe { RegisterClassW(&wc) } == 0
            && last_error_code() != ERROR_CLASS_ALREADY_EXISTS
        {
            return None;
        }
        // SAFETY: 类已注册；无父窗口、无菜单、无创建参数，且不带 WS_VISIBLE —— 窗口永不显示。
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(class.as_ptr()),
                PCWSTR::null(),
                Default::default(),
                0,
                0,
                0,
                0,
                HWND::default(),
                HMENU::default(),
                instance,
                None,
            )
        }
        .ok()?;
        // SAFETY: 入参是静态宽字符串；返回系统分配的消息 ID。
        let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        TASKBAR_CREATED.store(taskbar_created, Ordering::Relaxed);
        Some(Self { hwnd })
    }

    /// 窗口句柄。
    #[must_use]
    pub const fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// 进入消息循环，返回进程退出码（`WM_QUIT` 的 `wParam`，0 表示正常）。
    pub fn run(self, handler: Handler) -> i32 {
        let raw = Box::into_raw(Box::new(handler));
        // SAFETY: 窗口由本模块创建；指针所有权移交给窗口，WM_DESTROY 或本函数末尾取回。
        unsafe { SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, raw as isize) };
        let mut msg = MSG::default();
        let code = loop {
            // SAFETY: msg 由系统填写；空过滤条件表示收本线程全部消息。
            let ret = unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) };
            if ret.0 == -1 {
                break 1;
            }
            if ret.0 == 0 {
                break msg.wParam.0 as i32;
            }
            // SAFETY: msg 有效。
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        };
        // SAFETY: 同一线程；WM_DESTROY 已取回时这里得到空指针，不会二次释放。
        let leftover = unsafe { SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0) } as *mut Handler;
        if !leftover.is_null() {
            // SAFETY: 指针来自上面的 Box::into_raw，且只在这里释放一次。
            unsafe { drop(Box::from_raw(leftover)) };
        }
        code
    }
}

/// 窗口过程：翻译消息 → 调用处理函数 → 交给系统默认处理。
///
/// # Safety
///
/// 只由系统在窗口线程上调用；`hwnd` 必须是 [`Host::create`] 创建的窗口。
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        // SAFETY: 与 run 同一线程；取回处理函数并置空，避免 run 末尾二次释放。
        let raw = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) } as *mut Handler;
        if !raw.is_null() {
            // SAFETY: 指针来自 Box::into_raw，只在这里释放一次。
            unsafe { drop(Box::from_raw(raw)) };
        }
        // SAFETY: 无参数；要求消息循环退出。
        unsafe { PostQuitMessage(0) };
        return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    }

    // SAFETY: 指针由 run 写入，处理期间不会被替换。
    let raw = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut Handler;
    if !raw.is_null() {
        if let Some(message) = classify(msg, wp, lp, TASKBAR_CREATED.load(Ordering::Relaxed)) {
            // SAFETY: raw 非空且指向 run 持有的处理函数。
            let action = catch_unwind(AssertUnwindSafe(|| unsafe { (*raw)(message) }))
                .unwrap_or(HostAction::Exit);
            if action == HostAction::Exit {
                // SAFETY: 无参数；让 run 的消息循环正常收尾。
                unsafe { PostQuitMessage(0) };
            }
        }
    }
    // SAFETY: 未处理的消息交回系统默认过程。
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// 从任意线程向宿主窗口投递一条菜单命令。
///
/// 窗口线程（Tauri）要让主线程执行托盘级操作（例如"退出"）时，走与菜单完全
/// 相同的 `WM_COMMAND` 路径。`PostMessageW` 线程安全，不要求调用方在窗口线程上。
pub fn post_command(hwnd: HWND, command: u32) {
    // SAFETY: PostMessageW 只把消息放进目标窗口所在线程的队列。
    unsafe {
        let _ = PostMessageW(hwnd, WM_COMMAND, WPARAM(command as usize), LPARAM(0));
    }
}

/// [`post_command`] 的整数句柄版本。
///
/// 给**不能持有 `HWND`** 的线程用：`HWND` 内部是裸指针，不满足 `Send`，
/// 而窗口线程必须 `Send + Sync`。把句柄存成 `isize` 只跨线程搬运一个整数。
pub fn post_command_raw(hwnd: isize, command: u32) {
    post_command(HWND(hwnd as *mut std::ffi::c_void), command);
}

/// 把窗口消息翻译成调用方关心的语义；无关消息返回 `None`。
fn classify(msg: u32, wp: WPARAM, lp: LPARAM, taskbar_created: u32) -> Option<HostMessage> {
    if msg == WM_COMMAND {
        return Some(HostMessage::Command(low_word(wp.0)));
    }
    if msg == TRAY_MSG {
        // 托盘回调：wParam 是图标 uID，lParam 是鼠标事件。
        return Some(HostMessage::Tray {
            id: wp.0 as u32,
            mouse: low_word(lp.0 as usize),
        });
    }
    if msg == ACTIVATE_MSG {
        return Some(HostMessage::Activate(wp.0 as u32));
    }
    if taskbar_created != 0 && msg == taskbar_created {
        return Some(HostMessage::TaskbarCreated);
    }
    None
}

/// 取一个 `usize` 的低 16 位（`WM_COMMAND` 的命令 ID、托盘回调的鼠标事件都在这里）。
fn low_word(value: usize) -> u32 {
    (value as u32) & 0xFFFF
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_and_tray_events_carry_payload_in_low_word() {
        assert_eq!(
            classify(WM_COMMAND, WPARAM(7), LPARAM(0), 0),
            Some(HostMessage::Command(7))
        );
        // 托盘回调：wParam 是图标 uID，lParam 低 16 位是鼠标事件。
        assert_eq!(
            classify(TRAY_MSG, WPARAM(3), LPARAM(0x0402), 0),
            Some(HostMessage::Tray {
                id: 3,
                mouse: 0x0402
            })
        );
        assert_eq!(
            classify(TRAY_MSG, WPARAM(0), LPARAM(0x0205), 0),
            Some(HostMessage::Tray {
                id: 0,
                mouse: 0x0205
            })
        );
        // 高位属于通知码/扩展信息，不得混进命令 ID 或鼠标事件。
        assert_eq!(
            classify(WM_COMMAND, WPARAM(0x0001_0005), LPARAM(0), 0),
            Some(HostMessage::Command(5))
        );
    }

    #[test]
    fn activate_and_taskbar_created_are_decoded() {
        assert_eq!(
            classify(ACTIVATE_MSG, WPARAM(1), LPARAM(0), 0),
            Some(HostMessage::Activate(1))
        );
        let taskbar = 0xC000 + 17;
        assert_eq!(
            classify(taskbar, WPARAM(0), LPARAM(0), taskbar),
            Some(HostMessage::TaskbarCreated)
        );
        // 未注册成功（0）时不得把 0 号消息当成 TaskbarCreated。
        assert_eq!(classify(0, WPARAM(0), LPARAM(0), 0), None);
    }

    #[test]
    fn unrelated_messages_are_ignored() {
        for msg in [WM_DESTROY, WM_APP, 0x0010] {
            assert_eq!(
                classify(msg, WPARAM(0), LPARAM(0), 0),
                None,
                "msg={msg:#06X}"
            );
        }
    }

    #[test]
    fn custom_messages_stay_in_the_private_range() {
        let activate = std::hint::black_box(ACTIVATE_MSG);
        let tray = std::hint::black_box(TRAY_MSG);
        assert!(activate > WM_APP, "激活消息必须落在 WM_APP 之后");
        assert!(tray > activate, "托盘消息必须与激活消息错开");
    }
}

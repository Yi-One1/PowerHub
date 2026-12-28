//! 托盘图标：主进程自己用 `Shell_NotifyIconW` 管，一台设备一枚。
//!
//! # 为什么不用框架的托盘
//!
//! 关窗以后只留托盘与扫描线程、不再常驻网页内核，托盘就不能住在界面进程里。
//! 本模块只做三件事：按 id 增删改图标、把点击交回宿主窗口、借第一枚图标弹气泡。
//!
//! # 线程
//!
//! 全部在宿主消息循环线程上调用：`Shell_NotifyIconW` 的回调消息只会回到
//! 注册图标的那个窗口线程，图标句柄也随 [`Tray`] 一起持有、一起释放。

use std::collections::hash_map::DefaultHasher;
use std::ffi::c_void;
use std::hash::{Hash, Hasher};
use std::mem::size_of;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HANDLE, HWND};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_LARGE_ICON,
    NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, LoadIconW, HICON, ICONINFO,
};

/// exe 里嵌入的软件图标资源号（Tauri 与窗口图标共用这一枚）。
const APP_ICON_RESOURCE_ID: usize = 32512;

/// 一枚托盘图标的完整渲染结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayItem {
    /// 设备 id；占位图标用 `placeholder`。
    pub id: String,
    /// 悬停提示。
    pub tooltip: String,
    /// RGBA8 像素。
    pub rgba: Vec<u8>,
    /// 边长。
    pub size: u32,
}

/// 提示文字上限（`szTip` 是 128 个宽字符，末尾要留 0）。
const TIP_CHARS: usize = 127;

/// 气泡正文上限（`szInfo` 是 256）。
const INFO_CHARS: usize = 255;

/// 气泡标题上限（`szInfoTitle` 是 64）。
const INFO_TITLE_CHARS: usize = 63;

/// 一枚已注册的图标。
struct Entry {
    /// 设备 id（占位图标为 `placeholder`）。
    id: String,
    /// `Shell_NotifyIconW` 的 uID，回调里靠它认出是哪台设备。
    uid: u32,
    /// 当前提示文字，用来判断要不要重发。
    tooltip: String,
    /// 像素指纹，避免每轮扫描都重画图标。
    signature: u64,
    /// 图标句柄，随条目一起释放。
    icon: HICON,
}

/// 一批托盘图标的所有者。
pub struct Tray {
    /// 宿主窗口，图标挂在它身上。
    hwnd: HWND,
    /// 回调消息号（宿主把它翻译成托盘事件）。
    callback: u32,
    /// 当前图标（按显示顺序）。
    entries: Vec<Entry>,
    /// 下一个可用的 uID。
    next_uid: u32,
    /// 软件图标，通知气泡用；系统共享句柄，只借不释放。
    app_icon: Option<HICON>,
}

impl Tray {
    /// 建一个空托盘；真正上图标走 [`Tray::apply`]。
    #[must_use]
    pub fn new(hwnd: HWND, callback: u32) -> Self {
        Self {
            hwnd,
            callback,
            entries: Vec::new(),
            next_uid: 1,
            app_icon: app_icon(),
        }
    }

    /// 按最新一批图标同步：多退少补，内容没变就不动；返回真正挂上的枚数。
    ///
    /// 注册失败（登录时资源管理器还没就绪）不算错误：条目不会进表，
    /// 下一轮扫描会自动重试。
    pub fn apply(&mut self, items: &[TrayItem]) -> usize {
        let mut index = 0;
        while index < self.entries.len() {
            if items.iter().any(|item| item.id == self.entries[index].id) {
                index += 1;
                continue;
            }
            let gone = self.entries.remove(index);
            // SAFETY: 图标由本模块创建，删除后不再被托盘引用。
            unsafe {
                let _ = delete_icon(self.hwnd, gone.uid);
                let _ = DestroyIcon(gone.icon);
            }
        }
        for item in items {
            match self.entries.iter().position(|entry| entry.id == item.id) {
                Some(position) => self.update(position, item),
                None => self.add(item),
            }
        }
        self.entries.len()
    }

    /// 设备 id → uID 的反查（点击事件里用）。
    #[must_use]
    pub fn id_of(&self, uid: u32) -> Option<&str> {
        self.entries
            .iter()
            .find(|entry| entry.uid == uid)
            .map(|entry| entry.id.as_str())
    }

    /// explorer 重启后图标全部丢失，按内存里的内容重新注册一遍。
    pub fn re_add(&self) {
        for entry in &self.entries {
            // SAFETY: 句柄仍由本模块持有，注册只是把它交给资源管理器。
            let _ = unsafe {
                add_icon(
                    self.hwnd,
                    entry.uid,
                    self.callback,
                    entry.icon,
                    &entry.tooltip,
                )
            };
        }
    }

    /// 借第一枚图标弹一条气泡；一枚图标都没有时返回 `false`。
    ///
    /// 通知图标显式使用软件图标，不借用某台设备的托盘图标。
    pub fn balloon(&self, title: &str, message: &str) -> bool {
        let Some(entry) = self.entries.first() else {
            return false;
        };
        let data = balloon_data(self.hwnd, entry.uid, title, message, self.app_icon);
        // SAFETY: data 已完整初始化，调用只读它。
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool()
    }

    /// 新增一枚图标。
    fn add(&mut self, item: &TrayItem) {
        let Some(icon) = icon_from_rgba(&item.rgba, item.size) else {
            return;
        };
        let uid = self.next_uid;
        // SAFETY: icon 由本模块创建且存活到注册结束。
        let added = unsafe { add_icon(self.hwnd, uid, self.callback, icon, &item.tooltip) };
        if !added {
            // SAFETY: 没交出去，自己释放，避免句柄泄漏。
            unsafe {
                let _ = DestroyIcon(icon);
            }
            return;
        }
        self.next_uid += 1;
        self.entries.push(Entry {
            id: item.id.clone(),
            uid,
            tooltip: item.tooltip.clone(),
            signature: signature_of(item),
            icon,
        });
    }

    /// 更新一枚已存在的图标：只改变化了的那一半。
    fn update(&mut self, position: usize, item: &TrayItem) {
        let signature = signature_of(item);
        let same_pixels = self.entries[position].signature == signature;
        let same_tooltip = self.entries[position].tooltip == item.tooltip;
        if same_pixels && same_tooltip {
            return;
        }
        let icon = if same_pixels {
            self.entries[position].icon
        } else {
            match icon_from_rgba(&item.rgba, item.size) {
                Some(fresh) => {
                    let stale = std::mem::replace(&mut self.entries[position].icon, fresh);
                    // SAFETY: stale 由本模块创建，替换后不再被引用。
                    unsafe {
                        let _ = DestroyIcon(stale);
                    }
                    fresh
                }
                None => self.entries[position].icon,
            }
        };
        let uid = self.entries[position].uid;
        // SAFETY: 图标由本模块持有；uID 已经注册过。
        let modified = unsafe { modify_icon(self.hwnd, uid, icon, &item.tooltip) };
        if modified {
            self.entries[position].tooltip = item.tooltip.clone();
            self.entries[position].signature = signature;
        }
    }
}

/// 取本进程 exe 里嵌的软件图标（与窗口图标同一枚）。
///
/// `LoadIconW` 返回系统共享图标句柄，由系统管理，不能 `DestroyIcon`。
fn app_icon() -> Option<HICON> {
    // SAFETY: 无参数，返回本进程模块句柄。
    let module = unsafe { GetModuleHandleW(None) }.ok()?;
    // SAFETY: 低 16 位是资源号，按 Win32 的 MAKEINTRESOURCE 约定传指针；exe 由 tauri-build 嵌入这枚图标。
    let icon = unsafe { LoadIconW(module, PCWSTR(APP_ICON_RESOURCE_ID as *const u16)) }.ok()?;
    (!icon.is_invalid()).then_some(icon)
}

/// 组装气泡数据：有软件图标就用 `NIIF_USER` + `hBalloonIcon` 单独指定，
/// 不再跟着第一枚托盘图标（设备电量图标）走；拿不到时才退回系统信息图标。
fn balloon_data(
    hwnd: HWND,
    uid: u32,
    title: &str,
    message: &str,
    app_icon: Option<HICON>,
) -> NOTIFYICONDATAW {
    let (dw_info_flags, h_balloon_icon) = match app_icon {
        Some(icon) if !icon.is_invalid() => (NIIF_USER | NIIF_LARGE_ICON, icon),
        _ => (NIIF_INFO, HICON::default()),
    };
    NOTIFYICONDATAW {
        cbSize: data_size(),
        hWnd: hwnd,
        uID: uid,
        uFlags: NIF_INFO,
        szInfo: wide::<256>(message, INFO_CHARS),
        szInfoTitle: wide::<64>(title, INFO_TITLE_CHARS),
        dwInfoFlags: dw_info_flags,
        hBalloonIcon: h_balloon_icon,
        ..Default::default()
    }
}

/// 像素指纹：图标没变就不重画（40 台设备逐帧渲染会白烧 CPU）。
fn signature_of(item: &TrayItem) -> u64 {
    let mut hasher = DefaultHasher::new();
    item.size.hash(&mut hasher);
    item.rgba.hash(&mut hasher);
    hasher.finish()
}

/// `NOTIFYICONDATAW` 的 `cbSize`（结构体大小随系统版本变化，必须如实填）。
fn data_size() -> u32 {
    u32::try_from(size_of::<NOTIFYICONDATAW>()).unwrap_or(0)
}

/// 把 UTF-16 文案塞进定长宽字符数组，末尾自动留 0。
fn wide<const N: usize>(text: &str, limit: usize) -> [u16; N] {
    let mut buffer = [0u16; N];
    let take = limit.min(N.saturating_sub(1));
    for (slot, unit) in buffer.iter_mut().zip(text.encode_utf16().take(take)) {
        *slot = unit;
    }
    buffer
}

/// 注册一枚图标。
///
/// # Safety
///
/// `icon` 必须是有效图标句柄，且在本函数返回后仍由调用方持有。
unsafe fn add_icon(hwnd: HWND, uid: u32, callback: u32, icon: HICON, tooltip: &str) -> bool {
    let data = NOTIFYICONDATAW {
        cbSize: data_size(),
        hWnd: hwnd,
        uID: uid,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: callback,
        hIcon: icon,
        szTip: wide::<128>(tooltip, TIP_CHARS),
        ..Default::default()
    };
    // SAFETY: data 已完整初始化；调用只读它。
    unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool()
}

/// 更新一枚图标。
///
/// # Safety
///
/// `icon` 必须是有效图标句柄，且在本函数返回后仍由调用方持有。
unsafe fn modify_icon(hwnd: HWND, uid: u32, icon: HICON, tooltip: &str) -> bool {
    let data = NOTIFYICONDATAW {
        cbSize: data_size(),
        hWnd: hwnd,
        uID: uid,
        uFlags: NIF_ICON | NIF_TIP,
        hIcon: icon,
        szTip: wide::<128>(tooltip, TIP_CHARS),
        ..Default::default()
    };
    // SAFETY: data 已完整初始化；调用只读它。
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool()
}

/// 注销一枚图标。
///
/// # Safety
///
/// `hwnd` / `uid` 必须是先前注册过的组合。
unsafe fn delete_icon(hwnd: HWND, uid: u32) -> bool {
    let data = NOTIFYICONDATAW {
        cbSize: data_size(),
        hWnd: hwnd,
        uID: uid,
        ..Default::default()
    };
    // SAFETY: data 已完整初始化；删除只按窗口与 uID 定位。
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data) }.as_bool()
}

/// RGBA8 像素 → 32 位带 alpha 的图标。
///
/// 走 `CreateDIBSection`（自上而下）画一张 32bpp 位图，再交给
/// `CreateIconIndirect` 打包：系统会按 alpha 混合，边框不会出现黑底。
fn icon_from_rgba(rgba: &[u8], size: u32) -> Option<HICON> {
    let width = i32::try_from(size).ok().filter(|value| *value > 0)?;
    let pixels = usize::try_from(size).ok()? * usize::try_from(size).ok()?;
    if rgba.len() < pixels * 4 {
        return None;
    }

    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?;
    info.bmiHeader.biWidth = width;
    // 负高度 = 自上而下，行序与 RGBA 缓冲区一致。
    info.bmiHeader.biHeight = -width;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB.0;

    // SAFETY: 无参数；拿屏幕 DC 只为建 DIB，用完立刻还。
    let screen = unsafe { GetDC(HWND::default()) };
    if screen.is_invalid() {
        return None;
    }
    let mut bits: *mut c_void = std::ptr::null_mut();
    // SAFETY: info 已填好；bits 由系统写入指向像素的指针。
    let color: HBITMAP = match unsafe {
        CreateDIBSection(
            screen,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            HANDLE::default(),
            0,
        )
    } {
        Ok(bitmap) if !bits.is_null() => bitmap,
        Ok(bitmap) => {
            // SAFETY: 刚创建、还没交给别人。
            unsafe {
                let _ = DeleteObject(bitmap);
                ReleaseDC(HWND::default(), screen);
            }
            return None;
        }
        Err(_) => {
            // SAFETY: screen 由 GetDC 取得，必须还。
            unsafe {
                ReleaseDC(HWND::default(), screen);
            }
            return None;
        }
    };

    // RGBA → BGRA：DIB 里是蓝绿红顺序。
    // SAFETY: bits 指向 pixels * 4 字节、由系统分配且可写。
    let target = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), pixels * 4) };
    for index in 0..pixels {
        let from = index * 4;
        target[from] = rgba[from + 2];
        target[from + 1] = rgba[from + 1];
        target[from + 2] = rgba[from];
        target[from + 3] = rgba[from + 3];
    }

    // 掩码位图：32bpp 图标靠 alpha 自身做透明，掩码全 0 即可。
    // 单色位图每行按 2 字节对齐，所以先按 16 位向上取整再乘 2。
    let stride = usize::try_from(size).ok()?.div_ceil(16) * 2;
    let zeros = vec![0u8; stride * usize::try_from(size).ok()?];
    // SAFETY: zeros 在调用期间存活，尺寸符合 1bpp 单色位图的扫描线要求。
    let mask = unsafe { CreateBitmap(width, width, 1, 1, Some(zeros.as_ptr().cast())) };

    let icon_info = ICONINFO {
        fIcon: BOOL(1),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: color,
    };
    // SAFETY: 两张位图都是本函数刚建的有效位图。
    let icon = unsafe { CreateIconIndirect(&icon_info) }.ok();

    // SAFETY: 图标已复制进 HICON，位图与 DC 都可以还了。
    unsafe {
        let _ = DeleteObject(HGDIOBJ(color.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        ReleaseDC(HWND::default(), screen);
    }
    icon
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, tooltip: &str, level: u8) -> TrayItem {
        TrayItem {
            id: id.to_string(),
            tooltip: tooltip.to_string(),
            rgba: [level, 0, 0, 255].repeat(32 * 32),
            size: 32,
        }
    }

    /// 提示文字超长必须截断，末尾必须是 0，否则系统会读到上一次的残留。
    #[test]
    fn tooltip_is_truncated_and_terminated() {
        let text = "字".repeat(200);
        let buffer = wide::<128>(&text, TIP_CHARS);
        assert_eq!(buffer.len(), 128);
        assert_eq!(buffer[0], '字' as u16);
        assert_eq!(buffer[TIP_CHARS], 0, "第 128 个位置必须留 0");
        assert_eq!(buffer.iter().filter(|unit| **unit == 0).count(), 1);
        let short = wide::<128>("低电", TIP_CHARS);
        assert_eq!(short[2], 0);
    }

    /// 像素没变时指纹相同，变了就必须不同，否则图标不会刷新。
    #[test]
    fn signature_follows_pixels_only() {
        let base = item("mchose-g98pro", "70%", 1);
        let same_pixels = item("mchose-g98pro", "提示换了", 1);
        assert_eq!(signature_of(&base), signature_of(&same_pixels));
        let other = item("mchose-g98pro", "70%", 2);
        assert_ne!(signature_of(&base), signature_of(&other));
    }

    /// RGBA 长度不够时宁可不画，也不能读越界。
    #[test]
    fn short_pixels_are_rejected_before_touching_gdi() {
        assert!(icon_from_rgba(&[0, 0, 0, 255], 32).is_none());
        assert!(icon_from_rgba(&[0; 32 * 32 * 4], 0).is_none());
    }

    /// 尺寸合法的像素必须能建出图标句柄（这句是真调 GDI，不是 mock）。
    #[test]
    fn valid_pixels_build_a_real_icon() {
        let rgba = [0u8, 128, 255, 255].repeat(16 * 16);
        let icon = icon_from_rgba(&rgba, 16).expect("16×16 应当能建图标");
        assert!(!icon.is_invalid());
        // SAFETY: 图标由本测试创建，只释放一次。
        unsafe {
            let _ = DestroyIcon(icon);
        }
    }

    /// 通知气泡必须显式带软件图标（NIIF_USER + hBalloonIcon），不能借用托盘里的设备图标。
    #[test]
    fn balloon_requests_the_app_icon_as_notification_icon() {
        let icon = icon_from_rgba(&[0u8, 128, 255, 255].repeat(32 * 32), 32)
            .expect("32×32 应当能建图标");
        let data = balloon_data(HWND::default(), 7, "低电量", "正文", Some(icon));
        assert_eq!(data.uFlags.0, NIF_INFO.0);
        assert_eq!(data.uID, 7);
        assert_ne!(
            data.dwInfoFlags.0 & NIIF_USER.0,
            0,
            "必须用 NIIF_USER 指定独立通知图标"
        );
        assert_ne!(
            data.dwInfoFlags.0 & NIIF_LARGE_ICON.0,
            0,
            "必须用大图标档"
        );
        assert_eq!(data.hBalloonIcon, icon, "通知图标应是传入的软件图标");
        // SAFETY: 图标由本测试创建，只释放一次。
        unsafe {
            let _ = DestroyIcon(icon);
        }
    }

    /// 拿不到软件图标时退回系统信息图标，不能把空句柄配 NIIF_USER 发出去。
    #[test]
    fn balloon_falls_back_to_info_icon_without_app_icon() {
        let data = balloon_data(HWND::default(), 7, "低电量", "正文", None);
        assert_eq!(data.dwInfoFlags.0, NIIF_INFO.0);
        assert!(data.hBalloonIcon.is_invalid());
    }
}

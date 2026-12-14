//! Win11 风格的自绘托盘菜单。
//!
//! 这是一个**分层窗口**：系统原生 `TrackPopupMenuEx` 只能给出方角、无图标的
//! 旧式菜单，无法做出任务栏 jump list 的「圆角卡片 + 图标列 + 勾选态 + 滑入」。
//! 本模块只负责菜单的外观与交互；菜单项、命令号与勾选状态由调用方提供。
//!
//! # 非模态
//!
//! 右键回调只向宿主投递一条命令，**先返回**；菜单在宿主消息循环线程收到命令时
//! 创建，入场动画在创建调用里同步跑完，随后菜单消息由宿主的消息循环继续派发。
//! 不会在右键处理里跑 `PeekMessage` / `GetMessage` 自建模态循环。
//!
//! 入场 / 收起每帧只调一次 `UpdateLayeredWindow`（`pptDst` 同时移动窗口），
//! 不逐帧重绘、也不重复 `SetWindowPos`，与 Barline 的做法一致。
//!
//! # 关闭
//!
//! 不使用 `SetCapture`。点菜单外由 `WM_ACTIVATE(WA_INACTIVE)` 触发收起，那一次
//! 点击照常落到下层窗口；卡片外的阴影区域 `WM_NCHITTEST` 返回 `HTTRANSPARENT`。
//! 动画没跑完前收到的关闭消息一律忽略（`ready` 标志），避免 use-after-free。

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetMonitorInfoW,
    MonitorFromPoint, SelectObject, ValidateRect, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
    BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Graphics::GdiPlus::{
    GdipCreateFontFamilyFromName, GdiplusStartup, GdiplusStartupInput, GdiplusStartupOutput,
    GpFontFamily, Ok as GdiplusOk,
};
use windows::Win32::Graphics::Imaging::{
    IWICBitmap, IWICImagingFactory, CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA,
    WICBitmapCacheOnLoad,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    REG_VALUE_TYPE,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME,
    VK_RETURN, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetSystemMetrics,
    GetWindowLongPtrW, GetWindowRect, IDC_ARROW, LoadCursorW, PostMessageW, RegisterClassW,
    SetCursor, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    UpdateLayeredWindow, CREATESTRUCTW, GWLP_USERDATA, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST,
    SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOW, ULW_ALPHA, WA_INACTIVE,
    WM_ACTIVATE, WM_CLOSE, WM_COMMAND, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST, WM_PAINT, WM_SETCURSOR, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// `WM_MOUSELEAVE`（windows crate 未导出该常量）。
const WM_MOUSELEAVE: u32 = 0x02A3;

use crate::logging;

/// 菜单窗口类名；测试与截图脚本按它查找窗口。
pub const MENU_CLASS: &str = "PowerHub.TrayMenu";

/// 阴影厚度（逻辑像素，按 DPI 缩放）。
const SHADOW: f32 = 10.0;

/// 卡片圆角。
const RADIUS: f32 = 8.0;

/// 行高。
const ROW_HEIGHT: f32 = 36.0;

/// 菜单正文与图标的字号（与主界面 14 / 16 对齐）。
const UI_FONT_PX: f32 = 14.0;
const ICON_FONT_PX: f32 = 16.0;

/// 左右内边距。
const SIDE_PADDING: f32 = 16.0;

/// 图标槽宽。
const ICON_SLOT: f32 = 20.0;

/// 图标与文字的间隔。
const ICON_GAP: f32 = 14.0;

/// 卡片上下内边距。
const CARD_PADDING: f32 = 4.0;

/// 分隔线高度。
const SEPARATOR_HEIGHT: f32 = 8.0;

/// 托盘菜单与可用区边缘的间距。
const EDGE_GAP: f32 = 4.0;

/// 入场 / 收起的时长与硬上限倍数。
const ENTER_MS: u64 = 180;
const LEAVE_MS: u64 = 110;
const ANIMATION_LIMIT: u32 = 3;

/// 颜色按 Windows 菜单的中性灰，不跟随壁纸。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuTheme {
    /// 浅色。
    Light,
    /// 深色。
    Dark,
    /// 跟随系统应用主题。
    System,
}

/// 一行菜单项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    /// 行文字。
    pub label: String,
    /// 左侧图标码位（`Segoe Fluent Icons`），例如 `E80F`。
    pub icon: Option<String>,
    /// 点击后回投给宿主的命令号；0 表示只读。
    pub command: u32,
    /// 是否可点击；版本行固定为 false。
    pub enabled: bool,
    /// 是否画勾选态（开关项）。
    pub checked: bool,
    /// 本行之前是否插一条分隔线。
    pub separator_before: bool,
}

impl MenuItem {
    /// 构造一个普通可点击行。
    #[must_use]
    pub fn action(label: &str, icon: &str, command: u32) -> Self {
        Self {
            label: label.to_string(),
            icon: Some(icon.to_string()),
            command,
            enabled: true,
            checked: false,
            separator_before: false,
        }
    }

    /// 构造只读行（版本号）。
    #[must_use]
    pub fn readonly(label: &str, icon: &str) -> Self {
        Self {
            label: label.to_string(),
            icon: Some(icon.to_string()),
            command: 0,
            enabled: false,
            checked: false,
            separator_before: false,
        }
    }
}

/// 一次弹出的完整菜单描述。
#[derive(Debug, Clone)]
pub struct MenuSpec {
    /// 明暗主题；`System` 在创建时读取系统应用主题。
    pub theme: MenuTheme,
    /// 勾选态的强调色；`None` 使用 Windows 蓝色。
    pub accent: Option<u32>,
    /// 从上到下的行。
    pub items: Vec<MenuItem>,
}

/// 屏幕可用区（物理像素）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScreenRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// 一行在卡片内的纵向位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RowRect {
    index: usize,
    top: i32,
    height: i32,
}

/// 菜单卡片的纯布局结果。
#[derive(Debug, Clone, PartialEq)]
struct MenuMetrics {
    card_w: i32,
    card_h: i32,
    rows: Vec<RowRect>,
    separator_y: Option<i32>,
    scale: f32,
}

impl MenuMetrics {
    fn row_at(&self, y: i32) -> Option<usize> {
        self.rows
            .iter()
            .find(|row| y >= row.top && y < row.top + row.height)
            .map(|row| row.index)
    }
}

/// 当前菜单窗口句柄；再次右键时用它立即销毁旧菜单。
static CURRENT: AtomicIsize = AtomicIsize::new(0);

/// GDI+ 进程级令牌。菜单线程反复创建，启动一次即可。
static GDI_TOKEN: OnceLock<Option<usize>> = OnceLock::new();

/// 菜单窗口类是否已注册。
static CLASS_REGISTERED: OnceLock<bool> = OnceLock::new();

/// 启动 GDI+；返回进程级令牌（全进程只启动一次，图标渲染共用）。
pub(crate) fn gdiplus_token() -> Option<usize> {
    let slot = GDI_TOKEN.get_or_init(|| {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: BOOL(0),
            SuppressExternalCodecs: BOOL(0),
        };
        let mut token = 0usize;
        let mut output = GdiplusStartupOutput::default();
        // SAFETY: input / output 都是本函数持有的完整结构；token 由 GDI+ 写出。
        let status = unsafe { GdiplusStartup(&mut token, &input, &mut output) };
        if status == GdiplusOk {
            Some(token)
        } else {
            logging::note(
                ph_core::LOG_FILE_NAME,
                "菜单",
                &format!("GDI+ 初始化失败：{status:?}"),
            );
            None
        }
    });
    *slot
}

// 当前线程是否已初始化 COM（菜单的 WIC 工厂需要）。
thread_local! {
    static COM_READY: Cell<bool> = const { Cell::new(false) };
}

/// 初始化调用线程的 COM（STA）；已在同线程初始化过则跳过。
fn ensure_com() {
    COM_READY.with(|ready| {
        if ready.get() {
            return;
        }
        // SAFETY: 无参数；同一线程只初始化一次。
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr.is_ok() {
            ready.set(true);
        } else {
            logging::note(
                ph_core::LOG_FILE_NAME,
                "菜单",
                &format!("COM 初始化失败：{hr:?}"),
            );
        }
    });
}

/// 当前系统是否使用深色应用主题。
///
/// 供托盘图标判断任务栏底色；`theme = system` 时才需要问它。
#[must_use]
pub fn system_is_dark() -> bool {
    let subkey = to_utf16("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let value = to_utf16("AppsUseLightTheme");
    let mut key = HKEY::default();
    // SAFETY: subkey / value 是 NUL 结尾的本地缓冲；key 由系统写出。
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut key,
        )
    };
    if status != windows::Win32::Foundation::ERROR_SUCCESS {
        return false;
    }
    let mut data = 1u32;
    let mut size = 4u32;
    let mut kind = REG_VALUE_TYPE::default();
    // SAFETY: key 有效；data 是 u32，size 是它的字节长度；kind 由系统写出。
    let read = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(value.as_ptr()),
            None,
            Some(&mut kind),
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut size),
        )
    };
    // SAFETY: key 来自 RegOpenKeyExW，只关闭一次。
    unsafe {
        let _ = RegCloseKey(key);
    }
    read == windows::Win32::Foundation::ERROR_SUCCESS && kind == REG_DWORD && data == 0
}

/// 注册分层菜单窗口类。
fn ensure_class() -> bool {
    *CLASS_REGISTERED.get_or_init(|| {
        // SAFETY: 无参数；返回本进程模块句柄。
        let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else {
            return false;
        };
        // 窗口类必须带箭头光标：没有 hCursor 时，窗口出现后系统可能把
        // 「正在启动」的等待圈一直留在屏幕上，表现为右键菜单出来后鼠标一直转圈。
        let arrow = unsafe { LoadCursorW(None, IDC_ARROW) }.ok();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(menu_wndproc),
            hInstance: instance.into(),
            hCursor: arrow.unwrap_or_default(),
            lpszClassName: w!("PowerHub.TrayMenu"),
            ..Default::default()
        };
        // SAFETY: wc 已完整初始化；类名是静态宽字符串。
        let atom = unsafe { RegisterClassW(&wc) };
        if atom == 0 {
            let error = crate::win::last_error_code();
            // 1410 = 类已存在（例如上次菜单线程刚注册），不算失败。
            return error == 1410;
        }
        true
    })
}

/// UTF-16 NUL 结尾缓冲。
pub(crate) fn to_utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 计算卡片宽度（纯函数，宽度以物理像素计）。
fn card_width_for(longest_text: f32, scale: f32) -> i32 {
    let chrome = (SIDE_PADDING + ICON_SLOT + ICON_GAP + SIDE_PADDING) * scale;
    let wanted = (chrome + longest_text).ceil();
    let min = (224.0 * scale).round() as i32;
    let max = (320.0 * scale).round() as i32;
    wanted.clamp(min as f32, max as f32) as i32
}

/// 计算行布局（纯函数）。
fn layout_rows(items: &[MenuItem], scale: f32) -> MenuMetrics {
    let row_h = (ROW_HEIGHT * scale).round() as i32;
    let pad = (CARD_PADDING * scale).round() as i32;
    let sep_h = (SEPARATOR_HEIGHT * scale).round() as i32;
    let mut y = pad;
    let mut rows = Vec::with_capacity(items.len());
    let mut separator_y = None;
    for (index, item) in items.iter().enumerate() {
        if item.separator_before {
            y += sep_h;
            separator_y = Some(y - sep_h / 2);
        }
        rows.push(RowRect {
            index,
            top: y,
            height: row_h,
        });
        y += row_h;
    }
    MenuMetrics {
        card_w: 0,
        card_h: y + pad,
        rows,
        separator_y,
        scale,
    }
}

/// 把 `value` 夹到闭区间；区间非法时取低端，绝不 panic。
fn fit(value: i32, min: i32, max: i32) -> i32 {
    if max < min {
        min
    } else {
        value.max(min).min(max)
    }
}

/// 以光标为锚点摆放卡片（纯函数），返回卡片左上角的屏幕坐标。
///
/// 遵循 Windows 原生菜单惯例，三级决策、每级只看一次，绝不迭代：
/// 1. 右下展开：卡片左上角 = 光标 + [`EDGE_GAP`]，两个方向各自独立判断；
/// 2. 该方向放不下就翻到对侧：横向贴光标左侧，纵向贴光标上方；
/// 3. 翻转后仍越界就夹进可用区，四边各留 [`EDGE_GAP`]。
///
/// 横向与纵向互不影响：右边放不下只翻转横向，纵向仍向下展开。
/// 决策只走一遍，因此在屏幕边缘不会来回振荡（浮层安全的「翻转必有终态」）。
fn place_card(work: ScreenRect, card_w: i32, card_h: i32, cursor: POINT) -> (i32, i32) {
    let gap = EDGE_GAP.round() as i32;
    let min_x = work.left + gap;
    let max_x = work.right - gap - card_w;
    let min_y = work.top + gap;
    let max_y = work.bottom - gap - card_h;
    // 向右下展开：左 / 上边贴光标 + 间距。
    let open_x = cursor.x + gap;
    let open_y = cursor.y + gap;
    // 翻转到光标左侧 / 上方：右 / 下边贴光标 - 间距。
    let flip_x = cursor.x - gap - card_w;
    let flip_y = cursor.y - gap - card_h;
    // 展开侧完整落在可用区内才用它；否则翻到对侧，仍越界则夹取（fit 处理区间非法）。
    let x = if open_x >= min_x && open_x <= max_x {
        open_x
    } else {
        fit(flip_x, min_x, max_x)
    };
    let y = if open_y >= min_y && open_y <= max_y {
        open_y
    } else {
        fit(flip_y, min_y, max_y)
    };
    (x, y)
}

/// 取鼠标所在显示器的可用区。
fn work_area_for(cursor: POINT) -> ScreenRect {
    // SAFETY: cursor 是值类型；MonitorFromPoint 不失败返回空句柄，随后 GetMonitorInfoW 校验。
    let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: monitor 由系统返回；info 已给出 cbSize，函数写回工作区。
    if !monitor.is_invalid() && unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return ScreenRect {
            left: info.rcWork.left,
            top: info.rcWork.top,
            right: info.rcWork.right,
            bottom: info.rcWork.bottom,
        };
    }
    // SAFETY: 无参数，返回主屏尺寸（像素）。
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    // SAFETY: 同上。
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    ScreenRect {
        left: 0,
        top: 0,
        right: width.max(1),
        bottom: height.max(1),
    }
}

/// 取显示器 DPI 缩放；失败按 100%。
fn scale_for(cursor: POINT) -> f32 {
    // SAFETY: cursor 是值类型；失败返回空句柄。
    let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
    let mut x = 96u32;
    let mut y = 96u32;
    // SAFETY: monitor 由系统返回；x / y 由函数写出；失败时保留 96。
    if !monitor.is_invalid()
        && unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) }.is_ok()
    {
        return (x as f32 / 96.0).clamp(1.0, 2.0);
    }
    1.0
}

/// 菜单文字字体（DirectWrite 文本格式）。
struct Fonts {
    ui: IDWriteTextFormat,
    icon: IDWriteTextFormat,
}

impl Fonts {
    fn new(dwrite: &IDWriteFactory, scale: f32) -> Option<Self> {
        let ui = create_format(
            dwrite,
            &[w!("Segoe UI Variable Text"), w!("Segoe UI"), w!("Microsoft YaHei UI")],
            (UI_FONT_PX * scale).max(12.0),
            false,
        )?;
        let icon = create_format(
            dwrite,
            &[
                w!("Segoe Fluent Icons"),
                w!("Segoe MDL2 Assets"),
                w!("Segoe UI Symbol"),
            ],
            (ICON_FONT_PX * scale).max(13.0),
            true,
        )?;
        Some(Self { ui, icon })
    }

    /// 一次测量所有菜单文案的宽度（DIP = 物理像素）。
    fn measure_widths(
        &self,
        dwrite: &IDWriteFactory,
        labels: &[&str],
        scale: f32,
    ) -> Vec<f32> {
        let mut widths = vec![0.0; labels.len()];
        for (index, text) in labels.iter().enumerate() {
            let wide: Vec<u16> = text.encode_utf16().collect();
            // SAFETY: wide 生命周期覆盖调用；文本格式由本结构持有。
            let Ok(layout) = (unsafe {
                dwrite.CreateTextLayout(&wide, &self.ui, 1000.0 * scale, 100.0 * scale)
            }) else {
                continue;
            };
            let mut metrics = DWRITE_TEXT_METRICS::default();
            // SAFETY: metrics 由 GetMetrics 写出。
            if unsafe { layout.GetMetrics(&mut metrics) }.is_ok()
                && metrics.widthIncludingTrailingWhitespace.is_finite()
            {
                widths[index] = metrics.widthIncludingTrailingWhitespace.max(0.0);
            }
        }
        widths
    }
}

/// 按候选字体族创建 DirectWrite 文本格式，首个可用者胜出。
fn create_format(
    dwrite: &IDWriteFactory,
    families: &[PCWSTR],
    size: f32,
    centered: bool,
) -> Option<IDWriteTextFormat> {
    let locale = w!("zh-CN");
    for family in families {
        // SAFETY: 字体族与 locale 都是静态宽字符串；失败时换下一候选。
        let Ok(format) = (unsafe {
            dwrite.CreateTextFormat(
                *family,
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                locale,
            )
        }) else {
            continue;
        };
        // SAFETY: format 刚创建；以下只改排版属性。
        unsafe {
            let _ = format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let _ = format.SetTextAlignment(if centered {
                DWRITE_TEXT_ALIGNMENT_CENTER
            } else {
                DWRITE_TEXT_ALIGNMENT_LEADING
            });
            let _ = format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        }
        return Some(format);
    }
    None
}

/// 创建字体族，按候选名逐级回退。
pub(crate) fn create_family(candidates: &[&str]) -> Option<*mut GpFontFamily> {
    for name in candidates {
        let wide = to_utf16(name);
        let mut family = std::ptr::null_mut();
        // SAFETY: wide 是 NUL 结尾缓冲；family 由 GDI+ 写出。
        let status = unsafe {
            GdipCreateFontFamilyFromName(PCWSTR(wide.as_ptr()), std::ptr::null_mut(), &mut family)
        };
        if status == GdiplusOk && !family.is_null() {
            return Some(family);
        }
    }
    None
}

/// Direct2D / DirectWrite / WIC 工厂。
struct D2d {
    factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    wic: IWICImagingFactory,
}

impl D2d {
    fn new() -> windows::core::Result<Self> {
        // SAFETY: 枚举都是常量；工厂由 COM 引用计数管理。
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        // SAFETY: 共享工厂；返回对象由本结构持有。
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        // SAFETY: CLSID_WICImagingFactory 是系统注册的进程内组件；调用线程已初始化 COM。
        let wic: IWICImagingFactory =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? };
        Ok(Self {
            factory,
            dwrite,
            wic,
        })
    }
}

/// WIC PBGRA 渲染目标 + 与它共享像素的 DIB，用于 `UpdateLayeredWindow`。
///
/// 与 Barline 的菜单一致：形状与文字由 Direct2D / DirectWrite 绘制到
/// PM 位图，再拷进顶朝下 DIB；`UpdateLayeredWindow` 需要预乘 alpha，
/// 因此像素格式固定 `GUID_WICPixelFormat32bppPBGRA` + `D2D1_ALPHA_MODE_PREMULTIPLIED`。
struct Surface {
    _d2d: D2d,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut c_void,
    width: i32,
    height: i32,
    bitmap: IWICBitmap,
    rt: ID2D1RenderTarget,
    brushes: Vec<(u32, ID2D1SolidColorBrush)>,
}

impl Surface {
    fn new(d2d: D2d, width: i32, height: i32) -> Option<Self> {
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width;
        bmi.bmiHeader.biHeight = -height;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = 0; // BI_RGB
        let mut bits = std::ptr::null_mut();
        // SAFETY: bmi 完整；bits 由 CreateDIBSection 写出，绑定到位图生命周期。
        let dc = unsafe { CreateCompatibleDC(None) };
        if dc.is_invalid() {
            return None;
        }
        // SAFETY: dc 有效；bmi / bits 由本函数持有。
        let bmp = match unsafe { CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) } {
            Ok(bmp) => bmp,
            Err(_) => {
                // SAFETY: dc 由本函数创建，只删除一次。
                unsafe {
                    let _ = DeleteDC(dc);
                }
                return None;
            }
        };
        // SAFETY: dc 与 bmp 有效；old 由 GDI 返回。
        let old = unsafe { SelectObject(dc, HGDIOBJ(bmp.0)) };
        // SAFETY: 宽高来自布局（≥1）；像素格式 GUID 是静态常量。
        let bitmap = match unsafe {
            d2d.wic.CreateBitmap(
                width.max(1) as u32,
                height.max(1) as u32,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            )
        } {
            Ok(bitmap) => bitmap,
            Err(_) => {
                // SAFETY: 已创建资源各释放一次。
                unsafe {
                    let _ = SelectObject(dc, old);
                    let _ = DeleteObject(HGDIOBJ(bmp.0));
                    let _ = DeleteDC(dc);
                }
                return None;
            }
        };
        // 坐标已是物理像素，渲染目标 DPI 固定 96，避免高 DPI 下再乘一次缩放。
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        // SAFETY: bitmap 有效；props 在栈上；WIC 渲染目标必须用 PREMULTIPLIED。
        let rt = match unsafe { d2d.factory.CreateWicBitmapRenderTarget(&bitmap, &props) } {
            Ok(rt) => rt,
            Err(_) => {
                // SAFETY: 已创建资源各释放一次。
                unsafe {
                    let _ = SelectObject(dc, old);
                    let _ = DeleteObject(HGDIOBJ(bmp.0));
                    let _ = DeleteDC(dc);
                }
                return None;
            }
        };
        // SAFETY: rt 刚创建；WIC 渲染目标不支持 ClearType，必须显式改灰度抗锯齿。
        unsafe {
            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        Some(Self {
            _d2d: d2d,
            dc,
            bmp,
            old,
            bits,
            width,
            height,
            bitmap,
            rt,
            brushes: Vec::new(),
        })
    }

    /// 取（或创建）一个实色笔刷；随 Surface 一起释放。
    fn brush(&mut self, color: u32) -> Option<ID2D1SolidColorBrush> {
        if let Some((_, brush)) = self.brushes.iter().find(|(key, _)| *key == color) {
            return Some(brush.clone());
        }
        let rt = self.rt.clone();
        let fill = color_f(color);
        // SAFETY: fill 在栈上；brushproperties 传 None 为默认。
        let brush = unsafe { rt.CreateSolidColorBrush(&fill, None) }.ok()?;
        if self.brushes.len() >= 32 {
            self.brushes.clear();
        }
        self.brushes.push((color, brush.clone()));
        Some(brush)
    }

    fn fill_rounded(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: u32) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let rect = rounded_rect(x, y, w, h, radius);
        // SAFETY: rect 在栈上；brush 与渲染目标绑定。
        unsafe {
            self.rt.FillRoundedRectangle(&rect, &brush);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_rounded(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: u32,
        width: f32,
    ) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let rect = rounded_rect(x, y, w, h, radius);
        // SAFETY: rect 在栈上；brush 与渲染目标绑定；strokestyle 传 None 为默认。
        unsafe {
            self.rt
                .DrawRoundedRectangle(&rect, &brush, width, None::<&ID2D1StrokeStyle>);
        }
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        let Some(brush) = self.brush(color) else {
            return;
        };
        let rect = d2d_rect(x, y, w, h);
        // SAFETY: rect 在栈上；brush 与渲染目标绑定。
        unsafe {
            self.rt.FillRectangle(&rect, &brush);
        }
    }

    /// 画一行文字；`icon` 为 true 时用居中的图标格式。
    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        fonts: &Fonts,
        icon: bool,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: u32,
    ) {
        if text.is_empty() {
            return;
        }
        let Some(brush) = self.brush(color) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let format = if icon { &fonts.icon } else { &fonts.ui };
        let rect = d2d_rect(x, y, w, h);
        // SAFETY: wide 在调用期间存活；format 由 fonts 持有；rect 在栈上。
        unsafe {
            self.rt.DrawText(
                &wide,
                format,
                &rect,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    /// 把 WIC 位图的 BGRA 像素复制到 DIB。
    fn sync_pixels(&self) -> bool {
        if self.bits.is_null() {
            return false;
        }
        // SAFETY: Lock 传 null rect = 整张位图；flags=1 = WICBitmapLockRead。
        let lock = match unsafe { self.bitmap.Lock(std::ptr::null(), 1) } {
            Ok(lock) => lock,
            Err(_) => return false,
        };
        let mut buf_size = 0u32;
        let mut src: *mut u8 = std::ptr::null_mut();
        // SAFETY: lock 有效；输出指针在 lock 存活期间有效。
        if unsafe { lock.GetDataPointer(&mut buf_size, &mut src) }.is_err() || src.is_null() {
            return false;
        }
        // SAFETY: lock 有效；stride 由 WIC 给出。
        let Ok(src_stride) = (unsafe { lock.GetStride() }) else {
            return false;
        };
        let src_stride = src_stride as usize;
        let dst_stride = (self.width * 4) as usize;
        let row_bytes = dst_stride.min(src_stride);
        // SAFETY: 源缓冲由 WIC 锁定；目标缓冲由 DIB 分配。
        unsafe {
            for row in 0..self.height as usize {
                std::ptr::copy_nonoverlapping(
                    src.add(row * src_stride),
                    (self.bits as *mut u8).add(row * dst_stride),
                    row_bytes,
                );
            }
        }
        true
    }

    /// 把 DIB 内容提交给分层窗口。`pptDst` 同时移动窗口，动画每帧只调这一处，
    /// 不再叠一次 `SetWindowPos`（重复置顶会拖慢帧并让动画看起来断成两段）。
    fn present_at(&self, hwnd: HWND, x: i32, y: i32, alpha: u8) -> bool {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let dst = POINT { x, y };
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let src = POINT { x: 0, y: 0 };
        // SAFETY: self.dc 是有效内存 DC；dst / src / size / blend 都在本函数栈上。
        let result = unsafe {
            UpdateLayeredWindow(
                hwnd,
                HDC::default(),
                Some(&dst),
                Some(&size),
                self.dc,
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        };
        result.is_ok()
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: 所有句柄都由本结构创建；先恢复旧对象再删除位图，最后删 DC。
        unsafe {
            let _ = SelectObject(self.dc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.bmp.0));
            let _ = DeleteDC(self.dc);
        }
    }
}

/// 菜单配色。
#[derive(Debug, Clone, Copy)]
struct Palette {
    card: u32,
    border: u32,
    text: u32,
    icon: u32,
    disabled: u32,
    hover: u32,
    separator: u32,
    accent: u32,
}

impl Palette {
    fn new(dark: bool, accent: Option<u32>) -> Self {
        if dark {
            Self {
                card: argb(240, 32, 32, 32),
                border: argb(23, 255, 255, 255),
                text: argb(255, 255, 255, 255),
                icon: argb(255, 255, 255, 255),
                disabled: argb(112, 255, 255, 255),
                hover: argb(23, 255, 255, 255),
                separator: argb(18, 255, 255, 255),
                accent: accent.unwrap_or(argb(255, 0x4c, 0xc2, 0xff)),
            }
        } else {
            Self {
                card: argb(247, 245, 245, 245),
                border: argb(20, 0, 0, 0),
                text: argb(255, 26, 26, 26),
                icon: argb(183, 0, 0, 0),
                disabled: argb(105, 0, 0, 0),
                hover: argb(13, 0, 0, 0),
                separator: argb(15, 0, 0, 0),
                accent: accent.unwrap_or(argb(255, 0x00, 0x67, 0xc0)),
            }
        }
    }
}

/// ARGB 颜色。
const fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// ARGB 整数 → Direct2D 颜色（直通 alpha，由渲染目标自行预乘）。
fn color_f(color: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((color >> 16) & 0xFF) as f32 / 255.0,
        g: ((color >> 8) & 0xFF) as f32 / 255.0,
        b: (color & 0xFF) as f32 / 255.0,
        a: ((color >> 24) & 0xFF) as f32 / 255.0,
    }
}

/// 矩形 → `D2D_RECT_F`。
fn d2d_rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

/// 构造圆角矩形。
fn rounded_rect(x: f32, y: f32, w: f32, h: f32, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: d2d_rect(x, y, w, h),
        radiusX: radius,
        radiusY: radius,
    }
}

/// 绘制一帧菜单（Direct2D，与 Barline 的 flyout 画法一致）。
fn draw_menu(
    surface: &mut Surface,
    fonts: &Fonts,
    spec: &MenuSpec,
    metrics: &MenuMetrics,
    palette: Palette,
    hover: Option<usize>,
    keyboard_selected: Option<usize>,
) {
    let scale = metrics.scale;
    let w = metrics.card_w as f32;
    let h = metrics.card_h as f32;
    let shadow = SHADOW * scale;
    let radius = RADIUS * scale;
    // SAFETY: 渲染目标有效；BeginDraw / Clear 配对。
    unsafe {
        surface.rt.BeginDraw();
        surface.rt.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));
    }
    // 阴影：7 层逐渐外扩的极淡圆角矩形，只留贴边一圈，和 Barline 一致。
    let steps = 7;
    for i in (0..steps).rev() {
        let t = i as f32 / (steps - 1) as f32;
        let grow = 1.0 * scale + (shadow - 1.0 * scale) * t;
        let alpha = (1.0 + 3.0 * (1.0 - t)) as u8;
        surface.fill_rounded(
            shadow - grow,
            shadow - grow,
            w + 2.0 * grow,
            h + 2.0 * grow,
            radius + grow,
            argb(alpha, 0, 0, 0),
        );
    }
    // 卡片与 1px 边框。
    surface.fill_rounded(shadow, shadow, w, h, radius, palette.card);
    surface.stroke_rounded(
        shadow,
        shadow,
        w,
        h,
        radius,
        palette.border,
        scale.max(1.0),
    );
    // 分隔线。
    if let Some(sep_y) = metrics.separator_y {
        let thickness = scale.max(1.0);
        let y = shadow + sep_y as f32 - thickness / 2.0;
        surface.fill_rect(
            shadow + SIDE_PADDING * scale,
            y,
            w - 2.0 * SIDE_PADDING * scale,
            thickness,
            palette.separator,
        );
    }
    for row in &metrics.rows {
        let Some(item) = spec.items.get(row.index) else {
            continue;
        };
        let top = shadow + row.top as f32;
        let row_h = row.height as f32;
        let active = item.enabled
            && (hover == Some(row.index)
                || (keyboard_selected == Some(row.index) && hover.is_none()));
        if active {
            surface.fill_rounded(
                shadow + 4.0 * scale,
                top + 2.0 * scale,
                w - 8.0 * scale,
                row_h - 4.0 * scale,
                4.0 * scale,
                palette.hover,
            );
        }
        let icon_color = if item.enabled {
            palette.icon
        } else {
            palette.disabled
        };
        let text_color = if item.enabled {
            palette.text
        } else {
            palette.disabled
        };
        let icon_x = shadow + SIDE_PADDING * scale;
        let icon_w = ICON_SLOT * scale;
        if item.checked {
            surface.draw_text(
                fonts,
                true,
                "\u{E73E}",
                icon_x,
                top,
                icon_w,
                row_h,
                palette.accent,
            );
        } else if let Some(icon) = &item.icon {
            surface.draw_text(
                fonts,
                true,
                icon,
                icon_x,
                top,
                icon_w,
                row_h,
                icon_color,
            );
        }
        let text_x = shadow + (SIDE_PADDING + ICON_SLOT + ICON_GAP) * scale;
        let text_w = w - (SIDE_PADDING + ICON_SLOT + ICON_GAP + SIDE_PADDING) * scale;
        surface.draw_text(
            fonts,
            false,
            &item.label,
            text_x,
            top,
            text_w,
            row_h,
            text_color,
        );
    }
    // SAFETY: 与 BeginDraw 配对；错误只记日志，菜单仍可关闭。
    if let Err(error) = unsafe { surface.rt.EndDraw(None, None) } {
        logging::note(
            ph_core::LOG_FILE_NAME,
            "菜单",
            &format!("菜单 EndDraw 失败：{error}"),
        );
    }
}

/// 菜单窗口的运行状态。
struct MenuState {
    hwnd: HWND,
    owner: HWND,
    spec: MenuSpec,
    metrics: MenuMetrics,
    fonts: Fonts,
    surface: Surface,
    palette: Palette,
    /// 最终位置（窗口左上角，含阴影）。
    final_x: i32,
    final_y: i32,
    /// 入场起点纵坐标。
    start_y: i32,
    /// 当前窗口左上角（动画每帧更新，作为 UpdateLayeredWindow 的 pptDst）。
    current_x: i32,
    current_y: i32,
    /// 菜单从下方升起还是从上方降下。
    from_below: bool,
    hover: Option<usize>,
    pressed: Option<usize>,
    selected: Option<usize>,
    keyboard: bool,
    ready: bool,
    closing: bool,
    /// 入场动画期间收到的关闭请求；动画结束后再销毁，避免 UAF。
    pending_close: bool,
    tracking: bool,
}

impl MenuState {
    /// 只重画内容并同步像素，不提交窗口位置。
    fn paint(&mut self) {
        draw_menu(
            &mut self.surface,
            &self.fonts,
            &self.spec,
            &self.metrics,
            self.palette,
            self.hover,
            if self.keyboard { self.selected } else { None },
        );
        let _ = self.surface.sync_pixels();
    }

    fn present_at(&self, x: i32, y: i32, alpha: u8) {
        let _ = self.surface.present_at(self.hwnd, x, y, alpha);
    }

    /// 交互重绘（hover / 键盘选中 / 鼠标离开）：内容变了才重画并提交。
    fn render(&mut self, alpha: u8) {
        self.paint();
        self.present_at(self.current_x, self.current_y, alpha);
    }

    fn set_window_pos(&self, x: i32, y: i32) {
        // SAFETY: hwnd 有效；只用于首尾强制置顶与合成，动画帧不调用。
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                self.surface.width,
                self.surface.height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    /// 入场动画：每帧只更新 `pptDst`，不逐帧重绘，也不重复置顶。
    fn run_open_animation(&mut self, start: Instant) {
        let duration = Duration::from_millis(ENTER_MS);
        let guard = duration * ANIMATION_LIMIT;
        let mut frames = 0u32;
        let mut worst = Duration::from_millis(0);
        loop {
            let frame_start = Instant::now();
            let t = (start.elapsed().as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
            self.current_y =
                self.start_y + ((self.final_y - self.start_y) as f32 * eased).round() as i32;
            self.current_x = self.final_x;
            self.present_at(self.current_x, self.current_y, 255);
            frames += 1;
            worst = worst.max(frame_start.elapsed());
            if t >= 1.0 || start.elapsed() >= guard {
                break;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        self.current_x = self.final_x;
        self.current_y = self.final_y;
        self.set_window_pos(self.current_x, self.current_y);
        self.present_at(self.current_x, self.current_y, 255);
        logging::note(
            ph_core::LOG_FILE_NAME,
            "菜单",
            &format!(
                "菜单入场：{frames} 帧 / {} ms（单帧最慢 {} ms）",
                start.elapsed().as_millis(),
                worst.as_millis()
            ),
        );
    }

    /// 显示后跑入场动画。
    fn begin(&mut self) -> bool {
        if CURRENT.load(Ordering::Acquire) != self.hwnd.0 as isize {
            return false;
        }
        self.current_x = self.final_x;
        self.current_y = self.start_y;
        self.paint();
        self.set_window_pos(self.current_x, self.current_y);
        self.present_at(self.current_x, self.current_y, 255);
        // 入场前先清一次等待圈：窗口刚出现时系统可能还挂着「正在启动」光标。
        set_arrow_cursor();
        // SAFETY: 无参数；把首帧交给 DWM 合成一次。
        unsafe {
            let _ = DwmFlush();
        }
        let start = Instant::now();
        self.run_open_animation(start);
        // 动画期间线程没有处理鼠标消息，收尾再清一次，避免等待圈留到下一次鼠标移动。
        set_arrow_cursor();
        self.ready = true;
        !self.pending_close
    }

    /// 点选某行：先回投命令，再收起。
    fn choose(&mut self, index: usize) {
        let Some(item) = self.spec.items.get(index) else {
            return;
        };
        if !item.enabled || item.command == 0 {
            return;
        }
        logging::note(
            ph_core::LOG_FILE_NAME,
            "菜单",
            &format!("选择 {}", item.label),
        );
        // SAFETY: 只投递消息，不阻塞当前线程。
        unsafe {
            let _ = PostMessageW(
                self.owner,
                WM_COMMAND,
                WPARAM(item.command as usize),
                LPARAM(self.hwnd.0 as isize),
            );
        }
        self.close(true);
    }

    /// 收起。`animate=false` 时立即销毁（再次右键换位置）。
    fn close(&mut self, animate: bool) {
        if self.closing {
            return;
        }
        self.closing = true;
        if !animate || !self.ready {
            // SAFETY: hwnd 有效；销毁会触发 WM_NCDESTROY 释放状态。
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            return;
        }
        let start = Instant::now();
        let duration = Duration::from_millis(LEAVE_MS);
        let guard = duration * ANIMATION_LIMIT;
        let direction = if self.from_below { 1 } else { -1 };
        loop {
            let elapsed = start.elapsed();
            let t = (elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0);
            let eased = t * t;
            let y = self.final_y
                + (direction as f32 * 8.0 * self.metrics.scale * eased).round() as i32;
            let alpha = ((1.0 - t).clamp(0.0, 1.0) * 255.0).round() as u8;
            self.current_x = self.final_x;
            self.current_y = y;
            // 收起动画不改菜单内容，只需带透明度与位置提交，不必每帧重画。
            self.present_at(self.current_x, self.current_y, alpha);
            if t >= 1.0 || elapsed >= guard {
                break;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        // SAFETY: hwnd 有效；动画结束后销毁，触发 WM_NCDESTROY 释放状态。
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }

    /// 键盘：把选中项挪到下一个可点击行。
    fn move_selection(&mut self, delta: i32) {
        let count = self.spec.items.len() as i32;
        if count == 0 {
            return;
        }
        if self.selected.is_none() {
            let start = if delta >= 0 { 0 } else { count - 1 };
            let step = if delta >= 0 { 1 } else { -1 };
            for index in (0..count)
                .map(|offset| start + offset * step)
                .take(count as usize)
            {
                if self
                    .spec
                    .items
                    .get(index as usize)
                    .is_some_and(|item| item.enabled && item.command != 0)
                {
                    self.selected = Some(index as usize);
                    self.keyboard = true;
                    self.hover = None;
                    self.render(255);
                    return;
                }
            }
            return;
        }
        let mut current = self.selected.unwrap_or(0) as i32;
        if current < 0 || current >= count {
            current = 0;
        }
        for _ in 0..count {
            current += delta;
            if current < 0 {
                current = count - 1;
            } else if current >= count {
                current = 0;
            }
            if self
                .spec
                .items
                .get(current as usize)
                .is_some_and(|item| item.enabled && item.command != 0)
            {
                self.selected = Some(current as usize);
                self.keyboard = true;
                self.hover = None;
                self.render(255);
                return;
            }
        }
    }

    /// 键盘 Home / End。
    fn jump_selection(&mut self, end: bool) {
        let count = self.spec.items.len();
        for step in 0..count {
            let index = if end { count - 1 - step } else { step };
            if self
                .spec
                .items
                .get(index)
                .is_some_and(|item| item.enabled && item.command != 0)
            {
                self.selected = Some(index);
                self.keyboard = true;
                self.hover = None;
                self.render(255);
                return;
            }
        }
    }

    fn on_mouse_move(&mut self, x: i32, y: i32) {
        let local_y = y - (SHADOW * self.metrics.scale) as i32;
        let local_x = x - (SHADOW * self.metrics.scale) as i32;
        let inside = local_x >= 0
            && local_x < self.metrics.card_w
            && local_y >= 0
            && local_y < self.metrics.card_h;
        let next = if inside {
            self.metrics
                .row_at(local_y)
                .filter(|index| self.spec.items.get(*index).is_some_and(|item| item.enabled))
        } else {
            None
        };
        if next != self.hover {
            self.hover = next;
            self.keyboard = false;
            self.render(255);
        }
        if !self.tracking {
            let mut track = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: track 完整；hwnd 有效。
            if unsafe { TrackMouseEvent(&mut track) }.is_ok() {
                self.tracking = true;
            }
        }
    }
}

impl Drop for MenuState {
    fn drop(&mut self) {
        if CURRENT.load(Ordering::Acquire) == self.hwnd.0 as isize {
            CURRENT.store(0, Ordering::Release);
        }
    }
}

/// 菜单窗口过程。
unsafe extern "system" fn menu_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        // SAFETY: WM_NCCREATE 的 lp 指向系统提供的 CREATESTRUCTW；参数是本模块的 Box。
        let params = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        let raw = params.lpCreateParams as *mut MenuState;
        // SAFETY: 同一线程；把状态指针挂到窗口句柄上。
        unsafe {
            let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
        }
        return LRESULT(1);
    }
    if msg == WM_NCDESTROY {
        // SAFETY: 取回本模块 Box；只释放一次。
        let raw = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) } as *mut MenuState;
        if !raw.is_null() {
            // SAFETY: 指针来自 open 的 Box::into_raw，且只在这里释放。
            unsafe {
                drop(Box::from_raw(raw));
            }
        }
        // SAFETY: 未处理消息交回默认过程。
        return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    }
    // SAFETY: 状态指针由 WM_NCCREATE 写入，窗口销毁前一直有效。
    let raw = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut MenuState;
    if raw.is_null() {
        // SAFETY: 未处理消息交回默认过程。
        return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    }
    // SAFETY: raw 指向存活到 WM_NCDESTROY 的 Box。
    let state = unsafe { &mut *raw };
    match msg {
        WM_ACTIVATE => {
            if (wp.0 as u32) & 0xFFFF == WA_INACTIVE && state.ready && !state.closing {
                state.close(true);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lp.0 as i32) & 0xFFFF;
            let y = ((lp.0 as i32) >> 16) & 0xFFFF;
            state.on_mouse_move(sign_extend_16(x), sign_extend_16(y));
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            state.tracking = false;
            if state.hover.is_some() {
                state.hover = None;
                state.render(255);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = sign_extend_16((lp.0 as i32) & 0xFFFF);
            let y = sign_extend_16(((lp.0 as i32) >> 16) & 0xFFFF);
            let local_y = y - (SHADOW * state.metrics.scale) as i32;
            let local_x = x - (SHADOW * state.metrics.scale) as i32;
            state.pressed = if local_x >= 0
                && local_x < state.metrics.card_w
                && local_y >= 0
                && local_y < state.metrics.card_h
            {
                state.metrics.row_at(local_y)
            } else {
                None
            };
            state.keyboard = false;
            // SAFETY: hwnd 有效；鼠标按下时把焦点收进菜单。
            unsafe {
                let _ = SetFocus(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = sign_extend_16((lp.0 as i32) & 0xFFFF);
            let y = sign_extend_16(((lp.0 as i32) >> 16) & 0xFFFF);
            let local_y = y - (SHADOW * state.metrics.scale) as i32;
            let local_x = x - (SHADOW * state.metrics.scale) as i32;
            let up = if local_x >= 0
                && local_x < state.metrics.card_w
                && local_y >= 0
                && local_y < state.metrics.card_h
            {
                state.metrics.row_at(local_y)
            } else {
                None
            };
            let chosen = if up == state.pressed { up } else { None };
            state.pressed = None;
            if let Some(index) = chosen {
                // choose 内部会跑收起动画并销毁窗口，之后不能再碰 state。
                state.choose(index);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            match wp.0 as u16 {
                code if code == VK_ESCAPE.0 => state.close(true),
                code if code == VK_UP.0 => state.move_selection(-1),
                code if code == VK_DOWN.0 => state.move_selection(1),
                code if code == VK_HOME.0 => state.jump_selection(false),
                code if code == VK_END.0 => state.jump_selection(true),
                code if code == VK_RETURN.0 || code == VK_SPACE.0 => {
                    if let Some(index) = state.selected {
                        state.choose(index);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            // 菜单里没有可编辑控件：只要落在卡片区域就明确设回箭头，
            // 避免系统残留的「正在启动」等待圈在菜单上继续转。
            if (lp.0 as u32 & 0xFFFF) == HTCLIENT {
                set_arrow_cursor();
                LRESULT(1)
            } else {
                // SAFETY: 未处理消息交回默认过程。
                unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
            }
        }
        WM_NCHITTEST => {
            let sx = sign_extend_16((lp.0 as i32) & 0xFFFF);
            let sy = sign_extend_16(((lp.0 as i32) >> 16) & 0xFFFF);
            let mut rect = RECT::default();
            // SAFETY: hwnd 有效；rect 由系统写出。
            let _ = unsafe { GetWindowRect(hwnd, &mut rect) };
            let x = sx - rect.left;
            let y = sy - rect.top;
            let shadow = (SHADOW * state.metrics.scale) as i32;
            if x >= shadow
                && x < shadow + state.metrics.card_w
                && y >= shadow
                && y < shadow + state.metrics.card_h
            {
                return LRESULT(HTCLIENT as isize);
            }
            LRESULT(HTTRANSPARENT as isize)
        }
        WM_PAINT => {
            // 分层窗口靠 UpdateLayeredWindow 呈现；这里只验证，不画。
            // SAFETY: hwnd 有效。
            let _ = unsafe { ValidateRect(hwnd, None) };
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_CLOSE => {
            if !state.ready {
                state.pending_close = true;
                return LRESULT(0);
            }
            state.close(false);
            LRESULT(0)
        }
        _ => {
            // SAFETY: 未处理消息交回默认过程。
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
    }
}

/// 16 位有符号扩展（鼠标坐标在 lParam 的低/高 16 位）。
fn sign_extend_16(value: i32) -> i32 {
    (value as i16) as i32
}

/// 预热 COM、GDI+、窗口类与字体，避免第一次右键才付出初始化开销。
pub fn warm_up() {
    let _ = gdiplus_token();
    ensure_com();
    let _ = ensure_class();
    if let Ok(d2d) = D2d::new() {
        let _ = Fonts::new(&d2d.dwrite, 1.0);
    }
}

/// 丢弃旧菜单（立即销毁，不跑收起动画）。
fn close_now(previous: isize) {
    let hwnd = HWND(previous as *mut c_void);
    // SAFETY: 旧窗口在调用线程上创建；先标 closing，防止销毁过程里 WM_ACTIVATE 重入。
    let raw = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut MenuState;
    if !raw.is_null() {
        // SAFETY: 指针来自存活的窗口状态；只在销毁前改一个标志位。
        unsafe {
            (*raw).closing = true;
        }
    }
    // SAFETY: hwnd 是旧菜单窗口句柄；销毁触发 WM_NCDESTROY 释放状态。
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

/// 在当前线程弹出菜单；入场动画同步跑完后返回，菜单由调用线程的消息循环继续处理。
///
/// `owner` 是接收 `WM_COMMAND` 的宿主窗口句柄（以 `isize` 传递，避免跨线程
/// 传递裸 `HWND`）。同一时间只保留一份菜单；再次调用会立即销毁旧的。
///
/// 调用线程必须已运行消息循环（PowerHub 是隐藏宿主窗口线程）。在宿主线程上
/// 直接创建已预热的 Direct2D 图形资源，也避免每次右键新建线程带来的延迟。
pub fn open_at_cursor(owner: isize, spec: MenuSpec) {
    if spec.items.is_empty() {
        return;
    }
    let previous = CURRENT.swap(0, Ordering::AcqRel);
    if previous != 0 {
        close_now(previous);
    }
    run_menu(owner, spec);
}

/// 菜单主体：创建窗口、显示、跑完入场动画后返回。
fn run_menu(owner: isize, spec: MenuSpec) {
    let started = Instant::now();
    ensure_com();
    if !ensure_class() {
        return;
    }
    let Some(cursor) = cursor_pos() else {
        logging::note(ph_core::LOG_FILE_NAME, "菜单", "取鼠标位置失败");
        return;
    };
    let scale = scale_for(cursor);
    let d2d = match D2d::new() {
        Ok(d2d) => d2d,
        Err(error) => {
            logging::note(
                ph_core::LOG_FILE_NAME,
                "菜单",
                &format!("Direct2D 初始化失败：{error}"),
            );
            return;
        }
    };
    let Some(fonts) = Fonts::new(&d2d.dwrite, scale) else {
        logging::note(ph_core::LOG_FILE_NAME, "菜单", "菜单字体创建失败");
        return;
    };
    let mut metrics = layout_rows(&spec.items, scale);
    let labels: Vec<&str> = spec.items.iter().map(|item| item.label.as_str()).collect();
    let longest = fonts
        .measure_widths(&d2d.dwrite, &labels, scale)
        .into_iter()
        .fold(0.0_f32, f32::max);
    metrics.card_w = card_width_for(longest, scale);
    let work = work_area_for(cursor);
    let (card_x, card_y) = place_card(work, metrics.card_w, metrics.card_h, cursor);
    // 菜单落在光标上方时（纵向翻转），入场动画从光标一侧滑开，反之亦然。
    let from_below = cursor.y >= card_y + metrics.card_h / 2;
    let shadow = (SHADOW * scale) as i32;
    let final_x = card_x - shadow;
    let final_y = card_y - shadow;
    let start_y = final_y
        + if from_below {
            8 * scale as i32
        } else {
            -8 * scale as i32
        };
    let window_w = metrics.card_w + shadow * 2;
    let window_h = metrics.card_h + shadow * 2;
    let Some(surface) = Surface::new(d2d, window_w, window_h) else {
        logging::note(ph_core::LOG_FILE_NAME, "菜单", "菜单位图创建失败");
        return;
    };
    let dark = match spec.theme {
        MenuTheme::Light => false,
        MenuTheme::Dark => true,
        MenuTheme::System => system_is_dark(),
    };
    let palette = Palette::new(dark, spec.accent);
    let card_w = metrics.card_w;
    let card_h = metrics.card_h;
    let state = Box::new(MenuState {
        hwnd: HWND::default(),
        owner: HWND(owner as *mut c_void),
        spec,
        metrics,
        fonts,
        surface,
        palette,
        final_x,
        final_y,
        start_y,
        current_x: final_x,
        current_y: start_y,
        from_below,
        hover: None,
        pressed: None,
        selected: None,
        keyboard: false,
        ready: false,
        closing: false,
        pending_close: false,
        tracking: false,
    });
    let raw = Box::into_raw(state);
    // SAFETY: 无菜单；lpParam 是本模块 Box，WM_NCCREATE 接收。
    let instance = match unsafe { GetModuleHandleW(None) } {
        Ok(instance) => instance,
        Err(error) => {
            // SAFETY: 创建失败，Box 未被窗口接管，必须由这里释放。
            unsafe {
                drop(Box::from_raw(raw));
            }
            logging::note(
                ph_core::LOG_FILE_NAME,
                "菜单",
                &format!("取模块句柄失败：{error}"),
            );
            return;
        }
    };
    let parent = if owner == 0 {
        HWND::default()
    } else {
        HWND(owner as *mut c_void)
    };
    let hwnd = match unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("PowerHub.TrayMenu"),
            PCWSTR::null(),
            WS_POPUP,
            final_x,
            start_y,
            window_w,
            window_h,
            parent,
            None,
            instance,
            Some(raw as *const c_void),
        )
    } {
        Ok(hwnd) => hwnd,
        Err(error) => {
            // SAFETY: 创建失败，Box 未被窗口接管，必须由这里释放。
            unsafe {
                drop(Box::from_raw(raw));
            }
            logging::note(
                ph_core::LOG_FILE_NAME,
                "菜单",
                &format!("菜单窗口创建失败：{error}"),
            );
            return;
        }
    };
    // SAFETY: 窗口已创建，WM_NCCREATE 已写入状态指针。
    let state = unsafe { &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut MenuState) };
    state.hwnd = hwnd;
    CURRENT.store(hwnd.0 as isize, Ordering::Release);
    logging::note(
        ph_core::LOG_FILE_NAME,
        "菜单",
        &format!(
            "菜单弹出：{}×{} @ ({}, {})（准备 {} ms）",
            card_w,
            card_h,
            card_x,
            card_y,
            started.elapsed().as_millis()
        ),
    );
    // 先显示并抢焦点，再跑动画：建资源与抢前台的开销不能吃掉入场时长。
    // SAFETY: hwnd 有效；先显示再抢前台与焦点。
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        if !SetForegroundWindow(hwnd).as_bool() {
            logging::note(
                ph_core::LOG_FILE_NAME,
                "菜单",
                "未取得前台：Esc / 点别处关闭可能失效",
            );
        }
        let _ = SetFocus(hwnd);
    }
    if !state.begin() {
        // SAFETY: 窗口已创建；销毁会触发 WM_NCDESTROY 释放状态。
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

/// 把鼠标指针明确设回箭头，清掉系统可能残留的「正在启动」等待圈。
fn set_arrow_cursor() {
    // SAFETY: 两个调用都只涉及系统共享光标句柄，无所有权转移。
    if let Ok(arrow) = unsafe { LoadCursorW(None, IDC_ARROW) } {
        unsafe {
            let _ = SetCursor(arrow);
        }
    }
}

/// 取当前鼠标屏幕坐标。
fn cursor_pos() -> Option<POINT> {
    let mut point = POINT::default();
    // SAFETY: point 由 GetCursorPos 写出。
    unsafe { GetCursorPos(&mut point) }.ok()?;
    Some(point)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(label: &str, separator: bool) -> MenuItem {
        MenuItem {
            label: label.to_string(),
            icon: None,
            command: 1,
            enabled: true,
            checked: false,
            separator_before: separator,
        }
    }

    #[test]
    fn layout_places_separator_between_groups() {
        let items = [
            item("开机自启动", false),
            item("主界面", true),
            item("设置", false),
        ];
        let metrics = layout_rows(&items, 1.0);
        assert_eq!(metrics.rows.len(), 3);
        assert_eq!(metrics.rows[0].top, 4);
        assert_eq!(metrics.rows[1].top, 48);
        assert_eq!(metrics.rows[2].top, 84);
        assert_eq!(metrics.separator_y, Some(44));
        assert_eq!(metrics.card_h, 124);
        assert_eq!(metrics.row_at(50), Some(1));
        assert_eq!(metrics.row_at(43), None, "分隔线不是行");
    }

    #[test]
    fn typography_matches_the_main_window() {
        assert_eq!(UI_FONT_PX, 14.0);
        assert_eq!(ICON_FONT_PX, 16.0);
        assert_eq!(ROW_HEIGHT, 36.0);
        assert_eq!(RADIUS, 8.0, "浮层圆角取官方 OverlayCornerRadius");
    }

    #[test]
    fn card_width_is_adaptive_and_clamped() {
        assert_eq!(card_width_for(0.0, 1.0), 224);
        assert_eq!(card_width_for(100.0, 1.0), 224);
        assert_eq!(card_width_for(200.0, 1.0), 266);
        assert_eq!(card_width_for(500.0, 1.0), 320);
        assert_eq!(card_width_for(500.0, 1.5), 480);
    }

    /// 1920×1040 的可用区（1080 屏减去任务栏），用于多数定位断言。
    fn work_1080p() -> ScreenRect {
        ScreenRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        }
    }

    #[test]
    fn placement_follows_cursor_and_flips_at_edges() {
        let work = work_1080p();
        let card_w = 240;
        let card_h = 196;

        // 情形 1：光标在屏幕中部，向右下展开 —— 左上角 = 光标 + 4px；
        // 菜单跟随光标，不再吸到最近的屏幕角。
        let middle = POINT { x: 400, y: 300 };
        assert_eq!(
            place_card(work, card_w, card_h, middle),
            (404, 304),
            "右下两侧都放得下时必须从光标右下方展开，不许吸角"
        );

        // 情形 2：光标贴右边缘，右侧放不下 —— 横向翻到光标左侧（右边缘 = 光标 - 4px），
        // 纵向仍向下展开，两个方向互不影响。
        let near_right = POINT { x: 1700, y: 300 };
        assert_eq!(
            place_card(work, card_w, card_h, near_right),
            (1700 - 4 - 240, 304),
            "右侧放不下时只翻转横向，菜单右边缘贴光标左侧 4px"
        );

        // 情形 3：光标贴下边缘，下方放不下 —— 纵向上翻（下边缘 = 光标 - 4px），
        // 横向不翻转。
        let near_bottom = POINT { x: 400, y: 900 };
        assert_eq!(
            place_card(work, card_w, card_h, near_bottom),
            (404, 900 - 4 - 196),
            "底部放不下时只翻转纵向，菜单下边缘贴光标上方 4px"
        );

        // 情形 4：光标在右下角 —— 横向纵向同时翻转，卡片完整落在光标左上方。
        let near_corner = POINT { x: 1700, y: 900 };
        assert_eq!(
            place_card(work, card_w, card_h, near_corner),
            (1700 - 4 - 240, 900 - 4 - 196),
            "右下都放不下时两个方向各自翻转，不许只翻一个方向就溢出"
        );

        // 情形 5：托盘图标的光标通常已在任务栏上（y 超出可用区）——
        // 翻转后仍越过下边界，必须夹到离下沿 4px，不许画到任务栏上去。
        let on_taskbar = POINT { x: 1900, y: 1060 };
        assert_eq!(
            place_card(work, card_w, card_h, on_taskbar),
            (1900 - 4 - 240, 1040 - 4 - 196),
            "光标落在任务栏上时要夹回可用区，菜单底边留 4px"
        );

        // 情形 6：副屏在主屏左侧（工作区 left 为负）—— 换算全部基于传入的 work，
        // 不另起一套屏幕原点。
        let left_monitor = ScreenRect {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let second_screen = POINT { x: -400, y: 300 };
        assert_eq!(
            place_card(left_monitor, card_w, card_h, second_screen),
            (-400 + 4, 304),
            "负坐标副屏也要按同一套偏移展开，不能假定原点是 (0,0)"
        );
    }

    #[test]
    fn placement_clamps_into_work_area() {
        // 情形 7：可用区比菜单还小 —— 两侧都放不下时夹到左上角 + 4px，
        // 不许返回负坐标或让区间反过来（fit 在区间非法时取低端）。
        let tiny = ScreenRect {
            left: 0,
            top: 0,
            right: 200,
            bottom: 120,
        };
        let cursor = POINT { x: 190, y: 130 };
        let (x, y) = place_card(tiny, 240, 196, cursor);
        assert_eq!(
            (x, y),
            (4, 4),
            "菜单比可用区还大时只能夹进可用区左上角，保留 4px 边距"
        );

        // 情形 8：光标跑到可用区左上之外（多屏切换瞬间可能出现）——
        // 展开侧会越出左 / 上边界，必须翻到对侧再夹回，结果仍是 +4px。
        let outside = POINT { x: -20, y: -20 };
        assert_eq!(
            place_card(work_1080p(), 240, 196, outside),
            (4, 4),
            "光标在可用区外时要夹回左上角 4px，不许把菜单画到屏幕外"
        );

        // 情形 9：200% 缩放下卡片是 480×392 —— 尺寸只认传入值，
        // 大片卡片在 1080p 上横向放不下就翻转，纵向仍向下展开。
        let hidpi_cursor = POINT { x: 1500, y: 200 };
        assert_eq!(
            place_card(work_1080p(), 480, 392, hidpi_cursor),
            (1500 - 4 - 480, 204),
            "高 DPI 大卡片必须按传入尺寸判断能否放下，不许写死宽高"
        );
    }

    #[test]
    fn menu_palette_uses_neutral_layers() {
        let light = Palette::new(false, None);
        assert_eq!(light.card >> 24, 247);
        assert_eq!(light.border >> 24, 20);
        let dark = Palette::new(true, Some(0xFFE8730C));
        assert_eq!(dark.card >> 24, 240);
        assert_eq!(dark.accent, 0xFFE8730Cu32);
        assert_eq!(dark.disabled >> 24, 112);
    }

    #[test]
    fn command_zero_is_read_only() {
        let version = MenuItem::readonly("版本 v2.0.0", "\u{E946}");
        assert_eq!(version.command, 0);
        assert!(!version.enabled);
        let action = MenuItem::action("设置", "\u{E713}", 6);
        assert!(action.enabled);
        assert_eq!(action.command, 6);
    }

    #[test]
    fn direct2d_renders_rounded_card_corners() {
        ensure_com();
        let d2d = D2d::new().expect("Direct2D / WIC 工厂");
        let fonts = Fonts::new(&d2d.dwrite, 1.0).expect("DirectWrite 字体");
        let mut metrics = layout_rows(&[item("设置", false)], 1.0);
        metrics.card_w = 224;
        let mut surface = Surface::new(
            d2d,
            metrics.card_w + (SHADOW * 2.0) as i32,
            metrics.card_h + (SHADOW * 2.0) as i32,
        )
        .expect("渲染表面");
        let spec = MenuSpec {
            theme: MenuTheme::Light,
            accent: None,
            items: vec![item("设置", false)],
        };
        let palette = Palette::new(false, None);
        draw_menu(&mut surface, &fonts, &spec, &metrics, palette, None, None);
        assert!(surface.sync_pixels(), "像素应同步到 DIB");
        assert!(!surface.bits.is_null());
        let alpha_at = |x: i32, y: i32| -> u8 {
            // SAFETY: 坐标都在 surface 宽高内；DIB 为顶朝下 BGRA。
            unsafe {
                let offset = ((y * surface.width + x) as usize) * 4 + 3;
                *((surface.bits as *const u8).add(offset))
            }
        };
        let corner = alpha_at(10, 10);
        let top_edge = alpha_at(18, 10);
        let left_edge = alpha_at(10, 18);
        assert!(top_edge > 220, "卡片顶边应不透明，实际 alpha={top_edge}");
        assert!(left_edge > 220, "卡片左边应不透明，实际 alpha={left_edge}");
        assert!(
            corner < top_edge / 2,
            "圆角像素应被切掉，corner={corner} 顶边={top_edge}"
        );
    }
}

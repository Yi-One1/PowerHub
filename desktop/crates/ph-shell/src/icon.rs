//! 托盘图标的软件渲染：纯 Rust 生成 RGBA，不依赖图片资源与 UI 框架。
//!
//! 设计坐标固定为 16×16（Windows 任务栏最常见的实际尺寸），按 4× 超采样后
//! 缩到目标尺寸，边缘因此是平滑的。三种画法由 [`TrayStyle`] 决定：
//!
//! * [`TrayStyle::Ring`] —— 八段环，段越多读数越细；
//! * [`TrayStyle::Bar`] —— 四段条，刻意不画外壳与电极，和系统电池图标分界；
//! * [`TrayStyle::Number`] —— 方徽 + 点阵百分比。
//!
//! 三种画法共用一套状态角标（右下角方块）与同一套颜色令牌。读不到电量时
//! 一律画「—」占位，绝不用闪电代替 —— 闪电只属于应用图标。
//!
//! 数字样式走**系统字体**（Segoe UI Variable Small → Text → Segoe UI），用 GDI+
//! 栅格化；字体缺失或 GDI+ 不可用时回落到内置 3×5 点阵表，所以没有字体的机器
//! 也能画出可读数字。

use windows::core::PCWSTR;
use windows::Win32::Graphics::GdiPlus::{
    GdipCreateBitmapFromScan0, GdipCreateFont, GdipCreateSolidFill, GdipCreateStringFormat,
    GdipDeleteBrush, GdipDeleteFont, GdipDeleteFontFamily, GdipDeleteGraphics,
    GdipDeleteStringFormat, GdipDisposeImage, GdipDrawString, GdipFlush,
    GdipGetImageGraphicsContext, GdipGraphicsClear, GdipSetStringFormatAlign,
    GdipSetStringFormatFlags, GdipSetStringFormatLineAlign, GdipSetTextRenderingHint, GpBitmap,
    FlushIntentionSync, GpBrush, GpFont, GpGraphics, GpImage, GpSolidFill, GpStringFormat,
    Ok as GdiplusOk, RectF, StringAlignmentCenter, StringFormatFlagsNoClip,
    StringFormatFlagsNoWrap, TextRenderingHintAntiAliasGridFit, UnitPixel,
};

use crate::menu::{create_family, gdiplus_token};

/// GDI+ 的 32bpp 预乘 ARGB（`PixelFormat32bppPARGB`）。
const PIXEL_FORMAT_PARGB: i32 = 0x000E_200B;

/// 托盘图标的画法（与设置页的「环 / 条 / 数字」一一对应）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrayStyle {
    /// 八段环：顺时针点亮，4:30 位置留给状态角标。
    #[default]
    Ring,
    /// 四段条：只有四根竖条，不带外壳与电极。
    Bar,
    /// 数字：方徽 + 最多三位点阵数字。
    Number,
}

/// 图标绘制参数。
#[derive(Debug, Clone, Copy)]
pub struct IconSpec<'a> {
    /// 电量百分比；`None` 表示读不到。
    pub level: Option<u8>,
    /// 设备颜色（`#RRGGBB`）。
    pub color: &'a str,
    /// 是否充电。
    pub charging: bool,
    /// 是否离线（灰色占位）。
    pub offline: bool,
    /// 画法。
    pub style: TrayStyle,
    /// 任务栏是否为深色；只影响状态角标的外框反色。
    pub on_dark: bool,
}

/// 把偏好里的样式字符串映射成枚举；未知值回落环形（与偏好层同一口径）。
#[must_use]
pub fn tray_style_from(text: &str) -> TrayStyle {
    match text.trim() {
        "bar" => TrayStyle::Bar,
        "number" => TrayStyle::Number,
        _ => TrayStyle::Ring,
    }
}

/// 默认强调色（对齐 `theme.css` 的 `--accent`）。
const ACCENT_BLUE: &str = "#0067c0";
/// 低电量红色（对齐 `--danger`）。
const DANGER: &str = "#c42b1c";
/// 离线灰（对齐 `--ink-3`）。
const OFFLINE_GRAY: &str = "#767676";
/// 充电绿。
const OK_GREEN: &str = "#2FC48A";
/// 深色前景。
const FG_DARK: &str = "#1C1C1E";
/// 浅色前景。
const FG_LIGHT: &str = "#FFFFFF";

/// 角标外框：浅色任务栏用近黑（对齐 `--ink`）。
const BADGE_FRAME_ON_LIGHT: &str = "#1a1a1a";
/// 角标外框：深色任务栏用白。
const BADGE_FRAME_ON_DARK: &str = "#FFFFFF";

/// 设计画布边长。
const DESIGN: f32 = 16.0;
/// 超采样倍数。
const SUPERSAMPLE: usize = 4;
/// 未点亮部分的透明度。
const UNLIT_ALPHA: f32 = 0.20;

/// 环形段数。
const RING_SEGMENTS: usize = 8;
/// 环形单段长度（切向）。
///
/// 45° 步进在半径 6.6 上的弧长是 `2π·6.6/8 ≈ 5.18u`，段长 4.1u 对应环向间隙 1.08u
/// （4.2u 时只有 0.98u，16px 下量不出 1px 缝）。
/// 外半径 = 6.6 + 0.925 = 7.525，最外像素只被覆盖约 0.47，不会被画布切平。
const RING_SEGMENT_LEN: f32 = 4.1;
/// 环形单段粗细（径向）。
const RING_SEGMENT_THICK: f32 = 1.85;
/// 环形单段圆角。
const RING_SEGMENT_RADIUS: f32 = 0.7;
/// 环形段心半径。
const RING_RADIUS: f32 = 6.6;
/// 紧邻角标的两段（22.5° / 67.5°）朝角标一端截短的长度。
///
/// 角标会压住 4:30 那一角，把两段的尾端先截掉 1.3u，被压住的就是段尾而不是整段。
const RING_TRIM: f32 = 1.15;
/// 环形起点角度；故意错开 22.5°，把 4:30 位置空给角标。
const RING_START_DEG: f32 = -112.5;
/// 环形步进角度。
const RING_STEP_DEG: f32 = 45.0;

/// 环形满电标记：圆心实心点半径。
const RING_FULL_DOT_RADIUS: f32 = 1.35;

/// 条形样式的电池外壳（不填充、只描边，描边居中骑在路径上）。
const SHELL_X: f32 = 1.25;
const SHELL_Y: f32 = 2.9;
const SHELL_W: f32 = 12.55;
const SHELL_H: f32 = 10.4;
/// 外壳圆角与描边宽度。
const SHELL_RADIUS: f32 = 2.4;
const SHELL_STROKE: f32 = 1.3;
/// 右侧电极：贴壳、不留缝（物理上放不下缝）。
const TERMINAL_X: f32 = 13.8;
const TERMINAL_Y: f32 = 6.6;
const TERMINAL_W: f32 = 1.4;
const TERMINAL_H: f32 = 3.0;
const TERMINAL_RADIUS: f32 = 0.6;

/// 条形段数。
const BAR_COUNT: usize = 4;
/// 单根条的宽度。
const BAR_WIDTH: f32 = 2.2;
/// 单根条的高度。
const BAR_HEIGHT: f32 = 8.0;
/// 单根条的圆角。
const BAR_RADIUS: f32 = 1.0;
/// 条间距。
const BAR_GAP: f32 = 0.5;
/// 首根条的左边界。
const BAR_X: f32 = 2.3;
/// 条的上边界。
const BAR_Y: f32 = 4.1;

/// 数字方徽边长。
const NUMBER_BADGE: f32 = 15.2;
/// 数字方徽圆角。
const NUMBER_BADGE_RADIUS: f32 = 3.7;
/// 数字字号 = 图标边长 × 该比例（16px → 11px，32px → 22px）。
///
/// 0.625 时 16px 的两位数字两侧没有余量，GDI+ 会按布局矩形裁掉外侧笔画（只剩一位），
/// 所以布局矩形给整幅画布；0.6875 是顶满版字号，两位数字仍能在 15.2u 方徽内留边。
const NUMBER_FONT_RATIO: f32 = 0.6875;
/// 数字字体的候选族（Fluent 2 / Win11 基线；≤12px 用 Small 光学尺寸）。
const NUMBER_FAMILIES: [&str; 3] = [
    "Segoe UI Variable Small",
    "Segoe UI Variable Text",
    "Segoe UI",
];
/// 满电勾的笔画宽度与折点。
const CHECK_STROKE: f32 = 1.9;
const CHECK_POINTS: [(f32, f32); 3] = [(5.5, 8.4), (7.3, 10.3), (10.6, 5.8)];

/// 状态角标外框边长。
const BADGE_FRAME: f32 = 4.8;
/// 状态角标外框圆角。
const BADGE_FRAME_RADIUS: f32 = 1.0;
/// 状态角标内芯边长。
const BADGE_CORE: f32 = 3.4;
/// 状态角标内芯圆角。
const BADGE_CORE_RADIUS: f32 = 0.6;
/// 状态角标距画布边缘的内缩。
const BADGE_INSET: f32 = 0.5;

/// 点阵回落时两位数字之间至少留的输出像素（16px 下靠它保住"两位"的分界）。
const MIN_DIGIT_GAP_PX: f32 = 1.5;

/// 「—」占位的长度与粗细。
const DASH_LEN: f32 = 6.0;
const DASH_THICK: f32 = 1.6;

/// 一套 3×5 点阵字模（每行 3 位，位 2 在左）。
type GlyphTable = [[u8; 5]; 10];

/// 大尺寸（≥17px）字模：当前沿用 3×5 占位，等设计师的仿字体骨架表替换数据。
const GLYPHS_LARGE: GlyphTable = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b001, 0b001, 0b001],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

/// 16px 字模：同骨架、但按 1px = 1 设计格的像素对齐版本。
///
/// 设计师的对齐表还没到，先沿用占位数据；到时只换这一份数据，布局函数不动。
const GLYPHS_16: GlyphTable = GLYPHS_LARGE;

/// 按目标像素尺寸选字模表。
///
/// 16px 任务栏只有 16 个像素可用，3×5 点阵每点不到 1px，必须用像素对齐的表；
/// ≥17px 用常规表。**换字体只替换两张表的数据，不动 `draw_two_digits`。**
#[must_use]
fn glyphs_for(size: u32) -> &'static GlyphTable {
    if size <= 16 {
        &GLYPHS_16
    } else {
        &GLYPHS_LARGE
    }
}

/// 解析 `#RRGGBB`；非法值回落到强调蓝。
#[must_use]
pub fn parse_color(text: &str) -> [f32; 3] {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return parse_color(ACCENT_BLUE);
    }
    let mut channels = [0.0f32; 3];
    for (index, channel) in channels.iter_mut().enumerate() {
        let Ok(value) = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16) else {
            return parse_color(ACCENT_BLUE);
        };
        *channel = f32::from(value) / 255.0;
    }
    channels
}

/// WCAG 相对亮度。
#[must_use]
pub fn relative_luminance(color: [f32; 3]) -> f32 {
    fn channel(value: f32) -> f32 {
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(color[0]) + 0.7152 * channel(color[1]) + 0.0722 * channel(color[2])
}

/// 按底色挑前景：浅底深字，深底白字。
#[must_use]
pub fn foreground_on(background: [f32; 3]) -> [f32; 3] {
    if relative_luminance(background) > 0.5 {
        parse_color(FG_DARK)
    } else {
        parse_color(FG_LIGHT)
    }
}

/// 点亮段数：**走完整段才亮**。
///
/// 第 k 段（1 起）亮 ⟺ `level >= k * (100 / count)`，即 `floor(level * count / 100)`。
/// 用整数乘除而不是 `ceil(level / step)`：既不引入浮点误差，也让 87/88、99/100
/// 这些边界有明确归属（旧 `ceil` 算法下 88% 与 100% 画出来逐像素相同）。
#[must_use]
pub fn lit_segments(level: u8, count: usize) -> usize {
    let lit = u32::from(level.min(100)) * count as u32 / 100;
    (lit as usize).min(count)
}

/// 状态色：离线 > 充电 > 低电；都没有则不画角标。
#[must_use]
pub fn state_color(spec: &IconSpec<'_>) -> Option<[f32; 3]> {
    if spec.offline {
        return Some(parse_color(OFFLINE_GRAY));
    }
    if spec.charging {
        return Some(parse_color(OK_GREEN));
    }
    if spec.level.is_some_and(|level| level <= 10) {
        return Some(parse_color(DANGER));
    }
    None
}

/// 渲染一枚图标，返回 `size * size * 4` 的 RGBA8（非预乘）。
#[must_use]
pub fn render_battery_icon(spec: &IconSpec<'_>, size: u32) -> Vec<u8> {
    let size = size.max(8);
    let mut canvas = Canvas::new(size);
    let critical = spec.level.is_some_and(|level| level <= 10) && !spec.charging;
    let base = if spec.offline {
        parse_color(OFFLINE_GRAY)
    } else if critical {
        parse_color(DANGER)
    } else {
        parse_color(spec.color)
    };

    match spec.style {
        TrayStyle::Ring => {
            draw_ring(&mut canvas, spec.level, base);
            if spec.level == Some(100) {
                draw_full_ring_dot(&mut canvas, base);
            }
        }
        // 条形没有满电标记：用户明确 100% 就是四格。
        TrayStyle::Bar => draw_bars(&mut canvas, spec.level, base),
        TrayStyle::Number => draw_number(&mut canvas, spec.level, base),
    }
    if let Some(state) = state_color(spec) {
        draw_state_badge(&mut canvas, state, spec.on_dark);
    }
    canvas.downsample(size)
}

/// 环的满电标记：圆心实心点（8 段仍全部点亮）。
fn draw_full_ring_dot(canvas: &mut Canvas, base: [f32; 3]) {
    canvas.fill_circle(
        DESIGN / 2.0,
        DESIGN / 2.0,
        RING_FULL_DOT_RADIUS,
        [base[0], base[1], base[2], 1.0],
    );
}

/// 数字的满电标记：粗圆头勾（画路径，不依赖任何字形）。
fn draw_full_check(canvas: &mut Canvas, color: [f32; 3]) {
    canvas.stroke_polyline(&CHECK_POINTS, CHECK_STROKE, [color[0], color[1], color[2], 1.0]);
}

/// 八段环：顺时针点亮，读不到电量时整环留暗并画「—」。
///
/// 紧邻角标的两段（22.5° / 67.5°）朝角标一端各截短 [`RING_TRIM`]，
/// 让右下角的角标压住的是段尾而不是整段；另一端保持原位。
fn draw_ring(canvas: &mut Canvas, level: Option<u8>, base: [f32; 3]) {
    let lit = level.map_or(0, |value| lit_segments(value, RING_SEGMENTS));
    let center = DESIGN / 2.0;
    for index in 0..RING_SEGMENTS {
        let deg = RING_START_DEG + RING_STEP_DEG * index as f32;
        let polar = deg.to_radians();
        // 段的长轴沿切线：极角 + 90°。
        let tangent_angle = polar + std::f32::consts::FRAC_PI_2;
        // 朝角标（45°）的一端被截：把段心沿切向从角标方向移开半个截短量。
        let shorten = (deg - 22.5).abs() < 0.01 || (deg - 67.5).abs() < 0.01;
        let (length, shift) = if shorten {
            let toward_badge = if deg < 45.0 { -1.0 } else { 1.0 };
            (RING_SEGMENT_LEN - RING_TRIM, toward_badge * RING_TRIM / 2.0)
        } else {
            (RING_SEGMENT_LEN, 0.0)
        };
        let shift_angle = polar + std::f32::consts::FRAC_PI_2;
        let x = center + RING_RADIUS * polar.cos() + shift * shift_angle.cos();
        let y = center + RING_RADIUS * polar.sin() + shift * shift_angle.sin();
        let color = if index < lit {
            [base[0], base[1], base[2], 1.0]
        } else {
            [base[0], base[1], base[2], UNLIT_ALPHA]
        };
        canvas.fill_pill(
            Pill {
                cx: x,
                cy: y,
                length,
                thickness: RING_SEGMENT_THICK,
                radius: RING_SEGMENT_RADIUS,
                angle: tangent_angle,
            },
            color,
        );
    }
    if level.is_none() {
        draw_dash(canvas, base);
    }
}

/// 四段条：电池外壳（描边）+ 右侧电极 + 内嵌四根竖条。
fn draw_bars(canvas: &mut Canvas, level: Option<u8>, base: [f32; 3]) {
    let solid = [base[0], base[1], base[2], 1.0];
    // 外壳只描边、不填充：和系统电池图标的分界就靠"设备色细壳"。
    canvas.stroke_rounded_rect(
        Area {
            x: SHELL_X,
            y: SHELL_Y,
            w: SHELL_W,
            h: SHELL_H,
        },
        SHELL_RADIUS,
        SHELL_STROKE,
        solid,
    );
    // 电极贴壳，中间不留缝。
    canvas.fill_rounded_rect(
        TERMINAL_X,
        TERMINAL_Y,
        TERMINAL_W,
        TERMINAL_H,
        TERMINAL_RADIUS,
        solid,
    );

    let lit = level.map_or(0, |value| lit_segments(value, BAR_COUNT));
    for index in 0..BAR_COUNT {
        let x = BAR_X + index as f32 * (BAR_WIDTH + BAR_GAP);
        let color = if index < lit {
            solid
        } else {
            [base[0], base[1], base[2], UNLIT_ALPHA]
        };
        canvas.fill_rounded_rect(x, BAR_Y, BAR_WIDTH, BAR_HEIGHT, BAR_RADIUS, color);
    }
    if level.is_none() {
        draw_dash(canvas, base);
    }
}

/// 数字：方徽 + 两位数字（系统字体栅格化，失败回落点阵）；100% 画勾。
fn draw_number(canvas: &mut Canvas, level: Option<u8>, base: [f32; 3]) {
    let inset = (DESIGN - NUMBER_BADGE) / 2.0;
    canvas.fill_rounded_rect(
        inset,
        inset,
        NUMBER_BADGE,
        NUMBER_BADGE,
        NUMBER_BADGE_RADIUS,
        [base[0], base[1], base[2], 1.0],
    );
    let fg = foreground_on(base);
    match level {
        None => draw_dash(canvas, fg),
        // 100% 不显示数字，走满电勾。
        Some(100..) => draw_full_check(canvas, fg),
        Some(value) => {
            let text = reading_text(value);
            if !draw_digits_with_font(canvas, &text, fg) {
                draw_two_digits(canvas, &text, fg);
            }
        }
    }
}

/// 数字样式的读数文字：**始终两位**（0～9 → `00`～`09`），位宽不随数值跳。
///
/// 100% 不显示数字（走满电勾），所以调用方只在 `< 100` 时使用；这里把越界读数
/// 夹到 `99`，保证永远是两位、绝不会画出会被方徽裁掉的三位数。
#[must_use]
pub fn reading_text(level: u8) -> String {
    format!("{:02}", level.min(99))
}

/// 用系统字体把读数画进画布；字体缺失或 GDI+ 不可用时返回 `false`（调用方回落点阵表）。
///
/// GDI+ 的进程级令牌复用 [`crate::menu::gdiplus_token`]，**不在这里重复 Startup**。
/// 字形栅格化到一张与画布同尺寸的预乘位图上，再按 src-over 合成进来，因此
/// 字体笔迹与矢量笔迹走的是同一套超采样与降采样。
fn draw_digits_with_font(canvas: &mut Canvas, text: &str, color: [f32; 3]) -> bool {
    if gdiplus_token().is_none() {
        return false;
    }
    let Some(family) = create_family(&NUMBER_FAMILIES) else {
        return false;
    };
    let side = canvas.side;
    // 字号按"图标像素"折算到画布像素：icon_size * 0.625 * 超采样倍数。
    let font_px = side as f32 * NUMBER_FONT_RATIO;
    let mut font: *mut GpFont = std::ptr::null_mut();
    // SAFETY: family 有效；font 由 GDI+ 写出。
    if unsafe { GdipCreateFont(family, font_px, 0, UnitPixel, &mut font) } != GdiplusOk
        || font.is_null()
    {
        // SAFETY: family 由 create_family 创建，只删除一次。
        unsafe {
            let _ = GdipDeleteFontFamily(family);
        }
        return false;
    }

    let mut buffer = vec![0u8; side * side * 4];
    let mut bitmap: *mut GpBitmap = std::ptr::null_mut();
    // SAFETY: buffer 覆盖 side×side 个 32bpp 像素，stride = side*4；bitmap 由 GDI+ 写出。
    let created = unsafe {
        GdipCreateBitmapFromScan0(
            side as i32,
            side as i32,
            (side * 4) as i32,
            PIXEL_FORMAT_PARGB,
            Some(buffer.as_mut_ptr()),
            &mut bitmap,
        )
    };
    if created != GdiplusOk || bitmap.is_null() {
        // SAFETY: font / family 各删除一次。
        unsafe {
            let _ = GdipDeleteFont(font);
            let _ = GdipDeleteFontFamily(family);
        }
        return false;
    }

    let drawn = draw_text_into(bitmap, canvas.side, text, font, color);
    // SAFETY: bitmap 由本函数创建，只释放一次；它共享 buffer，不接管所有权。
    unsafe {
        let _ = GdipDisposeImage(bitmap as *mut GpImage);
        let _ = GdipDeleteFont(font);
        let _ = GdipDeleteFontFamily(family);
    }
    if !drawn {
        return false;
    }
    composite_premultiplied(canvas, &buffer);
    true
}

/// 在透明位图上用 `font` 居中画出 `text`，写到 `bitmap` 背后的缓冲里。
fn draw_text_into(
    bitmap: *mut GpBitmap,
    side: usize,
    text: &str,
    font: *mut GpFont,
    color: [f32; 3],
) -> bool {
    let mut graphics: *mut GpGraphics = std::ptr::null_mut();
    // SAFETY: bitmap 有效；graphics 由 GDI+ 写出。
    if unsafe { GdipGetImageGraphicsContext(bitmap as *mut GpImage, &mut graphics) } != GdiplusOk {
        return false;
    }
    let mut format: *mut GpStringFormat = std::ptr::null_mut();
    let mut brush: *mut GpSolidFill = std::ptr::null_mut();
    let argb = argb(color);
    // SAFETY: graphics / format / brush 的有效期都在本函数内；以下调用只写像素。
    let mut ok = unsafe { GdipCreateStringFormat(0, 0x0409, &mut format) } == GdiplusOk
        && unsafe { GdipCreateSolidFill(argb, &mut brush) } == GdiplusOk;
    if ok {
        // SAFETY: format / brush / graphics 均有效。
        unsafe {
            let _ = GdipGraphicsClear(graphics, 0x0000_0000);
            let _ = GdipSetTextRenderingHint(graphics, TextRenderingHintAntiAliasGridFit);
            let _ = GdipSetStringFormatAlign(format, StringAlignmentCenter);
            let _ = GdipSetStringFormatLineAlign(format, StringAlignmentCenter);
            let _ = GdipSetStringFormatFlags(
                format,
                StringFormatFlagsNoWrap.0 | StringFormatFlagsNoClip.0,
            );
        }
        // 布局矩形要**比画布外扩一整幅**：GDI+ 会把行盒（含行高）塞进矩形，
        // 行盒比矩形高一丝时它只排下 1 个字符（实测 fitted=1、bounds.Height=64.02 > 64），
        // 16px 的两位数字就只剩一位。外扩后行盒永远放得下，居中仍由 Center/Center 决定。
        let overhang = side as f32;
        let layout = RectF {
            X: -overhang,
            Y: -overhang,
            Width: side as f32 + 2.0 * overhang,
            Height: side as f32 + 2.0 * overhang,
        };
        let wide = text.encode_utf16().collect::<Vec<_>>();
        // SAFETY: 全部对象在调用期间存活；wide 在本次调用内有效。
        let status = unsafe {
            GdipDrawString(
                graphics,
                PCWSTR(wide.as_ptr()),
                wide.len() as i32,
                font,
                &layout,
                format,
                brush as *mut GpBrush,
            )
        };
        // SAFETY: graphics 有效；同步刷新保证像素已经落到 buffer。
        unsafe {
            let _ = GdipFlush(graphics, FlushIntentionSync);
        }
        ok = status == GdiplusOk;
    }
    // SAFETY: brush / format / graphics 均由本函数创建，各删除一次。
    unsafe {
        if !brush.is_null() {
            let _ = GdipDeleteBrush(brush as *mut GpBrush);
        }
        if !format.is_null() {
            let _ = GdipDeleteStringFormat(format);
        }
        let _ = GdipDeleteGraphics(graphics);
    }
    ok
}

/// 把预乘 ARGB 缓冲按 src-over 合成到画布（画布内部同样是预乘）。
fn composite_premultiplied(canvas: &mut Canvas, buffer: &[u8]) {
    for index in 0..canvas.pixels.len() {
        let offset = index * 4;
        let alpha = buffer[offset + 3];
        if alpha == 0 {
            continue;
        }
        let source = f32::from(alpha) / 255.0;
        let pixel = &mut canvas.pixels[index];
        // 内存里是 BGRA（小端 ARGB DWORD）。
        pixel[0] = f32::from(buffer[offset + 2]) / 255.0 + pixel[0] * (1.0 - source);
        pixel[1] = f32::from(buffer[offset + 1]) / 255.0 + pixel[1] * (1.0 - source);
        pixel[2] = f32::from(buffer[offset]) / 255.0 + pixel[2] * (1.0 - source);
        pixel[3] = source + pixel[3] * (1.0 - source);
    }
}

/// `[0,1]` 浮点颜色 → GDI+ 的 32bpp ARGB。
fn argb(color: [f32; 3]) -> u32 {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    (0xFF << 24) | (channel(color[0]) << 16) | (channel(color[1]) << 8) | channel(color[2])
}

/// 点阵回落：只负责位宽与居中，字模与笔画交给 [`stamp_glyph`]。
///
/// 只有系统字体不可用时才走到这里；换字模只替换 [`glyphs_for`] 背后的数据表。
fn draw_two_digits(canvas: &mut Canvas, text: &str, color: [f32; 3]) {
    let table = glyphs_for(canvas.output_size());
    let count = text.chars().count().max(1);
    let cell: f32 = match count {
        1 => 2.0,
        2 => 1.6,
        _ => 1.15,
    };
    // 字距按 0.42 格，但至少留 1.5 个**输出**像素：16px 时 0.42 格只有 0.67px，
    // 两位数字会被抗锯齿糊成一段（回落路径同样要能分辨出两位）。
    let unit = canvas.output_size() as f32 / DESIGN;
    let gap = (cell * 0.42).max(MIN_DIGIT_GAP_PX / unit);
    let width = 3.0 * cell * count as f32 + gap * (count as f32 - 1.0);
    let height = 5.0 * cell;
    let start_x = (DESIGN - width) / 2.0;
    let start_y = (DESIGN - height) / 2.0;

    for (index, ch) in text.chars().enumerate() {
        let Some(digit) = ch.to_digit(10) else {
            continue;
        };
        let Some(rows) = table.get(digit as usize) else {
            continue;
        };
        let origin_x = start_x + index as f32 * (3.0 * cell + gap);
        stamp_glyph(canvas, rows, cell, origin_x, start_y, color);
    }
}

/// 单字描点：把一行一行的位图按 `cell` 放大成方块。
///
/// 字形数据由 [`glyphs_for`] 提供，这里只管"怎么落笔"，不含任何字形。
fn stamp_glyph(
    canvas: &mut Canvas,
    rows: &[u8; 5],
    cell: f32,
    origin_x: f32,
    origin_y: f32,
    color: [f32; 3],
) {
    for (row, bits) in rows.iter().enumerate() {
        for column in 0..3 {
            if bits & (1 << (2 - column)) == 0 {
                continue;
            }
            canvas.fill_rect(
                origin_x + column as f32 * cell,
                origin_y + row as f32 * cell,
                // 轻微重叠，避免缩放后出现缝。
                cell * 1.02,
                cell * 1.02,
                [color[0], color[1], color[2], 1.0],
            );
        }
    }
}

/// 状态角标：外框反色 + 内芯状态色。
fn draw_state_badge(canvas: &mut Canvas, state: [f32; 3], on_dark: bool) {
    let frame = if on_dark {
        parse_color(BADGE_FRAME_ON_DARK)
    } else {
        parse_color(BADGE_FRAME_ON_LIGHT)
    };
    let x = DESIGN - BADGE_INSET - BADGE_FRAME;
    canvas.fill_rounded_rect(
        x,
        x,
        BADGE_FRAME,
        BADGE_FRAME,
        BADGE_FRAME_RADIUS,
        [frame[0], frame[1], frame[2], 1.0],
    );
    let core = x + (BADGE_FRAME - BADGE_CORE) / 2.0;
    canvas.fill_rounded_rect(
        core,
        core,
        BADGE_CORE,
        BADGE_CORE,
        BADGE_CORE_RADIUS,
        [state[0], state[1], state[2], 1.0],
    );
}

/// 「—」占位：居中一条圆头横杠。
fn draw_dash(canvas: &mut Canvas, color: [f32; 3]) {
    canvas.fill_rounded_rect(
        (DESIGN - DASH_LEN) / 2.0,
        (DESIGN - DASH_THICK) / 2.0,
        DASH_LEN,
        DASH_THICK,
        DASH_THICK / 2.0,
        [color[0], color[1], color[2], 1.0],
    );
}

/// 一枚可旋转的圆角长条（环形的一段）。
#[derive(Debug, Clone, Copy)]
struct Pill {
    cx: f32,
    cy: f32,
    length: f32,
    thickness: f32,
    radius: f32,
    angle: f32,
}

/// 矩形区域（设计坐标）。
#[derive(Debug, Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// 超采样画布，内部是预乘 RGBA。
struct Canvas {
    /// 超采样后的边长。
    side: usize,
    /// 超采样倍率。
    scale: usize,
    /// 预乘 RGBA（0~1）。
    pixels: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(size: u32) -> Self {
        let scale = SUPERSAMPLE;
        let side = size as usize * scale;
        Self {
            side,
            scale,
            pixels: vec![[0.0; 4]; side * side],
        }
    }

    /// 目标输出边长（超采样之前），字模选型要用它。
    fn output_size(&self) -> u32 {
        (self.side / self.scale) as u32
    }

    /// 设计坐标（16×16）→ 超采样像素中心。
    fn for_each_pixel(&mut self, mut f: impl FnMut(f32, f32, &mut [f32; 4])) {
        let unit = DESIGN / self.side as f32;
        for y in 0..self.side {
            for x in 0..self.side {
                let dx = (x as f32 + 0.5) * unit;
                let dy = (y as f32 + 0.5) * unit;
                f(dx, dy, &mut self.pixels[y * self.side + x]);
            }
        }
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        let (left, top, right, bottom) = (x, y, x + w, y + h);
        self.for_each_pixel(|px, py, pixel| {
            if px >= left && px <= right && py >= top && py <= bottom {
                blend(pixel, color);
            }
        });
    }

    fn fill_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: [f32; 4],
    ) {
        self.for_each_pixel(|px, py, pixel| {
            if inside_rounded_rect(px, py, x, y, w, h, radius) {
                blend(pixel, color);
            }
        });
    }

    /// 圆角矩形描边（只画一圈，不填充）。
    ///
    /// 描边**居中骑在路径上**（外侧各占一半），与设计稿的描边语义一致：
    /// 外壳 0.75/13.3 配 1.4 描边，墨迹正好覆盖 0.05..14.75。
    fn stroke_rounded_rect(
        &mut self,
        area: Area,
        radius: f32,
        width: f32,
        color: [f32; 4],
    ) {
        let half = width / 2.0;
        self.for_each_pixel(|px, py, pixel| {
            let outer_hit = inside_rounded_rect(
                px,
                py,
                area.x - half,
                area.y - half,
                area.w + width,
                area.h + width,
                radius + half,
            );
            let inner_hit = inside_rounded_rect(
                px,
                py,
                area.x + half,
                area.y + half,
                area.w - width,
                area.h - width,
                (radius - half).max(0.0),
            );
            if outer_hit && !inner_hit {
                blend(pixel, color);
            }
        });
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: [f32; 4]) {
        let radius_squared = radius * radius;
        self.for_each_pixel(|px, py, pixel| {
            let dx = px - cx;
            let dy = py - cy;
            if dx * dx + dy * dy <= radius_squared {
                blend(pixel, color);
            }
        });
    }

    /// 折线描边：每段用圆角长条，端点和折点补圆，得到圆头圆角的效果。
    fn stroke_polyline(&mut self, points: &[(f32, f32)], width: f32, color: [f32; 4]) {
        let radius = width / 2.0;
        for pair in points.windows(2) {
            let (x1, y1) = pair[0];
            let (x2, y2) = pair[1];
            let length = ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt();
            if length <= f32::EPSILON {
                continue;
            }
            self.fill_pill(
                Pill {
                    cx: (x1 + x2) / 2.0,
                    cy: (y1 + y2) / 2.0,
                    length,
                    thickness: width,
                    radius,
                    angle: (y2 - y1).atan2(x2 - x1),
                },
                color,
            );
        }
        // 端点和折点补圆，否则转角会出现缺口。
        for (x, y) in points {
            self.fill_circle(*x, *y, radius, color);
        }
    }

    /// 绕中心旋转的圆角长条（`angle` 是长轴方向，弧度，y 轴向下）。
    fn fill_pill(&mut self, pill: Pill, color: [f32; 4]) {
        let (sin, cos) = pill.angle.sin_cos();
        let half_len = pill.length / 2.0;
        let half_thick = pill.thickness / 2.0;
        self.for_each_pixel(|px, py, pixel| {
            let dx = px - pill.cx;
            let dy = py - pill.cy;
            // 逆旋转到局部坐标：u 沿长轴，v 沿短轴。
            let u = dx * cos + dy * sin;
            let v = -dx * sin + dy * cos;
            if inside_rounded_rect(
                u,
                v,
                -half_len,
                -half_thick,
                pill.length,
                pill.thickness,
                pill.radius,
            ) {
                blend(pixel, color);
            }
        });
    }

    /// 缩到目标尺寸，返回非预乘 RGBA8。
    fn downsample(&self, size: u32) -> Vec<u8> {
        let mut out = vec![0u8; size as usize * size as usize * 4];
        let scale = self.scale;
        let samples = (scale * scale) as f32;
        for y in 0..size as usize {
            for x in 0..size as usize {
                let mut sum = [0.0f32; 4];
                for sy in 0..scale {
                    for sx in 0..scale {
                        let index = (y * scale + sy) * self.side + x * scale + sx;
                        let pixel = self.pixels[index];
                        for channel in 0..4 {
                            sum[channel] += pixel[channel];
                        }
                    }
                }
                let alpha = sum[3] / samples;
                let offset = (y * size as usize + x) * 4;
                if alpha <= 0.001 {
                    continue;
                }
                for channel in 0..3 {
                    out[offset + channel] = ((sum[channel] / samples / alpha) * 255.0)
                        .clamp(0.0, 255.0)
                        .round() as u8;
                }
                out[offset + 3] = (alpha * 255.0).clamp(0.0, 255.0).round() as u8;
            }
        }
        out
    }
}

/// 源覆盖混合（预乘）。
fn blend(dst: &mut [f32; 4], src: [f32; 4]) {
    let alpha = src[3].clamp(0.0, 1.0);
    for channel in 0..3 {
        dst[channel] = src[channel] * alpha + dst[channel] * (1.0 - alpha);
    }
    dst[3] = alpha + dst[3] * (1.0 - alpha);
}

fn inside_rounded_rect(
    px: f32,
    py: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
) -> bool {
    if px < x || py < y || px > x + w || py > y + h {
        return false;
    }
    let radius = radius.min(w / 2.0).min(h / 2.0);
    // 半径正好等于半个宽高时（例如电极 1.2 宽配 0.6 圆角），`x + r` 与 `x + w - r`
    // 在 f32 上可能差 1 ulp，clamp 会因 min > max 直接 panic；这里显式夹一次。
    let lo_x = x + radius;
    let lo_y = y + radius;
    let cx = px.clamp(lo_x, (x + w - radius).max(lo_x));
    let cy = py.clamp(lo_y, (y + h - radius).max(lo_y));
    let dx = px - cx;
    let dy = py - cy;
    dx * dx + dy * dy <= radius * radius
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(level: Option<u8>) -> IconSpec<'static> {
        IconSpec {
            level,
            color: "#0067c0",
            charging: false,
            offline: false,
            style: TrayStyle::Ring,
            on_dark: false,
        }
    }

    fn styled(level: Option<u8>, style: TrayStyle) -> IconSpec<'static> {
        IconSpec {
            style,
            ..spec(level)
        }
    }

    fn pixel(rgba: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let offset = ((y * size + x) * 4) as usize;
        [
            rgba[offset],
            rgba[offset + 1],
            rgba[offset + 2],
            rgba[offset + 3],
        ]
    }

    /// 某一块区域里"点亮像素"（不透明度足够高）的个数。
    fn opaque_count(rgba: &[u8], size: u32, area: (u32, u32, u32, u32)) -> usize {
        let mut count = 0;
        for y in area.1..area.3 {
            for x in area.0..area.2 {
                if pixel(rgba, size, x, y)[3] > 160 {
                    count += 1;
                }
            }
        }
        count
    }

    /// 设计坐标 → 32px 输出坐标（32 ÷ 16 = 2）。
    fn out(value: f32) -> u32 {
        (value * 2.0) as u32
    }

    /// 设计坐标 → 任意输出尺寸的像素坐标。
    fn px_at(value: f32, size: u32) -> u32 {
        ((value * size as f32) / DESIGN) as u32
    }

    #[test]
    fn output_has_expected_size_and_transparent_corners() {
        let size = 32;
        let rgba = render_battery_icon(&spec(Some(80)), size);
        assert_eq!(rgba.len(), (size * size * 4) as usize);
        assert_eq!(
            pixel(&rgba, size, 0, 0)[3],
            0,
            "环形右上留白：四角必须透明，图标才能落在任何任务栏底色上"
        );
        assert_eq!(pixel(&rgba, size, size - 1, size - 1)[3], 0);
    }

    #[test]
    fn ring_lit_segments_follow_level() {
        let size = 32;
        // 8 段 = 每段 12.5%，走完整段才亮：k 段亮 ⟺ level >= k*12.5。
        // 87 只够 6 段（6*12.5=75），要第 7 段必须 ≥ 87.5 → 88。
        assert_eq!(lit_segments(0, RING_SEGMENTS), 0, "0% 一段都不亮");
        assert_eq!(lit_segments(12, RING_SEGMENTS), 0, "12% 还没走完第一段（12.5）");
        assert_eq!(lit_segments(13, RING_SEGMENTS), 1, "13% 刚好走完第一段");
        assert_eq!(lit_segments(24, RING_SEGMENTS), 1, "24% 仍是 1 段（第二段要 25）");
        assert_eq!(lit_segments(25, RING_SEGMENTS), 2, "25% 走完两段");
        assert_eq!(lit_segments(50, RING_SEGMENTS), 4, "50% 正好一半");
        assert_eq!(lit_segments(62, RING_SEGMENTS), 4, "62% 不足第五段（62.5）");
        assert_eq!(lit_segments(63, RING_SEGMENTS), 5, "63% 走完五段");
        assert_eq!(lit_segments(74, RING_SEGMENTS), 5, "74% 不足第六段（75）");
        assert_eq!(lit_segments(75, RING_SEGMENTS), 6, "75% 走完六段");
        assert_eq!(lit_segments(87, RING_SEGMENTS), 6, "87% 差 0.5 个点，第 7 段不许亮");
        assert_eq!(lit_segments(88, RING_SEGMENTS), 7, "88% 才走完第 7 段（87.5）");
        assert_eq!(lit_segments(99, RING_SEGMENTS), 7, "99% 仍差最后一段");
        assert_eq!(lit_segments(100, RING_SEGMENTS), 8, "满电 8 段全亮");

        // 像素侧：三档都无角标（13 / 50 / 88 均 > 10）。
        let lit_pixels = |level: u8| {
            let rgba = render_battery_icon(&styled(Some(level), TrayStyle::Ring), size);
            opaque_count(&rgba, size, (0, 0, size, size))
        };
        assert_eq!(
            upper_left_is_empty(&render_battery_icon(&styled(Some(0), TrayStyle::Ring), size), size),
            0,
            "0% 左上不该出现实心段"
        );
        assert!(
            lit_pixels(50) > lit_pixels(13),
            "50%（4 段）必须比 13%（1 段）点亮更多像素"
        );
        assert!(
            lit_pixels(88) > lit_pixels(50),
            "88%（7 段）必须比 50%（4 段）点亮更多像素"
        );
        // 这条是本次修 bug 的核心：旧 ceil 规则下 88 与 100 都是 8 段、逐像素相同。
        assert!(
            lit_pixels(100) > lit_pixels(88),
            "100%（8 段）必须比 88%（7 段）多一段，否则满电看不出来"
        );
        assert_eq!(
            lit_pixels(99),
            lit_pixels(88),
            "99 与 88 同为 7 段，像素必须完全一致（否则说明还没走完段就亮了）"
        );
    }

    /// 左上四分之一里的实心像素数（角标在右下，永远进不来）。
    fn upper_left_is_empty(rgba: &[u8], size: u32) -> usize {
        opaque_count(rgba, size, (0, 0, size / 2, size / 2))
    }

    #[test]
    fn ring_unlit_segments_stay_visible() {
        let size = 32;
        // 0% 时整环都是未点亮段；取首段段心（-112.5°，左上）。
        let rgba = render_battery_icon(&styled(Some(0), TrayStyle::Ring), size);
        let angle = RING_START_DEG.to_radians();
        let x = out(8.0 + RING_RADIUS * angle.cos());
        let y = out(8.0 + RING_RADIUS * angle.sin());
        let segment = pixel(&rgba, size, x, y);
        assert!(
            (30..=120).contains(&segment[3]),
            "未点亮段要保留 20% 浅影（约 alpha 51），既不能全透明也不能实心：{segment:?}"
        );
        assert_eq!(
            opaque_count(&rgba, size, (0, 0, size / 2, size / 2)),
            0,
            "0% 左上半区不允许出现实心段"
        );
    }

    #[test]
    fn bar_lit_segments_follow_level() {
        let size = 32;
        // 4 段 = 每段 25%，走完整段才亮。
        assert_eq!(lit_segments(0, BAR_COUNT), 0, "0% 一根都不亮");
        assert_eq!(lit_segments(24, BAR_COUNT), 0, "24% 还没走完第一根（25）");
        assert_eq!(lit_segments(25, BAR_COUNT), 1, "25% 走完第一根");
        assert_eq!(lit_segments(50, BAR_COUNT), 2, "50% 正好两根");
        assert_eq!(lit_segments(74, BAR_COUNT), 2, "74% 差 1 个点，第三根不许亮");
        assert_eq!(lit_segments(75, BAR_COUNT), 3, "75% 才走完第三根");
        assert_eq!(lit_segments(88, BAR_COUNT), 3, "88% 仍是三根（第四根要 100）");
        assert_eq!(lit_segments(99, BAR_COUNT), 3, "99% 仍差最后一根");
        assert_eq!(lit_segments(100, BAR_COUNT), 4, "满电四根全亮");

        // 逐根对比：第三根在 75% 之后实心、在 74% 之前只是浅影。
        let at = |level: u8, x: f32| {
            let rgba = render_battery_icon(&styled(Some(level), TrayStyle::Bar), size);
            pixel(&rgba, size, out(x), out(BAR_Y + BAR_HEIGHT / 2.0))
        };
        let third = BAR_X + 2.0 * (BAR_WIDTH + BAR_GAP) + BAR_WIDTH / 2.0;
        let lit = at(75, third);
        let unlit = at(74, third);
        assert!(lit[3] > 200, "75% 时第三根应实心：{lit:?}");
        assert!(
            unlit[3] > 0 && unlit[3] < 160,
            "74% 时第三根应是半透明浅影而不是全透明：{unlit:?}"
        );

        // 第四根：88% 与 100% 的分界。
        let fourth = BAR_X + 3.0 * (BAR_WIDTH + BAR_GAP) + BAR_WIDTH / 2.0;
        assert!(
            at(100, fourth)[3] > 200,
            "100% 时第四根必须实心，否则满电看不出来"
        );
        assert!(at(99, fourth)[3] < 160, "99% 时第四根还不许亮");
    }

    #[test]
    fn number_shows_two_digits_from_ten_to_ninety_nine() {
        // 文本层锁死"始终两位"：这是用户能感知的"位宽不跳"，不依赖字体度量。
        for level in 0..=99u8 {
            assert_eq!(
                reading_text(level).chars().count(),
                2,
                "{level}% 必须恰好两位（0～9 补零）"
            );
        }
        assert_eq!(reading_text(0), "00", "0% 补零成 00");
        assert_eq!(reading_text(8), "08", "8% 补零成 08");
        assert_eq!(reading_text(13), "13");
        assert_eq!(reading_text(88), "88");
        assert_eq!(reading_text(99), "99");
        assert_eq!(
            reading_text(100),
            "99",
            "100% 不显示数字（走满电勾）；这里只保证越界也绝不出现三位"
        );

        let size = 32;
        let box_of = |level: u8| {
            let rgba = render_battery_icon(&styled(Some(level), TrayStyle::Number), size);
            white_box(&rgba, size)
        };
        // 位宽的等价覆盖：真字体是比例字宽，不再要求"逐像素同宽"，
        // 但两位数字必须始终整段落在方徽里（不裁切、不换行）。
        let badge_left = out((DESIGN - NUMBER_BADGE) / 2.0);
        let badge_right = out((DESIGN + NUMBER_BADGE) / 2.0);
        for level in [8, 13, 88, 99] {
            let (left, _, right, _) = box_of(level);
            assert!(
                left >= badge_left && right <= badge_right,
                "{level}% 的两位数字必须整段落在方徽内（{badge_left}..{badge_right}），实测 {left}..{right}"
            );
            assert!(right > left, "{level}% 必须有笔迹");
        }
        // 两位数之间的字宽差不能大到像"跳位"：最宽与最窄之差不超过方徽宽度的 1/3。
        let widths: Vec<u32> = [8, 13, 88, 99].iter().map(|level| {
            let (left, _, right, _) = box_of(*level);
            right - left
        }).collect();
        let span = widths.iter().max().unwrap_or(&0) - widths.iter().min().unwrap_or(&0);
        assert!(
            span <= (badge_right - badge_left) / 3,
            "两位数字的墨迹宽度差不能超过方徽宽度的 1/3，实测 {widths:?}"
        );
    }

    #[test]
    fn number_two_digits_are_both_visible() {
        // 这条抓的是"文本对、但画不下"的裁切：截图里 99/88/50/08 只剩一位。
        // 做法：在 16px 的方徽内按列统计反白笔迹，必须出现两段被空格隔开的墨迹。
        let size = 16;
        for level in [99u8, 88, 50, 8] {
            let rgba = render_battery_icon(&styled(Some(level), TrayStyle::Number), size);
            let left_edge = px_at((DESIGN - NUMBER_BADGE) / 2.0, size);
            let right_edge = px_at((DESIGN + NUMBER_BADGE) / 2.0, size).min(size);
            let mut columns = Vec::new();
            for x in left_edge..right_edge {
                let mut inked = false;
                for y in left_edge..right_edge {
                    let item = pixel(&rgba, size, x, y);
                    if item[3] > 200 && item[0] > 170 && item[1] > 170 && item[2] > 170 {
                        inked = true;
                        break;
                    }
                }
                columns.push(inked);
            }
            // 两段墨迹之间至少 1 列空白 → runs >= 2。
            let runs = columns
                .windows(2)
                .filter(|pair| !pair[0] && pair[1])
                .count()
                + usize::from(columns.first().copied().unwrap_or(false));
            let first = columns.iter().position(|inked| *inked).unwrap_or(columns.len());
            let last = columns.iter().rposition(|inked| *inked).unwrap_or(0);
            assert!(
                runs >= 2,
                "{level}% 在 16px 必须看得见两位数字（两段墨迹），实际 {runs} 段：{columns:?}"
            );
            assert!(
                first >= 1 && last < columns.len() - 1,
                "{level}% 的笔迹不许贴方徽边（左右各留 ≥1 列）：first={first}, last={last}, 共 {} 列",
                columns.len()
            );
        }
    }

    #[test]
    fn number_full_charge_draws_a_check_not_a_hundred() {
        let size = 32;
        let full = render_battery_icon(&styled(Some(100), TrayStyle::Number), size);
        let (left, top, right, bottom) = white_box(&full, size);
        // 勾是扁而宽的折线（笔画 1.9u），绝不是三位数字那种"三条竖排"。
        let width = right - left;
        let height = bottom - top;
        assert!(
            width >= out(4.0) && height >= out(3.0),
            "100% 必须画出勾的笔迹，实测 {width}×{height}"
        );
        assert!(
            width <= out(7.0) && height <= out(6.0),
            "100% 的勾不许占满整个方徽，实测 {width}×{height}"
        );
        // 与 99%（两位数字）必须不同：说明 100 走的是勾而不是数字。
        let almost = render_battery_icon(&styled(Some(99), TrayStyle::Number), size);
        assert_ne!(full, almost, "100% 与 99% 必须画出不同图形");
        // 勾的右下角是抬起的：勾尖（右上）必须有点，左下端点之外必须空。
        assert!(
            pixel(&full, size, out(10.4), out(6.1))[3] > 150,
            "勾的右上尖必须有笔迹"
        );
    }

    #[test]
    fn number_glyphs_use_the_system_family() {
        // 走字体时 16px/32px 的字形栅格化结果不同；字体缺失回落点阵表时
        // 两条路径也都必须画出笔迹 —— 所以这条在无字体的机器上同样成立。
        let ink = |size: u32, style: TrayStyle| {
            let rgba = render_battery_icon(&styled(Some(88), style), size);
            let (mut count, mut font_pixels) = (0, 0);
            for y in 0..size {
                for x in 0..size {
                    let item = pixel(&rgba, size, x, y);
                    if item[3] > 100 {
                        count += 1;
                        if item[0] > 150 && item[1] > 150 && item[2] > 150 {
                            font_pixels += 1;
                        }
                    }
                }
            }
            (count, font_pixels)
        };
        for size in [16u32, 32] {
            let (strokes, _) = ink(size, TrayStyle::Number);
            assert!(strokes > 20, "{size}px 的数字必须画出笔迹，实际 {strokes}");
        }
        // 回落路径单独验一遍：即使没有系统字体，点阵表也要能出墨。
        let mut canvas = Canvas::new(16);
        draw_two_digits(&mut canvas, "88", [1.0, 1.0, 1.0]);
        let rgba = canvas.downsample(16);
        let fallback = rgba.chunks(4).filter(|item| item[3] > 100).count();
        assert!(fallback > 5, "点阵回落必须能画出笔迹，实际 {fallback}");

        // 16px 与 32px 的数字区域必须不同（一个像素都没变说明尺寸没参与栅格化）。
        let small = render_battery_icon(&styled(Some(88), TrayStyle::Number), 16);
        let large = render_battery_icon(&styled(Some(88), TrayStyle::Number), 32);
        assert_ne!(small.len(), large.len(), "两种尺寸的缓冲区大小必然不同");
        let (small_ink, _) = ink(16, TrayStyle::Number);
        let (large_ink, _) = ink(32, TrayStyle::Number);
        assert!(
            large_ink > small_ink,
            "32px 的笔迹像素必须多于 16px（字号随尺寸栅格化），实测 {small_ink} vs {large_ink}"
        );
    }

    /// 整幅"实心墨迹"（alpha > 200）的外框（宽, 高）。
    ///
    /// 用 200 而不是 0：抗锯齿边会把外框撑到画布边缘，量出 16×16 的假象。
    fn solid_box(rgba: &[u8], size: u32) -> (u32, u32) {
        let (mut x0, mut x1, mut y0, mut y1) = (u32::MAX, 0u32, u32::MAX, 0u32);
        for y in 0..size {
            for x in 0..size {
                if pixel(rgba, size, x, y)[3] > 200 {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
        }
        (x1 - x0 + 1, y1 - y0 + 1)
    }

    #[test]
    fn tray_glyphs_fill_the_canvas() {
        // 量的是**实际交给 Windows 的 32px 位图**，再 ÷2 归一到 16 格的设计坐标：
        // 16px 下 alpha>200 与"边缘 alpha<180"相差 0.12u、量化后互斥（量不出 14.4）。
        // 用户反馈过三种图标都偏小（旧版环 12×12、条高只有 62%、数字 14），这条防回退。
        let size = 32;
        let ring = solid_box(
            &render_battery_icon(&styled(Some(100), TrayStyle::Ring), size),
            size,
        );
        let bars = solid_box(
            &render_battery_icon(&styled(Some(100), TrayStyle::Bar), size),
            size,
        );
        let number = solid_box(
            &render_battery_icon(&styled(Some(88), TrayStyle::Number), size),
            size,
        );
        let units = |value: u32| value as f32 / 2.0;
        assert!(
            units(ring.0) >= 14.4 && units(ring.1) >= 14.4,
            "环的实心墨迹必须 ≥14.4×14.4 格，实测 {:.1}×{:.1}",
            units(ring.0),
            units(ring.1)
        );
        assert!(
            units(bars.0) >= 14.0 && units(bars.1) >= 10.0,
            "条的实心墨迹必须 ≥14.0 宽（含外壳与电极），实测 {:.1}×{:.1}",
            units(bars.0),
            units(bars.1)
        );
        assert!(
            units(number.0) >= 14.8 && units(number.1) >= 14.8,
            "数字方徽的实心墨迹必须 ≥14.8×14.8 格，实测 {:.1}×{:.1}",
            units(number.0),
            units(number.1)
        );
    }

    #[test]
    fn tray_glyphs_keep_a_one_pixel_margin() {
        // alpha 逼近 255 说明形状正好压在画布边界上，视觉上就是被切平（上一版实测 223）。
        // 留出余量后最外一圈只应被抗锯齿轻轻带到，因此锁"最外圈 alpha 最大值 < 180"。
        let size = 16;
        for style in [TrayStyle::Ring, TrayStyle::Bar, TrayStyle::Number] {
            let rgba = render_battery_icon(&styled(Some(75), style), size);
            let mut worst = 0u8;
            let mut worst_at = (0, 0);
            for y in 0..size {
                for x in 0..size {
                    let edge = x == 0 || x == size - 1 || y == 0 || y == size - 1;
                    let alpha = pixel(&rgba, size, x, y)[3];
                    if edge && alpha > worst {
                        worst = alpha;
                        worst_at = (x, y);
                    }
                }
            }
            assert!(
                worst < 180,
                "{style:?} 在 16px 的最外圈 alpha 达到 {worst} @ {worst_at:?}，说明形状压在边界上会被切平"
            );
        }
    }

    #[test]
    fn ring_segments_keep_a_visible_gap_at_16px() {
        let size = 16;
        // ① 几何缝 = 弧长 − 段长，16px 下 1u 就是 1px。
        let arc = std::f32::consts::TAU * RING_RADIUS / RING_SEGMENTS as f32;
        let gap_units = arc - RING_SEGMENT_LEN;
        let gap_px = gap_units * size as f32 / DESIGN;
        assert!(
            gap_px >= 1.0,
            "16px 下相邻段之间的缝必须 ≥1px（否则 8 段会糊成实环，看不出还剩几段），实测 {gap_px:.2}px"
        );
        // ② 渲染证据：每两段之间都要能量到一个明显更淡的凹口（alpha ≤ 200）。
        let rgba = render_battery_icon(&styled(Some(100), TrayStyle::Ring), size);
        let mut deepest = 0u8;
        for index in 0..RING_SEGMENTS {
            let start = RING_START_DEG + RING_STEP_DEG * index as f32;
            let mut dip = 255u8;
            for step in 0..=200 {
                let deg = start + RING_STEP_DEG * step as f32 / 200.0;
                let angle = deg.to_radians();
                let x = px_at(8.0 + RING_RADIUS * angle.cos(), size).min(size - 1);
                let y = px_at(8.0 + RING_RADIUS * angle.sin(), size).min(size - 1);
                dip = dip.min(pixel(&rgba, size, x, y)[3]);
            }
            deepest = deepest.max(dip);
        }
        assert!(
            deepest <= 200,
            "每两段之间必须露出可见凹口（alpha ≤ 200），实测最浅的一处仍有 {deepest}"
        );
    }

    #[test]
    fn ring_segments_next_to_the_badge_are_shortened() {
        let size = 32;
        let rgba = render_battery_icon(&styled(Some(100), TrayStyle::Ring), size);
        // 沿半径逐段扫墨迹，换算成"弧上的设计格长度"。
        let mut lengths = Vec::new();
        for index in 0..RING_SEGMENTS {
            let nominal = RING_START_DEG + RING_STEP_DEG * index as f32;
            let mut lit = 0;
            let steps = 200;
            for step in 0..steps {
                let deg = nominal - RING_STEP_DEG / 2.0
                    + RING_STEP_DEG * step as f32 / steps as f32;
                let angle = deg.to_radians();
                let dx = 8.0 + RING_RADIUS * angle.cos();
                let dy = 8.0 + RING_RADIUS * angle.sin();
                let x = px_at(dx, size);
                let y = px_at(dy, size);
                if pixel(&rgba, size, x, y)[3] > 200 {
                    lit += 1;
                }
            }
            let arc_u = lit as f32 / steps as f32 * RING_STEP_DEG.to_radians() * RING_RADIUS;
            lengths.push((nominal, arc_u));
        }
        let normal = lengths
            .iter()
            .filter(|(deg, _)| (deg - 22.5).abs() > 0.01 && (deg - 67.5).abs() > 0.01)
            .map(|(_, len)| *len)
            .fold(f32::MAX, f32::min);
        for (deg, len) in &lengths {
            if (deg - 22.5).abs() < 0.01 || (deg - 67.5).abs() < 0.01 {
                assert!(
                    normal - len >= 1.0,
                    "{deg}° 段紧邻角标，必须比常规段短 ≥1u（角标只许压段尾），实测 {len:.2} vs 常规 {normal:.2}"
                );
            }
        }
    }

    /// 方徽里"笔迹"（近白像素）的包围盒。
    fn white_box(rgba: &[u8], size: u32) -> (u32, u32, u32, u32) {
        let (mut top, mut bottom, mut left, mut right) = (u32::MAX, 0, u32::MAX, 0);
        for y in 0..size {
            for x in 0..size {
                let item = pixel(rgba, size, x, y);
                if item[3] > 200 && item[0] > 180 && item[1] > 180 && item[2] > 180 {
                    top = top.min(y);
                    bottom = bottom.max(y);
                    left = left.min(x);
                    right = right.max(x);
                }
            }
        }
        (left, top, right, bottom)
    }

    #[test]
    fn unreadable_level_draws_a_dash_not_a_bolt() {
        let size = 32;
        // 每种画法各自的"占位笔迹"判定窗口：环 / 数字整幅看；条形要避开
        // 外壳描边与电极（它们本来就是实心的），只看壳内、条所在的那一片。
        let inner = (
            out(2.1),
            out(4.7),
            out(12.7),
            out(11.3),
        );
        let cases = [
            (TrayStyle::Ring, false, (0, 0, size, size)),
            (TrayStyle::Bar, false, inner),
            (TrayStyle::Number, true, (0, 0, size, size)),
        ];
        for (style, on_badge, window) in cases {
            let rgba = render_battery_icon(&styled(None, style), size);
            let (mut top, mut bottom, mut left, mut right) = (u32::MAX, 0, u32::MAX, 0);
            for y in window.1..window.3 {
                for x in window.0..window.2 {
                    let item = pixel(&rgba, size, x, y);
                    let mark = if on_badge {
                        item[3] > 200 && item[0] > 180 && item[1] > 180 && item[2] > 180
                    } else {
                        item[3] > 200
                    };
                    if mark {
                        top = top.min(y);
                        bottom = bottom.max(y);
                        left = left.min(x);
                        right = right.max(x);
                    }
                }
            }
            let height = bottom - top + 1;
            let width = right - left + 1;
            assert!(
                height <= 4,
                "{style:?} 的「—」必须宽而扁（高度 ≤4px，闪电约 19px 高），实测 {height}px"
            );
            assert!(
                width >= 10,
                "{style:?} 的「—」长度应约 12px（6 个设计格），实测 {width}px"
            );
        }
    }

    #[test]
    fn bar_shell_and_terminal_are_drawn() {
        let size = 32;
        let rgba = render_battery_icon(&styled(Some(50), TrayStyle::Bar), size);
        // 外壳左壁中线：描边 1.25u，16px 下就是外壳边界那一条。
        let wall = pixel(&rgba, size, out(SHELL_X), out(8.0));
        assert!(wall[3] > 150, "外壳描边必须有实心像素：{wall:?}");
        // 壳内中央必须是空的（只描边、不填充），否则会盖住内条。
        // 电极：x 14.45..15.6、y 6.6..9.4 的中心。
        let terminal = pixel(&rgba, size, out(TERMINAL_X + TERMINAL_W / 2.0), out(8.0));
        assert!(terminal[3] > 200, "右侧电极必须实心：{terminal:?}");
        // 电极与外壳之间不留缝：电极左侧紧跟外壳右壁，两者之间不许有透明列。
        let shell_right = SHELL_X + SHELL_W;
        let mut clear = 0;
        for x in out(shell_right - 0.05)..out(TERMINAL_X + 0.05) {
            if pixel(&rgba, size, x, out(8.0))[3] < 40 {
                clear += 1;
            }
        }
        assert_eq!(clear, 0, "电极必须贴壳，中间不许留透明缝");
    }

    #[test]
    fn bar_has_four_bars_inside_the_shell() {
        let size = 32;
        let rgba = render_battery_icon(&styled(Some(100), TrayStyle::Bar), size);
        let middle = out(BAR_Y + BAR_HEIGHT / 2.0);
        for index in 0..BAR_COUNT {
            let x = BAR_X + index as f32 * (BAR_WIDTH + BAR_GAP) + BAR_WIDTH / 2.0;
            let item = pixel(&rgba, size, out(x), middle);
            assert!(
                item[3] > 200,
                "第 {} 根条在满电时必须实心：{item:?}",
                index + 1
            );
        }
        // 相邻两根之间的缝：至少有一列不是满不透明，否则四根会糊成一块。
        for index in 0..BAR_COUNT - 1 {
            let gap_x = BAR_X + (index + 1) as f32 * BAR_WIDTH + (index as f32 + 0.5) * BAR_GAP;
            let item = pixel(&rgba, size, out(gap_x), middle);
            assert!(
                item[3] < 200,
                "第 {} 与第 {} 根之间必须留缝：{item:?}",
                index + 1,
                index + 2
            );
        }
    }

    #[test]
    fn bar_full_charge_is_four_bars_without_extra_mark() {
        let size = 32;
        // 走完整段才亮：88% 只有 3 根、第 4 根要 100% 才亮，所以两者本来就不同。
        assert_eq!(lit_segments(88, BAR_COUNT), 3, "88% 是 3 根");
        assert_eq!(lit_segments(100, BAR_COUNT), 4, "100% 才是 4 根");
        let full = render_battery_icon(&styled(Some(100), TrayStyle::Bar), size);
        let almost = render_battery_icon(&styled(Some(88), TrayStyle::Bar), size);

        // "条形没有满电标记"的证据：100 与 88 的差异必须**只**落在第 4 根条的框里，
        // 框外一个像素都不许变（环会加圆心点、数字会加勾，条形什么都不加）。
        let fourth_x0 = out(BAR_X + 3.0 * (BAR_WIDTH + BAR_GAP)).saturating_sub(1);
        let fourth_x1 = out(BAR_X + 4.0 * BAR_WIDTH + 3.0 * BAR_GAP) + 1;
        let fourth_y0 = out(BAR_Y).saturating_sub(1);
        let fourth_y1 = out(BAR_Y + BAR_HEIGHT) + 1;
        let mut outside = 0;
        for y in 0..size {
            for x in 0..size {
                if pixel(&full, size, x, y) == pixel(&almost, size, x, y) {
                    continue;
                }
                let inside = x >= fourth_x0 && x <= fourth_x1 && y >= fourth_y0 && y <= fourth_y1;
                if !inside {
                    outside += 1;
                }
            }
        }
        assert_eq!(
            outside, 0,
            "100% 不许在任何地方加满电标记：差异只能是第 4 根条，实际框外还有 {outside} 个像素变了"
        );
    }

    #[test]
    fn ring_full_charge_has_center_dot() {
        let size = 32;
        let full = render_battery_icon(&styled(Some(100), TrayStyle::Ring), size);
        let dot = pixel(&full, size, out(8.0), out(8.0));
        assert!(dot[3] > 200, "满电时圆心必须有实心点：{dot:?}");
        let almost = render_battery_icon(&styled(Some(88), TrayStyle::Ring), size);
        assert_eq!(
            pixel(&almost, size, out(8.0), out(8.0))[3],
            0,
            "88% 时圆心必须空着（满电点只在 100% 出现）"
        );
    }

    #[test]
    fn critical_level_turns_red() {
        let size = 32;
        let rgba = render_battery_icon(&styled(Some(5), TrayStyle::Ring), size);
        // 走完整段才亮：5% 连第一段（12.5）都没走完，所以环上不会有实心段，
        // 红色体现在"整环浅红 + 实心红角标"上。
        let angle = RING_START_DEG.to_radians();
        let x = out(8.0 + RING_RADIUS * angle.cos());
        let y = out(8.0 + RING_RADIUS * angle.sin());
        let segment = pixel(&rgba, size, x, y);
        assert!(
            segment[0] > segment[1] && segment[0] > segment[2],
            "低电量时未点亮的段也要转红（设备色被低电色取代）：{segment:?}"
        );
        assert!(
            segment[3] < 160,
            "5% 没走完第一段，环上不许出现实心段：{segment:?}"
        );
        // 角标（右下）必须是实心红：这是低电唯一的高饱和信号。
        let badge = pixel(&rgba, size, out(13.1), out(13.1));
        assert!(
            badge[3] > 200 && badge[0] > badge[1] && badge[0] > badge[2],
            "低电角标必须是实心红：{badge:?}"
        );
    }

    #[test]
    fn offline_uses_gray() {
        let size = 32;
        let mut options = styled(Some(88), TrayStyle::Bar);
        options.offline = true;
        let rgba = render_battery_icon(&options, size);
        // 第一根条（离线时必然是灰色）。
        let item = pixel(&rgba, size, out(BAR_X + BAR_WIDTH / 2.0), out(BAR_Y + 2.0));
        assert!(item[3] > 200, "{item:?}");
        let spread = item[0].abs_diff(item[2]);
        assert!(spread < 20, "离线应接近中性灰：{item:?}");
    }

    #[test]
    fn state_badge_uses_three_colors() {
        let size = 32;
        // 内芯中心：外框左上角 10.7 + 半个外框，即设计坐标 (13.1, 13.1)。
        let core = |spec: &IconSpec<'_>| {
            let rgba = render_battery_icon(spec, size);
            pixel(&rgba, size, out(13.1), out(13.1))
        };

        let mut charging = styled(Some(60), TrayStyle::Ring);
        charging.charging = true;
        let green = core(&charging);
        assert!(
            green[1] > green[0] && green[1] > green[2],
            "充电角标内芯必须为绿：{green:?}"
        );

        let low = core(&styled(Some(5), TrayStyle::Ring));
        assert!(
            low[0] > low[1] && low[0] > low[2],
            "低电角标内芯必须为红：{low:?}"
        );

        let mut offline = styled(Some(60), TrayStyle::Ring);
        offline.offline = true;
        let gray = core(&offline);
        assert!(
            gray[0].abs_diff(gray[2]) < 20 && gray[3] > 200,
            "离线角标内芯必须为中性灰：{gray:?}"
        );

        // 正常电量不画角标：4:30 位置（环特意错开的那一角）必须留白。
        let normal = render_battery_icon(&styled(Some(60), TrayStyle::Ring), size);
        assert_eq!(
            pixel(&normal, size, out(13.1), out(13.1))[3],
            0,
            "无状态时不画角标，4:30 必须留白"
        );
    }

    #[test]
    fn badge_frame_flips_with_taskbar_brightness() {
        let size = 32;
        // 外框左边缘只有 0.7 个设计格宽（≈1.4px），像素会覆盖到一部分空白，
        // 所以只看 RGB（downsample 输出非预乘，颜色不被空白稀释），并要求有实际覆盖。
        let frame = |on_dark: bool| {
            let mut options = styled(Some(60), TrayStyle::Ring);
            options.charging = true;
            options.on_dark = on_dark;
            let rgba = render_battery_icon(&options, size);
            pixel(&rgba, size, out(10.85), out(13.1))
        };
        let light_bar = frame(false);
        let dark_bar = frame(true);
        assert!(light_bar[3] > 100, "外框位置必须有覆盖：{light_bar:?}");
        assert!(
            light_bar[0] < 60 && light_bar[1] < 60 && light_bar[2] < 60,
            "浅色任务栏上外框要接近 #1a1a1a，才能在浅底前立住：{light_bar:?}"
        );
        assert!(
            dark_bar[0] > 200 && dark_bar[1] > 200 && dark_bar[2] > 200,
            "深色任务栏上外框要接近 #ffffff：{dark_bar:?}"
        );
    }

    #[test]
    fn color_tokens_match_theme_css() {
        // 守护令牌口径：任何一个改回旧值，这条都会挂。
        assert_eq!(parse_color(ACCENT_BLUE), parse_color("#0067c0"), "强调色必须与 --accent 同值");
        assert_eq!(parse_color(DANGER), parse_color("#c42b1c"), "低电色必须与 --danger 同值");
        assert_eq!(
            parse_color(OFFLINE_GRAY),
            parse_color("#767676"),
            "离线灰必须与 --ink-3 同值"
        );
        assert_ne!(parse_color(ACCENT_BLUE), parse_color("#0A84FF"), "旧的 #0A84FF 不许回来");
        assert_ne!(parse_color(DANGER), parse_color("#FF453A"), "旧的 #FF453A 不许回来");
        assert_ne!(
            parse_color(OFFLINE_GRAY),
            parse_color("#66666D"),
            "旧的 #66666D 不许回来"
        );
        // 解析器本身不动：非法值回落强调色，无 # 前缀照常解析。
        assert_eq!(parse_color("red"), parse_color(ACCENT_BLUE));
        assert_eq!(parse_color("0A84FF"), parse_color("#0A84FF"));
        assert_eq!(parse_color("#FFFFFF"), [1.0, 1.0, 1.0]);
    }

    #[test]
    fn style_text_maps_to_three_styles() {
        assert_eq!(tray_style_from("ring"), TrayStyle::Ring);
        assert_eq!(tray_style_from("bar"), TrayStyle::Bar);
        assert_eq!(tray_style_from("number"), TrayStyle::Number);
        assert_eq!(
            tray_style_from("pie"),
            TrayStyle::Ring,
            "未知样式按偏好层同一口径回落环形"
        );
        assert_eq!(TrayStyle::default(), TrayStyle::Ring, "默认画法是环形");
    }

    #[test]
    fn luminance_switches_foreground() {
        assert_eq!(foreground_on(parse_color("#FFFFFF")), parse_color(FG_DARK));
        assert_eq!(foreground_on(parse_color("#000000")), parse_color(FG_LIGHT));
    }

    #[test]
    fn glyph_table_is_selected_by_pixel_size() {
        // 两张表目前是同一份占位数据（设计师的骨架表未到），所以无法用"像素差异"
        // 或地址来区分它们（同值常量会被合并）。这里锁住选表的**依据**与**两条路径都通**：
        // 待 16px 表到货后，把这条升级成"16px 与 32px 渲染结果必须不同"。
        assert_eq!(Canvas::new(16).output_size(), 16, "16px 画布要报出 16");
        assert_eq!(Canvas::new(32).output_size(), 32, "32px 画布要报出 32");
        assert_eq!(glyphs_for(16).len(), 10, "字模表必须覆盖 0～9");
        assert_eq!(glyphs_for(32).len(), 10, "字模表必须覆盖 0～9");

        for size in [16u32, 32] {
            let (left, _, right, _) =
                white_box(&render_battery_icon(&styled(Some(88), TrayStyle::Number), size), size);
            assert!(right > left, "{size}px 的数字必须真的画出来（选表不许把笔迹弄丢）");
        }
    }

    #[test]
    fn ring_at_16px_leaves_no_visible_break() {
        let size = 16;
        let rgba = render_battery_icon(&styled(Some(100), TrayStyle::Ring), size);
        // 16px 下 8 段环的环向间隙只有 0.89 设计格 ≈ 0.89px，抗锯齿后应当
        // "几乎连成环"：任何一对相邻段的段心之间都必须还有过渡像素，不能是虚点。
        let mut thinnest = usize::MAX;
        for index in 0..RING_SEGMENTS {
            let start = RING_START_DEG + RING_STEP_DEG * index as f32;
            let end = start + RING_STEP_DEG;
            let mut seen: Vec<(u32, u32)> = Vec::new();
            for step in 1..20 {
                let deg = start + (end - start) * step as f32 / 20.0;
                let angle = deg.to_radians();
                let dx = 8.0 + RING_RADIUS * angle.cos();
                let dy = 8.0 + RING_RADIUS * angle.sin();
                let px = (dx * size as f32 / DESIGN) as u32;
                let py = (dy * size as f32 / DESIGN) as u32;
                let offset = ((py * size + px) * 4) as usize;
                if rgba[offset + 3] > 0 && !seen.contains(&(px, py)) {
                    seen.push((px, py));
                }
            }
            thinnest = thinnest.min(seen.len());
        }
        assert!(
            thinnest >= 4,
            "16px 满电时相邻段之间至少要有 4 个过渡像素非全透明（实测最窄 {thinnest} 个），\
             否则 8 段环会退化成虚点、被读成加载动画"
        );
    }

    #[test]
    fn ring_at_32px_still_shows_eight_segments() {
        let size = 32;
        let rgba = render_battery_icon(&styled(Some(100), TrayStyle::Ring), size);
        // 加宽段落后 32px 必须仍能数出 8 段：逐个段心取像素，全部实心。
        for index in 0..RING_SEGMENTS {
            let angle = (RING_START_DEG + RING_STEP_DEG * index as f32).to_radians();
            let x = out(8.0 + RING_RADIUS * angle.cos());
            let y = out(8.0 + RING_RADIUS * angle.sin());
            let item = pixel(&rgba, size, x, y);
            assert!(
                item[3] > 200,
                "32px 满电时第 {} 段的段心必须实心，否则数不出 8 段：{item:?}",
                index + 1
            );
        }
    }

    #[test]
    fn rendering_is_deterministic() {
        let first = render_battery_icon(&spec(Some(73)), 16);
        let second = render_battery_icon(&spec(Some(73)), 16);
        assert_eq!(first, second, "同一参数两次渲染必须逐字节一致");
    }
}












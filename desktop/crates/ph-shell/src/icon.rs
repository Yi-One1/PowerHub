//! 托盘图标的软件渲染：纯 Rust 生成 RGBA，不依赖图片资源与 UI 框架。
//!
//! 设计坐标固定为 16×16（Windows 任务栏最常见的实际尺寸），按 4× 超采样后
//! 缩到目标尺寸，边缘因此是平滑的。两种画法：
//!
//! * `show_percent` 且读得到电量 —— 圆角徽标 + 数字，充电时右下角绿点；
//! * 其余情况 —— 电池外壳 + 按比例填充，读不到电量也能表达"在线/离线/充电"。

/// 图标绘制参数。
#[derive(Debug, Clone, Copy)]
pub struct IconSpec<'a> {
    /// 电量百分比；`None` 表示读不到。
    pub level: Option<u8>,
    /// 设备颜色（`#RRGGBB`）。
    pub color: &'a str,
    /// 是否充电。
    pub charging: bool,
    /// 是否在图标上显示百分比数字。
    pub show_percent: bool,
    /// 是否离线（灰色占位）。
    pub offline: bool,
}

/// 默认强调色。
const ACCENT_BLUE: &str = "#0A84FF";
/// 低电量红色。
const DANGER: &str = "#FF453A";
/// 离线灰。
const OFFLINE_GRAY: &str = "#66666D";
/// 充电绿。
const OK_GREEN: &str = "#2FC48A";
/// 深色前景。
const FG_DARK: &str = "#1C1C1E";
/// 浅色前景。
const FG_LIGHT: &str = "#FFFFFF";

/// 设计画布边长。
const DESIGN: f32 = 16.0;
/// 超采样倍数。
const SUPERSAMPLE: usize = 4;
/// 数字模式徽标内缩。
const BADGE_INSET: f32 = 0.5;
/// 徽标圆角。
const BADGE_RADIUS: f32 = 4.6;
/// 充电角标半径。
const CHARGE_DOT_RADIUS: f32 = 2.4;

/// 3×5 点阵数字（每行 3 位）。
const DIGITS: [[u8; 5]; 10] = [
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

    if spec.show_percent {
        if let Some(level) = spec.level {
            draw_percent(&mut canvas, level, base, spec.charging);
            return canvas.downsample(size);
        }
        if spec.charging {
            // 充电但读不到电量：底色设备原色 + 正中高对比闪电。
            canvas.fill_rounded_rect(
                BADGE_INSET,
                BADGE_INSET,
                DESIGN - 2.0 * BADGE_INSET,
                DESIGN - 2.0 * BADGE_INSET,
                BADGE_RADIUS,
                [base[0], base[1], base[2], 1.0],
            );
            draw_bolt_contrast(&mut canvas, DESIGN / 2.0, DESIGN / 2.0, 9.6, base);
            return canvas.downsample(size);
        }
    }

    draw_shell(&mut canvas, spec.level, base, spec.charging);
    canvas.downsample(size)
}

/// 数字模式：圆角徽标 + 点阵数字 + 充电角标。
fn draw_percent(canvas: &mut Canvas, level: u8, base: [f32; 3], charging: bool) {
    canvas.fill_rounded_rect(
        BADGE_INSET,
        BADGE_INSET,
        DESIGN - 2.0 * BADGE_INSET,
        DESIGN - 2.0 * BADGE_INSET,
        BADGE_RADIUS,
        [base[0], base[1], base[2], 1.0],
    );

    let text = format!("{}", level.min(100));
    let fg = foreground_on(base);
    draw_digits(canvas, &text, fg);

    if charging {
        let center = DESIGN - BADGE_INSET - CHARGE_DOT_RADIUS;
        canvas.fill_circle(
            center,
            center,
            CHARGE_DOT_RADIUS,
            {
                let green = parse_color(OK_GREEN);
                [green[0], green[1], green[2], 1.0]
            },
        );
        draw_bolt_contrast(
            canvas,
            center,
            center,
            CHARGE_DOT_RADIUS * 1.9,
            parse_color(OK_GREEN),
        );
    }
}

/// 电池外壳模式。
fn draw_shell(canvas: &mut Canvas, level: Option<u8>, base: [f32; 3], charging: bool) {
    let ratio = f32::from(level.unwrap_or(0).min(100)) / 100.0;
    let (body_x, body_y, body_w, body_h) = (0.9, 3.5, 11.4, 9.0);
    let radius = 2.6;

    // 电芯凸起。
    canvas.fill_rounded_rect(
        body_x + body_w + 0.4,
        body_y + 2.4,
        1.6,
        4.2,
        0.6,
        [base[0], base[1], base[2], 0.22],
    );
    // 外壳底色。
    canvas.fill_rounded_rect(
        body_x,
        body_y,
        body_w,
        body_h,
        radius,
        [base[0], base[1], base[2], 0.28],
    );
    if ratio > 0.0 {
        let inner_w = body_w - 1.8;
        let inner_h = body_h - 1.8;
        let fill_w = inner_w.min((inner_w * ratio).max(2.2));
        canvas.fill_rounded_rect(
            body_x + 0.9,
            body_y + 0.9,
            fill_w,
            inner_h,
            radius * 0.62,
            [base[0], base[1], base[2], 1.0],
        );
    }
    // 描边。
    canvas.stroke_rounded_rect(
        Area {
            x: body_x,
            y: body_y,
            w: body_w,
            h: body_h,
        },
        radius,
        1.15,
        [base[0], base[1], base[2], 0.92],
    );
    if charging {
        draw_bolt_contrast(canvas, body_x + body_w / 2.0, body_y + body_h / 2.0, 6.4, base);
    }
}

/// 高对比闪电：主体反色，外面一圈反向细边。
fn draw_bolt_contrast(canvas: &mut Canvas, cx: f32, cy: f32, size: f32, background: [f32; 3]) {
    let fg = foreground_on(background);
    let edge = if relative_luminance(fg) > 0.5 {
        [0.0, 0.0, 0.0, 0.75]
    } else {
        [1.0, 1.0, 1.0, 0.75]
    };
    canvas.fill_polygon(&bolt_points(cx, cy, size * 1.16), edge);
    canvas.fill_polygon(&bolt_points(cx, cy, size), [fg[0], fg[1], fg[2], 1.0]);
}

/// 闪电多边形顶点。
fn bolt_points(cx: f32, cy: f32, size: f32) -> Vec<(f32, f32)> {
    let half = size / 2.0;
    vec![
        (cx + half * 0.2, cy - half),
        (cx - half * 0.55, cy + half * 0.1),
        (cx - half * 0.02, cy + half * 0.1),
        (cx - half * 0.25, cy + half),
        (cx + half * 0.6, cy - half * 0.16),
        (cx + half * 0.05, cy - half * 0.16),
    ]
}

/// 点阵数字：按位数自动选字号，整体居中。
fn draw_digits(canvas: &mut Canvas, text: &str, color: [f32; 3]) {
    let count = text.chars().count().max(1);
    let (cell, gap) = match count {
        1 => (2.4, 0.0),
        2 => (1.9, 0.9),
        _ => (1.45, 0.55),
    };
    let width = 3.0 * cell * count as f32 + gap * (count as f32 - 1.0);
    let height = 5.0 * cell;
    let start_x = (DESIGN - width) / 2.0;
    let start_y = (DESIGN - height) / 2.0;

    for (index, ch) in text.chars().enumerate() {
        let Some(digit) = ch.to_digit(10) else {
            continue;
        };
        let pattern = DIGITS[digit as usize];
        let origin_x = start_x + index as f32 * (3.0 * cell + gap);
        for (row, bits) in pattern.iter().enumerate() {
            for column in 0..3 {
                if bits & (1 << (2 - column)) == 0 {
                    continue;
                }
                canvas.fill_rect(
                    origin_x + column as f32 * cell,
                    start_y + row as f32 * cell,
                    // 轻微重叠，避免缩放后出现缝。
                    cell * 1.02,
                    cell * 1.02,
                    [color[0], color[1], color[2], 1.0],
                );
            }
        }
    }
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

    fn stroke_rounded_rect(
        &mut self,
        area: Area,
        radius: f32,
        width: f32,
        color: [f32; 4],
    ) {
        let inner = (
            area.x + width,
            area.y + width,
            area.w - 2.0 * width,
            area.h - 2.0 * width,
        );
        self.for_each_pixel(|px, py, pixel| {
            let outer_hit = inside_rounded_rect(px, py, area.x, area.y, area.w, area.h, radius);
            let inner_hit = inside_rounded_rect(
                px,
                py,
                inner.0,
                inner.1,
                inner.2,
                inner.3,
                (radius - width).max(0.0),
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

    fn fill_polygon(&mut self, points: &[(f32, f32)], color: [f32; 4]) {
        self.for_each_pixel(|px, py, pixel| {
            if inside_polygon(px, py, points) {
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
    let cx = px.clamp(x + radius, x + w - radius);
    let cy = py.clamp(y + radius, y + h - radius);
    let dx = px - cx;
    let dy = py - cy;
    dx * dx + dy * dy <= radius * radius
}

fn inside_polygon(px: f32, py: f32, points: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut previous = points.len().saturating_sub(1);
    for current in 0..points.len() {
        let (x1, y1) = points[current];
        let (x2, y2) = points[previous];
        if (y1 > py) != (y2 > py) && px < (x2 - x1) * (py - y1) / (y2 - y1) + x1 {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(level: Option<u8>) -> IconSpec<'static> {
        IconSpec {
            level,
            color: "#0A84FF",
            charging: false,
            show_percent: true,
            offline: false,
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

    #[test]
    fn output_has_expected_size_and_transparent_corners() {
        let size = 32;
        let rgba = render_battery_icon(&spec(Some(80)), size);
        assert_eq!(rgba.len(), (size * size * 4) as usize);
        assert_eq!(pixel(&rgba, size, 0, 0)[3], 0);
        assert_eq!(pixel(&rgba, size, size - 1, size - 1)[3], 0);
    }

    #[test]
    fn badge_is_filled_and_has_digits() {
        let size = 32;
        let rgba = render_battery_icon(&spec(Some(88)), size);
        // 徽标左上角内部不透明（蓝色底）。
        let corner = pixel(&rgba, size, 8, 4);
        assert!(corner[3] > 200, "{corner:?}");
        assert!(corner[2] > corner[0], "徽标应为蓝色：{corner:?}");
        // 中心区域必须有比底色更亮的数字像素（88 是白字）。
        let mut bright = 0;
        for y in 8..24 {
            for x in 6..26 {
                let item = pixel(&rgba, size, x, y);
                if item[3] > 200 && item[0] > 180 && item[1] > 180 && item[2] > 180 {
                    bright += 1;
                }
            }
        }
        assert!(bright > 20, "应有白色数字像素，实际 {bright}");
    }

    #[test]
    fn critical_level_turns_red() {
        let size = 32;
        let rgba = render_battery_icon(&spec(Some(5)), size);
        let item = pixel(&rgba, size, 8, 4);
        assert!(item[0] > item[1] && item[0] > item[2], "{item:?}");
    }

    #[test]
    fn offline_uses_gray() {
        let size = 32;
        let mut options = spec(None);
        options.show_percent = false;
        options.offline = true;
        options.charging = false;
        let rgba = render_battery_icon(&options, size);
        // 电池外壳中段。
        let item = pixel(&rgba, size, 16, 16);
        assert!(item[3] > 0, "{item:?}");
        let spread = item[0].abs_diff(item[2]);
        assert!(spread < 20, "离线应接近中性灰：{item:?}");
    }

    #[test]
    fn charging_dot_is_green_and_only_when_charging() {
        let size = 32;
        let mut options = spec(Some(60));
        options.charging = true;
        let rgba = render_battery_icon(&options, size);
        // 取角标外缘（避开正中的白色闪电）。
        let dot = pixel(&rgba, size, 26, 21);
        assert!(dot[3] > 200, "{dot:?}");
        assert!(dot[1] > dot[0] && dot[1] > dot[2], "角标应为绿色：{dot:?}");

        let plain = render_battery_icon(&spec(Some(60)), size);
        let plain_pixel = pixel(&plain, size, 28, 8);
        assert!(plain_pixel[2] > plain_pixel[1], "未充电时应保持蓝色：{plain_pixel:?}");
    }

    #[test]
    fn shell_fill_grows_with_level() {
        let size = 32;
        let mut low = spec(Some(10));
        low.show_percent = false;
        let mut high = spec(Some(90));
        high.show_percent = false;
        let low_rgba = render_battery_icon(&low, size);
        let high_rgba = render_battery_icon(&high, size);
        let count = |rgba: &[u8]| {
            (0..size * size)
                .filter(|index| rgba[(*index * 4 + 3) as usize] > 200)
                .count()
        };
        assert!(count(&high_rgba) > count(&low_rgba));
    }

    #[test]
    fn rendering_is_deterministic() {
        let first = render_battery_icon(&spec(Some(73)), 16);
        let second = render_battery_icon(&spec(Some(73)), 16);
        assert_eq!(first, second);
    }

    #[test]
    fn color_parsing_falls_back_to_accent_blue() {
        assert_eq!(parse_color("#0A84FF"), parse_color(ACCENT_BLUE));
        assert_eq!(parse_color("0A84FF"), parse_color(ACCENT_BLUE));
        assert_eq!(parse_color("red"), parse_color(ACCENT_BLUE));
        assert_eq!(parse_color("#FFFFFF"), [1.0, 1.0, 1.0]);
    }

    #[test]
    fn luminance_switches_foreground() {
        assert_eq!(foreground_on(parse_color("#FFFFFF")), parse_color(FG_DARK));
        assert_eq!(foreground_on(parse_color("#000000")), parse_color(FG_LIGHT));
    }
}

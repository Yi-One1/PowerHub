//! Windows 系统通知（WinRT Toast）。
//!
//! # 为什么不用托盘气泡
//!
//! `Shell_NotifyIconW` 的 `NIF_INFO` 气泡只能挂在某枚托盘图标上：
//!
//! * 通知左上角的归属区图标 / 名称跟着第一枚托盘图标和 exe 版本信息走，
//!   不能单独换成软件图标和中文名；
//! * 同一应用连续发多条气泡时系统只保留一条，多台设备同时低电量会漏。
//!
//! WinRT Toast 用 `HKCU\Software\Classes\AppUserModelId\<id>` 里的
//! `DisplayName` / `IconUri` 指定归属区名称与图标；每条通知独立进入 Windows
//! 通知中心排队，内容左侧用 `appLogoOverride` 指定按设备类型绘制的白底黑线图标。

use std::path::{Path, PathBuf};

use ph_core::{APP_DISPLAY_NAME, APP_USER_MODEL_ID};
use windows::core::{HSTRING, PCWSTR};
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
    REG_OPTION_NON_VOLATILE, REG_SZ,
};

/// 设备类型图标输出边长：Windows Toast 在 100% 缩放下按 48×48 显示。
///
/// 直接按最终像素尺寸绘制，避免 256 被系统降采样后产生锯齿。
pub const DEVICE_ICON_SIZE: u32 = 48;

/// 图标白底、黑线、浅灰描边（浅色通知卡片上也能看清圆角方块轮廓）。
const TILE_WHITE: f32 = 255.0;
const BORDER_GRAY: f32 = 208.0;
/// 描边占设计格宽度（1 格 = 2 像素）。
const TILE_BORDER: f32 = 0.30;

/// 通知图标缓存目录名（位于数据目录下）。
const ICON_DIR: &str = "notify-icons";

/// 便携版 / 源码运行正常退出时清掉通知应用身份注册表，避免留下注册表项。
///
/// 安装版不调用：身份常驻，由卸载程序钩子清理。
pub fn unregister_app_identity() {
    for subkey in [app_model_id_subkey(), notification_settings_subkey()] {
        let wide = wide(&subkey);
        // SAFETY: 子键名是有效 UTF-16；键不存在时返回错误码，忽略即可。
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(wide.as_ptr()));
        }
    }
}

/// 写入通知应用身份：软件图标文件 + 注册表 `DisplayName` / `IconUri`。
///
/// 每次启动调用一次即可；图标内容没变就不重写文件。
pub fn register_app_identity(data_dir: &Path, app_icon_png: &[u8]) -> Result<(), String> {
    let dir = data_dir.join(ICON_DIR);
    std::fs::create_dir_all(&dir).map_err(|error| format!("创建通知图标目录失败：{error}"))?;
    let icon_path = dir.join("app.png");
    write_if_changed(&icon_path, app_icon_png)?;
    let absolute = absolute_path(&icon_path);
    write_registry_identity(&absolute.to_string_lossy())
}

/// 弹出一条系统通知；`icon` 是内容左侧的设备类型图标（PNG 路径）。
pub fn show(title: &str, message: &str, icon: Option<&Path>) -> Result<(), String> {
    let xml = toast_xml(title, message, icon);
    let document = XmlDocument::new().map_err(|error| format!("创建通知 XML 失败：{error}"))?;
    document
        .LoadXml(&HSTRING::from(xml.as_str()))
        .map_err(|error| format!("解析通知内容失败：{error}"))?;
    let toast = ToastNotification::CreateToastNotification(&document)
        .map_err(|error| format!("创建系统通知失败：{error}"))?;
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
        APP_USER_MODEL_ID,
    ))
    .map_err(|error| format!("连接 Windows 通知中心失败：{error}"))?;
    notifier
        .Show(&toast)
        .map_err(|error| format!("发送系统通知失败：{error}"))
}

/// 按设备类型生成（或复用缓存）48×48 的白底黑线 PNG 图标，返回绝对路径。
///
/// 未知设备类型用通用设备图标；每次渲染后内容没变就不重写文件。
#[must_use]
pub fn device_icon(data_dir: &Path, device_type: &str) -> Option<PathBuf> {
    let kind = icon_type(device_type);
    let dir = data_dir.join(ICON_DIR);
    std::fs::create_dir_all(&dir).ok()?;
    let target = dir.join(format!("{kind}.png"));
    write_if_changed(&target, &render_device_icon_png(device_type)).ok()?;
    Some(absolute_path(&target))
}

/// 把设备类型图标渲染成 PNG 字节（便于测试与缓存写入）。
#[must_use]
pub fn render_device_icon_png(device_type: &str) -> Vec<u8> {
    encode_png(&render_device_icon(device_type), DEVICE_ICON_SIZE).unwrap_or_default()
}

/// 拼出 Toast 内容 XML；标题、正文和路径都会做 XML 转义。
#[must_use]
pub fn toast_xml(title: &str, message: &str, icon: Option<&Path>) -> String {
    let mut xml = String::from(
        "<toast><visual><binding template=\"ToastGeneric\"><text>",
    );
    xml.push_str(&xml_escape(title));
    xml.push_str("</text><text>");
    xml.push_str(&xml_escape(message));
    xml.push_str("</text>");
    if let Some(path) = icon {
        xml.push_str("<image placement=\"appLogoOverride\" src=\"");
        xml.push_str(&xml_escape(&file_uri(&absolute_path(path))));
        xml.push_str("\"/>");
    }
    xml.push_str("</binding></visual></toast>");
    xml
}

/// 通知应用身份的注册表子键路径。
#[must_use]
pub fn app_model_id_subkey() -> String {
    format!(r"Software\Classes\AppUserModelId\{APP_USER_MODEL_ID}")
}

/// Windows「通知和操作」设置里本应用对应的子键。
fn notification_settings_subkey() -> String {
    format!(r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\{APP_USER_MODEL_ID}")
}

/// 设备类型 → 固定的图标类型名。
fn icon_type(device_type: &str) -> &'static str {
    match device_type {
        "mouse" => "mouse",
        "keyboard" => "keyboard",
        "headset" => "headset",
        "gamepad" => "gamepad",
        _ => "generic",
    }
}

/// 写文件；内容没变就跳过，避免每次启动都改磁盘。
fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Ok(existing) = std::fs::read(path) {
        if existing == bytes {
            return Ok(());
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("创建目录失败：{error}"))?;
    }
    std::fs::write(path, bytes).map_err(|error| format!("写入通知图标失败：{error}"))
}

/// 相对路径转绝对路径；不规范化成 `\\?\` 前缀，免得系统不认识图标路径。
fn absolute_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|dir| dir.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

/// 写注册表 `DisplayName` 与 `IconUri`。
fn write_registry_identity(icon_path: &str) -> Result<(), String> {
    let subkey = wide(&app_model_id_subkey());
    let mut key = HKEY::default();
    // SAFETY: 子键名是有效 UTF-16；成功后由本函数关闭。
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("写通知应用身份失败：错误码 {}", status.0));
    }
    let result = write_registry_string(key, "DisplayName", APP_DISPLAY_NAME)
        .and_then(|()| write_registry_string(key, "IconUri", icon_path));
    // SAFETY: key 由上面创建，且只关闭一次。
    unsafe {
        let _ = RegCloseKey(key);
    }
    result
}

/// 写一个 `REG_SZ` 字符串值。
fn write_registry_string(key: HKEY, name: &str, value: &str) -> Result<(), String> {
    let name_wide = wide(name);
    let data_wide = wide(value);
    let bytes = data_wide.len() * std::mem::size_of::<u16>();
    // SAFETY: 名称与数据都是有效 UTF-16 缓冲，长度按字节传入。
    let status = unsafe {
        RegSetValueExW(
            key,
            PCWSTR(name_wide.as_ptr()),
            0,
            REG_SZ,
            Some(std::slice::from_raw_parts(
                data_wide.as_ptr().cast::<u8>(),
                bytes,
            )),
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("写通知注册表值 {name} 失败：错误码 {}", status.0))
    }
}

/// UTF-16 编码并补结尾 0。
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// XML 文本 / 属性转义。
fn xml_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

/// 本地文件路径 → Toast XML 的 `file:///` 地址。
///
/// Windows Toast 按原始本地路径读取图片：中文、空格若做百分号编码（`%E7...`、`%20`），
/// 系统会把它当成文件名的一部分，安装到含中文的目录后设备图标就加载不出来。
/// 这里只统一成正斜杠并加前缀，XML 特殊字符交给 `xml_escape`。
fn file_uri(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut uri = String::from("file://");
    if !text.starts_with('/') {
        uri.push('/');
    }
    uri.push_str(&text);
    uri
}

/// 纯 Rust 绘制 48×48 RGBA：白色圆角方块底 + 黑色设备线条图标。
fn render_device_icon(device_type: &str) -> Vec<u8> {
    let size = DEVICE_ICON_SIZE as usize;
    let mut rgba = vec![0u8; size * size * 4];
    let pixel = 24.0 / DEVICE_ICON_SIZE as f32;
    let kind = icon_type(device_type);

    for y in 0..size {
        for x in 0..size {
            let cx = (x as f32 + 0.5) * pixel;
            let cy = (y as f32 + 0.5) * pixel;
            // 圆角方块底：24 格画布留 1.5 格边距，圆角 4.6。
            let tile = rounded_rect_sdf(cx, cy, 1.5, 1.5, 21.0, 21.0, 4.6);
            let alpha = (0.5 - tile / pixel).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            // 浅灰内描边：白底叠在浅色通知卡片上也能看清轮廓。
            let border = ((TILE_BORDER + tile) / pixel + 0.5).clamp(0.0, 1.0);
            let base = TILE_WHITE + (BORDER_GRAY - TILE_WHITE) * border;
            let glyph = glyph_coverage(kind, cx, cy, pixel);
            let value = (base * (1.0 - glyph)).round().clamp(0.0, 255.0) as u8;
            let index = (y * size + x) * 4;
            rgba[index] = value;
            rgba[index + 1] = value;
            rgba[index + 2] = value;
            rgba[index + 3] = (alpha * 255.0).round() as u8;
        }
    }
    rgba
}

/// 一个圆角矩形（用于 SDF 描边）。
#[derive(Clone, Copy)]
struct RoundedRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
}

const fn rect(x: f32, y: f32, w: f32, h: f32, radius: f32) -> RoundedRect {
    RoundedRect {
        x,
        y,
        w,
        h,
        radius,
    }
}

/// 各类设备图标的线条覆盖率（0..1）。
///
/// 统一 24 格画布、统一 2 格粗线条（48px 下正好 4px），四个图标的视觉占位
/// 都落在约 34–36 格像素见方：鼠标 24×34、键盘 34×24、手柄 36×25、耳机 36×31。
fn glyph_coverage(kind: &str, x: f32, y: f32, pixel: f32) -> f32 {
    const STROKE: f32 = 2.0;
    match kind {
        "mouse" => {
            let body = stroke_rounded_rect_cov(
                x,
                y,
                rect(7.0, 4.5, 10.0, 15.0, 5.0),
                STROKE,
                pixel,
            );
            let divider = stroke_segment_cov(x, y, (12.0, 4.5), (12.0, 9.5), STROKE, pixel);
            body.max(divider)
        }
        "keyboard" => {
            let mut cov =
                stroke_rounded_rect_cov(x, y, rect(4.5, 7.0, 15.0, 10.0, 1.8), STROKE, pixel);
            for left in [7.7, 10.1, 12.5, 14.9] {
                cov = cov.max(fill_rounded_rect_cov(
                    x,
                    y,
                    rect(left, 9.4, 1.4, 1.2, 0.3),
                    pixel,
                ));
            }
            cov.max(fill_rounded_rect_cov(
                x,
                y,
                rect(8.0, 12.8, 8.0, 1.2, 0.6),
                pixel,
            ))
        }
        "headset" => {
            let cov = stroke_arc_cov(x, y, 12.0, 12.5, 6.2, STROKE, pixel);
            let cov = cov.max(stroke_rounded_rect_cov(
                x,
                y,
                rect(4.1, 12.2, 3.4, 5.4, 1.5),
                STROKE,
                pixel,
            ));
            let cov = cov.max(stroke_rounded_rect_cov(
                x,
                y,
                rect(16.5, 12.2, 3.4, 5.4, 1.5),
                STROKE,
                pixel,
            ));
            const MIC: &[(f32, f32)] = &[
                (18.2, 17.8),
                (18.2, 19.0),
                (16.8, 19.8),
                (15.2, 19.8),
                (14.0, 19.8),
            ];
            cov.max(stroke_polyline_cov(x, y, MIC, STROKE, pixel))
        }
        "gamepad" => {
            let mut cov = stroke_rounded_rect_cov(
                x,
                y,
                rect(4.0, 6.8, 16.0, 10.4, 4.8),
                STROKE,
                pixel,
            );
            cov = cov.max(stroke_segment_cov(
                x,
                y,
                (7.2, 12.0),
                (10.4, 12.0),
                STROKE,
                pixel,
            ));
            cov = cov.max(stroke_segment_cov(
                x,
                y,
                (8.8, 10.4),
                (8.8, 13.6),
                STROKE,
                pixel,
            ));
            cov = cov.max(fill_circle_cov(x, y, 14.9, 10.8, 1.0, pixel));
            cov.max(fill_circle_cov(x, y, 16.9, 13.2, 1.0, pixel))
        }
        _ => {
            let mut cov =
                stroke_rounded_rect_cov(x, y, rect(4.5, 4.5, 15.0, 10.0, 1.8), STROKE, pixel);
            cov = cov.max(stroke_segment_cov(
                x, y, (12.0, 14.5), (12.0, 17.5), STROKE, pixel,
            ));
            cov.max(stroke_segment_cov(
                x, y, (8.5, 18.5), (15.5, 18.5), STROKE, pixel,
            ))
        }
    }
}

/// 圆角矩形的有符号距离（外部为正）。
fn rounded_rect_sdf(x: f32, y: f32, rx: f32, ry: f32, w: f32, h: f32, radius: f32) -> f32 {
    let center_x = rx + w * 0.5;
    let center_y = ry + h * 0.5;
    let dx = (x - center_x).abs() - (w * 0.5 - radius);
    let dy = (y - center_y).abs() - (h * 0.5 - radius);
    let outside = dx.max(0.0).hypot(dy.max(0.0));
    let inside = dx.max(dy).min(0.0);
    outside + inside - radius
}

/// 到线段的距离。
fn segment_distance(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let abx = bx - ax;
    let aby = by - ay;
    let length_sq = abx * abx + aby * aby;
    if length_sq <= f32::EPSILON {
        return (x - ax).hypot(y - ay);
    }
    let t = (((x - ax) * abx + (y - ay) * aby) / length_sq).clamp(0.0, 1.0);
    (x - (ax + t * abx)).hypot(y - (ay + t * aby))
}

/// 按半线宽覆盖抗锯齿：`distance` 是到线条中心的距离。
fn stroke_coverage(distance: f32, half_width: f32, pixel: f32) -> f32 {
    ((half_width - distance) / pixel + 0.5).clamp(0.0, 1.0)
}

fn stroke_rounded_rect_cov(
    x: f32,
    y: f32,
    rect: RoundedRect,
    stroke: f32,
    pixel: f32,
) -> f32 {
    let distance = rounded_rect_sdf(x, y, rect.x, rect.y, rect.w, rect.h, rect.radius).abs();
    stroke_coverage(distance, stroke * 0.5, pixel)
}

fn stroke_segment_cov(
    x: f32,
    y: f32,
    from: (f32, f32),
    to: (f32, f32),
    stroke: f32,
    pixel: f32,
) -> f32 {
    stroke_coverage(
        segment_distance(x, y, from.0, from.1, to.0, to.1),
        stroke * 0.5,
        pixel,
    )
}

/// 圆角矩形填充覆盖率（`sdf` 内负外正）。
fn fill_rounded_rect_cov(x: f32, y: f32, rect: RoundedRect, pixel: f32) -> f32 {
    let distance = rounded_rect_sdf(x, y, rect.x, rect.y, rect.w, rect.h, rect.radius);
    (0.5 - distance / pixel).clamp(0.0, 1.0)
}

/// 实心圆填充覆盖率。
fn fill_circle_cov(x: f32, y: f32, cx: f32, cy: f32, radius: f32, pixel: f32) -> f32 {
    ((radius - (x - cx).hypot(y - cy)) / pixel + 0.5).clamp(0.0, 1.0)
}

/// 上半圆弧描边覆盖率（`y` 轴向下，圆弧从左侧经顶部到右侧）。
fn stroke_arc_cov(
    x: f32,
    y: f32,
    cx: f32,
    cy: f32,
    radius: f32,
    stroke: f32,
    pixel: f32,
) -> f32 {
    let dx = x - cx;
    let dy = cy - y;
    let phi = dy.atan2(dx);
    let distance = if phi >= 0.0 {
        (dx.hypot(dy) - radius).abs()
    } else {
        let left = (x - (cx - radius)).hypot(y - cy);
        let right = (x - (cx + radius)).hypot(y - cy);
        left.min(right)
    };
    stroke_coverage(distance, stroke * 0.5, pixel)
}

fn stroke_polyline_cov(
    x: f32,
    y: f32,
    points: &[(f32, f32)],
    stroke: f32,
    pixel: f32,
) -> f32 {
    let mut cov = 0.0f32;
    for pair in points.windows(2) {
        cov = cov.max(stroke_segment_cov(
            x, y, pair[0], pair[1], stroke, pixel,
        ));
    }
    cov
}

/// RGBA8 → PNG（使用已有依赖 png，压缩后体积很小）。
fn encode_png(rgba: &[u8], size: u32) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_icon(kind: &str) -> (usize, Vec<u8>) {
        let png = render_device_icon_png(kind);
        assert!(
            png.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
            "{kind} 不是有效 PNG"
        );
        let decoder = png::Decoder::new(std::io::Cursor::new(png.as_slice()));
        let mut reader = decoder.read_info().expect("读取 PNG 头");
        let mut buffer = vec![0u8; reader.output_buffer_size().expect("PNG 大小")];
        let info = reader.next_frame(&mut buffer).expect("解码 PNG");
        assert_eq!(info.width, DEVICE_ICON_SIZE);
        assert_eq!(info.height, DEVICE_ICON_SIZE);
        (info.width as usize, buffer)
    }

    /// 深色线条（黑线抗锯齿主体）的包围盒：左上宽高。
    fn dark_box(rgba: &[u8], size: usize) -> (usize, usize, usize, usize) {
        let (mut left, mut top, mut right, mut bottom) = (usize::MAX, usize::MAX, 0, 0);
        let mut count = 0usize;
        for y in 0..size {
            for x in 0..size {
                let offset = (y * size + x) * 4;
                if rgba[offset + 3] > 128 && rgba[offset] < 80 {
                    left = left.min(x);
                    top = top.min(y);
                    right = right.max(x);
                    bottom = bottom.max(y);
                    count += 1;
                }
            }
        }
        assert!(count > 0, "图标必须有黑色线条");
        (left, top, right - left + 1, bottom - top + 1)
    }

    #[test]
    fn app_model_id_matches_tauri_identifier() {
        assert_eq!(
            app_model_id_subkey(),
            r"Software\Classes\AppUserModelId\cn.yi-one1.powerhub"
        );
        assert_eq!(
            notification_settings_subkey(),
            r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\cn.yi-one1.powerhub"
        );
    }

    #[test]
    fn device_icons_are_white_tile_black_glyph_and_consistent_size() {
        let mut boxes = Vec::new();
        for kind in ["mouse", "keyboard", "headset", "gamepad"] {
            let (size, rgba) = decode_icon(kind);
            assert_eq!(rgba[3], 0, "{kind} 左上角应透明（圆角外）");
            let center = ((size / 2) * size + size / 2) * 4;
            assert!(rgba[center + 3] > 0, "{kind} 中心必须有内容");
            let mut white = 0usize;
            let mut mid_gray = 0usize;
            for pixel in rgba.chunks_exact(4) {
                assert!(
                    pixel[0] == pixel[1] && pixel[1] == pixel[2],
                    "{kind} 必须是白底黑线（灰阶），不能带设备配色"
                );
                if pixel[3] > 200 {
                    if pixel[0] >= 245 {
                        white += 1;
                    } else if pixel[0] > 0 {
                        mid_gray += 1;
                    }
                }
            }
            assert!(white > 400, "{kind} 必须有足够的白色底：{white}");
            assert!(
                mid_gray > 100,
                "{kind} 必须有抗锯齿过渡像素，不能是硬锯齿：{mid_gray}"
            );
            let (left, top, width, height) = dark_box(&rgba, size);
            boxes.push((kind, left, top, width, height));
            let longest = width.max(height);
            let shortest = width.min(height);
            assert!(
                (30..=36).contains(&longest),
                "{kind} 图标最大边应为 30–36px，实测 {width}×{height}"
            );
            assert!(
                shortest >= 22,
                "{kind} 图标最小边应 ≥22px，实测 {width}×{height}"
            );
        }
        let widths: Vec<usize> = boxes.iter().map(|item| item.3).collect();
        let heights: Vec<usize> = boxes.iter().map(|item| item.4).collect();
        assert!(
            widths.iter().max().unwrap() - widths.iter().min().unwrap() <= 14,
            "四个设备图标宽度差过大：{widths:?}"
        );
        assert!(
            heights.iter().max().unwrap() - heights.iter().min().unwrap() <= 12,
            "四个设备图标高度差过大：{heights:?}"
        );
    }

    #[test]
    fn device_icon_reuses_cached_file_in_data_dir() {
        let dir = std::env::temp_dir().join(format!(
            "ph-toast-icon-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        let first = device_icon(&dir, "mouse").expect("生成鼠标图标");
        let second = device_icon(&dir, "mouse").expect("复用鼠标图标");
        assert_eq!(first, second);
        assert!(first.is_file());
        assert!(first.to_string_lossy().ends_with("mouse.png"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn toast_xml_keeps_local_icon_path_for_windows_loader() {
        let path = Path::new(r"D:\10_Apps\电量中枢 PowerHub\data\notify-icons\mouse.png");
        let xml = toast_xml("罗技 <GPW2> & 鼠标", "当前 80%，建议充电。", Some(path));
        assert!(xml.contains("<text>罗技 &lt;GPW2&gt; &amp; 鼠标</text>"));
        assert!(
            xml.contains(
                "src=\"file:///D:/10_Apps/电量中枢 PowerHub/data/notify-icons/mouse.png\""
            ),
            "{xml}"
        );
        assert!(xml.contains("placement=\"appLogoOverride\""));
        assert!(
            !xml.contains("%E7%94%B5") && !xml.contains("%20"),
            "中文和空格必须保留原样，不能百分号编码：{xml}"
        );
        let document = XmlDocument::new().expect("创建 XmlDocument");
        document
            .LoadXml(&HSTRING::from(xml.as_str()))
            .expect("含中文路径的通知 XML 必须能被 WinRT 解析");
        ToastNotification::CreateToastNotification(&document).expect("含中文路径的通知必须能创建");
    }

    #[test]
    fn toast_xml_loads_as_winrt_xml_document() {
        let xml = toast_xml("电量偏低", "当前 15%", None);
        let document = XmlDocument::new().expect("创建 XmlDocument");
        document
            .LoadXml(&HSTRING::from(xml.as_str()))
            .expect("Toast XML 必须能被 WinRT 解析");
        ToastNotification::CreateToastNotification(&document).expect("由 XML 创建通知对象");
        assert!(xml.contains("ToastGeneric"));
    }

    #[test]
    fn toast_notifier_can_be_created_for_app_model_id() {
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_USER_MODEL_ID))
            .expect("必须能连接当前应用的通知器");
    }

    #[test]
    fn unknown_device_type_falls_back_to_generic_icon() {
        let (size, rgba) = decode_icon("unknown");
        assert_eq!(rgba[3], 0);
        let (_, _, width, height) = dark_box(&rgba, size);
        assert!((30..=36).contains(&width.max(height)), "{width}×{height}");
    }
}
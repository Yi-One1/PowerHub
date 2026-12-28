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
//! 通知中心排队，内容左侧用 `appLogoOverride` 指定按设备类型和配色绘制的高清图标。

use std::fmt::Write as _;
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

use crate::icon::{parse_color, relative_luminance};

/// 设备类型图标输出边长（通知里按 48×48 显示，256 高 DPI 缩放也不糊）。
pub const DEVICE_ICON_SIZE: u32 = 256;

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

/// 按设备类型与配色生成（或复用缓存）256×256 的 PNG 图标，返回绝对路径。
///
/// 无效颜色退回软件主色；未知设备类型用通用设备图标。
#[must_use]
pub fn device_icon(data_dir: &Path, device_type: &str, color: &str) -> Option<PathBuf> {
    let kind = icon_type(device_type);
    let hex = normalized_hex(color);
    let dir = data_dir.join(ICON_DIR);
    std::fs::create_dir_all(&dir).ok()?;
    let target = dir.join(format!("{kind}-{hex}.png"));
    if !target.is_file() {
        write_if_changed(&target, &render_device_icon_png(device_type, color)).ok()?;
    }
    Some(absolute_path(&target))
}

/// 把设备类型图标渲染成 PNG 字节（便于测试与缓存写入）。
#[must_use]
pub fn render_device_icon_png(device_type: &str, color: &str) -> Vec<u8> {
    encode_png(&render_device_icon(device_type, color), DEVICE_ICON_SIZE).unwrap_or_default()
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

/// 把背景色转成适合叠在上面的图标线条颜色：黑 / 白选对比度更高的那个。
#[must_use]
pub fn glyph_ink(background: [f32; 3]) -> [u8; 3] {
    let luminance = relative_luminance(background);
    let against_white = 1.05 / (luminance + 0.05);
    let against_black = (luminance + 0.05) / 0.05;
    if against_white >= against_black {
        [255, 255, 255]
    } else {
        [0, 0, 0]
    }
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

/// 规范化为 `rrggbb`（无效颜色按软件主色处理）。
fn normalized_hex(color: &str) -> String {
    let rgb = parse_color(color);
    let channel = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("{:02x}{:02x}{:02x}", channel(rgb[0]), channel(rgb[1]), channel(rgb[2]))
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

/// 本地文件路径 → Toast XML 能识别的 `file:///` URI（中文、空格按 UTF-8 百分号编码）。
fn file_uri(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut uri = String::from("file://");
    if !text.starts_with('/') {
        uri.push('/');
    }
    for byte in text.as_bytes() {
        if byte.is_ascii_alphanumeric()
            || matches!(*byte, b'-' | b'.' | b'_' | b'~' | b'/' | b':')
        {
            uri.push(char::from(*byte));
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}

/// 纯 Rust 绘制 256×256 RGBA：圆角方块底 + 界面同款设备线条图标。
fn render_device_icon(device_type: &str, color: &str) -> Vec<u8> {
    let size = DEVICE_ICON_SIZE as usize;
    let mut rgba = vec![0u8; size * size * 4];
    let background = parse_color(color);
    let background_u8 = [
        (background[0] * 255.0).round().clamp(0.0, 255.0) as u8,
        (background[1] * 255.0).round().clamp(0.0, 255.0) as u8,
        (background[2] * 255.0).round().clamp(0.0, 255.0) as u8,
    ];
    let ink = glyph_ink(background);
    let light_tile = relative_luminance(background) > 0.8;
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
            let glyph = glyph_coverage(kind, cx, cy, pixel);
            let mut rgb = [0u8; 3];
            for channel in 0..3 {
                let fill = background_u8[channel] as f32 * (1.0 - glyph)
                    + ink[channel] as f32 * glyph;
                // 浅色底（如用户选了白色）加一圈浅灰描边，浅色通知卡片上也能看清轮廓。
                let edge = if light_tile {
                    stroke_coverage(tile.abs(), 0.16, pixel)
                } else {
                    0.0
                };
                let shaded = fill * (1.0 - edge * 0.18);
                rgb[channel] = shaded.round().clamp(0.0, 255.0) as u8;
            }
            let index = (y * size + x) * 4;
            rgba[index] = rgb[0];
            rgba[index + 1] = rgb[1];
            rgba[index + 2] = rgb[2];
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
fn glyph_coverage(kind: &str, x: f32, y: f32, pixel: f32) -> f32 {
    const STROKE: f32 = 1.7;
    match kind {
        "mouse" => {
            let body = stroke_rounded_rect_cov(
                x,
                y,
                rect(7.5, 4.5, 9.0, 15.0, 4.5),
                STROKE,
                pixel,
            );
            let divider =
                stroke_segment_cov(x, y, (12.0, 4.5), (12.0, 9.5), STROKE, pixel);
            body.max(divider)
        }
        "keyboard" => {
            let mut cov =
                stroke_rounded_rect_cov(x, y, rect(2.5, 7.0, 19.0, 10.0, 1.6), STROKE, pixel);
            for (ax, bx) in [(6.0, 7.5), (9.5, 11.0), (13.0, 14.5), (16.5, 18.0)] {
                cov = cov.max(stroke_segment_cov(
                    x,
                    y,
                    (ax, 10.5),
                    (bx, 10.5),
                    STROKE,
                    pixel,
                ));
            }
            cov.max(stroke_segment_cov(
                x,
                y,
                (7.5, 14.0),
                (16.5, 14.0),
                STROKE,
                pixel,
            ))
        }
        "headset" => {
            let mut cov = 0.0f32;
            let mut head_band = vec![(4.5, 14.5), (4.5, 12.5)];
            for step in 0..=24 {
                let angle = std::f32::consts::PI * (1.0 - step as f32 / 24.0);
                head_band.push((12.0 + 7.5 * angle.cos(), 12.5 - 7.5 * angle.sin()));
            }
            head_band.push((19.5, 14.5));
            cov = cov.max(stroke_polyline_cov(x, y, &head_band, STROKE, pixel));
            cov = cov.max(stroke_rounded_rect_cov(
                x,
                y,
                rect(2.8, 13.0, 3.4, 5.5, 1.4),
                STROKE,
                pixel,
            ));
            cov = cov.max(stroke_rounded_rect_cov(
                x,
                y,
                rect(17.8, 13.0, 3.4, 5.5, 1.4),
                STROKE,
                pixel,
            ));
            let mut mic = vec![(19.5, 18.5), (19.5, 19.0)];
            for step in 1..=12 {
                let angle = std::f32::consts::FRAC_PI_2 * step as f32 / 12.0;
                mic.push((16.0 + 3.5 * angle.cos(), 19.0 + 3.5 * angle.sin()));
            }
            mic.push((14.0, 22.5));
            cov.max(stroke_polyline_cov(x, y, &mic, STROKE, pixel))
        }
        "gamepad" => {
            let mut cov = stroke_rounded_rect_cov(
                x,
                y,
                rect(2.69, 6.82, 18.62, 10.36, 5.18),
                STROKE,
                pixel,
            );
            cov = cov.max(stroke_segment_cov(
                x,
                y,
                (7.6, 12.0),
                (10.2, 12.0),
                STROKE,
                pixel,
            ));
            cov = cov.max(stroke_segment_cov(
                x,
                y,
                (8.9, 10.7),
                (8.9, 13.3),
                STROKE,
                pixel,
            ));
            cov.max(stroke_circle_cov(
                x, y, 15.1, 12.0, 1.2, STROKE, pixel,
            ))
        }
        _ => {
            let mut cov = stroke_rounded_rect_cov(
                x,
                y,
                rect(2.0, 3.2, 8.2, 5.8, 1.4),
                STROKE,
                pixel,
            );
            cov = cov.max(stroke_segment_cov(
                x,
                y,
                (4.4, 11.6),
                (7.8, 11.6),
                STROKE,
                pixel,
            ));
            cov.max(stroke_rounded_rect_cov(
                x,
                y,
                rect(10.4, 5.8, 3.7, 7.0, 1.1),
                STROKE,
                pixel,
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

fn stroke_circle_cov(
    x: f32,
    y: f32,
    cx: f32,
    cy: f32,
    radius: f32,
    stroke: f32,
    pixel: f32,
) -> f32 {
    let distance = ((x - cx).hypot(y - cy) - radius).abs();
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

    fn default_type_color(kind: &str) -> &'static str {
        match kind {
            "mouse" => "#0A84FF",
            "keyboard" => "#7C5CFF",
            "gamepad" => "#FF9F0A",
            _ => "#2FC48A",
        }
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
    fn ink_picks_higher_contrast_between_white_and_black() {
        assert_eq!(glyph_ink(parse_color("#000000")), [255, 255, 255]);
        assert_eq!(glyph_ink(parse_color("#FFFFFF")), [0, 0, 0]);
        for kind in ["mouse", "keyboard", "gamepad", "headset"] {
            let background = parse_color(default_type_color(kind));
            let luminance = relative_luminance(background);
            let white = 1.05 / (luminance + 0.05);
            let black = (luminance + 0.05) / 0.05;
            let chosen = glyph_ink(background);
            let chosen_contrast = if chosen == [255, 255, 255] { white } else { black };
            assert!(chosen_contrast >= white.min(black) - f32::EPSILON);
            assert!(chosen_contrast >= 4.5, "{kind} 的图标对比度不足 4.5");
        }
    }

    #[test]
    fn toast_xml_escapes_text_and_encodes_local_icon_uri() {
        let path = Path::new(r"D:\10_Apps\电量中枢 PowerHub\data\notify-icons\mouse-0a84ff.png");
        let xml = toast_xml("罗技 <GPW2> & 鼠标", "当前 80%，建议充电。", Some(path));
        assert!(xml.contains("<text>罗技 &lt;GPW2&gt; &amp; 鼠标</text>"));
        assert!(
            xml.contains("src=\"file:///D:/10_Apps/%E7%94%B5%E9%87%8F%E4%B8%AD%E6%9E%A2%20PowerHub/"),
            "{xml}"
        );
        assert!(xml.contains("placement=\"appLogoOverride\""));
        assert!(
            !xml.contains("电量中枢 PowerHub"),
            "路径必须百分号编码后才能放进 XML"
        );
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
    fn device_icons_are_hd_png_with_transparent_corners() {
        for kind in ["mouse", "keyboard", "headset", "gamepad", "unknown"] {
            let png = render_device_icon_png(kind, default_type_color(kind));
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
            assert_eq!(buffer[3], 0, "左上角应透明（圆角外）");
            let center = ((info.height / 2) * info.width + info.width / 2) as usize;
            assert!(buffer[center * 4 + 3] > 0, "中心必须有内容");
        }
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
        let first = device_icon(&dir, "mouse", "#0A84FF").expect("生成鼠标图标");
        let second = device_icon(&dir, "mouse", "#0a84ff").expect("复用鼠标图标");
        assert_eq!(first, second);
        assert!(first.is_file());
        assert!(first.to_string_lossy().ends_with("mouse-0a84ff.png"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
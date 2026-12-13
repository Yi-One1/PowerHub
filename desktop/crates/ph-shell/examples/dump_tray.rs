//! 托盘图标目视检查工具：把三种样式 × 各电量导出成 RGBA 原始文件，供外部拼图放大看。
//!
//! 用法（在 `desktop/` 下）：
//! `POWERHUB_ICON_DUMP=<输出目录> cargo run -p ph-shell --example dump_tray`
//!
//! 文件名：`<样式>_<电量>[_charge|_offline]_<尺寸>_<light|dark>.raw`，每像素 4 字节 RGBA，
//! 尺寸为 16 与 32（16 是 100% DPI 任务栏的实际尺寸）。
//!
//! 为什么要它：托盘图标是运行期按设备色与电量代码绘制的，单测只能断言若干像素点，
//! 「看着像不像刻度环」「数字有没有被裁」必须真出图看。16px 下 8 段环被抹成虚点、
//! 两位数字右侧被裁，都是靠这个工具导出放大后才发现的。
use ph_shell::icon::{render_battery_icon, IconSpec, TrayStyle};

fn dump(style: TrayStyle, name: &str, level: Option<u8>, charging: bool,
        offline: bool, size: u32, on_dark: bool) {
    let dir = std::env::var("POWERHUB_ICON_DUMP").expect("需要 POWERHUB_ICON_DUMP");
    let spec = IconSpec {
        level,
        color: "#FF9F0A",
        charging,
        offline,
        style,
        on_dark,
    };
    let rgba = render_battery_icon(&spec, size);
    let tag = if on_dark { "dark" } else { "light" };
    let mut level_tag = level.map_or("none".to_string(), |value| value.to_string());
    if charging {
        level_tag.push_str("-charge");
    }
    if offline {
        level_tag.push_str("-offline");
    }
    let path = format!("{dir}/{name}_{level_tag}_{size}_{tag}.raw");
    std::fs::write(path, rgba).expect("写 raw");
}

fn main() {
    for size in [16u32, 32] {
        for on_dark in [false, true] {
            for (name, style) in [
                ("ring", TrayStyle::Ring),
                ("bar", TrayStyle::Bar),
                ("number", TrayStyle::Number),
            ] {
                for level in [100u8, 99, 88, 50, 36, 13, 8, 0] {
                    dump(style, name, Some(level), false, false, size, on_dark);
                }
                dump(style, name, Some(88), true, false, size, on_dark);
                dump(style, name, Some(88), false, true, size, on_dark);
                dump(style, name, None, false, false, size, on_dark);
            }
        }
    }
    let dir = std::env::var("POWERHUB_ICON_DUMP").expect("需要 POWERHUB_ICON_DUMP");
    println!("dumped to {dir}");
}

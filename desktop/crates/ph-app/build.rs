//! 构建脚本：让 `tauri-build` 校验 `tauri.conf.json` 并把前端资源接进编译。
//!
//! 不显式关闭 app manifest：本产品自己的 `.rc` 要等 G7 打包阶段才加，
//! 现在由 tauri-build 提供带 PerMonitorV2 的默认清单正合适。

fn main() {
    // `tauri-build` 不会自动盯着前端目录：只改 HTML/CSS/JS 时资源会停在旧版本。
    println!("cargo:rerun-if-changed=ui/dist");
    tauri_build::try_build(tauri_build::Attributes::new())
        .expect("tauri-build 失败：tauri.conf.json 不合法或前端资源缺失");
}

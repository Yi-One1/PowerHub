//! 构建脚本：让 `tauri-build` 校验 `tauri.conf.json` 并把前端资源接进编译。
//!
//! 不显式关闭 app manifest：本产品自己的 `.rc` 要等 G7 打包阶段才加，
//! 现在由 tauri-build 提供带 PerMonitorV2 的默认清单正合适。

fn main() {
    // `tauri-build` 不会自动盯着前端目录：只改 HTML/CSS/JS 时资源会停在旧版本。
    //
    // 注意 `rerun-if-changed=ui/dist` 盯的是目录本身，而 Windows 上「改目录里的文件」
    // 不会更新目录时间戳，所以必须逐个文件登记，否则改完 JS 直接 `cargo build`
    // 会继续用上一次嵌进去的旧脚本（排查起来像「代码没生效」）。
    for file in [
        "ui/dist",
        "ui/dist/index.html",
        "ui/dist/app.js",
        "ui/dist/styles.css",
        "ui/dist/theme.css",
        "ui/dist/app-icon.png",
    ] {
        println!("cargo:rerun-if-changed={file}");
    }
    tauri_build::try_build(tauri_build::Attributes::new())
        .expect("tauri-build 失败：tauri.conf.json 不合法或前端资源缺失");
}

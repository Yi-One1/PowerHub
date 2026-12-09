//! 把仓库根目录写进编译期环境变量。
//!
//! 源码运行时数据目录要落在「项目根\data」（与 Python 版一致），而 cargo 的
//! exe 在 desktop/target/<triple>/<profile>/ 里。这里在构建时把仓库根算出来，
//! 运行时只做一次路径前缀比较，不必猜目录层级。

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // crates/ph-core → crates → desktop → 仓库根
    let repo_root = manifest
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .unwrap_or_else(|| panic!("无法从 {} 推导仓库根", manifest.display()));
    println!("cargo:rustc-env=PH_DEV_ROOT={}", repo_root.display());
    println!("cargo:rerun-if-changed=build.rs");
    // 内置设备清单与 Python 版共用同一份文件，改它必须触发重编译。
    println!(
        "cargo:rerun-if-changed={}",
        repo_root.join("app").join("config").join("devices.json").display()
    );
}

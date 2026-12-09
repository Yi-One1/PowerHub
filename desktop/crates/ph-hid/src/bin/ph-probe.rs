//! 真机读数脚本：枚举 HID 接口，并按当前 `devices.json` 逐台读数。
//!
//! 用法：
//!
//! ```text
//! cargo run -p ph-hid --bin ph-probe
//! cargo run -p ph-hid --bin ph-probe -- --enum
//! cargo run -p ph-hid --bin ph-probe -- --all --data-dir D:\PowerHub\data
//! ```
//!
//! 只读：不发任何会改配置的命令，读不到就如实打印原因。

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::ExitCode;

use ph_core::config::{DeviceConfig, DeviceRegistry};
use ph_hid::info::enumerate_devices;
use ph_hid::protocol::{protocol_name, read_device};

/// 未知参数。
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let mut options = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--enum" => options.enumerate_only = true,
            "--all" => options.include_disabled = true,
            "--id" => match args.next() {
                Some(value) => options.device_id = Some(value),
                None => return usage("--id 需要一个设备 id"),
            },
            "--data-dir" => match args.next() {
                Some(value) => options.data_dir = Some(PathBuf::from(value)),
                None => return usage("--data-dir 需要一个目录"),
            },
            "--help" | "-h" => {
                println!("{}", help_text());
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("未知参数：{other}");
                return ExitCode::from(EXIT_USAGE);
            }
        }
    }

    let dir = options
        .data_dir
        .clone()
        .unwrap_or_else(ph_core::paths::current);
    let infos = enumerate_devices();
    println!("数据目录：{}", dir.display());
    println!("HID 接口：{} 个", infos.len());

    if options.enumerate_only {
        print_interfaces(&infos);
        return ExitCode::SUCCESS;
    }

    let registry = DeviceRegistry::load_from(&dir);
    let targets: Vec<&DeviceConfig> = registry
        .devices()
        .iter()
        .filter(|device| options.include_disabled || device.enabled)
        .filter(|device| {
            options
                .device_id
                .as_ref()
                .is_none_or(|id| &device.id == id)
        })
        .collect();
    if targets.is_empty() {
        println!("没有可读取的设备（检查 devices.json 或 --id / --all）");
        return ExitCode::SUCCESS;
    }

    println!();
    let mut used_slots = HashSet::new();
    for device in targets {
        println!(
            "── {}（{}） 协议 {}",
            device.display_name,
            device.id,
            protocol_name(device)
        );
        let reading = read_device(device, &infos, &mut used_slots);
        print_reading(&reading);
        println!();
    }

    print_interfaces(&infos);
    ExitCode::SUCCESS
}

/// 命令行选项。
#[derive(Default)]
struct Options {
    enumerate_only: bool,
    include_disabled: bool,
    device_id: Option<String>,
    data_dir: Option<PathBuf>,
}

/// 打印一轮读数。
fn print_reading(reading: &ph_hid::Reading) {
    let level = reading
        .level
        .map_or_else(|| String::from("—"), |value| format!("{value}%"));
    println!(
        "   电量 {level}  充电 {}  在线 {}",
        match reading.charging {
            Some(true) => "是",
            Some(false) => "否",
            None => "未知",
        },
        if reading.ok {
            "是"
        } else if reading.sleeping {
            "休眠"
        } else if reading.detected {
            "仅检测到"
        } else if reading.offline {
            "否（已关闭）"
        } else {
            "否"
        }
    );
    if !reading.link.is_empty() {
        println!("   链路 {}", reading.link);
    }
    if !reading.source.is_empty() && reading.source != "none" {
        println!("   来源 {}", reading.source);
    }
    if !reading.detail.is_empty() {
        println!("   说明 {}", reading.detail);
    }
}

/// 打印枚举到的接口。
fn print_interfaces(infos: &[ph_hid::HidDeviceInfo]) {
    if infos.is_empty() {
        return;
    }
    println!();
    println!("{:<10} {:<6} {:<8} {:<8} 产品", "VID:PID", "接口", "Usage", "UsagePage");
    for info in infos {
        println!(
            "{:<10} {:<6} 0x{:02X}     0x{:04X}   {}",
            info.key(),
            info.interface,
            info.usage,
            info.usage_page,
            info.title()
        );
    }
    let sample = infos
        .iter()
        .find(|info| !info.path.is_empty())
        .map(|info| info.path.clone())
        .unwrap_or_default();
    if !sample.is_empty() {
        println!("\n首个接口路径：{sample}");
    }
}

/// 参数错误提示。
fn usage(message: &str) -> ExitCode {
    eprintln!("{message}");
    eprintln!();
    eprintln!("{}", help_text());
    ExitCode::from(EXIT_USAGE)
}

/// 帮助文本。
fn help_text() -> String {
    String::from(
        "ph-probe —— 电量中枢 PowerHub 真机读数脚本（只读）\n\
         \n\
         用法:\n\
         \x20 ph-probe                 按 devices.json 读取全部启用设备\n\
         \x20 ph-probe --enum          只枚举 HID 接口\n\
         \x20 ph-probe --all           连已停用的设备也读\n\
         \x20 ph-probe --id <id>       只读指定设备\n\
         \x20 ph-probe --data-dir <目录>  用指定数据目录里的 devices.json\n\
         \x20 ph-probe --help          打印本说明",
    )
}

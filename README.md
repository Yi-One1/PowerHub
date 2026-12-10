# 电量中枢 · PowerHub 2.0

Windows 11 桌面端的 2.4G 无线外设电量监测工具。常驻托盘，**每台设备一枚图标**，
实时显示电量、链路与充电状态；设备规则完全配置化，新增型号不需要改代码。

> **当前版本 v2.0.0**（2026-12-09）｜Rust + Tauri 2（WebView2 由 Win11 自带）
> 安装包：`dist/电量中枢PowerHub_v2.0.0_Setup.exe`；便携版：`dist/电量中枢PowerHub_v2.0.0_Portable.exe`
> 测试：`cargo test --workspace` 共 **235 项**通过；`clippy -D warnings` 无警告。

## 一、支持的内置设备

| 设备 | 读取方式 | 实测 |
|---|---|---|
| 罗技 GPW2（PRO X SUPERLIGHT） | HID++ 2.0（Lightspeed 接收器 / 有线） | 电量、充电、休眠 |
| 迈从 G98 PRO | 厂商问答报文（2.4G / 有线 Feature） | 电量、充电位 |
| 漫步者 G3 MAX（HECATE） | 厂商问答报文 | 电量、充电位、关机判定 |
| 飞智冰原狼 4 | XInput + USB 端口判链路 | 2.4G / 有线 / 未连接；硬件不输出电量 |

新增设备只需改 [`config/devices.json`](config/devices.json)，见第五节。

## 二、功能

- **托盘**：每台可见设备一枚图标，支持电池外壳 / 电量数字两种画法；断连超时自动收起。
  右键弹出 Win11 风格自绘菜单（开机自启勾选 / 主界面 / 设置 / 版本 / 退出），
  圆角卡片、入场滑入、失焦或 Esc 收起，不压任务栏。
- **主界面**：880×620 自绘标题栏 + 左栏；设备卡片支持环形 / 条形 / 数字三种样式、
  历史曲线、充电占位符（硬件报 50% 时只显示「充电中」）。
- **设置页**：搜索；刷新间隔、低电量阈值、提醒开关、全屏静默、断连收起；
  托盘数字、主题四档（跟随系统 / 浅色 / 深色 / 自定义）与五套主题色；开机自启、启动时最小化、
  关闭窗口时隐藏到托盘或退出程序；设备开关、颜色、样式、顺序、托盘可见性；数据目录更改 /
  恢复默认 / 复制路径，日志缓存占用与清空；关于。
- **提醒**：跌破阈值提醒一次，同设备 30 分钟内不重复；全屏时压住、退出后补发。
- **更新**：窗口打开 / 获得焦点时检查 GitHub 发布；成功检查 10 分钟内不重复，
  失败退避 60 秒且不打扰。安装版下载 `Setup`、校验 SHA-256 后静默安装并重启；
  便携版打开对应发布页。发现新版本时标题栏出现胶囊；关于页展示更新状态、
  按钮与更新内容。
- **常驻**：单实例；关闭窗口时按设置隐藏到托盘或退出程序，退出前二次确认；
  支持 `--main` / `--settings`，第二实例会跳到对应页面。日志 `data/app.log`（超过 2 MiB 启动时归档）。
- **便携**：数据目录跟着程序走（`<exe>\data`），首次启动自动复制 1.x 旧配置；
  `POWERHUB_DATA_DIR` 可强制指定。

## 三、运行与构建

要求：Windows 11 x64；Rust 1.82+；打包额外需要 `tauri-cli` 与 NSIS
（`cargo install tauri-cli --version "^2" --locked`，NSIS 由 Tauri 自动下载）。

```powershell
# 双击仓库根的「1. 一键启动预览.bat」也可以（会先关旧实例）
cd desktop

cargo test --workspace        # 235 项
cargo clippy --workspace --all-targets -- -D warnings

cargo run -p ph-app --bin powerhub        # 启动主程序
cargo run -p ph-hid --bin ph-probe        # 真机逐台读数
cargo run -p ph-hid --bin ph-probe -- --enum   # 只枚举 HID 接口

cargo tauri build             # 产出 NSIS 安装包
```

打包产物（`desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`）：

- `PowerHub_2.0.0_x64-setup.exe`：当前用户安装，免管理员；卸载项在「应用和功能」。
- 便携版取同目录 `release/powerhub.exe`：单独一个文件即可运行，数据在 exe 同级 `data`。

发布时统一改名为 `电量中枢PowerHub_v<版本>_Setup.exe` / `_Portable.exe` 放进 `dist/`；
GitHub 上传会自动去掉资产名里的中文。

## 四、目录结构

```text
PowerHub/
├─ config/devices.json           ★ 内置设备规则（编译期嵌入）
├─ desktop/
│  ├─ Cargo.toml                 workspace 与版本号（2.0.0）
│  └─ crates/
│     ├─ ph-core/                产品常量、数据目录、设备清单/偏好解析
│     ├─ ph-hid/                 HID 枚举、HID++ / 厂商查询 / XInput、ph-probe
│     ├─ ph-monitor/             在线/断连/休眠、历史、提醒冷却、断连收起
│     ├─ ph-shell/               日志、单实例、宿主窗口、全屏检测、自启、图标渲染、自绘托盘菜单
│     └─ ph-app/                 主 exe：Tauri 窗口、托盘、扫描线程、设置命令
│        ├─ ui/dist/             HTML / CSS / JS 前端产物（随二进制内嵌）
│        ├─ icons/icon.ico       应用与安装包图标
│        └─ tauri.conf.json      Tauri 与 NSIS 配置
├─ docs/                         协议设计与 2.0 对齐记录
├─ progress.md                   会话交接单（新对话先读它）
└─ 1. 一键启动预览.bat            调试版启动脚本
```

## 五、数据与设备配置

**数据目录**：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；
写不进去时退回 `%APPDATA%\BatteryGlass`。首次启动把 1.x 的
`preferences.json` / `devices.json` **复制**过来（只补缺、不覆盖）。
设置页可「更改目录」：写入 `%APPDATA%\BatteryGlass\data_dir.txt` 外部覆盖文件，
把现有配置复制到新目录，**重启后生效**；「恢复默认」删除覆盖文件。
「缓存」指 `app.log` 与归档日志，可查看占用并清空，不影响配置。

**设备清单三层**：

1. 内置 [`config/devices.json`](config/devices.json)（编译期嵌入，随版本升级）；
2. 用户层 `<数据目录>\devices.json`（程序写入，含设备开关、用户新增设备、墓碑）；
3. 运行时合并视图：深度合并只覆盖不删键；内置 `version` 变化时 `protocol` 段整体刷新。

一条设备配置最少包含 `id`、`type`、`display_name`、`match`、`protocol`：

```json
{
  "id": "mchose-g98pro",
  "type": "keyboard",
  "display_name": "迈从 G98 PRO",
  "match": { "vid": 9610, "pid": [443, 441] },
  "protocol": {
    "name": "vendor_query",
    "channels": [
      {
        "match": { "pid": 443, "usage_page": 65282, "usage": 2 },
        "command": "13 4A 01 00 02 00",
        "report_length": 20,
        "checksum": "sum8",
        "reply_prefix": "13 4A 01 00 02",
        "level_offset": 5,
        "charging_byte": 6,
        "charging_bit": 4
      }
    ]
  }
}
```

协议名支持：`logitech_hidpp`、`vendor_query`、`hid`、`xinput`。
调试用 `ph-probe`：先 `--enum` 看接口，再按设备 id 逐台读数。

## 六、版本与发布

- 版本唯一来源：`desktop/Cargo.toml` 的 workspace `version`；
  `tauri.conf.json` 的 `version` 由单测锁死，两边不一致会测试失败。
- SemVer 2.0.0：不兼容变更 → MAJOR；向下兼容的新功能 → MINOR；向下兼容的修复 → PATCH。
- 发布流程：改版本 → 全量测试 → `cargo tauri build` → 产物改名进 `dist/` →
  提交、打 `v<版本>` tag → `gh release create` 上传安装版与便携版。
- 1.x（Python）源码已从 `v2.0.0` 起移除；需要回看或回滚时从 tag `v1.10.1` 取。

## 七、已知限制

- 没有「新增设备 / 自动发现 / 墓碑管理」图形界面，新设备需手改 `devices.json`。
- 没有演示数据模式；主题磁贴的预览由 CSS 绘制，不加载截图或采样壁纸。
- 每台设备一枚托盘图标（产品核心能力）；托盘右键菜单为自绘 Win11 风格，不跟随壁纸。
- 安装包未做代码签名，首次运行会有 SmartScreen 提示。
- 飞智冰原狼 4 的电量由硬件决定，软件只能显示链路与「有线·充电中」。

## 八、许可证

MIT，见 [LICENSE](LICENSE)。作者：毅One。

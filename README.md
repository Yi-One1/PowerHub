# 电量中枢 · PowerHub 2.2

[![GitHub release](https://img.shields.io/github/v/release/Yi-One1/PowerHub?label=release)](https://github.com/Yi-One1/PowerHub/releases)
[![License](https://img.shields.io/github/license/Yi-One1/PowerHub)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078d4)

Windows 11 桌面端的 2.4G 无线外设电量监测工具。常驻托盘，**每台设备一枚图标**，
实时显示电量、链路与充电状态；设备规则完全配置化，新增型号不需要改代码。

**下载**：[最新 Release](https://github.com/Yi-One1/PowerHub/releases/latest) ·
安装版 `电量中枢PowerHub-v2.2.0-setup.exe` ·
便携版 `电量中枢PowerHub-v2.2.0-portable.exe`

> **当前版本 v2.2.0**（2026-12-12）｜Rust + Tauri 2（WebView2 由 Win11 自带）
> 测试：`cargo test --workspace` 共 **248 项**通过；`clippy -D warnings` 无警告。
> 发布说明：[`docs/RELEASE_NOTES_v2.2.0.md`](docs/RELEASE_NOTES_v2.2.0.md)；验收单：[`docs/ACCEPTANCE_2.2.0.md`](docs/ACCEPTANCE_2.2.0.md)。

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
- **设置页**：左侧节列表 + 搜索，六个节：监测与提醒、显示与主题、启动与关闭、设备、
  数据与缓存、关于。所有设置项由后端模型驱动，含键盘操作与焦点环；每个可重置节页头都有
  「恢复默认设置」（关于除外）。
- **关闭行为**：设置页把关闭行为切成「退出」时会先确认；关闭按钮在「隐藏到托盘」档
  隐藏窗口、「退出程序」档二次确认后退出。
- **主题**：跟随系统 / 浅色 / 深色 / 自定义四档，五套主题色（橙 / 粉 / 绿 / 蓝 / 紫），
  全部由 CSS 令牌驱动；托盘数字开关。
- **提醒**：跌破阈值提醒一次，同设备 30 分钟内不重复；全屏时压住、退出后补发。
- **更新**：窗口打开 / 获得焦点时检查 GitHub 发布；成功检查 10 分钟内不重复，
  失败退避 60 秒且不打扰。安装版下载短横线命名的 `-setup.exe`、校验 SHA-256 后静默安装并重启；
  便携版打开对应发布页。发现新版本时标题栏出现胶囊；关于页展示更新状态与更新内容。
- **常驻**：单实例；托盘菜单「退出」直接结束进程。支持 `--main` / `--settings`，第二实例会跳到对应页面。
  日志 `data/app.log`（超过 2 MiB 启动时归档）。
- **便携**：数据目录跟着程序走（`<exe>\data`），首次启动自动复制 1.x 旧配置；
  `POWERHUB_DATA_DIR` 可强制指定。

## 三、运行与构建

要求：Windows 11 x64；Rust 1.82+；打包额外需要 `tauri-cli` 与 NSIS
（`cargo install tauri-cli --version "^2" --locked`，NSIS 由 Tauri 自动下载）。

```powershell
# 双击仓库根的「1. 一键启动预览.bat」也可以（会先关旧实例）
cd desktop

cargo test --workspace        # 248 项
cargo clippy --workspace --all-targets -- -D warnings

cargo run -p ph-app --bin powerhub        # 启动主程序
cargo run -p ph-hid --bin ph-probe        # 真机逐台读数
cargo run -p ph-hid --bin ph-probe -- --enum   # 只枚举 HID 接口

cargo tauri build             # 产出 NSIS 安装包（原始名）
```

发布打包用仓库根脚本，会跑测试、构建、改名并放进 `dist/`：

```powershell
pwsh -NoProfile -File build.ps1
pwsh -NoProfile -File build.ps1 -LegacySetup   # 仅 2.2.0：额外生成旧客户端兼容包
```

`dist/` 产物：

- `电量中枢PowerHub-v2.2.0-setup.exe`：当前用户安装，免管理员；卸载项在「应用和功能」。
- `电量中枢PowerHub-v2.2.0-portable.exe`：单独一个文件即可运行，数据在 exe 同级 `data`。
- `电量中枢PowerHub_v2.2.0_Setup.exe`：仅 2.2.0 生成一次，供 2.1.0 旧客户端自动更新。
- 不生成 `.sha256` 文件；哈希直接取 GitHub Release 资产的 digest。
- GitHub 上传会自动去掉资产名里的中文，线上名为 `PowerHub-v2.2.0-setup.exe` 等。

## 四、目录结构

```text
PowerHub/
├─ config/devices.json           ★ 内置设备规则（编译期嵌入）
├─ desktop/
│  ├─ Cargo.toml                 workspace 与版本号（2.2.0）
│  └─ crates/
│     ├─ ph-core/                产品常量、数据目录、设备清单/偏好解析
│     ├─ ph-hid/                 HID 枚举、HID++ / 厂商查询 / XInput、ph-probe
│     ├─ ph-monitor/             在线/断连/休眠、历史、提醒冷却、断连收起
│     ├─ ph-shell/               日志、单实例、宿主窗口、全屏检测、自启、图标、自绘托盘菜单
│     └─ ph-app/                 主 exe：Tauri 窗口、托盘、扫描线程、设置模型、更新器
│        ├─ ui/dist/             HTML / CSS / JS 前端产物（随二进制内嵌）
│        ├─ icons/icon.ico       应用与安装包图标
│        └─ tauri.conf.json      Tauri 与 NSIS 配置
├─ PROJECT-DESIGN.md             Fluent 2 选型与例外记录
├─ docs/                         规范计划、ADR、发布说明、协议记录
├─ progress.md                   会话交接单（新对话先读它）
├─ build.ps1                     发布构建与命名（pwsh 7）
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
- SemVer：不兼容变更 → MAJOR；向下兼容的新功能 → MINOR；向下兼容的修复 → PATCH。
- 打包：`pwsh -NoProfile -File build.ps1`。脚本会跑全量测试、`cargo tauri build`、
  复制到 `dist/`；不生成 `.sha256`，发布后直接用 GitHub Release 资产自带的 digest。
- 命名（2.2.0 起）：`电量中枢PowerHub-v<版本>-setup.exe` / `…-portable.exe`。
  GitHub 会剥掉中文，实际上传名是 `PowerHub-v<版本>-setup.exe`；更新器按剥掉后的英文名精确匹配。
- **2.2.0 额外上传一次** `电量中枢PowerHub_v2.2.0_Setup.exe`（大写 `S`），供 2.1.0
  旧客户端自动更新；2.3.0 起不再提供下划线命名。新客户端只认短横线命名。
- 发布流程：改版本 → `build.ps1 -LegacySetup`（仅 2.2.0）→ 提交、打 `v<版本>` tag →
  `gh release create` 上传安装版、便携版、兼容包；哈希由 GitHub 生成。
- 1.x（Python）源码已从 `v2.0.0` 起移除；需要回看或回滚时从 tag `v1.10.1` 取。

## 七、已知限制

- 没有「新增设备 / 自动发现 / 墓碑管理」图形界面，新设备需手改 `devices.json`。
- 没有演示数据模式；主题磁贴的预览由 CSS 绘制，不加载截图或采样壁纸。
- 每台设备一枚托盘图标，是有意偏离 Win11 规范 §9「托盘与 exe 共用同一个 .ico」的取舍，
  理由见 [`docs/adr/0002-per-device-tray-icons.md`](docs/adr/0002-per-device-tray-icons.md)；
  托盘菜单则按 §10 自绘，见 ADR-0003。
- 安装包未做代码签名，首次运行会有 SmartScreen 提示。
- 飞智冰原狼 4 的电量由硬件决定，软件只能显示链路与「有线·充电中」。

## 八、许可证

MIT，见 [LICENSE](LICENSE)。作者：毅One。

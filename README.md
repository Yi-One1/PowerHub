# 电量中枢 · PowerHub

Windows 11 桌面端的 2.4G 无线外设电量监测工具。常驻托盘，**每台设备一枚图标**，实时显示电量、连接和充电状态；设备规则放在 JSON 里，新增型号通常只需改配置。

[![GitHub release](https://img.shields.io/github/v/release/Yi-One1/PowerHub?label=release)](https://github.com/Yi-One1/PowerHub/releases)
[![License](https://img.shields.io/github/license/Yi-One1/PowerHub)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078d4)
![Rust](https://img.shields.io/badge/Rust-1.82%2B-000000)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB)

> 最新发布：**v2.8.1**（2026-12-28） · [发布说明](https://github.com/Yi-One1/PowerHub/releases/latest) · [下载最新版](https://github.com/Yi-One1/PowerHub/releases/latest)

[功能](#功能) · [支持设备](#支持设备) · [下载与安装](#下载与安装) · [使用](#使用) · [配置](#配置) · [开发与构建](#开发与构建) · [项目结构](#项目结构) · [文档](#文档) · [版本与发布](#版本与发布) · [已知限制](#已知限制)

---

<p align="center">
  <img src="docs/images/powerhub-devices.png" alt="PowerHub 首页：设备卡、电量与连接状态" width="880">
</p>

<p align="center"><sub>首页（设备概览）：每台设备一张卡，点开即调该设备的设置（示例数据）</sub></p>

## 功能

- **每设备独立托盘图标**：数字 / 环形 / 条形（带电池外壳与电极）三种画法，按设备单独切换，默认数字；断连后按「断连多久后收起」设置从托盘自动收起（可选立刻 / 1 / 5 / 10 / 30 分钟），首页卡片始终保留。左键单击 / 双击动作可分别设为「无操作 / 打开软件界面 / 查看设备状态」，「打开软件界面」会回到隐藏前的页面、重启后仍从首页开始；查看设备状态的卡片出现在点击瞬间鼠标所在位置，双击设为「无操作」时单击立即响应；右键打开 Win11 风格菜单（跟随光标展开，开机自启 / 主界面 / 设置 / 版本 / 退出）。
- **首页（设备概览）**：880×620 自绘窗口；设备卡片始终保留（包括已断开、已停用）；每台设备一张卡（类型图标 + 名称 + 电量 + 状态 + 24 小时电量曲线），点卡片直接打开该设备的设置弹窗；卡左上角的六点手柄按住即可拖动调整顺序（拖到哪格就插到哪一位、其余卡依次后移，拖动中有虚线框指示落点）。
- **设备设置弹窗**：设备名称（可自定义）、启用、托盘显示、托盘样式、颜色五项，加一键「恢复默认」（只复位这四项，不动首页顺序）；键盘可达（Enter / Space 打开、Esc 关闭、焦点自动回到卡片）。
- **设置页**：监测与提醒、外观、启动与关闭、数据与缓存、关于五节；支持搜索、键盘操作和节级「恢复默认设置」；「关于」页可直接打开 GitHub 仓库与问题反馈。
- **主题**：跟随系统 / 浅色 / 深色 / 自定义四档，橙 / 粉 / 绿 / 蓝 / 紫五套主题色；主题磁贴与色块有悬停反馈，色块悬停放大、选中描边；原生标题栏同步明暗。
- **提醒与更新**：低电量提醒在电量低于或等于阈值期间每 30 分钟提示一次，全屏时暂停、退出后补发；Windows 系统通知左上角显示软件图标与「电量中枢PowerHub」，内容左侧按设备类型显示清晰的白底黑线图标，多台设备同时低电量各自一条进入通知中心（安装目录或数据目录含中文也能正常显示图标）；从 GitHub Release 检查更新，安装版下载并静默安装，便携版打开发布页。
- **常驻与便携**：单实例；支持 `--main` / `--settings` 指定启动页；便携版数据跟着 exe 走，日志超过 2 MiB 自动归档。
- **省内存**：托盘与设备监测在主进程（无窗口，常驻约 29 MB），界面是独立子进程；关窗即退，网页内核占的内存立刻释放，下次打开再从隐藏前的页面接上；冷启动只创建当前需要的窗口（主界面或设备状态浮层），另一个窗口等用到时再按需创建。

## 支持设备

| 设备 | 读取方式 | 实测数据 |
|---|---|---|
| 罗技 GPW2（PRO X SUPERLIGHT） | HID++ 2.0（Lightspeed 接收器 / 有线） | 电量、充电、休眠 |
| 迈从 G98 PRO | 厂商问答报文（2.4G / 有线 Feature） | 电量、充电位 |
| 漫步者 G3 MAX（HECATE） | 厂商问答报文 | 电量、充电位、关机判定 |
| 飞智冰原狼 4 | XInput + USB 端口判链路 | 2.4G / 有线 / 已断开；硬件不输出电量 |

新增型号通常只需在 [`config/devices.json`](config/devices.json) 里复制一条最接近的规则，改 `id`、`display_name`、`match` 和协议参数；只有遇到新协议时才需要改 Rust。

> PowerHub 是个人项目，与罗技、漫步者、迈从、飞智等厂商无隶属关系。

## 下载与安装

要求：**Windows 11 x64**；WebView2 随系统提供；安装包不需要管理员权限。

从 [最新 Release](https://github.com/Yi-One1/PowerHub/releases/latest) 下载：

| 版本 | 文件 | 说明 |
|---|---|---|
| 安装版 | `PowerHub-v2.8.1-x64-setup.exe` | 按当前用户安装，卸载项在「应用和功能」 |
| 便携版 | `PowerHub-v2.8.1-x64-portable.zip` | 解压即用，数据在 exe 同级 `data`；通知应用身份只在运行时注册、正常退出时清除 |

> 资产名规则：`英文名-v版本-架构-形态`。本地 `dist/` 里前面还带「电量中枢」中文名，上传 GitHub 时会被剥掉；便携 zip 里是 `powerhub.exe` 与 `README.txt`。

1. 运行安装版或便携版；首次启动会在托盘出现设备图标。
2. 如果图标在托盘溢出区，点任务栏的 `^` 展开。
3. 右键图标进入主界面或设置；关闭行为可在「启动与关闭」里选「隐藏到托盘」或「退出程序」。

> 安装包未做代码签名，首次运行可能出现 SmartScreen。选择「更多信息 → 仍要运行」即可。
>
> 从 2.2.0 起覆盖安装都会保留原有 `data`；升级前仍建议先备份。
>
> 安装 / 更新只创建并更新自己那枚「电量中枢PowerHub」快捷方式，不再占用 `PowerHub` 这个名字：桌面上你自己的 `PowerHub` 快捷方式（例如指向 `1. 一键启动预览.ps1` 的）不会被覆盖、改名或删除。

## 使用

- 托盘菜单支持开机自启（默认开启）、打开主界面、打开设置、查看版本和退出。
- 主界面右上角的更新胶囊只在发现新版本时出现；关于页能看到更新状态和更新内容。
- 首页右上角的「刷新」立即触发一轮设备扫描；刷新期间图标旋转，扫完自动停下。
- 点首页的设备卡（或用 Tab 选中后按 Enter）打开该设备的设置：设备名称（可自定义，24 字以内，回车或点别处生效）/ 启用 / 托盘显示 / 托盘样式 / 颜色，底部「恢复默认」只清这台设备的四项、不动顺序；排序改由卡片左上角手柄拖动完成。页头的「恢复默认设置」同样只清设备颜色、样式与托盘显示，不动排序。设备颜色和卡片底色太接近时，电量条与曲线会自动加深到看得清。
- 首页卡片与托盘提示共用一套状态词：已断开 / 休眠中 / 充电中 / 低电 / 在线 / 正常；设备尚未完成首次扫描时显示「等待首次扫描」。充电与低电只改状态文字，不会把卡片上的设备色换成绿或红；「正常」与「在线」的文字和圆点为蓝色；只有停用、断连的设备变灰。
- 设置页的「监测与提醒」可以调刷新间隔和低电量阈值；「自动收起断连设备」只影响托盘图标，首页卡片不隐藏；「外观」控制主题与强调色。
- 退出程序前会还原系统状态并保留配置；「隐藏到托盘」不会结束进程。

## 配置

### 数据目录

| 运行方式 | 数据目录 |
|---|---|
| 安装版 | `<安装目录>\data` |
| 便携版 | `<exe 所在目录>\data` |
| 源码运行 | `<仓库根>\data` |

写不进去时退回 `%APPDATA%\BatteryGlass`；`POWERHUB_DATA_DIR` 可强制指定数据目录。

首次启动会把 1.x 的 `preferences.json` / `devices.json` 复制过来，只补缺、不覆盖。设置页可「更改目录」：写入 `%APPDATA%\BatteryGlass\data_dir.txt` 外部覆盖文件，把现有配置复制到新目录，**重启后生效**；「恢复默认」删除覆盖文件。缓存指 `app.log` 和归档日志，可在设置页查看占用并清空，不影响配置。

### 设备规则

设备清单分三层：

1. 内置 [`config/devices.json`](config/devices.json)：编译期嵌入，随版本升级；
2. 用户层 `<数据目录>\devices.json`：保存设备开关、用户新增设备和删除记录；
3. 运行时合并视图：内置规则与用户层合并，只覆盖不删键；内置 `version` 变化时 `protocol` 段整体刷新。

一条设备配置至少包含 `id`、`type`、`display_name`、`match`、`protocol`。协议名支持 `logitech_hidpp`、`vendor_query`、`hid`、`xinput`。

真机调试用 `ph-probe`：先 `--enum` 看接口，再按设备 id 逐台读数。完整字段和真实示例直接看 [`config/devices.json`](config/devices.json)。

## 开发与构建

### 环境

- Windows 11 x64
- Rust 1.82+
- 打包额外需要 `tauri-cli` 与 NSIS：`cargo install tauri-cli --version "^2" --locked`
- PowerShell 7（`pwsh`）
- 链接报 `kernel32.lib` 找不到时：在 VS 开发者命令提示符里构建，或先设置 `LIB` 指向 MSVC 与 Windows SDK 的库目录（仓库不写死本机路径）

### 常用命令

```powershell
cd desktop

cargo test --workspace        # 当前 378 项
cargo clippy --workspace --all-targets -- -D warnings

cargo run -p ph-app --bin powerhub              # 启动主程序
cargo run -p ph-hid --bin ph-probe              # 真机逐台读数
cargo run -p ph-hid --bin ph-probe -- --enum    # 只枚举 HID 接口

cargo tauri build             # 产出 NSIS 安装包（原始名）
```

也可以右键仓库根的 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」：脚本会先关闭所有正在运行的 PowerHub，只编译调试版、不打包；终端保持开启并实时跟随 `app.log`，关闭终端会连带结束软件，软件退出后终端也会自动关闭。

> 预览脚本读取 `desktop\target\x86_64-pc-windows-msvc\debug\powerhub.exe`。
> 请在 `desktop/` 目录执行 Cargo 命令；从仓库根用 `--manifest-path` 构建会绕过
> `desktop/.cargo/config.toml`，产物落到另一个 `target` 目录，容易看到旧界面。
>
> 本机若界面显示不出来（例如 WebView2 宿主起不来），用 `pwsh -NoProfile -File scripts\preview-shot.ps1` 直接渲染 `ui/dist` 截图看界面：
> 走 Edge 无头模式，不依赖 Tauri 运行时；示例状态在 `scripts/fixtures/preview-state.json`（非真机读数）。
> 需要截设置分节、设备弹窗或拖动排序，可加 `-Page settings` / `-Click "<选择器>"` / `-Drag "<设备 id>,<dx>,<dy>"`（想截「拖动中」的落点预览框再加 `-Hold`）；拖动那组要配 `-Width 920 -Height 640 -Scale 1`，否则无头模式的滚动条会把网格挤成一列。

### 发布打包

在仓库根执行：

```powershell
pwsh -NoProfile -File build.ps1
pwsh -NoProfile -File build.ps1 -CompatSetup   # 仅 2.6.1：额外生成一个无架构段的旧名安装包
```

脚本会跑测试、构建、打包并把产物放进 `dist/`。发布资产命名：

| 位置 | 名字 |
|---|---|
| `dist/` | `电量中枢PowerHub-v<版本>-x64-setup.exe` / `电量中枢PowerHub-v<版本>-x64-portable.zip` |
| GitHub Release | `PowerHub-v<版本>-x64-setup.exe` / `PowerHub-v<版本>-x64-portable.zip`（上传时中文前缀被剥掉） |

便携 zip 里是 `powerhub.exe` 与 `README.txt`，解压即用；系统通知应用身份只在运行时注册、正常退出时清除。

## 项目结构

```text
PowerHub/
├─ config/devices.json          内置设备规则（编译期嵌入）
├─ desktop/
│  ├─ Cargo.toml                workspace 与版本号
│  └─ crates/
│     ├─ ph-core/               产品常量、数据目录、设备清单与偏好解析
│     ├─ ph-hid/                HID 枚举、HID++ / 厂商查询 / XInput、ph-probe
│     ├─ ph-monitor/            在线 / 断连 / 休眠、历史、提醒冷却
│     ├─ ph-shell/              日志、单实例、全屏检测、自启、图标、托盘图标、托盘菜单、进程间通道
│     └─ ph-app/                主程序（托盘 + 监测 + 设置落盘）与界面进程（`--ui`，Tauri 窗口）、更新器、ui/dist
├─ docs/                        ADR、发布说明、验收记录、选型材料（docs/design/）
├─ CHANGELOG.md                 按版本汇总的变更记录
├─ PROJECT-DESIGN.md            Fluent 2 选型与例外记录
├─ progress.md                  会话交接单
├─ build.ps1                    发布构建与命名
└─ 1. 一键启动预览.ps1            调试版启动脚本（中文提示，不打包）
```

## 文档

- [CHANGELOG.md](CHANGELOG.md)：按 SemVer 2.0.0 汇总的版本变更与发布日期。
- [PROJECT-DESIGN.md](PROJECT-DESIGN.md)：Fluent 2 基线、例外清单与改值顺序。
- [docs/adr/](docs/adr/)：三项关键取舍的来龙去脉（多托盘图标、自绘菜单、去玻璃底）。
- [docs/design/](docs/design/)：2.3.0 的图标、设备卡与弹窗选型材料（含落选方案与理由）；2.4.0 至 2.8.1 的改动记在 [PROJECT-DESIGN.md](PROJECT-DESIGN.md) 第八至十八节。
- [docs/](docs/)：2.6.1 及更早各版本的发布说明与验收单；2.7.0 起发布说明写在 GitHub Release 里（不另存文件），版本要点见 [CHANGELOG.md](CHANGELOG.md)。1.x 实现从 tag `v1.10.1` 取回。
- [progress.md](progress.md)：面向开发者的当前状态、待办与接续要点。

## 版本与发布

- 版本唯一来源：`desktop/Cargo.toml` 的 workspace `version`；`tauri.conf.json` 的版本由单测锁死。
- 语义化版本：不兼容变更 → MAJOR；向下兼容的新功能 → MINOR；向下兼容的修复 → PATCH。
- 命名（2.6.1 起）：`电量中枢PowerHub-v<版本>-x64-setup.exe` / `…-x64-portable.zip`；GitHub 会自动去掉中文，线上名为 `PowerHub-v<版本>-x64-setup.exe` / `…-x64-portable.zip`，更新器按这个名字精确匹配。
- 2.2.0～2.6.0 的资产名没有架构段（`PowerHub-v<版本>-setup.exe`）。2.6.1 起带 `-x64`，更新器同步改；发布 2.6.1 时额外上传一次无架构段的 `电量中枢PowerHub-v2.6.1-setup.exe`，让 2.6.0 的更新器也能直接升上来，之后不再产出旧名。
- 2.2.0 额外上传过 `电量中枢PowerHub_v2.2.0_Setup.exe`（大写 `S`），供 2.1.0 旧客户端自动更新；2.2.1 起不再生成下划线兼容包。
- 发布流程：改版本 → `build.ps1` → 提交并打 `v<版本>` tag → 用 `gh release create` 上传安装版与便携 zip；不生成 `.sha256`，哈希直接取 GitHub Release 资产的 digest。（`-CompatSetup` 只在 2.6.1 用过一次，给 ≤2.6.0 的旧更新器出无架构段包，之后不再产出。）
- 安装版判定：扫 `HKCU` / `HKLM` 的 `…\Uninstall`，`DisplayName` 含 `PowerHub` 或 `电量中枢`，且**任意一条** `InstallLocation`（去掉外层引号后）等于当前 exe 所在目录；不匹配就按便携版处理，只打开发布页。

## 已知限制

- 没有「新增设备 / 自动发现 / 删除管理」图形界面，新设备需要手改 `devices.json`。
- 没有演示数据模式；主题磁贴的预览由 CSS 绘制。
- 每台设备一枚托盘图标是有意取舍，理由见 [ADR-0002](docs/adr/0002-per-device-tray-icons.md)；自绘托盘菜单见 [ADR-0003](docs/adr/0003-self-drawn-tray-menu.md)。
- 飞智冰原狼 4 的电量由硬件决定，软件只能显示链路（2.4G / 有线）与「有线 · 充电中」；手柄断开时状态写「已断开」，首页卡片始终保留，托盘图标和其他设备一样按「断连多久后收起」设置自动收起。

## 参与贡献

欢迎提交 Issue 和 PR。设备适配请附上 Windows 版本、设备型号、`ph-probe --enum` 输出和相关日志；提交代码前请先跑 `cargo test --workspace` 与 `cargo clippy --workspace --all-targets -- -D warnings`。请勿提交 `data/`、`dist/`、日志和本地截图。

## 许可证

MIT，见 [LICENSE](LICENSE)。作者：毅One。

如果这个项目对你有帮助，欢迎点一个 Star。

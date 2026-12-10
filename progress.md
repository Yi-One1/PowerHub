# 项目进展（progress）

> 更新：2026-12-10　版本：**v2.1.0**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：Rust + Tauri 2 重写完成；Win11 UI 规范化 G1–G10 完成并发布 2.1.0。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 本文件是给「下一次会话」的交接单：先读第一、三、五、六节。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.1.0**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 由单测锁死 |
| 测试 | `cargo test --workspace` **235 项**（ph-app 60 / ph-core 40 / ph-hid 57 / ph-monitor 33 / ph-shell 45）；clippy 无警告 |
| 发布 | tag `v2.1.0` + GitHub Release：安装版 / 便携版，含 SHA-256 |
| 界面 | 880×620；四档主题 + 五套主题色；六节设置页；自绘托盘菜单 |
| 产物 | `dist/电量中枢PowerHub_v2.1.0_Setup.exe` / `_Portable.exe` |

## 二、已完成的事项

### 2.0.0 · Rust + Tauri 2 重写（2026-12-09）

| 组 | 提交 | 内容 |
|---|---|---|
| G0 | `f19eba4` | workspace + Tauri 2 壳 + 数据目录 / 日志 / 单实例 |
| G1 | `483345d` | 设备清单三层合并、墓碑、协议刷新、偏好收敛 |
| G2 | `d423bb2` | HID 枚举 + HID++ / 厂商查询 / XInput + ph-probe |
| G3 | `3af1a5c` | 在线 / 断连 / 休眠、历史、last_seen 持久化 |
| G4 | `7bd3edb` | 全屏抑制、开机自启、USB 端口判链路 |
| G5 | `cd683e4` | 多托盘图标、数字渲染、提醒冷却 |
| G6 | `2420ea4` | Win11 主界面与设置页 |
| G7 | `c52ca9f` | NSIS 安装包、图标、预览脚本 |
| G8 | `f0457bc` | 1.x 对齐清单与退役方案 |

收尾：Python 1.x 源码 / 测试 / 打包工具移除；内置设备规则迁到
[`config/devices.json`](config/devices.json) 并编译期嵌入；README 面向 2.0 重写；
178 项测试通过。真机读数：罗技 GPW2 62%、迈从 G98 PRO 100%、漫步者 G3 MAX 79%、
飞智冰原狼 4 未连接（手柄未开）。

### 2.1.0 · Win11 UI 规范化（2026-12-10）

依据 `win11-desktop-ui-standards`，一组一实现、一测试、一提交；计划与决策见
[`docs/UI_STANDARDS_PLAN.md`](docs/UI_STANDARDS_PLAN.md)。

| 组 | 提交 | 内容 |
|---|---|---|
| G1 | `b7b64c2` | 设计令牌与主题数据模型：四档主题 + 五套主题色；旧 `background_mode` 一次性映射 |
| G2 | `4088a5e` | 窗口壳与两态左栏：标题栏 / 左栏统一、品牌区、设置页「返回 + 搜索 + 节列表」 |
| G3 | `a51f13d` | 设置节模型：后端输出节 / 组 / 行 / 控件，前端只渲染；设备每台一组 5 行 |
| G4 | `1366f14` | 控件与键盘：开关忙碌态、分段 radio 语义与方向键、颜色 350ms 防抖、焦点环 |
| G5 | `1d9c3bc` | 主题四档 UI：四个预览磁贴 + 五块色块；柔光玻璃 / 纯白退役 |
| G6 | `48e34e5` | 更新器：GitHub 检查、10 分钟节流、60 秒退避、SHA-256 校验、静默安装 |
| G7 | `5af9727` | 关于页三组（版本与作者 / 仓库与许可 / 更新）+ 标题栏「新版本」胶囊 |
| G8 | `c00431b` | 启动与关闭：关闭两档 + 二次确认、`--main` / `--settings` 显式启动页 |
| G9 | `56cdb7b` | 数据与缓存：目录更改 / 恢复默认 / 复制路径、缓存占用与清空 |
| G10 | `98fe4a6` | 自绘托盘菜单：分层窗口 + GDI+、五项、入场 / 收起动画、四角避让 |

## 三、关键决策

- **版本**：2.1.0 为向下兼容的功能版本（MINOR）：新增主题、更新器、自绘菜单、
  数据目录更改、关闭行为两档；升级不迁移破坏旧配置。
- **主题**：只保留「跟随系统 / 浅色 / 深色 / 自定义」+ 五套主题色；
  柔光玻璃与纯白退役，旧字段只用于迁移。见 [ADR-0001](docs/adr/0001-retire-glass-backgrounds.md)。
- **每设备托盘图标**：保留，偏离规范 §9「托盘与 exe 共用同一个 .ico」。
  见 [ADR-0002](docs/adr/0002-per-device-tray-icons.md)。
- **托盘菜单**：自绘分层窗口，不用原生 `TrackPopupMenuEx`；右键只向宿主投递
  `CMD_OPEN_TRAY_MENU`，菜单独立线程，同一时间只保留一份。
  见 [ADR-0003](docs/adr/0003-self-drawn-tray-menu.md)。
- **设置页**：全部由后端 `SettingsModel` 驱动，前端不写死设置项；
  设备设置是「每台设备一组 + 组内 5 行」。
- **更新器**：安装版下载 `_Setup.exe`、校验 digest（缺失时读同名 `.sha256`）、
  静默安装并重启；便携版只打开发布页；失败不打扰。
- **数据目录**：默认跟着程序走；「更改…」写 `%APPDATA%\BatteryGlass\data_dir.txt`
  外部覆盖，重启生效；「恢复默认」删除覆盖文件。
- **关闭行为**：两档「隐藏到托盘 / 退出程序」；关闭按钮在退出档下二次确认；
  托盘菜单「退出」直接结束进程。
- **设备规则**：仓库根 `config/devices.json` 为内置模板；用户层在
  `<数据目录>\devices.json`；内置 `version` 变化时整体刷新 `protocol` 段。
- **发布资产**：`_Setup.exe` + `_Portable.exe`，GitHub 会自动剥掉中文名。

## 四、未完成的待办

1. **设备管理 UI**：新增设备 / 自动发现 / 墓碑恢复仍只能手改 `devices.json`
   （1.x 有 `discovery.py` 与新增对话框，可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；做界面预览时可临时改 `prefs`，或后续补 DemoSource。
3. **干净机安装 / 卸载验证**：只验证过 NSIS 构建与 VERSIONINFO，未在干净系统跑完整流程。
4. **代码签名**：未签名，SmartScreen 会提示未知发布者。
5. **发布页截图**：界面截图只放本地 `.screenshots/`，不入库、不上发布页。
6. **可能的后继能力**：每设备独立阈值、诊断包导出、tag → CI 自动构建。

## 五、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.1.0 | 2026-12-10 | `v2.1.0` | Win11 UI 规范化：主题、设置模型、控件、关于页、启动关闭、数据缓存、自绘托盘菜单、更新器 |
| v2.0.0 | 2026-12-09 | `v2.0.0` | Rust + Tauri 2 重写；多托盘图标、Win11 界面、旧数据迁移 |

- 最新 Release：<https://github.com/Yi-One1/PowerHub/releases/latest>
- `dist/电量中枢PowerHub_v2.1.0_Setup.exe`（1,290,302 字节）/
  `_Portable.exe`（3,475,456 字节）；SHA-256 见发布说明。
- 发布说明：[`docs/RELEASE_NOTES_v2.1.0.md`](docs/RELEASE_NOTES_v2.1.0.md)、
  [`docs/RELEASE_NOTES_v2.0.0.md`](docs/RELEASE_NOTES_v2.0.0.md)
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 六、接续要点

- **跑测试**：`cd desktop` → `cargo test --workspace`（235 项）；
  静态检查 `cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口。
- **启动**：仓库根 `1. 一键启动预览.bat`，或 `cargo run -p ph-app --bin powerhub`；
  `--main` / `--settings` 指定启动页。
- **打包**：`cd desktop` → `cargo tauri build`；NSIS 输出在
  `target/x86_64-pc-windows-msvc/release/bundle/nsis/`。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则；
  - `desktop/crates/ph-core/src/config.rs`：三层合并与协议刷新；
  - `desktop/crates/ph-hid/src/protocol.rs`：协议分发与端口判链路；
  - `desktop/crates/ph-monitor/src/monitor.rs`：在线 / 断连 / 休眠与历史；
  - `desktop/crates/ph-shell/src/menu.rs`：自绘托盘菜单；
  - `desktop/crates/ph-app/src/settings.rs`：设置节模型；
  - `desktop/crates/ph-app/src/shared.rs`：界面状态与设置写入；
  - `desktop/crates/ph-app/src/update.rs`：更新检查与安装；
  - `desktop/crates/ph-app/ui/dist/`：主界面与设置页。
- **本地私有**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/` 不入库。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main`，用
  `git pull --no-rebase --no-edit origin main` 合并后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、
  `--unset https.proxy` 后重试。

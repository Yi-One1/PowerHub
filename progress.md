# 项目进展（progress）

> 更新：2026-12-10　版本：**v2.0.0**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：Rust + Tauri 2 重写完成；Python 1.x 源码已移除；Win11 UI 规范化 G1–G10 已完成。
> **收尾待办**：全部组已完成，版本仍保持 2.0.0；收尾时统一升 **2.1.0**，本轮不 push / 打包 / 发布。
> 数据位置：**跟着程序走**——打包后 `<exe 目录>\data`，源码运行 `<仓库根>\data`。
> 本文件是给「下一次会话」的交接单：先读第一节、第二节与第五节。

## 一、已完成的事项

### 2.0.0 · Rust + Tauri 2 重写（2026-12-09）

按 G0~G8 逐组实现、逐组测试与提交：

| 组 | 提交 | 内容 |
|---|---|---|
| G0 | `f19eba4` | workspace + Tauri 2 壳 + 数据目录/日志/单实例 |
| G1 | `483345d` | 设备清单三层合并、墓碑、协议刷新、偏好收敛 |
| G2 | `d423bb2` | HID 枚举 + HID++ / 厂商查询 / XInput + ph-probe |
| G3 | `3af1a5c` | 在线/断连/休眠、历史、last_seen 持久化 |
| G4 | `7bd3edb` | 全屏抑制、开机自启、USB 端口判链路 |
| G5 | `cd683e4` | 多托盘图标、数字渲染、提醒冷却 |
| G6 | `2420ea4` | Win11 主界面与设置页 |
| G7 | `c52ca9f` | NSIS 安装包、图标、预览脚本 |
| G8 | `f0457bc` | 1.x 对齐清单与退役方案 |

收尾时完成：

- Python 1.x 源码、测试、打包工具已删除；内置设备规则迁到仓库根
  [`config/devices.json`](config/devices.json)，编译期嵌入。
- 文档重写：README 面向 2.0；删除 Python 专用说明与旧发布记录；
  对齐清单改为 1.x 迁移记录。
- 全量测试：`cargo test --workspace` **178 项**通过；`clippy -D warnings` 无警告。
- 真机读数（2026-12-09）：罗技 GPW2 62%、迈从 G98 PRO 100%、漫步者 G3 MAX 79%、
  飞智冰原狼 4 未连接（手柄未开）。

### 2.1 · Win11 UI 规范化（已完成，2026-12-10）

> 计划与决策见 [`docs/UI_STANDARDS_PLAN.md`](docs/UI_STANDARDS_PLAN.md)。一组一提交。

- [x] **G1 设计令牌与主题数据模型**：四档主题 + 五套主题色令牌；prefs 增加
  `theme` / `accent`，旧 `background_mode` 一次性映射；组件颜色改走变量。
  测试 183 项通过，clippy 无警告。
- [x] **G2 窗口壳与两态左栏**：标题栏底色与左栏统一、版本等宽、拖动区子元素不抢事件；
  功能页左栏顶部品牌区 + 底部固定设置入口；设置页改为「返回 + 搜索 + 节列表」，
  一次只显示一节；页头副标题自带句号，组标题按 17px 对齐；切页清空搜索。
  测试 184 项通过，clippy 无警告。
- [x] **G3 设置节模型（后端驱动）**：后端输出节 / 组 / 行 / 控件、`atDefaults`、
  `hideLabel`、`enabledWhen`、`choiceWhen`、`visibleWhen`；前端只渲染，不再写死设置项；
  设备设置改成每台设备一组、组内五行（启用 / 托盘 / 样式 / 颜色 / 排序）。
  测试 192 项通过，clippy 无警告。
- [x] **G4 控件与键盘**：开关在途忙碌态只降不透明度、不换图标；分段控件改成
  `role="radiogroup"` + `role="radio"` + `aria-checked`，整组一次 Tab、方向键切换；
  颜色改为本地即时预览、停手 350ms 落盘、失焦补发；数据路径改两行式；焦点环
  画在可见轨道 / 容器上。测试 193 项通过，clippy 无警告。
- [x] **G5 主题四档 UI**：设置页用四个带 46px CSS 预览的磁贴呈现「跟随系统 / 浅色 /
  深色 / 自定义」，主题色改为五块 44×26 色块；非自定义主题时主题色行灰显；
  自定义磁贴圆点跟随所选主题色。柔光玻璃 / 纯白背景与旧样式一并退役，
  旧 `background_mode` 仅留作迁移。测试 195 项通过，clippy 无警告。
- [x] **G6 更新器后端**：`ph-shell` 接入 WinHTTP 与 SHA-256；`ph-app` 新增
  `update.rs`，窗口打开 / 获得焦点时静默检查，成功 10 分钟节流、失败 60 秒退避；
  安装版下载 `_Setup.exe`、校验 digest（缺失时读同名 `.sha256`）后拉起助手，
  等主进程退出再 `/S` 静默安装并重启；便携版打开发布页。安装形态改为扫描
  HKCU/HKLM 卸载项，不依赖安装器私有注册表键。测试 219 项通过，clippy 无警告。
- [x] **G7 关于页与标题栏胶囊**：关于页改为「版本与作者 / 仓库与许可 / 更新」
  三组两列，产品行带图标，版本显示 `v2.0.0（安装版/便携版）`，值可选中复制；
  更新组一行「更新状态」+ 按钮，发现新版本时展示更新内容面板。标题栏版本号后
  增加「新版本 vX.Y.Z」胶囊与更新按钮，无新版本时整块隐藏，并排除在拖动区外。
  关于页信息行不重复组标题。测试 221 项通过，clippy 无警告。
- [x] **G8 启动与关闭**：「启动与关闭」节新增「关闭窗口时」两档（隐藏到托盘 / 退出程序），
  退出前用应用内确认对话框；Esc 与标题栏关闭按钮跟随设置；新增 `--main` / `--settings`
  显式启动页，第二实例按参数跳页。启动页通过初始化脚本注入，避免窗口就绪竞态。
  测试 225 项通过，clippy 无警告。
- [x] **G9 数据与缓存**：数据页改为「位置与缓存」一组，数据目录两行式、可打开/复制路径、
  可更改（写外部覆盖文件并复制配置，重启生效）与恢复默认；缓存显示日志与归档占用，
  可清空。新增 `button` 控件、目录选择原生对话框与缓存统计。测试 228 项通过，clippy 无警告。
- [x] **G10 自绘托盘菜单**：新增 `ph-shell/src/menu.rs`，用分层窗口 + GDI+ 绘制
  224–320px 圆角卡片；五项为开机自启勾选 / 分隔线 / 主界面 / 设置 / 版本 / 退出；
  首帧不透明 + `DwmFlush`，入场 180ms、收起 110ms，失焦或 Esc 收起，卡片外
  `HTTRANSPARENT` 点击穿透，四角按工作区避开任务栏。托盘右键只向宿主投递
  `CMD_OPEN_TRAY_MENU`，菜单在独立线程创建，不再使用原生 `TrackPopupMenuEx`；
  同一时间只保留一份菜单，快速再次右键会替换旧菜单。测试 235 项通过，clippy 无警告；
  截图见 `.screenshots/g10-menu-final.png` / `g10-menu-dark-screen.png`（不入库）。
  每设备托盘图标与自绘菜单的偏离说明见 ADR-0002 / ADR-0003。

## 二、关键决策

- **版本**：相对 v1.10.1 是不兼容重写，发布 **2.0.0**，不再加补丁号。
- **Python 退役**：本次直接删除 1.x 源码；回滚只能从 tag `v1.10.1` 取。
  数据层保留了旧目录复制：首次启动把 `%APPDATA%\BatteryGlass` 的
  `preferences.json` / `devices.json` 复制到新数据目录，只补缺不覆盖。
- **单一版本来源**：`desktop/Cargo.toml` 的 workspace `version`；
  `tauri.conf.json` 的 `version` 由单测锁死。
- **设备规则**：仓库根 `config/devices.json` 为内置模板；用户层在
  `<数据目录>\devices.json`；内置 `version` 变化时整体刷新 `protocol` 段。
- **数据目录**：跟着程序走（`<exe>\data`）；写不进去退回 `%APPDATA%\BatteryGlass`；
  `POWERHUB_DATA_DIR` 可覆盖。
- **界面**：880×620、自绘标题栏、左侧导航；三档电量样式（环/条/数字）；
  主题四档 + 五套主题色，全部由 CSS 令牌驱动；关闭窗口 = 隐藏到托盘。
- **托盘与提醒**：每设备一枚托盘图标；提醒 30 分钟冷却；全屏时静默且不消耗冷却。
- **托盘菜单**：按 Win11 §10 自绘分层菜单，不用原生 `TrackPopupMenuEx`；右键只投递
  `CMD_OPEN_TRAY_MENU`，菜单独立线程；五项固定，与窗口共用中性灰明暗配色。见 ADR-0003。
- **每设备托盘图标**：保留，偏离 §9「托盘与 exe 共用同一个 .ico」；图标仍按电量渲染。见 ADR-0002。
- **安装包**：Tauri NSIS，当前用户安装（免 UAC），简体中文；未做代码签名。
- **发布资产**：`_Setup.exe` + `_Portable.exe`，GitHub 会自动剥掉中文名。

## 三、未完成的待办

1. **设备管理 UI**：新增设备 / 自动发现 / 墓碑恢复仍只能手改 `devices.json`
   （1.x 有 `discovery.py` 与新增对话框，可参考 tag `v1.10.1`）。
2. **演示数据模式**：2.0 未实现；做界面预览时可用 `prefs` 临时改数据，或后续补 DemoSource。
3. **2.1.0 收尾**：10 组 UI 已完成；收尾时统一升版本、重打包、更新发布说明
   （本轮不 push / 不打包 / 不发布，等用户安排收尾）。
4. **安装包实测**：本次只验证了 NSIS 构建与 VERSIONINFO，未在干净机器上跑安装/卸载。
5. **代码签名**：未签名，SmartScreen 会提示未知发布者。
6. **界面截图**：2.0 截图只放本地 `.screenshots/`，不入库；发布页暂无截图。
7. **可能的后续能力**：每设备独立阈值、诊断包导出、发布自动化（tag → CI 构建）、
   电量历史与剩余时间估算。

## 四、发布记录

| 版本 | 日期 | tag / 提交 | 摘要 |
|---|---|---|---|
| v2.0.0 | 2026-12-09 | `v2.0.0` | Rust + Tauri 2 重写；多托盘图标、Win11 界面、旧数据迁移 |

- GitHub Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.0.0>
- 安装包：`dist/电量中枢PowerHub_v2.0.0_Setup.exe`（1,245,903 字节）
- 便携版：`dist/电量中枢PowerHub_v2.0.0_Portable.exe`（3,367,424 字节）
- 发布说明：`docs/RELEASE_NOTES_v2.0.0.md`（含 SHA-256）

## 五、接续要点

- **跑测试**：`cd desktop` → `cargo test --workspace`（235 项）；
  静态检查 `cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口。
- **启动**：仓库根 `1. 一键启动预览.bat`，或 `cargo run -p ph-app --bin powerhub`。
- **打包**：`cd desktop` → `cargo tauri build`；NSIS 输出在
  `target/x86_64-pc-windows-msvc/release/bundle/nsis/`。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则；
  - `desktop/crates/ph-core/src/config.rs`：三层合并与协议刷新；
  - `desktop/crates/ph-hid/src/protocol.rs`：协议分发与端口判链路；
  - `desktop/crates/ph-monitor/src/monitor.rs`：在线/断连/休眠与历史；
  - `desktop/crates/ph-shell/src/menu.rs`：自绘托盘菜单（分层窗口、GDI+、定位与键盘）；
  - `desktop/crates/ph-app/src/shared.rs`：界面状态与设置写入；
  - `desktop/crates/ph-app/ui/dist/`：主界面与设置页。
- **本地私有**：`AGENTS.md`、`.workbuddy/`、`.venv` 不入库；旧数据目录
  `%APPDATA%\BatteryGlass` 只在迁移时读取。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main`，用
  `git pull --no-rebase --no-edit origin main` 合并后再推；不要 rebase / force。
- 认证失败：用 `gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、
  `--unset https.proxy` 后重试。

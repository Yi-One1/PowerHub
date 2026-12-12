# 项目进展（progress）

> 更新：2026-12-12　版本：**v2.2.0**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.2.0 已发布；同日完成 Win11 UI 复核修复与字体复核（未发版，已提交 main）。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 本文件是给「下一次会话」的交接单：先读第一、三、四、六节。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.2.0**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 由单测锁死 |
| 测试 | `cargo test --workspace` **248 项**（ph-app 72 / ph-core 40 / ph-hid 57 / ph-monitor 33 / ph-shell 46）；clippy 无警告 |
| 发布 | tag `v2.2.0` + GitHub Release：安装版 / 便携版 / 2.1.0 兼容包 |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；六节设置页；自绘托盘菜单；原生标题栏跟随明暗 |
| 产物 | `dist/电量中枢PowerHub-v2.2.0-setup.exe` / `-portable.exe` / `_v2.2.0_Setup.exe`（兼容包，仅本版） |

## 二、已完成的事项

### 2.2.0 · 设计优化与打包命名（2026-12-12）

一组一实现、一测试、一提交；设计与例外见 [`PROJECT-DESIGN.md`](PROJECT-DESIGN.md)，
分组与进度见 [`docs/UI_2.2.0_PLAN.md`](docs/UI_2.2.0_PLAN.md)。

| 组 | 提交 | 内容 |
|---|---|---|
| G1 | `07c4fea` | 设计基线与窗口壳：字号 12/14/20、圆角 12/6/4、去阴影与模糊、标题栏 40、左栏 186 |
| G2 | `ec7220c` | 设备页：88px 环形电量、条形 / 数字、趋势面积、离线降透明、副标题去重 |
| G3 | `8790edc` | 设置页：组间距 12、行高 56、路径不截断、关闭文案「隐藏 / 退出」、清理废弃样式 |
| G4 | `c96a19c` | 控件与动效：分段 / 磁贴 / 按钮 / 对话框重做，字号字重白名单，焦点与可达性 |
| G5 | `f935994` | 托盘菜单：正文 14、图标 16、行高 36 |
| G6 | `dbb59fa` | 打包命名与更新器：短横线资产名、`build.ps1`、2.1.0 兼容包、命名契约测试 |
| G7 | `a9c17ff` | 版本 2.2.0、README / 发布说明 / progress、全量测试、构建与验收单 |

收尾阶段另修：

- 深色主题通过 DWM 同步原生标题栏；换肤或系统明暗变化时立即更新。
- `build.rs` 跟踪 `ui/dist`，只改前端也会重新嵌入安装包，不再发旧界面。
- 删除对话框遮罩的 `backdrop-filter`，改为只变暗不模糊。
- 打包不再生成 `.sha256`，发布哈希直接取 GitHub Release 资产的 digest。

### 2.2.0 · UI 规范复核修复（2026-12-12）

代码提交 `e2edb4f`；审计基准是 `win11-desktop-ui-standards`，并与 BarWright / Barline 对照。

- 12px 全部归 `Segoe UI Variable Small`（等宽除外）并锁 16px 行高；关于页 key 降到 12。
- 外阴影改 `--shadow-rgb`；对话框圆角按官方 ContentDialog 定 8px；更新按钮 22px。
- 最大化 / 还原双态：`isMaximized`、`onResized`、还原图标与 `aria-label` 同步。
- 关闭行为切到「退出程序」先二次确认；设备页 / 数据节补节级「恢复默认设置」。
- 数据节重置只删外部目录覆盖，不清缓存；设备节重置只清显示与排序，不改设备清单。
- 修复静态版本号、页面滚动复位、设置节 `aria-current`、关于页更新按钮初始主次态。
- 测试 248 项通过；clippy 无警告；`app.js` 语法与 CSS 大括号配对通过。

### 2.2.0 · 字体复核（2026-12-12）

提交 `aa60eb1`。依据 Microsoft Typography 的 Type Ramp 与 `win11-desktop-ui-standards` 逐项核对，
并把项目里与官方字号体系冲突的写法改回去。

- 滑块右侧数值从 `12/16 Small + mono` 改为 **14/20 Text + `tabular-nums`**；
  「刷新间隔 60 秒」「低电量阈值 20%」现在与行标签同字号，不再显得小一号。
- `app.js` 的 range 控件不再附加 `.mono`；颜色值、版本号、路径仍保留等宽。
- 更新说明正文行高从 `1.7` 改为 **20px**，回到 14/20 的官方梯度。
- `Small` / `Display` 的字体回退补上 `Segoe UI Variable Text`，与 skill 资源一致。
- 同步更正 `win11-desktop-ui-standards`：滑块数值不再要求 mono；更新正文改 14/20；
  字号梯度补 18/24 与 28/36；验收清单同步。
- 全量 248 项测试通过，clippy 无警告。
- 预览脚本读取 `desktop\target\x86_64-pc-windows-msvc\debug\powerhub.exe`；
  从仓库根用 `--manifest-path` 构建会落到另一个 `target\debug`，容易验收旧界面。
  以后先在 `desktop` 目录执行 `cargo build -p ph-app`，再确认 x86 产物时间戳。

### 2.2.0 · README 与界面截图（2026-12-12）

提交 `a449681`。README 按主流 GitHub 项目重排为「定位 / 下载 / 功能 / 设备 / 使用 / 配置 /
开发 / 发布 / 限制 / 贡献 / 许可」，并压缩了旧的长段落。

- 主界面截图固定为 `docs/images/powerhub-devices.png`，由用户提供并授权公开。
  以后界面更新时覆盖同名文件即可，README 不需要改路径。
- README 顶部的发布状态仍为 v2.2.0；字体复核后的源码尚未单独发版。

### 2.1.0 / 2.0.0

- **2.1.0（2026-12-10）**：按 Win11 规范做主题、设置模型、控件、关于页、启动关闭、
  数据缓存、自绘托盘菜单与更新器；发布 tag `v2.1.0`。
- **2.0.0（2026-12-09）**：Rust + Tauri 2 重写，移除 Python 1.x，多托盘图标与旧数据迁移；
  发布 tag `v2.0.0`。详细分组见 git 历史与对应发布说明。

## 三、关键决策

- **版本**：2.2.0 是 MINOR。界面重做 + 打包命名，配置、数据目录与 2.1.0 兼容；
  真正移除旧命名兼容包时再考虑 3.0.0。
- **设计基线**：Fluent 2 / Win11，见 `PROJECT-DESIGN.md`；例外只登记标题栏 40、
  图标 18、卡片 12、对话框 8、控件 6、紧凑按钮 24 等。改值顺序：先文档 → 再令牌 → 最后测试。
- **主题**：只保留「跟随系统 / 浅色 / 深色 / 自定义」+ 五套主题色；
  柔光玻璃与纯白退役，旧字段只用于迁移。见 [ADR-0001](docs/adr/0001-retire-glass-backgrounds.md)。
- **每设备托盘图标**：保留，偏离规范 §9「托盘与 exe 共用同一个 .ico」。
  见 [ADR-0002](docs/adr/0002-per-device-tray-icons.md)。
- **托盘菜单**：自绘分层窗口，不用原生 `TrackPopupMenuEx`；右键只向宿主投递
  `CMD_OPEN_TRAY_MENU`，菜单独立线程，同一时间只保留一份。见 [ADR-0003](docs/adr/0003-self-drawn-tray-menu.md)。
- **设置页**：全部由后端 `SettingsModel` 驱动，前端不写死设置项；
  设备设置是「每台设备一组 + 组内 5 行」。
- **更新器**：安装版下载 `PowerHub-v<版本>-setup.exe`、校验 GitHub digest（缺失时回退同名
  `.sha256`）、静默安装并重启；便携版只打开发布页；失败不打扰。2.2.0 起只认短横线命名。
- **发布资产**：`电量中枢PowerHub-v<版本>-setup.exe` / `-portable.exe`；
  GitHub 自动剥掉中文。2.2.0 额外上传一次 `_v2.2.0_Setup.exe` 兼容包，2.3.0 起不再提供。
- **数据目录**：默认跟着程序走；「更改…」写 `%APPDATA%\BatteryGlass\data_dir.txt`
  外部覆盖，重启生效；「恢复默认」删除覆盖文件。
- **关闭行为**：两档「隐藏到托盘 / 退出程序」；关闭按钮在退出档下二次确认；
  设置页把隐藏切到退出时也先确认；托盘菜单「退出」直接结束进程。
- **恢复默认**：监测 / 显示 / 启动 / 设备 / 数据五节页头都有入口；设备节只清显示与排序，
  数据节只删外部目录覆盖，且不清日志缓存。
- **设备规则**：仓库根 `config/devices.json` 为内置模板；用户层在
  `<数据目录>\devices.json`；内置 `version` 变化时整体刷新 `protocol` 段。

## 四、未完成的待办

1. **设备管理 UI**：新增设备 / 自动发现 / 墓碑恢复仍只能手改 `devices.json`
   （1.x 有 `discovery.py` 与新增对话框，可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；做界面预览时可临时改 `prefs`，或后续补 DemoSource。
3. **干净机安装 / 卸载验证**：只验证过 NSIS 构建与 VERSIONINFO，未在干净系统跑完整流程。
4. **代码签名**：未签名，SmartScreen 会提示未知发布者。
5. **发布页截图**：界面截图只放本地 `.screenshots/`，不入库、不上发布页。
6. **可能的后继能力**：每设备独立阈值、诊断包导出、tag → CI 自动构建。
7. **发布后清理**：`.screenshots` 保留本地验收截图（不入库）；`%LOCALAPPDATA%\cn.yi-one1.powerhub\EBWebView` 32.56 MB 未动，等确认。

## 五、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.2.0 | 2026-12-12 | `v2.2.0` | 设计优化：Fluent 2 基线、设备 / 设置 / 控件 / 托盘菜单重做、原生标题栏跟随；安装包改短横线命名 |
| v2.1.0 | 2026-12-10 | `v2.1.0` | Win11 UI 规范化：主题、设置模型、控件、关于页、启动关闭、数据缓存、自绘托盘菜单、更新器 |
| v2.0.0 | 2026-12-09 | `v2.0.0` | Rust + Tauri 2 重写；多托盘图标、Win11 界面、旧数据迁移 |

- 最新 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.2.0>
- 发布说明：[`docs/RELEASE_NOTES_v2.2.0.md`](docs/RELEASE_NOTES_v2.2.0.md)、
  [`docs/RELEASE_NOTES_v2.1.0.md`](docs/RELEASE_NOTES_v2.1.0.md)、
  [`docs/RELEASE_NOTES_v2.0.0.md`](docs/RELEASE_NOTES_v2.0.0.md)
- 哈希不在仓库和 Release 里放旁车文件，统一用 GitHub 资产详情里的 SHA-256 digest。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 六、接续要点

- **跑测试**：`cd desktop` → `cargo test --workspace`（248 项）；
  静态检查 `cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口。
- **启动**：仓库根 `1. 一键启动预览.bat`，或 `cargo run -p ph-app --bin powerhub`；
  `--main` / `--settings` 指定启动页。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 改名进 `dist/`）；
  `-LegacySetup` 仅 2.2.0 用，额外生成旧客户端兼容包。原始 NSIS 产物在
  `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。
- **改前端后必须重新构建**：`build.rs` 跟踪 `ui/dist`，但安装包里的资源是编译期嵌入的；
  只替换 exe 旁边的文件不会生效。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则；
  - `desktop/crates/ph-core/src/config.rs`：三层合并与协议刷新；
  - `desktop/crates/ph-hid/src/protocol.rs`：协议分发与端口判链路；
  - `desktop/crates/ph-monitor/src/monitor.rs`：在线 / 断连 / 休眠与历史；
  - `desktop/crates/ph-shell/src/menu.rs`：自绘托盘菜单；
  - `desktop/crates/ph-shell/src/chrome.rs`：原生标题栏明暗；
  - `desktop/crates/ph-app/build.rs`：前端资源重嵌跟踪；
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
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

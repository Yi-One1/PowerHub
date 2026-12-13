# 项目进展（progress）

> 更新：2026-12-12　版本：**v2.2.1**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.2.1 已发布（tag + GitHub Release）；全量测试、打包与清理已完成。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 本文件是给「下一次会话」的交接单：先读第一、三、四、六节。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.2.1**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳由单测锁死 |
| 测试 | `cargo test --workspace` **248 项**（ph-app 72 / ph-core 40 / ph-hid 57 / ph-monitor 33 / ph-shell 46）；clippy 无警告 |
| 发布 | tag `v2.2.1` + GitHub Release：安装版 / 便携版；2.2.0 已发布 |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；六节设置页；自绘托盘菜单；原生标题栏跟随明暗 |
| 产物 | `dist/电量中枢PowerHub-v2.2.1-setup.exe`（1,292,174 字节）/ `-portable.exe`（3,476,480 字节） |
| 历史包 | `dist/历史版本/` 保留 v1.10.1、v2.0.0、v2.1.0、v2.2.0 的安装版 / 便携版及 2.2.0 一次性兼容包 |

## 二、已完成的事项

### 2.2.1 · 字体、文档与收尾（2026-12-12）

- **字体修复**：滑块右侧数值从 `12/16 Small + 等宽` 改为 **14/20 Segoe UI Variable Text + `tabular-nums`**，
  与同行标签一致；更新说明正文行高从 `1.7` 改为 `20px`；`Small` / `Display` 回退补 `Text`。
  代码提交 `aa60eb1`。
- **README**：按主流 GitHub 项目结构重排为「定位 / 下载 / 功能 / 设备 / 使用 / 配置 /
  开发 / 发布 / 限制 / 贡献 / 许可」；补安装版 / 便携版对比、SmartScreen、数据目录、
  设备规则、构建目录注意事项；提交 `a449681`。
- **界面截图**：用户提供的设备页截图复制为 `docs/images/powerhub-devices.png`
  （882×622，68,377 字节），README 顶部居中引用；提交 `ebd6fb6`。截图仍显示 v2.2.0，
  后续界面更新可覆盖同名文件同步。
- **版本**：按 SemVer 从 `2.2.0` 升至 **`2.2.1`**（PATCH；仅字体 / 文档，无配置与数据变更）。
  已同步 `desktop/Cargo.toml`、`tauri.conf.json`、`Cargo.lock`、`index.html` 两处静态版本。
- **测试**：在 `desktop/` 目录执行 `cargo test --workspace`，248 项全部通过；
  `cargo clippy --workspace --all-targets -- -D warnings` 无警告。
- **打包**：`build.ps1 -SkipTests` 构建成功；安装包与便携版 FileVersion / ProductVersion 均为 `2.2.1`；
  `powerhub.exe --version` 输出 `电量中枢 PowerHub v2.2.1`。
- **仓库体检**：已扫描跟踪文件，未发现 Token、私钥、密码、个人邮箱 / 电话等敏感内容；
  `docs/images/powerhub-devices.png` 为用户授权公开的界面截图。
- **发布**：tag `v2.2.1` 指向 `f04a170`；GitHub Release 已上传
  `PowerHub-v2.2.1-setup.exe` / `PowerHub-v2.2.1-portable.exe`（中文名由 GitHub 自动剥离）。
  发布地址：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.2.1>
- **旧包归档**：2.2.0 的 setup / portable / `_v2.2.0_Setup.exe` 已移入 `dist/历史版本/`，未删除。
- **清理**：按授权删除 `.screenshots/`（29 个文件，867,583 字节）、`%TEMP%` 下 5 个 PowerHub 临时文件（41,779 字节）、WebView2 缓存 `EBWebView`（283 个文件，34,393,863 字节）。构建缓存 `desktop/target/`、`dist/历史版本/`、`data/` 与运行日志均保留；清理前已退出 PowerHub，需要时重新启动即可。

### 2.2.0 · 设计优化、UI 复核与字体审计（2026-12-12）

- G1–G7 完成 Fluent 2 / Win11 界面重做：字号 12/14/20、圆角 12/6/4、去阴影与模糊、
  设备页环形电量、六节设置页、控件与托盘菜单重做；设计记录见
  [`PROJECT-DESIGN.md`](PROJECT-DESIGN.md) 与 [`docs/UI_2.2.0_PLAN.md`](docs/UI_2.2.0_PLAN.md)。
- UI 规范复核：12px 归 `Segoe UI Variable Small`、对话框 8px、最大化 / 还原双态、
  关闭行为切「退出」二次确认、设备页 / 数据节恢复默认；提交 `e2edb4f`。
- 字体审计：确认 `Small / Text / Display` 三档与 14/20 正文；修复滑块数值与更新说明行高；
  同步更正 `win11-desktop-ui-standards` 中滑块数值必须 mono、更新正文 1.7 行高的旧说法。
- 2.2.0 发布：tag `v2.2.0` + GitHub Release，安装版 / 便携版 / 2.1.0 一次性兼容包。

### 2.1.0 / 2.0.0

- **2.1.0（2026-12-10）**：Win11 规范化：主题、设置模型、控件、关于页、启动关闭、
  数据缓存、自绘托盘菜单与更新器；发布 tag `v2.1.0`。
- **2.0.0（2026-12-09）**：Rust + Tauri 2 重写，移除 Python 1.x，多托盘图标与旧数据迁移；
  发布 tag `v2.0.0`。详细分组见 git 历史与对应发布说明。

## 三、关键决策

- **版本**：2.2.1 是 **PATCH**。只修字体与文档，配置、数据目录、设备规则与 2.2.0 兼容；
  不因这次改动提升 MINOR / MAJOR。
- **发布命名**：`电量中枢PowerHub-v<版本>-setup.exe` / `-portable.exe`；GitHub 自动剥掉中文。
  更新器只识别短横线命名。`_v<版本>_Setup.exe` 只用于 2.2.0 一次性的 2.1.0 兼容，
  2.2.1 起不再生成。
- **设计基线**：Fluent 2 / Win11，见 `PROJECT-DESIGN.md`；例外只登记标题栏 40、
  图标 18、卡片 12、对话框 8、控件 6、紧凑按钮 24 等。改值顺序：先文档 → 再令牌 → 最后测试。
- **字体**：正文 14/20 `Segoe UI Variable Text`；辅助 12/16 `Small`；大标题 20/28 `Display`；
  字重只用 400 / 600。颜色值、版本号、路径保留等宽；普通数值用 `tabular-nums`，不再套 `.mono`。
- **主题**：只保留「跟随系统 / 浅色 / 深色 / 自定义」+ 五套主题色；
  柔光玻璃与纯白退役，旧字段只用于迁移。见 [ADR-0001](docs/adr/0001-retire-glass-backgrounds.md)。
- **每设备托盘图标**：保留，偏离规范 §9「托盘与 exe 共用同一个 .ico」。
  见 [ADR-0002](docs/adr/0002-per-device-tray-icons.md)。
- **托盘菜单**：自绘分层窗口，不用原生 `TrackPopupMenuEx`；右键只向宿主投递
  `CMD_OPEN_TRAY_MENU`，菜单独立线程，同一时间只保留一份。见 [ADR-0003](docs/adr/0003-self-drawn-tray-menu.md)。
- **设置页**：全部由后端 `SettingsModel` 驱动，前端不写死设置项；
  设备设置是「每台设备一组 + 组内 5 行」。
- **更新器**：安装版下载 `PowerHub-v<版本>-setup.exe`、校验 GitHub digest（缺失时回退同名
  `.sha256`）、静默安装并重启；便携版只打开发布页；失败不打扰。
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
5. **可能的后继能力**：每设备独立阈值、诊断包导出、tag → CI 自动构建。
6. **截图版本**：README 当前截图仍显示 v2.2.0；2.2.1 仅字体修正，后续可用新截图覆盖同名文件。

## 五、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.2.1 | 2026-12-12 | `v2.2.1` | PATCH：滑块数值 / 更新说明字体与行高修复；README 重排与截图 |
| v2.2.0 | 2026-12-12 | `v2.2.0` | 设计优化：Fluent 2 基线、设备 / 设置 / 控件 / 托盘菜单重做、原生标题栏跟随；安装包改短横线命名 |
| v2.1.0 | 2026-12-10 | `v2.1.0` | Win11 UI 规范化：主题、设置模型、控件、关于页、启动关闭、数据缓存、自绘托盘菜单、更新器 |
| v2.0.0 | 2026-12-09 | `v2.0.0` | Rust + Tauri 2 重写；多托盘图标、Win11 界面、旧数据迁移 |

- 最新 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.2.1>
- 发布说明：[`docs/RELEASE_NOTES_v2.2.1.md`](docs/RELEASE_NOTES_v2.2.1.md)、
  [`docs/RELEASE_NOTES_v2.2.0.md`](docs/RELEASE_NOTES_v2.2.0.md)、
  [`docs/RELEASE_NOTES_v2.1.0.md`](docs/RELEASE_NOTES_v2.1.0.md)、
  [`docs/RELEASE_NOTES_v2.0.0.md`](docs/RELEASE_NOTES_v2.0.0.md)
- 哈希不在仓库和 Release 里放旁车文件，统一用 GitHub 资产详情里的 SHA-256 digest。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 六、接续要点

- **跑测试**：`cd desktop` → `cargo test --workspace`（248 项）；
  静态检查 `cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口。
- **启动**：仓库根 `1. 一键启动预览.bat`（纯 ASCII 入口，调用 `preview.ps1` 输出中文提示；
  关旧实例、增量构建后前台启动；不重启资源管理器；只编译调试版、不打包；关闭 cmd 窗口即结束程序），
  或 `cargo run -p ph-app --bin powerhub`；
  `--main` / `--settings` 指定启动页。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 改名进 `dist/`）；
  `-LegacySetup` 仅 2.2.0 用，2.2.1 不需要。原始 NSIS 产物在
  `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。
- **改前端后必须重新构建**：`build.rs` 跟踪 `ui/dist`，但安装包里的资源是编译期嵌入的；
  只替换 exe 旁边的文件不会生效。
- **预览构建目录**：预览脚本读取 `desktop\target\x86_64-pc-windows-msvc\debug\powerhub.exe`；
  从仓库根用 `--manifest-path` 构建会绕过 `.cargo/config.toml`，落到另一个 `target` 目录。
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

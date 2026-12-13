# 项目进展（progress）

> 更新：2026-12-13　版本：**v2.2.2**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.2.2 已发布（tag + GitHub Release）；4 组界面改动与「安装版被误判为便携版」修复均已本地提交、**未发版**（版本号待定，等验收）。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 本文件是给「下一次会话」的交接单：先读第一、三、四、六节。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.2.2**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳由单测锁死 |
| 测试 | `cargo test --workspace` **258 项**（ph-app 82 / ph-core 40 / ph-hid 57 / ph-monitor 33 / ph-shell 46）；clippy 无警告 |
| 发布 | tag `v2.2.2` + GitHub Release：安装版 / 便携版 |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；六节设置页；自绘托盘菜单；原生标题栏跟随明暗 |
| 产物 | `dist/电量中枢PowerHub-v2.2.2-setup.exe`（1,291,622 字节）/ `-portable.exe`（3,475,968 字节） |
| 历史包 | `dist/历史版本/` 保留 v1.7.0 起的全部安装版 / 便携版，含 v2.2.1 |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、已完成的事项

### 未发布 · 安装版识别修复（2026-12-13，待验收）

- **症状**：安装版 2.2.2 的「关于」页显示 **便携版**；自动更新只打开发布页，只能手动下载安装包。
- **根因一**：扫描卸载项时只把子键名交给 `RegOpenKeyExW`，缺 `Software\Microsoft\Windows\CurrentVersion\Uninstall\`
  前缀，实际打开的是 `HKCU\PowerHub` 这种不存在的键——所有安装记录都读不到。
- **根因二**：NSIS 把 `InstallLocation` 原样写成带引号的 `"D:\…\PowerHub"`，未去引号就参与比较，永远不等于 exe 目录。
- **修正**：子键补全路径；读回值统一去空白 / 外层引号 / 尾部分隔符；扫描改为**收集全部**卸载记录再逐条比对
  （1.x 旧记录排在前面也不会误判）；自动更新的覆盖目标改用 `current_exe()`，不再信任注册表里的目录。
- **测试**：新增 4 条（254 → **258** 项）：子键全路径、去引号、带引号形态匹配 exe 目录、多条记录任一命中。
- **提交**：`3b6ce64` fix(update)。

### 未发布 · 界面细节（2026-12-13，待验收）

- **标题栏三按钮**：图标改画在 **16 格、1.3 描边**；热区仍 46×40（原先 24 格缩到 16px 只有 0.8px）。
- **「恢复默认设置」**：从 24px 紧凑档回到 **32px 标准白底按钮**，首页与设置各节两处入口同步；`.btn.ghost` 已无引用，删除。
- **左栏图标**：首页加房子图标；设置六节各一枚（脉冲 / 调色板 / 电源 / 双设备 / 数据库 / 信息）；
  返回与搜索一并收进 16 格、1.5 描边；未选中 85% 不透明，选中恢复并取强调色。
- **左栏入口**：设置与返回改 **白底 + 1px 描边**；设置图标换成参考项目的 24 格、1.8 齿轮。
- **命名**：主界面导航项与页头统一为 **「首页」**；设置页「设备」节保持原名，空态仍指向「设置 → 设备」。
- **测试**：新增 4 条契约测试（250 → **254** 项），全量通过；clippy 零警告。
- **提交**：`14181f7` 按钮尺寸 / `23072eb` 左栏图标 / `1a83bf2` 白底入口 / `9c303f0` 首页命名。
- **版本**：按用户要求暂不 bump，等后续任务一起定。

### 2.2.2 · 设计规范对齐与启动脚本（2026-12-13）

- **数据与缓存页**：6 行合并为 2 行——数据目录（路径 +「复制路径」「更改」）、缓存占用（大小 +「清空」）；
  删除与页头重复的行内「恢复默认」。
- **关于页**：更新行标签回到 12/16 Small；产品图标 18 → 16px。
- **左栏**：选中竖条改伪元素绘制，不再被圆角裁切；去掉选中投影。
- **间距与胶囊**：布局类 10px 全部回到 4px 网格；页头与设备状态胶囊统一 22px；
  滚动条改胶囊并补 hover；桌面光标改箭头、搜索框可选中文字。
- **设计记录**：`PROJECT-DESIGN.md` 例外表补离线 58%、紧凑控件水平内边距 10px、
  自定义主题着色底、不提供「不可用」灰态四条。
- **测试**：新增「每个控件类型前端必须有分支」与「预览脚本 UTF-8 BOM + CRLF」两条契约测试。
- **一键预览**：删除 bat 与快捷方式，统一为 `1. 一键启动预览.ps1`（UTF-8 BOM + CRLF）；
  右键「使用 PowerShell 运行」即可，5.1 / 7 均可；不再重启资源管理器，也不打包。
- **版本**：按 SemVer 从 `2.2.1` 升至 **`2.2.2`**（PATCH；配置、数据与设备规则不变）。
- **测试**：`cargo test --workspace` 250 项全部通过；`cargo clippy --workspace --all-targets -- -D warnings` 零警告。
- **发布**：tag `v2.2.2` + GitHub Release；安装版 / 便携版已上传，2.2.1 移入 `dist/历史版本/`。
- **清理**：按用户授权跳过；保留 WebView2 缓存、构建日志与 `data/app.log`，
  `desktop/target/` 与 `dist/历史版本/` 不动。

### 2.2.1 / 2.2.0 / 2.1.0 / 2.0.0

- **2.2.1（2026-12-12）**：滑块数值与更新说明字体修复；README 重排；界面截图入库。
- **2.2.0（2026-12-12）**：Fluent 2 基线；设备 / 设置 / 控件 / 托盘菜单重做；安装包改短横线命名。
- **2.1.0（2026-12-10）**：Win11 规范化：主题、设置模型、控件、关于页、启动关闭、数据缓存、
  自绘托盘菜单与更新器。
- **2.0.0（2026-12-09）**：Rust + Tauri 2 重写，移除 Python 1.x；多托盘图标与旧数据迁移。
- 详细发布说明见 `docs/RELEASE_NOTES_v<版本>.md`。

## 三、关键决策

- **版本**：2.2.2 是 **PATCH**。只做界面规范对齐、测试与启动脚本；配置、数据目录、设备规则与 2.2.1 兼容。
- **启动脚本**：只保留 `1. 一键启动预览.ps1`，删除 bat 与快捷方式；右键运行，允许 5.1 / 7；
  文件必须是 UTF-8 **带 BOM** + CRLF（5.1 靠 BOM 读中文）；不重启资源管理器；只编译调试版、不打包。
- **设计例外**：集中在 `PROJECT-DESIGN.md` 例外表；本次新增离线 58%、紧凑控件内边距 10px、
  自定义主题着色底、不提供「不可用」灰态。改值顺序固定：先文档 → 再令牌 → 最后测试。
- **发布命名**：`电量中枢PowerHub-v<版本>-setup.exe` / `-portable.exe`；GitHub 自动剥掉中文。
  更新器只识别短横线命名；2.2.0 的一次性下划线兼容包不再生成。
- **设计基线**：Fluent 2 / Win11；标题栏 40、图标 18、卡片 12、对话框 8、控件 6、紧凑按钮 24 等例外已登记。
- **字体**：正文 14/20 `Segoe UI Variable Text`；辅助 12/16 `Small`；大标题 20/28 `Display`；
  字重只用 400 / 600；普通数值用 `tabular-nums`，等宽只给版本号、路径、颜色值。
- **主题**：只保留「跟随系统 / 浅色 / 深色 / 自定义」+ 五套主题色；见 [ADR-0001](docs/adr/0001-retire-glass-backgrounds.md)。
- **每设备托盘图标**：保留，偏离规范 §9「托盘与 exe 共用同一个 .ico」；见 [ADR-0002](docs/adr/0002-per-device-tray-icons.md)。
- **托盘菜单**：自绘分层窗口，不用原生 `TrackPopupMenuEx`；右键只投递 `CMD_OPEN_TRAY_MENU`；
  菜单独立线程、同一时间只保留一份。见 [ADR-0003](docs/adr/0003-self-drawn-tray-menu.md)。
- **设置页**：全部由后端 `SettingsModel` 驱动；设备设置是「每台设备一组 + 组内 5 行」；
  行内附加按钮由 `Control.extras` 提供，前端不写死。
- **更新器**：安装版下载 `PowerHub-v<版本>-setup.exe`、校验 GitHub digest（缺失时回退同名 `.sha256`）、
  静默安装并重启；便携版只打开发布页；10 分钟节流、失败 60 秒退避且不打扰。
- **数据目录**：默认跟着程序走；「更改…」写 `%APPDATA%\BatteryGlass\data_dir.txt` 外部覆盖，重启生效。
- **关闭行为**：两档「隐藏到托盘 / 退出程序」；退出档下关闭按钮二次确认；托盘「退出」直接结束进程。
- **设备规则**：仓库根 `config/devices.json` 为内置模板；用户层在 `<数据目录>\devices.json`；
  内置 `version` 变化时整体刷新 `protocol` 段。

## 四、未完成的待办

1. **设备管理 UI**：新增设备 / 自动发现 / 墓碑恢复仍只能手改 `devices.json`
   （1.x 有 `discovery.py` 与新增对话框，可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；做界面预览时可临时改 `prefs`，或后续补 DemoSource。
3. **干净机安装 / 卸载验证**：只验证过 NSIS 构建与 VERSIONINFO，未在干净系统跑完整流程。
4. **代码签名**：未签名，SmartScreen 会提示未知发布者。
5. **README 截图**：当前截图仍显示 v2.2.0；2.2.1 / 2.2.2 为字体与排版修正，
   后续可用新截图覆盖 `docs/images/powerhub-devices.png`。
6. **可能的后继能力**：每设备独立阈值、诊断包导出、tag → CI 自动构建。

## 五、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.2.2 | 2026-12-13 | `v2.2.2` | PATCH：数据页动作归行、导航竖条、间距 / 图标 / 胶囊对齐；启动脚本改 ps1 |
| v2.2.1 | 2026-12-12 | `v2.2.1` | PATCH：滑块数值 / 更新说明字体与行高修复；README 重排与截图 |
| v2.2.0 | 2026-12-12 | `v2.2.0` | 设计优化：Fluent 2 基线、设备 / 设置 / 控件 / 托盘菜单重做；安装包改短横线命名 |
| v2.1.0 | 2026-12-10 | `v2.1.0` | Win11 UI 规范化：主题、设置模型、控件、关于页、启动关闭、数据缓存、自绘托盘菜单、更新器 |
| v2.0.0 | 2026-12-09 | `v2.0.0` | Rust + Tauri 2 重写；多托盘图标、Win11 界面、旧数据迁移 |

- 最新 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.2.2>
- 发布说明：[`docs/RELEASE_NOTES_v2.2.2.md`](docs/RELEASE_NOTES_v2.2.2.md)、
  [`docs/RELEASE_NOTES_v2.2.1.md`](docs/RELEASE_NOTES_v2.2.1.md)、
  [`docs/RELEASE_NOTES_v2.2.0.md`](docs/RELEASE_NOTES_v2.2.0.md)、
  [`docs/RELEASE_NOTES_v2.1.0.md`](docs/RELEASE_NOTES_v2.1.0.md)、
  [`docs/RELEASE_NOTES_v2.0.0.md`](docs/RELEASE_NOTES_v2.0.0.md)
- 哈希不在仓库和 Release 里放旁车文件，统一用 GitHub 资产详情里的 SHA-256 digest。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 六、接续要点

- **跑测试**：`cd desktop` → `cargo test --workspace`（258 项）；
  静态检查 `cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口。
- **启动**：右键仓库根 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」（5.1 / 7 均可；
  关旧实例、增量构建后前台启动；不重启资源管理器；只编译调试版、不打包；关闭窗口即结束程序），
  或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 改名进 `dist/`）；
  原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。
- **改前端后必须重新构建**：`build.rs` 跟踪 `ui/dist`，但安装包里的资源是编译期嵌入的；
  只替换 exe 旁边的文件不会生效。
- **预览构建目录**：调试版产物固定在 `desktop/target/x86_64-pc-windows-msvc/debug/powerhub.exe`；
  从仓库根用 `--manifest-path` 构建会绕过 `.cargo/config.toml`，落到另一个 `target` 目录。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则；
  - `desktop/crates/ph-core/src/config.rs`：三层合并与协议刷新；
  - `desktop/crates/ph-hid/src/protocol.rs`：协议分发与端口判链路；
  - `desktop/crates/ph-monitor/src/monitor.rs`：在线 / 断连 / 休眠与历史；
  - `desktop/crates/ph-shell/src/menu.rs`：自绘托盘菜单；
  - `desktop/crates/ph-shell/src/chrome.rs`：原生标题栏明暗；
  - `desktop/crates/ph-app/src/settings.rs`：设置节模型与行内附加按钮；
  - `desktop/crates/ph-app/src/main.rs`：契约测试（含预览脚本编码约束）；
  - `desktop/crates/ph-app/src/shared.rs`：界面状态与设置写入；
  - `desktop/crates/ph-app/src/update.rs`：更新检查与安装；
  - `desktop/crates/ph-app/ui/dist/`：主界面与设置页；
  - `1. 一键启动预览.ps1`：调试版启动脚本。
- **本地私有**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/` 不入库。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main`，用
  `git pull --no-rebase --no-edit origin main` 合并后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、
  `--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

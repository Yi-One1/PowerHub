# 项目进展（progress）

> 更新：2026-12-14 01:30　版本：**v2.2.3 已发布；2.3.0 进行中（未发布）**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：组 1、组 2、组 3 已验收并提交；组 4（删设备节 + 卡片弹窗）**代码已落、283 项测试 + clippy 全过，待用户验收**。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> **交接先读第八节（8.1 进度总表 → 8.5 组 4 → 8.10 下一步）**；第一、三、四、六节是 2.2.3 的历史交接内容。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.2.3**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳由单测锁死 |
| 测试 | `cargo test --workspace` **258 项**（ph-app 82 / ph-core 40 / ph-hid 57 / ph-monitor 33 / ph-shell 46）；clippy 无警告 |
| 发布 | tag `v2.2.3` + GitHub Release：安装版 / 便携版 |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；六节设置页；自绘托盘菜单；左栏每项带图标 |
| 产物 | `dist/电量中枢PowerHub-v2.2.3-setup.exe`（1,292,260 字节）/ `-portable.exe`（3,477,504 字节） |
| 历史包 | `dist/历史版本/` 保留 v1.7.0 起的全部安装版 / 便携版，含 v2.2.2 |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

> 注：上表是 2.2.3 发布时的快照。**当前测试基线已到 280 项**，以第八节 8.1 为准。

## 二、本次完成（2.2.3，2026-12-13）

### 安装版识别修复（本版核心）

- **症状**：安装版 2.2.2 的「关于」页显示 **便携版**；检查更新只打开发布页，只能手动下载安装包。
- **根因一**：扫描卸载项时只把子键名交给 `RegOpenKeyExW`，缺
  `Software\Microsoft\Windows\CurrentVersion\Uninstall\` 前缀，实际打开的是不存在的 `HKCU\PowerHub`。
- **根因二**：NSIS 把 `InstallLocation` 写成带引号的 `"D:\…\PowerHub"`，未去引号就比较，永远不相等。
- **修正**：子键补全路径；读回值去空白 / 外层引号 / 尾部分隔符；收集全部卸载记录后逐条比对；
  覆盖目标改用 `current_exe()`，不再信任注册表里可能过期的目录。
- **测试**：新增 4 条（254 → **258**）：子键全路径、去引号、带引号形态匹配、多条记录任一命中。
- **升级路径**：2.2.2 及更早版本自身带 bug，检查更新只会打开发布页；本版需手动覆盖安装一次，
  之后恢复静默自动更新。

### 界面细节

- **标题栏三按钮**：图标改画在 16 格、1.3 描边；热区仍 46×40（原先 24 格缩到 16px 只有 0.8px）。
- **「恢复默认设置」**：从 24px 紧凑档回到 32px 标准白底按钮，首页与设置各节同步；`.btn.ghost` 已无引用，删除。
- **左栏图标**：首页加房子图标；设置六节各一枚（脉冲 / 调色板 / 电源 / 双设备 / 数据库 / 信息）；
  返回与搜索一并收进 16 格、1.5 描边；未选中 85% 不透明，选中取强调色。
- **左栏入口**：设置与返回改白底 + 1px 描边；设置图标换成参考项目的 24 格、1.8 齿轮。
- **命名**：主界面导航项与页头统一「首页」；设置页「设备」节保持原名，空态仍指向「设置 → 设备」。

### 发布与文档

- **版本**：按 SemVer 2.0.0 从 `2.2.2` 升至 **`2.2.3`**（PATCH；配置、数据、设备规则不变）。
- **文档**：新增 `CHANGELOG.md`、`docs/RELEASE_NOTES_v2.2.3.md`、`docs/ACCEPTANCE_2.2.3.md`；
  README 补文档索引与安装版判定规则；`PROJECT-DESIGN.md` 第六节改记为 2.2.3。
- **产物**：2.2.2 安装包移入 `dist/历史版本/`；2.2.3 的两份产物留在 `dist/`。

### 上传前仓库体检

- **跟踪范围**：90 个文件；`data/`、`dist/`、`.screenshots/`、`.workbuddy/`、项目级 `AGENTS.md` 均未入库。
- **隐私扫描**：无 Token、密钥、邮箱、手机号、真实姓名；文档里的本机绝对路径已清理。
- **发现并修掉**：`desktop/.cargo/config.toml` 曾把本机 MSVC / Windows SDK 库路径写死；
  更新器测试里也用了真实的安装目录。两处都改成通用写法，
  并在本机清空 `LIB` 后重跑 258 项测试，链接正常。
- **大文件**：跟踪文件均小于 2 MB；截图只有一张界面图，不含用户名或其它窗口。

## 三、关键决策

- **版本 2.2.3 是 PATCH**：只改界面细节与更新判定，没有不兼容变更，也没有新增功能面；沿用 2.2.2 的 PATCH 口径。
- **资产名不加架构段**：更新器按 `PowerHub-v<版本>-setup.exe` **精确匹配**，加 `-x64` 会让 2.2.2 客户端认不出新包；
  架构信息写进发布说明。便携版同样保持单文件 `.exe`，不改成 zip。
- **安装版判定**：注册表卸载项可能是多条，必须全部收集后逐条比对；路径先洗掉引号再比较；
  覆盖安装的目标永远是当前运行的 exe，避免旧记录指向过期目录。
- **升级提示必须写清**：2.2.2 不会自动升到 2.2.3（它自己认不出安装版），发布说明与验收单都标了「手动覆盖一次」。
- **启动脚本**：只保留 `1. 一键启动预览.ps1`（UTF-8 BOM + CRLF，5.1 / 7 均可）；不重启资源管理器；只编译调试版。
- **发布命名**：`电量中枢PowerHub-v<版本>-setup.exe` / `-portable.exe`；GitHub 自动剥掉中文；不生成 `.sha256`，
  哈希统一取 Release 资产 digest。
- **设计基线**：Fluent 2 / Win11；标题栏 40、图标 18、卡片 12、对话框 8、控件 6、紧凑按钮 24 等例外登记在
  `PROJECT-DESIGN.md`；改值顺序固定：先文档 → 再令牌 → 最后测试。
- **字体**：正文 14/20 `Segoe UI Variable Text`；辅助 12/16 `Small`；大标题 20/28 `Display`；
  字重只用 400 / 600；普通数值 `tabular-nums`，等宽只给版本号、路径、颜色值。
- **主题**：跟随系统 / 浅色 / 深色 / 自定义 + 五套主题色；见 [ADR-0001](docs/adr/0001-retire-glass-backgrounds.md)。
- **每设备托盘图标**：保留，偏离规范 §9「托盘与 exe 共用同一个 .ico」；见 [ADR-0002](docs/adr/0002-per-device-tray-icons.md)。
- **托盘菜单**：自绘分层窗口，不用原生 `TrackPopupMenuEx`；见 [ADR-0003](docs/adr/0003-self-drawn-tray-menu.md)。
- **设置页**：全部由后端 `SettingsModel` 驱动；行内附加按钮由 `Control.extras` 提供，前端不写死。
- **更新器**：安装版下载 `PowerHub-v<版本>-setup.exe`、校验 GitHub digest（缺失时回退同名 `.sha256`）、
  静默安装并重启；便携版只打开发布页；10 分钟节流、失败 60 秒退避。
- **数据目录**：默认跟着程序走；「更改…」写 `%APPDATA%\BatteryGlass\data_dir.txt` 外部覆盖，重启生效。
- **设备规则**：仓库根 `config/devices.json` 为内置模板；用户层在 `<数据目录>\devices.json`；
  内置 `version` 变化时整体刷新 `protocol` 段。

## 四、未完成待办与阻塞项

1. **设备管理 UI**：新增设备 / 自动发现 / 墓碑恢复仍只能手改 `devices.json`
   （1.x 有 `discovery.py` 与新增对话框，可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；做界面预览时可临时改 `prefs`，或后续补 DemoSource。
3. **干净机安装 / 卸载验证**：只验证过 NSIS 构建与 VERSIONINFO，未在干净系统跑完整流程。
4. **代码签名**：未签名，SmartScreen 会提示未知发布者。
5. **README 截图**：当前截图仍显示 v2.2.0；后续可用新截图覆盖 `docs/images/powerhub-devices.png`。
6. **可能的后继能力**：每设备独立阈值、诊断包导出、tag → CI 自动构建。

- **阻塞项 A**：真正的「一键静默安装」只能等发布 2.2.3 之后的下一版才能端到端验证。
- **阻塞项 B**：2.2.2 及更早用户必须手动覆盖安装一次 2.2.3，无法靠自动更新跨过这个 bug。

## 五、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.2.3 | 2026-12-13 | `v2.2.3` | PATCH：安装版识别修复；窗口按钮 / 左栏图标 / 白底入口 / 「首页」命名 |
| v2.2.2 | 2026-12-13 | `v2.2.2` | PATCH：数据页动作归行、导航竖条、间距 / 图标 / 胶囊对齐；启动脚本改 ps1 |

- 完整历史（含 2.2.1 / 2.2.0 / 2.1.0 / 2.0.0 与 1.x 归档说明）见 [`CHANGELOG.md`](CHANGELOG.md)。
- 最新 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.2.3>
- 发布说明：[`docs/RELEASE_NOTES_v2.2.3.md`](docs/RELEASE_NOTES_v2.2.3.md)；
  历史说明在 `docs/RELEASE_NOTES_v<版本>.md`。
- 哈希不在仓库和 Release 放旁车文件，统一用 GitHub 资产详情里的 SHA-256 digest。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 六、接续要点

- **跑测试**：`cd desktop` → `cargo test --workspace`（2.2.3 时 258 项，**当前 280 项**）；
  静态检查 `cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口。
- **启动**：右键仓库根 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」（5.1 / 7 均可；
  关旧实例、增量构建后前台启动；不重启资源管理器；只编译调试版、不打包），
  或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 改名进 `dist/`）；
  原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。
- **改前端后必须重新构建**：`build.rs` 跟踪 `ui/dist`，安装包资源是编译期嵌入的；只替换 exe 旁边的文件不会生效。
- **预览构建目录**：调试版产物固定在 `desktop/target/x86_64-pc-windows-msvc/debug/powerhub.exe`；
  从仓库根用 `--manifest-path` 构建会绕过 `.cargo/config.toml`，落到另一个 `target` 目录。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则；
  - `desktop/crates/ph-core/src/config.rs`：三层合并与协议刷新；
  - `desktop/crates/ph-hid/src/protocol.rs`：协议分发与端口判链路；
  - `desktop/crates/ph-monitor/src/monitor.rs`：在线 / 断连 / 休眠与历史；
  - `desktop/crates/ph-shell/src/menu.rs`：自绘托盘菜单；
  - `desktop/crates/ph-shell/src/icon.rs`：托盘三态绘制（环 / 条 / 数字）；
  - `desktop/crates/ph-shell/src/chrome.rs`：原生标题栏明暗；
  - `desktop/crates/ph-app/src/settings.rs`：设置节模型与行内附加按钮；
  - `desktop/crates/ph-app/src/main.rs`：契约测试（含预览脚本编码约束）；
  - `desktop/crates/ph-app/src/shared.rs`：界面状态与设置写入；
  - `desktop/crates/ph-app/src/update.rs`：更新检查、安装版判定与安装；
  - `desktop/crates/ph-app/ui/dist/`：主界面与设置页；
  - `1. 一键启动预览.ps1`：调试版启动脚本。
- **本地私有**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/` 不入库。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main`，用
  `git pull --no-rebase --no-edit origin main` 合并后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 七、文档检查记录（2026-12-13）

| 文档 | 处理 |
|---|---|
| `README.md` | 已更新：最新版指向 2.2.3、下载表、文档索引、资产命名说明、覆盖安装说明；其余章节结构已检查，无冗余 |
| `progress.md` | 已重写：2.2.3 现状、决策理由、待办 / 阻塞、接续要点 |
| `CHANGELOG.md` | 新建：2.2.3 → 2.0.0 与 1.x 归档说明，历史版本记录从 progress 移入 |
| `PROJECT-DESIGN.md` | 已更新：第六节由「未发布」改为 2.2.3，其余例外表核对无冲突 |
| `docs/RELEASE_NOTES_v2.2.3.md` | 新建：修复根因、界面项、兼容性与资产表 |
| `docs/ACCEPTANCE_2.2.3.md` | 新建：10 步验收单与已知取舍 |
| `docs/RELEASE_NOTES_v2.2.2.md` 及更早 | 保留原文；仅 v2.0.0 顶部「最新版本」链接改指 2.2.3 与 CHANGELOG |
| `docs/RUST_2.0_ALIGNMENT.md` | 已更新：「截至」改 2.2.3；2.2.2 的构建记录标注为历史事实 |
| `docs/ACCEPTANCE_2.2.0.md`、`docs/UI_*.md`、`docs/adr/*`、`docs/flydigi-battery-design.md` | 已检查，无需修改（历史验收 / 设计记录，内容与现状不冲突） |
| `AGENTS.md`（项目级） | 已检查，无需修改（只指路到全局规则） |

## 八、2.3.0 进行中（2026-12-13 起，未发布）

> 目标版本 2.3.0，**收尾组才升版**；每组独立 commit，用户逐组验收（回「没问题」才算过）。
> 本节是本次会话的交接单：模型用量中断时组 3 只完成选型，代码未落。

### 8.1 进度总表

| 组 | 范围 | 状态 | 提交 |
|---|---|---|---|
| 1 | 托盘菜单跟随光标；删首页「X 台暂无电量」胶囊；「立即刷新」移到页头（恢复默认保持最右） | **已验收** | `9eda2e9` |
| 工具 | 无头 Edge 页面预览截图链路 | 已完成 | `6d8749c` |
| 2 | 图标体系：软件图标 + 托盘三态（含「图标太小」返工） | **已验收** | `ac88412` → `771e9c8` → `5aa3e55` |
| 3 | 首页设备卡重设计（**C 设备优先**，含图标三轮规格微调） | **已验收** | `e6b3c52` → `62daa1e` → `558488c` → `675e4bc` → `a4359d0` |
| 4 | 删设置「设备」节 + 首页卡片弹窗（方案 A + 数据源 b） | 待验收 | `86c271a` |
| 5 | 收尾：文档、升 2.3.0、全量测试 | 未开始 | — |

- 测试基线：`cargo test --workspace` **283 项全过**（ph-app 87 / ph-core 41 / ph-hid 57 / ph-monitor 33 / ph-shell 65），clippy 零警告。
- 工作区：组 4 改动 + `docs/design/2.3.0-dialog.md` 与 `docs/design/2.3.0-dialog/{A,B,C}.png` 选型材料，验收通过后一起提交。
- 团队：上一会话的 paused 子代理在新会话不可达，组 3 由主会话直接完成，未续派。

### 8.2 组 1（已验收）

- `place_card` 由「吸最近屏幕角」改为「光标锚点 → 越界翻对侧 → 夹回工作区」，单次决策不迭代，9 情形单测。
- 首页 `#chip` 与 `.head-chip` 全删；读取中 / 空态由 `#device-subtitle` 承担。**用户明确：不要把「台暂无电量」挪进副标题**。
- 「立即刷新」移到页头动作区，顺序 `[立即刷新] [恢复默认设置]`，恢复默认保持最右 32px。

### 8.3 组 2（已验收）

- **软件图标**：A 的形（`#0067c0` 圆角方 + 白色 270° 环 + 环内闪电）。**用户硬要求：任何尺寸闪电不能少** →
  `icon.ico` 9 帧（16/20/24/32/40/48/64/128/256，全 PNG 帧）由同一枚 1024 母版面积平均降采样；
  `python3 scripts/make-ico.py` 可重跑；Win32 `LoadImage` 九档可加载。
- **托盘三态**：`IconSpec` 加 `style: TrayStyle` 与 `on_dark`，`worker.rs` 从 `prefs.style_for_device()` 取
  （此前设置里的环 / 条 / 数字只作用于卡片，托盘永远是电池外壳）。
- **点亮规则（用户定义）**：走完整段才亮 = `floor(level × count / 100)`；环 8 段 87→6 / 88→7 / 100→8，条 4 段 74→2 / 75→3 / 100→4。
  旧的 `ceil` 让 100 与 88 逐像素相同（实测差 0 像素）。
- **数字**：真字体 **Segoe UI Variable Small**（Fluent 基线；`design-system-guide` 要求字体以设计系统官方为准，手画骨架方案作废），
  字号 = 边长 × 0.6875，`00`–`99` 两位补零，100 画勾；字体缺失回落点阵表。
- **条形**：用户指定加电池外壳 + 右侧电极（推翻 2.2.0「去外壳」结论），外壳与电极用设备色。
- **满电标记**：环圆心点 r1.35；数字粗圆头勾；条不加标记（用户取舍）。
- 状态角标统一方块（4.8 / 内芯 3.4），反色外框随 `on_dark`；充电 `#2fc48a`、低电 `#c42b1c`、离线 `#767676`；硬编码色改令牌。
- 退役「托盘图标显示电量数字」开关与 `tray_show_percent` 偏好（旧 JSON 该键被忽略、不再写回）。
- **验收返工（图标太小）**：实测旧版墨迹只占画布 75% / 62% / 87%，不是系统缩放问题。改到「顶满但不贴边」：
  环段心半径 6.6、段 4.1×1.85、间隙 1.08、外半径 7.525；条外壳 12.55×10.4 描边 1.3、电极 1.4×3.0（右缘 15.2）、内条 4×2.2×8.0；数字徽 15.2。
  硬指标：最外圈 alpha ≤112 / 128（不贴边、不切平）、实心外框 环 15.0 / 条宽 14.0 / 数字 15.0、环段缝 ≥1px。
- 踩坑：`GdipDrawString` 的布局矩形会裁切（矩形给成方徽内缩框时 16px 只剩一位数字）；`inside_rounded_rect` 在圆角 = 半宽时因 f32 ulp 差 panic。两处都已修且有断言。

### 8.4 组 3（已验收）

- 材料：`docs/design/2.3.0-cards.md`、`docs/design/2.3.0-cards/{A,B,C}.png`（880×620 整窗、浅深双态、四台设备覆盖正常 / 充电 / 低电 / 离线，2×2 一屏不滚动）。
- GitHub 调研（许可实核）：tabler（MIT，改）、tremor（Apache-2.0，改，需记 NOTICE）、carbon（Apache-2.0，只借思路）、
  shadcn-ui（MIT，只借思路）、Solaar（GPL-2.0，只借思路）、twbs/icons（MIT，4 个类型 glyph 改）。本项目仍 MIT。
- **用户选了 C 设备优先**（24px 类型图标 + 设备名 20/28 为主角，电量退到右侧 20/28 + 72×4 细计条）。A 读数优先、B 状态优先落选。
- C 规格要点：卡高 214、padding 20；顶行 = 图标 24 + 名称（flex:1、单行 ellipsis）+ 右侧电量块；meta 行（10 上距）「类型 · 链路｜● 状态」；
  sparkline 20px（线 1.5、面积 8%）；detail 贴底；hover 浮出「打开设备设置 ›」并写好 `:focus-visible` 2px 环——
  **本轮不加 tabindex、不绑 click**（组 4 才接弹窗，避免「能聚焦但点了没反应」）。
- 已派单未完成：后端给 `state.devices[]` 加 `"device_type"`（已有字段 mouse / keyboard / headset / gamepad，仅暴露）；
  前端按 C 改 `ui/dist/{index.html,app.js,styles.css}` + `main.rs` 契约断言 + 4 个 24 格 1.5 描边类型图标（按 twbs/icons 轮廓重描，不复制路径数据）。
- 已知风险：长名会 ellipsis（`PRO X SUPERLIGHT` 全称在 detail 行）；电量退到右侧后横向比较比 A 慢一拍；离线仍用 `.offline` 的 58% 透明（PROJECT-DESIGN 登记的例外，未改）。

#### 落地记录（2026-12-14，已验收）

- **后端**：`shared.rs` 设备视图加 `"device_type"`（原字段仅暴露）；`state_has_all_devices_and_counts` 断言四类类型齐全。
- **前端卡片**：`deviceCard()` 重写为 C 构图——顶行 24px 类型图标 + 名称 20/28 Display 600（flex:1 ellipsis）+ 右侧 72px 电量块（20/28 数字 + 72×4 细计条，6 上距）；meta 行左「类型 · 链路」右「● 状态」；sparkline 20px（线 1.5、面积 8%，12 上距）；detail 贴底；hover 浮出「打开设备设置 ›」；`:focus-visible` 用 `outline: 2px solid var(--accent)`（阴影令牌测试不许 box-shadow）；**未加 tabindex、未绑 click**。
- **卡片三态退役**：环 / 条 / 数字不再上卡片，`device.style` 只作用于托盘；旧 `.gauge` / `.status-chip` / `.link-tag` / `.bar-*` 样式与渲染全删。
- **类型图标**：`index.html` sprite 新增 `ico-type-mouse / keyboard / headset / gamepad`（24 格、1.5 描边、`currentColor`，按 twbs/icons MIT 轮廓重描，不复制路径）；`typeIconFor()` 映射，未知类型回落 `ico-devices`。鼠标（胶囊 3:5，滚轮短线接顶、占高 1/3）、键盘（四键线各 1.5 长、间距 2、整体水平居中）、手柄（机身 ×1.4，宽:高≈1.8:1，左 1/3 十字键、右 2/3 空心圆 r1.2，垂直居中）按用户参考图与规格定稿。
- **状态推导**：前端按 offline / charging / low / sleeping / normal 推导「未连接 / 充电中 / 低电 / 休眠中 / 正常」与点色，不再直接显示后端 `status` 长句。
- **夹具与预览**：`preview-state.json` 补 `device_type`、调成正常 68% / 充电 100% / 低电 8% / 离线四态，清掉退役的 `tray_show_percent`；`preview-shot.ps1` 加 `-Theme` 参数出深浅两版。
- **测试**：`device_page_contract_is_intact` 重写锁定新结构；`design_tokens` 的 28px 必填改为「28/36 留梯度备用、网页当前不用」（已登记 PROJECT-DESIGN）。`cargo test --workspace` 280 项全过，clippy 零警告。
- **验收图**：`.screenshots/preview.png`（浅）/ `preview-dark.png`（深），880×620@2x；hover 浮出与 focus 环静态图拍不到，真机或悬停时核对。

### 8.5 组 4（待验收：方案 A + 数据源 b）

**预研结论（历史）**：

- 设置「设备」节：`settings.rs` 532–648（每台设备 1 组 5 行：启用 / 托盘显示 / 样式 / 颜色 / 排序），装配点 326，节 id `devices`、可重置。
- 删节必改的锁死点：`settings.rs` 822–849（节数 6→5、`groups.len()==4` 与「每台五行」断言）；
  `main.rs` 583–617 / 822–828 / 1160–1178（`btn-reset-devices` 的存在、尺寸与位置）；
  `app.js` 843–846（`disabled = !deviceSection || deviceSection.atDefaults` —— **节一删这个按钮会永久灰掉**）；
  `app.js` 960–962（resetCopy 文案）；空态文案 3 处（index.html:150、app.js:1077、main.rs:944）；`PROJECT-DESIGN.md` 55 与 89、`progress.md` 41。
- **已决策（2026-12-14）**：弹窗形态选 **A 居中对话框**；首页重置数据源选 **(b) 前端读 prefs**。选型材料 `docs/design/2.3.0-dialog.md` + `{A,B,C}.png`。
- 卡片现在完全不可点（只有 hover 换底色）；弹窗所需 5 个 action 已齐（`set_device_enabled/style/color/tray_visible`、`move_device`），缺：绝对索引的排序命令、单台设备恢复默认、停用设备后弹窗自关、卡片 role/tabindex/Enter/Space/Esc/焦点回卡片。

#### 落地记录（2026-12-14，待验收）

- GitHub 先行：shadcn/ui dialog/sheet（MIT）、radix-ui/primitives dialog/popover（MIT）许可实核；原生 JS 不引 React 依赖，只借 radix 行为规范（焦点圈禁 / Esc / 焦点回卡片），容器复用现有 `.modal` 基建。排序沿用 `move_device` delta，不新增绝对索引命令（精简）。
- **后端**：`settings.rs` 删 `devices_section` 与 `registry` 参数，六节减五节；`shared.rs` 新增 `reset_device`（清四键覆盖 + 重新启用）、`prefs_view` 补 `device_styles` / `device_colors`；`commands.rs` + `ui.rs` 注册 `reset_device`。`reset_section("devices")` 保留服务首页重置。
- **前端**：卡片 `role="button"` + `tabindex="0"` + `data-device-id`，点击 / Enter / Space 开弹窗；`bindSettings` 拆出 `bindRowControls` 与 `syncRowControl` 供设置页与弹窗共用；弹窗五行由 `deviceDialogRows()` 按设置行模型构造（`enabledWhen` 走 `readPath` 按 id 解析数组）；单台恢复默认走现有二次确认（`modalMode="reset-device"`）；首页重置按钮改 `hasDeviceOverrides()` 判四个 prefs 键。
- **停用设备留首页变灰**（`已停用`、opacity 0.58）：删设备节后否则没有重新启用入口；停用后弹窗自关（用户既定决策）。空态文案不再指向「设置 → 设备」。
- **契约测试**：新增 `device_dialog_contract_is_intact`、`devices_section_is_retired_to_the_card_dialog`、`reset_device_clears_overrides_and_reenables`、`prefs_view_exposes_device_override_maps`；更新节数 6→5、rail 图标对、空态断言、控件种类清单（color/order 转弹窗专用）。
- **夹具与预览**：`preview-state.json` 补真实 `settings` 模型（临时测试导出后删）+ `device_styles` / `device_colors`；验收图 `.screenshots/{dialog,settings}{,-dark}.png`（注入 opener 脚本截弹窗打开态与设置页）。
- **踩坑**：`gap: 10px` 违反 4px 网格契约 → 改 8px；会话内旧文件视图缓存导致键名误判（`offline_hide_days` 实为 `offline_hide_seconds`），以 HEAD 与磁盘实测为准。
- **测试**：283 项全过，clippy 零警告。hover 浮出、focus 环、Tab 圈禁静态图拍不到，需真机或悬停核对。

### 8.6 工具与排障

- 页面预览：`pwsh -NoProfile -File scripts\preview-shot.ps1` → `.screenshots\preview.png`（Edge 无头渲染同一份 `ui/dist`，注入 `__TAURI__` 桩与 `scripts/fixtures/preview-state.json` 示例状态；<10 KB 判白屏失败）。
- 图标生成：`python3 scripts/make-ico.py`（九帧、全带闪电）；复核图 `docs/design/2.3.0-icons/icon-sizes.png`。
- 托盘目视：`POWERHUB_ICON_DUMP=<目录> cargo run -p ph-shell --example dump_tray`（在 `desktop/` 下），导出三态 RGBA 后外部拼图放大看。
- **本机 WebView2 白屏**：从终端启动 `powerhub.exe` 窗口纯白、日志停在「配置」后 30 秒报「窗口 30 秒内没有就绪」；`msedgewebview2.exe` 未被拉起；
  同仓库 v2.2.3 便携版同样白屏；`BarWright/progress.md` §4.3 是同一条结论；`--disable-gpu` 无效。**判定为环境问题，不是代码**。
  界面验收走预览链路，真机观感需用户自行启动查看。
- 截图：曾误拍到用户其它窗口两次（已删除），之后改为「先置顶本窗口再抓其矩形」。用户授权范围：本会话内只截 PowerHub 自己的窗口。

### 8.7 关键决策汇总（本轮新增）

- 版本：收尾组统一升 2.3.0，中途不动版本号。
- 图标：软件图标 A 九帧全带闪电；托盘 B 三态 + floor 点亮 + 真字体数字 + 条形外壳 + 顶满不贴边；角标允许压环尾（用户接受）；浅色任务栏低对比设备色不改（用户选择）。
- 卡片：C 设备优先；可点暗示只做视觉，交互留给组 4。
- 流程：每组测试通过 → 更新相关文档 → 本地 commit → 给验收单（步骤 / 任务清单 / 进度）→ 用户回「没问题」才进下一组。

### 8.8 未完成待办

1. ~~组 3 落地与验收~~：已验收并提交（`e6b3c52` → `a4359d0`）。
2. 组 4：代码已落、283 项测试 + clippy 全过、验收图已出，**等用户回「没问题」后提交**。
3. 组 5：收尾（README / CHANGELOG / progress / PROJECT-DESIGN 同步；版本升 2.3.0 并同步 `tauri.conf.json` 与版本断言；全量测试 + clippy；最终验收）。
4. ~~未提交文件~~：`docs/design/2.3.0-cards.md`、`docs/design/2.3.0-cards/{A,B,C}.png` 随组 3 一起提交。
5. 历史遗留（2.2.3 起未做）：设备管理 UI、演示数据模式、干净机安装 / 卸载验证、代码签名、README 截图仍是 v2.2.0。

### 8.9 阻塞项

- **A（本次）**：~~模型用量中断，组 3 代码未落~~ 已解除：组 3 代码由新会话直接落地，待验收。
- **B**：本机 WebView2 起不来 → 界面只能靠无头 Edge 预览核对；16px 环「像不像加载圈」、125% / 150% 缩放的观感需用户看真机。
- **C**：16px 物理上限——数字 11px、环 8 段、段缝 1.08px；真字体在 16px 仍偏糊；24px 下段更细更点状（是否按尺寸分档未决）。
- **D**：~~组 4 的 `btn-reset-devices` 数据源二选一未定~~ 已定：前端读 prefs（方案 b）。

### 8.10 下一步（≤3 条）

1. 用户验收组 4（弹窗 / 设置页 / 首页浅深验收图 + 验收单），回「没问题」后本地 commit。
2. 验收通过后进组 5：升 2.3.0、同步 README / CHANGELOG / progress / PROJECT-DESIGN 与版本断言、全量测试与 clippy、最终验收。
3. tag + GitHub Release（联网发布需用户授权）。

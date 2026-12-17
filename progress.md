# 电量中枢 PowerHub · 会话交接单

> 更新：2026-12-17　版本：**v2.7.2（已发布）**，另有未发布改动待验收　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.7.2 已发布；当前工作区在 2.7.2 之上完成 3 组未发布改动并本地提交，361 项测试全过、clippy 零警告，等待用户验收（未升版本、未打 tag、未推送、未发布）。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 历史版本要点见 [`CHANGELOG.md`](CHANGELOG.md)，逐版本发布说明与验收单见 `docs/`（2.7.0 起发布说明写在 GitHub Release）。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.7.2**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳 `v2.7.2` 由单测锁死 |
| 测试 | `cargo test --workspace` **361 项**（ph-app 141 / ph-core 45 / ph-hid 59 / ph-monitor 38 / ph-shell 78）；clippy 无警告 |
| 常驻形态 | 主进程（托盘 + 监测 + 落盘，无窗口，约 29 MB）+ 界面子进程（Tauri 窗口，关窗即退） |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；五节设置页；首页卡片可点开设备弹窗（可改名）、六点手柄拖动排序；页头「刷新」带旋转反馈；「正常」「在线」文字与圆点为固定系统蓝；滑块按三项目统一标准；24 小时电量曲线；自绘 Direct2D 托盘菜单；设备状态浮层（360×210 透明置顶小窗，只出卡片） |
| 产物 | `dist/电量中枢PowerHub-v2.7.2-x64-setup.exe`、`dist/电量中枢PowerHub-v2.7.2-x64-portable.zip`；旧版本在 `dist/历史版本/`（全部保留） |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、2.7.2 本轮完成

用户报 1 条问题：桌面上的 `PowerHub` 快捷方式（指向 `1. 一键启动预览.ps1`）双击运行后消失；随后补充猜想「是不是安装包创建桌面快捷方式时用了 `PowerHub` 这个名字，把我那个同名快捷方式覆盖了」。已本地提交并验收通过。

| 提交 | 内容 |
|---|---|
| `200a1f5` | 修复安装 / 更新覆盖用户同名 `PowerHub` 快捷方式：重写 `ph-app/nsis/hooks.nsh`——`NSIS_HOOK_PREINSTALL` 先把官方 `/NS` 标记存进 `$PhSavedNoShortcut`、再把 `$NoShortcutMode` 临时置 1 让 Tauri 模板跳过自建快捷方式；`NSIS_HOOK_POSTINSTALL` 直接用中文名 `CreateShortcut` 桌面与 `$SMPROGRAMS`（「电量中枢PowerHub.lnk」）并设 AUMID（开始菜单必建；桌面在静默 / 被动安装时建；`/NS`、`/UPDATE` 语义不变）；`NSIS_HOOK_PREFINISHPAGE` 的 `PH_CreateDesktopShortcut` 直接用中文名建；`NSIS_HOOK_PREUNINSTALL` 先用 `IsShortcutTarget` 核对目标确为 `$INSTDIR\powerhub.exe` 才删。`main.rs` 更新契约测试并新增 `installer_shortcuts_never_clobber_user_shortcuts`（锁住不得出现 `SHORTCUT_OLD` / 不得 `Call CreateOrUpdateDesktopShortcut` / 不得 Rename 英文名 / 卸载先核对再删）；同步 CHANGELOG、PROJECT-DESIGN、README |
| 收尾提交 | 版本号 2.7.2（PATCH）；CHANGELOG「未发布」并入 `[2.7.2] - 2026-12-17` 并补链接；PROJECT-DESIGN 第十五节改为「2.7.2（2026-12-17）」并补收尾说明；README 最新发布 / 下载表 / 测试数 / 文档索引更新，首页截图换为 2.7.2 示例图；`docs/RUST_2.0_ALIGNMENT.md` 标题截至 2.7.2、测试数改 357；`progress.md` 重写为 2.7.2 交接单 |

### 本轮关键口径

- **根因**：Tauri 2.11 模板 `includes/shortcuts.nsh` 的 `CreateOrUpdateDesktopShortcut` 直接 `CreateShortcut "$DESKTOP\PowerHub.lnk" "$INSTDIR\powerhub.exe"`，不检查桌面是否已有同名文件；静默 / 被动安装（自动更新走的路径）与图形安装完成页都会执行。旧版 `hooks.nsh` 再把这个 `PowerHub.lnk` 改名为「电量中枢PowerHub.lnk」，所以用户自己放在桌面、也叫 `PowerHub` 的快捷方式被覆盖并改名，桌面和回收站都找不到。证据：`%TEMP%\powerhub-update-2.7.1` 与安装日志显示 12-16 21:58:46 自动更新到 2.7.1 时跑过静默安装，桌面 `电量中枢PowerHub.lnk` 的时间戳正好吻合；程序运行时只写 HKCU Run 自启项，不碰桌面快捷方式；预览脚本里没有任何删除文件的语句。
- **修法**：不再借道英文名 `PowerHub.lnk` 改名，安装段把模板的自动建快捷方式关掉，装完直接在 hooks 里用中文名创建（桌面 + 开始菜单）；卸载前核对目标再删。桌面上的 `PowerHub.lnk` 全程不碰。
- **版本号 2.7.2（PATCH）**：只改安装包 hooks 与文档，程序行为、配置与数据格式不变。
- **排查附带发现**：这台机器上 `.ps1` 的默认打开方式在注册表里是记事本，指向 ps1 的快捷方式双击会打开记事本而不是执行脚本；本次修复不涉及，验收时无需双击快捷方式。

## 三、关键决策及理由

- **不借道英文名改名**：模板的 `CreateShortcut` 不查重，改名必然经过 `PowerHub.lnk` 这个会和用户快捷方式撞名的中间文件；直接在 hooks 里用中文名创建，从根上消除撞名。
- **复用模板现有宏**：`IsShortcutTarget`、`SetLnkAppUserModelId` 都在模板 includes 里（MIT），在 Hook 宏展开点可用，不引入新插件或外部依赖。
- **保留原安装语义**：`/NS`、`/UPDATE` 与静默 / 被动 / 图形三种安装路径的行为与官方模板保持一致，自动更新与安装界面行为不变。
- **卸载核对目标**：只删指向 `$INSTDIR\powerhub.exe` 的「电量中枢PowerHub.lnk」，名字相同但目标是别处的文件不碰。
- **README 首页示意图更新**：原图为 2.6.1（文案「立即刷新」、灰色状态），改用 `scripts/preview-shot.ps1` 按 `scripts/fixtures/preview-state.json` 渲染的 2.7.2 示例图（1760×1240，示例数据非真机读数）。
- **沿用 2.7.1 及以前的基础约定**：界面进程不碰配置文件、两条单向管道、先画后显、浮层复用主界面页面（详见 `PROJECT-DESIGN.md` 第十三至十五节）。

## 四、未完成待办、下一步、阻塞项

### 待办

1. **设备管理 UI**：改名已支持；新增设备 / 自动发现 / 删除恢复仍只能手改 `devices.json`（1.x 的 `discovery.py` 可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；界面预览靠 `scripts/fixtures/preview-state.json` 夹具。
3. **干净机安装 / 卸载验证**：2.7.2 的 hooks 改动已通过契约测试与 makensis 编译，但未在真机上跑完整安装 / 卸载 / 自动更新路径；下次发布前建议装一次 2.7.2 包确认：自己的 `PowerHub.lnk` 仍在、`电量中枢PowerHub.lnk`（桌面 + 开始菜单）正常更新、卸载只删自己那枚。
4. **代码签名**：未签名，SmartScreen 会提示未知发布者。
5. **手柄电量**：飞智不开放电量查询，软件侧不编数字。
6. 可能的后续：每设备独立阈值、诊断包导出、tag → CI 自动构建。

### 阻塞项

- **手动覆盖安装一次**：2.2.2 及更早版本自带安装版判定 bug，升级到 2.2.3 及之后必须手动覆盖安装（历史遗留，发布说明已写明）。
- **动态行为只能真机验**：无头 Edge 预览能看静态界面，托盘点击、浮层失焦、拖动排序、刷新旋转这类必须真机跑。

## 五、环境与常用命令

- **跑测试**：`cd desktop` → `cargo test --workspace`（**361 项**）；`cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口；`--id <设备 id>` 单台。
- **启动**：右键仓库根 `1. 一键启动预览.ps1`，或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页；`--ui --page devices|settings [--hidden]` 是界面进程（由主进程拉起，正常不用手跑）。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 打包进 `dist/`：`电量中枢PowerHub-v<版本>-x64-setup.exe` 与 `…-x64-portable.zip`）；原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。便携 zip 里是 `powerhub.exe` + `README.txt`，脚本现场生成。
- **改前端后必须重新构建**：`build.rs` 逐个文件跟踪 `ui/dist`（只登记目录在 Windows 上不会触发重编）；资源是编译期嵌入的。
- **界面预览**：`pwsh -NoProfile -File scripts\preview-shot.ps1 -Out .screenshots\preview.png`（`-Theme dark`、`-Page settings`、`-Click "<选择器>"`、`-Drag "<id>,<dx>,<dy>"`、`-Hold`）。拖动要配 `-Width 920 -Height 640 -Scale 1`，否则滚动条把网格挤成单列；<10 KB 判白屏失败。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则（内置模板）；
  - `ph-core/src/config.rs`（三层合并、`set_display_name`、`STYLES`）、`prefs.rs`（默认值、`TRAY_ACTIONS`）；
  - `ph-hid/src/protocol.rs`（协议分发）、`usb_port.rs`、`xinput.rs`；
  - `ph-monitor/src/{model.rs,monitor.rs,presence.rs}`：状态词、在线 / 断连 / 休眠与 24h 历史、托盘可见性；
  - `ph-shell/src/{ipc.rs,tray.rs,host.rs,menu.rs,icon.rs,cursor.rs,autostart.rs}`：进程间通道（两条单向管道）、托盘图标、宿主窗口消息、Direct2D 菜单；
  - `ph-app/src/{main.rs,ui.rs,commands.rs,remote.rs,shared.rs,worker.rs,settings.rs}`：主进程入口与托盘、界面进程、命令转发、主进程侧命令落地、界面状态（`scan_seq`）、采集循环、设置模型；契约测试多数在 `main.rs`；
  - `ph-app/nsis/hooks.nsh`：安装包 hooks（安装段临时置 `$NoShortcutMode = 1` 让模板不建 `PowerHub.lnk`，直接用中文名创建桌面 / 开始菜单快捷方式；卸载核对目标再删），必须存 UTF-8 BOM；
  - `ph-app/ui/dist/{app.js,styles.css,index.html,theme.css,app-icon.png}`。
- **本地私有（不入库）**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`。

### 推送 / 发布故障排查

- `rejected (fetch first)`：`git fetch origin main` + `git pull --no-rebase --no-edit origin main` 后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 六、文档检查记录（2026-12-17，2.7.2 收尾）

| 文档 | 处理 |
|---|---|
| `CHANGELOG.md` | 「未发布」并入 `[2.7.2] - 2026-12-17`（PATCH），补版本摘要与 2.7.2 链接 |
| `README.md` | 最新发布 / 下载表改 2.7.2；测试数 357；文档索引改「2.4.0 至 2.7.2 … 第八至十五节」；首页截图换为 2.7.2 示例图；章节顺序已符合 GitHub 主流写法（徽章 → 简介 → 目录 → 截图 → 功能 → 支持设备 → 下载与安装 → 使用 → 配置 → 开发与构建 → 项目结构 → 文档 → 版本与发布 → 已知限制 → 参与贡献 → 许可证），无需重排 |
| `progress.md` | 重写为 2.7.2 交接单：当前状态、本轮完成与口径、关键决策、待办与阻塞、命令与关键文件、文档检查、发布记录、仓库体检与清理 |
| `PROJECT-DESIGN.md` | 第十五节改为「2.7.2（2026-12-17）」，补收尾说明 |
| `docs/RUST_2.0_ALIGNMENT.md` | 标题截至 2.7.2 并补 2.7.2 说明；测试数 250 → 357 |
| `docs/` 既有文件 | 已检查：历史发布说明 / 验收单 / ADR / 选型材料与 2.7.2 现状不冲突，全部相对链接可解析，无需修改；2.7.2 不另建发布说明文件 |
| `scripts/fixtures/preview-state.json` | 版本号三处改 2.7.2（README 截图同源） |
| `.workbuddy/memory/MEMORY.md` | 私有记忆同步到 2.7.2 发布状态（不入库） |

## 七、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.7.2 | 2026-12-17 | `v2.7.2` | PATCH：安装与更新不再覆盖用户同名的 `PowerHub` 快捷方式；直接以中文名创建自己的快捷方式，卸载核对目标再删 |
| v2.7.1 | 2026-12-16 | `v2.7.1` | PATCH：刷新改名 + 旋转反馈、「正常 / 在线」改蓝、滑块统一标准、首页恢复默认保排序 |
| v2.7.0 | 2026-12-16 | `v2.7.0` | MINOR：界面与托盘分进程、浮层时序与 4 条验收修复、断连收起新增「立刻」、托盘动作改名并记住页面 |
| v2.6.1 | 2026-12-15 | `v2.6.1` | PATCH：版本号字体、浮层透明窗、托盘设置去小字、快捷方式与卸载项中文名、资产名带架构段与便携 zip |
| v2.6.0 | 2026-12-15 | `v2.6.0` | MINOR：托盘单击 / 双击动作与设备状态浮层、设备改名、卡片配色与弹窗修正 |

- 2.6.1 及更早的完整记录与发布日期见 [`CHANGELOG.md`](CHANGELOG.md)；各版本发布说明与验收单见 `docs/`。
- 最新线上 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.7.2>（非草稿、非预发布），tag 指向 `f6022f7`（收尾提交 `chore(release): 2.7.2`）。线上资产两件，与 `dist/` 本地包逐字节一致（GitHub 资产 digest 与本地 SHA-256 一致）：
  - `PowerHub-v2.7.2-x64-setup.exe`（1,260,331 字节，sha256 `8b84b74a39324c940c471187f37ee7a38ac882135e8779ce17d05b9995ee5ab5`）
  - `PowerHub-v2.7.2-x64-portable.zip`（1,481,069 字节，sha256 `857c6dee1fc75b88ea31c10a7287a710a3aaed586a5e9643503331e2ad4c3e9d`）
- `dist/` 只留 2.7.2 两个包；2.7.1 的两个包已移入 `dist/历史版本/`（历史包共 39 个，全部保留）。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 八、仓库体检与清理

- `.gitignore` 覆盖 `AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/`，均未入库。
- 已跟踪文本扫描：无个人绝对路径、用户名、Token 或密钥；命中的 `C:\Users\Public\PowerHub\data` 是预览夹具里的示例路径。
- 已检查 README 首页图（`docs/images/powerhub-devices.png`）：示例数据渲染，无个人路径或账号信息。
- 单测会在 `%TEMP%` 留下 `ph-config-rename-*`、`ph-remote-file-*`、`ph-shared-*`、`ph-remote-*`、`ph-paths-probe-*` 夹具残留；不影响仓库，需要时可整体清空。
- 清理已按用户确认执行（2026-12-17）：删除 `.screenshots/`（首页图渲染草稿 0.12 MB）、`.trae-html-share-packages/`（0.04 MB）、`%TEMP%` 下 PowerHub 相关残留 1061 项（`ph-*` 测试 / 调试残留与 `powerhub-update-*`，共约 165 MB）；删除后 `%TEMP%` 相关残留为 0 项。`desktop/target/`（构建缓存）、`dist/` 当前版本与 `dist/历史版本/` 全部安装包、`.workbuddy/`、`data/`、`desktop/crates/ph-app/gen/` 一律保留。

## 九、未发布改动（2026-12-17，待验收）

基于 v2.7.2 之上，未升版本、未打 tag、未推送、未发布；3 个本地提交，测试 361 项全过、clippy 零警告。

| 提交 | 分组 | 内容 |
|---|---|---|
| `e3000f0` | A：托盘卡片 | 点击瞬间捕获鼠标坐标，经 `ServerMessage::Peek { device, point }` / `pending_peek` 带给界面；`card_ready` 用 `place_card(anchor, ...)` + `work_area_at(anchor)` 定位，不再显示时读鼠标。双击动作是「无操作」时单击立即执行（不等双击间隔）；双击有操作时保持原有延迟与双击优先 |
| `aac6b72` | B：冷启动提速 | 保持关窗即退；正常打开只建主窗口、`--hidden` 只建浮层窗口，另一个窗口按需创建（`ensure_main_window` / `ensure_peek_window`，主线程 + 原子位防重）；隐藏卡片进程收到 `Show` 按需建主窗口并等 `ui_ready` 显示；`peek_loaded` 也 `announce_ready` 触发 `pending_peek` 补发 |
| `8c8c093` | C：搜索框 | `.search:focus-within` 让蓝色描边包住整个搜索框，`.search input:focus-visible { outline: 0; }` 去掉内部蓝框；占位文字只留 `Ctrl+F`；契约测试 `settings_search_focus_ring_wraps_the_whole_box` |

- 新增 / 更新测试：`place_card_follows_click_anchor_and_flips_at_edges`、`single_click_waits_only_when_double_click_has_an_action`、`cold_start_creates_only_the_window_it_needs`、`settings_search_focus_ring_wraps_the_whole_box`，以及 `ipc` 的 Peek 锚点序列化 / 旧消息兼容断言。
- 文档：`CHANGELOG.md` 新增 `## [未发布]`；`PROJECT-DESIGN.md` 新增「十六、未发布（2026-12-17）」；`README.md` 更新托盘点击说明与进程模型说明。
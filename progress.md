# 电量中枢 PowerHub · 会话交接单

> 更新：2026-12-17　版本：**v2.7.3**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.7.3 已通过用户验收（回复「没问题」）；361 项测试全过、clippy 零警告；本轮收尾已完成版本号、文档、仓库体检、打包与 Release。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 历史版本要点见 [`CHANGELOG.md`](CHANGELOG.md)，逐版本发布说明与验收单见 `docs/`（2.7.0 起发布说明写在 GitHub Release）。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.7.3**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳 `v2.7.3` 由单测锁死 |
| 测试 | `cargo test --workspace` **361 项**（ph-app 141 / ph-core 45 / ph-hid 59 / ph-monitor 38 / ph-shell 78）；clippy 无警告 |
| 常驻形态 | 主进程（托盘 + 监测 + 落盘，无窗口，约 29 MB）+ 界面子进程（Tauri 窗口，关窗即退）；界面冷启动只建当前角色需要的窗口，另一个按需创建 |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；五节设置页，搜索框聚焦描边包住整个搜索框、占位只留 `Ctrl+F`；首页卡片可点开设备弹窗（可改名）、六点手柄拖动排序；页头「刷新」带旋转反馈；「正常」「在线」固定系统蓝；滑块按三项目统一标准；24 小时电量曲线；自绘 Direct2D 托盘菜单；设备状态浮层（360×210 透明置顶小窗，按点击锚点定位，双击设为无操作时单击立即弹出） |
| 产物 | `dist/电量中枢PowerHub-v2.7.3-x64-setup.exe`、`dist/电量中枢PowerHub-v2.7.3-x64-portable.zip`；历史包在 `dist/历史版本/`（全部保留） |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、2.7.3 本轮完成

用户报 3 个问题：① 单击系统托盘图标弹「查看设备状态」卡片太慢，且卡片出现在显示时鼠标位置而不是点击位置；② 关闭窗口到托盘后，双击托盘图标出现窗口太慢；③ 设置搜索框的蓝色聚焦框只套在内部输入框上，且占位文字要删掉「搜索设置」只留 `Ctrl+F`。

| 提交 | 分组 | 内容 |
|---|---|---|
| `e3000f0` | A：托盘卡片 | 主进程在收到左键 `WM_LBUTTONUP` 当下用 `cursor::point()` 捕获点击锚点，随 `ServerMessage::Peek { device, point }` 或 `pending_peek` 带给界面进程；`card_ready` 用 `place_card(anchor, ...)` + `work_area_at(anchor)` 定位（右下 12px、越界翻转、夹进锚点所在显示器工作区），不再显示时读鼠标。`should_defer_single_click(double_action)`：双击动作是「无操作」时单击立即执行；双击有动作时保持原有延迟与双击优先。`ServerMessage::Peek.point` 可缺省，旧消息退回当前光标 |
| `aac6b72` | B：冷启动提速 | 保持关窗即退、释放网页内核；界面进程启动只建当前角色需要的窗口——正常打开（`show_main=true`）只建主窗口，隐藏卡片进程（`--hidden`）只建浮层窗口；正常进程首次收到 `Peek` 用 `ensure_peek_window` 在主线程按需建浮层；隐藏卡片进程收到 `Show` 用 `ensure_main_window` 按需建主窗口（目标页 `Some(page)`，否则启动页），等前端 `ui_ready` 再显示；`peek_built` / `main_built` 原子位防重复创建，失败回滚；`peek_loaded` 也调用 `announce_ready`，保证没有主窗口的卡片进程能触发 `pending_peek` 补发 |
| `8c8c093` | C：搜索框 | `.search:focus-within { outline: 2px solid var(--accent); outline-offset: 2px; }` 包住整个搜索框（含放大镜图标与内边距）；`.search input:focus-visible { outline: 0; }` 压掉全局 `input:focus-visible` 落在内部输入框上的蓝框；`index.html` 占位文字改为 `Ctrl+F` |
| `0a85c8e` | 交接记录 | `progress.md` 记录未发布三组改动与测试状态（验收前） |
| 收尾提交 | 发布 2.7.3 | SemVer 升 PATCH 2.7.2 → 2.7.3（`desktop/Cargo.toml`、`Cargo.lock` 5 个 crate、`tauri.conf.json`、`ui/dist/index.html` 两处、`main.rs version_line` 注释、`ph-shell/src/ipc.rs` 两处测试夹具、`scripts/fixtures/preview-state.json` 三处）；`CHANGELOG.md`「未发布」并入 `[2.7.3] - 2026-12-17` 并补链接；`PROJECT-DESIGN.md` 第十六节改为「2.7.3（2026-12-17）」并补收尾说明；README 最新发布 / 下载表 / 测试数 361 / 文档索引更新，首页截图换为 2.7.3 示例图（1760×1240，118.4 KB）；`docs/RUST_2.0_ALIGNMENT.md` 标题截至 2.7.3、测试数 361；`progress.md` 重写为 2.7.3 交接单 |

### 本轮关键口径

- **卡片位置根因**：旧实现 `card_ready` 在窗口即将显示时才调用 `cursor::point()` 取鼠标坐标，点击后到显示之间鼠标已经移走，卡片就跟着跑到新位置。修法是在点击消息处理当下取锚点并一路带到界面，显示时只认锚点。
- **卡片慢的根因**：旧实现为区分单击与双击，单击动作固定等一个系统双击间隔（默认 500ms）再执行；关窗后界面进程已退，弹卡片还要重新冷启动 Tauri/WebView2，旧实现还会顺带把隐藏主窗口也一起建出来。按用户选择：单击仅在「双击动作 = 无操作」时立即执行；双击有动作时保留双击优先与等待。冷启动改为只建需要的窗口。
- **窗口重开慢的根因**：设计上「关窗即退」会释放 WebView2，双击托盘需要重新拉起界面进程。用户明确选择**保持关窗即退、只提速冷启动**，不改为常驻隐藏窗口（不增加常驻内存）。
- **隐藏卡片进程转主窗口**：`--hidden` 进程现在不建主窗口，若期间收到 `Show`，`ensure_main_window` 在主线程按需建主窗口，`main_ready` 等前端画好再显示；`peek_loaded` 兼作界面就绪报到，避免 `pending_peek` 永远卡住。
- **搜索框聚焦**：全局 `input:focus-visible` 会命中内部输入框；用 `.search:focus-within` 把描边挂到外层容器，再用更高特异性的 `.search input:focus-visible { outline: 0; }` 压掉内部框。

## 三、关键决策及理由

- **点击锚点用鼠标点击坐标**：用户口径是「点击的位置」而不是托盘图标矩形；`WM_LBUTTONUP` 当下用 `GetCursorPos` 取物理像素，经两条路径传递（界面在跑走 `ServerMessage::Peek.point`，没在跑走 `pending_peek`）。
- **保留双击优先**：双击有动作时不能提前执行单击，否则双击会先弹一次卡片；只在双击无动作时省掉等待。
- **保持低内存架构**：拒绝「关窗隐藏、界面常驻」；通过只建所需窗口降低冷启动成本，保留关窗即退与约 29 MB 主进程形态。
- **按需建窗口的线程约束**：Tauri 窗口创建统一经 `run_on_main_thread`，用 `AtomicBool`（`main_built` / `peek_built`）防重复；创建失败回滚标志，下次请求还能重试。
- **兼容旧消息**：`ServerMessage::Peek.point` 加 `#[serde(default)]`，旧 JSON 没有 `point` 时界面退回当前光标，不破坏协议回放测试。
- **沿用既有基础约定**：界面进程不碰配置文件、两条单向管道、先画后显、浮层复用主界面页面（详见 `PROJECT-DESIGN.md` 第十三至十六节）。

## 四、未完成待办、下一步、阻塞项

### 待办

1. **设备管理 UI**：改名已支持；新增设备 / 自动发现 / 删除恢复仍只能手改 `devices.json`（1.x 的 `discovery.py` 可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；界面预览靠 `scripts/fixtures/preview-state.json` 夹具。
3. **冷启动毫秒级计时**：2.7.3 冷启动提速已通过契约 / 单元测试与真机验收，但未做毫秒级前后对比记录，后续可补测。
4. **干净机安装 / 卸载验证**：2.7.2 的 hooks 改动与 2.7.3 安装包尚未在干净机真机跑完整安装 / 卸载 / 自动更新路径；下次发布前建议装一次确认：自己的 `PowerHub.lnk` 仍在、`电量中枢PowerHub.lnk`（桌面 + 开始菜单）正常更新、卸载只删自己那枚。
5. **代码签名**：未签名，SmartScreen 会提示未知发布者。
6. **手柄电量**：飞智不开放电量查询，软件侧不编数字。
7. 可能的后续：每设备独立阈值、诊断包导出、tag → CI 自动构建。

### 阻塞项

- **手动覆盖安装一次**：2.2.2 及更早版本自带安装版判定 bug，升级到 2.2.3 及之后必须手动覆盖安装（历史遗留，发布说明已写明）。
- **动态行为只能真机验**：无头 Edge 预览能看静态界面，托盘点击、浮层定位、拖动排序、刷新旋转这类必须真机跑。

## 五、环境与常用命令

- **跑测试**：`cd desktop` → `cargo test --workspace`（**361 项**）；`cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口；`--id <设备 id>` 单台。
- **启动**：右键仓库根 `1. 一键启动预览.ps1`，或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页；`--ui --page devices|settings [--hidden]` 是界面进程（由主进程拉起，正常不用手跑）。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 打包进 `dist/`：`电量中枢PowerHub-v<版本>-x64-setup.exe` 与 `…-x64-portable.zip`）；原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。便携 zip 里是 `powerhub.exe` + `README.txt`，脚本现场生成。
- **改前端后必须重新构建**：`build.rs` 逐个文件跟踪 `ui/dist`（只登记目录在 Windows 上不会触发重编）；资源是编译期嵌入的。
- **界面预览**：`pwsh -NoProfile -File scripts\preview-shot.ps1 -State scripts\fixtures\preview-state.json -Out .screenshots\home-2.7.3.png`（`-Theme dark`、`-Page settings`、`-Click "<选择器>"`、`-Drag "<id>,<dx>,<dy>"`、`-Hold`）。拖动要配 `-Width 920 -Height 640 -Scale 1`，否则滚动条把网格挤成单列；<10 KB 判白屏失败。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则（内置模板）；
  - `ph-core/src/config.rs`（三层合并、`set_display_name`、`STYLES`）、`prefs.rs`（默认值、`TRAY_ACTIONS`）；
  - `ph-hid/src/protocol.rs`（协议分发）、`usb_port.rs`、`xinput.rs`；
  - `ph-monitor/src/{model.rs,monitor.rs,presence.rs}`：状态词、在线 / 断连 / 休眠与 24h 历史、托盘可见性；
  - `ph-shell/src/{ipc.rs,tray.rs,host.rs,menu.rs,icon.rs,cursor.rs,autostart.rs}`：进程间通道（两条单向管道）、托盘图标、宿主窗口消息、Direct2D 菜单；`cursor.rs work_area_at(x, y)` 供卡片按锚点取显示器工作区；
  - `ph-app/src/{main.rs,ui.rs,commands.rs,remote.rs,shared.rs,worker.rs,settings.rs}`：主进程入口与托盘、界面进程（`ensure_main_window` / `ensure_peek_window` 按需建窗口）、命令转发、主进程侧命令落地、界面状态（`scan_seq`）、采集循环、设置模型；契约测试多数在 `main.rs`；
  - `ph-app/nsis/hooks.nsh`：安装包 hooks（安装段临时置 `$NoShortcutMode = 1` 让模板不建 `PowerHub.lnk`，直接用中文名创建桌面 / 开始菜单快捷方式；卸载核对目标再删），必须存 UTF-8 BOM；
  - `ph-app/ui/dist/{app.js,styles.css,index.html,theme.css,app-icon.png}`：搜索框 `.search:focus-within` 聚焦环与 `Ctrl+F` 占位。
- **本地私有（不入库）**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`。

### 推送 / 发布故障排查

- `rejected (fetch first)`：`git fetch origin main` + `git pull --no-rebase --no-edit origin main` 后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 六、文档检查记录（2026-12-17，2.7.3 收尾）

| 文档 | 处理 |
|---|---|
| `CHANGELOG.md` | 「未发布」并入 `[2.7.3] - 2026-12-17`（PATCH），分「修复」「性能」，补 2.7.3 链接 |
| `README.md` | 最新发布 / 下载表改 2.7.3；测试数 361；文档索引改「2.4.0 至 2.7.3 … 第八至十六节」；首页截图换为 2.7.3 示例图（1760×1240，118.4 KB，示例数据非真机）；章节顺序已符合 GitHub 主流写法，无需重排 |
| `progress.md` | 重写为 2.7.3 交接单：当前状态、本轮完成与口径、关键决策、待办与阻塞、命令与关键文件、文档检查、发布记录、体检与清理 |
| `PROJECT-DESIGN.md` | 第十六节改为「2.7.3（2026-12-17）」，补收尾说明 |
| `docs/RUST_2.0_ALIGNMENT.md` | 标题截至 2.7.3 并补 2.7.3 说明；测试数 357 → 361 |
| `docs/` 既有文件 | 已检查：历史发布说明 / 验收单 / ADR / 选型材料与 2.7.3 现状不冲突，全部相对链接可解析，无需修改；2.7.3 不另建发布说明文件 |
| `scripts/fixtures/preview-state.json` | 版本号三处改 2.7.3（README 截图同源） |
| `.workbuddy/memory/MEMORY.md` | 私有记忆同步到 2.7.3 发布状态（不入库） |

## 七、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.7.3 | 2026-12-17 | `v2.7.3` | PATCH：设备状态卡片按点击位置出现、双击为无操作时单击立即弹卡；界面冷启动只建所需窗口；设置搜索框聚焦框与 `Ctrl+F` 占位 |
| v2.7.2 | 2026-12-17 | `v2.7.2` | PATCH：安装与更新不再覆盖用户同名的 `PowerHub` 快捷方式；直接以中文名创建自己的快捷方式，卸载核对目标再删 |
| v2.7.1 | 2026-12-16 | `v2.7.1` | PATCH：刷新改名 + 旋转反馈、「正常 / 在线」改蓝、滑块统一标准、首页恢复默认保排序 |
| v2.7.0 | 2026-12-16 | `v2.7.0` | MINOR：界面与托盘分进程、浮层时序与 4 条验收修复、断连收起新增「立刻」、托盘动作改名并记住页面 |
| v2.6.1 | 2026-12-15 | `v2.6.1` | PATCH：版本号字体、浮层透明窗、托盘设置去小字、快捷方式与卸载项中文名、资产名带架构段与便携 zip |
| v2.6.0 | 2026-12-15 | `v2.6.0` | MINOR：托盘单击 / 双击动作与设备状态浮层、设备改名、卡片配色与弹窗修正 |

- 2.6.1 及更早的完整记录与发布日期见 [`CHANGELOG.md`](CHANGELOG.md)；各版本发布说明与验收单见 `docs/`。
- 最新线上 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.7.3>（非草稿、非预发布），tag 指向 `e550fa1`（收尾提交 `chore(release): 2.7.3`）。线上资产两件，与 `dist/` 本地包逐字节一致（GitHub 资产 digest 与本地 SHA-256 一致）：
  - `PowerHub-v2.7.3-x64-setup.exe`（1,262,401 字节，sha256 `246aa55dbe782e700efb849b1c8b403f6145a0dcdc304d9b131ee71e6aedbbe4`）
  - `PowerHub-v2.7.3-x64-portable.zip`（1,482,666 字节，sha256 `f2dc3c8b21c06efb9f4cb905ebc4344bdc7af3fb4f63109a785e4b3682227a82`）
- `dist/` 只留 2.7.3 两个包；2.7.2 的两个包已移入 `dist/历史版本/`（历史包共 41 个，全部保留）。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 八、仓库体检与清理

- `.gitignore` 覆盖 `AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/`，均未入库。
- 已跟踪文本扫描：无个人绝对路径、用户名、Token 或密钥；命中的 `C:\Users\Public\PowerHub\data` 是预览夹具里的示例路径。
- 已检查 README 首页图（`docs/images/powerhub-devices.png`）：2.7.3 示例数据渲染，无个人路径或账号信息。
- 单测与构建会在 `%TEMP%` 留下 `ph-*` 测试 / 调试残留与 `powerhub-portable-*`；`.screenshots\home-2.7.3.png` 是本次渲染 README 图的临时产物，清理候选只在对话中列给用户确认，确认后再删。
- 始终保留：`desktop/target/`（构建缓存）、`dist/` 当前版本与 `dist/历史版本/` 全部安装包、`.workbuddy/`、`data/`、`desktop/crates/ph-app/gen/`。
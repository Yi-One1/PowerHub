# 电量中枢 PowerHub · 会话交接单

> 更新：2026-12-16　版本：**v2.7.0**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.7.0 已通过验收（用户回复「没问题」）、352 项测试全过、clippy 零警告；本次收尾创建 tag 与 Release。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 历史版本要点见 [`CHANGELOG.md`](CHANGELOG.md)，逐版本发布说明与验收单见 `docs/`（2.7.0 起发布说明写在 GitHub Release）。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.7.0**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳 `v2.7.0` 由单测锁死 |
| 测试 | `cargo test --workspace` **352 项**（ph-app 132 / ph-core 45 / ph-hid 59 / ph-monitor 38 / ph-shell 78）；clippy 无警告 |
| 常驻形态 | 主进程（托盘 + 监测 + 落盘，无窗口，约 29 MB）+ 界面子进程（Tauri 窗口，关窗即退） |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；五节设置页；首页卡片可点开设备弹窗（可改名）、六点手柄拖动排序；24 小时电量曲线；自绘 Direct2D 托盘菜单；设备状态浮层（360×210 透明置顶小窗，只出卡片） |
| 产物 | `dist/电量中枢PowerHub-v2.7.0-x64-setup.exe`、`dist/电量中枢PowerHub-v2.7.0-x64-portable.zip`；旧版本在 `dist/历史版本/`（全部保留） |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、2.7.0 本轮完成

用户先提 5 条问题 / 需求（4 组），再做常驻内存优化（拆进程，G1–G4），最后按 4 条验收反馈整改。全部已本地提交。

| 提交 | 内容 |
|---|---|
| `06dc4a1` `81dbb47` `d153cf8` `c349263` | 标题栏 / 左栏英文名同色、关于页只读行同基线、断连收起改下拉并新增「立刻」、托盘左键动作改名、署名单一写法 |
| `3a9b342` | **G2** 托盘从 Tauri 搬到主进程：`ph-shell/src/tray.rs`（一设备一枚图标、explorer 重启重挂、气泡）、`host.rs` 托盘消息带图标 id、`shared.rs` 托盘 / 提示队列；界面侧删掉 Tauri 托盘与通知插件 |
| `494e23b` | **G3** 界面拆成独立进程：新增 `remote.rs` 与 `--ui` 入口，`ui.rs` 改成「连管道 + 轮询状态 + 关窗即退」，`commands.rs` 全部改成转发；状态按需重建、慢命令另开线程 |
| `6db7b51` | **G4** 生命周期：界面被叫到前面（显示 + 取消最小化 + 置前，再切页）、界面没开时的「查看设备状态」改成待补弹卡片、一条管道只服务一个界面（后连的顶掉先连的） |
| `77e0bc9` | 4 条验收问题整改 + **管道死锁**修复：窗口 / 卡片先画后显、页面记忆、内容一步替换；`ipc.rs` 拆成两条单向管道、去掉写后 `flush`、修正 `ERROR_PIPE_CONNECTED` 判断 |
| `dbcf07b` | 就绪回执改成「浏览器画完这一帧再发」（两次 `requestAnimationFrame`），去掉开窗时那一帧空白 |

### 本轮的根因与修法（值得记住的两条）

- **界面卡死 / 窗口不出现 / 托盘没反应**：一条同步命名管道同时当读写两条道。Windows 对同步句柄的同一个文件对象一次只挂一个 I/O —— 界面读线程常驻阻塞在 `ReadFile` 上，它的 `WriteFile`（哪怕用 `try_clone` 的副本）就一直排队；主进程读线程的回复也写不出去，最后主进程主线程卡在 `Server::send` 上，连托盘菜单都弹不出来。改成两条单向管道（下行 `\\.\pipe\PowerHub.UI`、上行同名加 `.up`）后正常。**排查方法**：临时探针把每次「等写锁 / 拿到写锁 / write_all 完成 / flush 完成」写进独立文件 + 一个两进程最小复现，比读代码快。
- **开窗闪白 / 卡片先显示旧设备**：窗口先建成隐藏的，但前端只写完 DOM 就回执「就绪」，浏览器还没把这一帧交给系统，窗口会先空一两帧（背后是什么就透出什么）。改成等两帧再回执，配合窗口底色跟着主题走。

## 三、关键决策及理由

- **拆进程而不是砍功能**：常驻约 440 MB，大头是 WebView2。主进程只留托盘与监测（约 29 MB），界面独立成同一个 exe 的 `--ui` 子进程，关窗即退、网页内核整块释放；不新增第二个 exe，也不改「关闭窗口时」两档语义。
- **界面进程不碰配置文件**：界面全走主进程，退出时不可能留下写了一半的偏好；页面记忆只在主进程内存里（界面进程会整个退出，不能只存在窗口里）。
- **两条单向管道**：见上一节。写后不 `flush`（`FlushFileBuffers` 会等对端读走，是第二条会卡死的路）。
- **先画后显**：宁可晚 100ms 出现，也不露白底 / 上一台设备的旧内容；另有 8 秒兜底强制显示，避免留下看不见的进程。
- **单击延迟是区分双击的必然代价**：托盘只有一个左键，第二次点击把待执行的单击作废、双击立即执行；单击因此最多等一个 `GetDoubleClickTime()`（钳 200~1000ms，默认约 0.5 秒）。用户已确认接受。
- **颜色策略只跟「能不能用」有关**：充电 / 低电只改状态文字与圆点，停用与断连才走灰，保住设备的身份色。
- **默认值来自设备清单，不来自偏好文件**：偏好只存用户改过的值，少一层「旧默认值冒充默认」的状态。
- **浮层复用主界面同一份页面**：用 `__POWERHUB_PEEK__` 开关切成只画一张卡，避免另养一套 HTML / CSS。

## 四、未完成待办、下一步、阻塞项

### 待办

1. **设备管理 UI**：改名已支持；新增设备 / 自动发现 / 删除恢复仍只能手改 `devices.json`（1.x 的 `discovery.py` 可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；界面预览靠 `scripts/fixtures/preview-state.json` 夹具。
3. **干净机安装 / 卸载验证**：只验证过 NSIS 构建与 VERSIONINFO，未在干净系统跑完整流程（快捷方式改名、卸载清中文名需装一次包确认）。
4. **代码签名**：未签名，SmartScreen 会提示未知发布者。
5. **手柄电量**：飞智不开放电量查询，软件侧不编数字。
6. **首页「恢复默认设置」是否也保顺序**：目前设备弹窗内的「恢复默认」不动顺序，首页那颗仍会清 `device_order`，等用户表态。
7. **`.workbuddy/memory/MEMORY.md` 文档漂移**：仍是旧版本 / 旧测试数 / 旧设置节名，等用户准许再改。
8. 可能的后续：每设备独立阈值、诊断包导出、tag → CI 自动构建。

### 阻塞项

- **手动覆盖安装一次**：2.2.2 及更早版本自带安装版判定 bug，升级到 2.2.3 及之后必须手动覆盖安装（历史遗留，发布说明已写明）。
- **动态行为只能真机验**：无头 Edge 预览能看静态界面，托盘点击、浮层失焦、拖动排序、闪白这类必须真机跑。

## 五、环境与常用命令

- **跑测试**：`cd desktop` → `cargo test --workspace`（**352 项**）；`cargo clippy --workspace --all-targets -- -D warnings`。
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
  - `ph-app/src/{main.rs,ui.rs,commands.rs,remote.rs,shared.rs,worker.rs,settings.rs}`：主进程入口与托盘、界面进程、命令转发、主进程侧命令落地、界面状态、采集循环、设置模型；契约测试多数在 `main.rs`；
  - `ph-app/nsis/hooks.nsh`：安装包 hooks（快捷方式中文名），必须存 UTF-8 BOM；
  - `ph-app/ui/dist/{app.js,styles.css,index.html,theme.css,app-icon.png}`。
- **本地私有（不入库）**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`。

### 推送 / 发布故障排查

- `rejected (fetch first)`：`git fetch origin main` + `git pull --no-rebase --no-edit origin main` 后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 六、本轮的核对方式（可复用）

- **窗口与托盘**：用 Win32 `EnumWindows` 按进程列出窗口（类名 / 标题 / 可见性 / 矩形），`PostMessage(hwnd, WM_APP+2, uid, WM_LBUTTONUP|WM_RBUTTONUP)` 模拟托盘点击；不用截图就能确认「主窗口出现、菜单弹出、单击只弹卡片、双击打开窗口」。
- **闪白 / 页面记忆 / 卡片切换**：截图授权到验收结束期间，对目标区域连拍 20~60 帧，逐帧算窗内近白像素占比，再抽样看可疑帧；页面记忆用「点设置 → 关窗 → 双击托盘」看首帧。
- **判读陷阱**：`IsWindowVisible` 与像素抓取之间有几毫秒差，抓到的可能是窗口出现前的背景；判断「是不是我们的白帧」要看窗口矩形内的占比，必要时看帧图确认。

## 七、文档检查记录（2026-12-16，2.7.0 收尾）

| 文档 | 处理 |
|---|---|
| `CHANGELOG.md` | 「未发布」并入 `[2.7.0] - 2026-12-16`（MINOR），补拆进程、浮层时序、4 条验收修复，新增 2.7.0 链接 |
| `README.md` | 最新发布 / 下载表改 2.7.0；测试数 352；功能段补「省内存」；文档索引改「2.7.0 起发布说明写在 Release」；删掉「白屏是环境问题」的过期说法 |
| `progress.md` | 重写为 2.7.0 交接单：当前状态、本轮完成与根因、关键决策、待办与阻塞、命令与关键文件、核对方式、发布记录 |
| `PROJECT-DESIGN.md` | 第十三节改为「2.7.0（2026-12-16）」，补进程模型、两条单向管道、状态同步、先画后显、页面记忆、界面没开时弹卡片六条口径 |
| `docs/` 既有文件 | 已检查：历史发布说明 / 验收单 / ADR / 选型材料与 2.7.0 现状不冲突，无需修改；2.7.0 不另建发布说明文件 |
| `scripts/fixtures/preview-state.json` | 版本号改 2.7.0 |

## 八、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.7.0 | 2026-12-16 | `v2.7.0` | MINOR：界面与托盘分进程、浮层时序与 4 条验收修复、断连收起新增「立刻」、托盘动作改名并记住页面 |
| v2.6.1 | 2026-12-15 | `v2.6.1` | PATCH：版本号字体、浮层透明窗、托盘设置去小字、快捷方式与卸载项中文名、资产名带架构段与便携 zip |
| v2.6.0 | 2026-12-15 | `v2.6.0` | MINOR：托盘单击 / 双击动作与设备状态浮层、设备改名、卡片配色与弹窗修正 |

- 2.6.1 及更早的完整记录与发布日期见 [`CHANGELOG.md`](CHANGELOG.md)；各版本发布说明与验收单见 `docs/`。
- 最新线上 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.7.0>（非草稿、非预发布），tag 指向 `4248f84`。线上资产两件，与 `dist/` 本地包逐字节一致：
  - `PowerHub-v2.7.0-x64-setup.exe`（1,260,200 字节，sha256 `d96725f485e28113e5262beb74454e35a713ce3419d538c52a392b52ce1ca063`）
  - `PowerHub-v2.7.0-x64-portable.zip`（1,480,971 字节，sha256 `758b029db69402881a8f329887f03bf76279969c7ede6bb3486205777a49aa4c`）
- `dist/` 只留 2.7.0 两个包；2.6.1 的三个包已移入 `dist/历史版本/`（历史包共 35 个，全部保留）。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 九、仓库体检与清理

- `.gitignore` 覆盖 `AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/`，均未入库。
- 已跟踪文本扫描：无个人绝对路径、用户名、Token 或密钥；命中的 `C:\Users\Public\PowerHub\data` 是预览夹具里的示例路径。
- 临时探针已全部删除：`ipc.rs` 的 `set_trace` / `trace` / `trace_pipe_info`、`ui.rs` 的调用时序探针、`data/ipc-trace.log`。
- `ui/dist` 只剩 `app-icon.png` / `app.js` / `index.html` / `styles.css` / `theme.css`。
- 单测会在 `%TEMP%` 留下 `ph-config-rename-*` 目录与 `ph-remote-file-*` 文件（测试夹具，跑一次多一份）；不影响仓库，需要时可整体清空。
- 清理候选见本轮对话末尾清单（等用户确认）；`desktop/target/`、`dist/` 当前版本与 `dist/历史版本/` 全部安装包一律保留。

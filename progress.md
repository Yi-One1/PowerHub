# 电量中枢 PowerHub · 会话交接单

> 更新：2026-12-28　版本：**v2.8.1**（线上已发布；源码含 1 项验收后修复，待用户验收）　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.8.1 线上版本已发布；用户反馈安装到中文目录后通知不显示设备类型图标，源码已修复并通过 378 项测试、clippy 零警告，待用户验收；验收通过后再按安排收尾（未升版本、未重新打包 / 发布）。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 历史版本要点见 [`CHANGELOG.md`](CHANGELOG.md)，逐版本发布说明与验收单见 `docs/`（2.7.0 起发布说明写在 GitHub Release）。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.8.1**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳 `v2.8.1` 由单测锁死 |
| 测试 | `cargo test --workspace` **378 项**（ph-app 149 / ph-core 46 / ph-hid 59 / ph-monitor 39 / ph-shell 85）；clippy 无警告 |
| 常驻形态 | 主进程（托盘 + 监测 + 落盘，无窗口，约 29 MB）+ 界面子进程（Tauri 窗口，关窗即退）；界面冷启动只建当前角色需要的窗口，另一个按需创建 |
| 界面与通知 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；五节设置页，搜索框聚焦描边包住整个搜索框、占位只留 `Ctrl+F`；关于页只读行最小高 44px，「仓库与许可」含 GitHub仓库（地址 + 右端「打开仓库」按钮）、问题反馈（Issues 地址 + 右端「问题反馈」按钮）、许可；首页卡片可点开设备弹窗（可改名）、六点手柄拖动排序；页头「刷新」带旋转反馈；「正常」「在线」固定系统蓝；滑块按三项目统一标准；24 小时电量曲线；自绘 Direct2D 托盘菜单；设备状态浮层（360×210 透明置顶小窗，按点击锚点定位，双击设为无操作时单击立即弹出）；界面可见名统一为无空格「电量中枢PowerHub」；系统通知为 WinRT Toast（归属区蓝色软件图标 + 中文名，内容左侧 48×48 白底黑线设备类型图标，多台设备低电量各自一条） |
| 产物 | `dist/电量中枢PowerHub-v2.8.1-x64-setup.exe`、`dist/电量中枢PowerHub-v2.8.1-x64-portable.zip`；历史包在 `dist/历史版本/`（共 45 个文件，全部保留） |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、2.8.1 本轮完成

用户最初提出 2 项：① 系统通知弹窗图标不是软件图标，检查软件是否还有图标用错的地方并全部修复；② 设备电量低于提醒电量后是否会反复弹窗。用户确认：通知内容左侧使用设备类型图标；低电量会重复提醒（同设备 30 分钟冷却）。随后两轮验收分别提出：归属区左上角显示错误图标 / 英文名 `PowerHub`、多设备同时低电量疑似只有 1 条提示；内容左侧设备图标锯齿明显、不同设备大小不一致、要求全部改白底黑线。全部修复后用户回复「没问题」，随后完成 2.8.1 收尾与发布。2.8.1 发布后用户又反馈：更新到 2.8.1 后系统通知不显示设备类型图标，见下方「2.8.1 发布后验收修复」。

| 提交 | 分组 | 内容 |
|---|---|---|
| `5b66a66` | 图标排查（初版） | `tauri.conf.json` 的 NSIS 配置补 `uninstallerIcon: "icons/icon.ico"`，卸载程序改用软件图标（保留）；旧托盘通知气泡临时改用软件图标（本组被后续 WinRT Toast 取代） |
| `a0a78be` | 低电量提醒文案 | 设置页「低电量气泡提醒」说明改为「低于或等于阈值时，同设备每 30 分钟提醒一次」，与原有 30 分钟冷却逻辑一致；新增测试 `low_battery_reminder_copy_matches_thirty_minute_repeat`；README 同步 |
| `47b7f28` | 显示名统一 | `ph-core` 增加 `APP_DISPLAY_NAME = "电量中枢PowerHub"`、`APP_USER_MODEL_ID = "cn.yi-one1.powerhub"`；标题栏 / 侧栏 / 退出确认 / 隐藏浮层窗标题等可见名称去掉空格；自启项值名改为「电量中枢PowerHub」，启动时迁移旧值 `PowerHub` / `PeripheralBattery` 并保留原命令行；卸载 hooks 清理中文值 |
| `84cd2ba` | WinRT Toast 与多设备逐条 | 新增 `ph-shell/src/toast.rs`：用 WinRT Toast 替代 `Shell_NotifyIcon` 气泡，启动时写入 `HKCU\Software\Classes\AppUserModelId\cn.yi-one1.powerhub` 的 `DisplayName` 与 `IconUri`；`notify.rs` 多设备同时低电量按设备清单顺序各产出一条提醒并补测试；`PendingNotice` 与通知 sink 携带 `device_type`；多台设备逐条 `Show`；旧托盘气泡路径移除；便携版正常退出注销通知身份，安装版卸载 hooks 清理 AUMID 与通知设置键；`1. 一键启动预览.ps1` 控制台提示同步中文名 |
| `c01b253` | 设备图标验收整改 | `toast.rs` 设备类型图标改为按 Windows Toast 的 48×48 显示尺寸直接绘制；统一 24 格画布、2 格（4px）线宽、白底黑线 + 浅灰描边，不再使用设备配色；统一四类图标与兜底图标视觉尺寸；缓存固定为 `notify-icons\{mouse,keyboard,headset,gamepad,generic}.png`，内容变化时自动重写；`shared.rs` / `worker.rs` 去掉设备颜色参数；测试锁住白底黑线、尺寸范围、抗锯齿像素与缓存复用 |
| 收尾提交 `chore(release): 2.8.1` | 发布 2.8.1 | SemVer 升 PATCH 2.8.0 → 2.8.1（`desktop/Cargo.toml`、`Cargo.lock` 5 个 crate、`tauri.conf.json`、`ui/dist/index.html` 两处、`main.rs` `--version` 注释、`ph-shell/src/ipc.rs` 两处测试夹具、`scripts/fixtures/preview-state.json` 三处）；`CHANGELOG.md`「未发布」并入 `[2.8.1] - 2026-12-28` 并补链接；`PROJECT-DESIGN.md` 补第十八节；README 最新发布 / 下载表 / 文档索引 / 首页截图（2.8.1 示例图，1760×1240，121,501 字节，示例数据）更新；`docs/RUST_2.0_ALIGNMENT.md` 标题与测试数更新为 2.8.1 / 378；`progress.md` 重写为 2.8.1 交接单；`dist/` 只留 2.8.1 两个包，官方 v2.8.0 两个包归档进 `dist/历史版本/`（共 45 个文件） |

### 2.8.1 发布后验收修复（未发布，待用户验收）

| 项 | 内容 |
|---|---|
| 问题 | 更新到 2.8.1 后系统通知不显示设备类型图标（安装目录含中文 `电量中枢PowerHub`） |
| 根因 | 对比通知数据库记录确认：开发仓库（纯 ASCII 路径 `G:/.../mouse.png`）的图标地址正常显示；安装版把中文路径编码成 `file:///D:/10_Apps/Installed/%E7%94%B5.../mouse.png`，Windows Toast 按原始本地路径加载图片、不先解码 `%XX`，所以找不到文件。图标 PNG 与仓库一致，通知本身已成功送达，问题只在本地图标地址编码 |
| 修复 | `ph-shell/src/toast.rs` 的 `file_uri` 只把 `\` 转成正斜杠并加 `file:///`，保留中文、空格原样，XML 特殊字符仍由 `xml_escape` 处理；测试改为 `toast_xml_keeps_local_icon_path_for_windows_loader`，锁定中文路径原样且能被 WinRT 创建通知 |
| 验证 | `cargo test --workspace` 378 项通过；`cargo clippy --workspace --all-targets -- -D warnings` 零警告；真机显示待用户按验收步骤确认 |

### 本轮关键口径

- **低电量是否反复弹**：会重复。电量低于或等于阈值期间，同设备每 30 分钟提醒一次；全屏时暂停，退出全屏后补发。本轮只把设置页说明与 README 改成与实际行为一致，提醒逻辑不变。
- **归属区图标 / 名称根因**：旧 `Shell_NotifyIcon` 气泡挂在第一枚托盘图标上，左上角归属区图标跟着设备图标走，名称取 exe 文件描述里的英文 `PowerHub`。改用 WinRT Toast 并注册 AUMID 的 `DisplayName` / `IconUri` 后，归属区固定显示蓝色软件图标与中文名「电量中枢PowerHub」；便携版正常退出、安装版卸载时清理。
- **设备类型图标**：Windows Toast 的 `appLogoOverride` 在 100% 缩放下按 48×48 显示，旧版 256×256 被系统降采样后抗锯齿边缘丢失，出现锯齿；旧几何中四类图标主体差异也大。现在直接按 48×48 原生像素绘制，统一 24 格画布与 2 格（4px）线宽，白底黑线加浅灰描边，视觉尺寸统一（鼠标 24×34、键盘 34×24、耳机 34×30、手柄 36×24、兜底显示器 34×32）。
- **多设备同时低电量**：应用层原本每台设备各生成一条，日志里同一轮两台设备各发一条（仅差约 2 ms）；根因是旧托盘气泡连续发送时系统只保留一条。改用 WinRT Toast 后每台单独一条，按设备清单顺序进入通知中心；测试 `simultaneous_low_battery_devices_each_get_a_notice_in_registry_order` 锁定。
- **显示名统一**：用户可见名称统一为无空格「电量中枢PowerHub」；exe 文件名、安装目录、卸载注册表键与更新器匹配名保留 `PowerHub`，避免破坏升级 / 卸载识别。旧自启项值名迁移时保留原命令行，不丢参数。
- **SemVer 判定**：全部为向下兼容修复，无配置 / 数据格式变化，属 PATCH（2.8.0 → 2.8.1）。
- **验收方式**：用户真机验三轮（归属区软件图标与中文名、内容左侧白底黑线设备类型图标清晰且大小一致、多设备低电量各自一条）；单元 / 契约测试锁住 XML、AUMID、图标像素、多设备排序、显示名与自启迁移。

## 三、关键决策及理由

- **WinRT Toast 替代 `Shell_NotifyIcon` 气泡**：归属区身份可独立于托盘图标指定图标与中文名，且多条通知会各自进入通知中心而不是互相覆盖；代价是运行时写 AUMID 注册表键，已在便携版正常退出与安装版卸载钩子清理。
- **设备类型图标直绘 48px、白底黑线**：按系统实际显示尺寸绘制避免降采样锯齿；统一画布 / 线宽 / 主体尺寸保证不同设备图标观感一致；白底黑线对比清楚，浅灰描边避免白底与浅色通知卡片融在一起；不再用设备配色，通知图标语义只表达设备类型。
- **可见显示名与内部标识分离**：界面向用户统一「电量中枢PowerHub」无空格，内部 exe / 安装目录 / 卸载键 / 更新器资产匹配仍用 `PowerHub`，兼顾中文展示与升级 / 卸载兼容。
- **保留原低电量重复提醒逻辑**：用户确认会重复弹，只修正文案与文档，不改业务逻辑，降低回归风险。
- **自启项迁移保留命令行**：旧值名 `PowerHub` / `PeripheralBattery` 迁移到中文值名时沿用原命令行，避免丢失 `--autostart` 等参数；卸载同时清理中文值。
- **版本号继续单一来源**：`desktop/Cargo.toml` workspace `version`，其余 7 处由单测锁死；发布前按 SemVer 2.0.0 判定 PATCH。
- **沿用既有基础约定**：界面进程不碰配置文件、`ui.link().invoke(...)` 落盘、两条单向管道、先画后显、浮层复用主界面页面（详见 `PROJECT-DESIGN.md` 第十三至十八节）。

## 四、未完成待办、下一步、阻塞项

### 待办

1. **设备管理 UI**：改名已支持；新增设备 / 自动发现 / 删除恢复仍只能手改 `devices.json`（1.x 的 `discovery.py` 可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；界面预览靠 `scripts/fixtures/preview-state.json` 夹具。
3. **冷启动毫秒级计时**：2.7.3 冷启动提速已通过契约 / 单元测试与真机验收，但未做毫秒级前后对比记录，后续可补测。
4. **干净机安装 / 卸载验证**：2.7.2 的 hooks、2.8.1 的通知 AUMID / 通知设置键 / 中文自启值清理与卸载程序图标尚未在干净机真机跑完整安装 / 卸载 / 自动更新路径；下次发布前建议装一次确认：自己的 `PowerHub.lnk` 仍在、`电量中枢PowerHub.lnk`（桌面 + 开始菜单）正常更新、卸载只删自己那枚、卸载后无 AUMID / 通知设置 / 中文自启残余、卸载程序图标为软件图标。
5. **代码签名**：未签名，SmartScreen 会提示未知发布者。
6. **手柄电量**：飞智不开放电量查询，软件侧不编数字。
7. 可能的后续：每设备独立阈值、诊断包导出、tag → CI 自动构建。
8. **高 DPI 通知观感**：2.8.1 通知图标与归属区在用户当前显示缩放下验收通过；高 DPI 缩放下系统会按比例缩放 48px 提示图，后续可在不同缩放下补看（非阻塞）。

### 阻塞项

- **手动覆盖安装一次**：2.2.2 及更早版本自带安装版判定 bug，升级到 2.2.3 及之后必须手动覆盖安装（历史遗留，发布说明已写明）。
- **动态行为只能真机验**：无头 Edge 预览能看静态界面，托盘点击、浮层定位、拖动排序、刷新旋转、按钮真实唤起浏览器、系统通知弹出这类必须真机跑。

## 五、环境与常用命令

- **跑测试**：`cd desktop` → `cargo test --workspace`（**378 项**）；`cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口；`--id <设备 id>` 单台。
- **启动**：右键仓库根 `1. 一键启动预览.ps1`，或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页；`--ui --page devices|settings [--hidden]` 是界面进程（由主进程拉起，正常不用手跑）。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 打包进 `dist/`：`电量中枢PowerHub-v<版本>-x64-setup.exe` 与 `…-x64-portable.zip`）；原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。便携 zip 里是 `powerhub.exe` + `README.txt`，脚本现场生成。
- **改前端后必须重新构建**：`build.rs` 逐个文件跟踪 `ui/dist`（只登记目录在 Windows 上不会触发重编）；资源是编译期嵌入的。
- **界面预览**：`pwsh -NoProfile -File scripts\preview-shot.ps1 -State scripts\fixtures\preview-state.json -Out .screenshots\home.png`（`-Theme dark`、`-Page settings`、`-Click "<选择器>"`、`-Drag "<id>,<dx>,<dy>"`、`-Hold`）。拖动要配 `-Width 920 -Height 640 -Scale 1`，否则滚动条把网格挤成单列；<10 KB 判白屏失败。截关于页：`-Page settings -Click '#section-nav .nav-item[data-section="about"]'`。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则（内置模板）；
  - `ph-core/src/{lib.rs,config.rs,prefs.rs}`：`APP_DISPLAY_NAME` / `APP_USER_MODEL_ID` / `REPO_URL` / `ISSUES_URL` 常量、三层合并、`set_display_name`、`STYLES`、默认值与 `TRAY_ACTIONS`；
  - `ph-hid/src/{protocol.rs,usb_port.rs,xinput.rs}`：协议分发、USB 端口、XInput；
  - `ph-monitor/src/{model.rs,monitor.rs,presence.rs,notify.rs}`：状态词、在线 / 断连 / 休眠与 24h 历史、托盘可见性、多设备低电量提醒排序与 30 分钟冷却；
  - `ph-shell/src/{toast.rs,ipc.rs,tray.rs,host.rs,menu.rs,icon.rs,cursor.rs,autostart.rs}`：WinRT Toast / AUMID 注册与设备图标（缓存 `<数据目录>\notify-icons\{kind}.png`）、进程间通道、托盘图标、宿主窗口消息、Direct2D 菜单、显示器工作区、自启项迁移（中文值名，旧名保留命令行）；
  - `ph-app/src/{main.rs,ui.rs,commands.rs,remote.rs,shared.rs,worker.rs,settings.rs,update.rs}`：主进程入口与托盘、界面进程与按需建窗口、命令转发、主进程侧命令落地、界面状态、采集循环、设置模型、更新器；契约测试多数在 `main.rs`；
  - `ph-app/ui/dist/{app.js,styles.css,index.html,theme.css,app-icon.png}`：关于页样式与入口、设置搜索框聚焦环与 `Ctrl+F` 占位、可见名「电量中枢PowerHub」；
  - `ph-app/nsis/hooks.nsh`：安装包 hooks（必须存 UTF-8 BOM；卸载清理快捷方式、中文自启值、AUMID 键与通知设置键）；
  - `scripts/fixtures/preview-state.json`：无头预览夹具（示例数据，非真机读数），与 `settings::model_default()` 关于页结构与 2.8.1 版本号保持同步。
- **本地私有（不入库）**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/`。

### 推送 / 发布故障排查

- `rejected (fetch first)`：`git fetch origin main` + `git pull --no-rebase --no-edit origin main` 后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 六、文档检查记录（2026-12-28，2.8.1 收尾）

| 文档 | 处理 |
|---|---|
| `CHANGELOG.md` | 「未发布」并入 `[2.8.1] - 2026-12-28`（PATCH），补 2.8.1 链接；补全便携版退出清理、图标绘制尺寸、预览脚本中文名等口径 |
| `README.md` | 最新发布 v2.8.1（2026-12-28）、下载表文件名 v2.8.1、文档索引改「2.4.0 至 2.8.1 … 第八至十八节」；测试数仍为 378；首页截图用 2.8.1 示例夹具重渲染（1760×1240，121,501 字节，无个人路径 / 账号）；章节顺序已符合 GitHub 主流写法，无需重排 |
| `progress.md` | 重写为 2.8.1 交接单：当前状态、本轮完成与口径、关键决策、待办与阻塞、命令与关键文件、文档检查、发布记录、体检与清理 |
| `PROJECT-DESIGN.md` | 补第十八节「2.8.1（2026-12-28）」：WinRT Toast / AUMID、48px 白底黑线设备图标、多设备低电量、显示名统一、卸载与脚本 |
| `docs/RUST_2.0_ALIGNMENT.md` | 标题截至 2.8.1 并补 2.8.1 说明；低电量提醒行改 2.8.1；测试数 366 → 378 |
| `docs/` 既有文件 | 已检查：历史发布说明 / 验收单 / ADR / 选型材料与 2.8.1 现状不冲突，全部相对链接可解析，无需修改；2.8.1 不另建发布说明文件 |
| `scripts/fixtures/preview-state.json` | 版本号三处改 2.8.1（README 截图同源） |
| `.workbuddy/memory/MEMORY.md` | 私有记忆同步到 2.8.1 发布状态（不入库） |

## 七、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.8.1 | 2026-12-28 | `v2.8.1` | PATCH：系统通知改 WinRT Toast（归属区软件图标与「电量中枢PowerHub」、内容左侧 48px 白底黑线设备类型图标、多设备低电量逐条）；卸载程序图标、低电量提醒说明文案、可见显示名统一与旧自启项迁移 |
| v2.8.0 | 2026-12-21 | `v2.8.0` | MINOR：关于页只读行高收到 44px；「仓库与许可」仓库改名 GitHub仓库并加「打开仓库」按钮，新增「问题反馈」行（显示 Issues 地址 + 同名按钮） |
| v2.7.3 | 2026-12-17 | `v2.7.3` | PATCH：设备状态卡片按点击位置出现、双击为无操作时单击立即弹卡；界面冷启动只建所需窗口；设置搜索框聚焦框与 `Ctrl+F` 占位 |
| v2.7.2 | 2026-12-17 | `v2.7.2` | PATCH：安装与更新不再覆盖用户同名的 `PowerHub` 快捷方式；直接以中文名创建自己的快捷方式，卸载核对目标再删 |
| v2.7.1 | 2026-12-16 | `v2.7.1` | PATCH：刷新改名 + 旋转反馈、「正常 / 在线」改蓝、滑块统一标准、首页恢复默认保排序 |
| v2.7.0 | 2026-12-16 | `v2.7.0` | MINOR：界面与托盘分进程、浮层时序与 4 条验收修复、断连收起新增「立刻」、托盘动作改名并记住页面 |
| v2.6.1 | 2026-12-15 | `v2.6.1` | PATCH：版本号字体、浮层透明窗、托盘设置去小字、快捷方式与卸载项中文名、资产名带架构段与便携 zip |
| v2.6.0 | 2026-12-15 | `v2.6.0` | MINOR：托盘单击 / 双击动作与设备状态浮层、设备改名、卡片配色与弹窗修正 |

- 2.6.1 及更早的完整记录与发布日期见 [`CHANGELOG.md`](CHANGELOG.md)；各版本发布说明与验收单见 `docs/`。
- 最新线上 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.8.1>（非草稿、非预发布），tag 指向 `9b16523`（发布提交 `chore(release): 2.8.1`）。线上资产两件，与 `dist/` 本地包逐字节一致（GitHub 资产 digest 与本地 SHA-256 一致）：
  - `PowerHub-v2.8.1-x64-setup.exe`（1,308,065 字节，sha256 `a52e62f9a9ac17bdbffec9fafb7bcaf385c14e40742ddb58ad55dd0ee5ef4ef6`）
  - `PowerHub-v2.8.1-x64-portable.zip`（1,548,882 字节，sha256 `d03c5a1c8fd16ed95c15b57ccfe61c2540ed334b1a26659270eb6c05adc16735`）
- `dist/` 只留 2.8.1 两个包；官方 v2.8.0 两个包已归档进 `dist/历史版本/`（共 45 个文件，全部保留；官方 v2.8.0 哈希与 2.8.0 发布记录一致）。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 八、仓库体检与清理

- `.gitignore` 覆盖 `AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/`，均未入库（`git ls-files` 共 129 个文件，无上述路径、无 `__preview.html` / `__state.js`）。
- 已跟踪文本扫描：无个人绝对路径、用户名、Token 或密钥；命中的 `C:\Users\Public\PowerHub\data` 是预览夹具里的示例路径，`GDI_TOKEN` 是菜单代码变量名。
- 已检查 README 首页图（`docs/images/powerhub-devices.png`）：2.8.1 示例数据渲染，无个人路径或账号信息。
- `%TEMP%` 下 `ph-*`、`powerhub-portable-*`、`powerhub-preview-*`、`ph-measure-*` 与 `.screenshots\` 里的临时预览 / 排查文件是清理候选，只在对话中列清单给用户确认，确认后再删。
- 始终保留：`desktop/target/`（构建缓存）、`dist/` 当前版本与 `dist/历史版本/` 全部安装包、`.workbuddy/`、`data/`、`desktop/crates/ph-app/gen/`。
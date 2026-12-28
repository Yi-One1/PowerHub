# 电量中枢 PowerHub · 会话交接单

> 更新：2026-12-28　版本：**v2.8.2**（2026-12-28 收尾发布）　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.8.2 已完成修复、真机验收与收尾；378 项测试全过、clippy 零警告；发布记录与资产 digest 见第七节。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 历史版本要点见 [`CHANGELOG.md`](CHANGELOG.md)，逐版本发布说明与验收单见 `docs/`（2.7.0 起发布说明写在 GitHub Release）。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.8.2**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳 `v2.8.2` 由单测锁死 |
| 测试 | `cargo test --workspace` **378 项**（ph-app 149 / ph-core 46 / ph-hid 59 / ph-monitor 39 / ph-shell 85）；clippy 无警告 |
| 常驻形态 | 主进程（托盘 + 监测 + 落盘，无窗口，约 29 MB）+ 界面子进程（Tauri 窗口，关窗即退）；界面冷启动只建当前角色需要的窗口，另一个按需创建 |
| 界面与通知 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；五节设置页，搜索框聚焦描边包住整个搜索框、占位只留 `Ctrl+F`；关于页只读行最小高 44px，「仓库与许可」含 GitHub仓库（地址 + 右端「打开仓库」按钮）、问题反馈（Issues 地址 + 右端「问题反馈」按钮）、许可；首页卡片可点开设备弹窗（可改名）、六点手柄拖动排序；页头「刷新」带旋转反馈；「正常」「在线」固定系统蓝；滑块按三项目统一标准；24 小时电量曲线；自绘 Direct2D 托盘菜单；设备状态浮层（360×210 透明置顶小窗，按点击锚点定位，双击设为无操作时单击立即弹出）；界面可见名统一为无空格「电量中枢PowerHub」；系统通知为 WinRT Toast（左上角归属区蓝色软件图标 + 中文名，内容左侧 48×48 白底黑线设备类型图标，多台设备低电量各自一条；2.8.2 修复本地图标地址不再百分号编码，安装目录含中文时也正常显示） |
| 产物 | `dist/电量中枢PowerHub-v2.8.2-x64-setup.exe`、`dist/电量中枢PowerHub-v2.8.2-x64-portable.zip`；历史包在 `dist/历史版本/`（共 47 个文件，全部保留） |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、2.8.2 本轮完成

2.8.1 发布后用户反馈：电脑更新到 2.8.1 后系统弹窗通知不显示设备类型图标。用户先验收修复，再按 `G:\50_Dev\Projects\Active\收尾.md` 完成收尾与发布。2.8.2 只修这一处问题，配置 / 数据格式不变，SemVer 判定为 PATCH。

| 提交 | 内容 |
|---|---|
| `1d38582` | 修复中文安装目录下系统通知不显示设备类型图标：`ph-shell/src/toast.rs` 的 `file_uri` 不再对中文、空格做百分号编码，只把 `\` 转正斜杠、加 `file:///`，XML 特殊字符仍由 `xml_escape` 转义；测试改为 `toast_xml_keeps_local_icon_path_for_windows_loader`，锁住中文、空格原样保留且 WinRT 能解析 XML、创建通知对象；同步 CHANGELOG「未发布」、README 与 progress |
| 收尾提交 `chore(release): 2.8.2` | SemVer 升 PATCH 2.8.1 → 2.8.2（`desktop/Cargo.toml`、`Cargo.lock` 5 个 crate、`tauri.conf.json`、`ui/dist/index.html` 两处、`main.rs` `--version` 注释、`ph-shell/src/ipc.rs` 两处测试夹具、`scripts/fixtures/preview-state.json` 三处）；`CHANGELOG.md`「未发布」并入 `[2.8.2] - 2026-12-28` 并补链接；`PROJECT-DESIGN.md` 补第十九节；README 最新发布 / 下载表 / 文档索引 / 首页截图（2.8.2 示例图，1760×1240，121,646 字节，示例数据）更新；`docs/RUST_2.0_ALIGNMENT.md` 标题与测试数更新为 2.8.2 / 378；`progress.md` 重写为 2.8.2 交接单；`dist/` 只留 2.8.2 两个包，2.8.1 两个包归档进 `dist/历史版本/`（共 47 个文件） |

### 本轮关键口径

- **根因**：图标 PNG 与通知本身都正常，问题在 Toast XML 的本地图标地址。通知数据库记录对比确认：开发仓库（纯 ASCII 路径 `G:/.../mouse.png`）正常；安装版把中文路径编码成 `file:///D:/10_Apps/Installed/%E7%94%B5.../mouse.png`。Windows Toast 按原始本地路径加载图片、不先解码 `%XX`，于是把 `%E7...` 当成文件名的一部分，找不到文件，内容左侧图标为空。
- **修复点**：只改 `file_uri` 的地址拼接方式，保留原始 Unicode 路径；不改缓存文件名、48px 白底黑线图标绘制、AUMID 归属区注册或多设备逐条通知逻辑，也不把图标缓存搬到 AppData 等额外目录。
- **验收方式**：用户用带中文的已安装数据目录（`D:\10_Apps\Installed\电量中枢PowerHub\PowerHub\data`）通过 `POWERHUB_DATA_DIR` 启动调试版，确认鼠标 / 耳机两条低电量通知内容左侧设备类型图标正常显示后回复「没问题」。
- **测试与静态检查**：全量 `cargo test --workspace` 378 项全部通过；`cargo clippy --workspace --all-targets -- -D warnings` 零警告。

### 2.8.1 历史要点（详见 CHANGELOG 与第七节）

- 系统通知改用 WinRT Toast；归属区固定显示蓝色软件图标与「电量中枢PowerHub」；内容左侧按设备类型显示 48×48 白底黑线图标；多台设备同时低电量按设备清单顺序各一条通知；卸载程序使用软件图标；可见显示名统一为无空格「电量中枢PowerHub」，旧自启项值名保留原命令行迁移；便携版正常退出、安装版卸载清理 AUMID 与通知设置键。

## 三、关键决策及理由

- **通知图标本地地址保留原始路径**：Windows Toast 按原始路径读取本地图片，百分号编码会让中文、空格路径找不到文件；只做斜杠统一与 XML 转义即可同时兼容中文安装目录、空格与 XML 特殊字符，改动最小。
- **沿用 2.8.1 的 WinRT Toast 与 48px 白底黑线图标**：归属区身份独立、多设备通知不互相覆盖、按系统显示尺寸直绘避免降采样锯齿；2.8.2 不改变这些已验收的机制。
- **可见显示名与内部标识分离**：界面向用户统一「电量中枢PowerHub」无空格，内部 exe / 安装目录 / 卸载键 / 更新器资产匹配仍用 `PowerHub`，兼顾中文展示与升级 / 卸载兼容。
- **版本号继续单一来源**：`desktop/Cargo.toml` workspace `version`，其余位置由单测锁死；发布前按 SemVer 2.0.0 判定 PATCH。
- **沿用既有基础约定**：界面进程不碰配置文件、`ui.link().invoke(...)` 落盘、两条单向管道、先画后显、浮层复用主界面页面（详见 `PROJECT-DESIGN.md` 第十三至十九节）。

## 四、未完成待办、下一步、阻塞项

### 待办

1. **设备管理 UI**：改名已支持；新增设备 / 自动发现 / 删除恢复仍只能手改 `devices.json`（1.x 的 `discovery.py` 可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；界面预览靠 `scripts/fixtures/preview-state.json` 夹具。
3. **冷启动毫秒级计时**：2.7.3 冷启动提速已通过契约 / 单元测试与真机验收，但未做毫秒级前后对比记录，后续可补测。
4. **干净机安装 / 卸载验证**：2.7.2 的 hooks、2.8.1 的通知 AUMID / 通知设置键 / 中文自启值清理与卸载程序图标尚未在干净机真机跑完整安装 / 卸载 / 自动更新路径；下次发布前建议装一次确认：自己的 `PowerHub.lnk` 仍在、`电量中枢PowerHub.lnk`（桌面 + 开始菜单）正常更新、卸载只删自己那枚、卸载后无 AUMID / 通知设置 / 中文自启残余、卸载程序图标为软件图标。
5. **代码签名**：未签名，SmartScreen 会提示未知发布者。
6. **手柄电量**：飞智不开放电量查询，软件侧不编数字。
7. 可能的后续：每设备独立阈值、诊断包导出、tag → CI 自动构建。
8. **高 DPI 通知观感**：2.8.1 / 2.8.2 通知图标与归属区在用户当前显示缩放下验收通过；高 DPI 缩放下系统会按比例缩放 48px 提示图，后续可在不同缩放下补看（非阻塞）。

### 阻塞项

- **手动覆盖安装一次**：2.2.2 及更早版本自带安装版判定 bug，升级到 2.2.3 及之后必须手动覆盖安装（历史遗留，发布说明已写明）。
- **动态行为只能真机验**：无头 Edge 预览能看静态界面，托盘点击、浮层定位、拖动排序、刷新旋转、按钮真实唤起浏览器、系统通知弹出这类必须真机跑。

## 五、环境与常用命令

- **跑测试**：`cd desktop` → `cargo test --workspace`（**378 项**）；`cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口；`--id <设备 id>` 单台。
- **启动**：右键仓库根 `1. 一键启动预览.ps1`，或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页；`--ui --page devices|settings [--hidden]` 是界面进程（由主进程拉起，正常不用手跑）。
- **用指定数据目录验收**：`$env:POWERHUB_DATA_DIR = '<目录>'` 后再运行预览脚本；2.8.2 验收曾指向已安装数据目录验证中文路径。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 打包进 `dist/`：`电量中枢PowerHub-v<版本>-x64-setup.exe` 与 `…-x64-portable.zip`）；原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。便携 zip 里是 `powerhub.exe` + `README.txt`，脚本现场生成。
- **改前端后必须重新构建**：`build.rs` 逐个文件跟踪 `ui/dist`（只登记目录在 Windows 上不会触发重编）；资源是编译期嵌入的。
- **界面预览**：`pwsh -NoProfile -File scripts\preview-shot.ps1 -State scripts\fixtures\preview-state.json -Out .screenshots\home.png`（`-Theme dark`、`-Page settings`、`-Click "<选择器>"`、`-Drag "<id>,<dx>,<dy>"`、`-Hold`）。拖动要配 `-Width 920 -Height 640 -Scale 1`，否则滚动条把网格挤成单列；<10 KB 判白屏失败。截关于页：`-Page settings -Click '#section-nav .nav-item[data-section="about"]'`。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则（内置模板）；
  - `ph-core/src/{lib.rs,config.rs,prefs.rs}`：`APP_DISPLAY_NAME` / `APP_USER_MODEL_ID` / `REPO_URL` / `ISSUES_URL` 常量、三层合并、`set_display_name`、`STYLES`、默认值与 `TRAY_ACTIONS`；
  - `ph-hid/src/{protocol.rs,usb_port.rs,xinput.rs}`：协议分发、USB 端口、XInput；
  - `ph-monitor/src/{model.rs,monitor.rs,presence.rs,notify.rs}`：状态词、在线 / 断连 / 休眠与 24h 历史、托盘可见性、多设备低电量提醒排序与 30 分钟冷却；
  - `ph-shell/src/{toast.rs,ipc.rs,tray.rs,host.rs,menu.rs,icon.rs,cursor.rs,autostart.rs}`：WinRT Toast / AUMID 注册与设备图标（缓存 `<数据目录>\notify-icons\{kind}.png`，XML 本地图标地址保留原始路径）、进程间通道、托盘图标、宿主窗口消息、Direct2D 菜单、显示器工作区、自启项迁移（中文值名，旧名保留命令行）；
  - `ph-app/src/{main.rs,ui.rs,commands.rs,remote.rs,shared.rs,worker.rs,settings.rs,update.rs}`：主进程入口与托盘、界面进程与按需建窗口、命令转发、主进程侧命令落地、界面状态、采集循环、设置模型、更新器；契约测试多数在 `main.rs`；
  - `ph-app/ui/dist/{app.js,styles.css,index.html,theme.css,app-icon.png}`：关于页样式与入口、设置搜索框聚焦环与 `Ctrl+F` 占位、可见名「电量中枢PowerHub」；
  - `ph-app/nsis/hooks.nsh`：安装包 hooks（必须存 UTF-8 BOM；卸载清理快捷方式、中文自启值、AUMID 键与通知设置键）；
  - `scripts/fixtures/preview-state.json`：无头预览夹具（示例数据，非真机读数），与 `settings::model_default()` 关于页结构与 2.8.2 版本号保持同步。
- **本地私有（不入库）**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/`。

### 推送 / 发布故障排查

- `rejected (fetch first)`：`git fetch origin main` + `git pull --no-rebase --no-edit origin main` 后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 六、文档检查记录（2026-12-28，2.8.2 收尾）

| 文档 | 处理 |
|---|---|
| `CHANGELOG.md` | 「未发布」并入 `[2.8.2] - 2026-12-28`（PATCH），补 2.8.2 链接与摘要 |
| `README.md` | 最新发布 v2.8.2（2026-12-28）、下载表文件名 v2.8.2、文档索引改「2.4.0 至 2.8.2 … 第八至十九节」；测试数仍为 378；首页截图用 2.8.2 示例夹具重渲染（1760×1240，121,646 字节，无个人路径 / 账号）；章节顺序已符合 GitHub 主流写法，无需重排 |
| `progress.md` | 重写为 2.8.2 交接单：当前状态、本轮完成与口径、关键决策、待办与阻塞、命令与关键文件、文档检查、发布记录、体检与清理 |
| `PROJECT-DESIGN.md` | 补第十九节「2.8.2（2026-12-28）」：Toast 本地图标地址保留原始路径与验证测试 |
| `docs/RUST_2.0_ALIGNMENT.md` | 标题截至 2.8.2 并补 2.8.2 说明；低电量提醒行补 2.8.2 中文路径修复；测试数仍为 378 |
| `docs/` 既有文件 | 已检查：历史发布说明 / 验收单 / ADR / 选型材料与 2.8.2 现状不冲突，全部相对链接可解析，无需修改；2.8.2 不另建发布说明文件 |
| `scripts/fixtures/preview-state.json` | 版本号三处改 2.8.2（README 截图同源） |
| `.workbuddy/memory/MEMORY.md` | 私有记忆同步到 2.8.2 发布状态（不入库） |

## 七、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.8.2 | 2026-12-28 | `v2.8.2` | PATCH：修复中文安装目录下系统通知不显示设备类型图标（Toast XML 本地图标地址保留原始中文路径，不再百分号编码） |
| v2.8.1 | 2026-12-28 | `v2.8.1` | PATCH：系统通知改 WinRT Toast（归属区软件图标与「电量中枢PowerHub」、内容左侧 48px 白底黑线设备类型图标、多设备低电量逐条）；卸载程序图标、低电量提醒说明文案、可见显示名统一与旧自启项迁移 |
| v2.8.0 | 2026-12-21 | `v2.8.0` | MINOR：关于页只读行高收到 44px；「仓库与许可」仓库改名 GitHub仓库并加「打开仓库」按钮，新增「问题反馈」行（显示 Issues 地址 + 同名按钮） |
| v2.7.3 | 2026-12-17 | `v2.7.3` | PATCH：设备状态卡片按点击位置出现、双击为无操作时单击立即弹卡；界面冷启动只建所需窗口；设置搜索框聚焦框与 `Ctrl+F` 占位 |
| v2.7.2 | 2026-12-17 | `v2.7.2` | PATCH：安装与更新不再覆盖用户同名的 `PowerHub` 快捷方式；直接以中文名创建自己的快捷方式，卸载核对目标再删 |
| v2.7.1 | 2026-12-16 | `v2.7.1` | PATCH：刷新改名 + 旋转反馈、「正常 / 在线」改蓝、滑块统一标准、首页恢复默认保排序 |
| v2.7.0 | 2026-12-16 | `v2.7.0` | MINOR：界面与托盘分进程、浮层时序与 4 条验收修复、断连收起新增「立刻」、托盘动作改名并记住页面 |
| v2.6.1 | 2026-12-15 | `v2.6.1` | PATCH：版本号字体、浮层透明窗、托盘设置去小字、快捷方式与卸载项中文名、资产名带架构段与便携 zip |
| v2.6.0 | 2026-12-15 | `v2.6.0` | MINOR：托盘单击 / 双击动作与设备状态浮层、设备改名、卡片配色与弹窗修正 |

- 2.6.1 及更早的完整记录与发布日期见 [`CHANGELOG.md`](CHANGELOG.md)；各版本发布说明与验收单见 `docs/`。
- 最新线上 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.8.2>（非草稿、非预发布），tag 指向 `b33e5c5`（发布提交 `chore(release): 2.8.2`）。线上资产两件，与 `dist/` 本地包逐字节一致（GitHub 资产 digest 与本地 SHA-256 一致）：
  - `PowerHub-v2.8.2-x64-setup.exe`（1,308,563 字节，sha256 `c64a26929100a164c1353ac7baebae68887ab784ce2f9b274a6490c330ab716b`）
  - `PowerHub-v2.8.2-x64-portable.zip`（1,549,400 字节，sha256 `28f33330e8b6ce57bb7066c1df518c607cedae0a1b801654f91b05d23947d57b`）
- `dist/` 只留 2.8.2 两个包；2.8.1 两个包已归档进 `dist/历史版本/`（共 47 个文件，全部保留）；历史版本从 GitHub Release 下载的官方包哈希与本文件历史发布记录一致。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 八、仓库体检与清理

- `.gitignore` 覆盖 `AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/`，均未入库（`git ls-files` 共 129 个文件，无上述路径、无 `__preview.html` / `__state.js`）。
- 已跟踪文本扫描：无个人绝对路径、用户名、Token 或密钥；命中的 `C:\Users\Public\PowerHub\data` 是预览夹具里的示例路径。
- 已检查 README 首页图（`docs/images/powerhub-devices.png`）：2.8.2 示例数据渲染，无个人路径或账号信息。
- 清理候选（本轮未自动删除，待用户确认）：`%TEMP%` 下 76 个 `ph-*` 临时目录，共约 1.1 MB（1,153,625 字节）——测试残留的 `ph-shared-*` 48 个、`ph-remote-*` / `ph-remote-file-*` 21 个、`ph-config-rename-*` 3 个、`ph-paths-probe-*` 3 个，以及 2.8.2 排查通知数据库时创建的只读副本目录 `ph-wpn-inspect` 1 个（1.0 MB，含通知数据库副本）。`.screenshots\` 当前不存在，无其它临时预览图；均只在对话中列清单给用户确认，确认后再删，不在本轮自动删除。
- 始终保留：`desktop/target/`（构建缓存）、`dist/` 当前版本与 `dist/历史版本/` 全部安装包、`.workbuddy/`、`data/`、`desktop/crates/ph-app/gen/`。
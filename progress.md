# 项目进展（progress）

> 更新：2026-12-15　版本：**v2.6.1**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.6.1 已通过两轮验收（用户回复「没问题」）、已打包，本次收尾创建 tag 与 Release。351 项测试通过、clippy 零警告。
> 进行中：常驻内存优化（拆进程），当前完成 G4，见第十节。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。

## 〇、本轮（未发布，开发完成待验收）

用户提 5 条问题/需求，按「拆组 → 编码 → 加测试 → 更新文档 → 本地 commit」推进，共四组。开工前确认的口径：托盘右键菜单的「主界面」**不**跟随记忆；「打开软件界面」连设置分节一起记；只有「断连多久后收起」改下拉，其它分段控件不动；本轮截图用无头 Edge 渲染核对（授权到验收结束）。

| 组 | 内容 | 提交 |
|---|---|---|
| 1 | #5 标题栏 / 左栏英文名改与中文同色；#2 关于页只读行改同基线对齐（`align-content: center` + `align-items: baseline`）；夹具版本号补到 2.6.1 | `06dc4a1` |
| 2 | #4「断连多久后收起」由分段改下拉，新增「立刻」；`offline_hide_seconds` 下限降到 0，关自动收起改用 `-1` 哨兵；新增 `select` 控件（前后端 + 样式） | `81dbb47` |
| 3 | #1 两行改名「左键单击托盘图标 / 左键双击托盘图标」，选项「打开主界面」改「打开软件界面」；新增 `CMD_SHOW_LAST`，只显示窗口不切页 | `d153cf8` |
| 4 | #3 署名核查：关于页、Cargo、tauri.conf、LICENSE 五处均已是「毅One」，补契约测试锁住 | `c349263` |

- 测试：`cargo test --workspace` **327 项**全过；`cargo clippy --workspace --all-targets -- -D warnings` 零警告。
- 截图核对：关于页两张（改前 / 改后，量过标签与值的像素中心）、标题栏明暗两套（中英文取色一致 rgb 26/245）、设置页下拉明暗两套、托盘两行新文案。
- 版本号**未升**，等待验收；收尾事项另行安排。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.6.1**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳 `v2.6.1` 由单测锁死 |
| 测试 | `cargo test --workspace` **323 项**（ph-app 115 / ph-core 45 / ph-hid 59 / ph-monitor 37 / ph-shell 67）；clippy 无警告 |
| 发布 | tag `v2.6.1` + GitHub Release（本次收尾创建，资产：安装版 / 便携 zip / 旧名兼容安装包） |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；五节设置页；首页卡片可点开设备弹窗（可改名）、六点手柄拖动排序；24 小时电量曲线；自绘 Direct2D 托盘菜单；设备状态浮层（360×210 透明置顶小窗，只出卡片） |
| 产物 | 2.6.1 已进 `dist/`：`电量中枢PowerHub-v2.6.1-x64-setup.exe`（1,315,106 字节）/ `-x64-portable.zip`（1,557,826 字节）/ 旧名兼容包 `电量中枢PowerHub-v2.6.1-setup.exe`（1,315,106 字节）；2.6.0 的两个包已移入 `dist/历史版本/` |
| 历史包 | `dist/历史版本/` 保留 v1.7.0 起的全部安装版 / 便携版（含 v2.5.0、v2.6.0） |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、2.6.1 本次完成（2026-12-15）

用户提 4 条反馈，拆成四组，每组编码 + 测试 + 文档 + 本地 commit。开工前确认两项口径：版本号字体跟正文同一套 UI 字体；本轮截图授权（无头 Edge 渲染 + 浮层核对）。

| 组 | 内容 | 提交 |
|---|---|---|
| 1 | #1 版本号字体：`.tb-version` / `.brand-version` 改用 `--font-small`，HTML 去掉 `mono` 类；版本升 2.6.1（Cargo / tauri.conf / 静态壳 / 夹具 / 注释） | `0e792b9` |
| 2 | #3 浮层去壳：`build_peek_window` 加 `transparent(true)` + `shadow(false)`；`html.peek`/`body.peek` 底色透明、`padding` 归零、`.device-grid` 用 `fixed; inset: 0` 铺满；`body.peek .card-hint` 隐藏 | `6eeaf38` |
| 3 | #4 设置收字：托盘单击 / 双击两行 `description` 置空，预览夹具同步清空 | `5790d99` |
| 4 | #2 快捷方式名：新增 `nsis/hooks.nsh`（POSTINSTALL / 完成页 / PREUNINSTALL 三处改名与清理），接入 `installerHooks`，hooks 存 UTF-8 BOM | `3fbe98b` |

| 5 | #5 卸载项名：`NSIS_HOOK_POSTINSTALL` 覆盖 `DisplayName` | `ae9b672` |
| 6 | 名称统一：快捷方式与卸载项都写「电量中枢PowerHub」（无空格） | `3d644dd` |
| 7 | #6 发布资产命名：`Policy.arch` + 新名精确匹配；`build.ps1` 打包便携 zip、`-CompatSetup` 产旧名包 | `8a857e9` |

### 验收轮次

- **第一轮**：卸载项在「设置 → 应用 → 安装的应用」里仍叫 `PowerHub`。原因是官方安装段把 `DisplayName` 写成 `${PRODUCTNAME}`；改法是在 `NSIS_HOOK_POSTINSTALL` 里覆盖成「电量中枢PowerHub」，卸载注册表键路径不动，升级与卸载照原路走（commit `ae9b672`）。
- **第二轮**：要求快捷方式与卸载项统一不带空格，并规范发布资产名。两处显示名统一为「电量中枢PowerHub」（`3d644dd`）；资产名改「英文名-v版本-架构-形态」、便携版改 zip、更新器同步、新增一次性旧名兼容包（`8a857e9`）。
- 复验后用户回复「没问题」，进入收尾。

### 实测与验收

- 浮层外观用无头 Edge 核对：360×210 透明底渲染，四角 alpha=0、中心 alpha=255，卡片铺满窗口，无外圈底色。
- 安装包实测：`cargo tauri build` 通过，`makensis` 编译无报错，生成的 `installer.nsi` 第 40 行包含 `!include ...\nsis\hooks.nsh`。
- `build.ps1 -CompatSetup` 实跑：`dist/` 产出安装版、便携 zip、旧名兼容包三个文件；zip 内容核对为 `powerhub.exe`（3.4 MB）+ `README.txt`。
- 验收单：`docs/ACCEPTANCE_2.6.1.md`（25 步，含【真机】标记与已知取舍）；发布说明：`docs/RELEASE_NOTES_v2.6.1.md`。

## 三、2.6.0（2026-12-15，已发布）

用户一次性提 9 条问题与需求，按「拆组 → 编码 → 加测试 → 更新文档 → 本地 commit」推进。开工前确认了四个口径（见「三、关键决策」）。

| 组 | 内容 | 提交 |
|---|---|---|
| 1 | #1 #3 #5 #6：卡片配色只跟可用性走（删绿色 / 红色覆盖）；删掉颜色行 HEX 与 `updateColorLabel`；色块整块着色；`.icon-btn` 清零默认内边距让叉回正中 | `6ebda14` |
| 2 | #7 #8：`STYLES` 改「数字 - 环 - 条」、内置默认改数字；`reset_device` 不再 `device_order.retain`；`#modal` 抬到 `z-index: 60` 压过设备弹窗 | `3a52d1a` |
| 3 | #4：`readableOnCard()` 探针读 `--card` / `--ink` 实算对比度，不足 3:1 按 10 档朝墨色混合；补十六进制解析 | `1bcdfd1` |
| 4 | #2：`ph_core::config::set_display_name`（24 字上限、空白拒绝、写用户层覆盖条目）+ `rename_device` 命令 + 弹窗「设备名称」行 | `cae6fa5` |
| 5 | #9：`tray_click_action` / `tray_double_click_action`（none / open / peek）；`ph-shell::cursor`；`build_peek_window` + `handle_tray_left_click` + `run_tray_action` + `show_peek`；前端 `PEEK_MODE` 一套；设置页「托盘图标」组 | `2ff72b8` |

### 验收单

- `docs/ACCEPTANCE_2.6.0.md`：27 步（含【真机】标记）、按组对应九条需求、已知取舍四条。
- 交付时已说明的三处口径：首页「恢复默认设置」仍清顺序（只改了设备弹窗内那颗）、单击最多延迟一个双击间隔、浮层与托盘动作需真机验。

### 第一轮验收整改（2026-12-15）

用户按验收单走完第一轮，报两处问题，均已定位到根因并修复，提交 `38c93c7`：

- **「恢复默认」后变成环**：旧版启动时用 `sanitize_types` 把当时的默认样式（环）抄进 `preferences.json` 的 `styles` 键，`reset_device` 清掉 `device_styles` 覆盖后就落回这份旧副本。改法：默认样式只认设备清单的 `types[].style`，偏好层只记按设备的覆盖，`styles` 键退役（不读、不写回）；`style_for_device` 改为接收类型默认样式，`shared` / `worker` 两处调用改为取 `registry.type_of(device).style`。
- **浮层一片空白**：`capabilities/default.json` 的 `windows` 只有 `main`，浮层窗口不在名单内，`core:event` 的 `listen` 被拒绝 → `initPeek()` 在挂监听那一步抛错，`refreshPeek()` 根本没执行。改法：名单加 `peek`；并把「先渲染再挂监听」提到前面，另加窗口 `focus` 时重读状态（事件丢一帧也不会停在旧卡片上）。
- 真机冒烟（临时钩子，验完已删）：浮层窗口按 `show_peek` 弹出并画出鼠标卡片，截图存 `.screenshots/verify-peek.png`（gitignore）。
- 新增/改写测试：`legacy_type_style_key_is_ignored`（ph-core）、`reset_device_clears_overrides_and_reenables` 加断言「恢复默认落回数字」、`style_from_prefs_reaches_the_icon_spec` 改为「默认数字 / 覆盖优先 / 非法值回落数字」、`peek_overlay_reuses_the_main_card` 加权限名单断言。320 项通过、clippy 零警告。
- 用户复验后回复「没问题」，进入收尾。

### 收尾（本次）

- 版本保持 **2.6.0**（SemVer MINOR：新增托盘动作、浮层、改名；配置只增两个偏好键、退役一个旧键）。
- 全量测试 320 项 + clippy 零警告；文档与截图更新；仓库体检；打包与 Release。
- 新增 `docs/RELEASE_NOTES_v2.6.0.md`、`docs/ACCEPTANCE_2.6.0.md`；`docs/images/powerhub-devices.png` 重渲染为 2.6.0。

## 四、关键决策及理由

- **#1 / #4 颜色策略：只跟「能不能用」有关**。充电绿 / 低电红原本是要抢注意力，但把设备色盖掉后卡片丢了身份；改成只改状态文字与圆点，停用与断连才走灰。用户明确选了这条（另一选项是保留覆盖）。
- **#4 用运行时对比度而不是固定色板**：用户可能选任意颜色，也可能换主题，写死一张「浅色主题可用色表」必然漏。改成探针读 `--card` / `--ink` 的计算值现算 WCAG 对比度，脚本里不复制令牌，换主题即重算——符合「不堆兜底，但可靠性不降」。
- **#7 默认值来自设备清单，而不是偏好文件**：偏好文件只该存用户改过的值；旧版却把「当时的默认值」抄进去（`styles` 键），一旦默认值改了，这份副本就冒充默认，`恢复默认` 落回旧值。现在默认只认清单 `types[].style`，偏好只记按设备覆盖 —— 少一层状态，也就少一处能被旧数据拖住的地方。
- **#8 二次确认用 z-index 表达层级**：原来两个弹窗都是 50、靠 DOM 顺序碰巧成立，一旦插入顺序变化就翻车；显式 `#modal { z-index: 60 }` 让层级成为声明式事实。
- **#2 只做改名，不做新增向导**：新增设备需要枚举 HID 接口、给用户选、写配置，与本轮九条不是一个量级；用户已确认拆出去。
- **#9 单击延迟是区分双击的必然代价**：托盘只有一个左键，Windows 靠双击间隔区分。做法是第二次点击把待执行的单击作废、双击立即执行；单击因此最多等一个 `GetDoubleClickTime()`（钳 200~1000ms）。用户已确认接受约 0.5 秒。
- **#9 浮层复用同一份页面**：另写一个窗口就要另养一套 HTML / CSS / 渲染逻辑。改成 `__POWERHUB_PEEK__` 开关 + 同一个 `deviceCard()` 复用，只多一条 `body.peek` 样式组；浮层与首页卡片因此不会长期分叉。

## 五、未完成待办与阻塞项

### 待办

1. **设备管理 UI**：改名已支持（2.6.0）；新增设备 / 自动发现 / 删除恢复仍只能手改 `devices.json`（1.x 有 `discovery.py` 可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；界面预览靠 `scripts/fixtures/preview-state.json` 夹具（2.6.0 已补「托盘图标」组）。
3. **干净机安装 / 卸载验证**：只验证过 NSIS 构建与 VERSIONINFO，未在干净系统跑完整流程；2.6.1 的快捷方式改名（含老版本升级改名、卸载清中文名）需要装一次包才能确认。
4. **代码签名**：未签名，SmartScreen 会提示未知发布者。
5. **手柄电量**：需要硬件侧方案（飞智不开放电量查询），软件侧不编数字。
6. **拖动排序的键盘等价操作**：当前明确不做，若以后要可访问性再加「上移 / 下移」菜单项。
7. **可能的后继能力**：每设备独立阈值、诊断包导出、tag → CI 自动构建。
8. **首页「恢复默认设置」是否也保顺序**：2.6.0 只改了设备弹窗内的「恢复默认」；首页那颗仍会清 `device_order`，等用户表态。
9. **`.workbuddy/memory/MEMORY.md` 文档漂移**：仍写 2.3.0 / 284 测试 / 设置节名「显示与主题」/ GDI+ 托盘菜单；已指出，等用户准许再改。

### 阻塞项

- **A**：本机 WebView2 偶发「窗口 30 秒内没有就绪」（窗口白屏）→ 环境问题，不是界面代码；静态界面验收走无头 Edge 预览，hover / 拖动 / Tab 圈禁 / 浮层失焦 / 托盘点击等动态行为需真机核对。
- **B**：2.2.2 及更早版本自带安装版判定 bug，升级到 2.2.3 及之后必须**手动覆盖安装一次**（历史遗留，发布说明里已写明）。

## 六、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.6.1 | 2026-12-15 | `v2.6.1` | PATCH：版本号字体、浮层透明窗、托盘设置去小字、快捷方式与卸载项中文名、资产名带架构段与便携 zip |
| v2.6.0 | 2026-12-15 | `v2.6.0` | MINOR：托盘单击 / 双击动作与设备状态浮层、设备改名、卡片配色与弹窗修正 |
| v2.5.0 | 2026-12-14 | `v2.5.0` | MINOR：导航改名、主题对齐 Barline、状态词与光标统一、首页卡片始终保留、托盘菜单 Direct2D |
| v2.4.0 | 2026-12-14 | `v2.4.0` | MINOR：降噪、图标统一、卡片密度与 24h 曲线、拖动排序、手柄保留、开机自启默认开 |
| v2.3.0 | 2026-12-14 | `v2.3.0` | MINOR：托盘菜单跟光标、图标体系重做、首页设备卡 C 设备优先、设备设置移入卡片弹窗 |
| v2.2.3 | 2026-12-13 | `v2.2.3` | PATCH：安装版识别修复；窗口按钮 / 左栏图标 / 白底入口 / 「首页」命名 |

- 完整历史（含 2.2.2 / 2.2.1 / 2.2.0 / 2.1.0 / 2.0.0 与 1.x 归档说明）见 [`CHANGELOG.md`](CHANGELOG.md)。
- 最新线上 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.6.1>
- 2.6.1 发布说明：[`docs/RELEASE_NOTES_v2.6.1.md`](docs/RELEASE_NOTES_v2.6.1.md)；验收单：[`docs/ACCEPTANCE_2.6.1.md`](docs/ACCEPTANCE_2.6.1.md)；2.6.0 的同名文档见 `docs/RELEASE_NOTES_v2.6.0.md` / `docs/ACCEPTANCE_2.6.0.md`。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 七、接续要点

- **跑测试**：`cd desktop` → `cargo test --workspace`（**323 项**）；静态检查 `cargo clippy --workspace --all-targets -- -D warnings`。
  若 `cargo` 不在 PATH 里，用装了 Rust 的那台机器上的 `cargo\bin` 绝对路径，别把本机路径写进仓库。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口；`--id <设备 id>` 单台。
- **启动**：右键仓库根 `1. 一键启动预览.ps1`，或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 打包进 `dist/`：`电量中枢PowerHub-v<版本>-x64-setup.exe` 与 `…-x64-portable.zip`；2.6.1 加 `-CompatSetup` 另出旧名安装包）；原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。便携 zip 里是 `powerhub.exe` + `README.txt`，由脚本现场生成，不手工维护。
- **改前端后必须重新构建**：`build.rs` 跟踪 `ui/dist`，安装包资源是编译期嵌入的；只替换 exe 旁的文件不会生效。
- **界面预览**：`pwsh -NoProfile -File scripts\preview-shot.ps1 -Out .screenshots\preview.png`（深色加 `-Theme dark`，`-Page settings`，`-Click "<选择器>"`，`-Drag "<id>,<dx>,<dy>"`，`-Hold` 只拖不松手）。
  拖动那组必须配 `-Width 920 -Height 640 -Scale 1`，否则无头模式滚动条会把网格挤成单列，看起来像「拖动失效」；<10 KB 判白屏失败。
  浮层预览：无头 Edge 的 `--window-size` 会被撑到 492，必须临时注入 `window.__POWERHUB_PEEK__ = true` 并用固定 360×232 的 iframe 包裹才能验。临时文件用完即删。
- **契约测试位置**（多数在 `ph-app/src/main.rs`）：
  - `tray_menu_cursor_and_entrance_contract_is_intact`、`gamepad_link_contract_is_intact`、`device_state_words_are_unified`、`device_dialog_contract_is_intact`、`device_drag_order_contract_is_intact`、`autostart_defaults_to_on`、`app_icon_contract_is_intact`、`settings_page_contract_is_intact`、`history_point_serializes_as_pair`、`static_shell_version_matches_the_crate`；
  - 2.6.1 新增 3 条：`version_labels_stay_on_the_ui_small_face`、`peek_overlay_drops_the_window_shell`、`installer_shortcuts_carry_the_chinese_name`；
  - 2.6.0 新增 7 条：`card_color_only_follows_availability`、`device_dialog_close_and_color_controls_stay_fixed`、`tray_style_choices_run_from_number_to_bar`、`device_reset_confirm_stays_above_the_device_dialog`、`device_color_is_kept_readable_on_the_card`、`device_name_can_be_edited_in_the_dialog`、`peek_overlay_reuses_the_main_card`；
  - `ph-app/src/ui.rs` 的 `mod tests` 测 `is_double_click`；`ph-core` 的 `config` / `prefs` 各自测改名与托盘动作键。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则（内置模板，改完要同步 `data/devices.json`）；
  - `desktop/crates/ph-core/src/config.rs`：三层合并、`set_display_name`、`STYLES` 顺序；`prefs.rs`：偏好默认值、`TRAY_ACTIONS`；
  - `desktop/crates/ph-hid/src/protocol.rs`：协议分发与端口判链路；`usb_port.rs`：`location_from_vid_pid_serial` / `location_from_vid_pid`；`xinput.rs`：手柄读数与断开语义；
  - `desktop/crates/ph-monitor/src/model.rs`：统一 `DeviceState` / 状态词；`monitor.rs`：在线 / 断连 / 休眠与 24h 历史；`presence.rs`：`tray_present` / `filter_tray_visible`；
  - `desktop/crates/ph-shell/src/{menu.rs,icon.rs,autostart.rs,cursor.rs}`：Direct2D 托盘菜单、图标、自启、光标 / 工作区 / 双击间隔；
  - `desktop/crates/ph-app/nsis/hooks.nsh`：安装包 hooks，快捷方式中文名（POSTINSTALL / 完成页 / PREUNINSTALL），必须存 UTF-8 BOM；\n  - `desktop/crates/ph-app/src/{ui.rs,settings.rs,shared.rs,main.rs,worker.rs,commands.rs}`：托盘入口与浮层窗口、设置模型、界面状态、契约测试、采集循环、IPC；
  - `desktop/crates/ph-app/ui/dist/{app.js,styles.css,index.html,theme.css,app-icon.png}`：主界面、外观、卡片配色、可读性、浮层模式、弹窗；
  - `docs/design/2.3.0-*.md`：图标 / 卡片 / 弹窗选型材料（2.3.0 留档）。
- **本地私有**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/` 不入库。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main`，用 `git pull --no-rebase --no-edit origin main` 合并后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 八、文档检查记录（2026-12-15，2.6.0 收尾）

| 文档 | 处理 |
|---|---|
| `README.md` | 已更新：最新版指向 2.6.0、下载表文件名、测试 320、文档索引「第八至十一节」；功能段补托盘单击 / 双击动作与弹窗五项（含设备名称）；结构仍是简介 / 功能 / 设备 / 安装 / 使用 / 配置 / 构建测试 / 目录 / 文档 / 版本发布 / 已知限制 / 许可证 |
| `progress.md` | 已重写为 2.6.0 已发布状态：五组提交 + 两轮验收 + 收尾、关键决策、待办与阻塞、发布记录、接续要点 |
| `CHANGELOG.md` | 「未发布」改为 `[2.6.0] - 2026-12-15`，补文档与测试条目、两处验收整改、2.6.0 版本链接 |
| `PROJECT-DESIGN.md` | 第十一节标题「开发完成，待验收」，补改名 / 托盘点击动作 / 设备状态浮层三行口径、`styles` 键退役与权限名单两条约束 |
| `docs/RELEASE_NOTES_v2.6.0.md` | 新建：用户可见变化、兼容性（含 `styles` 退役）、资产表 |
| `docs/ACCEPTANCE_2.6.0.md` | 新建：27 步验收单、按组对应九条需求、第一轮整改说明、已知取舍 |
| `docs/RUST_2.0_ALIGNMENT.md` | 「截至 2.6.0」，能力表补托盘左键动作 / 设备状态浮层 / 设备改名三行，并注明设备增删仍是差异 |
| `scripts/fixtures/preview-state.json` | 补「托盘图标」组两行、版本号改 2.6.0，保持 camelCase、JSON 合法 |
| 历史文档（`docs/RELEASE_NOTES_v2.0.0`～`v2.5.0`、`docs/ACCEPTANCE_2.2.0`～`2.5.0`、`docs/design/2.3.0-*`、`docs/UI_*`、`docs/adr/*`、`docs/flydigi-battery-design.md`） | 已检查，属历史记录与选型材料，与 2.6.0 现状不冲突，无需修改 |
| `docs/images/powerhub-devices.png` | 已用无头 Edge 重渲染为 v2.6.0 首页（标题栏与侧栏版本号同步 2.6.0），顺带把「充电中不改卡片色」这条新口径拍进了图里 |

2.6.1 本轮文档更新：

| 文档 | 处理 |
|---|---|
| `CHANGELOG.md` | 新增 `[2.6.1] - 2026-12-15` 段（PATCH），四条修复逐条记，写明配置格式不变 |
| `README.md` | 测试数 320 → 323；文档索引改「第八至十二节」「最新为 2.6.1」。下载表与「最新发布」仍指 2.6.0（2.6.1 还没发） |
| `progress.md` | 「当前状态」改 2.6.1 待验收；新增第二节记录四组提交、浮层核对方式、安装包实测结果；后续节次顺次后移 |
| `PROJECT-DESIGN.md` | 新增第十二节：版本号字体、浮层窗口与提示、托盘动作说明、快捷方式中文名四条口径 |
| `docs/ACCEPTANCE_2.6.1.md` | 新建：20 步验收单（四组 + 回归 + 已知取舍），标出【真机】与安装包路径 |
| `docs/RELEASE_NOTES_v2.6.1.md` | 新建：用户可见变化、兼容性、资产名（含架构段与便携 zip、旧名兼容包） |
| `build.ps1` | 命名改「英文名-v版本-架构-形态」，便携版打 zip（`powerhub.exe` + `README.txt`），`-LegacySetup` 换成 `-CompatSetup` |
| `scripts/fixtures/preview-state.json` | 托盘两行 `description` 置空、版本号改 2.6.1 |

## 九、仓库体检与清理清单

- `.gitignore` 覆盖 `AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/`，未入库。
- `git grep` 扫描已跟踪文本：无个人绝对路径、用户名、Token 或密钥；命中的 `C:\Users\Me` / `C:\Users\me` 是单测示例路径。
- 2.6.0 期间的临时文件（`ui/dist/__preview.html`、`__peek_preview.html`、`.screenshots/measure*.html`、临时冒烟钩子）均已清理，`TEMP-PEEK-SMOKE` 代码已从 `ui.rs` 删除。
- 2.6.1 核对浮层用的 `ui/dist/__peek_check.html`、`__peek_state.js`、`__peek_measure.html`、`__peek_outer.html` 用完即删，`ui/dist` 只剩 `app-icon.png` / `app.js` / `index.html` / `styles.css` / `theme.css`。
- 用户确认后清理的候选见本轮对话末尾的清单；`desktop/target/`、`dist/` 当前版本与 `dist/历史版本/` 全部安装包一律保留。
- **2.6.1 发布结果**：GitHub Release <https://github.com/Yi-One1/PowerHub/releases/tag/v2.6.1> 已创建（非草稿、非预发布），tag 指向 `14ce19e`。线上资产三件，均与 `dist/` 本地包逐位一致：
  - `PowerHub-v2.6.1-x64-setup.exe`（1,315,106 字节，sha256 `815f5ab3a2b088b5c234f182da49b622e8dcde1e2c2913b79f678563042c7b85`）
  - `PowerHub-v2.6.1-x64-portable.zip`（1,557,826 字节，sha256 `fc987c3fe90f2a0bce8837cbd24bce9698c543ca1e3d1079febdd30ff5e9b8d8`）
  - `PowerHub-v2.6.1-setup.exe`（1,315,106 字节，与 x64 安装版同一份，sha256 同上；仅本次给旧更新器）
- **2.6.1 仓库体检**：`git grep` 扫描已跟踪文本无个人绝对路径、用户名、Token；命中的 `C:\Users\Public\PowerHub\data` 是预览夹具里的示例路径；`.gitignore` 继续覆盖 `AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`。
- **2.6.1 dist 整理**：`dist/` 只留 2.6.1 三个包；2.6.0 的安装版与便携 exe 已移入 `dist/历史版本/`，历史包全部保留。
- **2.6.0 发布结果**：GitHub Release <https://github.com/Yi-One1/PowerHub/releases/tag/v2.6.0> 已创建（非草稿、非预发布）；线上资产为 `PowerHub-v2.6.0-setup.exe`（1,314,230 字节，sha256 `c6305cc64f3ed27f29837ce08179118d94f7426ee24fa4670d6db821ac1f6991`）与 `PowerHub-v2.6.0-portable.exe`（3,518,976 字节，sha256 `d8ab5a72a87fcb6b10511d040f9d950b2932648b2f742b1835d2813484ebe323`），与 `dist/` 本地包的哈希逐位一致。

## 十、常驻内存优化：托盘搬进主进程（拆进程，进行中）

背景：常驻约 440 MB，大头是 WebView2。目标：关窗后只剩托盘与扫描线程，网页内核全部退出。

**两条不再走的路**

- 方案 A（关窗 `window.destroy()` + 托盘按需重建）：实测只从 520 MB 降到 444 MB（省 76 MB），且重建后主进程从 47 MB 涨到 87 MB。**不再使用**，`ui.rs` 里那段销毁逻辑会在 G3 一并清掉。
- 原生 UI 重写：已回退到 `e13ffcc`，备份分支 `native-ui-parked` 保留。

**采用的结构**：主进程（纯 Rust）只做托盘 + 设备监测 + 设置落盘；界面做成同一个 exe 的 `--ui` 独立进程，关窗 = 界面进程退出。两个已定取舍：①界面用同 exe 的 `--ui`，不新增 exe；②「关闭窗口时」两档语义不变（隐藏到托盘 = 只退界面进程；退出程序 = 连主进程一起退）。

| 组 | 内容 | 状态 |
|---|---|---|
| G1 | `ph-shell/src/ipc.rs`：命名管道 NDJSON 通道，Poll 请求-应答模型（服务端主动写长连接会与阻塞读互相卡死）；管道名 `\\.\pipe\PowerHub.UI` | 完成 |
| G2 | 托盘从 Tauri 搬到主进程：新增 `ph-shell/src/tray.rs`，`host.rs` 托盘消息带图标 id，`worker.rs` 引入 `Sink`，`shared.rs` 加托盘 / 提示队列；界面侧删掉 Tauri 托盘与 `tauri-plugin-notification` | 完成 |
| G3 | 界面拆成独立进程：新增 `remote.rs`（主进程侧命令落地）与 `--ui` 入口，`ui.rs` 改成「连管道 + 轮询状态 + 关窗即退」，`commands.rs` 全部改成转发；状态按需重建、慢命令另开线程 | 完成（待验收） |
| G4 | 生命周期打磨：界面被叫到前面（显示 + 取消最小化 + 置前，再切页）、界面没开时的「查看设备状态」改成待补弹卡片、管道只服务一个界面（后连的顶掉先连的） | 完成（待验收） |
| G5 | 文案（`--status` / `--help` / 设置说明）、文档收尾、验收单、本地 commit | 待做 |

**G2 细节**

- 图标不再由 Tauri 建：`Tray::apply()` 按 id 增删改，像素指纹相同就不重画；`Tray::re_add()` 应付 explorer 重启；`Tray::balloon()` 借第一枚图标弹气泡（占位图标保证总有一枚）。
- 托盘回调：`Shell_NotifyIconW` 的 wParam 是图标 uID、lParam 是鼠标事件，`host::classify` 翻成 `HostMessage::Tray { id, mouse }`；右键菜单直接在主线程弹，不再绕 `WM_COMMAND`。
- 单击 / 双击仍在主线程判定（等一个系统双击间隔）；延迟到期用 `CMD_TRAY_SINGLE` 投回消息循环执行，绝不在子线程碰窗口。
- 低电提醒改托盘气泡：扫描线程把提示写进 `Shared.notices` 并投递 `CMD_NOTIFY`，主线程取走弹气泡；`tauri-plugin-notification`、`notification:default` 权限与 `tray-icon` 特性一并移除。
- 测试：`cargo test --workspace` **338 项**全过（ph-app 121 / ph-core 45 / ph-hid 59 / ph-monitor 38 / ph-shell 75）；clippy 零警告。

**G3 细节**

- 两个角色：无参数 = 主进程（托盘 + 监测 + 落盘，不建窗口）；`--ui --page devices|settings` = 界面进程。界面由主进程按需 `spawn`，不占单实例。
- 命令落地：新增 `crates/ph-app/src/remote.rs`，按名字分发到 `Shared` 的方法（跟旧前端 `invoke` 的名称一一对应），结果带返回值回给界面。
- 慢命令（`check_update` / `apply_update`）另开线程再回：否则联网会把管道上的轮询堵死，界面看起来就是卡住。为此 `ipc.rs` 加了可跨线程的 `ReplyHandle`。
- 状态按需重建：`Shared` 加 `state_cache` + `state_dirty`，扫描一轮或改过一次设置才重算；轮询只是取缓存，3 次/秒不烧 CPU。
- 界面侧：`ui.rs` 改成「连管道 → 建窗 → 每 300ms 轮询 → 关窗即退」，关窗不再销毁窗口（方案 A 的 destroy 逻辑已删除）；`commands.rs` 除 `set_window_theme` / `open_update_page` 外全部转发，`choose_data_dir` 只在界面侧挑目录、校验与复制交给主进程。
- 页面记忆：前端 `switchPage` 调 `report_page` 上报，主进程记在 `Shared.page`；新拉起的界面进程按它恢复页面（界面进程会整个退出，不能只存在内存里）。
- 生命周期已在真机跑过：主进程 28.9 MB（无窗口）/ 界面进程 37.6 MB；关掉界面进程后主进程 28.8 MB 且托盘继续扫描；再次双击由单实例激活主进程，主进程发现界面没在跑就新起一个。
- 测试：`cargo test --workspace` **348 项**全过（ph-app 129 / ph-core 45 / ph-hid 59 / ph-monitor 38 / ph-shell 77）；clippy 零警告。

**G4 细节**

- 叫到前面：G3 里 `Show` 只发一条切页事件，窗口被别的窗口挡着就「点了没反应」。现在先 `show` + `unminimize` + `set_focus`，有页面参数才切页；`page = None`（托盘「打开软件界面」）也会置前。
- 待补弹卡片：界面没在跑时点「查看设备状态」，卡片没有窗口画不出来。主进程先把设备记进 `Shared.pending_peek` 再拉界面；界面第一轮轮询（说明窗口已建好）时用 `ReplyHandle` 把 `Peek` 补发过去。3 秒保护期挡住连点时，卡片也不会丢（照样等那一轮轮询补弹）。
- 一条管道只服务一个界面：后来的连接会把槽位顶掉，被顶掉的那条读线程发现后直接退出，客户端读到 EOF 自行退出——否则两台界面的命令回复会串到另一台去。
- 「启动时最小化」实测（用 `POWERHUB_DATA_DIR` 指到临时目录，不动真实配置）：开机自启 + 开启 → 只有主进程、日志写「按设置只留托盘」；开机自启 + 关闭 → 主进程 + 界面进程；手动启动 → 一定有界面进程。
- 测试：`cargo test --workspace` **351 项**全过（ph-app 131 / ph-core 45 / ph-hid 59 / ph-monitor 38 / ph-shell 78）；clippy 零警告。

**G4 验收修复：界面进程卡死（窗口不出现、托盘点了没反应）**

- 现象：跑预览脚本后始终没有窗口；左右键点托盘都没反应（连自绘菜单都不弹）。
- 根因：**一条同步命名管道同时当读、写两条通道用**。Windows 对同步句柄的同一个文件对象一次只挂一个 I/O：界面进程的读线程常驻阻塞在 `ReadFile` 上，它的 `WriteFile`（哪怕走 `try_clone` 出来的副本）就一直排队等那次读完成。链路是：界面读线程发不出「命令」→ 主线程卡在同步命令里等回复 → 主进程读线程的回复又写不出去 → 主进程主线程 `Server::send` 卡住 → 托盘彻底没反应。
- 定位方式：临时探针把每一次 `等写锁 / 拿到写锁 / write_all 完成 / flush 完成` 与两侧的读线程状态写进独立文件，一直卡在「拿到写锁」之后；另写一个两进程最小复现（客户端先起一个阻塞读线程，再写），稳定复现「读挂着 → 写不动」。
- 修法：`ipc.rs` 拆成两条单向管道——下行 `\\.\pipe\PowerHub.UI`（主进程写、界面读）、上行同名加 `.up`（界面写、主进程读），服务端两条管道各一个接受线程，凑齐两半才组装成一条连接。同时去掉写后的 `flush()`（`FlushFileBuffers` 会等到对端把数据读走，是第二条会卡死的路），并修正 `ERROR_PIPE_CONNECTED` 的判断（windows-rs 把 Win32 码包在 HRESULT 里，只比低 16 位）。
- 顺带修掉：浮层窗口也会跑一次 `app.js`，原来开头那句 `report_page("boot")` 会把「上次页面」改写成 `boot`，等于把页面记忆冲掉。现在只在真正切页时上报。
- 实机复验（枚举窗口句柄，不截图）：启动 2 秒内主窗口可见且不再走 8 秒兜底；右键托盘弹出 `PowerHub.TrayMenu`；主窗口开着时单击托盘只多出 360×210 的卡片窗口；关窗后界面进程退出，再单击托盘只弹卡片、主窗口保持隐藏；连点两下才打开主窗口。
- 截图核对（授权到本次验收结束）：开窗过程连拍 60 帧，「窗口可见」那一帧窗内已经是画好的深色界面，没有白色空窗；深色↔浅色来回切 4 次，最亮帧的亮度等于目标主题自己的亮度（浅色 239、深色 46），没有出现纯白闪屏；在设置页关窗后双击托盘重开，第一帧就是设置页而不是首页。
- 卡片切换：单击设备 A 再单击设备 B，卡片内容在约 0.5 秒时**一步**换成 B，中间没有「没有设备」或半张旧内容。这 0.5 秒是单击 / 双击判别（等一个系统双击间隔）造成的，不是重绘残留。
- 测试：`cargo test --workspace` **352 项**全过（ph-app 132 / ph-core 45 / ph-hid 59 / ph-monitor 38 / ph-shell 78）；clippy 零警告。
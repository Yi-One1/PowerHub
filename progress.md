# 电量中枢 PowerHub · 会话交接单

> 更新：2026-12-16　版本：**v2.7.1**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.7.1 已通过验收（用户回复「没问题」）、356 项测试全过、clippy 零警告；本次收尾创建 tag 与 Release。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 历史版本要点见 [`CHANGELOG.md`](CHANGELOG.md)，逐版本发布说明与验收单见 `docs/`（2.7.0 起发布说明写在 GitHub Release）。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.7.1**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳 `v2.7.1` 由单测锁死 |
| 测试 | `cargo test --workspace` **356 项**（ph-app 136 / ph-core 45 / ph-hid 59 / ph-monitor 38 / ph-shell 78）；clippy 无警告 |
| 常驻形态 | 主进程（托盘 + 监测 + 落盘，无窗口，约 29 MB）+ 界面子进程（Tauri 窗口，关窗即退） |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；五节设置页；首页卡片可点开设备弹窗（可改名）、六点手柄拖动排序；页头「刷新」带旋转反馈；「正常」「在线」文字与圆点为固定系统蓝；滑块按三项目统一标准；24 小时电量曲线；自绘 Direct2D 托盘菜单；设备状态浮层（360×210 透明置顶小窗，只出卡片） |
| 产物 | `dist/电量中枢PowerHub-v2.7.1-x64-setup.exe`、`dist/电量中枢PowerHub-v2.7.1-x64-portable.zip`；旧版本在 `dist/历史版本/`（全部保留） |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、2.7.1 本轮完成

用户先提 4 条问题 / 需求（「刷新」改名加旋转、状态色改蓝、首页恢复默认保排序、文档漂移修正），验收后又追加一条「滑块按 Win11 Desktop UI Standards 新标准改」。全部已本地提交。

| 提交 | 内容 |
|---|---|
| `b5f0738` | 首页「恢复默认设置」保留卡片排序：`shared.rs` 的 `reset_prefs_section("devices")` 不再清 `device_order`；`app.js` 的 `hasDeviceOverrides()` 去掉 `device_order`（只看托盘隐藏 / 样式 / 颜色）；确认文案写明排序与设备清单不受影响；新增单测 + 契约断言 |
| `5eed94b` | 页头「立即刷新」改名「刷新」并加旋转反馈：`shared.rs` 新增 `scan_seq: AtomicU64` 与 `note_scan_finished()`，状态 JSON 顶层带 `scan_seq`，`MainSink::scanned` 每扫完一轮 +1；`app.js` 点击后给按钮加 `.spinning`，看到 `scan_seq` 越过点击前的值即停，命令报错也立刻停；`styles.css` 加 `.btn.spinning svg` 0.8s 匀速旋转 |
| `914e171` | 「正常」「在线」状态文字与圆点改固定蓝：`theme.css` 新增 `--info` / `--info-ink`（浅 `#0067c0` / `#005a9e`，深 `#4cc2ff` / `#6cd0ff`）；`.meta-status.normal/.online` 文字用 `--info-ink`、圆点用 `--info`；充电绿、低电红、休眠黄、断连 / 停用灰不变 |
| `b884ba1` | 文档：`PROJECT-DESIGN.md` 第十一、十二节（2.6.0 / 2.6.1）标题由「开发完成，待验收」改为「已发布」 |
| `9c92165` | 滑块按三项目统一标准收口：`styles.css` 的 `.row-control` 最小宽 168 → 170；新增 `.range-ctl`（`gap: 6px`、宽 170）；`input[type="range"]` 固定 120×20；`.value` 定宽 44px 右对齐 `tabular-nums`；`app.js` 把 range 控件包进 `.range-ctl`；更新/新增契约测试；`PROJECT-DESIGN.md` 例外清单加滑块行、§十四加滑块标准行 |

### 本轮关键口径

- **刷新完成信号**：用后端 `scan_seq`（只增不减）而不是固定时长动画；点击前记下值，轮询状态里发现变大即停转，扫得慢动画就一直转、扫得快不空转。
- **状态色**：语义色固定，不跟自定义主题色变；设备身份色（卡片底色 / 电量条 / 曲线）仍按用户设置。
- **滑块**：滑轨 120×20（原生 `input[type="range"]` + `accent-color`）、间距 6px、数值列 44px 右对齐、控件块 170px；6px 是 4 网格唯一登记例外。
- **恢复默认**：设备弹窗「恢复默认」与首页页头「恢复默认设置」同口径——只清颜色 / 样式 / 托盘显示，排序不动；只拖过顺序时按钮回到灰。

## 三、关键决策及理由

- **刷新用后端扫描序号**：界面本来每 300ms 轮询一次状态，把「扫完一轮」编码成只增不减的 `scan_seq` 即可精确等真正扫完，不加新命令、不靠猜时长；命令报错也立刻停，不会一直转。
- **「正常 / 在线」用固定系统蓝**：这两个是最常见的正常态，原先灰色看不出「正常」；改成固定语义蓝后与充电绿、低电红、休眠黄同一套语义色体系，且不跟用户自定义主题色漂移。
- **滑块按三项目统一标准**：与同机 BarWright / Barline 共用同一规格（轨道 120×20、间距 6、数值列 44、控件块 170），避免三个项目各写一套；6px 间距写进 `PROJECT-DESIGN.md` 例外清单，改值顺序仍是「先改记录 → 再改令牌 / 样式 → 最后改测试断言」。
- **首页恢复默认保住排序**：顺序是用户一张张拖出来的，恢复默认只应清颜色 / 样式 / 托盘显示这类「覆盖项」；与设备弹窗内「恢复默认」保持一致，确认文案同步说清。
- **版本号 2.7.1（PATCH）**：本轮只有界面细节、修复与文档，配置格式与数据格式不变。
- **沿用 2.7.0 的基础约定**：界面进程不碰配置文件、两条单向管道、先画后显、浮层复用主界面页面（详见 `PROJECT-DESIGN.md` 第十三节）。

## 四、未完成待办、下一步、阻塞项

### 待办

1. **设备管理 UI**：改名已支持；新增设备 / 自动发现 / 删除恢复仍只能手改 `devices.json`（1.x 的 `discovery.py` 可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；界面预览靠 `scripts/fixtures/preview-state.json` 夹具。
3. **干净机安装 / 卸载验证**：只验证过 NSIS 构建与 VERSIONINFO，未在干净系统跑完整流程（快捷方式改名、卸载清中文名需装一次包确认）。
4. **代码签名**：未签名，SmartScreen 会提示未知发布者。
5. **手柄电量**：飞智不开放电量查询，软件侧不编数字。
6. 可能的后续：每设备独立阈值、诊断包导出、tag → CI 自动构建。

### 阻塞项

- **手动覆盖安装一次**：2.2.2 及更早版本自带安装版判定 bug，升级到 2.2.3 及之后必须手动覆盖安装（历史遗留，发布说明已写明）。
- **动态行为只能真机验**：无头 Edge 预览能看静态界面，托盘点击、浮层失焦、拖动排序、刷新旋转这类必须真机跑。

## 五、环境与常用命令

- **跑测试**：`cd desktop` → `cargo test --workspace`（**356 项**）；`cargo clippy --workspace --all-targets -- -D warnings`。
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
  - `ph-app/nsis/hooks.nsh`：安装包 hooks（快捷方式中文名），必须存 UTF-8 BOM；
  - `ph-app/ui/dist/{app.js,styles.css,index.html,theme.css,app-icon.png}`。
- **本地私有（不入库）**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`。

### 推送 / 发布故障排查

- `rejected (fetch first)`：`git fetch origin main` + `git pull --no-rebase --no-edit origin main` 后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 六、文档检查记录（2026-12-16，2.7.1 收尾）

| 文档 | 处理 |
|---|---|
| `CHANGELOG.md` | 「未发布」并入 `[2.7.1] - 2026-12-16`（PATCH），保留 3 条变更 + 1 条修复，新增 2.7.1 链接 |
| `README.md` | 最新发布 / 下载表改 2.7.1；测试数 356；文档索引改「2.4.0 至 2.7.1 … 第八至十四节」；功能与使用段已含刷新、状态蓝与恢复默认排序口径 |
| `progress.md` | 重写为 2.7.1 交接单：当前状态、本轮完成与口径、关键决策、待办与阻塞、命令与关键文件、文档检查、发布记录 |
| `PROJECT-DESIGN.md` | 第十四节改为「2.7.1（2026-12-16）」，补收尾说明；例外清单含滑块 6px 行；§三恢复默认口径已更新 |
| `docs/RUST_2.0_ALIGNMENT.md` | 标题截至版本改 2.7.1；托盘与低电提醒两行改为「2.7.0 起主进程原生托盘 / 托盘气泡」，去掉过期的 `tauri-plugin-notification` |
| `docs/` 既有文件 | 已检查：历史发布说明 / 验收单 / ADR / 选型材料（`UI_STANDARDS_PLAN.md` 已标「已完成」）与 2.7.1 现状不冲突，无需修改；2.7.1 不另建发布说明文件 |
| `scripts/fixtures/preview-state.json` | 版本号三处改 2.7.1 |
| `.workbuddy/memory/MEMORY.md` | 私有记忆同步到 2.7.1 发布状态（不入库） |

## 七、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.7.1 | 2026-12-16 | `v2.7.1` | PATCH：刷新改名 + 旋转反馈、「正常 / 在线」改蓝、滑块统一标准、首页恢复默认保排序 |
| v2.7.0 | 2026-12-16 | `v2.7.0` | MINOR：界面与托盘分进程、浮层时序与 4 条验收修复、断连收起新增「立刻」、托盘动作改名并记住页面 |
| v2.6.1 | 2026-12-15 | `v2.6.1` | PATCH：版本号字体、浮层透明窗、托盘设置去小字、快捷方式与卸载项中文名、资产名带架构段与便携 zip |
| v2.6.0 | 2026-12-15 | `v2.6.0` | MINOR：托盘单击 / 双击动作与设备状态浮层、设备改名、卡片配色与弹窗修正 |

- 2.6.1 及更早的完整记录与发布日期见 [`CHANGELOG.md`](CHANGELOG.md)；各版本发布说明与验收单见 `docs/`。
- 最新线上 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.7.1>（非草稿、非预发布），tag 指向 `0dc21f6`（收尾提交 `chore(release): 2.7.1`）。线上资产两件，与 `dist/` 本地包逐字节一致：
  - `PowerHub-v2.7.1-x64-setup.exe`（1,260,516 字节，sha256 `9fd95e312f23b85a00842630c0b120d2313ae44e534dd0771371c6d6ae66824d`）
  - `PowerHub-v2.7.1-x64-portable.zip`（1,481,273 字节，sha256 `176bb351ff875494bbcb7cf226be49bdf3885385e322cb164324a0c625008fcb`）
- `dist/` 只留 2.7.1 两个包；2.7.0 的两个包已移入 `dist/历史版本/`（历史包共 37 个，全部保留）。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 八、仓库体检与清理

- `.gitignore` 覆盖 `AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/`，均未入库。
- 已跟踪文本扫描：无个人绝对路径、用户名、Token 或密钥；命中的 `C:\Users\Public\PowerHub\data` 是预览夹具里的示例路径，`C:\Users\Me\…` / `C:\Users\me\…` 是单测里的示例路径。
- 单测会在 `%TEMP%` 留下 `ph-config-rename-*` 目录与 `ph-remote-file-*` 文件（测试夹具，跑一次多一份）；不影响仓库，需要时可整体清空。
- 清理候选见本轮对话末尾清单（等用户确认）；`desktop/target/`、`dist/` 当前版本与 `dist/历史版本/` 全部安装包一律保留。
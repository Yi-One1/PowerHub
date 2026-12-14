# 项目进展（progress）

> 更新：2026-12-14　版本：**v2.5.0**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.5.0 已完成开发、两轮验收、打包与发布；305 项测试通过、clippy 零警告。2.4.0 及更早细节见 [`CHANGELOG.md`](CHANGELOG.md) 与 [`docs/`](docs/)。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.5.0**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳 `v2.5.0` 由单测锁死 |
| 测试 | `cargo test --workspace` **305 项**（ph-app 102 / ph-core 41 / ph-hid 59 / ph-monitor 37 / ph-shell 66）；clippy 无警告 |
| 发布 | tag `v2.5.0` + GitHub Release：安装版 / 便携版 |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；五节设置页；首页卡片可点开设备弹窗、六点手柄拖动排序；24 小时电量曲线；自绘 Direct2D 托盘菜单 |
| 产物 | `dist/电量中枢PowerHub-v2.5.0-setup.exe`（1,305,738 字节）/ `-portable.exe`（3,487,744 字节）；v2.4.0 已移入 `dist/历史版本/` |
| 历史包 | `dist/历史版本/` 保留 v1.7.0 起的全部安装版 / 便携版（含 v2.4.0） |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、2.5.0 本次完成（2026-12-14）

用户一次性提 6 项改动，按「改 → 加测试 → 更新文档 → 本地 commit」逐组推进；随后两轮验收整改并确认「没问题」。

| 组 | 内容 | 提交 |
|---|---|---|
| 1 | 托盘右键菜单：补窗口类箭头光标 + 显式 `SetCursor`；入场去掉逐帧重绘，只移动窗口 | `ddd5117` |
| 2 | 设备状态统一：`DeviceState` 与优先级，卡片 / 托盘 / 日志共用状态词；未扫描显示「等待首次扫描」 | `acb101c` |
| 3 | 设置 → 外观：导航改名；主题区对齐 Barline（磁贴悬停、色块悬停放大、选中描边、亮色与柔和强调色分离、去掉说明小字） | `0073f97` |
| 4 | 光标语义：内容区可点控件手型、标题栏按钮箭头、输入 I 形、拖动柄 `grab` / `grabbing` | `aff65f8` |
| 5 | `1. 一键启动预览.ps1`：关闭所有 PowerHub（含安装版）、调试构建、实时跟随日志、终端与软件互相退出、步骤文字青色 | `6594383` |
| 6 | 顺手修复：设置「启动与关闭」恢复默认时开机自启回到默认「开」，并只在值变化时同步注册表 | `cfc88b3` |

### 验收整改

- **首轮验收（3 项）**，提交 `1b969ab`：
  - 托盘菜单慢 / 转圈 / 两段动画：菜单改回在宿主消息循环线程创建（不再每次右键新建线程）；启动预热 COM / 图形工厂 / 窗口类 / 字体；文案一次测量；入场 / 收起每帧只调一次 `UpdateLayeredWindow` 的 `pptDst`，不逐帧 `SetWindowPos`；窗口类与 `WM_SETCURSOR` 都强制箭头光标。
  - 首页卡片与托盘口径：按用户确认，**首页卡片始终保留**（含已断开、已停用），**托盘图标按「断连多久后收起」设置自动收起**；`options.keep_visible` 退役，所有设备统一按设置收起；设置文案明确「只影响托盘图标」。
  - 预览脚本步骤标题改为青色 `Cyan`；保留 UTF-8 BOM + CRLF。
- **第二轮验收（托盘菜单圆角）**，提交 `aec7299` → `1e02641`：
  - 先试 GDI+ `PixelOffsetModeHighQuality` 仍不够圆润；最终把菜单形状、文字与阴影整体改为与 Barline 相同的 **Direct2D + DirectWrite + WIC**（7 层贴边阴影、`FillRoundedRectangle` 圆角卡片、1px `DrawRoundedRectangle` 描边，圆角半径保持 8px；WIC 用预乘 PBGRA）。
  - 新增 `direct2d_renders_rounded_card_corners` 渲染测试与契约断言，锁住 Direct2D 方案且不再用 GDI+ 画菜单。Barline 源码只读参考，未修改任何文件。
- 用户复验后回复「没问题」，进入收尾。

### 收尾（本次）

- 版本按 SemVer 2.0.0 由 `2.4.0` 升 **`2.5.0`**（MINOR：界面 / 交互改进与自绘菜单重做，配置格式、数据格式与设备协议不变）。
- 全量测试 305 项 + clippy 零警告；文档整理与仓库体检；打包与 Release。
- 新增 `docs/RELEASE_NOTES_v2.5.0.md`、`docs/ACCEPTANCE_2.5.0.md`。

## 三、关键决策及理由

- **托盘菜单放宿主线程 + Direct2D**：每次右键新建线程和逐帧重绘会带来卡顿、等待圈与动画断段；宿主线程创建 + 每帧只更新 `pptDst` + Direct2D 与 Barline 同一套圆角抗锯齿，性能与外观同时对齐。Barline 只作只读参考。
- **主题双轨**：色块用 Barline 的五套亮色（`--raw-*`），实际着色用对应柔和色（`--accent`）；磁贴悬停 `--nav-hover` + `--line-strong`，色块悬停 `scale(1.06)`，选中只描边不改尺寸，禁用只淡化色块。
- **设备状态只统一显示层**：`DeviceState` 优先级固定为 `已断开 > 休眠中 > 充电中 > 低电 > 在线 > 正常`；`Snapshot::state()` 是唯一判定，卡片 / 托盘 / 日志共用 `state_label`，未扫描显示「等待首次扫描」；硬件能力差异保留（手柄不输出电量）。
- **首页卡片始终保留、托盘按设置收起**：断连超时不再影响首页卡片；`options.keep_visible` 退役，旧配置该键被忽略，所有设备统一走 `presence::tray_present` / `filter_tray_visible`。
- **光标按主流做法**：内容区 `button:not(:disabled):not(.tb-btn)`、`[role="button"]`、可用滑块 / 颜色输入为手型；标题栏 `.tb-btn` 保持箭头；禁用态回箭头；文本输入 I 形；拖动柄 `grab` / `grabbing`。
- **预览脚本生命周期**：PowerShell 用 Job Object（`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`）绑定子进程；日志用 300 ms 轮询 + `FileShare.ReadWrite` 跟随；脚本保持 UTF-8 BOM + CRLF。
- **自启恢复默认**：`reset_prefs_section("startup")` 改读 `Preferences::default()`；`reset_section` 先算新偏好，只有 `autostart` 真变化时才写注册表。
- **发布不生成 `.sha256`**：哈希统一取 GitHub Release 资产 digest；资产名不加架构段（更新器精确匹配）。

## 四、未完成待办与阻塞项

### 待办

1. **设备管理 UI**：新增设备 / 自动发现 / 删除恢复仍只能手改 `devices.json`（1.x 有 `discovery.py` 可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；界面预览靠 `scripts/fixtures/preview-state.json` 夹具。
3. **干净机安装 / 卸载验证**：只验证过 NSIS 构建与 VERSIONINFO，未在干净系统跑完整流程。
4. **代码签名**：未签名，SmartScreen 会提示未知发布者。
5. **手柄电量**：需要硬件侧方案（飞智不开放电量查询），软件侧不编数字。
6. **拖动排序的键盘等价操作**：当前明确不做，若以后要可访问性再加「上移 / 下移」菜单项。
7. **可能的后继能力**：每设备独立阈值、诊断包导出、tag → CI 自动构建。

### 阻塞项

- **A**：本机 WebView2 偶发「窗口 30 秒内没有就绪」（窗口白屏）→ 环境问题，不是界面代码；静态界面验收走无头 Edge 预览，hover / 拖动 / Tab 圈禁等动态行为需真机核对。
- **B**：2.2.2 及更早版本自带安装版判定 bug，升级到 2.2.3 及之后必须**手动覆盖安装一次**（历史遗留，发布说明里已写明）。

## 五、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.5.0 | 2026-12-14 | `v2.5.0` | MINOR：导航改名、主题对齐 Barline、状态词与光标统一、首页卡片始终保留、托盘菜单 Direct2D |
| v2.4.0 | 2026-12-14 | `v2.4.0` | MINOR：降噪、图标统一、卡片密度与 24h 曲线、拖动排序、手柄保留、开机自启默认开 |
| v2.3.0 | 2026-12-14 | `v2.3.0` | MINOR：托盘菜单跟光标、图标体系重做、首页设备卡 C 设备优先、设备设置移入卡片弹窗 |
| v2.2.3 | 2026-12-13 | `v2.2.3` | PATCH：安装版识别修复；窗口按钮 / 左栏图标 / 白底入口 / 「首页」命名 |

- 完整历史（含 2.2.2 / 2.2.1 / 2.2.0 / 2.1.0 / 2.0.0 与 1.x 归档说明）见 [`CHANGELOG.md`](CHANGELOG.md)。
- 最新 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.5.0>
- 发布说明：[`docs/RELEASE_NOTES_v2.5.0.md`](docs/RELEASE_NOTES_v2.5.0.md)；验收单：[`docs/ACCEPTANCE_2.5.0.md`](docs/ACCEPTANCE_2.5.0.md)。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 六、接续要点

- **跑测试**：`cd desktop` → `cargo test --workspace`（**305 项**）；静态检查 `cargo clippy --workspace --all-targets -- -D warnings`。
  若 `cargo` 不在 PATH 里，用装了 Rust 的那台机器上的 `cargo\bin` 绝对路径，别把本机路径写进仓库。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口；`--id <设备 id>` 单台。
- **启动**：右键仓库根 `1. 一键启动预览.ps1`，或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 改名进 `dist/`）；原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。
- **改前端后必须重新构建**：`build.rs` 跟踪 `ui/dist`，安装包资源是编译期嵌入的；只替换 exe 旁的文件不会生效。
- **界面预览**：`pwsh -NoProfile -File scripts\preview-shot.ps1 -Out .screenshots\preview.png`（深色加 `-Theme dark`，`-Page settings`，`-Click "<选择器>"`，`-Drag "<id>,<dx>,<dy>"`，`-Hold` 只拖不松手）。
  拖动那组必须配 `-Width 920 -Height 640 -Scale 1`，否则无头模式滚动条会把网格挤成单列，看起来像「拖动失效」；<10 KB 判白屏失败。
- **契约测试位置**（都在 `ph-app/src/main.rs`）：
  - `tray_menu_cursor_and_entrance_contract_is_intact`（宿主线程、Direct2D/WIC、`present_at`、`WM_SETCURSOR`、`warm_up`、SetWindowPos 只调用一次、无 GDI+ 菜单绘制）；
  - `gamepad_link_contract_is_intact`（`location_from_vid_pid`、`tray_present` / `filter_tray_visible`、`keep_visible` 退役、首页不按 `hidden` 过滤）；`preview_script_is_utf8_bom_and_crlf`（5 处青色步骤）；
  - `device_state_words_are_unified`；`device_dialog_contract_is_intact`；`device_drag_order_contract_is_intact`；`autostart_defaults_to_on`；`app_icon_contract_is_intact`；`settings_page_contract_is_intact`；`history_point_serializes_as_pair`；`static_shell_version_matches_the_crate`。
- **新增测试**：`direct2d_renders_rounded_card_corners`、`tray_icon_auto_hides_offline_device_after_configured_time`、`legacy_keep_visible_option_no_longer_keeps_tray_icon`、`home_keeps_all_devices_after_tray_auto_hide_expires`。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则（内置模板，改完要同步 `data/devices.json`）；
  - `desktop/crates/ph-core/src/config.rs`：三层合并与协议刷新；`prefs.rs`：偏好默认值；
  - `desktop/crates/ph-hid/src/protocol.rs`：协议分发与端口判链路；`usb_port.rs`：`location_from_vid_pid_serial` / `location_from_vid_pid`；`xinput.rs`：手柄读数与断开语义；
  - `desktop/crates/ph-monitor/src/model.rs`：统一 `DeviceState` / 状态词；`monitor.rs`：在线 / 断连 / 休眠与 24h 历史；`presence.rs`：`tray_present` / `filter_tray_visible`；
  - `desktop/crates/ph-shell/src/{menu.rs,icon.rs,autostart.rs}`：Direct2D 托盘菜单、GDI+ 图标、自启；
  - `desktop/crates/ph-app/src/{settings.rs,shared.rs,main.rs,worker.rs}`：设置模型、界面状态、契约测试、托盘过滤；
  - `desktop/crates/ph-app/ui/dist/{app.js,styles.css,index.html,theme.css,app-icon.png}`：主界面、外观、状态词、拖动、曲线、弹窗、图标；
  - `docs/design/2.3.0-*.md`：图标 / 卡片 / 弹窗选型材料（2.3.0 留档）。
- **本地私有**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/` 不入库。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main`，用 `git pull --no-rebase --no-edit origin main` 合并后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 七、文档检查记录（2026-12-14，2.5.0 收尾）

| 文档 | 处理 |
|---|---|
| `README.md` | 已更新：最新版指向 2.5.0、下载表文件名、测试 305、文档索引；结构覆盖简介 / 功能 / 设备 / 安装 / 使用 / 配置 / 构建测试 / 目录 / 文档 / 版本发布 / 已知限制 / 许可证 |
| `progress.md` | 已重写：2.5.0 状态、6 组与两轮验收、关键决策、待办与阻塞、发布记录、接续要点；2.4.0 及更早细节留在 CHANGELOG / Release Notes |
| `CHANGELOG.md` | 「未发布」改为 `[2.5.0]`，补测试与文档条目、补 2.4.0 / 2.5.0 版本链接 |
| `PROJECT-DESIGN.md` | 第九节改为 2.5.0 已发布、第十节标注已验收；界面范围改为首页 + 五节设置页；2.4.0 的 `keep_visible` 注记标明 2.5.0 退役 |
| `docs/RELEASE_NOTES_v2.5.0.md` | 新建：用户可见变化、兼容性、资产表 |
| `docs/ACCEPTANCE_2.5.0.md` | 新建：10 步验收单与已知取舍 |
| `docs/RUST_2.0_ALIGNMENT.md` | 更新「截至 2.5.0」；历史曲线与设置节数同步现状 |
| `docs/adr/0003-self-drawn-tray-menu.md` | 已在开发中更新：宿主线程 + Direct2D/WIC 方案 |
| `docs/RELEASE_NOTES_v2.0.0`～`v2.4.0`、`docs/ACCEPTANCE_2.2.0`～`2.4.0`、`docs/design/2.3.0-*`、`docs/UI_*`、`docs/flydigi-battery-design.md` | 已检查，无需修改（历史记录 / 选型材料，与现状不冲突） |
| `docs/images/powerhub-devices.png` | 已授权后用无头 Edge 重新渲染并替换为 v2.5.0 首页（标题栏与侧栏版本号同步为 2.5.0）；已检查无本地绝对路径、个人信息或 Token |

## 八、仓库体检与清理清单（2026-12-14，2.5.0 收尾）

- 已确认 `AGENTS.md`、`.workbuddy/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/` 均在 `.gitignore`，未入库。
- 已用 `git grep` 扫描已跟踪文本：无个人绝对路径、用户名、Token 或密钥；命中的 `C:\Users\Me` / `C:\Users\me` 是单测示例路径。
- 已检查 `docs/images/powerhub-devices.png` 与 `docs/design/` 选型图：都是示例设备名与界面，无隐私信息。
- **清理已执行（用户确认后）**：删除 `dist/验证包/`（2.2.2 验证副本）、`%TEMP%\powerhub-update-*.exe`（3 个）、`%TEMP%\powerhub-build-2.2.2.log`、`%TEMP%\ph-test-250.log` 与 `ph-build-250.log`。
- **保留**：`desktop/target/` 构建缓存、`dist/` 当前 2.5.0 安装包、`dist/历史版本/` 全部安装包（含 v2.4.0）、`data/` 与 AppData 项目数据。
- **发布结果**：GitHub Release <https://github.com/Yi-One1/PowerHub/releases/tag/v2.5.0> 已创建；线上资产为 `PowerHub-v2.5.0-setup.exe`（1,305,738 字节，sha256 `1f8c51c9db127b42da374688410c8f4022621f8a8d077bb462c668d5a10327ab`）与 `PowerHub-v2.5.0-portable.exe`（3,487,744 字节，sha256 `5f8029fa14ef854b4b2522599605ae3071a079e647332dadba26b89eac652a43`）。

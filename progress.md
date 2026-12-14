# 项目进展（progress）

> 更新：2026-12-14　版本：**v2.4.0 已发布；工作区另有未发布改动**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.4.0 已发布；本轮 6 组改动（含顺手修复的自启重置）与验收提出的整改已完成，305 项测试通过、clippy 零警告，未升版本、未打包，等待用户复验。2.3.0 及更早的实现细节见 [`CHANGELOG.md`](CHANGELOG.md) 与 [`docs/`](docs/)。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.4.0**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳 `v2.4.0` 由单测锁死 |
| 测试 | `cargo test --workspace` **305 项**（ph-app 102 / ph-core 41 / ph-hid 59 / ph-monitor 37 / ph-shell 66）；clippy 无警告 |
| 未发布 | 6 组改动 + 自启重置修复 + 验收整改 3 项；未升版本、未打包、未推送，等待复验 |
| 发布 | tag `v2.4.0` + GitHub Release：安装版 / 便携版 |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；五节设置页；首页卡片可点开设备弹窗、六点手柄拖动排序；24h 电量曲线 |
| 产物 | `dist/电量中枢PowerHub-v2.4.0-setup.exe`（1,304,339 字节）/ `-portable.exe`（3,486,208 字节）；v2.3.0 移入 `dist/历史版本/` |
| 历史包 | `dist/历史版本/` 保留 v1.7.0 起的全部安装版 / 便携版 |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、本次完成（2.4.0，2026-12-14）

用户一次性提 10 项改动，拆成 6 组，每组「改 → 加测试 → 更新文档 → 本地 commit → 用户验收」。

### 组 1：降噪、刷新图标、关于页居中、关闭按钮悬停

- 删首页计数小字 `#device-subtitle` 与侧栏 `#sync-line`；错误提示从系统对话框改成页内 `.toast`（固定顶部 48px、水平居中、错误 5 秒 / 信息 3 秒、不吃指针）。
- 「立即刷新」图标重画：16 格、1.5 描边、3/4 圆弧 r4.4 + 实心三角箭头。
- 关闭按钮悬停拆成 `.tb-btn:not(.close):hover` 与 `.tb-btn.close:hover` 两档互斥，close 去过渡、按钮内 svg 不吃指针事件，修掉闪两次红。
- 关于页更新行 `.row.update-row` 与 `.row-control` 改垂直居中。

### 组 2：软件图标统一

- 界面图标只有一份来源：`ui/dist/app-icon.png`（由 `docs/design/2.3.0-icons/app-icon-1024.png` 降到 128px，5,191 字节）。
- 标题栏 18px、左栏 26px、关于页产品行 16px 三处改 `<img>`；删 `#ico-battery` 符号；关于页产品行 icon 名 `battery` → `app`。
- 新增契约测试 `app_icon_contract_is_intact`。

### 组 3：卡片密度 + 24 小时曲线

- 「没曲线」根因在数据不在画法：`HISTORY_POINTS=20`、只记变化值、4 次失败清空、detected/offline 置空 → 稳定电量凑不满两点。
- 后端改 `HISTORY_WINDOW_SECS=86_400`、`HISTORY_MAX_POINTS=1_440`、`HistoryPoint=(i64,u8)`，只记变化值并修剪窗口（至少留一个锚点）；sleeping/detected/offline/misses 分支不再清空历史。
- 前端 `chart()` 按 `now−24h` 映射、台阶画线、末点沿到「现在」，单点也画；轴标「24 小时前 / 12 小时前 / 现在」；无历史显示「暂无电量记录」。
- 卡高 214 → 192，曲线 40px + 16px 轴，吃掉中部空白。

### 组 4：卡片六点手柄拖动排序

- 入口只有手柄（卡片左上角 `left/top 8px`、20×20 命中框套 16px 图标），卡片本体点击仍开弹窗；手柄不进 Tab 顺序。
- 语义是**插入**不是互换：按下缓存四格矩形，指针落哪格就插到那一位，其余卡依次后移；顺序按阅读顺序（左上→右上→左下→右下）。
- 落点预览：原卡 `display:none` 让位，格里插虚线 `.drop-slot`，随指针移动；松手前用户始终看得见落点。
- 跟手副本放 `#drag-layer` 里 `cloneNode`，抓取偏移取按下那一刻；指针事件挂 window；拖动中 `renderDevices` 早退，避免 60 秒刷新冲掉 DOM 顺序。
- 后端删 `move_device`，改 `set_device_order` 整份提交（只认已知 id、重复去掉、未提交的补末尾、等于自然顺序就清空自定义）。

### 组 5：手柄恢复

- 链路判不出来：XInput 手柄的 HID 接口不暴露序列号，`location_from_vid_pid_serial` 返回空导致 `apply_port_link` 直接 return。新增 `location_from_vid_pid()`（`RegEnumKeyW` 列 `Enum\USB\VID_xxxx&PID_xxxx` 子键），链路恢复为 `wireless`。
- 卡片消失：手柄闲置休眠 → XInput 读不到 → 判离线 → 5 分钟后按断连收起。改为 `missing_pad()` → `Reading::offline`，配置 `options.keep_visible: true` 的设备不参与收起。
- 状态行：断开写「已断开」（原「未连接」），无电量但在线写「在线」；说明文案改「XInput 不提供电量档位」。
- `shared.rs` 的 `hidden` 也改走 `presence::device_present`（否则界面仍按旧规则隐藏，`37f9318`）。

### 组 6：开机自启默认开

- `Preferences::default()` 的 `autostart` 改 true；启动时偏好为开而 `autostart::is_enabled()` 为假则 `apply(true)` 补写注册表（只补开、不擅自关）。
- 设置页开机自启行 / 「启动与退出」组 / 「启动与关闭」节默认态翻转为「开」（`at_defaults(autostart)`），否则「恢复默认设置」一直显示可点。
- 新增契约测试 `autostart_defaults_to_on`；fixture 三处 `atDefaults` 同步。

### 组 7：收尾（本次）

- 版本按 SemVer 2.0.0 由 `2.3.0` 升 **`2.4.0`**（MINOR：新增拖动排序与 24h 曲线，删除弹窗排序行属兼容调整，无数据格式破坏）。
- 全量测试 294 项 + clippy 零警告；文档重写；仓库体检；打包与 Release。

## 三、关键决策及理由

- **两处小字直接删，不搬家**：页面已经有卡片状态与刷新结果可看，留着只是噪音；用户明确不要「挪到别处」。
- **错误提示改页内 toast**：系统对话框会抢焦点、打断操作；页内条 5 秒自动消失。
- **图标单一来源**：同一枚 PNG 供三处使用，避免 SVG 与图片两种画法漂移；旧符号删掉而不是留着。
- **曲线窗口取 24h**：用户明确要求；数据侧同时改成「只记变化 + 保留锚点」，否则长稳电量仍然画不出线。
- **拖动 = 插入而非互换**：互换在四格里会让顺序变得不可预测；插入语义符合「设备顺序 = 卡片阅读顺序」。
- **必须缓存矩形**：预览重排会改变 DOM 位置，按当前 DOM 判定会漂；用按下时的四格矩形 + 中心距离打平压缝。
- **抓取偏移只算一次**：拖动中重算会让副本瞬移回原格（返工时踩过的坑）。
- **手柄断链按 VID:PID 兜底**：XInput 无序列号是硬件事实，不能靠序列号；Link 判据仍以注册表 `LocationInformation` 为准。
- **断开保留卡片**：用户明确要求「保留，显示已断开」；用配置项 `options.keep_visible` 而不是全局改收起规则，其它设备行为不变。
- **不编造手柄电量**：硬件不输出百分比，只显示链路与状态。
- **自启只补开不擅自关**：避免和用户手动改注册表打架；老配置保持原选择。
- **不引入拖拽第三方库**：PointerEvents + 原生 DOM 足够，几百行可控；也符合「改动精简、拒绝冗余兜底」。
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

- **A**：本机 WebView2 起不来（窗口白屏、日志报「窗口 30 秒内没有就绪」，v2.2.3 便携版同样白屏，`--disable-gpu` 无效）→ 环境问题，不是代码。界面验收走无头 Edge 预览，hover / 拖动 / Tab 圈禁需真机核对。
- **B**：2.2.2 及更早版本自带安装版判定 bug，升级到 2.2.3 及之后必须**手动覆盖安装一次**（历史遗留，发布说明里已写明）。

## 五、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.4.0 | 2026-12-14 | `v2.4.0` | MINOR：降噪、图标统一、卡片密度与 24h 曲线、拖动排序、手柄保留、开机自启默认开 |
| v2.3.0 | 2026-12-14 | `v2.3.0` | MINOR：托盘菜单跟光标、图标体系重做、首页设备卡 C 设备优先、设备设置移入卡片弹窗 |
| v2.2.3 | 2026-12-13 | `v2.2.3` | PATCH：安装版识别修复；窗口按钮 / 左栏图标 / 白底入口 / 「首页」命名 |

- 完整历史（含 2.2.2 / 2.2.1 / 2.2.0 / 2.1.0 / 2.0.0 与 1.x 归档说明）见 [`CHANGELOG.md`](CHANGELOG.md)。
- 最新 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.4.0>
- 发布说明：[`docs/RELEASE_NOTES_v2.4.0.md`](docs/RELEASE_NOTES_v2.4.0.md)；验收单：[`docs/ACCEPTANCE_2.4.0.md`](docs/ACCEPTANCE_2.4.0.md)。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 六、接续要点

- **跑测试**：`cd desktop` → `cargo test --workspace`（**294 项**）；静态检查 `cargo clippy --workspace --all-targets -- -D warnings`。
  若 `cargo` 不在 PATH 里，用装了 Rust 的那台机器上的 `cargo\bin` 绝对路径，别把本机路径写进仓库。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口；`--id <设备 id>` 单台。
- **启动**：右键仓库根 `1. 一键启动预览.ps1`，或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 改名进 `dist/`）；原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。
- **改前端后必须重新构建**：`build.rs` 跟踪 `ui/dist`，安装包资源是编译期嵌入的；只替换 exe 旁的文件不会生效。
- **界面预览**：`pwsh -NoProfile -File scripts\preview-shot.ps1 -Out .screenshots\preview.png`（深色加 `-Theme dark`，`-Page settings`，`-Click "<选择器>"`，`-Drag "<id>,<dx>,<dy>"`，`-Hold` 只拖不松手）。
  拖动那组必须配 `-Width 920 -Height 640 -Scale 1`，否则无头模式滚动条会把网格挤成单列，看起来像「拖动失效」；<10 KB 判白屏失败。
- **契约测试位置**（都在 `ph-app/src/main.rs`）：
  - `device_dialog_contract_is_intact`；`device_drag_order_contract_is_intact`（断言 `nearestSlot` / `startSlotBox` / `applyDropPreview` / `cacheSlots` / `drop-slot` / `drag-layer`，且不含 `move_device` / `swapCards`）；
  - `gamepad_link_contract_is_intact`（`location_from_vid_pid` / `keep_visible` / `已断开`）；`autostart_defaults_to_on`；`app_icon_contract_is_intact`；`settings_page_contract_is_intact`；`history_point_serializes_as_pair`。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则（内置模板，改完要同步 `data/devices.json`）；
  - `desktop/crates/ph-core/src/config.rs`：三层合并与协议刷新；`prefs.rs`：偏好默认值；
  - `desktop/crates/ph-hid/src/protocol.rs`：协议分发与端口判链路；`usb_port.rs`：`location_from_vid_pid_serial` / `location_from_vid_pid`；
  - `desktop/crates/ph-monitor/src/monitor.rs`：在线 / 断连 / 休眠与 24h 历史；`presence.rs`：`device_present` / `keep_visible`；
  - `desktop/crates/ph-shell/src/{menu.rs,icon.rs,autostart.rs}`：托盘菜单、托盘三态、自启；
  - `desktop/crates/ph-app/src/{settings.rs,shared.rs,main.rs}`：设置模型、界面状态、契约测试；
  - `desktop/crates/ph-app/ui/dist/{app.js,styles.css,index.html,app-icon.png}`：主界面、拖动、曲线、弹窗、图标；
  - `docs/design/2.3.0-*.md`：图标 / 卡片 / 弹窗选型材料（2.3.0 留档）。
- **本地私有**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/` 不入库。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main`，用 `git pull --no-rebase --no-edit origin main` 合并后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 七、文档检查记录（2026-12-14，2.4.0 收尾）

| 文档 | 处理 |
|---|---|
| `README.md` | 已更新：最新版指向 2.4.0、下载表、功能（拖动排序 / 24h 曲线 / 自启默认开）、测试 294、首页截图换 2.4.0 |
| `progress.md` | 已重写：2.4.0 状态、六组、决策与理由、待办 / 阻塞、接续要点；2.3.0 细节移入 CHANGELOG |
| `CHANGELOG.md` | 新增 2.4.0 段（新增 / 变更 / 修复 / 退役 / 文档），历史条目原样保留 |
| `PROJECT-DESIGN.md` | 第八节「2.4.0 进行中」改已发布；新增页头降噪、页内提示、图标统一、卡片密度、24h 曲线、拖动排序、手柄链路、自启默认开八条 |
| `docs/RELEASE_NOTES_v2.4.0.md` | 新建：六组用户可见变化、兼容性、资产表 |
| `docs/ACCEPTANCE_2.4.0.md` | 新建：12 步验收单与已知取舍 |
| `docs/RELEASE_NOTES_v2.3.0.md`、`docs/ACCEPTANCE_2.3.0.md` 及更早发布说明 / 验收单 / ADR / 选型材料 | 已检查，无需修改（历史记录，与现状不冲突） |

## 八、2.4.0 分组明细

| 组 | 范围 | 状态 | 提交 |
|---|---|---|---|
| 1 | 页头/侧栏降噪 + 页内提示、刷新图标、关于页居中、关闭按钮悬停 | 已验收 | `6936dd1` |
| 2 | 软件图标统一、删旧符号 | 已验收 | `8e1583e` |
| 3 | 卡片密度 + 24h 曲线 | 已验收 | `9a392db` |
| 4 | 六点手柄拖动排序（插入语义 + 落点预览，两次返工） | 已验收 | `85d3da8` / `bd40fe2` / `a39751d` |
| 5 | 手柄链路兜底 + 断开保留「已断开」 | 已验收 | `636c6b5` / `f39d0c3` / `37f9318` |
| 6 | 开机自启默认开 | 已验收 | `1285f41` |
| 7 | 收尾：升 2.4.0、文档、测试、打包发布 | 本次 | 见本节末 |

**踩坑（供后续参考）**：

- 无头 Edge 若布局退成单列，`-Drag` 永远「拖不动」：指针落在自己卡内；拖动截图必须 `-Scale 1 -Width 920 -Height 640`。
- 预览脚本一次性改了未提交的 `app.js`，再用 `git checkout` 还原，把整份拖动重写丢掉；改未提交文件前先 commit 或备份。
- `gap: 10px` 违反 4px 网格契约（契约测试逐行扫 CSS）。
- 夹具缺 `settings` 字段时 `renderSettings` 早退，首页重置按钮永远灰着，容易误判成代码 bug。

## 九、未发布改动（2026-12-14）

用户提出 6 项改动，按「改 → 加测试 → 更新文档 → 本地 commit」推进；另顺手修复了验收中发现的「启动与关闭」恢复默认不回默认值问题。**未升版本、未打包、未推送**，等待用户验收后再按安排收尾。

| 组 | 内容 | 提交 |
|---|---|---|
| 1 | 托盘右键菜单：补窗口类箭头光标 + 显式 `SetCursor`；入场动画去掉逐帧 GDI+ 重绘，只移动窗口 | `ddd5117` |
| 2 | 设备状态统一：新增 `DeviceState` 与优先级，卡片 / 托盘 / 日志共用一套词；未扫描显示「等待首次扫描」 | `acb101c` |
| 3 | 设置 → 外观：主题区按 Barline 对齐（磁贴悬停、色块悬停放大、选中描边、亮色与柔和强调色分离、去掉行说明）；导航「显示与主题」改名「外观」 | `0073f97` |
| 4 | 光标语义：内容区可点控件手型、标题栏按钮箭头、输入 I 形、拖动柄 `grab` / `grabbing` | `aff65f8` |
| 5 | `1. 一键启动预览.ps1`：关闭所有 PowerHub（含安装版）、调试构建、实时跟随日志、终端与软件互相退出 | `6594383` |
| 6 | 顺手修复：设置「启动与关闭」恢复默认时，开机自启回到默认「开」，并只在需要时同步注册表 | `cfc88b3` |

### 关键实现与理由

- **托盘卡顿 / 转圈**：根因有两处——菜单窗口类没有 `hCursor`，以及入场动画每帧重新 `render(255)` 走一遍 GDI+。现在窗口类挂 `IDC_ARROW`，显示 / 聚焦 / 入场结束后显式 `SetCursor`；入场只移动窗口，不再逐帧重绘。实测 21 帧 / 181 ms / 单帧最慢 1 ms。
- **设备状态只统一显示层**：`DeviceState` 优先级固定为 `Offline > Sleeping > Charging > Low > Online > Normal`；`Snapshot::state()` 是唯一判定，`state_label()` / `status_text()` 与托盘充电态都走它。硬件能力差异保留：手柄不输出电量、无链路设备只显示「已断开」、未扫描显示「等待首次扫描」。
- **主题双轨**：色块用 Barline 的五套亮色（`--raw-*`），实际着色用对应的柔和色（`--accent`）；磁贴悬停改 `--nav-hover` + `--line-strong`，色块悬停 `scale(1.06)`，选中只描边不改尺寸，禁用只淡化色块。Barline 源码只读参考，未修改。
- **光标按主流做法**：内容区 `button:not(:disabled):not(.tb-btn)`、`[role="button"]`、可用的滑块 / 颜色输入为手型；标题栏 `.tb-btn` 保持箭头；禁用态回箭头；文本输入 I 形；拖动柄 `grab`，拖动中 `grabbing`。
- **预览脚本生命周期**：PowerShell 用 Job Object（`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`）绑定子进程；日志用 300 ms 轮询 + `FileShare.ReadWrite` 跟随，不阻塞 `Get-Content -Wait`；脚本文件保持 UTF-8 BOM + CRLF。e2e 已验证「软件退出 → 终端退出」与「终端关闭 → 软件退出」两个方向。
- **自启恢复默认**：`reset_prefs_section("startup")` 改读 `Preferences::default()`；`reset_section` 先算新偏好，只有 `autostart` 真变化时才写注册表，避免无意义写入。

### 文档与 skill

- 仓库内：README（外观、状态词、预览脚本、303 项测试）、CHANGELOG「未发布」段、PROJECT-DESIGN 第九节、`scripts/fixtures/preview-state.json`。
- 仓库外：`C:\Users\caihongyi\.agents\skills\win11-desktop-ui-standards\SKILL.md`（主题区、光标语义、反模式）；`references\acceptance-checklist.md`（主题项更新，新增第 38 条光标语义，共 38 条）。

### 验收与收尾

- 状态：**等待用户逐项验收**；验收有问题先修，用户回复「没问题」后再按用户安排做收尾（升版本 / 打包 / 发布等）。
- 注意：e2e 测试预览脚本时关闭了本机正在运行的安装版 PowerHub，测试后未自动重启。

## 十、验收整改（2026-12-14）

首轮验收提出 3 项问题，均已修复并补测试：

| 项 | 问题 | 处理 |
|---|---|---|
| 1 | 托盘右键菜单弹出慢、鼠标短暂转圈、入场动画分两段 | 菜单改回在宿主消息循环线程创建（去掉每次右键新建线程）；启动预热 COM / Direct2D / 窗口类 / 字体；文案一次测量；入场 / 收起每帧只调 `UpdateLayeredWindow` 的 `pptDst`，不再逐帧 `SetWindowPos`；窗口类 + `WM_SETCURSOR` 都强制箭头光标 |
| 2 | 首页始终显示卡片，但断开设备不在托盘 | 按用户确认：**首页卡片始终保留**（含已断开、已停用），**托盘图标按「断连多久后收起」设置自动收起**；`options.keep_visible` 退役，所有设备统一按设置收起；设置文案改为「只影响托盘图标」 |
| 3 | 预览脚本步骤文字颜色 | `[1/4]`～`[4/4]` 等步骤标题改用青色 `Cyan`；保留 BOM + CRLF |

- 契约测试更新：`tray_menu_cursor_and_entrance_contract_is_intact`（宿主线程、`present_at`、`WM_SETCURSOR`、`warm_up`、SetWindowPos 只调用一次）；`gamepad_link_contract_is_intact`（首页不按 `hidden` 过滤、托盘走 `filter_tray_visible`、`keep_visible` 退役）；`preview_script_is_utf8_bom_and_crlf`（5 处青色步骤）。
- 新增测试：`tray_icon_auto_hides_offline_device_after_configured_time`、`legacy_keep_visible_option_no_longer_keeps_tray_icon`、`home_keeps_all_devices_after_tray_auto_hide_expires`。
- 复验补充：托盘菜单圆角与 Barline 观感不一致，先试过 GDI+ `PixelOffsetModeHighQuality` 仍不够圆润；最终把菜单绘制整体改为与 Barline 相同的 Direct2D + DirectWrite + WIC（7 层贴边阴影、`FillRoundedRectangle` 圆角卡片、1px 描边，圆角半径仍 8px），契约测试锁住 Direct2D 方案且不再用 GDI+ 画菜单。
- 状态：**等待用户复验**；复验通过后再按用户安排收尾。

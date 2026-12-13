# 项目进展（progress）

> 更新：2026-12-14　版本：**v2.3.0 已发布**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.3.0 五个组全部落地、测试通过、已打包发布。2.2.3 及更早的历史见 [`CHANGELOG.md`](CHANGELOG.md)。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.3.0**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳由单测锁死 |
| 测试 | `cargo test --workspace` **283 项**（ph-app 87 / ph-core 41 / ph-hid 57 / ph-monitor 33 / ph-shell 65）；clippy 无警告 |
| 发布 | tag `v2.3.0` + GitHub Release：安装版 / 便携版 |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；五节设置页；首页设备卡可点开设备弹窗；自绘托盘菜单 |
| 产物 | `dist/电量中枢PowerHub-v2.3.0-setup.exe`（1,298,493 字节）/ `-portable.exe`（3,481,088 字节）；v2.2.3 移入 `dist/历史版本/` |
| 历史包 | `dist/历史版本/` 保留 v1.7.0 起的全部安装版 / 便携版 |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、本次完成（2.3.0，2026-12-14）

### 组 1：托盘菜单锚点与页头整理

- 托盘菜单从「吸最近屏幕角」改为**光标锚点 → 越界翻对侧 → 夹回工作区**，单次决策不迭代（9 情形单测），避免边缘振荡。
- 删掉首页「X 台暂无电量」pill（全页唯一 22px 非 4 网格刻度高度随之消失）；文案由副标题承担。
- 「立即刷新」移到页头动作区，顺序 `[立即刷新] [恢复默认设置]`，恢复默认保持最右。

### 组 2：图标体系

- **软件图标**：`#0067c0` 圆角方 + 白色 270° 环 + 环内闪电；`icon.ico` 九帧（16–256）由同一枚 1024 母版降采样，任何尺寸都不丢闪电；`python3 scripts/make-ico.py` 可重跑。
- **托盘三态**：环 / 条 / 数字按设备单独选，`worker.rs` 从 `prefs.style_for_device()` 取（此前设置里的样式只作用于卡片）。
- **点亮规则**：走完整段才亮 = `floor(level × count / 100)`；旧的 `ceil` 让 100 与 88 逐像素相同。
- **数字**：真字体 Segoe UI Variable Small，两位补零，100 画勾，字体缺失回落点阵表。
- **条形**：用户指定加电池外壳 + 电极（推翻 2.2.0「去外壳」结论），外壳与电极用设备色。
- **顶满但不贴边**：环段心 6.6、段 4.1×1.85、间隙 1.08；条外壳 12.55×10.4、电极 1.4×3.0；数字徽 15.2。硬指标：最外圈 alpha ≤112/128。
- 退役「托盘图标显示电量数字」开关与 `tray_show_percent` 偏好。

### 组 3：首页设备卡（C 设备优先）

- 卡 307×214、padding 20；顶行 = 24px 类型图标 + 名称 20/28 Display 600（单行 ellipsis）+ 右侧 72px 电量块（20/28 数字 + 72×4 细计条）。
- meta 行「类型 · 链路」+「● 状态」（前端按 offline / charging / low / sleeping / normal 推导中文状态）；sparkline 20px（线 1.5、面积 8%）；detail 贴底。
- hover 换底色并浮出「打开设备设置 ›」；`:focus-visible` 用 `outline: 2px solid var(--accent)`（阴影令牌测试禁 box-shadow）。
- 卡片三态（环 / 条 / 数字）退役，`device.style` 只作用于托盘；旧 `.gauge` / `.status-chip` / `.link-tag` / `.bar-*` 全删。
- 四枚类型图标（鼠标 / 键盘 / 耳机 / 手柄）按 twbs/icons 轮廓重描，不复制路径数据；经三轮像素级规格微调定稿：
  鼠标胶囊 3:5、滚轮短线接顶占高 1/3；键盘四键线各 1.5 长、间距 2、整体居中；手柄机身 ×1.4（宽:高≈1.8:1）、左 1/3 十字键、右 2/3 空心圆 r1.2。

### 组 4：删设置「设备」节 + 卡片弹窗

- 设置六节减为五节（监测 / 显示 / 启动 / 数据 / 关于）；设备五项移入首页卡片弹窗。
- 弹窗方案 **A 居中对话框**：480px + 暗遮罩，复用 `.modal` 基建；标题 = 类型图标 + 设备名 + 关闭，副标题 = 型号 · 类型 · 链路。
- 行为对齐 radix dialog 规范（MIT，只借规范）：焦点进弹窗、Tab 圈禁、Esc / 遮罩 / 关闭 / 完成都关、关后焦点回卡片。
- 卡片 `role="button"` + `tabindex="0"`，点击 / Enter / Space 打开；停用后弹窗自关，卡片留首页变灰标「已停用」可再点开（删节后这是唯一的启用入口）。
- 单台「恢复默认」走二次确认：清颜色 / 样式 / 排序 / 托盘隐藏并重新启用。首页「恢复默认设置」改读 `state.prefs` 四个覆盖键判空，不再依赖设备节。

### 组 5：收尾

- 版本按 SemVer 2.0.0 由 `2.2.3` 升至 **`2.3.0`**（MINOR：新增卡片弹窗交互，无破坏性变更）。
- 全量测试 283 项 + clippy 零警告；文档同步；仓库体检；打包与 Release。

## 三、关键决策及理由

- **版本 2.3.0 是 MINOR**：新增了卡片可点与设备弹窗这一功能面，配置、数据格式与设备规则不变，向后兼容。
- **托盘菜单跟光标**：吸最近屏幕角在双屏 / 任务栏靠边时经常弹到离手很远的位置；翻转为单次决策，不迭代以免边缘振荡。
- **软件图标九帧全带闪电**：用户硬要求；16px 也保留闪电，靠同一母版面积平均降采样保证不糊。
- **点亮规则用 floor**：`ceil` 会让 100% 与 88% 画得一模一样（实测差 0 像素），「走完整段才亮」符合电量语义。
- **托盘数字用真字体**：设计系统要求字体以官方为准，手画骨架方案作废；≤12px 取 Small 光学尺寸。
- **条形加外壳**：用户取舍，接受与系统电池图标形似；外壳与电极用设备色，浅色任务栏不消失。
- **首页用 C 设备优先**：设备名与类型是识别主键，电量退到右侧细计条，2×2 一屏不滚动。A 读数优先、B 状态优先落选。
- **类型图标按 twbs 重描**：只用轮廓与网格，不复制路径数据，保持 MIT 干净。
- **设备弹窗选 A 居中**：与现有二次确认弹窗同族，基建全复用，代码最少，行宽不折行。B 抽屉占 41% 宽度、C 锚定浮层要新写翻转与焦点逻辑，都不划算。
- **首页重置读 prefs**：不为一个按钮留空壳设备节（数据源 b）。
- **停用设备留首页变灰**：否则删掉设置设备节后用户没有任何重新启用入口。
- **GitHub 先行**：任何功能先查现成开源项目，按协议直接用 / 改了用 / 作参考；本项目始终 MIT，GPL / AGPL / MPL 只借思路。本轮调研 tabler(MIT)、tremor(Apache-2.0)、shadcn(MIT)、twbs/icons(MIT)、radix(MIT)、Solaar(GPL-2.0 只借思路)。
- **资产名不加架构段**：更新器按 `PowerHub-v<版本>-setup.exe` 精确匹配，加 `-x64` 老客户端就认不出新包；架构写进发布说明。
- **发布不生成 `.sha256`**：哈希统一取 GitHub Release 资产 digest。
- **设计基线**：Fluent 2 / Win11；例外登记在 `PROJECT-DESIGN.md`；改值顺序固定：先文档 → 再令牌 → 最后测试。

## 四、未完成待办与阻塞项

### 待办

1. **设备管理 UI**：新增设备 / 自动发现 / 删除恢复仍只能手改 `devices.json`（1.x 有 `discovery.py` 可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；界面预览靠 `scripts/fixtures/preview-state.json` 夹具。
3. **干净机安装 / 卸载验证**：只验证过 NSIS 构建与 VERSIONINFO，未在干净系统跑完整流程。
4. **代码签名**：未签名，SmartScreen 会提示未知发布者。
5. **可能的后继能力**：每设备独立阈值、诊断包导出、tag → CI 自动构建。
6. 16px 托盘图标的段缝只有约 1.08px，24px 下更细更点状；是否按尺寸分档尚未决定。

### 阻塞项

- **A**：本机 WebView2 起不来（窗口白屏、日志报「窗口 30 秒内没有就绪」，同仓库 v2.2.3 便携版同样白屏，`--disable-gpu` 无效）→ 判定为环境问题，不是代码。界面验收只能走无头 Edge 预览，hover / focus / Tab 圈禁这类动态观感需真机核对。
- **B**：2.2.2 及更早版本自身带安装版判定 bug，升级到 2.2.3 及之后必须**手动覆盖安装一次**，自动更新跨不过去（历史遗留，已在发布说明中写明）。

## 五、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.3.0 | 2026-12-14 | `v2.3.0` | MINOR：托盘菜单跟光标、图标体系重做、首页设备卡 C 设备优先、设备设置移入卡片弹窗 |
| v2.2.3 | 2026-12-13 | `v2.2.3` | PATCH：安装版识别修复；窗口按钮 / 左栏图标 / 白底入口 / 「首页」命名 |
| v2.2.2 | 2026-12-13 | `v2.2.2` | PATCH：数据页动作归行、导航竖条、间距 / 图标 / 胶囊对齐 |

- 完整历史（含 2.2.1 / 2.2.0 / 2.1.0 / 2.0.0 与 1.x 归档说明）见 [`CHANGELOG.md`](CHANGELOG.md)。
- 最新 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.3.0>
- 发布说明：[`docs/RELEASE_NOTES_v2.3.0.md`](docs/RELEASE_NOTES_v2.3.0.md)；验收单：[`docs/ACCEPTANCE_2.3.0.md`](docs/ACCEPTANCE_2.3.0.md)。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 六、接续要点

- **跑测试**：`cd desktop` → `cargo test --workspace`（**283 项**）；静态检查 `cargo clippy --workspace --all-targets -- -D warnings`。
  若 `cargo` 不在 PATH 里，用装了 Rust 的那台机器上的 `cargo\bin` 绝对路径，别把本机路径写进仓库。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口。
- **启动**：右键仓库根 `1. 一键启动预览.ps1`，或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 改名进 `dist/`）；原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。
- **改前端后必须重新构建**：`build.rs` 跟踪 `ui/dist`，安装包资源是编译期嵌入的；只替换 exe 旁边的文件不会生效。
- **界面预览**：`pwsh -NoProfile -File scripts\preview-shot.ps1 -Out .screenshots\preview.png`（深色加 `-Theme dark`）；
  Edge 无头渲染 `ui/dist`，注入 `__TAURI__` 桩与 `scripts/fixtures/preview-state.json`；<10 KB 判白屏失败。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则；
  - `desktop/crates/ph-core/src/config.rs`：三层合并与协议刷新；
  - `desktop/crates/ph-hid/src/protocol.rs`：协议分发与端口判链路；
  - `desktop/crates/ph-monitor/src/monitor.rs`：在线 / 断连 / 休眠与历史；
  - `desktop/crates/ph-shell/src/menu.rs`：自绘托盘菜单（光标锚点）；
  - `desktop/crates/ph-shell/src/icon.rs`：托盘三态绘制（环 / 条 / 数字）；
  - `desktop/crates/ph-app/src/settings.rs`：设置节模型（五节，无设备节）；
  - `desktop/crates/ph-app/src/shared.rs`：界面状态、设置写入、`reset_device`；
  - `desktop/crates/ph-app/src/main.rs`：契约测试（含版本、网格、弹窗与预览脚本约束）；
  - `desktop/crates/ph-app/ui/dist/`：主界面、设备弹窗与设置页；
  - `docs/design/2.3.0-*.md`：本轮三份选型材料（图标 / 卡片 / 弹窗）。
- **本地私有**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/` 不入库。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main`，用 `git pull --no-rebase --no-edit origin main` 合并后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 七、文档检查记录（2026-12-14，2.3.0 收尾）

| 文档 | 处理 |
|---|---|
| `README.md` | 已更新：最新版指向 2.3.0、下载表、功能描述（五节设置 + 设备弹窗）、测试项数 283、首页截图换为 2.3.0 版 |
| `progress.md` | 已重写：2.3.0 现状、五个组、决策与理由、待办 / 阻塞、接续要点；2.2.3 及更早细节移入 CHANGELOG |
| `CHANGELOG.md` | 新增 2.3.0 段（按「新增 / 界面 / 修复 / 文档 / 测试」分组）；历史条目原样保留 |
| `PROJECT-DESIGN.md` | 第七节「2.3.0 进行中」改为已发布；补充设备弹窗、停用留首页、设置节数三条 |
| `docs/RELEASE_NOTES_v2.3.0.md` | 新建：五个组的用户可见变化、兼容性、资产表 |
| `docs/ACCEPTANCE_2.3.0.md` | 新建：12 步验收单与已知取舍 |
| `docs/RELEASE_NOTES_v2.0.0.md` | 顶部「最新版本」链接改指 2.3.0 与 CHANGELOG |
| `docs/RUST_2.0_ALIGNMENT.md` | 「截至」版本改 2.3.0，标注能力描述仍适用 |
| `docs/design/2.3.0-*.md` | 保留为选型材料（含落选方案），不合并进设计主文档 |
| `docs/ACCEPTANCE_2.2.*.md`、`docs/RELEASE_NOTES_v2.2.*.md`、`docs/adr/*`、`docs/UI_*.md`、`docs/flydigi-battery-design.md` | 已检查，无需修改（历史记录，内容与现状不冲突） |

## 八、2.3.0 分组明细

| 组 | 范围 | 状态 | 提交 |
|---|---|---|---|
| 1 | 托盘菜单跟随光标；删首页胶囊；「立即刷新」移到页头 | 已验收 | `9eda2e9` |
| 工具 | 无头 Edge 页面预览截图链路 | 已完成 | `6d8749c` |
| 2 | 图标体系：软件图标 + 托盘三态（含「图标太小」返工） | 已验收 | `ac88412` → `771e9c8` → `5aa3e55` |
| 3 | 首页设备卡重设计（C 设备优先）+ 类型图标三轮微调 | 已验收 | `e6b3c52` → `62daa1e` → `558488c` → `675e4bc` → `a4359d0` |
| 4 | 删设置「设备」节 + 首页卡片弹窗（方案 A + 数据源 b） | 已验收 | `86c271a` |
| 5 | 收尾：升 2.3.0、文档、测试、打包发布 | 本组 | 见本节末 |

### 组 2 踩坑（供后续参考）

- `GdipDrawString` 的布局矩形会裁切（矩形给成方徽内缩框时 16px 只剩一位数字）。
- `inside_rounded_rect` 在圆角 = 半宽时因 f32 ulp 差 panic。
- 实测旧版墨迹只占画布 75% / 62% / 87%，不是系统缩放问题。

### 组 4 踩坑（供后续参考）

- `gap: 10px` 违反 4px 网格契约 → 改 8px（契约测试在 `main.rs` 里逐行扫 CSS）。
- 夹具缺 `settings` 字段时 `renderSettings` 直接早退，首页重置按钮会永远灰着——后端有、夹具没有，容易误判成代码 bug。
- 会话内旧文件视图缓存会导致键名误判（`offline_hide_days` 实为 `offline_hide_seconds`），以 HEAD 与磁盘实测为准。

## 九、2.4.0 改造（进行中，2026-12-14 起）

> 用户逐项提需求、逐组验收：每组做完加测试 → 更新文档 → 本地 commit → 用户核对「没问题」后才进下一组。

| 组 | 范围 | 状态 | 提交 |
|---|---|---|---|
| 1 | 页头/侧栏降噪 + 页内临时提示、刷新图标重画、关于页更新行居中、关闭按钮悬停只留一条来源；顺带同步 `MEMORY.md` 与 2.3.0 验收单 | 已提交，待验收 | `6936dd1` |
| 2 | 软件图标统一：界面两处仍用旧内联电池符号，换成新图标并删旧符号 | 已提交，待验收 | `8e1583e` |
| 3 | 卡片密度与 24h 电量曲线（`HISTORY_POINTS=20` 且只记变化值，是曲线缺失根因） | 未开始 | — |
| 4 | 卡片六点手柄拖动排序，删弹窗排序行与上下移按钮 | 未开始 | — |
| 5 | 手柄恢复：先诊断（`last_seen` 停在 11 月下旬 + 断连 5 分钟自动收起） | 未开始 | — |
| 6 | 开机自启默认改开（仅新装生效，老配置保持原选择） | 未开始 | — |

**分组 1 关键口径**：

- 两处常驻小字整体删除，不搬家；错误提示改页内临时条（错误 5 秒、信息 3 秒）。
- 刷新图标定稿：16 格、1.5 描边、3/4 圆弧 r4.4 + 实心三角箭头（对比四版后选定）。
- 关闭按钮：悬停规则从两条拆成互斥两档，关闭档去掉过渡，按钮内 svg 不吃指针事件。
- 预览脚本新增 `-Page` / `-Click`，可截设置分节与后续弹窗，不必每次手工找入口。

**分组 2 关键口径**：

- 界面图标只有一份来源：`ui/dist/app-icon.png`（1024 母版降到 128px），标题栏 18、左栏 26、关于页产品行 16；旧 `ico-battery` 符号彻底删除。
- 关于页产品行的图标名从 `battery` 改为 `app`，前端遇到 `app` 走 `<img>`，其余图标仍走内联 sprite。

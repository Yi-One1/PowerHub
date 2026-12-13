# 项目进展（progress）

> 更新：2026-12-13　版本：**v2.2.3**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.2.3 已发布（tag + GitHub Release）；工作区干净，无未提交改动。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 本文件是给「下一次会话」的交接单：先读第一、三、四、六节。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.2.3**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳由单测锁死 |
| 测试 | `cargo test --workspace` **258 项**（ph-app 82 / ph-core 40 / ph-hid 57 / ph-monitor 33 / ph-shell 46）；clippy 无警告 |
| 发布 | tag `v2.2.3` + GitHub Release：安装版 / 便携版 |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；六节设置页；自绘托盘菜单；左栏每项带图标 |
| 产物 | `dist/电量中枢PowerHub-v2.2.3-setup.exe`（1,292,260 字节）/ `-portable.exe`（3,477,504 字节） |
| 历史包 | `dist/历史版本/` 保留 v1.7.0 起的全部安装版 / 便携版，含 v2.2.2 |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、本次完成（2.2.3，2026-12-13）

### 安装版识别修复（本版核心）

- **症状**：安装版 2.2.2 的「关于」页显示 **便携版**；检查更新只打开发布页，只能手动下载安装包。
- **根因一**：扫描卸载项时只把子键名交给 `RegOpenKeyExW`，缺
  `Software\Microsoft\Windows\CurrentVersion\Uninstall\` 前缀，实际打开的是不存在的 `HKCU\PowerHub`。
- **根因二**：NSIS 把 `InstallLocation` 写成带引号的 `"D:\…\PowerHub"`，未去引号就比较，永远不相等。
- **修正**：子键补全路径；读回值去空白 / 外层引号 / 尾部分隔符；收集全部卸载记录后逐条比对；
  覆盖目标改用 `current_exe()`，不再信任注册表里可能过期的目录。
- **测试**：新增 4 条（254 → **258**）：子键全路径、去引号、带引号形态匹配、多条记录任一命中。
- **升级路径**：2.2.2 及更早版本自身带 bug，检查更新只会打开发布页；本版需手动覆盖安装一次，
  之后恢复静默自动更新。

### 界面细节

- **标题栏三按钮**：图标改画在 16 格、1.3 描边；热区仍 46×40（原先 24 格缩到 16px 只有 0.8px）。
- **「恢复默认设置」**：从 24px 紧凑档回到 32px 标准白底按钮，首页与设置各节同步；`.btn.ghost` 已无引用，删除。
- **左栏图标**：首页加房子图标；设置六节各一枚（脉冲 / 调色板 / 电源 / 双设备 / 数据库 / 信息）；
  返回与搜索一并收进 16 格、1.5 描边；未选中 85% 不透明，选中取强调色。
- **左栏入口**：设置与返回改白底 + 1px 描边；设置图标换成参考项目的 24 格、1.8 齿轮。
- **命名**：主界面导航项与页头统一「首页」；设置页「设备」节保持原名，空态仍指向「设置 → 设备」。

### 发布与文档

- **版本**：按 SemVer 2.0.0 从 `2.2.2` 升至 **`2.2.3`**（PATCH；配置、数据、设备规则不变）。
- **文档**：新增 `CHANGELOG.md`、`docs/RELEASE_NOTES_v2.2.3.md`、`docs/ACCEPTANCE_2.2.3.md`；
  README 补文档索引与安装版判定规则；`PROJECT-DESIGN.md` 第六节改记为 2.2.3。
- **产物**：2.2.2 安装包移入 `dist/历史版本/`；2.2.3 的两份产物留在 `dist/`。

### 上传前仓库体检

- **跟踪范围**：90 个文件；`data/`、`dist/`、`.screenshots/`、`.workbuddy/`、项目级 `AGENTS.md` 均未入库。
- **隐私扫描**：无 Token、密钥、邮箱、手机号、真实姓名；文档里的本机绝对路径已清理。
- **发现并修掉**：`desktop/.cargo/config.toml` 曾把本机 MSVC / Windows SDK 库路径写死；
  更新器测试里也用了真实的安装目录。两处都改成通用写法，
  并在本机清空 `LIB` 后重跑 258 项测试，链接正常。
- **大文件**：跟踪文件均小于 2 MB；截图只有一张界面图，不含用户名或其它窗口。

## 三、关键决策

- **版本 2.2.3 是 PATCH**：只改界面细节与更新判定，没有不兼容变更，也没有新增功能面；沿用 2.2.2 的 PATCH 口径。
- **资产名不加架构段**：更新器按 `PowerHub-v<版本>-setup.exe` **精确匹配**，加 `-x64` 会让 2.2.2 客户端认不出新包；
  架构信息写进发布说明。便携版同样保持单文件 `.exe`，不改成 zip。
- **安装版判定**：注册表卸载项可能是多条，必须全部收集后逐条比对；路径先洗掉引号再比较；
  覆盖安装的目标永远是当前运行的 exe，避免旧记录指向过期目录。
- **升级提示必须写清**：2.2.2 不会自动升到 2.2.3（它自己认不出安装版），发布说明与验收单都标了「手动覆盖一次」。
- **启动脚本**：只保留 `1. 一键启动预览.ps1`（UTF-8 BOM + CRLF，5.1 / 7 均可）；不重启资源管理器；只编译调试版。
- **发布命名**：`电量中枢PowerHub-v<版本>-setup.exe` / `-portable.exe`；GitHub 自动剥掉中文；不生成 `.sha256`，
  哈希统一取 Release 资产 digest。
- **设计基线**：Fluent 2 / Win11；标题栏 40、图标 18、卡片 12、对话框 8、控件 6、紧凑按钮 24 等例外登记在
  `PROJECT-DESIGN.md`；改值顺序固定：先文档 → 再令牌 → 最后测试。
- **字体**：正文 14/20 `Segoe UI Variable Text`；辅助 12/16 `Small`；大标题 20/28 `Display`；
  字重只用 400 / 600；普通数值 `tabular-nums`，等宽只给版本号、路径、颜色值。
- **主题**：跟随系统 / 浅色 / 深色 / 自定义 + 五套主题色；见 [ADR-0001](docs/adr/0001-retire-glass-backgrounds.md)。
- **每设备托盘图标**：保留，偏离规范 §9「托盘与 exe 共用同一个 .ico」；见 [ADR-0002](docs/adr/0002-per-device-tray-icons.md)。
- **托盘菜单**：自绘分层窗口，不用原生 `TrackPopupMenuEx`；见 [ADR-0003](docs/adr/0003-self-drawn-tray-menu.md)。
- **设置页**：全部由后端 `SettingsModel` 驱动；行内附加按钮由 `Control.extras` 提供，前端不写死。
- **更新器**：安装版下载 `PowerHub-v<版本>-setup.exe`、校验 GitHub digest（缺失时回退同名 `.sha256`）、
  静默安装并重启；便携版只打开发布页；10 分钟节流、失败 60 秒退避。
- **数据目录**：默认跟着程序走；「更改…」写 `%APPDATA%\BatteryGlass\data_dir.txt` 外部覆盖，重启生效。
- **设备规则**：仓库根 `config/devices.json` 为内置模板；用户层在 `<数据目录>\devices.json`；
  内置 `version` 变化时整体刷新 `protocol` 段。

## 四、未完成待办与阻塞项

1. **设备管理 UI**：新增设备 / 自动发现 / 墓碑恢复仍只能手改 `devices.json`
   （1.x 有 `discovery.py` 与新增对话框，可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；做界面预览时可临时改 `prefs`，或后续补 DemoSource。
3. **干净机安装 / 卸载验证**：只验证过 NSIS 构建与 VERSIONINFO，未在干净系统跑完整流程。
4. **代码签名**：未签名，SmartScreen 会提示未知发布者。
5. **README 截图**：当前截图仍显示 v2.2.0；后续可用新截图覆盖 `docs/images/powerhub-devices.png`。
6. **可能的后继能力**：每设备独立阈值、诊断包导出、tag → CI 自动构建。

- **阻塞项 A**：真正的「一键静默安装」只能等发布 2.2.3 之后的下一版才能端到端验证。
- **阻塞项 B**：2.2.2 及更早用户必须手动覆盖安装一次 2.2.3，无法靠自动更新跨过这个 bug。

## 五、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.2.3 | 2026-12-13 | `v2.2.3` | PATCH：安装版识别修复；窗口按钮 / 左栏图标 / 白底入口 / 「首页」命名 |
| v2.2.2 | 2026-12-13 | `v2.2.2` | PATCH：数据页动作归行、导航竖条、间距 / 图标 / 胶囊对齐；启动脚本改 ps1 |

- 完整历史（含 2.2.1 / 2.2.0 / 2.1.0 / 2.0.0 与 1.x 归档说明）见 [`CHANGELOG.md`](CHANGELOG.md)。
- 最新 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.2.3>
- 发布说明：[`docs/RELEASE_NOTES_v2.2.3.md`](docs/RELEASE_NOTES_v2.2.3.md)；
  历史说明在 `docs/RELEASE_NOTES_v<版本>.md`。
- 哈希不在仓库和 Release 放旁车文件，统一用 GitHub 资产详情里的 SHA-256 digest。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 六、接续要点

- **跑测试**：`cd desktop` → `cargo test --workspace`（258 项）；
  静态检查 `cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口。
- **启动**：右键仓库根 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」（5.1 / 7 均可；
  关旧实例、增量构建后前台启动；不重启资源管理器；只编译调试版、不打包），
  或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 改名进 `dist/`）；
  原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。
- **改前端后必须重新构建**：`build.rs` 跟踪 `ui/dist`，安装包资源是编译期嵌入的；只替换 exe 旁边的文件不会生效。
- **预览构建目录**：调试版产物固定在 `desktop/target/x86_64-pc-windows-msvc/debug/powerhub.exe`；
  从仓库根用 `--manifest-path` 构建会绕过 `.cargo/config.toml`，落到另一个 `target` 目录。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则；
  - `desktop/crates/ph-core/src/config.rs`：三层合并与协议刷新；
  - `desktop/crates/ph-hid/src/protocol.rs`：协议分发与端口判链路；
  - `desktop/crates/ph-monitor/src/monitor.rs`：在线 / 断连 / 休眠与历史；
  - `desktop/crates/ph-shell/src/menu.rs`：自绘托盘菜单；
  - `desktop/crates/ph-shell/src/chrome.rs`：原生标题栏明暗；
  - `desktop/crates/ph-app/src/settings.rs`：设置节模型与行内附加按钮；
  - `desktop/crates/ph-app/src/main.rs`：契约测试（含预览脚本编码约束）；
  - `desktop/crates/ph-app/src/shared.rs`：界面状态与设置写入；
  - `desktop/crates/ph-app/src/update.rs`：更新检查、安装版判定与安装；
  - `desktop/crates/ph-app/ui/dist/`：主界面与设置页；
  - `1. 一键启动预览.ps1`：调试版启动脚本。
- **本地私有**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/` 不入库。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main`，用
  `git pull --no-rebase --no-edit origin main` 合并后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 七、文档检查记录（2026-12-13）

| 文档 | 处理 |
|---|---|
| `README.md` | 已更新：最新版指向 2.2.3、下载表、文档索引、资产命名说明、覆盖安装说明；其余章节结构已检查，无冗余 |
| `progress.md` | 已重写：2.2.3 现状、决策理由、待办 / 阻塞、接续要点 |
| `CHANGELOG.md` | 新建：2.2.3 → 2.0.0 与 1.x 归档说明，历史版本记录从 progress 移入 |
| `PROJECT-DESIGN.md` | 已更新：第六节由「未发布」改为 2.2.3，其余例外表核对无冲突 |
| `docs/RELEASE_NOTES_v2.2.3.md` | 新建：修复根因、界面项、兼容性与资产表 |
| `docs/ACCEPTANCE_2.2.3.md` | 新建：10 步验收单与已知取舍 |
| `docs/RELEASE_NOTES_v2.2.2.md` 及更早 | 保留原文；仅 v2.0.0 顶部「最新版本」链接改指 2.2.3 与 CHANGELOG |
| `docs/RUST_2.0_ALIGNMENT.md` | 已更新：「截至」改 2.2.3；2.2.2 的构建记录标注为历史事实 |
| `docs/ACCEPTANCE_2.2.0.md`、`docs/UI_*.md`、`docs/adr/*`、`docs/flydigi-battery-design.md` | 已检查，无需修改（历史验收 / 设计记录，内容与现状不冲突） |
| `AGENTS.md`（项目级） | 已检查，无需修改（只指路到全局规则） |

## 八、2.3.0 进行中（2026-12-13 起，未发布）

> 目标版本 2.3.0，**收尾组才升版**；每组独立 commit，用户逐组验收。

| 组 | 范围 | 状态 |
|---|---|---|
| 1 | 托盘菜单以光标为锚；首页删除「X 台暂无电量」胶囊；「立即刷新」移到页头右上（恢复默认设置保持最右） | 已验收（`9eda2e9`） |
| 2 | 图标体系：软件图标（9 帧带闪电）+ 托盘三态（环/条/数字，floor 点亮、真字体数字、条形加壳） | 已完成，待验收 |
| 3 | 首页设备卡重设计（3 套方向选定后实现） | 未开始 |
| 4 | 删设置「设备」节 + 首页卡片弹窗编辑（承接现有 5 项 + 该设备恢复默认） | 未开始 |
| 5 | 收尾：文档、版本升 2.3.0、全量测试与 clippy | 未开始 |

### 组 1 记录

- **菜单定位**：`place_card` 由「吸光标所在工作区最近的角」改为「以光标为锚 → 越界翻到对侧 → 夹回工作区」，单次决策不迭代；9 情形单测（右下 / 贴右 / 贴底 / 双向翻转、任务栏遮挡、负坐标副屏、200% 缩放、工作区小于菜单）。
- **页头**：`#chip` 与 `.head-chip` 全删（连带 22px 紧凑档与 pill 实例）；「读取中 / 没有启用的设备」改由 `#device-subtitle` 承担；「立即刷新」移到页头动作区，顺序 = 刷新（subtle）→ 恢复默认（32px 标准，保持最右）。
- **测试**：`cargo test --workspace` 258 项（82 / 40 / 57 / 33 / 46），`clippy --workspace --all-targets -- -D warnings` 零警告。
- **验收待办**：真机点托盘右键确认菜单位置（屏幕中部、主屏右下、副屏、150% / 200% 缩放各一次）。

### 排障结论：本机 WebView2 窗口白屏（环境问题，不是代码）

- 现象：启动 `powerhub.exe`（含从终端 / 工具启动）窗口纯白，日志停在「配置」之后，不出现「窗口已打开」，30 秒后报「窗口 30 秒内没有就绪」。
- 证据：`msedgewebview2.exe` 从未随启动出现；同仓库 v2.2.3 便携版同样白屏；`BarWright/progress.md` §4.3 是同一条结论（换全新 WebView2 用户数据目录也无效）；`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--disable-gpu` 强制软件渲染仍然白屏。
- 结论：本机 WebView2 宿主创建卡住，**与本产品代码无关**；真机界面需用户自行启动查看，我这边看图走下面的链路。

### 页面预览截图链路（不依赖 WebView2）

- 命令：`pwsh -NoProfile -File scripts\preview-shot.ps1` → `.screenshots\preview.png`。
- 做法：用 Edge `--headless=new` 渲染**同一份** `ui/dist`，临时注入 `window.__TAURI__` 桩与
  `scripts/fixtures/preview-state.json`（四台真机型的**示例状态，非真机读数**），跑完在 `finally` 里删掉临时文件与临时 user-data-dir。
- 判据：低于 10 KB 视为白屏失败；本次实测 **123,835 字节**（880×620 @2x）。
- 限制：只渲染首页（设置页缺 `settings` 模型，未做）；字体走 Edge DirectWrite，与 WebView2 一致但非像素级等同；
  强依赖 `index.html` 里 `<script src="app.js"></script>` 这一行，改结构会明确报错退出。

### 组 2 记录（已完成，待验收）

**软件图标**

- **定案**：A 的形（`#0067c0` 圆角方 + 白色 270° 环 + 环内白色闪电，缺口右下）。
- **用户硬要求**：无论图标多大，**中间闪电不能少** → 九档尺寸全部由同一枚带闪电母版降采样，不做「无闪电特化」。
- **生成**：`python3 scripts/make-ico.py`（确定性面积平均重采样，不走 `cargo tauri icon`）；
  产出 `desktop/crates/ph-app/icons/icon.ico` **15,541 字节 / 9 帧**（16/20/24/32/40/48/64/128/256，全 PNG 帧），
  Win32 `LoadImage` 九档全部可加载；旧 5 帧（16/32/48/64/256）被替换。
- **复核图**：`docs/design/2.3.0-icons/icon-sizes.png`（16/24/48/256 × 浅 `#f3f3f3` / 深 `#202020` 两底）。
- **已知物理下限**：16px 下闪电约 5px 高，只剩一根小白竖条；按用户要求保留。
- **素材**：`app-icon.svg`、`app-icon-1024.png`（母版）、`app-icon-256.png`；`app-icon-16.svg` 与
  `app-icon-check.png` 已删（无闪电特化版与新要求冲突）。许可：本项目 MIT；环/闪电比例参考
  lucide（ISC）与 fluentui-system-icons（MIT），未复制文件。

**托盘图标（三态）**

- **样式真的接上了**：`IconSpec` 新增 `style: TrayStyle`（Ring/Bar/Number）与 `on_dark`，
  `worker.rs` 从 `prefs.style_for_device()` 取值——此前设置里的「环/条/数字」只作用于卡片，托盘永远是电池外壳。
- **点亮规则（用户定义）**：走完整段才亮，即第 k 段亮 ⟺ 电量 ≥ k×(100/段数)（整数 `floor(level*count/100)`）。
  环 8 段：87→6、88→7、100→8；条 4 段：74→2、75→3、100→4。**此前 ceil 导致 100 与 88 逐像素相同（差 0 像素），已修**。
- **环**：8 段、段心半径 6.6u、段宽 4.1u、段高 1.85u、间隙 1.08u；外半径 7.525，**顶满但不贴边**（最外圈 alpha ≤112）。
- **条**：用户指定加电池外壳——外壳 12.55×10.4 / 描边 1.3（居中）/ 圆角 2.4 + 右侧电极 1.4×3.0（右缘 15.2）+ 内部 4 根 2.2×8.0；
  外壳与电极用设备色（浅底不消失）。**这与此前"去外壳以避开系统电池图标"的结论相反，以用户要求为准**。
- **数字**：真字体栅格化 **Segoe UI Variable Small**（Fluent 基线，≤12px 用 Small），字号 = 边长×0.55
  （16px→8.8px）；`00`–`99` 两位补零；方徽 14×14 / 圆角 3.4。字体缺失时回落点阵表（字距下限 1.5px）。
  **手画字模方案作废**：违反 `design-system-guide`「具体字体以设计系统官方为准」。
- **满电标记**：环 = 圆心实心点 r1.35；数字 = 粗圆头勾（1.9u）；**条 = 不加标记**（用户取舍：100% 就是四格）。
- **状态角标**：统一方块（外框 4.8 / 内芯 3.4），反色外框随 `on_dark` 切换；充电 `#2fc48a`、低电 `#c42b1c`、离线 `#767676`。
- **颜色令牌**：`#0A84FF/#FF453A/#66666D` → `#0067c0/#c42b1c/#767676`，与 `theme.css` 对齐。
- **退役设置**：「托盘图标显示电量数字」开关与 `tray_show_percent` 偏好一并删除（旧 JSON 该键被忽略、不再写回）。
- **踩到的坑**：`GdipDrawString` 的布局矩形会裁切——矩形给成方徽内缩框时，16px 的两位数字只剩一位；
  改成整幅画布 + `NoWrap|NoClip` + 字号 0.55 后修复，并加断言 `number_two_digits_are_both_visible`
  （徽内按列数墨迹，必须两段且左右留边）。该断言在旧代码上确实红过。
- **目视工具**：`cargo run -p ph-shell --example dump_tray`（`POWERHUB_ICON_DUMP` 指定输出目录）导出三态 RGBA，
  外部拼图放大看；16px 虚点、数字被裁都是靠它发现的。
- **测试**：`cargo test --workspace` **276 项**（ph-app 84 / ph-core 41 / ph-hid 57 / ph-monitor 33 / ph-shell 61），
  `clippy --workspace --all-targets -- -D warnings` 零警告。
- **验收待办**：真机看托盘三态（浅/深任务栏各一次、150%/200% 缩放各一次），确认 16px 下环"像不像加载圈"你能接受。

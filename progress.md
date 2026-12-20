# 电量中枢 PowerHub · 会话交接单

> 更新：2026-12-21　版本：**v2.8.0**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：2.8.0 已通过用户验收（回复「没问题」）；366 项测试全过、clippy 零警告；本轮收尾已完成版本号、文档、仓库体检、打包与 Release。
> 数据位置：打包后 `<exe 目录>\data`；源码运行 `<仓库根>\data`；可用外部覆盖文件改目录。
> 历史版本要点见 [`CHANGELOG.md`](CHANGELOG.md)，逐版本发布说明与验收单见 `docs/`（2.7.0 起发布说明写在 GitHub Release）。

## 一、当前状态

| 项 | 值 |
|---|---|
| 版本 | **2.8.0**；唯一来源 `desktop/Cargo.toml` 的 workspace `version`，`tauri.conf.json` 与静态壳 `v2.8.0` 由单测锁死 |
| 测试 | `cargo test --workspace` **366 项**（ph-app 145 / ph-core 46 / ph-hid 59 / ph-monitor 38 / ph-shell 78）；clippy 无警告 |
| 常驻形态 | 主进程（托盘 + 监测 + 落盘，无窗口，约 29 MB）+ 界面子进程（Tauri 窗口，关窗即退）；界面冷启动只建当前角色需要的窗口，另一个按需创建 |
| 界面 | 880×620；Fluent 2 基线；四档主题 + 五套主题色；五节设置页，搜索框聚焦描边包住整个搜索框、占位只留 `Ctrl+F`；关于页只读行最小高 44px，关于页「仓库与许可」含 GitHub仓库（地址 + 右端「打开仓库」按钮）、问题反馈（Issues 地址 + 右端「问题反馈」按钮）、许可；首页卡片可点开设备弹窗（可改名）、六点手柄拖动排序；页头「刷新」带旋转反馈；「正常」「在线」固定系统蓝；滑块按三项目统一标准；24 小时电量曲线；自绘 Direct2D 托盘菜单；设备状态浮层（360×210 透明置顶小窗，按点击锚点定位，双击设为无操作时单击立即弹出） |
| 产物 | `dist/电量中枢PowerHub-v2.8.0-x64-setup.exe`、`dist/电量中枢PowerHub-v2.8.0-x64-portable.zip`；历史包在 `dist/历史版本/`（全部保留） |
| 启动 | 右键 `1. 一键启动预览.ps1` →「使用 PowerShell 运行」；中文提示；只编译调试版、不打包 |

## 二、2.8.0 本轮完成

用户提出 2 项：① `设置 > 关于` 页的内容行高似乎偏高，检查并给修改建议；② 「仓库与许可」中的「仓库」改名「GitHub仓库」、右侧新增「打开仓库」按钮，下方新增「问题反馈」项、右侧提供「问题反馈」按钮。拆成两组顺序完成并各自提交；验收时用户再提出 2 点整改：「问题反馈」四个字没有垂直居中；「问题反馈」也加上链接。

| 提交 | 分组 | 内容 |
|---|---|---|
| `3de375d` | A：关于页只读行高 | `.row.info-row` 与 `.row.update-row` 加 `min-height: 44px`（12px 上下内边距 + 20px 单行文字 = 44），通用 `.row` 仍 56px；基线对齐与更新行居中不变。新增契约测试 `about_readonly_rows_use_compact_height`；`CHANGELOG.md`「未发布」段与 `PROJECT-DESIGN.md` 第十七节记录设计值 |
| `c592658` | B：仓库与许可改版 | `settings.rs` 关于页「仓库与许可」：仓库 → 「GitHub仓库」（值仍显仓库地址，等宽）+ 附加按钮「打开仓库」（`open_repo`）；下方新增「问题反馈」行 + 按钮「问题反馈」（`open_issues`）；`ph-core/src/lib.rs` 新增 `REPO_URL` / `ISSUES_URL` 常量；`commands.rs` 新增 `open_about_page(page)`（只认 `repo` / `issues`）+ 单测，`update::open_release_page` 更名 `open_in_browser`；`ui.rs` 注册命令；`app.js` 增加两个按钮分支与 `invokeAction` 分支；`styles.css` 的 `.row.info-row .row-control` 改 `justify-content: space-between` 让附加按钮靠行最右；同步 `scripts/fixtures/preview-state.json`、测试、README、CHANGELOG、PROJECT-DESIGN |
| `961225b` | 验收整改 | 「问题反馈」行值由空串改为 `ph_core::ISSUES_URL`（等宽），与「GitHub仓库」行同构；空值盒消失后标签、网址、按钮与行中心对齐（实测修复前标签比行中心高 4px、行高多 2px；修复后三者偏差 ≤ 0.5px）。同步测试断言、`preview-state.json`、CHANGELOG、PROJECT-DESIGN |
| 收尾提交 `chore(release): 2.8.0` | 发布 2.8.0 | SemVer 升 MINOR 2.7.3 → 2.8.0（`desktop/Cargo.toml`、`Cargo.lock` 5 个 crate、`tauri.conf.json`、`ui/dist/index.html` 两处、`main.rs` `--version` 注释、`ph-shell/src/ipc.rs` 两处测试夹具、`scripts/fixtures/preview-state.json` 三处）；`CHANGELOG.md`「未发布」并入 `[2.8.0] - 2026-12-21` 并补链接；`PROJECT-DESIGN.md` 第十七节改为「2.8.0（2026-12-21）」并补收尾说明；README 最新发布 / 下载表 / 测试数 366 / 文档索引更新，首页截图换为 2.8.0 示例图（1760×1240，121,704 字节，示例数据）；`docs/RUST_2.0_ALIGNMENT.md` 标题截至 2.8.0、测试数 366；`progress.md` 重写为 2.8.0 交接单；`dist/` 只留 2.8.0 两个包，2.7.3 两个包移入 `dist/历史版本/` |

### 本轮关键口径

- **行高偏高的根因**：通用 `.row` 的 `min-height: 56px`；关于页只读行只有单行文字 20px + 上下 12px 内边距 = 44px，每行被多撑 12px。用户选 44px 方案，只改 `.row.info-row` 与 `.row.update-row`，其他设置页保持 56px。带 24px 紧凑按钮的行实际高 48px（24 + 24 内边距），高于纯文字行的 44px 属正常。
- **问题反馈标签偏上的根因**：信息行按同一条基线对齐标签与值（`align-items: baseline` + `align-content: center`）；问题反馈行最初值留空，空值盒让基线对到空盒上，标签比行中心高 4px、行高多 2px。按用户要求补上 Issues 地址（等宽）后与 GitHub仓库行同构，空值消失即恢复居中。**关于页信息行的值不能留空**。
- **按钮靠最右**：`.row.info-row .row-control` 改 `justify-content: space-between`；只有值的时候等价左对齐，带附加按钮时按钮贴行最右。
- **外链只认固定地址**：`open_about_page(page)` 只接受 `"repo"` / `"issues"`，映射到 `ph-core` 的 `REPO_URL` / `ISSUES_URL` 后用系统默认浏览器打开（`cmd /C start`），不接受任意 URL；前端点击走 `act()`，失败弹提示。
- **SemVer 判定**：向下兼容的新功能 → MINOR（2.7.3 → 2.8.0）；配置与数据格式不变。
- **验收方式**：无头 Edge 渲染（`scripts/preview-shot.ps1`）核对静态界面与几何；按钮真实打开浏览器与真机动态行为只能真机验；预览里点击走 `__TAURI__` 桩，不会真开浏览器。

## 三、关键决策及理由

- **关于页信息行保持「标签 84px + 值 1fr」两列基线对齐**：沿用 2.7.x 的关于页版式；附加按钮靠最右，值保留等宽（等宽只给版本号、路径、仓库地址与颜色值，Issues 地址归仓库地址一类）。
- **问题反馈行显示地址而非只放按钮**：用户验收明确要求「问题反馈也加上链接」；同时正好消除空值盒导致的基线偏上，不再用额外 CSS 兜底（符合「功能精简、避免多层兜底」偏好）。
- **固定白名单外链**：与 `open_update_page` 同思路，命令只收枚举值不收 URL，避免把任意地址交给 `cmd /C start`；地址常量放在 `ph-core`，展示与打开共用一份。
- **版本号继续单一来源**：`desktop/Cargo.toml` workspace `version`，其余 7 处由单测锁死；发布前按 SemVer 2.0.0 判定 MINOR。
- **沿用既有基础约定**：界面进程不碰配置文件、`ui.link().invoke(...)` 落盘、两条单向管道、先画后显、浮层复用主界面页面（详见 `PROJECT-DESIGN.md` 第十三至十七节）。

## 四、未完成待办、下一步、阻塞项

### 待办

1. **设备管理 UI**：改名已支持；新增设备 / 自动发现 / 删除恢复仍只能手改 `devices.json`（1.x 的 `discovery.py` 可从 tag `v1.10.1` 取回参考）。
2. **演示数据模式**：未实现；界面预览靠 `scripts/fixtures/preview-state.json` 夹具。
3. **冷启动毫秒级计时**：2.7.3 冷启动提速已通过契约 / 单元测试与真机验收，但未做毫秒级前后对比记录，后续可补测。
4. **干净机安装 / 卸载验证**：2.7.2 的 hooks 改动与 2.7.3 / 2.8.0 安装包尚未在干净机真机跑完整安装 / 卸载 / 自动更新路径；下次发布前建议装一次确认：自己的 `PowerHub.lnk` 仍在、`电量中枢PowerHub.lnk`（桌面 + 开始菜单）正常更新、卸载只删自己那枚。
5. **代码签名**：未签名，SmartScreen 会提示未知发布者。
6. **手柄电量**：飞智不开放电量查询，软件侧不编数字。
7. 可能的后续：每设备独立阈值、诊断包导出、tag → CI 自动构建。

### 阻塞项

- **手动覆盖安装一次**：2.2.2 及更早版本自带安装版判定 bug，升级到 2.2.3 及之后必须手动覆盖安装（历史遗留，发布说明已写明）。
- **动态行为只能真机验**：无头 Edge 预览能看静态界面，托盘点击、浮层定位、拖动排序、刷新旋转、按钮真实唤起浏览器这类必须真机跑。

## 五、环境与常用命令

- **跑测试**：`cd desktop` → `cargo test --workspace`（**366 项**）；`cargo clippy --workspace --all-targets -- -D warnings`。
- **真机读数**：`cargo run -p ph-hid --bin ph-probe`；`--enum` 只看接口；`--id <设备 id>` 单台。
- **启动**：右键仓库根 `1. 一键启动预览.ps1`，或 `cargo run -p ph-app --bin powerhub`；`--main` / `--settings` 指定启动页；`--ui --page devices|settings [--hidden]` 是界面进程（由主进程拉起，正常不用手跑）。
- **打包**：仓库根 `pwsh -NoProfile -File build.ps1`（全量测试 + 构建 + 打包进 `dist/`：`电量中枢PowerHub-v<版本>-x64-setup.exe` 与 `…-x64-portable.zip`）；原始 NSIS 产物在 `desktop/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。便携 zip 里是 `powerhub.exe` + `README.txt`，脚本现场生成。
- **改前端后必须重新构建**：`build.rs` 逐个文件跟踪 `ui/dist`（只登记目录在 Windows 上不会触发重编）；资源是编译期嵌入的。
- **界面预览**：`pwsh -NoProfile -File scripts\preview-shot.ps1 -State scripts\fixtures\preview-state.json -Out .screenshots\home.png`（`-Theme dark`、`-Page settings`、`-Click "<选择器>"`、`-Drag "<id>,<dx>,<dy>"`、`-Hold`）。拖动要配 `-Width 920 -Height 640 -Scale 1`，否则滚动条把网格挤成单列；<10 KB 判白屏失败。截关于页：`-Page settings -Click '#section-nav .nav-item[data-section="about"]'`。
- **关键文件**：
  - `config/devices.json`：设备匹配与协议规则（内置模板）；
  - `ph-core/src/{lib.rs,config.rs,prefs.rs}`：`REPO_URL` / `ISSUES_URL` 常量、三层合并、`set_display_name`、`STYLES`、默认值与 `TRAY_ACTIONS`；
  - `ph-hid/src/{protocol.rs,usb_port.rs,xinput.rs}`：协议分发、USB 端口、XInput；
  - `ph-monitor/src/{model.rs,monitor.rs,presence.rs}`：状态词、在线 / 断连 / 休眠与 24h 历史、托盘可见性；
  - `ph-shell/src/{ipc.rs,tray.rs,host.rs,menu.rs,icon.rs,cursor.rs,autostart.rs}`：进程间通道、托盘图标、宿主窗口消息、Direct2D 菜单、显示器工作区；
  - `ph-app/src/{main.rs,ui.rs,commands.rs,remote.rs,shared.rs,worker.rs,settings.rs,update.rs}`：主进程入口与托盘、界面进程与按需建窗口、命令转发与 `open_about_page`、主进程侧命令落地、界面状态、采集循环、设置模型（关于页 `about_section`）；`update::open_in_browser` 统一用默认浏览器打开网址；契约测试多数在 `main.rs`；
  - `ph-app/ui/dist/{app.js,styles.css,index.html,theme.css,app-icon.png}`：关于页样式（`.row.info-row` / `.row.update-row` 44px、`.row.info-row .row-control` 两端对齐）、设置搜索框聚焦环与 `Ctrl+F` 占位、`open_repo` / `open_issues` 点击分支；
  - `ph-app/nsis/hooks.nsh`：安装包 hooks（必须存 UTF-8 BOM）；
  - `scripts/fixtures/preview-state.json`：无头预览夹具（示例数据，非真机读数），与 `settings::model_default()` 关于页结构保持同步。
- **本地私有（不入库）**：`AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/`。

### 推送 / 发布故障排查

- `rejected (fetch first)`：`git fetch origin main` + `git pull --no-rebase --no-edit origin main` 后再推；不要 rebase / force。
- 认证失败：`gh auth login` 或 PAT（`repo` 权限）。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。
- Release 资产名被 GitHub 剥掉中文是正常现象；更新器按英文名匹配。

## 六、文档检查记录（2026-12-21，2.8.0 收尾）

| 文档 | 处理 |
|---|---|
| `CHANGELOG.md` | 「未发布」并入 `[2.8.0] - 2026-12-21`（MINOR），分「新增」「修复」，补 2.8.0 链接 |
| `README.md` | 最新发布 / 下载表改 2.8.0；测试数 366；文档索引改「2.4.0 至 2.8.0 … 第八至十七节」；首页截图换为 2.8.0 示例图（1760×1240，121,704 字节，示例数据非真机）；「关于」页仓库与问题反馈入口已写入「设置页」功能条；章节顺序已符合 GitHub 主流写法，无需重排 |
| `progress.md` | 重写为 2.8.0 交接单：当前状态、本轮完成与口径、关键决策、待办与阻塞、命令与关键文件、文档检查、发布记录、体检与清理 |
| `PROJECT-DESIGN.md` | 第十七节改为「2.8.0（2026-12-21）」，补收尾说明与测试名 |
| `docs/RUST_2.0_ALIGNMENT.md` | 标题截至 2.8.0 并补 2.8.0 说明；测试数 361 → 366 |
| `docs/` 既有文件 | 已检查：历史发布说明 / 验收单 / ADR / 选型材料与 2.8.0 现状不冲突，全部相对链接可解析，无需修改（内容已一致、无冗余）；2.8.0 不另建发布说明文件 |
| `scripts/fixtures/preview-state.json` | 版本号三处改 2.8.0（README 截图同源） |
| `.workbuddy/memory/MEMORY.md` | 私有记忆同步到 2.8.0 发布状态（不入库） |

## 七、发布记录

| 版本 | 日期 | tag | 摘要 |
|---|---|---|---|
| v2.8.0 | 2026-12-21 | `v2.8.0` | MINOR：关于页只读行高收到 44px；「仓库与许可」仓库改名 GitHub仓库并加「打开仓库」按钮，新增「问题反馈」行（显示 Issues 地址 + 同名按钮） |
| v2.7.3 | 2026-12-17 | `v2.7.3` | PATCH：设备状态卡片按点击位置出现、双击为无操作时单击立即弹卡；界面冷启动只建所需窗口；设置搜索框聚焦框与 `Ctrl+F` 占位 |
| v2.7.2 | 2026-12-17 | `v2.7.2` | PATCH：安装与更新不再覆盖用户同名的 `PowerHub` 快捷方式；直接以中文名创建自己的快捷方式，卸载核对目标再删 |
| v2.7.1 | 2026-12-16 | `v2.7.1` | PATCH：刷新改名 + 旋转反馈、「正常 / 在线」改蓝、滑块统一标准、首页恢复默认保排序 |
| v2.7.0 | 2026-12-16 | `v2.7.0` | MINOR：界面与托盘分进程、浮层时序与 4 条验收修复、断连收起新增「立刻」、托盘动作改名并记住页面 |
| v2.6.1 | 2026-12-15 | `v2.6.1` | PATCH：版本号字体、浮层透明窗、托盘设置去小字、快捷方式与卸载项中文名、资产名带架构段与便携 zip |
| v2.6.0 | 2026-12-15 | `v2.6.0` | MINOR：托盘单击 / 双击动作与设备状态浮层、设备改名、卡片配色与弹窗修正 |

- 2.6.1 及更早的完整记录与发布日期见 [`CHANGELOG.md`](CHANGELOG.md)；各版本发布说明与验收单见 `docs/`。
- 最新线上 Release：<https://github.com/Yi-One1/PowerHub/releases/tag/v2.8.0>（非草稿、非预发布），tag 指向 `3138d35`（收尾提交 `chore(release): 2.8.0`）。线上资产两件，与 `dist/` 本地包逐字节一致（GitHub 资产 digest 与本地 SHA-256 一致）：
  - `PowerHub-v2.8.0-x64-setup.exe`（1,263,434 字节，sha256 `dca6c581181108a3204c13b9e8894a46bd3629d06cb959f51efd73e79ef4702b`）
  - `PowerHub-v2.8.0-x64-portable.zip`（1,484,088 字节，sha256 `9e6a597ef367a31cc40ead1c59c051103f2772accbaf38ed5b57a450517b5b6a`）
- `dist/` 只留 2.8.0 两个包；2.7.3 的两个包已移入 `dist/历史版本/`（历史包共 43 个，全部保留）。
- 1.x 源码已移除；回滚从 tag `v1.10.1` 取。

## 八、仓库体检与清理

- `.gitignore` 覆盖 `AGENTS.md`、`.workbuddy/`、`.screenshots/`、`data/`、`dist/`、`desktop/target/`、`desktop/crates/ph-app/gen/`，均未入库（`git ls-files` 共 128 个文件，无上述路径、无 `__preview.html` / `__state.js`）。
- 已跟踪文本扫描：无个人绝对路径、用户名、Token 或密钥；命中的 `C:\Users\Public\PowerHub\data` 是预览夹具里的示例路径，`GDI_TOKEN` 是菜单代码变量名。
- 已检查 README 首页图（`docs/images/powerhub-devices.png`）：2.8.0 示例数据渲染，无个人路径或账号信息。
- `%TEMP%` 下 `ph-*`、`powerhub-portable-*`、`powerhub-preview-*`、`ph-measure-*` 与 `.screenshots\` 里的临时预览 / 排查文件是清理候选，只在对话中列清单给用户确认，确认后再删。
- 始终保留：`desktop/target/`（构建缓存）、`dist/` 当前版本与 `dist/历史版本/` 全部安装包、`.workbuddy/`、`data/`、`desktop/crates/ph-app/gen/`。
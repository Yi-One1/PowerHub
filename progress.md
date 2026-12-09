# 项目进展（progress）

> 更新：2026-12-09　版本：**v1.10.1**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：源码与文档完成，全量测试 **545 passed**；两份产物待打包，Release 待发。
> 数据位置：**跟着程序走**（打包后 `<exe>\data`、源码 `项目\data`）；
> 老用户数据从 `%APPDATA%\BatteryGlass` **复制**过来，旧文件保留。

## 一、已完成的事项

### v1.10.1（2026-12-09）

- **数据跟着程序走**：打包后数据在 `<exe 目录>\data\`（便携版=exe 旁、安装版=安装目录），
  源码运行在 `项目\data\`；`POWERHUB_DATA_DIR` 可强制指定。`paths.py` 新增
  `resolve_data_dir / ensure_data_dir / migrate_legacy / is_writable`，启动顺序改为「先定数据目录再开日志」。
- **旧数据自动复制**：首次启动把 `%APPDATA%\BatteryGlass` 的 `preferences.json` / `devices.json`
  复制到新位置，只补缺不覆盖，旧文件保留（可回退）。
- **写不进去时弹窗选目录**：记住选择（`%APPDATA%\BatteryGlass\data_dir.txt`）；取消则退回旧目录，
  不选也不让程序起不来。设置页新增只读行「数据位置」。
- **全屏时压住低电量提醒**：新增 `app/core/fullscreen.py`，前台窗口铺满整块显示器就跳过本次提醒，
  且**不写"已提醒"时间戳**，退出全屏后下一轮刷新补上；设置页新增「全屏时暂停提醒」（默认开）。
  判定为纯函数（自己的窗口、桌面/任务栏、最小化窗口都不算全屏），Win32 调用集中在一层。
- **安装向导改简体中文**：`tools/languages/ChineseSimplified.isl`（官方译文）随仓库携带，
  `installer.iss` 的 `[Languages]` 指向它；只有一种语言，不会弹「选择语言」。
  真窗口验证：标题「安装 - 电量中枢 PowerHub v1.10.0」、按钮「下一步(&N)」「取消」。
- 新增 `tests/test_data_place.py`（18 条）与 `tests/test_fullscreen.py`（26 条）；
  `.gitignore` 增加 `data/`；`conftest.py` 把数据目录也指向临时目录（否则测试会在仓库里写 `data\`）。
- 全量 **548 passed**（44 个测试文件）。
- 版本号按语义化版本升 **1.9.2 → 1.10.0**（加功能，中位）；安装向导中文化后补升 **1.10.1**（patch）。

### v1.9.2（2026-12-09）

- **一次打包出两份产物**：`dist/电量中枢PowerHub_v1.9.2_Setup.exe`（Inno Setup 安装版，
  免管理员、带开始菜单快捷方式与卸载项，内层为目录版）+ `..._Portable.exe`（单文件免安装）。
- **产物命名统一**为「中文名英文名_v版本号_后缀」，后缀只允许 `_Setup` / `_Portable`；
  历史单文件产物（v1.7.0~v1.9.1）原样保留。
- **打包脚本重构**（`tools/build_exe.py`）：默认两份都打；`--portable-only` / `--setup-only`
  用于快速验证；ISCC 自动探测（`ISCC_PATH` → `%LOCALAPPDATA%` → `Program Files`），
  找不到时给可执行出路。版本号、应用名、图标、许可证全部经 `/D` 注入 `tools/installer.iss`。
- **`.gitignore` 增加本机私有规则段**：`AGENTS.md` 不再进库（项目规则只留本机）。
- `requirements-dev.txt` 补 `pyinstaller`；新增 `tests/test_build_exe.py`（11 条）、
  `tests/test_ignore_rules.py`（3 条）；`test_version_source.py` 跟上新命名规则。
- 文档同步：README、项目文件说明书、本文件、新增 `docs/RELEASE_NOTES_v1.9.2.md`；全量 **501 passed**。
- 版本号按语义化版本升 **1.9.1 → 1.9.2**（patch）。

### 竞品调研（2026-12-09，只出建议、不改代码）

- 用 GitHub API 核实 4 个同类项目的真实数据（不采信二手聚合站）：
  HaloBattery 948★（Python/MIT/Win）、battery-hub 249★（Electron）、
  Solaar 9,629★（Linux）、HeadsetControl 2,000★。
- 产出 `docs/COMPETITIVE_ANALYSIS.md`：能力对比矩阵、6 条可抄点、5 条"不做"的理由、按性价比排序的建议。
- 结论：**国产 2.4G 私有协议（迈从/漫步者/飞智）是护城河**，下一步应优先"接入新设备更省力"，
  而不是追功能数量；只做三件的话是 **S1 一键诊断包 → S2 每设备阈值 → S4 发布自动化**。

### v1.9.1（2026-11-23）

- **断连计时持久化**：离线设备的 `last_seen` 写入 `preferences.json`，重启后接着算断连时长，
  已收起的设备不会再因为重启而重新出现。`SettingsStore.remember_offline()` 只落盘离线设备，
  `Monitor` 用它做首扫基线，`presence.is_present()` 在首帧无快照时兜底；面板与托盘同步生效。
- **产物命名调整**：`电量中枢_PowerHub_v<版本>.exe` → `电量中枢PowerHub_v<版本>.exe`，
  dist 内 9 个历史 exe 同步改名；构建脚本、版本守卫测试与文档一起更新。
- 新增 `tests/test_offline_persist.py`（8 条）；全量 487 passed。
- 版本号按语义化版本升 **1.9.0 → 1.9.1**（bug 修复，patch）。
- 文档同步：README / 项目文件说明书 / 新手操作指南 / 本文件；修掉旧路径与过期测试数字。

### v1.9.0 及以前（摘要）

- **界面**：柔光玻璃白纱按目标面亮度反解；边缘融色上限 12 级；浅色设备色加环境阴影；
  充电态用设备原色；头部「电量中枢 · PowerHub · v版本」品牌行；胶囊统一 `chip_style()`；
  「全部已连接」改灰底绿点；拖动手柄 6 点严格等距；主面板每次打开落主屏右下角，切页锁下边缘。
- **托盘**：数字按墨迹外框居中；数字 10.6px、三位数 8.4；充电为右下角绿点；
  启动即按主界面顺序建齐槽位，扫描回来只换图；注册顺序倒序，修掉「完全反序」。
- **交互**：设备排序改为 ⋮⋮ 手柄拖拽（设置页与主界面同步，托盘跟随）；
  断连收起时长支持 1 秒 ~ 1 小时；设置页删除「演示数据」开关。
- **工程**：`APP_VERSION` 单一来源 + 产物名 `电量中枢PowerHub_v<版本>.exe`；
  内置协议版本变更时按 `version` 刷新老用户 `protocol` 段；开机自启值名迁移到 `PowerHub`；
  软件更名「电量中枢 / PowerHub」；`pytest.ini` 固定 `--basetemp` 绕开本机损坏的临时目录。
- **协议修正**：迈从 G98 Pro 充电位 `byte6`（有线 `byte9`）bit4；HECATE G3 MAX 充电位
  `byte7` bit0；漫步者、罗技、飞利浦等 19 款内置设备的读取规则见 `app/config/devices.json`。

## 二、关键决策

- **版本号**：唯一来源 `app/core/paths.py: APP_VERSION`；修 bug 升末位、加功能升中位、不兼容升首位。
  **只有内置设备协议变更时**才同步升 `app/config/devices.json` 的 `version`（触达老用户协议刷新的开关）。
- **打包产物（v1.9.2 起固定两份）**：`电量中枢PowerHub_v<版本>_Setup.exe`（安装版）+
  `电量中枢PowerHub_v<版本>_Portable.exe`（免安装单文件）；后缀只允许 `_Setup` / `_Portable`。
  PyInstaller 与 Inno Setup 都用 ASCII 名构建，最后统一重命名成中文名；
  安装版的 `AppId` 固定，装新版覆盖旧版、不会多出第二个卸载项；
  同版本重打覆盖同名文件，跨版本天然不同名；**旧版本默认保留**，删不删由使用者决定。
- **断连收起**：内部按秒存（`offline_hide_seconds`，1~3600），旧配置 `offline_hide_minutes` ×60 迁移；
  判定锚点是 `last_seen`（读成功 / 检测到 / 休眠都算看见），不是只在读到电量时前进的 `updated_at`。
- **断连计时必须持久化**：`prefs.last_seen` 只存离线设备；在线/休眠不写，避免重启首扫前被旧时间戳误伤。
  不要改回纯内存 `_last_seen`——那正是「重启后已收起设备复活」的根因。
- **玻璃白纱是算出来的**：`adaptive_scrim()` 反解 `(FACE_TARGET - 背面) / (255 - 背面)`，把玻璃面压到
  226 灰阶；边缘最多比中心暗 `EDGE_FALLOFF_LEVELS = 12` 级；悬停提亮走 `paint_glass(highlight=)`。
- **托盘数字居中按墨迹算**：用 `QPainterPath.addText` 的包围盒对齐徽标中心，不能按行高居中；
  `tightBoundingRect` 会整数量化，只作兜底。
- **窗口位置**：主面板每次新打开都定位主屏右下角，边距唯一来源 `PANEL_EDGE_MARGIN = 10`；
  已开着时不重定位；`show_panel()` 的顺序「先归位页面 → 再定位 → 最后截屏 + show」不能动。
- **设备排序**：用「⋮⋮ 手柄拖动」（`app/ui/drag_sort.py`），不整行拖；拖完写 `device_order`，
  主界面与托盘共用 `ordered_devices` 口径。
- **命名**：中文「电量中枢」/ 英文 `PowerHub`；内部标识 `APP_NAME` 保留 `BatteryGlass`
  （配置目录不变 → 零迁移）；版权人字样统一「毅One」。
- **电量口径**：以硬件原始值为准（如 83%），不对齐官方驱动取整；充电时硬件只报 50% 占位符 →
  显示「充电中 + 闪电」，绝不显示 50。
- **配置三层**：内置 `app/config/devices.json` / 用户层 `%APPDATA%\BatteryGlass\devices.json` /
  打包目录 `_internal/config/devices.json`；内置为底、用户层覆盖，内置副本带 `based_on`，
  版本不一致时 `protocol` 段整体改用内置。
- **数据位置跟着程序走（v1.10.0）**：打包后 `<exe 目录>\data`、源码 `项目\data`；`POWERHUB_DATA_DIR` 可强制指定；默认位置写不进去才弹窗选目录，并把选择记到 `%APPDATA%\BatteryGlass\data_dir.txt`；老数据只**复制**不移动，旧文件保留可回退。**不要改回“固定 `%APPDATA%`”**——便携版就带不走配置，安装版也会和便携版互相打架。

## 三、未完成的待办

### 待决策（来自竞品调研，见 `docs/COMPETITIVE_ANALYSIS.md`）

> 每条都带推荐项，直接说"做第几条"即可；不做也不影响现有功能。

- **S1 一键导出诊断包**（推荐先做，≈半天）：托盘菜单导出 selfcheck 结果 + 最近日志 + 打码后的设备清单。
- **S2 每设备独立低电量阈值**（推荐，≈1 天）：现在是全局一个值（`prefs.low_battery_threshold`）。
- **S4 发布自动化**：`v*` tag 触发 Actions 构建 → 上传两份资产 + `SHA256SUMS.txt`，替代手传。
- ~~S5 便携模式~~ **已完成**（v1.10.0：数据跟着 exe 走，老数据自动复制）。
- **S6 电量历史 + 剩余时间估算**（成本最高，建议最后评估）。
- **明确不做**：多语言、任务栏内嵌、规则引擎、自动更新、代码签名——理由都在文档第五节。

### 已知问题（未修）

1. **`DeviceRegistry.save_user_config()` 吞写盘异常**：`except Exception: log.error` 后只返回 `False`，
   磁盘瞬时失败时界面看着成功、重启后改动丢失。建议：重试一次 + 失败让上层感知 + 补测试。
2. **自启说明与真实路径脱节**：设置页没写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`、
   值名 `PowerHub`、值数据为当前 exe + `--tray`；`autostart.open_task_manager_startup()` 已实现但未接到界面。
3. **`panel.subtitle` 用 `QSizePolicy.Ignored`**：超宽会硬裁、无省略号。当前四种文案余量 ≥129px 不触发；
   加长时改用 `QFontMetrics.elidedText()`。
4. **待复核：副标题被裁成「正在扫」**：QA 报告，工程离屏未复现；需要 QA 补截图与复现条件
   （窗口宽 / DPI / 页面），不要先当 bug 修。
5. **`preview/` 截图停留在 10-20**：未反映 v1.8.1 之后的玻璃边缘、浅色设备色、品牌行等改动。

### 其它遗留

6. **飞智 `wireless_port` 无校准 UI**：换 USB 口只能手改 `devices.json`；配置结构已预留。
7. **用户层配置缺单测**：「深合并只覆盖不删键」的通用问题仍在（`protocol` 段已按版本刷新解决）。
8. **用户层漫步者 notes 仍是旧文案**。

## 四、发布与收尾（v1.9.1）

- 语义化版本：**patch 1.9.0 → 1.9.1**，提交 `ea053b5`。
- 推送：`main` 已推送（`eaaa33c..ea053b5`），tag **`v1.9.1`** 已创建并推送（指向 `ea053b5`）。
- 产物：`dist/电量中枢PowerHub_v1.9.1.exe`，46,679,980 字节（约 44.5 MiB），
  SHA-256 `16b163cbfbbd0a0ba38b6b8585e9b0063f5eae7d7b0e206b727dc9f8c444fd4b`。
- 打包成功；未做真实启动冒烟（会写用户 APPDATA 并拉起托盘，需用户明确授权后才执行）。
- **Release 已发布**：2026-11-23 07:28 UTC，tag `v1.9.1`，target `main`。
  - 标题：`电量中枢 PowerHub v1.9.1 · 重启后不再复活已收起设备`
  - 资产：`PowerHub_v1.9.1.exe`（46,679,980 字节，SHA-256 与本地一致）。
    GitHub 不支持中文资产名，会自动剥离中文；本地 `dist/` 仍保留中文名，二者内容相同。
  - 正文：**已更新为最新版**（2026-11-23 08:12 UTC），校验表使用线上 ASCII 资产名，
    并包含「产物命名调整」说明。

## 五、接续要点

- 跑测试：`./.venv/Scripts/python.exe -m pytest`（`pytest.ini` 已带 `--basetemp=.pytest-tmp` 与 `-q`，
  不要再重复加参数）。真机 live 用例在设备在线时通过，离线时 skip。
- 打包：`./.venv/Scripts/python.exe tools/build_exe.py`（默认 Setup + Portable 两份）/
  `--portable-only`（只打单文件，快一半）/ `--setup-only`（只打安装包）；
  安装版需 Inno Setup 6（ISCC 自动探测，可用 `ISCC_PATH` 覆盖）；目标 exe 被占用时先退出软件。
- 托盘测试：把 `SWAP_DELAY_MS`、`CREATE_INTERVAL_MS` 归零，再用空转事件循环跑完两轮定时器。
- 关键文件：`app/core/paths.py`（名称/版本）、`app/config/devices.json`（设备规则 + 配置版本）、
  `app/core/config.py`（三层合并 + 偏好 + 协议刷新）、`app/core/presence.py`（断连收起）、
  `app/core/protocols.py`（协议解析）、`app/core/model.py`（显示逻辑）、
  `app/ui/tray.py`（托盘）、`app/ui/settings.py`（设置页）、`app/core/autostart.py`（自启）。
- 长期记忆：`.workbuddy/memory/MEMORY.md`。该目录与 `dist/`、`.venv/` 均不入 Git。
- 资产留存：用户已决定保留 `dist/` 全部历史 exe 与本地缓存，不做清理。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main` 看差异，用
  `git pull --no-rebase --no-edit origin main` 合并后再推；**不要 rebase / force**。
- 认证失败：GitHub 不支持账号密码，改用 PAT（勾选 `repo`）或安装 GitHub CLI 后 `gh auth login`。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。

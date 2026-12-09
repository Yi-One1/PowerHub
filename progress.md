# 项目进展（progress）

> 更新：2026-12-09　版本：**v1.10.1**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：代码、文档、两份产物、GitHub Release 均已完成；全量测试 **548 passed（44 个测试文件）**。
> 数据位置：**跟着程序走**——打包后 `<exe 目录>\data`，源码运行 `项目\data`（详见第二节）。
> 本文件是给"下一个会话"看的交接单：先读第一节和第五节，再动手。

## 一、已完成的事项

### v1.10.1（2026-12-09）· 安装向导改简体中文

- Inno Setup 的向导文字来自语言包，而模板原先没有 `[Languages]`，本机 Inno 6.7.3 也未随附中文 →
  安装过程全英文。现把官方简体中文译文作为项目文件带上：`tools/languages/ChineseSimplified.isl`，
  模板 `[Languages]` 指向它，**不再依赖本机装了什么语言包**；单语言不弹「选择语言」，卸载程序同样中文。
- 真窗口验证（读实际安装包的窗口控件）：标题「安装 - 电量中枢 PowerHub v1.10.1」，
  页面「许可协议 / 我同意此协议(&A) / 下一步(&N) / 取消」。

### v1.10.0（2026-12-09）· 数据跟着程序走 + 全屏不打扰

- **数据目录**：打包后 `<exe 目录>\data\`（便携版=exe 旁、安装版=安装目录），源码运行 `项目\data\`；
  `POWERHUB_DATA_DIR` 可强制指定。`paths.py` 新增 `resolve_data_dir / ensure_data_dir / migrate_legacy / is_writable`。
- **旧数据自动复制**：首次启动把 `%APPDATA%\BatteryGlass` 的 `preferences.json` / `devices.json`
  复制到新位置，只补缺不覆盖，旧文件保留（可回退）。
- **写不进去时弹窗选目录**：选择记在 `%APPDATA%\BatteryGlass\data_dir.txt`；取消则退回旧目录。
  设置页新增只读行「数据位置」。
- **全屏时压住低电量提醒**：新增 `app/core/fullscreen.py`；压住期间不写"已提醒"时间戳，
  退出全屏后下一轮刷新补上；设置页「全屏时暂停提醒」默认开。
- 新增 `tests/test_data_place.py`（18 条）、`tests/test_fullscreen.py`（26 条）；
  `.gitignore` 增加 `data/`；`conftest.py` 把数据目录也指向临时目录。

### v1.9.2（2026-12-09）· 打包规范化

- 一次打包出两份：`..._Setup.exe`（Inno 安装版，免管理员、带卸载项）+ `..._Portable.exe`（单文件免安装）；
  命名统一「中文名英文名_v版本号_后缀」，后缀只允许 `_Setup` / `_Portable`。
- `tools/build_exe.py` 重写：默认两份都打，`--portable-only` / `--setup-only` 快速验证，
  ISCC 自动探测（`ISCC_PATH` → `%LOCALAPPDATA%` → `Program Files`）；模板 `tools/installer.iss`，
  版本/应用名/图标/许可证全部 `/D` 注入，`AppId` 固定。
- `.gitignore` 增加本机私有规则段（`AGENTS.md` 不进库）；`requirements-dev.txt` 补 `pyinstaller`；
  新增 `tests/test_build_exe.py`、`tests/test_ignore_rules.py`。

### 竞品调研（2026-12-09，只出建议）

- 用 GitHub API 核实 4 个同类项目：HaloBattery 948★（Python/MIT/Win）、battery-hub 249★（Electron）、
  Solaar 9,629★（Linux）、HeadsetControl 2,000★；不采信二手聚合站（含一处未能核实的项目，已标注）。
- 产出 `docs/COMPETITIVE_ANALYSIS.md`：能力对比矩阵、6 条可抄点、5 条"不做"的理由、按性价比排序的建议。
- 结论：**国产 2.4G 私有协议（迈从/漫步者/飞智）是护城河**，下一步优先"接入新设备更省力"，不追功能数量。

### v1.9.1 及更早（摘要）

- **断连计时持久化**（v1.9.1）：离线设备 `last_seen` 落盘，重启接着算，已收起设备不复活。
- **界面**：柔光玻璃白纱按目标面亮度反解；边缘融色上限 12 级；头部品牌行与版本胶囊；
  主面板每次打开落主屏右下角、切页锁下边缘。
- **托盘**：数字按墨迹居中；10.6px（三位数 8.4）；充电为右下角绿点；启动即建齐槽位，扫描回来只换图。
- **交互**：设备排序用 ⋮⋮ 手柄拖拽（面板/托盘同口径）；断连收起 1 秒 ~ 1 小时；删除「演示数据」开关。
- **协议**：迈从 G98 Pro 充电位 `byte6`（有线 `byte9`）bit4；漫步者 G3 MAX 充电位 `byte7` bit0；
  共 19 款内置设备规则见 `app/config/devices.json`。

## 二、关键决策

- **版本号单一来源** `app/core/paths.py: APP_VERSION`；修 bug 升末位、加功能升中位、不兼容升首位。
  `app/config/devices.json` 的 `version` 是**另一套号**，只在内置协议变更时升（它是老用户协议刷新的开关）。
- **产物固定两份**：`<中文名英文名>_v<版本>_Setup.exe` / `_Portable.exe`。
  PyInstaller 与 Inno Setup 都用 ASCII 名构建，最后统一重命名；`AppId` 固定，装新版覆盖旧版。
- **数据位置跟着程序走（v1.10.0，别改回固定 `%APPDATA%`）**：打包后 `<exe>\data`、源码 `项目\data`；
  写不进去才弹窗选目录并记指针；老数据只**复制**不移动，旧文件保留可回退。
- **配置三层**：内置 `app/config/devices.json` ← 用户层 `<数据目录>\devices.json` ← 打包副本
  `_internal/config/devices.json`；内置为底、用户层深合并覆盖（只覆盖不删键、列表整体替换），
  内置副本带 `based_on`，版本不一致时 `protocol` 段整体改用内置。
- **电量口径**：以硬件原始值为准；充电时硬件只报 50% 占位 → 显示「充电中 + 闪电」，绝不显示 50。
- **断连收起**：内部按秒存（1~3600），判定锚点是 `last_seen`（读到/检测到/休眠都算看见），
  且 `last_seen` 只对离线设备落盘——在线/休眠不写，避免重启首扫被旧时间戳误伤。
- **提醒**：阈值全局一个（默认 20%）；同一设备 30 分钟内不重复；充电/休眠/离线不提醒；
  全屏（铺满整块显示器）时压住，退出后补——判定是纯函数，Win32 只在一层里碰。
- **安装包**：装到 `%LOCALAPPDATA%\Programs\PowerHub`（`PrivilegesRequired=lowest`，不弹 UAC）；
  语言包随仓库走；未做代码签名（SmartScreen 会提示「未知发布者」，属预期）。
- **界面不变量**：玻璃白纱按 `(FACE_TARGET-背面)/(255-背面)` 反解；托盘数字按墨迹包围盒居中；
  `show_panel()` 顺序「归位页面 → 定位 → 截屏 → show」不可动；面板/托盘共用 `ordered_devices`。
- **命名**：中文「电量中枢」/ 英文 `PowerHub`；内部 `APP_NAME` 保留 `BatteryGlass`（配置迁移零成本）；
  版权人「毅One」。

## 三、未完成的待办

### 待决策（来自竞品调研，见 `docs/COMPETITIVE_ANALYSIS.md`；不做也不影响现有功能）

- **S1 一键导出诊断包**（推荐先做，≈半天）：托盘菜单导出 selfcheck 结果 + 最近日志 + 打码后的设备清单。
- **S2 每设备独立低电量阈值**（推荐，≈1 天）：现在全局一个值（`prefs.low_battery_threshold`）。
- **S4 发布自动化**：`v*` tag 触发 Actions 构建 → 上传两份资产 + `SHA256SUMS.txt`，替代手传。
- **S6 电量历史 + 剩余时间估算**（成本最高，最后评估）。
- S5 便携模式已在 v1.10.0 完成。
- 明确不做：多语言、任务栏内嵌、规则引擎、自动更新、代码签名（理由见该文档第五节）。

### 已知问题（未修）

1. **`DeviceRegistry.save_user_config()` 吞写盘异常**：只 `log.error` 并返回 `False`，
   磁盘瞬时失败时界面看着成功、重启后改动丢失。建议：重试一次 + 让上层感知 + 补测试。
2. **自启说明与真实路径脱节**：设置页没写清注册表位置与值名（`HKCU\...\Run`、值 `PowerHub`）；
   `autostart.open_task_manager_startup()` 已实现但未接到界面。
3. **`panel.subtitle` 用 `QSizePolicy.Ignored`**：超宽硬裁、无省略号。现有四种文案余量 ≥129px；
   加长时改用 `QFontMetrics.elidedText()`。
4. **待复核：副标题被裁成「正在扫」**：QA 报告，离屏未复现；需补截图与复现条件（窗口宽 / DPI / 页面），
   先别当 bug 修。
5. **`preview/` 截图停留在 10-20**：未反映 v1.8.1 之后的玻璃边缘、浅色设备色、品牌行等改动。

### 其它遗留

6. **飞智 `wireless_port` 无校准 UI**：换 USB 口只能手改 `devices.json`（配置结构已预留）。
7. **用户层配置缺单测**：「深合并只覆盖不删键」的通用行为没有专门测试（`protocol` 段已按版本刷新兜住）。
8. **用户层漫步者 notes 仍是旧文案**：数据迁移时是复制，不会自动刷新成内置新文案。

## 四、发布记录

| 版本 | 日期 | tag / 提交 | 摘要 |
|---|---|---|---|
| v1.10.1 | 2026-12-09 | `v1.10.1` | 安装向导简体中文；数据跟着程序走；全屏不打扰（含 v1.10.0 全部改动） |
| v1.9.2 | 2026-12-09 | 未单独发 Release | 打包改双产物（Setup + Portable）+ 命名规范化（已并入 v1.10.1 发布） |
| v1.9.1 | 2026-11-23 | `v1.9.1`（`ea053b5`） | 断连计时持久化，重启后不再复活已收起设备 |
| v1.9.0 及更早 | ≤2026-11-10 | 各自 tag | 见 GitHub Releases 历史 |

**v1.10.1 Release 已发布**（2026-12-09）：<https://github.com/Yi-One1/PowerHub/releases/tag/v1.10.1>，
tag 指向 `4888af4`。资产两份（GitHub 按规则剥掉中文名）：
`PowerHub_v1.10.1_Setup.exe` 33,756,289 字节、`PowerHub_v1.10.1_Portable.exe` 46,813,860 字节，
SHA-256 见 `docs/RELEASE_NOTES_v1.10.1.md`。

## 五、接续要点

- **跑测试**：`./.venv/Scripts/python.exe -m pytest`（`pytest.ini` 已带 `-q --basetemp=.pytest-tmp`，
  别重复加参数）。真机 live 用例在设备在线时通过、离线时 skip。**同一时刻只允许一个人跑全量**。
- **打包**：`./.venv/Scripts/python.exe tools/build_exe.py`（默认两份）/ `--portable-only` / `--setup-only`；
  安装版需 Inno Setup 6（ISCC 自动探测，可用 `ISCC_PATH` 覆盖）；目标 exe 被占用时先退出软件。
- **托盘测试**：把 `SWAP_DELAY_MS`、`CREATE_INTERVAL_MS` 归零，再空转事件循环跑完两轮定时器。
- **关键文件**：`app/core/paths.py`（版本 + 数据目录）、`app/config/devices.json`（设备规则 + 配置版本）、
  `app/core/config.py`（三层合并 + 偏好 + 协议刷新）、`app/core/protocols.py`（协议解析）、
  `app/core/model.py`（显示逻辑）、`app/core/presence.py`（断连收起）、`app/core/fullscreen.py`（全屏判定）、
  `app/ui/panel.py`（面板 + 提醒）、`app/ui/tray.py`（托盘）、`app/ui/settings.py`（设置页）、
  `tools/build_exe.py` + `tools/installer.iss`（打包）。
- **长期记忆**：`.workbuddy/memory/MEMORY.md`（不入 Git）；偏好、路径与测试基线的坑都记在那里。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main` 看差异，用 `git pull --no-rebase --no-edit origin main`
  合并后再推；**不要 rebase / force**（本文件与旧记录按提交哈希索引）。
- 认证失败：GitHub 不支持账号密码，改用 PAT（勾选 `repo`）或 `gh auth login`。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。

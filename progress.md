# 项目进展（progress）

> 更新：2026-11-23　版本：**v1.9.1**　仓库：<https://github.com/Yi-One1/PowerHub>
> 状态：源码与文档已完成，全量测试 **487 passed**；exe 打包与 Release 进度见「四、发布与收尾」。
> 配置目录：`%APPDATA%\BatteryGlass`（历史名保留，改名不迁移用户数据）。

## 一、已完成的事项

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
- **打包产物**：`电量中枢PowerHub_v<版本>.exe`（中英文名之间不再加下划线），
  PyInstaller 先用 ASCII 名打包再重命名；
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

## 三、未完成的待办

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
9. （已决定）`dist/` 历史产物与缓存**全部保留**，本轮不清理（用户 2026-11-23 确认）。
10. （待修正正文）v1.9.1 资产名无法含中文，线上就是 `PowerHub_v1.9.1.exe`；
    只需把 Release 正文换成 `docs/RELEASE_NOTES_v1.9.1.md` 的最新版本。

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
  - 正文：线上仍是改名前的版本（校验表写 `电量中枢_PowerHub_v1.9.1.exe`，且缺少
    「产物命名调整」一条）；把 `docs/RELEASE_NOTES_v1.9.1.md` 的「Release notes」
    整段重新粘贴即可，新的校验表已按线上 ASCII 名写。

## 五、接续要点

- 跑测试：`./.venv/Scripts/python.exe -m pytest`（`pytest.ini` 已带 `--basetemp=.pytest-tmp` 与 `-q`，
  不要再重复加参数）。真机 live 用例在设备在线时通过，离线时 skip。
- 打包：`./.venv/Scripts/python.exe tools/build_exe.py`（单文件）/ `--onedir`（目录版）；
  目标 exe 被占用时先退出软件；venv 重建后需补装 PyInstaller。
- 托盘测试：把 `SWAP_DELAY_MS`、`CREATE_INTERVAL_MS` 归零，再用空转事件循环跑完两轮定时器。
- 关键文件：`app/core/paths.py`（名称/版本）、`app/config/devices.json`（设备规则 + 配置版本）、
  `app/core/config.py`（三层合并 + 偏好 + 协议刷新）、`app/core/presence.py`（断连收起）、
  `app/core/protocols.py`（协议解析）、`app/core/model.py`（显示逻辑）、
  `app/ui/tray.py`（托盘）、`app/ui/settings.py`（设置页）、`app/core/autostart.py`（自启）。
- 长期记忆：`.workbuddy/memory/MEMORY.md`。该目录与 `dist/`、`.venv/` 均不入 Git。

### 推送 / 发布故障排查

- `rejected (fetch first)`：先 `git fetch origin main` 看差异，用
  `git pull --no-rebase --no-edit origin main` 合并后再推；**不要 rebase / force**。
- 认证失败：GitHub 不支持账号密码，改用 PAT（勾选 `repo`）或安装 GitHub CLI 后 `gh auth login`。
- 502 / schannel：`git config --global --unset http.proxy`、`--unset https.proxy` 后重试。

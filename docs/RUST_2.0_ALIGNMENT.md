# 1.x → 2.x 能力对齐与迁移记录

> 目的：记录 Rust 2.x 对 1.x（Python）能力的覆盖、明确不复刻的取舍，
> 以及 1.x 源码移除后的回滚方式。历史实现可从 tag `v1.10.1` 取回。

## 一、功能对齐（截至 2.5.0；2.2.3 起的 2.3.0 / 2.4.0 / 2.5.0 只改界面、交互与图标，能力面未变）

| 能力 | 1.x（Python） | 2.x（Rust） | 结论 |
|---|---|---|---|
| HID 枚举（含多接口） | hidapi | SetupAPI + hid.dll，22 个接口真机枚举通过 | 已对齐 |
| 罗技 HID++ 2.0 | 0x1004 / 0x1000 / 0x1001，接收器索引探测 + 5 分钟缓存 | 同左，报文构造 / 应答匹配有单测 | 已对齐 |
| 通用 HID 电量页 | hid.dll Battery Strength | 同左（HidP_GetUsageValue） | 已对齐 |
| 厂商被动报文 | prefix / mask + offset / bit / scale / invert | 同左 | 已对齐 |
| 厂商问答协议 | channels / Feature / 校验和 / 回显过滤 / presence | 同左；真机读通迈从 G98 PRO 与漫步者 G3 MAX | 已对齐 |
| XInput 手柄 | 四档电量、wired 不给数字 | 同左（xinput1_4 / 1_3 / 9_1_0 动态加载） | 已对齐 |
| USB 端口判链路 | 注册表 LocationInformation | 同左（`usb_port.rs`） | 已对齐 |
| 在线 / 断连 / 休眠 | 失败两次判离线、明确关闭立即离线、休眠保留上次值 | 同左；状态机有 11 项单测 | 已对齐 |
| 历史曲线 | 20 点去重 | 24 小时窗口（最多 1,440 点，只记变化值） | 已对齐（2.4.0 增强） |
| last_seen 持久化 | 只记离线设备，重启延续断连计时 | 同左 | 已对齐 |
| 断连收起 / 排序 / 托盘过滤 | presence.py 纯函数 | ph-monitor::presence 纯函数 | 已对齐 |
| 每设备一枚托盘图标 | QSystemTrayIcon | Tauri 托盘，逐设备 id、左键唤起、自绘右键菜单 | 已对齐（有意偏离 §9，见 ADR-0002） |
| 图标数字 / 电池壳 / 充电角标 | QPainter | 纯 Rust 超采样渲染器（环 / 条 / 数字 + 绿点 + 闪电） | 已对齐（像素级观感略有差异） |
| 低电量提醒 + 30 分钟冷却 | 托盘气泡 | Windows 通知（tauri-plugin-notification） | 已对齐 |
| 全屏时压住提醒 | 前台窗口矩形判定 | 同左（纯几何 + Win32 查询） | 已对齐 |
| 开机自启 | HKCU Run，旧值迁移 | 同左（`ph-shell::autostart`） | 已对齐 |
| 启动时最小化 | 只对自启生效 | 同左（`--autostart` + 标志判断） | 已对齐 |
| 单实例 | 互斥体 + 窗口类 | 同左（`Local\PowerHub.SingleInstance`） | 已对齐 |
| 数据目录 / 旧数据复制 | exe 同级 data，只补缺 | 同左（`storage::prepare`） | 已对齐 |
| 日志 / 崩溃留证 | app.log + 2 MiB 归档 | 同左 | 已对齐 |
| 主界面 | 柔光玻璃 + 卡片 + 三样式 | 880×620 自绘标题栏 + 左栏 + 卡片 + 环 / 条 / 数字 + 历史曲线 | 已对齐（背景改为中性主题） |
| 主题 | 四档 + 五套主题色 | 同左，CSS 令牌驱动；柔光玻璃 / 纯白退役 | 已对齐 |
| 设置页 | 设备清单 / 颜色 / 样式 / 托盘 / 启动 / 提醒 | 五节，后端模型驱动，含搜索与键盘操作 | 已对齐 |
| 托盘右键菜单 | 原生菜单 | 自绘分层菜单（2.1 起，ADR-0003） | 超出 1.x |
| 检查更新 | 无更新器 | GitHub 检查、SHA-256 校验、静默安装（2.1 起） | 超出 1.x |
| 设备清单增删 / 自动发现 | 有（discovery.py + 设置页新增） | 未实现「新增设备 / 自动入册 / 墓碑管理界面」 | **差异** |
| 演示数据 | `--demo` | 未实现 | **差异** |
| 多语言 | 简体中文 | 简体中文 | 一致 |

## 二、明确不打算一比一复刻的部分

1. **壁纸采样**：1.x 截屏取环境色；2.x 不做屏幕捕获（隐私与权限成本都高），
   界面改用中性灰主题与令牌化配色。
2. **托盘图标像素级一致**：同尺寸、同配色语义、同数字 / 外壳 / 充电角标，
   但字体与圆角由软件渲染器绘制，不追求逐像素相同。

## 三、2.1 相对 2.0 的变化

- 主题：两档背景（柔光玻璃 / 纯白）退役，改为四档主题 + 五套主题色。
- 设置页：从写死的卡片改为后端 `SettingsModel` 驱动；设备设置改成每台一组 5 行。
- 托盘：右键菜单改为自绘分层窗口，保留每设备图标。
- 新增：完整更新器、关于页与标题栏更新入口、关闭行为两档、数据目录更改与缓存清理。
- 详见 [`UI_STANDARDS_PLAN.md`](UI_STANDARDS_PLAN.md) 与 [`adr/`](adr)。

## 四、1.x 退场记录（已完成）

1. **源码移除**：v2.0.0 起删除 `app/`、`tests/`、`tools/`、`main.py`、
   `requirements*.txt`、`pytest.ini` 与 1.x 启动脚本。
2. **协议文件保留**：内置设备规则迁到仓库根 `config/devices.json`，
   由 Rust 编译期嵌入；后续维护只改这一份。
3. **数据迁移**：首次启动 2.x 会把 `%APPDATA%\BatteryGlass` 的
   `preferences.json` / `devices.json` **复制**到新数据目录（只补缺、不覆盖），
   旧文件保留，1.x 与 2.x 的数据目录互不破坏。
4. **回滚**：从 tag `v1.10.1` 取回 1.x 源码即可运行；2.x 的 `data/` 不需要删除。
5. **未随源码保留的文档**：1.x 文件说明书、新手指南、逐版本 Release notes
   与竞品调研已删除；发布历史仍在 GitHub Releases。

## 五、验收命令

```bat
cd desktop
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p ph-hid --bin ph-probe
cargo tauri build
```

真机读数基准（2026-12-09，本机）：

- 迈从 G98 PRO：100%，充电中，`13 4A 01 00 02 64 10 00`
- 漫步者 G3 MAX：实时读数正常（本次 72%），充电中，`D0 35 BB 0A 00 01 48 01`
- 罗技 GPW2：休眠中（动一下鼠标即可刷新）
- 飞智冰原狼 4：未连接（手柄未开）

测试与静态检查：`cargo test --workspace` 共 **250 项**通过，
`cargo clippy --workspace --all-targets -- -D warnings` 无警告。

安装包（2.2.2 时的一次本机构建）：`PowerHub-v2.2.2-setup.exe`；
VERSIONINFO：FileVersion / ProductVersion 均为 2.2.2，产品名 PowerHub；
未做代码签名（`NotSigned`），首次运行会有 SmartScreen 提示。

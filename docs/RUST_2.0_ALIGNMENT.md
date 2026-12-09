# Rust 2.0 与 Python 版对齐清单 / 退役方案

> 目的：把「Python 1.10.1 能做的」与「Rust + Tauri 2.0 现在能做的」逐项摆在一起，
> 决定 2.0 发布时哪些可以下线、哪些必须保留、以及旧版如何退场。

## 一、功能对齐

| 能力 | Python 1.10.1 | Rust 2.0 | 结论 |
|---|---|---|---|
| HID 枚举（含多接口） | hidapi | SetupAPI + hid.dll，22 个接口真机枚举通过 | 已对齐 |
| 罗技 HID++ 2.0 | 0x1004 / 0x1000 / 0x1001，接收器索引探测 + 5 分钟缓存 | 同左，报文构造/应答匹配有单测 | 已对齐 |
| 通用 HID 电量页 | hid.dll Battery Strength | 同左（HidP_GetUsageValue） | 已对齐 |
| 厂商被动报文 | prefix/mask + offset/bit/scale/invert | 同左 | 已对齐 |
| 厂商问答协议 | channels / Feature / 校验和 / 回显过滤 / presence | 同左；真机读通迈从 G98 PRO（100%）与漫步者 G3 MAX（67%） | 已对齐 |
| XInput 手柄 | 四档电量、wired 不给数字 | 同左（xinput1_4/1_3/9_1_0 动态加载） | 已对齐 |
| USB 端口判链路 | 注册表 LocationInformation | 同左（`usb_port.rs`） | 已对齐 |
| 在线 / 断连 / 休眠 | 失败两次判离线、明确关闭立即离线、休眠保留上次值 | 同左；状态机有 11 项单测 | 已对齐 |
| 历史曲线 | 20 点去重 | 同左 | 已对齐 |
| last_seen 持久化 | 只记离线设备，重启延续断连计时 | 同左 | 已对齐 |
| 断连收起 / 排序 / 托盘过滤 | presence.py 纯函数 | ph-monitor::presence 纯函数 | 已对齐 |
| 每设备一枚托盘图标 | QSystemTrayIcon | Tauri 托盘，逐设备 id、左键唤起、原生右键菜单 | 已对齐 |
| 图标数字 / 电池壳 / 充电角标 | QPainter | 纯 Rust 超采样渲染器（环/条/数字 + 绿点 + 闪电） | 已对齐（像素级观感略有差异） |
| 低电量提醒 + 30 分钟冷却 | 托盘气泡 | Windows 通知（tauri-plugin-notification） | 已对齐 |
| 全屏时压住提醒 | 前台窗口矩形判定 | 同左（纯几何 + Win32 查询） | 已对齐 |
| 开机自启 | HKCU Run，旧值迁移 | 同左（`ph-shell::autostart`） | 已对齐 |
| 启动时最小化 | 只对自启生效 | 同左（`--autostart` + 标志判断） | 已对齐 |
| 单实例 | 互斥体 + 窗口类 | 同左（`Local\PowerHub.SingleInstance`） | 已对齐 |
| 数据目录 / 旧数据复制 | exe 同级 data，只补缺 | 同左（`storage::prepare`） | 已对齐 |
| 日志 / 崩溃留证 | app.log + 2 MiB 归档 | 同左 | 已对齐 |
| 主界面 | 柔光玻璃 + 卡片 + 三样式 | 880×620 自绘标题栏 + 左栏 + 卡片 + 环/条/数字 + 历史曲线 | 已对齐（背景为 CSS 环境色，不再采样壁纸） |
| 设置页 | 设备清单 / 颜色 / 样式 / 托盘 / 启动 / 提醒 | 搜索 + 六节卡片，设备开关/颜色/样式/顺序/托盘 | 已对齐 |
| 设备清单增删 / 自动发现 | 有（discovery.py + 设置页新增） | 未实现「新增设备 / 自动入册 / 墓碑管理界面」 | **差异** |
| 演示数据 | `--demo` | 未实现 | **差异** |
| 关于页检查更新 | 无更新器 | 无更新器，关于页只显示版本/作者/许可 | 一致 |
| 多语言 | 简体中文 | 简体中文 | 一致 |

## 二、明确不打算一比一复刻的部分

1. **壁纸采样**：Python 版截屏取环境色；Rust 版不做屏幕捕获（隐私与权限成本都高），
   柔光玻璃改为固定环境色渐变 + 毛玻璃卡片，纯白背景一键切换。
2. **主题四档 + 五套主题色**：偏好 schema 在 2.0 保持不变（Q3 约定），
   当前跟随系统明暗 + 背景模式（柔光玻璃 / 纯白），不新增主题字段。
3. **自绘右键菜单**：托盘菜单使用 Windows 原生菜单，不重画分层窗口；
   换来的是零卡顿、无障碍与键盘行为天然正确。
4. **托盘图标像素级一致**：同尺寸、同配色语义、同数字/外壳/充电角标，
   但字体与圆角由软件渲染器绘制，不追求逐像素相同。

## 三、退役方案（Python 1.10.1 → Rust 2.0）

1. **并行期**：2.0 发布后 Python 版继续可用一个版本周期；README 顶部明确
   「Python 版为 1.x，Rust 版为 2.0」，两者数据目录互不覆盖。
2. **数据迁移**：首次启动 Rust 版自动把 `%APPDATA%\BatteryGlass` 的
   `preferences.json` / `devices.json` **复制**到新数据目录（只补缺、不覆盖）。
   Python 版卸载前不再写这两个文件即可，旧文件保留可回滚。
3. **回滚**：任一时刻删掉 `desktop/` 与 `2. Rust 预览.bat`、继续运行
   `1. 一键启动预览.bat` 即可回到 1.x；新数据目录不反向污染旧目录。
4. **下线 Python 版的条件**（全部满足才执行）：
   - 2.0 真机验收覆盖四台内置设备（罗技 / 飞智 / 迈从 / 漫步者）与至少一台新增设备；
   - 连续一个版本周期无「读不到电量」「托盘顺序错乱」「自启失效」类回归；
   - 用户确认不再需要 Python 版的壁纸采样与演示数据。
5. **下线动作**：删除 `app/`、`main.py`、`requirements*.txt`、`tools/` 中仅 Python 使用的脚本、
   `1. 一键启动预览.bat`；保留 `app/config/devices.json`（Rust 版编译期内嵌的同一份文件）
   —— 如需继续维护设备协议，把它移入 `desktop/crates/ph-app/config/` 后同步改 `include_str!` 路径。

## 四、验收命令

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

测试与静态检查：`cargo test --workspace` 共 **178 项**通过，
`cargo clippy --workspace --all-targets -- -D warnings` 无警告。

安装包（本机构建）：

- `desktop\target\x86_64-pc-windows-msvc\release\bundle\nsis\PowerHub_2.0.0_x64-setup.exe`（1.19 MiB）
- VERSIONINFO：FileVersion / ProductVersion 均为 2.0.0，产品名 PowerHub
- 未做代码签名（`NotSigned`），首次运行会有 SmartScreen 提示

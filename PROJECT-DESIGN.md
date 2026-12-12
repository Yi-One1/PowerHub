# 项目设计记录

> 只写「选了什么」与「和官方不同在哪」，不复制规范全文。
> 具体值以代码里的令牌为准；官方更新后以官方文档为准。

| 项 | 内容 |
|---|---|
| 平台 | Windows 11 桌面（Rust + Tauri 2 + WebView2） |
| 界面范围 | 单窗口两页：设备页 + 六节设置页；另有自绘托盘菜单 |
| 选用设计系统 | **Fluent 2 / Windows 11（WinUI 3）**，零组件库、自绘近似 |
| 官方入口 | 排版 learn.microsoft.com/windows/apps/design/style/typography<br>几何 learn.microsoft.com/windows/apps/design/signature-experiences/geometry<br>标题栏 learn.microsoft.com/windows/apps/design/basics/titlebar-design<br>颜色 learn.microsoft.com/windows/apps/design/signature-experiences/color<br>Fluent 2 fluent2.microsoft.design |
| 核对日期 | 2026-12-12 |
| 品牌字体 | 三档光学尺寸：正文 `"Segoe UI Variable Text"`、≤12px `"… Small"`、≥20px `"… Display"`。裸名 `"Segoe UI Variable"` 禁用（浏览器解析不到）。等宽 `Cascadia Mono` → `Consolas`；图标 `Segoe Fluent Icons` |
| 品牌色 | 无独立品牌色。跟随系统 / 浅色 / 深色用 Win11 系统蓝（浅 `#0067c0` / 深 `#4cc2ff`）；自定义档橙 / 粉 / 绿 / 蓝 / 紫只在自定义主题生效 |
| 负责人 | 毅One |

## 一、与官方一致、不要改回去

- 字号梯度 12/16、14/20、20/28；字重只用 400 / 600，不用 Bold / Italic，不出现 11.5 / 12.5 / 13.5 半档。
- 圆角按「圆角 ÷ 元素短边」选：卡片 12（720px 面板约 1.7%）、控件 6（24–32px 高约 19–25%）、内嵌件 4。
- 间距 4 的网格；组与组 12、行内边距 12/16、页面内容 24/32。
- 深色不用纯黑：底 `#202020`、卡片 `#2b2b2b`、三级文字 `#a8a8a8`。
- 颜色全走 CSS 变量；强调色只用于交互态与重要元素。
- 卡片为 1px 边框的平面卡片：无阴影、无背景模糊。
- 深色主题同时切换原生标题栏（DWM `DWMWA_USE_IMMERSIVE_DARK_MODE`），
  页面与窗框不分家；系统明暗变化时由前端重新同步。

## 二、例外清单（偏离官方，已确认保留）

| 项 | 项目取值 | 官方值 | 理由 |
|---|---|---|---|
| 标题栏高 | **40px** | 32px（放搜索框/头像时 48px） | 要同时放产品名、版本号、更新胶囊与窗口按钮；32px 会挤 |
| 窗口图标 | **18px** | 16px | 与左栏品牌图标同一张图，18px 在这个高度更清楚 |
| 标题栏产品名 | **14px / 600** | Caption 12/16 | 40px 自绘栏里 12px 偏小 |
| 左栏宽 / 内容区宽 | **186px / 720px** | 无固定值 | 固定宽度让拖动窗口时内容不跳；720px 是可读上限 |
| 卡片圆角 | **12px** | `OverlayCornerRadius` 8px | 按比例落在 1.4%–1.8%，与 BarWright / Barline 家族一致 |
| 控件圆角 | **6px** | `ControlCornerRadius` 4px | 24–32px 控件上 4px 偏方（12.5%），6px 约 19–25% |
| 开关尺寸 | **40×23**，滑块 15px、内缩 4px、位移 17px | 无官方 px | 与 Win11 设置页目测一致 |
| 紧凑按钮高 | **24px** | 无（官方标准 32px） | 行内与 20px 文字同高 |
| 卡片阴影 | **无** | Fluent 卡片可有轻阴影 | 信息密度高，阴影造成层级噪声；靠 1px 边框分层 |
| 托盘菜单 | 正文 **14px**、图标 **16px**、行高 **36px**、圆角 **8px** | 无官方 px | 与主界面同字号；8px 取官方 `OverlayCornerRadius` |
| 设备卡构图 | **环形电量 + 右侧信息** | 无标准组件 | 产品唯一记忆点；环是主视觉，其余保持克制 |

## 三、怎么守住

- 令牌唯一来源：`desktop/crates/ph-app/ui/dist/theme.css`；组件规则只允许 `var(--*)`。
- 契约测试在 `desktop/crates/ph-app/src/main.rs`：字号白名单、字重白名单、圆角与间距、无玻璃残留、关键结构。
- 改设计值顺序：先改 `PROJECT-DESIGN.md` 的例外段 → 再改令牌 → 最后改测试断言。反过来就是拿测试迁就代码。

## 四、本次（2.2.0）做了什么

见 `docs/UI_2.2.0_PLAN.md`：字号归位 12/14/20、圆角定档 12/6/4、卡片去阴影与模糊、
组件与动效重做、设备页与设置页重排、托盘菜单对齐。旧 2.1.0 的柔光玻璃字段只在迁移里保留。

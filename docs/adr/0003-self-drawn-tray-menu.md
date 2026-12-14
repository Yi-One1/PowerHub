# 自绘托盘右键菜单

原生 `TrackPopupMenuEx` 只能给出方角、无图标、无勾选列的菜单，做不出规范 §10 要求的圆角卡片、左侧图标列、勾选态与滑入动画。PowerHub 2.1 的托盘菜单改为 `ph-shell/src/menu.rs` 自绘。

决定：托盘右键处理只向宿主投递 `CMD_OPEN_TRAY_MENU` 后立即返回；菜单在宿主消息循环线程创建（不再每次右键新建线程），用分层窗口 + Direct2D / DirectWrite + WIC 绘制（与 Barline 的 flyout 同一套画法：7 层贴边阴影、圆角卡片、1px 描边），`UpdateLayeredWindow` 呈现，卡片外 `HTTRANSPARENT`，`WM_ACTIVATE` 失焦收起，不使用 `SetCapture`；入场 180ms、收起 110ms，首帧不透明并 `DwmFlush`。入场 / 收起每帧只调一次 `UpdateLayeredWindow`（`pptDst` 同时移动窗口），不逐帧重绘或重复 `SetWindowPos`；启动时预热 COM、图形工厂、窗口类与字体，菜单文案一次测量。菜单固定五项（开机自启勾选 / 分隔线 / 主界面 / 设置 / 版本 / 退出），颜色只跟随应用明暗，不跟随壁纸。后续主界面若要右键菜单，复用同一套模型与绘制，不再写第二套。

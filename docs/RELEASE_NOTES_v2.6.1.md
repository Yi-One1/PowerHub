# 电量中枢 PowerHub v2.6.1 发布说明

> 2026-12-15 · 补丁版本。四条都是修正与安装细节，配置格式、设备协议、界面结构均不变，可直接覆盖 2.6.0。

## 用户能看到的变化

- **版本号回到界面字体**：标题栏与侧栏的 `v2.6.1` 不再用代码等宽字体，和周围文字是同一套界面字形，数字仍按等宽对齐。
- **设备状态浮层只有一张卡片**：左键单击托盘图标弹出的浮层改成透明窗，卡片外面不再有一圈页面底色；悬停也不再冒出「打开设备设置 ›」。
- **托盘设置更干净**：设置 →「启动与关闭」→「托盘图标」两行下方的解释小字已删掉。
- **快捷方式叫「电量中枢PowerHub」**：桌面与开始菜单的快捷方式用中文名，老版本升级时旧快捷方式自动改名，不会留两份。
- **「安装的应用」里叫「电量中枢PowerHub」**：设置 → 应用里的卸载项不再显示 `PowerHub`，与快捷方式同名。

## 兼容性

- `preferences.json` / `devices.json` 格式未变，覆盖安装后设备顺序、颜色、改名全部保留。
- 安装目录、卸载注册表键、更新器匹配的名字仍是 `PowerHub`；快捷方式显示名与「安装的应用」里的显示名换成中文，因此不会出现并存安装。
- 便携版不建快捷方式，行为与 2.6.0 相同。

## 资产

| 形态 | `dist/` 里的名字 | GitHub Release 上的名字 |
| --- | --- | --- |
| 安装版 | `电量中枢PowerHub-v2.6.1-x64-setup.exe` | `PowerHub-v2.6.1-x64-setup.exe` |
| 便携版（zip） | `电量中枢PowerHub-v2.6.1-x64-portable.zip` | `PowerHub-v2.6.1-x64-portable.zip` |
| 旧名安装包（仅本次） | `电量中枢PowerHub-v2.6.1-setup.exe` | `PowerHub-v2.6.1-setup.exe` |

命名规则：英文名 - `v` 版本 - 架构 - 形态。`dist/` 里前面多一段中文名，GitHub 上传时会剥掉中文。
便携 zip 里是 `powerhub.exe` 与 `README.txt`，解压即用，数据在同目录 `data`。
旧名安装包只为 2.6.0 及更早的更新器准备（它们只认 `PowerHub-v<版本>-setup.exe`），下一个版本不再提供。

## 测试

- `cargo test --workspace`：323 项通过（ph-app 115 / ph-core 45 / ph-hid 59 / ph-monitor 37 / ph-shell 67）。
- `cargo clippy --workspace --all-targets -- -D warnings`：无警告。
- 安装包用 `cargo tauri build` 实测产出，`makensis` 编译无警告。
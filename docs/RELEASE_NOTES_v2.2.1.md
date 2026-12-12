# 电量中枢 PowerHub v2.2.1

2026-12-12 · 相对 v2.2.0 为 **PATCH**（字体与阅读体验修复；配置、数据与更新器兼容）

## 修复

- **滑块数值字体**：刷新间隔「60 秒」、低电量阈值「20%」等数值从
  `12/16 Small + 等宽` 改为 **14/20 Segoe UI Variable Text + `tabular-nums`**，
  与同一行的设置标签字号一致；数字仍按表格样式对齐。
- **更新说明行高**：更新内容正文从 `14px / 1.7` 改为官方 **14/20** 梯度。
- **字体回退**：`Segoe UI Variable Small` / `Display` 的回退链补上
  `Segoe UI Variable Text`，缺字体时不会跳成不协调的默认字形。
- 颜色值、版本号、路径等需要等宽对齐的内容仍保留等宽字体；普通数值不再误用。

## 文档

- README 按主流 GitHub 项目结构重排，补充安装版 / 便携版对比、SmartScreen 提示、
  数据目录、设备规则和构建注意事项。
- 增加应用截图 `docs/images/powerhub-devices.png`；后续界面更新可覆盖同名文件。

## 兼容性

- 配置键、数据目录、设备规则与 2.2.0 相同；从 2.2.0 覆盖安装无需迁移数据。
- 更新器仍只识别短横线资产名：`PowerHub-v<版本>-setup.exe` /
  `PowerHub-v<版本>-portable.exe`。
- 2.2.1 **不再生成**下划线兼容包；`_v2.2.0_Setup.exe` 只是 2.2.0 的一次性遗留。

## 安装

- 支持 Windows 11 x64（WebView2 随系统提供）。
- `-setup.exe`：按当前用户安装，卸载项在「应用和功能」；可覆盖安装 2.2.0。
- `-portable.exe`：单文件运行，数据在 exe 同级 `data`。
- 安装包未做代码签名，首次运行可能出现 SmartScreen；选择「更多信息 → 仍要运行」。
- 覆盖安装前建议备份原 `data` 目录。

## 资产

| 文件 | 大小 |
|---|---|
| 电量中枢PowerHub-v2.2.1-setup.exe | 1,292,174 字节 |
| 电量中枢PowerHub-v2.2.1-portable.exe | 3,476,480 字节 |

GitHub 上传时会自动去掉文件名里的中文；SHA-256 见 Release 资产详情里的 digest。

## 验证

- `cargo test --workspace`：**248 项通过**；`cargo clippy --workspace --all-targets -- -D warnings` 无警告。
- `build.ps1 -SkipTests` 构建成功；安装包与便携版的 FileVersion / ProductVersion 均为 `2.2.1`。
- 启动自检：`powerhub.exe --version` 输出 `电量中枢 PowerHub v2.2.1`。

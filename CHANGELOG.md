# 更新日志

本项目的重要变更记录在这里。格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [SemVer 2.0.0](https://semver.org/lang/zh-CN/)：不兼容变更升 MAJOR，向下兼容的新功能升 MINOR，
向下兼容的修复升 PATCH。每次发布的详细说明在 [`docs/`](docs/)，1.x 的实现从 tag `v1.10.1` 取回。

## [2.2.3] - 2026-12-13

### 修复

- **安装版被误判为便携版**：扫描卸载项时子键路径少了
  `Software\Microsoft\Windows\CurrentVersion\Uninstall\` 前缀，实际打开的是不存在的 `HKCU\PowerHub`；
  NSIS 写入的 `InstallLocation` 又带外层引号，原样比较永远不相等。两处叠加导致安装版全部走便携版分支。
- **自动更新只能手动下载**：判定修好后，安装版恢复「下载安装包 → 校验 digest → 静默安装 → 重启」流程；
  覆盖目标改用 `current_exe()`，不再信任注册表里可能过期的目录。扫描也改为收集全部卸载记录再逐条比对，
  1.x 旧记录排在前面不会误判。

### 界面

- **标题栏三按钮**：图标改画在 16 格、1.3 描边，热区仍 46×40；原先 24 格缩到 16px 只有 0.8px 线宽。
- **「恢复默认设置」**：从 24px 紧凑档回到 32px 标准白底按钮，首页与设置各节同步。
- **左栏导航**：每一项都有图标（首页 + 设置六节）；未选中 85% 不透明，选中取强调色。
- **左栏入口**：设置与返回改白底 + 1px 描边；设置图标换成 24 格、1.8 齿轮。
- **命名**：主界面导航项与页头统一为「首页」；设置页「设备」节保持原名。

### 文档

- README 按 GitHub 常见结构整理，补文档索引与安装版判定规则；新增本文件。
- 新增 2.2.3 发布说明与验收单；2.2.2 的安装包移入 `dist/历史版本/`。

### 仓库

- 移除 `desktop/.cargo/config.toml` 里写死的本机 MSVC / Windows SDK 库路径，构建配置恢复可移植；
  链接报缺库时由开发者设置 `LIB` 或使用 VS 开发者命令提示符。
- 更新器测试里的真实安装路径改成通用示例，避免把本机目录带进仓库。

### 测试

- `cargo test --workspace`：258 项通过（新增 4 条更新器判定测试）。
- `cargo clippy --workspace --all-targets -- -D warnings`：无警告。

## [2.2.2] - 2026-12-13

### 界面

- 数据与缓存页 6 行合并为 2 行，动作回到行内右侧。
- 左栏选中竖条改伪元素绘制，不再被圆角裁切；去掉选中投影。
- 布局类 10px 全部回到 4px 网格；关于页产品图标 18 → 16px；状态胶囊统一 22px。
- 滚动条滑块改胶囊并补悬停色；桌面光标改箭头；搜索框可选中文字。

### 开发

- 一键预览统一为 `1. 一键启动预览.ps1`（UTF-8 BOM + CRLF，5.1 / 7 均可）。
- 新增控件类型穷举测试与启动脚本编码测试，250 项通过。

## [2.2.1] - 2026-12-12

### 修复

- 滑块数值统一 14/20 Text + `tabular-nums`，更新说明正文回到 14/20。

### 文档

- README 重排，界面截图入库。

## [2.2.0] - 2026-12-12

### 变更

- 以 Fluent 2 / Win11 为设计基线，重做设备页、设置页、控件与自绘托盘菜单。
- 安装包改为短横线命名（`电量中枢PowerHub-v<版本>-setup.exe` / `-portable.exe`），更新器只识别新命名。
- 一次性上传 `电量中枢PowerHub_v2.2.0_Setup.exe`，供 2.1.0 旧客户端自动更新。

## [2.1.0] - 2026-12-10

### 新增

- Win11 界面规范化：主题、设置模型、控件、关于页、启动与关闭、数据与缓存。
- 自绘托盘菜单；GitHub Release 更新器（digest 校验、10 分钟节流、失败退避）。

## [2.0.0] - 2026-12-09

### 变更

- 用 Rust + Tauri 2 重写，移除 Python 1.x；每台设备一枚托盘图标；旧数据自动迁移。
- 不兼容 1.x 的配置与运行方式，属于 MAJOR。

## 1.x 系列

Python 实现，最后版本 `v1.10.1`。源码已从仓库移除，需要时从该 tag 取回；发布记录见 GitHub Releases。

[2.2.3]: https://github.com/Yi-One1/PowerHub/releases/tag/v2.2.3
[2.2.2]: https://github.com/Yi-One1/PowerHub/releases/tag/v2.2.2
[2.2.1]: https://github.com/Yi-One1/PowerHub/releases/tag/v2.2.1
[2.2.0]: https://github.com/Yi-One1/PowerHub/releases/tag/v2.2.0
[2.1.0]: https://github.com/Yi-One1/PowerHub/releases/tag/v2.1.0
[2.0.0]: https://github.com/Yi-One1/PowerHub/releases/tag/v2.0.0

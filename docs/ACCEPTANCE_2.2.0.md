# PowerHub 2.2.0 验收单

> 状态：2.2.0 已完成验收并发布；本单保留作验收记录。

## 一、仓库与测试

```powershell
cd G:\50_Dev\Projects\Active\PowerHub
git status --short                  # 应为空
git log --oneline -8                # 应看到 G1–G7 七个提交
cd desktop
cargo test --workspace              # 244 项通过
cargo clippy --workspace --all-targets -- -D warnings
```

## 二、便携版界面

1. 退出所有旧实例（托盘菜单「退出」）。
2. 运行 `dist\电量中枢PowerHub-v2.2.0-portable.exe`。
3. 设备页：
   - 标题栏版本为 `v2.2.0`；
   - 设备卡为 88px 环形电量，条形 / 数字样式正常；
   - 离线卡变淡，环形显示「—」；副标题不重复显示设备名；
   - 右侧汇总胶囊与底部同步时间正常。
4. 设置页：
   - 六节都能打开，搜索 `Ctrl` 可用；
   - 「显示与主题」四档主题 + 五套主题色；
   - 切到深色：页面、原生标题栏、系统按钮一起变深；切回浅色同理；
   - 「监测与提醒」行高与分组间距一致；
   - 点「恢复默认设置」：对话框为 400px、背景只变暗不模糊；「取消」可关闭。
5. 托盘：
   - 右键托盘图标（可能在溢出区）：菜单正文 14px、图标 16px、行高 36px；
   - 浅色 / 深色菜单都跟主题；
   - 勾选「开机自启动」、打开主界面 / 设置、退出都正常。
6. 关闭行为：
   - 「隐藏到托盘」档点关闭，窗口隐藏、进程还在；
   - 「退出程序」档点关闭，弹二次确认；取消后窗口保留。

## 三、安装包与命名

```powershell
cd dist
Get-ChildItem *2.2.0* | Select-Object Name,Length
Get-FileHash .\电量中枢PowerHub-v2.2.0-setup.exe -Algorithm SHA256
Get-FileHash .\电量中枢PowerHub-v2.2.0-portable.exe -Algorithm SHA256
```

预期：

| 文件 | 字节 |
|---|---|
| 电量中枢PowerHub-v2.2.0-setup.exe | 1,290,243 |
| 电量中枢PowerHub-v2.2.0-portable.exe | 3,475,456 |
| 电量中枢PowerHub_v2.2.0_Setup.exe | 1,290,243 |

- 本地 `Get-FileHash` 结果应与 GitHub Release 资产详情里的 SHA-256 digest 一致。
- 安装包属性里 FileVersion / ProductVersion 都应为 `2.2.0`，ProductName 仍为 `PowerHub`。
- 可选：双击 `-setup.exe` 覆盖安装，确认安装目录仍为 `PowerHub`、卸载项正常；
  安装前先备份 `data`。
- `_v2.2.0_Setup.exe` 只用于 2.1.0 旧客户端自动更新，不单独安装。

## 四、更新器命名

```powershell
cd desktop
cargo test -p ph-app asset_names_follow_the_hyphen_scheme
cargo test -p ph-app new_updater_ignores_the_legacy_asset
cargo test -p ph-app new_asset_wins_when_both_names_exist
```

三条都通过，说明新客户端只认 `PowerHub-v2.2.0-setup.exe`，不会被兼容包干扰。

## 五、记录

验收中发现的问题已修复并重新构建；后续版本请新建验收单，不复用本单。

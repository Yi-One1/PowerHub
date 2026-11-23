# Release：电量中枢 PowerHub v1.9.1

> 生成时间：2026-11-23；本地产物：`dist/电量中枢PowerHub_v1.9.1.exe`；
> 线上资产：`PowerHub_v1.9.1.exe`（GitHub 会剥离资产名中的中文）。
> 上一版：v1.9.0（2026-11-10）。

## Release title

```
电量中枢 PowerHub v1.9.1 · 重启后不再复活已收起设备
```

## Release notes

### 修复

- **重启后已收起的设备不再出现**：断连计时原来只存在内存里，重启后首轮扫描会把每台设备都当成
  “刚断开”，已经收起的老设备重新冒出来一个收起时长；首轮扫描完成前面板/托盘拿到空快照时也会先画出来。
  现在离线设备的最后出现时间会写进 `preferences.json`，重启后接着算，面板与托盘从首帧起就按同一规则过滤。
- 断连时长包含电脑关机期间的时间；设备重新连上后条目自动清除，不会被旧时间戳误伤。

### 说明

- 本版**没有改动设备协议**，升级不需要迁移配置，也不影响 `%APPDATA%\BatteryGlass` 里的用户数据。
- 在线/休眠设备不写入 `last_seen`：它们下次启动会被首轮扫描重新看见，不需要旧时间戳。
- 升级后第一次运行仍按旧逻辑从本轮启动开始计时；等设备真正被收起一次后，持久化才生效。

### 工程

- 新增 `tests/test_offline_persist.py`（8 条）：偏好往返、非法时间戳丢弃、只落盘离线设备、
  启动首帧过滤、599/600 秒边界、关闭自动收起、Monitor 续算。
- 全量自动化测试：**487 passed**（40 个测试文件 / 487 项）。
- 版本号按语义化版本升 **1.9.0 → 1.9.1**（bug 修复，patch）。
- 产物命名去掉中英文名之间的下划线：`电量中枢_PowerHub_v*` → `电量中枢PowerHub_v*`，
  `dist/` 内 9 个历史 exe 同步改名；本次上传请用新文件名。
- 文档同步：README、进度、项目文件说明书、新手操作指南。

### 下载与校验

| 文件 | 大小 | SHA-256 |
| --- | --- | --- |
| `PowerHub_v1.9.1.exe` | 46,679,980 字节（约 44.5 MiB） | `16b163cbfbbd0a0ba38b6b8585e9b0063f5eae7d7b0e206b727dc9f8c444fd4b` |

> GitHub Release 会自动去掉资产名里的中文，所以线上文件名是 `PowerHub_v1.9.1.exe`；
> 本地 `dist/` 仍保留 `电量中枢PowerHub_v1.9.1.exe`，两者字节数与 SHA-256 完全相同。

Windows 10/11 x64，绿色单文件，无需安装；未做代码签名，首次运行如出现 SmartScreen 提示属正常。
旧版本用户直接运行新 exe 即可；如果设置过开机自启并指向旧路径，请在设置页把自启动关一次再开一次。

## 发布步骤（手动）

1. 打开 <https://github.com/Yi-One1/PowerHub/releases/new>。
2. **Choose a tag** 填 `v1.9.1`，target 选包含本轮提交的 `main`。
3. **Release title** 用上面的标题；正文粘贴「Release notes」部分（含校验表）。
4. **Attach binaries** 上传 `dist/电量中枢PowerHub_v1.9.1.exe`；
   GitHub 会把它存成 `PowerHub_v1.9.1.exe`。
5. Publish release，然后核对资产 SHA-256 与上表一致。

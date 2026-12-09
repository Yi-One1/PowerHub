# Release：电量中枢 PowerHub v1.9.2

> 生成时间：2026-12-09；本轮起每次打包产出两份：
> `dist/电量中枢PowerHub_v1.9.2_Setup.exe`（安装版）与 `dist/电量中枢PowerHub_v1.9.2_Portable.exe`（免安装）。
> 线上资产会被 GitHub 剥掉中文，形如 `PowerHub_v1.9.2_Setup.exe`。
> 上一版：v1.9.1（2026-11-23）。

## Release title

```
电量中枢 PowerHub v1.9.2 · 一次打包，安装版与免安装版同时提供
```

## Release notes

### 变更

- **打包从「一份」变成「两份」**：一条命令同时产出安装版与免安装版，不再需要手动改参数区分。
  - `..._Setup.exe`：安装程序。装到 `%LOCALAPPDATA%\Programs\PowerHub`，免管理员、不弹 UAC；
    带开始菜单快捷方式、可选桌面图标，以及「设置 → 应用」里的卸载项。内层是目录版，冷启动更快。
  - `..._Portable.exe`：单文件免安装，双击即用、不写注册表，代价是每次启动解压 1~3 秒。
- **产物命名统一**为「中文名英文名_v版本号_后缀」，后缀只允许 `_Setup` / `_Portable`。
  历史版本（v1.7.0 ~ v1.9.1）的单文件产物不受影响，仍留在 `dist/` 里。
- 安装包的版本号、应用名、安装目录、图标、许可证全部由 `app/core/paths.py` 的常量注入，
  安装程序里显示的名称与 exe 文件名不会各说各话。

### 说明

- **软件功能本身没有变化**，本版只改打包与交付方式；设备协议未动，升级不需要迁移配置。
- 安装版与免安装版共用同一份 `%APPDATA%\BatteryGlass` 配置，两种形态换着用不会丢设备清单。
- 安装包的 `AppId` 固定，装新版本会覆盖旧版本，不会在「应用和功能」里留下两条。
- 安装包未做代码签名，首次运行 SmartScreen 会提示「未知发布者」，属预期；
  安装向导是英文的（Inno Setup 官方不带简体中文语言包）。

### 工程

- `tools/build_exe.py` 重构：默认两份都打，`--portable-only` / `--setup-only` 二选一用于快速验证；
  ISCC 路径自动探测（`ISCC_PATH` → 用户级 → 全局），找不到时给可执行的出路而不是半途失败。
- 新增 `tools/installer.iss`：Inno Setup 模板，**不写死版本号与应用名**，全部用 `{#}` 占位符 + `/D` 注入。
- 新增 `tests/test_build_exe.py`（11 条）与 `tests/test_ignore_rules.py`（3 条）；
  `test_version_source.py` 跟着新命名规则更新。
- `.gitignore` 增加本机私有规则段（`AGENTS.md` 不再进库）；`requirements-dev.txt` 补上 `pyinstaller`。
- 全量自动化测试：**501 passed**（42 个测试文件 / 501 项）。
- 版本号按语义化版本升 **1.9.1 → 1.9.2**（打包与交付方式变更，patch）。

### 下载与校验

| 文件 | 大小 | SHA-256 |
| --- | --- | --- |
| `PowerHub_v1.9.2_Setup.exe` | 33,741,621 字节（约 32.2 MiB） | `2cd5f0f453e187edab462d9e256d559b29d574e1a0576cba8fb0c4374ad0fcb6` |
| `PowerHub_v1.9.2_Portable.exe` | 46,804,320 字节（约 44.6 MiB） | `f52325b3e6a7a662a4e34ae7eae5c544f3d318e7b4fbc5ba2cd4b8d95d79f095` |

> 本地文件名带中文，线上资产名被 GitHub 剥成 `PowerHub_v1.9.2_Setup.exe` /
> `PowerHub_v1.9.2_Portable.exe`，字节数与 SHA-256 与本地完全相同。
>
> PyInstaller 的产物不保证逐字节可复现（嵌入了打包时间等元数据），
> 所以上表是**本次打包**的结果；自己重打一次，哈希会变，别拿旧表核对新文件。

Windows 10/11 x64。**想省事就下 `_Setup`**（装完有快捷方式和卸载项）；**想便携就下 `_Portable`**（单文件，不写注册表）。

## 发布步骤（手动兜底）

1. 打开 <https://github.com/Yi-One1/PowerHub/releases/new>。
2. **Choose a tag** 填 `v1.9.2`，target 选包含本轮提交的 `main`。
3. **Release title** 用上面的标题；正文粘贴「Release notes」部分（含校验表）。
4. **Attach binaries** 上传 `dist/电量中枢PowerHub_v1.9.2_Setup.exe` 与
   `dist/电量中枢PowerHub_v1.9.2_Portable.exe`；GitHub 存成去掉中文的名字。
5. Publish release，然后核对两个资产的 SHA-256 与上表一致。

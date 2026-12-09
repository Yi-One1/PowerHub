; 电量中枢 PowerHub 安装程序模板（Inno Setup 6）
;
; 不要直接编译本文件：所有可变项都由 tools/build_exe.py 用 /D 传进来，
; 版本号、应用名、产物名、源目录一律不在这里写死 —— 一旦写死就脱离了
; app/core/paths.py 的单一来源，头部胶囊、exe 文件名、安装程序版本号会三方打架。
;
; 手动编译（排查用），版本与名称照 build_exe.py 的 /D 参数补全：
;   ISCC.exe /DAppVersion=<版本> /DAppDisplayName=<中文名> ... tools\installer.iss

#ifndef AppVersion
  #error 缺少 /DAppVersion，请用 tools/build_exe.py 打包
#endif

[Setup]
; AppId 决定「同系列版本相互覆盖升级」，绝不能随版本变化，否则会出现两个卸载项
AppId={{B4E1C9A2-7F3D-4A8E-9C15-2D6F8A0B4E71}
AppName={#AppDisplayName}
AppVersion={#AppVersion}
AppVerName={#AppDisplayName} {#AppEnglishName} v{#AppVersion}
AppPublisher=毅One
AppPublisherURL=https://github.com/Yi-One1/PowerHub
AppSupportURL=https://github.com/Yi-One1/PowerHub
AppUpdatesURL=https://github.com/Yi-One1/PowerHub/releases
; 免管理员：装到当前用户的 LocalAppData\Programs 下，不弹 UAC，卸载项也在用户配置里
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#AppEnglishName}
DisableProgramGroupPage=yes
LicenseFile={#LicenseFile}
SetupIconFile={#SetupIconFile}
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppDisplayName} {#AppEnglishName}
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBaseFilename}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; 安装包本身不签名，SmartScreen 会提示「未知发布者」，属预期
MinVersion=10.0

[Languages]
; 简体中文语言包随仓库携带（tools/languages/），不依赖本机 Inno Setup 装了什么语言。
; 只有一种语言时，安装向导不会弹"选择语言"，直接中文到底。
Name: "chinesesimp"; MessagesFile: "languages\ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加任务："; Flags: unchecked

[Files]
; 整包拷贝：主程序在 appdir 里已被改成中文名（{#AppExeName}），
; _internal 运行库必须同目录，缺了 exe 打不开
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#AppDisplayName} {#AppEnglishName}"; Filename: "{app}\{#AppExeName}"
Name: "{autodesktop}\{#AppDisplayName} {#AppEnglishName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Parameters: "--tray"; Description: "立即启动 {#AppDisplayName}"; Flags: nowait postinstall skipifsilent

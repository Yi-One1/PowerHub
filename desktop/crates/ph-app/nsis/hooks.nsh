; 安装包的用户可见名与内部名分开：
;   内部名（productName / 安装目录 / 卸载注册表键 / 更新器）仍叫 PowerHub，
;   快捷方式与「应用和功能」里的卸载项都写「电量中枢PowerHub」（不留空格）。
;
; 快捷方式直接以中文名创建，不再借 Tauri 模板的英文名 PowerHub.lnk 改名：
; 模板的 CreateOrUpdateDesktopShortcut 用的是 CreateShortcut "$DESKTOP\PowerHub.lnk"，
; 同名文件会被直接覆盖——用户自己放在桌面、也叫 PowerHub 的快捷方式（例如指向
; 1. 一键启动预览.ps1 的那种）会借此被覆盖并改名。现在进安装段先把模板的自动建
; 快捷方式关掉（临时置 $NoShortcutMode = 1），装完由本文件直接用中文名创建；
; 桌面上的 PowerHub.lnk 全程不碰。
;
; 注意：tauri 生成的 installer.nsi 会把它 !include 在定义 PRODUCTNAME 之前，
; 所以顶层代码不能引用 ${*} 系列定义；依赖模板宏（IsShortcutTarget / SetLnkAppUserModelId）
; 的代码放在下面的 Hook 宏里——宏在使用点展开，那时模板的宏与变量都已就绪。

!define SHORTCUT_NAME "电量中枢PowerHub"
!define PRODUCT_DISPLAY_NAME "电量中枢PowerHub"

; 保存安装前的 /NS 标记：$NoShortcutMode 被我们临时改成 1，装完自己建快捷方式时
; 仍要按它本来的语义决定建不建。
Var PhSavedNoShortcut

; 安装页一开始：记住官方 /NS 标记，再让模板的建快捷方式函数直接返回
; （CreateOrUpdateStartMenuShortcut / CreateOrUpdateDesktopShortcut 看到
; $NoShortcutMode = 1 都不建）。
!macro NSIS_HOOK_PREINSTALL
  StrCpy $PhSavedNoShortcut $NoShortcutMode
  StrCpy $NoShortcutMode 1
!macroend

; 静默 / 被动安装与老版本升级走这里（此时完成页被跳过）。
; 顺手把「应用和功能」里的显示名改成中文：官方那段写的是 ${PRODUCTNAME}（英文），
; 卸载注册表键仍用英文名，只有 DisplayName 这一项换掉，升级与卸载都照原路走。
!macro NSIS_HOOK_POSTINSTALL
  ${If} $PhSavedNoShortcut <> 1
  ${AndIf} $UpdateMode <> 1
    ; 开始菜单：startMenuFolder 留空，快捷方式平铺在 $SMPROGRAMS 下；
    ; 若将来配了子目录，这里和卸载段的删除路径都要跟着改（契约测试盯着这一点）。
    CreateShortcut "$SMPROGRAMS\${SHORTCUT_NAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\${SHORTCUT_NAME}.lnk"

    ; 桌面：静默 / 被动安装没有完成页，直接建；图形安装由完成页的复选框决定。
    ${If} $PassiveMode = 1
    ${OrIf} ${Silent}
      CreateShortcut "$DESKTOP\${SHORTCUT_NAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      !insertmacro SetLnkAppUserModelId "$DESKTOP\${SHORTCUT_NAME}.lnk"
    ${EndIf}
  ${EndIf}
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayName" "${PRODUCT_DISPLAY_NAME}"
!macroend

; 图形安装的桌面快捷方式是完成页才建的：把完成页的动作换成「直接用中文名建」。
!macro NSIS_HOOK_PREFINISHPAGE
  !undef MUI_FINISHPAGE_SHOWREADME_FUNCTION
  !define MUI_FINISHPAGE_SHOWREADME_FUNCTION PH_CreateDesktopShortcut

  Function PH_CreateDesktopShortcut
    ${If} $PhSavedNoShortcut = 1
    ${OrIf} $UpdateMode = 1
      Return
    ${EndIf}
    CreateShortcut "$DESKTOP\${SHORTCUT_NAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$DESKTOP\${SHORTCUT_NAME}.lnk"
  FunctionEnd
!macroend

; 卸载时只清指向本程序 exe 的快捷方式（与官方卸载段同口径）：
; 名字相同但目标是别处（例如用户自己的预览脚本快捷方式）的文件不碰。
!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro IsShortcutTarget "$DESKTOP\${SHORTCUT_NAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
  Pop $0
  ${If} $0 = 1
    Delete "$DESKTOP\${SHORTCUT_NAME}.lnk"
  ${EndIf}
  !insertmacro IsShortcutTarget "$SMPROGRAMS\${SHORTCUT_NAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
  Pop $0
  ${If} $0 = 1
    Delete "$SMPROGRAMS\${SHORTCUT_NAME}.lnk"
  ${EndIf}
  ; 开机自启项现在用中文显示名，模板只删 ${PRODUCTNAME}，这里补删自己的值。
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCT_DISPLAY_NAME}"
  ; 系统通知的应用身份注册表（软件图标 + 中文显示名）和通知设置一起清掉。
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\${BUNDLEID}"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\${BUNDLEID}"
!macroend
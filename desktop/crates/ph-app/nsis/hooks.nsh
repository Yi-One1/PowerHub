; 安装包的用户可见名与内部名分开：
;   内部名（productName / 安装目录 / 卸载注册表键 / 更新器）仍叫 PowerHub，
;   快捷方式写「电量中枢PowerHub」，「应用和功能」里的卸载项写「电量中枢 PowerHub」。
;
; NSIS 侧改名的唯一入口就在这里：tauri 生成的 installer.nsi 会把它 !include 在
; 定义 PRODUCTNAME 之前，所以本文件不能引用 ${PRODUCTNAME}，两边名字各自写死，
; 由 ph-app 的契约测试盯着 tauri.conf.json 的 productName 别改跑。

!define SHORTCUT_NAME "电量中枢PowerHub"
!define PRODUCT_DISPLAY_NAME "电量中枢 PowerHub"
!define SHORTCUT_OLD "PowerHub"

; 把桌面上的英文名快捷方式改成中文名。
; 先删同名中文 .lnk 再 Rename：重装或重复点击都不会因为目标已存在而失败。
Function PH_RenameDesktopShortcut
  IfFileExists "$DESKTOP\${SHORTCUT_OLD}.lnk" 0 ph_desktop_done
    Delete "$DESKTOP\${SHORTCUT_NAME}.lnk"
    Rename "$DESKTOP\${SHORTCUT_OLD}.lnk" "$DESKTOP\${SHORTCUT_NAME}.lnk"
  ph_desktop_done:
FunctionEnd

; 开始菜单同样改中文名。startMenuFolder 留空，所以文件就平铺在 $SMPROGRAMS 下；
; 若将来配了子目录，这里和卸载段的删除路径都要跟着改（契约测试盯着这一点）。
Function PH_RenameStartMenuShortcut
  IfFileExists "$SMPROGRAMS\${SHORTCUT_OLD}.lnk" 0 ph_startmenu_done
    Delete "$SMPROGRAMS\${SHORTCUT_NAME}.lnk"
    Rename "$SMPROGRAMS\${SHORTCUT_OLD}.lnk" "$SMPROGRAMS\${SHORTCUT_NAME}.lnk"
  ph_startmenu_done:
FunctionEnd

; 完成页那颗「创建桌面快捷方式」：先走官方函数（写好目标与 AUMID），再改名。
Function PH_CreateDesktopShortcut
  Call CreateOrUpdateDesktopShortcut
  Call PH_RenameDesktopShortcut
FunctionEnd

; 静默 / 被动安装与老版本升级走这里（此时完成页被跳过）。
; 顺手把「应用和功能」里的显示名改成中文：官方那段写的是 ${PRODUCTNAME}（英文），
; 卸载注册表键仍用英文名，只有 DisplayName 这一项换掉，升级与卸载都照原路走。
!macro NSIS_HOOK_POSTINSTALL
  Call PH_RenameDesktopShortcut
  Call PH_RenameStartMenuShortcut
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayName" "${PRODUCT_DISPLAY_NAME}"
!macroend

; 图形安装的桌面快捷方式是完成页才建的，所以把完成页的动作换成「建完顺手改名」。
!macro NSIS_HOOK_PREFINISHPAGE
  !undef MUI_FINISHPAGE_SHOWREADME_FUNCTION
  !define MUI_FINISHPAGE_SHOWREADME_FUNCTION PH_CreateDesktopShortcut
!macroend

; 卸载时中文名 .lnk 不在官方删除清单里（它删的是 ${PRODUCTNAME}.lnk），必须自己清。
!macro NSIS_HOOK_PREUNINSTALL
  Delete "$DESKTOP\${SHORTCUT_NAME}.lnk"
  Delete "$SMPROGRAMS\${SHORTCUT_NAME}.lnk"
!macroend
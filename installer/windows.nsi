Unicode true
RequestExecutionLevel user

!include "MUI2.nsh"
!include "x64.nsh"
!include "nsDialogs.nsh"

!ifndef PAYLOAD_DIR
  !error "Define PAYLOAD_DIR as the absolute directory containing both Windows x64 executables."
!endif

!ifndef OUTPUT_FILE
  !define OUTPUT_FILE "CapsLock-Plus-Setup-x64.exe"
!endif

!define PRODUCT "CapsLock Plus"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CapsLockPlus"

Var RemoveConfig
Var RemoveConfigCheckbox

Name "${PRODUCT}"
OutFile "${OUTPUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\CapsLock Plus"
SetCompressor /SOLID lzma

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\capslock-plus.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start CapsLock Plus"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
UninstPage custom un.ConfirmPage un.SaveOptions
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!getdllversion "${PAYLOAD_DIR}\capslock-plus.exe" APP_VER_
!ifndef PRODUCT_VERSION
  !define PRODUCT_VERSION "${APP_VER_1}.${APP_VER_2}.${APP_VER_3}"
!endif
VIProductVersion "${APP_VER_1}.${APP_VER_2}.${APP_VER_3}.${APP_VER_4}"
VIAddVersionKey /LANG=${LANG_ENGLISH} "ProductName" "${PRODUCT}"
VIAddVersionKey /LANG=${LANG_ENGLISH} "FileDescription" "${PRODUCT} Setup"
VIAddVersionKey /LANG=${LANG_ENGLISH} "FileVersion" "${PRODUCT_VERSION}"
VIAddVersionKey /LANG=${LANG_ENGLISH} "ProductVersion" "${PRODUCT_VERSION}"
VIAddVersionKey /LANG=${LANG_ENGLISH} "LegalCopyright" ""

Function .onInit
  ${IfNot} ${IsNativeAMD64}
    MessageBox MB_OK|MB_ICONSTOP "This installer requires an x64 Windows PC."
    Abort
  ${EndIf}
FunctionEnd

; Stop before changing files if Windows still has either executable mapped.
!macro RequireClosed Executable
  ${If} ${FileExists} "$INSTDIR\${Executable}"
    System::Call 'kernel32::CreateFileW(w "$INSTDIR\${Executable}", i 0x40000000, i 7, p 0, i 3, i 0, p 0) p .r0'
    ${If} $0 == -1
      MessageBox MB_OK|MB_ICONSTOP "Close the CapsLock Plus settings window and exit the program from the tray menu, then try again." /SD IDOK
      SetErrorLevel 1
      Abort
    ${EndIf}
    System::Call 'kernel32::CloseHandle(p r0)'
  ${EndIf}
!macroend

Section "Install"
  SetShellVarContext current
  !insertmacro RequireClosed "capslock-plus.exe"
  !insertmacro RequireClosed "capslock-plus-settings.exe"

  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "${PAYLOAD_DIR}\capslock-plus.exe"
  File "${PAYLOAD_DIR}\capslock-plus-settings.exe"
  File "..\assets\LUCIDE-LICENSE.txt"
  SetOverwrite off
  File /oname=capslock-plus.conf "..\assets\default-capslock-plus.conf"
  SetOverwrite on
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\CapsLock Plus"
  CreateShortcut "$SMPROGRAMS\CapsLock Plus\CapsLock Plus.lnk" "$INSTDIR\capslock-plus.exe"
  CreateShortcut "$SMPROGRAMS\CapsLock Plus\CapsLock Plus Settings.lnk" "$INSTDIR\capslock-plus-settings.exe"

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${PRODUCT_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\capslock-plus.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '$\"$INSTDIR\uninstall.exe$\"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd


Function un.ConfirmPage
  !insertmacro MUI_HEADER_TEXT "Uninstall CapsLock Plus" "Remove CapsLock Plus from this computer."
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}

  ${NSD_CreateLabel} 0 0 100% 36u "CapsLock Plus, its settings program, and their shortcuts will be removed. Close both programs before continuing."
  Pop $0
  ${NSD_CreateCheckbox} 0 44u 100% 12u "Also delete my key mapping configuration"
  Pop $RemoveConfigCheckbox
  ${NSD_SetState} $RemoveConfigCheckbox $RemoveConfig
  nsDialogs::Show
FunctionEnd

Function un.SaveOptions
  ${NSD_GetState} $RemoveConfigCheckbox $RemoveConfig
FunctionEnd

; Keep the uninstall entry available if a tracked file cannot be removed.
!macro RemoveInstalledFile Path
  Delete "${Path}"
  ${If} ${FileExists} "${Path}"
    MessageBox MB_OK|MB_ICONSTOP "Could not remove:$\n${Path}$\nClose any program using it, then retry uninstalling." /SD IDOK
    SetErrorLevel 1
    Abort
  ${EndIf}
!macroend

Section "Uninstall"
  SetShellVarContext current
  !insertmacro RequireClosed "capslock-plus.exe"
  !insertmacro RequireClosed "capslock-plus-settings.exe"
  SetOutPath "$TEMP"

  !insertmacro RemoveInstalledFile "$INSTDIR\capslock-plus.exe"
  !insertmacro RemoveInstalledFile "$INSTDIR\capslock-plus-settings.exe"
  !insertmacro RemoveInstalledFile "$INSTDIR\LUCIDE-LICENSE.txt"
  !insertmacro RemoveInstalledFile "$INSTDIR\capslock-plus.conf.lock"
  ${If} $RemoveConfig == ${BST_CHECKED}
    !insertmacro RemoveInstalledFile "$INSTDIR\capslock-plus.conf"
  ${EndIf}

  !insertmacro RemoveInstalledFile "$SMPROGRAMS\CapsLock Plus\CapsLock Plus.lnk"
  !insertmacro RemoveInstalledFile "$SMPROGRAMS\CapsLock Plus\CapsLock Plus Settings.lnk"
  RMDir "$SMPROGRAMS\CapsLock Plus"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd

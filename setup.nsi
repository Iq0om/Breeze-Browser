Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
Name "Breeze 0.9.0"
OutFile "dist\Breeze-Setup-0.9.0-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Breeze\0.9.0"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "breeze.ico"
VIProductVersion "0.9.0.0"
VIAddVersionKey "ProductName" "Breeze"
VIAddVersionKey "FileDescription" "Breeze browser installer"
VIAddVersionKey "FileVersion" "0.9.0"
VIAddVersionKey "LegalCopyright" "Breeze contributors"
!define MUI_ABORTWARNING
!define MUI_ICON "breeze.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Breeze.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Arabic"
!insertmacro MUI_LANGUAGE "English"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\BreezeBrowser"
!define WV "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
Function .onInit
  IfSilent skipLang
  !insertmacro MUI_LANGDLL_DISPLAY
  skipLang:
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Breeze requires 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  SetRegView 32
  ReadRegStr $0 HKLM "${WV}" "pv"
  StrCmp $0 "" 0 check
  ReadRegStr $0 HKCU "${WV}" "pv"
  check:
  StrCmp $0 "" missing
  StrCmp $0 "0.0.0.0" missing ready
  missing:
    MessageBox MB_YESNO|MB_ICONQUESTION "Microsoft Edge WebView2 Runtime is required. Open Microsoft download page?" /SD IDNO IDNO cancel
    ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/"
  cancel:
    Abort
  ready:
FunctionEnd
Section "Breeze"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "dist\portable\WebView2Loader.dll"
  File "dist\portable\Breeze.exe"
  File "dist\portable\THIRD-PARTY.txt"
  File "dist\portable\README.md"
  FileOpen $1 "$INSTDIR\..\current.txt" w
  FileWrite $1 "0.9.0"
  FileClose $1
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortCut "$DESKTOP\Breeze.lnk" "$INSTDIR\Breeze.exe"
  CreateShortCut "$SMPROGRAMS\Breeze.lnk" "$INSTDIR\Breeze.exe"
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "Breeze Browser"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "0.9.0"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\Breeze.exe"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
SectionEnd
Section "Uninstall"
  SetShellVarContext current
  ReadRegStr $0 HKCU "${UNKEY}" "InstallLocation"
  StrCmp $0 "$INSTDIR" 0 files
    Delete "$DESKTOP\Breeze.lnk"
    Delete "$SMPROGRAMS\Breeze.lnk"
    Delete "$INSTDIR\..\current.txt"
    Delete "$INSTDIR\..\last-check"
    Delete "$INSTDIR\..\update.lock"
    DeleteRegKey HKCU "${UNKEY}"
  files:
  Delete "$INSTDIR\Breeze.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\THIRD-PARTY.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd

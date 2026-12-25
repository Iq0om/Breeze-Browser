Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
Name "Breeze 0.9.10"
OutFile "dist\Breeze-Setup-0.9.10-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Breeze\0.9.10"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "breeze.ico"
VIProductVersion "0.9.10.0"
VIAddVersionKey "ProductName" "Breeze"
VIAddVersionKey "FileDescription" "Breeze browser installer"
VIAddVersionKey "FileVersion" "0.9.10"
VIAddVersionKey "LegalCopyright" "Breeze contributors"
!define MUI_ABORTWARNING
!define MUI_ICON "breeze.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\..\BreezeLauncher.exe"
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
  GetFullPathName $R9 "$INSTDIR\.."
  SetOutPath "$R9"
  File /oname=BreezeLauncher.exe "dist\BreezeLauncher.exe"
  CreateShortCut "$DESKTOP\Breeze.lnk" "$R9\BreezeLauncher.exe"
  CreateShortCut "$SMPROGRAMS\Breeze.lnk" "$R9\BreezeLauncher.exe"
  ClearErrors
  StrCpy $0 1
  ExecWait '"$R9\BreezeLauncher.exe" --finish-breeze-install' $0
  IfErrors launch_error
  StrCmp $0 0 ready_to_register
  launch_error:
    SetErrorLevel 1
    Abort
  ready_to_register:
  SetOutPath "$INSTDIR"
  WriteRegStr HKCU "Software\Classes\BreezeHTML" "" "Breeze HTML Document"
  WriteRegStr HKCU "Software\Classes\BreezeHTML\DefaultIcon" "" '"$R9\BreezeLauncher.exe",0'
  WriteRegStr HKCU "Software\Classes\BreezeHTML\shell\open\command" "" '"$R9\BreezeLauncher.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\BreezeURL" "" "Breeze Web Link"
  WriteRegStr HKCU "Software\Classes\BreezeURL" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\BreezeURL\DefaultIcon" "" '"$R9\BreezeLauncher.exe",0'
  WriteRegStr HKCU "Software\Classes\BreezeURL\shell\open\command" "" '"$R9\BreezeLauncher.exe" "%1"'
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Breeze" "" "Breeze"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Breeze\DefaultIcon" "" '"$R9\BreezeLauncher.exe",0'
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Breeze\shell\open\command" "" '"$R9\BreezeLauncher.exe"'
  !define CAP "Software\Clients\StartMenuInternet\Breeze\Capabilities"
  WriteRegStr HKCU "${CAP}" "ApplicationName" "Breeze"
  WriteRegStr HKCU "${CAP}" "ApplicationDescription" "Browse the web with Breeze"
  WriteRegStr HKCU "${CAP}" "ApplicationIcon" '"$R9\BreezeLauncher.exe",0'
  WriteRegStr HKCU "${CAP}\StartMenu" "StartMenuInternet" "Breeze"
  WriteRegStr HKCU "${CAP}\URLAssociations" "http" "BreezeURL"
  WriteRegStr HKCU "${CAP}\URLAssociations" "https" "BreezeURL"
  WriteRegStr HKCU "${CAP}\FileAssociations" ".htm" "BreezeHTML"
  WriteRegStr HKCU "${CAP}\FileAssociations" ".html" "BreezeHTML"
  WriteRegStr HKCU "Software\RegisteredApplications" "Breeze" "${CAP}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "Breeze Browser"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "0.9.10"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$R9\BreezeLauncher.exe"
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
    Delete "$INSTDIR\..\BreezeLauncher.exe"
    Delete "$INSTDIR\..\current.txt"
    Delete "$INSTDIR\..\last-check"
    Delete "$INSTDIR\..\update.lock"
    DeleteRegValue HKCU "Software\RegisteredApplications" "Breeze"
    DeleteRegKey HKCU "Software\Clients\StartMenuInternet\Breeze"
    DeleteRegKey HKCU "Software\Classes\BreezeHTML"
    DeleteRegKey HKCU "Software\Classes\BreezeURL"
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
    DeleteRegKey HKCU "${UNKEY}"
  files:
  Delete "$INSTDIR\Breeze.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\THIRD-PARTY.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd

Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!ifndef VERSION
!define VERSION "1.0.0-beta.3"
!endif
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\dusk-idle"
!ifndef BINDIR
!define BINDIR "target\release"
!endif
!define MUI_ICON "dusk.ico"
!define MUI_UNICON "dusk.ico"
Name "dusk ${VERSION}"
OutFile "dist\dusk-${VERSION}-windows-x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\dusk-idle"
BrandingText "dusk   /   ${VERSION}"
VIProductVersion "1.0.0.3"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "ProductName" "dusk"
VIAddVersionKey "FileDescription" "dusk for Windows"
VIAddVersionKey "LegalCopyright" "Copyright 2026 dusk contributors"
!define MUI_WELCOMEPAGE_TITLE "Welcome to dusk"
!define MUI_WELCOMEPAGE_TEXT "Choose what stays open when you step away.$\r$\n$\r$\nThis installs dusk for your Windows account. The first time you open dusk, you can choose how it should behave when you step away.$\r$\n$\r$\nTo update, choose Exit dusk from the tray first."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\dusk.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro CheckRunning
  FindWindow $0 "DuskIdleAgent"
  FindWindow $1 "DuskIdlePanel"
  ${If} $0 != 0
  ${OrIf} $1 != 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "Close the dusk window and exit dusk from the tray first." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK "dusk requires 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  !insertmacro CheckRunning
  IfFileExists "$SMSTARTUP\dusk-idle.lnk" 0 +2
    SectionSetFlags 2 1
FunctionEnd
Function un.onInit
  !insertmacro CheckRunning
FunctionEnd

Section "dusk and Start menu shortcut" Core
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "${BINDIR}\dusk.exe"
  File "${BINDIR}\dusk-ui.exe"
  File "dusk.ico"
  File "LICENSE-MIT"
  File "LICENSE-APACHE"
  File "THIRD-PARTY-NOTICES.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortCut "$SMPROGRAMS\dusk-idle.lnk" "$INSTDIR\dusk.exe" "" "$INSTDIR\dusk.ico"
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "dusk"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\dusk.ico"
  WriteRegStr HKCU "${APPKEY}" "Publisher" "dusk contributors"
  WriteRegStr HKCU "${APPKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
  Delete "$SMSTARTUP\dusk-idle.lnk"
SectionEnd
Section /o "Install the dusk idle power plan" IdlePlan
  ExecWait '"$INSTDIR\dusk-ui.exe" --install-idle-plan' $0
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONINFORMATION "Windows did not install the dusk power plan. You can try again in Settings." /SD IDOK
  ${EndIf}
SectionEnd
Section /o "Start in the tray when I sign in" AutoRun
  CreateShortCut "$SMSTARTUP\dusk-idle.lnk" "$INSTDIR\dusk.exe" "--tray" "$INSTDIR\dusk.ico"
SectionEnd
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${Core} "Install the app, tray helper, and uninstaller for your account."
  !insertmacro MUI_DESCRIPTION_TEXT ${IdlePlan} "Add an optional AC power plan for the idle period. Your usual plan stays active until you step away."
  !insertmacro MUI_DESCRIPTION_TEXT ${AutoRun} "Launch dusk in the background when you sign into Windows."
!insertmacro MUI_FUNCTION_DESCRIPTION_END
Section "Uninstall"
  Delete "$SMSTARTUP\dusk-idle.lnk"
  Delete "$SMPROGRAMS\dusk-idle.lnk"
  DeleteRegKey HKCU "${APPKEY}"
  Delete "$INSTDIR\dusk.exe"
  Delete "$INSTDIR\dusk-ui.exe"
  Delete "$INSTDIR\dusk.ico"
  Delete "$INSTDIR\LICENSE-MIT"
  Delete "$INSTDIR\LICENSE-APACHE"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd

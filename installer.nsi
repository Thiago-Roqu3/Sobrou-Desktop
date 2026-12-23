Unicode true
RequestExecutionLevel user
Name "Sobrou Desktop"
OutFile "Sobrou-0.0.2-beta-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Sobrou"
SetCompressor /SOLID lzma
Icon "assets\sobrou.ico"
UninstallIcon "assets\sobrou.ico"
!include "MUI2.nsh"
!include "x64.nsh"
!include "WinVer.nsh"
!ifndef BINARY
  !define BINARY "target\release\sobrou.exe"
!endif
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\Sobrou"
!define MUI_ICON "assets\sobrou.ico"
!define MUI_UNICON "assets\sobrou.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Sobrou.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK "O Sobrou requer Windows 10 ou 11 de 64 bits."
    Abort
  ${EndIf}
FunctionEnd

Section
  SetOutPath "$INSTDIR"
  File /oname=Sobrou.exe "${BINARY}"
  File "THIRD-PARTY.txt"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\Sobrou.lnk" "$INSTDIR\Sobrou.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "Sobrou Desktop"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "0.0.2-beta"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\Sobrou.exe"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Sobrou.lnk"
  Delete "$INSTDIR\Sobrou.exe"
  Delete "$INSTDIR\THIRD-PARTY.txt"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd

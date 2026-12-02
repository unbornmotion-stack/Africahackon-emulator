; AfricaHackOn Windows installer (NSIS). Built by build-installer.sh.
Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "1.0.0"
!endif
!define APP "AfricaHackOn"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"

Name "${APP} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$PROGRAMFILES64\${APP}"
InstallDirRegKey HKLM "Software\${APP}" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
SetCompressorDictSize 64
BrandingText "${APP} - mobile security learning"

!define MUI_ICON "${SRC}\icon.ico"
!define MUI_UNICON "${SRC}\icon.ico"
!define MUI_WELCOMEPAGE_TITLE "Welcome to ${APP}"
!define MUI_WELCOMEPAGE_TEXT "A lightweight Android emulator for learning mobile application security.$\r$\n$\r$\nIt installs a small QEMU engine and Android tools (adb). Android itself (850 MB - 2.2 GB, your choice of version) is downloaded when you create your first device.$\r$\n$\r$\nFor good speed, keep $\"Windows Hypervisor Platform$\" selected on the next page."
!define MUI_FINISHPAGE_RUN "$INSTDIR\africahackon.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${APP}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${SRC}\LICENSE.txt"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "${APP} (required)" SecCore
  SectionIn RO
  SetOutPath "$INSTDIR"
  File /r "${SRC}\bundle\*.*"
  File "${SRC}\icon.ico"
  WriteRegStr HKLM "Software\${APP}" "InstallDir" "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "AfricaHackOn"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\africahackon.exe"
  WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1
  CreateDirectory "$SMPROGRAMS\${APP}"
  CreateShortcut "$SMPROGRAMS\${APP}\${APP}.lnk" "$INSTDIR\africahackon.exe" "" "$INSTDIR\icon.ico"
  CreateShortcut "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk" "$INSTDIR\uninstall.exe"
SectionEnd

Section "Desktop shortcut" SecDesktop
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\africahackon.exe" "" "$INSTDIR\icon.ico"
SectionEnd

Section "Windows Hypervisor Platform (much faster, may need a restart)" SecWHPX
  DetailPrint "Enabling Windows Hypervisor Platform..."
  ${DisableX64FSRedirection}
  nsExec::ExecToLog '"$WINDIR\System32\dism.exe" /online /enable-feature /featurename:HypervisorPlatform /all /norestart'
  Pop $0
  ${EnableX64FSRedirection}
  ${If} $0 == 3010
    SetRebootFlag true
    DetailPrint "Windows Hypervisor Platform enabled - restart Windows before first use."
  ${ElseIf} $0 == 0
    DetailPrint "Windows Hypervisor Platform is enabled."
  ${Else}
    DetailPrint "Could not enable Windows Hypervisor Platform (code $0). AfricaHackOn will still run, more slowly."
  ${EndIf}
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} "The emulator, a trimmed QEMU engine and adb."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Put an AfricaHackOn icon on the desktop."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecWHPX} "Turns on the Windows feature that lets QEMU use your CPU's virtualization (VT-x/AMD-V). Without it Android runs several times slower."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  ; stop running devices' helpers so files can be removed
  nsExec::Exec 'taskkill /F /IM qemu-system-x86_64.exe'
  nsExec::Exec 'taskkill /F /IM adb.exe'
  RMDir /r "$INSTDIR\qemu"
  RMDir /r "$INSTDIR\platform-tools"
  RMDir /r "$INSTDIR\licenses"
  Delete "$INSTDIR\africahackon.exe"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}\*.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegKey HKLM "${UNINST_KEY}"
  DeleteRegKey HKLM "Software\${APP}"
  ; devices + downloaded Android stay in %LOCALAPPDATA%\AfricaHackOn (delete by hand to free space)
SectionEnd

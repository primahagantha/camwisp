; CamWisp NSIS Installer Script
; Modern UI 2
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"
!include "nsDialogs.nsh"
!include "Sections.nsh"
ManifestDPIAware true
BrandingText "CamWisp  /  Windows x64"
!define MUI_BGCOLOR "FFFFFF"
!define MUI_TEXTCOLOR "102B35"

Name "CamWisp"
OutFile "..\dist\installer\PhoneCam-Setup-1.9.0.exe"
InstallDir "$PROGRAMFILES64\CamWisp"
RequestExecutionLevel admin
Var ExistingInstallDir

; UI Configuration
!define MUI_ABORTWARNING
!define MUI_ICON "..\assets\camwisp.ico"
!define MUI_UNICON "..\assets\camwisp.ico"

!define MUI_WELCOMEFINISHPAGE_BITMAP "..\assets\setup-welcome.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "..\assets\setup-header.bmp"
!define MUI_WELCOMEPAGE_TITLE "Your camera, ready for calls"
!define MUI_WELCOMEPAGE_TEXT "Use your phone or webcam in video calls.$\r$\n$\r$\nSetup installs the desktop app and CamWisp Camera. Choose USB tools only if you plan to connect an Android phone by cable.$\r$\n$\r$\nQuit CamWisp from the system tray before continuing."
!define MUI_COMPONENTSPAGE_SMALLDESC
!define MUI_COMPONENTSPAGE_TEXT_COMPLIST "Camera tools"
!define MUI_COMPONENTSPAGE_TEXT_TOP "Choose how you want to connect. Wi-Fi and Windows webcam input are included."
!define MUI_FINISHPAGE_TITLE "CamWisp is installed"
!define MUI_FINISHPAGE_TEXT "Open CamWisp and choose a camera. Once video starts, select CamWisp Camera in your call.$\r$\n$\r$\nYou can change your input at any time."
!define MUI_FINISHPAGE_RUN_NOTCHECKED
; Pages
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipUpgradeDirectoryPage
!insertmacro MUI_PAGE_DIRECTORY
Page custom ReviewSetup
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\camwisp.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch CamWisp"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Function FindExistingInstall
  StrCpy $ExistingInstallDir ""
  SetRegView 64
  ReadRegStr $0 HKLM "Software\PhoneCam" "Install_Dir"
  StrCmp $0 "" legacy
  IfFileExists "$0\camwisp.exe" found
  IfFileExists "$0\phonecam.exe" found
  legacy:
    SetRegView 32
    ReadRegStr $0 HKLM "Software\PhoneCam" "Install_Dir"
    SetRegView 64
    StrCmp $0 "" done
  IfFileExists "$0\camwisp.exe" found
  IfFileExists "$0\phonecam.exe" found done
  found:
    StrCpy $ExistingInstallDir "$0"
  done:
FunctionEnd

Function .onInit
  Call FindExistingInstall
  StrCmp $ExistingInstallDir "" done
  StrCmp $INSTDIR "$PROGRAMFILES64\CamWisp" 0 done
  StrCpy $INSTDIR "$ExistingInstallDir"
  done:
FunctionEnd

Function SkipUpgradeDirectoryPage
  ${If} $ExistingInstallDir != ""
    Abort
  ${EndIf}
FunctionEnd

Section "CamWisp Core (required)" SecCore
  SectionIn RO
  SetRegView 64

  ; Older uninstallers still own the shared registry entry and camera registration.
  ${If} $ExistingInstallDir != ""
  ${AndIf} $INSTDIR != $ExistingInstallDir
    MessageBox MB_ICONSTOP|MB_OK "Choose the existing CamWisp folder to upgrade in place: $ExistingInstallDir" /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}

  DetailPrint "Phone input requires Android 10 or later. Windows webcam input works without a phone."
  ; Preserve the user's live session if either version is running.
  check_running:
  FindWindow $0 "PhoneCamTrayWindow"
  ${If} $0 != 0
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Quit CamWisp from the system tray, then choose Retry. Setup will leave your current session running until you quit." /SD IDCANCEL IDRETRY check_running
    SetErrorLevel 1
    Abort
  ${EndIf}

  ClearErrors
  SetOverwrite on
  SetOutPath "$INSTDIR"

  ; Install unpacked binaries and resources (Windows 10 1809+ DirectShow & Windows 11 Media Foundation)
  File "..\dist\unpacked\camwisp.exe"
  File "..\dist\unpacked\PhoneCamVirtualCamera.dll"
  File "..\dist\unpacked\PhoneCamDirectShowCam.dll"
  File "..\dist\unpacked\phonecam-vcam-register.exe"
  File "..\assets\camwisp.ico"
!ifndef CAMWISP_LOCAL_DESKTOP_ONLY
  File /oname=CamWisp.apk "..\dist\unpacked\PhoneCam.apk"
!endif

  ; Install local offline AI vision models and ONNX Runtime DirectML (if staged)
  SetOutPath "$INSTDIR\models"
  File /nonfatal "..\dist\unpacked\models\*.*"
  SetOutPath "$INSTDIR"
  ${If} ${Errors}
    MessageBox MB_ICONSTOP|MB_OK "CamWisp files could not all be replaced. Close CamWisp and apps that use its camera, then rerun Setup in this folder." /SD IDOK
    SetErrorLevel 3
    Abort
  ${EndIf}

  ; Register Virtual Camera (auto-selects Media Foundation on Win11, DirectShow on Win10 1809+)
  DetailPrint "Registering CamWisp virtual camera..."
  nsExec::ExecToLog '"$INSTDIR\phonecam-vcam-register.exe" --register'
  Pop $0
  ${If} $0 != 0
    DetailPrint "Virtual camera registration failed (exit $0)."
    MessageBox MB_ICONSTOP|MB_OK "CamWisp Camera could not be registered. Close apps using the camera and rerun Setup in this folder." /SD IDOK
    SetErrorLevel 4
    Abort
  ${EndIf}

  ; Configure Windows Defender Firewall rules for Wi-Fi pairing & streaming
  DetailPrint "Configuring Windows Defender Firewall rules..."
  nsExec::Exec 'netsh advfirewall firewall delete rule name="PhoneCam TCP"'
  Pop $0
  nsExec::Exec 'netsh advfirewall firewall delete rule name="CamWisp TCP"'
  Pop $0
  nsExec::Exec 'netsh advfirewall firewall delete rule name="PhoneCam UDP"'
  Pop $0
  nsExec::Exec 'netsh advfirewall firewall delete rule name="CamWisp UDP"'
  Pop $0
  nsExec::ExecToLog 'netsh advfirewall firewall add rule name="CamWisp TCP" dir=in action=allow program="$INSTDIR\camwisp.exe" protocol=TCP localport=48721 remoteip=localsubnet profile=private'
  Pop $0
  ${If} $0 != 0
    DetailPrint "Warning: failed to add CamWisp TCP firewall rule (exit $0)."
  ${EndIf}
  nsExec::ExecToLog 'netsh advfirewall firewall add rule name="CamWisp UDP" dir=in action=allow program="$INSTDIR\camwisp.exe" protocol=UDP localport=48720 remoteip=localsubnet profile=private'
  Pop $0
  ${If} $0 != 0
    DetailPrint "Warning: failed to add CamWisp UDP firewall rule (exit $0)."
  ${EndIf}

  ; Write installation path into registry
  WriteRegStr HKLM "Software\PhoneCam" "Install_Dir" "$INSTDIR"

  ; Write uninstaller and Add/Remove Programs entry
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoneCam" "DisplayName" "CamWisp"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoneCam" "DisplayVersion" "1.9.0"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoneCam" "Publisher" "CamWisp"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoneCam" "DisplayIcon" "$INSTDIR\camwisp.ico"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoneCam" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoneCam" "NoModify" 1
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoneCam" "NoRepair" 1
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; Retire only known old shortcuts and the legacy executable after installation.
  Delete "$DESKTOP\PhoneCam.lnk"
  Delete "$SMPROGRAMS\PhoneCam\PhoneCam.lnk"
  Delete "$SMPROGRAMS\PhoneCam\Uninstall PhoneCam.lnk"
  RMDir "$SMPROGRAMS\PhoneCam"
  Delete "$INSTDIR\phonecam.exe"

  ; Use a new icon path to invalidate stale Explorer shortcut cache entries.
  ; Shortcuts
  CreateDirectory "$SMPROGRAMS\CamWisp"
  CreateShortcut "$SMPROGRAMS\CamWisp\CamWisp.lnk" "$INSTDIR\camwisp.exe" "" "$INSTDIR\camwisp.ico" 0
  Delete "$SMPROGRAMS\CamWisp\CamWisp - Local camera.lnk"
  CreateShortcut "$SMPROGRAMS\CamWisp\Uninstall CamWisp.lnk" "$INSTDIR\uninstall.exe" "" "$INSTDIR\camwisp.ico" 0
  CreateShortcut "$DESKTOP\CamWisp.lnk" "$INSTDIR\camwisp.exe" "" "$INSTDIR\camwisp.ico" 0

SectionEnd

Section /o "Android USB tools (ADB)" SecUsb
  SetOutPath "$INSTDIR"
  ; Never stop a running ADB server or force a reboot for a locked optional file.
  SetOverwrite try
  File "..\dist\unpacked\adb.exe"
  File "..\dist\unpacked\AdbWinApi.dll"
  File "..\dist\unpacked\AdbWinUsbApi.dll"
  SetOverwrite on
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} "CamWisp desktop, local effects and the virtual camera for calls."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecUsb} "Optional Android platform tools for USB. Skip this for Wi-Fi, webcams or NVIDIA Broadcast. Existing tools are left in place if busy."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Function ReviewSetup
  !insertmacro MUI_HEADER_TEXT "Ready to install CamWisp" "Review your camera and connection options."
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}

  CreateFont $1 "Segoe UI" 10 600
  ${NSD_CreateLabel} 0 0 100% 14u "Camera for video calls"
  Pop $2
  SendMessage $2 ${WM_SETFONT} $1 1
  ${NSD_CreateLabel} 0 16u 100% 21u "CamWisp Camera will appear in your video apps. Select it in your meeting app after starting a stream."
  Pop $2

  ${NSD_CreateLabel} 0 40u 100% 14u "Inputs"
  Pop $2
  SendMessage $2 ${WM_SETFONT} $1 1
  ${If} ${SectionIsSelected} ${SecUsb}
    StrCpy $3 "Android over Wi-Fi or USB, local webcams and NVIDIA Broadcast. USB tools (ADB) will be installed."
  ${Else}
    StrCpy $3 "Android over Wi-Fi, local webcams and NVIDIA Broadcast. Setup will skip USB tools (ADB)."
  ${EndIf}
  ${NSD_CreateLabel} 0 56u 100% 22u "$3"
  Pop $2

  ${NSD_CreateLabel} 0 82u 100% 14u "Install location"
  Pop $2
  SendMessage $2 ${WM_SETFONT} $1 1
  ${NSD_CreateText} 0 98u 100% 14u "$INSTDIR"
  Pop $2
  SendMessage $2 ${EM_SETREADONLY} 1 0
  ${NSD_CreateLabel} 0 119u 100% 21u "Close apps using CamWisp Camera before installing. Existing pairings are kept on this PC."
  Pop $2
  nsDialogs::Show
  System::Call 'gdi32::DeleteObject(p r1)'
FunctionEnd

Section "Uninstall"
  SetRegView 64
  ; Stop running phonecam
  nsExec::Exec 'taskkill /F /IM camwisp.exe'

  ; Unregister Virtual Camera
  DetailPrint "Unregistering CamWisp virtual camera..."
  nsExec::ExecToLog '"$INSTDIR\phonecam-vcam-register.exe" --unregister'
  Pop $0
  ${If} $0 != 0
    DetailPrint "Warning: virtual camera unregistration exited with code $0."
  ${EndIf}

  ; Remove Windows Defender Firewall rules
  DetailPrint "Removing Windows Defender Firewall rules..."
  nsExec::ExecToLog 'netsh advfirewall firewall delete rule name="PhoneCam TCP"'
  Pop $0
  nsExec::ExecToLog 'netsh advfirewall firewall delete rule name="CamWisp TCP"'
  Pop $0
  nsExec::ExecToLog 'netsh advfirewall firewall delete rule name="PhoneCam UDP"'
  Pop $0
  nsExec::ExecToLog 'netsh advfirewall firewall delete rule name="CamWisp UDP"'
  Pop $0

  ; Remove shortcuts
  Delete "$DESKTOP\CamWisp.lnk"
  Delete "$SMPROGRAMS\CamWisp\CamWisp.lnk"
  Delete "$SMPROGRAMS\CamWisp\CamWisp - Local camera.lnk"
  Delete "$SMPROGRAMS\CamWisp\Uninstall CamWisp.lnk"
  RMDir "$SMPROGRAMS\CamWisp"

  ; Remove optional local AI vision models, checksum sidecars & ONNX Runtime
  Delete "$INSTDIR\models\*.onnx"
  Delete "$INSTDIR\models\*.sha256"
  Delete "$INSTDIR\models\onnxruntime*.dll"
  RMDir /r "$INSTDIR\models"

  ; Remove shared-memory framebus backing file & ProgramData directory
  DetailPrint "Cleaning the CamWisp frame buffer..."
  Delete "$COMMONPROGRAMDATA\PhoneCam\framebuffer-v2.bin"
  RMDir "$COMMONPROGRAMDATA\PhoneCam"

  ; Remove installed files
  Delete "$INSTDIR\camwisp.exe"
  Delete "$INSTDIR\PhoneCamVirtualCamera.dll"
  Delete "$INSTDIR\PhoneCamDirectShowCam.dll"
  Delete "$INSTDIR\phonecam-vcam-register.exe"
  Delete "$INSTDIR\adb.exe"
  Delete "$INSTDIR\AdbWinApi.dll"
  Delete "$INSTDIR\AdbWinUsbApi.dll"
  Delete "$INSTDIR\camwisp.ico"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\CamWisp.apk"
  Delete "$INSTDIR\PhoneCam.apk"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  ; Clean registry
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoneCam"
  DeleteRegKey HKLM "Software\PhoneCam"
SectionEnd

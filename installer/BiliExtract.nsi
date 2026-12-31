Unicode true
SetCompressor /SOLID lzma

!define APP_NAME "BiliExtract"
!define APP_VERSION "1.2.1"
!define APP_PUBLISHER "ZacharyWZH"
!define APP_EXE "BiliExtract.exe"

Name "BiliExtract"
Caption "安装 BiliExtract"
BrandingText "BiliExtract · 哔哩视频提取器"
OutFile "..\dist\BiliExtract-v1.2.1-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\BiliExtract"
InstallDirRegKey HKCU "Software\BiliExtract" "InstallDir"
RequestExecutionLevel user
ShowInstDetails show
ShowUninstDetails show

VIProductVersion "1.2.1.0"
VIAddVersionKey /LANG=2052 "ProductName" "BiliExtract"
VIAddVersionKey /LANG=2052 "FileDescription" "BiliExtract 安装程序"
VIAddVersionKey /LANG=2052 "CompanyName" "ZacharyWZH"
VIAddVersionKey /LANG=2052 "LegalCopyright" "Copyright (c) 2026 ZacharyWZH"
VIAddVersionKey /LANG=2052 "FileVersion" "1.2.1"
VIAddVersionKey /LANG=2052 "ProductVersion" "1.2.1"

!include "MUI2.nsh"

!define MUI_ABORTWARNING
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_WELCOMEPAGE_TITLE "欢迎安装 BiliExtract"
!define MUI_WELCOMEPAGE_TEXT "BiliExtract 是一款用 Rust 编写的 B 站视频提取工具，可将视频流与音频流无损合并为 MP4。$\r$\n$\r$\n本安装程序将为当前用户安装 BiliExtract（无需管理员权限）。安装完成后，可直接启动程序。$\r$\n$\r$\n点击“下一步”继续。"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "启动 BiliExtract"
!define MUI_FINISHPAGE_TITLE "BiliExtract 安装完成"
!define MUI_FINISHPAGE_TEXT "BiliExtract 已安装到：$\r$\n$INSTDIR$\r$\n$\r$\n点击“完成”退出安装程序，并启动 BiliExtract。"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"

Section "BiliExtract" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File /oname=${APP_EXE} "..\target\release\biliextract.exe"
  File "..\LICENSE"
  File "..\THIRD_PARTY_NOTICES.md"
  File "..\README.md"
  File "..\SIGNING.md"
  SetOutPath "$INSTDIR\signing"
  File "..\signing\ZacharyWZH-codesign.cer"
  SetOutPath "$INSTDIR\assets"
  File "..\assets\icon.png"
  File "..\assets\icon.ico"
  SetOutPath "$INSTDIR\docs"
  File "..\docs\screenshot-main.png"
  File "..\docs\screenshot-login.png"
  File "..\docs\screenshot-licenses.png"
  File "..\docs\screenshot-toast.png"
  SetOutPath "$INSTDIR"

  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateDirectory "$SMPROGRAMS\BiliExtract"
  CreateShortcut "$SMPROGRAMS\BiliExtract\BiliExtract.lnk" "$INSTDIR\${APP_EXE}"
  CreateShortcut "$SMPROGRAMS\BiliExtract\卸载 BiliExtract.lnk" "$INSTDIR\uninstall.exe"
  CreateShortcut "$DESKTOP\BiliExtract.lnk" "$INSTDIR\${APP_EXE}"

  WriteRegStr HKCU "Software\BiliExtract" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BiliExtract" "DisplayName" "BiliExtract"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BiliExtract" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BiliExtract" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BiliExtract" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BiliExtract" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BiliExtract" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BiliExtract" "QuietUninstallString" "$\"$INSTDIR\uninstall.exe$\" /S"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BiliExtract" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BiliExtract" "NoRepair" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BiliExtract" "EstimatedSize" 114688
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\BiliExtract.lnk"
  Delete "$SMPROGRAMS\BiliExtract\BiliExtract.lnk"
  Delete "$SMPROGRAMS\BiliExtract\卸载 BiliExtract.lnk"
  RMDir "$SMPROGRAMS\BiliExtract"

  Delete "$INSTDIR\docs\screenshot-main.png"
  Delete "$INSTDIR\docs\screenshot-login.png"
  Delete "$INSTDIR\docs\screenshot-licenses.png"
  Delete "$INSTDIR\docs\screenshot-toast.png"
  RMDir "$INSTDIR\docs"
  Delete "$INSTDIR\signing\ZacharyWZH-codesign.cer"
  RMDir "$INSTDIR\signing"
  Delete "$INSTDIR\assets\icon.png"
  Delete "$INSTDIR\assets\icon.ico"
  RMDir "$INSTDIR\assets"
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\SIGNING.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\BiliExtract"
  DeleteRegKey HKCU "Software\BiliExtract"
SectionEnd

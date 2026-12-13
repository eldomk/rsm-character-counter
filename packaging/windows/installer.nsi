; Character Counter - one-click installer (cargo-packager NSIS template).
; Like the Electron version: no wizard pages, installs for the current user
; (no admin rights), creates shortcuts and starts the app when done.
; Values in double braces are filled in by cargo-packager.

SetCompressor /SOLID lzma
Unicode true

!include MUI2.nsh
!include FileFunc.nsh

!define PRODUCTNAME "{{product_name}}"
!define MANUFACTURER "{{manufacturer}}"
!define VERSION "{{version}}"
!define VERSIONWITHBUILD "{{version_with_build}}"
!define MAINBINARYNAME "{{main_binary_name}}"
!define MAINBINARYSRCPATH "{{main_binary_path}}"
!define INSTALLERICON "{{installer_icon}}"
!define COPYRIGHT "{{copyright}}"
!define OUTFILE "{{out_file}}"
!define PLUGINSPATH "{{additional_plugins_path}}"
!define ESTIMATEDSIZE "{{estimated_size}}"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}"

Name "$(DisplayName)"
Caption "$(InstallingCaption)"
BrandingText "$(DisplayName) ${VERSION}"
OutFile "${OUTFILE}"
RequestExecutionLevel user
; Folder name is the same in every language.
InstallDir "$LOCALAPPDATA\Programs\RSM Character Counter"
ShowInstDetails nevershow
ShowUninstDetails nevershow
AutoCloseWindow true

VIProductVersion "${VERSIONWITHBUILD}"
VIAddVersionKey /LANG=0 "ProductName" "RSM Character Counter"
VIAddVersionKey /LANG=0 "FileDescription" "RSM Character Counter Setup"
VIAddVersionKey /LANG=0 "LegalCopyright" "${COPYRIGHT}"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"

!if "${PLUGINSPATH}" != ""
  !addplugindir "${PLUGINSPATH}"
!endif

!if "${INSTALLERICON}" != ""
  !define MUI_ICON "${INSTALLERICON}"
  !define MUI_UNICON "${INSTALLERICON}"
!endif

; Only the progress page: installing is a single double-click.
!define MUI_INSTFILESPAGE_FINISHHEADER_TEXT "$(InstallDone)"
!define MUI_INSTFILESPAGE_FINISHHEADER_SUBTEXT " "
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; The Windows display language picks the language: Japanese on Japanese Windows,
; English (the first one) everywhere else.
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Japanese"

LangString DisplayName ${LANG_ENGLISH} "RSM Character Counter"
LangString DisplayName ${LANG_JAPANESE} "RSM文字数カウンター"
LangString InstallingCaption ${LANG_ENGLISH} "Installing RSM Character Counter"
LangString InstallingCaption ${LANG_JAPANESE} "RSM文字数カウンターをインストールしています"
LangString InstallDone ${LANG_ENGLISH} "Installation complete"
LangString InstallDone ${LANG_JAPANESE} "インストールが完了しました"

; Close a running copy so its files can be replaced.
!macro CloseRunningApp
  nsis_tauri_utils::FindProcess "${MAINBINARYNAME}.exe"
  Pop $R0
  ${If} $R0 = 0
    nsis_tauri_utils::KillProcess "${MAINBINARYNAME}.exe"
    Pop $R0
    Sleep 500
  ${EndIf}
!macroend

; Shortcuts are named in the install language; remove both names.
!macro DeleteShortcuts
  Delete "$SMPROGRAMS\RSM Character Counter.lnk"
  Delete "$DESKTOP\RSM Character Counter.lnk"
  Delete "$SMPROGRAMS\RSM文字数カウンター.lnk"
  Delete "$DESKTOP\RSM文字数カウンター.lnk"
!macroend

Section "Install"
  !insertmacro CloseRunningApp

  SetOutPath "$INSTDIR"
  File "/oname=${MAINBINARYNAME}.exe" "${MAINBINARYSRCPATH}"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Remove shortcuts of an earlier install made in the other language.
  !insertmacro DeleteShortcuts
  CreateShortcut "$SMPROGRAMS\$(DisplayName).lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
  CreateShortcut "$DESKTOP\$(DisplayName).lnk" "$INSTDIR\${MAINBINARYNAME}.exe"

  ; Entry in "Installed apps".
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "$(DisplayName)"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\""
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "${MANUFACTURER}"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" "${ESTIMATEDSIZE}"
SectionEnd

Function .onInstSuccess
  ; Start the app, like the Electron one-click installer. Skipped for /S (silent) installs.
  IfSilent +2
    Exec '"$INSTDIR\${MAINBINARYNAME}.exe"'
FunctionEnd

Section "Uninstall"
  !insertmacro CloseRunningApp

  Delete "$INSTDIR\${MAINBINARYNAME}.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  !insertmacro DeleteShortcuts
  DeleteRegKey HKCU "${UNINSTKEY}"
  ; Settings (%APPDATA%\CharacterCounter) are kept, as with the Electron version.
SectionEnd

Unicode true
RequestExecutionLevel user
Name "Plicowarden"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Plicowarden"
Icon "icons\plicowarden.ico"
UninstallIcon "icons\plicowarden.ico"
SetCompressor /SOLID lzma
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\Plicowarden"

Page license
LicenseData "LICENSE"
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section
    SetOutPath "$INSTDIR"
    File "plicowarden.exe"
    File "LICENSE"
    File "icons\plicowarden.ico"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\Plicowarden.lnk" "$INSTDIR\plicowarden.exe" "" "$INSTDIR\plicowarden.ico"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "Plicowarden"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL}" "Publisher" "SunDoge"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\plicowarden.ico"
    WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
    WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

Section "Uninstall"
    Delete "$SMPROGRAMS\Plicowarden.lnk"
    Delete "$INSTDIR\plicowarden.exe"
    Delete "$INSTDIR\plicowarden.ico"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd

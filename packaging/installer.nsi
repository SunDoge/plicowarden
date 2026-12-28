Unicode true
Name "Plicowarden"
OutFile "${OUTPUT}"
SetCompressor /SOLID lzma
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\Plicowarden"

; Anvix supplies portable paths. NSIS File on Windows needs backslashes.
!searchreplace ICON_PATH "${ICON_FILE}" "/" "\"
!define MUI_ICON "${ICON_PATH}"
!define MUI_UNICON "${ICON_PATH}"
!define MULTIUSER_EXECUTIONLEVEL Highest
!define MULTIUSER_MUI
!define MULTIUSER_USE_PROGRAMFILES64
!define MULTIUSER_INSTALLMODE_DEFAULT_CURRENTUSER
!define MULTIUSER_INSTALLMODE_COMMANDLINE
!define MULTIUSER_INSTALLMODE_INSTDIR "Plicowarden"
!define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_KEY "${UNINSTALL}"
!define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_VALUENAME "DisplayName"
!define MULTIUSER_INSTALLMODE_FUNCTION RestoreInstallDirectory
!include "MultiUser.nsh"

!insertmacro MUI_PAGE_LICENSE "${LICENSE_FILE}"
!insertmacro MULTIUSER_PAGE_INSTALLMODE
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Var RequestedDirectory

Function .onInit
    ; NSIS initializes $INSTDIR from /D before .onInit.
    StrCpy $RequestedDirectory $INSTDIR
    SetRegView 64
    UserInfo::GetAccountType
    Pop $0
    ${If} $0 != "Admin"
    ${AndIf} $0 != "Power"
        ${GetParameters} $0
        ${GetOptions} "$0" "/AllUsers" $1
        ${IfNot} ${Errors}
            Call RequireAdministrator
        ${EndIf}
        ${GetOptions} "$0" "/CurrentUser" $1
        ${If} ${Errors}
            ; A machine-wide upgrade requires elevation. Do not silently
            ; replace it with a separate per-user installation.
            ReadRegStr $0 HKCU "${UNINSTALL}" "DisplayName"
            ReadRegStr $1 HKLM "${UNINSTALL}" "DisplayName"
            ${If} $0 == ""
            ${AndIf} $1 != ""
                Call RequireAdministrator
            ${EndIf}
        ${EndIf}
    ${EndIf}
    !insertmacro MULTIUSER_INIT
FunctionEnd

Function RequireAdministrator
    MessageBox MB_OK|MB_ICONSTOP "Run the installer as administrator to install or upgrade Plicowarden for all users. Use /CurrentUser for a separate per-user installation." /SD IDOK
    SetErrorLevel 1
    Quit
FunctionEnd

Function ReadUserInstallDirectory
    ReadRegStr $0 HKCU "${UNINSTALL}" "InstallLocation"
    ${If} $0 == ""
        ; Earlier releases only stored a quoted uninstaller filename.
        ReadRegStr $1 HKCU "${UNINSTALL}" "UninstallString"
        StrCpy $2 $1 1
        StrCpy $3 $1 1 -1
        ${If} $2 == '$\"'
        ${AndIf} $3 == '$\"'
            StrCpy $1 $1 -1 1
            ${GetFileName} "$1" $2
            ${If} $2 == "Uninstall.exe"
                ${GetParent} "$1" $0
            ${EndIf}
        ${EndIf}
    ${EndIf}
FunctionEnd

Function RestoreInstallDirectory
    ${If} $MultiUser.InstallMode == "CurrentUser"
        Call ReadUserInstallDirectory
    ${Else}
        ReadRegStr $0 SHCTX "${UNINSTALL}" "InstallLocation"
    ${EndIf}
    ${If} $0 != ""
        StrCpy $INSTDIR $0
    ${EndIf}
    ${If} $RequestedDirectory != ""
        StrCpy $INSTDIR $RequestedDirectory
    ${EndIf}
FunctionEnd

Function un.onInit
    SetRegView 64
    !insertmacro MULTIUSER_UNINIT
    ; A standalone uninstaller must use the scope that owns its directory,
    ; including when both per-user and per-machine installations exist.
    ReadRegStr $0 SHCTX "${UNINSTALL}" "InstallLocation"
    ${If} $0 != "$INSTDIR"
        ${If} $MultiUser.InstallMode == "CurrentUser"
            Call un.MultiUser.InstallMode.AllUsers
        ${Else}
            Call un.MultiUser.InstallMode.CurrentUser
        ${EndIf}
        ReadRegStr $0 SHCTX "${UNINSTALL}" "InstallLocation"
        ${If} $0 != "$INSTDIR"
            MessageBox MB_OK|MB_ICONSTOP "No matching Plicowarden installation was found for this directory." /SD IDOK
            SetErrorLevel 1
            Quit
        ${EndIf}
    ${EndIf}
FunctionEnd

Section
    ; Separate installation scopes cannot own the same files.
    ${If} $MultiUser.InstallMode == "CurrentUser"
        ReadRegStr $0 HKLM "${UNINSTALL}" "InstallLocation"
    ${Else}
        Call ReadUserInstallDirectory
    ${EndIf}
    ${If} $0 != ""
        GetFullPathName $0 "$0"
        GetFullPathName $1 "$INSTDIR"
        ${If} $0 == $1
            MessageBox MB_OK|MB_ICONSTOP "The selected directory already belongs to the other installation scope. Choose a separate directory." /SD IDOK
            SetErrorLevel 1
            Quit
        ${EndIf}
    ${EndIf}
    SetOutPath "$INSTDIR"
    File /oname=plicowarden.exe "${BINARY}"
    File "${LICENSE_FILE}"
    File /oname=plicowarden.ico "${ICON_PATH}"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\Plicowarden.lnk" "$INSTDIR\plicowarden.exe" "" "$INSTDIR\plicowarden.ico"
    WriteRegStr SHCTX "${UNINSTALL}" "DisplayName" "Plicowarden"
    WriteRegStr SHCTX "${UNINSTALL}" "DisplayVersion" "${VERSION}"
    WriteRegStr SHCTX "${UNINSTALL}" "Publisher" "SunDoge"
    WriteRegStr SHCTX "${UNINSTALL}" "DisplayIcon" "$INSTDIR\plicowarden.ico"
    WriteRegStr SHCTX "${UNINSTALL}" "InstallLocation" "$INSTDIR"
    WriteRegStr SHCTX "${UNINSTALL}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\" /$MultiUser.InstallMode'
    WriteRegStr SHCTX "${UNINSTALL}" "QuietUninstallString" '$\"$INSTDIR\Uninstall.exe$\" /$MultiUser.InstallMode /S'
    WriteRegDWORD SHCTX "${UNINSTALL}" "NoModify" 1
    WriteRegDWORD SHCTX "${UNINSTALL}" "NoRepair" 1
SectionEnd

Section "Uninstall"
    ; Remove installed program files only. User profiles remain untouched.
    Delete "$SMPROGRAMS\Plicowarden.lnk"
    Delete "$INSTDIR\plicowarden.exe"
    Delete "$INSTDIR\plicowarden.ico"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey SHCTX "${UNINSTALL}"
SectionEnd

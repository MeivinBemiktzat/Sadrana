; מתקין סדרנא. נבנה באמצעות scripts/build.sh, שמעביר VERSION, BIN ו-OUT.
Unicode true
Target amd64-unicode
SetCompressor /SOLID lzma
SetCompressorDictSize 32
ManifestDPIAware true
ManifestSupportedOS Win10
RequestExecutionLevel user

!include MUI2.nsh
!include LogicLib.nsh
!include WinVer.nsh
!include x64.nsh
!include FileFunc.nsh

!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Sadrana"
!define TOASTKEY "Software\Classes\AppUserModelId\Sadrana.Desktop"
!define WV "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

Name "סדרנא"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Sadrana"
InstallDirRegKey HKCU "${UNKEY}" "InstallLocation"
BrandingText "סדרנא ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=0 "ProductName" "סדרנא"
VIAddVersionKey /LANG=0 "FileDescription" "התקנת סדרנא"
VIAddVersionKey /LANG=0 "CompanyName" "Sadrana"
VIAddVersionKey /LANG=0 "LegalCopyright" "Sadrana"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"

!define MUI_ICON "sadrana.ico"
!define MUI_UNICON "sadrana.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${ART}/side.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "${ART}/side.bmp"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "התקנת סדרנא"
!define MUI_WELCOMEPAGE_TEXT "סדרנא מסדרת קבצים, מוצאת מידע ומפעילה אוטומציות במחשב, בשיחה בעברית.$\r$\n$\r$\nההתקנה מיועדת למשתמש הנוכחי ואינה דורשת הרשאות מנהל. אם סדרנא כבר מותקנת, היא תעודכן וכל הנתונים יישמרו."
!define MUI_FINISHPAGE_TITLE "סדרנא מותקנת"
!define MUI_FINISHPAGE_TEXT "אפשר לפתוח את סדרנא מתפריט ההתחלה."
!define MUI_FINISHPAGE_RUN "$INSTDIR\Sadrana.exe"
!define MUI_FINISHPAGE_RUN_TEXT "פתיחת סדרנא"
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_TEXT "קיצור דרך בשולחן העבודה"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION DesktopLink

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Hebrew"

Function DesktopLink
  SetOutPath "$INSTDIR"
  CreateShortcut "$DESKTOP\סדרנא.lnk" "$INSTDIR\Sadrana.exe" "" "$INSTDIR\Sadrana.exe" 0
FunctionEnd

Function .onInit
  SetShellVarContext current
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "סדרנא פועלת ב-Windows 10 וב-Windows 11, בגרסת 64 סיביות." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

; מבקש ממופע פעיל להיסגר וממתין עד שהקובץ משתחרר
!macro CloseApp
  ${If} ${FileExists} "$INSTDIR\Sadrana.exe"
    ExecWait '"$INSTDIR\Sadrana.exe" --quit'
    StrCpy $R0 0
    ${Do}
      ClearErrors
      FileOpen $R1 "$INSTDIR\Sadrana.exe" a
      ${IfNot} ${Errors}
        FileClose $R1
        ${ExitDo}
      ${EndIf}
      IntOp $R0 $R0 + 1
      ${If} $R0 > 40
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "סדרנא עדיין פועלת. סגרו אותה דרך האייקון שליד השעון ונסו שוב." /SD IDCANCEL IDRETRY +2
        Abort
        StrCpy $R0 0
      ${EndIf}
      Sleep 250
    ${Loop}
  ${EndIf}
!macroend

Section
  SetShellVarContext current
  !insertmacro CloseApp
  SetOutPath "$INSTDIR"
  File "/oname=Sadrana.exe" "${BIN}/sadrana.exe"
  File "${BIN}/WebView2Loader.dll"
  File "/oname=logo.png" "../ui/logo.png"
  File "${ART}/licenses.txt"
  SetOutPath "$INSTDIR\engine"
  File "${BIN}/engine/*.*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\סדרנא.lnk" "$INSTDIR\Sadrana.exe" "" "$INSTDIR\Sadrana.exe" 0

  ; שם ואייקון בהתראות של Windows
  WriteRegStr HKCU "${TOASTKEY}" "DisplayName" "סדרנא"
  WriteRegStr HKCU "${TOASTKEY}" "IconUri" "$INSTDIR\logo.png"

  WriteRegStr HKCU "${UNKEY}" "DisplayName" "סדרנא"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "Sadrana"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\Sadrana.exe"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNKEY}" "EstimatedSize" $0
SectionEnd

; WebView2 כלול ב-Windows 11 וברוב מחשבי Windows 10. אם חסר, יורד מאתר Microsoft ונבדקת חתימתו.
Section
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\${WV}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\${WV}" "pv"
  ${EndIf}
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    DetailPrint "מתקין את רכיב התצוגה Microsoft WebView2"
    InitPluginsDir
    FileOpen $1 "$PLUGINSDIR\wv.ps1" w
    FileWrite $1 "$$ErrorActionPreference='Stop'; $$ProgressPreference='SilentlyContinue'$\r$\n"
    FileWrite $1 "[Net.ServicePointManager]::SecurityProtocol='Tls12'; $$f=Join-Path $$PSScriptRoot 'wv.exe'$\r$\n"
    FileWrite $1 "Invoke-WebRequest 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $$f -UseBasicParsing$\r$\n"
    FileWrite $1 "$$s=Get-AuthenticodeSignature $$f; if($$s.Status -ne 'Valid' -or $$s.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation'){exit 2}$\r$\n"
    FileWrite $1 "exit (Start-Process $$f '/silent /install' -Wait -PassThru).ExitCode$\r$\n"
    FileClose $1
    nsExec::Exec 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$PLUGINSDIR\wv.ps1"'
    Pop $0
    ${If} $0 != 0
      MessageBox MB_OK|MB_ICONINFORMATION "רכיב התצוגה WebView2 לא הותקן. בפתיחה הראשונה תוצג הפניה לעמוד ההורדה של Microsoft." /SD IDOK
    ${EndIf}
  ${EndIf}
SectionEnd

; עדכון שקט מתוך סדרנא: פתיחה מחדש בסיום
Section
  ${GetParameters} $R2
  ClearErrors
  ${GetOptions} $R2 "/RELAUNCH" $R3
  ${IfNot} ${Errors}
    Exec '"$INSTDIR\Sadrana.exe"'
  ${EndIf}
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  !insertmacro CloseApp
  Delete "$INSTDIR\Sadrana.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\logo.png"
  Delete "$INSTDIR\licenses.txt"
  Delete "$INSTDIR\engine\llama-server.exe"
  Delete "$INSTDIR\engine\llama-server-old.exe"
  Delete "$INSTDIR\engine\LICENSE-llama.cpp.txt"
  Delete "$INSTDIR\engine\LICENSE-Spark-Edge.txt"
  RMDir "$INSTDIR\engine"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\סדרנא.lnk"
  Delete "$DESKTOP\סדרנא.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Sadrana"
  DeleteRegKey HKCU "Software\Classes\*\shell\Sadrana"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\Sadrana"
  DeleteRegKey HKCU "${TOASTKEY}"
  DeleteRegKey HKCU "${UNKEY}"
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "למחוק גם את הנתונים של סדרנא?$\r$\n$\r$\nיימחקו ההגדרות, מפתח ה-API, האינדקס, האוטומציות, ההיסטוריה וגם הקבצים שנמצאים בסל השחזור של סדרנא. שאר הקבצים במחשב לא יושפעו." /SD IDNO IDNO keep
    RMDir /r "$LOCALAPPDATA\Sadrana"
  keep:
SectionEnd

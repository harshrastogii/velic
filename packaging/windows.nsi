; Velic's Windows installer. Installs for the current person only, so it
; never asks for administrator rights. Build with packaging/windows.ps1.
Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

Name "Velic"
OutFile "..\dist\Velic_windows_x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Velic"
InstallDirRegKey HKCU "Software\Velic" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Velic"
VIAddVersionKey "FileDescription" "Velic installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Made by Harsh Rastogi. Designed by JUXTOPPOSED."

!define MUI_ICON "..\assets\app\velic.ico"
!define MUI_UNICON "..\assets\app\velic.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\velic.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\Velic"

; Waits for the player to close: its program file can be opened for writing
; only once it has. After 15 seconds it is asked to stop.
!macro WaitForExit
  StrCpy $1 0
  ${Do}
    ${IfNot} ${FileExists} "$INSTDIR\velic.exe"
      ${ExitDo}
    ${EndIf}
    ClearErrors
    FileOpen $0 "$INSTDIR\velic.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    IntOp $1 $1 + 1
    ${If} $1 = 30
      nsExec::Exec 'taskkill /IM velic.exe'
    ${ElseIf} $1 = 40
      nsExec::Exec 'taskkill /F /IM velic.exe'
    ${ElseIf} $1 > 60
      ${ExitDo}
    ${EndIf}
    Sleep 500
  ${Loop}
!macroend

!macro AllTypes DO
  !insertmacro ${DO} ".mp3"
  !insertmacro ${DO} ".wav"
  !insertmacro ${DO} ".flac"
  !insertmacro ${DO} ".ogg"
  !insertmacro ${DO} ".oga"
  !insertmacro ${DO} ".opus"
  !insertmacro ${DO} ".m4a"
  !insertmacro ${DO} ".m4b"
  !insertmacro ${DO} ".aac"
  !insertmacro ${DO} ".aiff"
  !insertmacro ${DO} ".aif"
  !insertmacro ${DO} ".wma"
  !insertmacro ${DO} ".mka"
  !insertmacro ${DO} ".ac3"
  !insertmacro ${DO} ".eac3"
  !insertmacro ${DO} ".aa3"
  !insertmacro ${DO} ".amr"
  !insertmacro ${DO} ".ape"
  !insertmacro ${DO} ".au"
  !insertmacro ${DO} ".caf"
  !insertmacro ${DO} ".dff"
  !insertmacro ${DO} ".dsf"
  !insertmacro ${DO} ".dts"
  !insertmacro ${DO} ".mp2"
  !insertmacro ${DO} ".mpc"
  !insertmacro ${DO} ".ra"
  !insertmacro ${DO} ".spx"
  !insertmacro ${DO} ".tak"
  !insertmacro ${DO} ".thd"
  !insertmacro ${DO} ".tta"
  !insertmacro ${DO} ".voc"
  !insertmacro ${DO} ".vox"
  !insertmacro ${DO} ".w64"
  !insertmacro ${DO} ".wv"
  !insertmacro ${DO} ".mp4"
  !insertmacro ${DO} ".mkv"
  !insertmacro ${DO} ".avi"
  !insertmacro ${DO} ".mov"
  !insertmacro ${DO} ".m4v"
  !insertmacro ${DO} ".webm"
  !insertmacro ${DO} ".flv"
  !insertmacro ${DO} ".wmv"
  !insertmacro ${DO} ".mpg"
  !insertmacro ${DO} ".mpeg"
  !insertmacro ${DO} ".ts"
  !insertmacro ${DO} ".m2ts"
  !insertmacro ${DO} ".3gp"
  !insertmacro ${DO} ".ogv"
  !insertmacro ${DO} ".vob"
  !insertmacro ${DO} ".divx"
  !insertmacro ${DO} ".mts"
  !insertmacro ${DO} ".3g2"
  !insertmacro ${DO} ".amv"
  !insertmacro ${DO} ".asf"
  !insertmacro ${DO} ".dv"
  !insertmacro ${DO} ".f4v"
  !insertmacro ${DO} ".h264"
  !insertmacro ${DO} ".h265"
  !insertmacro ${DO} ".hevc"
  !insertmacro ${DO} ".m2v"
  !insertmacro ${DO} ".m4p"
  !insertmacro ${DO} ".mk3d"
  !insertmacro ${DO} ".mpe"
  !insertmacro ${DO} ".mxf"
  !insertmacro ${DO} ".ogm"
  !insertmacro ${DO} ".qt"
  !insertmacro ${DO} ".rm"
  !insertmacro ${DO} ".rmvb"
  !insertmacro ${DO} ".trp"
  !insertmacro ${DO} ".vc1"
  !insertmacro ${DO} ".xvid"
  !insertmacro ${DO} ".y4m"
  !insertmacro ${DO} ".m3u"
  !insertmacro ${DO} ".m3u8"
  !insertmacro ${DO} ".pls"
  !insertmacro ${DO} ".xspf"
!macroend

Section "Velic"
  !insertmacro WaitForExit
  SetOutPath "$INSTDIR"
  ; libraries of an older ffmpeg
  Delete "$INSTDIR\*.dll"
  File "..\dist\win\*.*"
  SetOutPath "$INSTDIR\spare"
  File "..\dist\win\spare\*.*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Velic.lnk" "$INSTDIR\velic.exe"
  WriteRegStr HKCU "Software\Velic" "InstallDir" "$INSTDIR"

  ; "Open with" and Settings > Default apps list Velic; nothing is taken over
  WriteRegStr HKCU "Software\Classes\Velic.Media" "" "Media file"
  WriteRegStr HKCU "Software\Classes\Velic.Media\DefaultIcon" "" "$INSTDIR\velic.exe,0"
  WriteRegStr HKCU "Software\Classes\Velic.Media\shell\open\command" "" '"$INSTDIR\velic.exe" "%1"'
  WriteRegStr HKCU "Software\Velic\Capabilities" "ApplicationName" "Velic"
  WriteRegStr HKCU "Software\Velic\Capabilities" "ApplicationDescription" "Video and music player"
  WriteRegStr HKCU "Software\RegisteredApplications" "Velic" "Software\Velic\Capabilities"
  !macro Assoc EXT
    WriteRegStr HKCU "Software\Velic\Capabilities\FileAssociations" "${EXT}" "Velic.Media"
    WriteRegStr HKCU "Software\Classes\${EXT}\OpenWithProgids" "Velic.Media" ""
  !macroend
  !insertmacro AllTypes Assoc
  ; velic: links, which a browser can hand over
  WriteRegStr HKCU "Software\Classes\velic" "" "URL:Velic link"
  WriteRegStr HKCU "Software\Classes\velic" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\velic\shell\open\command" "" '"$INSTDIR\velic.exe" "%1"'
  WriteRegStr HKCU "Software\Velic\Capabilities\UrlAssociations" "velic" "Velic.Media"

  WriteRegStr HKCU "${UNINST}" "DisplayName" "Velic"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST}" "Publisher" "Harsh Rastogi"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\velic.exe"
  WriteRegStr HKCU "${UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST}" "URLInfoAbout" "https://github.com/harshrastogii/velic"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINST}" "EstimatedSize" "$0"
  System::Call 'shell32::SHChangeNotify(i 0x8000000, i 0, p 0, p 0)'

  ; the in-app update runs this silently and expects the player back
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    Exec '"$INSTDIR\velic.exe"'
  ${EndIf}
SectionEnd

; Settings, playlists and the library in %APPDATA%\Velic are kept.
Section "Uninstall"
  !insertmacro WaitForExit
  Delete "$SMPROGRAMS\Velic.lnk"
  ; only what the installer put here
  Delete "$INSTDIR\velic.exe"
  Delete "$INSTDIR\ffmpeg.exe"
  Delete "$INSTDIR\ffprobe.exe"
  Delete "$INSTDIR\*.dll"
  Delete "$INSTDIR\spare\vulkan-1.dll"
  Delete "$INSTDIR\spare\VulkanRT-License.txt"
  RMDir "$INSTDIR\spare"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\THIRD_PARTY.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  !macro Unassoc EXT
    DeleteRegValue HKCU "Software\Classes\${EXT}\OpenWithProgids" "Velic.Media"
  !macroend
  !insertmacro AllTypes Unassoc
  DeleteRegKey HKCU "Software\Classes\Velic.Media"
  DeleteRegKey HKCU "Software\Classes\velic"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Velic"
  DeleteRegKey HKCU "Software\Velic"
  DeleteRegKey HKCU "${UNINST}"
  System::Call 'shell32::SHChangeNotify(i 0x8000000, i 0, p 0, p 0)'
SectionEnd

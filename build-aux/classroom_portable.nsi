; Single-file classroom distribution for computers with the WebView2 runtime.
Unicode true
!include FileFunc.nsh
!include LogicLib.nsh
!include x64.nsh
!define WebViewRegistration "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define /ifndef PortableOutput "${ClassroomPayload}\..\OlaWhiteboard-Portable-x64.exe"
!if /FileExists "${ClassroomPayload}\bin\WebView2\msedgewebview2.exe"
  !error "Use the classroom payload without the installer's private WebView2 runtime."
!endif
!getdllversion "${ClassroomPayload}\bin\OlaWhiteboard.exe" BOARD_
!define BoardVersion "${BOARD_1}.${BOARD_2}.${BOARD_3}"

Name "欧拉白板"
OutFile "${PortableOutput}"
Icon "..\crates\rnote-ui\data\icons\rnote.ico"
RequestExecutionLevel user
SilentInstall silent
AutoCloseWindow true
SetCompressor /FINAL /SOLID lzma
SetCompressorDictSize 64
VIProductVersion "${BoardVersion}.${BOARD_4}"
VIAddVersionKey "ProductName" "欧拉白板"
VIAddVersionKey "FileDescription" "欧拉白板便携版"
VIAddVersionKey "CompanyName" "欧拉老师"
VIAddVersionKey "FileVersion" "${BoardVersion}"
VIAddVersionKey "ProductVersion" "${BoardVersion}"
VIAddVersionKey "LegalCopyright" "欧拉老师 · The Rnote Authors"

Section
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "请在 64 位 Windows 上打开欧拉白板。"
    SetErrorLevel 1
    Quit
  ${EndIf}
  ReadEnvStr $3 "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER"
  StrCmp $3 "" find_shared_runtime
  ; Respect an explicitly configured browser location, as the WebView2 loader does.
  IfFileExists "$3\msedgewebview2.exe" runtime_ready runtime_unavailable
find_shared_runtime:
  ; EdgeUpdate registers the version for both standard and managed installation paths.
  SetRegView 32
  ReadRegStr $3 HKCU "${WebViewRegistration}" "pv"
  StrCmp $3 "" find_machine_runtime
  StrCmp $3 "0.0.0.0" find_machine_runtime runtime_ready
find_machine_runtime:
  ReadRegStr $3 HKLM "${WebViewRegistration}" "pv"
  StrCmp $3 "" runtime_unavailable
  StrCmp $3 "0.0.0.0" runtime_unavailable runtime_ready
runtime_unavailable:
  MessageBox MB_ICONSTOP "未找到可用的 Microsoft Edge WebView2 运行时。请使用自带内核的欧拉白板安装包，或安装 WebView2 后再打开绿色版。"
  SetErrorLevel 1
  Quit
runtime_ready:
  System::Call 'kernel32::GetCurrentDirectoryW(i ${NSIS_MAX_STRLEN}, w .r9)'
  StrCpy $1 "$EXEDIR\OlaWhiteboardData"
  ClearErrors
  CreateDirectory "$1\cache"
  GetTempFileName $0 "$1"
  IfErrors data_error
  Delete "$0"

  Banner::show /NOUNLOAD "欧拉白板" "正在打开白板…"
  InitPluginsDir
  ClearErrors
  SetOutPath "$PLUGINSDIR\Whiteboard"
  File /r "${ClassroomPayload}\*"
  CreateDirectory "$PLUGINSDIR\Temp"
  IfErrors extract_error

  ; GLib's D-Bus nonce and other child-process scratch files share this run's lifetime.
  System::Call 'kernel32::SetEnvironmentVariableW(w "TEMP", w "$PLUGINSDIR\Temp")'
  System::Call 'kernel32::SetEnvironmentVariableW(w "TMP", w "$PLUGINSDIR\Temp")'
  System::Call 'kernel32::SetEnvironmentVariableW(w "TMPDIR", w "$PLUGINSDIR\Temp")'
  ; Keep board files, preferences and the browser profile with the portable copy.
  System::Call 'kernel32::SetEnvironmentVariableW(w "XDG_DATA_HOME", w "$1")'
  System::Call 'kernel32::SetEnvironmentVariableW(w "XDG_CACHE_HOME", w "$1\cache")'
  System::Call 'kernel32::SetEnvironmentVariableW(w "XDG_CONFIG_HOME", w "$1\config")'
  System::Call 'kernel32::SetEnvironmentVariableW(w "GSETTINGS_BACKEND", w "keyfile")'
  System::Call 'kernel32::SetEnvironmentVariableW(w "WEBVIEW2_USER_DATA_FOLDER", w "$1\OlaTeacherDisplay\webview")'
  SetOutPath "$9"
  ${GetParameters} $2
  Banner::destroy
  ClearErrors
  ExecWait '"$PLUGINSDIR\Whiteboard\bin\OlaWhiteboard.exe" $2' $0
  IfErrors launch_error
  ; Wait for GDBus to release the portable files before NSIS removes them.
  StrCpy $3 0
wait_for_helpers:
  ClearErrors
  Delete "$PLUGINSDIR\Whiteboard\bin\gdbus.exe"
  IfErrors 0 finished
  Sleep 250
  IntOp $3 $3 + 1
  IntCmp $3 120 finished wait_for_helpers finished
finished:
  SetErrorLevel $0
  Quit

data_error:
  MessageBox MB_ICONSTOP "无法保存板书。请把 EXE 复制到可写的文件夹后打开。"
  Goto failed
extract_error:
  Banner::destroy
  MessageBox MB_ICONSTOP "未能展开白板运行文件。请检查 Windows 临时目录的可用空间及文件权限。"
  Goto failed
launch_error:
  MessageBox MB_ICONSTOP "白板程序启动失败。"
failed:
  SetErrorLevel 1
SectionEnd

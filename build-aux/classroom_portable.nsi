; Single-file classroom distribution for computers with the WebView2 runtime.
Unicode true
!include FileFunc.nsh
!include LogicLib.nsh
!include x64.nsh
!include WinMessages.nsh
!define WebViewRegistration "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!if /FileExists "${ClassroomPayload}\bin\WebView2\msedgewebview2.exe"
  !error "Use the classroom payload without the installer's private WebView2 runtime."
!endif
!getdllversion "${ClassroomPayload}\bin\OlaWhiteboard.exe" BOARD_
!define BoardVersion "${BOARD_1}.${BOARD_2}.${BOARD_3}"
!define /ifndef PortableOutput "${ClassroomPayload}\..\OlaWhiteboard-Portable-x64-v${BoardVersion}.exe"

Name "欧拉白板"
OutFile "${PortableOutput}"
Icon "..\crates\rnote-ui\data\icons\rnote.ico"
RequestExecutionLevel user
Caption "欧拉白板"
SubCaption 3 " · 正在打开白板"
ManifestDPIAware true
ShowInstDetails nevershow
AutoCloseWindow true
; The portable payload is unpacked on every launch, so favor faster decoding.
SetCompressor /FINAL /SOLID zlib
VIProductVersion "${BoardVersion}.${BOARD_4}"
VIAddVersionKey "ProductName" "欧拉白板"
VIAddVersionKey "FileDescription" "欧拉白板便携版"
VIAddVersionKey "CompanyName" "欧拉老师"
VIAddVersionKey "FileVersion" "${BoardVersion}"
VIAddVersionKey "ProductVersion" "${BoardVersion}"
VIAddVersionKey "LegalCopyright" "欧拉老师 · The Rnote Authors"

; A normal instfiles page keeps pumping paint messages while its worker expands the payload.
Page instfiles "" ShowStartupPage
Var startupPicture
Var startupBitmap
!tempfile startupDib
!system `powershell.exe -NoProfile -NonInteractive -Command "Add-Type -AssemblyName System.Drawing; [Drawing.Image]::FromFile((Resolve-Path -LiteralPath '..\crates\rnote-ui\data\classroom\startup.png')).Save('${startupDib}',[Drawing.Imaging.ImageFormat]::Bmp)"` = 0

Function .onGUIInit
  InitPluginsDir
  File "/oname=$PLUGINSDIR\startup.bmp" "${startupDib}"
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT)i.r0'
  IntCmp $0 0 0 +2 +2
    StrCpy $0 96
  System::Call 'kernel32::MulDiv(i 540, i r0, i 96)i.r1'
  System::Call 'kernel32::MulDiv(i 270, i r0, i 96)i.r2'
  System::Call 'kernel32::MulDiv(i 24, i r0, i 96)i.r8'
  ; Center the borderless card in the working area and preserve the user's taskbar.
  System::Call '*(i, i, i, i)p.r3'
  System::Call 'user32::SystemParametersInfoW(i 0x30, i 0, p r3, i 0)'
  System::Call '*$3(i.r4, i.r5, i.r6, i.r7)'
  System::Free $3
  IntOp $6 $6 + $4
  IntOp $6 $6 - $1
  IntOp $6 $6 / 2
  IntOp $7 $7 + $5
  IntOp $7 $7 - $2
  IntOp $7 $7 / 2
  System::Call 'user32::SetWindowLongW(p $HWNDPARENT, i -16, i 0x86000000)'
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i r6, i r7, i r1, i r2, i 0x34)'
  IntOp $4 $1 + 1
  IntOp $5 $2 + 1
  System::Call 'gdi32::CreateRoundRectRgn(i 0, i 0, i r4, i r5, i r8, i r8)p.r3'
  System::Call 'user32::SetWindowRgn(p $HWNDPARENT, p r3, i 0)'
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\startup.bmp", i 0, i r1, i r2, i 0x2010)p.s'
  Pop $startupBitmap
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "正在打开欧拉白板", i 0x5000000E, i 0, i 0, i r1, i r2, p $HWNDPARENT, p 0, p 0, p 0)p.s'
  Pop $startupPicture
  SendMessage $startupPicture ${STM_SETIMAGE} 0 $startupBitmap
  System::Call 'kernel32::SetEnvironmentVariableW(w "OLA_WHITEBOARD_PORTABLE_CARD", w "1")'
FunctionEnd
!delfile "${startupDib}"

Function ShowStartupPage
  ; NSIS continues updating its progress and action controls during extraction. Keep them
  ; outside the card even if the installer makes a page visible after this callback.
  System::Call 'user32::GetWindow(p $HWNDPARENT, i 5)p.r0'
  ${DoWhile} $0 <> 0
    ${If} $0 <> $startupPicture
      System::Call 'user32::SetWindowPos(p r0, p 0, i -16000, i -16000, i 0, i 0, i 0x95)'
    ${EndIf}
    System::Call 'user32::GetWindow(p r0, i 2)p.r0'
  ${Loop}
  System::Call 'user32::SetWindowPos(p $startupPicture, p 0, i 0, i 0, i 0, i 0, i 0x53)'
FunctionEnd

Function .onGUIEnd
  SendMessage $startupPicture ${STM_SETIMAGE} 0 0
  System::Call 'gdi32::DeleteObject(p $startupBitmap)'
FunctionEnd

Function RunWhiteboard
  ; Keep the launcher card up while the GUI thread keeps pumping paint messages.
  StrCpy $3 "$PLUGINSDIR\Whiteboard\bin\OlaWhiteboard.exe"
  StrCpy $4 '"$3" $2'
  ; STARTUPINFOW and PROCESS_INFORMATION use the x86 NSIS stub's pointer size.
  System::Call '*(i 68, p 0, p 0, p 0, i 0, i 0, i 0, i 0, i 0, i 0, i 0, i 0, &i2 0, &i2 0, p 0, p 0, p 0, p 0)p.r7'
  System::Call '*(p, p, i, i)p.r8'
  System::Call 'kernel32::CreateProcessW(w r3, w r4, p 0, p 0, i 0, i 0, p 0, w r9, p r7, p r8)i.r0'
  System::Free $7
  ${If} $0 = 0
    System::Free $8
    SetErrors
    Return
  ${EndIf}
  System::Call '*$8(p.r5, p.r7, i.r6, i)'
  System::Free $8
  System::Call 'kernel32::CloseHandle(p r7)'

  ; The child presents its board only when WebView2 is ready. Also allow any titled
  ; failure window or native document window to replace the card.
  ${Do}
    System::Call 'kernel32::WaitForSingleObject(p r5, i 25)i.r0'
    ${If} $0 != 258 ; WAIT_TIMEOUT
      ${ExitDo}
    ${EndIf}
    StrCpy $3 0
    ${Do}
      System::Call 'user32::FindWindowExW(p 0, p r3, p 0, p 0)p.r3'
      ${If} $3 = 0
        ${ExitDo}
      ${EndIf}
      System::Call 'user32::GetWindowThreadProcessId(p r3, *i.r1)'
      ${If} $1 = $6
        System::Call 'user32::IsWindowVisible(p r3)i.r1'
        ${If} $1 != 0
          System::Call 'user32::GetWindowTextLengthW(p r3)i.r1'
          ${If} $1 > 0
            Goto wait_for_exit
          ${EndIf}
        ${EndIf}
      ${EndIf}
    ${Loop}
  ${Loop}
wait_for_exit:
  HideWindow
  ; Keep the extracted files until the child exits and forward its exit code.
  System::Call 'kernel32::WaitForSingleObject(p r5, i -1)'
  System::Call 'kernel32::GetExitCodeProcess(p r5, *i.r0)i.r1'
  System::Call 'kernel32::CloseHandle(p r5)'
  ${If} $1 = 0
    SetErrors
  ${EndIf}
FunctionEnd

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
  ClearErrors
  Call RunWhiteboard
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
  HideWindow
  MessageBox MB_ICONSTOP "未能展开白板运行文件。请检查 Windows 临时目录的可用空间及文件权限。"
  Goto failed
launch_error:
  HideWindow
  MessageBox MB_ICONSTOP "白板程序启动失败。"
failed:
  SetErrorLevel 1
SectionEnd

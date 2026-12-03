@echo off
setlocal DisableDelayedExpansion
chcp 65001 >nul
set "OLA_BOARD_PROJECT=%~dp0"
set "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-address=127.0.0.1 --remote-debugging-port=43744"

powershell.exe -NoLogo -NoProfile -Command ^
  "$ErrorActionPreference = 'Stop';" ^
  "Set-Location -LiteralPath $env:OLA_BOARD_PROJECT;" ^
  "$name = 'OlaWhiteboard-Portable-x64*.exe';" ^
  "$builds = foreach ($dir in '_mesonbuild', 'target\classroom', 'target\classroom\*', 'target\classroom\*\windows') {" ^
  "    Get-Item -Path (Join-Path $dir $name) -ErrorAction SilentlyContinue | Where-Object { -not $_.PSIsContainer };" ^
  "};" ^
  "$app = $builds | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1;" ^
  "if (-not $app) { Write-Host '找不到欧拉白板便携版。请将便携版 EXE 放入项目的 target\classroom 目录后重试。'; exit 1 };" ^
  "$url = 'http://127.0.0.1:43744/json/list';" ^
  "if ([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners().Port -contains 43744) {" ^
  "    Write-Host '本机端口 43744 已在使用。如果已开启白板调试，可直接查看调试页面。'; Write-Host $url; exit 1;" ^
  "};" ^
  "$running = Get-Process -Name 'OlaWhiteboard-Portable-x64*' -ErrorAction SilentlyContinue | Where-Object { $_.Path -and (Split-Path -LiteralPath $_.Path) -eq $app.DirectoryName };" ^
  "if ($running) { Write-Host '请保存板书并关闭已打开的欧拉白板。窗口关闭后会自动启动调试。'; $running | Wait-Process };" ^
  "Write-Host ('正在启动 ' + $app.FullName); Write-Host ('调试页面 ' + $url);" ^
  "Start-Process -FilePath $app.FullName -WorkingDirectory $app.DirectoryName"

if errorlevel 1 (
    pause
    exit /b 1
)
exit /b 0

@echo off
setlocal DisableDelayedExpansion
chcp 65001 >nul
set "OLA_BOARD_PROJECT=%~dp0"
set "RUST_LOG=rnote=debug,rnote_engine=info"

powershell.exe -NoLogo -NoProfile -Command ^
  "$ErrorActionPreference = 'Stop';" ^
  "Set-Location -LiteralPath $env:OLA_BOARD_PROJECT;" ^
  "$name = 'OlaWhiteboard-Portable-x64*.exe';" ^
  "$builds = foreach ($dir in '_mesonbuild', 'target\classroom', 'target\classroom\*', 'target\classroom\*\windows') {" ^
  "    Get-Item -Path (Join-Path $dir $name) -ErrorAction SilentlyContinue | Where-Object { -not $_.PSIsContainer };" ^
  "};" ^
  "$app = Get-Item -Path 'target\classroom\native-windows*\OlaWhiteboard-Windows-x64\bin\OlaWhiteboard.exe' -ErrorAction SilentlyContinue | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1;" ^
  "if (-not $app) { $app = $builds | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1 };" ^
  "if (-not $app) { Write-Host '找不到欧拉白板便携版。请将便携版 EXE 放入项目的 target\classroom 目录后重试。'; exit 1 };" ^
  "$running = Get-Process -Name $app.BaseName -ErrorAction SilentlyContinue | Where-Object { $_.Path -and (Split-Path -LiteralPath $_.Path) -eq $app.DirectoryName };" ^
  "if ($running) { Write-Host '请保存板书并关闭已打开的欧拉白板。窗口关闭后会自动启动调试。'; $running | Wait-Process };" ^
  "Write-Host ('正在启动 ' + $app.FullName);" ^
  "Start-Process -FilePath $app.FullName -WorkingDirectory $app.DirectoryName"

if errorlevel 1 (
    pause
    exit /b 1
)
exit /b 0

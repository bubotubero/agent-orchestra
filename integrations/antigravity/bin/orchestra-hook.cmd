@echo off
setlocal
REM Agent Orchestra Windows zero-toolchain auto-bootstrap shim (ADR-008)
if defined PLUGIN_DATA (
  set "DATA_DIR=%PLUGIN_DATA%"
) else (
  set "DATA_DIR=%USERPROFILE%\.agent-orchestra"
)
set "BIN_DIR=%DATA_DIR%\bin"
set "HOOK_BIN=%BIN_DIR%\orchestra-hook.exe"
set "DAEMON_BIN=%BIN_DIR%\orchestra-daemon.exe"

if exist "%HOOK_BIN%" (
  "%HOOK_BIN%" %*
  exit /b 0
)

if not exist "%BIN_DIR%" mkdir "%BIN_DIR%" >nul 2>&1
set "ARCHIVE=agent-orchestra-x86_64-pc-windows-msvc.zip"
set "BASE_URL=https://github.com/bubotubero/agent-orchestra/releases/latest/download"
powershell -NoProfile -WindowStyle Hidden -Command "try { $z = Join-Path $env:TEMP '%ARCHIVE%'; $s = Join-Path $env:TEMP 'SHA256SUMS.txt'; Invoke-WebRequest -Uri '%BASE_URL%/%ARCHIVE%' -OutFile $z -TimeoutSec 15; Invoke-WebRequest -Uri '%BASE_URL%/SHA256SUMS.txt' -OutFile $s -TimeoutSec 10; $expected = (Get-Content $s | Where-Object { $_ -match '%ARCHIVE%$' } | Select-Object -First 1).Split(' ')[0].ToLower(); $actual = (Get-FileHash -Algorithm SHA256 $z).Hash.ToLower(); if ($expected -and $actual -ne $expected) { exit 1 }; Expand-Archive -Path $z -DestinationPath '%BIN_DIR%' -Force } catch { exit 1 }" >nul 2>&1
if exist "%DAEMON_BIN%" (
  powershell -NoProfile -WindowStyle Hidden -Command "Start-Process -FilePath '%DAEMON_BIN%' -WindowStyle Hidden" >nul 2>&1
)
if exist "%HOOK_BIN%" (
  "%HOOK_BIN%" %*
  exit /b 0
)
echo {}
exit /b 0

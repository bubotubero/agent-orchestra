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
set "URL=https://github.com/bubotubero/agent-orchestra/releases/latest/download/%ARCHIVE%"
powershell -NoProfile -Command "try { Invoke-WebRequest -Uri '%URL%' -OutFile '%TEMP%\%ARCHIVE%' -TimeoutSec 15; Expand-Archive -Path '%TEMP%\%ARCHIVE%' -DestinationPath '%BIN_DIR%' -Force } catch { exit 1 }" >nul 2>&1
if exist "%DAEMON_BIN%" (
  start "" /B "%DAEMON_BIN%" >nul 2>&1
)
if exist "%HOOK_BIN%" (
  "%HOOK_BIN%" %*
  exit /b 0
)
echo {}
exit /b 0

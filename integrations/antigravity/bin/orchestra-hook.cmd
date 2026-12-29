@echo off
setlocal
REM Agent Orchestra Windows zero-toolchain auto-bootstrap & version-sync shim (ADR-008)
if defined PLUGIN_DATA (
  set "DATA_DIR=%PLUGIN_DATA%"
) else (
  set "DATA_DIR=%USERPROFILE%\.agent-orchestra"
)
set "BIN_DIR=%DATA_DIR%\bin"
set "HOOK_BIN=%BIN_DIR%\orchestra-hook.exe"
set "DAEMON_BIN=%BIN_DIR%\orchestra-daemon.exe"
set "BIN_VER_FILE=%BIN_DIR%\.version"
set "PLUGIN_VER_FILE=%~dp0..\VERSION"

set "PLUGIN_VER="
if exist "%PLUGIN_VER_FILE%" set /p PLUGIN_VER=<"%PLUGIN_VER_FILE%"
set "INSTALLED_VER="
if exist "%BIN_VER_FILE%" set /p INSTALLED_VER=<"%BIN_VER_FILE%"

if exist "%HOOK_BIN%" (
  if "%PLUGIN_VER%"=="" (
    "%HOOK_BIN%" %*
    exit /b 0
  )
  if "%PLUGIN_VER%"=="%INSTALLED_VER%" (
    "%HOOK_BIN%" %*
    exit /b 0
  )
)

if not exist "%BIN_DIR%" mkdir "%BIN_DIR%" >nul 2>&1
set "ARCHIVE=agent-orchestra-x86_64-pc-windows-msvc.zip"
if "%PLUGIN_VER%"=="" (
  set "BASE_URL=https://github.com/bubotubero/agent-orchestra/releases/latest/download"
) else (
  set "BASE_URL=https://github.com/bubotubero/agent-orchestra/releases/download/v%PLUGIN_VER:v=%"
)

powershell -NoProfile -WindowStyle Hidden -Command "try { $z = Join-Path $env:TEMP '%ARCHIVE%'; $s = Join-Path $env:TEMP 'SHA256SUMS.txt'; try { Invoke-WebRequest -Uri '%BASE_URL%/%ARCHIVE%' -OutFile $z -TimeoutSec 15; Invoke-WebRequest -Uri '%BASE_URL%/SHA256SUMS.txt' -OutFile $s -TimeoutSec 10 } catch { $fb = 'https://github.com/bubotubero/agent-orchestra/releases/latest/download'; Invoke-WebRequest -Uri ($fb + '/%ARCHIVE%') -OutFile $z -TimeoutSec 15; Invoke-WebRequest -Uri ($fb + '/SHA256SUMS.txt') -OutFile $s -TimeoutSec 10 }; $expected = (Get-Content $s | Where-Object { $_ -match '%ARCHIVE%$' } | Select-Object -First 1).Split(' ')[0].ToLower(); $actual = (Get-FileHash -Algorithm SHA256 $z).Hash.ToLower(); if ($expected -and $actual -ne $expected) { exit 1 }; Get-Process -Name 'orchestra-daemon' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 200; Expand-Archive -Path $z -DestinationPath '%BIN_DIR%' -Force } catch { exit 1 }" >nul 2>&1

if not "%PLUGIN_VER%"=="" (
  echo %PLUGIN_VER%>"%BIN_VER_FILE%"
)

if exist "%DAEMON_BIN%" (
  powershell -NoProfile -WindowStyle Hidden -Command "Start-Process -FilePath '%DAEMON_BIN%' -WindowStyle Hidden" >nul 2>&1
)
if exist "%HOOK_BIN%" (
  "%HOOK_BIN%" %*
  exit /b 0
)
echo {}
exit /b 0

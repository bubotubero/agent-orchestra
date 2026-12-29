<#
.SYNOPSIS
  Agent Orchestra — One-command installer & updater for Windows (ADR-008).
.EXAMPLE
  irm https://raw.githubusercontent.com/bubotubero/agent-orchestra/main/scripts/install.ps1 | iex
#>
param(
  [string]$Version = $(if ($env:ORCHESTRA_VERSION) { $env:ORCHESTRA_VERSION } else { "latest" }),
  [switch]$NoAgy,
  [switch]$Uninstall
)

$ErrorActionPreference = "Stop"

$Repo = "bubotubero/agent-orchestra"
$DataDir = if ($env:PLUGIN_DATA) { $env:PLUGIN_DATA } else { Join-Path $env:USERPROFILE ".agent-orchestra" }
$BinDir = Join-Path $DataDir "bin"
$PluginDir = Join-Path $DataDir "plugin"

if ($Uninstall) {
  Write-Host "Stopping orchestra-daemon (if running)..."
  Get-Process -Name "orchestra-daemon" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  if (-not $NoAgy -and (Get-Command agy -ErrorAction SilentlyContinue)) {
    try { agy plugin uninstall agent-orchestra | Out-Null } catch {}
  }
  if (Test-Path $DataDir) { Remove-Item -Recurse -Force $DataDir }
  Write-Host "Uninstalled Agent Orchestra from $DataDir."
  exit 0
}

$Target = "x86_64-pc-windows-msvc"
if ($env:ORCHESTRA_RELEASE_BASE) {
  $BaseUrl = $env:ORCHESTRA_RELEASE_BASE
} elseif ($Version -eq "latest") {
  $BaseUrl = "https://github.com/$Repo/releases/latest/download"
} else {
  $Tag = if ($Version.StartsWith("v")) { $Version } else { "v$Version" }
  $BaseUrl = "https://github.com/$Repo/releases/download/$Tag"
}

$PluginArchive = "agent-orchestra-antigravity-plugin.zip"
$BinArchive = "agent-orchestra-$Target.zip"

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("agent-orchestra-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
  Write-Host "Downloading Agent Orchestra ($Version, $Target)..."
  $PluginZip = Join-Path $TmpDir $PluginArchive
  $BinZip = Join-Path $TmpDir $BinArchive
  $SumsFile = Join-Path $TmpDir "SHA256SUMS.txt"

  Invoke-WebRequest -Uri "$BaseUrl/$PluginArchive" -OutFile $PluginZip -TimeoutSec 30
  Invoke-WebRequest -Uri "$BaseUrl/$BinArchive" -OutFile $BinZip -TimeoutSec 60
  Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS.txt" -OutFile $SumsFile -TimeoutSec 15

  $Sums = Get-Content $SumsFile
  foreach ($ArchiveName in @($PluginArchive, $BinArchive)) {
    $Line = $Sums | Where-Object { $_ -match "\s$([regex]::Escape($ArchiveName))$" } | Select-Object -First 1
    if ($Line) {
      $Expected = ($Line -split "\s+")[0].ToLower()
      $Actual = (Get-FileHash -Algorithm SHA256 (Join-Path $TmpDir $ArchiveName)).Hash.ToLower()
      if ($Expected -ne $Actual) {
        throw "SHA-256 checksum mismatch for $ArchiveName"
      }
    }
  }

  # Stop running daemon before replacing binaries
  $Running = Get-Process -Name "orchestra-daemon" -ErrorAction SilentlyContinue
  if ($Running) {
    Write-Host "Stopping running orchestra-daemon..."
    $Running | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 300
  }

  if (Test-Path $PluginDir) { Remove-Item -Recurse -Force $PluginDir }
  New-Item -ItemType Directory -Force -Path $PluginDir | Out-Null
  New-Item -ItemType Directory -Force -Path $BinDir | Out-Null

  Expand-Archive -Path $PluginZip -DestinationPath $PluginDir -Force
  Expand-Archive -Path $BinZip -DestinationPath $BinDir -Force

  $InstalledVer = ""
  $PluginVerFile = Join-Path $PluginDir "VERSION"
  if (Test-Path $PluginVerFile) {
    $InstalledVer = (Get-Content $PluginVerFile -TotalCount 1).Trim()
  } elseif (Test-Path (Join-Path $BinDir "orchestra-hook.exe")) {
    $VerOut = & (Join-Path $BinDir "orchestra-hook.exe") --version 2>$null
    if ($VerOut) { $InstalledVer = ($VerOut -split "\s+")[1] }
  }
  if ($InstalledVer) {
    Set-Content -Path (Join-Path $BinDir ".version") -Value $InstalledVer -NoNewline
  }

  # Install convenience `orchestra-update.cmd` helper
  $UpdateCmd = @"
@echo off
powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://raw.githubusercontent.com/$Repo/main/scripts/install.ps1 | iex"
"@
  Set-Content -Path (Join-Path $BinDir "orchestra-update.cmd") -Value $UpdateCmd

  if (-not $NoAgy) {
    if (Get-Command agy -ErrorAction SilentlyContinue) {
      Write-Host "Installing plugin into Antigravity..."
      agy plugin install $PluginDir
    } else {
      Write-Host "Note: 'agy' CLI not found on PATH. Run manually when ready:"
      Write-Host "  agy plugin install `"$PluginDir`""
    }
  }

  Start-Process -FilePath (Join-Path $BinDir "orchestra-daemon.exe") -WindowStyle Hidden

  Write-Host ""
  Write-Host "Agent Orchestra $InstalledVer is ready!"
  Write-Host "  Plugin:   $PluginDir"
  Write-Host "  Binaries: $BinDir"
  Write-Host "  Update anytime: `"$BinDir\orchestra-update.cmd`""
} finally {
  if (Test-Path $TmpDir) { Remove-Item -Recurse -Force $TmpDir }
}

# AnyBot one-step install on Windows (the same as `sh install.sh app` on Linux and macOS): what building
# needs comes by itself (winget: Rust, Node.js, Visual Studio's C++ tools), AnyBot and its desktop window are
# built from this folder and put in %LOCALAPPDATA%\AnyBot2, "AnyBot" goes in the Start menu and starts at
# login (in the tray, it starts the host). Run it again to update.
#
#   powershell -ExecutionPolicy Bypass -File install.ps1
#   powershell -ExecutionPolicy Bypass -File install.ps1 -Hands <host> <code>   this computer works for another AnyBot
#   powershell -ExecutionPolicy Bypass -File install.ps1 -Uninstall             remove (your Bots and chats stay)
param(
  [switch]$Uninstall,
  [string]$Hands,
  [string]$Code
)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$lib = Join-Path $env:LOCALAPPDATA 'AnyBot2'
$programs = [Environment]::GetFolderPath('Programs')
$startMenu = Join-Path $programs 'AnyBot.lnk'
# what an install before the rename left: the shortcut and the login start were called "AnyBot 2"
$oldStartMenu = Join-Path $programs 'AnyBot 2.lnk'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$host_exe = Join-Path $lib 'anybot-host.exe'
$shell_exe = Join-Path $lib 'anybot-desktop.exe'

function Say($m) { Write-Host "== $m" }
function Have($c) { [bool](Get-Command $c -ErrorAction SilentlyContinue) }
function Check($what) { if ($LASTEXITCODE -ne 0) { throw "$what failed ($LASTEXITCODE)" } }

# this install's programs that are running (Windows will not replace a running program)
function Stop-Own {
  Get-Process anybot-host, anybot-desktop -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -and $_.Path.StartsWith($lib, [StringComparison]::OrdinalIgnoreCase) } |
    ForEach-Object {
      Say "stopping the running $($_.Name) (pid $($_.Id)) to start the new version"
      Stop-Process -Id $_.Id -Force
      $_.WaitForExit(10000) | Out-Null
    }
}

function User-Path-Without($dir) {
  ([Environment]::GetEnvironmentVariable('Path', 'User') -split ';' | Where-Object { $_ -and $_ -ne $dir }) -join ';'
}

if ($Uninstall) {
  Stop-Own
  Remove-ItemProperty -Path $runKey -Name 'AnyBot', 'AnyBot 2' -ErrorAction SilentlyContinue
  Remove-Item $startMenu, $oldStartMenu -Force -ErrorAction SilentlyContinue
  Remove-Item $lib -Recurse -Force -ErrorAction SilentlyContinue
  [Environment]::SetEnvironmentVariable('Path', (User-Path-Without $lib), 'User')
  Say 'AnyBot removed. Your Bots and chats stay.'
  exit 0
}

function Refresh-Path {
  $env:Path = @(
    [Environment]::GetEnvironmentVariable('Path', 'Machine'),
    [Environment]::GetEnvironmentVariable('Path', 'User'),
    (Join-Path $env:USERPROFILE '.cargo\bin')
  ) -join ';'
}

# one winget package; "already installed" counts as done
function Winget-Install($id, [string[]]$extra) {
  if (-not (Have winget)) {
    throw "winget is missing (App Installer, from the Microsoft Store): install $id yourself, then run this again"
  }
  Say "installing $id"
  $a = @('install', '--id', $id, '-e', '--source', 'winget', '--silent',
    '--accept-package-agreements', '--accept-source-agreements') + $extra
  & winget @a
  if ($LASTEXITCODE -ne 0 -and $LASTEXITCODE -ne -1978335189) { throw "installing $id failed ($LASTEXITCODE)" }
  Refresh-Path
}

# ---------- what building needs ----------
Refresh-Path
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vc = $null
if (Test-Path $vswhere) {
  $vc = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
}
if (-not $vc) {
  Winget-Install 'Microsoft.VisualStudio.2022.BuildTools' @('--override',
    '--wait --quiet --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended')
}
if (-not (Have cargo)) { Winget-Install 'Rustlang.Rustup' @() }
if (-not (Have npm)) { Winget-Install 'OpenJS.NodeJS.LTS' @() }

# ---------- build (the first time takes a few minutes) ----------
Say 'building AnyBot and its desktop window (the first time takes a few minutes)'
Push-Location $here
try {
  Push-Location web
  $stamp = 'node_modules\.package-lock.json'
  if (-not (Test-Path $stamp) -or (Get-Item 'package-lock.json').LastWriteTime -gt (Get-Item $stamp).LastWriteTime) {
    npm ci; Check 'npm ci'
  }
  npm run build; Check 'building the web pages'
  Pop-Location
  cargo build --release -p anybot-app; Check 'building AnyBot'
  Push-Location desktop
  & ..\web\node_modules\.bin\tauri.cmd build --no-bundle; Check 'building the desktop window'
  Pop-Location
} finally {
  Pop-Location
}

# ---------- install ----------
New-Item -ItemType Directory -Force $lib | Out-Null
Stop-Own
Copy-Item (Join-Path $here 'target\release\anybot.exe') $host_exe -Force
Copy-Item (Join-Path $here 'target\desktop\release\anybot-desktop.exe') $shell_exe -Force
# the `anybot` command (join, reset-password)
Set-Content -Path (Join-Path $lib 'anybot.cmd') -Value "@`"%~dp0anybot-host.exe`" %*" -Encoding Ascii
[Environment]::SetEnvironmentVariable('Path', ((User-Path-Without $lib), $lib -join ';').Trim(';'), 'User')

if ($Hands) {
  if (-not $Code) { throw '-Hands needs the pairing code too: -Hands <host> <code>' }
  Say "pairing with $Hands"
  & $host_exe join $Hands $Code
  exit $LASTEXITCODE
}

$ws = New-Object -ComObject WScript.Shell
$link = $ws.CreateShortcut($startMenu)
$link.TargetPath = $shell_exe
$link.WorkingDirectory = $lib
$link.Save()
# at login: the tray and the host, in the person's own session (so the Bot works on the desktop they see)
Remove-ItemProperty -Path $runKey -Name 'AnyBot 2' -ErrorAction SilentlyContinue
Remove-Item $oldStartMenu -Force -ErrorAction SilentlyContinue
Set-ItemProperty -Path $runKey -Name 'AnyBot' -Value "`"$shell_exe`" --background"
Start-Process $shell_exe
Say 'done: "AnyBot" is in the Start menu and starts at login: http://localhost:7700'

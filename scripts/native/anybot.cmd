@echo off
setlocal
set "hand=%LOCALAPPDATA%\AnyBot-Hand"
if "%~1"=="" (
  start "" "%~dp0anybot-desktop.exe"
  exit /b
)
if /i "%~1"=="--version" (
  "%~dp0anybot-host.exe" __anybot_version
  exit /b
)
if /i not "%~1"=="join" goto raw
if not "%~4"=="" goto raw
if "%~2"=="" goto resume
if "%~3"=="" goto raw
"%~dp0anybot-host.exe" __anybot_pair "%~2" "%~3" "%hand%"
if errorlevel 1 exit /b 1
:resume
if not exist "%hand%\hand.json" exit /b 1
start "" "%~dp0anybot-desktop.exe" --hand "%hand%"
exit /b
:raw
"%~dp0anybot-host.exe" %*

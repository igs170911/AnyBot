@echo off
if "%~1"=="" (
  start "" "%~dp0anybot-desktop.exe"
  exit /b
)
"%~dp0anybot-host.exe" %*

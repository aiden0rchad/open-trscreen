@echo off
rem Starts install.ps1, which is beside this file, as administrator. Windows asks first.
set "TRSCREEN_INSTALLER=%~dp0install.ps1"
if not exist "%TRSCREEN_INSTALLER%" (
  echo Extract the whole ZIP first, then start this again from the new folder.
  pause
  exit /b 1
)
powershell -NoProfile -Command "Start-Process powershell -Verb RunAs -ArgumentList ('-NoProfile -NoExit -ExecutionPolicy Bypass -File \"' + $env:TRSCREEN_INSTALLER + '\"')"
if errorlevel 1 pause

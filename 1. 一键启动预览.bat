@echo off
setlocal
cd /d "%~dp0"

rem Thin ASCII entry: real logic and Chinese messages live in preview.ps1.
where pwsh >nul 2>&1
if errorlevel 1 (
  echo [ERROR] PowerShell 7 ^(pwsh^) not found. Install it or add it to PATH.
  pause
  exit /b 1
)

pwsh -NoProfile -ExecutionPolicy Bypass -File "preview.ps1"
if errorlevel 1 pause
endlocal

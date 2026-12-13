@echo off
setlocal
cd /d "%~dp0"

set "EXE=desktop\target\x86_64-pc-windows-msvc\debug\powerhub.exe"

rem 1) Stop the running instance.
tasklist /fi "imagename eq powerhub.exe" /nh 2>nul | find /i "powerhub.exe" >nul
if errorlevel 1 goto build

echo [1/3] Stopping running PowerHub...
taskkill /im powerhub.exe /f >nul 2>&1
rem Refresh the shell so stale tray icons go away.
echo       Refreshing tray icons...
taskkill /im explorer.exe /f >nul 2>&1
call :wait_shell
goto build

:wait_shell
set "TRIES=0"
:wait_shell_loop
timeout /t 1 /nobreak >nul
tasklist /fi "imagename eq explorer.exe" /nh 2>nul | find /i "explorer.exe" >nul && exit /b 0
set /a TRIES+=1
if %TRIES% lss 6 goto :wait_shell_loop
start "" explorer.exe
exit /b 0

:build
rem 2) Build the latest debug binary (incremental when nothing changed).
echo [2/3] Building debug binary...
pushd desktop
cargo build -p ph-app --bin powerhub
if errorlevel 1 (
  popd
  echo.
  echo [ERROR] Build failed. See the messages above.
  pause
  exit /b 1
)
popd

if not exist "%EXE%" (
  echo [ERROR] Missing %EXE%
  pause
  exit /b 1
)

rem 3) Run in the foreground: close this window to stop PowerHub.
echo [3/3] Starting %EXE%
echo       Close this window to stop PowerHub.
"%EXE%"

echo.
echo PowerHub exited.
pause
endlocal

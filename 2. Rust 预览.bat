@echo off
setlocal
cd /d "%~dp0"
taskkill /im powerhub.exe /f >nul 2>&1
set "EXE=desktop\target\x86_64-pc-windows-msvc\debug\powerhub.exe"
if exist "%EXE%" (
  start "" "%EXE%"
  exit /b 0
)
pushd desktop
cargo run -p ph-app --bin powerhub
popd
endlocal

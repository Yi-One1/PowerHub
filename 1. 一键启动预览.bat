@echo off
setlocal
cd /d "%~dp0"

set "EXE=desktop\target\x86_64-pc-windows-msvc\debug\powerhub.exe"

rem 1) 关闭正在运行的旧实例
tasklist /fi "imagename eq powerhub.exe" /nh 2>nul | find /i "powerhub.exe" >nul
if errorlevel 1 (
  echo [1/3] 没有正在运行的 PowerHub
  goto :build
)

echo [1/3] 关闭正在运行的 PowerHub ...
taskkill /im powerhub.exe /f >nul 2>&1
rem 旧实例被强制结束后托盘可能残留幽灵图标，重启资源管理器清理
echo       刷新资源管理器托盘图标 ...
taskkill /im explorer.exe /f >nul 2>&1
call :wait_shell
goto :build

:wait_shell
rem 等系统自己拉起资源管理器；超过 6 秒还没回来就手动启动
set "TRIES=0"
:wait_shell_loop
timeout /t 1 /nobreak >nul
tasklist /fi "imagename eq explorer.exe" /nh 2>nul | find /i "explorer.exe" >nul && exit /b 0
set /a TRIES+=1
if %TRIES% lss 6 goto :wait_shell_loop
start "" explorer.exe
exit /b 0

:build
rem 2) 构建最新调试版（无改动时只做增量检查，很快）
echo [2/3] 构建调试版 ...
pushd desktop
cargo build -p ph-app --bin powerhub
if errorlevel 1 (
  popd
  echo.
  echo [错误] 构建失败，请看上面的报错。
  pause
  exit /b 1
)
popd

if not exist "%EXE%" (
  echo [错误] 找不到 %EXE%
  pause
  exit /b 1
)

rem 3) 前台启动：本窗口保持打开，关闭本窗口时程序一起退出
echo [3/3] 启动 %EXE%
echo       关闭本窗口即可结束 PowerHub。
"%EXE%"

echo.
echo PowerHub 已退出。
pause
endlocal

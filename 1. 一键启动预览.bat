@echo off
setlocal

rem ============================================================
rem  电量中枢 PowerHub · 一键启动预览（验收用）
rem  1) 关掉正在运行的软件与它所在的 cmd 窗口
rem  2) 用源码启动最新代码（面板会弹出）
rem  3) 本窗口保持打开，滚动显示运行日志
rem  4) 关掉本窗口，软件一起退出
rem ============================================================

rem --- 先关旧窗口：按上次设置过的标题找，找到就整棵进程树关掉 ---
taskkill /F /T /FI "WINDOWTITLE eq 电量中枢 一键启动预览*" >nul 2>&1

rem --- 再关软件本体：安装版 exe + 源码版（按 exe 路径认本项目，连子进程一起关） ---
taskkill /F /IM PowerHub.exe >nul 2>&1
where pwsh >nul 2>&1 && pwsh -NoProfile -Command "$all = Get-CimInstance Win32_Process; $roots = $all | Where-Object { $_.ExecutablePath -like '*PowerHub*' -and $_.CommandLine -like '*main.py*' }; foreach ($r in $roots) { taskkill /F /T /PID $r.ProcessId | Out-Null }"

rem --- 现在才给自己的窗口起名，避免上面误杀自己 ---
title 电量中枢 一键启动预览

cd /d "%~dp0"
set "PYEXE=.venv\Scripts\python.exe"
set "PYW=.venv\Scripts\pythonw.exe"

if exist "%PYW%" goto run

echo [setup] 首次运行：创建虚拟环境并安装依赖 ...
python -m venv .venv
if errorlevel 1 goto nopython
"%PYEXE%" -m pip install --upgrade pip -q
"%PYEXE%" -m pip install -r requirements.txt
if errorlevel 1 goto pipfail

:run
if not exist "%PYEXE%" goto brokenvenv
echo.
echo [run] 启动最新代码（源码模式）。关掉本窗口即退出软件。
echo.
"%PYEXE%" main.py -v
echo.
echo [exit] 软件已退出，以上是本次运行日志。
pause
exit /b 0

:nopython
echo [error] 没找到 python，请先安装 Python 3.11+ 再双击本文件。
pause
exit /b 1

:pipfail
echo [error] 依赖安装失败，请检查网络后重试。
pause
exit /b 1

:brokenvenv
echo [error] 虚拟环境不完整，请删除 .venv 目录后重新双击本文件。
pause
exit /b 1

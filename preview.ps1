# 电量中枢 PowerHub —— 一键启动预览
# 只编译并启动调试版，不生成安装包或便携版；需要打包请运行 build.ps1。

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root

if ($PSVersionTable.PSVersion.Major -lt 7) {
    Write-Host '请用 PowerShell 7（pwsh）运行本脚本。' -ForegroundColor Red
    Read-Host '按回车键关闭窗口'
    exit 1
}

Write-Host '说明：本脚本只编译并启动调试版，不打包安装包或便携版。' -ForegroundColor DarkGray
Write-Host ''

$exe = Join-Path $root 'desktop\target\x86_64-pc-windows-msvc\debug\powerhub.exe'

$old = Get-Process -Name powerhub -ErrorAction SilentlyContinue
if ($old) {
    Write-Host '[1/3] 关闭正在运行的 PowerHub …'
    $old | Stop-Process -Force
    Start-Sleep -Milliseconds 300
} else {
    Write-Host '[1/3] 没有正在运行的 PowerHub。'
}

Write-Host '[2/3] 编译调试版 …'
Push-Location (Join-Path $root 'desktop')
try {
    & cargo build -p ph-app --bin powerhub
    $code = $LASTEXITCODE
} finally {
    Pop-Location
}

if ($code -ne 0) {
    Write-Host ''
    Write-Host '[错误] 编译失败，请看上面的报错。' -ForegroundColor Red
    Read-Host '按回车键关闭窗口'
    exit 1
}

if (-not (Test-Path -LiteralPath $exe)) {
    Write-Host "[错误] 找不到 $exe" -ForegroundColor Red
    Read-Host '按回车键关闭窗口'
    exit 1
}

Write-Host '[3/3] 启动 powerhub.exe'
Write-Host '       关闭本窗口即可结束 PowerHub。'
Write-Host ''
& $exe

Write-Host ''
Write-Host 'PowerHub 已退出。'
Read-Host '按回车键关闭窗口'

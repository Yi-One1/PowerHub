# 电量中枢PowerHub —— 一键启动预览
# 只编译并启动调试版，不打包安装包或便携版；需要打包请运行 build.ps1。
# 关闭本窗口会结束电量中枢PowerHub；在托盘里退出电量中枢PowerHub 也会关闭本窗口。

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root

$desktop = Join-Path $root 'desktop'
$exe = Join-Path $desktop 'target\x86_64-pc-windows-msvc\debug\powerhub.exe'

function Stop-RunningPowerHub {
    $running = @(Get-Process -Name powerhub -ErrorAction SilentlyContinue)
    if ($running.Count -eq 0) {
        Write-Host '[1/4] 没有正在运行的电量中枢PowerHub。' -ForegroundColor Cyan
        return
    }
    Write-Host "[1/4] 关闭正在运行的电量中枢PowerHub（$($running.Count) 个）…" -ForegroundColor Cyan
    foreach ($process in $running) {
        try {
            Write-Host ("       PID {0}  {1}" -f $process.Id, $process.Path)
        } catch {
            Write-Host ("       PID {0}" -f $process.Id)
        }
        Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
    }
    foreach ($process in $running) {
        try { $process.WaitForExit(5000) | Out-Null } catch { }
    }
    Start-Sleep -Milliseconds 300
    $left = @(Get-Process -Name powerhub -ErrorAction SilentlyContinue)
    if ($left.Count -gt 0) {
        Write-Host '[错误] 仍有电量中枢PowerHub 无法关闭，可能以管理员身份运行。请手动退出后再试。' -ForegroundColor Red
        Read-Host '按回车键关闭窗口'
        exit 1
    }
}

# 关闭预览窗口时，通过作业对象连带结束子进程；不依赖子进程自己响应关闭消息。
if (-not ('PowerHubPreviewJob' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class PowerHubPreviewJob
{
    [StructLayout(LayoutKind.Sequential)]
    private struct JOBOBJECT_BASIC_LIMIT_INFORMATION
    {
        public long PerProcessUserTimeLimit;
        public long PerJobUserTimeLimit;
        public uint LimitFlags;
        public UIntPtr MinimumWorkingSetSize;
        public UIntPtr MaximumWorkingSetSize;
        public uint ActiveProcessLimit;
        public UIntPtr Affinity;
        public uint PriorityClass;
        public uint SchedulingClass;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct IO_COUNTERS
    {
        public ulong ReadOperationCount;
        public ulong WriteOperationCount;
        public ulong OtherOperationCount;
        public ulong ReadTransferCount;
        public ulong WriteTransferCount;
        public ulong OtherTransferCount;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct JOBOBJECT_EXTENDED_LIMIT_INFORMATION
    {
        public JOBOBJECT_BASIC_LIMIT_INFORMATION BasicLimitInformation;
        public IO_COUNTERS IoInfo;
        public UIntPtr ProcessMemoryLimit;
        public UIntPtr JobMemoryLimit;
        public UIntPtr PeakProcessMemoryUsed;
        public UIntPtr PeakJobMemoryUsed;
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr CreateJobObject(IntPtr lpJobAttributes, string lpName);

    [DllImport("kernel32.dll")]
    private static extern bool SetInformationJobObject(IntPtr hJob, int infoClass, IntPtr info, uint infoLength);

    [DllImport("kernel32.dll")]
    private static extern bool AssignProcessToJobObject(IntPtr hJob, IntPtr hProcess);

    [DllImport("kernel32.dll")]
    private static extern bool CloseHandle(IntPtr hObject);

    public static IntPtr CreateKillOnCloseJob()
    {
        IntPtr job = CreateJobObject(IntPtr.Zero, null);
        if (job == IntPtr.Zero) return IntPtr.Zero;
        var info = new JOBOBJECT_EXTENDED_LIMIT_INFORMATION();
        info.BasicLimitInformation.LimitFlags = 0x2000;
        int length = Marshal.SizeOf(typeof(JOBOBJECT_EXTENDED_LIMIT_INFORMATION));
        IntPtr buffer = Marshal.AllocHGlobal(length);
        try
        {
            Marshal.StructureToPtr(info, buffer, false);
            if (!SetInformationJobObject(job, 9, buffer, (uint)length))
            {
                CloseHandle(job);
                return IntPtr.Zero;
            }
            return job;
        }
        finally
        {
            Marshal.FreeHGlobal(buffer);
        }
    }

    public static bool Assign(IntPtr job, IntPtr process)
    {
        return AssignProcessToJobObject(job, process);
    }

    public static void Close(IntPtr job)
    {
        if (job != IntPtr.Zero) CloseHandle(job);
    }
}
'@
}

function Resolve-PowerHubDataDir {
    if ($env:POWERHUB_DATA_DIR) {
        return $env:POWERHUB_DATA_DIR
    }
    $pointer = Join-Path $env:APPDATA 'BatteryGlass\data_dir.txt'
    if (Test-Path -LiteralPath $pointer) {
        $chosen = (Get-Content -LiteralPath $pointer -Raw -ErrorAction SilentlyContinue)
        if ($chosen) {
            $chosen = $chosen.Trim()
            if ($chosen) { return $chosen }
        }
    }
    return (Join-Path $root 'data')
}

function Show-PowerHubLog([System.Diagnostics.Process]$process, [string]$logPath) {
    $position = 0L
    $pending = ''
    if (Test-Path -LiteralPath $logPath) {
        $tail = @(Get-Content -LiteralPath $logPath -Tail 20 -Encoding UTF8 -ErrorAction SilentlyContinue)
        if ($tail.Count -gt 0) {
            Write-Host '----- 最近日志 -----' -ForegroundColor DarkGray
            $tail | ForEach-Object { Write-Host $_ }
            Write-Host '-------------------' -ForegroundColor DarkGray
        }
        $position = (Get-Item -LiteralPath $logPath).Length
    } else {
        Write-Host '等待软件写出第一条日志…' -ForegroundColor DarkGray
    }

    while (-not $process.HasExited) {
        Start-Sleep -Milliseconds 300
        if (-not (Test-Path -LiteralPath $logPath)) { continue }
        $length = (Get-Item -LiteralPath $logPath).Length
        if ($length -lt $position) {
            $position = 0
            $pending = ''
        }
        if ($length -le $position) { continue }

        $chunk = ''
        $stream = $null
        $reader = $null
        try {
            $stream = [System.IO.File]::Open(
                $logPath,
                [System.IO.FileMode]::Open,
                [System.IO.FileAccess]::Read,
                [System.IO.FileShare]::ReadWrite)
            $stream.Seek($position, [System.IO.SeekOrigin]::Begin) | Out-Null
            $reader = New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8, $true)
            $chunk = $reader.ReadToEnd()
            $position = $stream.Position
        } finally {
            if ($reader) { $reader.Dispose() }
            if ($stream) { $stream.Dispose() }
        }
        if (-not $chunk) { continue }

        $pending += $chunk
        $lines = $pending -split '\r?\n'
        if ($lines.Count -gt 1) {
            for ($i = 0; $i -lt $lines.Count - 1; $i++) {
                Write-Host $lines[$i]
            }
            $pending = $lines[$lines.Count - 1]
        }
    }
    if ($pending) { Write-Host $pending }
}

Write-Host '说明：本脚本只编译并启动调试版，不打包安装包或便携版。' -ForegroundColor DarkGray
Write-Host ''

Stop-RunningPowerHub

Write-Host '[2/4] 编译调试版 …' -ForegroundColor Cyan
Push-Location $desktop
try {
    & cargo build -p ph-app --bin powerhub
    $code = $LASTEXITCODE
} catch {
    Write-Host ''
    Write-Host ('[错误] 编译失败：' + $_.Exception.Message) -ForegroundColor Red
    Read-Host '按回车键关闭窗口'
    exit 1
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

$dataDir = Resolve-PowerHubDataDir
$logPath = Join-Path $dataDir 'app.log'

Write-Host '[3/4] 启动 powerhub.exe' -ForegroundColor Cyan
$job = [PowerHubPreviewJob]::CreateKillOnCloseJob()
$process = $null
try {
    $process = Start-Process -FilePath $exe -NoNewWindow -PassThru
} catch {
    Write-Host ('[错误] 启动失败：' + $_.Exception.Message) -ForegroundColor Red
    if ($job -ne [IntPtr]::Zero) { [PowerHubPreviewJob]::Close($job) }
    Read-Host '按回车键关闭窗口'
    exit 1
}

$assigned = $false
if ($job -ne [IntPtr]::Zero) {
    try {
        $assigned = [PowerHubPreviewJob]::Assign($job, $process.Handle)
    } catch {
        $assigned = $false
    }
}

Write-Host ("       PID {0}" -f $process.Id)
Write-Host ("       数据目录：{0}" -f $dataDir)
Write-Host ("       日志：{0}" -f $logPath)
Write-Host '       关闭本窗口即可结束电量中枢PowerHub。'
if (-not $assigned) {
    Write-Host '[提示] 未能把软件挂到预览作业上；关闭窗口时可能需要在任务管理器里结束 powerhub.exe。' -ForegroundColor Yellow
}
Write-Host ''
Write-Host '[4/4] 实时日志（每 0.3 秒检查一次）…' -ForegroundColor Cyan
Write-Host ''

try {
    Show-PowerHubLog $process $logPath

    $exitCode = $null
    try { $exitCode = $process.ExitCode } catch { }
    Write-Host ''
    Write-Host '电量中枢PowerHub 已退出。'
    if ($null -ne $exitCode) {
        Write-Host ("       退出码：{0}" -f $exitCode)
    }
} finally {
    if ($job -ne [IntPtr]::Zero) { [PowerHubPreviewJob]::Close($job) }
}

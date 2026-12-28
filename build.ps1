# 电量中枢 PowerHub —— 发布构建与命名
#
# 用法（必须 pwsh 7）：
#   ./build.ps1                    全量测试 + 发布构建 + 打包命名
#   ./build.ps1 -SkipTests         跳过测试（只在已经跑过全量测试时用）
#   ./build.ps1 -SkipBuild         复用已有 release 产物，只重新打包
#   ./build.ps1 -CompatSetup       额外产出一个无架构段的旧名安装包（只给 2.6.1 用一次）
#
# 产物（dist/，中文名 + 英文名 + 版本 + 架构 + 形态）：
#   dist/电量中枢PowerHub-v<版本>-x64-setup.exe
#   dist/电量中枢PowerHub-v<版本>-x64-portable.zip      （内含 powerhub.exe 与 README.txt）
#   dist/电量中枢PowerHub-v<版本>-setup.exe             （仅 -CompatSetup，兼容 2.6.0 及更早的更新器）
#
# 不生成 .sha256 文件：发布后直接用 GitHub Release 资产自带的 digest。
#
# GitHub 上传时会剥掉中文，资产实际叫 PowerHub-v<版本>-x64-setup.exe，
# 更新器按剥掉中文后的英文名精确匹配（见 ph-app/src/update.rs 的 Policy）。

param(
    [switch]$SkipTests,
    [switch]$SkipBuild,
    [switch]$CompatSetup
)

$ErrorActionPreference = "Stop"
if ($PSVersionTable.PSVersion.Major -lt 7) {
    throw "请用 PowerShell 7（pwsh）运行：当前是 $($PSVersionTable.PSVersion)"
}

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$desktop = Join-Path $root "desktop"
$cargoToml = Join-Path $desktop "Cargo.toml"

$text = Get-Content -Raw -LiteralPath $cargoToml
if ($text -notmatch '(?ms)^\[workspace\.package\].*?^version = "([^"]+)"') {
    throw "无法从 desktop/Cargo.toml 读取 workspace 版本"
}
$version = $Matches[1]

# 架构段与 NSIS 安装包内部命名（x64）保持一致。
$arch = "x64"
$cnName = "电量中枢PowerHub"
$setupName = "${cnName}-v${version}-${arch}-setup.exe"
$portableName = "${cnName}-v${version}-${arch}-portable.zip"
$compatName = "${cnName}-v${version}-setup.exe"

$dist = Join-Path $root "dist"
$releaseDir = Join-Path $desktop "target\x86_64-pc-windows-msvc\release"
$nsisDir = Join-Path $releaseDir "bundle\nsis"

Write-Output "PowerHub $version"
Write-Output "  仓库：$root"

if (-not $SkipTests) {
    Write-Output "[1/3] cargo test --workspace"
    Push-Location $desktop
    try {
        & cargo test --workspace
        if ($LASTEXITCODE -ne 0) { throw "测试失败，停止打包" }
    } finally {
        Pop-Location
    }
} else {
    Write-Output "[1/3] 跳过测试"
}

if (-not $SkipBuild) {
    Write-Output "[2/3] cargo tauri build"
    Push-Location $desktop
    try {
        & cargo tauri build
        if ($LASTEXITCODE -ne 0) { throw "Tauri 构建失败" }
    } finally {
        Pop-Location
    }
} else {
    Write-Output "[2/3] 跳过构建，复用 release 产物"
}

$setupSrc = Join-Path $nsisDir "PowerHub_${version}_x64-setup.exe"
if (-not (Test-Path -LiteralPath $setupSrc)) {
    $candidate = Get-ChildItem -LiteralPath $nsisDir -Filter "PowerHub_*_x64-setup.exe" -File |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $candidate) { throw "找不到 NSIS 安装包：$nsisDir" }
    $setupSrc = $candidate.FullName
}
$portableSrc = Join-Path $releaseDir "powerhub.exe"
if (-not (Test-Path -LiteralPath $portableSrc)) { throw "找不到便携版 exe：$portableSrc" }

New-Item -ItemType Directory -Path $dist -Force | Out-Null

# GitHub 上传会剥掉中文，这里直接把剥掉后的名字算出来，便于对照 Release 资产。
function Get-GitHubName([string]$name) {
    $name -replace '[^\u0020-\u007E]', ''
}

function Copy-Artifact([string]$source, [string]$name) {
    $target = Join-Path $dist $name
    Copy-Item -LiteralPath $source -Destination $target -Force
    [pscustomobject]@{
        File = $name
        SizeKB = [math]::Round((Get-Item -LiteralPath $target).Length / 1KB, 1)
        GitHub = Get-GitHubName $name
    }
}

# 便携版打成 zip：根目录就一个 exe 加一份说明，解压即用；数据仍在 exe 同级 data。
function New-PortableZip([string]$exePath, [string]$target) {
    $stage = Join-Path ([System.IO.Path]::GetTempPath()) ("powerhub-portable-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $stage -Force | Out-Null
    try {
        Copy-Item -LiteralPath $exePath -Destination (Join-Path $stage "powerhub.exe") -Force
        $readme = @"
电量中枢PowerHub v$version（便携版）

解压到任意目录，双击 powerhub.exe 即可运行；数据写在同目录的 data 文件夹里。
换目录等于换一套数据：想保留配置就把整个 data 一起搬走。
「安装的应用」里的卸载项只存在于安装版；系统通知应用身份只在运行时注册、正常退出时清除，删掉目录即可。

MIT 许可 · https://github.com/Yi-One1/PowerHub
"@
        [System.IO.File]::WriteAllText(
            (Join-Path $stage "README.txt"),
            $readme.Replace("`r`n", "`n").Replace("`n", "`r`n"),
            (New-Object System.Text.UTF8Encoding($true))
        )
        if (Test-Path -LiteralPath $target) { Remove-Item -LiteralPath $target -Force }
        Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $target -CompressionLevel Optimal
    } finally {
        Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    }
    [pscustomobject]@{
        File = (Split-Path -Leaf $target)
        SizeKB = [math]::Round((Get-Item -LiteralPath $target).Length / 1KB, 1)
        GitHub = Get-GitHubName (Split-Path -Leaf $target)
    }
}

Write-Output "[3/3] 输出到 dist"
$artifacts = @()
$artifacts += Copy-Artifact $setupSrc $setupName
$artifacts += New-PortableZip $portableSrc (Join-Path $dist $portableName)
if ($CompatSetup) {
    $artifacts += Copy-Artifact $setupSrc $compatName
}

$artifacts | Format-Table -AutoSize | Out-String -Width 200 | Write-Output

if ($CompatSetup) {
    Write-Output "已生成旧名兼容包：$compatName"
    Write-Output "  只随 2.6.1 上传一次，给 2.6.0 及更早的更新器用；下一个版本不再产出。"
}

Write-Output "完成。未上传、未打 tag。"
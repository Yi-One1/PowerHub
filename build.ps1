# 电量中枢 PowerHub —— 发布构建与命名
#
# 用法（必须 pwsh 7）：
#   ./build.ps1                    全量测试 + 发布构建 + 打包 2.2.0 新命名
#   ./build.ps1 -SkipTests         跳过测试（只在已经跑过全量测试时用）
#   ./build.ps1 -SkipBuild         复用已有 release 产物，只重新命名与算哈希
#   ./build.ps1 -LegacySetup       额外生成一次旧客户端兼容包（只 2.2.0 用）
#
# 产物：
#   dist/电量中枢PowerHub-v<版本>-setup.exe
#   dist/电量中枢PowerHub-v<版本>-portable.exe
#   dist/电量中枢PowerHub_v<版本>_Setup.exe        （仅 -LegacySetup）
#   各自同名 .sha256
#
# GitHub 上传时会剥掉中文，资产实际叫 PowerHub-v<版本>-setup.exe；
# 更新器按剥掉后的英文名精确匹配，所以这里同时打印 GitHub 名。

param(
    [switch]$SkipTests,
    [switch]$SkipBuild,
    [switch]$LegacySetup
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

$cnName = "电量中枢PowerHub"
$setupName = "${cnName}-v${version}-setup.exe"
$portableName = "${cnName}-v${version}-portable.exe"
$legacyName = "${cnName}_v${version}_Setup.exe"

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

function Copy-Artifact([string]$source, [string]$name) {
    $target = Join-Path $dist $name
    Copy-Item -LiteralPath $source -Destination $target -Force
    $hash = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash.ToLowerInvariant()
    $sidecar = "$target.sha256"
    Set-Content -LiteralPath $sidecar -Value "$hash  $name" -Encoding utf8
    $github = $name -replace '[^\u0020-\u007E]', ''
    [pscustomobject]@{
        File = $name
        SizeKB = [math]::Round((Get-Item -LiteralPath $target).Length / 1KB, 1)
        GitHub = $github
        Sha256 = $hash.Substring(0, 16) + "…"
    }
}

Write-Output "[3/3] 复制到 dist 并计算 SHA-256"
$artifacts = @()
$artifacts += Copy-Artifact $setupSrc $setupName
$artifacts += Copy-Artifact $portableSrc $portableName
if ($LegacySetup) {
    $artifacts += Copy-Artifact $setupSrc $legacyName
}

$artifacts | Format-Table -AutoSize | Out-String -Width 200 | Write-Output

if ($LegacySetup) {
    Write-Output "已生成旧客户端兼容包：$legacyName"
    Write-Output "  只随 2.2.0 上传一次；2.3.0 起只保留短横线命名。"
}

Write-Output "完成。未上传、未打 tag。"

# 首页预览截图：用 Edge 无头模式直接渲染 ui/dist，不走 WebView2。
#
# 为什么需要它：本机 WebView2 窗口起不来（powerhub.exe 一律白屏、30 秒不就绪），
# 所以「看一眼界面」不能依赖 Tauri 运行时，只能靠浏览器渲染同一份 ui/dist。
#
# 做法：在 ui/dist 里临时生成 __preview.html（index.html + __TAURI__ 桩 + __state.js）
# 与 __state.js（示例状态），跑完在 finally 里删干净，改动不落库。
#
# 用法：
#   pwsh -NoProfile -File scripts\preview-shot.ps1
#   pwsh -NoProfile -File scripts\preview-shot.ps1 -State scripts\fixtures\preview-state.json -Out .screenshots\home.png
#   pwsh -NoProfile -File scripts\preview-shot.ps1 -Theme dark -Out .screenshots\home-dark.png
#   pwsh -NoProfile -File scripts\preview-shot.ps1 -Page settings -Click "#section-nav .nav-item[data-section=\"about\"]" -Out .screenshots\about.png
#   pwsh -NoProfile -File scripts\preview-shot.ps1 -Width 920 -Height 640 -Drag "logitech-gpx-superlight,0,220" -Out .screenshots\drag.png
#   pwsh -NoProfile -File scripts\preview-shot.ps1 -Width 920 -Height 640 -Drag "logitech-gpx-superlight,430,0" -Hold -Out .screenshots\drag-hold.png

[CmdletBinding()]
param(
    # 示例状态文件，字段对齐 shared.rs 的 state()。
    [string]$State,
    # 截图输出路径。
    [string]$Out,
    # 强制主题（light / dark / custom），盖过示例文件里的 prefs.theme；留空用文件原值。
    [string]$Theme,
    # 视口宽度（等于 Tauri 默认窗口内宽）。
    [int]$Width = 880,
    # 视口高度。
    [int]$Height = 620,
    # 设备像素比；2 等于 HiDPI，文字边缘才够清楚。
    [int]$Scale = 2,
    # 启动页（devices / settings），等价于 Tauri 注入的 __POWERHUB_START_PAGE__。
    [string]$Page,
    # 页面加载后自动点击的选择器，用来截设置分节或设备弹窗。
    [string]$Click,
    # 模拟拖动某张设备卡的六点手柄：设备 id,dx,dy（像素）；配 -Width 920 以上更稳
    # （无头模式若冒出滚动条会把网格挤成一列，落点判定就失真）。
    [string]$Drag,
    # 配合 -Drag：只拖不松手，用来截「拖动中」的落点预览框。
    [switch]$Hold
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
if (-not $State) { $State = Join-Path $PSScriptRoot 'fixtures\preview-state.json' }
if (-not $Out) { $Out = Join-Path $root '.screenshots\preview.png' }

# 纯白页在 880x620@2x 下只有几 KB，用 10 KB 兜住「白屏当成功」。
$minBytes = 10240

# Edge 只会装在这两个位置；找不到就明确失败，不做静默降级。
$edgeCandidates = @(
    (Join-Path ${env:ProgramFiles(x86)} 'Microsoft\Edge\Application\msedge.exe'),
    (Join-Path $env:ProgramFiles 'Microsoft\Edge\Application\msedge.exe')
) | Where-Object { $_ -and (Test-Path -LiteralPath $_) }
$edge = $edgeCandidates | Select-Object -First 1
if (-not $edge) {
    Write-Error '找不到 msedge.exe：已检查 C:\Program Files (x86)\Microsoft\Edge\Application 与 C:\Program Files\Microsoft\Edge\Application'
    exit 1
}

$dist = Join-Path $root 'desktop\crates\ph-app\ui\dist'
$indexPath = Join-Path $dist 'index.html'
if (-not (Test-Path -LiteralPath $indexPath)) {
    Write-Error "找不到界面产物：$indexPath"
    exit 1
}
if (-not (Test-Path -LiteralPath $State)) {
    Write-Error "找不到状态文件：$State"
    exit 1
}

$stateJson = Get-Content -LiteralPath $State -Raw -Encoding utf8
try {
    $stateObj = $stateJson | ConvertFrom-Json
} catch {
    Write-Error "状态文件不是合法 JSON：$State（$($_.Exception.Message)）"
    exit 1
}
if ($Theme) {
    if (-not $stateObj.prefs) {
        $stateObj | Add-Member -NotePropertyName prefs -NotePropertyValue ([pscustomobject]@{})
    }
    $stateObj.prefs.theme = $Theme
    $stateJson = $stateObj | ConvertTo-Json -Depth 32 -Compress
}

# Tauri 桩：只盖 app.js 实际用到的面（invoke / listen / 当前窗口）。
$stubTemplate = @'
window.__TAURI__ = {
  core: {
    invoke: function (command) {
      if (command === "get_state") return Promise.resolve(window.__PH_STATE__);
      return Promise.resolve(null);
    }
  },
  event: {
    listen: function () { return Promise.resolve(function () {}); }
  },
  window: {
    getCurrentWindow: function () {
      return {
        isMaximized: function () { return Promise.resolve(false); },
        minimize: function () { return Promise.resolve(); },
        toggleMaximize: function () { return Promise.resolve(); },
        close: function () { return Promise.resolve(); },
        onResized: function () { return Promise.resolve(function () {}); },
        onCloseRequested: function () { return Promise.resolve(function () {}); }
      };
    }
  }
};
'@

# 状态注入：示例文件的 now / last_sync 是写死的绝对秒数，渲染时整体平移到当前时刻，
# 这样「最后同步 N 秒前」这类相对时间才不会显示成几百小时前。
$stateTemplate = @'
/* 由 scripts/preview-shot.ps1 生成，勿提交。示例数据，非真机读数。 */
(function () {
  var state = __STATE__;
  var now = Math.floor(Date.now() / 1000);
  var shift = now - (state.now || now);
  state.now = now;
  state.last_sync = (state.last_sync || 0) + shift;
  (state.devices || []).forEach(function (device) {
    var snap = device.snapshot;
    if (snap && snap.updated_at) snap.updated_at = snap.updated_at + shift;
    if (snap && Array.isArray(snap.history)) {
      snap.history.forEach(function (point) {
        if (Array.isArray(point) && typeof point[0] === "number") point[0] += shift;
      });
    }
  });
  window.__PH_STATE__ = state;
})();
'@

$dragTemplate = @'
/* 由 scripts/preview-shot.ps1 生成，勿提交。用合成 PointerEvent 走一遍手柄拖动。 */
window.addEventListener("load", function () {
  setTimeout(function () {
    var id = __ID__;
    var dx = __DX__;
    var dy = __DY__;
    var card = document.querySelector('.device-card[data-device-id="' + id + '"]');
    if (!card) return;
    var handle = card.querySelector(".drag-handle");
    if (!handle) return;
    var rect = card.getBoundingClientRect();
    var x = rect.left + 8;
    var y = rect.top + rect.height / 2;
    function fire(type, px, py) {
      handle.dispatchEvent(new PointerEvent(type, {
        bubbles: true, cancelable: true, pointerId: 1, isPrimary: true,
        pointerType: "mouse", button: 0, buttons: type === "pointerup" ? 0 : 1,
        clientX: px, clientY: py
      }));
    }
    fire("pointerdown", x, y);
    fire("pointermove", x + dx, y + dy / 2);
    fire("pointermove", x + dx, y + dy);
    if (__RELEASE__) fire("pointerup", x + dx, y + dy);
  }, 3000);
});
'@

$previewPath = Join-Path $dist '__preview.html'
$statePath = Join-Path $dist '__state.js'
$profileDir = Join-Path ([System.IO.Path]::GetTempPath()) ('powerhub-preview-' + [guid]::NewGuid().ToString('N'))

$utf8 = [System.Text.UTF8Encoding]::new($false)

try {
    Write-Host "示例数据，非真机读数：$State"
    Write-Host "edge: $edge"

    $html = Get-Content -LiteralPath $indexPath -Raw -Encoding utf8
    $needle = '<script src="app.js"></script>'
    if (-not $html.Contains($needle)) {
        throw "index.html 里找不到 $needle，无法注入桩"
    }
    $inject =
        '<script>' + "`n" + $stubTemplate + "`n" + '</script>' + "`n" +
        $(if ($Page) { '  <script>window.__POWERHUB_START_PAGE__ = ' + ($Page | ConvertTo-Json) + ';</script>' + "`n" } else { '' }) +
        '  <script src="__state.js"></script>' + "`n" +
        $(if ($Click) {
            '  <script>window.addEventListener("load", function () { setTimeout(function () {' +
            'var el = document.querySelector(' + ($Click | ConvertTo-Json) + '); if (el) el.click(); }, 1200); });</script>' + "`n"
        } else { '' }) +
        $(if ($Drag) {
            $dragParts = $Drag.Split(',')
            $dragId = $dragParts[0]
            $dragDx = if ($dragParts.Length -gt 1) { $dragParts[1] } else { '0' }
            $dragDy = if ($dragParts.Length -gt 2) { $dragParts[2] } else { '220' }
            '  <script>' + "`n" + $dragTemplate.Replace('__ID__', ($dragId | ConvertTo-Json)).Replace('__DX__', $dragDx).Replace('__DY__', $dragDy).Replace('__RELEASE__', $(if ($Hold) { 'false' } else { 'true' })) + '</script>' + "`n"
        } else { '' }) +
        '  ' + $needle
    $html = $html.Replace($needle, $inject)

    [System.IO.File]::WriteAllText($previewPath, $html, $utf8)
    [System.IO.File]::WriteAllText($statePath, $stateTemplate.Replace('__STATE__', $stateJson), $utf8)

    $outAbs = [System.IO.Path]::GetFullPath($Out)
    $outDir = Split-Path -Parent $outAbs
    if (-not (Test-Path -LiteralPath $outDir)) {
        New-Item -ItemType Directory -Path $outDir -Force | Out-Null
    }
    if (Test-Path -LiteralPath $outAbs) { Remove-Item -LiteralPath $outAbs -Force }

    $url = [System.Uri]::new($previewPath).AbsoluteUri
    $edgeArgs = @(
        '--headless=new',
        '--disable-gpu',
        '--hide-scrollbars',
        "--force-device-scale-factor=$Scale",
        "--window-size=$Width,$Height",
        '--virtual-time-budget=6000',
        "--user-data-dir=$profileDir",
        "--screenshot=$outAbs",
        $url
    )
    # Start-Process 是把参数拼成一个字符串再解析的：带空格的值必须自己加引号，
    # 否则 --screenshot=..\preview 720.png 会被拆成两个参数（Edge 直接退 13）。
    $edgeArgs = $edgeArgs | ForEach-Object {
        if ($_ -match '\s') { '"' + $_ + '"' } else { $_ }
    }

    # msedge.exe 是 GUI 子系统程序：用 & 调用不会等它，$LASTEXITCODE 也拿不到，
    # 必须 Start-Process -Wait。截图由浏览器子进程写出，所以再等文件落盘并稳定。
    $proc = Start-Process -FilePath $edge -ArgumentList $edgeArgs -Wait -PassThru -NoNewWindow
    if ($proc.ExitCode -ne 0) {
        throw "Edge 退出码 $($proc.ExitCode)"
    }

    $deadline = (Get-Date).AddSeconds(60)
    $lastSize = -1
    while ((Get-Date) -lt $deadline) {
        if (Test-Path -LiteralPath $outAbs) {
            $size = (Get-Item -LiteralPath $outAbs).Length
            # 连续两次取到同一大小才算写完，避免读到半个 PNG。
            if ($size -gt 0 -and $size -eq $lastSize) { break }
            $lastSize = $size
        }
        Start-Sleep -Milliseconds 250
    }

    if (-not (Test-Path -LiteralPath $outAbs)) {
        throw "Edge 没有生成截图：$outAbs"
    }
    $bytes = (Get-Item -LiteralPath $outAbs).Length
    $kb = [math]::Round($bytes / 1KB, 1)
    if ($bytes -lt $minBytes) {
        throw "截图只有 $kb KB（<$([math]::Round($minBytes / 1KB)) KB），多半是白屏：$outAbs"
    }

    Write-Host "saved $outAbs $kb KB"
} catch {
    Write-Error ("预览截图失败：" + $_.Exception.Message)
    exit 1
} finally {
    foreach ($temp in @($previewPath, $statePath)) {
        if (Test-Path -LiteralPath $temp) {
            Remove-Item -LiteralPath $temp -Force -ErrorAction SilentlyContinue
        }
    }
    if (Test-Path -LiteralPath $profileDir) {
        Remove-Item -LiteralPath $profileDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

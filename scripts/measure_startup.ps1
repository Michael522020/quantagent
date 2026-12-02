# 量化智投终端 —— 启动耗时测量脚本
# 用法：在项目根目录执行  powershell -ExecutionPolicy Bypass -File scripts\measure_startup.ps1
# 输出：主窗口出现耗时（原生窗口）+ 内存收敛耗时（近似前端渲染完成）

$ErrorActionPreference = 'Stop'

$exe = Join-Path $PSScriptRoot '..\src-tauri\target\release\quantagent-desktop.exe'
if (-not (Test-Path $exe)) {
    Write-Host "找不到 release 可执行文件：$exe" -ForegroundColor Red
    Write-Host "请先执行 npx tauri build" -ForegroundColor Yellow
    exit 1
}

function Measure-Launch {
    param([string]$Label)

    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p  = Start-Process -FilePath $exe -PassThru

    # 阶段一：原生主窗口句柄出现（Tauri 窗口已创建）
    $handleMs = $null
    while ($sw.ElapsedMilliseconds -lt 30000) {
        if ($p.HasExited) { break }
        $p.Refresh()
        if ($p.MainWindowHandle -ne [IntPtr]::Zero) { $handleMs = $sw.ElapsedMilliseconds; break }
        Start-Sleep -Milliseconds 20
    }

    # 阶段二：内存连续两次采样不变 = 加载收敛（近似 WebView2 渲染 + 后端数据就绪）
    $last = 0; $stable = $null; $peak = 0
    while ($sw.ElapsedMilliseconds -lt 30000) {
        if ($p.HasExited) { break }
        try {
            $p.Refresh()
            $mem = $p.WorkingSet64
            if ($mem -gt $peak) { $peak = $mem }
            if ($mem -eq $last -and $sw.ElapsedMilliseconds -gt 500) {
                if (-not $stable) { $stable = $sw.ElapsedMilliseconds }
            } else { $stable = $null }
            $last = $mem
        } catch { break }
        Start-Sleep -Milliseconds 25
    }

    [pscustomobject]@{
        轮次      = $Label
        主窗口ms  = $handleMs
        收敛ms    = $stable
        峰值内存MB = [math]::Round($peak / 1MB, 1)
    }

    if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
    Start-Sleep -Seconds 2
}

Write-Host "=== 量化智投终端 启动耗时测量 ===" -ForegroundColor Cyan
Write-Host "可执行文件：$exe"
Write-Host ""

$rows = @()
$rows += Measure-Launch '第1次(冷)'
$rows += Measure-Launch '第2次'
$rows += Measure-Launch '第3次'

$rows | Format-Table -AutoSize | Out-String -Width 120 | Write-Host

Write-Host "说明：" -ForegroundColor Yellow
Write-Host "  主窗口ms = 原生窗口创建完成（不含 WebView2 内容渲染）"
Write-Host "  收敛ms   = 进程内存连续采样稳定，近似界面完全可交互（受磁盘缓存/首次初始化影响）"
Write-Host "  目测法：双击 exe 到图表表格全部显示，用秒表掐时，结果最贴近真实体验"

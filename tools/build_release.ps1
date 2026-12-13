# build_release.ps1 —— 出 release 版 desktop.exe，并**证明它比最后一次提交新**。
#
# # 为什么需要这个脚本
#
# 2026-12-12 / 12-13 连续两次给维护者交付时，跑的都是**过期的**
# `target\release\desktop.exe`：
#
#   第一次  维护者测「闪退」和「场景名框」→ 实际上那些修复只在 debug 里
#   第二次  代理和 lead 都在跑旧 release 做性能对比 → 结论全部作废
#
# 教训：**"我改好了" 与 "你手上的 exe 里有这个改动" 是两件事。**
# 这个脚本把第二件事变成可验证的输出。
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File tools/build_release.ps1
#   powershell -ExecutionPolicy Bypass -File tools/build_release.ps1 -NoBuild   # 只检查
#
# 退出码：0 = 二进制比 HEAD 新；1 = 编译失败或二进制过期。

param(
    [switch]$NoBuild
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
Set-Location $repo

$exe = Join-Path $repo 'target\release\desktop.exe'

# 1) 编译前先关掉可能占着 exe 的残留进程（否则 cargo 会报「拒绝访问」）
$stale = Get-Process -Name desktop -ErrorAction SilentlyContinue
if ($stale) {
    Write-Host "[build_release] 结束残留 desktop 进程 $($stale.Id -join ', ')" -ForegroundColor Yellow
    $stale | Stop-Process -Force
    Start-Sleep -Milliseconds 300
}

# 2) 编译
if (-not $NoBuild) {
    Write-Host '[build_release] cargo build --release -p desktop' -ForegroundColor Cyan
    $env:GA_SAVE_DIR = 'D:\ga'
    cargo build --release -p desktop
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[build_release] 编译失败（exit $LASTEXITCODE）" -ForegroundColor Red
        exit 1
    }
}

if (-not (Test-Path $exe)) {
    Write-Host "[build_release] 找不到 $exe" -ForegroundColor Red
    exit 1
}

# 3) **核心检查**：exe 的修改时间必须晚于 HEAD 提交时间。
#
# 这里比的是「工作区最后一次改动」，不是 HEAD —— 因为有未提交改动时，
# 二进制同样应该比改动新。两者取较晚的一个。
$exeTime = (Get-Item $exe).LastWriteTime

$headTime = git log -1 --format=%cI | ForEach-Object { [DateTimeOffset]::Parse($_) }
# 工作区里最新的改动时间（只看被跟踪的文件）
$dirtyFiles = git diff --name-only HEAD
$worktreeTime = $null
if ($dirtyFiles) {
    foreach ($f in $dirtyFiles) {
        if (Test-Path $f) {
            $t = (Get-Item $f).LastWriteTime
            if (-not $worktreeTime -or $t -gt $worktreeTime) { $worktreeTime = $t }
        }
    }
}

$headLocal = $headTime.LocalDateTime
$newest = $headLocal
if ($worktreeTime -and $worktreeTime -gt $newest) { $newest = $worktreeTime }

Write-Host ''
Write-Host ("  exe   : {0:yyyy-MM-dd HH:mm:ss}" -f $exeTime)
Write-Host ("  HEAD  : {0:yyyy-MM-dd HH:mm:ss}  {1}" -f $headLocal, (git log -1 --format='%h %s'))
if ($worktreeTime) {
    Write-Host ("  工作区: {0:yyyy-MM-dd HH:mm:ss}  （{1} 个文件有未提交改动）" -f $worktreeTime, (@($dirtyFiles).Count))
}

if ($exeTime -ge $newest) {
    Write-Host '  ✅ 二进制比最后一次改动新 —— 可以交付' -ForegroundColor Green
    exit 0
} else {
    Write-Host '  ❌ 二进制**过期**！你改的东西不在这个 exe 里。' -ForegroundColor Red
    Write-Host '     请重跑：powershell -ExecutionPolicy Bypass -File tools/build_release.ps1' -ForegroundColor Red
    exit 1
}

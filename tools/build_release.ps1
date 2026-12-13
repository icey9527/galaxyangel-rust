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

# 3) **核心检查**：exe 必须比「影响二进制的最后一次改动」新。
#
# ❗ 只比 HEAD 提交时间是错的：提交一条纯测试/文档的改动也会让 HEAD 变新，
# 于是脚本永远报「过期」，真过期时反而会被当成噪音忽略 —— 那正好毁掉它存在的意义。
#
# 所以只统计**真的会改变二进制**的路径：
#   apps/*/src/**      （桌面端 binary 的源码；测试不算）
#   crates/*/src/**    （被它依赖的库）
#   Cargo.toml/lock    （依赖与 profile）
$binPaths = @(':(glob)apps/*/src/**', ':(glob)crates/*/src/**', 'Cargo.toml', 'Cargo.lock')

$exeTime = (Get-Item $exe).LastWriteTime

# 3a) 这些路径上最后一次**提交**的时间
$lastCommitTs = git log -1 --format=%ct -- $binPaths
$codeCommitTime = if ($lastCommitTs) {
    [DateTimeOffset]::FromUnixTimeSeconds([int64]$lastCommitTs).LocalDateTime
} else { [datetime]::MinValue }
$lastCommitDesc = git log -1 --format='%h %s' -- $binPaths

# 3b) 这些路径上**未提交**改动的最新 mtime（有脏文件时二进制同样该比它新）
$dirtyFiles = @(git diff --name-only HEAD -- $binPaths)
$worktreeTime = $null
foreach ($f in $dirtyFiles) {
    if (Test-Path $f) {
        $t = (Get-Item $f).LastWriteTime
        if (-not $worktreeTime -or $t -gt $worktreeTime) { $worktreeTime = $t }
    }
}

$newest = $codeCommitTime
if ($worktreeTime -and $worktreeTime -gt $newest) { $newest = $worktreeTime }

Write-Host ''
Write-Host ("  exe        : {0:yyyy-MM-dd HH:mm:ss}" -f $exeTime)
Write-Host ("  代码提交   : {0:yyyy-MM-dd HH:mm:ss}  {1}" -f $codeCommitTime, $lastCommitDesc)
if ($worktreeTime) {
    Write-Host ("  未提交改动 : {0:yyyy-MM-dd HH:mm:ss}  （{1} 个影响二进制的文件）" -f $worktreeTime, $dirtyFiles.Count)
}

if ($exeTime -ge $newest) {
    Write-Host '  ✅ 二进制比最后一次改动新 —— 可以交付' -ForegroundColor Green
    exit 0
} else {
    Write-Host '  ❌ 二进制**过期**！你改的东西不在这个 exe 里。' -ForegroundColor Red
    Write-Host '     请重跑：powershell -ExecutionPolicy Bypass -File tools/build_release.ps1' -ForegroundColor Red
    exit 1
}

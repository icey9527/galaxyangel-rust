# Health check for the two headless MCP services.
# NOTE: keep this file ASCII-only. Windows PowerShell 5.1 reads .ps1 as ANSI
# unless the file carries a UTF-8 BOM, which garbles CJK strings.
$ErrorActionPreference = 'Continue'

Write-Host ""
Write-Host "IDA (13337):" -NoNewline
try {
    $body = '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'
    $r = Invoke-RestMethod -Uri 'http://127.0.0.1:13337/mcp' -Method Post `
        -Body $body -ContentType 'application/json' `
        -Headers @{ Accept = 'application/json, text/event-stream' } -TimeoutSec 10
    Write-Host ("  OK  - {0} tools" -f $r.result.tools.Count) -ForegroundColor Green
} catch {
    Write-Host "  not ready (may still be starting, retry in 10s)" -ForegroundColor Yellow
}

Write-Host "Ghidra (8089):" -NoNewline
try {
    $r = Invoke-RestMethod -Uri 'http://127.0.0.1:8089/check_connection' -TimeoutSec 10
    Write-Host ("  OK  - {0} v{1}  program: {2}" -f $r.server_kind, $r.version, $r.program) -ForegroundColor Green
} catch {
    Write-Host "  not ready (Ghidra first start takes ~30s)" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "Open IDA sessions (if any):" -ForegroundColor Cyan
try {
    $body = '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"idb_list","arguments":{}}}'
    $r = Invoke-RestMethod -Uri 'http://127.0.0.1:13337/mcp' -Method Post `
        -Body $body -ContentType 'application/json' `
        -Headers @{ Accept = 'application/json, text/event-stream' } -TimeoutSec 15
    $txt = $r.result.content[0].text
    if ($txt) { Write-Host $txt } else { Write-Host "  (none)" }
} catch {
    Write-Host "  (cannot query, service may not be ready)" -ForegroundColor Yellow
}
Write-Host ""

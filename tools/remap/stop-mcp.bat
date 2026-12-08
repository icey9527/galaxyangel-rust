@echo off
REM Stop both headless MCP services.
echo.
echo Stopping headless RE services ...
echo.

taskkill /FI "WINDOWTITLE eq IDA-MCP :13337*" /T /F >nul 2>&1
taskkill /FI "WINDOWTITLE eq Ghidra-MCP :8089*" /T /F >nul 2>&1

REM Fallback: kill by image name (only our Python 3.11 build)
for /f "tokens=2 delims=," %%p in ('tasklist /FI "IMAGENAME eq idalib-mcp.exe" /FO CSV /NH 2^>nul') do (
    taskkill /PID %%~p /T /F >nul 2>&1
)

echo Stopped.
echo.
echo Note: any open .i64 sessions are released; re-open them after restarting.
echo.
pause

@echo off
REM ===========================================================================
REM  Galaxy Angel - headless RE tool services launcher
REM
REM  These are STANDALONE long-running processes, independent of any agent
REM  session: disconnecting the agent does not stop them, and stopping them
REM  loses no data (everything lives in .i64 / ghidra_proj).
REM
REM  Usage: double-click. Then minimise the window - do not close it.
REM ===========================================================================
setlocal EnableDelayedExpansion
cd /d "%~dp0..\.."

echo.
echo ============================================================
echo   Galaxy Angel - headless RE services
echo ============================================================
echo.

REM ---------- prerequisites ----------
if not exist "D:\idapro91\idalib.dll" (
    echo [ERROR] D:\idapro91\idalib.dll not found
    echo         Make sure IDA Pro 9.1 is installed at D:\idapro91
    pause & exit /b 1
)
if not exist "F:\python311\python.exe" (
    echo [ERROR] F:\python311\python.exe not found
    echo         Python 3.11 is required - 3.14 crashes idalib with an access violation
    pause & exit /b 1
)

REM ---------- environment ----------
set "IDADIR=D:\idapro91"
set "JAVA_HOME=C:\Program Files\Microsoft\jdk-25.0.2.10-hotspot"
set "PATH=F:\python311;F:\python311\Scripts;%PATH%"
set "PYTHONIOENCODING=utf-8"

REM ---------- 1. IDA ----------
echo [1/2] IDA idalib MCP  -^>  127.0.0.1:13337
start "IDA-MCP :13337" /min "F:\python311\Scripts\idalib-mcp.exe" --host 127.0.0.1 --port 13337 --max-workers 0 --verbose
timeout /t 4 /nobreak >nul

REM ---------- 2. Ghidra ----------
set "GHIDRA_JAR=D:\ghidra_12.2_PUBLIC\Extensions\GhidraMCP\lib\GhidraMCP-7.1.0.jar"
if not exist "%GHIDRA_JAR%" (
    echo [2/2] Ghidra skipped ^(extension not installed^)
    goto :health
)

echo [2/2] Ghidra MCP        -^>  127.0.0.1:8089
set "CPFILE=target\ghidra_mcp\cp.txt"

if not exist "%CPFILE%" (
    echo     generating classpath cache ...
    powershell -NoProfile -Command "$j = (Get-ChildItem D:\ghidra_12.2_PUBLIC\Ghidra -Recurse -Filter *.jar ^| ForEach-Object FullName) -join ';'; New-Item -ItemType Directory -Force -Path 'target\ghidra_mcp' ^| Out-Null; Set-Content -Path 'target\ghidra_mcp\cp.txt' -Value $j -NoNewline -Encoding ascii"
)

set /p GHIDRA_CP=<%CPFILE%
start "Ghidra-MCP :8089" /min "%JAVA_HOME%\bin\java.exe" -cp "%GHIDRA_JAR%;%GHIDRA_CP%" com.xebyte.headless.GhidraMCPHeadlessServer --port 8089 --bind 127.0.0.1 --project "%~dp0..\..\target\ghidra_proj" --program "IksSnd.dll"
timeout /t 12 /nobreak >nul

:health
echo.
echo ------------------------------------------------------------
echo   Health check
echo ------------------------------------------------------------
powershell -NoProfile -ExecutionPolicy Bypass -File "tools\remap\check-mcp.ps1"

echo.
echo ============================================================
echo   Services started. Minimise this window - do NOT close it.
echo   To stop: run tools\remap\stop-mcp.bat
echo ============================================================
echo.
pause

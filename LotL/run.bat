@echo off
rem Starts the world server. Leave this window open while you play.
rem With arguments, they replace the defaults: run.bat --seats 2100 --mature
setlocal
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 goto norust

echo Building the server. The first build takes a minute or two.
cargo build --release --bin server
if errorlevel 1 goto failed

echo.
echo Server starting: 1,050 seats, a newly generated realm, the content folder as it is now.
echo Play with play.bat. Server numbers: http://localhost:7777
echo Close this window to stop the server.
echo.
if "%~1"=="" (
    target\release\server.exe --seats 1050 --mature
) else (
    target\release\server.exe %*
)
pause
exit /b 0

:norust
echo Rust is not installed. Install it from https://rustup.rs then run this again.
pause
exit /b 1

:failed
echo The build failed. The messages above say why.
pause
exit /b 1

@echo off
rem Starts the world server. Leave this window open while you play.
rem With arguments, they replace the defaults: run.bat --seats 100 --mature
setlocal
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 goto norust

echo Building the server. The first build takes a minute or two.
cargo build --release --bin server
if errorlevel 1 goto failed

echo.
echo Server starting: US North East 1 (150 residents, room for 450 in all), plus the other worlds listed in worlds.cfg.
echo Play with play.bat. Server numbers: http://localhost:7777
echo Close this window to stop the server.
echo.
if "%~1"=="" (
    target\release\server.exe --seats 150 --mature --free-gold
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

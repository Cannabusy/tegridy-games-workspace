@echo off
rem Connects 250 bot players to the server on this PC. Start the server first. Close this window to stop the bots.
setlocal
cd /d "%~dp0"
title Load test
if exist "%~dp0bin\game-bots.exe" (
  "%~dp0bin\game-bots.exe" 250 127.0.0.1:7777 0 spread
  goto end
)
where cargo >nul 2>nul
if errorlevel 1 goto norust
echo Building the bots. The first build takes several minutes, later ones are quick.
cargo build --release -p game-bots
if errorlevel 1 goto failed
"%~dp0target\release\game-bots.exe" 250 127.0.0.1:7777 0 spread
:end
pause
exit /b 0

:norust
echo Rust is not installed. Install it from https://rustup.rs then run this again.
pause
exit /b 1

:failed
echo.
echo The build failed. The messages above say why.
echo If they say the Rust version is too old, double-click "Update Rust.bat" and try again.
pause
exit /b 1

@echo off
rem Opens the game client. Start the server first (Start server.bat), then make an account and your character.
setlocal
cd /d "%~dp0"
if exist "%~dp0bin\game-client.exe" (
  start "" /D "%~dp0" "%~dp0bin\game-client.exe" 
  goto end
)
where cargo >nul 2>nul
if errorlevel 1 goto norust
echo Building the game. The first build takes several minutes, later ones are quick.
cargo build --release --workspace
if errorlevel 1 goto failed
start "" /D "%~dp0" "%~dp0target\release\game-client.exe" 
:end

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

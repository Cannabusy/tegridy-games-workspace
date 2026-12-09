@echo off
rem Starts the world server in this window. Type stop (then Enter) to save everyone and shut down.
rem If the server ever stops on an error it saves everyone and this window starts it again by itself.
setlocal
cd /d "%~dp0"
title World server
set RESTARTS=0
if exist "%~dp0bin\game-server.exe" (
  set "EXE=%~dp0bin\game-server.exe"
  goto run
)
where cargo >nul 2>nul
if errorlevel 1 goto norust
echo Building the server. The first build takes several minutes, later ones are quick.
cargo build --release -p game-server
if errorlevel 1 goto failed
set "EXE=%~dp0target\release\game-server.exe"

:run
"%EXE%"
if not %errorlevel%==3 goto end
set /a RESTARTS+=1
if %RESTARTS% geq 5 goto toomany
echo.
echo The server stopped on an error. Everyone was saved. Starting it again in 5 seconds (restart %RESTARTS% of 5)...
timeout /t 5 /nobreak >nul
goto run

:toomany
echo.
echo The server stopped on an error 5 times, so it was not started again.
echo The newest file in server-data\logs says what went wrong.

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

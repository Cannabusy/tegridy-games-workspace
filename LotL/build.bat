@echo off
rem Builds the standalone game client into the dist folder.
setlocal
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 goto norust

echo Building the client...
cargo build --release --bin livingworld
if errorlevel 1 goto failed

if not exist dist mkdir dist
copy /y target\release\livingworld.exe dist\LivingWorld.exe >nul
rem The client reads the same content folder the server does: copy it beside the exe, whole.
if exist dist\content rmdir /s /q dist\content
xcopy /e /i /y /q content dist\content >nul
if errorlevel 1 goto failed

echo.
echo Done: the dist folder. LivingWorld.exe and its content folder go together.
echo It connects to the server address built into it: 127.0.0.1:7777 unless LOTL_SERVER was set
echo to host:port before building, e.g.  set LOTL_SERVER=203.0.113.5:7777  then build.bat
echo After changing content in the editor: restart the server, then run this again.
if "%~1"=="nopause" exit /b 0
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

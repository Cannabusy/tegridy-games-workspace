@echo off
rem Opens the game client, building it first so it always matches the server and the content.
rem Start run.bat for a local server.
cd /d "%~dp0"
call build.bat nopause
if exist dist\LivingWorld.exe start "" dist\LivingWorld.exe

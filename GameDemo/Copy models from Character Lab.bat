@echo off
rem Copies the Synty characters, animations, weapons and goblin looks the game needs from
rem your Character Lab folder into assets\synty. Drag the Character Lab folder onto this file
rem (or double-click it and paste the folder path). Run it again after importing new packs.
setlocal
cd /d "%~dp0"
set SRC=%~1
if "%SRC%"=="" set /p SRC=Character Lab folder (drag it into this window, then press Enter): 
set SRC=%SRC:"=%
if "%SRC%"=="" goto nosrc
if exist "%~dp0bin\game-assets.exe" (
  "%~dp0bin\game-assets.exe" "%SRC%" "%~dp0."
  goto done
)
where cargo >nul 2>nul
if errorlevel 1 goto norust
cargo run --release -p game-assets -- "%SRC%" "%~dp0."
:done
if errorlevel 1 goto failed
echo.
echo Done. The game now uses the models in assets\synty.
pause
exit /b 0

:nosrc
echo No folder given.
pause
exit /b 1

:norust
echo Rust is not installed. Install it from https://rustup.rs then run this again.
pause
exit /b 1

:failed
echo.
echo Copying failed. The message above says why.
pause
exit /b 1

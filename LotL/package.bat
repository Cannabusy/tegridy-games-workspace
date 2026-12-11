@echo off
rem Builds the Windows package from source: release\LotL\ (server, game and editor
rem .exe files, content, web and the "1 Start server / 2 Play / 3 Editor" launchers) and
rem release\LotL-windows.zip, the same folder zipped, ready to send to someone.
rem The .exe files and the zip are build output and are not kept in Git: run this whenever
rem you need them. The launchers it copies live in packaging\windows\.
setlocal
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 goto norust

echo Building the server, the game and the editor. The first build takes a few minutes.
cargo build --release --bin server --bin lotl --bin lotl-editor
if errorlevel 1 goto failed

set OUT=release\LotL
if exist "%OUT%" rmdir /s /q "%OUT%"
if exist release\LotL-windows.zip del /q release\LotL-windows.zip
mkdir "%OUT%"
copy /y target\release\server.exe "%OUT%\server.exe" >nul || goto failed
copy /y target\release\lotl.exe "%OUT%\LotL.exe" >nul || goto failed
copy /y target\release\lotl-editor.exe "%OUT%\LotL-editor.exe" >nul || goto failed
xcopy /e /i /y /q content "%OUT%\content" >nul || goto failed
xcopy /e /i /y /q web "%OUT%\web" >nul || goto failed
copy /y worlds.cfg "%OUT%\worlds.cfg" >nul || goto failed
copy /y "packaging\windows\*.*" "%OUT%\" >nul || goto failed

echo Zipping...
powershell -NoProfile -Command "Compress-Archive -Path 'release\LotL' -DestinationPath 'release\LotL-windows.zip' -Force"
if errorlevel 1 goto failed

echo.
echo Done:
echo   release\LotL\              the game, ready to run: "1 Start server.bat", then "2 Play.bat"
echo   release\LotL-windows.zip   the same folder zipped, to send to someone
echo It plays on the content folder as it is now. After editing content, run this again.
if "%~1"=="nopause" exit /b 0
pause
exit /b 0

:norust
echo Rust is not installed. Install it from https://rustup.rs then run this again.
pause
exit /b 1

:failed
echo The package failed. The messages above say why.
pause
exit /b 1

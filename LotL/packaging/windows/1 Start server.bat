@echo off
rem Starts the world server. Leave this window open while you play.
rem With arguments, they replace the defaults: "1 Start server.bat" --seats 2100 --mature
cd /d "%~dp0"
echo Server starting: 1,050 seats, a newly generated realm.
echo Play with "2 Play.bat". Server numbers: http://localhost:7777
echo Close this window to stop the server.
echo.
if "%~1"=="" (
    server.exe --seats 1050 --mature
) else (
    server.exe %*
)
pause

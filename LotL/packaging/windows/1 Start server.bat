@echo off
rem Starts the world server. Leave this window open while you play.
rem With arguments, they replace the defaults: "1 Start server.bat" --seats 100 --mature
cd /d "%~dp0"
echo Server starting: US North East 1 (150 residents, room for 450 in all), plus the other worlds listed in worlds.cfg.
echo Play with "2 Play.bat". Server numbers: http://localhost:7777
echo Close this window to stop the server.
echo.
if "%~1"=="" (
    server.exe --seats 150 --mature --free-gold
) else (
    server.exe %*
)
pause

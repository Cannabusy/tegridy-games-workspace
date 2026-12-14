@echo off
rem Opens the dev client: sign in with an admin account (admins.txt on the server) and change
rem the running world live: knobs, boosts, projectiles, enemies, realms, dungeons, players.
rem Its Item viewer button (sign-in screen or Items page) needs no server.
rem Type the server in its sign-in box (127.0.0.1:7777 for run.bat, play.tegridy.games:7777
rem for the test server). It remembers the server and account for next time.
setlocal
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 goto norust

echo Building the dev client. The first build takes a minute or two.
rem The game client is built too: the Items page uses it to draw every icon.
cargo build --release --bin lotl-dev --bin lotl
if errorlevel 1 goto failed
start "" target\release\lotl-dev.exe --content content %*
exit /b 0

:norust
echo Rust is not installed. Install it from https://rustup.rs then run this again.
pause
exit /b 1

:failed
echo The build failed. The messages above say why.
pause
exit /b 1

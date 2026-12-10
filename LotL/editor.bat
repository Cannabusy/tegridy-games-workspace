@echo off
rem Opens the editor on the content folder. It is its own program: it needs no server, and
rem nothing it does reaches a running one. Save in it, then restart run.bat to play the result.
setlocal
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 goto norust

echo Building the editor. The first build takes a minute or two.
cargo build --release --bin livingworld-editor
if errorlevel 1 goto failed
start "" target\release\livingworld-editor.exe --content content %*
exit /b 0

:norust
echo Rust is not installed. Install it from https://rustup.rs then run this again.
pause
exit /b 1

:failed
echo The build failed. The messages above say why.
pause
exit /b 1

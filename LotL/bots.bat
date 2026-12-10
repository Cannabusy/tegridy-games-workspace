@echo off
rem Load test: bot players against a running server. Example: bots.bat --count 500
setlocal
cd /d "%~dp0"
cargo run --release --bin bots -- --count 200 --seconds 60 %*
pause

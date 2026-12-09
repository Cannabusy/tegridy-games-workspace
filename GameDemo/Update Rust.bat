@echo off
rem Updates Rust to the latest stable version (Bevy 0.20 needs 1.97.1 or newer).
where rustup >nul 2>nul
if errorlevel 1 (
  echo Rust is not installed. Install it from https://rustup.rs
  pause
  exit /b 1
)
rustup update stable
pause

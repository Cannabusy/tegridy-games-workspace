@echo off
rem Builds drop-calc.html (see README.md). Pass --test to also run the checks.
python "%~dp0build.py" %*
if errorlevel 1 pause

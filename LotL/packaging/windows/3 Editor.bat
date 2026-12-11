@echo off
rem Opens the editor on the content folder. Save in it, then restart "1 Start server.bat".
cd /d "%~dp0"
start "" LotL-editor.exe --content content %*

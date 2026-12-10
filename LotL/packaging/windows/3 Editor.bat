@echo off
rem Opens the editor on the content folder. Save in it, then restart "1 Start server.bat".
cd /d "%~dp0"
start "" LivingWorld-editor.exe --content content %*

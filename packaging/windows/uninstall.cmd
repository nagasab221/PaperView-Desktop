@echo off
rem Double-click to remove PaperView (your settings and library stay).
copy /y "%~dp0uninstall.ps1" "%TEMP%\paperview-uninstall.ps1" >nul
powershell -NoProfile -ExecutionPolicy Bypass -File "%TEMP%\paperview-uninstall.ps1"
del "%TEMP%\paperview-uninstall.ps1"
pause

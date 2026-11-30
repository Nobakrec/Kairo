@echo off
rem Makes Kairo's backup update-signing key, once; see make-backup-key.ps1.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0make-backup-key.ps1"
pause

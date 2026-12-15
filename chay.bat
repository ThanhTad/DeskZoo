@echo off
cd /d "%~dp0"
start "" deskzoo.exe --daemon
start "" deskzoo-ui.exe

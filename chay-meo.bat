@echo off
cd /d "%~dp0"
start "" deskzoo.exe --daemon --species "%~dp0pets.json"

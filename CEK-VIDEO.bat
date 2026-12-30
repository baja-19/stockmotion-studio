@echo off
cd /d "%~dp0"
if not exist bin\StockMotion.exe (echo bin\StockMotion.exe tidak ada. Jalankan BUILD-WINDOWS.bat. & pause & exit /b)
rem Seret satu file video ke atas berkas ini.
if "%~1"=="" (echo Seret file video ke atas CEK-VIDEO.bat. & pause & exit /b)
powershell -NoProfile -ExecutionPolicy Bypass -File ambil-ffmpeg.ps1 || (echo Gagal mengunduh FFmpeg. Periksa internet. & pause & exit /b)
bin\StockMotion.exe cli --cek "%~f1" > hasil-cek.txt 2>&1
type hasil-cek.txt
pause

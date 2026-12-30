@echo off
cd /d "%~dp0"
if not exist bin\StockMotion.exe (echo bin\StockMotion.exe tidak ada. Jalankan BUILD-WINDOWS.bat. & pause & exit /b)
powershell -NoProfile -ExecutionPolicy Bypass -File ambil-ffmpeg.ps1 || (echo Gagal mengunduh FFmpeg. Periksa internet. & pause & exit /b)
echo Menjalankan 3 kasus uji. Bisa lama, jangan tutup jendela ini.
bin\StockMotion.exe cli --baseline --out hasil-baseline %* > baseline-log.txt 2>&1
type baseline-log.txt
pause

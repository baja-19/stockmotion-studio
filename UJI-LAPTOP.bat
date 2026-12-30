@echo off
cd /d "%~dp0"
if not exist bin\StockMotion.exe (echo bin\StockMotion.exe tidak ada. & pause & exit /b)
powershell -NoProfile -ExecutionPolicy Bypass -File ambil-ffmpeg.ps1 || (echo Gagal mengunduh FFmpeg. Periksa internet. & pause & exit /b)
echo Menguji laptop, beberapa menit. Jangan tutup jendela ini.
bin\StockMotion.exe cli --uji-laptop --out hasil-uji > uji-log.txt 2>&1
type uji-log.txt
echo.
echo Kirim file hasil-uji\hasil-uji.txt
pause

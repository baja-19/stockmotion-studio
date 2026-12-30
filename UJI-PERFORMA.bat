@echo off
cd /d "%~dp0"
if not exist bin\StockMotion.exe (echo Jalankan BUILD-WINDOWS.bat dulu. & pause & exit /b)
rem Jalankan pertama kali untuk menyimpan acuan, lalu setiap kali ada versi baru.
bin\StockMotion.exe cli --ukur performa-acuan.json > performa-hasil.txt 2>&1
type performa-hasil.txt
pause

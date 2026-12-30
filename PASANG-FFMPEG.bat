@echo off
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File ambil-ffmpeg.ps1 || (echo Gagal mengunduh FFmpeg. Periksa internet. & pause & exit /b)
echo FFmpeg terpasang di folder bin. & pause

@echo off
cd /d "%~dp0"
where cargo >nul 2>nul || (echo Pasang Rust dulu dari https://rustup.rs lalu buka ulang file ini. & pause & exit /b)
powershell -NoProfile -ExecutionPolicy Bypass -File ambil-ffmpeg.ps1 || (pause & exit /b)
cd src-tauri
cargo build --release || (echo. & echo Build gagal. Salin pesan error di atas. & pause & exit /b)
cd ..
copy /y src-tauri\target\release\stockmotion.exe bin\StockMotion.exe >nul
echo Selesai. Aplikasi ada di bin\StockMotion.exe
start "" bin\StockMotion.exe

@echo off
cd /d "%~dp0"
where cargo >nul 2>nul || (echo Pasang Rust dulu dari https://rustup.rs & pause & exit /b)
powershell -NoProfile -ExecutionPolicy Bypass -File ambil-ffmpeg.ps1 || (pause & exit /b)
cargo install tauri-cli --version "^2" --locked || (pause & exit /b)
cd src-tauri
cargo tauri build --config tauri.installer.conf.json || (echo Build installer gagal. Salin pesan error di atas. & pause & exit /b)
echo Installer ada di src-tauri\target\release\bundle\nsis
start "" target\release\bundle\nsis
pause

# StockMotion Studio 0.10.1 (menuju 1.0)

## Jalankan di Windows 10/11
1. Ekstrak ZIP ke folder baru. Data lama di `%APPDATA%\id.stockmotion.studio` tetap dipakai.
2. Bila punya `bin\ffmpeg.exe` dan `bin\ffprobe.exe` dari versi lama, salin ke folder `bin`. Bila tidak, diunduh otomatis (perlu internet).
3. Klik dua kali **`JALANKAN.bat`**. Chrome atau Edge harus terpasang.
4. Kode animasi harus berdiri sendiri: berkas dari internet (CDN) diblokir dan render dihentikan.

Unduh ZIP dari halaman **Releases** di GitHub. `bin\StockMotion.exe` dibuat di runner GitHub (Windows)
dan tidak ditandatangani, jadi Windows SmartScreen bisa memberi peringatan. Peluncur dan jendela awal artefak CI v0.9.8 sudah diuji awal di laptop, tetapi checklist W-01 (render GUI, jeda/lanjut, UJI-LAPTOP, dan 20 render) belum lengkap. Jangan menyebutnya **lancar di Windows** sebelum checklist itu selesai.
Untuk membuat sendiri dari kode sumber, clone repo lalu jalankan `BUILD-WINDOWS.bat` atau `BUILD-INSTALLER.bat` (tidak ada di ZIP).
Perubahan tiap versi ada di `CHANGELOG.md`.

## Uji di laptop, lalu kirim hasilnya
1. **`UJI-LAPTOP.bat`** (beberapa menit), kirim `hasil-uji\hasil-uji.txt`. Menguji K-01, K-04, K-05, waktu per tahap, dan AMD vs CPU.
2. `UJI-BASELINE.bat` (durasi penuh, lama), kirim `hasil-baseline\baseline.md`. Untuk K-02 dan K-03.
3. Buka aplikasinya sekali, render satu video, tutup. Bila gagal: foto pesannya, atau Alat > Log error > Salin.

K-05 hanya menghapus lalu memulihkan file kecil yang dibuat uji itu sendiri.

## Status
PRD yang berlaku sekarang: **`docs/PRD-Windows.md`** (harus lancar di Windows dulu).
Daftar fitur dan status lengkap ada di `PRD-UPGRADE.md`.

Laporan uji laptop 30 Des 2026 (commit `9d5af80`): build native dan tes otomatis lulus, 60 detik 4K60 selesai,
uji AMD, cadangan CPU, dan Recycle Bin lulus. Jendela aplikasi asli belum diuji dengan tangan.
Perbaikan estimasi video pendek sesudahnya baru diuji di Linux.

## Tes lokal Windows 11 untuk StockMotion Studio 0.9.3 (31 Desember 2026)

- cargo test --release --locked: 39/39 lulus.
- cargo build --release --locked: lulus; executable 0.9.3 berhasil dibuat.
- node tes/render.test.js: 8/8 lulus pada executable 0.9.3, termasuk kegagalan GPU simulasi di 50% dan pilihan CPU tanpa menghapus potongan yang telah selesai.
- node tes/params.test.js: parameter dan varian lulus; node tes/kontras.test.js: lulus.
- Tes UI browser belum dijalankan karena Playwright tidak tersedia. Tidak ada dependensi baru yang dipasang.
- Jendela aplikasi asli belum diuji manual. ZIP v0.9.3 sudah diterbitkan di GitHub Releases, tetapi belum diekstrak dan dijalankan manual di laptop.
## Publikasi v0.9.3 (31 Desember 2026)
- Status GitHub: Latest. Workflow Rilis run #4 berhasil pada commit 3b2992f.
- ZIP Windows x64 dan berkas SHA-256 tersedia di https://github.com/baja-19/stockmotion-studio/releases/tag/v0.9.3.
- Arsip ZIP belum diekstrak dan dijalankan secara manual di laptop; pemeriksaan itu masih perlu dilakukan.
## Angka di Linux 2 core tanpa GPU (encoder CPU)
| Kasus | Estimasi | Nyata | Tebakan di 10% | RAM puncak | Ukuran | Syarat Adobe |
|---|---|---|---|---|---|---|
| Gelombang 10 dtk, 1080p30 | 13 dtk | 13 dtk | 13 dtk | 2,9 GB | 1,7 MB | Lulus |
| Tahun Baru 60 dtk, 1080p60 | 336 dtk | 359 dtk | 347 dtk | 3,3 GB | 144 MB | Lulus |
| Tahun Baru 60 dtk, 4K60 | 1211 dtk | 1285 dtk | 1252 dtk | 4,5 GB | 369 MB | Lulus |

Dua baris 60 detik diukur sebelum perbaikan estimasi video pendek; rumus untuk video panjang di progres 10% tidak berubah.
RAM adalah jumlah semua proses (memori bersama terhitung berulang). Video belum saya tonton penuh.

## Cek satu file
Seret video ke `CEK-VIDEO.bat`. Lulus pemeriksaan bukan jaminan diterima. Tetap tonton videonya.

## Tes (Linux)
`cargo test` (37), `node tes/ui.test.js` (18, antarmuka asli dengan backend tiruan),
`node tes/render.test.js` (6), `tes/params.test.js`, `tes/kontras.test.js`: semua lulus.

## Mengubah editor
    cd editor && npm install && npm run build

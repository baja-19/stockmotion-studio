# StockMotion Studio 0.9.1 (PRD v8, menuju 1.0)

## Jalankan di Windows 10/11
1. Ekstrak ZIP ke folder baru. Data lama di `%APPDATA%\id.stockmotion.studio` tetap dipakai.
2. Bila punya `bin\ffmpeg.exe` dan `bin\ffprobe.exe` dari versi lama, salin ke folder `bin`. Bila tidak, diunduh otomatis (perlu internet).
3. Klik dua kali **`JALANKAN.bat`**. Chrome atau Edge harus terpasang.

`bin\StockMotion.exe` dibuat dari Linux (target GNU) dan **belum saya uji di Windows**. Tidak ditandatangani,
jadi Windows mungkin memberi peringatan. Bila tidak terbuka, pakai `BUILD-WINDOWS.bat` (perlu Rust dan Visual Studio C++ Build Tools).

## Uji di laptop, lalu kirim hasilnya
1. **`UJI-LAPTOP.bat`** (beberapa menit), kirim `hasil-uji\hasil-uji.txt`. Menguji K-01, K-04, K-05, waktu per tahap, dan AMD vs CPU.
2. `UJI-BASELINE.bat` (durasi penuh, lama), kirim `hasil-baseline\baseline.md`. Untuk K-02 dan K-03.
3. Buka aplikasinya sekali, render satu video, tutup. Bila gagal: foto pesannya, atau Alat > Log error > Salin.

K-05 hanya menghapus lalu memulihkan file kecil yang dibuat uji itu sendiri.

## Status PRD v8
| Item | Status | Catatan |
|---|---|---|
| K-01 build Windows berjalan | Belum | Exe berhasil dibuat, belum pernah dijalankan di Windows. |
| K-02 koreksi estimasi | Diukur di Linux | `baseline.md` mencatat tebakan di 10% dan 50% progres. Angka laptop belum ada. |
| K-03 4K60 60 detik | Diukur di Linux | Angka laptop belum ada. |
| K-04 encoder AMD + cadangan CPU | Cadangan lulus di Linux (kegagalan buatan) | AMD asli belum diuji. Tombol Estimasi sekarang juga pindah ke CPU bila GPU gagal. |
| K-05 Recycle Bin | Lulus di Trash Linux | Windows belum diuji. |
| U-01 pemeriksaan sistem | Selesai | Ditambah tombol perbaikan; muncul sendiri bila FFmpeg atau browser tidak ada. |
| P-01 waktu per tahap | Alat ukur siap | Angka laptop belum ada. |
| K-06 sampai K-09, U-02 sampai U-05, P-02 sampai P-05, F-01 sampai F-05 | Belum dikerjakan | P-02 sudah diukur oleh `UJI-LAPTOP.bat` bila GPU jalan. |

Perbaikan lain: "Buka folder" di Windows untuk jalur yang berspasi (belum diuji di Windows).

## Cek satu file
Seret video ke `CEK-VIDEO.bat`. Lulus pemeriksaan bukan jaminan diterima. Tetap tonton videonya.

## Tes (Linux)
`cargo test` (36), `node tes/ui.test.js` (18, antarmuka asli dengan backend tiruan),
`node tes/render.test.js` (6), `tes/params.test.js`, `tes/kontras.test.js`: semua lulus.

## Mengubah editor
    cd editor && npm install && npm run build

# Catatan perubahan

## Belum dirilis

### Perubahan
- Workflow `windows-validation.yml` menjalankan tes W-P0, Playwright Edge, ZIP, dan WebView2 pada setiap pull request menuju `main` (menunggu eksekusi CI pertama).
- `BACA-DULU.md` menunjuk `docs/PRD-Windows.md` sebagai prioritas kerja; rencana lama di `PRD-UPGRADE.md` tetap dipertahankan dan ditunda.
- `crypto.getRandomValues` dan `crypto.randomUUID` kini ikut seed, sehingga render bisa diulang (W-04).
- Unduhan FFmpeg menampilkan kemajuan, dicoba ulang 3 kali, dan disimpan di `%LOCALAPPDATA%\StockMotion` agar versi baru tidak mengunduh ulang (W-02).
- Runtime mendeteksi kegagalan pemuatan sumber eksternal, melaporkan URL CDN di pratinjau, dan menolak render sebelum frame dibuat (W-03).
- Pratinjau dan rencana render memberi peringatan sebelum render bila memakai Web Worker atau elemen video/audio yang jamnya tidak dikendalikan (W-05).

### Hasil uji (laptop Windows 11, 2 inti, GPU AMD)
- W-02: `node tes/ffmpeg-download.test.js` lulus 4/4 di Windows PowerShell 5.1; koneksi diputus pada server uji, tiga percobaan gagal dibersihkan, eksekusi berikutnya pulih, folder aplikasi baru memakai cache, dan checksum salah ditolak.
- Unduhan nyata FFmpeg/FFprobe b6.1.1 dari GitHub lulus checksum; total gzip 59.1 MB. Kedua executable berhasil diekstrak dan menampilkan versi 6.1.1.
- `cargo build --release --locked` dan `cargo test --release --locked` berhasil di Windows; unit test Rust 44/44 lulus.
- `node tes/render.test.js` lulus 15/15 di Windows; mencakup W-03 (CDN ditolak dan URL dilaporkan, tanpa MP4 akhir), W-04 (seed sama identik, seed berbeda menghasilkan hasil berbeda), serta W-05 (video/audio dan Web Worker muncul di peringatan rencana sebelum render), selain uji jeda/lanjut, pemulihan worker, GPU/CPU, dan disk.
- W-01 otomatis di laptop lulus untuk K-01 (1080p30, 10 detik, 156 detik), render 4K60 10 detik (engine 202,8 detik; wall-clock 230,56 detik termasuk startup), perbandingan AMD/CPU, fallback CPU, dan Recycle Bin. Laporan anonim dan daftar uji manual yang tersisa ada di `hasil-uji/`.
- Pengukuran W-08 pada adegan 1080p30 8 detik: h264_amf 78 detik/7,1 MB/SSIM 0,9951; libx264 95 detik/3,0 MB/SSIM 0,9955. AMD sekitar 17,9% lebih cepat dengan penurunan SSIM 0,0004; baru terbukti pada adegan dan laptop ini.
- W-16 lulus lokal di Windows: ZIP paket diperiksa SHA-256, diekstrak ke folder dengan spasi, FFmpeg dari skrip dalam ZIP berjalan, dan `StockMotion.exe cli` merender `contoh/gelombang.html` menjadi 640×360, 10 frame.
- W-17 lulus lokal di Windows: aplikasi dari folder hasil ekstraksi membuka jendela `StockMotion Studio 0.9.7`, memiliki child control `WRY_WEBVIEW`, memulai proses browser dan renderer WebView2, lalu menutup normal.
- Tes pratinjau W-03 dan W-05 ditambahkan ke `tes/ui.test.js`; belum dijalankan lokal karena Playwright tidak tersedia dan tidak dipasang.

### Belum diuji
- Internet yang benar-benar putus di tengah unduhan (W-02 diuji dengan server lokal yang memutus koneksi).
- Tes Playwright W-03/W-05 dan workflow W-16/W-17 pada runner GitHub Windows; tes UI lokal belum bisa dijalankan tanpa Playwright.
- Uji pemakaian manual pemilik (W-01): jalankan `JALANKAN.bat`, render, jeda, tutup, buka, dan lanjut dari jendela aplikasi.

## 0.9.7 (31 Desember 2026)

### Perubahan
- Sisa waktu render dikoreksi hanya dari potongan yang sudah tuntas, sehingga tidak lagi melonjak turun atau naik di tengah potongan (F-01).
- Perbaikan keamanan: tiny_http 0.12.2 (penyisipan header dan penyelundupan permintaan) dan rusqlite 0.41 (SQLite bawaan).
- Alur rilis memeriksa lisensi dan kerentanan dependensi (Q-01) serta kunci atau token yang ter-commit (Q-02).
- Notebook uji kelayakan Google Colab di folder `colab/` (C-00).

### Hasil uji (Linux, 2 inti, tanpa GPU, encoder CPU)
- cargo test 44/44, tes render 11/11, tes antarmuka 25/25, parameter dan kontras lulus.
- Perkiraan waktu, klip 10 dan 60 detik (1080p30, 1080p60, 4K60): di progres 10% selisih maksimal 14%. Di awal maksimal 11%, kecuali satu pengukuran klip 60 detik 1080p30 yang meleset 19%; kalibrasi yang sama diulang 10 kali meleset sekitar 6-8%.
- Di progres 25% dan 75% selisih masih bisa sampai 19%.

### Belum diuji
- Windows dan laptop uji (T-01), termasuk perkiraan waktu dengan encoder AMD.
- Notebook Colab belum dijalankan di Colab.

## 0.9.6 (31 Desember 2026)

### Perubahan
- Perkiraan sisa waktu lebih dekat ke waktu nyata, dan dikoreksi dari laju render sebelum potongan pertama selesai (F-01).
- Preset Adobe dengan ProRes 422 HQ di atas perkiraan 3,9 GB memberi peringatan sebelum render, dengan pilihan batal (F-09).
- Unduhan FFmpeg diperiksa SHA-256; yang tidak cocok ditolak (F-04).
- ZIP rilis tidak lagi berisi skrip build (F-07).
- Pilihan "Bukan video loop" untuk klip cerita (F-08).
- Versi Playwright dikunci dan tes antarmuka ikut alur rilis (F-05).

### Hasil uji (Linux, 2 inti, tanpa GPU, encoder CPU)
- cargo test 44/44, tes render 11/11, tes antarmuka 25/25, parameter dan kontras lulus.
- Perkiraan waktu pada klip 10 detik (1080p30, 1080p60, 4K60): selisih awal 1-10% dan di progres 10% 1-8%. Sebelumnya 29-54%.

### Belum diuji
- Windows dan laptop uji (T-01). Angka perkiraan waktu belum diukur di sana, dan koreksinya dicocokkan untuk encoder CPU, bukan AMD.
- Klip 60 detik untuk perkiraan waktu.

## 0.9.5 (31 Desember 2026)

### Perubahan
- Ruang disk dicek lagi saat Lanjut, saat pindah ke CPU, dan sebelum Gabung, termasuk drive folder kerja. Sebelumnya hanya sekali, saat render pertama, dan hanya drive folder hasil (F-03).
- Mengganti folder hasil tidak lagi membuang potongan yang sudah jadi. Bila disk penuh: tekan "Ganti folder", render berlanjut dari potongan itu.

### Hasil uji (Linux, 2 inti, tanpa GPU)
- cargo test 40/40, tes render 11/11 (3 tes disk), tes antarmuka 23/23, parameter dan kontras lulus.
- Ruang disk kurang disimulasikan dengan angka buatan, bukan disk yang benar-benar penuh.

### Belum diuji
- Windows dan laptop uji: berkas rilis ini belum dijalankan di sana, termasuk tampilan R1-R3 dari 0.9.4.
- Folder kerja dan folder hasil di dua drive yang berbeda.

## 0.9.4 (31 Desember 2026)

### Perubahan
- Render sekali klik: tombol Estimasi dan Ctrl+E dihapus. Ukuran dan kebutuhan disk tidak lagi ditampilkan sebelum render; disk tetap dicek sebelum frame pertama.
- Sisa waktu tampil selama render: perkiraan awal, lalu rentang dan jam selesai setelah potongan pertama.
- Tiap tahap punya indikator bergerak. Tombol Render berubah menjadi "Menambahkan…", persen tampil di judul jendela, taskbar, dan ringkasan antrean, dan job yang dijeda menampilkan persennya.
- Peringatan render berurutan dan tanpa GPU pindah ke kartu job. Batas 3,9 GB Adobe dinilai dari file hasil.
- Workflow rilis ganda dihapus.

### Perlu diketahui
- Perkiraan awal hanya memakai 12 frame sampel, tanpa uji pendek yang dulu dilakukan tombol Estimasi, sehingga bisa lebih meleset sampai potongan pertama selesai. Belum diukur di Windows.

### Hasil uji (Linux, 2 inti, tanpa GPU)
- cargo test 39/39, tes render 8/8, tes antarmuka 23/23 (termasuk 5 tes baru), parameter dan kontras lulus.
- Aplikasi asli versi Linux dibuka di layar virtual: satu video 10 detik dirender, judul jendela menampilkan persen, hasilnya lulus pemeriksaan.

### Belum diuji
- Windows dan laptop uji: berkas rilis ini belum dijalankan di sana. PRD mensyaratkan render nyata di laptop.
- Progres di taskbar Windows.
- Jeda, tutup, lanjut lewat jendela aplikasi asli.

## 0.9.3 (31 Desember 2026)

### Perubahan
- F-02: bila encoder GPU gagal di tengah render, potongan yang sudah selesai dipertahankan. Job menunggu persetujuan pengguna untuk mencoba GPU lagi, melanjutkan dengan CPU, atau membatalkan.
- Versi aplikasi, judul jendela, dan judul halaman disamakan menjadi StockMotion Studio 0.9.3.

### Hasil uji di laptop Windows 11 (31 Desember 2026)
- cargo test --release --locked: 39/39 lulus.
- node tes/render.test.js: 8/8 lulus pada binary 0.9.3. Mencakup render acuan, jeda-lanjut tanpa frame hilang/ganda, pemulihan worker, fallback CPU, kegagalan GPU simulasi pada 50%, dan pemeriksaan satu video.
- node tes/params.test.js: pemeriksaan parameter dan varian lulus.
- node tes/kontras.test.js: lulus.
- Tes render memakai FFmpeg dan FFprobe yang telah tersedia di laptop; tidak ada perangkat lunak baru yang dipasang.

### Belum diuji
- tes/ui.test.js belum dijalankan karena modul Playwright tidak tersedia; tidak dipasang tanpa izin.
- Jendela aplikasi asli belum diuji manual (buka, render, jeda, tutup, lanjut).
- Kegagalan encoder GPU fisik belum diuji; kegagalan pada 50% menggunakan simulasi pengujian.
- ZIP hasil GitHub Actions belum diekstrak dan dijalankan di laptop.
- Lolos pemeriksaan teknis tidak menjamin video diterima Adobe Stock.

## 0.9.2 (30 Desember 2026)

### Perubahan
- Tebakan sisa waktu untuk video pendek tidak lagi terlalu optimistis di awal render (M-01, sebagian).
- Versi, judul jendela, dan judul halaman sama: StockMotion Studio 0.9.2 (M-09, M-10, M-08).
- Rilis Windows dibuat otomatis di GitHub, lengkap dengan berkas SHA-256.

### Hasil uji
- Linux 2 inti tanpa GPU: selisih tebakan di progres 10% untuk klip 10 detik turun dari 62% ke 1-2%.
- Alur rilis menjalankan cargo test, tes render, parameter, dan kontras di runner Windows. Rilis hanya terbit bila semuanya lulus.

### Belum diuji
- Berkas rilis ini di laptop mana pun.
- Jendela aplikasi asli: buka, render, jeda, tutup, lanjut.
- Estimasi 4K60 di laptop uji (selisih 23% di 0.9.1) belum diperbaiki.
- Tes antarmuka tidak dijalankan di alur rilis.

## 0.9.1 (30 Desember 2026)
- Uji laptop (UJI-LAPTOP.bat), tombol perbaikan di Pemeriksaan sistem, perbaikan tombol Buka folder di Windows.
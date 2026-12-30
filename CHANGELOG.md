# Catatan perubahan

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
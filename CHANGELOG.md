# Catatan perubahan

## 0.9.3 (belum dirilis)

### Perubahan
- Bila encoder GPU gagal di tengah render, potongan yang sudah jadi tidak lagi terhapus. Job menunggu pilihan: coba GPU lagi, pakai CPU, atau batal (M-02).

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
- Uji laptop (`UJI-LAPTOP.bat`), tombol perbaikan di Pemeriksaan sistem, perbaikan tombol Buka folder di Windows.

# Catatan perubahan

## 0.10.5
- Mesin Linux, perbaikan 8K 144 FPS yang jatuh ke CPU (0,3 fps di T4): NVENC diuji pada laju asli; bila ditolak, encode pada 120/60 FPS lalu waktunya dikembalikan tanpa encode ulang. HEVC 8K memakai tier high. **Belum diuji di T4.**
- Bila encoder GPU tetap gagal, gambar tetap di GPU dan sebabnya ditampilkan.
- Kalibrasi lebih singkat saat memakai 1 worker.

## 0.10.4
- Colab: batch sampai 7680x4320 dan 144 FPS. Di atas 4096 dipakai H.265; di luar batas Adobe Stock dipakai preset bebas. Keduanya dicatat di layar. **Belum diuji di T4.**
- Colab T4 (2 inti): tidak lagi mencoba 2 job serentak.
- Mesin Linux: pemeriksaan hasil membaca video di GPU bila ada. Pengaruhnya pada kecepatan belum diukur.

## 0.10.3
- Mesin Linux (Colab): dengan NVENC, canvas diubah ke NV12 di GPU dan dikirim mentah tanpa JPEG. Bila gagal, otomatis kembali ke JPEG. T4, 10 motion 4K60 10 detik (laporan pemilik, dari biner percobaan dengan JavaScript yang sama; sisi Rust ditulis ulang): 1647 dtk menjadi 833 dtk. Biner rilis ini belum diukur di T4.
- Notebook: tampilan progres lebih rapi, diperbarui tiap 3 detik, kode sel disembunyikan, tabel rincian per video di akhir. Pemakaian mesin di akhir kini rata-rata selama render.
- Aplikasi Windows tidak memakai jalur NV12.
- K-00, K-01: `colab/Ukur_Kinerja.ipynb` dan `colab/ukur.py` mengukur waktu tiap tahap per frame 4K60 dan dukungan WebCodecs. **Belum dijalankan di T4, jadi belum ada angka kecepatan.** Diuji di kontainer Linux tanpa GPU.
- Bersih-bersih: mode percobaan `SM_GPU_DECODE` dihapus (terukur tidak lebih cepat di T4).

## 0.10.2 (2 Januari 2027)

- Percobaan (mesin Linux): `SM_GPU_DECODE=1` membaca JPEG di GPU (mjpeg_cuvid). Notebook mengujinya dulu dan hanya memakainya bila lebih cepat dan gambarnya sama. Belum diuji di GPU sungguhan.
- Aplikasi Windows tidak berubah.

## 0.10.1 (2 Januari 2027)

Render Massal v2 di Colab. **Kecepatan di T4 belum diukur. Aplikasi Windows tidak berubah.**

- Mesin Linux: konversi warna tanpa `accurate_rnd` bila ukuran tidak berubah. Diukur di kontainer 2 inti, 120 frame 4K:
  CPU FFmpeg 15,5 detik menjadi 3,6 detik, SSIM 0,998 terhadap hasil lama.
- `colab/Render_Massal_v2.ipynb`: jumlah job otomatis (paling banyak sejumlah inti), fps dan pemakaian CPU/GPU/RAM tampil saat render.

## 0.10.0 (1 Januari 2027)

Tahap 1 dari `docs/PRD-Colab-Massal.md` (CB-01 sampai CB-06). **Belum diuji di laptop, dan kecepatannya dengan GPU di Colab belum diukur.**

- Mesin render Linux tanpa Tauri (`--no-default-features --features cli`), dirilis sebagai `stockmotion-linux-x64` dengan SHA-256.
- `cli --json` (satu objek per baris) dan `--thread` (batas thread encoder). Keluaran tanpa `--json` tidak berubah.
- `SM_BROWSER_ARGS` menambah flag Chrome, dipakai Colab untuk menggambar dengan GPU. Diabaikan pada mode CPU.
- Mesin render Linux: batas worker mengikuti jumlah inti. Aplikasi Windows tetap 6 (mode maksimal) dan 8 (manual).
- Notebook Colab mengunduh rilis, memeriksa checksum, dan mengukur render dengan GPU. Tidak perlu kompilasi.
- Belum ada: form unggah, antrean massal, gambar loading, dan lanjut setelah sesi putus (CB-07 sampai CB-10).

## 0.9.9 (1 Januari 2027)

Bagian awal PRD multi-backend. **Colab belum tersedia** Kode sumber lulus tes di laptop Windows pemilik (45 tes Rust, tes render, tes antarmuka).

- Opsi GPU dimatikan = CPU saja, untuk menggambar frame dan encoding (MBR-P0-005).
- Antrean dan CLI merender lewat kontrak `RenderBackend` dengan adapter lokal (MBR-P0-002).
- Belum ada: Google OAuth, MCP client, runtime Colab, transfer proyek, CLI Linux tanpa Tauri.

## 0.9.8 (1 Januari 2027)

Rilis ini mengerjakan W-P0 di `docs/PRD-Windows.md`, kecuali uji di laptop (W-01). **Rilis ini belum diuji di laptop.**

### Perubahan
- Kode yang memuat berkas dari internet (CDN, Google Fonts, fetch) tidak lagi selesai diam-diam: alamatnya disebut di pratinjau dan render dihentikan (W-03).
- Web Worker, video, dan audio diperingatkan di pratinjau, dan ditanyakan dulu sebelum masuk antrean (W-05).
- `crypto.getRandomValues` dan `crypto.randomUUID` ikut seed, sehingga render bisa diulang (W-04).
- Unduhan FFmpeg menampilkan kemajuan, dicoba ulang 3 kali, dan disimpan di `%LOCALAPPDATA%\StockMotion` agar versi baru tidak mengunduh ulang (W-02).
- ZIP rilis divalidasi di runner Windows (W-16): checksum, ekstraksi folder berspasi, FFmpeg/FFprobe dari paket, serta render contoh yang diverifikasi dengan ffprobe.
- Jendela asli dari ZIP dibuka di runner Windows (W-17): antarmuka, pratinjau, dan pemeriksaan sistem harus termuat, lalu aplikasi ditutup.

### Hasil uji (Linux, 2 inti, tanpa GPU, encoder CPU)
- cargo test 44/44, tes render 22/22, tes antarmuka 30/30, parameter dan kontras lulus.
- Hasil uji di runner GitHub Windows ada di bagian bawah catatan rilis. Di sana juga diuji unduhan FFmpeg yang diputus di tengah (server lokal).

### Uji laptop pada v0.9.7, bukan rilis ini
Dicatat oleh sesi ChatGPT di `hasil-uji/`, tidak saya verifikasi: semua uji otomatis lulus di Athlon 3050U (K-01, K-04, K-05, 4K60 10 detik lewat baris perintah). Uji lewat jendela aplikasi belum dilakukan.

### Uji awal di laptop pada artefak CI 0.9.8, bukan rilis ini
Dicatat oleh sesi ChatGPT, tidak saya verifikasi: checksum cocok, `JALANKAN.bat` mengunduh FFmpeg dan jendela `StockMotion Studio 0.9.8` terbuka. Render lewat jendela, jeda, tutup, dan lanjut belum diuji.

### Belum diuji atau belum ditangani
- Laptop pemilik (W-01) dengan rilis ini: jendela, render, jeda, tutup, lanjut.
- Internet asli yang putus di tengah unduhan FFmpeg.
- Gambar bergerak (GIF, APNG, WebP) di elemen `<img>` belum diperiksa dan belum diperingatkan.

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
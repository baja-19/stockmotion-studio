# Catatan masalah W-01 — 31 Desember 2026

## Lingkungan uji

- Windows 11 Home Single Language.
- AMD Athlon Silver 3050U with Radeon Graphics, 2 inti.
- RAM terdeteksi 10,6 GB.
- Browser terdeteksi: Microsoft Edge.
- FFmpeg 6.1.1; unduhan dan checksum diverifikasi dalam direktori uji sementara.

## Hasil yang dapat direproduksi

- K-01: render 1080p30 selama 10 detik, 300 frame, lulus dalam 156,0 detik. Encoder yang dipilih: AMD h264_amf.
- Perbandingan adegan 1080p30 selama 8 detik:
  - CPU libx264: 95,0 detik; ukuran 3,0 MB; SSIM 0,9955.
  - GPU h264_amf: 78,0 detik; ukuran 7,1 MB; SSIM 0,9951.
  - GPU sekitar 17,9% lebih cepat; selisih SSIM 0,0004 (di bawah batas usulan 0,005).
- K-04b: fallback dari GPU ke CPU saat kegagalan GPU yang disimulasikan lulus.
- K-05: berkas tes masuk Recycle Bin dan berhasil dipulihkan.
- Render 4K60 10 detik dari CLI: engine 202,8 detik; wall-clock dari proses Node 230,56 detik termasuk startup; H.264 AMD h264_amf; 3840×2160, 600 frame, 50,9 MB. FFprobe memastikan durasi dan jumlah frame tepat.
- Semua kasus otomatis di hasil-uji.txt berstatus LULUS.

## Catatan masalah

Tidak ada kegagalan pada kasus otomatis yang dijalankan. Pengujian berikut belum dilakukan secara manual melalui jendela aplikasi dan tetap menjadi syarat W-01:

1. Menjalankan JALANKAN.bat dari ZIP rilis resmi yang akan dipakai pemilik.
2. Render templat Gelombang 1080p dan render 4K60 10 detik dari jendela aplikasi.
3. Mengukur respons tombol Jeda/Batal saat render.
4. Menutup aplikasi saat render, membuka lagi, lalu melanjutkan render dari antarmuka dan memeriksa sambungan video.
5. Menilai apakah laptop tetap nyaman saat browser dan aplikasi lain digunakan.
6. Mengukur RAM puncak dan melakukan 20 render berturut-turut.

Uji ZIP W-16 dan smoke test jendela W-17 sudah dilakukan terpisah terhadap paket lokal hasil ekstraksi, bukan ZIP rilis GitHub. Tidak ada nama host, nama akun, atau identitas perangkat yang dicatat dalam laporan ini.

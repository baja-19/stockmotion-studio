# Catatan W-01 — artefak CI Windows v0.9.8

Tanggal uji: 1 Januari 2027
Commit kode: d1c38d874fe17671f8b7755ac05ed172189de9a3
Workflow CI: https://github.com/baja-19/stockmotion-studio/actions/runs/53079992543

Paket yang diuji adalah artefak Windows dari GitHub Actions yang diekstrak ke folder terpisah. Ini bukan ZIP dari GitHub Releases dan bukan rilis resmi. SHA-256 arsip cocok dengan digest artefak CI.

## Lingkungan
- Windows 11 Home Single Language.
- AMD Athlon Silver 3050U with Radeon Graphics, 2 inti.
- RAM terdeteksi 10,6 GB; ruang disk kosong 66,0 GB saat uji.
- Microsoft Edge dan FFmpeg 6.1.1.
- Nama host, akun, dan identitas perangkat tidak dicatat.

## Peluncuran
- JALANKAN.bat membuka StockMotion Studio 0.9.8.
- Jendela native memiliki handle, judul sesuai, dan Responding=True.
- Proses browser WebView2 dan renderer terdeteksi.
- Aplikasi ditutup secara normal lalu dibuka ulang melalui JALANKAN.bat; jendela kembali tampil dan merespons.
- Sampel working set proses saat idle sekitar 34,7 MB; ini bukan pengukuran RAM puncak.

## Suite CLI laptop
Perintah inti yang dipanggil oleh UJI-LAPTOP.bat dijalankan langsung dari folder paket:
`StockMotion.exe cli --uji-laptop --out hasil-uji`

Semua kasus di suite ini lulus:
- K-01: Gelombang 1080p30, 10 detik, 300 frame; 69,2 detik; AMD h264_amf.
- P-02: pembanding CPU libx264, 1920x1080, 240 frame; 93,5 detik; 3,0 MB; SSIM 0,9955.
- K-04a: AMD h264_amf, 1920x1080, 240 frame; 59,1 detik; 7,1 MB; SSIM 0,9951.
- K-04b: kegagalan GPU simulasi dialihkan ke CPU; 115,0 detik; lulus.
- K-05: file kecil yang dibuat uji masuk Recycle Bin dan berhasil dipulihkan.
- Akhir laporan: “Selesai: semua lulus”.

Perbandingan satu adegan CPU/GPU: GPU sekitar 36,8% lebih cepat; selisih SSIM 0,0004, di bawah batas 0,005. Ini hanya satu adegan dan bukan jaminan untuk semua proyek.

Laporan mentah suite tersimpan di hasil-uji-v0.9.8.txt.

## Belum dilakukan — W-01 masih Sebagian
- Wrapper UJI-LAPTOP.bat tidak dijalankan sebagai sesi batch interaktif; yang dieksekusi langsung adalah perintah CLI yang dipanggilnya.
- Render video dari jendela GUI.
- Menguji tombol Jeda/Batal, menutup saat render, membuka lagi, lalu melanjutkan pekerjaan tersimpan melalui GUI.
- Render 4K60 dari GUI pada artefak ini.
- 20 render berturut-turut dari GUI.
- Pengukuran RAM puncak selama render (target PRD < 2,5 GB).
- Penilaian kenyamanan laptop oleh pemilik.
- Uji daftar pemilik pada ZIP dari rilis resmi yang sama.

Antrean/pekerjaan lama yang tersimpan tidak diubah. Tidak ada kegagalan suite otomatis yang tercatat. Status keseluruhan tidak boleh disebut “lancar di Windows” sampai pemeriksaan manual W-01 tersebut selesai.

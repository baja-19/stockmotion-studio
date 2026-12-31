# PRD StockMotion Studio: harus lancar di Windows

Tanggal: 31 Desember 2026. Dasar: rilis v0.9.7, commit \`e011c77\`.

Dokumen ini mengatur urutan kerja berikutnya. Bila berbeda dengan \`PRD-UPGRADE.md\` (termasuk bagian 15, yang menaruh A1-A4 di 0.9.8), dokumen ini yang berlaku: **kelancaran di Windows didahulukan, fitur baru menyusul.**

## 0. Prompt untuk AI
\`\`\`text
Repo: https://github.com/baja-19/stockmotion-studio
LANGKAH 0, sebelum mengubah apa pun:
- git pull dan git fetch --tags. Baca SEMUA rilis dari yang tertua sampai terbaru
  (gh api --paginate repos/baja-19/stockmotion-studio/releases).
- Baca CLAUDE.md, BACA-DULU.md, CHANGELOG.md, PRD-UPGRADE.md, dan berkas ini.
- Cocokkan item di berkas ini dengan kode (Sudah / Sebagian / Belum + bukti),
  laporkan ke pemilik, lalu tunggu persetujuan.
- Simpan berkas ini sebagai docs/PRD-Windows.md dan catat di PRD-UPGRADE.md bahwa
  ini prioritas sekarang. Jangan hapus PRD lama.

Aturan kerja:
- Jangan menulis ulang dari nol. Satu commit per item, lengkap dengan tesnya.
- Kerjakan W-P0 dulu, lalu W-P1, lalu W-P2. Jangan menambah fitur di luar berkas ini.
- Minta izin sebelum memasang perangkat lunak, membuat kunci tanda tangan, membeli
  sertifikat, atau menghapus data pengguna.
- "Lulus di Windows" hanya boleh ditulis bila benar-benar dijalankan di Windows.
  Bedakan: Linux, runner GitHub Windows, dan laptop pemilik.
- AI lain bisa bekerja di repo ini. Fetch lagi sebelum push dan sebelum rilis.
  Bila bentrok, berhenti dan tanyakan. Jangan force push.
- Nomor versi = lanjutan tag terbaru. Jangan menimpa rilis.

\`\`\`

## 1. Sasaran

Pemilik mengunduh ZIP, mengekstrak, klik dua kali, lalu bisa membuat video yang benar tanpa membuka terminal, tanpa memasang apa pun, dan tanpa aplikasi macet.

Laptop acuan: Athlon Silver 3050U (2 inti), grafis Radeon terpadu, RAM 10,6 GB, Windows 11.

### Arti "lancar" (angka bertanda \* adalah usulan, boleh diubah pemilik)

| Ukuran | Target |
| --- | --- |
| Pertama kali: dari ekstrak sampai jendela terbuka | Tanpa error. Kemajuan unduhan FFmpeg terlihat |
| Membuka aplikasi sesudahnya | Jendela siap dalam 5 detik\* |
| Selama render | Tombol Jeda dan Batal bereaksi dalam 1 detik\*; jendela tidak "Not Responding" |
| Ketahanan | 20 render berturut-turut\* tanpa macet, tanpa proses browser atau FFmpeg tertinggal |
| RAM puncak | Di bawah 2,5 GB |
| Perkiraan waktu | Selisih maksimal 15% di awal dan di 10% |
| Hasil salah tanpa peringatan | Nol pada kasus di W-03 sampai W-05 |

Baseline awal laptop sudah tercatat: Gelombang 1080p30 10 detik 156,0 detik engine; 4K60 10 detik 202,8 detik engine (230,56 detik wall-clock termasuk startup). Belum cukup banyak sampel untuk menetapkan target kecepatan resmi.

## 2. Keadaan sekarang

- v0.9.7 lulus tes di Linux dan di runner GitHub Windows (tanpa GPU).
- **Belum dinyatakan lulus di laptop pemilik (T-01).** Uji otomatis perangkat/render sudah dijalankan dan hasilnya dicatat; alur manual melalui jendela aplikasi masih menunggu pemilik.
- Tes antarmuka di runner memakai backend tiruan. Jendela aplikasi asli di Windows tidak diuji otomatis.
- Sudah ada, jangan dibuat ulang: render per potongan yang bisa dilanjutkan, cek disk, cadangan CPU saat GPU gagal, cegah laptop tidur, pemeriksaan sistem, SHA-256 FFmpeg (nilainya dicocokkan dengan berkas asli pada 31 Desember 2026), runtime C di dalam exe.

## 3. W-P0: wajib, sebelum apa pun

| ID | Pekerjaan | Kriteria lulus |
| --- | --- | --- |
| W-01 | **Uji di laptop (T-01).** Pemilik menjalankan rilis terbaru: \`JALANKAN.bat\`, \`UJI-LAPTOP.bat\`, lalu render, jeda, tutup, buka, lanjut lewat jendela | Berkas \`hasil-uji.txt\` dan catatan masalah masuk repo (tanpa nama perangkat). Semua GAGAL jadi item berprioritas P0 |
| W-02 | **Unduhan FFmpeg yang tahan banting.** \`ambil-ffmpeg.ps1\` mengunduh sekitar 59 MB tanpa coba ulang. Matikan bilah kemajuan bawaan PowerShell (\`$ProgressPreference\`, membuat unduhan lambat di PowerShell 5.1), tampilkan kemajuan sendiri, coba ulang 3 kali, dan simpan FFmpeg di \`%LOCALAPPDATA%\\StockMotion\` agar tidak diunduh lagi tiap ganti versi | Internet putus di tengah lalu dijalankan lagi: berhasil. Versi baru di folder baru tidak mengunduh ulang. Checksum tetap diperiksa |
| W-03 | **Kode yang memuat pustaka dari internet (CDN).** Sekarang jaringan diblokir diam-diam. Deteksi permintaan yang diblokir, tampilkan "Kode memuat berkas dari internet: \<alamat>" di pratinjau dan saat render, lalu hentikan render | Canvas yang memuat three.js dari CDN tidak lagi berstatus Selesai tanpa peringatan |
| W-04 | **Acak \`crypto\`.** \`crypto.getRandomValues\` dan \`randomUUID\` belum dikendalikan seed, sehingga dua render berbeda. Kendalikan di \`runtime.js\` | Dua render dari kode dan seed yang sama menghasilkan frame identik |
| W-05 | **Hal lain yang tidak bisa dikendalikan** (timer di Web Worker, video, audio): beri peringatan jelas sebelum render | Tiap kasus punya tes; tidak ada hasil salah tanpa peringatan |

Temuan W-03 dan W-04 didapat dengan menjalankan v0.9.7 di Linux. Ulangi di Windows.

## 4. W-P1: nyaman dipakai di Windows

| ID | Pekerjaan | Kriteria lulus |
| --- | --- | --- |
| W-06 | **Peluncur yang tidak membingungkan.** Deteksi dijalankan dari dalam ZIP, folder tanpa izin tulis, dan Edge atau WebView2 tidak ada. Pesan dalam bahasa Indonesia dengan langkah perbaikan | Tiap kasus menampilkan pesan, jendela tidak langsung tertutup |
| W-07 | **Path yang aneh.** Folder aplikasi, folder hasil, dan nama proyek dengan spasi, huruf non-Inggris, tanda \`&\` dan \`'\`, path panjang, serta folder OneDrive | Buka, render, dan lanjut berhasil di semua kasus |
| W-08 | **Encoder AMD.** Ukur \`h264_amf\` di laptop: waktu, ukuran, SSIM dibanding CPU | GPU hanya jadi bawaan bila lebih cepat dan SSIM tidak turun lebih dari 0,005\*. Bila gagal, pindah ke CPU dengan pemberitahuan |
| W-09 | **Mode hemat untuk 2 inti.** Ukur dulu (W-01). Render berjalan dengan prioritas proses di bawah normal agar laptop tetap bisa dipakai | Saat render 4K, mengetik dan pindah jendela tetap lancar (dinilai pemilik) |
| W-10 | **Rapikan layar awal.** Panel pemeriksaan sistem dan panduan awal tidak muncul bersamaan; tooltip tidak tertinggal setelah panel ditutup | Tes antarmuka |
| W-11 | **Keterangan hasil yang bisa dibaca.** Tampilkan ringkas: ukuran gambar, durasi, lama render, CPU atau GPU. Rincian teknis (ANGLE, milidetik) di balik tombol "Rincian" | Tes antarmuka |
| W-12 | **Pesan error yang membantu.** "xxx is not defined" akibat pustaka tidak termuat dijelaskan sebabnya | Contoh GSAP dari CDN menampilkan penjelasan jaringan diblokir |

## 5. W-P2: pemasangan dan pembaruan

| ID | Pekerjaan | Kriteria lulus |
| --- | --- | --- |
| W-13 | Pemberitahuan versi baru (U-01): tombol buka halaman unduhan, bisa dimatikan | Versi lama memberi tahu; luring tidak memunculkan error |
| W-14 | Installer Windows (konfigurasi \`tauri.installer.conf.json\` sudah ada): ikon Start Menu, pasang tanpa admin, uninstall tidak menghapus video | Pasang, render, uninstall di laptop. ZIP tetap tersedia |
| W-15 | Peringatan SmartScreen: dokumentasikan caranya. Tanda tangan kode butuh sertifikat, jadi hanya bila pemilik setuju biayanya | \`BACA-DULU.md\` menjelaskan dengan jujur |

## 6. Pemeriksaan otomatis di runner Windows (kerjakan bersama W-P0)

| ID | Pekerjaan | Kriteria lulus |
| --- | --- | --- |
| W-16 | Uji ZIP jadi: ekstrak ke folder berspasi, jalankan skrip FFmpeg, render \`contoh/\` lewat \`StockMotion.exe cli\` dari ZIP | Rilis gagal bila langkah ini gagal |
| W-17 | Uji asap jendela asli: buka \`StockMotion.exe\`, pastikan jendela dan antarmuka termuat, lalu tutup | Rilis gagal bila aplikasi tidak terbuka |

Runner tidak punya GPU AMD dan bukan laptop 2 inti. Lulus di runner tidak sama dengan lulus di laptop.

## 7. Ditunda sampai W-P0 dan W-P1 lulus di laptop

A1-A4, templat dan pustaka animasi (L), upscale (UP), versi Google Colab, dan fitur lain di \`PRD-UPGRADE.md\`. Setelah lulus, urutan disepakati lagi dengan pemilik.

## 8. Syarat rilis

Sebuah rilis boleh disebut **"lancar di Windows"** hanya bila:

1. Semua W-P0 lulus, dan tes runner (W-16, W-17) hijau.
2. Pemilik sudah menjalankan daftar uji di bawah pada berkas rilis itu.

Sebelum itu, catatan rilis menulis "belum diuji di laptop".

### Daftar uji pemilik (sekitar 30-60 menit, lamanya belum diukur)

1. Unduh ZIP, ekstrak ke folder baru, klik dua kali \`JALANKAN.bat\`.
2. Render templat Gelombang 10 detik 1080p. Putar hasilnya.
3. Render 4K60 10 detik. Selama berjalan, pakai browser dan lihat apakah laptop masih nyaman.
4. Jeda, tutup aplikasi, buka lagi, lanjutkan. Putar dan cari sambungan yang loncat.
5. Jalankan \`UJI-LAPTOP.bat\`, kirim \`hasil-uji\\hasil-uji.txt\`.
6. Catat apa pun yang terasa lambat, macet, atau membingungkan, dengan tangkapan layar.

## 9. Status verifikasi per 31 Desember 2026

| Item | Status | Bukti / batasan |
| --- | --- | --- |
| W-01 | Sebagian | Uji otomatis lokal lulus: K-01 1080p30, render 4K60 10 detik, pengukuran CPU/GPU, fallback CPU, dan Recycle Bin. Bukti anonim ada di `hasil-uji/`. Uji manual lewat `JALANKAN.bat`, tombol Jeda/Batal, tutup-buka, dan lanjut dari jendela masih menunggu pemilik. |
| W-02 | Lulus tes otomatis lokal | 4/4 tes Windows PowerShell 5.1; pemutusan koneksi disimulasikan oleh server lokal. FFmpeg/FFprobe asli b6.1.1 juga diunduh, checksum diverifikasi, dan executable dijalankan. Putusnya internet sungguhan belum diuji. |
| W-03 | Lulus pada jalur render CLI; pratinjau menunggu CI | Render Windows ditolak bila CDN gagal; URL muncul di pesan dan tidak ada MP4 akhir. Tes UI Playwright untuk pratinjau masuk `tes/ui.test.js`; workflow `windows-validation.yml` disiapkan untuk runner Windows, belum dijalankan. |
| W-04 | Lulus tes render Windows | Render 15/15 mencakup dua render dengan seed sama yang identik dan seed berbeda yang menghasilkan keluaran berbeda. |
| W-05 | Lulus pada rencana render CLI; pratinjau menunggu CI | Peringatan video/audio dan Web Worker muncul pada estimasi sebelum render. Tes UI Playwright masuk `tes/ui.test.js`; workflow `windows-validation.yml` disiapkan untuk runner Windows, belum dijalankan. |
| W-16 | Lulus lokal, runner CI menunggu PR | Paket ZIP lokal lolos checksum, ekstraksi ke path berspasi, pemasangan FFmpeg dari dalam ZIP, dan render contoh 640×360, 10 frame. Workflow `windows-validation.yml` akan membungkus dan menguji ZIP pada runner Windows; belum dijalankan. |
| W-17 | Lulus lokal, runner CI menunggu PR | Executable dari ZIP hasil ekstraksi membuka jendela `StockMotion Studio 0.9.7`, child control `WRY_WEBVIEW` ditemukan, proses browser dan renderer WebView2 terdeteksi, lalu aplikasi menutup normal. Workflow `windows-validation.yml` akan mengulang tes pada runner Windows; belum dijalankan. |
| W-08 | Pengukuran lokal selesai; keputusan bawaan belum diubah | h264_amf: 78,0 dtk, 7,1 MB, SSIM 0,9951. CPU libx264: 95,0 dtk, 3,0 MB, SSIM 0,9955. GPU 17,9% lebih cepat; selisih SSIM 0,0004. Hasil ukur mendukung GPU sebagai bawaan pada adegan/laptop ini; perubahan default menunggu urutan W-P0 dan keputusan rilis. |
| W-06, W-07, W-09 sampai W-15 | Belum dikerjakan | Menunggu penyelesaian W-P0 dan uji manual pemilik. |

### Catatan batas uji

Tes render Windows: 15/15. Unit test Rust release: 44/44. Build release Windows berhasil. Tes Playwright belum dijalankan lokal karena dependensinya tidak tersedia dan tidak dipasang. Tes W-16/W-17 di workflow GitHub Windows masih menunggu commit didorong dan pipeline berjalan.

Workflow `.github/workflows/windows-validation.yml` memvalidasi W-02 sampai W-05, UI Playwright, W-16, dan W-17 untuk setiap PR menuju `main`. Workflow baru disiapkan; status CI tetap menunggu PR pertama.

Runner Windows dan uji CLI tidak menggantikan daftar uji manual pemilik; aplikasi belum boleh disebut "lancar di Windows" sampai W-01 dan seluruh syarat rilis terpenuhi.

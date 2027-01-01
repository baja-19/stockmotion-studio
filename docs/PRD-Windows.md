# PRD StockMotion Studio: harus lancar di Windows

Tanggal: 31 Desember 2026. Dasar: rilis v0.9.7, commit `e011c77`.

Dokumen ini mengatur urutan kerja berikutnya. Bila berbeda dengan `PRD-UPGRADE.md`
(termasuk bagian 15, yang menaruh A1-A4 di 0.9.8), dokumen ini yang berlaku:
**kelancaran di Windows didahulukan, fitur baru menyusul.**

## 0. Prompt untuk AI

```text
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
```

## 1. Sasaran

Pemilik mengunduh ZIP, mengekstrak, klik dua kali, lalu bisa membuat video yang benar
tanpa membuka terminal, tanpa memasang apa pun, dan tanpa aplikasi macet.

Laptop acuan: Athlon Silver 3050U (2 inti), grafis Radeon terpadu, RAM 10,6 GB, Windows 11.

### Arti "lancar" (angka bertanda * adalah usulan, boleh diubah pemilik)

| Ukuran | Target |
|---|---|
| Pertama kali: dari ekstrak sampai jendela terbuka | Tanpa error. Kemajuan unduhan FFmpeg terlihat |
| Membuka aplikasi sesudahnya | Jendela siap dalam 5 detik* |
| Selama render | Tombol Jeda dan Batal bereaksi dalam 1 detik*; jendela tidak "Not Responding" |
| Ketahanan | 20 render berturut-turut* tanpa macet, tanpa proses browser atau FFmpeg tertinggal |
| RAM puncak | Di bawah 2,5 GB |
| Perkiraan waktu | Selisih maksimal 15% di awal dan di 10% |
| Hasil salah tanpa peringatan | Nol pada kasus di W-03 sampai W-05 |

Kecepatan render belum diberi target: angka di laptop untuk versi sekarang belum ada.
Ukur dulu (W-01), baru tetapkan.

## 2. Keadaan sekarang

- v0.9.7 lulus tes di Linux dan di runner GitHub Windows (tanpa GPU).
- **Belum pernah dinyatakan lulus di laptop pemilik (T-01).**
- Tes antarmuka di runner memakai backend tiruan. Jendela aplikasi asli di Windows
  tidak diuji otomatis.
- Sudah ada, jangan dibuat ulang: render per potongan yang bisa dilanjutkan, cek disk,
  cadangan CPU saat GPU gagal, cegah laptop tidur, pemeriksaan sistem, SHA-256 FFmpeg
  (nilainya dicocokkan dengan berkas asli pada 31 Desember 2026), runtime C di dalam exe.

## 3. W-P0: wajib, sebelum apa pun

| ID | Pekerjaan | Kriteria lulus |
|---|---|---|
| W-01 | **Uji di laptop (T-01).** Pemilik menjalankan rilis terbaru: `JALANKAN.bat`, `UJI-LAPTOP.bat`, lalu render, jeda, tutup, buka, lanjut lewat jendela | Berkas `hasil-uji.txt` dan catatan masalah masuk repo (tanpa nama perangkat). Semua GAGAL jadi item berprioritas P0 |
| W-02 | **Unduhan FFmpeg yang tahan banting.** `ambil-ffmpeg.ps1` mengunduh sekitar 59 MB tanpa coba ulang. Matikan bilah kemajuan bawaan PowerShell (`$ProgressPreference`, membuat unduhan lambat di PowerShell 5.1), tampilkan kemajuan sendiri, coba ulang 3 kali, dan simpan FFmpeg di `%LOCALAPPDATA%\StockMotion` agar tidak diunduh lagi tiap ganti versi | Internet putus di tengah lalu dijalankan lagi: berhasil. Versi baru di folder baru tidak mengunduh ulang. Checksum tetap diperiksa |
| W-03 | **Kode yang memuat pustaka dari internet (CDN).** Sekarang jaringan diblokir diam-diam. Deteksi permintaan yang diblokir, tampilkan "Kode memuat berkas dari internet: <alamat>" di pratinjau dan saat render, lalu hentikan render | Canvas yang memuat three.js dari CDN tidak lagi berstatus Selesai tanpa peringatan |
| W-04 | **Acak `crypto`.** `crypto.getRandomValues` dan `randomUUID` belum dikendalikan seed, sehingga dua render berbeda. Kendalikan di `runtime.js` | Dua render dari kode dan seed yang sama menghasilkan frame identik |
| W-05 | **Hal lain yang tidak bisa dikendalikan** (timer di Web Worker, video, audio): beri peringatan jelas sebelum render | Tiap kasus punya tes; tidak ada hasil salah tanpa peringatan |

Temuan W-03 dan W-04 didapat dengan menjalankan v0.9.7 di Linux. Ulangi di Windows.

## 4. W-P1: nyaman dipakai di Windows

| ID | Pekerjaan | Kriteria lulus |
|---|---|---|
| W-06 | **Peluncur yang tidak membingungkan.** Deteksi dijalankan dari dalam ZIP, folder tanpa izin tulis, dan Edge atau WebView2 tidak ada. Pesan dalam bahasa Indonesia dengan langkah perbaikan | Tiap kasus menampilkan pesan, jendela tidak langsung tertutup |
| W-07 | **Path yang aneh.** Folder aplikasi, folder hasil, dan nama proyek dengan spasi, huruf non-Inggris, tanda `&` dan `'`, path panjang, serta folder OneDrive | Buka, render, dan lanjut berhasil di semua kasus |
| W-08 | **Encoder AMD.** Ukur `h264_amf` di laptop: waktu, ukuran, SSIM dibanding CPU | GPU hanya jadi bawaan bila lebih cepat dan SSIM tidak turun lebih dari 0,005*. Bila gagal, pindah ke CPU dengan pemberitahuan |
| W-09 | **Mode hemat untuk 2 inti.** Ukur dulu (W-01). Render berjalan dengan prioritas proses di bawah normal agar laptop tetap bisa dipakai | Saat render 4K, mengetik dan pindah jendela tetap lancar (dinilai pemilik) |
| W-10 | **Rapikan layar awal.** Panel pemeriksaan sistem dan panduan awal tidak muncul bersamaan; tooltip tidak tertinggal setelah panel ditutup | Tes antarmuka |
| W-11 | **Keterangan hasil yang bisa dibaca.** Tampilkan ringkas: ukuran gambar, durasi, lama render, CPU atau GPU. Rincian teknis (ANGLE, milidetik) di balik tombol "Rincian" | Tes antarmuka |
| W-12 | **Pesan error yang membantu.** "xxx is not defined" akibat pustaka tidak termuat dijelaskan sebabnya | Contoh GSAP dari CDN menampilkan penjelasan jaringan diblokir |

## 5. W-P2: pemasangan dan pembaruan

| ID | Pekerjaan | Kriteria lulus |
|---|---|---|
| W-13 | Pemberitahuan versi baru (U-01): tombol buka halaman unduhan, bisa dimatikan | Versi lama memberi tahu; luring tidak memunculkan error |
| W-14 | Installer Windows (konfigurasi `tauri.installer.conf.json` sudah ada): ikon Start Menu, pasang tanpa admin, uninstall tidak menghapus video | Pasang, render, uninstall di laptop. ZIP tetap tersedia |
| W-15 | Peringatan SmartScreen: dokumentasikan caranya. Tanda tangan kode butuh sertifikat, jadi hanya bila pemilik setuju biayanya | `BACA-DULU.md` menjelaskan dengan jujur |

## 6. Pemeriksaan otomatis di runner Windows (kerjakan bersama W-P0)

| ID | Pekerjaan | Kriteria lulus |
|---|---|---|
| W-16 | Uji ZIP jadi: ekstrak ke folder berspasi, jalankan skrip FFmpeg, render `contoh/` lewat `StockMotion.exe cli` dari ZIP | Rilis gagal bila langkah ini gagal |
| W-17 | Uji asap jendela asli: buka `StockMotion.exe`, pastikan jendela dan antarmuka termuat, lalu tutup | Rilis gagal bila aplikasi tidak terbuka |

Runner tidak punya GPU AMD dan bukan laptop 2 inti. Lulus di runner tidak sama dengan lulus di laptop.

## 7. Ditunda sampai W-P0 dan W-P1 lulus di laptop

A1-A4, templat dan pustaka animasi (L), upscale (UP), versi Google Colab, dan fitur lain di
`PRD-UPGRADE.md`. Setelah lulus, urutan disepakati lagi dengan pemilik.

## 8. Syarat rilis

Sebuah rilis boleh disebut **"lancar di Windows"** hanya bila:
1. Semua W-P0 lulus, dan tes runner (W-16, W-17) hijau.
2. Pemilik sudah menjalankan daftar uji di bawah pada berkas rilis itu.

Sebelum itu, catatan rilis menulis "belum diuji di laptop".

### Daftar uji pemilik (sekitar 30-60 menit, lamanya belum diukur)
1. Unduh ZIP, ekstrak ke folder baru, klik dua kali `JALANKAN.bat`.
2. Render templat Gelombang 10 detik 1080p. Putar hasilnya.
3. Render 4K60 10 detik. Selama berjalan, pakai browser dan lihat apakah laptop masih nyaman.
4. Jeda, tutup aplikasi, buka lagi, lanjutkan. Putar dan cari sambungan yang loncat.
5. Jalankan `UJI-LAPTOP.bat`, kirim `hasil-uji\hasil-uji.txt`.
6. Catat apa pun yang terasa lambat, macet, atau membingungkan, dengan tangkapan layar.

## 9. Status verifikasi per 1 Januari 2027

| Item | Status | Bukti dan batasan |
|---|---|---|
| W-01 | Sebagian | Pada artefak CI v0.9.8 (bukan rilis resmi), checksum ZIP cocok; `JALANKAN.bat` membuka jendela `StockMotion Studio 0.9.8` dengan handle native, `Responding=True`, dan WebView2 browser/renderer terdeteksi. Aplikasi ditutup normal dan dibuka ulang melalui `JALANKAN.bat`. Perintah inti CLI yang dipanggil `UJI-LAPTOP.bat` dijalankan langsung: K-01 1080p30/10 dtk 69,2 dtk LULUS; P-02 CPU 93,5 dtk/SSIM 0,9955; K-04a AMD 59,1 dtk/SSIM 0,9951; K-04b fallback CPU 115,0 dtk LULUS; K-05 LULUS. Laporan: `hasil-uji/hasil-uji-v0.9.8.txt`; catatan: `hasil-uji/catatan-masalah-v0.9.8.md`. Wrapper batch `UJI-LAPTOP.bat` tidak dijalankan sebagai sesi interaktif. Render GUI, jeda/batal/tutup/buka/lanjut, 4K60 GUI pada artefak ini, 20 render GUI, RAM puncak, penilaian kenyamanan pemilik, dan uji ZIP rilis resmi yang sama masih belum dilakukan. Sampel working set saat idle sekitar 34,7 MB, bukan RAM puncak. Antrean tersimpan lama tidak diubah. |
| W-02 | Lulus tes otomatis | Tes unduhan 4/4 lulus di Windows PowerShell 5.1 dan runner Windows; pemutusan koneksi memakai server lokal, bukan internet sungguhan. Unduhan FFmpeg/FFprobe asli dan checksum runner lulus pada commit `04c7fcb`. |
| W-03 | Lulus runner Windows | Render menghentikan tugas bila CDN, Google Fonts, atau fetch luar gagal dan melaporkan alamat. Tes CLI dan pratinjau Edge lulus pada commit `04c7fcb`; tes UI 30/30. |
| W-04 | Lulus tes render Windows | Tes determinisme render 15/15 di laptop Windows; seed sama menghasilkan keluaran identik dan seed berbeda menghasilkan keluaran berbeda. |
| W-05 | Lulus runner Windows | CLI dan pratinjau memberi peringatan untuk Web Worker, video, dan audio sebelum render. Tes Edge 30/30 lulus pada commit `04c7fcb`. |
| W-16 | Lulus runner Windows | Pada commit `04c7fcb`, checksum ZIP cocok, ZIP diekstrak ke folder dengan spasi, FFmpeg/FFprobe dari paket digunakan, dan `contoh/gelombang.html` menghasilkan MP4 640x360, 10 frame yang diverifikasi dengan ffprobe. |
| W-17 | Lulus runner Windows | Tes lama berbasis CDP port 9333 gagal di runner release run #15 (ECONNREFUSED). Penggantinya `tes/window-smoke.ps1` lulus pada commit `04c7fcb`: jendela Tauri terbuka, kontrol `WRY_WEBVIEW` ditemukan, proses browser dan renderer WebView2 terdeteksi, lalu aplikasi ditutup. |
| W-08 | Pengukuran awal di laptop | Artefak CI v0.9.8, satu adegan 1920x1080/30 FPS/8 dtk: CPU libx264 93,5 dtk, 3,0 MB, SSIM 0,9955; AMD h264_amf 59,1 dtk, 7,1 MB, SSIM 0,9951. GPU sekitar 36,8% lebih cepat; selisih SSIM 0,0004 (di bawah 0,005). Ini hanya satu adegan; belum cukup untuk menyimpulkan pengalaman semua proyek atau kenyamanan pemilik. Laporan: `hasil-uji/hasil-uji-v0.9.8.txt`. |
| W-06, W-07, W-09 sampai W-15 | Belum dikerjakan | Tetap menunggu urutan W-P0/W-P1 dan persetujuan yang diperlukan. |

Runner GitHub Windows bukan laptop pemilik. Jangan menyatakan aplikasi "lancar di Windows" sampai daftar uji manual W-01 pada rilis yang sama selesai.

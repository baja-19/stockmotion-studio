# PRD Detail StockMotion Studio: fitur dari proyek open source dan upscale

Tanggal: 31 Desember 2026. Dasar: rilis v0.9.5, commit `98aa886`.
Riwayat PRD sebelumnya tetap ada di git.

> **Prioritas aktif (31 Desember 2026):** Dokumen kerja utama sekarang adalah `docs/PRD-Windows.md`, berdasar v0.9.7 (`e011c77`) dan perubahan remote sesudahnya. Bila urutan, prioritas, atau keputusan berbeda dengan PRD ini (termasuk bagian 15), ikuti `docs/PRD-Windows.md`: kerjakan W-P0, lalu W-P1, lalu W-P2. A1-A4, templat/pustaka animasi, upscale, Google Colab, dan fitur lain ditunda sampai W-P0 serta W-P1 lulus di laptop pemilik; urutan setelah itu disepakati kembali. PRD ini dan riwayatnya tetap dipertahankan sebagai referensi, bukan dihapus atau dijalankan mendahului PRD Windows.

## Prompt untuk AI

```text
LANGKAH 0 (WAJIB, sebelum mengubah berkas apa pun): baca SEMUA rilis.
Repo: https://github.com/baja-19/stockmotion-studio
1. git pull, lalu git fetch --tags.
2. Ambil daftar SEMUA rilis, bukan hanya Latest:
   gh api --paginate repos/baja-19/stockmotion-studio/releases
   (tanpa gh: buka /releases dan telusuri semua halamannya).
   Baca catatan tiap rilis dari yang tertua sampai terbaru.
3. Baca juga CHANGELOG.md, BACA-DULU.md, CLAUDE.md, PRD-UPGRADE.md (termasuk
   tabel Status), dan docs/PRD-0.9.3-0.12.md. Lihat commit setelah tag terbaru.
4. Buat tabel: ID di PRD ini | Sudah / Sebagian / Belum | versi | bukti
   (berkas kode atau tes). Catatan rilis saja bukan bukti; cocokkan dengan kode.
5. Laporkan tabel itu dan rencana versi ke pemilik. Tunggu persetujuan sebelum
   menambahkan upgrade.
6. Yang Sudah jangan dibuat ulang. Yang Sebagian lanjutkan dari kode yang ada.
7. Nomor versi baru = lanjutan tag terbaru. Jangan memakai ulang nomor atau
   menimpa rilis. PRD ini berdasar v0.9.5; bila rilis terbaru lebih baru,
   keadaan di repo yang berlaku, dan uji T-01 memakai rilis terbaru.
8. AI lain bisa bekerja di repo yang sama. Sebelum push dan sebelum rilis,
   fetch lagi. Bila ada commit atau tag baru, baca dulu; bila bentrok dengan
   pekerjaanmu, berhenti dan tanyakan. Jangan force push.

SESUDAH LANGKAH 0: simpan berkas ini sebagai PRD-UPGRADE.md (pertahankan tabel
Status yang sudah ada), lalu kerjakan per tahap, berurutan, hanya item yang
belum selesai.
Aturan:
- Jangan menulis ulang dari nol. Satu commit per item, lengkap dengan tesnya.
- Tahap berikutnya dimulai setelah kriteria lulus tahap sebelumnya terpenuhi.
- Minta izin sebelum memasang perangkat lunak, mengunduh model, membuat kunci
  tanda tangan, atau menghapus data pengguna.
- Periksa lisensi di repo asal pada versi yang dipakai. Catat di LISENSI-PIHAK-KETIGA.md.
- Jangan menyalin kode AGPL atau kode tanpa lisensi.
- Bedakan yang diuji di Linux, di runner GitHub, dan di laptop Windows.
- Simpan PRD "0.9.3 sampai 0.12" milik pemilik di repo. Bila urutan atau nomor versi
  bertentangan dengan berkas ini, tanyakan dulu.
- Tahap 5 berisi proyek tambahan. Boleh mengusulkan proyek lain menurut aturan 11.3,
  tetapi jangan menambahkannya sebelum disetujui pemilik.
- Tiap tahap selesai: naikkan versi dan terbitkan rilis bertanda Latest.
- Versi Google Colab (bagian 12 dan 13): kerjakan sebagai Tahap C. Mulai dari gerbang
  C-00 dan laporkan hasilnya ke pemilik sebelum lanjut. Jangan membuat mode link
  menjadi bawaan, dan jangan menyiasati aturan Google Colab.
```

## 0. Status rilis saat prompt ini ditulis (31 Desember 2026)

Cuplikan ini bisa usang. AI tetap wajib menjalankan Langkah 0.

| Versi | Commit |
|---|---|
| v0.9.6 (terbaru) | `2609b96` |
| v0.9.5 | `98aa886` |
| v0.9.4 | `a11153d` |
| v0.9.3 | `3b2992f` |
| v0.9.2 | `8df0820` |

| ID di PRD ini | Status di v0.9.6 |
|---|---|
| F-04, F-07, F-09, F-05, F-08 | Sudah, jangan dibuat ulang |
| F-01 | Sebagian: selisih sampai 10% pada klip 10 detik di Linux. Klip 60 detik dan laptop belum diukur |
| T-01 | Belum: belum ada uji di laptop Windows |
| Item lain (A1-A4, U, L, D, K, UP, Q) | Belum |

Tes v0.9.6 lulus di Linux dan di runner Windows GitHub, tetapi belum di laptop uji.
Bagian 1 sampai 11 di bawah ditulis berdasar v0.9.5. Bila berbeda dengan tabel ini, periksa repo.

## 1. Kondisi dan prinsip

- v0.9.5 lulus tes di Linux menurut CHANGELOG. v0.9.4 dan v0.9.5 **belum dijalankan di Windows**.
- Laptop uji: Athlon Silver 3050U (2 inti), grafis Radeon terpadu, RAM 10,6 GB, Windows 11.
- Mesin render (Rust + FFmpeg + Edge) dipertahankan. Tidak menambah mesin kedua atau Node di aplikasi.
- Semua fitur baru bisa dimatikan dan tidak mengubah hasil render bawaan.
- Animasi tetap tidak boleh mengakses jaringan.

### Sudah ada, jangan dibuat ulang
| Kemampuan | Lokasi |
|---|---|
| Jam virtual: Date, performance.now, rAF, timer, Math.random berseed, animasi CSS/WAAPI, SVG | `src-tauri/src/runtime.js` |
| Radar kemiripan: hash bentuk dan warna dari 5 frame, ambang 88% | `quality.rs`, `studio.rs` |
| Estimasi sisa waktu, lanjut setelah jeda, cek disk, pilihan CPU saat GPU gagal | `engine.rs` |

## 2. Sumber dan cara pakai

| Sumber | Lisensi (periksa ulang) | Dipakai untuk | Cara |
|---|---|---|---|
| [tauri-apps/plugins-workspace](https://github.com/tauri-apps/plugins-workspace), updater | MIT/Apache-2.0 | Pembaruan aplikasi | Dependensi |
| [anime.js](https://github.com/juliangarnier/anime) | MIT | Templat animasi | Berkas lokal |
| [three.js](https://github.com/mrdoob/three.js) | MIT | Templat 3D | Berkas lokal |
| [lottie-web](https://github.com/airbnb/lottie-web) | MIT | Putar animasi Lottie | Berkas lokal |
| [image_hasher](https://docs.rs/crate/image_hasher/3.0.0) | MIT/Apache-2.0 | Uji radar kemiripan | Dependensi, bila terbukti lebih baik |
| [Real-ESRGAN ncnn Vulkan](https://github.com/xinntao/Real-ESRGAN-ncnn-vulkan) | MIT (bobot model: periksa) | Upscale AI | Program terpisah, diunduh bila diminta |
| [HyperFrames](https://github.com/heygen-com/hyperframes) | Apache-2.0 | Ide: pemeriksa kode dan adaptor per frame | Ditiru idenya |
| [OpenDesign](https://github.com/Pandemonium-Research/OpenDesign) | MIT | Pembanding jam virtual | Dibaca saja |
| [Video2X](https://github.com/k4yt3x/video2x) | AGPL-3.0 | Tidak dipakai | Lisensi mengikat bila digabung |
| [Remotion](https://github.com/remotion-dev/remotion) | Lisensi sendiri | Tidak dipakai | Bukan open source penuh |

## 3. Tahap 0: stabilkan (P0)

| ID | Pekerjaan | Kriteria lulus |
|---|---|---|
| T-01 | Uji v0.9.5 di laptop: render, jeda, tutup, buka, lanjut; indikator, sisa waktu, taskbar; `UJI-LAPTOP.bat` | Semua lulus, angka dicatat |
| F-01 | Perbaiki perkiraan awal (12 frame). Ukur dulu di aplikasi, bukan lewat baseline CLI | Selisih maksimal 15% di awal dan di 10%, klip 10 dan 60 detik |
| F-04 | Unduhan FFmpeg diverifikasi SHA-256 | File tidak cocok ditolak dan tidak dipakai |

## 4. Tahap 1: pembaruan dan kerapian rilis (P1)

### U-01 Pemberitahuan versi baru
- Saat dibuka (maksimal sekali sehari) dan lewat tombol "Cek pembaruan", ambil rilis Latest dari GitHub. `ureq` sudah ada di proyek.
- Tampilkan versi sekarang, versi baru, catatan rilis, dan tombol "Buka halaman unduhan".
- Ada setelan untuk mematikan. Tidak mengirim data pengguna.
- Luring atau kena batas GitHub: diam, aplikasi tetap jalan.
- **Lulus:** versi lama menampilkan pemberitahuan; versi sama tidak; luring tidak memunculkan error. Ada tes perbandingan versi (0.9.10 lebih baru dari 0.9.9).

### U-02 Pasang pembaruan otomatis (setelah U-01)
- Butuh installer, plugin updater, dan kunci tanda tangan update. Kunci rahasia disimpan pemilik di GitHub Secrets, tidak di repo.
- Tidak memasang saat ada render berjalan. Selalu minta persetujuan.
- **Lulus:** 0.x terpasang naik ke 0.y; data dan antrean utuh; berkas bertanda tangan salah ditolak.

### Pekerjaan lain
| ID | Pekerjaan | Kriteria lulus |
|---|---|---|
| F-07 | ZIP tanpa `BUILD-*.bat`; `JALANKAN.bat` mengarahkan ke unduh ulang | Semua skrip di ZIP bisa dijalankan |
| F-09 | Peringatan bila perkiraan melebihi 3,9 GB, sebelum atau di awal render | Bisa dibatalkan sebelum waktu terbuang |

## 5. Tahap 2: fitur animasi (P1)

### L-01 Pustaka animasi lokal
- Simpan anime.js, three.js, lottie-web versi tetap di folder pustaka aplikasi, ikut ZIP, bisa dipakai tanpa internet.
- Tiap pustaka digerakkan lewat `window.motion.renderFrame(t)`: timeline anime.js di-seek, Lottie ke frame `t × fps`, three.js digambar dari `t`, tanpa jam internal.
- **Lulus:** frame yang sama dari dua worker identik; render diulang menghasilkan frame identik.

### L-02 Templat asli yang bisa diubah
- Minimal 3 templat buatan sendiri (satu per pustaka), dengan parameter teks, warna, dan seed.
- Jangan menyalin templat atau katalog proyek lain: konten serupa berisiko ditolak Adobe.
- **Lulus:** tiap templat loop mulus dan lulus pemeriksaan 1080p.

### L-03 Impor Lottie
- Pilih berkas `.json`, atur warna latar dan durasi, lalu render. Aset gambar harus lokal.
- Tampilkan pengingat bahwa pengguna harus punya hak atas berkas itu.
- **Lulus:** durasi dan jumlah frame sesuai berkas; aset hilang memunculkan pesan jelas.

### D-01 Pemeriksa determinisme (ide dari HyperFrames)
- Sebelum render, peringatkan pemakaian yang belum dikendalikan `runtime.js`: `crypto.getRandomValues`, `crypto.randomUUID`, timer di dalam Web Worker, dan elemen video/audio.
- Tambahkan kendali berseed untuk dua fungsi `crypto` tersebut.
- **Lulus:** kode uji dengan tiap pemakaian itu diberi peringatan atau hasilnya sama di dua render.

### D-02 Adaptor per frame
- Banding `runtime.js` dengan jam virtual OpenDesign; catat celah dengan contoh yang gagal sebelum mengubah.
- **Lulus:** setiap perubahan punya tes yang gagal sebelum dan lulus sesudahnya. Bila tidak ada celah, tutup item ini.

### K-01 Radar kemiripan lebih akurat
- Siapkan 20 pasang video: mirip (ganti warna, geser waktu) dan berbeda.
- Bandingkan hash sekarang dengan `image_hasher` (pHash/dHash).
- **Lulus:** dipakai hanya bila salah tebak berkurang. Sidik lama tetap terbaca atau dihitung ulang.

## 6. Tahap 3: upscale (P2, percobaan)

### Catatan penting
- Animasi HTML sebagian besar vektor, jadi **render langsung 4K adalah hasil acuan**. Upscale hanya berguna bila lebih cepat dengan mutu yang cukup, atau untuk video raster.
- Upscale AI berat. Di grafis terpadu laptop uji bisa lebih lambat daripada render asli. Ukur dulu.
- Jawaban di forum komunitas Adobe beragam, dan sebagian menyarankan tidak meng-upscale video. Untuk preset Adobe, fitur ini mati secara bawaan dan diberi peringatan.

### UP-00 Uji kelayakan (gerbang, kerjakan dulu)
- Ambil 30 frame berurutan dari 3 kasus: garis tipis dan teks, gradasi, partikel.
- Bandingkan (a) render asli 4K, (b) 1080p + FFmpeg Lanczos, (c) 1080p + Real-ESRGAN 2x (model video animasi).
- Catat detik per frame, RAM, SSIM terhadap (a), kedipan antar frame, dan banding pada gradasi.
- **Keputusan:** UP-02 lanjut hanya bila (c) minimal 25% lebih cepat dari (a) dengan SSIM minimal 0,97 tanpa kedipan terlihat, atau pemilik ingin fitur ini untuk video raster. Ambang ini usulan.

### UP-01 Upscale cepat (Lanczos)
- Opsi "Ukuran gambar: asli" atau "gambar 1080p, keluaran 4K".
- Berlaku di render dan job lanjut; setelan masuk `plan_key`.
- **Lulus:** keluaran 3840×2160, jumlah frame tepat, lanjut setelah jeda tanpa sambungan terlihat.

### UP-02 Upscale AI
- Program dan model diunduh hanya setelah pengguna setuju, dengan verifikasi SHA-256. Tampilkan ukuran unduhan.
- Proses per potongan: tulis frame ke folder kerja, upscale, encode, lalu hapus frame sementara milik potongan itu.
- Ikut mendukung jeda, lanjut, batal, cek disk (tambahkan frame sementara ke hitungan), dan sisa waktu.
- Tanpa Vulkan atau program gagal: beri tahu dan tawarkan Lanczos. Jangan beralih diam-diam.
- Label asal hasil di metadata aset: "di-upscale" beserta metodenya.
- **Lulus:** 10 detik selesai di laptop; jeda dan lanjut tidak kehilangan frame; kegagalan program tidak menghapus potongan jadi; RAM puncak di bawah 2,5 GB.

### UP-03 Upscale video dari tab Aset (setelah UP-02)
- Buat berkas baru, asli tidak ditimpa. **Lulus:** asli tidak berubah, hasil muncul sebagai aset baru.

## 7. Tahap 4: milik PRD sebelumnya

| ID | Pekerjaan |
|---|---|
| A1-A4 | Tab antrean, hapus dengan konfirmasi, hapus massal aset. Ikuti PRD pemilik |
| F-05 | Kunci dependensi tes antarmuka |
| F-08 | Pilihan "bukan video loop" |

## 8. Target

| Ukuran | Target |
|---|---|
| Perkiraan awal | Selisih maksimal 15% |
| 60 detik 4K60 | Di bawah 25 menit (usulan; terakhir 36 menit pada v0.9.1) |
| RAM puncak | Di bawah 2,5 GB |
| Ukuran ZIP tanpa komponen upscale | Naik tidak lebih dari 5 MB |

## 9. Risiko

| Risiko | Penanganan |
|---|---|
| Laptop 2 inti terlalu lambat untuk upscale AI | Gerbang UP-00 |
| Lisensi pustaka atau bobot model tidak sesuai | Periksa sebelum menyalin, catat |
| Updater rusak membuat aplikasi tak bisa dibuka | U-01 dulu; rilis lama tetap tersedia |
| Templat mirip konten lain | Buat sendiri, cek radar kemiripan |
| Fitur menumpuk tanpa uji Windows | Tiap tahap wajib diuji di laptop |

## 10. Belum diuji

Semua fitur baru di dokumen ini, 0.9.4 dan 0.9.5 di Windows, kecepatan Real-ESRGAN di laptop uji, dan penerimaan Adobe Stock.

## 11. Tahap 5: proyek GitHub tambahan

Dikerjakan setelah Tahap 2, kecuali Q-01 dan Q-02 yang boleh bersama Tahap 0. Lisensi dibaca dari repo pada 31 Desember 2026; periksa lagi pada versi yang dipakai.

### 11.1 Mutu dan keamanan (untuk pengembangan)

| ID | Proyek | Lisensi | Tugas | Kriteria lulus |
|---|---|---|---|---|
| Q-01 (P1) | [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | MIT/Apache-2.0 | Periksa lisensi dan kerentanan dependensi Rust di alur rilis | Rilis gagal bila ada lisensi di luar daftar izin |
| Q-02 (P1) | [gitleaks](https://github.com/gitleaks/gitleaks) | MIT | Cari kunci atau token yang ikut ter-commit (repo publik) | Riwayat bersih; alur gagal pada kunci uji |
| Q-03 (P2) | [nextest](https://github.com/nextest-rs/nextest) | Apache-2.0 | Penjalan tes Rust di CI | Semua tes tetap lulus dan laporan gagal lebih jelas |
| Q-04 (P2) | [VMAF](https://github.com/Netflix/vmaf) | BSD+Patent | Ukuran mutu untuk uji upscale dan bitrate AMF. Cek dulu apakah FFmpeg yang dipakai mendukung `libvmaf` | Skor tercatat di UP-00; bila tidak didukung, tetap SSIM |

### 11.2 Bahan animasi (untuk templat buatan sendiri)

| ID | Proyek | Lisensi | Kegunaan |
|---|---|---|---|
| L-04 (P1) | [simplex-noise](https://github.com/jwagner/simplex-noise.js) | MIT | Gerak organik berseed yang bisa dibuat loop |
| L-05 (P1) | [culori](https://github.com/Evercoder/culori) | MIT | Palet dan variasi warna, gradasi halus |
| L-06 (P1) | [opentype.js](https://github.com/opentypejs/opentype.js) | MIT | Teks menjadi path. Font punya lisensi sendiri |
| L-07 (P2) | [PixiJS](https://github.com/pixijs/pixijs) | MIT | Grafis 2D banyak partikel |
| L-08 (P2) | [tsParticles](https://github.com/tsparticles/tsparticles) | MIT | Efek partikel dan confetti |
| L-09 (P2) | [D3](https://github.com/d3/d3) | ISC | Grafik data animasi |
| L-10 (P2) | [gl-transitions](https://github.com/gl-transitions/gl-transitions) | MIT; periksa kepala tiap berkas | Transisi antar adegan |

Kriteria lulus tiap pustaka, sama dengan L-01:
- Berkas lokal, versi dikunci, tanpa jaringan.
- Waktu dan acak dikendalikan `t` dan seed; frame dari dua worker identik.
- Ada satu contoh buatan sendiri yang loop mulus.
- Ukuran ZIP dicatat. Total tambahan Tahap 2 dan 5 paling banyak 5 MB.

Tambahkan satu per satu. Jangan memasukkan pustaka yang belum dipakai contoh.

### 11.3 Aturan bila AI mengusulkan proyek lain
1. Menyelesaikan masalah yang tercatat di PRD atau laporan uji.
2. Lisensi MIT, Apache-2.0, BSD, atau ISC. Selain itu tanyakan pemilik.
3. Tidak diarsipkan dan ada aktivitas dalam 12 bulan terakhir, atau beri alasan.
4. Bisa jalan luring di Windows, tanpa memaksa memasang Node atau Python pada pengguna.
5. Sertakan tautan, lisensi, ukuran, risiko, dan cara melepasnya. Tunggu persetujuan.

### 11.4 Tidak disarankan sekarang
- [ffmpeg-sidecar](https://github.com/nathanbabcock/ffmpeg-sidecar) (MIT): proyek sudah punya pengelola FFmpeg sendiri.
- [RIFE ncnn](https://github.com/nihui/rife-ncnn-vulkan) (MIT): animasi HTML bisa dirender langsung pada FPS yang diinginkan, dan commit terakhirnya Januari 2024.

## 12. Tahap C: versi Google Colab (P1, diminta pemilik)

### 12.1 Tujuan
Menjalankan mesin render StockMotion di komputer Google Colab, sehingga laptop hanya dipakai
untuk membuka browser. Untuk pemilik yang punya compute units, notebook mengeluarkan link
website untuk menjalankan StockMotion. Aplikasi Windows tetap ada dan tidak berubah.

### 12.2 Batasan dari Google Colab (baca dulu)
Sumber: [FAQ Google Colab](https://research.google.com/colaboratory/faq.html), dibaca 31 Desember 2026. Aturan bisa berubah; periksa lagi.

- **Runtime gratis (tanpa compute units) melarang** melewati antarmuka notebook untuk bekerja
  terutama lewat web UI. Juga melarang SSH dan remote desktop. Runtime bisa diputus tanpa
  peringatan, dan akun berisiko dibatasi.
- **Semua runtime melarang** layanan web yang tidak terkait komputasi interaktif, file hosting,
  media serving, dan "connecting to remote proxies". FAQ tidak menjelaskan apakah share link
  termasuk. Pemilik perlu membaca FAQ dan menanggung risikonya.
- Runtime gratis paling lama 12 jam, bisa lebih pendek. GPU gratis sangat dibatasi dan tidak dijamin.

Karena itu ada dua mode:

| Mode | Tampilan | Untuk | Bawaan |
|---|---|---|---|
| N (notebook) | Tombol dan isian di dalam notebook (ipywidgets) | Akun gratis dan berbayar | **Ya** |
| W (web) | Link website | Hanya bila punya compute units | Tidak, harus dicentang pengguna |

### 12.3 Keadaan kode saat ini (v0.9.6, periksa ulang)
- Sudah ada: perintah `stockmotion cli <file>` dengan `--res --fps --durasi --seed --format --preset
  --cpu --worker --estimasi --kerja --jeda-di`, dan `cli --cek video`.
- Sudah ada: variabel `SM_BROWSER` dan `SM_NO_SANDBOX`; encoder `_nvenc` dikenali sebagai perangkat keras.
- Sudah ada di `browser.rs`: jaringan animasi diblokir (`--host-resolver-rules`) dan `--enable-gpu`.
  Di `engine.rs`: potongan yang sudah jadi dilewati saat job dilanjutkan.
- Belum ada: binary Linux di Releases (ZIP hanya untuk Windows), build tanpa antarmuka Tauri,
  keluaran kemajuan yang mudah dibaca program, dan flag Vulkan tambahan untuk Chrome di Linux.

### 12.4 Arsitektur
```
Browser pengguna
   |  Mode N: sel notebook          Mode W: https://xxxxx.gradio.live
   v
colab/app.py (Python: antrean, form, unduhan)
   |  menjalankan proses
   v
stockmotion cli (mesin Rust yang sama) -> Chrome headless -> FFmpeg (NVENC atau libx264)
```
Python hanya untuk pembungkus di Colab. Tidak ada mesin render kedua, dan aplikasi Windows
tidak membutuhkan Python. Ini pengecualian aturan 11.3 butir 4 khusus untuk Colab.

Berkas baru: `colab/StockMotion_Colab.ipynb`, `colab/app.py`, `colab/requirements.txt`
(versi dikunci), `colab/README.md`.

### 12.5 Item pekerjaan

| ID | Pekerjaan | Kriteria lulus |
|---|---|---|
| C-00 | **Gerbang.** Di Colab CPU dan GPU: bangun CLI, render `contoh/` 10 detik 1080p30 dan 4K60. Catat waktu, RAM, renderer Chrome, encoder | Angka dilaporkan ke pemilik. Lanjut hanya bila disetujui |
| C-01 | Fitur Cargo `cli` tanpa Tauri dan WebKitGTK (`tauri` menjadi dependensi opsional) | `cargo build --release --no-default-features --features cli` berhasil; aplikasi Windows tetap lulus semua tes |
| C-02 | Alur rilis menambah job Linux: `stockmotion-linux-x64` + SHA-256. Cocokkan versi Ubuntu dengan Colab saat itu | Binary dari Releases jalan di Colab baru tanpa kompilasi |
| C-03 | `cli --json`: satu baris JSON per kemajuan (frame, total, fps, sisa detik) dan hasil atau error | Ada tes format; keluaran lama tidak berubah tanpa `--json` |
| C-04 | Sel pasang: unduh binary rilis Latest dan verifikasi SHA-256, pasang Chrome, FFmpeg, dan font | Runtime baru siap dengan "Run all"; checksum salah ditolak; versi terpasang ditampilkan |
| C-05 | GPU: `SM_BROWSER_ARGS` untuk flag Chrome. Mulai dari [panduan resmi Chrome di Colab](https://developer.chrome.com/docs/web-platform/webgpu/colab-headless) (`--use-angle=vulkan`, `--enable-features=Vulkan`, `--disable-vulkan-surface`) | Sel diagnosa menampilkan renderer. Bila SwiftShader atau llvmpipe, tulis "CPU", jangan mengaku GPU |
| C-06 | Mode N: unggah HTML atau ZIP proyek, atur resolusi, FPS, durasi, seed, format, preset; perkiraan; render; batal; unduh | Alur selesai tanpa mengetik kode |
| C-07 | Mode W dengan Gradio | Lihat 12.6 |
| C-08 | Simpan ke Google Drive (opsional): hasil dan folder kerja | Sesi terputus lalu dijalankan lagi melanjutkan frame yang sudah jadi, tanpa sambungan terlihat |
| C-09 | `colab/README.md` bahasa Indonesia: cara pakai, batasan, biaya compute units, cara mematikan | Orang baru bisa menjalankan hanya dengan README |

### 12.6 Mode W: link website
Urutan:
1. Sel menampilkan peringatan dari 12.2 dan kotak centang "Saya punya compute units dan memahami risikonya". Tidak dicentang: link tidak dibuat.
2. Jalankan `app.py` dengan `share=True` dan **wajib login** dengan kata sandi acak per sesi.
3. Cetak link, kata sandi, versi StockMotion, dan jenis mesin.
4. Sel "Matikan" menutup link dan memutus runtime agar compute units tidak terbuang.

Halaman web berisi: unggah, setelan, pratinjau beberapa frame, perkiraan waktu dan ukuran,
tombol render dan batal, kemajuan dengan persen dan sisa waktu, hasil pemeriksaan (`--cek`), dan unduhan.

Ketentuan:
- Link `gradio.live` berakhir paling lama 72 jam ([dokumentasi](https://gradio.app/guides/understanding-gradio-share-links)), dan mati lebih cepat bila sesi Colab berakhir.
- Satu render pada satu waktu; permintaan lain antre.
- Jangan memakai Cloudflare Quick Tunnel untuk Gradio: [layanan itu tidak mendukung SSE](https://developers.cloudflare.com/tunnel/get-started/quick-tunnels/) dan hanya untuk uji coba.
- **Lulus:** link bisa dibuka dari laptop, tanpa login ditolak, render selesai dan bisa diunduh.

### 12.7 Keamanan dan privasi
- Kode animasi dianggap tidak tepercaya. Jalankan Chrome sebagai pengguna bukan root dengan sandbox. `SM_NO_SANDBOX` hanya bila sandbox terbukti tidak bisa jalan, dengan peringatan.
- Animasi tetap tidak boleh mengakses jaringan. Pertahankan blokir di `browser.rs` dan uji di Colab, karena VM punya akses internet dan bisa berisi Drive pengguna.
- ZIP unggahan: tolak path yang keluar folder dan batasi ukuran.
- Jangan menyimpan token atau kata sandi di notebook. Drive hanya dipasang bila pengguna memilih.
- Beri tahu pengguna bahwa berkasnya diproses di server Google.

### 12.8 Hasil yang bisa berbeda
Render GPU Colab bisa berbeda beberapa piksel dari CPU atau laptop (terutama WebGL dan font).
Job tidak boleh dilanjutkan di renderer berbeda: masukkan renderer, encoder, dan versi ke `plan_key`.
Pasang font yang sama atau sertakan font di proyek.

## 13. Proyek GitHub tambahan untuk Colab dan mutu

Lisensi dilihat pada 31 Desember 2026; periksa lagi pada versi yang dipakai.

| ID | Proyek | Lisensi | Kegunaan | Kriteria lulus |
|---|---|---|---|---|
| G-01 (P1) | [Gradio](https://github.com/gradio-app/gradio) | Apache-2.0 | Halaman web Mode W (Python 3.10+) | Kriteria 12.6 |
| G-02 (P1) | [ipywidgets](https://github.com/jupyter-widgets/ipywidgets) | BSD-3-Clause (periksa) | Form Mode N | Kriteria C-06 |
| G-03 (P1) | [FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds) | Skrip MIT; binary `gpl` berlisensi GPL | FFmpeg dengan NVENC bila versi apt tidak cukup. Diunduh saat dipakai, tidak ikut disebarkan | Versi dikunci, SHA-256 dicek |
| G-04 (P2) | [postprocessing](https://github.com/pmndrs/postprocessing) | Zlib | Bloom, anti-aliasing, dan efek untuk templat three.js | Frame identik antar worker; loop mulus |
| G-05 (P2) | [Rough.js](https://github.com/rough-stuff/rough) | MIT | Gaya gambar tangan | Acak terkendali seed, dibuktikan tes |
| G-06 (P2) | [seek2mp4](https://github.com/TongDucThanhNam/seek2mp4) | Apache-2.0 | Pembanding kecepatan dan motion blur di Colab. Dibaca dan diukur saja | Hasil banding dicatat di C-00; tidak menjadi mesin kedua |

Untuk mutu gambar, pakai juga yang sudah ada di PRD ini: L-04 sampai L-10 (bahan templat),
Q-04 VMAF (ukur mutu), dan UP-00 sampai UP-02 (Real-ESRGAN). Di GPU Colab, UP-00 perlu diukur
ulang; hasilnya tidak berlaku untuk laptop. G-04 dan G-05 ikut batas tambahan ZIP 5 MB.

Tidak dipakai: `turboegg1145/colab-headless-webgl-gpu-fix`, karena lisensinya tidak standar
("MIT + NO CLAUDE"). Jangan menyalin kodenya.

## 14. Belum diuji untuk Tahap C
Seluruh Tahap C. Belum ada satu pun yang dijalankan di Colab, termasuk build tanpa Tauri,
GPU pada Chrome, NVENC, link Gradio, dan kecepatan. Angka kecepatan dari proyek lain bukan jaminan.
## 15. Keputusan pemilik (31 Desember 2026)

Disetujui pemilik. Bagian ini berlaku bila berbeda dengan bagian di atas.

| Versi | Isi |
|---|---|
| 0.9.7 | F-01 (ukur klip 60 detik), Q-01, Q-02, dan notebook uji C-00 untuk dijalankan pemilik di Colab |
| 0.9.8 | A1-A4 |
| Sesudahnya | S1-S5 dari `docs/PRD-0.9.3-0.12.md`, sesudah A1-A4 |
| Berikutnya | U-01 (U-02 menunggu kunci tanda tangan dari pemilik), lalu L-01 sampai L-03, D-01, D-02, K-01, lalu upscale, proyek tambahan, dan sisa Colab bila C-00 disetujui |

- Nomor versi selalu lanjutan tag terbaru.
- v0.9.7 berjalan sambil pemilik menguji v0.9.6 di laptop (T-01 belum lulus).
- U1-U3, G1-G2, V, dan F1-F6 dari PRD lama ditunda.

## 16. Status

| ID | Status | Diuji di |
|---|---|---|
| B-01 | Selesai (`3200da3`) | |
| T-01 | **Belum**, perlu laptop Windows | |
| F-03 | Selesai (v0.9.5) | Linux |
| F-01 | Sebagian (v0.9.7): klip 10 dan 60 detik, di 10% maksimal 14%; di awal maksimal 11% kecuali satu pengukuran 19%. Laptop belum diukur | Linux |
| F-09, F-04, F-07, F-05, F-08 | Selesai (v0.9.6) | Linux dan runner GitHub |
| Q-01, Q-02 | Selesai (v0.9.7) | Linux dan runner GitHub |
| C-00 | Notebook siap (v0.9.7); menunggu pemilik menjalankannya di Colab | Logika sel di Linux |
| D-01 | Sebagian: baru peringatan video/audio | |
| A4 | Sebagian: detail aset punya pemutar dan "Buka proyek", belum "Render lagi" | |
| Lainnya | Belum | |

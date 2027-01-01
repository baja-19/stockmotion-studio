---
dokumen: PRD StockMotion Studio Colab Render Massal
tanggal: 2027-01-01
repo: https://github.com/baja-19/stockmotion-studio
versi_dasar: 0.9.9
commit_dasar: 5004f4c
status_fitur: belum dibuat, belum diuji di Colab
bahasa_antarmuka: Indonesia
---

# PRD: StockMotion Studio di Google Colab dengan Render Massal

## 0. Prompt untuk AI pengembang

```text
Anda software engineer senior Rust, Python, FFmpeg, Chrome headless, dan NVIDIA NVENC.
Repo: https://github.com/baja-19/stockmotion-studio

SEBELUM MENGUBAH APA PUN
1. git pull && git fetch --tags. Baca semua rilis, CHANGELOG.md, CLAUDE.md, BACA-DULU.md,
   PRD-UPGRADE.md, docs/PRD-Windows.md, colab/README.md, dan berkas ini.
2. Cocokkan bagian 2 dengan kode terbaru. Bila repo sudah lebih baru, repo yang berlaku.
3. Laporkan tabel: ID | Sudah / Sebagian / Belum | bukti berkas atau tes.

CARA KERJA
4. Kerjakan berurutan menurut bagian 11. Satu commit per item, lengkap dengan tes.
5. Jangan menulis ulang mesin render. Python hanya pengatur proses di Colab.
6. Aplikasi Windows harus tetap lulus semua tes.
7. Push ke main hanya bila tes lulus. Jangan force push. Fetch lagi sebelum push.
8. Bedakan hasil uji: Linux lokal, runner GitHub, Colab CPU, Colab GPU, laptop Windows.
9. Jangan menulis "sudah diuji" atau "lebih cepat" tanpa angka hasil pengukuran.
10. Repo publik: jangan commit token, kata sandi, data pengguna, atau video.
11. CB-00 adalah gerbang. Laporkan angkanya ke pemilik sebelum lanjut.
```

## 1. Tujuan

| ID | Tujuan |
|---|---|
| G1 | Render motion graphic di Google Colab, laptop hanya membuka browser |
| G2 | Puluhan motion dalam satu kali jalan, beberapa dirender bersamaan |
| G3 | CPU dan GPU Colab dipakai sampai hasil tercepat yang terukur |
| G4 | Gambar loading, persentase, sisa waktu, dan jam selesai selama render |
| G5 | Sesi Colab terputus tidak mengulang pekerjaan yang sudah jadi |

Di luar cakupan: mesin render kedua, mengubah hasil render bawaan, menyiasati batasan Colab, unggah otomatis ke Adobe Stock.

## 2. Fakta kode versi 0.9.9

| Fakta | Lokasi | Akibat untuk PRD ini |
|---|---|---|
| Ada `stockmotion cli <file.html>` dengan `--res --fps --durasi --seed --format --preset --cpu --worker --mode --blur --supersample --dither --alpha --out --kerja --estimasi --jeda-di --cek` | `src-tauri/src/main.rs` | Dipakai ulang sebagai pelaksana satu job |
| Kemajuan dicetak sebagai teks biasa | `main.rs` | Perlu keluaran JSON |
| Kontrak `RenderBackend` dengan `LocalBackend` | `backend.rs` | Titik sambung backend lain |
| Worker paralel per job. Mode maksimal dibatasi 6, angka manual dibatasi 8 | `engine.rs`, `auto_workers` | Batas perlu dibuka untuk mesin besar |
| Paralel per potongan hanya untuk kode yang lolos uji akses acak | `engine.rs`, `random_access_ok` | Job lain 1 worker, percepatan datang dari banyak job |
| Encoder: coba NVENC, AMF, QSV; bila gagal pakai CPU | `ffmpeg.rs`, `pick_encoder` | NVENC sudah dikenali |
| Chrome memakai `--enable-gpu`, `--ignore-gpu-blocklist`, `--enable-gpu-rasterization` | `browser.rs` | Perlu flag Vulkan untuk Linux |
| Jaringan animasi diblokir | `browser.rs` | Harus dipertahankan |
| CLI masih bergantung pada Tauri; belum ada binary Linux | CHANGELOG 0.9.9 | Harus dibuat dulu |
| Colab baru notebook uji kelayakan (C-00) | `colab/` | Form, antrean, dan loading belum ada |

## 3. Batasan Google Colab

Baca [FAQ Colab](https://research.google.com/colaboratory/faq.html) sebelum mengerjakan; aturan bisa berubah.

| Aturan | Keputusan desain |
|---|---|
| Runtime gratis melarang memakai web UI sebagai cara kerja utama | Bawaan adalah **Mode Notebook** (tombol di dalam sel) |
| Link web hanya bila pengguna punya compute units | **Mode Web** mati secara bawaan, harus dicentang |
| Sesi bisa terputus, GPU tidak dijamin | Semua status disimpan dan bisa dilanjutkan |
| Jenis CPU, RAM, dan GPU berubah-ubah | Deteksi saat jalan, jangan dikunci di kode |

**GPU tanpa encoder:** A100 dan H100 [tidak punya NVENC](https://docs.nvidia.com/nim/maxine/eye-contact/1.3.0/support-matrix.html). Di GPU itu encoding memakai CPU (libx264). Untuk render massal, T4 atau L4 lebih cocok karena punya NVENC.

## 4. Arsitektur

```text
Notebook (ipywidgets)  atau  Mode Web (opsional)
        |
        v
colab/app.py
  |- loader.py      : baca ZIP atau folder, validasi batch.json / batch.csv
  |- probe.py       : deteksi CPU, RAM, GPU, VRAM, NVENC, disk
  |- scheduler.py   : antrean, jumlah job serentak, retry, resume
  |- progress.py    : baca JSON kemajuan, hitung sisa waktu
  |- ui.py          : gambar loading, progress bar, tabel job
        |
        v  (satu proses per job)
stockmotion cli --json  ->  Chrome headless (GPU)  ->  FFmpeg (NVENC atau libx264)
```

## 5. Format fitur Render Massal

### 5.1 Struktur unggahan (ZIP atau folder Google Drive)

```text
proyek-massal.zip
|- batch.json              (atau batch.csv; boleh tidak ada)
|- loading.gif             (opsional, gambar loading sendiri)
|- motion/
   |- imlek-lampion.html
   |- ramadan-bulan.html
   |- tahun-baru.html
   |- aset/                (gambar dan font lokal)
```

Tanpa `batch.json` atau `batch.csv`: semua `.html` di `motion/` dirender dengan setelan dari form.

### 5.2 batch.json

```json
{
  "versi_format": 1,
  "nama_batch": "imlek-2027",
  "bawaan": {
    "res": "3840x2160",
    "fps": 60,
    "durasi": 10,
    "format": "mp4-h264",
    "preset": "adobe",
    "seed": 1,
    "blur": 1,
    "supersample": false
  },
  "job": [
    { "id": "lampion-a", "file": "motion/imlek-lampion.html" },
    { "id": "lampion-vertikal", "file": "motion/imlek-lampion.html", "res": "2160x3840" },
    { "id": "bulan", "file": "motion/ramadan-bulan.html", "durasi": 15, "fps": 30, "prioritas": 1 }
  ]
}
```

| Field | Wajib | Aturan |
|---|---|---|
| `versi_format` | Ya | Nilai 1 |
| `nama_batch` | Ya | Huruf, angka, `-`, `_` |
| `job[].id` | Ya | Unik; menjadi nama file hasil; maksimal 26 karakter agar nama file tidak lebih dari 30 |
| `job[].file` | Ya | Path relatif di dalam proyek |
| `res`, `fps`, `durasi`, `format`, `preset`, `seed`, `blur`, `supersample` | Tidak | Menimpa `bawaan` |
| `prioritas` | Tidak | 1 didahulukan; bawaan 5 |

### 5.3 batch.csv (alternatif untuk Excel atau Sheets)

```csv
id,file,res,fps,durasi,format,preset,seed,prioritas
lampion-a,motion/imlek-lampion.html,3840x2160,60,10,mp4-h264,adobe,1,5
bulan,motion/ramadan-bulan.html,1920x1080,30,15,mp4-h264,adobe,7,1
```

### 5.4 Struktur hasil

```text
hasil/imlek-2027/
|- video/lampion-a.mp4
|- thumb/lampion-a.jpg
|- log/lampion-a.jsonl
|- status.json
|- laporan.csv            (id, status, detik, fps render, ukuran, encoder, renderer, error)
|- hasil-imlek-2027.zip
```

### 5.5 status.json (dipakai untuk melanjutkan)

```json
{
  "nama_batch": "imlek-2027",
  "versi_app": "<versi>",
  "job": [
    { "id": "lampion-a", "status": "selesai", "hash_kunci": "sha256", "percobaan": 1 },
    { "id": "bulan", "status": "jalan", "frame": 120, "total": 450, "percobaan": 1 }
  ]
}
```

Status yang sah: `antre`, `kalibrasi`, `jalan`, `selesai`, `gagal`, `dibatalkan`.
`hash_kunci` dibuat dari isi HTML, aset, setelan, versi aplikasi, renderer, dan encoder. Bila berubah, job dirender ulang dari awal.

### 5.6 Batas dan validasi

- Usulan batas: 100 job per batch, ZIP 500 MB.
- Semua job divalidasi sebelum render pertama. Semua kesalahan ditampilkan sekaligus.
- Tolak path yang keluar folder proyek (zip slip), `id` ganda, file hilang, dan setelan di luar batas preset.

## 6. Penjadwal: memakai CPU dan GPU sepenuhnya

### 6.1 Prinsip

Yang dimaksimalkan adalah **total frame per detik seluruh batch**, bukan angka persen pemakaian.
CPU dan GPU 100% bersamaan tidak bisa dijamin; salah satu biasanya menjadi batas.
"Puluhan motion bersamaan" berarti puluhan dalam satu antrean, dengan jumlah yang jalan serentak dipilih otomatis.

### 6.2 Dua tingkat paralel

| Tingkat | Arti | Kapan dipakai |
|---|---|---|
| Antar job (J) | Beberapa video dirender sekaligus | Semua jenis kode |
| Dalam job (W) | Satu video dibagi potongan | Hanya kode yang lolos uji akses acak |

Jumlah Chrome aktif = J x W. Utamakan menaikkan J. Naikkan W bila antrean tinggal sedikit.

### 6.3 Kalibrasi otomatis (mode Turbo)

1. Deteksi: jumlah core, RAM bebas, nama GPU, VRAM, ketersediaan NVENC, disk bebas.
2. Ambil job terberat, render 60 frame sampel dengan J = 1, 2, 4, lalu naik bertahap.
3. Ukur total fps, RAM puncak, VRAM puncak, pemakaian CPU, GPU, dan encoder.
4. Berhenti bila salah satu terjadi: kenaikan fps di bawah 5%, RAM bebas di bawah 2 GB, VRAM bebas di bawah 1 GB, atau encoder gagal membuka sesi.
5. Pakai J dengan fps tertinggi. Simpan hasil kalibrasi untuk sesi itu.

Untuk batch kecil (di bawah 4 job) kalibrasi dilewati agar tidak lebih lama dari rendernya.

### 6.4 Aturan jalan

- Urutkan: `prioritas`, lalu perkiraan biaya terbesar lebih dulu, agar tidak ada job panjang tersisa sendirian.
- Begitu satu job selesai, slotnya langsung diisi.
- Kehabisan RAM atau VRAM: kurangi J sebanyak 1, masukkan job kembali ke antrean.
- Job gagal: coba ulang 2 kali, lalu tandai `gagal`. Job lain tetap jalan.
- NVENC gagal: job itu pindah ke libx264 dan tercatat di laporan. Jangan diam-diam.
- Thread FFmpeg per job = maksimal 1 atau `core / J`.
- Tiap job punya folder `--kerja` dan `--out` sendiri.

### 6.5 Mode yang bisa dipilih

| Mode | Perilaku |
|---|---|
| Aman | J = 1 |
| Seimbang | J dari perkiraan RAM, sisakan 25% RAM |
| Turbo (bawaan) | Kalibrasi penuh seperti 6.3 |
| Manual | Pengguna mengisi J dan W |

## 7. Gambar loading, progres, dan perkiraan waktu

### 7.1 Tampilan saat render

```text
+------------------------------------------------------------+
|  [ GAMBAR LOADING BERGERAK ]     Batch: imlek-2027         |
|                                  12 / 40 selesai, 0 gagal  |
|  [##########----------------------] 31%                    |
|  Berjalan 00:14:20 | Sisa 00:31:05 | Selesai +- 15.42 WIB  |
|  J=4 | CPU 92% | GPU 71% | NVENC 88% | RAM 9,8 GB          |
+------------------------------------------------------------+
| id        | status | progres | fps  | sisa  | encoder      |
| lampion-a | jalan  | 64%     | 12,4 | 02:10 | h264_nvenc   |
| bulan     | jalan  | 12%     |  9,8 | 06:44 | h264_nvenc   |
+------------------------------------------------------------+
          [ Jeda ]  [ Batalkan job ]  [ Batalkan semua ]
```

Angka di atas hanya contoh tata letak.

### 7.2 Gambar loading

- Ada gambar bergerak bawaan (GIF atau SVG ringan).
- Pengguna bisa menggantinya: PNG, GIF, WebP, atau SVG, maksimal 2 MB, lewat form atau `loading.*` di ZIP.
- SVG dari pengguna ditampilkan sebagai gambar, tidak dijalankan skripnya.
- Berubah menjadi tanda selesai atau gagal di akhir.
- Tidak pernah masuk ke video hasil.

### 7.3 Perkiraan waktu

| Saat | Cara hitung |
|---|---|
| Sebelum render | `cli --estimasi` per job, lalu simulasikan antrean dengan J slot |
| Sebelum ada data | Tulis "menghitung...", jangan angka karangan |
| Selama render | Sisa frame dibagi rata-rata bergerak fps 30 detik terakhir |
| Batch | Simulasi antrean memakai sisa waktu tiap job aktif dan job yang menunggu |
| Koreksi | Rasio waktu nyata terhadap perkiraan dipakai untuk job berikutnya |

Tampilkan waktu berjalan, sisa waktu, dan jam selesai dalam zona waktu browser. Perbarui tiap 1 detik.
Target: selisih maksimal 15% setelah 10% batch selesai.

### 7.4 Format kemajuan dari CLI (`--json`)

Satu objek per baris di stdout:

```json
{"tipe":"mulai","total_frame":600,"encoder":"h264_nvenc","renderer":"<nama GPU>","worker":2}
{"tipe":"progres","frame":120,"total":600,"fps":12.4,"sisa_detik":38.7}
{"tipe":"peringatan","pesan":"..."}
{"tipe":"selesai","path":"video/lampion-a.mp4","detik":48.2}
{"tipe":"galat","pesan":"...","bisa_diulang":true}
```

## 8. Item pekerjaan

| ID | Prioritas | Pekerjaan | Kriteria lulus |
|---|---|---|---|
| CB-00 | P0 | Gerbang: jalankan C-00 di Colab CPU dan T4 | Waktu, RAM, renderer, encoder dilaporkan dan pemilik setuju lanjut |
| CB-01 | P0 | Fitur Cargo `cli` tanpa Tauri dan WebKitGTK | Build berhasil di Linux; semua tes Windows tetap lulus |
| CB-02 | P0 | Alur rilis membuat `stockmotion-linux-x64` dan SHA-256 | Jalan di runtime Colab baru tanpa kompilasi |
| CB-03 | P0 | `cli --json` dan `--thread` | Ada tes format; keluaran tanpa `--json` tidak berubah |
| CB-04 | P0 | `SM_BROWSER_ARGS` dan flag [Vulkan untuk Chrome di Colab](https://developer.chrome.com/docs/web-platform/webgpu/colab-headless) | Renderer tercatat; bila SwiftShader atau llvmpipe, tampil "CPU" |
| CB-05 | P0 | Buka batas worker sesuai mesin | Core dan RAM menentukan batas; aplikasi Windows tidak berubah |
| CB-06 | P0 | Sel pasang: unduh rilis, verifikasi, pasang Chrome, FFmpeg, font | "Run all" berhasil; checksum salah ditolak |
| CB-07 | P0 | Loader dan validasi batch JSON, CSV, ZIP | Tes untuk tiap aturan di 5.6 |
| CB-08 | P0 | Penjadwal antar job dengan retry dan isolasi | 40 job contoh selesai; 1 job rusak tidak menghentikan yang lain |
| CB-09 | P0 | Gambar loading, progres, sisa waktu | Sesuai bagian 7 |
| CB-10 | P0 | `status.json` dan lanjutkan | Sesi diputus di tengah, dijalankan lagi, job selesai tidak diulang |
| CB-11 | P1 | Kalibrasi Turbo | Total fps tidak lebih rendah dari mode Aman; hasil tercatat |
| CB-12 | P1 | Simpan ke Google Drive (pilihan) | Hasil dan status tetap ada setelah runtime dihapus |
| CB-13 | P1 | Laporan dan unduh ZIP | `laporan.csv` cocok dengan hasil ffprobe |
| CB-14 | P1 | `colab/README.md` untuk pemula | Orang baru bisa menjalankan hanya dengan README |
| CB-15 | P2 | Mode Web berkata sandi | Hanya aktif setelah centang compute units; tanpa login ditolak |
| CB-16 | P2 | Gambar loading sendiri di aplikasi Windows | Bisa diganti; tidak masuk video |

Berkas baru: `colab/app.py`, `colab/loader.py`, `colab/probe.py`, `colab/scheduler.py`, `colab/progress.py`, `colab/ui.py`, `colab/requirements.txt`, `colab/contoh-batch/`, `colab/tes/`.

## 9. Alur pengguna

1. Buka notebook, pilih runtime T4 atau L4 bila tersedia.
2. Klik **Run all**. Sel diagnosa menampilkan CPU, RAM, GPU, encoder, dan versi.
3. Unggah ZIP atau pilih folder Drive.
4. Periksa tabel job, setelan, mode, dan perkiraan waktu.
5. Klik **Render Semua**. Gambar loading dan progres tampil.
6. Unduh ZIP hasil atau ambil dari Drive.
7. Klik **Matikan runtime** agar compute units tidak terbuang.

## 10. Keamanan dan mutu

- Kode animasi dianggap tidak tepercaya: jalankan Chrome sebagai pengguna bukan root dengan sandbox. `SM_NO_SANDBOX` hanya bila terbukti perlu, dengan peringatan.
- Blokir jaringan animasi tetap aktif dan diuji di Colab.
- Tidak ada token atau kata sandi tersimpan di notebook. Drive hanya dipasang bila dipilih.
- Pengguna diberi tahu bahwa berkasnya diproses di server Google.
- Tiap video diperiksa dengan `cli --cek` sebelum ditandai `selesai`.
- Render GPU bisa berbeda beberapa piksel dari CPU. Satu job tidak boleh dilanjutkan di renderer berbeda.
- Banyak variasi yang mirip berisiko ditolak Adobe Stock. Tampilkan peringatan bila beberapa job hampir sama.

## 11. Urutan kerja dan rilis

| Tahap | Isi | Lulus bila | Usulan versi |
|---|---|---|---|
| 0 | CB-00 | Angka disetujui pemilik | tanpa rilis |
| 1 | CB-01 sampai CB-06 | Satu video 4K selesai di Colab T4 | minor baru |
| 2 | CB-07 sampai CB-10 | 40 job selesai dengan progres dan resume | minor baru |
| 3 | CB-11 sampai CB-14 | Kecepatan terukur dan README teruji | patch |
| 4 | CB-15, CB-16 | Disetujui pemilik | patch |

Nomor versi mengikuti tag terbaru di repo. Jangan menimpa rilis.

## 12. Uji wajib

| ID | Uji | Lulus bila |
|---|---|---|
| U-01 | Contoh 10 detik 1080p30 di Colab CPU | Video lolos `cli --cek` |
| U-02 | 4K60 10 detik di Colab T4 | Renderer dan encoder tercatat |
| U-03 | 40 job campuran | Semua berstatus `selesai` atau `gagal` dengan alasan |
| U-04 | Putus runtime di 50% lalu lanjut | Tidak ada frame hilang atau ganda |
| U-05 | Mode Aman vs Turbo, batch sama | Waktu total, RAM, VRAM, CPU, GPU dicatat |
| U-06 | GPU tanpa NVENC atau NVENC digagalkan | Pindah ke CPU dengan pemberitahuan |
| U-07 | ZIP berbahaya (path keluar folder) | Ditolak |
| U-08 | Animasi meminta berkas internet | Diblokir dan dilaporkan |

## 13. Risiko

| Risiko | Penanganan |
|---|---|
| Runtime dengan core sedikit membuat render serentak tidak lebih cepat | Kalibrasi memilih J kecil; laporkan apa adanya |
| Frame lambat dipindah dari GPU ke program | Ukur waktu tangkap per frame; uji WebCodecs bila menjadi batas |
| Beberapa proses Chrome saling mengganggu pembersihan profil | Tes paralel khusus sebelum CB-08 dinyatakan lulus |
| Compute units habis di tengah | Status tersimpan di Drive, lanjut di sesi berikutnya |
| Aturan Colab berubah | Baca FAQ sebelum tiap rilis |

## 14. Belum diuji

Seluruh fitur di dokumen ini. Belum ada angka kecepatan di Colab untuk versi 0.9.9, sehingga PRD ini tidak menjanjikan berapa kali lebih cepat.

## 15. Status pengerjaan (1 Januari 2027, kode 5004f4c)

Fakta di bagian 2 sudah dicocokkan dengan kode: sesuai.

| ID | Status | Bukti |
|---|---|---|
| CB-00 | Sebagian: angka diterima, renderer T4 dicek ulang, menunggu persetujuan | Bagian 16 |
| CB-01 | Belum | `src-tauri/Cargo.toml` masih mewajibkan Tauri |
| CB-02 | Belum | `.github/workflows/release.yml` hanya membuat ZIP Windows |
| CB-03 | Belum | `src-tauri/src/main.rs` tidak punya `--json` atau `--thread` |
| CB-04 | Belum | `browser.rs` tidak punya `SM_BROWSER_ARGS` atau flag Vulkan |
| CB-05 | Belum | `engine.rs`, `auto_workers`: maksimal 6, manual 8 |
| CB-06 | Sebagian | Notebook memasang Chrome, FFmpeg, font; masih kompilasi dari sumber, tanpa checksum |
| CB-07 s.d. CB-14 | Belum | Berkas `colab/app.py` dan kawan-kawan belum ada |
| CB-15, CB-16 | Belum | - |
| U-01 s.d. U-08 | Belum | - |

Coba jalan notebook di kontainer Linux (2 inti, tanpa GPU, **bukan Colab**): sel selain pemasangan apt berjalan;
build v0.9.9 270 detik; contoh 1080p30 10 detik selesai 18,2 detik (gelombang) dan 41,7 detik (tahun baru),
encoder libx264. Render 4K60, sel pemasangan apt, dan GPU belum dicoba.

Catatan untuk CB-00 di T4: v0.9.9 belum memakai flag Vulkan (CB-04), jadi gambar frame bisa saja tetap
dikerjakan CPU walau GPU tersedia. Baris "Gambar oleh" di hasil menunjukkan yang sebenarnya.

## 16. Hasil CB-00 (dijalankan pemilik di Colab, 1 Januari 2027, v0.9.9)

Klip 10 detik, waktu dalam detik. Runtime CPU: Xeon 2,20 GHz, 2 inti, RAM 13,6 GB. Runtime T4: Xeon 2,00 GHz, 2 inti,
RAM 13,6 GB, driver 580.82.07.

| Klip | Colab CPU | RAM puncak (GB) | Colab T4 | RAM puncak (GB) | T4 lebih cepat |
|---|---|---|---|---|---|
| gelombang 1080p30 | 62,7 | 1,92 | 40,6 | 2,04 | 1,5x |
| gelombang 4K60 | 401,3 | 9,57 | 231,5 | 2,90 | 1,7x |
| tahun-baru-2027 1080p30 | 172,1 | 2,01 | 107,9 | 2,30 | 1,6x |
| tahun-baru-2027 4K60 | 1071,5 | 10,53 | 751,7 | 3,07 | 1,4x |

- Encoder: CPU memakai libx264, T4 memakai h264_nvenc. Di keduanya frame digambar CPU.
- Pembanding di T4, gelombang 1080p30 dengan `--cpu` (libx264): 59,1 detik.
- Waktu build: 797 detik (CPU) dan 563 detik (T4).
- Sandbox Chrome tidak jalan di kedua runtime; uji dilakukan dengan `--no-sandbox` sebagai pengguna bukan root.
- Renderer WebGL: "tidak ada". Notebook saat itu tidak memasang `libnvidia-gl`, jadi belum bisa disimpulkan T4 tidak
  bisa menggambar. Dicek ulang dengan `colab/Cek_GPU.ipynb`.
- Pembanding laptop pemilik (`hasil-uji/benchmark-4k60.json`, v0.9.7, AMD Athlon Silver 3050U, h264_amf):
  gelombang 4K60 10 detik 230,6 detik, setara Colab T4.


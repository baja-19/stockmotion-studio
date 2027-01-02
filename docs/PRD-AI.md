# PRD-AI: peta proyek dan daftar kekurangan

Diperiksa dari kode pada 2 Jan 2027 (v0.10.5). Bila berbeda dengan kode, kode yang benar: perbaiki baris yang salah di sini pada commit yang sama.

## 0. Aturan kerja (hemat token)

1. Ikuti `CLAUDE.md`. Sesudah itu berkas ini, lalu HANYA fungsi yang disebut pada item yang dikerjakan.
2. Baca per fungsi, jangan per berkas (`engine.rs` panjang dan barisnya lebar):
   `sed -n '/^pub fn render(/,/^}/p' src-tauri/src/engine.rs`
   Cari dulu: `grep -n 'fn nama' src-tauri/src/*.rs`
3. Jangan dibuka untuk pekerjaan Colab: `ui/`, `editor/`, `app.rs`, `studio.rs`, `v5.rs`, `db.rs`, `monitor.rs`, `pdh.rs`, `win.rs`, `*.bat` (aplikasi Windows).
4. Edit bagian yang perlu saja. Jangan cetak ulang berkas.
5. Satu item = satu commit. Jawaban akhir hanya tabel di bagian 7 dan daftar berkas berubah.
6. Saring keluaran build dan tes: `... 2>&1 | grep -E 'error|warning: unused|FAIL|gagal|test result' | head -30`

## 1. Proyek dalam 5 baris

Animasi HTML/JS menjadi video. Mesin Rust menggerakkan Chrome headless (CDP) dengan jam virtual, mengambil tiap frame, dan menyalurkannya ke FFmpeg. Video dirender per potongan 2 detik lalu digabung tanpa encode ulang. Dua produk dari kode yang sama: aplikasi Windows (fitur `app`) dan mesin Linux (fitur `cli`) untuk Colab. Fokus dokumen ini: Linux/Colab.

## 2. Peta kode

| Berkas | Isi | Fungsi penting |
|---|---|---|
| `src-tauri/src/main.rs` | pintu CLI, keluaran JSON | `cli`, `retryable` |
| `src-tauri/src/engine.rs` | rencana, render, encoder, gabung | `normalize`, `encode_args`, `encode_args_nv12`, `nv12_allowed`, `encoder_fps`, `calibrate`, `render`, `on_cpu`, `spec`, `auto_workers` |
| `src-tauri/src/browser.rs` | Chrome lewat CDP | `Worker::{open, frame, seek, nv12_ready, nv12, nv12_done}`, `gpu_flags`, `extra_flags` |
| `src-tauri/src/runtime.js` | disuntik ke animasi: jam virtual, NV12 | `seek`, `solo`, `pengubah`, `window.__motion` |
| `src-tauri/src/ffmpeg.rs` | proses FFmpeg | `pick_encoder`, `Encoder`, `concat`, `concat_scaled` |
| `src-tauri/src/server.rs` | HTTP lokal: halaman, aset, frame NV12 | `add_frames`, `serve` |
| `src-tauri/src/quality.rs` | periksa hasil | `analyze` |
| `colab/massal.py` | antrean batch, paralel, ulang, Drive, tampilan | `muat`, `sesuaikan`, `argumen`, `render_massal`, `angka_mesin`, `tampilan`, `siapkan` |
| `colab/Render_Massal_v2.ipynb` | notebook pengguna; mengunduh `massal.py` dari `main` | |
| `tes/render.test.js` | tes mesin ujung ke ujung | `render(nama, argumen, env, cpu)` |
| `colab/diagnosa.py` | K1/K2: matriks NVENC dan catatan FFmpeg dari biner rilis; notebook `Diagnosa_8K.ipynb` | `diagnosa`, `render` |
| `colab/tes/` | tes Python (25) | |

## 3. Alur satu job

1. `massal.py` `argumen()` menjalankan `stockmotion cli file.html --json ...` sebagai user `sm`. Satu job = satu proses.
2. `normalize` memeriksa batas.
3. `calibrate`: `pick_encoder` → buka 2 Chrome → `random_access_ok` → sampel frame → encode percobaan. Hasil ke `plan.json`.
4. `render`: tiap worker ambil 1 potongan. `nv12_allowed` dan `nv12_ready` benar → jalur NV12; selain itu JPEG.
5. Frame → antrean 3 → stdin FFmpeg → `segNNNNN`.
6. `concat_scaled` → `ffprobe` memeriksa jumlah frame dan ukuran → folder kerja dihapus.

Dua jalur frame:

| | NV12 (cepat) | JPEG (cadangan) |
|---|---|---|
| Syarat | Linux, `*_nvenc` atau `SM_NV12=1`, MP4/MOV H.264/H.265, lebar kelipatan 4, tanpa alpha/supersample/dither/blur, satu canvas penuh + `motion.renderFrame` | selalu bisa |
| Jalan | shader WebGL2 → `readPixels` → POST `/nv12/<id>` | `toDataURL` JPEG 0.97 (atau `Page.captureScreenshot`) → base64 lewat CDP |
| Konversi warna | di GPU | `scale` lanczos di CPU |

## 4. Yang tidak boleh rusak

1. Resolusi, fps, jumlah frame, dan mutu tidak turun diam-diam. Perubahan mutu butuh izin pemilik.
2. Render deterministik: seed sama = hasil sama.
3. Lanjut sesudah jeda/crash: potongan jadi tidak diulang, tidak ada frame hilang atau ganda.
4. Galat `Kode ...` tidak diulang.
5. NV12 gagal → JPEG, sebabnya ditulis di `info`.
6. Perilaku aplikasi Windows tidak berubah: perubahan mesin dibatasi `!cfg!(feature = "app")`.
7. Colab gratis: tampilan di dalam keluaran notebook; tanpa terowongan (ngrok, cloudflared) atau tautan Gradio.

## 5. Perintah

```bash
cd src-tauri && cargo build --release --no-default-features --features cli
SM_NO_SANDBOX=1 cargo test --release --no-default-features --features cli
cd .. && SM_NO_SANDBOX=1 SM_BIN="$PWD/src-tauri/target/release/stockmotion" node tes/render.test.js
python3 -m unittest discover -s colab/tes
```

Satu render: `stockmotion cli a.html --res 3840x2160 --fps 60 --durasi 2 --format mp4-h265 --json`

| Variabel | Guna |
|---|---|
| `SM_NV12=1/0` | paksa / matikan NV12 |
| `SM_ENC_FPS=n` | paksa laju encoder (uji) |
| `SM_NO_SANDBOX=1` | bila berjalan sebagai root |
| `SM_BROWSER_ARGS` | flag Chrome; tanpa GPU untuk NV12: `--use-angle=swiftshader --enable-unsafe-swiftshader` |
| `SM_FAKE_GPU`, `SM_GPU_FAIL_AT`, `SM_FREE_BYTES` | uji kegagalan |

Tanpa GPU, angka kecepatan lokal tidak mewakili T4. Jangan dilaporkan sebagai hasil.

## 6. Kekurangan (kerjakan berurutan)

### K1 [P0] 8K144 jatuh ke CPU, sebabnya belum diketahui
- Gejala (T4, v0.10.5): sekitar 1,0 fps, NVENC 0%, CPU 99%.
- Dugaan: `hevc_nvenc` ditolak. Belum dibuktikan.
- Lihat: `ffmpeg::pick_encoder` (uji di 25 fps, bukan laju asli; gagal = diam-diam pindah ke CPU), `calibrate`, `on_cpu`, cabang galat di akhir `render`.
- Kerjakan: di T4 jalankan encode 3 frame `hevc_nvenc` 7680x4320 pada 30/60/120/144, simpan stderr asli. Bandingkan dengan argumen dari `encode_args`.
- Lulus: pesan galat asli tercatat, atau terbukti NVENC menerima dan jalur mesin yang salah ditemukan. Rinci: PRD-Render-Studio §11.1.
- Alat: `colab/Diagnosa_8K.ipynb`. Belum dijalankan di T4, jadi sebab belum diketahui.

### K2 [P0] Saat encoder CPU, jalur NV12 ikut mati
- Bukti: `nv12_allowed` mensyaratkan `_nvenc`. Cadangan menjadi JPEG + `libx265 -preset medium` 10-bit (`encode_args`, cabang `"h265"`).
- Kerjakan: ukur dulu dengan `SM_NV12=1 SM_FAKE_GPU=1` (encoder dipaksa ke CPU, gambar tetap di GPU). Jangan pakai `--cpu`: itu memindahkan gambar ke CPU juga. Bila lebih cepat, izinkan NV12 untuk encoder CPU di Linux.
- Jangan ganti preset atau CRF x265 tanpa izin.
- Pengukur sebelum/sesudah ada di `Diagnosa_8K.ipynb`. Mesin belum diubah.
- Lulus: fps sebelum/sesudah di T4, SSIM terhadap jalur JPEG minimal 0,99.

### K3 [P0] Persiapan 11–43 dtk per video
- Bukti: satu proses per job; `calibrate` selalu membuka 2 Chrome dan `random_access_ok` mengambil 12 frame penuh; lalu sampel dan 2 encode percobaan.
- Kerjakan: ukur tiap langkah (buka Chrome, muat, uji akses, encode percobaan); buang atau cache yang terbesar; lalu mode layanan dengan Chrome hangat.
- Lulus: `siapkan` di bawah 3 dtk mulai job ke-2. Rinci: §11.3, §11.5.

### K4 [P1] GPU menganggur menunggu per frame
- Bukti: `readPixels` sinkron di `pengubah`; paling banyak 1 POST berjalan; 1 panggilan CDP per frame. T4: GPU 9%, NVENC 18%, CPU 95%.
- Kerjakan: PBO + `fenceSync` 3 slot, render per kelompok 30 frame. Rinci: §11.2.
- Lulus: `framemd5` identik; pertahankan hanya bila minimal 10% lebih cepat.

### K5 [P1] Banyak animasi tidak mendapat NV12
- Bukti: `solo` mensyaratkan satu canvas tepat W x H tanpa elemen lain; DOM/CSS selalu JPEG. `--blur`, supersample, alpha juga mematikan.
- Kerjakan: tulis sebab "jalur JPEG" di `info`; hitung berapa motion pengguna yang terkena sebelum membuat jalur baru.
- Lulus: tiap job menyebut jalur dan sebabnya.

### K6 [P1] Batas resolusi, fps, durasi, ukuran
- Bukti: `normalize` 600 dtk, 144 fps, sisi 7680; `muat` 60 dtk; `ekstrak` 500 MB.
- Lulus: batas baru hanya setelah K1–K2, dengan cek disk di depan. Rinci: §11.4.

### K7 [P1] Tidak bisa tarik-lepas dan menambah antrean saat berjalan
- Bukti: tampilan = tabel dari `massal.py`; antrean ditetapkan saat `muat`.
- Kerjakan: antrean hidup, lalu panel di keluaran notebook. Rinci: §11.6–11.8.

### K8 [P2] CI tidak menjalankan tes Python
- Bukti: `.github/workflows/` tidak memanggil `colab/tes`.
- Kerjakan: tambah langkah `python3 -m unittest discover -s colab/tes` di job Linux `release.yml`.

(§ = bagian di `docs/PRD-Render-Studio.md`; baca hanya bagian yang dirujuk.)

## 7. Format laporan

| Item | Berkas berubah | Tes | Sebelum (T4) | Sesudah (T4) | Belum diuji |
|---|---|---|---|---|---|

Tanpa akses T4: tulis "belum diukur", dan sertakan satu sel notebook untuk dijalankan pemilik.

## 8. Rilis

Push ke `main` membuat rilis bila versi baru. Naikkan versi di: `Cargo.toml`, `Cargo.lock`, `tauri.conf.json` (2 tempat), `ui/index.html`, `BACA-DULU.md`, `CHANGELOG.md`, `TAG` di `massal.py` beserta tesnya. `git fetch` dulu; bentrok = berhenti dan tanya; tanpa force push. Perubahan dokumen saja tidak menaikkan versi.

## 9. Angka acuan (T4, dari pemilik)

| Versi | Beban | Hasil |
|---|---|---|
| 0.10.2 | 10 motion 4K60 10 dtk | 1647 dtk |
| 0.10.3 | sama | 751 dtk (8,0 fps) |
| 0.10.5 | 8K144 10 dtk | sekitar 1,0 fps |

Target pemilik: 1 menit per video.

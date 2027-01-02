# PRD: Kinerja Render Massal di Colab T4

Tanggal: 2 Januari 2027. Basis: v0.10.2 (`main`). Pemilik menulis dalam bahasa Indonesia; laporkan dalam bahasa Indonesia yang pendek.

## 1. Masalah

Render 10 motion 4K (3840x2160), 60 fps, 10 detik (6.000 frame) terlalu lambat. GPU hampir menganggur.

## 2. Target

| Kode | Target | Catatan |
|---|---|---|
| T1 | 1 file (600 frame 4K60) di bawah 60 detik | Perlu 10 fps total |
| T2 | 10 file di bawah 10 menit | Akibat dari T1 |
| T3 | CPU, GPU, RAM dipakai setinggi mungkin | Ukuran suksesnya fps. Persentase pemakaian bukan target tersendiri |

Keinginan pemilik: CPU, GPU, dan RAM di atas 90%. Jangan mengejar angka itu dengan kerja sia-sia (mengisi memori, menambah proses yang hanya berebut inti). T1 belum terbukti bisa dicapai. Bila tidak bisa, laporkan angka terbaiknya apa adanya.

## 3. Data terukur di Colab T4 gratis (2 vCPU, RAM 12,7 GB, GPU 15 GB)

| Uji | Hasil |
|---|---|
| v1, 10 job | 36 mnt 53 dtk, sekitar 2,7 fps |
| v0.10.2, 10 job | 25 mnt 28 dtk, 3,9 fps |
| Serentak 2 | Dicoba otomatis, total tetap 35 megapiksel/detik, kembali ke 1 |
| Hambatan per frame (laporan batch) | tangkap 437 ms (rata-rata batch, termasuk masa 2 job) |
| Baca JPEG di CPU vs `mjpeg_cuvid` | 3,76 vs 3,66 fps; SSIM 0,9967. Tidak membantu |
| NVENC 4K, sumber sintetis | 69 fps |
| Pemakaian saat render | CPU 68-100%, GPU 0-2%, NVENC 0% pada layar, RAM 1,6-2,6 GB, RAM GPU 0-1 GB |

Angka GPU/NVENC 0% kadang tampil walau NVENC dipakai (`h264_nvenc`). Periksa dulu cara pengambilan sampelnya (`angka_mesin` di `colab/massal.py`).

## 4. Alur sekarang

1. Chrome menggambar canvas memakai GPU (ANGLE EGL). Ringan.
2. `canvas.toDataURL('image/jpeg', 0.97)` di halaman (`src-tauri/src/runtime.js`, `frame`). Baca balik GPU ke CPU, lalu kompres JPEG di CPU.
3. base64 lewat Chrome DevTools Protocol (`src-tauri/src/browser.rs`).
4. FFmpeg membaca JPEG, mengubah ke BT.709, mengirim ke NVENC (`src-tauri/src/engine.rs`, `encode_args`, `pipe`).

Langkah 2-4 dikerjakan 2 inti CPU. GPU menunggu.

## 5. Soal "CPU untuk file 1, GPU untuk file 2"

Tidak bisa begitu saja. GPU tidak bisa menjalankan HTML/JavaScript; setiap file tetap butuh Chrome di CPU. File kedua akan berebut 2 inti yang sama (sudah terukur: serentak 2 tidak menambah total). Yang mungkin adalah **membagi tahap**: gambar dan encode di GPU, CPU hanya mengatur, dengan sesedikit mungkin menyalin dan mengompres piksel.

Hybrid yang boleh diuji: satu job memakai NVENC, CPU sisa dipakai untuk pemeriksaan hasil dan salin ke Drive. Jangan menambah job libx264 di samping job NVENC kecuali terukur menaikkan total fps.

## 6. Rencana kerja

Kerjakan berurutan. Tiap tahap: ukur di T4 sebelum dan sesudah. Buang yang tidak menaikkan total fps minimal 10%.

### K-00 (P0): Ukur rincian per frame
- Sel notebook yang mengukur terpisah: gambar, baca balik (`getImageData` atau `readPixels`), kompres JPEG, transfer CDP, baca+konversi FFmpeg, encode NVENC.
- Pakai `__motion.bench` yang sudah ada (`runtime.js`), yang mengukur `jpegMs` dan `webcodecsMs` serta codec yang didukung.
- Terima bila: ada tabel ms per tahap dari T4. Tahap berikutnya dipilih dari tabel ini.

### K-01 (P0): WebCodecs di dalam Chrome
- Hipotesis: `VideoEncoder` dengan akselerasi perangkat keras menghapus JPEG, base64, dan FFmpeg decode.
- Risiko: Chrome di Linux umumnya tidak menyediakan encode NVIDIA. Cek `isConfigSupported` dengan `hardwareAcceleration: 'prefer-hardware'` di T4. Encoder perangkat lunak tidak dihitung berhasil kecuali terukur lebih cepat dengan mutu setara.
- Terima bila: dukungan terbukti ada atau tidak ada, dengan keluaran uji.

### K-02 (P0): Kirim piksel mentah, tanpa JPEG
- Halaman membaca RGBA lalu mengirim biner lewat WebSocket lokal ke mesin; FFmpeg `-f rawvideo -pix_fmt rgba` langsung ke `h264_nvenc` (konversi warna di GPU).
- 4K RGBA = 33 MB per frame, 332 MB/dtk pada 10 fps. Ukur apakah 2 inti sanggup.
- Wajib: warna keluaran tetap BT.709 rentang TV. Bandingkan dengan keluaran sekarang (SSIM minimal 0,98) dan periksa tag warna dengan ffprobe.
- Jaringan animasi tetap diblokir; WebSocket hanya ke 127.0.0.1.

### K-03 (P1): Tumpang tindih tahap
- Frame N+1 digambar saat frame N masih dibaca dan dikirim (antrean 2-3 frame, memori terbatas).
- `OffscreenCanvas` + Web Worker untuk kompres bila JPEG masih dipakai.
- Urutan frame wajib tetap sama.

### K-04 (P1): Serentak setelah beban CPU turun
- Ulangi uji 1, 2, 3 job. Pertahankan penurunan otomatis yang sudah ada.

### K-05 (P2): Pilihan cepat yang dipilih pengguna
- Gambar 1920x1080, keluaran 4K diperbesar di GPU. Wajib berlabel di layar dan laporan, tidak aktif secara bawaan. Ini menurunkan detail asli.
- Ukur juga 1080p60 asli.

### K-06 (P2): Mesin lebih besar
- Catat fps pada runtime dengan lebih banyak inti CPU atau di laptop pemilik. Jangan membeli apa pun tanpa izin.

### Bersih-bersih
- Hapus mode `SM_GPU_DECODE` (`encode_args`, `coba_gpu`, sel `UJI_GPU`): terbukti tidak lebih cepat dan memakan beberapa menit tiap Run all.

## 7. Batasan

- Jangan menulis ulang dari nol. Satu commit per item, dengan tesnya.
- Jangan menurunkan resolusi, fps, atau mutu diam-diam.
- Klaim "lebih cepat" wajib disertai angka sebelum dan sesudah di T4. Tanpa itu tulis "belum diukur".
- Jangan menyatakan sudah diuji jika belum. "Lulus di Windows" hanya bila dijalankan di Windows.
- Perubahan khusus mesin Linux; aplikasi Windows tidak berubah.
- Jangan menyiasati aturan Google Colab (termasuk memakai banyak akun).
- Repo publik: jangan commit token, kata sandi, data pengguna, atau video.
- Minta izin sebelum menambah dependensi, memasang perangkat lunak, atau menghapus data pengguna.
- `git fetch` sebelum push. Bila bentrok, berhenti dan tanya. Jangan force push.

## 8. Cara menguji

```
python3 colab/tes/test_massal.py
cargo test --release --no-default-features --features cli   # di src-tauri
SM_BIN=<mesin> node tes/render.test.js
```
Di T4: buka `colab/Render_Massal_v2.ipynb`, unggah ZIP 10 motion 4K60, catat waktu total, fps, dan `metrik.csv`.

Rilis: naikkan versi di `Cargo.toml`, `Cargo.lock`, `tauri.conf.json` (termasuk judul jendela), `ui/index.html`, `BACA-DULU.md`, `CHANGELOG.md`, dan `TAG` di `colab/massal.py`. Push ke `main` membuat rilis otomatis.

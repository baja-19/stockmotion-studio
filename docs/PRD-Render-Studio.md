# PRD: Render Studio (mesin render cepat dan tampilan antrean di Colab)

Tanggal: 2 Januari 2027. Basis: v0.10.5, commit `269f43a`. PRD ini menggantikan urutan kerja `docs/PRD-Kinerja-Render.md` untuk mesin Linux/Colab. Pemilik menulis dalam bahasa Indonesia; laporkan dengan bahasa Indonesia yang pendek.

## 0. Aturan untuk AI

1. Baca `CLAUDE.md`, `BACA-DULU.md`, `PRD-UPGRADE.md`, lalu berkas ini.
2. Kerjakan berurutan menurut ID di bagian 8. Satu commit per item, dengan tesnya.
3. Jangan menulis ulang dari nol. Perubahan hanya untuk mesin Linux; aplikasi Windows tidak berubah.
4. Klaim "lebih cepat" wajib disertai angka sebelum dan sesudah di Colab T4. Tanpa itu tulis "belum diukur".
5. Bila tidak punya akses ke Colab T4, katakan begitu, siapkan sel uji, dan minta pemilik menjalankannya. Jangan mengarang angka.
6. Jangan menurunkan resolusi, FPS, codec, atau mutu diam-diam.
7. `git fetch` sebelum push. Bila bentrok, berhenti dan tanya. Jangan force push.
8. Minta izin sebelum menambah dependensi, membeli layanan, atau menghapus data pengguna. Repo publik: jangan commit token, data pengguna, atau video.

## 1. Tujuan

Urutan prioritas: **kecepatan render**, lalu keandalan, lalu tampilan.

1. Render cepat pada resolusi, FPS, dan durasi apa pun yang sanggup ditangani perangkat keras.
2. Setelah satu batch selesai, pengguna bisa menambah batch lain tanpa menyiapkan mesin lagi.
3. Tarik dan lepas berkas, dengan daftar bergaya Google Drive.
4. Data pemakaian CPU, RAM, GPU, NVENC, RAM GPU, dan jumlah frame per detik.

## 2. Data terukur (Colab T4 gratis: 2 vCPU, RAM 12,7 GB, GPU 15 GB)

| Uji | Versi | Hasil |
|---|---|---|
| 10 x 4K60 10 dtk (6.000 frame) | v0.10.2 | 1647 dtk, 3,6 fps |
| sama | biner uji NV12 | 833 dtk, 7,2 fps |
| sama | v0.10.3 | 751 dtk, 8,0 fps; CPU 95%, GPU 9%, NVENC 18% |
| 5 x 8K144 10 dtk (7.200 frame) | v0.10.4 | 0,3 fps, GPU 0%, RAM 11,3 GB (dihentikan) |
| sama | v0.10.5 | 1,0 fps, CPU 99%, GPU 35%, **NVENC 0%**, RAM 4,5 GB, RAM GPU 2,8 GB (572 frame dalam 10 menit, belum selesai) |

Rincian v0.10.3 per video 4K60 (600 frame):

| Bagian | Nilai |
|---|---|
| Total per video | 60 sampai 125 dtk, umumnya 70 sampai 78 |
| Siapkan (sebelum frame pertama dirender) | 11 dtk (video pertama), 23 sampai 43 dtk (lainnya) |
| Gambar | 0 sampai 5 ms per frame |
| Tangkap (konversi NV12 + baca balik + tunggu kirim) | 64 sampai 153 ms per frame |
| Transfer | 3 sampai 6 ms per frame |

Catatan: "gambar" mungkin hanya waktu perintah GPU dikirim; waktu GPU sebenarnya bisa ikut terhitung di "tangkap". Belum dipisahkan.

## 3. Diagnosis

| Gejala | Yang diketahui | Yang belum diketahui |
|---|---|---|
| 8K144 hanya 1 fps | NVENC 0% dan CPU 99%. Dugaan: `hevc_nvenc` ditolak lalu memakai `libx265` di CPU. | Pesan galat FFmpeg yang sebenarnya. Bisa terjadi di `pick_encoder` (tanpa pemberitahuan) atau di kalibrasi. |
| Siapkan 23 sampai 43 dtk | Kalibrasi membuka 2 Chrome, menggambar sampel, mencoba encoder, tiap job. Pemeriksaan video sebelumnya berjalan bersamaan. | Pembagian waktu di antara keduanya. |
| Tangkap 64 sampai 153 ms | `readPixels` dipanggil sinkron di `runtime.js` (`pengubah`). | Porsi tunggu GPU, salin, dan kirim HTTP. |

## 4. Anggaran waktu

| Profil | Frame per video 10 dtk | Piksel dibanding 4K60 | Target awal |
|---|---|---|---|
| 1080p60 | 600 | 0,25 | di bawah 25 dtk |
| 4K60 | 600 | 1 | di bawah 60 dtk (siapkan 5 dtk atau kurang, 90 ms per frame atau kurang) |
| 4K144 | 1440 | 2,4 | diukur dulu |
| 8K144 | 1440 | 9,6 | diukur dulu; tidak mungkin di bawah 1 menit bila kecepatan per piksel sama seperti sekarang |

Target ini belum terbukti. Bila tidak tercapai, laporkan angka terbaik apa adanya.

## 5. Arsitektur

```
Notebook (satu sel, tampilan di dalam output Colab)
  Panel: tarik-lepas, antrean, grafik mesin
        | google.colab.output.register_callback (tanpa server web, tanpa tunnel)
  Penjadwal Python (colab/studio.py)
    antrean.json (tahan restart) | pemantau mesin | penyalin ke Drive | pemeriksa
        | JSON lewat stdin/stdout
  Mesin Rust mode layanan (`stockmotion cli --layanan`), hidup selama runtime
    Chrome hangat (dipakai ulang antar job)
    [Gambar di GPU] -> [RGB ke NV12 di GPU] -> [cincin 3 PBO + fenceSync]
    -> [kirim biner, berurutan] -> [FFmpeg rawvideo] -> [NVENC]
```

Prinsip:
1. Piksel tidak dikompresi dan tidak dikonversi di CPU.
2. Tiap tahap tumpang tindih; antrean terbatas (2 sampai 3 frame) agar memori tetap.
3. Biaya sekali saja (buka Chrome, uji encoder, panaskan) dibayar sekali per runtime, bukan per job.
4. Yang tidak perlu untuk hasil (perkiraan waktu, uji berulang) tidak dijalankan di mode massal.
5. Dua inti CPU diutamakan untuk jalur frame. Pekerjaan lain menunggu atau memakai GPU.

Batasan Colab gratis: tampilan wajib berada di notebook. FAQ Colab melarang "bypassing the notebook UI to interact primarily via a web UI" pada runtime gratis, jadi dilarang memakai ngrok, cloudflared, Gradio share, atau server web publik.

## 6. Tampilan (seperti Google Drive)

- Area tarik-lepas untuk `.html`, `.zip`, dan folder; tombol pilih berkas sebagai cadangan.
- Daftar berkas: gambar kecil, nama, resolusi, FPS, durasi, status, bar progres, ukuran, tombol unduh/buka di Drive.
- Pengaturan per berkas dan "terapkan ke semua": resolusi, FPS, durasi, codec.
- Bisa menambah berkas saat render berjalan. Setelah antrean habis, panel tetap menunggu berkas baru.
- Aksi: jeda, lanjut, batal, ulangi yang gagal, pindah urutan.
- Bila perubahan otomatis dilakukan (H.265 di atas 4096, preset, cadangan CPU), tampil sebagai label pada berkas **sebelum** render, dengan alasannya.
- Panel diperbarui sebagian (bukan seluruh HTML), paling sering 1 kali per detik, tanpa animasi berat.
- Berkas besar dikirim bertahap (potongan 256 KB) dengan progres.

## 7. Data mesin

Sampel tiap 1 detik: CPU per inti, RAM, GPU, NVENC (`nvidia-smi dmon` atau `--query-gpu`), RAM GPU, disk, frame selesai dalam detik itu, fps rata-rata, ms per tahap, encoder yang dipakai.

Tampil: angka sekarang, grafik 5 menit terakhir (SVG ringan), dan ringkasan per job (rata-rata, puncak, fps). Simpan `metrik.csv` dan `laporan.csv`. Persentase pemakaian bukan target; ukuran sukses adalah fps.

## 8. Rencana kerja

### P0, kecepatan dan keandalan

**R-00 Diagnosis 8K.** Sel yang menjalankan `ffmpeg ... -c:v hevc_nvenc` pada 7680x4320 dengan laju 144, 120, 60, `-tier main` dan `high`, beberapa bitrate, dan mencetak pesan galat lengkap, versi driver, versi FFmpeg. Mesin menulis encoder terpilih dan sebab penolakan ke log dan layar **sebelum** render.
Lulus bila: sebab NVENC 0% diketahui dari keluaran T4.

**R-01 NVENC untuk 8K.** Perbaiki menurut hasil R-00. Kemungkinan: parameter encoder, paket FFmpeg lain, `hwupload_cuda`, atau batas perangkat keras. Dilarang memakai encoder CPU diam-diam: bila perkiraan waktu CPU lebih dari 10 kali GPU, berhenti dan tanya pengguna.
Lulus bila: 8K berjalan dengan NVENC di atas 0% dan fps tercatat, atau terbukti tidak didukung beserta galatnya.

**R-02 Baca balik asinkron.** Di `runtime.js`: `readPixels` ke `PIXEL_PACK_BUFFER`, `fenceSync`, cincin 3 buffer, `getBufferSubData`. Frame N+1 dan N+2 digambar sambil N ditunggu. Urutan frame tetap.
Lulus bila: fps 4K60 naik minimal 10% di T4, SSIM minimal 0,98 terhadap v0.10.5, jumlah frame tepat.

**R-03 Rincian waktu yang benar.** Ukur terpisah: waktu GPU gambar (`EXT_disjoint_timer_query_webgl2` bila ada), konversi, baca balik, kirim, tulis ke FFmpeg.
Lulus bila: ada tabel ms per tahap untuk 4K60 dan 8K144.

**R-04 Siapkan 5 detik atau kurang.** Di mode massal: satu Chrome hangat, uji encoder di-cache per (codec, resolusi, FPS), tanpa sampel perkiraan, uji acak-akses hanya bila perlu (minimal 3 titik). Pemeriksaan hasil tidak boleh memperlambat job berikutnya: pakai NVDEC (pastikan benar terpakai), atau `nice`, atau jalankan setelah antrean habis. Pilih yang terukur tercepat.
Lulus bila: "siapkan" job ke-2 dan seterusnya 5 dtk atau kurang.

**R-05 Transport.** Bandingkan HTTP POST per frame dengan WebSocket biner persisten ke 127.0.0.1. Pertahankan hanya bila total fps naik minimal 10%.

**R-06 WebCodecs.** Jalankan `colab/Ukur_Kinerja.ipynb` yang sudah ada. Pakai hanya bila encoder perangkat keras terbukti didukung dan lebih cepat.

### P0, berapa pun ukurannya

**R-07 Buka batas.** Sekarang: `massal.py` membatasi 7680, 144 FPS, 60 dtk, ZIP 500 MB; `engine.rs` membatasi 600 dtk, 144 FPS, 7680. Naikkan menjadi: sisi sampai 8192 (batas HEVC NVENC; di atasnya ditolak dengan alasan), FPS 1 sampai 240, durasi sampai 4 jam. Render per potongan dengan lanjut setelah putus; potongan jadi disalin ke Drive bila durasi panjang; cek ruang disk sebelum mulai.
Lulus bila: tes batas, tes lanjut setelah proses dimatikan, dan satu render 30 menit 1080p30.

### P1, antrean dan tampilan

**R-08 Mesin mode layanan.** `stockmotion cli --layanan`: menerima job JSON per baris, mengirim kejadian progres, tidak keluar setelah job selesai. Worker bermasalah dimulai ulang.
**R-09 Penjadwal dan antrean.** `colab/studio.py`: tambah, jeda, batal, ulangi, lanjut setelah restart dari Drive.
**R-10 Panel tarik-lepas.** Sesuai bagian 6, di `colab/Render_Studio.ipynb`.
**R-11 Data mesin.** Sesuai bagian 7.
`Render_Massal_v2.ipynb` tetap berfungsi sampai R-10 lulus.

### P2, opsional, harus dipilih pengguna

**R-12 Mode cepat.** Gambar di resolusi lebih rendah lalu diperbesar di GPU. Tidak aktif secara bawaan, berlabel di layar, laporan, dan nama berkas.
**R-13 Mesin lebih besar.** Serentak lebih dari 1 hanya bila inti lebih dari 2 dan total fps terukur naik.

## 9. Cara menguji

Lokal (tanpa GPU):
```
python3 colab/tes/test_massal.py
cd src-tauri && cargo test --release --no-default-features --features cli
SM_BIN=<mesin> node tes/render.test.js
```
`SM_NV12=1` memaksa jalur NV12, `SM_ENC_FPS` memaksa laju encoder. Hasil lokal tidak mewakili kecepatan T4.

T4: batch tetap `colab/contoh-batch` (10 motion) pada 4K60 10 dtk, dan 1 motion 8K144 2 dtk untuk uji cepat. Catat total dtk, fps, ms per tahap, CPU, GPU, NVENC, RAM, RAM GPU.

## 10. Rilis

Naikkan versi di `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`, `ui/index.html`, `BACA-DULU.md`, `CHANGELOG.md`, dan `TAG` di `colab/massal.py` (beserta tesnya). Push ke `main` membuat rilis otomatis (sekitar 35 menit); notebook baru bisa mengunduh mesin setelah rilis terbit.

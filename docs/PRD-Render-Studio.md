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

### 5.1 Keadaan sekarang (v0.10.5)

```
massal.py (satu proses per job)
  runuser sm -> stockmotion cli <file.html> --json ... --worker 1
     server.rs   127.0.0.1:acak   GET /doc/<id>, /runtime.js ; POST /nv12/<id>
     engine.rs   render(): calibrate() -> potongan 2 dtk -> concat
       Worker 1 (browser.rs, CDP WebSocket) ----- Chrome headless
         eval __motion.nv12(t, url)                 seek(t) -> canvas
                                                    texImage2D -> shader NV12
                                                    readPixels (sinkron)
         <- POST /nv12 (badan biner) --------------- fetch (1 kiriman berjalan)
       sync_channel(3) -> thread penulis -> stdin FFmpeg -> h264/hevc_nvenc -> partNNNNN
```

| Berkas | Isi yang relevan |
|---|---|
| `src-tauri/src/runtime.js` | jam virtual, `__motion.{seek,frame,nv12Siap,nv12,nv12Selesai,bench,info}`, `pengubah()` (shader NV12) |
| `src-tauri/src/browser.rs` | `Worker::{open,release,nv12_ready,nv12,nv12_done,frame,seek}`, flag Chrome, `Timing` |
| `src-tauri/src/server.rs` | `Local::{start,add,add_frames,drop_frames}` |
| `src-tauri/src/engine.rs` | `Settings`, `normalize`, `encode_args`, `encode_args_nv12`, `nv12_allowed`, `encoder_fps`, `calibrate`, `render`, `on_cpu`, `Control`, `Progress` |
| `src-tauri/src/ffmpeg.rs` | `Encoder`, `pick_encoder`, `concat`, `concat_scaled` |
| `src-tauri/src/main.rs` | `cli`, kejadian JSON `mulai/peringatan/progres/selesai/dijeda/galat` |
| `colab/massal.py` | `muat`, `sesuaikan`, `render_massal`, `angka_mesin`, `tampilan`, `siapkan` |

Yang boros: proses, Chrome, dan server dibuat ulang tiap job; kalibrasi diulang tiap job; `readPixels` menahan thread halaman; `--cek` membaca ulang video sementara job berikutnya berjalan.

### 5.2 Target

```
+-------------------------- Notebook Colab (satu sel) ---------------------------+
| Panel JS  (tarik-lepas, antrean, grafik)                                       |
|    | invokeFunction("studio.*")              ^ pembaruan 1 Hz (delta JSON)     |
|    v                                         |                                 |
| studio.py : Api -> Antrean -> Penjadwal -> Pemantau -> Penyalin -> Pemeriksa   |
+----|---------------------------------------------------------------------------+
     | stdin/stdout, satu JSON per baris
+----v------------------- stockmotion cli --layanan (satu proses) ---------------+
|  Pengendali      : baca perintah, simpan job aktif, kirim kejadian             |
|  Probe (cache)   : encoder, laju, ukuran maksimum                              |
|  Kolam Chrome    : 1 instans hangat, halaman dimuat ulang tiap job             |
|  Jalur frame     : gambar -> NV12 -> PBO[3] -> kirim -> FFmpeg -> NVENC        |
|  Penggabung      : concat + kembalikan laju                                    |
+--------------------------------------------------------------------------------+
```

| Proses / thread | Jumlah | Tugas | Boleh memblokir jalur frame? |
|---|---|---|---|
| Chrome (renderer + GPU) | 1 | jam virtual, gambar, konversi, baca balik, kirim | ini jalur frame |
| Rust: pemanggil CDP | 1 | minta frame dalam kelompok | tidak |
| Rust: penerima frame | 1 | terima biner, cek urutan dan ukuran | tidak |
| Rust: penulis FFmpeg | 1 | tulis stdin | tidak |
| FFmpeg encoder | 1 | NVENC | tidak |
| Python: penjadwal dan pemantau | 2 thread | antrean, sampel mesin | tidak, tidur di antara sampel |
| Python: penyalin dan pemeriksa | 1 thread, prioritas rendah | Drive, thumbnail, `--cek` | tidak |

### 5.3 Jalur frame

Satu kali evaluasi CDP per **kelompok** frame (bawaan 30), bukan per frame. Halaman menjalankan loop sendiri.

```js
// runtime.js (sketsa, bukan kode jadi)
const RING = 3;                       // buffer: { pbo, sync, indeks }
async function kelompok(dari, sampai, fps, alamat) {
  for (let f = dari; f < sampai; f++) {
    if (antre.length === RING) await keluarkan(alamat);   // tertua dulu
    await seek(f / fps);                                  // gambar
    ubahKeNV12(canvas);                                   // shader, target w/4 x h*3/2
    gl.bindBuffer(gl.PIXEL_PACK_BUFFER, slot.pbo);
    gl.readPixels(0, 0, w / 4, h * 3 / 2, gl.RGBA, gl.UNSIGNED_BYTE, 0);  // ke PBO, tidak menunggu
    slot.sync = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); gl.flush();
    antre.push(slot);
  }
  while (antre.length) await keluarkan(alamat);
}
async function keluarkan(alamat) {
  const s = antre.shift();
  while (gl.clientWaitSync(s.sync, 0, 0) === gl.TIMEOUT_EXPIRED) await jeda();  // jam asli, bukan jam virtual
  gl.getBufferSubData(gl.PIXEL_PACK_BUFFER, 0, bufferKirim);
  await kirim(alamat, s.indeks, bufferKirim);             // menunggu = tekanan balik
}
```

Syarat:
- `jeda()` memakai `MessageChannel` atau `realTimeout` yang disimpan sebelum jam virtual dipasang. `setTimeout` milik halaman tidak akan berjalan.
- Bila `ubahKeNV12` dan animasi memakai konteks berbeda, unggah canvas lewat `texImage2D` (seperti sekarang).
- Animasi non-kontrak dan mode berurutan tetap benar: frame tidak boleh dilompati.
- Pembatalan diperiksa di antara kelompok.

Anggaran memori (ukuran frame NV12 = w x h x 1,5):

| Resolusi | 1 frame | PBO x3 | antrean Rust x3 |
|---|---|---|---|
| 1080p | 3,1 MB | 9,3 MB | 9,3 MB |
| 4K | 12,4 MB | 37 MB | 37 MB |
| 8K | 49,8 MB | 149 MB | 149 MB |

Laju byte: 4K pada 10 fps = 124 MB/dtk; 8K pada 10 fps = 498 MB/dtk. Bila salinan lewat CDP atau HTTP menjadi hambatan pada 2 inti, ukur di R-03 sebelum memilih transport.

### 5.4 Protokol

**Frame** (halaman ke mesin, 127.0.0.1): HTTP POST `/nv12/<token>` seperti sekarang, atau WebSocket biner (R-05). Bila WebSocket: kepala 8 byte (`u32 indeks`, `u32 panjang`) lalu data NV12. Mesin menolak indeks yang tidak berurutan atau panjang yang salah. CSP `connect-src` hanya ke alamat itu.

**Perintah** (studio.py ke mesin, satu baris JSON):

```json
{"perintah":"render","id":"a1","berkas":"/content/antrean/a1/motion.html","lebar":3840,"tinggi":2160,"fps":60,"durasi":10,"format":"mp4-h264","seed":1,"keluar":"/content/hasil/a1","kerja":"/content/kerja/a1","izinkan_cpu":false}
{"perintah":"jeda","id":"a1"}
{"perintah":"batal","id":"a1"}
{"perintah":"keluar"}
```

**Kejadian** (mesin ke studio.py; memperluas yang ada di `main.rs`):

```json
{"tipe":"siap","versi":"0.11.0","gpu":"Tesla T4","renderer":"ANGLE ..."}
{"tipe":"rencana","id":"a1","encoder":"h264_nvenc","laju_encoder":60,"jalur":"NV12","alasan":[]}
{"tipe":"progres","id":"a1","frame":120,"total":600,"fps":11.8,"ms":{"gambar":2,"ubah":6,"tunggu":40,"kirim":12,"tulis":8}}
{"tipe":"selesai","id":"a1","path":"...","detik":51.2,"siapkan_dtk":3.9}
{"tipe":"galat","id":"a1","kode":"NVENC_DITOLAK","pesan":"...","bisa_diulang":false}
```

### 5.5 Pemilihan encoder

Dijalankan sekali per (codec, lebar, tinggi, fps) dan disimpan selama proses hidup. Hasil dan **pesan galat FFmpeg** dikirim di kejadian `rencana`.

| Urutan | Coba | Syarat memakai |
|---|---|---|
| 1 | NVENC pada laju asli | probe 3 frame berhasil |
| 2 | HEVC: `-tier high`, lalu parameter hasil R-00 | probe berhasil |
| 3 | NVENC pada 120 atau 60 fps, waktu dikembalikan saat gabung (sudah ada) | jumlah frame dan durasi tepat |
| 4 | Encoder CPU | hanya bila `izinkan_cpu` benar; tampilkan perkiraan waktu dulu |
| 5 | Gagal | `NVENC_DITOLAK` dengan pesan lengkap |

Di atas 4096, H.264 diganti H.265 dan dilabeli. Di atas 8192, job ditolak sebelum render.

### 5.6 Keadaan job

```
antre -> menyiapkan -> render -> gabung -> periksa -> selesai
             |            |         |
             +------------+---------+--> gagal (bisa diulang / tidak)
          render <-> dijeda ; antre|dijeda|render -> batal
```

`/content/hasil/antrean.json` ditulis atomik (berkas sementara lalu `os.replace`) dan disalin ke Drive tiap perubahan keadaan. Saat mulai, job `render` dikembalikan ke `antre`; potongan `segNNNNN` yang utuh tidak dirender ulang (kunci = isi berkas + pengaturan + versi mesin).

| Kegagalan | Tindakan |
|---|---|
| Chrome mati atau tidak merespons | mulai ulang, ulangi potongan (maksimal 2 kali) |
| Jalur NV12 gagal | potongan itu memakai JPEG, dilabeli (sudah ada) |
| Galat kode animasi | gagal, tidak diulang |
| Disk atau Drive penuh | jeda antrean, tampilkan kebutuhan ruang |
| Proses layanan mati | studio.py menjalankannya lagi, lanjut dari potongan |

### 5.7 Tampilan dan API notebook

Panel adalah satu `display(HTML(...))`. JS memanggil Python dengan `google.colab.kernel.invokeFunction`; Python mendaftarkan dengan `google.colab.output.register_callback`.

| Fungsi | Masukan | Keluaran |
|---|---|---|
| `studio.unggah_potong` | id, nama, nomor, jumlah, base64 (maks 256 KB) | diterima |
| `studio.tambah` | daftar berkas dan pengaturan | id job dan label perubahan otomatis |
| `studio.aksi` | id, `jeda/lanjut/batal/ulangi/naik/turun` | antrean baru |
| `studio.keadaan` | nomor versi terakhir | hanya yang berubah + sampel mesin baru |

Yang harus dibuktikan dulu di T4 (sebelum membangun panel): callback tetap dilayani saat render berjalan. Render harus di thread atau proses terpisah dan sel tidak boleh sibuk terus. Bila callback tidak terlayani, pakai loop sel yang memproses antrean kejadian, dan laporkan batasannya ke pemilik.

Keamanan: nama berkas dibersihkan, ZIP diperiksa (keluar folder, ukuran terurai), HTML pengguna tetap dijalankan sebagai pengguna `sm` dengan jaringan luar diblokir, dan nama berkas di panel di-escape.

Tata letak:

```
+ Unggah                         [Jeda antrean]   CPU 95 | GPU 40 | RAM 4,5 GB | 11 fps
|  Tarik file .html / .zip ke sini
| [thumb] nama            ukuran/fps/durasi   status     progres   aksi
| [thumb] 01-aurora       4K 60 10d           selesai    ######    unduh
| [thumb] 02-warp         8K 144 10d [H.265]  render     ##....    jeda batal
Grafik 5 menit: fps per detik | CPU | GPU | NVENC | RAM
```

### 5.8 Skema data

`metrik.csv` (1 baris per detik):
`waktu,job,cpu_total,cpu_0,cpu_1,ram_gb,gpu,nvenc,vram_gb,disk_gb,frame_detik_ini,fps_rata`

`laporan.csv` (1 baris per job):
`id,status,resolusi,fps,durasi,frame,encoder,jalur,laju_encoder,siapkan_dtk,render_dtk,gabung_dtk,periksa_dtk,fps_rata,ms_gambar,ms_ubah,ms_tunggu,ms_kirim,ms_tulis,ukuran,error`

### 5.9 Struktur berkas baru

```
colab/studio.py               penjadwal, antrean, pemantau, API panel
colab/panel.html              HTML, CSS, JS panel (diunduh seperti massal.py)
colab/Render_Studio.ipynb     satu sel: siapkan lalu tampilkan panel
colab/tes/test_studio.py      antrean, keadaan, lanjut, unggah potong (mesin tiruan)
src-tauri/src/layanan.rs      mode --layanan (perintah masuk, kejadian keluar)
```

Pakai ulang `massal.py` (`muat`, `sesuaikan`, `siapkan`, `angka_mesin`, `salin`, `kunci`); jangan menyalin kodenya.

### 5.10 Batasan Colab

Tampilan wajib berada di notebook. FAQ Colab melarang "bypassing the notebook UI to interact primarily via a web UI" pada runtime gratis tanpa compute unit, jadi dilarang memakai ngrok, cloudflared, Gradio share, atau server web publik.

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

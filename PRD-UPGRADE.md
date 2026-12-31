# PRD Upgrade StockMotion Studio 0.9.1

Tanggal: 30 Desember 2026. Diuji di laptop uji: AMD Athlon Silver 3050U (terbaca 2 inti), RAM 10,6 GB, Windows 11 Home, Edge, FFmpeg 6.1.1, Rust 1.101.0.

## Prompt untuk AI

Cukup tulis ke AI: **"Kerjakan Prompt untuk AI di PRD-UPGRADE.md"**, atau salin blok ini.

```text
Anda software engineer senior Rust, Tauri 2, FFmpeg, UI/UX, dan QA Windows. Lanjutkan StockMotion Studio 0.9.1 di repo ini. Jangan menulis ulang.

Baca dulu: CLAUDE.md, BACA-DULU.md, dan seluruh PRD-UPGRADE.md (terutama bagian 11).

Urutan kerja:
1. git pull. Jalankan semua tes (cargo test --release di src-tauri, lalu node untuk tiap berkas di folder tes) dan catat keadaan awal.
2. PALING DULU: kerjakan R-01 sampai R-04 (bagian 13), lalu terbitkan rilis v0.9.2 dari keadaan sekarang. Pekerjaan belum selesai sampai rilis itu muncul di halaman Releases dengan tanda Latest dan berkas ZIP-nya.
3. P0: F-02, F-03, lalu F-01.
4. Jalankan UJI-BASELINE.bat dan catat angka sebelum dan sesudah.
5. Lanjut performa, F-04, F-05 (P1), lalu P2.
6. Tiap kali sekumpulan perubahan aplikasi lulus tes, terbitkan rilis baru menurut bagian 13.

Untuk tiap item:
- Tulis penyebab, perubahan, tes, serta angka sebelum dan sesudah.
- Tambahkan tes untuk kriteria lulusnya. Tes lama harus tetap lulus.
- Setelah tes lulus: satu commit per item, push langsung ke main, lalu perbarui status di bagian 12 PRD ini dan di BACA-DULU.md.

Aturan:
- Jangan menyatakan sudah diuji jika belum. Bedakan: diuji di Windows laptop, diuji di tempat lain, belum diuji.
- Minta izin sebelum memasang perangkat lunak atau menghapus file.
- Sleep atau shutdown tidak berjalan tanpa persetujuan pengguna.
- Render tetap bekerja tanpa internet.
- Repo ini publik: jangan pernah commit kunci API, database, nama perangkat, atau video hasil.
- Bila target tidak tercapai di laptop ini, laporkan angkanya apa adanya. Jangan melonggarkan target atau tes.
```

## 1. Ringkasan kondisi

Mesin render 0.9.1 berjalan di laptop ini, termasuk 60 detik 4K60. Build dan tes otomatis lulus. Jendela aplikasi asli belum diuji dengan tangan.

| Pengujian | Hasil |
|---|---|
| `cargo build --release` | Lulus (26 menit 19 detik) |
| `cargo test --release` | 36/36 lulus |
| Tes render (`tes/render.test.js`) | 6/6 lulus |
| Tes antarmuka (`tes/ui.test.js`, di peramban uji) | 18/18 lulus |
| Tes parameter dan kontras | Lulus |
| Uji laptop bawaan (encoder AMD, cadangan CPU, Recycle Bin) | Semua lulus |
| Jeda, proses ditutup, lanjut (tingkat mesin) | Lulus, tanpa frame hilang atau ganda |
| Jeda, tutup, lanjut lewat jendela aplikasi | Belum diuji |

Angka di atas diukur pada commit pertama repo (`9d5af80`). Sesudahnya ditambahkan perbaikan estimasi video pendek (lihat bagian 11, M-01), sehingga jumlah `cargo test` menjadi 37. Tes antarmuka yang benar adalah 18/18 lulus di laptop; angka 17 di tabel berasal dari log yang dibaca sebelum tes selesai.

### Baseline

| Video | Estimasi awal | Nyata | Selisih | Selisih tebakan di 10% | RAM puncak* | Ukuran |
|---|---|---|---|---|---|---|
| 10 dtk 1080p30 | 41 dtk | 37 dtk | 9% | 28% | 1.971 MB | 8,2 MB |
| 60 dtk 1080p60 | 755 dtk | 683 dtk | 10% | 6% | 1.659 MB | 114 MB |
| 60 dtk 4K60 | 3.721 dtk | 2.187 dtk | 41% | 23% | 2.175 MB | 438 MB |

*Jumlah memori semua proses; memori bersama bisa terhitung dobel.

### Pemeriksaan video (ffprobe)

Resolusi, FPS, durasi, dan jumlah frame (300, 3.600, 3.600) tepat. Semua H.264 Main, yuv420p, BT.709, tanpa audio. Bitrate 6,5 / 15,2 / 58,3 Mbps. Loop video Gelombang mulus (SSIM akhir ke awal 0,9917, frame bersebelahan 0,9914).

Ketiganya memenuhi batas teknis Adobe (durasi 5–60 detik, maksimal 3,9 GB, FPS 23.98–60, H.264 atau ProRes). Ini tidak menjamin lolos review.
Sumber: https://helpx.adobe.com/stock/contributor/submit-your-content/submit-videos/technical-requirements-for-video-submissions.html

## 2. Masalah

| ID | Prioritas | Masalah | Bukti dan cara mengulang |
|---|---|---|---|
| M-01 | P0 | Estimasi meleset di atas 15% setelah progres 10% pada 4K60 (23%) dan klip 10 detik (28%) | `UJI-BASELINE.bat`, lihat `hasil-baseline\baseline.md` |
| M-02 | P0 | Pindah ke CPU menghapus potongan yang sudah jadi | Dari kode: `engine.rs`, `on_cpu`. Belum diuji pada job panjang |
| M-03 | P0 | Ruang disk tidak dicek ulang saat Lanjut | Dari kode: cek hanya saat rencana pertama dibuat |
| M-04 | P1 | 60 detik 4K60 butuh 36 menit | Baseline |
| M-05 | P1 | File encoder GPU 2,4 kali lebih besar dari CPU pada mutu setara | Uji P-02, 8 detik 1080p: 7,1 MB vs 3,0 MB, SSIM 0,9951 vs 0,9955 |
| M-06 | P1 | Unduhan FFmpeg tanpa verifikasi checksum | `ambil-ffmpeg.ps1` |
| M-07 | P1 | Tes antarmuka butuh `playwright` yang tidak tersedia bersama proyek | `node tes\ui.test.js` gagal "Cannot find module" sebelum dipasang |
| M-08 | P2 | Judul halaman masih "StockMotion Studio 5" | `ui/index.html` |
| M-09 | P0 | Versi terbaru tidak bisa dikenali: tidak ada tag atau rilis, dan versi tetap 0.9.1 walau kode sudah berubah | Halaman repo, commit `c55c5fa` |
| M-10 | P1 | Judul jendela masih "StockMotion Studio 2" | `src-tauri/tauri.conf.json` |

Pembanding M-05: GPU lebih cepat (54,6 detik vs 92,8 detik).

## 3. Tujuan dan target

1. Estimasi: selisih maksimal 15% setelah progres 10%, untuk render di atas 1 menit dan di bawahnya.
2. Tidak ada progres yang hilang diam-diam.
3. 60 detik 4K60 di bawah 25 menit di laptop ini (target usulan, belum terbukti bisa dicapai).
4. Ukuran file GPU turun dengan SSIM minimal 0,995.
5. RAM puncak tetap di bawah 2,5 GB.

## 4. Perbaikan bug

| ID | Pekerjaan | Kriteria lulus |
|---|---|---|
| F-01 | Koreksi estimasi dari kecepatan render nyata, termasuk biaya persiapan | Target 1 tercapai pada tiga kasus baseline |
| F-02 | Simpan potongan GPU sampai hasil CPU jadi; beri tahu dan minta persetujuan | GPU digagalkan di 50%: pengguna diberi pilihan |
| F-03 | Cek disk saat Lanjut dan sebelum Gabung | Disk kurang memunculkan pesan sebelum render |
| F-04 | Verifikasi checksum FFmpeg | File tidak cocok ditolak |
| F-05 | Dokumentasikan dan kunci dependensi tes | Satu perintah menjalankan semua tes di komputer bersih |
| F-06 | Samakan judul dengan versi aplikasi | Judul menampilkan versi yang benar |

## 5. Upgrade performa (CPU, GPU, RAM)

- Rekam waktu tangkap, transfer, dan encode pada 4K, lalu optimalkan tahap terlambat. Pada uji GPU 1080p, tangkap (109 ms per frame) lebih berat daripada encode (68 ms).
- Uji 1 lawan 2 worker. Dari kode, laptop ini hanya mendapat 1 worker.
- Uji beberapa setelan bitrate dan mutu AMF; bandingkan ukuran dan SSIM.
- Rekam pemakaian CPU dan GPU di laporan baseline.

## 6. Upgrade UI/UX

| Prioritas | Perubahan | Kriteria lulus |
|---|---|---|
| P1 | Peringatan lama render sebelum memilih 4K60 atau 8K di laptop lemah | Muncul sebelum job masuk antrean |
| P1 | Peringatan bila preset Shutterstock dipakai dengan "Kode dibuat AI" (Shutterstock tidak menerima konten AI kontributor) | Peringatan terlihat di dekat tombol Render |
| P2 | Ringkasan pagi untuk antrean malam | Menampilkan selesai, gagal, dan alasannya |

## 7. Fitur baru

| Prioritas | Fitur | Kriteria lulus |
|---|---|---|
| P2 | Preset satu klik: Draf, Adobe 4K, Vertikal | Satu klik mengisi resolusi, FPS, dan format |
| P2 | Mode hemat yang menyarankan menutup aplikasi berat | Saran muncul saat RAM kosong rendah |

Radar kemiripan serta judul dan keyword otomatis sudah ada di kode, jadi tidak dihitung fitur baru.

## 8. Tahapan

1. Uji manual jendela aplikasi (bagian 10).
2. Kerjakan F-01 sampai F-03, ulangi baseline dan semua tes.
3. Kerjakan performa, F-04, F-05.
4. Kerjakan UI/UX dan fitur P2.

## 9. Risiko

- Laptop 2 inti bisa membuat target 4K60 tidak tercapai.
- Perilaku encoder AMD bisa berubah antar versi driver.
- Baseline diambil saat aplikasi lain mungkin terbuka, sehingga angka bisa bervariasi.
- Video yang memenuhi syarat teknis tetap bisa ditolak Adobe.

## 10. Belum diuji

- Jendela aplikasi asli: buka, render, jeda, tutup, lanjut.
- Tampilan di layar 1280×720 pada aplikasi asli.
- Pemakaian CPU dan GPU, serta suhu.
- Sambungan loop video Tahun Baru.
- Mutu visual secara mata manusia.
- Kegagalan GPU asli (yang diuji adalah kegagalan buatan).
- Penerimaan video oleh Adobe Stock.

## 11. Petunjuk teknis per bug (dari pemeriksaan kode)

Baris bertanda **Dugaan** belum dibuktikan. Ukur dulu sebelum mengubah.

**M-01 / F-01** — `src-tauri/src/engine.rs`: `eta()`, `calibrate()` (variabel `burst`), dan `render()` (`began`, `spent_cost`).
- Video pendek: sudah ada perbaikan sesudah baseline di atas. `eta()` memakai rencana kalibrasi sampai tiap worker menuntaskan satu potongan. Di Linux 2 inti, selisih di 10% turun dari 62% ke 1–2%. **Belum diukur di Windows.**
- 4K60: perbaikan itu **tidak** mengatasinya. Laptop ini memakai 1 worker, sehingga di progres 10% rumusnya sama seperti saat baseline.
- Saran: pisahkan biaya persiapan (buka browser) dari laju render, hitung laju dari potongan yang sudah selesai, dan catat tebakan di 10%, 25%, 50% di `baseline.rs`.
- **Dugaan** untuk estimasi awal 4K60 yang meleset 41%: uji coba Estimasi hanya sekitar 30 frame, terlalu pendek sehingga biaya awal encoder ikut terhitung.

**M-02 / F-02** — `on_cpu()` menjalankan `remove_dir_all(work)`, dipanggil dari `render()`.
- Render CPU di folder kerja terpisah. Hapus potongan GPU hanya setelah hasil CPU lolos pemeriksaan.
- Beri pilihan: coba GPU lagi (lanjut dari potongan tersimpan), pindah ke CPU (dari awal), atau batal. Perlu status job dan tombol baru (`app.rs`, `check.rs` bagian `actions`, `ui/app.js`).
- Jangan menggabung potongan GPU dan CPU dengan `-c copy`.
- Antrean tanpa pengguna (saran): tandai job "menunggu persetujuan", lanjut ke job berikutnya.
- Tes: `SM_FAKE_GPU` menggagalkan sejak frame pertama. Tambahkan kait uji untuk gagal di 50%.

**M-03 / F-03** — `disk_error()` hanya dipanggil di cabang `None` saat `plan.json` belum ada.
- Simpan kebutuhan disk di struct `Fixed` (beri `#[serde(default)]` agar job lama tetap terbaca).
- Cek lagi saat Lanjut dan sebelum Gabung. Untuk tes, tambahkan kait yang memalsukan ruang kosong.

**M-04** — `auto_workers()` memberi `cores / 4` (minimal 1), jadi 1 worker di 2 inti.
- Tambahkan opsi jumlah worker di baseline, bandingkan 1 dan 2 (waktu dan RAM puncak; batas 2,5 GB).
- Waktu per tahap ada di `Output.phases` dan `hasil-uji\hasil-uji.txt`.

**M-05** — `encode_args()` memberi encoder GPU bitrate tetap `lebar × tinggi × fps × 0,12`.
- Lihat opsi yang tersedia dengan `ffmpeg -h encoder=h264_amf`, lalu uji mode mutu (CQP atau lainnya).
- Ukur ukuran dan SSIM dengan fungsi `ssim()` di `uji.rs`. Lulus bila SSIM minimal 0,995 dan file lebih kecil.

**M-06 / F-04** — `ambil-ffmpeg.ps1` mengunduh dari `eugeneware/ffmpeg-static` rilis `b6.1.1`.
- Tambahkan SHA-256 kedua berkas dan cek dengan `Get-FileHash`. Ambil nilai dari berkas rilis asli; jangan dikarang.

**M-07 / F-05** — Tambahkan `tes/package.json` dengan versi `playwright` yang dikunci, dan satu perintah (`TES.bat`) yang menjalankan semua tes. Memasang peramban Playwright perlu izin pengguna.

**M-08 / F-06** — `ui/index.html`, elemen `<title>`.

## 12. Status

| Item | Status | Commit | Diuji di |
|---|---|---|---|
| F-01 estimasi | Sebagian (video pendek) | lihat `git log` | Linux saja |
| F-02 potongan GPU | Lulus; implementasi ada di main setelah v0.9.2 | 176a004 | Windows 11 laptop, 31 Des 2026: render 8/8 lulus termasuk simulasi gagal 50% dan pemulihan CPU |
| F-03 cek disk | Belum | | |
| F-04 checksum | Belum | | |
| F-05 dependensi tes | Belum | | |
| F-06 judul | Lulus melalui R-02 (0.9.3) | persiapan 0.9.3 | Windows 11 laptop, judul jendela dan halaman konsisten |
| Performa (bagian 5) | Belum | | |
| UI/UX dan fitur P2 (bagian 6, 7) | Belum | | |
| R-01 versi 0.9.3 | Selesai | 26b9606 | Windows 11 laptop; cargo test v0.9.3, 39/39 |
| R-02 judul 0.9.3 | Selesai | 7ffa1a3 | Windows 11 laptop; judul jendela dan halaman konsisten |
| R-03 changelog 0.9.3 | Selesai | 3b2992f | CHANGELOG dan BACA-DULU mencatat perubahan, hasil uji, batas pengujian |
| R-04 rilis v0.9.3 | Selesai; Latest | 3b2992f, GitHub Actions run #4 | Run success; ZIP Windows x64 dan checksum SHA-256 terunggah |

## 13. Rilis GitHub

Tujuan: halaman Releases selalu menunjukkan versi terbaru, dan berkasnya bisa langsung dijalankan.

| ID | Pekerjaan | Kriteria lulus |
|---|---|---|
| R-01 | Naikkan versi ke 0.9.3 di tauri.conf.json, Cargo.toml, Cargo.lock, dan BACA-DULU.md | Laporan uji menampilkan 0.9.3 |
| R-02 | Judul jendela dan judul halaman memakai "StockMotion Studio" dengan versi yang sama (menggantikan F-06) | Tidak ada lagi "Studio 2" atau "Studio 5" |
| R-03 | Buat CHANGELOG.md: perubahan, hasil uji, dan yang belum diuji per versi | Ada bagian 0.9.3 |
| R-04 | Buat `.github/workflows/release.yml` di runner Windows | Lihat aturan di bawah |

Aturan alur rilis (R-04):
- Jalan saat push ke `main`. Versi dibaca dari `tauri.conf.json`. Bila tag `v<versi>` sudah ada, tidak membuat rilis.
- Jalankan `cargo test --release`, tes render, parameter, dan kontras. Bila ada yang gagal, rilis batal.
- Build `--release --locked`, salin hasilnya ke `bin\StockMotion.exe` (beserta DLL yang diperlukan).
- ZIP bernama `StockMotion-Studio-v<versi>-windows-x64.zip`, berisi `bin`, semua `.bat`, `ambil-ffmpeg.ps1`, `contoh`, dan `BACA-DULU.md`, ditambah berkas SHA-256.
- FFmpeg tidak dimasukkan; `JALANKAN.bat` mengunduhnya saat pertama dipakai.
- Terbitkan dengan `gh release create` memakai `GITHUB_TOKEN` (izin `contents: write`), tandai Latest, catatan diambil dari `CHANGELOG.md`.
- Jangan pakai tanda pre-release, karena rilis seperti itu tidak mendapat label Latest. Tulis status uji di catatan rilis.

Penomoran: perbaikan menaikkan angka terakhir (0.9.3, 0.9.4). Versi 1.0.0 hanya setelah semua P0 selesai dan jendela aplikasi diuji manual di Windows. Rilis yang sudah terbit tidak ditimpa. Perubahan dokumen saja tidak perlu rilis.

Catatan rilis wajib menyebut bahwa berkas tidak ditandatangani, dan membedakan "diuji di runner GitHub" dari "diuji di laptop".

Selesai untuk publikasi: rilis v0.9.3 bertanda Latest, ZIP Windows x64 dan berkas SHA-256 sudah terunggah. GitHub Actions run #4 selesai success. Verifikasi penerimaan di laptop pengguna masih tersisa: unduh ZIP, ekstrak ke folder baru, lalu jalankan JALANKAN.bat.
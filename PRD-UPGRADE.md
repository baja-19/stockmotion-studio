# PRD StockMotion Studio: v0.9.3 menuju v0.9.4

Tanggal: 31 Desember 2026. Dasar: rilis v0.9.3 (Latest) dan commit dokumen 09527b8. Riwayat PRD sebelumnya tetap ada di git; salinan sebelumnya berada di commit 09527b8.

## Prompt untuk AI
git pull, lalu kerjakan PRD-UPGRADE.md.

Urutan: B-01, F-01, F-03 (P0), lalu F-04, F-07 (P1). P2 hanya setelah P0 dan P1 selesai.

Aturan:
- Jangan menulis ulang dari nol. Satu commit per item.
- Minta izin sebelum memasang perangkat lunak atau menghapus data pengguna.
- Bedakan yang diuji di Linux, di runner GitHub, dan di laptop. Jangan menulis "lulus" tanpa dijalankan.
- Setelah semua tes lulus, naikkan versi ke 0.9.4 (tauri.conf.json, Cargo.toml, Cargo.lock, judul halaman, BACA-DULU.md, CHANGELOG.md) dan pastikan rilisnya bertanda Latest.

## 1. Kondisi v0.9.3

| Pemeriksaan | Hasil |
|---|---|
| Rilis GitHub | Latest, ZIP dan SHA-256 tersedia, checksum cocok |
| Isi ZIP | StockMotion.exe, skrip, contoh; tanpa FFmpeg |
| Build di laptop (commit 176a004) | Lulus |
| cargo test | 39/39 |
| Tes render | 8/8, kegagalan GPU buatan |
| Tes antarmuka | 18/18 (CHANGELOG masih menulis belum dijalankan) |
| Tes parameter dan kontras | Lulus |
| ZIP v0.9.3 dijalankan di laptop | Belum |
| Jendela aplikasi asli | Belum diuji |

Laptop uji: Athlon Silver 3050U (2 inti), RAM 10,6 GB, Windows 11, encoder h264_amf.

### Estimasi, klip 10 detik (diukur pada ZIP v0.9.2)

| Kasus | Estimasi awal | Nyata | Selisih awal | Selisih di 10% |
|---|---:|---:|---:|---:|
| Gelombang 1080p30 | 36 dtk | 31 dtk | 15% | 17% |
| Tahun Baru 1080p60 | 73 dtk | 72 dtk | 1% | 1% |
| Tahun Baru 4K60 | 593 dtk | 227 dtk | 62% | 161% |

## 2. Pekerjaan

| ID | Prioritas | Masalah dan bukti | Kriteria lulus |
|---|---|---|---|
| B-01 | P0 | Ada .github/workflows/.github/workflows/release.yml. Tidak dijalankan, tetapi bila dipindah akan membuat rilis v1.0.x yang merebut label Latest | Berkas itu hilang; release.yml yang benar tetap ada |
| F-01 | P0 | Estimasi 4K60 2,6 kali waktu nyata | Selisih maksimal 15% di awal dan di 10%, klip 10 dan 60 detik |
| F-03 | P0 | Disk hanya dicek saat rencana pertama dibuat (engine.rs). Lanjut tidak mengecek, padahal F-02 bisa menyimpan potongan GPU dan CPU sekaligus | Disk kurang memunculkan pesan saat Lanjut, saat pindah ke CPU, dan sebelum Gabung; ada tes |
| F-04 | P1 | ambil-ffmpeg.ps1 tidak memeriksa checksum | Unduhan yang tidak cocok ditolak |
| F-07 | P1 | ZIP berisi BUILD-*.bat tanpa kode sumber, dan JALANKAN.bat menyarankan menjalankannya | ZIP tanpa skrip build; pesan mengarahkan ke unduh ulang rilis |
| F-05 | P2 | Tes antarmuka butuh playwright yang tidak tercatat | Dependensi terkunci dan ikut alur rilis |
| F-08 | P2 | Klip cerita 10 detik diberi peringatan sambungan loop | Ada pilihan "bukan video loop" |

## 3. Petunjuk untuk F-01

Dari membaca kode:
- Sebelum tiap worker menyelesaikan satu potongan (120 frame pada 60 FPS), eta() memakai rencana awal. Pada klip 600 frame, progres 10% baru 60 frame, jadi tebakan masih mengulang estimasi awal.
- Dugaan: uji pendek saat kalibrasi (sekitar 30 frame pada 4K) ikut menghitung waktu menyalakan FFmpeg dan encoder, sehingga biaya per frame membengkak.
- Dugaan: model awal menjumlahkan waktu tangkap dan encode, padahal keduanya berjalan bersamaan.

Ukur dulu: catat waktu nyala encoder, biaya per frame model, dan rasio koreksi. Lalu pisahkan biaya nyala dari biaya per frame, dan koreksi estimasi sebelum potongan pertama selesai.

## 4. Target performa (setelah P0)

- 60 detik 4K60 di bawah 25 menit (usulan). Angka terakhir 36 menit pada v0.9.1.
- RAM puncak di bawah 2,5 GB. Terukur 2.561 MB pada 4K60, sebagai jumlah semua proses yang bisa terhitung dobel.

## 5. Penerimaan oleh pengguna

1. Unduh ZIP rilis, ekstrak ke folder baru, jalankan JALANKAN.bat.
2. Render 10 detik, jeda, tutup aplikasi, buka lagi, lanjutkan.
3. Periksa judul jendela sesuai versi, dan video bisa diputar.

## 6. Belum diuji

Video 60 detik pada v0.9.2 atau lebih baru, F-02 lewat klik tombol, kegagalan GPU asli, mutu visual, dan penerimaan Adobe Stock.

## 7. Status pelaksanaan

| ID | Status | Commit | Bukti pengujian |
|---|---|---|---|
| B-01 | Selesai | akan diisi setelah commit | Workflow bersarang dihapus; workflow utama dipertahankan |
| F-01 | Belum | | |
| F-03 | Selesai (v0.9.5) | commit "F-03: cek disk saat Lanjut dan sebelum Gabung" | Linux: tes render saat Lanjut, pindah ke CPU, sebelum Gabung; disk penuh disimulasikan. Belum di laptop |
| F-04 | Belum | | |
| F-07 | Belum | | |
| F-05 (P2) | Ditunda sampai P0/P1 selesai | | |
| F-08 (P2) | Ditunda sampai P0/P1 selesai | | |

## Catatan 31 Des 2026: v0.9.4 sudah terpakai

v0.9.4 berisi R1-R3 dari PRD "0.9.3 sampai 0.12" milik pemilik proyek (render tanpa tombol Estimasi, sisa waktu saat render, indikator loading). B-01 ikut di dalamnya. F-03 menyusul di v0.9.5. F-01, F-04, F-07 belum dikerjakan. Tahap berikutnya di PRD pemilik: A1-A4 (tab antrean, hapus dengan konfirmasi, hapus massal aset).

F-01 kini menyangkut "perkiraan awal" di kartu job. Uji pendek 30 frame hanya tersisa di `engine::estimate` (CLI dan baseline), tidak lagi dipakai aplikasi.

## 8. Riwayat

PRD sebelumnya (v0.9.1 sampai v0.9.3) dipertahankan dalam riwayat Git sebelum perubahan dokumen ini, termasuk commit 09527b8.
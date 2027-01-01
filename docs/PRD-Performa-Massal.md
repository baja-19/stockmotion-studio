---
dokumen: PRD Performa Render Massal dan Unduhan, versi 2
basis: main 7ab3d63 (mesin v0.10.0, colab/massal.py)
tanggal: 2027-01-02
status: sebagian diimplementasikan (lihat bagian 7), belum diukur di T4
---

# PRD: Render Massal Cepat, Unduhan Cepat

## 0. Aturan untuk AI yang mengerjakan
1. Baca `colab/massal.py`, `colab/Render_Massal.ipynb`, `src-tauri/src/engine.rs`, `browser.rs`.
2. Satu ID per commit, urut dari bagian 4. Jangan menulis ulang mesin.
3. Klaim "lebih cepat" wajib disertai angka sebelum dan sesudah di T4. Tanpa itu tulis "belum diukur".
4. Jangan menurunkan resolusi, FPS, atau mutu diam-diam.
5. Jalankan `python3 colab/tes/test_massal.py`. Bila `massal.py` berubah, notebook mengambilnya dari `main`.

## 1. Keinginan pemilik
| Keinginan | Dijawab oleh |
|---|---|
| 10 video dirender bersamaan | F-01 sampai F-03, S-01 |
| GPU dan RAM dimaksimalkan | F-04, S-01, S-03 |
| 10 video di bawah 1 menit | G-01 (belum terbukti mungkin) |
| Hasil cepat diambil | D-01 sampai D-04 |
| Banyak fitur | bagian 5 |

## 2. Hasil tes pemilik (Colab T4 gratis, 1 Januari 2027)
10 job, 4K 60 FPS, 10 detik, `PARALEL` terlihat diisi 10.

| Ukuran | Nilai |
|---|---|
| Waktu render | 36 menit 53 detik untuk 6000 frame (sekitar 2,7 fps) |
| Serentak | 1 job pada semua tangkapan layar (5, 32, 35, 36 menit) |
| RAM sistem | 2,4 sampai 2,6 dari 12,7 GB |
| RAM GPU | 0,8 sampai 1,1 dari 15 GB |
| Unduhan | ZIP lewat `files.download`, lambat menurut pemilik |

## 3. Temuan
**Terbukti dari kode dan simulasi** (`render_massal`, fungsi `bungkus`):
- Tiap job gagal menjalankan `batas[0] = max(1, batas[0] - 1)`, apa pun sebabnya, dan batas tidak pernah naik lagi.
- Bila job berhasil saat diulang, `r.pop("error")` menghapus galat. `laporan.csv` tidak memuat jumlah percobaan.
- Simulasi dengan mesin tiruan yang gagal bila serentak: PARALEL=10 turun ke 1 dalam 1 detik, semua job "selesai", galat kosong.

**Dugaan:** di T4, sebagian besar dari 10 job gagal saat mulai bersamaan. Penyebab gagalnya belum diketahui (kandidat: 10 Chrome pada 2 vCPU kena batas waktu, memori grafis, sesi NVENC).

**Dugaan:** hambatan per frame adalah `Page.captureScreenshot` 4K di CPU. Bila benar, 10 job serentak pada 2 vCPU tidak akan 10 kali lebih cepat.

Bukti tambahan, bila runtime lama masih hidup:
```
!grep -h galat /content/hasil/sepuluh-motion/log/*.jsonl
!cat /content/hasil/sepuluh-motion/status.json
```

## 4. Tugas, sesuai urutan
### P0: keserentakan yang jujur
| ID | Tugas | Lulus bila |
|---|---|---|
| F-01 | Simpan riwayat galat tiap percobaan (jangan ditimpa atau dihapus). Tambah kolom `percobaan` dan `galat_pertama` di `laporan.csv`. Tampilkan alasan tiap perubahan jumlah serentak. | Tes simulasi menunjukkan galat tetap terbaca |
| F-02 | Turunkan serentak hanya untuk galat sumber daya. Naikkan lagi setelah 2 job sukses. Mulai job bertahap (jeda sampai job sebelumnya mengirim progres), bukan 10 sekaligus. | Satu kegagalan acak tidak membuat sisa batch jadi serial |
| F-03 | `jumlah_paralel`: pakai MemAvailable, bukan `SC_AVPHYS_PAGES`. Bila isian manual melebihi kemampuan, tampilkan peringatan. | Ada tes |
| F-04 | Catat CPU, GPU, encoder, RAM tiap 2 detik ke `metrik.csv`; waktu gambar, tangkap, encode per job. | Hambatan terbesar disebut dengan angka |
| F-05 | Tulis alasan status cek "Peringatan" di laporan. | Kolom `alasan` terisi |

### P1: kecepatan
| ID | Tugas | Lulus bila |
|---|---|---|
| S-01 | Ukur batch yang sama dengan PARALEL 1, 2, 3, 5, 10. Bawaan = yang tercepat, naik sendiri selama total fps bertambah lebih dari 5%. | Tabel waktu total |
| S-02 | Cek video dan thumbnail dikerjakan di luar slot render. | Job berikutnya mulai segera setelah frame selesai |
| S-03 | Eksperimen: untuk HTML satu canvas, ambil frame di dalam halaman dan encode dengan WebCodecs. Periksa dulu encoder yang tersedia di Chrome Colab. Jalur lama tetap jadi cadangan. | fps 4K dibandingkan; SSIM minimal 0,99; buang bila tidak lebih cepat |
| S-04 | Loop berperiode: render satu periode lalu sambung tanpa encode ulang. Hanya bila periode dinyatakan di proyek; bawaan mati. | Sambungan mulus; waktu dibandingkan. Animasi contoh berperiode 10 detik tidak terbantu |
| S-05 | Mode "Draf" 1080p30 yang dipilih pengguna. | Berlabel di layar dan laporan |
| G-01 | Gerbang target 1 menit (perlu 100 fps 4K, sekitar 37 kali sekarang): ukur fps NVENC 4K dengan sumber sintetis, dan fps penggambar GPU tanpa Chrome. | Bila salah satu di bawah 100 fps, nyatakan tidak tercapai di T4 gratis |
| G-02 | Hanya bila G-01 lulus: template shader yang digambar dan di-encode di GPU. HTML tetap didukung. | Satu template dengan angka nyata |

RAM GPU yang terisi bukan ukuran keberhasilan. Ukurannya total waktu batch.

### P1: hasil cepat diambil
| ID | Tugas | Lulus bila |
|---|---|---|
| D-01 | Pilihan "Simpan ke Google Drive": pasang di awal, salin tiap video begitu selesai. | Video pertama bisa dibuka saat job lain berjalan |
| D-02 | `status.json` disimpan juga di Drive. | Runtime baru melewati job yang sudah selesai |
| D-03 | `files.download` ZIP jadi pilihan, bukan bawaan. | Tidak ada unduhan besar otomatis |
| D-04 | Pilihan bitrate "Stok" dan "Ringan". | Ukuran dan SSIM dilaporkan; cek syarat portal stok |

ZIP sudah tanpa kompresi; mengubah kompresi tidak membantu.

## 5. Fitur (P2)
| ID | Fitur |
|---|---|
| Q-01 | Pratinjau 1 frame tiap job sebelum render |
| Q-02 | Perkiraan total waktu sebelum mulai dari sampel 30 frame |
| Q-03 | Isian di notebook: resolusi, FPS, durasi, format |
| Q-04 | Galeri thumbnail dan status cek |
| Q-05 | Tombol ulangi yang gagal dan batalkan |
| Q-06 | Variasi massal dari satu template lewat seed dan warna |
| Q-07 | `metadata.csv` judul dan keyword |
| Q-08 | Lepas runtime otomatis setelah hasil aman di Drive |

## 6. Selesai bila
- F-01 sampai F-05, S-01, S-02, D-01 sampai D-03 lulus dengan angka dari T4.
- Laporan akhir memisahkan yang diukur di T4, yang hanya diuji tiruan, dan yang belum diuji.

## 7. Status pengerjaan (2 Januari 2027)

Belum ada satu pun yang diukur di T4. "Tes tiruan" = mesin palsu di `colab/tes/test_massal.py`.

| ID | Status | Diuji dengan |
|---|---|---|
| F-01, F-02, F-03, F-05 | Dibuat | Tes tiruan |
| F-04 | Dibuat (`metrik.csv`, ms per frame) | Tes tiruan dan mesin asli tanpa GPU; angka T4 belum ada |
| S-01 | Dibuat: otomatis dari 1, dan sel ukur PARALEL 1/2/3/5/10 | Tes tiruan; tabel waktu T4 belum ada |
| S-02, S-05 | Dibuat | Tes tiruan |
| G-01 | Sebagian: ada ukur NVENC sintetis; penggambar GPU tanpa Chrome belum | Belum dijalankan di GPU |
| D-01, D-02, D-03 | Dibuat | Tes tiruan dan folder biasa sebagai pengganti Drive; Drive asli belum |
| D-04 | Belum: mesin belum punya pilihan bitrate | - |
| S-03, S-04, G-02 | Belum | - |
| Q-03, Q-04, Q-08 | Dibuat | Sel notebook hanya diperiksa sintaksnya |
| Q-01, Q-02, Q-05, Q-06, Q-07 | Belum | - |

Uji mesin asli (kontainer Linux 2 inti, tanpa GPU, **bukan Colab**): `contoh-batch` pada 1920x1080 30 fps 5 detik,
10 dari 10 selesai dalam 98 detik, serentak naik 1 ke 2, hambatan per frame encode 48 ms (libx264).

Temuan di luar PRD, sudah diperbaiki: format `mp4-hevc` dan `mov-prores` tidak dikenal mesin.


---
dokumen: PRD Performa Render Massal dan Unduhan
basis: main fdd4409 (mesin v0.10.0, colab/massal.py)
tanggal: 2027-01-01
status: belum diimplementasikan
---

# PRD: Render Massal Cepat dan Unduhan Cepat

## 0. Aturan untuk AI yang mengerjakan
1. Baca `colab/massal.py`, `colab/Render_Massal.ipynb`, dan `src-tauri/src/engine.rs` sebelum mengubah.
2. Kerjakan satu ID per commit, urut dari atas. Jangan menulis ulang mesin.
3. Setiap klaim cepat harus punya angka sebelum dan sesudah di T4. Jika belum diukur, tulis "belum diukur".
4. Jangan menurunkan resolusi, FPS, atau mutu diam-diam.

## 1. Data terukur (Colab T4, 2 vCPU, 10 job 4K 60 FPS 10 detik)
| Data | Nilai |
|---|---|
| Total | 36 menit 53 detik untuk 6000 frame (sekitar 2,7 fps) |
| Per video | 206 sampai 236 detik |
| Serentak | 1 job sepanjang proses |
| Gambar / encoder | Tesla T4 (EGL) / h264_nvenc |
| RAM sistem / RAM GPU | 2,6 dari 12,7 GB / sekitar 1 dari 15 GB |
| ZIP hasil | 524 MB, unduhan lewat `files.download` lambat |
| Cek video | semua "Peringatan", penyebab belum diperiksa |

## 2. Target
| Tahap | 10 video 4K60 10 detik | Status |
|---|---|---|
| T1 | di bawah 20 menit | perkiraan, belum diukur |
| T2 | di bawah 8 menit | perkiraan, belum diukur |
| T3 (keinginan pemilik) | di bawah 1 menit | **belum terbukti mungkin** |

T3 butuh sekitar 100 fps 4K, kira-kira 37 kali lebih cepat dari sekarang. Jangan menjanjikannya sebelum G-01 lulus.
RAM GPU bukan target. Mengisi RAM GPU tidak mempercepat; ukurannya adalah total frame per detik.

## 3. Masalah yang harus dibereskan dulu (P0)
| ID | Tugas | Kriteria lulus |
|---|---|---|
| F-01 | `jumlah_paralel` memakai `SC_AVPHYS_PAGES` (MemFree, tanpa cache) sehingga RAM tampak kecil dan hasilnya bisa 1. Pakai `psutil.virtual_memory().available`. | Di T4 dengan PARALEL=0 hasilnya minimal 3; ada tes |
| F-02 | Tiap job gagal menurunkan keserentakan dan tidak pernah naik lagi, tanpa tampil di layar. Turunkan hanya bila kehabisan memori; tampilkan alasan; simpan `percobaan` di `laporan.csv`. | Log menjelaskan setiap perubahan J |
| F-03 | Catat CPU, GPU, NVENC, RAM tiap 2 detik ke `metrik.csv`, plus waktu gambar, tangkap, transfer, encode per job. | Hambatan terbesar disebut dengan angka |
| F-04 | Cari penyebab semua "Peringatan" dan tulis alasannya di `laporan.csv`. | Kolom `alasan` terisi |

## 4. Kecepatan render
| ID | Tugas | Kriteria lulus |
|---|---|---|
| S-01 | Ukur PARALEL 1, 2, 3, 5, 10 dengan batch yang sama. Berhenti bila OOM atau NVENC menolak sesi. | Tabel waktu total; bawaan = yang tercepat |
| S-02 | Kalibrasi otomatis: mulai J=2, naikkan selama total fps naik lebih dari 5%. | Tidak lebih lambat dari pilihan manual terbaik lebih dari 10% |
| S-03 | Eksperimen: encode di dalam Chrome (WebCodecs) untuk menghindari kirim gambar per frame. Periksa dulu apakah encoder hardware tersedia di Colab. | Angka fps dibanding jalur sekarang; buang bila tidak lebih cepat |
| S-04 | Eksperimen: transfer frame mentah atau JPEG mutu tinggi, bandingkan mutu (SSIM) dan kecepatan. | SSIM minimal 0,99 bila dipakai |
| S-05 | Mode "Draf" yang dipilih pengguna: 1080p30. | Berlabel jelas di layar dan laporan |
| G-01 | Gerbang T3: ukur fps NVENC T4 untuk 4K H.264 dengan sumber sintetis, dan fps penggambar GPU tanpa Chrome (misalnya shader via EGL). | Bila salah satu di bawah 100 fps, T3 dinyatakan tidak tercapai di T4 gratis dan opsi lain ditulis (beberapa runtime atau GPU berbayar) |
| G-02 | Hanya bila G-01 lulus: format template kedua berbasis shader. HTML lama tetap didukung. | 1 template contoh dengan angka nyata |

## 5. Hasil cepat diambil
| ID | Tugas | Kriteria lulus |
|---|---|---|
| D-01 | Pilihan "Simpan ke Google Drive": pasang Drive di awal, salin tiap video segera setelah selesai. | Video pertama bisa dibuka saat job lain masih jalan |
| D-02 | `status.json` juga disimpan di Drive. | Runtime dihapus, dijalankan lagi, job selesai tidak diulang |
| D-03 | `files.download` jadi pilihan, bukan bawaan. Tawarkan unduh per video. | Tidak ada ZIP besar otomatis |
| D-04 | Pilihan bitrate: "Stok" (seperti sekarang) dan "Ringan" (HEVC atau bitrate lebih rendah). | Ukuran dan SSIM dilaporkan; "Ringan" ditandai bukan untuk Adobe |

ZIP sekarang sudah tanpa kompresi, jadi mengubah kompresi tidak akan membantu.

## 6. Fitur mutu dan kenyamanan (P2)
| ID | Fitur |
|---|---|
| Q-01 | Pratinjau 1 frame tiap job sebelum render massal |
| Q-02 | Perkiraan total waktu sebelum mulai, dari sampel 30 frame |
| Q-03 | Galeri thumbnail dan status cek setelah selesai |
| Q-04 | Tombol "Ulangi yang gagal saja" dan "Batalkan" |
| Q-05 | Variasi massal dari satu template lewat `seed`, dengan peringatan hasil terlalu mirip |
| Q-06 | `metadata.csv` (judul, keyword) untuk unggah stok |

## 7. Definisi selesai
- F-01 sampai F-04, S-01, D-01 sampai D-03 lulus dengan angka dari T4.
- `python3 colab/tes/test_massal.py` lulus.
- Laporan akhir menyebut yang belum diuji.

Contoh batch untuk pengukuran: `colab/contoh-batch/`.

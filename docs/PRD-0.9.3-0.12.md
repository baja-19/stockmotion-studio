> Disimpan 31 Des 2026. PRD yang berlaku sekarang: `../PRD-UPGRADE.md`. Nomor versi di bagian 10 sudah diselaraskan:
> 0.9.3 = F-02 (terbit); 0.9.4 = R1-R3 (terbit); 0.9.5 = F-03 (terbit); 0.9.6 = sisa PRD-UPGRADE.md; A1-A4 pindah ke 0.9.7.
> Tahap 0.10.0 dan sesudahnya tidak berubah. Syarat "render nyata di laptop" untuk R1-R3 menjadi T-01.

# PRD StockMotion Studio 0.9.3 sampai 0.12 (versi rinci)

Disusun 30 Desember 2026 dari commit `e0efd75`. Label **Dugaan** berarti belum dibuktikan.

## 0. Prompt untuk AI (Claude Code)
```
Baca CLAUDE.md, PRD-UPGRADE.md, dan PRD ini.
Kerjakan satu tahap (bagian 10) saja, satu commit per ID.
Sebelum mengubah: baca kode terkait. Untuk performa: ukur baseline dulu.
Sesudah mengubah: cargo test dan semua tes di tes/. Perbarui tes yang terdampak.
Bedakan: diuji di laptop Windows / diuji di tempat lain / belum diuji.
Hapus file hanya ke Recycle Bin. Minta izin sebelum menambah dependensi atau model AI.
Naikkan versi dan CHANGELOG hanya setelah tes lulus.
```

## 1. Tujuan
| Tujuan | Ukuran keberhasilan |
|---|---|
| Render sekali klik | 0 langkah estimasi sebelum render |
| Selalu terlihat bekerja | Indikator bergerak muncul kurang dari 0,3 detik sesudah klik |
| Lebih cepat | Waktu render turun minimal 30% (target usulan) |
| Kelola hasil cepat | Hapus 20 item dalam 3 klik |

Di luar cakupan: versi macOS/ponsel, layanan cloud, akun pengguna.

## 2. Kondisi sekarang
- Progress bar sudah ada, tetapi hanya pada status `render`. Tahap kalibrasi hanya berupa teks.
- Render sudah mengkalibrasi sendiri (12 sampel) bila belum ada hasil Estimasi.
- Antrean diproses satu job sekaligus. Job `antre` menjadi `jeda` saat aplikasi dibuka ulang.
- H.265 lewat GPU memakai 8-bit dengan bitrate tetap; lewat CPU 10-bit CRF 18. Jadi GPU lebih cepat, tetapi hasilnya bisa berbeda.
- "Centang semua" aset sudah ada. Hapus aset baru satu per satu.
- Tes: parameter dan kontras lulus, antarmuka 16 lulus dan 1 dilewati. Aplikasi belum di-build atau dijalankan.

## 3. Render tanpa estimasi (R)

### R1. Hapus langkah estimasi (P0)
Yang diubah:
- `ui/index.html`: buang tombol `#estimate`.
- `ui/app.js`: buang `runEstimate`, `staleEstimate`, dan hitung ulang 2,5 detik.
- `ui/ux.js` dan `ui/v4.js`: buang "Hitung estimasi" dan Ctrl+E.
- `tes/ui.test.js`: ganti bagian yang menekan `#estimate`.

Yang harus tetap ada:
- Cek ruang disk (`disk_error`), ditampilkan di kartu job dengan tombol "Ganti folder".
- Peringatan render berurutan dan tanpa GPU, pindah ke kartu job.
- Cek ukuran 3,9 GB Adobe: kini memakai `plan.bytes`. Pindahkan ke pemeriksaan sesudah render.

### R2. Estimasi saat merender (P0)
| Kondisi | Teks sisa waktu |
|---|---|
| Menyiapkan | "Menghitung sisa waktu…" |
| Potongan pertama belum selesai | "±X (perkiraan awal)" |
| Sudah terukur | "sisa ±X–Y, selesai sekitar 22.45" |
| Dijeda | "Dijeda di 43%" |

Pakai fungsi `eta()` yang ada. Perbarui maksimal tiap 1 detik. Angka tidak boleh negatif atau 0 sebelum selesai.

### R3. Loading (P0)
```
Selamat Tahun Baru 2027                    [Jeda] [Batal]
(o) Merender · 43%
[##########----------------]
1548/3600 frame · 12,4 fps · berjalan 02:05 · sisa ±02:46
H.265 (GPU AMD) · 3 worker
```
| Tahap | Indikator |
|---|---|
| Kalibrasi | Spinner dan bar bergerak tanpa persen |
| Render | Bar berpersen |
| Gabung & verifikasi | Bar tanpa persen |
| Memeriksa kualitas | Spinner kecil; video sudah bisa ditonton |
| Selesai / gagal | Centang / tanda seru dan alasan |

- Tombol render berubah sebentar menjadi "Menambahkan…" agar tidak terklik dua kali.
- Judul jendela menampilkan "43% · StockMotion"; taskbar Windows menampilkan progres.
- Bila antrean dilipat, ringkasannya tetap menampilkan persen.
- Hormati `prefers-reduced-motion`.

Selesai bila: tidak ada jeda lebih dari 1 detik tanpa gerakan di layar, di semua tahap.

## 4. Performa (S)

### S1. Ukur dulu (P0)
Video uji: Tahun Baru 60 detik, 1080p60 dan 4K60, motion blur 1 dan 8. Catat ms per frame untuk gambar, tangkap, transfer, encode (sudah tersedia di `stages`), plus RAM puncak.

### S2. Encoder GPU (P0)
- `pick_encoder` menguji NVENC, AMF, QSV. Simpan hasil ujinya agar tidak diulang tiap job.
- Tambah preset cepat: AMF `-quality speed`, NVENC `-preset p4`, QSV `-preset veryfast`.
- Tampilkan nama encoder. Bila jatuh ke CPU, tampilkan pesan FFmpeg-nya.
- VP9, ProRes, dan FFV1 selalu CPU: beri tahu pengguna.

### S3. Penggambaran (P1)
- Browser sudah diberi flag GPU. Verifikasi lewat nama renderer; SwiftShader berarti gagal.
- **Dugaan:** `Page.captureScreenshot` adalah hambatan utama. Bila S1 membuktikan, coba ambil frame canvas langsung atau WebCodecs, dengan cara lama sebagai cadangan.
- Frame hasil cara baru harus sama dengan pratinjau.

### S4. Motion blur (P1)
Blur 8 berarti 8 kali jumlah tangkapan. Tampilkan label "sekitar 8x frame" dan pilihan cepat 1, 4, 8. Coba penggabungan di canvas (GPU) sebagai ganti `tmix`.

### S5. CPU dan RAM (P0)
| Mode | Worker | Sisa RAM |
|---|---|---|
| Hemat | 1 | 2 GB |
| Seimbang | 1–3 | 1,5 GB |
| Turbo | sampai 6, dicoba bertahap | 1 GB |

- Bila RAM bebas turun di bawah batas saat render, kurangi worker pada potongan berikutnya.
- Bila RAM sudah penuh sebelum mulai, sarankan menutup aplikasi lain.
- Turbo tidak boleh mengubah resolusi, fps, atau blur diam-diam.

Selesai bila: tabel sebelum dan sesudah tersedia, dan perbandingan frame tidak menunjukkan penurunan yang terlihat.

## 5. Antrean dan Aset (A)

### A1. Dua tab antrean (P0)
```
[ Antrean (2) ]  [ Selesai (5) ]
[ ] Pilih semua        2 dipilih   [Hapus terpilih]
[x] Judul A    Render 43%          [Jeda] [Batal]
[x] Judul B    Antre               [Ubah] [naik] [turun]
```
| Tab | Status |
|---|---|
| Antrean | antre, kalibrasi, render, gabung, jeda, tanya, gagal, batal |
| Selesai | selesai |

Item selesai: gambar mini, ukuran, lama render, tombol Tonton, Render lagi, Buka folder, Hapus.
"Render lagi" membuat job baru dari pengaturan tersimpan dan tidak menimpa file lama.

### A2. Hapus dengan konfirmasi (P0)
```
Hapus 3 item?
1 sedang dirender dan akan dibatalkan.
[ ] Hapus juga file videonya (ke Recycle Bin)
                              [Batal]  [Hapus]
```
- Fokus awal di **Batal**. Kotak hapus file bawaan mati.
- Tanpa kotak itu: hanya baris antrean yang hilang, aset tetap ada.
- Dengan kotak itu: file masuk Recycle Bin dan aset ikut hilang.
- Perintah baru `jobs_delete(ids, files)`; job aktif dibatalkan dan ditunggu berhenti dulu.

### A3. Hapus massal Aset (P0)
- "Centang semua" (sudah ada), "Hapus terpilih", "Hapus semua".
- Dialog menyebut jumlah dan total ukuran. Untuk "Hapus semua", tombol aktif setelah kotak "Saya yakin" dicentang.
- Saat difilter, hanya yang tampil.
- File terkunci atau gagal tetap tercantum, disertai alasan.
- File yang sudah hilang: hapus catatannya saja.

### A4. Tonton dan render ulang (P1)
Tombol di kartu aset. Video impor tanpa proyek: "Render lagi" nonaktif dengan penjelasan.

## 6. Pratinjau dan panel (U)

### U1. Layar penuh (P1)
Masuk: tombol, klik ganda, tombol F. Keluar: Esc. Kontrol putar, geser, dan waktu tetap ada, lalu tersembunyi setelah 2 detik diam. Rasio tidak dipotong.

### U2. Pratinjau mengikuti pengaturan (P1)
| Pengaturan | Pratinjau |
|---|---|
| Ukuran, rasio | Bingkai berubah |
| Durasi, fps, kecepatan | Garis waktu berubah |
| Seed, parameter, kode | Muat ulang |
| Rentang cuplikan | Ditandai di garis waktu |
| Motion blur, supersampling, format | Lewat "Pratinjau hasil asli 2 detik" |

Jeda 300 ms; posisi waktu dipertahankan. Bila kode galat, tampilkan pesan dan nomor baris.

### U3. Sembunyikan panel (P1)
Tombol untuk editor, pengaturan, antrean; "Mode fokus" menyembunyikan semuanya. Pintasan Ctrl+1, 2, 3 (cek bentrok). Pilihan disimpan.

## 7. Hapus latar (G)

### G1. Green/blue screen (P2)
Menu baru **Olah Media**.
1. Pilih foto atau video.
2. Klik warna latar dengan pipet (bawaan hijau).
3. Atur Toleransi, Kelembutan tepi, Bersihkan pantulan hijau.
4. Bandingkan sebelum dan sesudah di atas latar kotak-kotak.
5. Pilih hasil: transparan, warna, gambar, atau video latar.
6. Ekspor lewat antrean yang sama.

Teknis: filter FFmpeg `chromakey`, `despill`, `overlay`. Keluaran: PNG (foto), ProRes 4444 atau VP9 alpha (video), H.264 bila latar diganti.

### G2. Foto tanpa green screen (P2)
- ONNX Runtime (crate `ort`) dengan DirectML, cadangan CPU. Berjalan lokal.
- Kandidat: U²-Net, ISNet, BiRefNet. Periksa lisensi **bobot model** sebelum dipakai.
- Model diunduh saat pertama dipakai, setelah izin, dengan cek checksum.
- Kuas "Pulihkan" dan "Hapus", urungkan, perbesar.
- Rambut dan benda bening bisa kurang rapi: katakan di layar.

## 8. Foto ke vektor (V, P2)
Mesin usulan: VTracer (Rust). Cek lisensinya.

| Preset | Warna | Hasil |
|---|---|---|
| Logo | 2–8 | Tepi tajam |
| Ilustrasi datar | 8–24 | Halus |
| Poster | 16–48 | Lebih banyak detail |
| Garis | hitam putih | Garis bersih |

- Pengaturan: presisi warna, buang bintik, kehalusan sudut, mode spline atau poligon.
- Tampilkan jumlah path dan ukuran SVG; peringatkan bila terlalu berat.
- Opsi "hapus latar dulu" (memakai G2).
- Ekspor SVG; EPS sesudahnya. Cek syarat portal stok terbaru.
- Massal: satu folder, satu preset, lewat antrean.

## 9. Fitur tambahan (F, P3)
| ID | Fitur | Isi |
|---|---|---|
| F1 | Multi rasio | Satu klik membuat 16:9, 9:16, 1:1 |
| F2 | Template | Ganti teks, warna, logo tanpa mengubah kode |
| F3 | Loop mulus | Cek loop dan crossfade awal-akhir |
| F4 | Simpan otomatis | Tiap 30 detik, bisa dipulihkan |
| F5 | Notifikasi | Saat selesai atau gagal |
| F6 | Batch CSV | Satu template, banyak judul |

## 10. Tahapan
| Versi | Isi | Syarat rilis |
|---|---|---|
| 0.9.3 (F-02), 0.9.4 (R1–R3) | F-02, R1–R3, hapus `.github/workflows/.github/` | Tes lulus, render nyata di laptop |
| 0.9.7 | A1–A4 | Uji hapus dan pulihkan |
| 0.10.0 | S1–S5 | Tabel performa |
| 0.11.0 | U1–U3 | Uji keyboard |
| 0.12.0 | G1, V | Contoh hasil diperiksa |
| 0.13.0 | G2, F | Lisensi model jelas |

Workflow merilis otomatis tiap versi baru masuk `main`, jadi naikkan versi paling akhir.

## 11. Uji terima di laptop
| No | Langkah | Harapan |
|---|---|---|
| 1 | Klik render | Loading muncul, tanpa estimasi dulu |
| 2 | Render 60 detik 4K60 | Sisa waktu terisi; lolos `CEK-VIDEO.bat` |
| 3 | Jeda, tutup, buka, lanjut | Lanjut dari potongan tersimpan |
| 4 | Pilih semua, Hapus, Batal | Tidak ada yang hilang |
| 5 | Hapus dengan file | Ada di Recycle Bin |
| 6 | Layar penuh lalu Esc | Tata letak kembali |
| 7 | Disk hampir penuh | Pesan jelas, tidak macet |

## 12. Risiko
| Risiko | Penanganan |
|---|---|
| Turbo membuat laptop panas atau macet | Batas RAM, tombol jeda, mode Hemat |
| Kualitas GPU berbeda dari CPU | Tampilkan pilihan "Cepat" atau "Kualitas" |
| Cara tangkap baru merusak hasil | Bandingkan frame, sediakan cadangan |
| Salah hapus | Konfirmasi dan Recycle Bin |
| Aplikasi membesar karena model AI | Unduhan terpisah, opsional |
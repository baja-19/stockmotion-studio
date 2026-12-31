# PRD StockMotion Studio: v0.9.4 menuju v0.9.5

Tanggal: 31 Desember 2026. Dasar: rilis v0.9.4 (Latest), commit `a11153d`.
Riwayat PRD sebelumnya tetap ada di git. PRD jangka panjang (antrean, performa, pratinjau, hapus latar, vektor): `docs/PRD-0.9.3-0.12.md`.

## Prompt untuk AI

```text
git pull, lalu kerjakan PRD-UPGRADE.md.
Urutan: T-01, F-03, F-01 (P0), lalu F-09, F-04, F-07 (P1). P2 sesudahnya.
Aturan:
- Jangan menulis ulang dari nol. Satu commit per item.
- Minta izin sebelum memasang perangkat lunak atau menghapus data pengguna.
- Bedakan yang diuji di Linux, di runner GitHub, dan di laptop Windows.
- Simpan PRD "0.9.3 sampai 0.12" milik pemilik proyek di repo, lalu selaraskan
  nomor versi dan isinya dengan berkas ini. Bila bertentangan, tanyakan dulu.
- Setelah semua tes lulus, terbitkan 0.9.5 bertanda Latest.
```

## 1. Kondisi v0.9.4

| Hal | Keadaan |
|---|---|
| Rilis | Latest, checksum ZIP cocok |
| Baru | Render sekali klik, sisa waktu saat render, indikator tiap tahap, persen di judul dan taskbar |
| Selesai dari PRD lalu | B-01 (commit `3200da3`) |
| Tes menurut CHANGELOG, di Linux | cargo 39/39, render 8/8, antarmuka 23/23, parameter dan kontras lulus |
| Di Windows | **Belum dijalankan** |

Tes di atas tidak saya ulang.

## 2. Pekerjaan

| ID | Prioritas | Masalah dan dasar | Kriteria lulus |
|---|---|---|---|
| T-01 | P0 | v0.9.4 belum dijalankan di Windows, padahal tampilan dan alur render berubah | Di laptop uji: tes otomatis lulus; render, jeda, tutup, lanjut lewat jendela; persen muncul di taskbar |
| F-03 | P0 | Dari kode: disk hanya dicek saat rencana pertama dibuat, tidak saat Lanjut atau pindah ke CPU | Pesan muncul saat Lanjut, saat pindah ke CPU, dan sebelum Gabung; ada tes |
| F-01 | P0 | Perkiraan awal kini dari 12 frame tanpa uji pendek. Pada v0.9.2 (cara lama) 4K60 10 detik: 593 dtk vs nyata 227 dtk. Angka 0.9.4 belum diukur | Ukur dulu di laptop; selisih maksimal 15% di awal dan di 10% |
| F-09 | P1 | Batas 3,9 GB Adobe kini baru dinilai sesudah render. ProRes 4K yang panjang bisa melampauinya setelah render lama | Peringatan sebelum atau di awal render bila perkiraan di atas 3,9 GB, dengan pilihan batal |
| F-04 | P1 | `ambil-ffmpeg.ps1` tidak memeriksa checksum | Unduhan yang tidak cocok ditolak |
| F-07 | P1 | ZIP masih berisi `BUILD-*.bat` tanpa kode sumber | ZIP tanpa skrip build; `JALANKAN.bat` mengarahkan ke unduh ulang |
| F-05 | P2 | Dependensi `playwright` untuk tes antarmuka tidak tercatat | Terkunci dan ikut alur rilis |
| F-08 | P2 | Klip cerita yang dipotong diberi peringatan loop | Ada pilihan "bukan video loop" |

**Dugaan untuk diperiksa pada F-03:** perkiraan ukuran dari 12 frame yang berjauhan bisa meleset, sehingga pengecekan disk menolak atau meloloskan render secara keliru.

## 3. Uji di laptop (T-01)

Laptop uji: Athlon Silver 3050U (2 inti), RAM 10,6 GB, Windows 11, AMD.

1. Unduh ZIP v0.9.4, ekstrak ke folder baru, jalankan `JALANKAN.bat`.
2. Klik Render sekali: perkiraan awal tampil, lalu rentang dan jam selesai.
3. Jeda di tengah, tutup aplikasi, buka lagi, lanjutkan.
4. Jalankan `UJI-LAPTOP.bat` dan `UJI-BASELINE.bat`. Catat bahwa baseline masih memakai cara estimasi lama, jadi bukan ukuran untuk estimasi di aplikasi.
5. Catat waktu nyata dan perkiraan awal yang tampil di kartu job.

## 4. Target performa

- 60 detik 4K60 di bawah 25 menit (usulan). Terakhir diukur 36 menit pada v0.9.1.
- RAM puncak di bawah 2,5 GB.

## 5. Belum diuji

Semua fitur baru 0.9.4 di Windows, video 60 detik sejak 0.9.2, kegagalan GPU asli, mutu visual, dan penerimaan Adobe Stock.

## 6. Status

v0.9.5 sudah diterbitkan oleh sesi lain dengan F-03 saja. Item lain menyusul di v0.9.6; A1-A4 pindah ke v0.9.7.

| ID | Status | Diuji di |
|---|---|---|
| B-01 | Selesai (`3200da3`) | |
| T-01 | **Belum**, perlu laptop Windows | |
| F-03 | Selesai (v0.9.5) | Linux |
| F-01 | Sebagian (v0.9.6): target tercapai pada klip 10 detik di Linux; laptop dan 60 detik belum diukur | Linux |
| F-09, F-04, F-07, F-05, F-08 | Selesai (v0.9.6) | Linux dan runner GitHub |

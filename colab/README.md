# StockMotion di Google Colab

Status: **tahap 1** dari [PRD Colab Render Massal](../docs/PRD-Colab-Massal.md). Yang ada baru uji render dengan GPU.
Belum ada form unggah, antrean massal, gambar loading, atau simpan ke Drive.

## Uji render dengan GPU

[Buka di Colab](https://colab.research.google.com/github/baja-19/stockmotion-studio/blob/main/colab/StockMotion_Colab.ipynb)

1. **Runtime > Change runtime type > T4 GPU**, lalu **Runtime > Run all**. Tidak ada kompilasi; mesin render
   diunduh dari halaman rilis dan checksum-nya diperiksa.
2. Salin "Hasil uji" di sel terakhir.
3. **Runtime > Disconnect and delete runtime**.

Sandbox Chrome biasanya tidak bisa jalan di Colab, jadi dimatikan. Chrome tetap dijalankan sebagai pengguna
biasa dan internet diblokir untuk animasi. **Hanya render file HTML yang Anda percaya.**

Akun gratis bisa diputus sewaktu-waktu, dan hasil di runtime hilang saat runtime dihapus.
Baca [FAQ Google Colab](https://research.google.com/colaboratory/faq.html). Berkas diproses di server Google.
Notebook tidak meminta token, kata sandi, atau akses Drive.

`Cek_GPU.ipynb` hanya memeriksa apakah GPU bisa menggambar, tanpa render.

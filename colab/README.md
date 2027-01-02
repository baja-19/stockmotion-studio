# StockMotion di Google Colab

Status: uji render dengan GPU dan **Render Massal** (bagian bawah). Render Massal belum diukur di T4.
Rencana lengkap: [PRD Colab Render Massal](../docs/PRD-Colab-Massal.md).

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

## Render Massal

[Buka Render Massal v2 di Colab](https://colab.research.google.com/github/baja-19/stockmotion-studio/blob/main/colab/Render_Massal_v2.ipynb),
pilih runtime **T4 GPU**, **Run all**, lalu unggah ZIP. Rinciannya di [PRD Performa](../docs/PRD-Performa-Massal.md).

- Jumlah job serentak diatur otomatis, paling banyak sejumlah inti CPU.
- Hasil tiap job disalin ke Drive (`StockMotion/<nama_batch>`) begitu selesai; runtime baru melewati yang sudah jadi.
- `laporan.csv` memuat alasan status cek dan galat percobaan pertama; `metrik.csv` memuat CPU, RAM, dan GPU.

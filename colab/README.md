# StockMotion di Google Colab

Saat ini baru **uji kelayakan (C-00)**: mengukur apakah mesin render layak dijalankan di Colab.
Belum ada form, link website, atau simpan ke Drive; itu menunggu hasil uji dan persetujuan.
Notebook menguji rilis **v0.9.9**. Rencana lengkap: [PRD Colab Render Massal](../docs/PRD-Colab-Massal.md).

[Buka di Colab](https://colab.research.google.com/github/baja-19/stockmotion-studio/blob/main/colab/StockMotion_Colab.ipynb)

1. **Runtime > Change runtime type > CPU**, lalu **Runtime > Run all**.
2. Tunggu sampai sel terakhir menampilkan "Hasil C-00", lalu salin.
3. **Runtime > Disconnect and delete runtime**.
4. Ulangi dengan **T4 GPU** bila tersedia.

Build pertama dan render 4K60 di CPU bisa lama; lamanya belum diukur di Colab. Akun gratis bisa
diputus sewaktu-waktu, dan hasil di runtime hilang saat runtime dihapus.

Batasan yang perlu dibaca: [FAQ Google Colab](https://research.google.com/colaboratory/faq.html).
Berkas diproses di server Google. Notebook tidak meminta token, kata sandi, atau akses Drive.

## Cek GPU (tanpa kompilasi)

[Buka Cek_GPU di Colab](https://colab.research.google.com/github/baja-19/stockmotion-studio/blob/main/colab/Cek_GPU.ipynb),
pilih runtime **T4 GPU**, **Run all**, salin "Hasil Cek GPU", lalu hapus runtime.


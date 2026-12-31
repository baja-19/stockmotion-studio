# Lisensi pihak ketiga

Diperiksa 31 Desember 2026 pada versi yang tercantum. Dependensi Rust diperiksa otomatis di tiap push
oleh cargo-deny (`src-tauri/deny.toml`).

## Pustaka Rust yang dipakai langsung (ikut di dalam exe)

| Pustaka | Versi | Lisensi |
|---|---|---|
| tauri, tauri-build | 2.13.1, 2.8.1 | Apache-2.0 atau MIT |
| tauri-plugin-dialog | 2.9.0 | Apache-2.0 atau MIT |
| serde, serde_json | 1.0 | MIT atau Apache-2.0 |
| base64, dirs, tungstenite, ureq | 0.22, 5, 0.24, 2.12 | MIT atau Apache-2.0 |
| tiny_http | 0.12.2 | MIT atau Apache-2.0 |
| rusqlite | 0.41.1 | MIT |
| sysinfo, trash | 0.32, 5 | MIT |

SQLite yang dibundel rusqlite berstatus domain publik.

## Dependensi tidak langsung di luar MIT, Apache-2.0, BSD, ISC

Ini bawaan Tauri dan ureq, dipakai tanpa diubah. Diizinkan di `deny.toml`.

| Lisensi | Pustaka | Catatan |
|---|---|---|
| MPL-2.0 | cssparser, cssparser-macros, dtoa-short, option-ext, selectors | Copyleft per berkas; kode asli tidak diubah, sumbernya ada di crates.io |
| Unicode-3.0 | pustaka ICU, unicode-ident | Data dan kode Unicode |
| Zlib | foldhash, zlib-rs | Permisif |
| CDLA-Permissive-2.0 | webpki-roots | Data sertifikat untuk HTTPS |
| Apache-2.0 WITH LLVM-exception | target-lexicon | Hanya dipakai saat membangun |

## Program terpisah, tidak ikut di ZIP

| Program | Versi | Lisensi | Kegunaan |
|---|---|---|---|
| [FFmpeg lewat ffmpeg-static](https://github.com/eugeneware/ffmpeg-static) | b6.1.1 | GPL-3.0-or-later | Diunduh `ambil-ffmpeg.ps1` saat pertama dipakai, checksum diperiksa |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.22.3 | MIT atau Apache-2.0 | Hanya di alur rilis |
| [gitleaks](https://github.com/gitleaks/gitleaks) | 8.30.1 | MIT | Hanya di alur rilis |
| [Playwright](https://github.com/microsoft/playwright) | 1.66.1 | Apache-2.0 | Hanya untuk tes antarmuka |

Notebook Colab memasang FFmpeg, Google Chrome, dan Rust di mesin Colab; tidak ada yang disebarkan ulang.

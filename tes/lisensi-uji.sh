#!/usr/bin/env bash
# Q-01: lisensi dan kerentanan dependensi Rust. Butuh cargo-deny.
set -euo pipefail
cd "$(dirname "$0")/../src-tauri"
cargo deny check

# Uji tandingan: tanpa MIT di daftar izin, pemeriksaan harus gagal.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
sed '/^    "MIT",$/d' deny.toml > "$tmp/deny.toml"
if cargo deny --config "$tmp/deny.toml" check licenses >/dev/null 2>"$tmp/log"; then
  echo "GAGAL: lisensi di luar daftar izin tidak ditolak"; exit 1
fi
grep -q 'error\[rejected\]' "$tmp/log" || { cat "$tmp/log"; echo "GAGAL: gagal bukan karena lisensi"; exit 1; }
echo "LULUS: lisensi di luar daftar izin ditolak"

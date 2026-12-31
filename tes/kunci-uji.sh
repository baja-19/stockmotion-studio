#!/usr/bin/env bash
# Q-02: pemindai harus menangkap kunci uji, lalu seluruh riwayat repo harus bersih.
# Butuh gitleaks dan riwayat lengkap (bukan clone dangkal).
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Kunci palsu dibuat saat tes berjalan, jadi tidak pernah ikut ter-commit.
acak=$(head -c 600 /dev/urandom | LC_ALL=C tr -dc 'A-Za-z0-9')
git -C "$tmp" init -q
printf 'token = "ghp_%s"\n' "${acak:0:36}" > "$tmp/kunci.txt"
git -C "$tmp" add kunci.txt
git -C "$tmp" -c user.name=tes -c user.email=tes@example.invalid commit -qm uji
status=0
gitleaks git --redact --no-banner "$tmp" >/dev/null 2>&1 || status=$?
[ "$status" = 1 ] || { echo "GAGAL: kunci uji tidak ditangkap (kode $status)"; exit 1; }
echo "LULUS: kunci uji ditangkap"

[ "$(git -C "$repo" rev-parse --is-shallow-repository)" = false ] || { echo "GAGAL: clone dangkal, riwayat tidak lengkap"; exit 1; }
gitleaks git --redact --no-banner "$repo"
echo "LULUS: riwayat repo bersih"

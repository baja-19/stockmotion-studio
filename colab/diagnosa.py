"""K1 (docs/PRD-AI.md): cari sebab 8K144 jatuh ke CPU di T4, sekaligus ukur K2.

Mesin tidak diubah: biner rilis dijalankan apa adanya. Di sebelahnya dipasang pembungkus `ffmpeg`
yang mencatat argumen, kode keluar, dan stderr asli tiap panggilan. Pustaka standar saja.
"""
import argparse, csv, json, os, re, shlex, shutil, subprocess, sys, time
from pathlib import Path

PEMBUNGKUS = """#!/usr/bin/env python3
import json, os, subprocess, sys, time
mulai = time.time()
p = subprocess.Popen([ASLI, *sys.argv[1:]], stderr=subprocess.PIPE)
galat = p.stderr.read()
kode = p.wait()
sys.stderr.buffer.write(galat)
with open(os.environ["SM_LOG"], "a", encoding="utf-8") as f:
    f.write(json.dumps({"argumen": sys.argv[1:], "kode": kode, "detik": round(time.time() - mulai, 3),
                        "stderr": galat.decode("utf-8", "replace")[-3000:]}) + "\\n")
sys.exit(kode if kode >= 0 else 1)
"""


def matriks():
    for ukuran in ("3840x2160", "4096x2304", "7680x4320"):
        w, h = map(int, ukuran.split("x"))
        for laju in (30, 60, 120, 144):
            # bpp sama dengan engine::encode_args
            for codec, bpp, daftar_tier in (("h264_nvenc", 0.12, [""]), ("hevc_nvenc", 0.09, ["main", "high"])):
                for tier in daftar_tier:
                    for bitrate in ("bawaan", "100M", "240M", f"{round(w * h * laju * bpp / 1000)}k"):
                        for pix in ("yuv420p", "nv12"):
                            yield dict(ukuran=ukuran, laju=laju, codec=codec, tier=tier, bitrate=bitrate, pix_fmt=pix)


def uji_encode(k):
    """Encode 3 frame. `detik` termasuk menyalakan FFmpeg, jadi bukan ukuran kecepatan."""
    a = ["ffmpeg", "-hide_banner", "-v", "error", "-f", "lavfi", "-i", f"color=s={k['ukuran']}:r={k['laju']}",
         "-frames:v", "3", "-pix_fmt", k["pix_fmt"], "-c:v", k["codec"]]
    if k["bitrate"] != "bawaan":
        a += ["-b:v", k["bitrate"]]
    if k["tier"]:
        a += ["-tier", k["tier"]]
    mulai = time.time()
    try:
        p = subprocess.run(a + ["-f", "null", "-"], capture_output=True, text=True, errors="replace", timeout=120)
        kode, galat = p.returncode, p.stderr
    except subprocess.TimeoutExpired:
        kode, galat = "timeout", "lebih dari 120 detik"
    return {**k, "kode_keluar": kode, "detik": round(time.time() - mulai, 2), "stderr": "\n".join(galat.strip().splitlines()[-5:])}


def inti(galat):
    """Baris galat yang paling menjelaskan, tanpa alamat memori."""
    baris = [b.strip() for b in galat.splitlines() if b.strip()]
    pilih = next((b for b in baris if "nvenc" in b.lower()), baris[-1] if baris else "")
    return re.sub(r" @ 0x[0-9a-f]+", "", pilih).replace("|", "/")


def ringkas_matriks(hasil):
    grup = {}
    for r in hasil:
        g = grup.setdefault((r["ukuran"], r["laju"], r["codec"]), [0, 0, []])
        g[1] += 1
        if r["kode_keluar"] == 0:
            g[0] += 1
        elif inti(r["stderr"]) not in g[2]:
            g[2].append(inti(r["stderr"]))
    return ["| ukuran | laju | codec | berhasil | galat |", "|---|---|---|---|---|"] + [
        f"| {u} | {l} | {c} | {ok}/{n} | {'; '.join(e)[:300] or '-'} |" for (u, l, c), (ok, n, e) in grup.items()]


def jalur(info):
    return "JPEG (NV12 gagal)" if "NV12 gagal" in info else "NV12" if "NV12 dari GPU" in info else "JPEG"


def render(mesin, html, keluar, env, prefix, res, fps, durasi):
    """Satu render lewat biner rilis, beserta catatan semua panggilan FFmpeg-nya."""
    shutil.rmtree(keluar, ignore_errors=True)  # plan.json lama akan melewati kalibrasi
    keluar.mkdir(parents=True)
    log = keluar / "ffmpeg.jsonl"
    if prefix:
        subprocess.run(["chown", "-R", "sm:sm", str(keluar)], check=True)
    a = [*prefix, "env", *(f"{k}={v}" for k, v in {**env, "SM_LOG": str(log)}.items()), str(mesin), "cli", str(html),
         "--res", res, "--fps", str(fps), "--durasi", str(durasi), "--format", "mp4-h265", "--thread", str(os.cpu_count() or 2),
         "--out", str(keluar), "--kerja", str(keluar / "kerja"), "--json"]
    p = subprocess.run(a, capture_output=True, text=True, errors="replace", timeout=3600)
    kejadian = {}
    for baris in p.stdout.splitlines():
        if baris.startswith("{"):
            x = json.loads(baris)
            kejadian[x.get("tipe")] = x
    selesai = kejadian.get("selesai", {})
    info = selesai.get("info", "")
    m = re.search(r"frame (\d+(?:\.\d+)?) dtk", info)
    return dict(res=res, fps=fps, path=selesai.get("path"), info=info,
                encoder_mulai=kejadian.get("mulai", {}).get("encoder"),
                encoder_akhir=next((x for x in info.split(" · ") if x.startswith("lib") or x.endswith("_nvenc")), None),
                galat="" if selesai else kejadian.get("galat", {}).get("pesan") or p.stderr[-1500:],
                fps_frame=round(round(fps * durasi) / float(m[1]), 2) if m and float(m[1]) > 0 else None,
                ffmpeg=[json.loads(b) for b in log.read_text("utf-8").splitlines()] if log.exists() else [])


def ssim(a, b):
    if not (a and b):
        return None
    p = subprocess.run(["ffmpeg", "-hide_banner", "-i", a, "-i", b, "-lavfi", "ssim", "-f", "null", "-"],
                       capture_output=True, text=True, errors="replace")
    m = re.search(r"All:([\d.]+)", p.stderr)
    return float(m[1]) if m else None


def lapor_render(r):
    teks = [f"### {r['res']}@{r['fps']}: encoder mulai {r['encoder_mulai']}, akhir {r['encoder_akhir']}, "
            f"{r['fps_frame']} fps (fase frame)", r["info"] or f"GALAT: {r['galat']}", "```"]
    for c in r["ffmpeg"]:
        teks.append(f"kode={c['kode']} {c['detik']} dtk: ffmpeg {shlex.join(c['argumen'])}")
        if c["kode"] != 0:
            teks.append("STDERR: " + c["stderr"].strip())
    return teks + ["```"]


def diagnosa(biner, html, hasil, env, prefix, kasus, k1, k2):
    hasil = Path(hasil).resolve()
    (hasil / "mesin").mkdir(parents=True, exist_ok=True)
    mesin = hasil / "mesin" / "stockmotion"
    shutil.copy2(biner, mesin)
    pembungkus = hasil / "mesin" / "ffmpeg"  # mesin mencari FFmpeg di folder biner lebih dulu
    pembungkus.write_text(PEMBUNGKUS.replace("ASLI", json.dumps(shutil.which("ffmpeg"))), "utf-8")
    mesin.chmod(0o755)
    pembungkus.chmod(0o755)
    motion = hasil / "motion.html"
    shutil.copy2(html, motion)

    teks = ["## Lingkungan"]
    for a in (["nvidia-smi", "--query-gpu=name,driver_version,memory.total", "--format=csv,noheader"], ["ffmpeg", "-version"]):
        p = subprocess.run(a, capture_output=True, text=True) if shutil.which(a[0]) else None
        teks.append(p.stdout.split("\n")[0] if p and p.returncode == 0 else f"{a[0]}: tidak tersedia")

    print(f"Matriks NVENC: {len(kasus)} encode...", flush=True)
    matriks_hasil = [uji_encode(k) for k in kasus]
    if matriks_hasil:
        with open(hasil / "diagnosa.csv", "w", newline="", encoding="utf-8") as f:
            w = csv.DictWriter(f, fieldnames=list(matriks_hasil[0]))
            w.writeheader()
            w.writerows(matriks_hasil)
        teks += ["", "## K1: matriks NVENC langsung", *ringkas_matriks(matriks_hasil)]

    teks += ["", "## K1: lewat mesin"]
    for res, fps, durasi in k1:
        print(f"Render {res}@{fps}...", flush=True)
        teks += lapor_render(render(mesin, motion, hasil / f"k1-{res}-{fps}", env, prefix, res, fps, durasi))

    teks += ["", "## K2: encoder CPU dipaksa, gambar tetap di GPU",
             "| beban | sebelum: jalur, fps | sesudah: jalur, fps | SSIM |", "|---|---|---|---|"]
    for res, fps, durasi in k2:
        dua = []
        for nv12 in ("0", "1"):
            print(f"K2 {res}@{fps} SM_NV12={nv12}...", flush=True)
            # SM_FAKE_GPU: NVENC sengaja digagalkan setelah kalibrasi, mesin pindah ke libx265.
            r = render(mesin, motion, hasil / f"k2-{res}-{fps}-nv12-{nv12}",
                       {**env, "SM_FAKE_GPU": "1", "SM_NV12": nv12}, prefix, res, fps, durasi)
            dua.append(r)
        sel = [f"{jalur(r['info'])}, {r['fps_frame']} fps, {r['encoder_akhir']}" if r["path"]
               else f"GALAT: {inti(r['galat'])}" for r in dua]
        teks.append(f"| {res}@{fps} | {sel[0]} | {sel[1]} | {ssim(dua[0]['path'], dua[1]['path'])} |")

    laporan = "\n".join(teks)
    (hasil / "hasil.md").write_text(laporan, "utf-8")
    return laporan


def main():
    p = argparse.ArgumentParser()
    p.add_argument("html")
    p.add_argument("--hasil", default="/content/diagnosa-hasil")
    a = p.parse_args()
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import massal
    env, prefix, _ = massal.siapkan()
    print(diagnosa(massal.BIN, a.html, a.hasil, env, prefix, list(matriks()),
                   k1=[("7680x4320", 60, 1), ("7680x4320", 144, 1)],
                   k2=[("7680x4320", 144, 0.5), ("3840x2160", 60, 2)]))


if __name__ == "__main__":
    main()

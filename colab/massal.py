"""Render Massal StockMotion (CB-07 s.d. CB-10). Dipakai oleh Render_Massal.ipynb."""
import base64, csv, hashlib, html, json, os, re, shutil, subprocess, threading, time, urllib.request, zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

TAG = "v0.10.5"
BIN, CHROME = f"/usr/local/bin/stockmotion-{TAG}", "/usr/bin/google-chrome"
BAWAAN = dict(res="1920x1080", fps=30, durasi=10, format="mp4-h264", preset="adobe", seed=1, blur=1, supersample=False, prioritas=5)
# Nama format harus sama dengan mesin (engine::format_of).
EXT = {"mp4-h264": "mp4", "mp4-h265": "mp4", "mp4-av1": "mp4", "mov-h264": "mov", "mov-prores422": "mov", "mov-prores4444": "mov", "webm-vp9": "webm", "gif": "gif"}


def ekstrak(zip_path, tujuan):
    """Buka ZIP; tolak path yang keluar folder dan isi lebih dari 500 MB."""
    akar = Path(tujuan).resolve()
    with zipfile.ZipFile(zip_path) as z:
        if sum(i.file_size for i in z.infolist()) > 500e6:
            raise ValueError("Isi ZIP lebih dari 500 MB")
        for i in z.infolist():
            if not (akar / i.filename).resolve().is_relative_to(akar):
                raise ValueError(f"Path berbahaya di ZIP: {i.filename}")
        z.extractall(akar)
    return akar


def sesuaikan(j):
    """Di atas batas H.264 atau Adobe Stock: pakai format yang sanggup, dan catat perubahannya."""
    w, h = map(int, str(j["res"]).split("x"))
    ubah = []
    if max(w, h) > 4096 and j["format"] in ("mp4-h264", "mov-h264"):
        j["format"] = "mp4-h265"
        ubah.append("format H.265 (H.264 maksimal 4096)")
    if j["preset"] == "adobe" and (max(w, h) > 4096 or j["fps"] > 60):
        j["preset"] = "bebas"
        ubah.append("preset bebas (di luar batas Adobe Stock)")
    if ubah:
        j["catatan"] = ", ".join(ubah)


def muat(proyek, timpa=None, draf=False):
    """Baca batch.json, batch.csv, atau semua motion/*.html. Semua kesalahan dilaporkan sekaligus."""
    p = Path(proyek).resolve()
    nama, dasar = "batch", {}
    if (p / "batch.json").exists():
        d = json.loads((p / "batch.json").read_text("utf-8-sig"))
        nama, dasar, mentah = d.get("nama_batch", nama), d.get("bawaan", {}), d.get("job", [])
    elif (p / "batch.csv").exists():
        with open(p / "batch.csv", encoding="utf-8-sig", newline="") as f:
            mentah = [{k: v for k, v in r.items() if v} for r in csv.DictReader(f)]
    else:
        mentah = [{"id": f.stem[:26], "file": str(f.relative_to(p))} for f in sorted((p / "motion").glob("*.html"))]
    salah, jobs, ids = [], [], set()
    if not re.fullmatch(r"[\w-]+", str(nama)):
        salah.append("nama_batch hanya huruf, angka, - dan _")
    if not 1 <= len(mentah) <= 100:
        salah.append(f"Jumlah job harus 1 sampai 100, ada {len(mentah)}")
    for n, m in enumerate(mentah, 1):
        j = {**BAWAAN, **dasar, **m, **{k: v for k, v in (timpa or {}).items() if v not in ("", None, 0)}}
        i, berkas = str(j.get("id", "")), str(j.get("file", ""))
        di = f"job {n} ({i or '?'})"
        if not re.fullmatch(r"[A-Za-z0-9_-]{1,26}", i):
            salah.append(f"{di}: id 1-26 karakter huruf, angka, - atau _")
        if i.lower() in ids:
            salah.append(f"{di}: id ganda")
        ids.add(i.lower())
        f = (p / berkas).resolve()
        if not berkas or not f.is_relative_to(p) or not f.is_file():
            salah.append(f"{di}: file tidak ditemukan di proyek: {berkas}")
        try:
            j.update(fps=int(j["fps"]), durasi=float(j["durasi"]), seed=int(j["seed"]), blur=int(j["blur"]), prioritas=int(j["prioritas"]))
            w, h = map(int, str(j["res"]).split("x"))
            if not (16 <= w <= 7680 and 16 <= h <= 7680 and 1 <= j["fps"] <= 144 and 0 < j["durasi"] <= 60):
                salah.append(f"{di}: res maks 7680, fps 1-144, durasi maks 60 detik")
        except (ValueError, TypeError):
            salah.append(f"{di}: res, fps, durasi, seed, blur, atau prioritas bukan angka yang sah")
        if j["format"] not in EXT:
            salah.append(f"{di}: format harus salah satu dari {', '.join(EXT)}")
        if draf and not salah:  # dipilih pengguna; dicatat di layar dan laporan
            kecil = min(w, h)
            if kecil > 1080:
                j["res"] = f"{round(w * 1080 / kecil / 2) * 2}x{round(h * 1080 / kecil / 2) * 2}"
            j.update(fps=min(j["fps"], 30), supersample=False, mode="DRAF")
        j["supersample"] = str(j["supersample"]).lower() in ("true", "1", "ya")
        if not salah:
            sesuaikan(j)
        jobs.append(j)
    if salah:
        raise ValueError("\n".join(salah))
    return str(nama), jobs


def ram_tersedia(berkas="/proc/meminfo"):
    """MemAvailable dalam GB: termasuk cache yang bisa dilepas, tidak seperti halaman kosong saja."""
    for baris in Path(berkas).read_text().splitlines():
        if baris.startswith("MemAvailable:"):
            return int(baris.split()[1]) * 1024 / 1e9
    raise RuntimeError("MemAvailable tidak ditemukan")


def baca_status(folder):
    try:
        return json.loads((Path(folder) / "status.json").read_text())["job"]
    except (OSError, ValueError, KeyError):
        return {}


def salin(asal, tujuan):
    # Lewat berkas sementara, agar salinan yang terputus tidak dianggap jadi.
    sementara = Path(f"{tujuan}.tmp")
    shutil.copyfile(asal, sementara)
    os.replace(sementara, tujuan)


def jumlah_paralel(n_job, core=None, ram_gb=None):
    """Job serentak: core + 1, dibatasi RAM (kira-kira 2,5 GB per job, sisakan 2 GB) dan 12."""
    core = core or os.cpu_count() or 2
    ram_gb = ram_tersedia() if ram_gb is None else ram_gb
    return max(1, min(n_job, core + 1, int((ram_gb - 2) / 2.5), 12))


def kunci(proyek, job, penanda):
    h = hashlib.sha256(json.dumps([job, penanda, TAG], sort_keys=True).encode())
    for f in sorted(Path(proyek).rglob("*")):
        # HTML job lain tidak memengaruhi hasil job ini; aset lain iya.
        if f.is_file() and (f.suffix.lower() not in (".html", ".json", ".csv", ".gif") or f == Path(proyek) / job["file"]):
            h.update(str(f.relative_to(proyek)).encode() + f.read_bytes())
    return h.hexdigest()


def waktu(detik):
    d = int(max(0, detik))
    return f"{d // 3600}j {d % 3600 // 60}m" if d >= 3600 else f"{d // 60}m {d % 60}d"


def baris_mesin(s):
    """Pemakaian mesin saat ini, agar kelihatan bagian mana yang jadi hambatan."""
    m = s.get("mesin") or {}
    isi = [f"{s.get('fps', 0):.1f} fps"]
    for k, nama, satuan in (("cpu", "CPU", "%"), ("gpu", "GPU", "%"), ("nvenc", "NVENC", "%"), ("ram_gb", "RAM", " GB"), ("vram_gb", "RAM GPU", " GB")):
        if m.get(k) not in (None, ""):
            isi.append(f"{nama} {m[k]}{satuan}")
    return " | ".join(isi)


WARNA = {"selesai": "#188038", "gagal": "#d93025", "jalan": "#1a73e8", "periksa": "#b06000", "antre": "#9aa0a6"}


def batang(persen, warna="#1a73e8", tinggi=8):
    return (f'<div style="background:rgba(128,128,128,.25);border-radius:9px;height:{tinggi}px">'
            f'<div style="background:{warna};border-radius:9px;height:{tinggi}px;width:{min(100, max(0, persen)):.0f}%"></div></div>')


def tampilan(s, gif=None):
    """Panel progres. Tanpa animasi CSS dan tanpa <style>, agar ringan di Colab."""
    judul = ("[DRAF] " if any(r.get("mode") for r in s["job"].values()) else "") + html.escape(s["nama"])
    selesai = sum(r["status"] == "selesai" for r in s["job"].values())
    sisa = "menghitung..." if s["sisa"] is None else waktu(s["sisa"])
    status = "Selesai" if s["akhir"] else f"Sisa sekitar {sisa}"
    gambar = f'<img src="data:image/gif;base64,{gif}" width="40" style="vertical-align:middle;margin-right:8px">' if gif and not s["akhir"] else ""
    baris = "".join(
        f'<tr><td style="text-align:left;padding:3px 12px 3px 0">{html.escape(i)}</td>'
        f'<td style="text-align:left;padding:3px 12px 3px 0;color:{WARNA.get(r["status"], "inherit")}">{r["status"]}</td>'
        f'<td style="width:180px;padding:3px 12px 3px 0">{batang(100 * r["frame"] / max(1, r["total"]), WARNA.get(r["status"], "#1a73e8"), 6)}</td>'
        f'<td style="padding:3px 12px 3px 0">{r["frame"]}/{r["total"]}</td>'
        f'<td style="text-align:left">{html.escape(r.get("error", ""))[:120]}</td></tr>'
        for i, r in s["job"].items())
    catatan = "<br>".join(html.escape(a) for a in s.get("alasan", []))
    return (f'<div style="max-width:720px">{gambar}<b style="font-size:16px">{judul}: {s["persen"]:.0f}%</b> &nbsp; {selesai}/{len(s["job"])} video'
            f'<div style="margin:8px 0">{batang(s["persen"])}</div>'
            f'<div>Berjalan {waktu(s["lama"])} &middot; {status} &middot; {s["paralel"]} job serentak</div>'
            f'<div style="margin:4px 0 8px">{"Rata-rata: " if s["akhir"] else ""}{baris_mesin(s)}</div>'
            f'<table style="border-collapse:collapse;font-size:13px">{baris}</table>'
            f'<div style="font-size:12px;opacity:.7;margin-top:6px">{catatan}</div></div>')


def layar_hemat(perbarui, jeda=3.0):
    """Lapor yang memperbarui layar paling sering tiap `jeda` detik; keadaan akhir selalu ditampilkan."""
    lalu = [float("-inf")]

    def lapor(s):
        if s["akhir"] or time.monotonic() - lalu[0] >= jeda:
            lalu[0] = time.monotonic()
            perbarui(s)
    return lapor


def tabel_hasil(hasil):
    """Tabel teks untuk disalin ke pengembang: waktu tiap video dan rincian per frame."""
    baris = ["| Video | Status | Detik | Jalur | Siapkan (dtk) | Gambar | Tangkap | Transfer | (ms per frame) |", "|---|---|---|---|---|---|---|---|---|"]
    for i, r in hasil["job"].items():
        isi = [i, r["status"]] + [r.get(k, "-") for k in ("detik", "jalur", "siapkan_dtk", "gambar_ms", "tangkap_ms", "transfer_ms")]
        baris.append("| " + " | ".join(map(str, isi)) + " | |")
    return "\n".join(baris)


# Galat karena mesin kewalahan; hanya ini yang menurunkan jumlah serentak.
SUMBER_DAYA = re.compile(r"tidak merespons|tidak selesai dimuat|sesi browser|memory|memori|cannot allocate|enomem|nvenc|openencodesession|cuda|"
                         r"resource temporarily|broken pipe|no space|timed? ?out|batas waktu|crash", re.I)
TUNGGU_MULAI = 120.0  # detik: job berikutnya menunggu job sebelumnya mengirim progres
JEDA = 1.0


def sumber_daya(galat, kode):
    return kode in (-9, 137) or (not galat.startswith("Kode ") and bool(SUMBER_DAYA.search(galat)))


def angka_mesin(lalu):
    """CPU (persen sejak panggilan sebelumnya), RAM terpakai, dan GPU. `lalu` = penyimpan angka sebelumnya."""
    t = [int(x) for x in Path("/proc/stat").read_text().split("\n", 1)[0].split()[1:9]]
    total, diam = sum(t), t[3] + t[4]
    dt, dd = total - lalu.get("total", 0), diam - lalu.get("diam", 0)
    lalu.update(total=total, diam=diam)
    info = dict(l.split(":", 1) for l in Path("/proc/meminfo").read_text().splitlines())
    d = dict(cpu=round(100 * (1 - dd / dt), 1) if dt > 0 else "", ram_gb=round((int(info["MemTotal"].split()[0]) - int(info["MemAvailable"].split()[0])) * 1024 / 1e9, 2),
             gpu="", nvenc="", vram_gb="")
    if shutil.which("nvidia-smi"):
        try:
            x = subprocess.run(["nvidia-smi", "--query-gpu=utilization.gpu,utilization.encoder,memory.used", "--format=csv,noheader,nounits"],
                               capture_output=True, text=True, timeout=5).stdout.split("\n")[0].split(",")
            d.update(gpu=int(x[0]), nvenc=int(x[1]), vram_gb=round(int(x[2]) / 1024, 2))
        except (ValueError, IndexError, subprocess.TimeoutExpired):
            pass
    return d


def rata_mesin(sampel):
    """Rata-rata selama render. Sampel terakhir saja menyesatkan: mesin sudah diam."""
    hasil = {}
    for k in ("cpu", "ram_gb", "gpu", "nvenc", "vram_gb"):
        v = [x[k] for x in sampel if x.get(k) not in (None, "")]
        if v:
            hasil[k] = round(sum(v) / len(v), 1)
    return hasil


def per_frame(info):
    """Rincian dari keterangan mesin. Angka render nyata diutamakan daripada angka kalibrasi."""
    info = info or ""
    hasil = {}
    m = re.search(r"render nyata: gambar (\d+) ms, tangkap (\d+) ms, transfer (\d+) ms", info)
    if m:
        hasil = dict(zip(("gambar_ms", "tangkap_ms", "transfer_ms"), map(int, m.groups())))
    else:
        m = re.search(r"per frame: gambar (\d+) ms, tangkap (\d+) ms, transfer (\d+) ms, encode (\d+) ms", info)
        if m:
            hasil = dict(zip(("gambar_ms", "tangkap_ms", "transfer_ms", "encode_ms"), map(int, m.groups())))
    if hasil:
        hasil["jalur"] = "NV12 gagal, JPEG" if "NV12 gagal" in info else "NV12" if "NV12 dari GPU" in info else "JPEG"
    m = re.search(r"siapkan ([\d.]+) dtk", info)
    if m:
        hasil["siapkan_dtk"] = float(m[1])
    return hasil


def argumen(job, berkas, out, kerja, thread, sendiri):
    a = [BIN, "cli", str(berkas), "--out", str(out), "--kerja", str(kerja), "--json", "--thread", str(thread)]
    for k in ("res", "fps", "durasi", "format", "preset", "seed", "blur"):
        a += [f"--{k}", f"{job[k]:g}" if k == "durasi" else str(job[k])]
    if not sendiri:
        a += ["--worker", "1"]
    return a + (["--supersample"] if job["supersample"] else [])


def render_massal(proyek, hasil, env=None, prefix=(), paralel=0, lapor=None, penanda="", biner=None, drive=None, timpa=None, draf=False):
    """Render semua job. Job selesai dengan kunci sama dilewati. Mengembalikan isi status.json."""
    global BIN
    BIN = biner or BIN
    proyek = Path(proyek).resolve()
    nama, jobs = muat(proyek, timpa, draf)
    akar = Path(hasil).resolve() / nama
    for d in ("video", "thumb", "log", "tmp"):
        (akar / d).mkdir(parents=True, exist_ok=True)
    if prefix:  # pengguna biasa harus bisa menulis hasil
        subprocess.run(["chown", "-R", "sm:sm", str(akar), str(proyek)], check=True)
    lama = baca_status(akar)
    tujuan_drive = Path(drive) / nama if drive else None
    kunci_drive = threading.Lock()
    if tujuan_drive:
        for d in ("video", "thumb"):
            (tujuan_drive / d).mkdir(parents=True, exist_ok=True)
        # Runtime baru: ambil kembali job yang sudah selesai dari Drive.
        for i, r in baca_status(tujuan_drive).items():
            asal = next(tujuan_drive.glob(f"video/{i}.*"), None)
            if r.get("status") == "selesai" and asal and lama.get(i, {}).get("status") != "selesai":
                salin(asal, akar / "video" / asal.name)
                if (tujuan_drive / "thumb" / f"{i}.jpg").exists():
                    salin(tujuan_drive / "thumb" / f"{i}.jpg", akar / "thumb" / f"{i}.jpg")
                lama[i] = r
    status = {}
    for j in jobs:
        k = kunci(proyek, j, penanda)
        r = lama.get(j["id"], {})
        jadi = r.get("status") == "selesai" and r.get("kunci") == k and (akar / "video" / f"{j['id']}.{EXT[j['format']]}").exists()
        total = round(j["durasi"] * j["fps"])
        status[j["id"]] = r if jadi else dict(status="antre", kunci=k, percobaan=0, frame=0, total=total, mode=j.get("mode", ""))
    antre = sorted((j for j in jobs if status[j["id"]]["status"] != "selesai"), key=lambda j: (j["prioritas"], -j["durasi"] * j["fps"] * eval_luas(j)))
    # Otomatis tidak melebihi jumlah inti: frame diambil dan dikonversi di CPU, job tambahan hanya menghabiskan RAM.
    J = paralel or min(jumlah_paralel(max(1, len(antre))), os.cpu_count() or 2)
    # Otomatis (paralel=0): mulai dari 1, naik selama total piksel per detik bertambah lebih dari 5%.
    luas = {j["id"]: eval_luas(j) for j in jobs}
    tingkat = dict(sejak=time.time(), kerja=0.0, sukses=0, sebelum=None, plafon=J, puncak=0)
    # gelombang: naik tiap batas berubah, agar banyak kegagalan serempak hanya menurunkan satu tingkat.
    gelombang, sukses, berjalan_sejak = [0], [0], {}
    batas, mulai, dilewati = [J if paralel else 1], time.time(), sum(r["frame"] for r in status.values())
    kunci_data = threading.Lock()
    alasan_serentak, mesin_kini, sampel = [], {}, []

    def catat(pesan):
        alasan_serentak.append(f"{waktu(time.time() - mulai)}: {pesan}")

    for c in sorted({j["catatan"] for j in antre if j.get("catatan")}):
        catat(c)
    # T4 gratis (2 inti): 2 job serentak terukur selalu lebih lambat (3 kali uji), jadi tidak dicoba.
    if not paralel and penanda == "egl" and (os.cpu_count() or 2) <= 2:
        tingkat["plafon"] = 1
    mampu = jumlah_paralel(max(1, len(antre)))
    if paralel > mampu:
        catat(f"PERINGATAN: PARALEL={paralel} melebihi perkiraan kemampuan mesin ini ({mampu} job)")

    def simpan():  # pemanggil memegang kunci_data
        (akar / "status.tmp").write_text(json.dumps(dict(nama_batch=nama, versi_app=TAG, serentak=alasan_serentak, job=status), indent=1))
        os.replace(akar / "status.tmp", akar / "status.json")

    def ringkasan(akhir=False):
        with kunci_data:
            total = sum(r["total"] for r in status.values())
            beres = sum(r["total"] if r["status"] in ("selesai", "gagal", "periksa") else r["frame"] for r in status.values())
            baru, lewat = beres - dilewati, time.time() - mulai
            sisa = (total - beres) / (baru / lewat) if baru > 0 else None
            return dict(nama=nama, persen=100 * beres / total, lama=lewat, sisa=0 if akhir else sisa, paralel=batas[0], akhir=akhir, alasan=alasan_serentak[-4:], mesin=rata_mesin(sampel) if akhir else dict(mesin_kini), fps=max(0, baru) / max(1e-6, lewat),
                        job={i: dict(r) for i, r in status.items()})

    def ke_drive(*berkas):
        if not tujuan_drive:
            return
        with kunci_drive:
            for f in berkas:
                if f.exists():
                    salin(f, tujuan_drive / f.relative_to(akar))
            with kunci_data:
                simpan()
            salin(akar / "status.json", tujuan_drive / "status.json")

    def kerja_total():
        return sum(r["frame"] * luas[i] for i, r in status.items())

    def ubah(baru, sebab):
        catat(f"{'naik' if baru > batas[0] else 'turun'} {batas[0]} ke {baru}: {sebab}")
        batas[0] = baru
        gelombang[0] += 1
        sukses[0] = 0
        tingkat.update(sejak=time.time(), kerja=kerja_total(), sukses=0)

    def atur_otomatis():
        tingkat["sukses"] += 1
        if tingkat["sukses"] < 2:
            return
        laju = (kerja_total() - tingkat["kerja"]) / max(1e-6, time.time() - tingkat["sejak"])
        sebelum = tingkat["sebelum"]
        if sebelum and batas[0] > sebelum[0] and laju <= sebelum[1] * 1.05:
            tingkat["plafon"] = sebelum[0]
            ubah(sebelum[0], f"total tidak bertambah 5% ({laju / 1e6:.0f} vs {sebelum[1] / 1e6:.0f} megapiksel/detik)")
        elif batas[0] < tingkat["plafon"]:
            tingkat["sebelum"] = (batas[0], laju)
            ubah(batas[0] + 1, f"mencoba; sekarang {laju / 1e6:.0f} megapiksel/detik")
        else:
            tingkat["sukses"] = 0

    def selesaikan(j, path, kerja):
        r, i = status[j["id"]], j["id"]
        try:
            video = akar / "video" / f"{i}.{EXT[j['format']]}"
            shutil.move(path, video)
            cek = subprocess.run([BIN, "cli", "--cek", str(video)], capture_output=True, text=True).stdout
            subprocess.run(["ffmpeg", "-y", "-v", "error", "-i", str(video), "-frames:v", "1", "-vf", "scale=320:-2", str(akar / "thumb" / f"{i}.jpg")])
            with kunci_data:
                r["cek"] = next((x.split(":", 1)[1].strip() for x in cek.splitlines() if x.startswith("HASIL:")), "?")
                r["alasan"] = "; ".join(" ".join(x.split()) for x in cek.splitlines() if x.startswith(("GAGAL", "PERINGATAN")))
                r.update(status="selesai", ukuran=video.stat().st_size)
                r.pop("error", None)  # riwayat tiap percobaan tetap ada di r["riwayat"]
            shutil.rmtree(kerja, ignore_errors=True)
            try:
                ke_drive(video, akar / "thumb" / f"{i}.jpg")
            except OSError as e:
                with kunci_data:
                    r["alasan"] = f"{r['alasan']}; gagal disalin ke Drive: {e}"
        except Exception as e:
            with kunci_data:
                r.update(status="gagal", error=f"setelah render: {e}")

    def satu(j):
        r, i = status[j["id"]], j["id"]
        out, kerja = akar / "tmp" / i, akar / "tmp" / f"{i}-kerja-{r['kunci'][:8]}"
        out.mkdir(exist_ok=True)
        if prefix:
            subprocess.run(["chown", "-R", "sm:sm", str(out)], check=True)
        awal, path, galat = time.time(), None, ""
        a = argumen(j, proyek / j["file"], out, kerja, max(1, (os.cpu_count() or 2) // J), len(jobs) == 1)
        with open(akar / "log" / f"{i}.jsonl", "a") as log, open(akar / "log" / f"{i}.err", "w") as err:
            p = subprocess.Popen([*prefix, "env", *(f"{k}={v}" for k, v in (env or {}).items()), *a], stdout=subprocess.PIPE, stderr=err, text=True)
            for baris in p.stdout:
                log.write(baris)
                try:
                    d = json.loads(baris)
                    with kunci_data:
                        if d["tipe"] == "mulai":
                            r.update(encoder=d["encoder"], renderer=d["renderer"])
                        elif d["tipe"] == "progres":
                            berjalan_sejak.pop(i, None)
                            r["frame"] = d["frame"]
                        elif d["tipe"] == "selesai":
                            path = d["path"]
                            r.update(per_frame(d.get("info")))
                            sebab = re.search(r"Encoder GPU gagal, dilanjutkan dengan CPU \(([^·]*)\)", d.get("info") or "")
                            if sebab:
                                catat(f"{i}: encoder GPU gagal, memakai CPU: {sebab[1][:160]}")
                        elif d["tipe"] == "galat":
                            galat = d["pesan"]
                except (ValueError, KeyError, TypeError):
                    pass
            p.wait()
        if p.returncode == 0 and path:
            with kunci_data:
                r.update(status="periksa", frame=r["total"], detik=round(time.time() - awal, 1))
            # Cek dan thumbnail di luar slot render, agar job berikutnya langsung mulai.
            periksa[i] = pemeriksa.submit(selesaikan, j, path, kerja)
            return True
        r["kode"] = p.returncode
        r["error"] = (galat or (akar / "log" / f"{i}.err").read_text(errors="replace")[-300:] or f"keluar {p.returncode}").strip()
        return False

    jalan, periksa, pemeriksa = {}, {}, ThreadPoolExecutor(max_workers=2)
    metrik, cpu_lalu, metrik_berikut = open(akar / "metrik.csv", "w", newline=""), {}, 0.0
    tulis_metrik = csv.DictWriter(metrik, ["detik", "cpu", "ram_gb", "gpu", "nvenc", "vram_gb", "jalan", "frame"])
    tulis_metrik.writeheader()

    def bungkus(j):
        try:
            ok = satu(j)
        except Exception as e:  # satu job rusak tidak boleh menghentikan batch
            ok, status[j["id"]]["error"] = False, str(e)
        with kunci_data:
            r = status[j["id"]]
            berjalan_sejak.pop(j["id"], None)
            if ok and not paralel:
                atur_otomatis()
            elif ok:
                sukses[0] += 1
                if sukses[0] >= 2 and batas[0] < J:
                    ubah(batas[0] + 1, "2 job berhasil berturut-turut")
            if not ok:
                r.setdefault("riwayat", []).append(dict(percobaan=r["percobaan"], serentak=batas[0], galat=r["error"][:300]))
                # Kode animasi yang error akan error lagi: tidak diulang.
                berat = sumber_daya(r["error"], r.get("kode"))
                sukses[0] = 0
                if berat and batas[0] > 1 and r.get("gelombang") == gelombang[0]:
                    ubah(batas[0] - 1, f"{j['id']} gagal karena sumber daya: {r['error'][:100]}")
                    tingkat["sebelum"] = None
                # Kegagalan karena keramaian diberi kesempatan lebih banyak.
                if r["percobaan"] <= (4 if berat and J > 1 else 2) and not r["error"].startswith("Kode "):
                    r.update(status="antre", frame=0)
                    antre.append(j)
                else:
                    r["status"] = "gagal"

    while antre or jalan or any(not f.done() for f in periksa.values()):
        # Satu per satu: job berikutnya baru dimulai setelah yang sebelumnya sudah menggambar.
        while antre and len(jalan) < batas[0] and all(time.time() - t > TUNGGU_MULAI for t in list(berjalan_sejak.values())):
            j = antre.pop(0)
            with kunci_data:
                berjalan_sejak[j["id"]] = time.time()
                status[j["id"]].update(status="jalan", percobaan=status[j["id"]]["percobaan"] + 1, gelombang=gelombang[0])
            tingkat["puncak"] = max(tingkat["puncak"], len(jalan) + 1)
            jalan[j["id"]] = t = threading.Thread(target=bungkus, args=(j,), daemon=True)
            t.start()
        time.sleep(JEDA)
        jalan = {i: t for i, t in jalan.items() if t.is_alive()}
        with kunci_data:
            simpan()
        if time.time() >= metrik_berikut:
            metrik_berikut = time.time() + 2
            with kunci_data:
                frame = sum(r["frame"] for r in status.values())
            angka = angka_mesin(cpu_lalu)
            mesin_kini.update(angka)
            if jalan:
                sampel.append(angka)
            tulis_metrik.writerow(dict(detik=round(time.time() - mulai, 1), jalan=len(jalan), frame=frame, **angka))
            metrik.flush()
        if lapor:
            lapor(ringkasan())
    pemeriksa.shutdown()
    metrik.close()
    rata = {k: [r[k] for r in status.values() if k in r] for k in ("gambar_ms", "tangkap_ms", "transfer_ms", "encode_ms")}
    rata = {k: sum(v) / len(v) for k, v in rata.items() if v}
    hambatan = "Hambatan terbesar per frame: {0} {1:.0f} ms".format(max(rata, key=rata.get)[:-3], max(rata.values())) if rata else ""
    simpan()
    with open(akar / "laporan.csv", "w", newline="") as f:
        w = csv.DictWriter(f, ["id", "status", "mode", "detik", "total", "ukuran", "encoder", "renderer", "cek", "alasan", "percobaan", "galat_pertama", "jalur", "siapkan_dtk", "gambar_ms", "tangkap_ms", "transfer_ms", "encode_ms", "error"], extrasaction="ignore")
        w.writeheader()
        w.writerows({"id": i, **r, "galat_pertama": (r.get("riwayat") or [{}])[0].get("galat", "")} for i, r in status.items())
    with zipfile.ZipFile(akar / f"hasil-{nama}.zip", "w") as z:
        for f in [akar / "laporan.csv", akar / "metrik.csv", *akar.glob("video/*"), *akar.glob("thumb/*")]:
            z.write(f, f.relative_to(akar))
    try:
        ke_drive(akar / "laporan.csv", akar / "metrik.csv")
    except OSError as e:
        print("PERINGATAN: laporan gagal disalin ke Drive:", e)
    if lapor:
        lapor(ringkasan(True))
    return dict(nama_batch=nama, job=status, folder=str(akar), detik=time.time() - mulai, hambatan=hambatan, serentak=alasan_serentak, puncak=tingkat["puncak"])


def eval_luas(j):
    w, h = str(j["res"]).split("x")
    return int(w) * int(h)


def ukur_paralel(proyek, hasil, env=None, prefix=(), daftar=(1, 2, 3, 5, 10), durasi=5, penanda="", biner=None):
    """S-01: render batch yang sama dengan beberapa nilai PARALEL. Durasi dipendekkan agar pengukuran singkat."""
    tabel = []
    for n in daftar:
        h = render_massal(proyek, Path(hasil) / f"ukur-{n}-{int(time.time())}", env, prefix, n, None, penanda, biner, timpa={"durasi": durasi})
        frame = sum(r["frame"] for r in h["job"].values() if r["status"] == "selesai")
        tabel.append(dict(paralel=n, puncak=h["puncak"], detik=round(h["detik"], 1), fps=round(frame / h["detik"], 2),
                          gagal=sum(r["status"] == "gagal" for r in h["job"].values()),
                          diulang=sum(len(r.get("riwayat", [])) for r in h["job"].values())))
        print("| PARALEL {paralel} | serentak tercapai {puncak} | {detik} dtk | {fps} fps | gagal {gagal} | diulang {diulang} |".format(**tabel[-1]))
    return tabel


def ukur_nvenc(detik=5):
    """G-01: fps encoder NVENC 4K dengan sumber sintetis (perkiraan kasar, tanpa Chrome). None = tidak ada NVENC."""
    mulai = time.time()
    r = subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"color=c=gray:s=3840x2160:r=60:d={detik}", "-pix_fmt", "yuv420p",
                        "-c:v", "h264_nvenc", "-f", "null", "-"], capture_output=True)
    return None if r.returncode else round(60 * detik / (time.time() - mulai), 1)


def galeri(folder):
    """Q-04: thumbnail dan status cek tiap job."""
    kartu = []
    for i, r in baca_status(folder).items():
        gambar = Path(folder) / "thumb" / f"{i}.jpg"
        img = f'<img width="240" src="data:image/jpeg;base64,{base64.b64encode(gambar.read_bytes()).decode()}"><br>' if gambar.exists() else ""
        kartu.append(f'<figure style="display:inline-block;margin:6px;text-align:center">{img}<b>{html.escape(i)}</b><br>{r.get("status")} | cek: {html.escape(r.get("cek", "-"))}</figure>')
    return "".join(kartu)


def siapkan():
    """Pasang alat di runtime Colab (root). Mengembalikan (env, prefix, penanda renderer)."""
    def sh(c):
        subprocess.run(["bash", "-o", "pipefail", "-c", c], check=True)
    sh("apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq ffmpeg curl vulkan-tools libvulkan1 fonts-dejavu fonts-liberation fonts-noto-color-emoji >/dev/null")
    gpu = shutil.which("nvidia-smi") is not None
    if gpu:
        sh("DEBIAN_FRONTEND=noninteractive apt-get install -y -qq libnvidia-gl-$(nvidia-smi --query-gpu=driver_version --format=csv,noheader | head -1 | cut -d. -f1) >/dev/null || echo 'PERINGATAN: pustaka grafis NVIDIA gagal dipasang'")
    if not os.path.exists(CHROME):
        sh("curl -fsSL -o /tmp/chrome.deb https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq /tmp/chrome.deb >/dev/null")
    basis = f"https://github.com/baja-19/stockmotion-studio/releases/download/{TAG}/stockmotion-linux-x64"
    isi = urllib.request.urlopen(basis, timeout=120).read()
    if hashlib.sha256(isi).hexdigest() != urllib.request.urlopen(basis + ".sha256", timeout=60).read().decode().split()[0]:
        raise RuntimeError("Checksum tidak cocok, berkas ditolak")
    Path(BIN).write_bytes(isi)
    os.chmod(BIN, 0o755)
    if subprocess.run(["id", "sm"], capture_output=True).returncode:
        sh("useradd -m sm")
    prefix = ["runuser", "-u", "sm", "--"]
    env = {"HOME": "/home/sm", "SM_BROWSER": CHROME}
    uji = [*prefix, "env", "HOME=/home/sm", CHROME, "--headless=new", "--dump-dom", "about:blank"]
    if subprocess.run(uji, capture_output=True, timeout=90).returncode:
        env["SM_NO_SANDBOX"] = "1"
        print("PERINGATAN: sandbox Chrome dimatikan. Hanya render HTML yang Anda percaya.")
    if gpu:
        env["SM_BROWSER_ARGS"] = "--use-angle=gl-egl"
    return env, prefix, "egl" if gpu else "cpu"

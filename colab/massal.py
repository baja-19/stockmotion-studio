"""Render Massal StockMotion (CB-07 s.d. CB-10). Dipakai oleh Render_Massal.ipynb."""
import base64, csv, hashlib, html, json, os, re, shutil, subprocess, threading, time, urllib.request, zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

TAG = "v0.10.0"
BIN, CHROME = f"/usr/local/bin/stockmotion-{TAG}", "/usr/bin/google-chrome"
BAWAAN = dict(res="1920x1080", fps=30, durasi=10, format="mp4-h264", preset="adobe", seed=1, blur=1, supersample=False, prioritas=5)
EXT = {"mp4-h264": "mp4", "mp4-hevc": "mp4", "mov-prores": "mov", "webm-vp9": "webm"}


def catat_galat(r, percobaan, pesan):
    """Simpan galat setiap percobaan tanpa menghapus galat pertama."""
    pesan = str(pesan or "Tidak ada pesan galat").strip()
    item = {
        "percobaan": int(percobaan),
        "waktu": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "galat": pesan,
    }
    r.setdefault("riwayat_galat", []).append(item)
    if not r.get("galat_pertama"):
        r["galat_pertama"] = pesan


def galat_sumber_daya(pesan):
    """Kenali galat kapasitas; galat acak atau kode animasi tidak menurunkan paralelisme."""
    teks = str(pesan or "").lower().replace("_", " ")
    penanda = (
        "out of memory", "out-of-memory", "outofmemory", "memory error", "memoryerror",
        "cannot allocate memory", "failed to allocate", "allocation failed",
        "insufficient memory", "not enough memory", "resource exhausted",
        "out of device memory", "out of host memory", "insufficient resources",
        "gpu memory", "vram", "cuda out of memory", "no space left on device",
        "too many open files", "cannot create new thread", "killed process",
    )
    return any(x in teks for x in penanda) or bool(re.search(r"\boom\b", teks))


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


def muat(proyek):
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
        j = {**BAWAAN, **dasar, **m}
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
            if not (16 <= w <= 4096 and 16 <= h <= 4096 and 1 <= j["fps"] <= 60 and 0 < j["durasi"] <= 60):
                salah.append(f"{di}: res maks 4096, fps 1-60, durasi maks 60 detik")
        except (ValueError, TypeError):
            salah.append(f"{di}: res, fps, durasi, seed, blur, atau prioritas bukan angka yang sah")
        if j["format"] not in EXT:
            salah.append(f"{di}: format harus salah satu dari {', '.join(EXT)}")
        j["supersample"] = str(j["supersample"]).lower() in ("true", "1", "ya")
        jobs.append(j)
    if salah:
        raise ValueError("\n".join(salah))
    return str(nama), jobs


def mem_available_gb(meminfo="/proc/meminfo"):
    """Baca MemAvailable Linux; gunakan API RAM tersedia Windows hanya untuk tes lokal."""
    if os.name == "nt" and str(meminfo) == "/proc/meminfo":
        import ctypes

        class MEMORYSTATUSEX(ctypes.Structure):
            _fields_ = [
                ("dwLength", ctypes.c_ulong), ("dwMemoryLoad", ctypes.c_ulong),
                ("ullTotalPhys", ctypes.c_ulonglong), ("ullAvailPhys", ctypes.c_ulonglong),
                ("ullTotalPageFile", ctypes.c_ulonglong), ("ullAvailPageFile", ctypes.c_ulonglong),
                ("ullTotalVirtual", ctypes.c_ulonglong), ("ullAvailVirtual", ctypes.c_ulonglong),
                ("ullAvailExtendedVirtual", ctypes.c_ulonglong),
            ]

        mem = MEMORYSTATUSEX()
        mem.dwLength = ctypes.sizeof(MEMORYSTATUSEX)
        if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(mem)):
            raise OSError("GlobalMemoryStatusEx gagal membaca RAM tersedia")
        return mem.ullAvailPhys / 1e9

    teks = Path(meminfo).read_text("utf-8")
    for baris in teks.splitlines():
        if baris.startswith("MemAvailable:"):
            bagian = baris.split()
            if len(bagian) >= 2 and bagian[1].isdigit():
                return int(bagian[1]) * 1024 / 1e9
            break
    raise RuntimeError(f"MemAvailable tidak ditemukan atau tidak valid di {meminfo}")


def jumlah_paralel(n_job, core=None, ram_gb=None):
    """Job serentak: core + 1, dibatasi MemAvailable (2,5 GB/job, sisakan 2 GB) dan 12."""
    core = core or os.cpu_count() or 2
    if ram_gb is None:
        ram_gb = mem_available_gb()
    return max(1, min(n_job, core + 1, int((ram_gb - 2) / 2.5), 12))


def normalisasi_mode(mode):
    nilai = str(mode or "Final").strip().lower()
    if nilai in ("final", "normal", "penuh"):
        return "Final"
    if nilai in ("draf", "draf (1080p30)", "draft"):
        return "Draf"
    raise ValueError("Mode render harus Final atau Draf (1080p30)")


def terapkan_mode(jobs, mode):
    """Salin job dan ubah hanya saat pengguna memilih mode Draf."""
    mode = normalisasi_mode(mode)
    hasil = [dict(j) for j in jobs]
    if mode == "Draf":
        for j in hasil:
            j["res"] = "1920x1080"
            j["fps"] = 30
    return hasil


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


def cpu_times(stat_file="/proc/stat"):
    """Ambil total dan waktu idle CPU dari counter Linux /proc/stat."""
    try:
        baris = next(x for x in Path(stat_file).read_text("utf-8").splitlines() if x.startswith("cpu "))
        angka = [int(x) for x in baris.split()[1:]]
        if len(angka) < 4:
            return None
        # guest/guest_nice sudah termasuk dalam user/nice; jangan dihitung dua kali.
        return sum(angka[:8]), angka[3] + (angka[4] if len(angka) > 4 else 0)
    except (OSError, ValueError, StopIteration):
        return None


def cpu_persen(sebelum, sesudah):
    if not sebelum or not sesudah:
        return ""
    total = sesudah[0] - sebelum[0]
    idle = sesudah[1] - sebelum[1]
    if total <= 0:
        return ""
    return round(max(0.0, min(100.0, 100.0 * (total - idle) / total)), 1)


def info_ram(meminfo="/proc/meminfo"):
    """Kembalikan total, tersedia, dan terpakai dalam GB."""
    if os.name == "nt" and str(meminfo) == "/proc/meminfo":
        import ctypes

        class MEMORYSTATUSEX(ctypes.Structure):
            _fields_ = [
                ("dwLength", ctypes.c_ulong), ("dwMemoryLoad", ctypes.c_ulong),
                ("ullTotalPhys", ctypes.c_ulonglong), ("ullAvailPhys", ctypes.c_ulonglong),
                ("ullTotalPageFile", ctypes.c_ulonglong), ("ullAvailPageFile", ctypes.c_ulonglong),
                ("ullTotalVirtual", ctypes.c_ulonglong), ("ullAvailVirtual", ctypes.c_ulonglong),
                ("ullAvailExtendedVirtual", ctypes.c_ulonglong),
            ]

        mem = MEMORYSTATUSEX()
        mem.dwLength = ctypes.sizeof(MEMORYSTATUSEX)
        if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(mem)):
            total = mem.ullTotalPhys / 1e9
            tersedia = mem.ullAvailPhys / 1e9
            return {"ram_total_gb": round(total, 3), "ram_available_gb": round(tersedia, 3),
                    "ram_used_gb": round(max(0, total - tersedia), 3)}
        return {}

    nilai = {}
    try:
        for baris in Path(meminfo).read_text("utf-8").splitlines():
            bagian = baris.split()
            if len(bagian) >= 2 and bagian[0] in ("MemTotal:", "MemAvailable:"):
                nilai[bagian[0]] = int(bagian[1]) * 1024 / 1e9
    except (OSError, ValueError):
        return {}
    if "MemTotal:" not in nilai or "MemAvailable:" not in nilai:
        return {}
    total, tersedia = nilai["MemTotal:"], nilai["MemAvailable:"]
    return {"ram_total_gb": round(total, 3), "ram_available_gb": round(tersedia, 3),
            "ram_used_gb": round(max(0, total - tersedia), 3)}


def info_gpu():
    """Ambil utilisasi GPU, memori GPU, dan encoder dari nvidia-smi bila tersedia."""
    if not shutil.which("nvidia-smi"):
        return {}
    try:
        p = subprocess.run(
            ["nvidia-smi", "--query-gpu=utilization.gpu,memory.used,memory.total,utilization.encoder",
             "--format=csv,noheader,nounits"],
            capture_output=True, text=True, timeout=2, check=False,
        )
        if p.returncode != 0 or not p.stdout.strip():
            return {}
        bagian = [x.strip() for x in p.stdout.splitlines()[0].split(",")]
        if len(bagian) < 4:
            return {}

        def angka_atau_kosong(nilai):
            try:
                return float(nilai)
            except (TypeError, ValueError):
                return ""

        return {
            "gpu_util_percent": angka_atau_kosong(bagian[0]),
            "gpu_memory_used_mb": angka_atau_kosong(bagian[1]),
            "gpu_memory_total_mb": angka_atau_kosong(bagian[2]),
            "encoder_util_percent": angka_atau_kosong(bagian[3]),
        }
    except (OSError, ValueError, subprocess.SubprocessError):
        return {}


def parse_engine_info(info, total_frame):
    """Ambil angka kalibrasi per-frame dan fase aktual dari kolom info CLI."""
    info = str(info or "")
    hasil = {}
    pola = (
        ("gambar_ms_per_frame", "gambar"),
        ("tangkap_ms_per_frame", "tangkap"),
        ("transfer_ms_per_frame", "transfer"),
        ("encode_ms_per_frame", "encode"),
    )
    for kunci, label in pola:
        m = re.search(rf"\b{label}\s+([\d.]+)\s*ms\b", info)
        if m:
            hasil[kunci] = float(m.group(1))
            hasil[kunci.replace("_ms_per_frame", "_estimasi_detik")] = round(float(m.group(1)) * total_frame / 1000, 3)
    fase = (
        ("siapkan_detik", "siapkan"),
        ("render_frame_detik", "frame"),
        ("gabung_detik", "gabung"),
        ("verifikasi_detik", "verifikasi"),
    )
    for kunci, label in fase:
        m = re.search(rf"\b{label}\s+([\d.]+)\s*dtk\b", info)
        if m:
            hasil[kunci] = float(m.group(1))
    return hasil


def alasan_cek(output):
    """Kumpulkan alasan dari baris PERINGATAN/GAGAL keluaran CLI --cek."""
    alasan = []
    for baris in str(output or "").splitlines():
        keadaan = baris[:11].strip().upper()
        if keadaan not in ("PERINGATAN", "GAGAL"):
            continue
        nama = baris[12:40].strip() if len(baris) >= 40 else ""
        detail = baris[41:].strip() if len(baris) > 41 else ""
        alasan.append(": ".join(x for x in (keadaan, nama, detail) if x))
    return "; ".join(alasan)


def analisis_hambatan(status):
    """Pilih tahap per-frame terbesar dari estimasi kalibrasi job yang selesai."""
    tahap = (
        ("gambar", "gambar_ms_per_frame"),
        ("tangkap", "tangkap_ms_per_frame"),
        ("transfer", "transfer_ms_per_frame"),
        ("encode", "encode_ms_per_frame"),
    )
    rata = {}
    for label, kunci in tahap:
        nilai = [float(r[kunci]) for r in status.values()
                 if r.get("status") == "selesai" and r.get(kunci) not in (None, "")]
        if nilai:
            rata[label] = sum(nilai) / len(nilai)
    total = sum(rata.values())
    if not rata or total <= 0:
        return {"status": "belum_terukur", "alasan": "Mesin belum memberikan data tahap per-frame."}
    utama, ms = max(rata.items(), key=lambda x: x[1])
    return {
        "status": "estimasi_kalibrasi",
        "tahap_terbesar": utama,
        "ms_per_frame": round(ms, 2),
        "porsi_persen": round(100 * ms / total, 1),
        "rata_ms_per_frame": {k: round(v, 2) for k, v in rata.items()},
        "metode": "Rata-rata data kalibrasi per-frame yang dikirim mesin pada tiap job; bukan profil T4.",
    }


def tampilan(s, gif=None):
    """HTML gambar loading, progres batch, perkiraan sisa waktu, dan alasan perubahan paralel."""
    gambar = (f'<img src="data:image/gif;base64,{gif}" width="64">' if gif else
              '<div style="width:48px;height:48px;border:6px solid #ccc;border-top-color:#1a73e8;border-radius:50%;animation:p 1s linear infinite"></div>')
    if s["akhir"]:
        gambar = "<b>Selesai</b>"
    baris = "".join(
        f"<tr><td>{html.escape(i)}</td><td>{html.escape(str(r['status']))}</td><td>{r['frame']}/{r['total']}</td>"
        f"<td>{html.escape(str(r.get('error') or r.get('postproses_error') or r.get('galat_pertama', '')))[:240]}</td></tr>"
        for i, r in s["job"].items()
    )
    perubahan = "".join(
        f"<li>{html.escape(str(e.get('waktu', '')))} — {e.get('dari')} → {e.get('ke')}: "
        f"{html.escape(str(e.get('alasan', 'Alasan tidak tersedia')))}</li>"
        for e in s.get("perubahan_paralel", [])
    )
    riwayat = (f'<details><summary>Riwayat perubahan jumlah serentak ({len(s.get("perubahan_paralel", []))})</summary><ul>{perubahan}</ul></details>'
               if perubahan else "")
    peringatan = s.get("peringatan_paralel")
    peringatan_html = (f'<p><strong>Peringatan:</strong> {html.escape(str(peringatan))}</p>' if peringatan else "")
    mode_html = f'<p>Mode render: <strong>{html.escape(str(s.get("mode_render", "Final")))}</strong></p>'
    pilihan = ""
    if s.get("paralel_terpilih") is not None:
        pilihan = f' | Pilihan {s["paralel_terpilih"]} ({html.escape(str(s.get("sumber_paralel", "otomatis")))})'
    sisa = "menghitung..." if s["sisa"] is None else waktu(s["sisa"])
    return (f'<style>@keyframes p{{to{{transform:rotate(360deg)}}}}</style>{gambar}<h3>{html.escape(s["nama"])}: {s["persen"]:.0f}%</h3>'
            f'{mode_html}{peringatan_html}<progress value="{s["persen"]}" max="100" style="width:100%"></progress><p>Berjalan {waktu(s["lama"])} | Sisa sekitar {sisa} | {s["paralel"]} job serentak{pilihan}</p>'
            f'<table><tr><th>Job</th><th>Status</th><th>Frame</th><th>Catatan / galat pertama</th></tr>{baris}</table>{riwayat}')


def argumen(job, berkas, out, kerja, thread, sendiri):
    a = [BIN, "cli", str(berkas), "--out", str(out), "--kerja", str(kerja), "--json", "--thread", str(thread)]
    for k in ("res", "fps", "durasi", "format", "preset", "seed", "blur"):
        a += [f"--{k}", f"{job[k]:g}" if k == "durasi" else str(job[k])]
    if not sendiri:
        a += ["--worker", "1"]
    return a + (["--supersample"] if job["supersample"] else [])


def render_massal(proyek, hasil, env=None, prefix=(), paralel=0, lapor=None, penanda="", biner=None, drive_dir=None, mode="Final"):
    """Render semua job. Job selesai dengan kunci sama dilewati. Mengembalikan isi status.json."""
    global BIN
    BIN = biner or BIN
    proyek = Path(proyek).resolve()
    nama, jobs = muat(proyek)
    mode_render = normalisasi_mode(mode)
    jobs = terapkan_mode(jobs, mode_render)
    akar = Path(hasil).resolve() / nama
    drive_akar = Path(drive_dir).expanduser() / nama if drive_dir else None
    for d in ("video", "thumb", "log", "tmp"):
        (akar / d).mkdir(parents=True, exist_ok=True)
        if drive_akar:
            (drive_akar / d).mkdir(parents=True, exist_ok=True)
    if drive_akar:
        # Runtime baru memulihkan status dan video dari Drive sebelum memutuskan job yang dilewati.
        status_drive = drive_akar / "status.json"
        status_lokal = akar / "status.json"
        if not status_lokal.exists() and status_drive.exists():
            shutil.copy2(status_drive, status_lokal)
        folder_video_drive = drive_akar / "video"
        for video_drive in folder_video_drive.glob("*"):
            video_lokal = akar / "video" / video_drive.name
            if video_drive.is_file() and not video_lokal.exists():
                shutil.copy2(video_drive, video_lokal)
    if prefix:  # pengguna biasa harus bisa menulis hasil
        subprocess.run(["chown", "-R", "sm:sm", str(akar), str(proyek)], check=True)
    try:
        data_lama = json.loads((akar / "status.json").read_text())
        lama = data_lama.get("job", {})
        perubahan_paralel = list(data_lama.get("perubahan_paralel", []))
    except (OSError, ValueError, KeyError, TypeError):
        lama, perubahan_paralel = {}, []
    status = {}
    for j in jobs:
        k = kunci(proyek, j, penanda)
        r = dict(lama.get(j["id"], {}))
        cocok = r.get("kunci") == k
        jadi = cocok and r.get("status") == "selesai" and (akar / "video" / f"{j['id']}.{EXT[j['format']]}").exists()
        total = round(j["durasi"] * j["fps"])
        if jadi:
            status[j["id"]] = r
        else:
            if not cocok:
                r = {}
            r.update(
                status="antre", kunci=k, frame=0, total=total,
                percobaan=int(r.get("percobaan", 0)),
                riwayat_galat=list(r.get("riwayat_galat", [])),
                galat_pertama=r.get("galat_pertama", ""),
            )
            status[j["id"]] = r
    antre = sorted((j for j in jobs if status[j["id"]]["status"] != "selesai"), key=lambda j: (j["prioritas"], -j["durasi"] * j["fps"] * eval_luas(j)))
    if paralel < 0:
        raise ValueError("PARALEL harus 0 (otomatis) atau bilangan positif")
    kapasitas_otomatis = jumlah_paralel(max(1, len(antre)))
    fingerprint = fingerprint_batch(proyek, jobs, penanda)
    config_default = Path(hasil).resolve() / nama / "paralel-default.json"
    if drive_akar and not config_default.exists():
        config_drive = drive_akar / "paralel-default.json"
        if config_drive.exists():
            shutil.copy2(config_drive, config_default)
    config_benchmark = {}
    if paralel == 0 and config_default.exists():
        try:
            config_benchmark = json.loads(config_default.read_text(encoding="utf-8"))
            if (config_benchmark.get("fingerprint_batch") != fingerprint
                    or config_benchmark.get("mode_render", "Final") != mode_render):
                config_benchmark = {}
        except (OSError, ValueError, TypeError):
            config_benchmark = {}
    if paralel > 0:
        J, sumber_paralel = paralel, "manual"
    elif config_benchmark.get("paralel_default"):
        J, sumber_paralel = int(config_benchmark["paralel_default"]), "benchmark"
    else:
        J, sumber_paralel = kapasitas_otomatis, "otomatis"
    if J < 1:
        raise ValueError("PARALEL terpilih harus minimal 1")
    peringatan_paralel = ""
    if J > kapasitas_otomatis:
        peringatan_paralel = (
            f"PARALEL {sumber_paralel} {J} melebihi kapasitas terdeteksi {kapasitas_otomatis}. "
            "Pilihan tidak diturunkan diam-diam; pantau RAM/VRAM dan stabilitas."
        )
    batas, mulai, dilewati = [J], time.time(), sum(r["frame"] for r in status.values())
    kunci_data = threading.Lock()
    metrik_path = akar / "metrik.csv"
    kolom_metrik = [
        "waktu_utc", "elapsed_detik", "cpu_percent", "ram_used_gb", "ram_available_gb",
        "ram_total_gb", "gpu_util_percent", "gpu_memory_used_mb", "gpu_memory_total_mb",
        "encoder_util_percent", "job_aktif", "batas_paralel",
    ]
    if not metrik_path.exists():
        with open(metrik_path, "w", newline="", encoding="utf-8") as f:
            csv.DictWriter(f, kolom_metrik).writeheader()
    cpu_sebelum = cpu_times()
    metrik_mulai = time.monotonic()
    metrik_terakhir = 0.0
    ringkasan_hambatan = {"status": "belum_terukur", "alasan": "Batch belum selesai."}

    def tulis_metrik(force=False):
        nonlocal cpu_sebelum, metrik_terakhir
        sekarang = time.monotonic()
        if not force and sekarang - metrik_terakhir < 2.0:
            return
        cpu_sekarang = cpu_times()
        row = {
            "waktu_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "elapsed_detik": round(sekarang - metrik_mulai, 2),
            "cpu_percent": cpu_persen(cpu_sebelum, cpu_sekarang),
        }
        if cpu_sekarang:
            cpu_sebelum = cpu_sekarang
        row.update(info_ram())
        row.update(info_gpu())
        with kunci_data:
            row["job_aktif"] = sum(1 for r in status.values() if r.get("status") == "jalan")
            row["batas_paralel"] = batas[0]
        with open(metrik_path, "a", newline="", encoding="utf-8") as f:
            csv.DictWriter(f, kolom_metrik, extrasaction="ignore").writerow(row)
        metrik_terakhir = sekarang

    def simpan():
        isi_status = json.dumps(dict(
            nama_batch=nama, versi_app=TAG, mode_render=mode_render, perubahan_paralel=perubahan_paralel,
            kapasitas_otomatis=kapasitas_otomatis, paralel_manual=paralel,
            paralel_terpilih=J, sumber_paralel=sumber_paralel,
            fingerprint_batch=fingerprint, peringatan_paralel=peringatan_paralel,
            analisis_hambatan=ringkasan_hambatan,
            metrik_csv=str(metrik_path),
            drive_folder=str(drive_akar) if drive_akar else "",
            job=status
        ), indent=1)
        (akar / "status.tmp").write_text(isi_status, encoding="utf-8")
        os.replace(akar / "status.tmp", akar / "status.json")
        if drive_akar:
            try:
                (drive_akar / "status.tmp").write_text(isi_status, encoding="utf-8")
                os.replace(drive_akar / "status.tmp", drive_akar / "status.json")
                (akar / "drive-sync-error.txt").unlink(missing_ok=True)
            except Exception as e:
                (akar / "drive-sync-error.txt").write_text(str(e), encoding="utf-8")

    def ringkasan(akhir=False):
        with kunci_data:
            total = sum(r["total"] for r in status.values())
            beres = sum(r["total"] if r["status"] in ("selesai", "gagal") else r["frame"] for r in status.values())
            baru, lewat = beres - dilewati, time.time() - mulai
            sisa = (total - beres) / (baru / lewat) if baru > 0 else None
            return dict(nama=nama, mode_render=mode_render, persen=100 * beres / total, lama=lewat, sisa=0 if akhir else sisa, paralel=batas[0], akhir=akhir,
                        kapasitas_otomatis=kapasitas_otomatis, paralel_manual=paralel,
                        paralel_terpilih=J, sumber_paralel=sumber_paralel,
                        peringatan_paralel=peringatan_paralel,
                        analisis_hambatan=ringkasan_hambatan, metrik_csv=str(metrik_path),
                        perubahan_paralel=[dict(e) for e in perubahan_paralel],
                        job={i: dict(r) for i, r in status.items()})

    tulis_metrik(force=True)
    if lapor:
        lapor(ringkasan())

    # Pemeriksaan media/thumbnail tidak memakai slot render. Maksimal dua pascaproses
    # berjalan bersamaan agar FFmpeg/ffprobe tidak membanjiri CPU dan RAM.
    post_pool = ThreadPoolExecutor(max_workers=min(2, max(1, J)))
    post_futures = []
    post_lock = threading.Lock()

    def pasca_proses(j, r, video, awal):
        cek = ""
        kesalahan = []
        if drive_akar:
            try:
                folder_video_drive = drive_akar / "video"
                folder_video_drive.mkdir(parents=True, exist_ok=True)
                shutil.copy2(video, folder_video_drive / video.name)
            except Exception as e:
                kesalahan.append(f"Salin video ke Google Drive gagal: {e}")
        try:
            hasil_cek = subprocess.run(
                [BIN, "cli", "--cek", str(video)], capture_output=True, text=True
            )
            cek = hasil_cek.stdout or ""
            if hasil_cek.returncode != 0:
                kesalahan.append(f"Pemeriksaan video keluar dengan kode {hasil_cek.returncode}")
        except Exception as e:
            kesalahan.append(f"Pemeriksaan video gagal: {e}")
        try:
            thumb = subprocess.run(
                ["ffmpeg", "-y", "-v", "error", "-i", str(video), "-frames:v", "1",
                 "-vf", "scale=320:-2", str(akar / "thumb" / f"{j['id']}.jpg")],
                capture_output=True, text=True,
            )
            if thumb.returncode != 0:
                kesalahan.append("Thumbnail gagal dibuat: " + (thumb.stderr or "").strip()[-240:])
        except Exception as e:
            kesalahan.append(f"Thumbnail gagal dibuat: {e}")
        with kunci_data:
            r.update(
                cek=next((x.split(":", 1)[1].strip() for x in cek.splitlines()
                          if x.startswith("HASIL:")), "?"),
                alasan=alasan_cek(cek),
                status="selesai",
                detik=round(time.time() - awal, 1),
                ukuran=video.stat().st_size if video.exists() else 0,
            )
            if kesalahan:
                r["postproses_error"] = "; ".join(kesalahan)
            else:
                r.pop("postproses_error", None)

    def satu(j, progres_awal):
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
                            r["frame"] = d["frame"]
                            progres_awal.set()
                        elif d["tipe"] == "selesai":
                            path = d["path"]
                            r["engine_info"] = str(d.get("info", ""))
                            if d.get("detik") is not None:
                                r["engine_detik"] = d["detik"]
                            r.update(parse_engine_info(d.get("info", ""), r.get("total", 0)))
                        elif d["tipe"] == "galat":
                            galat = d["pesan"]
                except (ValueError, KeyError, TypeError):
                    pass
            p.wait()
        if p.returncode == 0 and path:
            video = akar / "video" / f"{i}.{EXT[j['format']]}"
            shutil.move(path, video)
            with kunci_data:
                r.update(
                    status="pasca_proses", frame=r["total"],
                    render_detik=round(time.time() - awal, 1),
                    ukuran=video.stat().st_size,
                )
                r.pop("error", None)
            future = post_pool.submit(pasca_proses, j, r, video, awal)
            with post_lock:
                post_futures.append(future)
            shutil.rmtree(kerja, ignore_errors=True)
            return True
        r["error"] = (galat or (akar / "log" / f"{i}.err").read_text(errors="replace")[-300:] or f"keluar {p.returncode}").strip()
        return False

    jalan = {}
    sukses_beruntun = [0]

    def bungkus(j, progres_awal):
        try:
            ok = satu(j, progres_awal)
        except Exception as e:  # satu job rusak tidak boleh menghentikan batch
            ok, status[j["id"]]["error"] = False, str(e)
        with kunci_data:
            r = status[j["id"]]
            if ok:
                sukses_beruntun[0] += 1
                if sukses_beruntun[0] >= 2 and batas[0] < J:
                    sebelum = batas[0]
                    batas[0] += 1
                    perubahan_paralel.append({
                        "waktu": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                        "job": j["id"],
                        "percobaan": r["percobaan"],
                        "dari": sebelum,
                        "ke": batas[0],
                        "alasan": "Dua job sukses berturut-turut; kapasitas dinaikkan satu tingkat.",
                    })
                    sukses_beruntun[0] = 0
            else:
                sukses_beruntun[0] = 0
                pesan = str(r.get("error") or "Render gagal tanpa pesan galat")
                catat_galat(r, r["percobaan"], pesan)
                if galat_sumber_daya(pesan):
                    sebelum = batas[0]
                    batas[0] = max(1, batas[0] - 1)
                    if batas[0] != sebelum:
                        perubahan_paralel.append({
                            "waktu": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                            "job": j["id"],
                            "percobaan": r["percobaan"],
                            "dari": sebelum,
                            "ke": batas[0],
                            "alasan": f"Galat sumber daya terdeteksi pada job {j['id']}: {pesan}",
                        })
                # Kode animasi yang error tidak diulang; galat lain dicoba ulang maksimal dua kali.
                if r["percobaan"] <= 2 and not pesan.startswith("Kode error"):
                    r.update(status="antre", frame=0)
                    antre.append(j)
                else:
                    r["status"] = "gagal"
        # Bila job gagal sebelum mengirim progres, job berikutnya tetap boleh dimulai.
        progres_awal.set()

    gate_terakhir = None
    while antre or jalan:
        while antre and len(jalan) < batas[0] and (gate_terakhir is None or gate_terakhir.is_set()):
            j = antre.pop(0)
            with kunci_data:
                status[j["id"]].update(status="jalan", percobaan=status[j["id"]]["percobaan"] + 1)
            progres_awal = threading.Event()
            t = threading.Thread(target=bungkus, args=(j, progres_awal), daemon=True)
            jalan[j["id"]] = (t, progres_awal)
            gate_terakhir = progres_awal
            t.start()
        time.sleep(1)
        jalan = {i: (t, e) for i, (t, e) in jalan.items() if t.is_alive()}
        tulis_metrik()
        with kunci_data:
            simpan()
        if lapor:
            lapor(ringkasan())
    # Slot render sudah bebas; tunggu pemeriksaan/thumbnail terpisah sebelum laporan dan ZIP.
    while True:
        with post_lock:
            pending_post = [f for f in post_futures if not f.done()]
        if not pending_post:
            break
        time.sleep(1)
        tulis_metrik()
        with kunci_data:
            simpan()
        if lapor:
            lapor(ringkasan())
    for future in post_futures:
        future.result()
    post_pool.shutdown(wait=True)
    tulis_metrik(force=True)
    ringkasan_hambatan = analisis_hambatan(status)
    simpan()
    with open(akar / "laporan.csv", "w", newline="", encoding="utf-8") as f:
        kolom_laporan = [
            "id", "status", "mode_render", "detik", "total", "ukuran", "percobaan", "galat_pertama",
            "riwayat_galat", "encoder", "renderer", "cek", "alasan", "error",
            "render_detik", "postproses_error", "engine_detik",
            "gambar_ms_per_frame", "tangkap_ms_per_frame", "transfer_ms_per_frame",
            "encode_ms_per_frame", "gambar_estimasi_detik", "tangkap_estimasi_detik",
            "transfer_estimasi_detik", "encode_estimasi_detik", "siapkan_detik",
            "render_frame_detik", "gabung_detik", "verifikasi_detik", "engine_info",
        ]
        w = csv.DictWriter(f, kolom_laporan, extrasaction="ignore")
        w.writeheader()
        w.writerows({"id": i, **r, "mode_render": mode_render, "galat_pertama": r.get("galat_pertama", ""),
                     "riwayat_galat": json.dumps(r.get("riwayat_galat", []), ensure_ascii=False)} for i, r in status.items())
    tambahan_laporan = [
        f for f in (akar / "benchmark-paralel.csv", akar / "paralel-default.json") if f.exists()
    ]
    with zipfile.ZipFile(akar / f"hasil-{nama}.zip", "w") as z:
        for f in [akar / "laporan.csv", metrik_path, *tambahan_laporan,
                  *akar.glob("video/*"), *akar.glob("thumb/*")]:
            z.write(f, f.relative_to(akar))
    if lapor:
        lapor(ringkasan(True))
    return dict(nama_batch=nama, mode_render=mode_render, job=status, perubahan_paralel=perubahan_paralel, kapasitas_otomatis=kapasitas_otomatis, paralel_manual=paralel, paralel_terpilih=J, sumber_paralel=sumber_paralel, peringatan_paralel=peringatan_paralel, analisis_hambatan=ringkasan_hambatan, metrik_csv=str(metrik_path), drive_folder=str(drive_akar) if drive_akar else "", folder=str(akar), detik=time.time() - mulai)


def eval_luas(j):
    w, h = str(j["res"]).split("x")
    return int(w) * int(h)


def fingerprint_batch(proyek, jobs, penanda):
    jejak = [kunci(proyek, j, penanda) for j in jobs]
    return hashlib.sha256(json.dumps(jejak, separators=(",", ":")).encode()).hexdigest()


def uji_paralel(proyek, hasil, env=None, prefix=(), nilai=(1, 2, 3, 5, 10),
                lapor=None, penanda="", biner=None, drive_dir=None, mode="Final"):
    """Benchmark batch identik pada beberapa tingkat paralel; simpan pilihan tercepat."""
    proyek = Path(proyek).resolve()
    nama, jobs = muat(proyek)
    mode_render = normalisasi_mode(mode)
    jobs = terapkan_mode(jobs, mode_render)
    kandidat = []
    for n in nilai:
        if int(n) < 1:
            raise ValueError("Setiap nilai benchmark paralel harus minimal 1")
        if int(n) not in kandidat:
            kandidat.append(int(n))
    if not kandidat:
        raise ValueError("Daftar tingkat paralel benchmark kosong")

    fingerprint = fingerprint_batch(proyek, jobs, penanda)
    waktu_id = time.strftime("%Y%m%d-%H%M%S", time.gmtime()) + f"-{time.time_ns() % 1_000_000_000:09d}"
    folder_benchmark = Path(hasil).resolve() / "_benchmark_paralel" / nama / waktu_id
    folder_benchmark.mkdir(parents=True, exist_ok=True)
    baris_laporan = []
    for n in kandidat:
        if lapor:
            lapor({"status": "berjalan", "paralel": n, "selesai": len(baris_laporan),
                   "total": len(kandidat), "pesan": f"Menguji PARALEL={n}"})
        hasil_run = render_massal(
            proyek, folder_benchmark / f"p{n}", env, prefix,
            paralel=n, lapor=None, penanda=penanda, biner=biner, mode=mode_render,
        )
        daftar_job = list(hasil_run["job"].values())
        total_frame = sum(int(j.get("total", 0)) for j in daftar_job)
        sukses = sum(1 for j in daftar_job if j.get("status") == "selesai")
        gagal = sum(1 for j in daftar_job if j.get("status") == "gagal")
        detik = float(hasil_run.get("detik") or 0)
        lengkap = sukses == len(jobs) and gagal == 0 and detik > 0
        fps_total = total_frame / detik if lengkap else 0.0
        metrik_file = Path(hasil_run["metrik_csv"])
        batas_tertinggi, job_aktif_maks = 0, 0
        if metrik_file.exists():
            with open(metrik_file, encoding="utf-8", newline="") as f:
                for m in csv.DictReader(f):
                    try:
                        batas_tertinggi = max(batas_tertinggi, int(float(m["batas_paralel"])))
                    except (KeyError, TypeError, ValueError):
                        pass
                    try:
                        job_aktif_maks = max(job_aktif_maks, int(float(m["job_aktif"])))
                    except (KeyError, TypeError, ValueError):
                        pass
        # Simpan status, log, metrik, dan laporan; hapus video benchmark sementara agar
        # lima pengukuran tidak memenuhi Drive dengan lima salinan hasil render.
        folder_run = Path(hasil_run["folder"])
        for nama_folder in ("video", "thumb", "tmp"):
            shutil.rmtree(folder_run / nama_folder, ignore_errors=True)
        for zip_hasil in folder_run.glob("hasil-*.zip"):
            zip_hasil.unlink(missing_ok=True)
        baris_laporan.append({
            "paralel_diminta": n,
            "batas_paralel_tertinggi": batas_tertinggi,
            "job_aktif_maks_terukur": job_aktif_maks,
            "waktu_total_detik": round(detik, 3),
            "total_frame": total_frame,
            "fps_total": round(fps_total, 3) if lengkap else "",
            "job_sukses": sukses,
            "job_gagal": gagal,
            "status": "lengkap" if lengkap else "tidak_lengkap",
        })
        if lapor:
            lapor({"status": "berjalan", "paralel": n, "selesai": len(baris_laporan),
                   "total": len(kandidat), "hasil": dict(baris_laporan[-1])})

    valid = [r for r in baris_laporan if r["status"] == "lengkap"]
    if not valid:
        raise RuntimeError("Benchmark tidak menghasilkan satu pun batch lengkap; pilihan default tidak diubah.")
    terbaik = max(valid, key=lambda r: (r["fps_total"], -r["waktu_total_detik"]))
    kenaikan = []
    fps_terbaik = 0.0
    for r in sorted(valid, key=lambda x: x["paralel_diminta"]):
        naik = ((r["fps_total"] / fps_terbaik - 1) * 100) if fps_terbaik > 0 else 0.0
        r["kenaikan_vs_terbaik_sebelumnya_persen"] = round(naik, 1)
        if fps_terbaik == 0 or r["fps_total"] > fps_terbaik * 1.05:
            kenaikan.append(r["paralel_diminta"])
        fps_terbaik = max(fps_terbaik, r["fps_total"])

    folder_default = Path(hasil).resolve() / nama
    folder_default.mkdir(parents=True, exist_ok=True)
    konfigurasi = {
        "versi": 1,
        "waktu_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "fingerprint_batch": fingerprint,
        "mode_render": mode_render,
        "nilai_diuji": kandidat,
        "paralel_default": terbaik["paralel_diminta"],
        "fps_total_terbaik": terbaik["fps_total"],
        "waktu_total_detik_terbaik": terbaik["waktu_total_detik"],
        "kenaikan_lebih_dari_5_persen": kenaikan,
    }
    config_path = folder_default / "paralel-default.json"
    tmp_config = config_path.with_suffix(".tmp")
    tmp_config.write_text(json.dumps(konfigurasi, indent=2), encoding="utf-8")
    os.replace(tmp_config, config_path)

    csv_path = folder_default / "benchmark-paralel.csv"
    with open(csv_path, "w", newline="", encoding="utf-8") as f:
        kolom = [
            "paralel_diminta", "batas_paralel_tertinggi", "job_aktif_maks_terukur",
            "waktu_total_detik", "total_frame", "fps_total", "job_sukses", "job_gagal", "status",
            "kenaikan_vs_terbaik_sebelumnya_persen",
        ]
        w = csv.DictWriter(f, kolom, extrasaction="ignore")
        w.writeheader()
        w.writerows(baris_laporan)
    if drive_dir:
        folder_benchmark_drive = Path(drive_dir).expanduser() / nama
        folder_benchmark_drive.mkdir(parents=True, exist_ok=True)
        shutil.copy2(csv_path, folder_benchmark_drive / csv_path.name)
        shutil.copy2(config_path, folder_benchmark_drive / config_path.name)

    hasil_benchmark = {
        "status": "selesai",
        "mode_render": mode_render,
        "paralel_default": terbaik["paralel_diminta"],
        "fps_total_terbaik": terbaik["fps_total"],
        "waktu_total_detik_terbaik": terbaik["waktu_total_detik"],
        "kenaikan_lebih_dari_5_persen": kenaikan,
        "hasil": baris_laporan,
        "csv": str(csv_path),
        "konfigurasi": str(config_path),
    }
    if lapor:
        lapor(hasil_benchmark)
    return hasil_benchmark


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

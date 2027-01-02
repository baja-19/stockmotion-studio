"""K-00: ukur waktu per tahap render satu frame, dan K-01: cek WebCodecs. Hanya pustaka standar, khusus Linux."""
import argparse, base64, functools, http.server, json, os, shutil, statistics, subprocess, tempfile, threading, time
from pathlib import Path

CODEC = ["avc1.640034", "hvc1.1.6.L153.B0", "vp09.00.51.08", "av01.0.13M.08"]

# Dijalankan di halaman. performance.now diganti runtime.js, jadi jam asli disimpan lebih dulu.
JAM = "window.__jam = performance.now.bind(performance);"
ALAT = r"""
window.__ukur = (() => {
  const kanvas = () => { const c = document.querySelector('canvas'); if (!c) throw new Error('Kode tidak memakai canvas'); return c; };
  const buat = (w, h) => { const c = document.createElement('canvas'); c.width = w; c.height = h; return [c, c.getContext('2d', { willReadFrequently: true })]; };
  const maju = async (t) => { const e = JSON.parse(await __motion.seek(t)); if (e.length) throw new Error(e.join(' | ')); };
  return {
    async tahap(n, fps) {
      const c = kanvas(), w = c.width, h = c.height, [, satu] = buat(1, 1), [, salin] = buat(w, h), [cpu, xc] = buat(w, h);
      const r = { gambar: [], baca: [], jpeg: [], mentah: [] };
      window.__jpeg = [];
      for (let i = 0; i < n; i++) {
        let a = __jam(); await maju(i / fps); satu.drawImage(c, 0, 0, 1, 1, 0, 0, 1, 1); satu.getImageData(0, 0, 1, 1); r.gambar.push(__jam() - a);
        a = __jam(); salin.drawImage(c, 0, 0); const img = salin.getImageData(0, 0, w, h); r.baca.push(__jam() - a);
        xc.putImageData(img, 0, 0);
        a = __jam(); __jpeg.push(cpu.toDataURL('image/jpeg', 0.97).slice(23)); r.jpeg.push(__jam() - a);
        a = __jam(); await (await fetch('/mentah', { method: 'POST', body: img.data })).text(); r.mentah.push(__jam() - a);
      }
      return JSON.stringify(r);
    },
    async webcodecs(n, fps, codecs) {
      const c = kanvas(), hasil = [];
      if (!window.VideoEncoder) return JSON.stringify(hasil);
      for (const codec of codecs) for (const hw of ['prefer-hardware', 'prefer-software']) {
        const cfg = { codec, width: c.width, height: c.height, bitrate: Math.round(c.width * c.height * fps * 0.12), framerate: fps, hardwareAcceleration: hw };
        const r = { codec, hw, didukung: false, ms: null, galat: '' };
        hasil.push(r);
        try {
          r.didukung = !!(await VideoEncoder.isConfigSupported(cfg)).supported;
          if (!r.didukung) continue;
          let keluar = 0;
          const enc = new VideoEncoder({ output() { keluar++; }, error: (e) => { r.galat = String(e); } });
          enc.configure(cfg);
          const a = __jam();
          for (let i = 0; i < n && !r.galat; i++) {
            await maju(i / fps);
            const f = new VideoFrame(c, { timestamp: Math.round(i * 1e6 / fps) }); enc.encode(f); f.close();
            while (enc.encodeQueueSize > 3 && !r.galat) await new Promise((ok) => enc.addEventListener('dequeue', ok, { once: true }));
          }
          await enc.flush(); enc.close();
          if (!r.galat && keluar === n) r.ms = (__jam() - a) / n;
        } catch (e) { r.galat = String(e.message || e); }
      }
      return JSON.stringify(hasil);
    },
  };
})();
"""


class Chrome:
    """DevTools lewat pipa (fd 3 dan 4), tanpa pustaka WebSocket."""

    def __init__(self, program, flags):
        baca_c, tulis_p = os.pipe()
        baca_p, tulis_c = os.pipe()
        # Pindahkan ke nomor tinggi agar dup2 ke 3 dan 4 tidak saling menimpa.
        import fcntl
        hi_r, hi_w = fcntl.fcntl(baca_c, fcntl.F_DUPFD, 20), fcntl.fcntl(tulis_c, fcntl.F_DUPFD, 20)

        def pasang():
            os.dup2(hi_r, 3)
            os.dup2(hi_w, 4)

        self.profil = tempfile.mkdtemp(prefix="sm-ukur-")
        self.p = subprocess.Popen([program, "--remote-debugging-pipe", f"--user-data-dir={self.profil}", *flags, "about:blank"],
                                  preexec_fn=pasang, close_fds=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for fd in (baca_c, tulis_c, hi_r, hi_w):
            os.close(fd)
        self.tulis, self.baca, self.sisa, self.nomor, self.sesi = tulis_p, baca_p, bytearray(), 0, None
        sasaran = self.panggil("Target.createTarget", url="about:blank")["targetId"]
        self.sesi = self.panggil("Target.attachToTarget", targetId=sasaran, flatten=True)["sessionId"]
        self.panggil("Page.enable")

    def panggil(self, metode, **isi):
        self.nomor += 1
        pesan = {"id": self.nomor, "method": metode, "params": isi, **({"sessionId": self.sesi} if self.sesi else {})}
        data = json.dumps(pesan).encode() + b"\0"
        while data:
            data = data[os.write(self.tulis, data):]
        while True:
            akhir = self.sisa.find(b"\0")
            if akhir < 0:
                potong = os.read(self.baca, 1 << 20)
                if not potong:
                    raise RuntimeError("Chrome berhenti")
                self.sisa += potong
                continue
            v = json.loads(bytes(self.sisa[:akhir]))
            del self.sisa[:akhir + 1]
            if v.get("id") == self.nomor:
                if "error" in v:
                    raise RuntimeError(f"{metode}: {v['error']['message']}")
                return v["result"]

    def nilai(self, js):
        r = self.panggil("Runtime.evaluate", expression=js, awaitPromise=True, returnByValue=True)
        if "exceptionDetails" in r:
            d = r["exceptionDetails"]
            raise RuntimeError(d.get("exception", {}).get("description", d.get("text", "galat di halaman"))[:300])
        return r["result"].get("value")

    def muat(self, url):
        self.panggil("Page.navigate", url=url)
        for _ in range(1200):
            if self.nilai(f"location.href === {json.dumps(url)} && !!window.__motion && document.readyState === 'complete'"):
                return self.nilai("window.__motion.info()")
            time.sleep(0.025)
        raise RuntimeError("Halaman animasi tidak selesai dimuat")

    def tutup(self):
        self.p.kill()
        self.p.wait()
        os.close(self.tulis)
        os.close(self.baca)
        shutil.rmtree(self.profil, ignore_errors=True)


class Layanan(http.server.SimpleHTTPRequestHandler):
    def do_POST(self):
        sisa = int(self.headers.get("Content-Length", 0))
        while sisa:
            sisa -= len(self.rfile.read(min(sisa, 1 << 20)))
        self.send_response(200)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def log_message(self, *a):
        pass


def flag_chrome():
    """Sama dengan browser.rs, agar yang diukur adalah jalur yang dipakai mesin."""
    f = ["--headless=new", "--no-first-run", "--no-default-browser-check", "--mute-audio", "--hide-scrollbars", "--force-color-profile=srgb",
         "--disable-background-timer-throttling", "--disable-renderer-backgrounding", "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1",
         "--disable-background-networking", "--no-proxy-server", "--disable-component-update", "--enable-gpu", "--ignore-gpu-blocklist", "--enable-gpu-rasterization"]
    f += [x for x in os.environ.get("SM_BROWSER_ARGS", "").split() if x.startswith("--")]
    return f + (["--no-sandbox"] if "SM_NO_SANDBOX" in os.environ else [])


def tengah(angka):
    # Dua frame pertama adalah pemanasan.
    return statistics.median(angka[2:] or angka)


def lama_ffmpeg(args, potongan, jumlah):
    p = subprocess.Popen(["ffmpeg", "-v", "error", "-y", *args], stdin=subprocess.PIPE if potongan else subprocess.DEVNULL,
                         stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    mulai = time.time()
    try:
        for i in range(jumlah if potongan else 0):
            p.stdin.write(potongan[i % len(potongan)])
    except BrokenPipeError:
        pass
    galat = p.communicate()[1]
    if p.returncode:
        raise RuntimeError(galat.decode(errors="replace").strip()[-300:])
    return time.time() - mulai


def per_frame(args, potongan, banyak):
    """Milidetik per frame tanpa biaya menyalakan FFmpeg: selisih waktu antara banyak frame dan satu frame."""
    def sekali(n):
        return lama_ffmpeg([*args, "-frames:v", str(n), "-f", "null", "-"], potongan, n)
    satu = sekali(1)
    return max(0.0, (sekali(banyak) - satu) * 1000 / (banyak - 1))


def pantau_gpu(berhenti, puncak):
    kolom = ["utilization.gpu", "utilization.encoder", "encoder.stats.sessionCount", "encoder.stats.averageFps"]
    while not berhenti.is_set():
        try:
            baris = subprocess.run(["nvidia-smi", f"--query-gpu={','.join(kolom)}", "--format=csv,noheader,nounits"],
                                   capture_output=True, text=True, timeout=5).stdout.split("\n")[0].split(",")
            for k, v in zip(kolom, baris):
                if v.strip().isdigit():
                    puncak[k] = max(puncak.get(k, 0), int(v))
        except (OSError, subprocess.TimeoutExpired):
            return
        berhenti.wait(0.3)


def ukur_ffmpeg(jpeg, w, h, fps, folder, banyak):
    ukuran, laju = f"{w}x{h}", f"{round(w * h * fps * 0.12 / 1000)}k"
    ubah = ["-filter_threads", "1", "-vf", f"scale={w}:{h}:flags=lanczos:out_color_matrix=bt709:out_range=tv", "-pix_fmt", "yuv420p"]
    masuk = ["-f", "image2pipe", "-framerate", str(fps), "-i", "pipe:0"]
    hasil = {"baca_konversi_ms": per_frame([*masuk, *ubah], jpeg, banyak), "nvenc_ms": None, "rgba_nvenc_ms": None, "pantau": {}, "galat_nvenc": ""}
    mentah = {}
    for pix in ("yuv420p", "rgba"):
        mentah[pix] = Path(folder) / f"mentah.{pix}"
        vf = ubah[:-2] if pix == "yuv420p" else []
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "image2pipe", "-i", "pipe:0", *vf, "-pix_fmt", pix, "-f", "rawvideo", str(mentah[pix])],
                       input=b"".join(jpeg[:10]), check=True)
    berhenti = threading.Event()
    pemantau = threading.Thread(target=pantau_gpu, args=(berhenti, hasil["pantau"]), daemon=True)
    pemantau.start()
    try:
        for kunci, pix in (("nvenc_ms", "yuv420p"), ("rgba_nvenc_ms", "rgba")):
            hasil[kunci] = per_frame(["-stream_loop", "-1", "-f", "rawvideo", "-pix_fmt", pix, "-s", ukuran, "-r", str(fps), "-i", str(mentah[pix]),
                                      "-c:v", "h264_nvenc", "-b:v", laju], None, banyak * 3)
    except RuntimeError as galat:
        hasil["galat_nvenc"] = str(galat)
    berhenti.set()
    pemantau.join()
    return hasil


def ukur(html, runtime, chrome, w, h, fps, n, folder, banyak=120):
    html = Path(html).resolve()
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Layanan, directory=str(html.parent)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{server.server_port}/{html.name}?seed=1&w={w}&h={h}"
    c = Chrome(chrome, flag_chrome())
    try:
        c.panggil("Emulation.setDeviceMetricsOverride", width=w, height=h, deviceScaleFactor=1, mobile=False)
        for skrip in (JAM, Path(runtime).read_text("utf-8"), ALAT):
            c.panggil("Page.addScriptToEvaluateOnNewDocument", source=skrip)
        c.muat(url)
        r = {"berkas": html.name, "renderer": c.nilai("window.__motion.gpu()")}
        # Jalur sekarang, sama seperti mesin: frame() lalu base64 lewat DevTools.
        jpeg, total = [], []
        for i in range(n):
            mulai = time.time()
            v = json.loads(c.nilai(f"window.__motion.frame({i / fps})"))
            if v["e"]:
                raise RuntimeError(" | ".join(v["e"]))
            if not v["d"]:
                raise RuntimeError("Butuh window.motion.renderFrame dengan satu canvas penuh (jalur cepat)")
            jpeg.append(base64.b64decode(v["d"]))
            total.append((time.time() - mulai) * 1000)
        r["sekarang_ms"] = tengah(total)
        c.muat(url)
        tahap = json.loads(c.nilai(f"window.__ukur.tahap({n}, {fps})"))
        r.update({f"{k}_ms": tengah(x) for k, x in tahap.items()})
        # Kirim JPEG base64 lewat DevTools, dikurangi biaya panggilan kosong.
        kirim, kosong = [], []
        for i in range(n):
            mulai = time.time()
            c.nilai("''")
            kosong.append((time.time() - mulai) * 1000)
            mulai = time.time()
            base64.b64decode(c.nilai(f"window.__jpeg[{i}]"))
            kirim.append((time.time() - mulai) * 1000)
        r["kirim_ms"] = max(0.0, tengah(kirim) - tengah(kosong))
        c.muat(url)
        r["bench"] = json.loads(c.nilai(f"window.__motion.bench({n})"))
        c.muat(url)
        r["webcodecs"] = json.loads(c.nilai(f"window.__ukur.webcodecs({n}, {fps}, {json.dumps(CODEC)})"))
    finally:
        c.tutup()
        server.shutdown()
        server.server_close()
    r.update(ukur_ffmpeg(jpeg, w, h, fps, folder, banyak))
    r["jpeg_kb"] = round(sum(map(len, jpeg)) / len(jpeg) / 1024)
    return r


def angka(v):
    return "tidak tersedia" if v is None else f"{v:.0f}"


def laporan(r, w, h, fps):
    baris = [f"## {r['berkas']} ({w}x{h}, {fps} fps)", "", f"Renderer: {r['renderer']} | inti CPU: {os.cpu_count()} | JPEG rata-rata {r['jpeg_kb']} KB", "",
             "| Tahap | ms per frame |", "|---|---|"]
    for nama, k in (("Gambar (seek + tunggu GPU)", "gambar_ms"), ("Baca balik RGBA", "baca_ms"), ("Kompres JPEG 0,97 + base64 (di CPU)", "jpeg_ms"),
                    ("Kirim base64 lewat DevTools", "kirim_ms"), ("FFmpeg baca JPEG + konversi BT.709", "baca_konversi_ms"), ("Encode h264_nvenc dari yuv420p", "nvenc_ms"),
                    ("**Jalur sekarang: gambar sampai JPEG tiba di mesin**", "sekarang_ms"),
                    ("Calon K-02: kirim RGBA mentah lewat HTTP lokal", "mentah_ms"), ("Calon K-02: FFmpeg RGBA langsung ke h264_nvenc", "rgba_nvenc_ms")):
        baris.append(f"| {nama} | {angka(r[k])} |")
    b = r["bench"]
    baris += ["", f"`__motion.bench`: JPEG {b['jpegMs']:.0f} ms, WebCodecs {b['webcodecsMs']:.0f} ms ({b['codec'] or 'tidak ada codec'}).", "",
              "| WebCodecs | Akselerasi | Didukung | ms per frame (gambar + encode) | Galat |", "|---|---|---|---|---|"]
    baris += [f"| {x['codec']} | {x['hw']} | {'ya' if x['didukung'] else 'tidak'} | {angka(x['ms'])} | {x['galat'][:80]} |" for x in r["webcodecs"]]
    if r["pantau"]:
        baris += ["", f"Puncak nvidia-smi saat encode NVENC: {r['pantau']}"]
    if r["galat_nvenc"]:
        baris += ["", f"NVENC gagal: {r['galat_nvenc'][:200]}"]
    return "\n".join(baris) + "\n"


def main():
    p = argparse.ArgumentParser()
    p.add_argument("html", nargs="+")
    p.add_argument("--runtime", required=True)
    p.add_argument("--out", required=True)
    p.add_argument("--chrome", default=os.environ.get("SM_BROWSER", "/usr/bin/google-chrome"))
    p.add_argument("--res", default="3840x2160")
    p.add_argument("--fps", type=int, default=60)
    p.add_argument("--frame", type=int, default=30)
    a = p.parse_args()
    w, h = map(int, a.res.split("x"))
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    semua, teks = [], []
    with tempfile.TemporaryDirectory() as kerja:
        for f in a.html:
            semua.append(ukur(f, a.runtime, a.chrome, w, h, a.fps, a.frame, kerja))
            teks.append(laporan(semua[-1], w, h, a.fps))
            print(teks[-1], flush=True)
            (out / "hasil-ukur.md").write_text("\n".join(teks), "utf-8")
            (out / "hasil-ukur.json").write_text(json.dumps(semua, indent=1), "utf-8")


if __name__ == "__main__":
    main()

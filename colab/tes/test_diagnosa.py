"""Tes alat diagnosa K1/K2. Bagian ujung ke ujung butuh SM_BIN, Chrome, dan FFmpeg; tanpa itu dilewati."""
import json, os, shutil, subprocess, sys, tempfile, unittest
from pathlib import Path

AKAR = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(AKAR / "colab"))
import diagnosa

BIN = os.environ.get("SM_BIN", "")
CHROME = os.environ.get("SM_BROWSER", "/usr/bin/google-chrome")


class Diagnosa(unittest.TestCase):
    def test_matriks(self):
        m = list(diagnosa.matriks())
        self.assertEqual(len(m), 288)
        self.assertEqual(len({tuple(k.values()) for k in m}), 288)
        self.assertTrue(all(bool(k["tier"]) == (k["codec"] == "hevc_nvenc") for k in m))

    def test_inti_galat(self):
        g = "[hevc_nvenc @ 0x55aa] InitializeEncoder failed: invalid param (8)\nError initializing output stream"
        self.assertEqual(diagnosa.inti(g), "[hevc_nvenc] InitializeEncoder failed: invalid param (8)")

    def test_pembungkus_mencatat_dan_meneruskan(self):
        with tempfile.TemporaryDirectory() as d:
            w, log = Path(d) / "ffmpeg", Path(d) / "log"
            w.write_text(diagnosa.PEMBUNGKUS.replace("ASLI", json.dumps(sys.executable)))
            kode = "import sys; n = len(sys.stdin.buffer.read()); sys.stderr.write(f'masuk {n}'); sys.exit(3)"
            p = subprocess.run([sys.executable, str(w), "-c", kode], input=b"x" * 100000, capture_output=True,
                               env={**os.environ, "SM_LOG": str(log)})
            self.assertEqual((p.returncode, p.stderr), (3, b"masuk 100000"))
            c = json.loads(log.read_text())
            self.assertEqual((c["kode"], c["stderr"], c["argumen"]), (3, "masuk 100000", ["-c", kode]))

    def test_notebook_sah(self):
        nb = json.loads((AKAR / "colab/Diagnosa_8K.ipynb").read_text("utf-8"))
        for c in nb["cells"]:
            if c["cell_type"] == "code":
                compile("\n".join(l for l in "".join(c["source"]).splitlines() if not l.startswith("!")), "sel", "exec")

    @unittest.skipUnless(os.path.isfile(BIN) and os.path.exists(CHROME) and shutil.which("ffmpeg"), "SM_BIN tidak ada")
    def test_ujung_ke_ujung(self):
        env = {"SM_BROWSER": CHROME, "SM_BROWSER_ARGS": "--use-angle=swiftshader --enable-unsafe-swiftshader"}
        kasus = [k for k in diagnosa.matriks() if k["ukuran"] == "3840x2160" and k["laju"] == 30][:2]
        with tempfile.TemporaryDirectory() as d:
            teks = diagnosa.diagnosa(BIN, AKAR / "colab/contoh-batch/motion/01-aurora.html", d, env, [], kasus,
                                     k1=[("640x360", 30, 1)], k2=[("640x360", 30, 1)])
        self.assertIn("kode=0", teks)
        self.assertIn("libx265", teks)
        self.assertRegex(teks, r"\| 640x360@30 \| JPEG, [\d.]+ fps, libx265 \| NV12, [\d.]+ fps, libx265 \| 0\.9\d+ \|")


if __name__ == "__main__":
    unittest.main()

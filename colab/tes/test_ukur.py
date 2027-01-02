"""Tes alat ukur K-00. Butuh Linux, FFmpeg, dan Chrome (SM_BROWSER); tanpa itu bagian render dilewati."""
import json, os, shutil, subprocess, sys, tempfile, unittest
from pathlib import Path

AKAR = Path(__file__).resolve().parents[2]
CHROME = os.environ.get("SM_BROWSER", "/usr/bin/google-chrome")


class Ukur(unittest.TestCase):
    def test_notebook_sah(self):
        nb = json.loads((AKAR / "colab/Ukur_Kinerja.ipynb").read_text("utf-8"))
        for c in nb["cells"]:
            if c["cell_type"] == "code":
                compile("\n".join(l for l in "".join(c["source"]).splitlines() if not l.startswith("!")), "sel", "exec")

    @unittest.skipUnless(os.path.exists(CHROME) and shutil.which("ffmpeg"), "Chrome atau FFmpeg tidak ada")
    def test_semua_tahap_terukur(self):
        with tempfile.TemporaryDirectory() as out:
            subprocess.run([sys.executable, str(AKAR / "colab/ukur.py"), str(AKAR / "colab/contoh-batch/motion/01-aurora.html"),
                            "--runtime", str(AKAR / "src-tauri/src/runtime.js"), "--out", out, "--chrome", CHROME,
                            "--res", "320x180", "--frame", "4"], check=True, capture_output=True, timeout=600)
            r = json.loads((Path(out) / "hasil-ukur.json").read_text())[0]
            for k in ("gambar_ms", "baca_ms", "jpeg_ms", "kirim_ms", "baca_konversi_ms", "sekarang_ms", "mentah_ms"):
                self.assertIsInstance(r[k], float, k)
            self.assertTrue(any(x["didukung"] for x in r["webcodecs"]))
            self.assertTrue(r["nvenc_ms"] is not None or r["galat_nvenc"])


if __name__ == "__main__":
    unittest.main()

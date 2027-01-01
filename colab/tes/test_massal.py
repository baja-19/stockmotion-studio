import json, sys, tempfile, unittest, zipfile
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent.parent))
import massal


class Uji(unittest.TestCase):
    def test_validasi_semua_kesalahan(self):
        d = Path(tempfile.mkdtemp())
        (d / "batch.json").write_text(json.dumps({"job": [{"id": "a", "file": "../x.html"}, {"id": "a", "file": "y.html", "format": "gif2", "fps": "x"}]}))
        with self.assertRaises(ValueError) as e:
            massal.muat(d)
        for kata in ("id ganda", "tidak ditemukan", "format", "bukan angka"):
            self.assertIn(kata, str(e.exception))

    def test_zip_slip_ditolak(self):
        z = Path(tempfile.mkdtemp()) / "a.zip"
        with zipfile.ZipFile(z, "w") as f:
            f.writestr("../jahat.txt", "x")
        with self.assertRaises(ValueError):
            massal.ekstrak(z, tempfile.mkdtemp())

    def test_paralel(self):
        self.assertEqual(massal.jumlah_paralel(40, 2, 12), 3)
        self.assertEqual(massal.jumlah_paralel(40, 8, 6), 1)
        self.assertEqual(massal.jumlah_paralel(1, 8, 50), 1)


if __name__ == "__main__":
    unittest.main()

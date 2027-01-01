import csv, json, sys, tempfile, unittest, zipfile
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch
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

    def test_riwayat_galat_tetap_ada_setelah_retry_sukses(self):
        job = {"percobaan": 1}
        massal.catat_galat(job, 1, "Chrome gagal dimulai")
        job["percobaan"] = 2
        massal.catat_galat(job, 2, "Renderer tidak merespons")
        job.update(status="selesai")
        job.pop("error", None)

        self.assertEqual(job["galat_pertama"], "Chrome gagal dimulai")
        self.assertEqual([x["percobaan"] for x in job["riwayat_galat"]], [1, 2])
        self.assertEqual(
            [x["galat"] for x in job["riwayat_galat"]],
            ["Chrome gagal dimulai", "Renderer tidak merespons"],
        )

    def test_tampilan_menunjukkan_alasan_perubahan_paralel(self):
        hasil_html = massal.tampilan({
            "nama": "uji", "persen": 0, "lama": 1, "sisa": None,
            "paralel": 1, "akhir": False, "job": {},
            "perubahan_paralel": [{
                "waktu": "2027-01-01T00:00:00Z", "dari": 2, "ke": 1,
                "alasan": "Job a gagal: RAM GPU tidak cukup",
            }],
        })
        self.assertIn("RAM GPU tidak cukup", hasil_html)
        self.assertIn("Riwayat perubahan jumlah serentak", hasil_html)


    def test_simulasi_render_retry_menyimpan_galat_di_status_dan_csv(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        (proyek / "a.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_retry",
            "job": [{"id": "a", "file": "a.html", "res": "16x16", "fps": 1, "durasi": 1}],
        }), encoding="utf-8")

        class ProsesPalsu:
            def __init__(self, baris, kode):
                self.stdout = iter(baris)
                self.returncode = kode

            def wait(self):
                return self.returncode

        panggilan = []

        def popen_palsu(args, **kwargs):
            panggilan.append(args)
            if len(panggilan) == 1:
                baris = [json.dumps({"tipe": "galat", "pesan": "Chrome gagal dimulai"}) + "\n"]
                return ProsesPalsu(baris, 1)
            folder = Path(args[args.index("--out") + 1])
            video = folder / "hasil.mp4"
            video.write_bytes(b"video-simulasi")
            baris = [json.dumps({"tipe": "selesai", "path": str(video)}) + "\n"]
            return ProsesPalsu(baris, 0)

        def run_palsu(args, **kwargs):
            teks = "HASIL: lulus\n" if "--cek" in args else ""
            return SimpleNamespace(stdout=teks)

        with patch.object(massal.subprocess, "Popen", side_effect=popen_palsu):
            with patch.object(massal.subprocess, "run", side_effect=run_palsu):
                hasil_render = massal.render_massal(proyek, hasil, paralel=2, biner="fake-renderer")

        status_path = Path(hasil_render["folder"]) / "status.json"
        laporan_path = Path(hasil_render["folder"]) / "laporan.csv"
        status = json.loads(status_path.read_text(encoding="utf-8"))
        job = status["job"]["a"]
        self.assertEqual(job["status"], "selesai")
        self.assertEqual(job["percobaan"], 2)
        self.assertEqual(job["galat_pertama"], "Chrome gagal dimulai")
        self.assertEqual(len(job["riwayat_galat"]), 1)
        self.assertIn("Chrome gagal dimulai", status["perubahan_paralel"][0]["alasan"])

        with open(laporan_path, encoding="utf-8", newline="") as f:
            baris = next(csv.DictReader(f))
        self.assertEqual(baris["percobaan"], "2")
        self.assertEqual(baris["galat_pertama"], "Chrome gagal dimulai")
        self.assertIn("Chrome gagal dimulai", baris["riwayat_galat"])


if __name__ == "__main__":
    unittest.main()

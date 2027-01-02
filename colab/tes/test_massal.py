import json, shutil, sys, tempfile, time, unittest, zipfile
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent.parent))
import massal

# Mesin tiruan: menulis JSON seperti `stockmotion cli --json`. Perilaku diatur lewat komentar di HTML.
TIRUAN = """#!/usr/bin/env python3
import json, os, sys, time
a = sys.argv[1:]
if a[1] == '--cek':
    print('PERINGATAN  Label AI                     belum tercatat untuk file ini'); print('HASIL: Peringatan'); sys.exit(0)
opsi = dict(zip(a[2::1], a[3::1]))
teks = open(a[1]).read(); out = opsi['--out']; nama = os.path.basename(a[1])[:-5]
folder = os.environ['TIRUAN_DIR']; aktif = os.path.join(folder, 'aktif'); os.makedirs(aktif, exist_ok=True)
def keluar(pesan):
    os.remove(penanda); print(json.dumps({'tipe': 'galat', 'pesan': pesan}), flush=True); sys.exit(1)
penanda = os.path.join(aktif, nama); open(penanda, 'w').close()
serentak = len(os.listdir(aktif))
open(os.path.join(folder, 'jejak'), 'a').write(f'mulai {nama} {serentak}\\n')
batas = int(os.environ.get('TIRUAN_BATAS', '99'))
time.sleep(0.05)
if serentak > batas: keluar('Browser tidak merespons')
sekali = os.path.join(folder, 'sekali-' + nama)
if 'gagal-sekali' in teks and not os.path.exists(sekali):
    open(sekali, 'w').close(); keluar('gangguan acak')
if 'rusak' in teks: keluar('Kode error: tidakAda is not defined')
print(json.dumps({'tipe': 'mulai', 'encoder': 'h264_nvenc', 'renderer': 'Tiruan', 'total_frame': 150, 'worker': 1}), flush=True)
for f in (0, 75, 150):
    print(json.dumps({'tipe': 'progres', 'frame': f, 'total': 150}), flush=True); time.sleep(float(os.environ.get('TIRUAN_DETIK', '0.1')))
path = os.path.join(out, nama + '.mp4'); open(path, 'wb').write(b'x' * 100)
os.remove(penanda)
print(json.dumps({'tipe': 'selesai', 'path': path, 'detik': 1, 'info': 'per frame: gambar 5 ms, tangkap 90 ms, transfer 3 ms, encode 20 ms'}))
"""


def batch(*isi, **kw):
    """Jalankan render_massal dengan mesin tiruan. isi = teks HTML tiap job."""
    d = Path(tempfile.mkdtemp())
    biner, proyek = d / "tiruan", d / "proyek"
    biner.write_text(TIRUAN); biner.chmod(0o755)
    (proyek / "motion").mkdir(parents=True)
    for n, teks in enumerate(isi):
        (proyek / "motion" / f"j{n}.html").write_text(f"<!-- {teks} -->")
    massal.JEDA = 0.02
    env = {"TIRUAN_DIR": str(d), **kw.pop("env", {})}
    return massal.render_massal(proyek, d / "hasil", env, biner=str(biner), **kw), d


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

    def test_F01_galat_tetap_terbaca(self):
        h, d = batch("gagal-sekali", "biasa", paralel=2)
        r = h["job"]["j0"]
        self.assertEqual((r["status"], r["percobaan"], r["riwayat"][0]["galat"]), ("selesai", 2, "gangguan acak"))
        self.assertIn("gangguan acak", (Path(h["folder"]) / "laporan.csv").read_text())

    def test_F02_satu_galat_acak_tidak_membuat_serial(self):
        h, d = batch("gagal-sekali", *["biasa"] * 7, paralel=4, env={"TIRUAN_DETIK": "0.2"})
        self.assertTrue(all(r["status"] == "selesai" for r in h["job"].values()))
        self.assertEqual(max(int(x.split()[2]) for x in (d / "jejak").read_text().splitlines()), 4)
        self.assertNotIn("turun", " ".join(h["serentak"] if "serentak" in h else json.loads((Path(h["folder"]) / "status.json").read_text())["serentak"]))

    def test_F02_galat_sumber_daya_turun_lalu_naik(self):
        h, d = batch(*["biasa"] * 8, paralel=4, env={"TIRUAN_BATAS": "2", "TIRUAN_DETIK": "0.2"})
        self.assertTrue(all(r["status"] == "selesai" for r in h["job"].values()), h["job"])
        alasan = " ".join(json.loads((Path(h["folder"]) / "status.json").read_text())["serentak"])
        self.assertIn("turun", alasan); self.assertIn("naik", alasan)
        self.assertTrue(massal.sumber_daya("", -9) and not massal.sumber_daya("Kode error: memory", 1))

    def test_F03_memavailable_dan_peringatan(self):
        f = Path(tempfile.mkdtemp()) / "meminfo"; f.write_text("MemFree: 1 kB\nMemAvailable:   8000000 kB\n")
        self.assertAlmostEqual(massal.ram_tersedia(f), 8.192)
        h, _ = batch("biasa", "biasa", paralel=50)
        self.assertIn("melebihi", (Path(h["folder"]) / "status.json").read_text())

    def test_F04_metrik_dan_hambatan(self):
        h, _ = batch("biasa")
        self.assertEqual(h["hambatan"], "Hambatan terbesar per frame: tangkap 90 ms")
        self.assertGreater(len((Path(h["folder"]) / "metrik.csv").read_text().splitlines()), 1)

    def test_F05_alasan_cek(self):
        h, _ = batch("biasa")
        self.assertIn("Label AI belum tercatat", h["job"]["j0"]["alasan"])

    def test_S02_cek_di_luar_slot(self):
        asli = massal.subprocess.run
        def lambat(a, *x, **k):
            if "--cek" in a:
                time.sleep(0.8)
            return asli(a, *x, **k)
        massal.subprocess.run = lambat
        try:
            mulai = time.time()
            h, _ = batch("biasa", "biasa", "biasa", paralel=1)
        finally:
            massal.subprocess.run = asli
        self.assertTrue(all(r["status"] == "selesai" and r["cek"] == "Peringatan" for r in h["job"].values()))
        self.assertLess(time.time() - mulai, 2.4)  # berurutan di dalam slot akan lebih dari 3 detik

    def test_D01_D02_drive_dan_runtime_baru(self):
        drive = Path(tempfile.mkdtemp())
        h, d = batch("biasa", "biasa", drive=drive)
        self.assertEqual(len(list((drive / "batch" / "video").glob("*.mp4"))), 2)
        self.assertEqual({r["status"] for r in massal.baca_status(drive / "batch").values()}, {"selesai"})
        (d / "jejak").unlink(); shutil.rmtree(d / "hasil")  # runtime dihapus
        h = massal.render_massal(d / "proyek", d / "hasil", {"TIRUAN_DIR": str(d)}, biner=str(d / "tiruan"), drive=drive)
        self.assertFalse((d / "jejak").exists())
        self.assertTrue((Path(h["folder"]) / "video" / "j1.mp4").exists())

    def test_S01_otomatis_naik_dari_satu(self):
        h, d = batch(*["biasa"] * 8, env={"TIRUAN_DETIK": "0.15"})
        self.assertEqual(int((d / "jejak").read_text().split()[2]), 1)
        self.assertTrue(all(r["status"] == "selesai" for r in h["job"].values()))
        self.assertIn("naik 1 ke 2", " ".join(h["serentak"]))

    def test_S01_ukur_paralel(self):
        h, d = batch("biasa", "biasa")
        t = massal.ukur_paralel(d / "proyek", d / "u", {"TIRUAN_DIR": str(d)}, daftar=(1, 2), biner=str(d / "tiruan"))
        self.assertEqual([(x["paralel"], x["puncak"], x["gagal"]) for x in t], [(1, 1, 0), (2, 2, 0)])

    def test_S05_draf_berlabel(self):
        h, _ = batch("biasa", draf=True, timpa={"res": "3840x2160", "fps": 60})
        self.assertEqual((h["job"]["j0"]["mode"], h["job"]["j0"]["total"]), ("DRAF", 300))
        self.assertIn("DRAF", (Path(h["folder"]) / "laporan.csv").read_text())

    def test_notebook_sah_dan_D03(self):
        nb = json.loads((Path(__file__).parent.parent / "Render_Massal_v2.ipynb").read_text())
        kode = ["".join(c["source"]) for c in nb["cells"] if c["cell_type"] == "code"]
        for k in kode:
            compile("\n".join(l for l in k.splitlines() if not l.startswith("!")), "sel", "exec")
        self.assertIn("UNDUH_ZIP = False", kode[1])
        h, _ = batch("biasa")
        self.assertIn("cek: Peringatan", massal.galeri(h["folder"]))

    def test_v2_pemakaian_mesin_tampil(self):
        layar = []
        batch("biasa", "biasa", lapor=lambda s: layar.append(massal.tampilan(s)), env={"TIRUAN_DETIK": "0.3"})
        self.assertTrue(any("CPU " in x and "RAM " in x and " fps" in x for x in layar))
        self.assertEqual(massal.TAG, "v0.10.4")

    def test_rincian_nyata_dan_layar_hemat(self):
        d = massal.per_frame("per frame: gambar 1 ms, tangkap 400 ms, transfer 5 ms, encode 20 ms · render nyata: gambar 2 ms, tangkap 90 ms, transfer 3 ms · NV12 dari GPU · siapkan 12.5 dtk")
        self.assertEqual((d["tangkap_ms"], d["jalur"], d["siapkan_dtk"]), (90, "NV12", 12.5))
        tampil = []
        lapor = massal.layar_hemat(tampil.append, jeda=60)
        for akhir in (False, False, False, True):
            lapor({"akhir": akhir})
        self.assertEqual([s["akhir"] for s in tampil], [False, True])
        self.assertEqual(massal.rata_mesin([{"gpu": 40, "cpu": 90}, {"gpu": 60, "cpu": ""}]), {"cpu": 90.0, "gpu": 50.0})

    def test_8k_144_memakai_h265_dan_dicatat(self):
        j = {"res": "7680x4320", "fps": 144, "format": "mp4-h264", "preset": "adobe"}
        massal.sesuaikan(j)
        self.assertEqual((j["format"], j["preset"]), ("mp4-h265", "bebas"))
        k = {"res": "3840x2160", "fps": 60, "format": "mp4-h264", "preset": "adobe"}
        massal.sesuaikan(k)
        self.assertNotIn("catatan", k)


if __name__ == "__main__":
    unittest.main()

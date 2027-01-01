import csv, json, sys, tempfile, threading, unittest, zipfile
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
                baris = [json.dumps({"tipe": "galat", "pesan": "Out of memory: GPU memory allocation failed"}) + "\n"]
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
        self.assertEqual(job["galat_pertama"], "Out of memory: GPU memory allocation failed")
        self.assertEqual(len(job["riwayat_galat"]), 1)
        self.assertIn("Out of memory", status["perubahan_paralel"][0]["alasan"])

        with open(laporan_path, encoding="utf-8", newline="") as f:
            baris = next(csv.DictReader(f))
        self.assertEqual(baris["percobaan"], "2")
        self.assertEqual(baris["galat_pertama"], "Out of memory: GPU memory allocation failed")
        self.assertIn("Out of memory", baris["riwayat_galat"])


    def test_galat_sumber_daya_dikenali_secara_spesifik(self):
        for pesan in (
            "Out of memory: allocation failed",
            "VK_ERROR_OUT_OF_DEVICE_MEMORY",
            "Cannot allocate memory",
            "No space left on device",
            "too many open files",
        ):
            self.assertTrue(massal.galat_sumber_daya(pesan), pesan)
        for pesan in (
            "Connection reset by peer",
            "Chrome gagal dimulai",
            "Kode error: invalid HTML",
            "Timeout saat memuat halaman",
        ):
            self.assertFalse(massal.galat_sumber_daya(pesan), pesan)

    def test_galat_acak_tidak_menurunkan_paralelisme(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        (proyek / "a.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_galat_acak",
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
                return ProsesPalsu([
                    json.dumps({"tipe": "galat", "pesan": "Connection reset by peer"}) + "\n"
                ], 1)
            folder = Path(args[args.index("--out") + 1])
            video = folder / "hasil.mp4"
            video.write_bytes(b"video-simulasi")
            return ProsesPalsu([
                json.dumps({"tipe": "progres", "frame": 1}) + "\n",
                json.dumps({"tipe": "selesai", "path": str(video)}) + "\n",
            ], 0)

        def run_palsu(args, **kwargs):
            return SimpleNamespace(stdout="HASIL: lulus\n" if "--cek" in args else "")

        with patch.object(massal.subprocess, "Popen", side_effect=popen_palsu):
            with patch.object(massal.subprocess, "run", side_effect=run_palsu):
                hasil_render = massal.render_massal(proyek, hasil, paralel=2, biner="fake-renderer")

        status = json.loads((Path(hasil_render["folder"]) / "status.json").read_text(encoding="utf-8"))
        self.assertEqual(status["job"]["a"]["status"], "selesai")
        self.assertEqual(status["job"]["a"]["percobaan"], 2)
        self.assertEqual(status["perubahan_paralel"], [])

    def test_batas_paralel_pulih_setelah_dua_job_sukses(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        for ident in ("a", "b"):
            (proyek / f"{ident}.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_pulih",
            "job": [
                {"id": "a", "file": "a.html", "res": "16x16", "fps": 1, "durasi": 1},
                {"id": "b", "file": "b.html", "res": "16x16", "fps": 1, "durasi": 1},
            ],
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
                return ProsesPalsu([
                    json.dumps({"tipe": "galat", "pesan": "Out of memory in GPU allocation"}) + "\n"
                ], 1)
            folder = Path(args[args.index("--out") + 1])
            video = folder / "hasil.mp4"
            video.write_bytes(b"video-simulasi")
            return ProsesPalsu([
                json.dumps({"tipe": "progres", "frame": 1}) + "\n",
                json.dumps({"tipe": "selesai", "path": str(video)}) + "\n",
            ], 0)

        def run_palsu(args, **kwargs):
            return SimpleNamespace(stdout="HASIL: lulus\n" if "--cek" in args else "")

        with patch.object(massal.subprocess, "Popen", side_effect=popen_palsu):
            with patch.object(massal.subprocess, "run", side_effect=run_palsu):
                hasil_render = massal.render_massal(proyek, hasil, paralel=2, biner="fake-renderer")

        status = json.loads((Path(hasil_render["folder"]) / "status.json").read_text(encoding="utf-8"))
        perubahan = status["perubahan_paralel"]
        self.assertEqual([(e["dari"], e["ke"]) for e in perubahan], [(2, 1), (1, 2)])
        self.assertIn("Dua job sukses berturut-turut", perubahan[-1]["alasan"])

    def test_job_berikutnya_dimulai_setelah_progres_awal(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        for ident in ("a", "b"):
            (proyek / f"{ident}.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_bertahap",
            "job": [
                {"id": "a", "file": "a.html", "res": "16x16", "fps": 1, "durasi": 1},
                {"id": "b", "file": "b.html", "res": "16x16", "fps": 1, "durasi": 1},
            ],
        }), encoding="utf-8")

        job_b_mulai = threading.Event()
        job_a_selesai = threading.Event()
        job_b_dibuka_sebelum_a_selesai = []

        class ProsesPalsu:
            def __init__(self, baris, ident):
                self.stdout = iter(baris)
                self.returncode = 0
                self.ident = ident

            def wait(self):
                if self.ident == "a":
                    job_a_selesai.set()
                return self.returncode

        def progress():
            return json.dumps({"tipe": "progres", "frame": 1}) + "\n"

        def popen_palsu(args, **kwargs):
            sumber = Path(args[args.index("cli") + 1])
            ident = sumber.stem
            folder = Path(args[args.index("--out") + 1])
            video = folder / "hasil.mp4"
            video.write_bytes(b"video-simulasi")
            selesai = json.dumps({"tipe": "selesai", "path": str(video)}) + "\n"

            if ident == "a":
                def baris_a():
                    yield progress()
                    # Iterator menunggu job B. Scheduler hanya bisa membukanya
                    # sesudah baris progres A selesai diproses.
                    if not job_b_mulai.wait(timeout=8):
                        raise AssertionError("Job B tidak dimulai setelah progres job A")
                    yield selesai
                return ProsesPalsu(baris_a(), "a")

            job_b_dibuka_sebelum_a_selesai.append(not job_a_selesai.is_set())
            job_b_mulai.set()
            return ProsesPalsu(iter([progress(), selesai]), "b")

        def run_palsu(args, **kwargs):
            return SimpleNamespace(stdout="HASIL: lulus\n" if "--cek" in args else "")

        with patch.object(massal.subprocess, "Popen", side_effect=popen_palsu):
            with patch.object(massal.subprocess, "run", side_effect=run_palsu):
                hasil_render = massal.render_massal(proyek, hasil, paralel=2, biner="fake-renderer")

        status = json.loads((Path(hasil_render["folder"]) / "status.json").read_text(encoding="utf-8"))
        self.assertTrue(job_b_dibuka_sebelum_a_selesai)
        self.assertTrue(job_b_dibuka_sebelum_a_selesai[0])
        self.assertEqual(status["job"]["a"]["status"], "selesai")
        self.assertEqual(status["job"]["b"]["status"], "selesai")


    def test_mem_available_membaca_field_yang_tepat(self):
        meminfo = Path(tempfile.mkdtemp()) / "meminfo"
        meminfo.write_text(
            "MemTotal:       16000000 kB\n"
            "MemFree:         1000000 kB\n"
            "MemAvailable:    4096000 kB\n"
            "Buffers:          200000 kB\n",
            encoding="utf-8",
        )
        self.assertAlmostEqual(massal.mem_available_gb(meminfo), 4096000 * 1024 / 1e9)

        meminfo.write_text("MemTotal: 1000 kB\nMemFree: 900 kB\n", encoding="utf-8")
        with self.assertRaisesRegex(RuntimeError, "MemAvailable"):
            massal.mem_available_gb(meminfo)

    def test_jumlah_paralel_memakai_mem_available_bukan_sysconf(self):
        with patch.object(massal, "mem_available_gb", return_value=12) as baca:
            with patch.object(massal.os, "sysconf", side_effect=AssertionError("sysconf tidak boleh dipakai"), create=True):
                self.assertEqual(massal.jumlah_paralel(40, core=2), 3)
        baca.assert_called_once_with()

    def test_paralel_manual_di_atas_kapasitas_menampilkan_peringatan(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        (proyek / "a.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_peringatan_paralel",
            "job": [{"id": "a", "file": "a.html", "res": "16x16", "fps": 1, "durasi": 1}],
        }), encoding="utf-8")

        class ProsesPalsu:
            def __init__(self, baris):
                self.stdout = iter(baris)
                self.returncode = 0

            def wait(self):
                return self.returncode

        def popen_palsu(args, **kwargs):
            folder = Path(args[args.index("--out") + 1])
            video = folder / "hasil.mp4"
            video.write_bytes(b"video-simulasi")
            return ProsesPalsu([
                json.dumps({"tipe": "progres", "frame": 1}) + "\n",
                json.dumps({"tipe": "selesai", "path": str(video)}) + "\n",
            ])

        def run_palsu(args, **kwargs):
            return SimpleNamespace(stdout="HASIL: lulus\n" if "--cek" in args else "")

        cuplikan = []
        with patch.object(massal, "jumlah_paralel", return_value=1):
            with patch.object(massal.subprocess, "Popen", side_effect=popen_palsu):
                with patch.object(massal.subprocess, "run", side_effect=run_palsu):
                    hasil_render = massal.render_massal(
                        proyek, hasil, paralel=3, lapor=cuplikan.append, biner="fake-renderer"
                    )

        self.assertEqual(hasil_render["paralel_manual"], 3)
        self.assertEqual(hasil_render["kapasitas_otomatis"], 1)
        self.assertIn("melebihi kapasitas terdeteksi 1", hasil_render["peringatan_paralel"])
        self.assertIn("melebihi kapasitas terdeteksi 1", massal.tampilan(cuplikan[0]))
        status = json.loads((Path(hasil_render["folder"]) / "status.json").read_text(encoding="utf-8"))
        self.assertIn("melebihi kapasitas terdeteksi 1", status["peringatan_paralel"])


    def test_cpu_persen_menggunakan_delta_counter(self):
        self.assertEqual(massal.cpu_persen((100, 80), (200, 120)), 60.0)
        self.assertEqual(massal.cpu_persen(None, (200, 120)), "")

    def test_parse_engine_info_menghasilkan_waktu_tahap_per_job(self):
        info = (
            "per frame: gambar 8 ms, tangkap 3 ms, transfer 2 ms, encode 12 ms "
            "· siapkan 1.2 dtk, frame 30.5 dtk, gabung 2.1 dtk, verifikasi 0.4 dtk"
        )
        hasil = massal.parse_engine_info(info, 600)
        self.assertEqual(hasil["gambar_ms_per_frame"], 8.0)
        self.assertEqual(hasil["encode_ms_per_frame"], 12.0)
        self.assertEqual(hasil["encode_estimasi_detik"], 7.2)
        self.assertEqual(hasil["render_frame_detik"], 30.5)
        analisis = massal.analisis_hambatan({"a": {"status": "selesai", **hasil}})
        self.assertEqual(analisis["tahap_terbesar"], "encode")
        self.assertEqual(analisis["ms_per_frame"], 12.0)

    def test_info_gpu_mengambil_nvidia_smi_dan_tidak_mengarang_jika_tidak_ada(self):
        hasil_palsu = SimpleNamespace(
            returncode=0, stdout="42, 2048, 15360, 17\n", stderr=""
        )
        with patch.object(massal.shutil, "which", return_value="nvidia-smi"):
            with patch.object(massal.subprocess, "run", return_value=hasil_palsu):
                metrik = massal.info_gpu()
        self.assertEqual(metrik["gpu_util_percent"], 42.0)
        self.assertEqual(metrik["gpu_memory_used_mb"], 2048.0)
        self.assertEqual(metrik["encoder_util_percent"], 17.0)
        hasil_tanpa_encoder = SimpleNamespace(
            returncode=0, stdout="42, 2048, 15360, N/A\n", stderr=""
        )
        with patch.object(massal.shutil, "which", return_value="nvidia-smi"):
            with patch.object(massal.subprocess, "run", return_value=hasil_tanpa_encoder):
                metrik = massal.info_gpu()
        self.assertEqual(metrik["gpu_util_percent"], 42.0)
        self.assertEqual(metrik["encoder_util_percent"], "")

        with patch.object(massal.shutil, "which", return_value=None):
            self.assertEqual(massal.info_gpu(), {})

    def test_simulasi_metrik_csv_dan_rincian_tahap_masuk_laporan(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        (proyek / "a.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_metrik",
            "job": [{"id": "a", "file": "a.html", "res": "16x16", "fps": 1, "durasi": 1}],
        }), encoding="utf-8")

        class ProsesPalsu:
            def __init__(self, baris):
                self.stdout = iter(baris)
                self.returncode = 0

            def wait(self):
                return self.returncode

        info = (
            "16x16, 1 frame · h264_nvenc · per frame: gambar 8 ms, tangkap 3 ms, "
            "transfer 2 ms, encode 12 ms · siapkan 1.2 dtk, frame 30.5 dtk, "
            "gabung 2.1 dtk, verifikasi 0.4 dtk"
        )

        def popen_palsu(args, **kwargs):
            folder = Path(args[args.index("--out") + 1])
            video = folder / "hasil.mp4"
            video.write_bytes(b"video-simulasi")
            baris = [
                json.dumps({"tipe": "mulai", "encoder": "h264_nvenc", "renderer": "Chromium"}) + "\n",
                json.dumps({"tipe": "progres", "frame": 1, "total": 1}) + "\n",
                json.dumps({"tipe": "selesai", "path": str(video), "detik": 33.2, "info": info}) + "\n",
            ]
            return ProsesPalsu(baris)

        def run_palsu(args, **kwargs):
            return SimpleNamespace(stdout="HASIL: lulus\n" if "--cek" in args else "")

        with patch.object(massal.shutil, "which", return_value=None):
            with patch.object(massal.subprocess, "Popen", side_effect=popen_palsu):
                with patch.object(massal.subprocess, "run", side_effect=run_palsu):
                    hasil_render = massal.render_massal(proyek, hasil, paralel=1, biner="fake-renderer")

        folder = Path(hasil_render["folder"])
        self.assertTrue((folder / "metrik.csv").exists())
        with open(folder / "metrik.csv", encoding="utf-8", newline="") as f:
            metrik = list(csv.DictReader(f))
        self.assertGreaterEqual(len(metrik), 2)
        self.assertIn("cpu_percent", metrik[0])
        self.assertIn("gpu_util_percent", metrik[0])
        self.assertIn("encoder_util_percent", metrik[0])
        self.assertIn("ram_available_gb", metrik[0])

        with open(folder / "laporan.csv", encoding="utf-8", newline="") as f:
            job = next(csv.DictReader(f))
        self.assertEqual(job["encoder"], "h264_nvenc")
        self.assertEqual(job["gambar_ms_per_frame"], "8.0")
        self.assertEqual(job["encode_ms_per_frame"], "12.0")
        self.assertEqual(job["render_frame_detik"], "30.5")
        self.assertEqual(hasil_render["analisis_hambatan"]["tahap_terbesar"], "encode")

        with zipfile.ZipFile(folder / "hasil-uji_metrik.zip") as z:
            self.assertIn("metrik.csv", z.namelist())


    def test_alasan_peringatan_cli_disimpan_di_laporan_csv(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        (proyek / "a.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_alasan_cek",
            "job": [{"id": "a", "file": "a.html", "res": "16x16", "fps": 1, "durasi": 1}],
        }), encoding="utf-8")

        class ProsesPalsu:
            def __init__(self, baris):
                self.stdout = iter(baris)
                self.returncode = 0

            def wait(self):
                return self.returncode

        def popen_palsu(args, **kwargs):
            folder = Path(args[args.index("--out") + 1])
            video = folder / "hasil.mp4"
            video.write_bytes(b"video-simulasi")
            return ProsesPalsu([
                json.dumps({"tipe": "progres", "frame": 1}) + "\n",
                json.dumps({"tipe": "selesai", "path": str(video)}) + "\n",
            ])

        baris_peringatan = f"{'PERINGATAN':<11} {'Sambungan loop':<28} Perbedaan tepi 12%\nHASIL: Peringatan\n"

        def run_palsu(args, **kwargs):
            return SimpleNamespace(stdout=baris_peringatan if "--cek" in args else "")

        with patch.object(massal.shutil, "which", return_value=None):
            with patch.object(massal.subprocess, "Popen", side_effect=popen_palsu):
                with patch.object(massal.subprocess, "run", side_effect=run_palsu):
                    hasil_render = massal.render_massal(proyek, hasil, paralel=1, biner="fake-renderer")

        with open(Path(hasil_render["folder"]) / "laporan.csv", encoding="utf-8", newline="") as f:
            job = next(csv.DictReader(f))
        self.assertEqual(job["cek"], "Peringatan")
        self.assertIn("PERINGATAN: Sambungan loop: Perbedaan tepi 12%", job["alasan"])


    def test_benchmark_mengukur_semua_paralel_dan_memilih_fps_tercepat(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        (proyek / "a.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_benchmark",
            "job": [{"id": "a", "file": "a.html", "res": "16x16", "fps": 10, "durasi": 10}],
        }), encoding="utf-8")
        waktu = {1: 100.0, 2: 80.0, 3: 70.0, 5: 75.0, 10: 90.0}
        dipanggil = []

        def render_palsu(proyek_arg, hasil_arg, env=None, prefix=(), paralel=0,
                         lapor=None, penanda="", biner=None, drive_dir=None, mode="Final"):
            dipanggil.append(paralel)
            self.assertEqual(mode, "Final")
            folder = Path(hasil_arg) / "uji_benchmark"
            for sub in ("video", "thumb", "tmp"):
                (folder / sub).mkdir(parents=True, exist_ok=True)
                (folder / sub / "sementara.bin").write_bytes(b"x")
            zip_file = folder / "hasil-uji_benchmark.zip"
            zip_file.write_bytes(b"zip")
            metrik = folder / "metrik.csv"
            with open(metrik, "w", newline="", encoding="utf-8") as f:
                w = csv.DictWriter(f, ["batas_paralel", "job_aktif"])
                w.writeheader()
                w.writerows([
                    {"batas_paralel": paralel, "job_aktif": min(paralel, 2)},
                    {"batas_paralel": max(1, paralel - 1), "job_aktif": min(paralel, 2)},
                ])
            return {
                "job": {"a": {"status": "selesai", "total": 100}},
                "detik": waktu[paralel],
                "metrik_csv": str(metrik),
                "folder": str(folder),
            }

        drive_dir = Path(tempfile.mkdtemp()) / "MyDrive" / "StockMotion"
        with patch.object(massal, "render_massal", side_effect=render_palsu):
            hasil_benchmark = massal.uji_paralel(proyek, hasil, drive_dir=drive_dir)

        self.assertTrue((drive_dir / "uji_benchmark" / "benchmark-paralel.csv").exists())
        self.assertTrue((drive_dir / "uji_benchmark" / "paralel-default.json").exists())
        self.assertEqual(dipanggil, [1, 2, 3, 5, 10])
        self.assertEqual(hasil_benchmark["paralel_default"], 3)
        self.assertAlmostEqual(hasil_benchmark["fps_total_terbaik"], 100 / 70, places=3)
        self.assertEqual(hasil_benchmark["kenaikan_lebih_dari_5_persen"], [1, 2, 3])
        with open(hasil_benchmark["csv"], encoding="utf-8", newline="") as f:
            baris = list(csv.DictReader(f))
        self.assertEqual(len(baris), 5)
        self.assertEqual(baris[2]["paralel_diminta"], "3")
        self.assertEqual(baris[2]["status"], "lengkap")
        config = json.loads(Path(hasil_benchmark["konfigurasi"]).read_text(encoding="utf-8"))
        self.assertEqual(config["paralel_default"], 3)
        self.assertEqual(config["fingerprint_batch"], massal.fingerprint_batch(proyek, massal.muat(proyek)[1], ""))

        folder_run = Path(hasil) / "_benchmark_paralel" / "uji_benchmark"
        self.assertTrue(folder_run.exists())
        for n in (1, 2, 3, 5, 10):
            hasil_folder = folder_run / next(folder_run.iterdir()).name / f"p{n}" / "uji_benchmark"
            self.assertFalse((hasil_folder / "video").exists())
            self.assertTrue((hasil_folder / "metrik.csv").exists())

    def test_benchmark_gagal_tidak_mengubah_default(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        (proyek / "a.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_benchmark_gagal",
            "job": [{"id": "a", "file": "a.html", "res": "16x16", "fps": 1, "durasi": 1}],
        }), encoding="utf-8")
        with patch.object(massal, "render_massal", return_value={
            "job": {"a": {"status": "gagal", "total": 1}},
            "detik": 10,
            "metrik_csv": str(Path(hasil) / "missing.csv"),
            "folder": str(Path(hasil) / "run"),
        }):
            with self.assertRaisesRegex(RuntimeError, "tidak menghasilkan"):
                massal.uji_paralel(proyek, hasil, nilai=(1,))
        self.assertFalse((Path(hasil) / "uji_benchmark_gagal" / "paralel-default.json").exists())

    def test_fingerprint_batch_berubah_jika_proyek_berubah(self):
        proyek = Path(tempfile.mkdtemp())
        html = proyek / "a.html"
        html.write_text("<html>A</html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_fingerprint",
            "job": [{"id": "a", "file": "a.html", "res": "16x16", "fps": 1, "durasi": 1}],
        }), encoding="utf-8")
        jobs = massal.muat(proyek)[1]
        awal = massal.fingerprint_batch(proyek, jobs, "")
        html.write_text("<html>B</html>", encoding="utf-8")
        self.assertNotEqual(awal, massal.fingerprint_batch(proyek, jobs, ""))


    def test_render_memakai_default_benchmark_yang_fingerprint_sesuai(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        (proyek / "a.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_default_benchmark",
            "job": [{"id": "a", "file": "a.html", "res": "16x16", "fps": 1, "durasi": 1}],
        }), encoding="utf-8")
        jobs = massal.muat(proyek)[1]
        fingerprint = massal.fingerprint_batch(proyek, jobs, "")
        folder = Path(hasil) / "uji_default_benchmark"
        folder.mkdir()
        (folder / "paralel-default.json").write_text(json.dumps({
            "fingerprint_batch": fingerprint, "paralel_default": 3,
        }), encoding="utf-8")
        (folder / "benchmark-paralel.csv").write_text("paralel_diminta,fps_total\n3,12.5\n", encoding="utf-8")

        class ProsesPalsu:
            def __init__(self, baris):
                self.stdout = iter(baris)
                self.returncode = 0

            def wait(self):
                return self.returncode

        def popen_palsu(args, **kwargs):
            out = Path(args[args.index("--out") + 1]) / "hasil.mp4"
            out.write_bytes(b"video")
            return ProsesPalsu([
                json.dumps({"tipe": "progres", "frame": 1}) + "\n",
                json.dumps({"tipe": "selesai", "path": str(out)}) + "\n",
            ])

        def run_palsu(args, **kwargs):
            return SimpleNamespace(stdout="HASIL: lulus\n" if "--cek" in args else "")

        with patch.object(massal, "jumlah_paralel", return_value=1):
            with patch.object(massal.shutil, "which", return_value=None):
                with patch.object(massal.subprocess, "Popen", side_effect=popen_palsu):
                    with patch.object(massal.subprocess, "run", side_effect=run_palsu):
                        hasil_render = massal.render_massal(
                            proyek, hasil, paralel=0, biner="fake-renderer"
                        )

        self.assertEqual(hasil_render["paralel_terpilih"], 3)
        self.assertEqual(hasil_render["sumber_paralel"], "benchmark")
        self.assertIn("benchmark 3 melebihi kapasitas", hasil_render["peringatan_paralel"])
        status = json.loads((folder / "status.json").read_text(encoding="utf-8"))
        self.assertEqual(status["paralel_terpilih"], 3)
        self.assertEqual(status["sumber_paralel"], "benchmark")
        with zipfile.ZipFile(folder / "hasil-uji_default_benchmark.zip") as z:
            self.assertIn("benchmark-paralel.csv", z.namelist())
            self.assertIn("paralel-default.json", z.namelist())


    def test_job_berikutnya_mulai_sebelum_cek_video_job_sebelumnya_selesai(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        for ident in ("a", "b"):
            (proyek / f"{ident}.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_pascaproses",
            "job": [
                {"id": "a", "file": "a.html", "res": "16x16", "fps": 1, "durasi": 1},
                {"id": "b", "file": "b.html", "res": "16x16", "fps": 1, "durasi": 1},
            ],
        }), encoding="utf-8")

        job_b_mulai = threading.Event()
        cek_a_mulai = threading.Event()
        cek_a_selesai = threading.Event()
        thumb_a_mulai = threading.Event()
        job_b_sebelum_cek_a_selesai = []

        class ProsesPalsu:
            def __init__(self, baris):
                self.stdout = iter(baris)
                self.returncode = 0

            def wait(self):
                return self.returncode

        def popen_palsu(args, **kwargs):
            sumber = Path(args[args.index("cli") + 1])
            ident = sumber.stem
            if ident == "b":
                cek_a_sudah_mulai = cek_a_mulai.wait(timeout=6)
                job_b_sebelum_cek_a_selesai.append(cek_a_sudah_mulai and not cek_a_selesai.is_set())
                job_b_mulai.set()
            folder = Path(args[args.index("--out") + 1])
            video = folder / "hasil.mp4"
            video.write_bytes(b"video-" + ident.encode())
            return ProsesPalsu([
                json.dumps({"tipe": "progres", "frame": 1}) + "\n",
                json.dumps({"tipe": "selesai", "path": str(video)}) + "\n",
            ])

        def run_palsu(args, **kwargs):
            if "--cek" in args:
                video = Path(args[-1])
                if video.name.startswith("a."):
                    cek_a_mulai.set()
                    job_b_mulai.wait(timeout=6)
                    cek_a_selesai.set()
                return SimpleNamespace(returncode=0, stdout="HASIL: lulus\n", stderr="")
            if args and str(args[0]).lower() == "ffmpeg" and str(args[-1]).endswith("a.jpg"):
                thumb_a_mulai.set()
            return SimpleNamespace(returncode=0, stdout="", stderr="")

        with patch.object(massal, "jumlah_paralel", return_value=2):
            with patch.object(massal.shutil, "which", return_value=None):
                with patch.object(massal.subprocess, "Popen", side_effect=popen_palsu):
                    with patch.object(massal.subprocess, "run", side_effect=run_palsu):
                        hasil_render = massal.render_massal(
                            proyek, hasil, paralel=2, biner="fake-renderer"
                        )

        self.assertTrue(job_b_mulai.is_set())
        self.assertTrue(cek_a_mulai.is_set())
        self.assertTrue(job_b_sebelum_cek_a_selesai and job_b_sebelum_cek_a_selesai[0])
        self.assertEqual(hasil_render["job"]["a"]["status"], "selesai")
        self.assertEqual(hasil_render["job"]["b"]["status"], "selesai")
        self.assertTrue(thumb_a_mulai.is_set())

    def test_drive_menyalin_video_status_dan_resume_runtime_baru(self):
        proyek = Path(tempfile.mkdtemp())
        hasil_lokal_1 = Path(tempfile.mkdtemp())
        hasil_lokal_2 = Path(tempfile.mkdtemp())
        drive_dir = Path(tempfile.mkdtemp()) / "MyDrive" / "StockMotion"
        (proyek / "a.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_drive_resume",
            "job": [{"id": "a", "file": "a.html", "res": "16x16", "fps": 1, "durasi": 1}],
        }), encoding="utf-8")

        class ProsesPalsu:
            def __init__(self, baris):
                self.stdout = iter(baris)
                self.returncode = 0

            def wait(self):
                return self.returncode

        def popen_palsu(args, **kwargs):
            out = Path(args[args.index("--out") + 1]) / "hasil.mp4"
            out.write_bytes(b"video-drive-test")
            return ProsesPalsu([
                json.dumps({"tipe": "progres", "frame": 1}) + "\n",
                json.dumps({"tipe": "selesai", "path": str(out)}) + "\n",
            ])

        def run_palsu(args, **kwargs):
            return SimpleNamespace(returncode=0, stdout="HASIL: lulus\n" if "--cek" in args else "", stderr="")

        with patch.object(massal, "jumlah_paralel", return_value=1):
            with patch.object(massal.shutil, "which", return_value=None):
                with patch.object(massal.subprocess, "Popen", side_effect=popen_palsu):
                    with patch.object(massal.subprocess, "run", side_effect=run_palsu):
                        hasil_pertama = massal.render_massal(
                            proyek, hasil_lokal_1, paralel=1, biner="fake-renderer",
                            drive_dir=drive_dir,
                        )

        drive_batch = drive_dir / "uji_drive_resume"
        video_drive = drive_batch / "video" / "a.mp4"
        status_drive = drive_batch / "status.json"
        self.assertTrue(video_drive.exists())
        self.assertTrue(status_drive.exists())
        isi_status_drive = json.loads(status_drive.read_text(encoding="utf-8"))
        self.assertEqual(isi_status_drive["job"]["a"]["status"], "selesai")
        self.assertEqual(hasil_pertama["drive_folder"], str(drive_batch))

        with patch.object(massal, "jumlah_paralel", return_value=1):
            with patch.object(massal.shutil, "which", return_value=None):
                with patch.object(massal.subprocess, "Popen", side_effect=AssertionError("Render tidak boleh diulang")):
                    hasil_lanjut = massal.render_massal(
                        proyek, hasil_lokal_2, paralel=0, biner="fake-renderer",
                        drive_dir=drive_dir,
                    )

        self.assertEqual(hasil_lanjut["job"]["a"]["status"], "selesai")
        self.assertTrue((Path(hasil_lanjut["folder"]) / "video" / "a.mp4").exists())
        self.assertEqual(hasil_lanjut["job"]["a"]["percobaan"], 1)


    def test_mode_draf_hanya_diterapkan_saat_dipilih_dan_tidak_memutasi_job_asli(self):
        asli = [{"id": "a", "res": "3840x2160", "fps": 60, "durasi": 10}]
        final = massal.terapkan_mode(asli, "Final")
        draf = massal.terapkan_mode(asli, "Draf (1080p30)")
        self.assertEqual(final[0]["res"], "3840x2160")
        self.assertEqual(final[0]["fps"], 60)
        self.assertEqual(draf[0]["res"], "1920x1080")
        self.assertEqual(draf[0]["fps"], 30)
        self.assertEqual(asli[0]["res"], "3840x2160")
        self.assertEqual(asli[0]["fps"], 60)
        self.assertEqual(massal.normalisasi_mode("Final"), "Final")
        self.assertEqual(massal.normalisasi_mode("Draf (1080p30)"), "Draf")
        with self.assertRaisesRegex(ValueError, "Final atau Draf"):
            massal.normalisasi_mode("Low Quality")

    def test_render_mode_draf_menggunakan_1080p30_dan_mencatat_mode(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        (proyek / "a.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_mode_draf",
            "job": [{
                "id": "a", "file": "a.html", "res": "3840x2160",
                "fps": 60, "durasi": 1,
            }],
        }), encoding="utf-8")

        class ProsesPalsu:
            def __init__(self, baris):
                self.stdout = iter(baris)
                self.returncode = 0

            def wait(self):
                return self.returncode

        argumen_render = []

        def popen_palsu(args, **kwargs):
            argumen_render.extend(args)
            folder = Path(args[args.index("--out") + 1])
            video = folder / "hasil.mp4"
            video.write_bytes(b"video-draf")
            return ProsesPalsu([
                json.dumps({"tipe": "progres", "frame": 1, "total": 30}) + "\n",
                json.dumps({"tipe": "selesai", "path": str(video)}) + "\n",
            ])

        def run_palsu(args, **kwargs):
            return SimpleNamespace(
                returncode=0,
                stdout="HASIL: lulus\n" if "--cek" in args else "",
                stderr="",
            )

        with patch.object(massal, "jumlah_paralel", return_value=1):
            with patch.object(massal.shutil, "which", return_value=None):
                with patch.object(massal.subprocess, "Popen", side_effect=popen_palsu):
                    with patch.object(massal.subprocess, "run", side_effect=run_palsu):
                        hasil_render = massal.render_massal(
                            proyek, hasil, paralel=1, biner="fake-renderer", mode="Draf"
                        )

        self.assertEqual(argumen_render[argumen_render.index("--res") + 1], "1920x1080")
        self.assertEqual(argumen_render[argumen_render.index("--fps") + 1], "30")
        self.assertEqual(hasil_render["mode_render"], "Draf")
        self.assertEqual(hasil_render["job"]["a"]["total"], 30)
        status = json.loads((Path(hasil_render["folder"]) / "status.json").read_text(encoding="utf-8"))
        self.assertEqual(status["mode_render"], "Draf")
        html_tampilan = massal.tampilan({
            "nama": "uji", "mode_render": "Draf", "persen": 0, "lama": 0,
            "sisa": None, "paralel": 1, "akhir": False, "job": {},
        })
        self.assertIn("Mode render: <strong>Draf</strong>", html_tampilan)
        with open(Path(hasil_render["folder"]) / "laporan.csv", encoding="utf-8", newline="") as f:
            job = next(csv.DictReader(f))
        self.assertEqual(job["mode_render"], "Draf")

    def test_benchmark_draf_memakai_parameter_draf_dan_menyimpan_mode(self):
        proyek = Path(tempfile.mkdtemp())
        hasil = Path(tempfile.mkdtemp())
        (proyek / "a.html").write_text("<html></html>", encoding="utf-8")
        (proyek / "batch.json").write_text(json.dumps({
            "nama_batch": "uji_benchmark_draf",
            "job": [{"id": "a", "file": "a.html", "res": "3840x2160", "fps": 60, "durasi": 1}],
        }), encoding="utf-8")
        mode_diteruskan = []

        def render_palsu(proyek_arg, hasil_arg, env=None, prefix=(), paralel=0,
                         lapor=None, penanda="", biner=None, drive_dir=None, mode="Final"):
            mode_diteruskan.append(mode)
            self.assertEqual(mode, "Draf")
            folder = Path(hasil_arg) / "uji_benchmark_draf"
            folder.mkdir(parents=True, exist_ok=True)
            metrik = folder / "metrik.csv"
            with open(metrik, "w", newline="", encoding="utf-8") as f:
                w = csv.DictWriter(f, ["batas_paralel", "job_aktif"])
                w.writeheader()
                w.writerow({"batas_paralel": paralel, "job_aktif": 1})
            return {
                "job": {"a": {"status": "selesai", "total": 30}},
                "detik": 10,
                "metrik_csv": str(metrik),
                "folder": str(folder),
            }

        with patch.object(massal, "render_massal", side_effect=render_palsu):
            hasil_benchmark = massal.uji_paralel(proyek, hasil, nilai=(1,), mode="Draf")

        self.assertEqual(mode_diteruskan, ["Draf"])
        self.assertEqual(hasil_benchmark["mode_render"], "Draf")
        config = json.loads(Path(hasil_benchmark["konfigurasi"]).read_text(encoding="utf-8"))
        self.assertEqual(config["mode_render"], "Draf")
        self.assertEqual(config["fps_total_terbaik"], 3.0)

if __name__ == "__main__":
    unittest.main()

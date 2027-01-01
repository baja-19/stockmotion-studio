//! Uji di laptop: `cli --uji-laptop [--out folder]`. Satu laporan untuk K-01, K-04, K-05, P-01, P-02.
//! Hanya membuat dan menghapus file buatannya sendiri.
use crate::{browser, check, engine, ffmpeg, quality, server};
use std::io::Write;
use std::path::{Path, PathBuf};

const NEW_YEAR: &str = include_str!("../../contoh/tahun-baru-2027.html");
const WAVE: &str = include_str!("../../contoh/gelombang.html");

struct Report { file: std::fs::File, failed: u32 }
impl Report {
    /// Ditulis baris demi baris agar tetap ada bila aplikasi berhenti di tengah jalan.
    fn line(&mut self, text: &str) { println!("{text}"); let _ = writeln!(self.file, "{text}"); let _ = self.file.flush(); }
    fn verdict(&mut self, id: &str, result: Result<String, String>) {
        match result { Ok(t) => self.line(&format!("{id}: LULUS. {t}")), Err(e) => { self.failed += 1; self.line(&format!("{id}: GAGAL. {e}")) } }
    }
}

fn render(local: &server::Local, st: &engine::Settings, work: &Path) -> Result<(engine::Output, f64), String> {
    let start = std::time::Instant::now();
    let o = engine::render(local, st, work, &Default::default(), &|_| {}, None)?.ok_or("render tidak selesai")?;
    Ok((o, start.elapsed().as_secs_f64()))
}

fn stages(o: &engine::Output, took: f64) -> String {
    format!("{took:.1} dtk ({}); {}", o.phases.iter().map(|(n, s)| format!("{n} {s:.1}")).collect::<Vec<_>>().join(", "), o.info)
}

/// SSIM rata-rata hasil terhadap frame tanpa kompresi.
fn ssim(video: &Path, frames: &Path, fps: f64) -> Result<f64, String> {
    let pattern = frames.join("frame%05d.png").to_string_lossy().into_owned();
    let out = ffmpeg::run("ffmpeg", &ffmpeg::s(&["-v", "error", "-i", &video.to_string_lossy(), "-framerate", &fps.to_string(), "-i", &pattern, "-lavfi", "[0:v]format=yuv420p[a];[1:v]scale=out_color_matrix=bt709:out_range=tv,format=yuv420p[b];[a][b]ssim=stats_file=-", "-f", "null", "-"]))?;
    let all: Vec<f64> = out.lines().filter_map(|l| l.split("All:").nth(1)?.split_whitespace().next()?.parse().ok()).collect();
    if all.is_empty() { return Err("SSIM tidak terbaca".into()); }
    Ok(all.iter().sum::<f64>() / all.len() as f64)
}

/// K-05: hapus ke Recycle Bin, pastikan ada di sana, lalu pulihkan.
pub fn recycle_and_restore(dir: &Path) -> Result<String, String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let name = format!("uji-recycle-{stamp}.txt");
    let file = dir.join(&name);
    std::fs::write(&file, "uji StockMotion").map_err(|e| e.to_string())?;
    let file = std::fs::canonicalize(&file).map_err(|e| e.to_string())?;
    // Windows mengembalikan bentuk \\?\C:\..., sedangkan Recycle Bin mencatat C:\...
    let file = PathBuf::from(file.to_string_lossy().trim_start_matches(r"\\?\").to_string());
    crate::check::recycle(&file)?;
    if file.exists() { return Err("file masih ada setelah dihapus".into()); }
    let found: Vec<_> = trash::os_limited::list().map_err(|e| e.to_string())?.into_iter().filter(|i| i.name == name.as_str()).collect();
    if found.is_empty() { return Err("file tidak ditemukan di Recycle Bin".into()); }
    trash::os_limited::restore_all(found).map_err(|e| e.to_string())?;
    let back = std::fs::read_to_string(&file).map_err(|e| format!("tidak kembali setelah dipulihkan: {e}"))?;
    let _ = std::fs::remove_file(&file);
    if back != "uji StockMotion" { return Err("isi file berubah".into()); }
    Ok("File masuk Recycle Bin dan bisa dipulihkan.".into())
}

pub fn run(args: &[String]) -> Result<bool, String> {
    let out = args.iter().position(|x| x == "--out").and_then(|i| args.get(i + 1)).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("hasil-uji"));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut r = Report { file: std::fs::File::create(out.join("hasil-uji.txt")).map_err(|e| e.to_string())?, failed: 0 };
    let tmp = std::env::temp_dir().join(format!("sm-uji-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;

    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    sys.refresh_cpu_all();
    r.line(&format!("StockMotion {} | {} | {} ({} inti) | RAM {:.1} GB | disk kosong {:.1} GB", env!("CARGO_PKG_VERSION"), sysinfo::System::long_os_version().unwrap_or_default(),
        sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default(), sys.cpus().len(), sys.total_memory() as f64 / 1e9, engine::free_space(&out).unwrap_or(0) as f64 / 1e9));
    r.line(&format!("Browser: {}", browser::find_browser().map(|p| p.display().to_string()).unwrap_or_else(|e| e)));
    r.line(&format!("FFmpeg: {}", ffmpeg::run("ffmpeg", &ffmpeg::s(&["-version"])).map(|t| t.lines().next().unwrap_or("").to_string()).unwrap_or_else(|e| e)));

    let local = server::Local::start()?;
    let base = |name: &str, code: &str, duration: f64, gpu: bool| engine::Settings { code: code.into(), name: name.into(), out_dir: out.to_string_lossy().into(), duration, gpu, ..Default::default() };

    // K-01: render pendek dari awal sampai file jadi.
    let k01 = base("uji-k01", WAVE, 10.0, true);
    r.verdict("K-01 render 1080p30 10 dtk", render(&local, &k01, &tmp.join("k01")).and_then(|(o, took)| {
        let mut f = check::probe(&o.path)?;
        f.expected = Some(300);
        f.ai = Some(true);
        let v = check::judge(&f, &quality::analyze(&o.path)?);
        if v.state == check::State::Gagal { return Err(v.summary()); }
        Ok(format!("{} | {}", stages(&o, took), v.summary()))
    }));

    // K-04: encoder GPU asli, lalu kegagalan buatan untuk memastikan cadangan CPU.
    let encoder = ffmpeg::pick_encoder("h264", true, 1920, 1080);
    let hardware = encoder != "libx264";
    r.line(&format!("Encoder GPU yang jalan: {}", if hardware { encoder.clone() } else { "tidak ada".into() }));
    if !hardware {
        for name in ["h264_amf", "h264_nvenc", "h264_qsv"] {
            let why = ffmpeg::run("ffmpeg", &ffmpeg::s(&["-v", "error", "-f", "lavfi", "-i", "color=s=1920x1080:d=0.2", "-pix_fmt", "yuv420p", "-c:v", name, "-f", "null", "-"])).err().unwrap_or_default();
            r.line(&format!("  {name}: {}", why.replace(['\r', '\n'], " ").chars().take(200).collect::<String>()));
        }
    }
    // P-01 dan P-02: adegan yang sama, CPU lalu GPU.
    let frames_dir = {
        let mut st = base("uji-acuan", NEW_YEAR, 8.0, false);
        st.format = "png-seq".into();
        st.out_dir = tmp.join("acuan").to_string_lossy().into();
        render(&local, &st, &tmp.join("acuan-kerja")).map(|(o, _)| o.path)
    };
    let mut compare = vec![("x264 (CPU)", false)];
    if hardware { compare.push(("GPU", true)); }
    for (label, gpu) in compare {
        let st = base(if gpu { "uji-gpu" } else { "uji-cpu" }, NEW_YEAR, 8.0, gpu);
        let line = render(&local, &st, &tmp.join(label.replace(' ', ""))).and_then(|(o, took)| {
            if gpu && o.info.starts_with(engine::GPU_FALLBACK) { return Err(format!("GPU gagal di tengah render: {}", o.info)); }
            let quality = frames_dir.clone().and_then(|d| ssim(&o.path, &d, st.fps)).map(|q| format!("{q:.4}")).unwrap_or_else(|e| e);
            let size = std::fs::metadata(&o.path).map(|m| m.len()).unwrap_or(0) as f64 / 1e6;
            Ok(format!("{label}: {size:.1} MB, SSIM {quality}, {}", stages(&o, took)))
        });
        r.verdict(if gpu { "K-04a encoder GPU asli / P-02" } else { "P-02 acuan CPU" }, line);
    }
    std::env::set_var("SM_FAKE_GPU", "1");
    let st = base("uji-cadangan", WAVE, 5.0, true);
    r.verdict("K-04b cadangan CPU saat GPU gagal (kegagalan buatan)", render(&local, &st, &tmp.join("cadangan")).and_then(|(o, took)| {
        if o.info.starts_with(engine::GPU_FALLBACK) { Ok(stages(&o, took)) } else { Err(format!("tidak pindah ke CPU: {}", o.info)) }
    }));
    std::env::remove_var("SM_FAKE_GPU");

    r.verdict("K-05 Recycle Bin", recycle_and_restore(&out));
    let _ = std::fs::remove_dir_all(&tmp);
    let failed = r.failed;
    r.line(&format!("\nSelesai: {}", if failed == 0 { "semua lulus".to_string() } else { format!("{failed} gagal") }));
    Ok(failed == 0)
}

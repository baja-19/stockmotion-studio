//! Penjadwal render: potongan video, worker paralel, kalibrasi, ETA, jeda, dan lanjut.
use crate::browser::{Spec, Worker};
use crate::ffmpeg::{self, s, Encoder};
use crate::server::Local;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub code: String, pub name: String, pub out_dir: String, pub width: u32, pub height: u32, pub fps: f64, pub duration: f64, pub seed: u32,
    pub format: String, pub preset: String, pub gpu: bool, pub supersample: bool, pub subframes: u32, pub dither: bool, pub ai_code: bool,
    pub alpha: bool, pub mode: String, pub fast: bool, pub range_from: f64, pub range_to: f64, pub workers: u32, pub speed: f64,
    /// Folder proyek multi-berkas (kosong bila hanya satu berkas).
    pub project_dir: String,
    /// Klip cerita: awal dan akhir sengaja berbeda, jadi sambungan loop tidak dinilai.
    pub not_loop: bool,
    /// Batas thread encoder FFmpeg; 0 = biarkan FFmpeg memilih.
    pub threads: u32,
}
impl Default for Settings {
    fn default() -> Self { Settings { code: String::new(), name: "video".into(), out_dir: ".".into(), width: 1920, height: 1080, fps: 30.0, duration: 10.0, seed: 1,
        format: "mp4-h264".into(), preset: "bebas".into(), gpu: true, supersample: false, subframes: 1, dither: false, ai_code: true, alpha: false, mode: "seimbang".into(), fast: true, range_from: 0.0, range_to: 0.0, workers: 0, speed: 1.0, project_dir: String::new(), not_loop: false, threads: 0 } }
}

/// (wadah, codec, ekstensi)
pub fn format_of(f: &str) -> Result<(&'static str, &'static str), String> {
    Ok(match f {
        "mp4-h264" => ("h264", "mp4"), "mov-h264" => ("h264", "mov"), "mov-prores422" => ("prores422", "mov"), "mov-prores4444" => ("prores4444", "mov"),
        "mp4-h265" => ("h265", "mp4"), "mp4-av1" => ("av1", "mp4"), "webm-vp9" => ("vp9", "webm"), "gif" => ("ffv1", "gif"), "png-seq" => ("ffv1", "png"), "jpg-thumb" => ("ffv1", "jpg"),
        _ => return Err(format!("Format tidak dikenal: {f}")),
    })
}

pub fn normalize(raw: &Settings) -> Result<Settings, String> {
    let mut r = raw.clone();
    if r.preset == "draf" { let k = 720.0 / r.width.min(r.height) as f64; r.width = ((r.width as f64 * k / 2.0).round() * 2.0) as u32; r.height = ((r.height as f64 * k / 2.0).round() * 2.0) as u32; r.fps = 30.0; r.format = "mp4-h264".into(); r.supersample = false; r.subframes = 1; }
    let (codec, _) = format_of(&r.format)?;
    r.alpha = r.alpha && (codec == "prores4444" || codec == "vp9" || r.format == "png-seq");
    r.subframes = r.subframes.clamp(1, 16);
    r.speed = if r.speed > 0.0 { r.speed.clamp(0.25, 4.0) } else { 1.0 };
    if !(r.duration > 0.0 && r.duration <= 600.0) { return Err("Durasi harus 0 sampai 600 detik".into()); }
    if !(r.fps >= 1.0 && r.fps <= 144.0) { return Err("FPS harus 1 sampai 144".into()); }
    if r.width % 2 != 0 || r.height % 2 != 0 || r.width < 16 || r.height < 16 || r.width.max(r.height) > 7680 { return Err("Resolusi harus genap dan paling besar 7680".into()); }
    if r.supersample && r.width.max(r.height) * 2 > 7680 { return Err("Supersampling 2x hanya sampai 3840 piksel sisi terpanjang. Matikan untuk 8K.".into()); }
    if codec == "h264" && r.width.max(r.height) > 4096 { return Err("H.264 hanya sampai 4096 piksel. Pilih H.265 atau ProRes.".into()); }
    if r.preset == "shutterstock" && r.ai_code { return Err("Shutterstock tidak menerima konten buatan AI dari kontributor.".into()); }
    if r.preset == "adobe" {
        let mut bad = vec![];
        if !["mp4-h264", "mov-h264", "mov-prores422"].contains(&r.format.as_str()) { bad.push("format MP4 H.264, MOV H.264, atau MOV ProRes 422"); }
        if r.width.max(r.height) > 4096 || r.width.min(r.height) < 1080 { bad.push("resolusi 1080p sampai 4096x2304"); }
        if ![23.98, 24.0, 25.0, 29.97, 30.0, 50.0, 59.94, 60.0].iter().any(|f| (r.fps - f).abs() < 0.001) { bad.push("FPS 23.98 sampai 60 sesuai daftar Adobe"); }
        if !(5.0..=60.0).contains(&r.duration) || r.range_to > 0.0 { bad.push("durasi penuh 5 sampai 60 detik"); }
        if !bad.is_empty() { return Err(format!("Preset Adobe Stock mensyaratkan: {}", bad.join(", "))); }
    }
    Ok(r)
}

fn rate(f: f64) -> String {
    for (v, t) in [(23.98, "24000/1001"), (29.97, "30000/1001"), (59.94, "60000/1001")] { if (f - v).abs() < 0.001 { return t.into(); } }
    format!("{f}")
}
fn rate_sub(f: f64, n: u32) -> String {
    let r = rate(f);
    match r.split_once('/') { Some((a, b)) => format!("{}/{b}", a.parse::<u64>().unwrap() * n as u64), None => format!("{}", f * n as f64) }
}

fn hardware(encoder: &str) -> bool { ["_nvenc", "_amf", "_qsv", "_videotoolbox"].iter().any(|s| encoder.ends_with(s)) }

pub fn encode_args(st: &Settings, encoder: &str, frames: u64, sub: u32, out: &Path) -> Vec<String> {
    let (codec, _) = format_of(&st.format).unwrap();
    let mut a = s(&["-y", "-v", "error", "-f", "image2pipe", "-framerate", &rate_sub(st.fps, sub), "-i", "pipe:0"]);
    let mut vf: Vec<String> = vec![];
    if sub > 1 { vf.push(format!("tmix=frames={sub}")); vf.push(format!("select='eq(mod(n\\,{sub})\\,{})'", sub - 1)); vf.push(format!("setpts=N/({})/TB", rate(st.fps))); }
    let lossless = codec == "ffv1";
    // Mesin Linux (Colab, 2 inti): bila ukuran tidak berubah, accurate_rnd hanya memboroskan CPU
    // (4K: sekitar 4x lebih berat, hasil SSIM 0,998 terhadap yang akurat). Aplikasi Windows tidak diubah.
    let exact = cfg!(feature = "app") || st.supersample;
    if !exact { a.extend(s(&["-filter_threads", "1"])); }
    vf.push(format!("scale={}:{}:flags=lanczos{}{}", st.width, st.height, if exact { "+accurate_rnd" } else { "" }, if lossless { "" } else { ":out_color_matrix=bt709:out_range=tv" }));
    if st.dither && !lossless { vf.push("format=yuv444p".into()); vf.push("gradfun=1.2".into()); }
    a.extend(s(&["-vf", &vf.join(","), "-c:v", encoder]));
    let hw = hardware(encoder);
    let kbps = |bpp: f64| format!("{}k", (st.width as f64 * st.height as f64 * st.fps * bpp / 1000.0).round());
    a.extend(match codec {
        "h264" if hw => s(&["-pix_fmt", "yuv420p", "-b:v", &kbps(0.12)]),
        "h264" => s(&["-pix_fmt", "yuv420p", "-preset", "medium", "-crf", "17"]),
        "h265" if hw => s(&["-pix_fmt", "yuv420p", "-b:v", &kbps(0.09), "-tag:v", "hvc1"]),
        "h265" => s(&["-pix_fmt", "yuv420p10le", "-preset", "medium", "-crf", "18", "-x265-params", "log-level=error", "-tag:v", "hvc1"]),
        "av1" if hw => s(&["-pix_fmt", "yuv420p", "-b:v", &kbps(0.07)]),
        "av1" if encoder == "libsvtav1" => s(&["-pix_fmt", "yuv420p10le", "-preset", "8", "-crf", "26"]),
        "av1" => s(&["-pix_fmt", "yuv420p", "-cpu-used", "6", "-row-mt", "1", "-crf", "28", "-b:v", "0"]),
        "vp9" => s(&["-pix_fmt", if st.alpha { "yuva420p" } else { "yuv420p" }, "-deadline", "good", "-cpu-used", "4", "-row-mt", "1", "-crf", "24", "-b:v", "0", "-auto-alt-ref", "0"]),
        "prores422" => s(&["-profile:v", "3", "-pix_fmt", "yuv422p10le", "-vendor", "apl0"]),
        "prores4444" => s(&["-profile:v", "4", "-pix_fmt", if st.alpha { "yuva444p10le" } else { "yuv444p10le" }, "-vendor", "apl0"]),
        _ => s(&["-pix_fmt", if st.alpha { "bgra" } else { "bgr0" }]),
    });
    // 8K pada 60 FPS ke atas melebihi batas bitrate tingkat "main".
    if !cfg!(feature = "app") && encoder == "hevc_nvenc" && st.width.max(st.height) > 4096 { a.extend(s(&["-tier", "high"])); }
    if !lossless { a.extend(s(&["-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709"])); }
    if st.threads > 0 { a.extend(s(&["-threads", &st.threads.to_string()])); }
    a.extend(s(&["-r", &rate(st.fps), "-frames:v", &frames.to_string(), "-an"]));
    a.push(out.to_string_lossy().into_owned());
    a
}

/// K-02 (mesin Linux): canvas diubah ke NV12 di GPU dan dikirim mentah, tanpa JPEG.
/// Dipakai dengan NVENC; SM_NV12=1 memaksa (untuk uji tanpa GPU), SM_NV12=0 mematikan.
fn nv12_allowed(st: &Settings, encoder: &str) -> bool {
    let pilihan = std::env::var("SM_NV12").unwrap_or_default();
    !cfg!(feature = "app") && pilihan != "0" && (pilihan == "1" || encoder.ends_with("_nvenc"))
        && st.fast && !st.alpha && !st.supersample && !st.dither && st.subframes == 1 && st.width % 4 == 0
        && matches!(format_of(&st.format), Ok(("h264" | "h265", _)))
}

/// Argumen encoder untuk masukan NV12 yang sudah BT.709 rentang TV: tanpa filter dan tanpa konversi di CPU.
pub fn encode_args_nv12(st: &Settings, encoder: &str, frames: u64, out: &Path) -> Vec<String> {
    let mut a = encode_args(st, encoder, frames, 1, out);
    let size = format!("{}x{}", st.width, st.height);
    let at = a.iter().position(|x| x == "-f").unwrap();
    let end = a.iter().position(|x| x == "-c:v").unwrap();
    a.splice(at..end, s(&["-f", "rawvideo", "-pix_fmt", "nv12", "-s", &size, "-framerate", &rate(st.fps),
        "-color_range", "tv", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-i", "pipe:0"]));
    // NVENC menerima NV12 langsung.
    if encoder.ends_with("_nvenc") { let i = a.iter().rposition(|x| x == "-pix_fmt").unwrap(); a[i + 1] = "nv12".into(); }
    let i = a.iter().position(|x| x == "-frames:v").unwrap();
    a.splice(i..i, s(&["-color_range", "tv"]));
    a
}

/// Mesin Linux: encoder GPU yang gagal tidak boleh ikut memindahkan penggambaran ke CPU (puluhan kali lebih lambat).
static GAMBAR_TETAP_GPU: AtomicBool = AtomicBool::new(false);
fn gambar_cpu(st: &Settings) -> bool { !st.gpu && !GAMBAR_TETAP_GPU.load(Ordering::SeqCst) }

/// NVENC punya batas piksel per detik (8K144 melampauinya). Bila laju asli ditolak, potongan dibuat pada
/// laju lebih rendah dengan frame yang sama, lalu waktunya dikembalikan saat Gabung (tanpa encode ulang).
/// SM_ENC_FPS memaksa laju (untuk uji).
fn encoder_fps(st: &Settings, encoder: &str) -> f64 {
    static HASIL: Mutex<Option<(String, f64)>> = Mutex::new(None);
    let bisa = !cfg!(feature = "app") && !["gif", "png-seq", "jpg-thumb"].contains(&st.format.as_str());
    if !bisa { return st.fps; }
    if let Some(f) = std::env::var("SM_ENC_FPS").ok().and_then(|v| v.parse::<f64>().ok()) { return f.min(st.fps); }
    if !encoder.ends_with("_nvenc") || st.width as f64 * st.height as f64 * st.fps <= 1e9 { return st.fps; }
    let kunci = format!("{encoder} {}x{} {}", st.width, st.height, st.fps);
    let mut hasil = HASIL.lock().unwrap();
    if let Some((k, f)) = hasil.as_ref() { if *k == kunci { return *f; } }
    let coba = |fps: f64| {
        let mut a = encode_args(&Settings { fps, ..st.clone() }, encoder, 3, 1, Path::new("-"));
        let at = a.iter().position(|x| x == "-f").unwrap();
        let end = a.iter().position(|x| x == "-c:v").unwrap();
        a.splice(at..end, s(&["-f", "lavfi", "-i", &format!("color=s={}x{}:r={}", st.width, st.height, rate(fps))]));
        let last = a.len() - 1;
        a.splice(last..last, s(&["-f", "null"]));
        ffmpeg::run("ffmpeg", &a).is_ok()
    };
    let fps = [st.fps, 120.0, 60.0].into_iter().filter(|f| *f <= st.fps).find(|f| coba(*f)).unwrap_or(st.fps);
    *hasil = Some((kunci, fps));
    fps
}
/// Pengaturan yang dipakai encoder (hanya lajunya yang bisa berbeda).
fn untuk_encoder(st: &Settings, encoder: &str) -> Settings { Settings { fps: encoder_fps(st, encoder), ..st.clone() } }

fn spec(local: &Local, id: &str, st: &Settings) -> Spec {
    let ss = if st.supersample { 2 } else { 1 };
    let (ow, oh) = (st.width * ss, st.height * ss);
    let low = st.code.replace(' ', "");
    // Kode berkontrak digambar di resolusi penuh; HTML biasa memakai tata letak 1080 yang diperbesar secara vektor.
    let dsf = if low.contains("motion=") || low.contains(".renderFrame=") { 1.0 } else { ow.min(oh) as f64 / 1080.0 };
    let (w, h) = ((ow as f64 / dsf).round() as u32, (oh as f64 / dsf).round() as u32);
    Spec { url: format!("{}&speed={}", local.url(id, st.seed, w, h), st.speed), width: w, height: h, scale: dsf, alpha: st.alpha }
}

fn time_of(st: &Settings, frame: u64, sub: u32) -> f64 { (frame as f64 + sub as f64 / st.subframes as f64 * 0.5) / st.fps }

pub fn frame_range(st: &Settings) -> (u64, u64) {
    let total = (st.duration * st.fps).round() as u64;
    if st.format == "jpg-thumb" { let f = ((5.0f64.min(st.duration / 2.0)) * st.fps) as u64; return (f, 1); }
    if st.range_to > st.range_from { let a = ((st.range_from * st.fps).round() as u64).min(total.saturating_sub(1)); let b = ((st.range_to * st.fps).round() as u64).min(total); return (a, (b - a).max(1)); }
    (0, total.max(1))
}

pub fn auto_workers(st: &Settings) -> u32 {
    let cores = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(2);
    // Aplikasi desktop dibatasi agar laptop tetap bisa dipakai; mesin render Linux mengikuti jumlah inti.
    let cap = |desktop: u32| if cfg!(feature = "app") { desktop } else { cores.max(desktop) };
    if st.workers > 0 { return st.workers.min(cap(8)); }
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    let px = st.width as f64 * st.height as f64 * if st.supersample { 4.0 } else { 1.0 };
    let per = 0.5e9 + px * 60.0;
    let by_ram = ((sys.available_memory() as f64 * 0.7 / per) as u32).max(1);
    let by_mode = match st.mode.as_str() { "hemat" => 1, "maksimal" => (cores / 2).clamp(1, cap(6)), _ => (cores / 4).clamp(1, 3) };
    by_mode.min(by_ram)
}

/// Acak-akses diuji dengan dua worker terpisah: urutan maju di satu, mundur di lainnya.
/// HTML biasa hanya lolos bila tidak memakai requestAnimationFrame atau timer.
fn random_access_ok(a: &mut Worker, b: &mut Worker, st: &Settings) -> Result<bool, String> {
    let info = a.info()?;
    b.info()?;
    if !info.contract && info.scripted { return Ok(false); }
    let points = [0.07, 0.21, 0.5, 0.63, 0.86, 0.99].map(|p| st.duration * p);
    let mut first = vec![];
    for t in points { first.push(a.frame(t)?); }
    for (i, t) in points.iter().enumerate().rev() { if b.frame(*t)? != first[i] { return Ok(false); } }
    Ok(true)
}

/// Semua pengaturan yang memengaruhi isi potongan (nama dan folder tidak).
pub fn plan_key(raw: &Settings) -> String {
    let mut k = normalize(raw).unwrap_or_else(|_| raw.clone());
    k.name.clear(); k.out_dir.clear(); k.ai_code = false; k.preset.clear();
    serde_json::to_string(&k).unwrap_or_default()
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub frames: u64, pub seconds: f64, pub low: f64, pub high: f64, pub bytes: f64, pub disk: f64, pub workers: u32, pub encoder: String,
    pub sequential: bool, pub warnings: Vec<String>,
    /// biaya (detik kerja per frame) pada titik sampel: (frame, detik)
    pub samples: Vec<(u64, f64)>,
    pub gpu_renderer: String, pub stages: String,
}

/// F-01: sisa waktu render. Encoder menampung frame dan menuntaskannya di akhir potongan, jadi laju di
/// tengah potongan menyesatkan (tampak terlalu cepat atau terlalu lambat). Sebelum tiap worker menuntaskan
/// satu potongan dipakai rencana kalibrasi; sesudahnya rencana dikoreksi dengan `mark` = (waktu saat putaran
/// potongan terakhir tuntas, biaya rencana potongan yang sudah tuntas). Koreksinya diredam sebesar 5%
/// rencana, karena potongan pertama hanya mewakili adegan awal yang bisa lebih berat daripada sisanya.
fn eta(mark: Option<(f64, f64)>, planned: f64, left: f64, elapsed: f64) -> f64 {
    let k = planned * 0.05;
    let ratio = mark.filter(|(t, c)| *t > 0.0 && *c > 0.0).map_or(1.0, |(t, c)| (t + k) / (c + k));
    (planned * ratio - elapsed).max(left * ratio * 0.5)
}

/// Sisa waktu yang ditampilkan tidak pernah nol atau negatif sebelum semua frame selesai.
fn left_over(eta: f64, done: u64, total: u64) -> f64 { if done >= total { 0.0 } else { eta.max(1.0) } }

/// F-01: tangkap dan encode berjalan bersamaan, jadi biayanya bukan jumlah keduanya: yang terlama ditambah
/// sepertiga yang lain. Angka sepertiga dicocokkan dari pengukuran di Linux 2 inti dengan encoder CPU.
fn frame_cost(draw: f64, encode: f64) -> f64 { draw.max(encode) + draw.min(encode) / 3.0 }

/// F-01: sampel kalibrasi berupa deret frame berurutan (6 per deret) yang tersebar di seluruh durasi.
/// Frame yang berjauhan satu per satu tidak bisa saling dikompresi, sehingga ukuran dan waktu encode terlalu besar.
fn sample_frames(start: u64, total: u64, n: u64) -> Vec<u64> {
    const RUN: u64 = 6;
    let runs = n.div_ceil(RUN);
    (0..n).map(|i| start + (((i / RUN) * total + total / 2) / runs + i % RUN).min(total - 1)).collect()
}

fn cost_at(samples: &[(u64, f64)], f: u64) -> f64 { samples.iter().min_by_key(|x| x.0.abs_diff(f)).map(|x| x.1).unwrap_or(1.0) }

pub fn estimate(local: &Local, raw: &Settings) -> Result<Plan, String> {
    calibrate(local, raw, 30, &|| false).or_else(|e| {
        if !(raw.gpu && e.starts_with("FFmpeg")) { return Err(e); }
        let mut plan = calibrate(local, &Settings { gpu: false, ..raw.clone() }, 30, &|| false)?;
        plan.warnings.insert(0, "Encoder GPU gagal, estimasi memakai CPU.".into());
        Ok(plan)
    })
}

/// Pesan bila ruang disk tidak cukup. Diawali "Ruang disk kurang" agar antarmuka bisa menawarkan ganti folder.
pub fn disk_error(need: f64, free: f64) -> Option<String> {
    (need > free).then(|| format!("Ruang disk kurang: butuh sekitar {:.1} GB, tersedia {:.1} GB.", need / 1e9, free / 1e9))
}

/// Kalibrasi dengan `count` frame sampel. Render memakai sampel lebih sedikit daripada tombol Estimasi.
fn calibrate(local: &Local, raw: &Settings, count: u64, stop: &(dyn Fn() -> bool + Sync)) -> Result<Plan, String> {
    let check = || if stop() { Err("Dibatalkan".to_string()) } else { Ok(()) };
    let st = normalize(raw)?;
    let (start, total) = frame_range(&st);
    let id = local.add(&st.code, &st.project_dir);
    let result = (|| {
        let (codec, ext) = format_of(&st.format)?;
        let encoder = ffmpeg::pick_encoder(codec, st.gpu, st.width, st.height);
        let sp = spec(local, &id, &st);
        let mut first = Worker::open(&sp, st.fast, gambar_cpu(&st))?;
        let info = first.info()?;
        let mut risks = info.risks.clone();
        let gpu_renderer = first.gpu();
        let mut second = Worker::open(&sp, st.fast, gambar_cpu(&st))?;
        let sequential = !random_access_ok(&mut first, &mut second, &st)?;
        let limit = if sequential { 1 } else { auto_workers(&st) };
        let n = total.min(count);
        let picks = sample_frames(start, total, n);
        let mut pool = vec![first];
        if limit > 1 { pool.push(second); }
        while pool.len() < limit as usize { pool.push(Worker::open(&sp, st.fast, gambar_cpu(&st))?); }
        for w in pool.iter_mut() { w.frame(start as f64 / st.fps)?; } // pemanasan
        // Kalibrasi jumlah worker: lebih banyak belum tentu lebih cepat.
        let mut workers = limit;
        if st.workers == 0 && limit > 1 && total > 120 {
            let trial: Vec<f64> = (0..6u64).map(|i| (start + (i * total + total / 2) / 6) as f64 / st.fps).collect();
            let mut best = f64::MAX;
            for k in 1..=limit as usize {
                check()?;
                let t0 = Instant::now();
                std::thread::scope(|sc| -> Result<(), String> {
                    let hs: Vec<_> = pool.iter_mut().take(k).enumerate().map(|(i, w)| { let trial = &trial; sc.spawn(move || -> Result<(), String> { for t in trial.iter().skip(i).step_by(k) { w.frame(*t)?; } Ok(()) }) }).collect();
                    for h in hs { h.join().map_err(|_| "worker berhenti mendadak")??; }
                    Ok(())
                })?;
                let took = t0.elapsed().as_secs_f64();
                if took < best * 0.92 { best = took; workers = k as u32; }
            }
        }
        pool.truncate(workers as usize);
        for w in pool.iter_mut() { w.timing = Default::default(); }
        let results: Mutex<Vec<(u64, f64, Vec<u8>)>> = Mutex::new(vec![]);
        let next = AtomicU64::new(0);
        let wall = Instant::now();
        std::thread::scope(|sc| -> Result<(), String> {
            let hs: Vec<_> = pool.iter_mut().map(|w| { let (results, next, picks, st) = (&results, &next, &picks, &st); sc.spawn(move || -> Result<(), String> {
                let mut at = 0u64;
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst) as usize;
                    if i >= picks.len() || stop() { return Ok(()); }
                    let f = picks[i];
                    if sequential { while at < f { w.seek(at as f64 / st.fps)?; at += 1; } }
                    let t0 = Instant::now();
                    let img = w.frame(f as f64 / st.fps)?;
                    at = f + 1;
                    results.lock().unwrap().push((f, t0.elapsed().as_secs_f64(), img));
                }
            })}).collect();
            for h in hs { h.join().map_err(|_| "worker berhenti mendadak")??; }
            Ok(())
        })?;
        check()?;
        let draw_wall = wall.elapsed().as_secs_f64();
        let mut res = results.into_inner().unwrap();
        res.sort_by_key(|x| x.0);
        let tmp = std::env::temp_dir().join(format!("sm-sample-{id}.{}", if codec == "ffv1" { "mkv" } else { ext }));
        // F-01: waktu menyalakan encoder diukur terpisah (dengan satu frame) agar tidak ikut dibebankan ke tiap frame.
        let t0 = Instant::now();
        let mut one = Encoder::start(&encode_args(&untuk_encoder(&st, &encoder), &encoder, 1, 1, &tmp))?;
        one.write(&res[0].2)?;
        one.finish()?;
        let boot = t0.elapsed().as_secs_f64();
        let t1 = Instant::now();
        let mut enc = Encoder::start(&encode_args(&untuk_encoder(&st, &encoder), &encoder, res.len() as u64, 1, &tmp))?;
        for r in &res { enc.write(&r.2)?; }
        enc.finish()?;
        let all = t1.elapsed().as_secs_f64();
        let encode = if res.len() > 1 { (all - boot).max(all * 0.2) / (res.len() - 1) as f64 } else { all };
        let mut size = fs::metadata(&tmp).map(|m| m.len() as f64).unwrap_or(0.0) / res.len() as f64 * total as f64;
        let used: Vec<Worker> = pool.drain(..).collect();
        let _ = fs::remove_file(&tmp);
        // Faktor paralel terukur: waktu dinding dibagi jumlah waktu kerja semua worker.
        let busy: f64 = res.iter().map(|r| r.1).sum();
        let sum = used.iter().fold((0.0, 0.0, 0.0, 0u64), |a, w| (a.0 + w.timing.draw, a.1 + w.timing.grab, a.2 + w.timing.transfer, a.3 + w.timing.frames));
        let per = |v: f64| v / sum.3.max(1) as f64 * 1000.0;
        let stages = format!("per frame: gambar {:.0} ms, tangkap {:.0} ms, transfer {:.0} ms, encode {:.0} ms", per(sum.0), per(sum.1), per(sum.2), encode * 1000.0);
        let factor = if workers > 1 { (draw_wall / busy).clamp(1.0 / workers as f64, 1.0) } else { 1.0 };
        let mut samples: Vec<(u64, f64)> = res.iter().map(|r| (r.0, frame_cost(r.1 * st.subframes as f64 * factor, encode) + boot / (st.fps * 2.0))).collect();
        let mut used = used;
        // Tombol Estimasi: ulangi persis cara render (tangkap dan encode bersamaan, tiap worker satu potongan)
        // untuk mengoreksi model di atas, yang menjumlahkan keduanya.
        if count >= 30 && !sequential {
            let each = samples.iter().map(|x| x.1).sum::<f64>() / samples.len() as f64;
            let segment = (st.fps * 2.0).round() as u64;
            // Paling lama sekitar 20 detik uji.
            let burst = segment.min((20.0 / each.max(1e-4)) as u64).max(30).min(total / used.len() as u64);
            if burst >= 30 {
                let froms: Vec<u64> = (0..used.len() as u64).map(|i| start + (i * total + (total - burst * used.len() as u64) / 2) / used.len() as u64).collect();
                let parts: Vec<std::path::PathBuf> = (0..used.len()).map(|i| std::env::temp_dir().join(format!("sm-burst-{id}-{i}.{}", if codec == "ffv1" { "mkv" } else { ext }))).collect();
                let t0 = Instant::now();
                std::thread::scope(|sc| -> Result<(), String> {
                    let hs: Vec<_> = used.iter_mut().zip(froms.iter().zip(&parts)).map(|(w, (from, out))| { let (st, encoder) = (&st, &encoder); sc.spawn(move || pipe(w, st, encoder, *from, burst, out, stop)) }).collect();
                    for h in hs { h.join().map_err(|_| "worker berhenti mendadak")??; }
                    Ok(())
                })?;
                let measured = t0.elapsed().as_secs_f64();
                let modeled: f64 = froms.iter().flat_map(|from| *from..*from + burst).map(|f| cost_at(&samples, f)).sum::<f64>();
                check()?;
                let ratio = (measured / modeled.max(1e-6)).clamp(0.3, 2.0);
                samples.iter_mut().for_each(|x| x.1 *= ratio);
                let bytes: u64 = parts.iter().filter_map(|p| fs::metadata(p).ok()).map(|m| m.len()).sum();
                if bytes > 0 { size = bytes as f64 / (burst * used.len() as u64) as f64 * total as f64; }
                parts.iter().for_each(|p| { let _ = fs::remove_file(p); });
            }
        }
        // W-03, W-05: yang baru dipakai di tengah animasi ketahuan setelah frame sampel digambar.
        for w in used.iter_mut() { for r in w.info()?.risks { if !risks.contains(&r) { risks.push(r); } } }
        used.into_iter().for_each(Worker::release);
        let seconds: f64 = (start..start + total).map(|f| cost_at(&samples, f)).sum();
        let disk = if st.format == "gif" || st.format == "png-seq" { size * 2.0 } else { size * 2.2 };
        let mut warnings = vec![];
        if let Some(d) = info.duration.filter(|d| (d - st.duration).abs() > 0.001) { warnings.push(format!("Kode menetapkan durasi {d} dtk, isian {} dtk: loop bisa putus.", st.duration)); }
        if st.preset == "adobe" && size > 3.9e9 { warnings.push("Perkiraan ukuran melebihi 3,9 GB.".to_string()); }
        if sequential { warnings.push("Kode menyimpan keadaan antar frame: dirender berurutan dengan 1 worker.".into()); }
        if gpu_renderer.contains("SwiftShader") || gpu_renderer.contains("llvmpipe") || gpu_renderer == "tidak ada" { warnings.push("Worker menggambar tanpa GPU (CPU saja).".into()); }
        warnings.extend(risks);
        if seconds > 3600.0 && st.supersample { warnings.push("Matikan supersampling untuk draf yang jauh lebih cepat.".into()); }
        if seconds > 3600.0 && st.subframes > 1 { warnings.push("Matikan motion blur untuk menghemat waktu.".into()); }
        Ok(Plan { frames: total, seconds, low: seconds * 0.85, high: seconds * 1.25, bytes: size, disk, workers, encoder, sequential, warnings, samples, gpu_renderer, stages })
    })();
    local.drop_doc(&id);
    result
}

#[derive(Default)]
pub struct Control { pub pause: AtomicBool, pub cancel: AtomicBool,
    /// Dipanggil saat job masuk tahap "kalibrasi", "render", atau "gabung".
    pub on_stage: Option<Box<dyn Fn(&str) + Send + Sync>> }
impl Control {
    fn stop(&self) -> bool { self.pause.load(Ordering::SeqCst) || self.cancel.load(Ordering::SeqCst) }
    fn stage(&self, name: &str) { if let Some(f) = &self.on_stage { f(name) } }
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Progress { pub done: u64, pub total: u64, pub fps: f64, pub elapsed: f64, pub eta: f64, pub workers: u32,
    /// Keterangan untuk kartu job: encoder, cara gambar, dan peringatan dari kalibrasi.
    pub encoder: String, pub sequential: bool, pub warnings: Vec<String>,
    /// false selama sisa waktu masih perkiraan awal dari kalibrasi, belum dari laju render.
    pub measured: bool,
    /// Nama perangkat yang menggambar frame menurut browser.
    pub renderer: String }

pub struct Output { pub path: PathBuf, pub info: String, pub seconds: f64,
    /// Lama tiap tahap dalam detik.
    pub phases: Vec<(&'static str, f64)> }

#[derive(Serialize, Deserialize)]
struct Fixed { #[serde(default)] renderer: String, encoder: String, sequential: bool, workers: u32, stages: String, segment: u64, samples: Vec<(u64, f64)>,
    /// Potongan dibuat dengan encoder GPU.
    #[serde(default)] gpu: bool,
    #[serde(default)] warnings: Vec<String>,
    /// Perkiraan ruang disk seluruh render (potongan dan file akhir).
    #[serde(default)] disk: f64 }

/// Ruang kosong pada disk yang memuat `path`.
pub fn free_space(path: &Path) -> Option<u64> { volume(path).map(|v| v.1) }

/// Drive yang memuat `path`: titik pasang dan ruang kosongnya.
fn volume(path: &Path) -> Option<(PathBuf, u64)> {
    let full = std::fs::canonicalize(path).ok()?.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    sysinfo::Disks::new_with_refreshed_list().iter().filter(|d| full.starts_with(&*d.mount_point().to_string_lossy()))
        .max_by_key(|d| d.mount_point().as_os_str().len()).map(|d| (d.mount_point().to_path_buf(), d.available_space()))
}

/// F-03: cek folder kerja (potongan) dan folder hasil (file akhir); keduanya bisa beda drive.
/// `fake` adalah nama variabel uji untuk memalsukan ruang kosong.
fn check_disk(work: &Path, out_dir: &Path, segments: f64, output: f64, fake: &str) -> Result<(), String> {
    let pretend: Option<u64> = std::env::var(fake).ok().and_then(|v| v.parse().ok());
    let look = |p: &Path| volume(p).map(|(mount, free)| (mount, pretend.unwrap_or(free) as f64))
        .unwrap_or_else(|| (p.to_path_buf(), pretend.map_or(f64::MAX, |v| v as f64)));
    let (w, o) = (look(work), look(out_dir));
    let checks = if w.0 == o.0 { vec![("folder hasil", out_dir, segments + output, o.1)] }
        else { vec![("folder kerja", work, segments, w.1), ("folder hasil", out_dir, output, o.1)] };
    for (label, path, need, free) in checks {
        if let Some(message) = disk_error(need, free) { return Err(format!("{message} ({label}: {})", path.display())); }
    }
    Ok(())
}

/// Batas nama file CSV Adobe Stock, sudah termasuk ekstensi.
pub const NAME_LIMIT: usize = 30;

pub fn safe_name(name: &str) -> String {
    let safe: String = name.chars().filter(|c| c.is_alphanumeric() || " _.-".contains(*c)).collect();
    let safe = safe.trim().trim_matches('.').trim();
    if safe.is_empty() { "video".into() } else { safe.to_string() }
}

/// Potong per kata sampai paling banyak `max` karakter.
pub fn short_name(name: &str, max: usize) -> String {
    let safe = safe_name(name);
    if safe.chars().count() <= max { return safe; }
    let cut: String = safe.chars().take(max + 1).collect();
    let word = cut.rfind([' ', '_', '-']).filter(|i| cut[..*i].chars().count() >= max / 2);
    let short = match word { Some(i) => cut[..i].to_string(), None => safe.chars().take(max).collect() };
    short.trim_end_matches([' ', '_', '-', '.']).to_string()
}

/// Nama hasil yang belum dipakai. `limit` > 0 membatasi panjang nama file.
pub fn unique(dir: &Path, name: &str, ext: &str, limit: usize) -> PathBuf {
    let file = |i: u32| {
        let tail = if i == 1 { String::new() } else { format!(" {i}") };
        let base = if limit > 0 { short_name(name, limit.saturating_sub(ext.len() + 1 + tail.len())) } else { safe_name(name) };
        if ext == "png" { dir.join(format!("{base}{tail} frames")) } else { dir.join(format!("{base}{tail}.{ext}")) }
    };
    (1..).map(file).find(|p| !p.exists()).unwrap()
}

/// Jalankan `f` sampai 1 + `retries` kali. Berhenti begitu berhasil.
pub fn with_retry<T>(retries: u32, mut f: impl FnMut(u32) -> Result<T, String>) -> Result<T, String> {
    let mut n = 0;
    loop {
        match f(n) { Ok(v) => return Ok(v), Err(_) if n < retries => n += 1, Err(e) => return Err(e) }
    }
}

pub const GPU_FALLBACK: &str = "Encoder GPU gagal, dilanjutkan dengan CPU";
/// F-02: GPU gagal setelah sebagian potongan jadi. Tidak pindah ke CPU tanpa persetujuan.
pub const GPU_STOPPED: &str = "Encoder GPU gagal di tengah render";

/// Folder kerja ini berisi potongan dari encoder GPU.
fn made_by_gpu(work: &Path) -> bool {
    fs::read_to_string(work.join("plan.json")).ok().and_then(|t| serde_json::from_str::<Fixed>(&t).ok()).is_some_and(|f| f.gpu || hardware(&f.encoder))
}

/// Tangkap `n` frame dan encode bersamaan, seperti satu potongan render.
fn pipe(w: &mut Worker, st: &Settings, encoder: &str, from: u64, n: u64, out: &Path, stop: &(dyn Fn() -> bool + Sync)) -> Result<(), String> {
    let mut enc = Encoder::start(&encode_args(&untuk_encoder(st, encoder), encoder, n, st.subframes, out))?;
    let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(3);
    std::thread::scope(|sc| {
        let writer = sc.spawn(move || -> Result<(), String> { for img in rx { enc.write(&img)?; } enc.finish() });
        let captured = (|| -> Result<(), String> {
            for f in from..from + n {
                if stop() { break; }
                for k in 0..st.subframes { if tx.send(w.frame(time_of(st, f, k))?).is_err() { return Ok(()); } }
            }
            // W-03: laporan blokir dari frame terakhir masih antre saat frame itu selesai ditangkap.
            if !stop() { w.info()?; }
            Ok(())
        })();
        drop(tx);
        let written = writer.join().map_err(|_| "penulis frame berhenti mendadak".to_string())?;
        captured.and(written)
    })
}

/// Ulangi seluruh render dengan CPU. Potongan lama dibuang agar parameternya seragam.
fn on_cpu(local: &Local, st: &Settings, work: &Path, ctl: &Arc<Control>, progress: &(dyn Fn(Progress) + Sync), sebab: &str) -> Result<Option<Output>, String> {
    if !cfg!(feature = "app") { GAMBAR_TETAP_GPU.store(true, Ordering::SeqCst); }
    let sebab: String = sebab.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
    let _ = fs::remove_dir_all(work);
    let mut cpu = st.clone();
    cpu.gpu = false;
    render(local, &cpu, work, ctl, progress, None).map(|o| o.map(|mut o| { o.info = format!("{GPU_FALLBACK} ({sebab}) · {}", o.info); o }))
}

/// Render per potongan. Potongan yang sudah jadi dilewati, sehingga job bisa dilanjutkan setelah jeda atau crash.
pub fn render(local: &Local, raw: &Settings, work: &Path, ctl: &Arc<Control>, progress: &(dyn Fn(Progress) + Sync), cached: Option<Plan>) -> Result<Option<Output>, String> {
    let entered = Instant::now();
    let st = normalize(raw)?;
    // Pengguna memilih CPU setelah GPU gagal: potongan GPU disimpan sampai hasil CPU lolos pemeriksaan.
    if !st.gpu && made_by_gpu(work) {
        let out = render(local, raw, &work.join("cpu"), ctl, progress, cached)?;
        if out.is_some() { let _ = fs::remove_dir_all(work); }
        return Ok(out.map(|mut o| { o.info = format!("{GPU_FALLBACK} · {}", o.info); o }));
    }
    // Hanya untuk pengujian: anggap encodernya GPU, lalu gagalkan mulai frame tertentu.
    let gpu_fail_at: Option<u64> = std::env::var("SM_GPU_FAIL_AT").ok().and_then(|v| v.parse().ok()).filter(|_| st.gpu);
    let (start, total) = frame_range(&st);
    let (codec, ext) = format_of(&st.format)?;
    let seg_ext = if codec == "ffv1" { "mkv" } else { ext };
    fs::create_dir_all(work).map_err(|e| e.to_string())?;
    fs::create_dir_all(&st.out_dir).map_err(|e| format!("Folder hasil: {e}"))?;
    let fixed_file = work.join("plan.json");
    let fixed: Fixed = match fs::read_to_string(&fixed_file).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        Some(f) => f,
        None => {
            ctl.stage("kalibrasi");
            let p = match cached { Some(p) => p, None => match calibrate(local, &st, if !cfg!(feature = "app") && st.workers == 1 { 2 } else { 12 }, &|| ctl.stop()) {
                Ok(p) => p,
                Err(_) if ctl.stop() => return Ok(None),
                Err(e) if st.gpu && e.starts_with("FFmpeg") => return on_cpu(local, &st, work, ctl, progress, &e),
                Err(e) => return Err(e),
            } };
            if ctl.stop() { return Ok(None); }
            let f = Fixed { renderer: p.gpu_renderer.clone(), disk: p.disk, gpu: hardware(&p.encoder) || gpu_fail_at.is_some(), encoder: p.encoder, warnings: p.warnings, sequential: p.sequential, workers: p.workers, stages: format!("{} · GPU gambar: {}", p.stages, p.gpu_renderer), segment: (st.fps * 2.0).round().max(1.0) as u64, samples: p.samples };
            fs::write(&fixed_file, serde_json::to_string(&f).unwrap()).map_err(|e| e.to_string())?;
            f
        }
    };
    // Hanya untuk pengujian: pura-pura encoder GPU rusak.
    let fixed = if st.gpu && std::env::var("SM_FAKE_GPU").is_ok() { Fixed { encoder: "h264_palsu_nvenc".into(), ..fixed } } else { fixed };
    let count = total.div_ceil(fixed.segment);
    let seg_path = |i: u64| work.join(format!("seg{i:05}.{seg_ext}"));
    let seg_frames = |i: u64| fixed.segment.min(total - i * fixed.segment);
    let pending: VecDeque<u64> = (0..count).filter(|i| !seg_path(*i).exists()).collect();
    let done_before: u64 = (0..count).filter(|i| seg_path(*i).exists()).map(seg_frames).sum();
    let segment_bytes = || (0..count).filter_map(|i| fs::metadata(seg_path(i)).ok()).map(|m| m.len()).sum::<u64>() as f64;
    // Saat mulai dan saat Lanjut: perkiraan dari rencana, atau dari potongan yang sudah jadi bila lebih besar.
    let disk = fixed.disk.max(if done_before > 0 { segment_bytes() / done_before as f64 * total as f64 * 2.2 } else { 0.0 });
    check_disk(work, Path::new(&st.out_dir), disk * 0.5 * (total - done_before) as f64 / total.max(1) as f64, disk * 0.5, "SM_FREE_BYTES")?;
    let workers = if fixed.sequential { 1 } else { fixed.workers.min(pending.len().max(1) as u32).max(1) };
    let planned = |i: u64| -> f64 { (0..seg_frames(i)).map(|k| cost_at(&fixed.samples, start + i * fixed.segment + k)).sum() };
    let remaining_cost = Mutex::new(pending.iter().map(|i| planned(*i)).sum::<f64>());
    let planned_all = *remaining_cost.lock().unwrap();
    let finished = AtomicU64::new(0);
    // Biaya rencana potongan yang sudah tuntas, dan tanda pada putaran terakhir (lihat `eta`).
    let done_cost = Mutex::new(0.0f64);
    let mark = Mutex::new(None::<(f64, f64)>);
    let queue = Mutex::new(pending);
    let done = AtomicU64::new(done_before);
    let failed = AtomicBool::new(false);
    let began = Instant::now();
    let id = local.add(&st.code, &st.project_dir);
    let sp = spec(local, &id, &st);
    let retried = AtomicU64::new(0);
    let raw_ok = nv12_allowed(&st, &fixed.encoder);
    let raw_off: Mutex<Option<String>> = Mutex::new(None); // sebab kembali ke JPEG
    let raw_used = AtomicBool::new(false);
    let real = Mutex::new((0.0f64, 0.0, 0.0, 0u64)); // waktu nyata: gambar, tangkap, transfer, frame
    let report = |done: u64, fps: f64, elapsed: f64, remaining: f64, measured: bool| Progress { done, total, fps, elapsed, eta: left_over(remaining, done, total), workers, encoder: fixed.encoder.clone(), sequential: fixed.sequential, warnings: fixed.warnings.clone(),
        measured, renderer: fixed.renderer.clone() };
    let run = || -> Result<(), String> {
        let mut worker: Option<(Worker, u64)> = None; // worker dan frame yang sudah dilangkahinya
        loop {
            if ctl.stop() || failed.load(Ordering::SeqCst) { return Ok(()); }
            let Some(i) = queue.lock().unwrap().pop_front() else { if let Some((w, _)) = worker.take() { w.release(); } return Ok(()) };
            let (from, n) = (start + i * fixed.segment, seg_frames(i));
            let part = work.join(format!("part{i:05}.{seg_ext}"));
            with_retry(2, |attempt| {
                if attempt > 0 { worker = None; retried.fetch_add(1, Ordering::SeqCst); std::thread::sleep(std::time::Duration::from_millis(500)); }
                let mut counted = 0u64;
                let result = (|| -> Result<(), String> {
                    if worker.is_none() { let mut w = Worker::open(&sp, st.fast, gambar_cpu(&st))?; w.info()?; worker = Some((w, 0)); }
                    let (w, at) = worker.as_mut().unwrap();
                    w.timing = Default::default();
                    if fixed.sequential { while *at < from { for k in 0..st.subframes { w.seek(time_of(&st, *at, k))?; } *at += 1; } }
                    let raw = raw_ok && raw_off.lock().unwrap().is_none() && {
                        let siap = w.nv12_ready()?;
                        if !siap { *raw_off.lock().unwrap() = Some("kode tidak memakai satu canvas penuh atau WebGL2 tidak ada".into()); }
                        siap
                    };
                    let es = untuk_encoder(&st, &fixed.encoder);
                    let args = if raw { encode_args_nv12(&es, &fixed.encoder, n, &part) } else { encode_args(&es, &fixed.encoder, n, st.subframes, &part) };
                    let mut enc = Encoder::start(&args)?;
                    let size = st.width as usize * st.height as usize * 3 / 2;
                    // Antrean pendek antara penangkap dan encoder: keduanya bekerja bersamaan, memori tetap terbatas.
                    let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(3);
                    let (enc, stopped) = std::thread::scope(|sc| {
                        let writer = sc.spawn(move || -> Result<(Encoder, u64), String> {
                            let mut masuk = 0;
                            for img in rx {
                                if raw && img.len() != size { return Err(format!("NV12: ukuran frame {} byte, seharusnya {size}", img.len())); }
                                enc.write(&img)?;
                                masuk += 1;
                            }
                            Ok((enc, masuk))
                        });
                        let jalur = raw.then(|| local.add_frames(tx.clone()));
                        let captured = (|| -> Result<bool, String> {
                            for f in from..from + n {
                                if ctl.stop() || failed.load(Ordering::SeqCst) { return Ok(true); }
                                if attempt < fail_times() && i == fail_segment() && f > from { return Err("Kegagalan buatan untuk pengujian".into()); }
                                if gpu_fail_at.is_some_and(|n| f >= n) { return Err("FFmpeg gagal: kegagalan GPU buatan".into()); }
                                if let Some((_, alamat)) = &jalur { w.nv12(time_of(&st, f, 0), alamat)?; }
                                else { for k in 0..st.subframes { if tx.send(w.frame(time_of(&st, f, k))?).is_err() { return Ok(false); } } }
                                *at = f + 1;
                                counted += 1;
                                let d = done.fetch_add(1, Ordering::SeqCst) + 1;
                                let c = cost_at(&fixed.samples, f);
                                let left = { let mut r = remaining_cost.lock().unwrap(); *r = (*r - c).max(0.0); *r };
                                let elapsed = began.elapsed().as_secs_f64();
                                let new = d.saturating_sub(done_before);
                                let last = *mark.lock().unwrap();
                                let (remaining, measured) = (eta(last, planned_all, left, elapsed), last.is_some());
                                progress(report(d, new as f64 / elapsed.max(0.001), elapsed, remaining, measured));
                            }
                            if raw { w.nv12_done()?; }
                            Ok(false)
                        })();
                        if let Some((id, _)) = &jalur { local.drop_frames(id); }
                        drop(tx);
                        let written = writer.join().map_err(|_| "penulis frame berhenti mendadak".to_string())?;
                        let ((enc, masuk), stopped) = (written?, captured?);
                        if raw && !stopped && masuk != n { return Err(format!("NV12: hanya {masuk} dari {n} frame sampai")); }
                        Ok::<_, String>((enc, stopped))
                    })?;
                    if stopped { drop(enc); let _ = fs::remove_file(&part); return Ok(()); }
                    enc.finish()?;
                    if raw { raw_used.store(true, Ordering::SeqCst); }
                    { let (t, mut a) = (w.timing, real.lock().unwrap()); *a = (a.0 + t.draw, a.1 + t.grab, a.2 + t.transfer, a.3 + t.frames); }
                    fs::rename(&part, seg_path(i)).map_err(|e| e.to_string())?;
                    let round = finished.fetch_add(1, Ordering::SeqCst) + 1;
                    let cost = { let mut c = done_cost.lock().unwrap(); *c += planned(i); *c };
                    if round % workers as u64 == 0 { *mark.lock().unwrap() = Some((began.elapsed().as_secs_f64(), cost)); }
                    Ok(())
                })();
                if result.is_err() { done.fetch_sub(counted, Ordering::SeqCst); let _ = fs::remove_file(&part); }
                // Percobaan berikutnya memakai JPEG bila jalur NV12 yang gagal.
                if let Err(e) = &result { if raw_ok && e.starts_with("NV12") { raw_off.lock().unwrap().get_or_insert_with(|| e.clone()); } }
                result
            }).map_err(|e| if e.starts_with("FFmpeg") { e } else { format!("Potongan {} dari {count} gagal setelah 3 percobaan: {e}", i + 1) })?;
        }
    };
    ctl.stage("render");
    // Laporan pertama sebelum frame pertama: peringatan dan perkiraan awal langsung tampil.
    progress(report(done_before, 0.0, 0.0, planned_all, false));
    let prepared = entered.elapsed().as_secs_f64();
    let outcome: Result<(), String> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..workers).map(|_| sc.spawn(|| run().inspect_err(|_| failed.store(true, Ordering::SeqCst)))).collect();
        let mut result = Ok(());
        for h in hs { let r = h.join().unwrap_or_else(|_| Err("worker berhenti mendadak".into())); if result.is_ok() { result = r; } }
        result
    });
    local.drop_doc(&id);
    if let Err(e) = outcome {
        let saved = (0..count).filter(|i| seg_path(*i).exists()).count();
        if st.gpu && e.starts_with("FFmpeg") && (fixed.gpu || hardware(&fixed.encoder)) {
            // Belum ada potongan jadi: pindah ke CPU tidak menghilangkan apa pun.
            if saved == 0 { return on_cpu(local, &st, work, ctl, progress, &e); }
            // Potongan GPU dan CPU tidak boleh digabung, jadi pindah ke CPU berarti mulai dari awal: minta persetujuan.
            return Err(format!("{GPU_STOPPED}: {saved} dari {count} potongan sudah disimpan. Pilih coba GPU lagi, pakai CPU, atau batal.\n{e}"));
        }
        return Err(format!("{e}\n{saved} dari {count} potongan sudah disimpan; Coba lagi melanjutkan dari situ."));
    }
    if (0..count).any(|i| !seg_path(i).exists()) { return Ok(None); }

    // Sebelum Gabung: ukuran potongan sudah pasti. Potongan tetap disimpan bila ruang kurang.
    check_disk(work, Path::new(&st.out_dir), 0.0, segment_bytes() * if st.format == "png-seq" { 2.0 } else { 1.05 }, "SM_FREE_JOIN")?;
    ctl.stage("gabung");
    let rendered = entered.elapsed().as_secs_f64();
    let list = work.join("list.txt");
    fs::write(&list, (0..count).map(|i| format!("file '{}'\n", seg_path(i).file_name().unwrap().to_string_lossy())).collect::<String>()).map_err(|e| e.to_string())?;
    let out = unique(Path::new(&st.out_dir), &st.name, ext, if st.preset == "adobe" { NAME_LIMIT } else { 0 });
    let cancel = || ctl.cancel.load(Ordering::SeqCst);
    let joining = || -> Result<(), String> {
    match st.format.as_str() {
        "gif" => ffmpeg::concat(&list, &out, &cancel, &["-vf", "fps=20,scale='min(960,iw)':-2:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse", "-loop", "0"])?,
        "png-seq" => { fs::create_dir_all(&out).map_err(|e| e.to_string())?; ffmpeg::concat(&list, &out.join("frame%05d.png"), &cancel, &[])? }
        "jpg-thumb" => ffmpeg::concat(&list, &out, &cancel, &["-frames:v", "1", "-q:v", "2"])?,
        _ => {
            let skala = encoder_fps(&st, &fixed.encoder) / st.fps;
            ffmpeg::concat_scaled(&list, &out, &cancel, if ext == "webm" { &["-c", "copy"] } else { &["-c", "copy", "-movflags", "+faststart"] }, skala)?
        }
    }
    Ok(())
    };
    let joined_ok = joining();
    if cancel() { if out.is_dir() { let _ = fs::remove_dir_all(&out); } else { let _ = fs::remove_file(&out); } return Ok(None); }
    joined_ok?;
    let joined = entered.elapsed().as_secs_f64();
    let mut notes = vec![format!("{}x{}, {} frame", st.width, st.height, total)];
    if !["gif", "png-seq", "jpg-thumb"].contains(&st.format.as_str()) {
        let probe = ffmpeg::run("ffprobe", &{ let mut a = s(&["-v", "error", "-select_streams", "v:0", "-count_packets", "-show_entries", "stream=codec_name,width,height,r_frame_rate,nb_read_packets", "-of", "json"]); a.push(out.to_string_lossy().into_owned()); a })?;
        let v: serde_json::Value = serde_json::from_str(&probe).map_err(|e| e.to_string())?;
        let p = &v["streams"][0];
        if p["nb_read_packets"].as_str().and_then(|x| x.parse::<u64>().ok()) != Some(total) || p["width"] != st.width || p["height"] != st.height { return Err(format!("Verifikasi gagal: {p}")); }
        notes.push(format!("{}, {} FPS", p["codec_name"].as_str().unwrap_or("?"), p["r_frame_rate"].as_str().unwrap_or("?")));
    }
    notes.push(fixed.encoder.clone());
    let again = retried.load(Ordering::SeqCst);
    if again > 0 { notes.push(format!("{again} percobaan ulang")); }
    notes.push(fixed.stages.clone());
    // "per frame" di atas berasal dari kalibrasi (jalur JPEG); ini angka dari render sebenarnya.
    let (draw, grab, send, frames) = *real.lock().unwrap();
    if frames > 0 { let ms = |x: f64| x * 1000.0 / frames as f64; notes.push(format!("render nyata: gambar {:.0} ms, tangkap {:.0} ms, transfer {:.0} ms", ms(draw), ms(grab), ms(send))); }
    if let Some(e) = raw_off.lock().unwrap().as_ref() { notes.push(format!("NV12 gagal, memakai JPEG ({e})")); }
    else if raw_used.load(Ordering::SeqCst) { notes.push("NV12 dari GPU".into()); }
    notes.extend(fixed.warnings.iter().filter(|w| w.contains("berurutan") || w.contains("tanpa GPU") || w.contains("tidak bisa dikendalikan")).cloned());
    if st.preset == "adobe" && fs::metadata(&out).map(|m| m.len() as f64 > 3.9e9).unwrap_or(false) { notes.push("PERINGATAN: di atas 3,9 GB".into()); }
    if st.ai_code { notes.push("Centang label AI saat mengunggah".into()); }
    let _ = fs::remove_dir_all(work);
    let done_at = entered.elapsed().as_secs_f64();
    let phases = vec![("siapkan", prepared), ("frame", rendered - prepared), ("gabung", joined - rendered), ("verifikasi", done_at - joined)];
    notes.push(phases.iter().map(|(n, s)| format!("{n} {s:.1} dtk")).collect::<Vec<_>>().join(", "));
    Ok(Some(Output { path: out, info: notes.join(" · "), seconds: began.elapsed().as_secs_f64(), phases }))
}

/// Jumlah kegagalan buatan (variabel lingkungan) untuk menguji percobaan ulang.
fn fail_segment() -> u64 { std::env::var("SM_FAIL_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(0) }
fn fail_times() -> u32 { std::env::var("SM_FAIL_SEGMENT").ok().and_then(|v| v.parse().ok()).unwrap_or(0) }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Point { pub second: f64, pub ms: f64 }

/// Profil adegan: waktu gambar satu frame di tiap detik (paling banyak 120 titik).
pub fn profile(local: &Local, raw: &Settings) -> Result<Vec<Point>, String> {
    let st = normalize(raw)?;
    let id = local.add(&st.code, &st.project_dir);
    let result = (|| {
        let mut w = Worker::open(&spec(local, &id, &st), st.fast, !st.gpu)?;
        let info = w.info()?;
        let step = (st.duration / 120.0).max(1.0);
        let n = (st.duration / step).ceil() as u64;
        let mut at = 0u64;
        let mut out = vec![];
        w.frame(0.0)?;
        for i in 0..n {
            let second = ((i as f64 + 0.5) * step).min(st.duration);
            let f = (second * st.fps) as u64;
            if !info.contract && info.scripted { while at < f { w.seek(at as f64 / st.fps)?; at += 1; } }
            let t0 = Instant::now();
            w.frame(f as f64 / st.fps)?;
            out.push(Point { second: i as f64 * step, ms: t0.elapsed().as_secs_f64() * 1000.0 });
        }
        Ok(out)
    })();
    local.drop_doc(&id);
    result
}

#[derive(Serialize)]
pub struct Loop { pub changed: f64 }

/// Bandingkan frame di t = 0 dan t = durasi pada ukuran kecil.
pub fn loop_check(local: &Local, raw: &Settings) -> Result<Loop, String> {
    let mut st = normalize(raw)?;
    let k = 360.0 / st.width.min(st.height) as f64;
    st.width = ((st.width as f64 * k / 2.0).round() * 2.0) as u32; st.height = ((st.height as f64 * k / 2.0).round() * 2.0) as u32;
    st.supersample = false; st.alpha = false;
    let id = local.add(&st.code, &st.project_dir);
    let result = (|| {
        let mut w = Worker::open(&spec(local, &id, &st), false, !st.gpu)?;
        let contract = w.info()?.contract;
        let a = w.frame(0.0)?;
        if !contract { for f in 1..(st.duration * st.fps) as u64 { w.seek(f as f64 / st.fps)?; } }
        let b = w.frame(st.duration)?;
        let rgb = |img: &[u8]| -> Result<Vec<u8>, String> {
            let tmp = std::env::temp_dir().join(format!("sm-loop-{id}.png"));
            fs::write(&tmp, img).map_err(|e| e.to_string())?;
            let raw = tmp.with_extension("rgb");
            let mut args = s(&["-y", "-v", "error", "-i"]); args.push(tmp.to_string_lossy().into_owned());
            args.extend(s(&["-f", "rawvideo", "-pix_fmt", "rgb24"])); args.push(raw.to_string_lossy().into_owned());
            ffmpeg::run("ffmpeg", &args)?;
            let data = fs::read(&raw).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(tmp); let _ = fs::remove_file(raw);
            Ok(data)
        };
        let (x, y) = (rgb(&a)?, rgb(&b)?);
        let changed = x.chunks(3).zip(y.chunks(3)).filter(|(p, q)| p.iter().zip(q.iter()).map(|(m, n)| m.abs_diff(*n) as u32).sum::<u32>() > 24).count();
        Ok(Loop { changed: changed as f64 / (x.len() / 3).max(1) as f64 * 100.0 })
    })();
    local.drop_doc(&id);
    result
}

#[cfg(test)]
mod tests {
    #[test] fn nv12_tanpa_filter_dan_bertanda_bt709() {
        let st = super::Settings { width: 3840, height: 2160, fps: 60.0, ..Default::default() };
        let a = super::encode_args_nv12(&st, "h264_nvenc", 600, std::path::Path::new("x.mp4")).join(" ");
        assert!(a.contains("-f rawvideo -pix_fmt nv12 -s 3840x2160 -framerate 60") && !a.contains("-vf") && !a.contains("image2pipe"), "{a}");
        assert!(a.contains("-pix_fmt nv12 -b:v") && a.contains("-color_range tv -frames:v 600"), "{a}");
    }
    use super::*;

    #[test]
    fn f03_ganti_folder_hasil_tidak_membuang_potongan() {
        let a = Settings::default();
        assert_eq!(plan_key(&a), plan_key(&Settings { out_dir: "lain".into(), ..a.clone() }));
        assert_ne!(plan_key(&a), plan_key(&Settings { duration: a.duration + 1.0, ..a.clone() }));
    }

    #[test]
    fn k02_video_pendek_memakai_rencana_sebelum_potongan_pertama_selesai() {
        // Angka kasus nyata: rencana 13 dtk, 10% frame sudah ditangkap setelah 1,5 dtk.
        let early = 1.5 + eta(None, 13.0, 11.7, 1.5);
        assert!((early - 13.0).abs() / 13.0 <= 0.15, "{early}");
        // Rencana yang terlalu optimistis tidak boleh memberi sisa waktu nol.
        assert!(eta(None, 5.0, 4.0, 9.0) >= 2.0);
        // Setelah terukur: mesin dua kali lebih lambat dari rencana, sisa ikut dua kali.
        assert!((eta(Some((14.0, 7.0)), 13.0, 6.0, 14.0) - 10.9).abs() < 0.1);
    }
    #[test]
    fn r2_sisa_waktu_tidak_nol_sebelum_selesai() {
        assert_eq!(left_over(0.0, 79, 80), 1.0);
        assert_eq!(left_over(-4.0, 1, 80), 1.0);
        assert_eq!(left_over(30.0, 1, 80), 30.0);
        assert_eq!(left_over(5.0, 80, 80), 0.0);
    }
    fn st(w: u32, h: u32, ss: bool) -> Settings { Settings { width: w, height: h, supersample: ss, format: "mp4-h265".into(), ..Default::default() } }
    #[test] fn pesan_disk_kurang() {
        assert_eq!(disk_error(1e9, 2e9), None);
        let m = disk_error(3.5e9, 1.2e9).unwrap();
        assert!(m.starts_with("Ruang disk kurang") && m.contains("3.5 GB") && m.contains("1.2 GB"), "{m}");
    }
    #[test]
    fn f01_sampel_berderet_di_seluruh_durasi() {
        assert_eq!(sample_frames(0, 600, 12), [150, 151, 152, 153, 154, 155, 450, 451, 452, 453, 454, 455]);
        assert!(sample_frames(100, 8, 8).iter().all(|f| (100..108).contains(f)));
        assert_eq!(sample_frames(0, 1, 1), [0]);
    }
    #[test]
    fn f01_tangkap_dan_encode_tumpang_tindih() {
        assert!((frame_cost(0.3, 0.12) - 0.34).abs() < 1e-9);
        assert_eq!(frame_cost(0.12, 0.3), frame_cost(0.3, 0.12));
    }
    #[test]
    fn f01_koreksi_hanya_dari_potongan_tuntas() {
        // Potongan pertama (rencana 2 dtk) tuntas pada detik ke-3: rasio 1,5 diredam menjadi 1,4.
        assert!((eta(Some((3.0, 2.0)), 10.0, 8.0, 3.0) - 11.0).abs() < 1e-9);
        // Makin banyak potongan tuntas, koreksi makin mendekati laju nyata (mesin 2 kali lebih lambat).
        assert!((eta(Some((16.0, 8.0)), 10.0, 2.0, 16.0) - 3.4).abs() < 0.1);
        // Di tengah potongan berikutnya sisa hanya turun mengikuti waktu, tidak melonjak
        // karena frame yang baru ditampung encoder.
        assert!((eta(Some((3.0, 2.0)), 10.0, 6.0, 4.0) - 10.0).abs() < 1e-9);
        // Potongan terakhir lebih lama dari rencana: tidak pernah nol selama masih ada frame.
        assert!(eta(Some((3.0, 2.0)), 10.0, 2.0, 16.0) >= 1.0);
    }
    #[test] fn supersampling_8k_ditolak() { assert!(normalize(&st(7680, 4320, true)).is_err()); assert!(normalize(&st(3840, 2160, true)).is_ok()); assert!(normalize(&st(7680, 4320, false)).is_ok()); }
    #[test] fn rasio_fps_ntsc() { assert_eq!(rate(29.97), "30000/1001"); assert_eq!(rate_sub(59.94, 2), "120000/1001"); }
    #[test] fn nama_hasil_tidak_menimpa() { let d = std::env::temp_dir().join(format!("sm-u-{}", std::process::id())); fs::create_dir_all(&d).unwrap(); fs::write(d.join("a.mp4"), "").unwrap(); assert!(unique(&d, "a", "mp4", 0).ends_with("a 2.mp4")); fs::remove_dir_all(d).unwrap(); }
    #[test] fn nama_pendek_maksimal_30_karakter() {
        let d = std::env::temp_dir().join("sm-short");
        let p = unique(&d, "Happy New Year 2027 Countdown Fireworks Celebration", "mp4", NAME_LIMIT);
        let f = p.file_name().unwrap().to_string_lossy().into_owned();
        assert!(f.chars().count() <= 30, "{f}");
        assert_eq!(f, "Happy New Year 2027.mp4");
        assert!(short_name(&"x".repeat(60), 26).len() == 26);
    }
    #[test] fn potongan_dicoba_ulang_dua_kali() {
        let mut n = 0;
        assert_eq!(with_retry(2, |a| { n += 1; if a < 2 { Err("x".into()) } else { Ok(a) } }), Ok(2));
        let mut m = 0;
        assert!(with_retry::<()>(2, |_| { m += 1; Err("x".into()) }).is_err());
        assert_eq!((n, m), (3, 3));
    }
}

#![cfg_attr(all(not(debug_assertions), feature = "app"), windows_subsystem = "windows")]
// Mesin tanpa aplikasi tidak memakai sebagian fungsi.
#![cfg_attr(not(feature = "app"), allow(dead_code))]
#[cfg(feature = "app")]
mod app;
mod browser;
#[cfg(feature = "app")]
mod db;
mod engine;
mod ffmpeg;
mod backend;
mod monitor;
mod pdh;
mod server;
#[cfg(feature = "app")]
mod studio;
#[cfg(feature = "app")]
mod v5;
mod check;
mod baseline;
mod uji;
mod quality;
#[cfg(feature = "app")]
mod win;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|a| a == "cli").unwrap_or(false) { std::process::exit(cli(&args[1..])); }
    #[cfg(feature = "app")]
    app::run();
    #[cfg(not(feature = "app"))]
    {
        eprintln!("Ini mesin render tanpa tampilan. Pakai: stockmotion cli animasi.html --res 1920x1080 --fps 30 --durasi 10");
        std::process::exit(2);
    }
}

/// Satu objek JSON per baris untuk program lain (--json). "tipe": mulai, progres, peringatan, selesai, dijeda, galat.
fn emit(line: serde_json::Value) { println!("{line}"); }

/// Galat dari isi kode akan berulang; galat lain (browser, encoder, disk) layak dicoba ulang.
fn retryable(message: &str) -> bool { !message.starts_with("Kode ") }

/// P-09: render adegan tetap, catat waktunya, dan gagal bila lebih lambat 20% dari acuan.
fn measure(a: &[String]) -> Result<(), String> {
    let file = a.get(1).cloned().unwrap_or_else(|| "performa-acuan.json".into());
    let code = "<canvas id=\"c\"></canvas><script>let x,W,H,c=document.getElementById('c');window.motion={duration:5,setup(w,h){W=c.width=w;H=c.height=h;x=c.getContext('2d')},renderFrame(t){x.fillStyle='#0b1020';x.fillRect(0,0,W,H);for(let i=0;i<300;i++){const a=t/5*Math.PI*2+i;x.fillStyle='hsl('+i+',80%,60%)';x.beginPath();x.arc(W/2+Math.cos(a)*W*.4*(i/300),H/2+Math.sin(a*2+i)*H*.4,H*.01,0,7);x.fill()}}};</script>";
    let tmp = std::env::temp_dir().join(format!("sm-loop-ukur-{}", std::process::id()));
    let st = engine::Settings { code: code.into(), name: "ukur".into(), out_dir: tmp.join("hasil").to_string_lossy().into(), gpu: false, duration: 5.0, workers: 1, ..Default::default() };
    let local = server::Local::start()?;
    let mut times = vec![];
    for _ in 0..3 {
        let start = std::time::Instant::now();
        engine::render(&local, &st, &tmp.join("kerja"), &Default::default(), &|_| {}, None)?.ok_or("render tidak selesai")?;
        times.push(start.elapsed().as_secs_f64());
        browser::drain();
    }
    let _ = std::fs::remove_dir_all(&tmp);
    times.sort_by(f64::total_cmp);
    let now = times[1];
    let base = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["detik"].as_f64());
    match base {
        None => { std::fs::write(&file, serde_json::json!({ "detik": now, "versi": env!("CARGO_PKG_VERSION") }).to_string()).map_err(|e| e.to_string())?; println!("Acuan disimpan di {file}: {now:.2} dtk"); Ok(()) }
        Some(b) if now > b * 1.2 => Err(format!("LEBIH LAMBAT: {now:.2} dtk, acuan {b:.2} dtk")),
        Some(b) => { println!("Lulus: {now:.2} dtk, acuan {b:.2} dtk ({:+.0}%)", (now / b - 1.0) * 100.0); Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    /// R-01/R-02: satu versi di konfigurasi, judul jendela, judul halaman, dan catatan.
    #[test]
    fn versi_sama_di_semua_tempat() {
        let v = env!("CARGO_PKG_VERSION");
        let title = format!("StockMotion Studio {v}");
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["version"], v);
        assert_eq!(conf["app"]["windows"][0]["title"], title.as_str());
        assert!(include_str!("../../ui/index.html").contains(&format!("<title>{title}</title>")));
        assert!(include_str!("../../BACA-DULU.md").starts_with(&format!("# {title}")));
        assert!(include_str!("../../CHANGELOG.md").contains(&format!("\n## {v}")));
    }
}

fn cli(a: &[String]) -> i32 {
    if a.first().is_some_and(|x| x == "--ukur") { let r = measure(a); browser::drain(); return match r { Ok(()) => 0, Err(e) => { eprintln!("{e}"); 1 } }; }
    if a.first().is_some_and(|x| x == "--baseline") { let r = baseline::run(&a[1..]); browser::drain(); return match r { Ok(()) => 0, Err(e) => { eprintln!("{e}"); 1 } }; }
    if a.first().is_some_and(|x| x == "--uji-laptop") { let r = uji::run(&a[1..]); browser::drain(); return match r { Ok(true) => 0, Ok(false) => 1, Err(e) => { eprintln!("{e}"); 2 } }; }
    // S-01 untuk satu file yang sudah jadi: cli --cek video.mp4
    if a.first().is_some_and(|x| x == "--cek") {
        let file = std::path::PathBuf::from(a.get(1).cloned().unwrap_or_default());
        return match check::probe(&file).and_then(|f| Ok((quality::analyze(&file)?, f))) {
            Ok((q, f)) => { let v = check::judge(&f, &q); for i in &v.items { println!("{:<11} {:<28} {}", format!("{:?}", i.state).to_uppercase(), i.name, i.detail); } println!("HASIL: {:?}", v.state); (v.state == check::State::Gagal) as i32 }
            Err(e) => { eprintln!("{e}"); 2 }
        };
    }
    let opt = |k: &str, d: &str| a.iter().position(|x| x == &format!("--{k}")).and_then(|i| a.get(i + 1)).cloned().unwrap_or_else(|| d.to_string());
    let has = |k: &str| a.iter().any(|x| x == &format!("--{k}"));
    let json = has("json");
    // true setelah setelan dan berkas diterima; galat sebelum itu tidak akan hilang bila diulang.
    let accepted = std::cell::Cell::new(false);
    let go = || -> Result<(), String> {
        let file = a.first().ok_or("Pakai: stockmotion cli animasi.html --res 1920x1080 --fps 30 --durasi 10 --format mp4-h264")?;
        let res = opt("res", "1920x1080");
        let (w, h) = res.split_once('x').ok_or("format --res salah")?;
        let st = engine::Settings {
            code: std::fs::read_to_string(file).map_err(|e| e.to_string())?, name: std::path::Path::new(file).file_stem().unwrap().to_string_lossy().into(),
            out_dir: opt("out", "."), width: w.parse().map_err(|_| "lebar salah")?, height: h.parse().map_err(|_| "tinggi salah")?,
            fps: opt("fps", "30").parse().map_err(|_| "fps salah")?, duration: opt("durasi", "10").parse().map_err(|_| "durasi salah")?, seed: opt("seed", "1").parse().unwrap_or(1),
            format: opt("format", "mp4-h264"), preset: opt("preset", "bebas"), gpu: !has("cpu"), supersample: has("supersample"), subframes: opt("blur", "1").parse().unwrap_or(1),
            dither: has("dither"), alpha: has("alpha"), fast: !has("presisi"), workers: opt("worker", "0").parse().unwrap_or(0), mode: opt("mode", "seimbang"),
            range_from: opt("dari", "0").parse().unwrap_or(0.0), range_to: opt("sampai", "0").parse().unwrap_or(0.0), speed: opt("speed", "1").parse().unwrap_or(1.0), threads: opt("thread", "0").parse().map_err(|_| "thread salah")?, ..Default::default()
        };
        engine::normalize(&st)?;
        accepted.set(true);
        let local = server::Local::start()?;
        if has("estimasi") { let p = engine::estimate(&local, &st)?; println!("{}", serde_json::json!({"frame": p.frames, "detik": p.seconds, "byte": p.bytes, "worker": p.workers, "encoder": p.encoder, "berurutan": p.sequential, "peringatan": p.warnings})); return Ok(()); }
        if has("periksa") { println!("{}", serde_json::to_string(&quality::analyze(std::path::Path::new(&opt("periksa", "")))?).unwrap()); return Ok(()); }
        if has("loop") { println!("piksel berbeda {:.3}%", engine::loop_check(&local, &st)?.changed); return Ok(()); }
        let ctl = std::sync::Arc::new(engine::Control::default());
        let stop: u64 = opt("jeda-di", "0").parse().unwrap_or(0);
        let work = std::path::PathBuf::from(opt("kerja", &std::env::temp_dir().join(format!("sm-cli-{}", std::process::id())).to_string_lossy()));
        let c2 = ctl.clone();
        // Terakhir kali baris progres JSON dicetak; None = baris "mulai" belum dicetak.
        let last = std::sync::Mutex::new(None::<std::time::Instant>);
        let r = backend::RenderBackend::render(&backend::LocalBackend(&local), &st, &work, &ctl, &|p| {
            if stop > 0 && p.done >= stop { c2.pause.store(true, std::sync::atomic::Ordering::SeqCst); }
            if json {
                let mut at = last.lock().unwrap();
                if at.is_none() {
                    emit(serde_json::json!({"tipe": "mulai", "total_frame": p.total, "encoder": p.encoder, "renderer": p.renderer, "worker": p.workers}));
                    for w in &p.warnings { emit(serde_json::json!({"tipe": "peringatan", "pesan": w})); }
                }
                if at.is_none_or(|t| p.done == p.total || t.elapsed().as_secs_f64() >= 1.0) {
                    *at = Some(std::time::Instant::now());
                    emit(serde_json::json!({"tipe": "progres", "frame": p.done, "total": p.total, "fps": p.fps, "sisa_detik": p.eta}));
                }
                return;
            }
            if p.done == 0 { for w in p.warnings.iter().filter(|w| w.contains("tidak bisa dikendalikan")) { println!("PERINGATAN: {w}"); } }
            if p.done % 60 == 0 || p.done == p.total || p.done == p.total / 10 { println!("{}/{} {:.2} fps sisa {:.0} dtk ({} worker)", p.done, p.total, p.fps, p.eta, p.workers); }
        }, None)?;
        match r {
            Some(o) if json => emit(serde_json::json!({"tipe": "selesai", "path": o.path.to_string_lossy(), "detik": o.seconds, "info": o.info})),
            Some(o) => println!("SELESAI {} | {} | {:.1} dtk", o.path.display(), o.info, o.seconds),
            None if json => emit(serde_json::json!({"tipe": "dijeda"})),
            None => println!("DIJEDA"),
        }
        Ok(())
    };
    let code = match go() { Ok(()) => 0, Err(e) => { if json { emit(serde_json::json!({"tipe": "galat", "pesan": e, "bisa_diulang": accepted.get() && retryable(&e)})); } eprintln!("{e}"); 1 } };
    browser::drain();
    code
}

//! S-06: kasus uji performa. `cli --baseline [--durasi detik] [--cepat] [--cpu] [--out folder]` menulis baseline.md.
use crate::{check, engine, monitor, quality, server};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

const WAVE: &str = include_str!("../../contoh/gelombang.html");
const NEW_YEAR: &str = include_str!("../../contoh/tahun-baru-2027.html");

/// Jumlah byte semua file di dalam folder kerja.
fn folder_size(dir: &Path) -> u64 { std::fs::read_dir(dir).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()).unwrap_or(0) }

/// Puncak RAM seluruh proses, disk kerja, dan suhu tertinggi selama `f` berjalan.
fn watched<T>(work: &Path, f: impl FnOnce() -> T) -> (T, u64, u64, Option<f32>) {
    let (stop, ram, heat) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let disk = Arc::new(AtomicU64::new(0));
    let (s2, r2, h2, d2, work) = (stop.clone(), ram.clone(), heat.clone(), disk.clone(), work.to_path_buf());
    let sampler = std::thread::spawn(move || {
        let mut sys = sysinfo::System::new();
        let own = sysinfo::Pid::from_u32(std::process::id());
        let mut parts = sysinfo::Components::new_with_refreshed_list();
        while !s2.load(Ordering::SeqCst) {
            sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::All, true, sysinfo::ProcessRefreshKind::new().with_memory());
            r2.fetch_max(monitor::tree_usage(&sys, own).0, Ordering::SeqCst);
            d2.fetch_max(folder_size(&work), Ordering::SeqCst);
            parts.refresh();
            for c in parts.iter() { let t = c.temperature(); if t.is_finite() && t > 0.0 { h2.fetch_max((t * 10.0) as u64, Ordering::SeqCst); } }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
    let out = f();
    stop.store(true, Ordering::SeqCst);
    let _ = sampler.join();
    let t = heat.load(Ordering::SeqCst);
    (out, ram.load(Ordering::SeqCst), disk.load(Ordering::SeqCst), (t > 0).then_some(t as f32 / 10.0))
}

pub fn run(args: &[String]) -> Result<(), String> {
    let has = |k: &str| args.iter().any(|x| x == k);
    let out = args.iter().position(|x| x == "--out").and_then(|i| args.get(i + 1)).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("baseline"));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let cases = [("Gelombang", "1080p30", WAVE, 1920, 1080, 30.0, 10.0), ("Tahun Baru", "1080p60", NEW_YEAR, 1920, 1080, 60.0, 60.0), ("Tahun Baru", "4K60", NEW_YEAR, 3840, 2160, 60.0, 60.0)];
    // Uji singkat: semua kasus dipotong ke durasi ini.
    let limit = args.iter().position(|x| x == "--durasi").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f64>().ok()).filter(|d| *d > 0.0);
    let mut report = format!("# Baseline S-06 (StockMotion {})\n\nRAM puncak = jumlah memori semua proses (memori bersama bisa terhitung lebih dari sekali).\n\nTebakan di 10%/50% = total waktu yang diperkirakan saat progres mencapai titik itu; angka dalam kurung selisihnya dari waktu nyata.\n\n| Kasus | Estimasi | Waktu nyata | Selisih | Tebakan di 10% | di 50% | RAM puncak | Disk kerja | Ukuran | Suhu | Syarat Adobe |\n|---|---|---|---|---|---|---|---|---|---|---|\n", env!("CARGO_PKG_VERSION"));
    let local = server::Local::start()?;
    for (i, (label, format, code, width, height, fps, full)) in cases.into_iter().enumerate() {
        let duration = limit.map_or(full, |d: f64| d.min(full));
        let name = format!("{label} {duration} dtk, {format}");
        if has("--cepat") && i == 2 { break; }
        println!("Menjalankan: {name}…");
        let st = engine::Settings { code: code.into(), name: format!("baseline {}", i + 1), out_dir: out.to_string_lossy().into(), width, height, fps, duration, gpu: !has("--cpu"), ..Default::default() };
        let work = std::env::temp_dir().join(format!("sm-baseline-{}-{i}", std::process::id()));
        // (perkiraan total saat 10% dan 50%)
        let marks = std::sync::Mutex::new([None::<f64>; 2]);
        let (result, ram, disk, heat) = watched(&work, || -> Result<(f64, f64, PathBuf), String> {
            let plan = engine::estimate(&local, &st)?;
            let guess = plan.seconds;
            let start = std::time::Instant::now();
            let o = engine::render(&local, &st, &work, &Default::default(), &|p| { {
                let mut m = marks.lock().unwrap();
                for (slot, part) in m.iter_mut().zip([0.1, 0.5]) { if slot.is_none() && p.done as f64 >= p.total as f64 * part { *slot = Some(p.elapsed + p.eta); } }
            } if p.done % 600 == 0 { println!("  {}/{} frame, sisa {:.0} dtk", p.done, p.total, p.eta); } }, Some(plan))?.ok_or("render tidak selesai")?;
            Ok((guess, start.elapsed().as_secs_f64(), o.path))
        });
        let row = match result {
            Ok((guess, took, path)) => {
                let verdict = verdict_of(&path, &st).map(|v| v.summary()).unwrap_or_else(|e| format!("tidak bisa diperiksa: {e}"));
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                let marks = *marks.lock().unwrap();
                let at = |m: Option<f64>| m.map(|total| format!("{total:.0} dtk ({:.0}%)", (took - total).abs() / took.max(0.001) * 100.0)).unwrap_or_else(|| "-".into());
                let (ten, half) = (at(marks[0]), at(marks[1]));
                format!("| {name} | {guess:.0} dtk | {took:.0} dtk | {:.0}% | {ten} | {half} | {:.0} MB | {:.0} MB | {:.1} MB | {} | {} |\n", (took - guess).abs() / guess.max(0.001) * 100.0, ram as f64 / 1e6, disk as f64 / 1e6, size as f64 / 1e6, heat.map(|t| format!("{t:.0} °C")).unwrap_or_else(|| "tidak terbaca".into()), verdict.replace('|', "·"))
            }
            Err(e) => format!("| {name} | - | GAGAL | - | - | - | {:.0} MB | {:.0} MB | - | - | {} |\n", ram as f64 / 1e6, disk as f64 / 1e6, e.replace(['|', '\n'], " ")),
        };
        print!("{row}");
        report += &row;
        std::fs::write(out.join("baseline.md"), &report).map_err(|e| e.to_string())?;
    }
    println!("Hasil: {}", out.join("baseline.md").display());
    Ok(())
}

fn verdict_of(path: &Path, st: &engine::Settings) -> Result<check::Verdict, String> {
    let mut f = check::probe(path)?;
    f.expected = Some(engine::frame_range(st).1);
    f.ai = Some(st.ai_code);
    Ok(check::judge(&f, &quality::analyze(path)?))
}

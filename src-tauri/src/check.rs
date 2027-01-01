//! S-01: baca hasil render dengan ffprobe, lalu nilai terhadap syarat video Adobe Stock. S-03: tombol per keadaan job.
use crate::ffmpeg::{self, s};
use crate::quality::Report;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "lowercase")]
pub enum State { Lulus, Peringatan, Gagal }

#[derive(Serialize, Deserialize, Debug)]
pub struct Item { pub name: String, pub state: State, pub detail: String }

#[derive(Serialize, Deserialize, Debug)]
pub struct Verdict { pub state: State, pub items: Vec<Item> }

#[derive(Default, Clone)]
pub struct Facts {
    pub ext: String, pub codec: String, pub width: u32, pub height: u32, pub fps: f64, pub seconds: f64, pub bytes: u64, pub frames: u64,
    /// Jumlah frame yang diminta saat render. None untuk file impor.
    pub expected: Option<u64>,
    /// None = asal kode tidak tercatat (file impor).
    pub ai: Option<bool>,
    /// Pengguna menandai video ini bukan video loop.
    pub not_loop: bool,
}

const RATES: [f64; 8] = [23.98, 24.0, 25.0, 29.97, 30.0, 50.0, 59.94, 60.0];

pub fn resolution_ok(w: u32, h: u32) -> bool { ((w <= 4096 && h <= 2304) || (w <= 2304 && h <= 4096)) && w.min(h) >= 1080 }

impl Verdict {
    pub fn summary(&self) -> String {
        let bad: Vec<String> = self.items.iter().filter(|i| i.state != State::Lulus).map(|i| format!("{}: {}", i.name, i.detail)).collect();
        let head = match self.state { State::Lulus => "LULUS", State::Peringatan => "PERINGATAN", State::Gagal => "GAGAL" };
        if bad.is_empty() { format!("Syarat Adobe: {head}") } else { format!("Syarat Adobe: {head} | {}", bad.join(" | ")) }
    }
}

pub fn judge(f: &Facts, q: &Report) -> Verdict {
    let mut items = vec![];
    let mut add = |name: &str, ok: bool, otherwise: State, detail: String| items.push(Item { name: name.into(), state: if ok { State::Lulus } else { otherwise }, detail });
    add("Wadah dan codec", matches!(f.ext.as_str(), "mp4" | "mov") && matches!(f.codec.as_str(), "h264" | "prores"), State::Gagal, format!("{} {}", f.ext.to_uppercase(), f.codec));
    add("Resolusi", resolution_ok(f.width, f.height), State::Gagal, format!("{}×{} (1080p sampai 4096×2304)", f.width, f.height));
    add("FPS", RATES.iter().any(|r| (f.fps - r).abs() < 0.006), State::Gagal, format!("{:.3}", f.fps));
    add("Durasi", (4.95..=60.05).contains(&f.seconds), State::Gagal, format!("{:.2} dtk (5–60)", f.seconds));
    add("Ukuran", f.bytes <= 3_900_000_000, State::Gagal, format!("{:.2} GB (maksimal 3,9)", f.bytes as f64 / 1e9));
    let (want, slack) = match f.expected { Some(n) => (n, 0), None => ((f.seconds * f.fps).round() as u64, 1) };
    add("Jumlah frame", f.frames > 0 && f.frames.abs_diff(want) <= slack, State::Gagal, format!("{} dari {want}", f.frames));
    // Loop mulus: lompatan dari frame akhir ke awal tidak jauh lebih besar daripada gerak antar frame biasa.
    add("Sambungan loop", f.not_loop || q.seam <= (q.step * 3.0).max(2.0), State::Peringatan,
        if f.not_loop { "tidak dinilai: bukan video loop".into() } else { format!("selisih awal-akhir {:.1} (gerak biasa {:.1})", q.seam, q.step) });
    let clean = q.black.is_empty() && q.frozen.is_empty() && q.flashes.is_empty() && q.duplicates == 0;
    add("Frame hitam, beku, kilatan", clean, State::Peringatan, if clean { "tidak terdeteksi".into() } else { q.warnings.join("; ") });
    add("Label AI", f.ai.is_some(), State::Peringatan, match f.ai { Some(true) => "tercatat: kode dibuat AI, centang label AI di portal".into(), Some(false) => "tercatat: bukan buatan AI".into(), None => "belum tercatat untuk file ini".into() });
    Verdict { state: items.iter().map(|i| i.state).max().unwrap_or(State::Lulus), items }
}

/// Pindahkan ke Recycle Bin; tidak pernah menghapus permanen.
pub fn recycle(path: &Path) -> Result<(), String> {
    if path.exists() { trash::delete(path).map_err(|e| format!("Tidak bisa dipindahkan ke Recycle Bin: {e}"))?; }
    Ok(())
}

pub fn probe(path: &Path) -> Result<Facts, String> {
    let mut a = s(&["-v", "error", "-select_streams", "v:0", "-count_packets", "-show_entries", "stream=codec_name,width,height,r_frame_rate,nb_read_packets:format=duration,size", "-of", "json"]);
    a.push(path.to_string_lossy().into_owned());
    let v: serde_json::Value = serde_json::from_str(&ffmpeg::run("ffprobe", &a)?).map_err(|e| e.to_string())?;
    let st = &v["streams"][0];
    let rate = st["r_frame_rate"].as_str().unwrap_or("0/1");
    let (n, d) = rate.split_once('/').unwrap_or((rate, "1"));
    let number = |x: &serde_json::Value| x.as_str().and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0);
    Ok(Facts {
        ext: path.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default(),
        codec: st["codec_name"].as_str().unwrap_or("").into(),
        width: st["width"].as_u64().unwrap_or(0) as u32, height: st["height"].as_u64().unwrap_or(0) as u32,
        fps: n.parse::<f64>().unwrap_or(0.0) / d.parse::<f64>().unwrap_or(1.0).max(1.0),
        seconds: number(&v["format"]["duration"]), bytes: number(&v["format"]["size"]) as u64, frames: number(&st["nb_read_packets"]) as u64,
        ..Default::default()
    })
}

/// S-03: tombol yang sah untuk tiap keadaan job. "hapus" hanya merapikan daftar.
pub fn actions(status: &str) -> &'static [&'static str] {
    match status {
        "antre" => &["ubah", "naik", "turun", "atas", "batal"],
        "kalibrasi" | "gabung" => &["batal"],
        "render" => &["jeda", "batal"],
        "jeda" => &["lanjut", "batal"],
        "tanya" => &["gpu", "cpu", "batal"],
        "gagal" => &["coba", "log", "hapus"],
        "selesai" => &["buka", "aset", "hapus"],
        "batal" => &["hapus"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn good() -> Facts { Facts { ext: "mp4".into(), codec: "h264".into(), width: 3840, height: 2160, fps: 60.0, seconds: 10.0, bytes: 1_000_000, frames: 600, expected: Some(600), ai: Some(true), not_loop: false } }
    #[test]
    fn f02_job_menunggu_persetujuan_punya_tiga_pilihan() { assert_eq!(actions("tanya"), ["gpu", "cpu", "batal"]); }
    fn state(f: Facts, q: Report, name: &str) -> State { judge(&f, &q).items.iter().find(|i| i.name == name).unwrap().state }
    fn with(change: impl FnOnce(&mut Facts)) -> Facts { let mut f = good(); change(&mut f); f }

    #[test] fn berkas_baik_lulus() { assert_eq!(judge(&good(), &Report::default()).state, State::Lulus); }
    #[test] fn wadah_dan_codec() {
        for (ext, codec) in [("webm", "h264"), ("mp4", "hevc"), ("mkv", "prores")] { assert_eq!(state(with(|f| { f.ext = ext.into(); f.codec = codec.into(); }), Report::default(), "Wadah dan codec"), State::Gagal); }
        assert_eq!(state(with(|f| { f.ext = "mov".into(); f.codec = "prores".into(); }), Report::default(), "Wadah dan codec"), State::Lulus);
    }
    #[test] fn batas_resolusi() {
        assert!(resolution_ok(4096, 2304) && resolution_ok(2304, 4096) && resolution_ok(1920, 1080) && resolution_ok(1080, 1080));
        assert!(!resolution_ok(4098, 2160) && !resolution_ok(4096, 2400) && !resolution_ok(7680, 4320) && !resolution_ok(1280, 720));
        assert_eq!(state(with(|f| f.width = 7680), Report::default(), "Resolusi"), State::Gagal);
    }
    #[test] fn daftar_fps() {
        for r in [24000.0 / 1001.0, 24.0, 25.0, 30000.0 / 1001.0, 30.0, 50.0, 60000.0 / 1001.0, 60.0] { assert_eq!(state(with(|f| f.fps = r), Report::default(), "FPS"), State::Lulus, "{r}"); }
        for r in [15.0, 48.0, 120.0, 144.0] { assert_eq!(state(with(|f| f.fps = r), Report::default(), "FPS"), State::Gagal, "{r}"); }
    }
    #[test] fn batas_durasi_dan_ukuran() {
        for (d, want) in [(4.0, State::Gagal), (5.0, State::Lulus), (60.0, State::Lulus), (61.0, State::Gagal)] { assert_eq!(state(with(|f| f.seconds = d), Report::default(), "Durasi"), want, "{d}"); }
        assert_eq!(state(with(|f| f.bytes = 3_900_000_001), Report::default(), "Ukuran"), State::Gagal);
    }
    #[test] fn jumlah_frame_harus_tepat() {
        assert_eq!(state(with(|f| f.frames = 599), Report::default(), "Jumlah frame"), State::Gagal);
        assert_eq!(state(with(|f| { f.frames = 599; f.expected = None; }), Report::default(), "Jumlah frame"), State::Lulus);
    }
    #[test] fn bukan_video_loop_tidak_diperingatkan() {
        let jump = Report { seam: 40.0, step: 1.0, ..Default::default() };
        assert_eq!(state(with(|f| f.not_loop = true), jump, "Sambungan loop"), State::Lulus);
    }
    #[test] fn peringatan_isi_dan_label() {
        let jump = Report { seam: 40.0, step: 1.0, ..Default::default() };
        assert_eq!(state(good(), jump, "Sambungan loop"), State::Peringatan);
        let black = Report { black: vec![(0.0, 1.0)], ..Default::default() };
        assert_eq!(judge(&good(), &black).state, State::Peringatan);
        assert_eq!(state(with(|f| f.ai = None), Report::default(), "Label AI"), State::Peringatan);
    }
    #[test] fn tombol_tiap_keadaan() {
        assert!(actions("antre").contains(&"ubah") && actions("antre").contains(&"naik") && actions("antre").contains(&"batal"));
        assert_eq!(actions("kalibrasi"), ["batal"]);
        assert_eq!(actions("render"), ["jeda", "batal"]);
        assert_eq!(actions("jeda"), ["lanjut", "batal"]);
        assert_eq!(actions("gabung"), ["batal"]);
        assert!(actions("gagal").starts_with(&["coba", "log"]));
        assert!(actions("selesai").starts_with(&["buka", "aset"]));
    }
    /// Video sungguhan dari FFmpeg dibaca ffprobe lalu dinilai.
    #[test] fn menilai_video_sungguhan() {
        if ffmpeg::run("ffmpeg", &s(&["-version"])).is_err() { eprintln!("dilewati: FFmpeg tidak ada"); return; }
        let dir = std::env::temp_dir().join(format!("sm-check-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let make = |name: &str, filter: &str, codec: &str| {
            let out = dir.join(name);
            let mut a = s(&["-y", "-v", "error", "-f", "lavfi", "-i", filter, "-c:v", codec, "-pix_fmt", "yuv420p"]);
            if codec == "libx264" { a.extend(s(&["-preset", "ultrafast"])); }
            a.push(out.to_string_lossy().into_owned());
            ffmpeg::run("ffmpeg", &a).unwrap();
            out
        };
        let run = |p: &Path, expected| { let mut f = probe(p).unwrap(); f.expected = Some(expected); f.ai = Some(false); judge(&f, &crate::quality::analyze(p).unwrap()) };
        let ok = make("ok.mp4", "color=c=gray:s=1920x1080:r=30:d=5,noise=alls=12:allf=t", "libx264");
        let v = run(&ok, 150);
        assert!(v.items.iter().take(6).all(|i| i.state == State::Lulus), "{v:?}");
        let short = make("pendek.mp4", "color=c=black:s=1280x720:r=15:d=2", "libx264");
        let v = run(&short, 30);
        assert_eq!(v.state, State::Gagal);
        for name in ["Resolusi", "FPS", "Durasi"] { assert_eq!(v.items.iter().find(|i| i.name == name).unwrap().state, State::Gagal, "{name}"); }
        assert_eq!(v.items.iter().find(|i| i.name == "Frame hitam, beku, kilatan").unwrap().state, State::Peringatan);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

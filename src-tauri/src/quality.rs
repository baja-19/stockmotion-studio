//! Pemeriksaan hasil: frame hitam, beku, ganda, kilatan cepat, dan kemiripan antar video.
use crate::browser::quiet;
use crate::ffmpeg::{self, s};
use serde::Serialize;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

const W: usize = 160;
const H: usize = 90;

#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Report { pub frames: u64, pub black: Vec<(f64, f64)>, pub frozen: Vec<(f64, f64)>, pub duplicates: u64, pub flashes: Vec<f64>, pub warnings: Vec<String>,
    /// Selisih frame akhir terhadap awal, dan rata-rata gerak antar frame (untuk sambungan loop).
    pub seam: f64, pub step: f64 }

/// (selisih rata-rata, selisih terbesar) antar dua frame abu-abu.
fn difference(a: &[u8], b: &[u8]) -> (f64, u8) {
    let (mut total, mut max) = (0u64, 0u8);
    for (x, y) in a.iter().zip(b) { let d = x.abs_diff(*y); total += d as u64; max = max.max(d); }
    (total as f64 / a.len() as f64, max)
}

/// Luminans relatif rata-rata untuk seluruh layar dan empat kuadran.
fn luminance(frame: &[u8], lut: &[f64; 256]) -> [f64; 5] {
    let mut sum = [0.0; 5];
    for y in 0..H { for x in 0..W { let v = lut[frame[y * W + x] as usize]; sum[0] += v; sum[1 + (y >= H / 2) as usize * 2 + (x >= W / 2) as usize] += v; } }
    let n = (W * H) as f64;
    [sum[0] / n, sum[1] * 4.0 / n, sum[2] * 4.0 / n, sum[3] * 4.0 / n, sum[4] * 4.0 / n]
}

pub struct Analyzer { first: Vec<u8>, motion: f64, fps: f64, lut: [f64; 256], prev: Vec<u8>, anchor: Vec<u8>, n: u64, black: Option<u64>, same: u64, was_moving: bool, dup_pending: bool, extreme: [f64; 5], dir: [i8; 5], changes: [Vec<u64>; 5], out: Report }

impl Analyzer {
    pub fn new(fps: f64) -> Analyzer {
        let mut lut = [0.0; 256];
        for (i, v) in lut.iter_mut().enumerate() { let c = i as f64 / 255.0; *v = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }; }
        Analyzer { first: vec![], motion: 0.0, fps, lut, prev: vec![], anchor: vec![], n: 0, black: None, same: 0, was_moving: false, dup_pending: false, extreme: [0.0; 5], dir: [0; 5], changes: Default::default(), out: Report::default() }
    }
    fn end_black(&mut self) { if let Some(a) = self.black.take() { self.out.black.push((a as f64 / self.fps, self.n as f64 / self.fps)); } }
    /// `same` = jumlah frame yang tetap sama dengan frame acuan. Acuan tetap, jadi gerak pelan tidak dianggap beku.
    fn end_same(&mut self) {
        if self.same as f64 + 1.0 >= self.fps * 0.5 { self.out.frozen.push(((self.n - self.same - 1) as f64 / self.fps, self.n as f64 / self.fps)); }
        self.same = 0;
    }
    pub fn push(&mut self, f: &[u8]) {
        let mean = f.iter().map(|v| *v as u64).sum::<u64>() as f64 / f.len() as f64;
        let peak = f.iter().copied().max().unwrap_or(0);
        if mean < 20.0 && peak < 40 { self.black.get_or_insert(self.n); } else { self.end_black(); }
        if self.prev.is_empty() { self.anchor = f.to_vec(); self.first = f.to_vec(); } else {
            let (mean, max) = difference(f, &self.anchor);
            if mean < 0.15 && max < 10 { self.same += 1; } else { self.end_same(); self.anchor = f.to_vec(); }
            // Frame ganda: sama persis dengan sebelumnya, padahal sebelum dan sesudahnya bergerak.
            let (mean, max) = difference(f, &self.prev);
            let moving = mean >= 0.5;
            self.motion += mean;
            if self.dup_pending && moving { self.out.duplicates += 1; }
            self.dup_pending = mean < 0.05 && max <= 3 && self.was_moving;
            self.was_moving = moving;
        }
        let l = luminance(f, &self.lut);
        for r in 0..5 {
            if self.n == 0 { self.extreme[r] = l[r]; continue; }
            let d = l[r] - self.extreme[r];
            let way: i8 = if d > 0.0 { 1 } else { -1 };
            if d.abs() >= 0.1 && l[r].min(self.extreme[r]) < 0.8 {
                if way != self.dir[r] { self.changes[r].push(self.n); self.dir[r] = way; }
                self.extreme[r] = l[r];
            } else if way == self.dir[r] { self.extreme[r] = l[r]; }
        }
        self.prev = f.to_vec();
        self.n += 1;
    }
    pub fn finish(mut self) -> Report {
        self.end_black();
        self.end_same();
        if self.n > 1 { self.out.seam = difference(&self.first, &self.prev).0; self.out.step = self.motion / (self.n - 1) as f64; }
        // Lebih dari 3 kilatan (7 perubahan berlawanan) dalam 1 detik.
        let window = self.fps.round() as u64;
        let mut times: Vec<u64> = vec![];
        for c in &self.changes { for w in c.windows(7) { if w[6] - w[0] <= window { times.push(w[0]); } } }
        times.sort_unstable();
        for t in times { let s = t as f64 / self.fps; if self.out.flashes.last().is_none_or(|x| s - x >= 1.0) { self.out.flashes.push(s); } }
        let o = &mut self.out;
        o.frames = self.n;
        let list = |v: &[(f64, f64)]| v.iter().take(4).map(|(a, b)| format!("{a:.1}–{b:.1} dtk")).collect::<Vec<_>>().join(", ");
        if !o.black.is_empty() { o.warnings.push(format!("Frame hitam: {}", list(&o.black))); }
        if !o.frozen.is_empty() { o.warnings.push(format!("Gambar beku: {}", list(&o.frozen))); }
        if o.duplicates > 0 { o.warnings.push(format!("{} frame ganda (gerak tersendat)", o.duplicates)); }
        if !o.flashes.is_empty() { o.warnings.push(format!("Kilatan cepat (lebih dari 3 per detik) di detik {}. Berisiko bagi penonton fotosensitif.", o.flashes.iter().take(6).map(|t| format!("{t:.1}")).collect::<Vec<_>>().join(", "))); }
        self.out
    }
}

fn probe(path: &Path, entry: &str) -> Result<String, String> {
    let mut a = s(&["-v", "error", "-select_streams", "v:0", "-show_entries", entry, "-of", "csv=p=0"]);
    a.push(path.to_string_lossy().into_owned());
    Ok(ffmpeg::run("ffprobe", &a)?.lines().next().unwrap_or("").trim().trim_end_matches(',').to_string())
}

pub fn analyze(path: &Path) -> Result<Report, String> {
    let rate = probe(path, "stream=r_frame_rate")?;
    let fps = match rate.split_once('/') { Some((a, b)) => a.parse::<f64>().unwrap_or(30.0) / b.parse::<f64>().unwrap_or(1.0).max(1.0), None => rate.parse().unwrap_or(30.0) };
    let mut child = quiet(&mut Command::new(ffmpeg::bin("ffmpeg"))).args(["-v", "error"])
        // Mesin Linux: baca video di GPU bila ada, agar pemeriksaan tidak berebut CPU dengan render berikutnya.
        .args(if cfg!(feature = "app") { &[][..] } else { &["-hwaccel", "auto"][..] }).arg("-i").arg(path)
        .args(["-vf", &format!("scale={W}:{H},format=gray"), "-f", "rawvideo", "-pix_fmt", "gray", "pipe:1"])
        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("FFmpeg tidak bisa dijalankan: {e}"))?;
    let mut out = child.stdout.take().unwrap();
    let mut an = Analyzer::new(fps);
    let mut frame = vec![0u8; W * H];
    while out.read_exact(&mut frame).is_ok() { an.push(&frame); }
    let ok = child.wait().map_err(|e| e.to_string())?.success();
    let report = an.finish();
    if !ok || report.frames == 0 { return Err("Video tidak bisa dibaca".into()); }
    Ok(report)
}

/// dHash 9x8 dan warna rata-rata dari satu gambar RGB.
pub fn hash_rgb(rgb: &[u8]) -> String {
    let gray: Vec<u32> = rgb.chunks(3).map(|p| (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000).collect();
    let mut bits = 0u64;
    for y in 0..8 { for x in 0..8 { bits = bits << 1 | (gray[y * 9 + x] > gray[y * 9 + x + 1] + 1) as u64; } }
    let mean = |c: usize| rgb.chunks(3).map(|p| p[c] as u32).sum::<u32>() / 72;
    format!("{bits:016x}{:02x}{:02x}{:02x}", mean(0), mean(1), mean(2))
}

/// Sidik video: lima frame tersebar di sepanjang durasi.
pub fn fingerprint(path: &Path) -> Result<String, String> {
    let duration: f64 = probe(path, "format=duration")?.parse().unwrap_or(0.0);
    let mut out = vec![];
    for p in [0.1, 0.3, 0.5, 0.7, 0.9] {
        let res = quiet(&mut Command::new(ffmpeg::bin("ffmpeg"))).args(["-v", "error", "-ss", &format!("{:.3}", duration * p), "-i"]).arg(path)
            .args(["-frames:v", "1", "-vf", "scale=9:8:flags=area", "-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"]).output().map_err(|e| e.to_string())?;
        if res.stdout.len() == 216 { out.push(hash_rgb(&res.stdout)); }
    }
    if out.is_empty() { Err("Video tidak bisa dibaca".into()) } else { Ok(out.join(",")) }
}

/// 0 sampai 100. Gabungan bentuk (75%) dan warna (25%).
pub fn similarity(a: &str, b: &str) -> f64 {
    let parse = |t: &str| -> Option<(u64, [i32; 3])> {
        if t.len() != 22 { return None; }
        let hex = |i: usize| i32::from_str_radix(&t[i..i + 2], 16).ok();
        Some((u64::from_str_radix(&t[..16], 16).ok()?, [hex(16)?, hex(18)?, hex(20)?]))
    };
    let pairs: Vec<f64> = a.split(',').zip(b.split(',')).filter_map(|(x, y)| {
        let ((h1, c1), (h2, c2)) = (parse(x)?, parse(y)?);
        let shape = 1.0 - (h1 ^ h2).count_ones() as f64 / 64.0;
        let color = 1.0 - (0..3).map(|i| (c1[i] - c2[i]).abs()).sum::<i32>() as f64 / 765.0;
        Some(75.0 * shape + 25.0 * color)
    }).collect();
    if pairs.is_empty() { 0.0 } else { pairs.iter().sum::<f64>() / pairs.len() as f64 }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(fps: f64, levels: impl Iterator<Item = u8>) -> Report { let mut a = Analyzer::new(fps); for v in levels { a.push(&vec![v; W * H]); } a.finish() }
    fn moving(i: u32) -> u8 { 80 + (i % 40) as u8 }
    #[test] fn mendeteksi_hitam_beku_dan_ganda() {
        let r = run(30.0, (0..30).map(|_| 0u8).chain((0..60).map(moving)));
        assert_eq!(r.black, vec![(0.0, 1.0)]);
        let r = run(30.0, (0..30).map(moving).chain([200u8; 30]).chain((0..30).map(moving)));
        assert_eq!(r.frozen.len(), 1);
        let r = run(30.0, (0..10).map(moving).chain([moving(9)]).chain((10..30).map(moving)));
        assert_eq!(r.duplicates, 1);
        assert!(r.frozen.is_empty() && r.black.is_empty());
    }
    #[test] fn gerak_pelan_bukan_beku() {
        let r = run(30.0, (0..90).map(|i| 60 + (i / 3) as u8));
        assert!(r.frozen.is_empty() && r.duplicates == 0, "{r:?}");
    }
    #[test] fn mendeteksi_kilatan_cepat() {
        assert!(!run(30.0, (0..90).map(|i| if (i / 3) % 2 == 0 { 20 } else { 230 })).flashes.is_empty());
        assert!(run(30.0, (0..90).map(|i| if (i / 30) % 2 == 0 { 20 } else { 230 })).flashes.is_empty());
    }
    #[test] fn kemiripan_sidik() {
        let a: Vec<u8> = (0..216).map(|i| (i % 251) as u8).collect();
        let b: Vec<u8> = a.iter().map(|v| 255 - v).collect();
        assert_eq!(similarity(&hash_rgb(&a), &hash_rgb(&a)), 100.0);
        assert!(similarity(&hash_rgb(&a), &hash_rgb(&b)) < 70.0);
    }
}

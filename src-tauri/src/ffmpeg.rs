use crate::browser::quiet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

pub fn bin(name: &str) -> PathBuf {
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    if let Ok(exe) = std::env::current_exe() {
        for dir in exe.ancestors().skip(1).take(5) {
            for p in [dir.join(&file), dir.join("bin").join(&file)] { if p.is_file() { return p; } }
        }
    }
    PathBuf::from(file)
}

pub fn run(name: &str, args: &[String]) -> Result<String, String> {
    let out = quiet(&mut Command::new(bin(name))).args(args).output().map_err(|e| format!("{name} tidak bisa dijalankan: {e}"))?;
    if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).chars().take(1500).collect()); }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn s(list: &[&str]) -> Vec<String> { list.iter().map(|x| x.to_string()).collect() }

pub struct Encoder { child: Child, stdin: Option<ChildStdin>, err: Option<std::thread::JoinHandle<String>> }

impl Encoder {
    pub fn start(args: &[String]) -> Result<Encoder, String> {
        let mut child = quiet(&mut Command::new(bin("ffmpeg"))).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("FFmpeg tidak ditemukan: {e}"))?;
        let mut e = child.stderr.take().unwrap();
        let err = std::thread::spawn(move || { let mut s = String::new(); let _ = e.read_to_string(&mut s); s });
        Ok(Encoder { stdin: child.stdin.take(), child, err: Some(err) })
    }
    fn failure(&mut self) -> String { let t = self.err.take().and_then(|h| h.join().ok()).unwrap_or_default(); format!("FFmpeg gagal: {}", t.chars().take(1200).collect::<String>()) }
    /// write_all memblokir saat FFmpeg lambat, jadi antrean frame tidak menumpuk di memori.
    pub fn write(&mut self, buf: &[u8]) -> Result<(), String> {
        if self.stdin.as_mut().ok_or("encoder sudah ditutup")?.write_all(buf).is_err() { return Err(self.failure()); }
        Ok(())
    }
    pub fn finish(mut self) -> Result<(), String> {
        drop(self.stdin.take());
        if self.child.wait().map_err(|e| e.to_string())?.success() { Ok(()) } else { Err(self.failure()) }
    }
}
impl Drop for Encoder {
    fn drop(&mut self) { if self.stdin.is_some() { let _ = self.child.kill(); let _ = self.child.wait(); } }
}

/// Uji encoder GPU dengan encode singkat; bila gagal pakai CPU.
pub fn pick_encoder(codec: &str, gpu: bool, w: u32, h: u32) -> String {
    let (family, cpu) = match codec { "h264" => ("h264", "libx264"), "h265" => ("hevc", "libx265"), "av1" => ("av1", "libaom-av1"), "vp9" => return "libvpx-vp9".into(), "prores422" | "prores4444" => return "prores_ks".into(), _ => return "ffv1".into() };
    if gpu {
        for suffix in ["nvenc", "amf", "qsv", "videotoolbox"] {
            let name = format!("{family}_{suffix}");
            let args = s(&["-v", "error", "-f", "lavfi", "-i", &format!("color=s={w}x{h}:d=0.2"), "-pix_fmt", "yuv420p", "-c:v", &name, "-f", "null", "-"]);
            if run("ffmpeg", &args).is_ok() { return name; }
        }
    }
    if codec == "av1" && run("ffmpeg", &s(&["-hide_banner", "-h", "encoder=libsvtav1"])).map(|t| t.contains("Encoder libsvtav1")).unwrap_or(false) { return "libsvtav1".into(); }
    cpu.into()
}

/// Seperti `run`, tetapi proses dihentikan begitu `stop` bernilai benar.
pub fn run_until(name: &str, args: &[String], stop: &dyn Fn() -> bool) -> Result<(), String> {
    let mut child = quiet(&mut Command::new(bin(name))).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{name} tidak bisa dijalankan: {e}"))?;
    let mut pipe = child.stderr.take().unwrap();
    let err = std::thread::spawn(move || { let mut t = String::new(); let _ = pipe.read_to_string(&mut t); t });
    loop {
        if stop() { let _ = child.kill(); let _ = child.wait(); return Err("Dibatalkan".into()); }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return if status.success() { Ok(()) } else { Err(format!("FFmpeg gagal: {}", err.join().unwrap_or_default().chars().take(1500).collect::<String>())) };
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

pub fn concat(list: &Path, out: &Path, stop: &dyn Fn() -> bool, extra: &[&str]) -> Result<(), String> {
    let mut a = s(&["-y", "-v", "error", "-f", "concat", "-safe", "0", "-i"]);
    a.push(list.to_string_lossy().into_owned());
    a.extend(s(extra));
    a.push(out.to_string_lossy().into_owned());
    run_until("ffmpeg", &a, stop)
}

/// Seperti `concat`, lalu waktunya dikali `skala` tanpa encode ulang (untuk encoder yang dijalankan pada FPS lebih rendah).
/// Dua langkah: pengali waktu langsung pada masukan concat membuang frame di sambungan.
pub fn concat_scaled(list: &Path, out: &Path, stop: &dyn Fn() -> bool, extra: &[&str], skala: f64) -> Result<(), String> {
    if skala == 1.0 { return concat(list, out, stop, extra); }
    let ext = out.extension().and_then(|x| x.to_str()).unwrap_or("mp4");
    let sementara = list.with_file_name(format!("gabung.{ext}"));
    // 144000 habis dibagi 60, 120, dan 144, jadi waktu hasil perkalian tetap bulat.
    let mut satu = extra.to_vec();
    satu.extend(["-video_track_timescale", "144000"]);
    concat(list, &sementara, stop, &satu)?;
    // Waktu diubah di paket, bukan dengan -itsscale: daftar sunting MP4 tidak ikut diskalakan dan memotong frame awal.
    let mut a = s(&["-y", "-v", "error", "-i"]);
    a.push(sementara.to_string_lossy().into_owned());
    a.extend(s(&satu));
    a.extend(s(&["-bsf:v", &format!("setts=pts=PTS*{skala:.10}:dts=DTS*{skala:.10}:duration=DURATION*{skala:.10}")]));
    a.push(out.to_string_lossy().into_owned());
    let hasil = run_until("ffmpeg", &a, stop);
    let _ = std::fs::remove_file(sementara);
    hasil
}

#[cfg(test)]
mod tests {
    use super::*;
    /// S-03: tahap "Gabung" harus bisa dibatalkan.
    #[test] fn proses_dibatalkan_segera() {
        if run("ffmpeg", &s(&["-version"])).is_err() { return; }
        let start = std::time::Instant::now();
        let r = run_until("ffmpeg", &s(&["-v", "error", "-re", "-f", "lavfi", "-i", "testsrc=d=60", "-f", "null", "-"]), &|| start.elapsed().as_millis() > 300);
        assert_eq!(r, Err("Dibatalkan".to_string()));
        assert!(start.elapsed().as_secs() < 5);
    }
}

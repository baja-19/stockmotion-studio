//! Worker penggambar: Edge/Chrome headless yang dikendalikan lewat DevTools Protocol.
use base64::Engine;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tungstenite::{stream::MaybeTlsStream, Message, WebSocket};

pub fn quiet(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c
}

pub fn find_browser() -> Result<PathBuf, String> {
    if let Ok(p) = std::env::var("SM_BROWSER") { return Ok(p.into()); }
    let mut list: Vec<PathBuf> = vec![];
    for var in ["ProgramFiles(x86)", "ProgramFiles", "LocalAppData"] {
        if let Ok(base) = std::env::var(var) {
            list.push(PathBuf::from(&base).join("Google/Chrome/Application/chrome.exe"));
            list.push(PathBuf::from(&base).join("Microsoft/Edge/Application/msedge.exe"));
        }
    }
    for p in ["/usr/bin/google-chrome", "/usr/bin/chromium", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"] { list.push(p.into()); }
    list.into_iter().find(|p| p.exists()).ok_or_else(|| "Chrome atau Edge tidak ditemukan. Atur variabel SM_BROWSER.".into())
}

/// Tutup browser yatim: milik proses aplikasi yang sudah mati (misalnya dihentikan paksa).
pub fn sweep() {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::All, true, sysinfo::ProcessRefreshKind::new().with_cmd(sysinfo::UpdateKind::Always));
    for p in sys.processes().values() {
        let owner = p.cmd().iter().find_map(|a| { let a = a.to_string_lossy(); if !a.starts_with("--user-data-dir=") { return None; } a.split("sm-browser-").nth(1)?.split('-').next()?.parse::<u32>().ok() });
        if owner.is_some_and(|pid| sys.process(sysinfo::Pid::from_u32(pid)).is_none()) { p.kill(); }
    }
}

pub struct Spec { pub url: String, pub width: u32, pub height: u32, pub scale: f64, pub alpha: bool }

pub struct Worker { child: Child, ws: WebSocket<MaybeTlsStream<TcpStream>>, session: String, id: u64, profile: PathBuf, fast: bool, software: bool, alpha: bool, pub timing: Timing }

/// Total waktu per tahap (detik) untuk satu worker.
#[derive(Default, Clone, Copy)]
pub struct Timing { pub draw: f64, pub grab: f64, pub transfer: f64, pub frames: u64 }

pub struct Info { pub contract: bool, pub scripted: bool, pub duration: Option<f64>, pub risks: Vec<String> }

static SERIAL: AtomicU64 = AtomicU64::new(0);
static IDLE: Mutex<Vec<(Instant, Worker)>> = Mutex::new(Vec::new());

/// Tutup semua browser yang menganggur (dipanggil saat aplikasi atau CLI selesai).
pub fn drain() { let all: Vec<(Instant, Worker)> = IDLE.lock().unwrap().drain(..).collect(); drop(all); }

fn gpu_flags(software: bool) -> &'static [&'static str] {
    if software { &["--disable-gpu", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] }
    else { &["--enable-gpu", "--ignore-gpu-blocklist", "--enable-gpu-rasterization"] }
}

/// Flag Chrome tambahan dari SM_BROWSER_ARGS (dipisah spasi), misalnya Vulkan di Colab.
/// Diabaikan pada mode CPU Only.
fn extra_flags(software: bool, value: &str) -> Vec<String> {
    if software { vec![] } else { value.split_whitespace().filter(|f| f.starts_with("--")).map(String::from).collect() }
}

fn errors(v: &Value) -> Result<(), String> {
    let list: Vec<&str> = v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
    if list.is_empty() { Ok(()) } else { Err(format!("Kode error: {}", list.join(" | "))) }
}

impl Worker {
    /// Pakai browser yang masih hangat bila ada; halaman selalu dimuat ulang sehingga keadaan bersih.
    /// `software` = CPU Only: gambar frame tanpa GPU. Browser hanya dipakai ulang bila modenya sama.
    pub fn open(spec: &Spec, fast: bool, software: bool) -> Result<Worker, String> {
        loop {
            let idle = { let mut l = IDLE.lock().unwrap(); l.iter().rposition(|x| x.1.software == software).map(|i| l.remove(i)) };
            let Some((_, mut w)) = idle else { break };
            if w.load(spec, fast).is_ok() { return Ok(w); }
        }
        let mut w = Worker::launch(software)?;
        w.load(spec, fast)?;
        Ok(w)
    }

    /// Kembalikan browser yang sehat untuk dipakai lagi (ditutup bila menganggur 30 detik).
    pub fn release(self) {
        static REAPER: std::sync::Once = std::sync::Once::new();
        REAPER.call_once(|| { std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_secs(5));
            let old: Vec<(Instant, Worker)> = { let mut l = IDLE.lock().unwrap(); let (keep, old) = l.drain(..).partition(|x| x.0.elapsed() < Duration::from_secs(30)); *l = keep; old };
            drop(old);
        }); });
        let mut l = IDLE.lock().unwrap();
        if l.len() < 6 { l.push((Instant::now(), self)); }
    }

    fn launch(software: bool) -> Result<Worker, String> {
        let profile = std::env::temp_dir().join(format!("sm-browser-{}-{}", std::process::id(), SERIAL.fetch_add(1, Ordering::SeqCst)));
        let mut cmd = Command::new(find_browser()?);
        cmd.args(["--headless=new", "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", "--mute-audio", "--hide-scrollbars",
            "--force-color-profile=srgb", "--disable-background-timer-throttling", "--disable-renderer-backgrounding",
            "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", "--disable-background-networking", "--no-proxy-server", "--disable-component-update"]);
        cmd.args(gpu_flags(software));
        cmd.args(extra_flags(software, &std::env::var("SM_BROWSER_ARGS").unwrap_or_default()));
        if std::env::var("SM_NO_SANDBOX").is_ok() { cmd.arg("--no-sandbox"); }
        cmd.arg(format!("--user-data-dir={}", profile.display())).arg("about:blank").stdout(Stdio::null()).stderr(Stdio::piped());
        let mut child = quiet(&mut cmd).spawn().map_err(|e| format!("Gagal menjalankan browser: {e}"))?;
        let err = child.stderr.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || for line in BufReader::new(err).lines().map_while(Result::ok) {
            if let Some(u) = line.split("DevTools listening on ").nth(1) { let _ = tx.send(u.trim().to_string()); }
        });
        let ws_url = match rx.recv_timeout(Duration::from_secs(30)) { Ok(u) => u, Err(_) => { let _ = child.kill(); return Err("Browser tidak merespons".into()); } };
        let (ws, _) = tungstenite::client::connect_with_config(&ws_url, Some(tungstenite::protocol::WebSocketConfig { max_message_size: None, max_frame_size: None, ..Default::default() }), 0).map_err(|e| e.to_string())?;
        if let MaybeTlsStream::Plain(s) = ws.get_ref() { let _ = s.set_read_timeout(Some(Duration::from_secs(120))); let _ = s.set_nodelay(true); }
        let mut w = Worker { child, ws, session: String::new(), id: 0, profile, fast: false, software, alpha: false, timing: Timing::default() };
        let t = w.call("Target.createTarget", json!({"url": "about:blank"}))?;
        let a = w.call("Target.attachToTarget", json!({"targetId": t["targetId"], "flatten": true}))?;
        w.session = a["sessionId"].as_str().ok_or("sesi browser gagal")?.to_string();
        w.call("Page.enable", json!({}))?;
        Ok(w)
    }

    fn load(&mut self, spec: &Spec, fast: bool) -> Result<(), String> {
        self.fast = fast && !spec.alpha;
        self.alpha = spec.alpha;
        self.timing = Timing::default();
        self.call("Emulation.setDeviceMetricsOverride", json!({"width": spec.width, "height": spec.height, "deviceScaleFactor": spec.scale, "mobile": false}))?;
        let bg = if spec.alpha { json!({"color": {"r":0,"g":0,"b":0,"a":0}}) } else { json!({}) };
        self.call("Emulation.setDefaultBackgroundColorOverride", bg)?;
        self.call("Page.navigate", json!({"url": spec.url}))?;
        // Alamat ikut diperiksa agar halaman lama tidak dianggap sudah siap.
        let ready = format!("location.href === {} && typeof window.__motion === 'object' && document.readyState === 'complete' ? '1' : ''", json!(spec.url));
        for _ in 0..1200 {
            if self.eval(&ready).map(|v| v == "1").unwrap_or(false) { return Ok(()); }
            std::thread::sleep(Duration::from_millis(25));
        }
        Err("Halaman animasi tidak selesai dimuat".into())
    }

    /// Uji di dalam browser: waktu JPEG (jalur sekarang) dibanding WebCodecs.
    pub fn bench(&mut self, frames: u32) -> Result<Value, String> {
        serde_json::from_str(&self.eval(&format!("window.__motion.bench({frames})"))?).map_err(|e| e.to_string())
    }

    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.id += 1;
        let mut msg = json!({"id": self.id, "method": method, "params": params});
        if !self.session.is_empty() { msg["sessionId"] = json!(self.session); }
        self.ws.send(Message::Text(msg.to_string())).map_err(|e| e.to_string())?;
        loop {
            let m = self.ws.read().map_err(|e| format!("Browser tidak merespons: {e}"))?;
            let Message::Text(t) = m else { continue };
            let v: Value = serde_json::from_str(&t).map_err(|e| e.to_string())?;
            if v["id"].as_u64() != Some(self.id) { continue; }
            if let Some(e) = v.get("error") { return Err(format!("{method}: {}", e["message"])); }
            return Ok(v["result"].clone());
        }
    }

    fn eval(&mut self, expr: &str) -> Result<String, String> {
        let r = self.call("Runtime.evaluate", json!({"expression": expr, "awaitPromise": true, "returnByValue": true}))?;
        if let Some(e) = r.get("exceptionDetails") { return Err(format!("Kode error: {}", e["text"])); }
        Ok(r["result"]["value"].as_str().unwrap_or("").to_string())
    }

    pub fn info(&mut self) -> Result<Info, String> {
        let v: Value = serde_json::from_str(&self.eval("window.__motion.info()")?).map_err(|e| e.to_string())?;
        errors(&v["errors"])?;
        let risks = v["risks"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        Ok(Info { contract: v["contract"] == true, scripted: v["scripted"] == true, duration: v["duration"].as_f64().filter(|d| *d > 0.0), risks })
    }

    pub fn gpu(&mut self) -> String { self.eval("window.__motion.gpu()").unwrap_or_else(|_| "tidak diketahui".into())
    }

    pub fn seek(&mut self, t: f64) -> Result<(), String> {
        let r = self.eval(&format!("window.__motion.seek({t})"))?;
        errors(&serde_json::from_str(&r).unwrap_or(Value::Null))
    }

    /// K-02: true bila halaman bisa mengubah canvas ke NV12 di GPU.
    pub fn nv12_ready(&mut self) -> Result<bool, String> { Ok(self.eval("window.__motion.nv12Siap()")? == "1") }

    /// Gambar frame t; halaman mengirim NV12 ke `alamat` sambil frame berikutnya digambar.
    pub fn nv12(&mut self, t: f64, alamat: &str) -> Result<(), String> {
        let start = Instant::now();
        let v = self.nv12_reply(&format!("window.__motion.nv12({t}, {})", json!(alamat)))?;
        let (draw, grab) = (v["draw"].as_f64().unwrap_or(0.0) / 1000.0, v["grab"].as_f64().unwrap_or(0.0) / 1000.0);
        self.timing.draw += draw;
        self.timing.grab += grab;
        self.timing.transfer += (start.elapsed().as_secs_f64() - draw - grab).max(0.0);
        self.timing.frames += 1;
        Ok(())
    }

    /// Tunggu kiriman terakhir selesai.
    pub fn nv12_done(&mut self) -> Result<(), String> { self.nv12_reply("window.__motion.nv12Selesai()").map(drop) }

    fn nv12_reply(&mut self, expr: &str) -> Result<Value, String> {
        let v: Value = serde_json::from_str(&self.eval(expr)?).map_err(|e| e.to_string())?;
        errors(&v["e"])?;
        match v["k"].as_str() { Some(k) => Err(format!("NV12: {k}")), None => Ok(v) }
    }

    /// Gambar satu frame pada waktu t. Hasilnya JPEG (mode cepat) atau PNG.
    pub fn frame(&mut self, t: f64) -> Result<Vec<u8>, String> {
        let b64 = base64::engine::general_purpose::STANDARD;
        let start = std::time::Instant::now();
        let draw;
        let mut grab = 0.0;
        let mut image = None;
        if self.fast {
            let v: Value = serde_json::from_str(&self.eval(&format!("window.__motion.frame({t})"))?).map_err(|e| e.to_string())?;
            errors(&v["e"])?;
            draw = v["draw"].as_f64().unwrap_or(0.0) / 1000.0;
            if let Some(d) = v["d"].as_str() { grab = v["grab"].as_f64().unwrap_or(0.0) / 1000.0; image = Some(b64.decode(d).map_err(|e| e.to_string())?); }
        } else {
            self.seek(t)?;
            draw = start.elapsed().as_secs_f64();
        }
        let image = match image {
            Some(i) => i,
            None => {
                let shot = std::time::Instant::now();
                let p = if self.fast && !self.alpha { json!({"format": "jpeg", "quality": 97, "optimizeForSpeed": true}) } else { json!({"format": "png", "optimizeForSpeed": true, "captureBeyondViewport": false}) };
                let r = self.call("Page.captureScreenshot", p)?;
                let i = b64.decode(r["data"].as_str().unwrap_or("")).map_err(|e| e.to_string())?;
                grab = shot.elapsed().as_secs_f64();
                i
            }
        };
        self.timing.draw += draw;
        self.timing.grab += grab;
        self.timing.transfer += (start.elapsed().as_secs_f64() - draw - grab).max(0.0);
        self.timing.frames += 1;
        Ok(image)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.session.clear();
        let _ = self.ws.send(Message::Text(json!({"id": 999999, "method": "Browser.close"}).to_string()));
        std::thread::sleep(Duration::from_millis(200));
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}

#[cfg(test)]
mod tes_mode_gambar {
    #[test] fn cpu_only_tanpa_gpu() {
        assert!(super::gpu_flags(true).contains(&"--disable-gpu") && !super::gpu_flags(true).contains(&"--enable-gpu"));
        assert!(super::gpu_flags(false).contains(&"--enable-gpu"));
    }
    #[test] fn flag_tambahan_hanya_saat_memakai_gpu() {
        assert_eq!(super::extra_flags(false, " --use-angle=vulkan  file.html --enable-features=Vulkan "), ["--use-angle=vulkan", "--enable-features=Vulkan"]);
        assert!(super::extra_flags(true, "--use-angle=vulkan").is_empty() && super::extra_flags(false, "").is_empty());
    }
}

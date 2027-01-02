//! Server lokal (127.0.0.1) untuk dokumen animasi dan pemutaran video aset.
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Request, Response, Server};

#[derive(Default)]
struct Store { docs: HashMap<String, String>, media: HashMap<String, PathBuf>, projects: HashMap<String, PathBuf>,
    /// K-02: penerima frame mentah, satu per potongan.
    frames: HashMap<String, SyncSender<Vec<u8>>> }

#[derive(Clone)]
pub struct Local { pub port: u16, store: Arc<Mutex<Store>>, next: Arc<AtomicU64> }

fn h(k: &str, v: &str) -> Header { Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap() }

fn page(code: &str) -> String {
    let boot = "<meta charset=\"utf-8\"><style>html,body{margin:0;width:100%;height:100%;overflow:hidden}canvas{display:block}</style><script src=\"/runtime.js\"></script>";
    // Sisipan ada di baris 1 agar nomor baris error tetap sama.
    if !code.trim_start().starts_with('<') { return format!("<!doctype html>{boot}<body><canvas id=\"c\"></canvas><script>{code}\n</script>"); }
    let low = code.to_ascii_lowercase();
    for tag in ["<head>", "<head ", "<html", "<!doctype"] {
        if let Some(i) = low.find(tag) {
            if let Some(j) = low[i..].find('>') { let k = i + j + 1; return format!("{}{}{}", &code[..k], boot, &code[k..]); }
        }
    }
    format!("{boot}{code}")
}

/// Jenis berkas yang boleh ada di folder proyek.
pub fn asset_type(p: &std::path::Path) -> Option<&'static str> {
    Some(match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "js" => "text/javascript", "css" => "text/css", "json" => "application/json", "svg" => "image/svg+xml", "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg", "webp" => "image/webp", "gif" => "image/gif", "woff" => "font/woff", "woff2" => "font/woff2", "ttf" => "font/ttf", "otf" => "font/otf",
        _ => return None,
    })
}

/// Berkas di dalam folder proyek; alamat yang keluar dari folder ditolak.
pub fn project_file(dir: &std::path::Path, url_path: &str) -> Option<(PathBuf, &'static str)> {
    let mut bytes = vec![];
    let raw = url_path.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        match (raw[i], url_path.get(i + 1..i + 3).and_then(|x| u8::from_str_radix(x, 16).ok())) {
            (b'%', Some(v)) => { bytes.push(v); i += 3; }
            (c, _) => { bytes.push(c); i += 1; }
        }
    }
    let path = std::fs::canonicalize(dir.join(String::from_utf8(bytes).ok()?)).ok()?;
    if !path.starts_with(std::fs::canonicalize(dir).ok()?) || !path.is_file() { return None; }
    let kind = asset_type(&path)?;
    Some((path, kind))
}

impl Local {
    pub fn start() -> Result<Local, String> {
        let server = Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
        let port = server.server_addr().to_ip().ok_or("alamat server tidak dikenal")?.port();
        let store = Arc::new(Mutex::new(Store::default()));
        let s2 = store.clone();
        std::thread::spawn(move || for req in server.incoming_requests() { let s = s2.clone(); std::thread::spawn(move || serve(req, s, port)); });
        Ok(Local { port, store, next: Arc::new(AtomicU64::new(std::process::id() as u64 * 7919)) })
    }
    /// Acak, agar halaman lain tidak bisa menebak alamat dokumen.
    fn id(&self) -> String {
        use std::hash::{BuildHasher, Hasher};
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(self.next.fetch_add(1, Ordering::SeqCst));
        format!("{:016x}", h.finish())
    }
    /// Dokumen dengan folder proyek: berkas di folder itu bisa dipanggil dengan alamat relatif.
    pub fn add(&self, code: &str, project: &str) -> String {
        let id = self.add_doc(code);
        if !project.is_empty() { if let Ok(dir) = std::fs::canonicalize(project) { self.store.lock().unwrap().projects.insert(id.clone(), dir); } }
        id
    }
    pub fn add_doc(&self, code: &str) -> String { let id = self.id(); self.store.lock().unwrap().docs.insert(id.clone(), page(code)); id }
    pub fn drop_doc(&self, id: &str) { let mut s = self.store.lock().unwrap(); s.docs.remove(id); s.projects.remove(id); }
    /// Alamat sekali pakai untuk kiriman frame mentah dari halaman. Acak seperti alamat dokumen.
    pub fn add_frames(&self, tx: SyncSender<Vec<u8>>) -> (String, String) {
        let id = self.id();
        self.store.lock().unwrap().frames.insert(id.clone(), tx);
        let url = format!("http://127.0.0.1:{}/nv12/{id}", self.port);
        (id, url)
    }
    pub fn drop_frames(&self, id: &str) { self.store.lock().unwrap().frames.remove(id); }
    pub fn add_media(&self, path: PathBuf) -> String {
        // ID tetap per berkas, jadi memuat ulang daftar tidak menambah entri.
        let id = { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); path.hash(&mut h); format!("m{:x}", h.finish()) }; self.store.lock().unwrap().media.insert(id.clone(), path); format!("http://127.0.0.1:{}/media/{id}", self.port) }
    pub fn url(&self, id: &str, seed: u32, w: u32, h: u32) -> String { format!("{}?seed={seed}&w={w}&h={h}", self.base(id)) }
    pub fn base(&self, id: &str) -> String {
        let slash = if self.store.lock().unwrap().projects.contains_key(id) { "/" } else { "" };
        format!("http://127.0.0.1:{}/doc/{id}{slash}", self.port)
    }
}

pub fn mime(p: &std::path::Path) -> &'static str {
    match p.extension().and_then(|x| x.to_str()).map(|x| x.to_ascii_lowercase()).as_deref() {
        Some("mp4") => "video/mp4", Some("mov") => "video/quicktime", Some("webm") => "video/webm", Some("gif") => "image/gif",
        Some("jpg") | Some("jpeg") => "image/jpeg", Some("png") => "image/png", _ => "application/octet-stream",
    }
}

fn serve(mut req: Request, store: Arc<Mutex<Store>>, port: u16) {
    let url = req.url().split('?').next().unwrap_or("").to_string();
    if let Some(id) = url.strip_prefix("/nv12/") {
        let tx = store.lock().unwrap().frames.get(id).cloned();
        let mut isi = Vec::with_capacity(req.body_length().unwrap_or(0).min(64 << 20));
        // send memblokir saat antrean penuh, jadi halaman ikut menunggu (memori terbatas).
        let ok = tx.is_some_and(|tx| req.as_reader().take(256 << 20).read_to_end(&mut isi).is_ok() && tx.send(isi).is_ok());
        let _ = req.respond(Response::empty(if ok { 200 } else { 410 }));
    } else if url == "/runtime.js" {
        let _ = req.respond(Response::from_string(include_str!("runtime.js")).with_header(h("content-type", "text/javascript")));
    } else if let Some(rest) = url.strip_prefix("/doc/") {
        let (id, file) = rest.split_once('/').unwrap_or((rest, ""));
        let (doc, dir) = { let s = store.lock().unwrap(); (s.docs.get(id).cloned(), s.projects.get(id).cloned()) };
        if !file.is_empty() {
            match dir.and_then(|d| project_file(&d, file)) {
                Some((path, kind)) => match File::open(path) {
                    Ok(f) => { let _ = req.respond(Response::from_file(f).with_header(h("content-type", kind)).with_header(h("access-control-allow-origin", "null"))); }
                    Err(_) => { let _ = req.respond(Response::empty(404)); }
                },
                None => { let _ = req.respond(Response::empty(404)); }
            }
            return;
        }
        let me = format!("http://127.0.0.1:{port}");
        let extra = if dir.is_some() { me.as_str() } else { "" };
        // K-02: hanya mesin Linux yang boleh mengirim frame, dan hanya ke server ini.
        let kirim = if cfg!(feature = "app") { String::new() } else { format!("; connect-src {me}/nv12/") };
        match doc {
            Some(d) => { let _ = req.respond(Response::from_string(d).with_header(h("content-type", "text/html; charset=utf-8"))
                .with_header(h("content-security-policy", &format!("default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' {me}; style-src 'unsafe-inline' {extra}; img-src data: blob: {extra}; font-src data: {extra}{kirim}")))); }
            None => { let _ = req.respond(Response::empty(404)); }
        }
    } else if let Some(id) = url.strip_prefix("/media/") {
        let path = store.lock().unwrap().media.get(id).cloned();
        let kind = path.as_deref().map(mime).unwrap_or("application/octet-stream");
        let Some(Ok(mut f)) = path.map(File::open) else { let _ = req.respond(Response::empty(404)); return; };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        let range = req.headers().iter().find(|x| x.field.equiv("Range")).map(|x| x.value.as_str().to_string());
        let (mut a, mut b) = (0u64, len.saturating_sub(1));
        if let Some((x, y)) = range.as_deref().and_then(|r| r.strip_prefix("bytes=")).and_then(|r| r.split_once('-')) {
            a = x.parse().unwrap_or(0); if let Ok(v) = y.parse::<u64>() { b = v.min(b); }
        }
        if a > b || f.seek(SeekFrom::Start(a)).is_err() { let _ = req.respond(Response::empty(416)); return; }
        let n = b - a + 1;
        let headers = vec![h("content-type", kind), h("accept-ranges", "bytes"), h("content-range", &format!("bytes {a}-{b}/{len}"))];
        let _ = req.respond(Response::new(tiny_http::StatusCode(if range.is_some() { 206 } else { 200 }), headers, f.take(n), Some(n as usize), None));
    } else {
        let _ = req.respond(Response::empty(404));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn media_id_tetap_dan_tipe_benar() {
        let l = Local::start().unwrap();
        assert_eq!(l.add_media("a.mp4".into()), l.add_media("a.mp4".into()));
        assert_eq!(mime(std::path::Path::new("x.WEBM")), "video/webm");
    }
    #[test] fn folder_proyek_tidak_bisa_ditembus() {
        let root = std::env::temp_dir().join(format!("sm-proj-{}", std::process::id()));
        std::fs::create_dir_all(root.join("p/img")).unwrap();
        for f in ["p/img/a b.png", "p/catatan.txt", "rahasia.js"] { std::fs::write(root.join(f), "x").unwrap(); }
        let p = root.join("p");
        assert!(project_file(&p, "img/a%20b.png").is_some());
        for bad in ["../rahasia.js", "%2e%2e/rahasia.js", "catatan.txt", "img", "/etc/passwd"] { assert!(project_file(&p, bad).is_none(), "{bad}"); }
        std::fs::remove_dir_all(root).unwrap();
    }
}

//! Fitur versi 5: daftar siap unggah, koleksi, proyek multi-berkas, paket pindah laptop, dan pengukuran.
use crate::app::{blocking, S};
use crate::browser::{Spec, Worker};
use crate::engine::{self, Settings};
use crate::ffmpeg::{self, s};
use crate::server::asset_type;
use base64::Engine;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

/* ---------- P-01 catatan performa ---------- */
static START: OnceLock<Instant> = OnceLock::new();
pub fn started() { START.get_or_init(Instant::now); }
pub fn perf(data: &Path, mut entry: Value) {
    let file = data.join("perf.jsonl");
    entry["pada"] = json!(crate::app::now_ms() / 1000);
    let mut lines: Vec<String> = std::fs::read_to_string(&file).unwrap_or_default().lines().map(String::from).collect();
    lines.push(entry.to_string());
    let from = lines.len().saturating_sub(200);
    let _ = std::fs::write(file, lines[from..].join("\n") + "\n");
}
/// Dipanggil antarmuka saat siap dipakai; hanya pertama kali yang dicatat.
#[tauri::command]
pub fn ready(app: S) {
    static ONCE: OnceLock<()> = OnceLock::new();
    if ONCE.set(()).is_ok() { if let Some(t) = START.get() { perf(&app.data, json!({"jenis": "buka", "total": t.elapsed().as_secs_f64()})); } }
}
#[tauri::command]
pub fn perf_read(app: S) -> Vec<Value> {
    std::fs::read_to_string(app.data.join("perf.jsonl")).unwrap_or_default().lines().rev().take(30).filter_map(|l| serde_json::from_str(l).ok()).collect()
}
/// P-02: bandingkan jalur JPEG sekarang dengan WebCodecs, dan waktu penuh sampai frame tiba di Rust.
#[tauri::command]
pub async fn bench(app: S<'_>, settings: Settings) -> Result<Value, String> {
    let a = app.inner().clone();
    blocking(move || {
        let _h = a.heavy.try_lock().map_err(|_| "Sedang merender.")?;
        let st = engine::normalize(&settings)?;
        let id = a.local.add(&st.code, &st.project_dir);
        let result = (|| {
            let spec = Spec { url: a.local.url(&id, st.seed, st.width, st.height), width: st.width, height: st.height, scale: 1.0, alpha: false };
            let t0 = Instant::now();
            let mut w = Worker::open(&spec, true, false)?;
            w.info()?;
            let open = t0.elapsed().as_secs_f64();
            let mut v = w.bench(30)?;
            let t1 = Instant::now();
            for i in 0..30 { w.frame(i as f64 / 30.0)?; }
            v["pipelineMs"] = json!(t1.elapsed().as_secs_f64() * 1000.0 / 30.0);
            v["bukaDtk"] = json!(open);
            w.release();
            Ok(v)
        })();
        a.local.drop_doc(&id);
        result
    }).await
}

/* ---------- pratinjau galeri (N-02) ---------- */
#[tauri::command]
pub fn preview_doc(app: S, code: String) -> String { let id = app.local.add_doc(&code); app.local.base(&id) }
#[tauri::command]
pub fn preview_drop(app: S, urls: Vec<String>) { for u in urls { if let Some(id) = u.rsplit('/').find(|x| !x.is_empty()) { app.local.drop_doc(id); } } }

/* ---------- N-07 daftar siap unggah ---------- */
#[derive(Serialize)]
pub struct Item { pub label: String, pub state: &'static str }
#[derive(Default)]
pub struct Media { pub codec: String, pub width: u32, pub height: u32, pub fps: f64, pub seconds: f64, pub bytes: u64 }
pub struct Meta<'a> { pub name: &'a str, pub title: &'a str, pub keywords: &'a str, pub category: &'a str, pub quality: &'a str, pub ai: bool }

/// Pemeriksaan teknis memakai syarat preset Adobe Stock di aplikasi ini; sisanya harus dinilai sendiri.
pub fn ready_list(m: &Media, meta: &Meta) -> Vec<Item> {
    let mut out = vec![];
    let mut add = |ok: bool, label: String| out.push(Item { label, state: if ok { "ok" } else { "gagal" } });
    let keys = meta.keywords.split(',').filter(|k| !k.trim().is_empty()).count();
    let title = meta.title.trim().chars().count();
    add(meta.name.chars().count() <= engine::NAME_LIMIT, format!("Nama file maksimal 30 karakter ({})", meta.name.chars().count()));
    add((1..=70).contains(&title), format!("Judul 1–70 karakter ({title})"));
    add((5..=50).contains(&keys), format!("Keyword 5–50 ({keys})"));
    add(!meta.category.trim().is_empty(), "Kategori dipilih".into());
    let ext = meta.name.rsplit('.').next().unwrap_or("").to_lowercase();
    add(["mp4", "mov"].contains(&ext.as_str()) && ["h264", "prores"].contains(&m.codec.as_str()), format!("Format MP4/MOV H.264 atau ProRes ({} {})", ext, m.codec));
    add(crate::check::resolution_ok(m.width, m.height), format!("Resolusi 1080p sampai 4096×2304 ({}×{})", m.width, m.height));
    add([23.98, 24.0, 25.0, 29.97, 30.0, 50.0, 59.94, 60.0].iter().any(|f| (m.fps - f).abs() < 0.01), format!("FPS sesuai ({:.2})", m.fps));
    add((4.95..=60.05).contains(&m.seconds), format!("Durasi 5–60 detik ({:.1})", m.seconds));
    add(m.bytes <= 3_900_000_000, format!("Ukuran maksimal 3,9 GB ({:.2} GB)", m.bytes as f64 / 1e9));
    if meta.quality.is_empty() { out.push(Item { label: "Kualitas belum diperiksa".into(), state: "cek" }); }
    else { let clean = meta.quality.starts_with("Tidak ada"); out.push(Item { label: if clean { "Tidak ada temuan kualitas otomatis".into() } else { format!("Temuan: {}", meta.quality.replace('\n', "; ")) }, state: if clean { "ok" } else { "gagal" } }); }
    if meta.ai { out.push(Item { label: "Centang label AI generatif di portal".into(), state: "cek" }); }
    for label in ["Sudah ditonton penuh", "Tidak ada merek, logo, karakter, atau orang yang dikenali"] { out.push(Item { label: label.into(), state: "cek" }); }
    out
}
fn media(path: &Path) -> Result<Media, String> {
    let mut a = s(&["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=codec_name,width,height,r_frame_rate:format=duration,size", "-of", "json"]);
    a.push(path.to_string_lossy().into_owned());
    let v: Value = serde_json::from_str(&ffmpeg::run("ffprobe", &a)?).map_err(|e| e.to_string())?;
    let st = &v["streams"][0];
    let rate = st["r_frame_rate"].as_str().unwrap_or("0/1");
    let (n, d) = rate.split_once('/').unwrap_or((rate, "1"));
    Ok(Media { codec: st["codec_name"].as_str().unwrap_or("").into(), width: st["width"].as_u64().unwrap_or(0) as u32, height: st["height"].as_u64().unwrap_or(0) as u32,
        fps: n.parse::<f64>().unwrap_or(0.0) / d.parse::<f64>().unwrap_or(1.0).max(1.0),
        seconds: v["format"]["duration"].as_str().and_then(|x| x.parse().ok()).unwrap_or(0.0), bytes: v["format"]["size"].as_str().and_then(|x| x.parse().ok()).unwrap_or(0) })
}
#[tauri::command]
pub async fn checklist(app: S<'_>, id: i64) -> Result<Vec<Item>, String> {
    let a = app.inner().clone();
    blocking(move || {
        let (name, path, title, keywords, category, quality, ai): (String, String, String, String, String, String, bool) =
            a.db.with(|c| c.query_row("SELECT name,path,title,keywords,category,quality,ai FROM assets WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))))?;
        let m = media(Path::new(&path)).unwrap_or_default();
        Ok(ready_list(&m, &Meta { name: &name, title: &title, keywords: &keywords, category: &category, quality: &quality, ai }))
    }).await
}

/* ---------- N-08 koleksi dan tag, N-09 pendapatan per tema ---------- */
#[tauri::command]
pub fn organize(app: S, ids: Vec<i64>, collection: Option<String>, tags: String, replace_tags: bool) -> Result<(), String> {
    for id in ids {
        app.db.with(|c| {
            if let Some(name) = &collection { c.execute("UPDATE assets SET collection=? WHERE id=?", params![name.trim(), id])?; }
            if replace_tags || !tags.trim().is_empty() {
                let old: String = c.query_row("SELECT tags FROM assets WHERE id=?", [id], |r| r.get(0))?;
                c.execute("UPDATE assets SET tags=? WHERE id=?", params![crate::studio::merge_keywords(if replace_tags { "" } else { &old }, &tags), id])?;
            }
            Ok(())
        })?;
    }
    Ok(())
}
#[tauri::command]
pub fn collections(app: S) -> Result<Vec<String>, String> {
    app.db.with(|c| c.prepare("SELECT DISTINCT collection FROM assets WHERE collection<>'' ORDER BY collection COLLATE NOCASE")?.query_map([], |r| r.get(0))?.collect())
}
/// Tema = koleksi aset; bila kosong, tag pertamanya.
pub fn themes_of(c: &rusqlite::Connection) -> rusqlite::Result<Vec<(String, f64)>> {
    c.prepare("SELECT theme, SUM(amount) FROM (SELECT s.amount, COALESCE((SELECT COALESCE(NULLIF(a.collection,''), NULLIF(TRIM(substr(a.tags,1,instr(a.tags||',',',')-1)),'')) FROM assets a WHERE a.name=s.name OR (a.title<>'' AND a.title=s.name) LIMIT 1), '(tanpa koleksi)') AS theme FROM sales s) GROUP BY theme ORDER BY 2 DESC LIMIT 12")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
}
#[tauri::command]
pub fn themes(app: S) -> Result<Vec<(String, f64)>, String> { app.db.with(themes_of) }

/* ---------- N-01 proyek multi-berkas, N-11 paket pindah laptop ---------- */
#[tauri::command]
pub fn open_project(dir: String) -> Result<String, String> {
    std::fs::read_to_string(Path::new(&dir).join("index.html")).map_err(|_| "Folder proyek harus berisi index.html".to_string())
}
#[tauri::command]
pub fn save_project(dir: String, code: String) -> Result<(), String> {
    let p = Path::new(&dir);
    if !p.is_dir() { return Err("Folder proyek tidak ada".into()); }
    std::fs::write(p.join("index.html"), code).map_err(|e| e.to_string())
}
#[derive(Serialize, Deserialize)]
struct Package { format: String, settings: Settings, files: Vec<(String, String)> }
const PACKAGE_LIMIT: u64 = 300_000_000;

fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 6 { return; }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (p, Ok(kind)) = (e.path(), e.file_type()) else { continue };
        if kind.is_dir() { walk(root, &p, out, depth + 1); }
        else if kind.is_file() && asset_type(&p).is_some() { out.push(p.strip_prefix(root).unwrap().to_path_buf()); }
    }
}
pub fn pack(mut settings: Settings, to: &Path) -> Result<usize, String> {
    let dir = std::mem::take(&mut settings.project_dir);
    settings.out_dir.clear();
    let mut files = vec![];
    if !dir.is_empty() {
        let root = Path::new(&dir);
        let mut list = vec![];
        walk(root, root, &mut list, 0);
        let mut total = 0;
        for f in list {
            let data = std::fs::read(root.join(&f)).map_err(|e| e.to_string())?;
            total += data.len() as u64;
            if total > PACKAGE_LIMIT { return Err("Aset proyek lebih dari 300 MB".into()); }
            files.push((f.to_string_lossy().replace('\\', "/"), base64::engine::general_purpose::STANDARD.encode(data)));
        }
    }
    let n = files.len();
    std::fs::write(to, serde_json::to_string(&Package { format: "stockmotion-proyek-1".into(), settings, files }).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(n)
}
/// Alamat di dalam paket harus tetap di dalam folder tujuan dan bertipe aset.
pub fn safe_relative(p: &str) -> bool {
    !p.is_empty() && !p.contains(['\\', ':']) && Path::new(p).components().all(|c| matches!(c, Component::Normal(_))) && asset_type(Path::new(p)).is_some()
}
pub fn unpack(from: &Path, into: &Path) -> Result<Settings, String> {
    let text = std::fs::read_to_string(from).map_err(|e| e.to_string())?;
    let pkg: Package = serde_json::from_str(&text).map_err(|_| "Bukan paket proyek StockMotion")?;
    if pkg.format != "stockmotion-proyek-1" { return Err("Bukan paket proyek StockMotion".into()); }
    let mut st = pkg.settings;
    if pkg.files.is_empty() { return Ok(st); }
    if let Some((bad, _)) = pkg.files.iter().find(|f| !safe_relative(&f.0)) { return Err(format!("Paket ditolak, alamat berkas tidak aman: {bad}")); }
    // Selalu folder baru, tidak pernah menimpa.
    let base = engine::safe_name(&st.name);
    let dir = (1..).map(|i| into.join(if i == 1 { base.clone() } else { format!("{base} {i}") })).find(|p| !p.exists()).unwrap();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (name, data) in &pkg.files {
        let to = dir.join(name);
        std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(to, base64::engine::general_purpose::STANDARD.decode(data).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    std::fs::write(dir.join("index.html"), &st.code).map_err(|e| e.to_string())?;
    st.project_dir = dir.to_string_lossy().into_owned();
    Ok(st)
}
#[tauri::command]
pub async fn export_package(settings: Settings, path: String) -> Result<usize, String> { blocking(move || pack(settings, Path::new(&path))).await }
#[tauri::command]
pub async fn import_package(path: String, into: String) -> Result<Settings, String> { blocking(move || unpack(Path::new(&path), Path::new(&into))).await }


#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn daftar_siap_unggah() {
        let m = Media { codec: "h264".into(), width: 3840, height: 2160, fps: 30.0, seconds: 10.0, bytes: 1000 };
        let meta = Meta { name: "a.mp4", title: "Judul", keywords: "a,b,c,d,e", category: "8", quality: "Tidak ada temuan otomatis.", ai: true };
        assert!(ready_list(&m, &meta).iter().all(|i| i.state != "gagal"));
        let bad = ready_list(&Media { width: 1280, height: 720, ..m }, &Meta { keywords: "a", quality: "", ..meta });
        assert_eq!(bad.iter().filter(|i| i.state == "gagal").count(), 2);
    }
    #[test] fn paket_proyek_bolak_balik_dan_aman() {
        let root = std::env::temp_dir().join(format!("sm-pkg-{}", std::process::id()));
        std::fs::create_dir_all(root.join("src/img")).unwrap();
        std::fs::write(root.join("src/img/a.png"), [1u8, 2, 3]).unwrap();
        std::fs::write(root.join("src/.env"), "rahasia").unwrap();
        let st = Settings { code: "<p>".into(), name: "proj".into(), project_dir: root.join("src").to_string_lossy().into(), out_dir: "/x".into(), ..Default::default() };
        assert_eq!(pack(st, &root.join("p.smproj")).unwrap(), 1);
        let back = unpack(&root.join("p.smproj"), &root.join("dst")).unwrap();
        assert_eq!(std::fs::read(Path::new(&back.project_dir).join("img/a.png")).unwrap(), [1, 2, 3]);
        assert!(back.out_dir.is_empty());
        for bad in ["../a.png", "/a.png", "a/../../b.png", "c:\\a.png", "run.exe"] { assert!(!safe_relative(bad), "{bad}"); }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn pendapatan_per_tema() {
        let db = crate::db::Db::open(&std::env::temp_dir().join(format!("sm-theme-{}.db", std::process::id()))).unwrap();
        db.with(|c| c.execute_batch("DELETE FROM assets; DELETE FROM sales; INSERT INTO assets(name,path,collection,tags) VALUES('a.mp4','1','Tahun Baru',''),('b.mp4','2','','ombak, biru'); INSERT INTO sales(key,name,amount) VALUES('1','a.mp4',2),('2','a.mp4',3),('3','b.mp4',1),('4','zz',4);")).unwrap();
        assert_eq!(db.with(themes_of).unwrap(), vec![("Tahun Baru".to_string(), 5.0), ("(tanpa koleksi)".to_string(), 4.0), ("ombak".to_string(), 1.0)]);
    }
}

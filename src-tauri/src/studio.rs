//! Fitur versi 4: pemeriksaan sistem, log, riwayat, template, AI, metadata, penjualan, cadangan, dan antrean.
use crate::app::{blocking, App, S};
use crate::browser::{find_browser, Spec, Worker};
use crate::engine::{self, Settings};
use crate::ffmpeg::{self, s};
use crate::quality;
use base64::Engine;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

/* ---------- A-02 log error ---------- */
/// Tanggal sipil dari detik epoch (UTC).
fn stamp(secs: u64) -> String {
    let z = (secs / 86400) as i64 + 719468;
    let era = z / 146097; let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", secs / 3600 % 24, secs / 60 % 60, secs % 60)
}
/// Kunci API tidak boleh ikut tersalin.
fn redact(t: &str) -> String {
    let mut out = t.to_string();
    while let Some(i) = out.find("sk-") {
        let end = out[i + 3..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).map(|j| i + 3 + j).unwrap_or(out.len());
        out.replace_range(i..end, "[kunci]");
    }
    out
}
pub fn log(data: &Path, context: &str, message: &str) {
    let file = data.join("error.log");
    let mut text = std::fs::read_to_string(&file).unwrap_or_default();
    if text.len() > 200_000 { let mut cut = text.len() - 100_000; while !text.is_char_boundary(cut) { cut += 1; } text = text.split_off(cut); }
    text += &format!("[{}] {context}: {}\n", stamp(crate::app::now_ms() / 1000), redact(message));
    let _ = std::fs::write(file, text);
}
#[tauri::command]
pub fn log_ui(app: S, message: String) { log(&app.data, "antarmuka", &message) }
#[tauri::command]
pub fn read_log(app: S) -> String {
    let head = format!("StockMotion Studio {} · {} {}\nBrowser: {}\nFFmpeg: {}\n\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH,
        find_browser().map(|p| p.display().to_string()).unwrap_or_else(|e| e), ffmpeg::bin("ffmpeg").display());
    head + &std::fs::read_to_string(app.data.join("error.log")).unwrap_or_else(|_| "Belum ada error.".into())
}

/* ---------- R-01 pemeriksaan sistem ---------- */
#[derive(Serialize)]
pub struct Check { pub name: &'static str, pub ok: bool, pub detail: String }

pub fn checks(out_dir: &str) -> Vec<Check> {
    let mut list = vec![];
    match find_browser() { Ok(p) => list.push(Check { name: "Browser (Chrome/Edge)", ok: true, detail: p.display().to_string() }), Err(e) => list.push(Check { name: "Browser (Chrome/Edge)", ok: false, detail: e }) }
    for (name, bin) in [("FFmpeg", "ffmpeg"), ("FFprobe", "ffprobe")] {
        match ffmpeg::run(bin, &s(&["-version"])) { Ok(t) => list.push(Check { name, ok: true, detail: t.lines().next().unwrap_or("").to_string() }), Err(e) => list.push(Check { name, ok: false, detail: format!("{e}. Taruh {bin}.exe di folder bin di sebelah aplikasi.") }) }
    }
    let enc = ffmpeg::pick_encoder("h264", true, 1920, 1080);
    let hw = enc != "libx264";
    list.push(Check { name: "Encoder GPU", ok: hw, detail: if hw { enc } else { "Tidak ada; encode memakai CPU (tetap jalan, lebih lambat)".into() } });
    let _ = std::fs::create_dir_all(out_dir);
    let free = engine::free_space(Path::new(out_dir));
    list.push(Check { name: "Ruang disk", ok: free.is_some_and(|f| f > 10_000_000_000), detail: free.map(|f| format!("{:.1} GB kosong di folder hasil (disarankan minimal 10 GB)", f as f64 / 1e9)).unwrap_or_else(|| "Folder hasil tidak bisa dibaca".into()) });
    list
}
#[tauri::command]
pub async fn system_check(app: S<'_>, out_dir: String) -> Result<Vec<Check>, String> {
    let a = app.inner().clone();
    blocking(move || { let list = checks(&out_dir); for c in list.iter().filter(|c| !c.ok && c.name != "Encoder GPU") { log(&a.data, c.name, &c.detail); } a.db.set_kv("checked", "1")?; Ok(list) }).await
}

/* ---------- E-02 riwayat kode ---------- */
#[derive(Serialize)]
pub struct Version { id: i64, name: String, created: i64, lines: usize }
pub fn add_version(c: &Connection, name: &str, code: &str) -> rusqlite::Result<()> {
    if code.trim().is_empty() { return Ok(()); }
    let last: Option<String> = c.query_row("SELECT code FROM versions ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).ok();
    if last.as_deref() == Some(code) { return Ok(()); }
    c.execute("INSERT INTO versions(name,code) VALUES(?,?)", params![name, code])?;
    c.execute("DELETE FROM versions WHERE id NOT IN (SELECT id FROM versions ORDER BY id DESC LIMIT 200)", [])?;
    Ok(())
}
#[tauri::command]
pub fn version_save(app: S, name: String, code: String) -> Result<(), String> { app.db.with(|c| add_version(c, &name, &code)) }
#[tauri::command]
pub fn versions(app: S) -> Result<Vec<Version>, String> {
    app.db.with(|c| c.prepare("SELECT id,name,created,code FROM versions ORDER BY id DESC")?.query_map([], |r| Ok(Version { id: r.get(0)?, name: r.get(1)?, created: r.get(2)?, lines: r.get::<_, String>(3)?.lines().count() }))?.collect())
}
#[tauri::command]
pub fn version_get(app: S, id: i64) -> Result<String, String> { app.db.with(|c| c.query_row("SELECT code FROM versions WHERE id=?", [id], |r| r.get(0))) }

/* ---------- E-03 pustaka template ---------- */
#[derive(Serialize)]
pub struct Template { id: i64, name: String, code: String, thumb: String }
/// Gambar kecil dari kode, sebagai data URL agar ikut tersimpan dalam cadangan.
fn snapshot(app: &App, st: &Settings) -> Result<String, String> {
    let k = 1080.0 / st.width.min(st.height).max(1) as f64;
    let (w, h) = ((st.width as f64 * k) as u32, (st.height as f64 * k) as u32);
    let id = app.local.add(&st.code, &st.project_dir);
    let result = (|| {
        let mut worker = Worker::open(&Spec { url: app.local.url(&id, st.seed, w, h), width: w, height: h, scale: 1.0, alpha: false }, false, false)?;
        worker.info()?;
        let png = worker.frame(5.0f64.min(st.duration / 2.0))?;
        let tmp = std::env::temp_dir().join(format!("sm-loop-t{id}.png"));
        let jpg = tmp.with_extension("jpg");
        std::fs::write(&tmp, png).map_err(|e| e.to_string())?;
        let mut a = s(&["-y", "-v", "error", "-i"]); a.push(tmp.to_string_lossy().into_owned()); a.extend(s(&["-vf", "scale=240:-2", "-q:v", "5"])); a.push(jpg.to_string_lossy().into_owned());
        let made = ffmpeg::run("ffmpeg", &a).and_then(|_| std::fs::read(&jpg).map_err(|e| e.to_string()));
        let _ = std::fs::remove_file(tmp); let _ = std::fs::remove_file(jpg);
        Ok(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(made?)))
    })();
    app.local.drop_doc(&id);
    result
}
#[tauri::command]
pub async fn template_save(app: S<'_>, settings: Settings) -> Result<(), String> {
    let a = app.inner().clone();
    blocking(move || {
        if settings.code.trim().is_empty() { return Err("Kode masih kosong".into()); }
        let thumb = if a.heavy.try_lock().is_ok() { snapshot(&a, &settings).unwrap_or_default() } else { String::new() };
        a.db.with(|c| c.execute("INSERT INTO templates(name,code,thumb) VALUES(?,?,?)", params![settings.name, settings.code, thumb]).map(|_| ()))
    }).await
}
#[tauri::command]
pub fn templates(app: S) -> Result<Vec<Template>, String> {
    app.db.with(|c| c.prepare("SELECT id,name,code,thumb FROM templates ORDER BY id DESC")?.query_map([], |r| Ok(Template { id: r.get(0)?, name: r.get(1)?, code: r.get(2)?, thumb: r.get(3)? }))?.collect())
}
#[tauri::command]
pub fn template_delete(app: S, id: i64) -> Result<(), String> { app.db.with(|c| c.execute("DELETE FROM templates WHERE id=?", [id]).map(|_| ())) }

/* ---------- Q-04 profiler ---------- */
#[tauri::command]
pub async fn profile(app: S<'_>, settings: Settings) -> Result<Vec<engine::Point>, String> {
    let a = app.inner().clone();
    blocking(move || { let _h = a.heavy.try_lock().map_err(|_| "Sedang merender.")?; engine::profile(&a.local, &settings) }).await
}

/* ---------- E-04 asisten AI ---------- */
const AI_URL: &str = "https://api.anthropic.com/v1/messages";
const AI_CODE: &str = "Anda menulis animasi untuk StockMotion Studio. Aturan wajib:\n\
1. Satu berkas HTML lengkap dengan satu <canvas> seukuran layar.\n\
2. Kontrak: window.motion = { duration: <detik>, setup(width, height, seed) {}, renderFrame(t) {} }.\n\
3. renderFrame(t) hanya bergantung pada t (deterministik). Tanpa requestAnimationFrame, timer, atau keadaan antar frame.\n\
4. Loop mulus: gambar di t = duration sama dengan di t = 0.\n\
5. Tanpa jaringan, gambar, atau font eksternal. Math.random sudah di-seed.\n\
6. Untuk dijual di situs stok: tanpa merek, logo, karakter berhak cipta, atau orang nyata.\n\
7. Tidak boleh lebih dari 3 kilatan per detik. Teks berada di dalam 90% area tengah.\n\
Jawab hanya dengan satu blok ```html berisi berkas lengkap.";
const AI_META: &str = "You write metadata for stock video. Reply with JSON only: {\"title\": string (max 70 characters, English, descriptive), \"keywords\": string (25 to 45 English keywords, comma separated, most important first)}. Describe only what is visible. No brand names.";

#[derive(Serialize, Deserialize, Default)]
struct AiStore { enabled: bool, model: String, key: String }
fn ai_store(app: &App) -> AiStore {
    let mut a: AiStore = app.db.kv("ai").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if a.model.is_empty() { a.model = "claude-sonnet-5-6".into(); }
    a
}
fn ai_key(app: &App) -> String {
    let mut mem = app.ai_key.lock().unwrap();
    if mem.is_empty() {
        let stored = ai_store(app).key;
        if let Some(k) = base64::engine::general_purpose::STANDARD.decode(stored).ok().filter(|b| !b.is_empty()).and_then(|b| crate::win::unprotect(&b).ok()) { *mem = String::from_utf8_lossy(&k).into_owned(); }
    }
    mem.clone()
}
#[tauri::command]
pub fn ai_config(app: S) -> Value { let a = ai_store(&app); json!({ "enabled": a.enabled, "model": a.model, "hasKey": !ai_key(&app).is_empty(), "canStore": cfg!(windows) }) }
#[tauri::command]
pub fn ai_save(app: S, enabled: bool, model: String, key: String, forget: bool) -> Result<(), String> {
    let mut a = ai_store(&app);
    a.enabled = enabled; if !model.trim().is_empty() { a.model = model.trim().to_string(); }
    if forget { a.key = String::new(); app.ai_key.lock().unwrap().clear(); }
    else if !key.trim().is_empty() {
        *app.ai_key.lock().unwrap() = key.trim().to_string();
        // Tanpa enkripsi Windows, kunci hanya disimpan di memori.
        a.key = crate::win::protect(key.trim().as_bytes()).map(|b| base64::engine::general_purpose::STANDARD.encode(b)).unwrap_or_default();
    }
    app.db.set_kv("ai", &serde_json::to_string(&a).unwrap())
}
/// Ambil isi blok kode pertama; bila tidak ada, seluruh teks.
pub fn extract_block(text: &str) -> String {
    let Some(i) = text.find("```") else { return text.trim().to_string() };
    let rest = &text[i + 3..];
    let body = rest.find('\n').map(|n| &rest[n + 1..]).unwrap_or(rest);
    body[..body.find("```").unwrap_or(body.len())].trim().to_string()
}
pub fn ai_call(url: &str, key: &str, model: &str, system: &str, content: Value) -> Result<String, String> {
    let body = json!({ "model": model, "max_tokens": 16000, "system": system, "messages": [{ "role": "user", "content": content }] });
    let res = ureq::post(url).timeout(std::time::Duration::from_secs(600)).set("x-api-key", key).set("anthropic-version", "2023-06-01").send_json(body);
    let v: Value = match res {
        Ok(r) => r.into_json().map_err(|e| format!("Jawaban AI tidak terbaca: {e}"))?,
        Err(ureq::Error::Status(code, r)) => { let v: Value = r.into_json().unwrap_or_default(); return Err(format!("AI menolak permintaan ({code}): {}", v["error"]["message"].as_str().unwrap_or("periksa kunci API dan nama model"))); }
        Err(e) => return Err(format!("Tidak bisa menghubungi layanan AI (perlu internet): {e}")),
    };
    if v["stop_reason"] == "max_tokens" { return Err("Jawaban AI terpotong karena terlalu panjang. Minta perubahan yang lebih kecil.".into()); }
    let text: String = v["content"].as_array().map(|a| a.iter().filter_map(|b| b["text"].as_str()).collect()).unwrap_or_default();
    if text.trim().is_empty() { Err("AI tidak memberi jawaban".into()) } else { Ok(text) }
}
fn ai_ready(app: &App) -> Result<(String, String), String> {
    let a = ai_store(app);
    if !a.enabled { return Err("Asisten AI sedang dimatikan.".into()); }
    let key = ai_key(app);
    if key.is_empty() { return Err("Isi kunci API Anda dulu.".into()); }
    Ok((key, a.model))
}
#[tauri::command]
pub async fn ai_run(app: S<'_>, mode: String, instruction: String, code: String, error: String) -> Result<String, String> {
    let a = app.inner().clone();
    blocking(move || {
        let (key, model) = ai_ready(&a)?;
        let prompt = match mode.as_str() {
            "baru" => format!("Buat animasi baru: {instruction}"),
            "perbaiki" => format!("Perbaiki kode ini. Pesan error: {error}\n{instruction}\n\n```html\n{code}\n```"),
            _ => format!("Ubah kode ini: {instruction}\n\n```html\n{code}\n```"),
        };
        ai_call(AI_URL, &key, &model, AI_CODE, json!(prompt)).map(|t| extract_block(&t)).inspect_err(|e| log(&a.data, "AI", e))
    }).await
}
#[tauri::command]
pub async fn ai_meta(app: S<'_>, id: i64) -> Result<Value, String> {
    let a = app.inner().clone();
    blocking(move || {
        let (key, model) = ai_ready(&a)?;
        let thumb = std::fs::read(a.db.asset_field(id, "thumb")?).map_err(|_| "Aset ini tidak punya gambar pratinjau")?;
        let code = a.db.asset_field(id, "settings").ok().and_then(|t| serde_json::from_str::<Settings>(&t).ok()).map(|s| s.code).unwrap_or_default();
        let content = json!([{ "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": base64::engine::general_purpose::STANDARD.encode(thumb) } },
            { "type": "text", "text": format!("One frame of the video. Source code:\n{}", code.chars().take(12000).collect::<String>()) }]);
        let text = ai_call(AI_URL, &key, &model, AI_META, content)?;
        let (i, j) = (text.find('{'), text.rfind('}'));
        match (i, j) { (Some(i), Some(j)) if j > i => serde_json::from_str(&text[i..=j]).map_err(|_| "Jawaban AI bukan JSON".to_string()), _ => Err("Jawaban AI bukan JSON".into()) }
    }).await
}

/* ---------- M-01 metadata otomatis ---------- */
fn color_name(rgb: [u32; 3]) -> &'static str {
    let (max, min) = (*rgb.iter().max().unwrap(), *rgb.iter().min().unwrap());
    if max < 50 { return "black"; }
    if max - min < 30 { return if max > 180 { "white" } else { "gray" }; }
    let [r, g, b] = rgb.map(|v| v as f64);
    let (mx, d) = (max as f64, (max - min) as f64);
    let h = 60.0 * if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    match h as u32 { 15..=44 => "orange", 45..=69 => "yellow", 70..=164 => "green", 165..=199 => "teal", 200..=254 => "blue", 255..=289 => "purple", 290..=344 => "pink", _ => "red" }
}
/// Judul (maks 70) dan keyword (maks 49) dari nama, kode, warna, dan ukuran. Tanpa internet.
pub fn guess_meta(name: &str, code: &str, width: u32, height: u32, colors: &[[u32; 3]]) -> (String, String) {
    let low = code.to_lowercase();
    let tag = low.find("<title>").and_then(|i| low[i + 7..].find("</title>").map(|j| code.get(i + 7..i + 7 + j).unwrap_or("").trim().to_string())).filter(|t| !t.is_empty());
    let base = tag.unwrap_or_else(|| name.rsplit_once('.').map(|x| x.0).unwrap_or(name).replace(['_', '-'], " "));
    // Akhiran dari "Banyak output" tidak ikut ke judul.
    let base = base.split_whitespace().filter(|w| !["4k", "1080p", "vertikal", "thumb"].contains(&w.to_lowercase().as_str())).collect::<Vec<_>>().join(" ");
    let text = format!("{} {}", base.to_lowercase(), low);
    let mut hues: Vec<&str> = vec![];
    for c in colors { let n = color_name(*c); if !hues.contains(&n) { hues.push(n); } }
    let mut keys: Vec<String> = vec![];
    let add = |keys: &mut Vec<String>, k: &str| { let k = k.trim().to_lowercase(); if k.len() > 1 && keys.len() < 49 && !keys.contains(&k) { keys.push(k); } };
    for w in base.split(|c: char| !c.is_alphabetic()).filter(|w| w.len() > 2) { add(&mut keys, w); }
    for (needle, words) in [("firework", "fireworks,celebration,festive,night sky"), ("confetti", "confetti,party,celebration"), ("particle", "particles,glowing,flow"), ("wave", "waves,wavy,flowing,curves"),
        ("snow", "snow,winter,snowfall"), ("star", "stars,space,sparkle"), ("bokeh", "bokeh,blurred lights,soft"), ("countdown", "countdown,timer,numbers"), ("new year", "new year,holiday,greeting,celebration"),
        ("christmas", "christmas,holiday,xmas"), ("ramadan", "ramadan,islamic,crescent,lantern"), ("grid", "grid,geometric,technology"), ("gradient", "gradient,smooth,colorful"), ("arc(", "circles,round,geometric"),
        ("lineto", "lines,shapes"), ("filltext", "typography,text,title")] {
        if text.contains(needle) { for w in words.split(',') { add(&mut keys, w); } }
    }
    for h in &hues { add(&mut keys, h); }
    let res = match width.max(height) { 7680.. => "8k", 3840.. => "4k", 1920.. => "full hd", _ => "hd" };
    for w in ["animation", "motion background", "abstract", "background", "motion graphics", "video", res, if height > width { "vertical" } else { "horizontal" }, "backdrop", "design", "digital", "decoration", "modern", "copy space"] {
        if w != "copy space" || !low.contains("filltext") { add(&mut keys, w); }
    }
    let mut title = format!("{}{} animated background", base.trim(), hues.first().map(|h| format!(", {h}")).unwrap_or_default());
    if title.chars().count() > 70 { title = title.chars().take(70).collect::<String>().trim_end().to_string(); }
    let mut chars = title.chars();
    let title = chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default();
    (title, keys.join(", "))
}
fn colors_of(print: &str) -> Vec<[u32; 3]> {
    print.split(',').filter(|p| p.len() == 22).map(|p| [16, 18, 20].map(|i| u32::from_str_radix(&p[i..i + 2], 16).unwrap_or(0))).collect()
}
fn asset_meta_guess(app: &App, id: i64) -> Result<(String, String), String> {
    let (name, settings, print): (String, String, String) = app.db.with(|c| c.query_row("SELECT name,settings,phash FROM assets WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))))?;
    let st: Settings = serde_json::from_str(&settings).unwrap_or_default();
    Ok(guess_meta(&name, &st.code, st.width, st.height, &colors_of(&print)))
}
#[tauri::command]
pub fn auto_meta(app: S, id: i64) -> Result<Value, String> { asset_meta_guess(&app, id).map(|(t, k)| json!({ "title": t, "keywords": k })) }

/* ---------- Q-01, Q-02, Q-05 ---------- */
/// Isi yang menentukan tampilan. Ukuran dan format lain dari karya yang sama tidak dihitung mirip.
fn content_of(settings: &str) -> Option<(String, u32, u64)> {
    serde_json::from_str::<Settings>(settings).ok().filter(|s| !s.code.is_empty()).map(|s| (s.code, s.seed, s.speed.to_bits()))
}
fn similar_to(app: &App, id: i64, print: &str) -> Vec<(String, f64)> {
    let own = app.db.asset_field(id, "settings").ok().and_then(|t| content_of(&t));
    let all: Vec<(String, String, String)> = app.db.with(|c| c.prepare("SELECT name,phash,settings FROM assets WHERE id<>? AND phash<>''")?.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect()).unwrap_or_default();
    let mut list: Vec<(String, f64)> = all.into_iter().filter(|a| own.is_none() || content_of(&a.2) != own).map(|(n, p, _)| (n, quality::similarity(print, &p))).filter(|x| x.1 >= 88.0).collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    list.truncate(3);
    list
}
/// Sidik, pemeriksaan kualitas, dan (untuk hasil render) judul serta keyword awal.
/// S-01 dan pemeriksaan kualitas. Mengembalikan ringkasan untuk antrean.
pub fn inspect_asset(app: &App, id: i64, path: &Path, st: Option<&Settings>) -> String {
    let print = quality::fingerprint(path).unwrap_or_default();
    let report = quality::analyze(path).unwrap_or_else(|e| { log(&app.data, "periksa kualitas", &e); Default::default() });
    let mut warnings = report.warnings.clone();
    if !print.is_empty() { for (name, score) in similar_to(app, id, &print) { warnings.push(format!("Mirip {score:.0}% dengan {name}")); } }
    let verdict = crate::check::probe(path).map(|mut facts| {
        // Asal kode tercatat di aset bila dibuat dari render; file impor tidak punya catatan.
        let recorded: Option<bool> = app.db.with(|c| c.query_row("SELECT ai, settings<>'' FROM assets WHERE id=?", [id], |r| Ok((r.get::<_, bool>(0)?, r.get::<_, bool>(1)?)))).ok().and_then(|(ai, known)| known.then_some(ai));
        facts.ai = recorded;
        facts.expected = st.map(|s| engine::frame_range(s).1);
        // Saat diperiksa ulang dari tab Aset, pilihannya dibaca dari pengaturan yang tersimpan.
        facts.not_loop = st.map(|s| s.not_loop).unwrap_or_else(|| app.db.asset_field(id, "settings").ok().and_then(|t| serde_json::from_str::<Settings>(&t).ok()).is_some_and(|s| s.not_loop));
        crate::check::judge(&facts, &report)
    });
    let text = if warnings.is_empty() { "Tidak ada temuan otomatis.".to_string() } else { warnings.join("\n") };
    let (state, items, mut summary) = match &verdict {
        Ok(v) => (format!("{:?}", v.state).to_lowercase(), serde_json::to_string(v).unwrap_or_default(), v.summary()),
        Err(e) => { log(&app.data, "ffprobe", e); ("gagal".into(), String::new(), format!("Syarat Adobe: GAGAL | file tidak bisa dibaca ffprobe: {e}")) }
    };
    let _ = app.db.with(|c| c.execute("UPDATE assets SET phash=?, quality=?, verdict=?, report=? WHERE id=?", params![print, text, state, items, id]));
    if st.is_some() {
        if let Ok((title, keys)) = asset_meta_guess(app, id) { let _ = app.db.with(|c| c.execute("UPDATE assets SET title=?, keywords=? WHERE id=? AND title='' AND keywords=''", params![title, keys, id])); }
    }
    for w in warnings.iter().filter(|w| w.starts_with("Mirip")) { summary += &format!(" | {w}"); }
    summary
}
/// Hasil S-01 yang tersimpan untuk satu aset.
#[tauri::command]
pub fn verdict(app: S, id: i64) -> Result<Value, String> {
    let t: String = app.db.with(|c| c.query_row("SELECT report FROM assets WHERE id=?", [id], |r| r.get(0)))?;
    Ok(serde_json::from_str(&t).unwrap_or(Value::Null))
}
#[tauri::command]
pub async fn quality(app: S<'_>, id: i64, again: bool) -> Result<String, String> {
    let a = app.inner().clone();
    blocking(move || {
        let path = PathBuf::from(a.db.asset_field(id, "path")?);
        let saved: String = a.db.with(|c| c.query_row("SELECT quality FROM assets WHERE id=?", [id], |r| r.get(0)))?;
        if !again { return Ok(saved); }
        if !path.is_file() { return Err("File tidak ada".into()); }
        inspect_asset(&a, id, &path, None);
        a.db.with(|c| c.query_row("SELECT quality FROM assets WHERE id=?", [id], |r| r.get(0)))
    }).await
}

/* ---------- M-02 metadata massal ---------- */
pub fn merge_keywords(old: &str, add: &str) -> String {
    let mut seen = HashSet::new();
    old.split(',').chain(add.split(',')).map(str::trim).filter(|k| !k.is_empty() && seen.insert(k.to_lowercase())).take(50).collect::<Vec<_>>().join(", ")
}
#[tauri::command]
pub fn bulk_meta(app: S, ids: Vec<i64>, keywords: String, category: String, status: String) -> Result<u32, String> {
    let mut n = 0;
    for id in ids {
        n += app.db.with(|c| {
            let old: String = c.query_row("SELECT keywords FROM assets WHERE id=?", [id], |r| r.get(0))?;
            c.execute("UPDATE assets SET keywords=?, category=CASE WHEN ?2='' THEN category ELSE ?2 END, status=CASE WHEN ?3='' THEN status ELSE ?3 END WHERE id=?4", params![merge_keywords(&old, &keywords), category, status, id])
        })? as u32;
    }
    Ok(n)
}
#[tauri::command]
pub fn presets(app: S) -> Value { app.db.kv("presets").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({})) }
#[tauri::command]
pub fn presets_save(app: S, value: HashMap<String, String>) -> Result<(), String> { app.db.set_kv("presets", &serde_json::to_string(&value).unwrap()) }

/// Ganti nama file yang lebih dari 30 karakter (syarat CSV).
#[tauri::command]
pub fn shorten_names(app: S, ids: Vec<i64>) -> Result<u32, String> {
    let mut n = 0;
    for id in ids {
        let old = PathBuf::from(app.db.asset_field(id, "path")?);
        let file = old.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        if file.chars().count() <= engine::NAME_LIMIT || !old.is_file() { continue; }
        let ext = old.extension().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        let new = engine::unique(old.parent().ok_or("folder tidak dikenal")?, old.file_stem().unwrap().to_str().unwrap_or("video"), &ext, engine::NAME_LIMIT);
        std::fs::rename(&old, &new).map_err(|e| e.to_string())?;
        app.db.rename(id, &new.file_name().unwrap().to_string_lossy(), &new.to_string_lossy())?;
        n += 1;
    }
    Ok(n)
}

/* ---------- M-04 pendapatan ---------- */
/// Pembaca CSV sederhana dengan tanda kutip.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let sep = [',', ';', '\t'].into_iter().max_by_key(|c| first.matches(*c).count()).unwrap();
    let (mut rows, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false);
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if quoted { if c == '"' { if it.peek() == Some(&'"') { cell.push('"'); it.next(); } else { quoted = false; } } else { cell.push(c); } }
        else if c == '"' && cell.is_empty() { quoted = true; }
        else if c == sep { row.push(std::mem::take(&mut cell)); }
        else if c == '\n' { row.push(std::mem::take(&mut cell)); rows.push(std::mem::take(&mut row)); }
        else if c != '\r' { cell.push(c); }
    }
    if !cell.is_empty() || !row.is_empty() { row.push(cell); rows.push(row); }
    rows.retain(|r: &Vec<String>| r.iter().any(|c| !c.trim().is_empty()));
    rows
}
pub fn parse_amount(t: &str) -> Option<f64> {
    let mut v: String = t.chars().filter(|c| c.is_ascii_digit() || ".,-".contains(*c)).collect();
    // Pemisah yang muncul terakhir dianggap desimal.
    match (v.rfind('.'), v.rfind(',')) { (Some(d), Some(c)) if c > d => v = v.replace('.', "").replace(',', "."), (Some(_), Some(_)) => v = v.replace(',', ""), (None, Some(_)) => v = v.replace(',', "."), _ => {} }
    v.parse().ok()
}
/// YYYY-MM-DD dari beberapa bentuk umum; selain itu dibiarkan.
pub fn norm_date(t: &str) -> String {
    let t = t.trim();
    let p: Vec<&str> = t.split(['/', ' ', 'T']).collect();
    if p.len() >= 3 && p[2].len() == 4 { if let (Ok(a), Ok(b)) = (p[0].parse::<u32>(), p[1].parse::<u32>()) { let (m, d) = if a > 12 { (b, a) } else { (a, b) }; return format!("{}-{m:02}-{d:02}", p[2]); } }
    t.chars().take(10).collect()
}
pub fn read_sales(text: &str) -> Result<Vec<(String, String, String, f64)>, String> {
    let rows = parse_csv(text);
    let head: Vec<String> = rows.first().ok_or("CSV kosong")?.iter().map(|h| h.to_lowercase()).collect();
    let find = |keys: &[&str]| keys.iter().find_map(|k| head.iter().position(|h| h.contains(k)));
    let amount = find(&["royalt", "earning", "commission", "amount", "pendapatan", "price"]);
    let name = find(&["filename", "file name", "original name", "nama file", "title", "judul", "asset"]);
    let date = find(&["date", "tanggal"]);
    let (Some(amount), Some(name)) = (amount, name) else { return Err(format!("Kolom pendapatan dan nama file/judul tidak ditemukan. Baris pertama harus berisi judul kolom. Terbaca: {}", head.join(", "))) };
    let mut seen: HashMap<String, u32> = HashMap::new();
    Ok(rows[1..].iter().filter_map(|r| {
        let value = parse_amount(r.get(amount)?)?;
        let line = r.join("\u{1f}");
        let k = seen.entry(line.clone()).or_default(); *k += 1;
        Some((format!("{line}#{k}"), date.and_then(|i| r.get(i)).map(|d| norm_date(d)).unwrap_or_default(), r.get(name)?.trim().to_string(), value))
    }).collect())
}
#[tauri::command]
pub fn import_sales(app: S, path: String) -> Result<u32, String> {
    let rows = read_sales(&std::fs::read_to_string(path).map_err(|e| format!("CSV tidak terbaca (simpan sebagai UTF-8): {e}"))?)?;
    app.db.with(|c| { let mut n = 0; for r in &rows { n += c.execute("INSERT OR IGNORE INTO sales(key,date,name,amount) VALUES(?,?,?,?)", params![r.0, r.1, r.2, r.3])? as u32; } Ok(n) })
}
#[tauri::command]
pub fn dashboard(app: S) -> Result<Value, String> {
    app.db.with(|c| {
        let pairs = |sql: &str| -> rusqlite::Result<Vec<(String, f64)>> { c.prepare(sql)?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect() };
        Ok(json!({
            "status": pairs("SELECT status, COUNT(*)*1.0 FROM assets GROUP BY status ORDER BY 2 DESC")?,
            "reasons": pairs("SELECT reason, COUNT(*)*1.0 FROM assets WHERE status='ditolak' AND reason<>'' GROUP BY lower(reason) ORDER BY 2 DESC")?,
            "months": pairs("SELECT substr(date,1,7), SUM(amount) FROM sales GROUP BY 1 ORDER BY 1 DESC LIMIT 12")?,
            "top": pairs("SELECT name, SUM(amount) FROM sales GROUP BY name ORDER BY 2 DESC LIMIT 10")?,
            "total": c.query_row("SELECT COALESCE(SUM(amount),0), COUNT(*) FROM sales", [], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, i64>(1)?)))?,
        }))
    })
}

/* ---------- M-05 kalender momen ---------- */
fn default_moments() -> Value {
    json!([["Tahun Baru", "2027-01-01"], ["Tahun Baru Imlek", "2027-02-06"], ["Awal Ramadan (perkiraan)", "2027-02-08"], ["Valentine", "2027-02-14"], ["Idulfitri (perkiraan)", "2027-03-10"],
        ["Paskah", "2027-03-28"], ["Hari Bumi", "2027-04-22"], ["Hari Ibu (AS)", "2027-05-09"], ["Iduladha (perkiraan)", "2027-05-17"], ["Hari Ayah (AS)", "2027-06-20"],
        ["Kemerdekaan RI", "2027-08-17"], ["Halloween", "2027-10-31"], ["Black Friday", "2027-11-26"], ["Natal", "2027-12-25"], ["Tahun Baru 2028", "2028-01-01"]])
}
#[tauri::command]
pub fn moments(app: S) -> Value { app.db.kv("moments").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(default_moments) }
#[tauri::command]
pub fn moments_save(app: S, value: Value) -> Result<(), String> { app.db.set_kv("moments", &value.to_string()) }

/* ---------- A-01 cadangan ---------- */
const TABLES: [&str; 6] = ["jobs", "assets", "kv", "versions", "templates", "sales"];
pub fn backup_db(c: &Connection, path: &Path) -> rusqlite::Result<()> {
    let _ = std::fs::remove_file(path);
    c.execute("VACUUM INTO ?", [path.to_string_lossy()])?;
    let copy = Connection::open(path)?;
    // Kunci API tidak ikut dicadangkan.
    copy.execute("DELETE FROM kv WHERE k='ai'", [])?;
    copy.execute_batch("VACUUM")?;
    Ok(())
}
pub fn restore_db(c: &Connection, path: &Path) -> Result<(), String> {
    let e = |x: rusqlite::Error| format!("Bukan cadangan StockMotion yang bisa dibaca: {x}");
    if !path.is_file() { return Err("File cadangan tidak ada".into()); }
    c.execute("ATTACH ? AS src", [path.to_string_lossy()]).map_err(e)?;
    let result = (|| {
        c.query_row("SELECT COUNT(*) FROM src.assets", [], |r| r.get::<_, i64>(0)).map_err(e)?;
        let columns = |db: &str, t: &str| -> rusqlite::Result<Vec<String>> { c.prepare("SELECT name FROM pragma_table_info(?1, ?2)")?.query_map([t, db], |r| r.get(0))?.collect() };
        let tx = c.unchecked_transaction().map_err(e)?;
        for t in TABLES {
            let theirs = columns("src", t).map_err(e)?;
            let both: Vec<String> = columns("main", t).map_err(e)?.into_iter().filter(|x| theirs.contains(x)).collect();
            if both.is_empty() { continue; }
            let keep = if t == "kv" { " WHERE k<>'ai'" } else { "" };
            c.execute(&format!("DELETE FROM main.{t}{keep}"), []).map_err(e)?;
            let list = both.join(",");
            c.execute(&format!("INSERT INTO main.{t}({list}) SELECT {list} FROM src.{t}{keep}"), []).map_err(e)?;
        }
        c.execute("UPDATE jobs SET status='jeda' WHERE status IN ('render','antre')", []).map_err(e)?;
        tx.commit().map_err(e)
    })();
    let _ = c.execute("DETACH src", []);
    result
}
#[tauri::command]
pub fn backup(app: S, path: String) -> Result<(), String> { app.db.with(|c| backup_db(c, Path::new(&path))) }
#[tauri::command]
pub fn restore(app: S, path: String) -> Result<(), String> {
    let _h = app.heavy.try_lock().map_err(|_| "Hentikan render dulu sebelum memulihkan.")?;
    app.db.with(|c| Ok(restore_db(c, Path::new(&path))))?
}

/* ---------- A-04 pembersih ---------- */
fn size_of(p: &Path) -> u64 {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::read_dir(p).map(|d| d.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}
fn entries(dir: &Path) -> Vec<PathBuf> { std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default() }
/// Sisa yang aman dihapus: potongan job yang sudah tidak bisa dilanjutkan, proxy, thumbnail yatim, dan berkas sementara.
fn junk(app: &App) -> Result<Vec<PathBuf>, String> {
    let live: HashSet<String> = app.db.jobs()?.into_iter().filter(|j| !["selesai", "batal"].contains(&j.status.as_str())).map(|j| j.id.to_string()).collect();
    let used: HashSet<String> = app.db.with(|c| c.prepare("SELECT thumb FROM assets")?.query_map([], |r| r.get(0))?.collect())?;
    let name = |p: &Path| p.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    let mut list: Vec<PathBuf> = entries(&app.data.join("work")).into_iter().filter(|p| !live.contains(&name(p))).collect();
    list.extend(entries(&app.data.join("proxy")));
    list.extend(entries(&app.data.join("thumbs")).into_iter().filter(|p| !used.contains(&*p.to_string_lossy())));
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    list.extend(entries(&std::env::temp_dir()).into_iter().filter(|p| {
        let n = name(p);
        if let Some(rest) = n.strip_prefix("sm-browser-") {
            return rest.split('-').next().and_then(|x| x.parse::<u32>().ok()).is_some_and(|pid| pid != std::process::id() && sys.process(sysinfo::Pid::from_u32(pid)).is_none());
        }
        n.starts_with("sm-sample-") || n.starts_with("sm-loop-")
    }));
    Ok(list)
}
#[tauri::command]
pub async fn cleaner(app: S<'_>, remove: bool) -> Result<Value, String> {
    let a = app.inner().clone();
    blocking(move || {
        let _h = a.heavy.try_lock().map_err(|_| "Sedang merender. Bersihkan setelah selesai.")?;
        let list = junk(&a)?;
        let bytes: u64 = list.iter().map(|p| size_of(p)).sum();
        if remove { for p in &list { if p.is_dir() { let _ = std::fs::remove_dir_all(p); } else { let _ = std::fs::remove_file(p); } } }
        Ok(json!({ "count": list.len(), "bytes": bytes }))
    }).await
}

/* ---------- R-03 antrean dan R-04 jadwal ---------- */
/// Geser job di antrean: "naik", "turun", atau "puncak".
pub fn move_job(c: &Connection, id: i64, how: &str) -> rusqlite::Result<()> {
    let pos: f64 = c.query_row("SELECT pos FROM jobs WHERE id=?", [id], |r| r.get(0))?;
    let waiting = "status IN ('antre','jeda')";
    if how == "puncak" { c.execute(&format!("UPDATE jobs SET pos=(SELECT MIN(pos)-1 FROM jobs WHERE {waiting}) WHERE id=?"), [id])?; return Ok(()); }
    let (cmp, order) = if how == "naik" { ("<", "DESC") } else { (">", "ASC") };
    let other: Option<(i64, f64)> = c.query_row(&format!("SELECT id,pos FROM jobs WHERE pos {cmp} ? AND {waiting} ORDER BY pos {order} LIMIT 1"), [pos], |r| Ok((r.get(0)?, r.get(1)?))).ok();
    if let Some((o, p)) = other { c.execute("UPDATE jobs SET pos=? WHERE id=?", params![p, id])?; c.execute("UPDATE jobs SET pos=? WHERE id=?", params![pos, o])?; }
    Ok(())
}
#[tauri::command]
pub fn job_move(app: S, id: i64, how: String) -> Result<(), String> { app.db.with(|c| move_job(c, id, &how)) }
#[tauri::command]
pub fn job_get(app: S, id: i64) -> Result<Value, String> {
    let t: String = app.db.with(|c| c.query_row("SELECT settings FROM jobs WHERE id=?", [id], |r| r.get(0)))?;
    serde_json::from_str(&t).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn job_update(app: S, id: i64, settings: Settings) -> Result<(), String> {
    engine::normalize(&settings)?;
    if app.controls.lock().unwrap().contains_key(&id) { return Err("Job ini sedang dirender. Jeda dulu.".into()); }
    let text = serde_json::to_string(&settings).map_err(|e| e.to_string())?;
    let old: Option<Settings> = app.db.with(|c| c.query_row("SELECT settings FROM jobs WHERE id=?", [id], |r| r.get::<_, String>(0))).ok().and_then(|t| serde_json::from_str(&t).ok());
    let n = app.db.with(|c| c.execute("UPDATE jobs SET settings=?, name=?, status='antre', message='' WHERE id=? AND status IN ('antre','jeda','gagal')", params![text, settings.name, id]))?;
    if n == 0 { return Err("Job ini sudah tidak bisa diubah.".into()); }
    // Potongan lama tetap dipakai bila yang berubah hanya folder atau nama.
    if old.is_none_or(|o| engine::plan_key(&o) != engine::plan_key(&settings)) { let _ = std::fs::remove_dir_all(app.data.join("work").join(id.to_string())); }
    let _ = app.wake.send(());
    Ok(())
}
#[tauri::command]
pub fn schedule(app: S, start_at: u64, after: String) { app.start_at.store(start_at, Ordering::SeqCst); *app.after.lock().unwrap() = if after == "sleep" || after == "shutdown" { after } else { String::new() }; }
#[tauri::command]
pub fn schedule_get(app: S) -> Value { json!({ "startAt": app.start_at.load(Ordering::SeqCst), "after": *app.after.lock().unwrap() }) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    fn tmp(n: &str) -> PathBuf { let p = std::env::temp_dir().join(format!("sm-test-{}-{n}", std::process::id())); let _ = std::fs::remove_file(&p); p }

    #[test] fn metadata_dalam_batas() {
        let (t, k) = guess_meta("x.mp4", "<title>Golden Fireworks New Year Countdown Celebration With A Very Long Name Indeed</title> ctx.fillText('a') particle", 3840, 2160, &[[240, 190, 20]]);
        assert!(t.chars().count() <= 70 && !t.is_empty());
        let keys: Vec<&str> = k.split(", ").collect();
        assert!(keys.len() <= 49 && keys.contains(&"fireworks") && keys.contains(&"4k") && keys.contains(&"yellow"), "{k}");
        assert_eq!(merge_keywords("a, b", "B, c"), "a, b, c");
    }
    #[test] fn csv_penjualan_dibaca() {
        let rows = read_sales("Date;Filename;Royalty\n2027-01-03;a.mp4;\"0,99\"\n2027-01-03;a.mp4;\"0,99\"\n1/15/2027;\"b, c.mp4\";$1,234.50\n").unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!((rows[0].3, rows[2].3, rows[2].1.as_str(), rows[2].2.as_str()), (0.99, 1234.5, "2027-01-15", "b, c.mp4"));
        assert_ne!(rows[0].0, rows[1].0);
        assert!(read_sales("x,y\n1,2\n").is_err());
    }
    #[test] fn cadangan_pulih_dan_tanpa_kunci_api() {
        let (main, copy) = (tmp("a.db"), tmp("b.db"));
        let db = Db::open(&main).unwrap();
        db.set_kv("ai", "RAHASIA").unwrap(); db.set_kv("draft", "lama").unwrap();
        db.with(|c| add_version(c, "p", "kode 1")).unwrap();
        db.with(|c| backup_db(c, &copy)).unwrap();
        assert!(!String::from_utf8_lossy(&std::fs::read(&copy).unwrap()).contains("RAHASIA"));
        db.set_kv("draft", "baru").unwrap(); db.with(|c| c.execute("DELETE FROM versions", [])).unwrap();
        db.with(|c| Ok(restore_db(c, &copy))).unwrap().unwrap();
        assert_eq!((db.kv("draft").unwrap(), db.kv("ai").unwrap()), ("lama".to_string(), "RAHASIA".to_string()));
        assert_eq!(db.with(|c| c.query_row("SELECT COUNT(*) FROM versions", [], |r| r.get::<_, i64>(0))).unwrap(), 1);
        assert!(db.with(|c| Ok(restore_db(c, Path::new("/tidak/ada")))).unwrap().is_err());
    }
    #[test] fn antrean_bisa_diurutkan() {
        let db = Db::open(&tmp("q.db")).unwrap();
        let (a, b, c3) = (db.add_job("a", "{}").unwrap(), db.add_job("b", "{}").unwrap(), db.add_job("c", "{}").unwrap());
        let order = || db.jobs().unwrap().iter().map(|j| j.id).collect::<Vec<_>>();
        db.with(|c| move_job(c, c3, "puncak")).unwrap(); assert_eq!(order(), vec![c3, a, b]);
        db.with(|c| move_job(c, a, "turun")).unwrap(); assert_eq!(order(), vec![c3, b, a]);
    }
    #[test] fn log_tidak_memuat_kunci() { assert_eq!(redact("x sk-ant-api03_AbC-1 y"), "x [kunci] y"); assert_eq!(stamp(0), "1970-01-01 00:00:00Z"); }
    #[test] fn panggilan_ai_lewat_server_tiruan() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.server_addr().to_ip().unwrap());
        let t = std::thread::spawn(move || {
            let req = server.recv().unwrap();
            let key = req.headers().iter().any(|h| h.field.equiv("x-api-key") && h.value.as_str() == "k");
            req.respond(tiny_http::Response::from_string(if key { "{\"content\":[{\"type\":\"text\",\"text\":\"ok ```html\\n<p>\\n```\"}]}" } else { "{}" })).unwrap();
        });
        assert_eq!(extract_block(&ai_call(&url, "k", "m", "s", json!("x")).unwrap()), "<p>");
        t.join().unwrap();
    }
}

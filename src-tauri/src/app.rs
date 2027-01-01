//! Perintah Tauri dan antrean render.
use crate::backend::{LocalBackend, RenderBackend};
use crate::db::{Asset, Db, Job};
use crate::engine::{self, Control, Settings};
use crate::ffmpeg::{self, s};
use crate::monitor::{Monitor, Sample};
use crate::server::Local;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::window::{ProgressBarState, ProgressBarStatus};
use tauri::{AppHandle, Emitter, Manager, State};

pub struct App {
    pub local: Local, pub db: Db, pub monitor: Monitor, pub data: PathBuf, pub controls: Mutex<HashMap<i64, Arc<Control>>>, pub heavy: Mutex<()>, pub preview: Mutex<String>, pub checking: Mutex<HashSet<i64>>, pub wake: std::sync::mpsc::Sender<()>,
    /// Jadwal mulai antrean (milidetik epoch) dan aksi daya sesudahnya. Tidak disimpan ke disk.
    pub start_at: AtomicU64, pub after: Mutex<String>, pub ai_key: Mutex<String>,
}
pub type S<'a> = State<'a, Arc<App>>;

pub async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

pub fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }

enum Taskbar { Idle, Busy, Percent(u64) }
/// R3: persen di judul jendela dan progres di taskbar Windows.
fn taskbar(handle: &AppHandle, state: Taskbar) {
    let Some(w) = handle.get_webview_window("main") else { return };
    let full = concat!("StockMotion Studio ", env!("CARGO_PKG_VERSION")).to_string();
    let (title, status, progress) = match state {
        Taskbar::Idle => (full, ProgressBarStatus::None, None),
        Taskbar::Busy => (full, ProgressBarStatus::Indeterminate, None),
        Taskbar::Percent(p) => (format!("{p}% · StockMotion"), ProgressBarStatus::Normal, Some(p)),
    };
    let _ = w.set_title(&title);
    let _ = w.set_progress_bar(ProgressBarState { status: Some(status), progress });
}

fn run_job(app: &App, handle: &AppHandle, id: i64, json_text: &str, ctl: &Arc<Control>, percent: &AtomicU64) -> Result<Option<(String, Option<(i64, PathBuf, Settings)>)>, String> {
    let st: Settings = serde_json::from_str(json_text).map_err(|e| e.to_string())?;
    let last = Mutex::new(None::<std::time::Instant>);
    let out = LocalBackend(&app.local).render(&st, &app.data.join("work").join(id.to_string()), ctl, &|p| {
        let pct = (p.done * 100 / p.total.max(1)).min(99);
        percent.store(pct, Ordering::SeqCst);
        let mut l = last.lock().unwrap();
        if l.is_none_or(|t| t.elapsed().as_millis() >= 1000) || p.done == p.total { *l = Some(std::time::Instant::now()); let _ = handle.emit("progress", json!({"id": id, "p": p})); taskbar(handle, Taskbar::Percent(pct)); }
    }, None)?;
    let Some(o) = out else { return Ok(None) };
    let asset = register(app, &st, &o.path, &o.info, o.seconds, json_text)?;
    app.db.set_output(id, &o.path.to_string_lossy());
    crate::v5::perf(&app.data, json!({"jenis": "render", "nama": st.name, "ukuran": format!("{}x{}", st.width, st.height), "frame": engine::frame_range(&st).1, "tahap": o.phases, "total": o.seconds}));
    Ok(Some((o.info, asset.map(|a| (a, o.path, st)))))
}

/// Hitung mundur 60 detik yang bisa dibatalkan sebelum sleep atau shutdown.
fn power_after(app: &App, handle: &AppHandle) {
    let action = app.after.lock().unwrap().clone();
    if action != "sleep" && action != "shutdown" { return; }
    for left in (0..=60).rev() {
        if *app.after.lock().unwrap() != action || app.db.next_job().is_some() { let _ = handle.emit("countdown", json!({"left": -1, "action": action})); return; }
        let _ = handle.emit("countdown", json!({"left": left, "action": action}));
        if left > 0 { std::thread::sleep(std::time::Duration::from_secs(1)); }
    }
    *app.after.lock().unwrap() = String::new();
    if let Err(e) = crate::win::power(&action) { crate::studio::log(&app.data, "daya", &e); }
    let _ = handle.emit("countdown", json!({"left": -1, "action": action}));
}

fn worker_loop(app: Arc<App>, handle: AppHandle, rx: std::sync::mpsc::Receiver<()>) {
    loop {
        let mut finished = false;
        let mut checking: Vec<std::thread::JoinHandle<()>> = vec![];
        while app.db.next_job().is_some() {
            if app.start_at.load(Ordering::SeqCst) > now_ms() { std::thread::sleep(std::time::Duration::from_millis(500)); continue; }
            app.start_at.store(0, Ordering::SeqCst);
            let _heavy = app.heavy.lock().unwrap_or_else(|e| e.into_inner());
            let Some((id, json_text)) = app.db.next_job() else { break };
            let (a1, h1) = (app.clone(), handle.clone());
            let ctl = Arc::new(Control { on_stage: Some(Box::new(move |stage| { a1.db.set_job(id, stage, ""); if stage != "render" { taskbar(&h1, Taskbar::Busy); } let _ = h1.emit("jobs", ()); })), ..Default::default() });
            app.controls.lock().unwrap().insert(id, ctl.clone());
            app.db.set_job(id, "kalibrasi", "");
            taskbar(&handle, Taskbar::Busy);
            let percent = AtomicU64::new(0);
            let _ = handle.emit("jobs", ());
            crate::win::keep_awake(true);
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_job(&app, &handle, id, &json_text, &ctl, &percent)))
                .unwrap_or_else(|_| Err("Render berhenti karena galat internal".into()));
            crate::win::keep_awake(false);
            finished = matches!(result, Ok(Some(_)) | Err(_));
            match result {
                Ok(Some((info, inspect))) => {
                    if inspect.is_some() { app.checking.lock().unwrap().insert(id); }
                    app.db.set_job(id, "selesai", &info);
                    if info.starts_with(engine::GPU_FALLBACK) { let _ = handle.emit("notice", engine::GPU_FALLBACK); }
                    if let Some((asset, path, st)) = inspect {
                        let (a2, h2) = (app.clone(), handle.clone());
                        checking.push(std::thread::spawn(move || {
                            let result = crate::studio::inspect_asset(&a2, asset, &path, Some(&st));
                            a2.db.set_job(id, "selesai", &format!("{info}\n{result}"));
                            a2.checking.lock().unwrap().remove(&id);
                            let _ = h2.emit("jobs", ());
                        }));
                    }
                }
                Ok(None) if ctl.cancel.load(Ordering::SeqCst) => { let _ = std::fs::remove_dir_all(app.data.join("work").join(id.to_string())); app.db.set_job(id, "batal", ""); }
                Ok(None) => app.db.set_job(id, "jeda", &match percent.load(Ordering::SeqCst) { 0 => String::new(), p => format!("Dijeda di {p}%") }),
                Err(e) if e.starts_with(engine::GPU_STOPPED) => {
                    crate::studio::log(&app.data, &format!("job {id}"), &e);
                    app.db.set_job(id, "tanya", &e);
                    let _ = handle.emit("notice", "Encoder GPU gagal di tengah render. Pilih tindakan di antrean.");
                }
                Err(e) => { let e = if e.trim().is_empty() { "Gagal tanpa keterangan dari sistem".to_string() } else { e }; crate::studio::log(&app.data, &format!("job {id}"), &e); app.db.set_job(id, "gagal", &e) }
            }
            app.controls.lock().unwrap().remove(&id);
            taskbar(&handle, Taskbar::Idle);
            let _ = handle.emit("jobs", ());
        }
        for t in checking { let _ = t.join(); }
        if finished { power_after(&app, &handle); }
        if rx.recv().is_err() { return; }
    }
}

fn thumbnail(app: &App, path: &Path) -> String {
    if path.is_dir() { return String::new(); }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let out = app.data.join("thumbs").join(format!("{stamp}.jpg"));
    // Gambar diam tidak bisa dilompati dengan -ss, jadi percobaan terakhir tanpa lompatan.
    for seek in [Some("5"), Some("0"), None] {
        let mut a = s(&["-y", "-v", "error"]);
        if let Some(t) = seek { a.extend(s(&["-ss", t])); }
        a.push("-i".into());
        a.push(path.to_string_lossy().into_owned());
        a.extend(s(&["-frames:v", "1", "-vf", "scale=320:-2", "-q:v", "4"]));
        a.push(out.to_string_lossy().into_owned());
        if ffmpeg::run("ffmpeg", &a).is_ok() && out.exists() { return out.to_string_lossy().into_owned(); }
    }
    String::new()
}

/// Daftarkan hasil sebagai aset. Mengembalikan id bila perlu diperiksa kualitasnya.
fn register(app: &App, st: &Settings, path: &Path, info: &str, secs: f64, settings: &str) -> Result<Option<i64>, String> {
    let size = std::fs::metadata(path).map(|m| m.len() as i64).unwrap_or(0);
    let name = path.file_name().unwrap().to_string_lossy();
    app.db.add_asset(&name, &path.to_string_lossy(), &thumbnail(app, path), info, size, secs, settings, st.ai_code)?;
    if ["jpg-thumb", "png-seq"].contains(&st.format.as_str()) { return Ok(None); }
    app.db.with(|c| c.query_row("SELECT id FROM assets WHERE path=?", [path.to_string_lossy()], |r| r.get::<_, i64>(0))).map(Some)
}

#[tauri::command]
fn load(app: S) -> Value {
    let videos = dirs::video_dir().unwrap_or_else(|| ".".into()).join("StockMotion");
    let _ = std::fs::create_dir_all(&videos);
    *app.monitor.dir.lock().unwrap() = videos.to_string_lossy().into_owned();
    json!({ "checked": app.db.kv("checked").is_some(), "draft": app.db.kv("draft").and_then(|t| serde_json::from_str::<Value>(&t).ok()), "outDir": videos.to_string_lossy() })
}
#[tauri::command]
fn save(app: S, settings: Settings) -> Result<String, String> {
    app.db.set_kv("draft", &serde_json::to_string(&settings).map_err(|e| e.to_string())?)?;
    *app.monitor.dir.lock().unwrap() = settings.out_dir.clone();
    let mut prev = app.preview.lock().unwrap();
    app.local.drop_doc(&prev);
    *prev = app.local.add(&settings.code, &settings.project_dir);
    Ok(app.local.base(&prev))
}
/// Alasan tombol Render dinonaktifkan; teks kosong berarti pengaturan sah. Aturannya sama dengan saat render.
pub fn invalid_reason(settings: &Settings) -> String {
    if settings.code.trim().is_empty() { return "Editor masih kosong. Pilih template atau tempel kode.".into(); }
    if settings.range_to > 0.0 && settings.range_to <= settings.range_from { return "Cuplikan: nilai 'sampai' harus lebih besar dari 'dari'.".into(); }
    engine::normalize(settings).err().unwrap_or_default()
}
#[tauri::command]
fn validate(settings: Settings) -> String { invalid_reason(&settings) }
#[tauri::command]
async fn ffmpeg_ok() -> bool { blocking(|| Ok(["ffmpeg", "ffprobe"].iter().all(|n| ffmpeg::run(n, &s(&["-version"])).is_ok()))).await.unwrap_or(false) }
#[tauri::command]
fn read_file(path: String) -> Result<String, String> { std::fs::read_to_string(path).map_err(|e| e.to_string()) }
#[tauri::command]
async fn loop_check(app: S<'_>, settings: Settings) -> Result<f64, String> {
    let a = app.inner().clone();
    blocking(move || { let _h = a.heavy.try_lock().map_err(|_| "Sedang merender.")?; engine::loop_check(&a.local, &settings).map(|l| l.changed) }).await
}
#[tauri::command]
fn enqueue(app: S, settings: Settings) -> Result<i64, String> {
    engine::normalize(&settings)?;
    let id = app.db.add_job(&settings.name, &serde_json::to_string(&settings).map_err(|e| e.to_string())?)?;
    let _ = app.wake.send(());
    Ok(id)
}
#[tauri::command]
fn jobs(app: S) -> Result<Vec<Job>, String> {
    let mut list = app.db.jobs()?;
    let checking = app.checking.lock().unwrap();
    for j in list.iter_mut() { j.checking = checking.contains(&j.id); }
    Ok(list)
}
#[tauri::command]
fn control(app: S, id: i64, action: String) {
    let running = app.controls.lock().unwrap().get(&id).cloned();
    let status = app.db.job_status(id);
    let allowed = crate::check::actions(&status);
    if !allowed.contains(&action.as_str()) && !(action == "lanjut" && allowed.contains(&"coba")) { return; }
    match (action.as_str(), running) {
        ("jeda", Some(c)) => c.pause.store(true, Ordering::SeqCst),
        ("batal", Some(c)) => c.cancel.store(true, Ordering::SeqCst),
        ("jeda", None) => app.db.set_job(id, "jeda", ""),
        ("batal", None) => { let _ = std::fs::remove_dir_all(app.data.join("work").join(id.to_string())); app.db.set_job(id, "batal", ""); }
        ("lanjut" | "gpu", None) => { app.db.set_job(id, "antre", ""); let _ = app.wake.send(()); }
        ("cpu", None) => match app.db.job_use_cpu(id) {
            Ok(()) => { app.db.set_job(id, "antre", ""); let _ = app.wake.send(()); }
            Err(e) => crate::studio::log(&app.data, &format!("job {id}"), &e),
        },
        ("hapus", None) => { let _ = std::fs::remove_dir_all(app.data.join("work").join(id.to_string())); app.db.delete_job(id); }
        _ => {}
    }
}
#[tauri::command]
fn monitor(app: S) -> Sample { app.monitor.last.lock().unwrap().clone() }
#[tauri::command]
fn assets(app: S, search: String, sort: String) -> Result<Vec<Asset>, String> {
    let mut list = app.db.assets(&search, &sort)?;
    for a in list.iter_mut() { if !a.thumb.is_empty() { a.thumb = app.local.add_media(a.thumb.clone().into()); } }
    Ok(list)
}
/// Berkas yang tidak bisa diputar WebView2 (ProRes, H.265, GIF) dibuatkan proxy H.264 kecil.
#[tauri::command]
async fn asset_url(app: S<'_>, id: i64) -> Result<String, String> {
    let a = app.inner().clone();
    blocking(move || {
        let path = PathBuf::from(a.db.asset_field(id, "path")?);
        if !path.is_file() { return Err("File tidak ada atau berupa folder frame.".into()); }
        let text = path.to_string_lossy().into_owned();
        let mut q = s(&["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=codec_name", "-of", "csv=p=0"]);
        q.push(text.clone());
        let codec = ffmpeg::run("ffprobe", &q)?.trim().to_string();
        let ext = path.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ["h264", "vp9", "av1"].contains(&codec.as_str()) && ext != "mov" { return Ok(a.local.add_media(path)); }
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        let stamp = meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        let proxy = a.data.join("proxy").join(format!("{id}-{}-{stamp}.mp4", meta.len()));
        if !proxy.is_file() {
            std::fs::create_dir_all(proxy.parent().unwrap()).map_err(|e| e.to_string())?;
            let part = proxy.with_extension("part.mp4");
            let mut c = s(&["-y", "-v", "error", "-i"]);
            c.push(text);
            c.extend(s(&["-vf", "scale='min(960,iw)':-2,pad=ceil(iw/2)*2:ceil(ih/2)*2", "-c:v", "libx264", "-preset", "veryfast", "-crf", "23", "-pix_fmt", "yuv420p", "-an", "-movflags", "+faststart"]));
            c.push(part.to_string_lossy().into_owned());
            ffmpeg::run("ffmpeg", &c)?;
            std::fs::rename(&part, &proxy).map_err(|e| e.to_string())?;
        }
        Ok(a.local.add_media(proxy))
    }).await
}
#[tauri::command]
fn asset_settings(app: S, id: i64) -> Result<Value, String> { serde_json::from_str(&app.db.asset_field(id, "settings")?).map_err(|_| "Video impor tidak menyimpan proyek.".to_string()) }
#[tauri::command]
fn asset_meta(app: S, id: i64, title: String, keywords: String, category: String, status: String, reason: String) -> Result<(), String> {
    let title: String = title.chars().take(70).collect();
    app.db.update_meta(id, &title, &crate::studio::merge_keywords("", &keywords), &category, &status, &reason)
}
#[tauri::command]
fn asset_rename(app: S, id: i64, name: String) -> Result<(), String> {
    let old = PathBuf::from(app.db.asset_field(id, "path")?);
    let clean: String = name.chars().filter(|c| c.is_alphanumeric() || " _.-".contains(*c)).collect();
    if clean.trim().is_empty() { return Err("Nama kosong".into()); }
    let ext = old.extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default();
    let new = old.with_file_name(format!("{}{ext}", clean.trim().trim_end_matches(&ext)));
    if new.exists() { return Err("Nama itu sudah dipakai".into()); }
    std::fs::rename(&old, &new).map_err(|e| e.to_string())?;
    app.db.rename(id, &new.file_name().unwrap().to_string_lossy(), &new.to_string_lossy())
}
/// Pindahkan ke Recycle Bin; tidak pernah menghapus permanen.
pub fn recycle(path: &std::path::Path) -> Result<(), String> {
    if path.exists() { trash::delete(path).map_err(|e| format!("Tidak bisa dipindahkan ke Recycle Bin: {e}"))?; }
    Ok(())
}
#[tauri::command]
fn asset_delete(app: S, id: i64) -> Result<(), String> {
    let path = PathBuf::from(app.db.asset_field(id, "path")?);
    recycle(&path)?;
    app.db.delete_asset(id);
    Ok(())
}
#[tauri::command]
fn asset_reveal(app: S, id: i64) -> Result<(), String> { reveal(PathBuf::from(app.db.asset_field(id, "path")?)) }
#[tauri::command]
fn job_reveal(app: S, id: i64) -> Result<(), String> {
    let path: String = app.db.with(|c| c.query_row("SELECT output FROM jobs WHERE id=?", [id], |r| r.get(0)))?;
    if path.is_empty() { return Err("Lokasi hasil job ini tidak tercatat.".into()); }
    reveal(PathBuf::from(path))
}
#[tauri::command]
fn browser_ok() -> bool { crate::browser::find_browser().is_ok() }
/// U-01: tombol perbaikan di layar pemeriksaan sistem.
#[tauri::command]
fn open_fix(what: String) -> Result<(), String> {
    match what.as_str() {
        "browser" => std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" }).arg("https://www.microsoft.com/edge/download").spawn().map(|_| ()).map_err(|e| e.to_string()),
        "ffmpeg" => {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let found = exe.ancestors().skip(1).take(5).map(|d| d.join("PASANG-FFMPEG.bat")).find(|p| p.is_file());
            reveal(found.unwrap_or(exe))
        }
        _ => Err("Perbaikan tidak dikenal.".into()),
    }
}
fn reveal(path: PathBuf) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Explorer butuh tanda kutip hanya di sekitar path; jalur berspasi gagal bila seluruh argumen dikutip.
        let full = std::path::absolute(&path).map_err(|e| e.to_string())?;
        std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", full.display())).spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    std::process::Command::new("xdg-open").arg(path.parent().unwrap_or(&path)).spawn().map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
async fn import_folder(app: S<'_>, dir: String) -> Result<u32, String> {
    let a = app.inner().clone();
    blocking(move || {
        let known: std::collections::HashSet<String> = a.db.assets("", "")?.into_iter().map(|x| x.path).collect();
        let mut n = 0;
        for e in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            let p = e.path();
            let video = p.extension().is_some_and(|x| ["mp4", "mov", "webm", "gif"].contains(&x.to_string_lossy().to_lowercase().as_str()));
            if !video || known.contains(&*p.to_string_lossy()) { continue; }
            a.db.add_asset(&e.file_name().to_string_lossy(), &p.to_string_lossy(), &thumbnail(&a, &p), "Video impor", e.metadata().map(|m| m.len() as i64).unwrap_or(0), 0.0, "", true)?;
            n += 1;
        }
        Ok(n)
    }).await
}
/// Batas sesuai halaman "CSV requirements" Adobe Stock: nama 30, judul 70, keyword 50.
pub fn csv_rows(list: &[Asset]) -> Result<String, String> {
    let q = |v: &str| format!("\"{}\"", v.replace('"', "\"\"").replace(['\r', '\n'], " "));
    let mut out = String::from("Filename,Title,Keywords,Category,Releases\n");
    let mut bad = vec![];
    for a in list {
        let keys: Vec<&str> = a.keywords.split(',').map(str::trim).filter(|k| !k.is_empty()).collect();
        if a.name.chars().count() > 30 { bad.push(format!("{}: nama file lebih dari 30 karakter", a.name)); }
        if a.title.trim().is_empty() || a.title.chars().count() > 70 { bad.push(format!("{}: judul wajib diisi, maksimal 70 karakter", a.name)); }
        if keys.is_empty() || keys.len() > 50 { bad.push(format!("{}: keyword 1 sampai 50", a.name)); }
        out += &format!("{},{},{},{},\n", q(&a.name), q(&a.title), q(&keys.join(", ")), a.category.trim());
    }
    if bad.is_empty() { Ok(out) } else { Err(bad.join("\n")) }
}
#[tauri::command]
fn export_csv(app: S, path: String, ids: Vec<i64>) -> Result<u32, String> {
    let list: Vec<Asset> = app.db.assets("", "nama")?.into_iter().filter(|a| ids.contains(&a.id)).collect();
    if list.is_empty() { return Err("Centang aset yang ingin diekspor.".into()); }
    std::fs::write(path, csv_rows(&list)?).map_err(|e| e.to_string())?;
    Ok(list.len() as u32)
}

pub fn run() {
    crate::v5::started();
    std::thread::spawn(crate::browser::sweep);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|t| {
            let data = t.path().app_data_dir()?;
            std::fs::create_dir_all(data.join("thumbs"))?;
            let (wake, rx) = std::sync::mpsc::channel();
            let app = Arc::new(App { local: Local::start()?, start_at: Default::default(), after: Default::default(), ai_key: Default::default(), db: Db::open(&data.join("stockmotion.db"))?, monitor: Monitor::start(), data, controls: Default::default(), heavy: Mutex::new(()), preview: Default::default(), checking: Default::default(), wake });
            t.manage(app.clone());
            let handle = t.handle().clone();
            std::thread::spawn(move || worker_loop(app, handle, rx));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![load, save, read_file, loop_check, enqueue, jobs, control, monitor, assets, asset_url, asset_settings, asset_meta, asset_rename, asset_delete, asset_reveal, import_folder, export_csv,
            crate::studio::system_check, crate::studio::read_log, crate::studio::log_ui, crate::studio::version_save, crate::studio::versions, crate::studio::version_get,
            crate::studio::template_save, crate::studio::templates, crate::studio::template_delete, crate::studio::profile,
            crate::studio::ai_config, crate::studio::ai_save, crate::studio::ai_run, crate::studio::ai_meta,
            crate::studio::auto_meta, crate::studio::bulk_meta, crate::studio::presets, crate::studio::presets_save, crate::studio::quality, crate::studio::verdict, validate, ffmpeg_ok, browser_ok, open_fix, job_reveal, crate::studio::shorten_names,
            crate::studio::import_sales, crate::studio::dashboard, crate::studio::moments, crate::studio::moments_save,
            crate::studio::backup, crate::studio::restore, crate::studio::cleaner,
            crate::studio::job_move, crate::studio::job_get, crate::studio::job_update, crate::studio::schedule, crate::studio::schedule_get,
            crate::v5::ready, crate::v5::checklist, crate::v5::organize, crate::v5::collections, crate::v5::themes, crate::v5::open_project, crate::v5::save_project,
            crate::v5::export_package, crate::v5::import_package, crate::v5::bench, crate::v5::perf_read, crate::v5::preview_doc, crate::v5::preview_drop])
        .build(tauri::generate_context!())
        .expect("gagal menjalankan aplikasi")
        .run(|_, event| { if let tauri::RunEvent::Exit = event { crate::browser::drain(); } });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn asset(name: &str, title: &str, keys: &str) -> Asset { Asset { id: 1, name: name.into(), path: String::new(), thumb: String::new(), info: String::new(), size: 0, created: 0, render_seconds: 0.0, ai: true, title: title.into(), keywords: keys.into(), category: "8".into(), status: "siap".into(), reason: String::new(), missing: false, collection: String::new(), tags: String::new(), verdict: String::new() } }
    #[test] fn alasan_render_tidak_aktif() {
        let ok = Settings { code: "<canvas></canvas>".into(), ..Default::default() };
        assert_eq!(invalid_reason(&ok), "");
        assert!(invalid_reason(&Settings { code: "  ".into(), ..ok.clone() }).contains("kosong"));
        assert!(invalid_reason(&Settings { duration: 0.0, ..ok.clone() }).contains("Durasi"));
        assert!(invalid_reason(&Settings { preset: "adobe".into(), duration: 90.0, ..ok.clone() }).contains("60 detik"));
        assert!(invalid_reason(&Settings { range_from: 5.0, range_to: 2.0, ..ok }).contains("Cuplikan"));
    }
    #[test] fn keyword_duplikat_dihapus() { assert_eq!(crate::studio::merge_keywords("", "Laut, laut , ombak,, LAUT"), "Laut, ombak"); }
    #[test] fn hapus_masuk_recycle_bin() {
        let dir = dirs::data_dir().unwrap().join(format!("sm-trash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("hapus-aman.mp4");
        std::fs::write(&file, "x").unwrap();
        recycle(&file).unwrap();
        assert!(!file.exists());
        let found: Vec<_> = trash::os_limited::list().unwrap().into_iter().filter(|i| i.original_path() == file).collect();
        assert_eq!(found.len(), 1, "harus ada di Recycle Bin");
        trash::os_limited::purge_all(found).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test] fn csv_memeriksa_batas() {
        assert!(csv_rows(&[asset("a.mp4", "Judul \"x\"", "a, b")]).unwrap().contains("\"Judul \"\"x\"\"\",\"a, b\",8,"));
        assert!(csv_rows(&[asset("a.mp4", &"x".repeat(71), "a")]).is_err());
        assert!(csv_rows(&[asset(&format!("{}.mp4", "n".repeat(30)), "t", "a")]).is_err());
    }
}

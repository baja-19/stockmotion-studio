//! SQLite: antrean job, aset, dan draf.
use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;

pub struct Db(Mutex<Connection>);

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Job { pub id: i64, pub name: String, pub status: String, pub message: String, pub output: String, pub actions: Vec<&'static str>,
    /// Kualitas hasil masih diperiksa di latar (diisi aplikasi, tidak disimpan).
    pub checking: bool }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset { pub id: i64, pub name: String, pub path: String, pub thumb: String, pub info: String, pub size: i64, pub created: i64, pub render_seconds: f64, pub ai: bool, pub title: String, pub keywords: String, pub category: String, pub status: String, pub reason: String, pub missing: bool, pub collection: String, pub tags: String, pub verdict: String }

fn e<T>(r: rusqlite::Result<T>) -> Result<T, String> { r.map_err(|x| x.to_string()) }

impl Db {
    pub fn open(path: &Path) -> Result<Db, String> {
        let c = e(Connection::open(path))?;
        e(c.execute_batch("
          CREATE TABLE IF NOT EXISTS jobs(id INTEGER PRIMARY KEY, name TEXT, settings TEXT, status TEXT, message TEXT DEFAULT '');
          CREATE TABLE IF NOT EXISTS assets(id INTEGER PRIMARY KEY, name TEXT, path TEXT UNIQUE, thumb TEXT DEFAULT '', info TEXT, size INTEGER, created INTEGER DEFAULT (strftime('%s','now')),
            render_seconds REAL DEFAULT 0, settings TEXT DEFAULT '', ai INTEGER DEFAULT 1, title TEXT DEFAULT '', keywords TEXT DEFAULT '', category TEXT DEFAULT '', status TEXT DEFAULT 'siap', reason TEXT DEFAULT '');
          CREATE TABLE IF NOT EXISTS kv(k TEXT PRIMARY KEY, v TEXT);
          CREATE TABLE IF NOT EXISTS versions(id INTEGER PRIMARY KEY, name TEXT, code TEXT, created INTEGER DEFAULT (strftime('%s','now')));
          CREATE TABLE IF NOT EXISTS templates(id INTEGER PRIMARY KEY, name TEXT, code TEXT, thumb TEXT DEFAULT '', created INTEGER DEFAULT (strftime('%s','now')));
          CREATE TABLE IF NOT EXISTS sales(id INTEGER PRIMARY KEY, key TEXT UNIQUE, date TEXT, name TEXT, amount REAL);
          UPDATE jobs SET status='jeda', message='Terputus. Tekan Lanjut.' WHERE status IN ('kalibrasi','render','gabung','antre');"))?;
        // Kolom baru untuk database versi 3; galat "kolom sudah ada" diabaikan.
        for sql in ["ALTER TABLE jobs ADD COLUMN pos REAL DEFAULT 0", "ALTER TABLE assets ADD COLUMN phash TEXT DEFAULT ''", "ALTER TABLE assets ADD COLUMN quality TEXT DEFAULT ''", "ALTER TABLE assets ADD COLUMN collection TEXT DEFAULT ''", "ALTER TABLE assets ADD COLUMN tags TEXT DEFAULT ''", "ALTER TABLE jobs ADD COLUMN output TEXT DEFAULT ''", "ALTER TABLE assets ADD COLUMN verdict TEXT DEFAULT ''", "ALTER TABLE assets ADD COLUMN report TEXT DEFAULT ''"] { let _ = c.execute(sql, []); }
        e(c.execute("UPDATE jobs SET pos=id WHERE pos=0 OR pos IS NULL", []))?;
        Ok(Db(Mutex::new(c)))
    }
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, String> { e(f(&self.0.lock().unwrap())) }
    pub fn set_kv(&self, k: &str, v: &str) -> Result<(), String> { e(self.0.lock().unwrap().execute("INSERT OR REPLACE INTO kv VALUES(?,?)", params![k, v])).map(|_| ()) }
    pub fn kv(&self, k: &str) -> Option<String> { self.0.lock().unwrap().query_row("SELECT v FROM kv WHERE k=?", [k], |r| r.get(0)).ok() }
    pub fn add_job(&self, name: &str, settings: &str) -> Result<i64, String> { let c = self.0.lock().unwrap(); e(c.execute("INSERT INTO jobs(name,settings,status,pos) VALUES(?,?,'antre',(SELECT COALESCE(MAX(pos),0)+1 FROM jobs))", params![name, settings]))?; Ok(c.last_insert_rowid()) }
    pub fn next_job(&self) -> Option<(i64, String)> { self.0.lock().unwrap().query_row("SELECT id,settings FROM jobs WHERE status='antre' ORDER BY pos, id LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?))).ok() }
    pub fn set_job(&self, id: i64, status: &str, message: &str) { let _ = self.0.lock().unwrap().execute("UPDATE jobs SET status=?, message=? WHERE id=?", params![status, message, id]); }
    pub fn job_status(&self, id: i64) -> String { self.0.lock().unwrap().query_row("SELECT status FROM jobs WHERE id=?", [id], |r| r.get(0)).unwrap_or_default() }
    /// F-02: pengguna menyetujui CPU untuk job ini.
    pub fn job_use_cpu(&self, id: i64) -> Result<(), String> {
        let c = self.0.lock().unwrap();
        let text: String = e(c.query_row("SELECT settings FROM jobs WHERE id=?", [id], |r| r.get(0)))?;
        let mut v: serde_json::Value = serde_json::from_str(&text).map_err(|x| x.to_string())?;
        v["gpu"] = false.into();
        e(c.execute("UPDATE jobs SET settings=? WHERE id=?", params![v.to_string(), id])).map(|_| ())
    }
    pub fn set_output(&self, id: i64, path: &str) { let _ = self.0.lock().unwrap().execute("UPDATE jobs SET output=? WHERE id=?", params![path, id]); }
    pub fn delete_job(&self, id: i64) { let _ = self.0.lock().unwrap().execute("DELETE FROM jobs WHERE id=?", [id]); }
    pub fn jobs(&self) -> Result<Vec<Job>, String> {
        let c = self.0.lock().unwrap();
        let mut q = e(c.prepare("SELECT id,name,status,message,output FROM jobs ORDER BY pos, id"))?;
        let rows = e(q.query_map([], |r| { let status: String = r.get(2)?; let actions = crate::check::actions(&status).to_vec(); Ok(Job { id: r.get(0)?, name: r.get(1)?, status, message: r.get(3)?, output: r.get(4)?, actions, checking: false }) }))?;
        e(rows.collect())
    }
    pub fn add_asset(&self, name: &str, path: &str, thumb: &str, info: &str, size: i64, secs: f64, settings: &str, ai: bool) -> Result<(), String> {
        e(self.0.lock().unwrap().execute("INSERT OR IGNORE INTO assets(name,path,thumb,info,size,render_seconds,settings,ai) VALUES(?,?,?,?,?,?,?,?)", params![name, path, thumb, info, size, secs, settings, ai])).map(|_| ())
    }
    pub fn assets(&self, search: &str, sort: &str) -> Result<Vec<Asset>, String> {
        let order = match sort { "nama" => "name COLLATE NOCASE", "ukuran" => "size DESC", _ => "created DESC, id DESC" };
        let c = self.0.lock().unwrap();
        let mut q = e(c.prepare(&format!("SELECT id,name,path,thumb,info,size,created,render_seconds,ai,title,keywords,category,status,reason,collection,tags,verdict FROM assets WHERE name||' '||title||' '||keywords||' '||status||' '||info||' '||collection||' '||tags LIKE ?1 ORDER BY {order}")))?;
        let rows = e(q.query_map([format!("%{search}%")], |r| { let path: String = r.get(2)?; let missing = !Path::new(&path).exists(); Ok(Asset { id: r.get(0)?, name: r.get(1)?, path, thumb: r.get(3)?, info: r.get(4)?, size: r.get(5)?, created: r.get(6)?, render_seconds: r.get(7)?, ai: r.get(8)?, title: r.get(9)?, keywords: r.get(10)?, category: r.get(11)?, status: r.get(12)?, reason: r.get(13)?, missing, collection: r.get(14)?, tags: r.get(15)?, verdict: r.get(16)? }) }))?;
        e(rows.collect())
    }
    pub fn asset_field(&self, id: i64, field: &str) -> Result<String, String> {
        if !["path", "thumb", "settings"].contains(&field) { return Err("kolom tidak dikenal".into()); }
        e(self.0.lock().unwrap().query_row(&format!("SELECT {field} FROM assets WHERE id=?"), [id], |r| r.get(0)))
    }
    pub fn update_meta(&self, id: i64, title: &str, keywords: &str, category: &str, status: &str, reason: &str) -> Result<(), String> {
        e(self.0.lock().unwrap().execute("UPDATE assets SET title=?, keywords=?, category=?, status=?, reason=? WHERE id=?", params![title, keywords, category, status, reason, id])).map(|_| ())
    }
    pub fn rename(&self, id: i64, name: &str, path: &str) -> Result<(), String> { e(self.0.lock().unwrap().execute("UPDATE assets SET name=?, path=? WHERE id=?", params![name, path, id])).map(|_| ()) }
    pub fn delete_asset(&self, id: i64) { let _ = self.0.lock().unwrap().execute("DELETE FROM assets WHERE id=?", [id]); }
}

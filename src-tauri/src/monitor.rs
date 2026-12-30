use serde::Serialize;
use std::collections::HashSet;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use sysinfo::{Disks, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Sample { pub ram_app: u64, pub ram_used: u64, pub ram_total: u64, pub cpu_app: f32, pub cpu: f32, pub gpu: i32, pub gpu_encode: i32, pub disk_free: u64, pub disk_total: u64 }

#[derive(Clone)]
pub struct Monitor { pub last: Arc<Mutex<Sample>>, pub dir: Arc<Mutex<String>> }

/// (memori, CPU%) semua proses turunan `own`: WebView2, worker browser, dan FFmpeg.
pub fn tree_usage(sys: &System, own: Pid) -> (u64, f32) {
    let mut tree: HashSet<Pid> = HashSet::from([own]);
    loop {
        let before = tree.len();
        for (pid, p) in sys.processes() { if p.thread_kind().is_none() && p.parent().is_some_and(|x| tree.contains(&x)) { tree.insert(*pid); } }
        if tree.len() == before { break; }
    }
    let cores = sys.cpus().len().max(1) as f32;
    tree.iter().filter_map(|p| sys.process(*p)).fold((0, 0.0), |a, p| (a.0 + p.memory(), a.1 + p.cpu_usage() / cores))
}

impl Monitor {
    pub fn start() -> Monitor {
        let m = Monitor { last: Default::default(), dir: Arc::new(Mutex::new(".".into())) };
        let gpu = Arc::new((AtomicI32::new(-1), AtomicI32::new(-1)));
        let me = m.clone();
        std::thread::spawn(move || {
            let mut sys = System::new();
            let own = Pid::from_u32(std::process::id());
            // Dibuat di dalam thread: handle PDH tidak boleh dipindah antar thread.
            #[cfg(windows)]
            let mut counter = crate::pdh::Gpu::open();
            loop {
                sys.refresh_memory();
                sys.refresh_cpu_usage();
                sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::new().with_memory().with_cpu());
                let (ram_app, cpu_app) = tree_usage(&sys, own);
                let dir = std::fs::canonicalize(me.dir.lock().unwrap().clone()).unwrap_or_default();
                let dir = dir.to_string_lossy().trim_start_matches(r"\\?\").to_string();
                let disks = Disks::new_with_refreshed_list();
                let disk = disks.iter().filter(|d| dir.starts_with(&*d.mount_point().to_string_lossy())).max_by_key(|d| d.mount_point().as_os_str().len());
                #[cfg(windows)]
                if let Some(c) = counter.as_mut() {
                    if let Some((draw, encode)) = c.read() { gpu.0.store(draw, Ordering::Relaxed); gpu.1.store(encode, Ordering::Relaxed); }
                }
                *me.last.lock().unwrap() = Sample { ram_app, ram_used: sys.used_memory(), ram_total: sys.total_memory(), cpu_app, cpu: sys.global_cpu_usage(), gpu: gpu.0.load(Ordering::Relaxed), gpu_encode: gpu.1.load(Ordering::Relaxed), disk_free: disk.map(|d| d.available_space()).unwrap_or(0), disk_total: disk.map(|d| d.total_space()).unwrap_or(0) };
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        });
        m
    }
}


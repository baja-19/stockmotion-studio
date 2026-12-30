//! Panggilan Windows: enkripsi kunci (DPAPI), jaga laptop tetap bangun, sleep, dan shutdown.
//! Di sistem lain semua fungsi menolak atau tidak melakukan apa-apa.

#[cfg(windows)]
mod ffi {
    #[repr(C)]
    pub struct Blob { pub len: u32, pub data: *mut u8 }
    #[link(name = "crypt32")]
    extern "system" {
        pub fn CryptProtectData(input: *const Blob, desc: *const u16, entropy: *const Blob, reserved: *const u8, prompt: *const u8, flags: u32, output: *mut Blob) -> i32;
        pub fn CryptUnprotectData(input: *const Blob, desc: *mut *mut u16, entropy: *const Blob, reserved: *const u8, prompt: *const u8, flags: u32, output: *mut Blob) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn LocalFree(p: *mut u8) -> *mut u8;
        pub fn SetThreadExecutionState(flags: u32) -> u32;
    }
    #[link(name = "powrprof")]
    extern "system" { pub fn SetSuspendState(hibernate: u8, force: u8, no_wake: u8) -> u8; }
}

#[cfg(windows)]
fn dpapi(data: &[u8], protect: bool) -> Result<Vec<u8>, String> {
    use ffi::*;
    let input = Blob { len: data.len() as u32, data: data.as_ptr() as *mut u8 };
    let mut out = Blob { len: 0, data: std::ptr::null_mut() };
    // SAFETY: input menunjuk ke `data` selama panggilan; hasil disalin lalu dibebaskan dengan LocalFree.
    unsafe {
        let ok = if protect { CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), 1, &mut out) }
            else { CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), 1, &mut out) };
        if ok == 0 { return Err("Enkripsi Windows (DPAPI) gagal".into()); }
        let v = std::slice::from_raw_parts(out.data, out.len as usize).to_vec();
        LocalFree(out.data);
        Ok(v)
    }
}

/// Enkripsi untuk disimpan di disk. Hanya akun Windows yang sama yang bisa membukanya.
pub fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
    #[cfg(windows)]
    { dpapi(data, true) }
    #[cfg(not(windows))]
    { let _ = data; Err("Penyimpanan kunci terenkripsi hanya ada di Windows".into()) }
}
pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
    #[cfg(windows)]
    { dpapi(data, false) }
    #[cfg(not(windows))]
    { let _ = data; Err("Penyimpanan kunci terenkripsi hanya ada di Windows".into()) }
}

/// Cegah laptop tidur sendiri selama render.
pub fn keep_awake(on: bool) {
    #[cfg(windows)]
    // SAFETY: hanya mengubah status daya thread pemanggil.
    unsafe { ffi::SetThreadExecutionState(if on { 0x8000_0001 } else { 0x8000_0000 }); }
    #[cfg(not(windows))]
    let _ = on;
}

pub fn power(action: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        match action {
            // SAFETY: panggilan sistem tanpa pointer.
            "sleep" => if unsafe { ffi::SetSuspendState(0, 0, 0) } != 0 { Ok(()) } else { Err("Sleep ditolak Windows".into()) },
            "shutdown" => crate::browser::quiet(&mut std::process::Command::new("shutdown")).args(["/s", "/t", "0"]).spawn().map(|_| ()).map_err(|e| e.to_string()),
            _ => Ok(()),
        }
    }
    #[cfg(not(windows))]
    { let _ = action; Err("Sleep dan shutdown hanya tersedia di Windows".into()) }
}

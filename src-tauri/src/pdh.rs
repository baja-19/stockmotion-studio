//! Penghitung performa GPU Windows lewat PDH (semua merek), tanpa PowerShell atau WMI.
#![cfg_attr(not(windows), allow(dead_code))]
use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct Item { name: *const u16, status: u32, value: f64 }

#[cfg_attr(windows, link(name = "pdh"))]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut *mut c_void) -> u32;
    fn PdhAddEnglishCounterW(query: *mut c_void, path: *const u16, user: usize, counter: *mut *mut c_void) -> u32;
    fn PdhCollectQueryData(query: *mut c_void) -> u32;
    fn PdhGetFormattedCounterArrayW(counter: *mut c_void, format: u32, size: *mut u32, count: *mut u32, items: *mut c_void) -> u32;
    fn PdhCloseQuery(query: *mut c_void) -> u32;
}

const MORE_DATA: u32 = 0x8000_07D2;
const FMT_DOUBLE: u32 = 0x200;

pub struct Gpu { query: *mut c_void, counter: *mut c_void }

impl Gpu {
    pub fn open() -> Option<Gpu> {
        let path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0".encode_utf16().collect();
        let (mut query, mut counter) = (std::ptr::null_mut(), std::ptr::null_mut());
        unsafe {
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 { return None; }
            if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 { PdhCloseQuery(query); return None; }
            PdhCollectQueryData(query);
            Some(Gpu { query, counter })
        }
    }

    /// (penggambaran %, encoder video %) untuk seluruh sistem.
    pub fn read(&mut self) -> Option<(i32, i32)> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 { return None; }
            let (mut size, mut count) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(self.counter, FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut()) != MORE_DATA { return None; }
            let mut buf = vec![0u64; size as usize / 8 + 1];
            if PdhGetFormattedCounterArrayW(self.counter, FMT_DOUBLE, &mut size, &mut count, buf.as_mut_ptr().cast()) != 0 { return None; }
            let items = std::slice::from_raw_parts(buf.as_ptr().cast::<Item>(), count as usize);
            let (mut draw, mut encode) = (0.0, 0.0);
            for it in items {
                if it.status > 1 || it.name.is_null() { continue; }
                let mut n = 0;
                while *it.name.add(n) != 0 { n += 1; }
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(it.name, n));
                if name.contains("engtype_3D") { draw += it.value; } else if name.contains("engtype_Video") { encode += it.value; }
            }
            Some((draw.round().min(100.0) as i32, encode.round().min(100.0) as i32))
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) { unsafe { PdhCloseQuery(self.query); } }
}

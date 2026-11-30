use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::imageops::FilterType as ResizeFilter;
use image::ImageEncoder;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Manages real website favicons, downscaled to 24x24 and compressed into ultra-small PNGs (~300-900 bytes).
#[derive(Clone)]
pub struct FaviconStore {
    dir: PathBuf,
    cache: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    in_flight: Arc<Mutex<HashSet<String>>>,
}

impl FaviconStore {
    pub fn new(base_dir: PathBuf) -> Self {
        let dir = base_dir.join("favicons");
        let _ = fs::create_dir_all(&dir);
        Self {
            dir,
            cache: Arc::new(Mutex::new(HashMap::new())),
            in_flight: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    pub fn normalize_host(host: &str) -> Option<String> {
        let h = host.trim().to_ascii_lowercase();
        if h.is_empty() || h.contains("..") || h.contains('/') || h.contains('\\') || h.len() > 128 {
            return None;
        }
        if !h
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return None;
        }
        Some(h)
    }

    fn disk_path(&self, host: &str) -> PathBuf {
        self.dir.join(format!("{host}.png"))
    }

    /// Return cached compressed PNG bytes if available in RAM or on disk.
    pub fn get_cached(&self, host: &str) -> Option<Vec<u8>> {
        let host = Self::normalize_host(host)?;

        if let Ok(map) = self.cache.lock() {
            if let Some(bytes) = map.get(&host) {
                return Some(bytes.clone());
            }
        }

        let path = self.disk_path(&host);
        if let Ok(bytes) = fs::read(&path) {
            if !bytes.is_empty() {
                if let Ok(mut map) = self.cache.lock() {
                    if map.len() > 256 {
                        map.clear();
                    }
                    map.insert(host, bytes.clone());
                }
                return Some(bytes);
            }
        }

        None
    }

    /// Trigger background fetch + 24x24 best-compression PNG optimization for a host.
    pub fn ensure_fetched<F>(&self, host: &str, on_ready: F)
    where
        F: Fn(String) + Send + 'static,
    {
        let Some(host) = Self::normalize_host(host) else {
            return;
        };

        if self.get_cached(&host).is_some() {
            return;
        }

        if let Ok(mut set) = self.in_flight.lock() {
            if !set.insert(host.clone()) {
                return;
            }
        }

        let store = self.clone();
        std::thread::spawn(move || {
            if let Some(compressed) = fetch_and_compress_favicon(&host) {
                let _ = fs::write(store.disk_path(&host), &compressed);
                if let Ok(mut map) = store.cache.lock() {
                    map.insert(host.clone(), compressed);
                }
                on_ready(host.clone());
            }
            if let Ok(mut set) = store.in_flight.lock() {
                set.remove(&host);
            }
        });
    }

    /// Total cached favicon count & disk size in KB for Settings/Performance info.
    pub fn cache_summary(&self) -> (usize, u64) {
        let mut count = 0usize;
        let mut total_bytes = 0u64;
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        count += 1;
                        total_bytes += meta.len();
                    }
                }
            }
        }
        (count, (total_bytes + 1023) / 1024)
    }

    pub fn clear_cache(&self) {
        if let Ok(mut map) = self.cache.lock() {
            map.clear();
        }
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

fn fetch_and_compress_favicon(host: &str) -> Option<Vec<u8>> {
    // Try native site favicon first, then lightweight favicon aggregators for SPA/hashed icons
    let candidates = [
        (host.to_string(), "/favicon.ico".to_string()),
        (
            "www.google.com".to_string(),
            format!("/s2/favicons?domain={host}&sz=32"),
        ),
        (
            "icons.duckduckgo.com".to_string(),
            format!("/ip3/{host}.ico"),
        ),
    ];

    for (req_host, req_path) in candidates {
        if let Some(raw) = http_get_bytes(&req_host, &req_path) {
            if let Some(png) = compress_icon_to_tiny_png(&raw) {
                return Some(png);
            }
        }
    }
    None
}

fn compress_icon_to_tiny_png(raw: &[u8]) -> Option<Vec<u8>> {
    if raw.len() < 16 || raw.len() > 2 * 1024 * 1024 {
        return None;
    }

    let img = image::load_from_memory(raw).ok()?;
    let rgba = img
        .resize_exact(24, 24, ResizeFilter::Triangle)
        .to_rgba8();

    let mut out = Vec::with_capacity(1024);
    let encoder = PngEncoder::new_with_quality(
        &mut out,
        CompressionType::Best,
        FilterType::Adaptive,
    );
    encoder
        .write_image(rgba.as_raw(), 24, 24, image::ExtendedColorType::Rgba8)
        .ok()?;

    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Zero-dependency HTTPS GET via Windows native WinHTTP (adds 0 KB TLS bloat to binary).
#[cfg(target_os = "windows")]
fn http_get_bytes(host: &str, path: &str) -> Option<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe {
        let agent = to_wide("VeloBrowser/1.0");
        let session = WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        );
        if session.is_null() {
            return None;
        }

        // Fast timeouts so favicons never stall
        let _ = WinHttpSetTimeouts(session, 2500, 2500, 2500, 3000);

        let host_w = to_wide(host);
        let conn = WinHttpConnect(session, host_w.as_ptr(), 443, 0);
        if conn.is_null() {
            WinHttpCloseHandle(session);
            return None;
        }

        let verb_w = to_wide("GET");
        let path_w = to_wide(path);
        let req = WinHttpOpenRequest(
            conn,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
            return None;
        }

        let mut result = None;
        if WinHttpSendRequest(req, null(), 0, null_mut(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(req, null_mut()) != 0
        {
            let mut status_code: u32 = 0;
            let mut status_size: u32 = std::mem::size_of::<u32>() as u32;
            let status_ok = WinHttpQueryHeaders(
                req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                &mut status_code as *mut u32 as *mut _,
                &mut status_size,
                null_mut(),
            ) != 0
                && status_code == 200;

            if status_ok {
                let mut data = Vec::with_capacity(4096);
                let mut avail: u32 = 0;
                while WinHttpQueryDataAvailable(req, &mut avail) != 0 && avail > 0 {
                    if data.len() > 512 * 1024 {
                        break;
                    }
                    let chunk_len = avail.min(16384) as usize;
                    let mut buf = vec![0u8; chunk_len];
                    let mut read: u32 = 0;
                    if WinHttpReadData(req, buf.as_mut_ptr() as *mut _, chunk_len as u32, &mut read)
                        == 0
                        || read == 0
                    {
                        break;
                    }
                    data.extend_from_slice(&buf[..read as usize]);
                }
                if !data.is_empty() {
                    result = Some(data);
                }
            }
        }

        WinHttpCloseHandle(req);
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(session);
        result
    }
}

#[cfg(not(target_os = "windows"))]
fn http_get_bytes(_host: &str, _path: &str) -> Option<Vec<u8>> {
    None
}

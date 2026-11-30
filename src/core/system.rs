use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct MemoryStats {
    pub app_ram_mb: u64,
    pub engine_ram_mb: u64,
    pub total_browser_ram_mb: u64,
    pub engine_process_count: usize,
    pub system_ram_used_mb: u64,
    pub system_ram_total_mb: u64,
    pub system_ram_percent: u32,
}

#[cfg(target_os = "windows")]
pub fn apply_windows_rounded_corners(hwnd: isize, dark_mode: bool) {
    use std::ffi::c_void;
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_ROUND,
    };

    unsafe {
        let hwnd_ptr = hwnd as *mut c_void;

        let corner_pref: u32 = DWMWCP_ROUND as u32;
        let _ = DwmSetWindowAttribute(
            hwnd_ptr,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &corner_pref as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );

        let dark_val: i32 = if dark_mode { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd_ptr,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark_val as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_windows_rounded_corners(_hwnd: isize, _dark_mode: bool) {}

/// Collect PIDs belonging to our WebView2 root process tree (root + child renderers/GPU/network).
#[cfg(target_os = "windows")]
fn collect_descendant_pids(root_pid: u32) -> Vec<u32> {
    use std::collections::{HashMap, HashSet};
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    if root_pid == 0 {
        return vec![];
    }

    let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return vec![root_pid];
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                children_map
                    .entry(entry.th32ParentProcessID)
                    .or_default()
                    .push(entry.th32ProcessID);
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }

    let mut visited = HashSet::new();
    let mut stack = vec![root_pid];
    let mut result = Vec::new();
    while let Some(pid) = stack.pop() {
        if visited.insert(pid) {
            result.push(pid);
            if let Some(kids) = children_map.get(&pid) {
                for &k in kids {
                    stack.push(k);
                }
            }
        }
    }
    result
}

#[cfg(target_os = "windows")]
fn process_private_bytes(pid: u32) -> u64 {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
        if handle.is_null() {
            return 0;
        }
        let mut pmc: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let bytes = if GetProcessMemoryInfo(
            handle,
            &mut pmc as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
            pmc.cb,
        ) != 0
        {
            // PrivateUsage avoids double-counting shared Chromium DLL pages across subprocesses
            (pmc.PrivateUsage as u64).min(pmc.WorkingSetSize as u64)
        } else {
            0
        };
        CloseHandle(handle);
        bytes
    }
}

/// Apply Windows 11 Efficiency Mode (EcoQoS) to a process handle to minimize CPU usage.
#[cfg(target_os = "windows")]
pub fn enable_efficiency_mode_for_pid(pid: u32, enable: bool) {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, ProcessPowerThrottling, SetProcessInformation,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE, PROCESS_SET_INFORMATION,
    };

    unsafe {
        let mut state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if enable {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
        };

        if pid == 0 {
            let _ = SetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                &mut state as *mut _ as *const c_void,
                std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            );
            return;
        }

        let handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if !handle.is_null() {
            let _ = SetProcessInformation(
                handle,
                ProcessPowerThrottling,
                &mut state as *mut _ as *const c_void,
                std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            );
            CloseHandle(handle);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn enable_efficiency_mode_for_pid(_pid: u32, _enable: bool) {}

/// Apply Efficiency Mode across the entire browser process tree (host + WebView2 children).
#[cfg(target_os = "windows")]
pub fn apply_tree_efficiency_mode(webview2_root_pid: u32, engine_eco: bool) {
    // Always keep the Rust UI shell in Efficiency Mode (near 0% CPU)
    enable_efficiency_mode_for_pid(0, true);
    for pid in collect_descendant_pids(webview2_root_pid) {
        enable_efficiency_mode_for_pid(pid, engine_eco);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_tree_efficiency_mode(_webview2_root_pid: u32, _engine_eco: bool) {}

/// Trim unused working set pages from both Rust shell and WebView2 engine processes.
#[cfg(target_os = "windows")]
pub fn trim_browser_memory(webview2_root_pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };

    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
        for pid in collect_descendant_pids(webview2_root_pid) {
            let handle = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !handle.is_null() {
                let _ = K32EmptyWorkingSet(handle);
                CloseHandle(handle);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn trim_browser_memory(_webview2_root_pid: u32) {}

#[cfg(target_os = "windows")]
pub fn get_memory_stats(webview2_root_pid: u32) -> MemoryStats {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut app_ram_bytes: u64 = 0;
    let mut system_ram_used_mb: u64 = 0;
    let mut system_ram_total_mb: u64 = 0;
    let mut system_ram_percent: u32 = 0;

    unsafe {
        let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) != 0 {
            app_ram_bytes = pmc.WorkingSetSize as u64;
        }

        let mut mem_status: MEMORYSTATUSEX = std::mem::zeroed();
        mem_status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut mem_status) != 0 {
            system_ram_total_mb = mem_status.ullTotalPhys / (1024 * 1024);
            let avail_mb = mem_status.ullAvailPhys / (1024 * 1024);
            system_ram_used_mb = system_ram_total_mb.saturating_sub(avail_mb);
            system_ram_percent = mem_status.dwMemoryLoad;
        }
    }

    let engine_pids = collect_descendant_pids(webview2_root_pid);
    let mut engine_bytes: u64 = 0;
    for &pid in &engine_pids {
        engine_bytes += process_private_bytes(pid);
    }

    let app_ram_mb = app_ram_bytes / (1024 * 1024);
    let engine_ram_mb = engine_bytes / (1024 * 1024);

    MemoryStats {
        app_ram_mb,
        engine_ram_mb,
        total_browser_ram_mb: app_ram_mb + engine_ram_mb,
        engine_process_count: engine_pids.len(),
        system_ram_used_mb,
        system_ram_total_mb,
        system_ram_percent,
    }
}

#[cfg(not(target_os = "windows"))]
pub fn get_memory_stats(_webview2_root_pid: u32) -> MemoryStats {
    MemoryStats {
        app_ram_mb: 0,
        engine_ram_mb: 0,
        total_browser_ram_mb: 0,
        engine_process_count: 0,
        system_ram_used_mb: 0,
        system_ram_total_mb: 0,
        system_ram_percent: 0,
    }
}

pub fn is_valid_lang_code(code: &str) -> bool {
    matches!(
        code,
        "auto"
            | "en"
            | "vi"
            | "zh-CN"
            | "zh-TW"
            | "ja"
            | "ko"
            | "fr"
            | "de"
            | "es"
            | "ru"
            | "th"
            | "id"
    )
}

fn form_encode_utf8(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(b as char);
            }
            b' ' => encoded.push('+'),
            _ => {
                encoded.push('%');
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                encoded.push(HEX[(b >> 4) as usize] as char);
                encoded.push(HEX[(b & 0x0F) as usize] as char);
            }
        }
    }
    encoded
}

/// Fast zero-dependency Google Translate via WinHTTP POST (bypasses all website CSP/CORS/notranslate blocks).
#[cfg(target_os = "windows")]
pub fn translate_text(text: &str, from_lang: &str, to_lang: &str) -> Option<String> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
        WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    };

    let clean = text.trim();
    if clean.is_empty() || clean.len() > 8000 {
        return None;
    }
    let sl = if is_valid_lang_code(from_lang) {
        from_lang
    } else {
        "auto"
    };
    let tl = if is_valid_lang_code(to_lang) && to_lang != "auto" {
        to_lang
    } else {
        "vi"
    };

    let path = format!("/translate_a/single?client=gtx&sl={sl}&tl={tl}&dt=t");
    let body = format!("q={}", form_encode_utf8(clean));

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe {
        let agent = to_wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) VeloBrowser/1.0");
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
        let _ = WinHttpSetTimeouts(session, 4000, 4000, 5000, 7000);

        let host_w = to_wide("translate.googleapis.com");
        let conn = WinHttpConnect(session, host_w.as_ptr(), 443, 0);
        if conn.is_null() {
            WinHttpCloseHandle(session);
            return None;
        }

        let verb_w = to_wide("POST");
        let path_w = to_wide(&path);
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

        let headers_w: Vec<u16> = "Content-Type: application/x-www-form-urlencoded; charset=utf-8\r\n"
            .encode_utf16()
            .collect();
        let body_bytes = body.as_bytes();

        let mut raw = Vec::new();
        if WinHttpSendRequest(
            req,
            headers_w.as_ptr(),
            headers_w.len() as u32,
            body_bytes.as_ptr() as *mut c_void,
            body_bytes.len() as u32,
            body_bytes.len() as u32,
            0,
        ) != 0
            && WinHttpReceiveResponse(req, null_mut()) != 0
        {
            let mut avail: u32 = 0;
            while WinHttpQueryDataAvailable(req, &mut avail) != 0 && avail > 0 {
                let len = avail.min(16384) as usize;
                let mut buf = vec![0u8; len];
                let mut read: u32 = 0;
                if WinHttpReadData(req, buf.as_mut_ptr() as *mut _, len as u32, &mut read) == 0
                    || read == 0
                {
                    break;
                }
                raw.extend_from_slice(&buf[..read as usize]);
                if raw.len() > 262_144 {
                    break;
                }
            }
        }

        WinHttpCloseHandle(req);
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(session);

        let json: serde_json::Value = serde_json::from_slice(&raw).ok()?;
        let segments = json.get(0)?.as_array()?;
        let mut translated = String::new();
        for seg in segments {
            if let Some(piece) = seg.get(0).and_then(|v| v.as_str()) {
                translated.push_str(piece);
            }
        }
        if translated.is_empty() {
            None
        } else {
            Some(translated)
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn translate_text(_text: &str, _from_lang: &str, _to_lang: &str) -> Option<String> {
    None
}

/// Secondary public fallback (MyMemory) used only when primary Google Translate is rate-limited on a shared VPN IP.
#[cfg(target_os = "windows")]
fn translate_text_mymemory(text: &str, from_lang: &str, to_lang: &str) -> Option<String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
        WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    };

    let clean = text.trim();
    if clean.is_empty() || clean.len() > 480 || from_lang == "auto" {
        return None;
    }
    let path = format!(
        "/get?q={}&langpair={}|{}",
        form_encode_utf8(clean),
        from_lang,
        to_lang
    );
    let to_wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };

    unsafe {
        let agent = to_wide("VeloBrowser/1.0");
        let session = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0);
        if session.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(session, 3000, 3000, 3500, 4500);
        let host_w = to_wide("api.mymemory.translated.net");
        let conn = WinHttpConnect(session, host_w.as_ptr(), 443, 0);
        if conn.is_null() {
            WinHttpCloseHandle(session);
            return None;
        }
        let verb_w = to_wide("GET");
        let path_w = to_wide(&path);
        let req = WinHttpOpenRequest(conn, verb_w.as_ptr(), path_w.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE);
        if req.is_null() {
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(session);
            return None;
        }
        let mut raw = Vec::new();
        if WinHttpSendRequest(req, null(), 0, null_mut(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(req, null_mut()) != 0
        {
            let mut avail: u32 = 0;
            while WinHttpQueryDataAvailable(req, &mut avail) != 0 && avail > 0 {
                let len = avail.min(8192) as usize;
                let mut buf = vec![0u8; len];
                let mut read: u32 = 0;
                if WinHttpReadData(req, buf.as_mut_ptr() as *mut _, len as u32, &mut read) == 0 || read == 0 {
                    break;
                }
                raw.extend_from_slice(&buf[..read as usize]);
                if raw.len() > 65536 {
                    break;
                }
            }
        }
        WinHttpCloseHandle(req);
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(session);

        let json: serde_json::Value = serde_json::from_slice(&raw).ok()?;
        let status = json.get("responseStatus").and_then(|v| v.as_u64()).unwrap_or(0);
        if status != 200 {
            return None;
        }
        let txt = json.get("responseData")?.get("translatedText")?.as_str()?.trim();
        if txt.is_empty() || txt.contains("MYMEMORY WARNING") {
            None
        } else {
            Some(txt.to_string())
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn translate_text_mymemory(_text: &str, _from_lang: &str, _to_lang: &str) -> Option<String> {
    None
}

pub fn translate_text_with_fallback(text: &str, from_lang: &str, to_lang: &str) -> Option<String> {
    translate_text(text, from_lang, to_lang)
        .or_else(|| translate_text_mymemory(text, from_lang, to_lang))
}

/// Parses a batch-translated response delimited by `[[[i]]]` tokens (tolerant of extra spaces inserted by MT).
fn parse_batch_markers(translated: &str, originals: &[String]) -> Option<Vec<String>> {
    let mut slots: Vec<Option<String>> = vec![None; originals.len()];
    let mut cur_idx: Option<usize> = None;
    let mut buf = String::new();

    let flush = |slots: &mut [Option<String>], idx: Option<usize>, buf: &mut String| {
        if let Some(i) = idx {
            if i < slots.len() {
                let cleaned = buf.trim().to_string();
                if !cleaned.is_empty() {
                    slots[i] = Some(cleaned);
                }
            }
        }
        buf.clear();
    };

    let bytes = translated.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() {
        if bytes[pos..].starts_with(b"[[[") {
            let mut j = pos + 3;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let num_start = j;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            let num_end = j;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if num_end > num_start && bytes[j..].starts_with(b"]]]") {
                if let Ok(idx) = translated[num_start..num_end].parse::<usize>() {
                    flush(&mut slots, cur_idx, &mut buf);
                    cur_idx = Some(idx);
                    pos = j + 3;
                    continue;
                }
            }
        }
        if let Some(ch) = translated[pos..].chars().next() {
            buf.push(ch);
            pos += ch.len_utf8();
        } else {
            break;
        }
    }
    flush(&mut slots, cur_idx, &mut buf);

    let matched = slots.iter().filter(|s| s.is_some()).count();
    if matched == 0 {
        return None;
    }

    Some(
        slots
            .into_iter()
            .enumerate()
            .map(|(i, s)| s.unwrap_or_else(|| originals[i].clone()))
            .collect(),
    )
}

/// Translates a batch of DOM text strings in a single fast WinHTTP POST request,
/// returning `(translated_strings, succeeded)` so the UI can report rate-limiting honestly.
pub fn translate_batch(texts: &[String], from_lang: &str, to_lang: &str) -> (Vec<String>, bool) {
    if texts.is_empty() {
        return (vec![], true);
    }
    if texts.len() == 1 {
        return match translate_text_with_fallback(&texts[0], from_lang, to_lang) {
            Some(out) => (vec![out], true),
            None => (texts.to_vec(), false),
        };
    }

    let mut joined = String::new();
    for (i, t) in texts.iter().enumerate() {
        if i > 0 {
            joined.push('\n');
        }
        joined.push_str(&format!("[[[{i}]]] "));
        joined.push_str(t.trim());
    }

    if let Some(resp) = translate_text(&joined, from_lang, to_lang) {
        if let Some(parsed) = parse_batch_markers(&resp, texts) {
            return (parsed, true);
        }
    }

    // Fallback: line-by-line split if a single request stripped markers
    let fallback_joined = texts
        .iter()
        .map(|s| s.replace('\n', " "))
        .collect::<Vec<_>>()
        .join("\n");
    if let Some(resp) = translate_text_with_fallback(&fallback_joined, from_lang, to_lang) {
        let lines: Vec<String> = resp.lines().map(|l| l.trim().to_string()).collect();
        if lines.len() == texts.len() {
            return (lines, true);
        }
    }

    (texts.to_vec(), false)
}

#[cfg(test)]
mod tests {
    use super::parse_batch_markers;

    #[test]
    fn parses_batch_markers_with_spacing() {
        let orig = vec!["Hello".to_string(), "World".to_string(), "Settings".to_string()];
        let resp = "[[[0]]] Xin chào\n[[[ 1 ]]] Thế giới\n[[[2]]] Cài đặt";
        let parsed = parse_batch_markers(resp, &orig).unwrap();
        assert_eq!(parsed, vec!["Xin chào", "Thế giới", "Cài đặt"]);
    }
}

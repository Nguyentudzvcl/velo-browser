use crate::shield::ubol::{UbolEngine, UbolOptions};
use std::sync::{Arc, RwLock};
use wry::WebView;

#[derive(Debug, Clone)]
pub struct ShieldConfig {
    pub enabled: bool,
    pub ubol_mode: String, // "off" | "basic" | "optimal" | "complete"
    pub https_upgrade: bool,
    pub whitelist: Vec<String>,
}

impl Default for ShieldConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ubol_mode: "optimal".to_string(),
            https_upgrade: true,
            whitelist: vec![],
        }
    }
}

pub type SharedShieldConfig = Arc<RwLock<ShieldConfig>>;
pub type SharedUbolEngine = Arc<RwLock<Arc<UbolEngine>>>;

pub fn build_ubol_engine_async<F>(opts: UbolOptions, target: SharedUbolEngine, on_done: F)
where
    F: Fn(usize, Vec<String>) + Send + 'static,
{
    std::thread::spawn(move || {
        let engine = Arc::new(UbolEngine::build(&opts));
        let count = engine.total_rule_count;
        let lists = engine.loaded_lists.clone();
        if let Ok(mut guard) = target.write() {
            *guard = engine;
        }
        on_done(count, lists);
    });
}

pub fn extract_host(url: &str) -> Option<&str> {
    let rest = if let Some(idx) = url.find("://") {
        &url[idx + 3..]
    } else {
        url
    };
    let host_port = rest.split(['/', '?', '#']).next()?;
    let host = host_port.split('@').last()?;
    let host_only = host.split(':').next()?;
    if host_only.is_empty() {
        None
    } else {
        Some(host_only)
    }
}

pub fn should_block_url(
    url: &str,
    page_host: &str,
    cfg: &ShieldConfig,
    ubol: &UbolEngine,
) -> bool {
    if !cfg.enabled || cfg.ubol_mode == "off" {
        return false;
    }

    let page_lower = page_host.to_ascii_lowercase();
    if !page_lower.is_empty()
        && cfg
            .whitelist
            .iter()
            .any(|w| page_lower == w.to_ascii_lowercase())
    {
        return false;
    }

    let Some(req_host) = extract_host(url) else {
        return false;
    };
    let req_lower = req_host.to_ascii_lowercase();

    if req_lower == "veloui.localhost" || req_lower == "localhost" || req_lower == "127.0.0.1" {
        return false;
    }

    ubol.should_block(url, &req_lower, &page_lower)
}

pub fn resolve_omnibox_input(raw: &str, search_engine: &str, https_upgrade: bool) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "velo://newtab".to_string();
    }

    if trimmed.starts_with("velo://")
        || trimmed.starts_with("about:")
        || trimmed.starts_with("https://")
    {
        return trimmed.to_string();
    }

    if trimmed.starts_with("http://") {
        if https_upgrade
            && !trimmed.starts_with("http://localhost")
            && !trimmed.starts_with("http://127.0.0.1")
            && !trimmed.starts_with("http://192.168.")
        {
            return format!("https://{}", &trimmed[7..]);
        }
        return trimmed.to_string();
    }

    if trimmed.starts_with("localhost")
        || trimmed.starts_with("127.0.0.1")
        || trimmed.starts_with("192.168.")
    {
        return format!("http://{trimmed}");
    }

    if !trimmed.contains(' ') && trimmed.contains('.') {
        let host_part = trimmed.split('/').next().unwrap_or(trimmed);
        if let Some(tld) = host_part.rsplit('.').next() {
            if tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()) {
                return format!("https://{trimmed}");
            }
        }
    }

    let encoded = percent_encode_query(trimmed);
    match search_engine {
        "duckduckgo" => format!("https://duckduckgo.com/?q={encoded}"),
        "bing" => format!("https://www.bing.com/search?q={encoded}"),
        "brave" => format!("https://search.brave.com/search?q={encoded}"),
        "coccoc" => format!("https://coccoc.com/search?query={encoded}"),
        _ => format!("https://www.google.com/search?q={encoded}"),
    }
}

/// Brave-style tracking query parameter stripper (preserves functional params and #hash).
pub fn strip_tracking_params(url: &str) -> String {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return url.to_string();
    }
    let Some(q_idx) = url.find('?') else {
        return url.to_string();
    };
    let (base, rest_with_q) = url.split_at(q_idx);
    let rest = &rest_with_q[1..];
    let (query, frag) = match rest.find('#') {
        Some(f_idx) => (&rest[..f_idx], &rest[f_idx..]),
        None => (rest, ""),
    };

    let mut kept = Vec::new();
    let mut removed_any = false;
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let key = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
        let is_tracker = key.starts_with("utm_")
            || matches!(
                key.as_str(),
                "fbclid"
                    | "gclid"
                    | "dclid"
                    | "msclkid"
                    | "yclid"
                    | "mc_cid"
                    | "mc_eid"
                    | "igshid"
                    | "si"
                    | "_hsenc"
                    | "_hsmi"
                    | "ref_src"
                    | "ref_url"
                    | "spm"
            );
        if is_tracker {
            removed_any = true;
        } else {
            kept.push(pair);
        }
    }

    if !removed_any {
        return url.to_string();
    }
    if kept.is_empty() {
        format!("{base}{frag}")
    } else {
        format!("{base}?{}{frag}", kept.join("&"))
    }
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0F) as usize] as char);
            }
        }
    }
    out
}

/// Fast O(1) cosmetic ad hiding (no :has() selectors so zero Blink style-recalc CPU cost).
pub const BRAVE_COSMETIC_SCRIPT: &str = r#"
(function(){
  if (window.__veloShieldCss) return;
  window.__veloShieldCss = true;
  const style = document.createElement('style');
  style.id = 'velo-shield-cosmetic';
  style.textContent = `
    ins.adsbygoogle,
    iframe[src*="doubleclick.net"],
    iframe[src*="googlesyndication.com"],
    div[id^="google_ads_iframe"],
    div[id^="div-gpt-ad"],
    .adsbygoogle,
    ytd-ad-slot-renderer,
    ytd-promoted-sparkles-web-renderer,
    ytd-in-feed-ad-layout-renderer,
    #masthead-ad,
    #cinematics { display: none !important; }
  `;
  (document.head || document.documentElement).appendChild(style);
})();
"#;

/// Slim 6px modern scrollbar injected cleanly into every webpage (0% CPU).
pub const SLIM_SCROLLBAR_SCRIPT: &str = r#"
(function(){
  if (window.__veloScrollbarCss) return;
  window.__veloScrollbarCss = true;
  const style = document.createElement('style');
  style.id = 'velo-slim-scrollbar';
  style.textContent = `
    ::-webkit-scrollbar { width: 6px !important; height: 6px !important; }
    ::-webkit-scrollbar-button { display: none !important; width: 0 !important; height: 0 !important; }
    ::-webkit-scrollbar-track { background: transparent !important; }
    ::-webkit-scrollbar-thumb { background: rgba(130, 130, 140, 0.42) !important; border-radius: 999px !important; }
    ::-webkit-scrollbar-thumb:hover { background: rgba(130, 130, 140, 0.72) !important; }
  `;
  (document.head || document.documentElement).appendChild(style);
})();
"#;

/// Chrome/Brave interaction bridge for content pages: Ctrl+Wheel zoom, Zoom HUD,
/// Link hover URL preview, Ctrl/Middle-click background tab hint, mouse back/forward, and shortcuts.
/// Runs only through a strictly allowlisted non-privileged command channel in Rust.
pub const CHROME_INTERACTION_SCRIPT: &str = r#"
(function(){
  if (window.__veloInteractionReady) return;
  window.__veloInteractionReady = true;
  const emit = (act) => {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(act);
    }
  };

  let zoomHudEl = null;
  let zoomHudTimer = null;
  let linkPreviewEl = null;
  let lastPreviewHref = '';

  const applyOverlayTheme = () => {
    const dark = window.__veloIsDark !== false;
    const bg = dark ? 'rgba(0,0,0,0.94)' : 'rgba(255,255,255,0.96)';
    const fg = dark ? '#ffffff' : '#000000';
    const sh = dark ? '0 6px 20px rgba(0,0,0,0.55)' : '0 6px 20px rgba(0,0,0,0.16)';
    if (zoomHudEl) {
      zoomHudEl.style.background = bg;
      zoomHudEl.style.color = fg;
      zoomHudEl.style.boxShadow = sh;
    }
    if (linkPreviewEl) {
      linkPreviewEl.style.background = bg;
      linkPreviewEl.style.color = fg;
    }
    const reader = document.getElementById('velo-reader-overlay');
    if (reader) {
      reader.style.background = dark ? '#000000' : '#ffffff';
      reader.style.color = dark ? '#ffffff' : '#000000';
    }
  };

  window.__veloSetPageTheme = (dark) => {
    window.__veloIsDark = !!dark;
    applyOverlayTheme();
  };

  window.__veloShowZoomHud = (pct) => {
    try {
      if (!zoomHudEl) {
        zoomHudEl = document.createElement('div');
        zoomHudEl.id = '__velo-zoom-hud';
        zoomHudEl.style.cssText = 'position:fixed;top:12px;right:14px;z-index:2147483647;pointer-events:none;padding:6px 12px;border-radius:999px;font:500 12px/1.2 "Inter","Segoe UI",system-ui,sans-serif;opacity:0;transition:opacity .14s ease;';
        applyOverlayTheme();
        (document.body || document.documentElement).appendChild(zoomHudEl);
      }
      zoomHudEl.textContent = 'Thu phóng ' + pct + '%';
      zoomHudEl.style.opacity = '1';
      clearTimeout(zoomHudTimer);
      zoomHudTimer = setTimeout(() => {
        if (zoomHudEl) zoomHudEl.style.opacity = '0';
      }, 1450);
    } catch (e) {}
  };

  const setLinkPreview = (href) => {
    if (href === lastPreviewHref) return;
    lastPreviewHref = href;
    if (!href) {
      if (linkPreviewEl) linkPreviewEl.style.opacity = '0';
      return;
    }
    try {
      if (!linkPreviewEl) {
        linkPreviewEl = document.createElement('div');
        linkPreviewEl.id = '__velo-link-preview';
        linkPreviewEl.style.cssText = 'position:fixed;left:0;bottom:0;max-width:52vw;z-index:2147483646;pointer-events:none;padding:3px 10px;border-top-right-radius:6px;font:400 11.5px/1.35 "Inter","Segoe UI",system-ui,sans-serif;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;opacity:0;transition:opacity .1s ease;';
        applyOverlayTheme();
        (document.body || document.documentElement).appendChild(linkPreviewEl);
      }
      linkPreviewEl.textContent = href.length > 92 ? href.slice(0, 92) + '...' : href;
      linkPreviewEl.style.opacity = '1';
    } catch (e) {}
  };

  document.addEventListener('mouseover', (e) => {
    const a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
    if (a && a.href && !a.href.startsWith('javascript:')) {
      setLinkPreview(a.href);
    } else if (lastPreviewHref) {
      setLinkPreview('');
    }
  }, { passive: true });

  document.addEventListener('mouseout', (e) => {
    if (!e.relatedTarget && lastPreviewHref) setLinkPreview('');
  }, { passive: true });

  document.addEventListener('mousedown', (e) => {
    if (e.button === 1 || (e.button === 0 && e.ctrlKey)) {
      const a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
      if (a && a.href) emit('expect_bg_tab');
    }
  }, true);

  window.addEventListener('wheel', (e) => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    emit(e.deltaY < 0 ? 'zoom_in' : 'zoom_out');
  }, { passive: false });

  window.addEventListener('mouseup', (e) => {
    if (e.button === 3) { e.preventDefault(); emit('go_back'); }
    else if (e.button === 4) { e.preventDefault(); emit('go_forward'); }
  });

  window.addEventListener('keydown', (e) => {
    const k = e.key.toLowerCase();
    if (e.ctrlKey && e.key === 'Tab') {
      e.preventDefault();
      emit(e.shiftKey ? 'prev_tab' : 'next_tab');
    } else if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key >= '1' && e.key <= '9') {
      e.preventDefault();
      emit('tab_idx:' + e.key);
    } else if (e.ctrlKey && e.shiftKey && k === 't') {
      e.preventDefault(); emit('reopen_tab');
    } else if (e.ctrlKey && e.shiftKey && k === 'n') {
      e.preventDefault(); emit('new_incognito');
    } else if (e.ctrlKey && e.shiftKey && k === 'b') {
      e.preventDefault(); emit('toggle_bookmarks_bar');
    } else if (e.ctrlKey && e.shiftKey && k === 'c') {
      e.preventDefault(); emit('copy_url');
    } else if (e.ctrlKey && e.shiftKey && k === 'o') {
      e.preventDefault(); emit('open_bookmarks');
    } else if (e.ctrlKey && e.shiftKey && (k === 'delete' || k === 'backspace')) {
      e.preventDefault(); emit('open_clear_data');
    } else if (e.ctrlKey && e.shiftKey && k === 'r') {
      e.preventDefault(); emit('hard_reload');
    } else if (e.ctrlKey && !e.shiftKey && k === 'n') {
      e.preventDefault(); emit('new_window');
    } else if (e.ctrlKey && !e.shiftKey && k === 'u') {
      e.preventDefault(); emit('view_source');
    } else if (e.ctrlKey && !e.shiftKey && k === 't') {
      e.preventDefault(); emit('new_tab');
    } else if (e.ctrlKey && !e.shiftKey && k === 'w') {
      e.preventDefault(); emit('close_tab');
    } else if ((e.ctrlKey && k === 'l') || (e.altKey && k === 'd') || e.key === 'F6') {
      e.preventDefault(); emit('focus_omnibox');
    } else if (e.ctrlKey && k === 'k') {
      e.preventDefault(); emit('quick_cmd');
    } else if (e.ctrlKey && k === 'f') {
      e.preventDefault(); emit('find_in_page');
    } else if (e.ctrlKey && k === 'h') {
      e.preventDefault(); emit('open_history');
    } else if (e.ctrlKey && k === 'j') {
      e.preventDefault(); emit('open_downloads');
    } else if (e.ctrlKey && k === 'd') {
      e.preventDefault(); emit('toggle_bookmark');
    } else if (e.ctrlKey && !e.shiftKey && k === 'p') {
      e.preventDefault(); emit('print_page');
    } else if ((e.ctrlKey && k === 'r') || e.key === 'F5') {
      e.preventDefault(); emit('reload');
    } else if (e.ctrlKey && (e.key === '=' || e.key === '+')) {
      e.preventDefault(); emit('zoom_in');
    } else if (e.ctrlKey && e.key === '-') {
      e.preventDefault(); emit('zoom_out');
    } else if (e.ctrlKey && e.key === '0') {
      e.preventDefault(); emit('zoom_reset');
    } else if (e.altKey && e.key === 'ArrowLeft') {
      e.preventDefault(); emit('go_back');
    } else if (e.altKey && e.key === 'ArrowRight') {
      e.preventDefault(); emit('go_forward');
    } else if (e.altKey && k === 'm') {
      e.preventDefault(); emit('mute_tab');
    } else if (e.altKey && k === 'p') {
      e.preventDefault(); emit('toggle_pip');
    } else if (e.altKey && k === 'r') {
      e.preventDefault(); emit('toggle_reader');
    } else if (e.altKey && k === 't') {
      e.preventDefault(); emit('open_translate');
    } else if (e.key === 'F11') {
      e.preventDefault(); emit('toggle_fullscreen');
    } else if (e.key === 'F12') {
      e.preventDefault(); emit('open_devtools');
    }
  }, true);
})();
"#;

pub const PIP_TOGGLE_SCRIPT: &str = r#"
(function(){
  try {
    if (document.pictureInPictureElement) {
      document.exitPictureInPicture();
      return;
    }
    const videos = Array.from(document.querySelectorAll('video'))
      .filter(v => v.readyState >= 1 && v.videoWidth > 0)
      .sort((a, b) => (b.clientWidth * b.clientHeight) - (a.clientWidth * a.clientHeight));
    if (videos.length > 0 && videos[0].requestPictureInPicture) {
      videos[0].disablePictureInPicture = false;
      videos[0].requestPictureInPicture().catch(() => {});
    }
  } catch (e) {}
})();
"#;

pub const READER_MODE_SCRIPT: &str = r#"
(function(){
  const existing = document.getElementById('velo-reader-overlay');
  if (existing) { existing.remove(); return; }
  const candidate = document.querySelector('article, main, [role="main"]') || document.body;
  const title = document.title || '';
  const paragraphs = Array.from(candidate.querySelectorAll('h1, h2, h3, p, blockquote, li'))
    .map(el => el.innerText.trim())
    .filter(t => t.length > 24);
  if (paragraphs.length === 0) return;

  const dark = window.__veloIsDark !== false;
  const overlay = document.createElement('div');
  overlay.id = 'velo-reader-overlay';
  overlay.style.cssText = 'position:fixed;inset:0;z-index:2147483647;background:' + (dark ? '#000000' : '#ffffff') + ';color:' + (dark ? '#ffffff' : '#000000') + ';overflow-y:auto;padding:48px 24px;font-family:"Inter","Segoe UI",system-ui,sans-serif;';
  const box = document.createElement('div');
  box.style.cssText = 'max-width:700px;margin:0 auto;line-height:1.78;font-size:17px;';
  const bar = document.createElement('div');
  bar.style.cssText = 'display:flex;justify-content:space-between;align-items:center;margin-bottom:24px;padding-bottom:14px;';
  const h = document.createElement('h1');
  h.textContent = title;
  h.style.cssText = 'font-size:24px;line-height:1.3;margin:0;';
  const close = document.createElement('button');
  close.textContent = 'Thoát đọc sạch';
  close.style.cssText = 'padding:7px 14px;border-radius:8px;border:none;background:' + (dark ? '#1a1a1a' : '#efefef') + ';color:' + (dark ? '#ffffff' : '#000000') + ';cursor:pointer;font-size:13px;flex-shrink:0;margin-left:16px;';
  close.onclick = () => overlay.remove();
  bar.appendChild(h);
  bar.appendChild(close);
  box.appendChild(bar);
  paragraphs.slice(0, 120).forEach(text => {
    const p = document.createElement('p');
    p.textContent = text;
    p.style.cssText = 'margin:0 0 16px 0;color:' + (dark ? '#e5e5e5' : '#1a1a1a') + ';';
    box.appendChild(p);
  });
  overlay.appendChild(box);
  document.body.appendChild(overlay);
})();
"#;

/// Builds the per-tab isolated Chrome-style floating Google Translate bubble + universal DOM translator.
/// - Runs inside a closed Shadow DOM at top-right (never hides or covers the webpage)
/// - Translates via Rust WinHTTP POST (bypasses webpage CSP, CORS, and notranslate blocks)
/// - Supports persistent language selection, Always Translate, and 1-click Reverse Translate
pub fn build_translate_bridge_script(
    nonce: &str,
    source_lang: &str,
    target_lang: &str,
    always: bool,
    is_dark: bool,
) -> String {
    let nonce_json = serde_json::to_string(nonce).unwrap_or_else(|_| "\"\"".to_string());
    let src_json = serde_json::to_string(source_lang).unwrap_or_else(|_| "\"en\"".to_string());
    let tgt_json = serde_json::to_string(target_lang).unwrap_or_else(|_| "\"vi\"".to_string());
    let always_js = if always { "true" } else { "false" };
    let dark_js = if is_dark { "true" } else { "false" };

    format!(
        r#"(function(){{
  if (window.__veloTranslateBridgeReady) return;
  window.__veloTranslateBridgeReady = true;

  const NONCE = {nonce_json};
  const LANGS = [
    ['auto', 'Tự động'],
    ['en', 'Tiếng Anh'],
    ['vi', 'Tiếng Việt'],
    ['zh-CN', 'Tiếng Trung'],
    ['ja', 'Tiếng Nhật'],
    ['ko', 'Tiếng Hàn'],
    ['fr', 'Tiếng Pháp'],
    ['de', 'Tiếng Đức'],
    ['es', 'Tiếng Tây Ban Nha'],
    ['ru', 'Tiếng Nga'],
    ['th', 'Tiếng Thái'],
    ['id', 'Tiếng Indonesia']
  ];
  const langLabel = (code) => {{
    const f = LANGS.find(l => l[0] === code);
    return f ? f[1] : code;
  }};

  let cfg = {{
    source: {src_json},
    target: {tgt_json},
    always: {always_js},
    dark: {dark_js}
  }};
  window.__veloIsDark = cfg.dark;

  const SKIP_TAGS = new Set([
    'SCRIPT','STYLE','NOSCRIPT','SVG','MATH','TEXTAREA','INPUT',
    'SELECT','OPTION','CODE','PRE','KBD','SAMP','CANVAS','IFRAME'
  ]);

  let hostEl = null;
  let shadow = null;
  let panelOpen = false;
  let pickerOpen = false;
  let isTranslated = false;
  let translating = false;
  let translatedCount = 0;
  let failedCount = 0;
  let activeRunId = 0;
  let nextReqId = 1;
  const pendingReqs = new Map();
  const origMap = new WeakMap();
  const allSeenNodes = new Set();
  let translatedNodes = new WeakSet();
  let observer = null;
  let mutTimer = null;

  const postIpc = (msg) => {{
    if (window.ipc && typeof window.ipc.postMessage === 'function') {{
      window.ipc.postMessage(msg);
    }}
  }};

  const savePrefs = () => {{
    postIpc('trp:' + NONCE + ':' + cfg.source + ':' + cfg.target + ':' + (cfg.always ? '1' : '0'));
  }};

  const collectTextNodes = (root, out) => {{
    if (!root) return;
    const stack = [root];
    while (stack.length > 0) {{
      const cur = stack.pop();
      if (!cur) continue;
      if (cur.nodeType === 1) {{
        if (cur.id === '__velo-tr-host' || cur.id === '__velo-zoom-hud' || cur.id === '__velo-link-preview') continue;
        if (SKIP_TAGS.has(cur.tagName)) continue;
        if (cur.isContentEditable) continue;
        if (cur.shadowRoot) stack.push(cur.shadowRoot);
        const kids = cur.childNodes;
        for (let i = kids.length - 1; i >= 0; i--) stack.push(kids[i]);
      }} else if (cur.nodeType === 11) {{
        const kids = cur.childNodes;
        for (let i = kids.length - 1; i >= 0; i--) stack.push(kids[i]);
      }} else if (cur.nodeType === 3) {{
        if (translatedNodes.has(cur)) continue;
        const val = cur.nodeValue;
        if (!val) continue;
        const trimmed = val.trim();
        if (trimmed.length < 2 || trimmed.length > 2000) continue;
        if (!/[\p{{L}}]/u.test(trimmed)) continue;
        out.push(cur);
      }}
    }}
  }};

  const restoreOriginal = () => {{
    activeRunId++;
    translating = false;
    isTranslated = false;
    translatedCount = 0;
    failedCount = 0;
    pendingReqs.clear();
    if (observer) {{ observer.disconnect(); observer = null; }}
    if (mutTimer) {{ clearTimeout(mutTimer); mutTimer = null; }}
    allSeenNodes.forEach((node) => {{
      if (node && node.isConnected && origMap.has(node)) {{
        node.nodeValue = origMap.get(node);
      }}
    }});
    translatedNodes = new WeakSet();
    renderBubble();
  }};

  const startObserver = () => {{
    if (observer || !document.body) return;
    observer = new MutationObserver(() => {{
      if (!isTranslated) return;
      if (mutTimer) clearTimeout(mutTimer);
      mutTimer = setTimeout(() => {{
        if (isTranslated) translatePage(false);
      }}, 650);
    }});
    observer.observe(document.body, {{ childList: true, subtree: true }});
  }};

  const translatePage = (fresh) => {{
    if (fresh) {{
      restoreOriginal();
    }}
    if (!document.body) return;
    isTranslated = true;
    const runId = ++activeRunId;
    const nodes = [];
    collectTextNodes(document.body, nodes);

    if (nodes.length === 0) {{
      translating = false;
      startObserver();
      renderBubble();
      return;
    }}

    // Build compact batches (max 30 unique strings or 1900 chars per POST)
    const batches = [];
    let curMap = new Map();
    let curChars = 0;
    const flushBatch = () => {{
      if (curMap.size > 0) {{
        batches.push(curMap);
        curMap = new Map();
        curChars = 0;
      }}
    }};

    for (let i = 0; i < nodes.length; i++) {{
      const node = nodes[i];
      if (!origMap.has(node)) {{
        origMap.set(node, node.nodeValue);
        allSeenNodes.add(node);
      }}
      const raw = origMap.get(node);
      const trimmed = raw.trim();
      if (!trimmed) continue;
      translatedNodes.add(node);

      if (curMap.has(trimmed)) {{
        curMap.get(trimmed).push(node);
      }} else {{
        if (curMap.size >= 30 || curChars + trimmed.length > 1900) flushBatch();
        curMap.set(trimmed, [node]);
        curChars += trimmed.length + 10;
      }}
    }}
    flushBatch();

    if (batches.length === 0) {{
      translating = false;
      startObserver();
      renderBubble();
      return;
    }}

    translating = true;
    renderBubble();

    let inflight = 0;
    let nextIdx = 0;
    const pump = () => {{
      if (runId !== activeRunId || !isTranslated) return;
      while (inflight < 3 && nextIdx < batches.length) {{
        const batchMap = batches[nextIdx++];
        const keys = Array.from(batchMap.keys());
        const reqId = nextReqId++;
        inflight++;
        pendingReqs.set(reqId, {{
          runId,
          keys,
          batchMap,
          done: () => {{
            inflight--;
            if (nextIdx >= batches.length && inflight === 0 && runId === activeRunId) {{
              translating = false;
              startObserver();
              renderBubble();
            }} else {{
              pump();
            }}
          }}
        }});
        postIpc('trb:' + NONCE + ':' + reqId + ':' + cfg.source + ':' + cfg.target + ':' + JSON.stringify(keys));
      }}
    }};
    pump();
  }};

  window.__veloApplyTranslateBatch = (reqId, results, ok) => {{
    const entry = pendingReqs.get(reqId);
    if (!entry) return;
    pendingReqs.delete(reqId);
    if (entry.runId === activeRunId && isTranslated) {{
      if (ok && Array.isArray(results)) {{
        for (let i = 0; i < entry.keys.length && i < results.length; i++) {{
          const origTrim = entry.keys[i];
          const tr = results[i];
          const targets = entry.batchMap.get(origTrim) || [];
          for (let k = 0; k < targets.length; k++) {{
            const node = targets[k];
            if (!node || !node.isConnected) continue;
            const fullOrig = origMap.get(node) || node.nodeValue || '';
            const lead = (fullOrig.match(/^\s*/) || [''])[0];
            const trail = (fullOrig.match(/\s*$/) || [''])[0];
            node.nodeValue = lead + tr + trail;
            translatedCount++;
          }}
        }}
      }} else {{
        failedCount++;
      }}
      renderBubble();
    }}
    entry.done();
  }};

  const ensureShadow = () => {{
    if (hostEl && shadow) return;
    hostEl = document.createElement('div');
    hostEl.id = '__velo-tr-host';
    hostEl.style.cssText = 'position:fixed;top:8px;right:14px;z-index:2147483647;pointer-events:auto;';
    shadow = hostEl.attachShadow({{ mode: 'closed' }});
    (document.body || document.documentElement).appendChild(hostEl);
  }};

  const renderBubble = () => {{
    if (!panelOpen) {{
      if (hostEl) hostEl.style.display = 'none';
      return;
    }}
    ensureShadow();
    hostEl.style.display = 'block';

    const bg = cfg.dark ? '#000000' : '#ffffff';
    const fg = cfg.dark ? '#ffffff' : '#000000';
    const muted = cfg.dark ? '#a3a3a3' : '#525252';
    const hover = cfg.dark ? '#1a1a1a' : '#efefef';
    const sep = cfg.dark ? 'rgba(255,255,255,0.12)' : 'rgba(0,0,0,0.09)';
    const inputBg = cfg.dark ? '#121212' : '#f2f2f2';
    const accent = cfg.dark ? '#ffffff' : '#000000';

    const srcOpts = LANGS.map(([c, n]) =>
      `<option value="${{c}}" ${{cfg.source === c ? 'selected' : ''}}>${{n}}</option>`
    ).join('');
    const tgtOpts = LANGS.filter(([c]) => c !== 'auto').map(([c, n]) =>
      `<option value="${{c}}" ${{cfg.target === c ? 'selected' : ''}}>${{n}}</option>`
    ).join('');

    const statusTxt = translating
      ? 'Đang dịch...'
      : isTranslated
      ? (translatedCount > 0
          ? 'Đã dịch ' + translatedCount + ' đoạn'
          : failedCount > 0
          ? 'Bị giới hạn mạng hoặc VPN'
          : 'Đã dịch trang')
      : 'Bản gốc';

    shadow.innerHTML = `
      <style>
        * {{ box-sizing: border-box; margin: 0; padding: 0; font-family: "Segoe UI", system-ui, sans-serif; }}
        .card {{
          width: 326px;
          background: ${{bg}};
          color: ${{fg}};
          border-radius: 12px;
          box-shadow: 0 12px 32px rgba(0,0,0,0.36);
          overflow: hidden;
          font-size: 13px;
          user-select: none;
        }}
        .top {{
          display: flex;
          align-items: center;
          padding: 8px 8px 0 10px;
          gap: 2px;
          border-bottom: 1px solid ${{sep}};
        }}
        .tab {{
          flex: 1;
          min-width: 0;
          height: 34px;
          padding: 0 8px;
          border: none;
          background: transparent;
          color: ${{muted}};
          font-size: 12.5px;
          font-weight: 600;
          cursor: pointer;
          border-bottom: 2px solid transparent;
          white-space: nowrap;
          overflow: hidden;
          text-overflow: ellipsis;
          border-radius: 6px 6px 0 0;
        }}
        .tab:hover {{ background: ${{hover}}; color: ${{fg}}; }}
        .tab.active {{ color: ${{fg}}; border-bottom-color: ${{accent}}; }}
        .ibtn {{
          width: 28px;
          height: 28px;
          border: none;
          border-radius: 999px;
          background: transparent;
          color: ${{muted}};
          cursor: pointer;
          display: grid;
          place-items: center;
          flex-shrink: 0;
          margin-bottom: 4px;
        }}
        .ibtn:hover {{ background: ${{hover}}; color: ${{fg}}; }}
        .ibtn svg {{ width: 14px; height: 14px; }}
        .body {{
          padding: 11px 14px;
          display: flex;
          flex-direction: column;
          gap: 10px;
        }}
        .chk {{
          display: flex;
          align-items: center;
          gap: 9px;
          font-size: 12.5px;
          color: ${{fg}};
          cursor: pointer;
        }}
        .chk input {{
          width: 15px;
          height: 15px;
          accent-color: ${{accent}};
          cursor: pointer;
        }}
        .picker {{
          display: ${{pickerOpen ? 'grid' : 'none'}};
          grid-template-columns: 1fr 1fr;
          gap: 8px;
          padding-top: 2px;
        }}
        .pfield {{ display: flex; flex-direction: column; gap: 4px; }}
        .pfield label {{ font-size: 11px; color: ${{muted}}; }}
        .pfield select {{
          height: 30px;
          border-radius: 7px;
          border: none;
          background: ${{inputBg}};
          color: ${{fg}};
          padding: 0 8px;
          font-size: 12px;
          outline: none;
          cursor: pointer;
        }}
        .foot {{
          padding: 8px 14px;
          border-top: 1px solid ${{sep}};
          display: flex;
          align-items: center;
          justify-content: space-between;
          font-size: 11.5px;
          color: ${{muted}};
        }}
        .retry {{
          border: none;
          background: transparent;
          color: ${{fg}};
          font-size: 11.5px;
          font-weight: 600;
          cursor: pointer;
          padding: 2px 6px;
          border-radius: 5px;
        }}
        .retry:hover {{ background: ${{hover}}; }}
      </style>
      <div class="card">
        <div class="top">
          <button type="button" class="tab ${{!isTranslated ? 'active' : ''}}" id="vt-orig" title="Hiển thị ngôn ngữ gốc">${{langLabel(cfg.source)}}</button>
          <button type="button" class="ibtn" id="vt-swap" title="Đổi chiều dịch (dịch ngược)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/></svg>
          </button>
          <button type="button" class="tab ${{isTranslated ? 'active' : ''}}" id="vt-tr" title="Dịch toàn bộ trang">${{langLabel(cfg.target)}}</button>
          <button type="button" class="ibtn" id="vt-more" title="Chọn ngôn ngữ khác">
            <svg viewBox="0 0 24 24" fill="currentColor"><circle cx="12" cy="5.5" r="1.7"/><circle cx="12" cy="12" r="1.7"/><circle cx="12" cy="18.5" r="1.7"/></svg>
          </button>
          <button type="button" class="ibtn" id="vt-close" title="Đóng bảng dịch">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M18 6L6 18M6 6l12 12"/></svg>
          </button>
        </div>
        <div class="body">
          <label class="chk">
            <input type="checkbox" id="vt-always" ${{cfg.always ? 'checked' : ''}} />
            <span>Luôn dịch ${{langLabel(cfg.source)}} sang ${{langLabel(cfg.target)}}</span>
          </label>
          <div class="picker">
            <div class="pfield">
              <label>Từ ngôn ngữ</label>
              <select id="vt-src-sel">${{srcOpts}}</select>
            </div>
            <div class="pfield">
              <label>Sang ngôn ngữ</label>
              <select id="vt-tgt-sel">${{tgtOpts}}</select>
            </div>
          </div>
        </div>
        <div class="foot">
          <span>Google Translate</span>
          <span style="display:flex;align-items:center;gap:6px">
            <span>${{statusTxt}}</span>
            ${{isTranslated && !translating ? '<button type="button" class="retry" id="vt-retry">Dịch lại</button>' : ''}}
          </span>
        </div>
      </div>
    `;

    shadow.getElementById('vt-orig').onclick = () => restoreOriginal();
    shadow.getElementById('vt-tr').onclick = () => translatePage(true);
    shadow.getElementById('vt-swap').onclick = () => {{
      const prevSrc = cfg.source === 'auto' ? (cfg.target === 'vi' ? 'en' : 'vi') : cfg.source;
      const prevTgt = cfg.target;
      cfg.source = prevTgt;
      cfg.target = prevSrc;
      savePrefs();
      translatePage(true);
    }};
    shadow.getElementById('vt-more').onclick = () => {{
      pickerOpen = !pickerOpen;
      renderBubble();
    }};
    shadow.getElementById('vt-close').onclick = () => {{
      panelOpen = false;
      renderBubble();
    }};
    shadow.getElementById('vt-always').onchange = (e) => {{
      cfg.always = !!e.target.checked;
      savePrefs();
      if (cfg.always && !isTranslated) translatePage(true);
    }};
    shadow.getElementById('vt-src-sel').onchange = (e) => {{
      cfg.source = e.target.value;
      if (cfg.source === cfg.target) {{
        cfg.target = cfg.source === 'vi' ? 'en' : 'vi';
      }}
      savePrefs();
      translatePage(true);
    }};
    shadow.getElementById('vt-tgt-sel').onchange = (e) => {{
      cfg.target = e.target.value;
      if (cfg.source === cfg.target) {{
        cfg.source = cfg.target === 'vi' ? 'en' : 'vi';
      }}
      savePrefs();
      translatePage(true);
    }};
    const retryBtn = shadow.getElementById('vt-retry');
    if (retryBtn) retryBtn.onclick = () => translatePage(true);
  }};

  window.__veloSyncTranslateConfig = (next) => {{
    if (!next) return;
    if (next.source) cfg.source = next.source;
    if (next.target) cfg.target = next.target;
    if (typeof next.always === 'boolean') cfg.always = next.always;
    if (typeof next.dark === 'boolean') cfg.dark = next.dark;
    if (panelOpen) renderBubble();
  }};

  window.__veloToggleTranslateBubble = (next) => {{
    if (next) window.__veloSyncTranslateConfig(next);
    panelOpen = !panelOpen;
    if (panelOpen && !isTranslated) {{
      translatePage(true);
    }} else {{
      renderBubble();
    }}
  }};

  if (cfg.always) {{
    const kick = () => setTimeout(() => {{
      if (cfg.always && !isTranslated) translatePage(true);
    }}, 450);
    if (document.readyState === 'loading') {{
      document.addEventListener('DOMContentLoaded', kick, {{ once: true }});
    }} else {{
      kick();
    }}
  }}
}})();"#
    )
}

#[cfg(target_os = "windows")]
pub fn attach_network_shield<F>(
    webview: &WebView,
    shield_cfg: SharedShieldConfig,
    ubol_engine: SharedUbolEngine,
    current_page_host: Arc<RwLock<String>>,
    on_blocked: F,
) where
    F: Fn() + Send + Sync + 'static,
{
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
    };
    use webview2_com::{take_pwstr, WebResourceRequestedEventHandler};
    use windows_core::{HSTRING, PWSTR};
    use wry::WebViewExtWindows;

    let core = webview.webview();
    let env = webview.environment();
    let filter = HSTRING::from("*");
    let on_blocked = Arc::new(on_blocked);

    unsafe {
        // Only intercept script/XHR/document/other — skips images/fonts/CSS/video chunks across COM (~80% less CPU)
        for ctx in [
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER,
        ] {
            let _ = core.AddWebResourceRequestedFilter(&filter, ctx);
        }

        let mut token = 0i64;
        let _ = core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let req = args.Request()?;
                let mut uri_ptr = PWSTR::null();
                req.Uri(&mut uri_ptr)?;
                let url = take_pwstr(uri_ptr);

                let page_host = current_page_host
                    .read()
                    .map(|g| g.clone())
                    .unwrap_or_default();

                let eng = ubol_engine.read().ok().map(|g| Arc::clone(&g));
                let blocked = match (shield_cfg.read().ok(), eng) {
                    (Some(cfg), Some(engine)) => should_block_url(&url, &page_host, &cfg, &engine),
                    _ => false,
                };

                if blocked {
                    let status = HSTRING::from("No Content");
                    let headers = HSTRING::from("Content-Type: text/plain");
                    if let Ok(resp) = env.CreateWebResourceResponse(None, 204, &status, &headers) {
                        let _ = args.SetResponse(&resp);
                        on_blocked();
                    }
                }
                Ok(())
            })),
            &mut token,
        );
    }
}

#[cfg(not(target_os = "windows"))]
pub fn attach_network_shield<F>(
    _webview: &WebView,
    _shield_cfg: SharedShieldConfig,
    _ubol_engine: SharedUbolEngine,
    _current_page_host: Arc<RwLock<String>>,
    _on_blocked: F,
) where
    F: Fn() + Send + Sync + 'static,
{
}

#[derive(Debug, Clone)]
pub enum DownloadHookEvent {
    Started {
        id: String,
        path: String,
        url: String,
        total_bytes: i64,
    },
    Progress {
        id: String,
        received_bytes: i64,
        total_bytes: i64,
    },
    Finished {
        id: String,
        state: String, // "completed" | "interrupted"
        received_bytes: i64,
        total_bytes: i64,
    },
}

#[cfg(target_os = "windows")]
pub fn attach_download_hook<F>(webview: &WebView, on_event: F)
where
    F: Fn(DownloadHookEvent) + Send + Sync + 'static,
{
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_4, COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED,
        COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED,
    };
    use webview2_com::{
        take_pwstr, BytesReceivedChangedEventHandler, DownloadStartingEventHandler,
        StateChangedEventHandler,
    };
    use windows_core::{Interface, PWSTR};
    use wry::WebViewExtWindows;

    static NEXT_DL_SEQ: AtomicU64 = AtomicU64::new(1);

    let core = webview.webview();
    let Ok(wv4) = core.cast::<ICoreWebView2_4>() else {
        return;
    };
    let on_event = Arc::new(on_event);

    unsafe {
        let mut token = 0i64;
        let _ = wv4.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                // Suppress Edge's default popup so Velo's monochrome download bar & notifications handle UX
                let _ = args.SetHandled(true);

                let mut path_ptr = PWSTR::null();
                let _ = args.ResultFilePath(&mut path_ptr);
                let file_path = take_pwstr(path_ptr);

                let seq = NEXT_DL_SEQ.fetch_add(1, Ordering::Relaxed);
                let now_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                let dl_id = format!("dl-{now_ms}-{seq}");

                let mut url = String::new();
                let mut total_bytes: i64 = 0;

                if let Ok(op) = args.DownloadOperation() {
                    let mut uri_ptr = PWSTR::null();
                    if op.Uri(&mut uri_ptr).is_ok() {
                        url = take_pwstr(uri_ptr);
                    }
                    let _ = op.TotalBytesToReceive(&mut total_bytes);

                    // Throttled live progress updates (~250ms cadence, 0% idle CPU)
                    let cb_prog = on_event.clone();
                    let id_prog = dl_id.clone();
                    let last_emit = Arc::new(AtomicU64::new(0));
                    let mut prog_token = 0i64;
                    let _ = op.add_BytesReceivedChanged(
                        &BytesReceivedChangedEventHandler::create(Box::new(move |sender, _| {
                            let Some(op) = sender else {
                                return Ok(());
                            };
                            let t_ms = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| d.as_millis() as u64)
                                .unwrap_or(0);
                            let prev = last_emit.load(Ordering::Relaxed);
                            if t_ms.saturating_sub(prev) < 250 {
                                return Ok(());
                            }
                            last_emit.store(t_ms, Ordering::Relaxed);
                            let mut recv: i64 = 0;
                            let mut tot: i64 = 0;
                            let _ = op.BytesReceived(&mut recv);
                            let _ = op.TotalBytesToReceive(&mut tot);
                            cb_prog(DownloadHookEvent::Progress {
                                id: id_prog.clone(),
                                received_bytes: recv,
                                total_bytes: tot,
                            });
                            Ok(())
                        })),
                        &mut prog_token,
                    );

                    // Exact completion / interruption notification
                    let cb_state = on_event.clone();
                    let id_state = dl_id.clone();
                    let mut state_token = 0i64;
                    let _ = op.add_StateChanged(
                        &StateChangedEventHandler::create(Box::new(move |sender, _| {
                            let Some(op) = sender else {
                                return Ok(());
                            };
                            let mut st = COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED;
                            if op.State(&mut st).is_ok() {
                                let state_str = if st == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
                                    Some("completed")
                                } else if st == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
                                    Some("interrupted")
                                } else {
                                    None
                                };
                                if let Some(s) = state_str {
                                    let mut recv: i64 = 0;
                                    let mut tot: i64 = 0;
                                    let _ = op.BytesReceived(&mut recv);
                                    let _ = op.TotalBytesToReceive(&mut tot);
                                    cb_state(DownloadHookEvent::Finished {
                                        id: id_state.clone(),
                                        state: s.to_string(),
                                        received_bytes: recv,
                                        total_bytes: tot,
                                    });
                                }
                            }
                            Ok(())
                        })),
                        &mut state_token,
                    );
                }

                on_event(DownloadHookEvent::Started {
                    id: dl_id,
                    path: file_path,
                    url,
                    total_bytes,
                });
                Ok(())
            })),
            &mut token,
        );
    }
}

#[cfg(not(target_os = "windows"))]
pub fn attach_download_hook<F>(_webview: &WebView, _on_event: F)
where
    F: Fn(DownloadHookEvent) + Send + Sync + 'static,
{
}

#[cfg(target_os = "windows")]
pub fn set_webview_low_memory(webview: &WebView, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;
    use wry::WebViewExtWindows;

    let core = webview.webview();
    if let Ok(wv19) = core.cast::<ICoreWebView2_19>() {
        let level = if low {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        unsafe {
            let _ = wv19.SetMemoryUsageTargetLevel(level);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_webview_low_memory(_webview: &WebView, _low: bool) {}

#[cfg(target_os = "windows")]
pub fn suspend_webview(webview: &WebView) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use webview2_com::TrySuspendCompletedHandler;
    use windows_core::Interface;
    use wry::WebViewExtWindows;

    let core = webview.webview();
    if let Ok(wv3) = core.cast::<ICoreWebView2_3>() {
        unsafe {
            let handler = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
            let _ = wv3.TrySuspend(&handler);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn suspend_webview(_webview: &WebView) {}

#[cfg(target_os = "windows")]
pub fn resume_webview(webview: &WebView) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use windows_core::Interface;
    use wry::WebViewExtWindows;

    let core = webview.webview();
    if let Ok(wv3) = core.cast::<ICoreWebView2_3>() {
        unsafe {
            let _ = wv3.Resume();
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn resume_webview(_webview: &WebView) {}

#[cfg(target_os = "windows")]
pub fn get_webview_browser_pid(webview: &WebView) -> u32 {
    use wry::WebViewExtWindows;
    let core = webview.webview();
    let mut pid: u32 = 0;
    unsafe {
        let _ = core.BrowserProcessId(&mut pid);
    }
    pid
}

#[cfg(not(target_os = "windows"))]
pub fn get_webview_browser_pid(_webview: &WebView) -> u32 {
    0
}

#[cfg(target_os = "windows")]
pub fn set_webview_muted(webview: &WebView, muted: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use windows_core::Interface;
    use wry::WebViewExtWindows;

    let core = webview.webview();
    if let Ok(wv8) = core.cast::<ICoreWebView2_8>() {
        unsafe {
            let _ = wv8.SetIsMuted(muted);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_webview_muted(_webview: &WebView, _muted: bool) {}

/// Returns true when the URL is a search engine results/home page whose SSR HTML
/// depends on the `Sec-CH-Prefers-Color-Scheme` header and should reload on live theme toggle.
pub fn is_search_engine_url(url: &str) -> bool {
    let Some(host) = extract_host(url) else {
        return false;
    };
    let h = host.to_ascii_lowercase();
    h == "bing.com"
        || h.ends_with(".bing.com")
        || h == "duckduckgo.com"
        || h.ends_with(".duckduckgo.com")
        || h == "search.brave.com"
        || h == "search.yahoo.com"
        || h == "ecosia.org"
        || h.ends_with(".ecosia.org")
        || h == "coccoc.com"
        || h.ends_with(".coccoc.com")
        || h == "google.com"
        || h.starts_with("www.google.")
        || h.starts_with("google.")
}

/// Syncs the WebView2 profile's native `PreferredColorScheme` (`DARK` or `LIGHT`),
/// which drives `prefers-color-scheme` and the `Sec-CH-Prefers-Color-Scheme` HTTP header.
#[cfg(target_os = "windows")]
pub fn set_webview_profile_color_scheme(webview: &WebView, dark: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_13, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
        COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
    };
    use windows_core::Interface;
    use wry::WebViewExtWindows;

    let core = webview.webview();
    if let Ok(wv13) = core.cast::<ICoreWebView2_13>() {
        unsafe {
            if let Ok(profile) = wv13.Profile() {
                let scheme = if dark {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
                } else {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
                };
                let _ = profile.SetPreferredColorScheme(scheme);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_webview_profile_color_scheme(_webview: &WebView, _dark: bool) {}

/// Synchronizes a content WebView with Velo's active theme (pure black Dark or pure white Light):
/// - Updates WebView2 profile `PreferredColorScheme` + Wry theme + backing RGBA color
/// - Uses native Chromium Blink CDP `Emulation.setEmulatedMedia`, `Emulation.setAutoDarkModeOverride`,
///   and `Emulation.setDefaultBackgroundColorOverride` (zero JS polling, works on every website)
/// - Updates Velo's in-page HUD/reader overlay theme flag
#[cfg(target_os = "windows")]
pub fn apply_content_webview_theme(webview: &WebView, dark: bool) {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows_core::HSTRING;
    use wry::{Theme, WebViewExtWindows};

    set_webview_profile_color_scheme(webview, dark);
    let _ = webview.set_theme(if dark { Theme::Dark } else { Theme::Light });
    let _ = webview.set_background_color(if dark {
        (0, 0, 0, 255)
    } else {
        (255, 255, 255, 255)
    });

    let core = webview.webview();
    let media_method = HSTRING::from("Emulation.setEmulatedMedia");
    let media_params = HSTRING::from(if dark {
        r#"{"features":[{"name":"prefers-color-scheme","value":"dark"}]}"#
    } else {
        r#"{"features":[{"name":"prefers-color-scheme","value":"light"}]}"#
    });
    let autodark_method = HSTRING::from("Emulation.setAutoDarkModeOverride");
    let autodark_params = HSTRING::from(if dark {
        r#"{"enabled":true}"#
    } else {
        r#"{"enabled":false}"#
    });
    let bg_method = HSTRING::from("Emulation.setDefaultBackgroundColorOverride");
    let bg_params = HSTRING::from(if dark {
        r#"{"color":{"r":0,"g":0,"b":0,"a":1}}"#
    } else {
        r#"{"color":{"r":255,"g":255,"b":255,"a":1}}"#
    });

    unsafe {
        let h1 = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        let _ = core.CallDevToolsProtocolMethod(&media_method, &media_params, &h1);

        let h2 = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        let _ = core.CallDevToolsProtocolMethod(&autodark_method, &autodark_params, &h2);

        let h3 = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        let _ = core.CallDevToolsProtocolMethod(&bg_method, &bg_params, &h3);
    }

    let _ = webview.evaluate_script(if dark {
        "window.__veloSetPageTheme && window.__veloSetPageTheme(true);"
    } else {
        "window.__veloSetPageTheme && window.__veloSetPageTheme(false);"
    });
}

#[cfg(not(target_os = "windows"))]
pub fn apply_content_webview_theme(_webview: &WebView, _dark: bool) {}

#[cfg(test)]
mod tests {
    use super::{is_search_engine_url, strip_tracking_params};

    #[test]
    fn strips_trackers_and_keeps_functional_params() {
        assert_eq!(
            strip_tracking_params("https://www.youtube.com/watch?v=abc123&si=xyz999&t=42#top"),
            "https://www.youtube.com/watch?v=abc123&t=42#top"
        );
        assert_eq!(
            strip_tracking_params("https://example.com/article?utm_source=fb&fbclid=12345"),
            "https://example.com/article"
        );
        assert_eq!(
            strip_tracking_params("https://example.com/search?q=rust+browser"),
            "https://example.com/search?q=rust+browser"
        );
        assert_eq!(
            strip_tracking_params("velo://settings"),
            "velo://settings"
        );
    }

    #[test]
    fn detects_search_engine_urls_for_theme_sync() {
        assert!(is_search_engine_url("https://www.google.com/search?q=velo"));
        assert!(is_search_engine_url("https://www.google.com.vn/search?q=test"));
        assert!(is_search_engine_url("https://www.bing.com/search?q=rust"));
        assert!(is_search_engine_url("https://duckduckgo.com/?q=privacy"));
        assert!(is_search_engine_url("https://search.brave.com/search?q=web"));
        assert!(!is_search_engine_url("https://www.youtube.com/watch?v=123"));
        assert!(!is_search_engine_url("velo://newtab"));
    }
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod services;
mod shield;

use core::state::{
    app_data_dir, is_dark_theme, load_persisted_data, save_persisted_data, webview_profile_dir,
    Bookmark, DownloadEntry, HistoryEntry, PersistedData, Settings, SpeedDialItem, TabMeta,
    Workspace,
};
use core::system::{
    apply_tree_efficiency_mode, apply_windows_rounded_corners, get_memory_stats,
    is_valid_lang_code, translate_batch, translate_text_with_fallback, trim_browser_memory,
    MemoryStats,
};
use services::favicon::FaviconStore;
use shield::blocker::{
    self, apply_content_webview_theme, attach_download_hook, attach_network_shield,
    build_translate_bridge_script, build_ubol_engine_async, get_webview_browser_pid,
    is_search_engine_url, resume_webview, set_webview_low_memory, set_webview_muted,
    set_webview_profile_color_scheme, strip_tracking_params, suspend_webview, DownloadHookEvent,
    SharedShieldConfig, SharedUbolEngine, ShieldConfig, PIP_TOGGLE_SCRIPT, READER_MODE_SCRIPT,
};
use shield::ubol::{UbolEngine, UbolOptions};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Fullscreen, ResizeDirection, Window, WindowBuilder};
use wry::dpi::{LogicalPosition as WryLogicalPosition, LogicalSize as WryLogicalSize};
use wry::http::{
    header::{CACHE_CONTROL, CONTENT_TYPE},
    Response,
};
use wry::{
    NewWindowResponse, PageLoadEvent, Rect, Theme, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
};

const INDEX_HTML: &[u8] = include_bytes!("ui/index.html");
const STYLE_CSS: &[u8] = include_bytes!("ui/style.css");
const APP_JS: &[u8] = include_bytes!("ui/app.js");

const TRANSPARENT_1X1_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
    0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
    0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
    0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
    0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// Lean, stable low-RAM & low-CPU Chromium engine flags:
/// - No artificial V8 heap cap (prevents GC spin loops) and no forced GPU blocklist override (prevents 340 MB GPU bloat)
/// - Single raster thread + disabled spare renderer / BackForwardCache / Prerender2 / AudioServiceOutOfProcess
const SHARED_BROWSER_ARGS: &str = concat!(
    "--num-raster-threads=1 ",
    "--renderer-process-limit=2 ",
    "--process-per-site ",
    "--disable-site-isolation-trials ",
    "--disk-cache-size=16777216 ",
    "--media-cache-size=8388608 ",
    "--gpu-program-cache-size-kb=4096 ",
    "--enable-features=OverlayScrollbar,PartitionAllocMemoryReclaimer ",
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,OptimizationHints,MediaRouter,Translate,InterestFeedContentSuggestions,AudioServiceOutOfProcess,BackForwardCache,SpareRendererForSitePerProcess,Prerender2 ",
    "--disable-background-networking --disable-sync --metrics-recording-only ",
    "--disable-default-apps --disable-component-update --disable-domain-reliability ",
    "--disable-client-side-phishing-detection --disable-speech-api --no-pings"
);

#[derive(Debug)]
enum UserEvent {
    IpcMessage(String),
    ContentKeyAction(String),
    TabTitleChanged(u64, String),
    TabUrlChanged(u64, String),
    TabLoadingChanged(u64, bool),
    OpenNewTabUrl(String),
    BlockedRequest(u64),
    FaviconReady(String),
    DownloadEvent(u64, DownloadHookEvent),
    TranslateResult(String, String),
    TranslateBatchRequest {
        tab_id: u64,
        req_id: u64,
        from_lang: String,
        to_lang: String,
        texts: Vec<String>,
    },
    TranslateBatchDone {
        tab_id: u64,
        req_id: u64,
        results: Vec<String>,
        ok: bool,
    },
    TranslatePrefsUpdated {
        source_lang: String,
        target_lang: String,
        always: bool,
    },
    UbolReady(usize, Vec<String>),
    TickStats,
    PeriodicTrim,
}

#[derive(Debug, Deserialize)]
struct RectPayload {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum IpcCommand {
    Ready,
    NewTab {
        url: Option<String>,
        workspace_id: Option<String>,
        incognito: Option<bool>,
    },
    ActivateTab {
        id: u64,
    },
    CloseTab {
        id: u64,
    },
    CloseOtherTabs {
        id: u64,
    },
    CloseTabsRight {
        id: u64,
    },
    MoveTab {
        from_id: u64,
        to_id: u64,
    },
    ReloadTab {
        id: u64,
    },
    SwitchTabOffset {
        delta: i32,
    },
    ActivateTabIndex {
        index: usize,
    },
    ReopenClosedTab,
    DuplicateTab {
        id: u64,
    },
    PinTab {
        id: u64,
    },
    MuteTab {
        id: u64,
    },
    MuteOtherTabs {
        id: u64,
    },
    SetTabGroup {
        id: u64,
        name: Option<String>,
        color: Option<String>,
    },
    SleepTab {
        id: u64,
    },
    SleepBackgroundTabs,
    ToggleSplitView {
        tab_id: Option<u64>,
    },
    CloseSplitView,
    Navigate {
        input: String,
    },
    OpenUtilityPage {
        url: String,
    },
    GoBack,
    GoForward,
    Reload,
    HardReload,
    NewWindow,
    ViewSource,
    GoHome,
    ToggleFullscreen,
    Zoom {
        delta: f64,
        reset: Option<bool>,
    },
    FindInPage {
        query: String,
        backwards: Option<bool>,
    },
    TogglePip,
    ToggleReaderMode,
    TogglePageTranslate,
    QuickTranslate {
        text: String,
        from_lang: Option<String>,
        to_lang: String,
    },
    PrintPage,
    SwitchWorkspace {
        id: String,
    },
    AddWorkspace {
        name: String,
        color: String,
    },
    DeleteWorkspace {
        id: String,
    },
    ToggleBookmark,
    DeleteBookmark {
        id: String,
    },
    AddSpeedDial {
        title: String,
        url: String,
    },
    DeleteSpeedDial {
        id: String,
    },
    ClearHistory,
    ClearFaviconCache,
    ClearBrowsingData,
    OpenDownloadFile {
        path: String,
    },
    OpenDownloadFolder {
        path: String,
    },
    ClearDownloads,
    ToggleSiteShield {
        host: String,
    },
    RemoveWhitelistHost {
        host: String,
    },
    UpdateSettings {
        settings: Settings,
    },
    ResetSettings,
    ViewportRects {
        primary: RectPayload,
        split: Option<RectPayload>,
    },
    OverlayVisible {
        visible: bool,
    },
    WindowDrag,
    WindowResize {
        direction: String,
    },
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    OpenDevtools,
}

#[derive(Debug, Serialize)]
struct UiSnapshot {
    tabs: Vec<TabMeta>,
    active_tab_id: u64,
    split_tab_id: Option<u64>,
    active_workspace_id: String,
    workspaces: Vec<Workspace>,
    bookmarks: Vec<Bookmark>,
    speed_dial: Vec<SpeedDialItem>,
    history: Vec<HistoryEntry>,
    downloads: Vec<DownloadEntry>,
    settings: Settings,
    memory: MemoryStats,
    blocked_count: u64,
    ubol_rule_count: usize,
    ubol_loaded_lists: Vec<String>,
    live_webview_count: usize,
    sleeping_tab_count: usize,
    closed_tab_count: usize,
    favicon_cache_count: usize,
    favicon_cache_kb: u64,
    is_maximized: bool,
    is_fullscreen: bool,
}

#[derive(Debug, Clone)]
struct ClosedTabRecord {
    url: String,
    workspace_id: String,
    incognito: bool,
}

struct TabRuntime {
    meta: TabMeta,
    webview: Option<WebView>,
    suspended: bool,
    page_host_shared: Arc<RwLock<String>>,
    back_stack: Vec<(String, String)>,
    forward_stack: Vec<(String, String)>,
    last_active: Instant,
    created_at: Instant,
    opened_from_link: bool,
    has_committed_content: bool,
}

struct BrowserApp {
    persisted: PersistedData,
    tabs: Vec<TabRuntime>,
    closed_tabs: Vec<ClosedTabRecord>,
    active_tab_id: u64,
    split_tab_id: Option<u64>,
    active_workspace_id: String,
    workspace_last_tab: HashMap<String, u64>,
    next_tab_id: u64,
    primary_rect: Rect,
    split_rect: Option<Rect>,
    overlay_visible: bool,
    shield_cfg: SharedShieldConfig,
    ubol_engine: SharedUbolEngine,
    ubol_rule_count: usize,
    ubol_loaded_lists: Vec<String>,
    blocked_count: Arc<AtomicU64>,
    favicon_store: FaviconStore,
    webview2_root_pid: u32,
    proxy: EventLoopProxy<UserEvent>,
    web_context: WebContext,
    expect_bg_tab_until: Option<Instant>,
    finishing_download_webviews: HashMap<String, WebView>,
}

impl BrowserApp {
    fn new(proxy: EventLoopProxy<UserEvent>, favicon_store: FaviconStore) -> Self {
        let persisted = load_persisted_data();
        let active_workspace_id = persisted
            .workspaces
            .first()
            .map(|w| w.id.clone())
            .unwrap_or_else(|| "main".to_string());

        let shield_cfg = Arc::new(RwLock::new(ShieldConfig {
            enabled: persisted.settings.ad_shield,
            ubol_mode: persisted.settings.ubol_mode.clone(),
            https_upgrade: persisted.settings.https_upgrade,
            whitelist: persisted.settings.shield_whitelist.clone(),
        }));
        let ubol_engine: SharedUbolEngine = Arc::new(RwLock::new(Arc::new(UbolEngine::default())));

        let initial_url = if persisted.settings.homepage.trim().is_empty() {
            "velo://newtab".to_string()
        } else {
            persisted.settings.homepage.clone()
        };

        let initial_tab = TabRuntime {
            meta: TabMeta {
                id: 1,
                workspace_id: active_workspace_id.clone(),
                title: Self::title_for_internal(&initial_url),
                url: initial_url,
                host: String::new(),
                loading: false,
                sleeping: false,
                pinned: false,
                muted: false,
                incognito: false,
                zoom: 1.0,
                blocked_on_tab: 0,
                group_name: None,
                group_color: None,
            },
            webview: None,
            suspended: false,
            page_host_shared: Arc::new(RwLock::new(String::new())),
            back_stack: vec![],
            forward_stack: vec![],
            last_active: Instant::now(),
            created_at: Instant::now(),
            opened_from_link: false,
            has_committed_content: false,
        };

        let mut workspace_last_tab = HashMap::new();
        workspace_last_tab.insert(active_workspace_id.clone(), 1);

        let web_context = WebContext::new(Some(webview_profile_dir()));

        let app = Self {
            persisted,
            tabs: vec![initial_tab],
            closed_tabs: vec![],
            active_tab_id: 1,
            split_tab_id: None,
            active_workspace_id,
            workspace_last_tab,
            next_tab_id: 2,
            primary_rect: Rect {
                position: WryLogicalPosition::new(56.0, 88.0).into(),
                size: WryLogicalSize::new(1100.0, 680.0).into(),
            },
            split_rect: None,
            overlay_visible: false,
            shield_cfg,
            ubol_engine,
            ubol_rule_count: 0,
            ubol_loaded_lists: vec![],
            blocked_count: Arc::new(AtomicU64::new(0)),
            favicon_store,
            webview2_root_pid: 0,
            proxy,
            web_context,
            expect_bg_tab_until: None,
            finishing_download_webviews: HashMap::new(),
        };

        app.prewarm_known_favicons();
        app.reload_ubol_rules();
        app
    }

    fn ubol_options(&self) -> UbolOptions {
        let s = &self.persisted.settings;
        UbolOptions {
            mode: if s.ad_shield {
                s.ubol_mode.clone()
            } else {
                "off".to_string()
            },
            list_ads: s.ubol_ads,
            list_privacy: s.ubol_privacy,
            list_badware: s.ubol_badware,
            list_vietnam: s.ubol_vietnam,
            list_annoyances: s.ubol_annoyances,
        }
    }

    fn reload_ubol_rules(&self) {
        let opts = self.ubol_options();
        let target = self.ubol_engine.clone();
        let p = self.proxy.clone();
        build_ubol_engine_async(opts, target, move |count, lists| {
            let _ = p.send_event(UserEvent::UbolReady(count, lists));
        });
    }

    fn prewarm_known_favicons(&self) {
        let mut hosts = Vec::new();
        for sd in &self.persisted.speed_dial {
            if !sd.host.is_empty() {
                hosts.push(sd.host.clone());
            }
        }
        for bm in &self.persisted.bookmarks {
            if !bm.host.is_empty() {
                hosts.push(bm.host.clone());
            }
        }
        for host in hosts {
            let proxy = self.proxy.clone();
            self.favicon_store.ensure_fetched(&host, move |h| {
                let _ = proxy.send_event(UserEvent::FaviconReady(h));
            });
        }
    }

    fn queue_favicon_fetch(&self, host: &str) {
        if host.is_empty() {
            return;
        }
        let proxy = self.proxy.clone();
        self.favicon_store.ensure_fetched(host, move |h| {
            let _ = proxy.send_event(UserEvent::FaviconReady(h));
        });
    }

    fn is_internal_url(url: &str) -> bool {
        url.starts_with("velo://")
    }

    fn host_of(url: &str) -> String {
        if Self::is_internal_url(url) {
            return String::new();
        }
        blocker::extract_host(url)
            .unwrap_or_default()
            .to_ascii_lowercase()
    }

    fn title_for_internal(url: &str) -> String {
        match url {
            "velo://settings" => "Cài đặt".to_string(),
            "velo://bookmarks" => "Dấu trang".to_string(),
            "velo://history" => "Lịch sử".to_string(),
            "velo://performance" => "Hiệu năng & RAM".to_string(),
            "velo://downloads" => "Tệp tải xuống".to_string(),
            _ => "Trang mới".to_string(),
        }
    }

    fn theme_bg_rgba(&self) -> (u8, u8, u8, u8) {
        if self.persisted.settings.theme == "light" {
            (255, 255, 255, 255)
        } else {
            (0, 0, 0, 255)
        }
    }

    fn wry_theme(&self) -> Theme {
        if is_dark_theme(&self.persisted.settings.theme) {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    fn sync_shield_config(&self) {
        if let Ok(mut cfg) = self.shield_cfg.write() {
            cfg.enabled = self.persisted.settings.ad_shield;
            cfg.ubol_mode = self.persisted.settings.ubol_mode.clone();
            cfg.https_upgrade = self.persisted.settings.https_upgrade;
            cfg.whitelist = self.persisted.settings.shield_whitelist.clone();
        }
    }

    fn create_tab_webview(
        &mut self,
        window: &Window,
        tab_id: u64,
        url: &str,
        incognito: bool,
        page_host_shared: Arc<RwLock<String>>,
    ) -> Option<WebView> {
        let proxy_title = self.proxy.clone();
        let proxy_nav = self.proxy.clone();
        let proxy_load = self.proxy.clone();
        let proxy_newwin = self.proxy.clone();
        let proxy_block = self.proxy.clone();
        let proxy_dl = self.proxy.clone();
        let proxy_key = self.proxy.clone();
        let shield_cfg_nav = self.shield_cfg.clone();
        let shield_cfg_net = self.shield_cfg.clone();
        let ubol_nav = self.ubol_engine.clone();
        let ubol_net = self.ubol_engine.clone();
        let page_host_nav = page_host_shared.clone();
        let bg = self.theme_bg_rgba();
        let wry_theme = self.wry_theme();
        let low_mem = self.persisted.settings.low_pc_mode;
        let bounds = if self.split_tab_id == Some(tab_id) {
            self.split_rect.unwrap_or(self.primary_rect)
        } else {
            self.primary_rect
        };
        let visible = !self.overlay_visible
            && (self.active_tab_id == tab_id || self.split_tab_id == Some(tab_id));
        let use_cosmetic = self.persisted.settings.ad_shield;

        let mut builder = if incognito {
            WebViewBuilder::new()
                .with_incognito(true)
                .with_additional_browser_args(SHARED_BROWSER_ARGS)
        } else {
            WebViewBuilder::new_with_web_context(&mut self.web_context)
                .with_additional_browser_args(SHARED_BROWSER_ARGS)
        };

        builder = builder
            .with_url(url)
            .with_bounds(bounds)
            .with_visible(visible)
            .with_background_color(bg)
            .with_theme(wry_theme)
            .with_document_title_changed_handler(move |title| {
                let _ = proxy_title.send_event(UserEvent::TabTitleChanged(tab_id, title));
            })
            .with_navigation_handler(move |target_url| {
                let page_h = page_host_nav.read().map(|g| g.clone()).unwrap_or_default();
                let eng = ubol_nav.read().ok().map(|g| Arc::clone(&g));
                let should_block = match (shield_cfg_nav.read().ok(), eng) {
                    (Some(cfg), Some(engine)) => {
                        blocker::should_block_url(&target_url, &page_h, &cfg, &engine)
                    }
                    _ => false,
                };
                if should_block {
                    let _ = proxy_nav.send_event(UserEvent::BlockedRequest(tab_id));
                    return false;
                }
                let _ = proxy_nav.send_event(UserEvent::TabUrlChanged(tab_id, target_url));
                true
            })
            .with_on_page_load_handler(move |event, loaded_url| match event {
                PageLoadEvent::Started => {
                    let _ = proxy_load.send_event(UserEvent::TabLoadingChanged(tab_id, true));
                    let _ = proxy_load.send_event(UserEvent::TabUrlChanged(tab_id, loaded_url));
                }
                PageLoadEvent::Finished => {
                    let _ = proxy_load.send_event(UserEvent::TabLoadingChanged(tab_id, false));
                    let _ = proxy_load.send_event(UserEvent::TabUrlChanged(tab_id, loaded_url));
                }
            })
            .with_new_window_req_handler(move |target_url, _features| {
                let _ = proxy_newwin.send_event(UserEvent::OpenNewTabUrl(target_url));
                NewWindowResponse::Deny
            });

        let translate_nonce = generate_tab_nonce(tab_id);
        let translate_script = build_translate_bridge_script(
            &translate_nonce,
            &self.persisted.settings.translate_source_lang,
            &self.persisted.settings.translate_target_lang,
            self.persisted.settings.translate_always,
            is_dark_theme(&self.persisted.settings.theme),
        );
        let trb_prefix = format!("trb:{translate_nonce}:");
        let trp_prefix = format!("trp:{translate_nonce}:");

        builder = builder
            .with_initialization_script(blocker::SLIM_SCROLLBAR_SCRIPT)
            .with_initialization_script(blocker::CHROME_INTERACTION_SCRIPT)
            .with_initialization_script(&translate_script)
            .with_ipc_handler(move |req| {
                let body = req.body().trim();
                // Nonce-authenticated universal page translator batch request (non-privileged WinHTTP only)
                if let Some(rest) = body.strip_prefix(&trb_prefix) {
                    if body.len() <= 24_000 {
                        let mut parts = rest.splitn(4, ':');
                        if let (Some(req_id_s), Some(from_s), Some(to_s), Some(json_s)) =
                            (parts.next(), parts.next(), parts.next(), parts.next())
                        {
                            if let (Ok(req_id), Ok(texts)) =
                                (req_id_s.parse::<u64>(), serde_json::from_str::<Vec<String>>(json_s))
                            {
                                if !texts.is_empty() && texts.len() <= 60 {
                                    let _ = proxy_key.send_event(UserEvent::TranslateBatchRequest {
                                        tab_id,
                                        req_id,
                                        from_lang: from_s.to_string(),
                                        to_lang: to_s.to_string(),
                                        texts,
                                    });
                                }
                            }
                        }
                    }
                    return;
                }
                // Nonce-authenticated persistent translate preference update (strict allowlist validated)
                if let Some(rest) = body.strip_prefix(&trp_prefix) {
                    let mut parts = rest.splitn(3, ':');
                    if let (Some(src), Some(tgt), Some(alw)) =
                        (parts.next(), parts.next(), parts.next())
                    {
                        if is_valid_lang_code(src) && is_valid_lang_code(tgt) && tgt != "auto" {
                            let _ = proxy_key.send_event(UserEvent::TranslatePrefsUpdated {
                                source_lang: src.to_string(),
                                target_lang: tgt.to_string(),
                                always: alw == "1",
                            });
                        }
                    }
                    return;
                }
                // Trust boundary: content webviews can ONLY emit allowlisted shortcut tokens
                if body.len() <= 24 {
                    let _ = proxy_key.send_event(UserEvent::ContentKeyAction(body.to_string()));
                }
            });
        if use_cosmetic {
            builder = builder.with_initialization_script(blocker::BRAVE_COSMETIC_SCRIPT);
        }

        let wv = builder.build_as_child(window).ok()?;

        // Sync WebView2 color scheme, native Blink Auto Dark, and backing canvas immediately
        apply_content_webview_theme(&wv, is_dark_theme(&self.persisted.settings.theme));

        // Force WebView2 LOW memory target level immediately
        set_webview_low_memory(&wv, low_mem);

        // Attach uBlock Origin Lite + Brave network request blocker
        attach_network_shield(&wv, shield_cfg_net, ubol_net, page_host_shared, move || {
            let _ = proxy_block.send_event(UserEvent::BlockedRequest(tab_id));
        });

        // Attach native DownloadStarting + progress + completion tracker
        attach_download_hook(&wv, move |ev| {
            let _ = proxy_dl.send_event(UserEvent::DownloadEvent(tab_id, ev));
        });

        // Keep active WebView2 GPU/video processes unthrottled so hardware decode stays at 1-4% CPU
        apply_tree_efficiency_mode(self.webview2_root_pid, false);

        Some(wv)
    }

    /// Fair LRU multi-tab memory pool: evicts oldest non-active, non-pinned WebViews beyond `max_live_tabs`
    /// so opening many tabs never causes runaway RAM growth.
    fn enforce_tab_memory_pool(&mut self) {
        let cap = self.persisted.settings.max_live_tabs;
        if cap == 0 {
            return;
        }
        let active_id = self.active_tab_id;
        let split_id = self.split_tab_id;

        let mut live_candidates: Vec<(usize, Instant)> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.webview.is_some()
                    && t.meta.id != active_id
                    && split_id != Some(t.meta.id)
                    && !t.meta.pinned
            })
            .map(|(idx, t)| (idx, t.last_active))
            .collect();

        let protected_live = self
            .tabs
            .iter()
            .filter(|t| {
                t.webview.is_some()
                    && (t.meta.id == active_id || split_id == Some(t.meta.id) || t.meta.pinned)
            })
            .count();

        let total_live = protected_live + live_candidates.len();
        if total_live <= cap {
            return;
        }

        // Oldest background tabs evicted first
        live_candidates.sort_by_key(|(_, ts)| *ts);
        let to_evict = total_live - cap;
        for (idx, _) in live_candidates.into_iter().take(to_evict) {
            self.tabs[idx].webview = None;
            self.tabs[idx].suspended = false;
            self.tabs[idx].meta.sleeping = true;
            self.tabs[idx].meta.loading = false;
        }
    }

    fn sync_webview_visibility_and_bounds(&mut self) {
        self.enforce_tab_memory_pool();
        let active_id = self.active_tab_id;
        let split_id = self.split_tab_id;
        let overlay = self.overlay_visible;
        let primary_rect = self.primary_rect;
        let split_rect = self.split_rect;
        let low_pc = self.persisted.settings.low_pc_mode;

        for tab in &mut self.tabs {
            if let Some(wv) = &tab.webview {
                let is_internal = Self::is_internal_url(&tab.meta.url);
                let is_primary = !overlay && !is_internal && tab.meta.id == active_id;
                let is_split =
                    !overlay && !is_internal && split_id == Some(tab.meta.id) && split_rect.is_some();

                if is_primary {
                    if tab.suspended {
                        resume_webview(wv);
                        tab.suspended = false;
                    }
                    let _ = wv.set_bounds(primary_rect);
                    let _ = wv.set_visible(true);
                } else if is_split {
                    if tab.suspended {
                        resume_webview(wv);
                        tab.suspended = false;
                    }
                    if let Some(sr) = split_rect {
                        let _ = wv.set_bounds(sr);
                    }
                    let _ = wv.set_visible(true);
                } else {
                    let _ = wv.set_visible(false);
                    // Instantly suspend hidden non-active WebViews when Low-PC Mode is ON (0% bg CPU)
                    if low_pc && !overlay && tab.meta.id != active_id && split_id != Some(tab.meta.id) && !tab.suspended {
                        suspend_webview(wv);
                        tab.suspended = true;
                    }
                }
            }
        }
    }

    fn new_tab(
        &mut self,
        window: &Window,
        url: Option<String>,
        workspace_id: Option<String>,
        incognito: bool,
    ) -> u64 {
        self.new_tab_with_options(window, url, workspace_id, incognito, true, false)
    }

    fn new_tab_with_options(
        &mut self,
        window: &Window,
        url: Option<String>,
        workspace_id: Option<String>,
        incognito: bool,
        activate: bool,
        opened_from_link: bool,
    ) -> u64 {
        let ws_id = workspace_id.unwrap_or_else(|| self.active_workspace_id.clone());
        let mut target_url = url
            .filter(|u| !u.trim().is_empty())
            .unwrap_or_else(|| "velo://newtab".to_string());
        if self.persisted.settings.strip_tracking_params && !Self::is_internal_url(&target_url) {
            target_url = strip_tracking_params(&target_url);
        }

        let id = self.next_tab_id;
        self.next_tab_id += 1;

        let is_internal = Self::is_internal_url(&target_url);
        let host = Self::host_of(&target_url);
        let title = if is_internal {
            Self::title_for_internal(&target_url)
        } else if !host.is_empty() {
            host.clone()
        } else {
            "Đang tải".to_string()
        };

        let page_host_shared = Arc::new(RwLock::new(host.clone()));
        let now = Instant::now();

        let tab = TabRuntime {
            meta: TabMeta {
                id,
                workspace_id: ws_id.clone(),
                title,
                url: target_url.clone(),
                host: host.clone(),
                loading: !is_internal,
                sleeping: false,
                pinned: false,
                muted: false,
                incognito,
                zoom: 1.0,
                blocked_on_tab: 0,
                group_name: None,
                group_color: None,
            },
            webview: None,
            suspended: false,
            page_host_shared: page_host_shared.clone(),
            back_stack: vec![],
            forward_stack: vec![],
            last_active: now,
            created_at: now,
            opened_from_link,
            has_committed_content: false,
        };

        if !activate {
            if let Some(active_pos) = self.tabs.iter().position(|t| t.meta.id == self.active_tab_id)
            {
                self.tabs.insert(active_pos + 1, tab);
            } else {
                self.tabs.push(tab);
            }
        } else {
            self.tabs.push(tab);
            self.active_workspace_id = ws_id.clone();
            self.active_tab_id = id;
            self.workspace_last_tab.insert(ws_id, id);
        }

        if !is_internal {
            self.queue_favicon_fetch(&host);
            if let Some(wv) =
                self.create_tab_webview(window, id, &target_url, incognito, page_host_shared)
            {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.meta.id == id) {
                    t.webview = Some(wv);
                }
            }
        }

        self.sync_webview_visibility_and_bounds();
        id
    }

    /// Auto-closes empty/redirect download-only tabs (e.g. direct download links or target="_blank" download redirects)
    /// while parking the hidden WebView until the download finishes so WebView2 never interrupts the transfer.
    fn try_auto_close_download_tab(
        &mut self,
        window: &Window,
        tab_id: u64,
        dl_id: &str,
        dl_url: &str,
    ) -> bool {
        if !self.persisted.settings.auto_close_download_tab || self.tabs.len() <= 1 {
            return false;
        }
        let Some(pos) = self.tabs.iter().position(|t| t.meta.id == tab_id) else {
            return false;
        };

        let should_close = {
            let tab = &self.tabs[pos];
            if tab.meta.pinned {
                false
            } else {
                let is_blank_or_same = tab.meta.url == "about:blank"
                    || tab.meta.url.is_empty()
                    || (!dl_url.is_empty() && tab.meta.url == dl_url);
                let is_fresh_link_redirect = tab.opened_from_link
                    && (!tab.has_committed_content
                        || tab.created_at.elapsed() < Duration::from_secs(12));
                let is_fresh_direct_nav = !tab.has_committed_content
                    && tab
                        .back_stack
                        .iter()
                        .all(|(u, _)| u == "velo://newtab" || u == "about:blank");
                is_blank_or_same || is_fresh_link_redirect || is_fresh_direct_nav
            }
        };

        if !should_close {
            return false;
        }

        let removed = self.tabs.remove(pos);
        if let Some(wv) = removed.webview {
            let _ = wv.set_visible(false);
            self.finishing_download_webviews
                .insert(dl_id.to_string(), wv);
        }

        if self.split_tab_id == Some(tab_id) {
            self.split_tab_id = None;
        }

        let ws_id = removed.meta.workspace_id;
        let fallback_id = self
            .tabs
            .iter()
            .rev()
            .find(|t| t.meta.workspace_id == ws_id)
            .or_else(|| self.tabs.last())
            .map(|t| t.meta.id);

        if self.active_tab_id == tab_id {
            if let Some(next_id) = fallback_id {
                self.activate_tab(window, next_id);
            }
        } else {
            self.sync_webview_visibility_and_bounds();
        }
        true
    }

    fn ensure_tab_awake(&mut self, window: &Window, tab_id: u64) {
        let mut wake_info: Option<(String, bool, Arc<RwLock<String>>, bool, f64)> = None;
        for tab in &mut self.tabs {
            if tab.meta.id == tab_id {
                tab.last_active = Instant::now();
                if !Self::is_internal_url(&tab.meta.url) && tab.webview.is_none() {
                    tab.meta.sleeping = false;
                    tab.meta.loading = true;
                    wake_info = Some((
                        tab.meta.url.clone(),
                        tab.meta.incognito,
                        tab.page_host_shared.clone(),
                        tab.meta.muted,
                        tab.meta.zoom,
                    ));
                }
                break;
            }
        }

        if let Some((url, incognito, host_shared, muted, zoom)) = wake_info {
            if let Some(wv) =
                self.create_tab_webview(window, tab_id, &url, incognito, host_shared)
            {
                if muted {
                    set_webview_muted(&wv, true);
                }
                if (zoom - 1.0).abs() > 0.01 {
                    let _ = wv.zoom(zoom);
                }
                if let Some(t) = self.tabs.iter_mut().find(|t| t.meta.id == tab_id) {
                    t.webview = Some(wv);
                    t.suspended = false;
                }
            }
        }
    }

    fn activate_tab(&mut self, window: &Window, tab_id: u64) {
        if self.split_tab_id == Some(tab_id) {
            let prev_active = self.active_tab_id;
            self.active_tab_id = tab_id;
            self.split_tab_id = Some(prev_active);
            self.ensure_tab_awake(window, tab_id);
            self.sync_webview_visibility_and_bounds();
            return;
        }

        if let Some(ws) = self
            .tabs
            .iter()
            .find(|t| t.meta.id == tab_id)
            .map(|t| t.meta.workspace_id.clone())
        {
            self.active_tab_id = tab_id;
            self.active_workspace_id = ws.clone();
            self.workspace_last_tab.insert(ws, tab_id);
            self.ensure_tab_awake(window, tab_id);
        }

        self.sync_webview_visibility_and_bounds();
    }

    fn close_tab(&mut self, window: &Window, tab_id: u64) {
        let Some(pos) = self.tabs.iter().position(|t| t.meta.id == tab_id) else {
            return;
        };

        let removed = self.tabs.remove(pos);
        if !Self::is_internal_url(&removed.meta.url) {
            self.closed_tabs.push(ClosedTabRecord {
                url: removed.meta.url,
                workspace_id: removed.meta.workspace_id.clone(),
                incognito: removed.meta.incognito,
            });
            if self.closed_tabs.len() > 20 {
                self.closed_tabs.remove(0);
            }
        }

        if self.split_tab_id == Some(tab_id) {
            self.split_tab_id = None;
        }

        let ws_id = removed.meta.workspace_id;
        let ws_tabs: Vec<u64> = self
            .tabs
            .iter()
            .filter(|t| t.meta.workspace_id == ws_id)
            .map(|t| t.meta.id)
            .collect();

        if ws_tabs.is_empty() {
            self.new_tab(window, Some("velo://newtab".to_string()), Some(ws_id), false);
            return;
        }

        if self.active_tab_id == tab_id {
            let next_id = *ws_tabs.last().unwrap();
            self.activate_tab(window, next_id);
        } else {
            self.sync_webview_visibility_and_bounds();
        }
    }

    fn close_other_tabs(&mut self, window: &Window, keep_id: u64) {
        let Some(ws_id) = self
            .tabs
            .iter()
            .find(|t| t.meta.id == keep_id)
            .map(|t| t.meta.workspace_id.clone())
        else {
            return;
        };

        let to_close: Vec<u64> = self
            .tabs
            .iter()
            .filter(|t| t.meta.workspace_id == ws_id && t.meta.id != keep_id && !t.meta.pinned)
            .map(|t| t.meta.id)
            .collect();

        for id in to_close {
            self.close_tab(window, id);
        }
        self.activate_tab(window, keep_id);
    }

    fn close_tabs_right(&mut self, window: &Window, anchor_id: u64) {
        let Some(anchor_pos) = self.tabs.iter().position(|t| t.meta.id == anchor_id) else {
            return;
        };
        let ws_id = self.tabs[anchor_pos].meta.workspace_id.clone();
        let to_close: Vec<u64> = self.tabs[anchor_pos + 1..]
            .iter()
            .filter(|t| t.meta.workspace_id == ws_id && !t.meta.pinned)
            .map(|t| t.meta.id)
            .collect();
        for id in to_close {
            self.close_tab(window, id);
        }
    }

    fn move_tab(&mut self, from_id: u64, to_id: u64) {
        if from_id == to_id {
            return;
        }
        let Some(from_idx) = self.tabs.iter().position(|t| t.meta.id == from_id) else {
            return;
        };
        let tab = self.tabs.remove(from_idx);
        let to_idx = self
            .tabs
            .iter()
            .position(|t| t.meta.id == to_id)
            .unwrap_or(self.tabs.len());
        self.tabs.insert(to_idx, tab);
    }

    fn switch_tab_offset(&mut self, window: &Window, delta: i32) {
        let ws_ids: Vec<u64> = self
            .tabs
            .iter()
            .filter(|t| t.meta.workspace_id == self.active_workspace_id)
            .map(|t| t.meta.id)
            .collect();
        if ws_ids.len() <= 1 {
            return;
        }
        let cur = ws_ids
            .iter()
            .position(|&id| id == self.active_tab_id)
            .unwrap_or(0) as i32;
        let len = ws_ids.len() as i32;
        let next = ((cur + delta) % len + len) % len;
        self.activate_tab(window, ws_ids[next as usize]);
    }

    fn activate_tab_index(&mut self, window: &Window, index: usize) {
        let ws_ids: Vec<u64> = self
            .tabs
            .iter()
            .filter(|t| t.meta.workspace_id == self.active_workspace_id)
            .map(|t| t.meta.id)
            .collect();
        if ws_ids.is_empty() {
            return;
        }
        // Chrome rule: Ctrl+9 always jumps to the last tab
        let target = if index >= 9 {
            *ws_ids.last().unwrap()
        } else {
            ws_ids.get(index.saturating_sub(1)).copied().unwrap_or(*ws_ids.last().unwrap())
        };
        self.activate_tab(window, target);
    }

    fn zoom_active(&mut self, delta: f64, reset: bool) -> Option<i32> {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == self.active_tab_id) {
            let next = if reset {
                1.0
            } else {
                (tab.meta.zoom + delta).clamp(0.5, 2.5)
            };
            tab.meta.zoom = (next * 100.0).round() / 100.0;
            let pct = (tab.meta.zoom * 100.0).round() as i32;
            if let Some(wv) = &tab.webview {
                let _ = wv.zoom(tab.meta.zoom);
                let _ = wv.evaluate_script(&format!(
                    "window.__veloShowZoomHud && window.__veloShowZoomHud({pct});"
                ));
            }
            return Some(pct);
        }
        None
    }

    fn toggle_bookmark_active(&mut self) {
        if let Some(tab) = self.tabs.iter().find(|t| t.meta.id == self.active_tab_id) {
            if !Self::is_internal_url(&tab.meta.url) {
                let url = tab.meta.url.clone();
                let title = tab.meta.title.clone();
                let host = tab.meta.host.clone();
                if let Some(pos) = self.persisted.bookmarks.iter().position(|b| b.url == url) {
                    self.persisted.bookmarks.remove(pos);
                } else {
                    self.persisted.bookmarks.push(Bookmark {
                        id: format!("bm-{}", now_unix_secs()),
                        title,
                        url,
                        host,
                    });
                }
                save_persisted_data(&self.persisted);
            }
        }
    }

    fn reopen_closed_tab(&mut self, window: &Window) {
        if let Some(rec) = self.closed_tabs.pop() {
            self.new_tab(
                window,
                Some(rec.url),
                Some(rec.workspace_id),
                rec.incognito,
            );
        }
    }

    fn toggle_split_view(&mut self, window: &Window, requested_tab_id: Option<u64>) {
        if let Some(req_id) = requested_tab_id {
            if req_id == self.active_tab_id {
                return;
            }
            if self.tabs.iter().any(|t| t.meta.id == req_id) {
                self.split_tab_id = Some(req_id);
                self.ensure_tab_awake(window, req_id);
                self.sync_webview_visibility_and_bounds();
                return;
            }
        }

        if self.split_tab_id.is_some() {
            self.split_tab_id = None;
            self.sync_webview_visibility_and_bounds();
            return;
        }

        let candidate = self
            .tabs
            .iter()
            .find(|t| {
                t.meta.workspace_id == self.active_workspace_id && t.meta.id != self.active_tab_id
            })
            .map(|t| t.meta.id);

        let second_id = if let Some(cid) = candidate {
            cid
        } else {
            let prev = self.active_tab_id;
            let created =
                self.new_tab(window, Some("https://www.google.com".to_string()), None, false);
            self.active_tab_id = prev;
            created
        };

        self.split_tab_id = Some(second_id);
        self.ensure_tab_awake(window, second_id);
        self.sync_webview_visibility_and_bounds();
    }

    fn open_utility_page(&mut self, window: &Window, url: &str) {
        // Chrome/Brave behavior: reuse existing utility tab in this workspace, or open a new tab so current web tab is never lost
        if let Some(existing_id) = self
            .tabs
            .iter()
            .find(|t| t.meta.workspace_id == self.active_workspace_id && t.meta.url == url)
            .map(|t| t.meta.id)
        {
            self.activate_tab(window, existing_id);
            return;
        }
        // If current active tab is already an empty New Tab, reuse it instead of cluttering tab bar
        if let Some(active) = self.tabs.iter().find(|t| t.meta.id == self.active_tab_id) {
            if active.meta.url == "velo://newtab" && active.webview.is_none() {
                self.navigate_active(window, url);
                return;
            }
        }
        self.new_tab(window, Some(url.to_string()), None, false);
    }

    fn navigate_active(&mut self, window: &Window, raw_input: &str) {
        let mut resolved = blocker::resolve_omnibox_input(
            raw_input,
            &self.persisted.settings.search_engine,
            self.persisted.settings.https_upgrade,
        );
        if self.persisted.settings.strip_tracking_params && !Self::is_internal_url(&resolved) {
            resolved = strip_tracking_params(&resolved);
        }
        let active_id = self.active_tab_id;
        let is_internal = Self::is_internal_url(&resolved);
        let host = Self::host_of(&resolved);

        if is_internal {
            if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == active_id) {
                if tab.meta.url != resolved {
                    tab.back_stack
                        .push((tab.meta.url.clone(), tab.meta.title.clone()));
                    if tab.back_stack.len() > 25 {
                        tab.back_stack.remove(0);
                    }
                    tab.forward_stack.clear();
                }
                tab.meta.url = resolved.clone();
                tab.meta.host.clear();
                tab.meta.title = Self::title_for_internal(&resolved);
                tab.meta.loading = false;
                tab.meta.sleeping = false;
                tab.meta.blocked_on_tab = 0;
                if let Ok(mut h) = tab.page_host_shared.write() {
                    h.clear();
                }
                // Keep existing WebView suspended in background so clicking Back restores exact playback/scroll!
                if let Some(wv) = &tab.webview {
                    let _ = wv.set_visible(false);
                    if !tab.suspended {
                        suspend_webview(wv);
                        tab.suspended = true;
                    }
                }
            }
            self.sync_webview_visibility_and_bounds();
            return;
        }

        self.queue_favicon_fetch(&host);

        let mut create_info: Option<(bool, Arc<RwLock<String>>)> = None;
        let mut is_incognito = false;

        if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == active_id) {
            if Self::is_internal_url(&tab.meta.url) && tab.meta.url != resolved {
                tab.back_stack
                    .push((tab.meta.url.clone(), tab.meta.title.clone()));
                tab.forward_stack.clear();
            }
            tab.meta.url = resolved.clone();
            tab.meta.host = host.clone();
            tab.meta.title = if host.is_empty() {
                "Đang tải".to_string()
            } else {
                host.clone()
            };
            tab.meta.loading = true;
            tab.meta.sleeping = false;
            tab.meta.blocked_on_tab = 0;
            tab.has_committed_content = false;
            tab.last_active = Instant::now();
            is_incognito = tab.meta.incognito;

            if let Ok(mut h) = tab.page_host_shared.write() {
                *h = host.clone();
            }

            if let Some(wv) = &tab.webview {
                if tab.suspended {
                    resume_webview(wv);
                    tab.suspended = false;
                }
                let _ = wv.load_url(&resolved);
            } else {
                create_info = Some((tab.meta.incognito, tab.page_host_shared.clone()));
            }
        }

        if let Some((incognito, page_host_shared)) = create_info {
            if let Some(wv) =
                self.create_tab_webview(window, active_id, &resolved, incognito, page_host_shared)
            {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == active_id) {
                    tab.webview = Some(wv);
                    tab.suspended = false;
                }
            }
        }

        if !is_incognito {
            self.record_history(&resolved, &host);
        }
        self.sync_webview_visibility_and_bounds();
    }

    fn go_back_active(&mut self, window: &Window) -> bool {
        let active_id = self.active_tab_id;
        let Some(idx) = self.tabs.iter().position(|t| t.meta.id == active_id) else {
            return false;
        };

        let cur_is_internal = Self::is_internal_url(&self.tabs[idx].meta.url);

        if cur_is_internal {
            if let Some((prev_url, prev_title)) = self.tabs[idx].back_stack.pop() {
                let cur_url = self.tabs[idx].meta.url.clone();
                let cur_title = self.tabs[idx].meta.title.clone();
                self.tabs[idx].forward_stack.push((cur_url, cur_title));

                if Self::is_internal_url(&prev_url) {
                    self.tabs[idx].meta.url = prev_url.clone();
                    self.tabs[idx].meta.title = Self::title_for_internal(&prev_url);
                    self.tabs[idx].meta.host.clear();
                } else {
                    let host = Self::host_of(&prev_url);
                    self.tabs[idx].meta.url = prev_url.clone();
                    self.tabs[idx].meta.host = host.clone();
                    self.tabs[idx].meta.title = prev_title;
                    if let Ok(mut h) = self.tabs[idx].page_host_shared.write() {
                        *h = host;
                    }
                    if self.tabs[idx].webview.is_none() {
                        self.ensure_tab_awake(window, active_id);
                    }
                }
                self.sync_webview_visibility_and_bounds();
                return true;
            }
            return false;
        }

        // On an external web page: run WebView history back
        if let Some(wv) = &self.tabs[idx].webview {
            let _ = wv.evaluate_script("window.history.back();");
        }
        false
    }

    fn go_forward_active(&mut self, window: &Window) -> bool {
        let active_id = self.active_tab_id;
        let Some(idx) = self.tabs.iter().position(|t| t.meta.id == active_id) else {
            return false;
        };

        if let Some((next_url, next_title)) = self.tabs[idx].forward_stack.pop() {
            let cur_url = self.tabs[idx].meta.url.clone();
            let cur_title = self.tabs[idx].meta.title.clone();
            self.tabs[idx].back_stack.push((cur_url, cur_title));

            if Self::is_internal_url(&next_url) {
                self.tabs[idx].meta.url = next_url.clone();
                self.tabs[idx].meta.title = Self::title_for_internal(&next_url);
                self.tabs[idx].meta.host.clear();
            } else {
                let host = Self::host_of(&next_url);
                self.tabs[idx].meta.url = next_url.clone();
                self.tabs[idx].meta.host = host.clone();
                self.tabs[idx].meta.title = next_title;
                if let Ok(mut h) = self.tabs[idx].page_host_shared.write() {
                    *h = host;
                }
                if self.tabs[idx].webview.is_none() {
                    self.ensure_tab_awake(window, active_id);
                }
            }
            self.sync_webview_visibility_and_bounds();
            return true;
        }

        if let Some(wv) = &self.tabs[idx].webview {
            let _ = wv.evaluate_script("window.history.forward();");
        }
        false
    }

    fn record_history(&mut self, url: &str, title: &str) {
        if Self::is_internal_url(url) || url == "about:blank" {
            return;
        }
        let host = Self::host_of(url);
        let now = now_unix_secs();

        if let Some(first) = self.persisted.history.first_mut() {
            if first.url == url {
                if !title.is_empty() {
                    first.title = title.to_string();
                }
                first.timestamp = now;
                return;
            }
        }

        self.persisted.history.insert(
            0,
            HistoryEntry {
                title: if title.is_empty() {
                    host.clone()
                } else {
                    title.to_string()
                },
                url: url.to_string(),
                host,
                timestamp: now,
            },
        );
        if self.persisted.history.len() > 200 {
            self.persisted.history.truncate(200);
        }
        save_persisted_data(&self.persisted);
    }

    fn sleep_tab(&mut self, tab_id: u64) {
        if tab_id == self.active_tab_id || self.split_tab_id == Some(tab_id) {
            return;
        }
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == tab_id) {
            if tab.webview.is_some() && !Self::is_internal_url(&tab.meta.url) {
                tab.webview = None;
                tab.suspended = false;
                tab.meta.sleeping = true;
                tab.meta.loading = false;
            }
        }
    }

    fn sleep_background_tabs(&mut self) -> usize {
        let active_id = self.active_tab_id;
        let split_id = self.split_tab_id;
        let mut count = 0;
        for tab in &mut self.tabs {
            if tab.meta.id != active_id
                && split_id != Some(tab.meta.id)
                && !tab.meta.pinned
                && tab.webview.is_some()
                && !Self::is_internal_url(&tab.meta.url)
            {
                tab.webview = None;
                tab.suspended = false;
                tab.meta.sleeping = true;
                tab.meta.loading = false;
                count += 1;
            }
        }
        trim_browser_memory(self.webview2_root_pid);
        count
    }

    fn auto_sleep_idle_tabs(&mut self) -> bool {
        let mut mins = self.persisted.settings.auto_sleep_minutes;
        if self.persisted.settings.low_pc_mode && (mins == 0 || mins > 2) {
            mins = 2;
        }
        if mins == 0 {
            return false;
        }
        let threshold = Duration::from_secs(mins * 60);
        let active_id = self.active_tab_id;
        let split_id = self.split_tab_id;
        let now = Instant::now();
        let mut changed = false;

        for tab in &mut self.tabs {
            if tab.meta.id != active_id
                && split_id != Some(tab.meta.id)
                && !tab.meta.pinned
                && tab.webview.is_some()
                && !Self::is_internal_url(&tab.meta.url)
                && now.duration_since(tab.last_active) >= threshold
            {
                tab.webview = None;
                tab.suspended = false;
                tab.meta.sleeping = true;
                tab.meta.loading = false;
                changed = true;
            }
        }
        if changed {
            trim_browser_memory(self.webview2_root_pid);
        }
        changed
    }

    fn switch_workspace(&mut self, window: &Window, workspace_id: &str) {
        if !self
            .persisted
            .workspaces
            .iter()
            .any(|w| w.id == workspace_id)
        {
            return;
        }
        self.active_workspace_id = workspace_id.to_string();
        self.split_tab_id = None;

        if self.persisted.settings.low_pc_mode {
            for tab in &mut self.tabs {
                if tab.meta.workspace_id != workspace_id
                    && !tab.meta.pinned
                    && tab.webview.is_some()
                {
                    tab.webview = None;
                    tab.suspended = false;
                    tab.meta.sleeping = true;
                    tab.meta.loading = false;
                }
            }
        }

        if let Some(&last_id) = self.workspace_last_tab.get(workspace_id) {
            if self
                .tabs
                .iter()
                .any(|t| t.meta.id == last_id && t.meta.workspace_id == workspace_id)
            {
                self.activate_tab(window, last_id);
                return;
            }
        }

        if let Some(first_id) = self
            .tabs
            .iter()
            .find(|t| t.meta.workspace_id == workspace_id)
            .map(|t| t.meta.id)
        {
            self.activate_tab(window, first_id);
        } else {
            self.new_tab(
                window,
                Some("velo://newtab".to_string()),
                Some(workspace_id.to_string()),
                false,
            );
        }
    }

    fn translate_cfg_json(&self) -> serde_json::Value {
        serde_json::json!({
            "source": self.persisted.settings.translate_source_lang,
            "target": self.persisted.settings.translate_target_lang,
            "always": self.persisted.settings.translate_always,
            "dark": is_dark_theme(&self.persisted.settings.theme),
        })
    }

    fn sync_translate_config_to_tabs(&self) {
        let cfg = self.translate_cfg_json();
        let script = format!(
            "window.__veloSyncTranslateConfig && window.__veloSyncTranslateConfig({cfg});"
        );
        for tab in &self.tabs {
            if let Some(wv) = &tab.webview {
                let _ = wv.evaluate_script(&script);
            }
        }
    }

    fn toggle_page_translate(&self, shell: &WebView) {
        if let Some(tab) = self.tabs.iter().find(|t| t.meta.id == self.active_tab_id) {
            if !Self::is_internal_url(&tab.meta.url) {
                if let Some(wv) = &tab.webview {
                    let cfg = self.translate_cfg_json();
                    let script = format!(
                        "window.__veloToggleTranslateBubble && window.__veloToggleTranslateBubble({cfg});"
                    );
                    let _ = wv.evaluate_script(&script);
                    return;
                }
            }
        }
        let _ = shell.focus();
        let _ = shell.evaluate_script("window.__veloOpenTranslate && window.__veloOpenTranslate();");
    }

    fn build_snapshot(&self, window: &Window) -> UiSnapshot {
        let live_webview_count = self.tabs.iter().filter(|t| t.webview.is_some()).count();
        let sleeping_tab_count = self.tabs.iter().filter(|t| t.meta.sleeping).count();
        let (favicon_cache_count, favicon_cache_kb) = self.favicon_store.cache_summary();

        UiSnapshot {
            tabs: self.tabs.iter().map(|t| t.meta.clone()).collect(),
            active_tab_id: self.active_tab_id,
            split_tab_id: self.split_tab_id,
            active_workspace_id: self.active_workspace_id.clone(),
            workspaces: self.persisted.workspaces.clone(),
            bookmarks: self.persisted.bookmarks.clone(),
            speed_dial: self.persisted.speed_dial.clone(),
            history: self.persisted.history.clone(),
            downloads: self.persisted.downloads.clone(),
            settings: self.persisted.settings.clone(),
            memory: get_memory_stats(self.webview2_root_pid),
            blocked_count: self.blocked_count.load(Ordering::Relaxed),
            ubol_rule_count: self.ubol_rule_count,
            ubol_loaded_lists: self.ubol_loaded_lists.clone(),
            live_webview_count,
            sleeping_tab_count,
            closed_tab_count: self.closed_tabs.len(),
            favicon_cache_count,
            favicon_cache_kb,
            is_maximized: window.is_maximized(),
            is_fullscreen: window.fullscreen().is_some(),
        }
    }

    fn push_state(&self, shell: &WebView, window: &Window) {
        let snapshot = self.build_snapshot(window);
        if let Ok(json) = serde_json::to_string(&snapshot) {
            let safe_json = json
                .replace('\u{2028}', "\\u2028")
                .replace('\u{2029}', "\\u2029");
            let script =
                format!("window.__veloReceiveState && window.__veloReceiveState({safe_json});");
            let _ = shell.evaluate_script(&script);
        }
    }

    fn push_stats_only(&self, shell: &WebView) {
        let active_blocked = self
            .tabs
            .iter()
            .find(|t| t.meta.id == self.active_tab_id)
            .map(|t| t.meta.blocked_on_tab)
            .unwrap_or(0);
        let stats = serde_json::json!({
            "memory": get_memory_stats(self.webview2_root_pid),
            "blocked_count": self.blocked_count.load(Ordering::Relaxed),
            "active_tab_blocked": active_blocked,
            "live_webview_count": self.tabs.iter().filter(|t| t.webview.is_some()).count(),
            "sleeping_tab_count": self.tabs.iter().filter(|t| t.meta.sleeping).count(),
        });
        let script = format!("window.__veloReceiveStats && window.__veloReceiveStats({stats});");
        let _ = shell.evaluate_script(&script);
    }
}

fn parse_resize_direction(dir: &str) -> Option<ResizeDirection> {
    match dir {
        "n" => Some(ResizeDirection::North),
        "s" => Some(ResizeDirection::South),
        "e" => Some(ResizeDirection::East),
        "w" => Some(ResizeDirection::West),
        "ne" => Some(ResizeDirection::NorthEast),
        "nw" => Some(ResizeDirection::NorthWest),
        "se" => Some(ResizeDirection::SouthEast),
        "sw" => Some(ResizeDirection::SouthWest),
        _ => None,
    }
}

fn extract_query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        if parts.next() == Some(key) {
            return parts.next();
        }
    }
    None
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn generate_tab_nonce(tab_id: u64) -> String {
    static NONCE_SEQ: AtomicU64 = AtomicU64::new(1);
    let seq = NONCE_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut x = nanos ^ (tab_id.wrapping_mul(0x9E37_79B9_7F4A_7C15)) ^ (seq.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    format!("{x:016x}")
}

fn main() {
    let data_dir = app_data_dir();
    let favicon_store = FaviconStore::new(data_dir);
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut app = BrowserApp::new(proxy.clone(), favicon_store.clone());

    let window = WindowBuilder::new()
        .with_title("Velo Browser")
        .with_inner_size(LogicalSize::new(1320.0, 840.0))
        .with_min_inner_size(LogicalSize::new(760.0, 520.0))
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .build(&event_loop)
        .expect("Failed to create browser window");

    apply_windows_rounded_corners(
        window.hwnd(),
        is_dark_theme(&app.persisted.settings.theme),
    );

    let initial_logical = window.inner_size().to_logical::<f64>(window.scale_factor());
    let shell_bounds = Rect {
        position: WryLogicalPosition::new(0.0, 0.0).into(),
        size: WryLogicalSize::new(initial_logical.width, initial_logical.height).into(),
    };

    let ipc_proxy = proxy.clone();
    let fav_proxy = proxy.clone();
    let fav_store_proto = favicon_store.clone();
    let shell_bg = app.theme_bg_rgba();
    let shell_theme = app.wry_theme();

    let shell_webview = WebViewBuilder::new_with_web_context(&mut app.web_context)
        .with_custom_protocol("veloui".into(), move |_webview_id, request| {
            let path = request.uri().path();
            if path == "/favicon" {
                let host = request
                    .uri()
                    .query()
                    .and_then(|q| extract_query_param(q, "host"))
                    .unwrap_or("");
                if let Some(png) = fav_store_proto.get_cached(host) {
                    return Response::builder()
                        .header(CONTENT_TYPE, "image/png")
                        .header(CACHE_CONTROL, "public, max-age=604800")
                        .body(Cow::Owned(png))
                        .unwrap();
                } else {
                    let p = fav_proxy.clone();
                    fav_store_proto.ensure_fetched(host, move |h| {
                        let _ = p.send_event(UserEvent::FaviconReady(h));
                    });
                    return Response::builder()
                        .header(CONTENT_TYPE, "image/png")
                        .header(CACHE_CONTROL, "no-store")
                        .body(Cow::Borrowed(TRANSPARENT_1X1_PNG))
                        .unwrap();
                }
            }

            let (body, mime): (&'static [u8], &'static str) = match path {
                "/style.css" => (STYLE_CSS, "text/css; charset=utf-8"),
                "/app.js" => (APP_JS, "application/javascript; charset=utf-8"),
                _ => (INDEX_HTML, "text/html; charset=utf-8"),
            };
            Response::builder()
                .header(CONTENT_TYPE, mime)
                .body(Cow::Borrowed(body))
                .unwrap()
        })
        .with_url("http://veloui.localhost/")
        .with_bounds(shell_bounds)
        .with_background_color(shell_bg)
        .with_additional_browser_args(SHARED_BROWSER_ARGS)
        .with_theme(shell_theme)
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(UserEvent::IpcMessage(req.body().to_string()));
        })
        .build_as_child(&window)
        .expect("Failed to initialize Velo UI shell");

    // Sync shared WebView2 profile color scheme before any content tab navigates
    set_webview_profile_color_scheme(&shell_webview, is_dark_theme(&app.persisted.settings.theme));

    // Put Shell WebView in LOW memory target; keep EcoQoS on Rust shell ONLY (never throttle active video GPU!)
    set_webview_low_memory(&shell_webview, true);
    app.webview2_root_pid = get_webview_browser_pid(&shell_webview);
    apply_tree_efficiency_mode(app.webview2_root_pid, false);

    // Ultra-light 30s background check for auto-sleep (zero polling CPU)
    let tick_proxy = proxy.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(5));
        let _ = tick_proxy.send_event(UserEvent::PeriodicTrim);

        loop {
            std::thread::sleep(Duration::from_secs(30));
            if tick_proxy.send_event(UserEvent::TickStats).is_err() {
                break;
            }
        }
    });

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    save_persisted_data(&app.persisted);
                    *control_flow = ControlFlow::Exit;
                }
                WindowEvent::Resized(new_size) => {
                    if new_size.width == 0 || new_size.height == 0 {
                        // Window minimized -> enable EcoQoS + trim working set
                        apply_tree_efficiency_mode(app.webview2_root_pid, true);
                        trim_browser_memory(app.webview2_root_pid);
                    } else {
                        // Window restored -> unthrottle active GPU/video engine
                        apply_tree_efficiency_mode(app.webview2_root_pid, false);
                        let logical = new_size.to_logical::<f64>(window.scale_factor());
                        let _ = shell_webview.set_bounds(Rect {
                            position: WryLogicalPosition::new(0.0, 0.0).into(),
                            size: WryLogicalSize::new(logical.width, logical.height).into(),
                        });
                        app.push_state(&shell_webview, &window);
                    }
                }
                _ => {}
            },
            Event::UserEvent(user_event) => match user_event {
                UserEvent::TickStats => {
                    let slept = app.auto_sleep_idle_tabs();
                    if slept {
                        app.push_state(&shell_webview, &window);
                    } else if app
                        .tabs
                        .iter()
                        .any(|t| t.meta.id == app.active_tab_id && t.meta.url == "velo://performance")
                    {
                        app.push_stats_only(&shell_webview);
                    }
                }
                UserEvent::PeriodicTrim => {
                    // Only run initial idle trim if no active video/web tab is currently open
                    let has_live_web = app.tabs.iter().any(|t| t.webview.is_some());
                    if app.persisted.settings.auto_trim_ram && !has_live_web {
                        trim_browser_memory(app.webview2_root_pid);
                    }
                }
                UserEvent::FaviconReady(host) => {
                    if let Ok(host_json) = serde_json::to_string(&host) {
                        let script = format!(
                            "window.__veloFaviconReady && window.__veloFaviconReady({host_json});"
                        );
                        let _ = shell_webview.evaluate_script(&script);
                    }
                }
                UserEvent::DownloadEvent(tab_id, ev) => match ev {
                    DownloadHookEvent::Started {
                        id,
                        path,
                        url,
                        total_bytes,
                    } => {
                        let filename = Path::new(&path)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Tệp tải xuống")
                            .to_string();
                        app.persisted.downloads.insert(
                            0,
                            DownloadEntry {
                                id: id.clone(),
                                filename: filename.clone(),
                                path: path.clone(),
                                url: url.clone(),
                                total_bytes,
                                received_bytes: 0,
                                state: "in_progress".to_string(),
                                timestamp: now_unix_secs(),
                            },
                        );
                        if app.persisted.downloads.len() > 80 {
                            app.persisted.downloads.truncate(80);
                        }
                        save_persisted_data(&app.persisted);

                        let auto_closed =
                            app.try_auto_close_download_tab(&window, tab_id, &id, &url);
                        app.push_state(&shell_webview, &window);

                        let payload = serde_json::json!({
                            "event": "started",
                            "id": id,
                            "filename": filename,
                            "path": path,
                            "total_bytes": total_bytes,
                            "received_bytes": 0,
                            "state": "in_progress",
                            "auto_closed": auto_closed,
                        });
                        let script = format!(
                            "window.__veloDownloadNotify && window.__veloDownloadNotify({payload});"
                        );
                        let _ = shell_webview.evaluate_script(&script);
                    }
                    DownloadHookEvent::Progress {
                        id,
                        received_bytes,
                        total_bytes,
                    } => {
                        let mut filename = String::new();
                        let mut path = String::new();
                        if let Some(d) = app.persisted.downloads.iter_mut().find(|d| d.id == id) {
                            d.received_bytes = received_bytes;
                            if total_bytes > 0 {
                                d.total_bytes = total_bytes;
                            }
                            filename = d.filename.clone();
                            path = d.path.clone();
                        }
                        let payload = serde_json::json!({
                            "event": "progress",
                            "id": id,
                            "filename": filename,
                            "path": path,
                            "received_bytes": received_bytes,
                            "total_bytes": total_bytes,
                            "state": "in_progress",
                        });
                        let script = format!(
                            "window.__veloDownloadNotify && window.__veloDownloadNotify({payload});"
                        );
                        let _ = shell_webview.evaluate_script(&script);
                    }
                    DownloadHookEvent::Finished {
                        id,
                        state,
                        received_bytes,
                        total_bytes,
                    } => {
                        // Release any parked WebView from an auto-closed download tab immediately
                        app.finishing_download_webviews.remove(&id);

                        let mut filename = String::new();
                        let mut path = String::new();
                        if let Some(d) = app.persisted.downloads.iter_mut().find(|d| d.id == id) {
                            d.state = state.clone();
                            d.received_bytes = received_bytes;
                            if total_bytes > 0 {
                                d.total_bytes = total_bytes;
                            } else if received_bytes > 0 {
                                d.total_bytes = received_bytes;
                            }
                            filename = d.filename.clone();
                            path = d.path.clone();
                        }
                        save_persisted_data(&app.persisted);
                        app.push_state(&shell_webview, &window);

                        let payload = serde_json::json!({
                            "event": "finished",
                            "id": id,
                            "filename": filename,
                            "path": path,
                            "received_bytes": received_bytes,
                            "total_bytes": total_bytes,
                            "state": state,
                        });
                        let script = format!(
                            "window.__veloDownloadNotify && window.__veloDownloadNotify({payload});"
                        );
                        let _ = shell_webview.evaluate_script(&script);
                    }
                },
                UserEvent::TranslateResult(original, translated) => {
                    let payload = serde_json::json!({
                        "original": original,
                        "translated": translated,
                    });
                    let script = format!(
                        "window.__veloTranslateResult && window.__veloTranslateResult({payload});"
                    );
                    let _ = shell_webview.evaluate_script(&script);
                }
                UserEvent::TranslateBatchRequest {
                    tab_id,
                    req_id,
                    from_lang,
                    to_lang,
                    texts,
                } => {
                    let p = app.proxy.clone();
                    std::thread::spawn(move || {
                        let (results, ok) = translate_batch(&texts, &from_lang, &to_lang);
                        let _ = p.send_event(UserEvent::TranslateBatchDone {
                            tab_id,
                            req_id,
                            results,
                            ok,
                        });
                    });
                }
                UserEvent::TranslateBatchDone {
                    tab_id,
                    req_id,
                    results,
                    ok,
                } => {
                    if let Some(tab) = app.tabs.iter().find(|t| t.meta.id == tab_id) {
                        if let Some(wv) = &tab.webview {
                            if let Ok(json) = serde_json::to_string(&results) {
                                let safe_json = json
                                    .replace('\u{2028}', "\\u2028")
                                    .replace('\u{2029}', "\\u2029");
                                let ok_js = if ok { "true" } else { "false" };
                                let script = format!(
                                    "window.__veloApplyTranslateBatch && window.__veloApplyTranslateBatch({req_id}, {safe_json}, {ok_js});"
                                );
                                let _ = wv.evaluate_script(&script);
                            }
                        }
                    }
                }
                UserEvent::TranslatePrefsUpdated {
                    source_lang,
                    target_lang,
                    always,
                } => {
                    app.persisted.settings.translate_source_lang = source_lang;
                    app.persisted.settings.translate_target_lang = target_lang;
                    app.persisted.settings.translate_always = always;
                    save_persisted_data(&app.persisted);
                    app.sync_translate_config_to_tabs();
                    app.push_state(&shell_webview, &window);
                }
                UserEvent::UbolReady(count, lists) => {
                    app.ubol_rule_count = count;
                    app.ubol_loaded_lists = lists;
                    app.push_state(&shell_webview, &window);
                }
                UserEvent::BlockedRequest(tab_id) => {
                    app.blocked_count.fetch_add(1, Ordering::Relaxed);
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.meta.id == tab_id) {
                        tab.meta.blocked_on_tab += 1;
                    }
                }
                UserEvent::TabTitleChanged(tab_id, title) => {
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.meta.id == tab_id) {
                        if !title.trim().is_empty() {
                            tab.meta.title = title;
                            app.push_state(&shell_webview, &window);
                        }
                    }
                }
                UserEvent::TabUrlChanged(tab_id, url) => {
                    let mut should_record: Option<(String, String, bool)> = None;
                    let mut new_host: Option<String> = None;
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.meta.id == tab_id) {
                        if tab.meta.url != url && !url.starts_with("about:") {
                            let host = BrowserApp::host_of(&url);
                            tab.meta.url = url.clone();
                            tab.meta.host = host.clone();
                            if let Ok(mut h) = tab.page_host_shared.write() {
                                *h = host.clone();
                            }
                            new_host = Some(host);
                            should_record = Some((url, tab.meta.title.clone(), tab.meta.incognito));
                        }
                    }
                    if let Some(h) = new_host {
                        app.queue_favicon_fetch(&h);
                    }
                    if let Some((u, t, incog)) = should_record {
                        if !incog {
                            app.record_history(&u, &t);
                        }
                        app.push_state(&shell_webview, &window);
                    }
                }
                UserEvent::TabLoadingChanged(tab_id, loading) => {
                    let dark = is_dark_theme(&app.persisted.settings.theme);
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.meta.id == tab_id) {
                        if let Some(wv) = &tab.webview {
                            if loading {
                                // Re-enforce CDP color scheme & Auto Dark across cross-origin navigations
                                apply_content_webview_theme(wv, dark);
                            } else {
                                let _ = wv.evaluate_script(if dark {
                                    "window.__veloSetPageTheme && window.__veloSetPageTheme(true);"
                                } else {
                                    "window.__veloSetPageTheme && window.__veloSetPageTheme(false);"
                                });
                            }
                        }
                        if !loading
                            && !BrowserApp::is_internal_url(&tab.meta.url)
                            && tab.meta.url != "about:blank"
                            && !tab.meta.url.is_empty()
                        {
                            tab.has_committed_content = true;
                        }
                        if tab.meta.loading != loading {
                            tab.meta.loading = loading;
                            app.push_state(&shell_webview, &window);
                        }
                    }
                }
                UserEvent::OpenNewTabUrl(url) => {
                    let open_in_bg = app
                        .expect_bg_tab_until
                        .take()
                        .map(|until| Instant::now() <= until)
                        .unwrap_or(false);
                    app.new_tab_with_options(&window, Some(url), None, false, !open_in_bg, true);
                    app.push_state(&shell_webview, &window);
                }
                UserEvent::ContentKeyAction(action) => match action.as_str() {
                    "expect_bg_tab" => {
                        app.expect_bg_tab_until =
                            Some(Instant::now() + Duration::from_millis(750));
                    }
                    "zoom_in" => {
                        let pct = app.zoom_active(0.1, false);
                        app.push_state(&shell_webview, &window);
                        if let Some(p) = pct {
                            let _ = shell_webview.evaluate_script(&format!(
                                "window.__veloZoomNotify && window.__veloZoomNotify({p});"
                            ));
                        }
                    }
                    "zoom_out" => {
                        let pct = app.zoom_active(-0.1, false);
                        app.push_state(&shell_webview, &window);
                        if let Some(p) = pct {
                            let _ = shell_webview.evaluate_script(&format!(
                                "window.__veloZoomNotify && window.__veloZoomNotify({p});"
                            ));
                        }
                    }
                    "zoom_reset" => {
                        let pct = app.zoom_active(0.0, true);
                        app.push_state(&shell_webview, &window);
                        if let Some(p) = pct {
                            let _ = shell_webview.evaluate_script(&format!(
                                "window.__veloZoomNotify && window.__veloZoomNotify({p});"
                            ));
                        }
                    }
                    "mute_tab" => {
                        let active_id = app.active_tab_id;
                        let mut muted_now = None;
                        if let Some(tab) = app.tabs.iter_mut().find(|t| t.meta.id == active_id) {
                            tab.meta.muted = !tab.meta.muted;
                            muted_now = Some(tab.meta.muted);
                            if let Some(wv) = &tab.webview {
                                set_webview_muted(wv, tab.meta.muted);
                            }
                        }
                        app.push_state(&shell_webview, &window);
                        if let Some(m) = muted_now {
                            let msg = if m { "Đã tắt tiếng tab" } else { "Đã bật tiếng tab" };
                            let _ = shell_webview.evaluate_script(&format!(
                                "window.__veloToast && window.__veloToast({:?});",
                                msg
                            ));
                        }
                    }
                    "print_page" => {
                        if let Some(tab) = app.tabs.iter().find(|t| t.meta.id == app.active_tab_id) {
                            if let Some(wv) = &tab.webview {
                                let _ = wv.print();
                            }
                        }
                    }
                    "new_tab" => {
                        app.new_tab(&window, None, None, false);
                        app.push_state(&shell_webview, &window);
                        let _ = shell_webview.focus();
                        let _ = shell_webview
                            .evaluate_script("window.__veloFocusOmnibox && window.__veloFocusOmnibox();");
                    }
                    "new_incognito" => {
                        app.new_tab(&window, None, None, true);
                        app.push_state(&shell_webview, &window);
                        let _ = shell_webview.focus();
                        let _ = shell_webview
                            .evaluate_script("window.__veloFocusOmnibox && window.__veloFocusOmnibox();");
                    }
                    "close_tab" => {
                        let id = app.active_tab_id;
                        app.close_tab(&window, id);
                        app.push_state(&shell_webview, &window);
                    }
                    "reopen_tab" => {
                        app.reopen_closed_tab(&window);
                        app.push_state(&shell_webview, &window);
                    }
                    "next_tab" => {
                        app.switch_tab_offset(&window, 1);
                        app.push_state(&shell_webview, &window);
                    }
                    "prev_tab" => {
                        app.switch_tab_offset(&window, -1);
                        app.push_state(&shell_webview, &window);
                    }
                    "focus_omnibox" => {
                        let _ = shell_webview.focus();
                        let _ = shell_webview
                            .evaluate_script("window.__veloFocusOmnibox && window.__veloFocusOmnibox();");
                    }
                    "find_in_page" => {
                        let _ = shell_webview.focus();
                        let _ = shell_webview
                            .evaluate_script("window.__veloOpenFind && window.__veloOpenFind();");
                    }
                    "quick_cmd" => {
                        let _ = shell_webview.focus();
                        let _ = shell_webview
                            .evaluate_script("window.__veloOpenQuickCmd && window.__veloOpenQuickCmd();");
                    }
                    "open_translate" => {
                        app.toggle_page_translate(&shell_webview);
                    }
                    "copy_url" => {
                        let _ = shell_webview
                            .evaluate_script("window.__veloCopyActiveUrl && window.__veloCopyActiveUrl();");
                    }
                    "toggle_bookmark" => {
                        app.toggle_bookmark_active();
                        app.push_state(&shell_webview, &window);
                    }
                    "open_history" => {
                        let _ = shell_webview.evaluate_script(
                            "window.__veloOpenUtility && window.__veloOpenUtility('velo://history');",
                        );
                    }
                    "open_downloads" => {
                        let _ = shell_webview.evaluate_script(
                            "window.__veloOpenUtility && window.__veloOpenUtility('velo://downloads');",
                        );
                    }
                    "open_bookmarks" => {
                        let _ = shell_webview.evaluate_script(
                            "window.__veloOpenUtility && window.__veloOpenUtility('velo://bookmarks');",
                        );
                    }
                    "open_clear_data" => {
                        let _ = shell_webview.evaluate_script(
                            "window.__veloOpenUtility && window.__veloOpenUtility('velo://settings', 'shortcuts');",
                        );
                    }
                    "new_window" => {
                        if let Ok(exe) = std::env::current_exe() {
                            let _ = Command::new(exe).spawn();
                        }
                    }
                    "view_source" => {
                        if let Some(tab) = app.tabs.iter().find(|t| t.meta.id == app.active_tab_id) {
                            if !BrowserApp::is_internal_url(&tab.meta.url) {
                                let src_url = format!("view-source:{}", tab.meta.url);
                                app.new_tab(&window, Some(src_url), None, tab.meta.incognito);
                                app.push_state(&shell_webview, &window);
                            }
                        }
                    }
                    "toggle_bookmarks_bar" => {
                        app.persisted.settings.show_bookmarks_bar =
                            !app.persisted.settings.show_bookmarks_bar;
                        save_persisted_data(&app.persisted);
                        app.push_state(&shell_webview, &window);
                    }
                    "reload" => {
                        if let Some(tab) = app.tabs.iter().find(|t| t.meta.id == app.active_tab_id) {
                            if let Some(wv) = &tab.webview {
                                let _ = wv.reload();
                            }
                        }
                    }
                    "hard_reload" => {
                        if let Some(tab) = app.tabs.iter().find(|t| t.meta.id == app.active_tab_id) {
                            if let Some(wv) = &tab.webview {
                                let _ = wv.evaluate_script("window.location.reload(true);");
                            }
                        }
                    }
                    "go_back" => {
                        if app.go_back_active(&window) {
                            app.push_state(&shell_webview, &window);
                        }
                    }
                    "go_forward" => {
                        if app.go_forward_active(&window) {
                            app.push_state(&shell_webview, &window);
                        }
                    }
                    "toggle_pip" => {
                        if let Some(tab) = app.tabs.iter().find(|t| t.meta.id == app.active_tab_id) {
                            if let Some(wv) = &tab.webview {
                                let _ = wv.evaluate_script(PIP_TOGGLE_SCRIPT);
                            }
                        }
                    }
                    "toggle_reader" => {
                        if let Some(tab) = app.tabs.iter().find(|t| t.meta.id == app.active_tab_id) {
                            if let Some(wv) = &tab.webview {
                                let _ = wv.evaluate_script(READER_MODE_SCRIPT);
                            }
                        }
                    }
                    "toggle_fullscreen" => {
                        let next = if window.fullscreen().is_some() {
                            None
                        } else {
                            Some(Fullscreen::Borderless(None))
                        };
                        window.set_fullscreen(next);
                        app.push_state(&shell_webview, &window);
                    }
                    "open_devtools" => {
                        if let Some(tab) = app.tabs.iter().find(|t| t.meta.id == app.active_tab_id) {
                            if let Some(wv) = &tab.webview {
                                wv.open_devtools();
                            }
                        }
                    }
                    other => {
                        if let Some(num) = other.strip_prefix("tab_idx:").and_then(|s| s.parse::<usize>().ok()) {
                            app.activate_tab_index(&window, num);
                            app.push_state(&shell_webview, &window);
                        }
                    }
                },
                UserEvent::IpcMessage(raw) => {
                    let Ok(cmd) = serde_json::from_str::<IpcCommand>(&raw) else {
                        return;
                    };

                    match cmd {
                        IpcCommand::Ready => {
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::NewTab {
                            url,
                            workspace_id,
                            incognito,
                        } => {
                            let is_blank = url.as_deref().map(|u| u.trim().is_empty() || u == "velo://newtab").unwrap_or(true);
                            app.new_tab(&window, url, workspace_id, incognito.unwrap_or(false));
                            app.push_state(&shell_webview, &window);
                            if is_blank {
                                let _ = shell_webview.focus();
                                let _ = shell_webview.evaluate_script(
                                    "window.__veloFocusOmnibox && window.__veloFocusOmnibox();",
                                );
                            }
                        }
                        IpcCommand::ActivateTab { id } => {
                            app.activate_tab(&window, id);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::CloseTab { id } => {
                            app.close_tab(&window, id);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::CloseOtherTabs { id } => {
                            app.close_other_tabs(&window, id);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::CloseTabsRight { id } => {
                            app.close_tabs_right(&window, id);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::MoveTab { from_id, to_id } => {
                            app.move_tab(from_id, to_id);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::ReloadTab { id } => {
                            if let Some(tab) = app.tabs.iter().find(|t| t.meta.id == id) {
                                if let Some(wv) = &tab.webview {
                                    let _ = wv.reload();
                                }
                            }
                        }
                        IpcCommand::SwitchTabOffset { delta } => {
                            app.switch_tab_offset(&window, delta);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::ActivateTabIndex { index } => {
                            app.activate_tab_index(&window, index);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::ReopenClosedTab => {
                            app.reopen_closed_tab(&window);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::DuplicateTab { id } => {
                            if let Some(src) = app.tabs.iter().find(|t| t.meta.id == id).cloned_meta()
                            {
                                app.new_tab(
                                    &window,
                                    Some(src.url),
                                    Some(src.workspace_id),
                                    src.incognito,
                                );
                                app.push_state(&shell_webview, &window);
                            }
                        }
                        IpcCommand::PinTab { id } => {
                            if let Some(tab) = app.tabs.iter_mut().find(|t| t.meta.id == id) {
                                tab.meta.pinned = !tab.meta.pinned;
                            }
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::MuteTab { id } => {
                            if let Some(tab) = app.tabs.iter_mut().find(|t| t.meta.id == id) {
                                tab.meta.muted = !tab.meta.muted;
                                if let Some(wv) = &tab.webview {
                                    set_webview_muted(wv, tab.meta.muted);
                                }
                            }
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::MuteOtherTabs { id } => {
                            let ws_id = app
                                .tabs
                                .iter()
                                .find(|t| t.meta.id == id)
                                .map(|t| t.meta.workspace_id.clone());
                            if let Some(ws) = ws_id {
                                for tab in &mut app.tabs {
                                    if tab.meta.workspace_id == ws && tab.meta.id != id {
                                        tab.meta.muted = true;
                                        if let Some(wv) = &tab.webview {
                                            set_webview_muted(wv, true);
                                        }
                                    }
                                }
                            }
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::SetTabGroup { id, name, color } => {
                            if let Some(tab) = app.tabs.iter_mut().find(|t| t.meta.id == id) {
                                tab.meta.group_name = name;
                                tab.meta.group_color = color;
                            }
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::SleepTab { id } => {
                            app.sleep_tab(id);
                            trim_browser_memory(app.webview2_root_pid);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::SleepBackgroundTabs => {
                            let _ = app.sleep_background_tabs();
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::ToggleSplitView { tab_id } => {
                            app.toggle_split_view(&window, tab_id);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::CloseSplitView => {
                            app.split_tab_id = None;
                            app.sync_webview_visibility_and_bounds();
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::Navigate { input } => {
                            app.navigate_active(&window, &input);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::OpenUtilityPage { url } => {
                            app.open_utility_page(&window, &url);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::GoBack => {
                            if app.go_back_active(&window) {
                                app.push_state(&shell_webview, &window);
                            }
                        }
                        IpcCommand::GoForward => {
                            if app.go_forward_active(&window) {
                                app.push_state(&shell_webview, &window);
                            }
                        }
                        IpcCommand::Reload => {
                            if let Some(tab) =
                                app.tabs.iter().find(|t| t.meta.id == app.active_tab_id)
                            {
                                if let Some(wv) = &tab.webview {
                                    let _ = wv.reload();
                                }
                            }
                        }
                        IpcCommand::HardReload => {
                            if let Some(tab) =
                                app.tabs.iter().find(|t| t.meta.id == app.active_tab_id)
                            {
                                if let Some(wv) = &tab.webview {
                                    let _ = wv.evaluate_script("window.location.reload(true);");
                                }
                            }
                        }
                        IpcCommand::NewWindow => {
                            if let Ok(exe) = std::env::current_exe() {
                                let _ = Command::new(exe).spawn();
                            }
                        }
                        IpcCommand::ViewSource => {
                            if let Some(tab) =
                                app.tabs.iter().find(|t| t.meta.id == app.active_tab_id)
                            {
                                if !BrowserApp::is_internal_url(&tab.meta.url) {
                                    let src_url = format!("view-source:{}", tab.meta.url);
                                    app.new_tab(&window, Some(src_url), None, tab.meta.incognito);
                                    app.push_state(&shell_webview, &window);
                                }
                            }
                        }
                        IpcCommand::GoHome => {
                            let home = app.persisted.settings.homepage.clone();
                            app.navigate_active(&window, &home);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::ToggleFullscreen => {
                            let next = if window.fullscreen().is_some() {
                                None
                            } else {
                                Some(Fullscreen::Borderless(None))
                            };
                            window.set_fullscreen(next);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::Zoom { delta, reset } => {
                            let pct = app.zoom_active(delta, reset.unwrap_or(false));
                            app.push_state(&shell_webview, &window);
                            if let Some(p) = pct {
                                let _ = shell_webview.evaluate_script(&format!(
                                    "window.__veloZoomNotify && window.__veloZoomNotify({p});"
                                ));
                            }
                        }
                        IpcCommand::FindInPage { query, backwards } => {
                            if let Some(tab) =
                                app.tabs.iter().find(|t| t.meta.id == app.active_tab_id)
                            {
                                if let Some(wv) = &tab.webview {
                                    if let Ok(q_json) = serde_json::to_string(&query) {
                                        let rev = backwards.unwrap_or(false);
                                        let script = format!(
                                            "window.find({q_json}, false, {rev}, true, false, true, false);"
                                        );
                                        let _ = wv.evaluate_script(&script);
                                    }
                                }
                            }
                        }
                        IpcCommand::TogglePip => {
                            if let Some(tab) =
                                app.tabs.iter().find(|t| t.meta.id == app.active_tab_id)
                            {
                                if let Some(wv) = &tab.webview {
                                    let _ = wv.evaluate_script(PIP_TOGGLE_SCRIPT);
                                }
                            }
                        }
                        IpcCommand::ToggleReaderMode => {
                            if let Some(tab) =
                                app.tabs.iter().find(|t| t.meta.id == app.active_tab_id)
                            {
                                if let Some(wv) = &tab.webview {
                                    let _ = wv.evaluate_script(READER_MODE_SCRIPT);
                                }
                            }
                        }
                        IpcCommand::TogglePageTranslate => {
                            app.toggle_page_translate(&shell_webview);
                        }
                        IpcCommand::QuickTranslate {
                            text,
                            from_lang,
                            to_lang,
                        } => {
                            let p = app.proxy.clone();
                            let src = text.clone();
                            let from = from_lang.unwrap_or_else(|| {
                                app.persisted.settings.translate_source_lang.clone()
                            });
                            std::thread::spawn(move || {
                                let res = translate_text_with_fallback(&src, &from, &to_lang)
                                    .unwrap_or_else(|| "Không thể dịch lúc này (mạng hoặc VPN đang bị giới hạn)".to_string());
                                let _ = p.send_event(UserEvent::TranslateResult(src, res));
                            });
                        }
                        IpcCommand::PrintPage => {
                            if let Some(tab) =
                                app.tabs.iter().find(|t| t.meta.id == app.active_tab_id)
                            {
                                if let Some(wv) = &tab.webview {
                                    let _ = wv.print();
                                }
                            }
                        }
                        IpcCommand::SwitchWorkspace { id } => {
                            app.switch_workspace(&window, &id);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::AddWorkspace { name, color } => {
                            let clean_name = name.trim();
                            if !clean_name.is_empty() {
                                let id = format!("ws-{}", now_unix_secs());
                                app.persisted.workspaces.push(Workspace {
                                    id: id.clone(),
                                    name: clean_name.to_string(),
                                    color,
                                });
                                save_persisted_data(&app.persisted);
                                app.switch_workspace(&window, &id);
                                app.push_state(&shell_webview, &window);
                            }
                        }
                        IpcCommand::DeleteWorkspace { id } => {
                            if app.persisted.workspaces.len() > 1 {
                                app.persisted.workspaces.retain(|w| w.id != id);
                                let fallback = app.persisted.workspaces[0].id.clone();
                                for tab in &mut app.tabs {
                                    if tab.meta.workspace_id == id {
                                        tab.meta.workspace_id = fallback.clone();
                                    }
                                }
                                save_persisted_data(&app.persisted);
                                if app.active_workspace_id == id {
                                    app.switch_workspace(&window, &fallback);
                                }
                                app.push_state(&shell_webview, &window);
                            }
                        }
                        IpcCommand::ToggleBookmark => {
                            app.toggle_bookmark_active();
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::DeleteBookmark { id } => {
                            app.persisted.bookmarks.retain(|b| b.id != id);
                            save_persisted_data(&app.persisted);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::AddSpeedDial { title, url } => {
                            let resolved = blocker::resolve_omnibox_input(
                                &url,
                                &app.persisted.settings.search_engine,
                                app.persisted.settings.https_upgrade,
                            );
                            let host = BrowserApp::host_of(&resolved);
                            let clean_title = if title.trim().is_empty() {
                                if host.is_empty() {
                                    "Trang web".to_string()
                                } else {
                                    host.clone()
                                }
                            } else {
                                title.trim().to_string()
                            };
                            app.queue_favicon_fetch(&host);
                            app.persisted.speed_dial.push(SpeedDialItem {
                                id: format!("sd-{}", now_unix_secs()),
                                title: clean_title,
                                url: resolved,
                                host,
                            });
                            save_persisted_data(&app.persisted);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::DeleteSpeedDial { id } => {
                            app.persisted.speed_dial.retain(|s| s.id != id);
                            save_persisted_data(&app.persisted);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::ClearHistory => {
                            app.persisted.history.clear();
                            save_persisted_data(&app.persisted);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::ClearFaviconCache => {
                            app.favicon_store.clear_cache();
                            app.prewarm_known_favicons();
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::ClearBrowsingData => {
                            app.persisted.history.clear();
                            app.closed_tabs.clear();
                            save_persisted_data(&app.persisted);
                            let _ = shell_webview.clear_all_browsing_data();
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::OpenDownloadFile { path } => {
                            let target = Path::new(&path);
                            if target.exists() && target.is_file() {
                                let _ = Command::new("explorer").arg(target).spawn();
                            }
                        }
                        IpcCommand::OpenDownloadFolder { path } => {
                            let target = Path::new(&path);
                            if target.exists() {
                                let _ = Command::new("explorer")
                                    .arg(format!("/select,{}", target.display()))
                                    .spawn();
                            } else if let Some(parent) = target.parent() {
                                let _ = Command::new("explorer").arg(parent).spawn();
                            }
                        }
                        IpcCommand::ClearDownloads => {
                            app.persisted.downloads.clear();
                            save_persisted_data(&app.persisted);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::ToggleSiteShield { host } => {
                            let clean = host.trim().to_ascii_lowercase();
                            if !clean.is_empty() {
                                if let Some(pos) = app
                                    .persisted
                                    .settings
                                    .shield_whitelist
                                    .iter()
                                    .position(|h| h.eq_ignore_ascii_case(&clean))
                                {
                                    app.persisted.settings.shield_whitelist.remove(pos);
                                } else {
                                    app.persisted.settings.shield_whitelist.push(clean);
                                }
                                app.sync_shield_config();
                                save_persisted_data(&app.persisted);
                                if let Some(tab) =
                                    app.tabs.iter().find(|t| t.meta.id == app.active_tab_id)
                                {
                                    if let Some(wv) = &tab.webview {
                                        let _ = wv.reload();
                                    }
                                }
                                app.push_state(&shell_webview, &window);
                            }
                        }
                        IpcCommand::RemoveWhitelistHost { host } => {
                            app.persisted
                                .settings
                                .shield_whitelist
                                .retain(|h| !h.eq_ignore_ascii_case(&host));
                            app.sync_shield_config();
                            save_persisted_data(&app.persisted);
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::UpdateSettings { mut settings } => {
                            if settings.theme != "light" {
                                settings.theme = "dark".to_string();
                            }
                            let theme_changed = app.persisted.settings.theme != settings.theme;
                            let ubol_changed = app.persisted.settings.ad_shield != settings.ad_shield
                                || app.persisted.settings.ubol_mode != settings.ubol_mode
                                || app.persisted.settings.ubol_ads != settings.ubol_ads
                                || app.persisted.settings.ubol_privacy != settings.ubol_privacy
                                || app.persisted.settings.ubol_badware != settings.ubol_badware
                                || app.persisted.settings.ubol_vietnam != settings.ubol_vietnam
                                || app.persisted.settings.ubol_annoyances != settings.ubol_annoyances;
                            let dark = is_dark_theme(&settings.theme);
                            let low_pc = settings.low_pc_mode;
                            app.persisted.settings = settings;
                            app.sync_shield_config();
                            if ubol_changed {
                                app.reload_ubol_rules();
                            }
                            save_persisted_data(&app.persisted);

                            apply_windows_rounded_corners(window.hwnd(), dark);
                            let theme = app.wry_theme();
                            let bg = app.theme_bg_rgba();
                            set_webview_profile_color_scheme(&shell_webview, dark);
                            let _ = shell_webview.set_theme(theme);
                            let _ = shell_webview.set_background_color(bg);
                            set_webview_low_memory(&shell_webview, true);
                            for tab in &app.tabs {
                                if let Some(wv) = &tab.webview {
                                    apply_content_webview_theme(wv, dark);
                                    set_webview_low_memory(wv, low_pc);
                                    if theme_changed && is_search_engine_url(&tab.meta.url) {
                                        let _ = wv.reload();
                                    }
                                }
                            }
                            apply_tree_efficiency_mode(app.webview2_root_pid, false);
                            app.sync_translate_config_to_tabs();
                            if low_pc {
                                let _ = app.sleep_background_tabs();
                            }
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::ResetSettings => {
                            let prev_theme = app.persisted.settings.theme.clone();
                            app.persisted.settings = Settings::default();
                            let theme_changed = prev_theme != app.persisted.settings.theme;
                            app.sync_shield_config();
                            app.reload_ubol_rules();
                            save_persisted_data(&app.persisted);
                            let dark = is_dark_theme(&app.persisted.settings.theme);
                            let low_pc = app.persisted.settings.low_pc_mode;
                            apply_windows_rounded_corners(window.hwnd(), dark);
                            let theme = app.wry_theme();
                            let bg = app.theme_bg_rgba();
                            set_webview_profile_color_scheme(&shell_webview, dark);
                            let _ = shell_webview.set_theme(theme);
                            let _ = shell_webview.set_background_color(bg);
                            for tab in &app.tabs {
                                if let Some(wv) = &tab.webview {
                                    apply_content_webview_theme(wv, dark);
                                    set_webview_low_memory(wv, low_pc);
                                    if theme_changed && is_search_engine_url(&tab.meta.url) {
                                        let _ = wv.reload();
                                    }
                                }
                            }
                            app.sync_translate_config_to_tabs();
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::ViewportRects { primary, split } => {
                            if primary.width > 10.0 && primary.height > 10.0 {
                                app.primary_rect = Rect {
                                    position: WryLogicalPosition::new(primary.x, primary.y).into(),
                                    size: WryLogicalSize::new(primary.width, primary.height).into(),
                                };
                            }
                            app.split_rect = split.and_then(|s| {
                                if s.width > 10.0 && s.height > 10.0 {
                                    Some(Rect {
                                        position: WryLogicalPosition::new(s.x, s.y).into(),
                                        size: WryLogicalSize::new(s.width, s.height).into(),
                                    })
                                } else {
                                    None
                                }
                            });
                            app.sync_webview_visibility_and_bounds();
                        }
                        IpcCommand::OverlayVisible { visible } => {
                            app.overlay_visible = visible;
                            app.sync_webview_visibility_and_bounds();
                        }
                        IpcCommand::WindowDrag => {
                            let _ = window.drag_window();
                        }
                        IpcCommand::WindowResize { direction } => {
                            if let Some(dir) = parse_resize_direction(&direction) {
                                let _ = window.drag_resize_window(dir);
                            }
                        }
                        IpcCommand::WindowMinimize => {
                            window.set_minimized(true);
                        }
                        IpcCommand::WindowToggleMaximize => {
                            window.set_maximized(!window.is_maximized());
                            app.push_state(&shell_webview, &window);
                        }
                        IpcCommand::WindowClose => {
                            save_persisted_data(&app.persisted);
                            *control_flow = ControlFlow::Exit;
                        }
                        IpcCommand::OpenDevtools => {
                            if let Some(tab) =
                                app.tabs.iter().find(|t| t.meta.id == app.active_tab_id)
                            {
                                if let Some(wv) = &tab.webview {
                                    wv.open_devtools();
                                    return;
                                }
                            }
                            shell_webview.open_devtools();
                        }
                    }
                }
            },
            _ => {}
        }
    });
}

trait ClonedMetaExt {
    fn cloned_meta(self) -> Option<TabMeta>;
}

impl ClonedMetaExt for Option<&TabRuntime> {
    fn cloned_meta(self) -> Option<TabMeta> {
        self.map(|t| t.meta.clone())
    }
}

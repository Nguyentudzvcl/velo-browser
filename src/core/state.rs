use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabMeta {
    pub id: u64,
    pub workspace_id: String,
    pub title: String,
    pub url: String,
    pub host: String,
    pub loading: bool,
    pub sleeping: bool,
    pub pinned: bool,
    pub muted: bool,
    pub incognito: bool,
    pub zoom: f64,
    pub blocked_on_tab: u64,
    pub group_name: Option<String>,
    pub group_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: String,
    pub title: String,
    pub url: String,
    pub host: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
    pub host: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedDialItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub host: String,
}

fn default_dl_state() -> String {
    "completed".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadEntry {
    pub id: String,
    pub filename: String,
    pub path: String,
    pub url: String,
    pub total_bytes: i64,
    #[serde(default)]
    pub received_bytes: i64,
    #[serde(default = "default_dl_state")]
    pub state: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Strictly Black / White theme + Modern UI style presets
    pub theme: String,        // "dark" | "light"
    pub ui_style: String,     // "chrome" | "onebar" | "zen"
    pub border_radius: u32,   // 0..16 px
    pub font_size: u32,       // 12 | 13 | 14 px
    pub density: String,      // "comfortable" | "compact"

    // Layout & Auto-hide Sidebar
    pub tab_layout: String,       // "horizontal" | "vertical"
    pub sidebar_mode: String,     // "auto_hide" | "always" | "hidden"
    pub sidebar_position: String, // "left" | "right"
    pub show_bookmarks_bar: bool,

    // Advanced Toolbar Button Customization
    pub show_home_btn: bool,
    pub show_translate_btn: bool,
    pub show_split_btn: bool,
    pub show_downloads_btn: bool,
    pub show_ram_badge: bool,
    pub menu_hidden_items: Vec<String>,
    pub custom_css: String,

    // Chrome-style Universal Page Translator (persistent language & reverse)
    pub translate_source_lang: String,
    pub translate_target_lang: String,
    pub translate_always: bool,

    // Performance, Low-PC & Fair Multi-Tab Memory Pool
    pub low_pc_mode: bool,
    pub max_live_tabs: usize,    // 0 = unlimited, else LRU active WebView cap (default 2)
    pub auto_sleep_minutes: u64,
    pub auto_trim_ram: bool,

    // uBlock Origin Lite + Brave Shields
    pub ad_shield: bool,
    pub ubol_mode: String, // "off" | "basic" | "optimal" | "complete"
    pub ubol_ads: bool,
    pub ubol_privacy: bool,
    pub ubol_badware: bool,
    pub ubol_vietnam: bool,
    pub ubol_annoyances: bool,
    pub https_upgrade: bool,
    pub strip_tracking_params: bool,
    pub auto_close_download_tab: bool,
    pub shield_whitelist: Vec<String>,

    // Search & Startup
    pub search_engine: String,
    pub homepage: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            ui_style: "chrome".to_string(),
            border_radius: 10,
            font_size: 13,
            density: "comfortable".to_string(),
            tab_layout: "horizontal".to_string(),
            sidebar_mode: "auto_hide".to_string(),
            sidebar_position: "left".to_string(),
            show_bookmarks_bar: false,
            show_home_btn: false,
            show_translate_btn: true,
            show_split_btn: true,
            show_downloads_btn: true,
            show_ram_badge: true,
            menu_hidden_items: vec![],
            custom_css: String::new(),
            translate_source_lang: "en".to_string(),
            translate_target_lang: "vi".to_string(),
            translate_always: false,
            low_pc_mode: true,
            max_live_tabs: 2,
            auto_sleep_minutes: 2,
            auto_trim_ram: true,
            ad_shield: true,
            ubol_mode: "optimal".to_string(),
            ubol_ads: true,
            ubol_privacy: true,
            ubol_badware: true,
            ubol_vietnam: true,
            ubol_annoyances: false,
            https_upgrade: true,
            strip_tracking_params: true,
            auto_close_download_tab: true,
            shield_whitelist: vec![],
            search_engine: "google".to_string(),
            homepage: "velo://newtab".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedData {
    pub settings: Settings,
    pub workspaces: Vec<Workspace>,
    pub bookmarks: Vec<Bookmark>,
    pub speed_dial: Vec<SpeedDialItem>,
    pub history: Vec<HistoryEntry>,
    pub downloads: Vec<DownloadEntry>,
}

impl Default for PersistedData {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            workspaces: vec![
                Workspace {
                    id: "main".into(),
                    name: "Chính".into(),
                    color: "#ffffff".into(),
                },
                Workspace {
                    id: "work".into(),
                    name: "Công việc".into(),
                    color: "#a1a1aa".into(),
                },
                Workspace {
                    id: "media".into(),
                    name: "Giải trí".into(),
                    color: "#71717a".into(),
                },
            ],
            bookmarks: vec![
                Bookmark {
                    id: "bm-1".into(),
                    title: "Google".into(),
                    url: "https://www.google.com".into(),
                    host: "www.google.com".into(),
                },
                Bookmark {
                    id: "bm-2".into(),
                    title: "YouTube".into(),
                    url: "https://www.youtube.com".into(),
                    host: "www.youtube.com".into(),
                },
                Bookmark {
                    id: "bm-3".into(),
                    title: "GitHub".into(),
                    url: "https://github.com".into(),
                    host: "github.com".into(),
                },
                Bookmark {
                    id: "bm-4".into(),
                    title: "Wikipedia".into(),
                    url: "https://vi.wikipedia.org".into(),
                    host: "vi.wikipedia.org".into(),
                },
            ],
            speed_dial: vec![
                SpeedDialItem {
                    id: "sd-1".into(),
                    title: "Google".into(),
                    url: "https://www.google.com".into(),
                    host: "www.google.com".into(),
                },
                SpeedDialItem {
                    id: "sd-2".into(),
                    title: "YouTube".into(),
                    url: "https://www.youtube.com".into(),
                    host: "www.youtube.com".into(),
                },
                SpeedDialItem {
                    id: "sd-3".into(),
                    title: "Facebook".into(),
                    url: "https://www.facebook.com".into(),
                    host: "www.facebook.com".into(),
                },
                SpeedDialItem {
                    id: "sd-4".into(),
                    title: "GitHub".into(),
                    url: "https://github.com".into(),
                    host: "github.com".into(),
                },
                SpeedDialItem {
                    id: "sd-5".into(),
                    title: "Wikipedia".into(),
                    url: "https://vi.wikipedia.org".into(),
                    host: "vi.wikipedia.org".into(),
                },
                SpeedDialItem {
                    id: "sd-6".into(),
                    title: "VnExpress".into(),
                    url: "https://vnexpress.net".into(),
                    host: "vnexpress.net".into(),
                },
                SpeedDialItem {
                    id: "sd-7".into(),
                    title: "Reddit".into(),
                    url: "https://www.reddit.com".into(),
                    host: "www.reddit.com".into(),
                },
                SpeedDialItem {
                    id: "sd-8".into(),
                    title: "X".into(),
                    url: "https://x.com".into(),
                    host: "x.com".into(),
                },
            ],
            history: vec![],
            downloads: vec![],
        }
    }
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("VeloBrowser");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn state_file_path() -> PathBuf {
    app_data_dir().join("velo_state_v4.json")
}

pub fn webview_profile_dir() -> PathBuf {
    let dir = app_data_dir().join("webview_profile");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn load_persisted_data() -> PersistedData {
    let path = state_file_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(mut data) = serde_json::from_str::<PersistedData>(&content) {
            // Normalize strictly to dark or light
            if data.settings.theme != "light" {
                data.settings.theme = "dark".to_string();
            }
            return data;
        }
    }
    PersistedData::default()
}

pub fn save_persisted_data(data: &PersistedData) {
    let path = state_file_path();
    if let Ok(json) = serde_json::to_string_pretty(data) {
        let _ = fs::write(path, json);
    }
}

pub fn is_dark_theme(theme: &str) -> bool {
    theme != "light"
}

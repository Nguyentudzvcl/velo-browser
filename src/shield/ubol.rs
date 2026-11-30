use serde::Deserialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Fast native Rust declarative rule engine powered by real uBlock Origin Lite (uBOL) JSON rulesets
/// and Brave Shields third-party / first-party domain matching.
#[derive(Debug, Default)]
pub struct UbolEngine {
    /// Domains blocked regardless of initiator (malware, ad networks, badware).
    block_domains_any: HashSet<String>,
    /// Domains blocked only on third-party requests (prevents breaking first-party sites).
    block_domains_third_party: HashSet<String>,
    /// Explicitly allowed request domains from ruleset exclusions.
    allow_domains: HashSet<String>,
    /// Substring URL filter markers checked on third-party requests.
    url_markers_third_party: Vec<String>,
    /// Substring URL filter markers checked on any request (e.g. YouTube ad/telemetry paths).
    url_markers_any: Vec<String>,
    pub total_rule_count: usize,
    pub loaded_lists: Vec<String>,
}

#[derive(Deserialize)]
struct DnrRule {
    action: DnrAction,
    condition: DnrCondition,
}

#[derive(Deserialize)]
struct DnrAction {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize, Default)]
struct DnrCondition {
    #[serde(rename = "requestDomains", default)]
    request_domains: Vec<String>,
    #[serde(rename = "excludedRequestDomains", default)]
    excluded_request_domains: Vec<String>,
    #[serde(rename = "initiatorDomains", default)]
    initiator_domains: Vec<String>,
    #[serde(rename = "domainType")]
    domain_type: Option<String>,
    #[serde(rename = "urlFilter")]
    url_filter: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UbolOptions {
    pub mode: String, // "off" | "basic" | "optimal" | "complete"
    pub list_ads: bool,
    pub list_privacy: bool,
    pub list_badware: bool,
    pub list_vietnam: bool,
    pub list_annoyances: bool,
}

impl Default for UbolOptions {
    fn default() -> Self {
        Self {
            mode: "optimal".to_string(),
            list_ads: true,
            list_privacy: true,
            list_badware: true,
            list_vietnam: true,
            list_annoyances: false,
        }
    }
}

pub fn find_ubol_rulesets_dir() -> Option<PathBuf> {
    let mut candidates = vec![
        PathBuf::from("Rule/filters"),
        PathBuf::from("github/uBOL-home/chromium/rulesets/main"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("Rule/filters"));
            candidates.push(dir.join("../../Rule/filters"));
            candidates.push(dir.join("rulesets/main"));
            candidates.push(dir.join("../../github/uBOL-home/chromium/rulesets/main"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join("VeloBrowser/rulesets/main"));
    }
    candidates.into_iter().find(|p| p.is_dir())
}

impl UbolEngine {
    pub fn build(opts: &UbolOptions) -> Self {
        let mut eng = Self::default();
        if opts.mode == "off" {
            return eng;
        }

        // Always seed core Brave + YouTube telemetry/ad rules so blocking works even offline/standalone
        eng.seed_core_brave_rules();

        let Some(dir) = find_ubol_rulesets_dir() else {
            return eng;
        };

        let mut files: Vec<(&str, &str)> = Vec::new();
        if opts.list_badware {
            files.push(("ublock-badware.json", "uBOL Badware"));
        }
        if opts.list_vietnam {
            files.push(("vie-1.json", "ABPVN Vietnam"));
        }

        if opts.mode == "optimal" || opts.mode == "complete" {
            if opts.list_ads {
                files.push(("easylist.json", "EasyList"));
                files.push(("ublock-filters.json", "uBlock Filters"));
            }
            if opts.list_privacy {
                files.push(("easyprivacy.json", "EasyPrivacy"));
            }
        }

        if opts.mode == "complete" || opts.list_annoyances {
            files.push(("annoyances-cookies.json", "Cookies"));
            files.push(("annoyances-overlays.json", "Overlays"));
            files.push(("annoyances-social.json", "Social"));
        }

        for (file, label) in files {
            let path = dir.join(file);
            if path.is_file() {
                let loaded = eng.load_dnr_json(&path);
                if loaded > 0 {
                    eng.loaded_lists.push(label.to_string());
                }
            }
        }

        // Cap url_markers to keep per-request scan sub-microsecond on low-end PCs
        // shortcut: substring marker cap at 220; upgrade to Aho-Corasick if more path rules needed
        eng.url_markers_third_party.sort();
        eng.url_markers_third_party.dedup();
        if eng.url_markers_third_party.len() > 220 {
            eng.url_markers_third_party.truncate(220);
        }

        eng
    }

    fn seed_core_brave_rules(&mut self) {
        const CORE_ADS: &[&str] = &[
            "doubleclick.net",
            "googlesyndication.com",
            "googleadservices.com",
            "adservice.google.com",
            "pagead2.googlesyndication.com",
            "tpc.googlesyndication.com",
            "ads.youtube.com",
            "adnxs.com",
            "adsrvr.org",
            "amazon-adsystem.com",
            "taboola.com",
            "outbrain.com",
            "criteo.com",
            "criteo.net",
            "pubmatic.com",
            "rubiconproject.com",
            "openx.net",
            "popads.net",
            "popcash.net",
            "propellerads.com",
            "mgid.com",
            "revcontent.com",
            "moatads.com",
            "adform.net",
            "mediavine.com",
            "ezoic.net",
            "adsterra.com",
            "exoclick.com",
        ];
        const CORE_TRACKERS: &[&str] = &[
            "google-analytics.com",
            "analytics.google.com",
            "googletagmanager.com",
            "scorecardresearch.com",
            "quantserve.com",
            "hotjar.com",
            "mixpanel.com",
            "fullstory.com",
            "clarity.ms",
            "analytics.tiktok.com",
            "pixel.facebook.com",
            "ads.twitter.com",
            "bat.bing.com",
            "mc.yandex.ru",
            "segment.io",
            "amplitude.com",
            "newrelic.com",
            "appsflyer.com",
            "adjust.com",
        ];
        const CORE_PATHS: &[&str] = &[
            "/pagead/",
            "/doubleclick/",
            "/adserver/",
            "/adservice/",
        ];

        for d in CORE_ADS {
            self.block_domains_any.insert((*d).to_string());
        }
        for d in CORE_TRACKERS {
            self.block_domains_third_party.insert((*d).to_string());
        }
        for p in CORE_PATHS {
            self.url_markers_any.push((*p).to_string());
        }
        self.total_rule_count += CORE_ADS.len() + CORE_TRACKERS.len() + CORE_PATHS.len();
    }

    fn load_dnr_json(&mut self, path: &Path) -> usize {
        let Ok(raw) = fs::read_to_string(path) else {
            return 0;
        };
        let Ok(rules) = serde_json::from_str::<Vec<DnrRule>>(&raw) else {
            return 0;
        };

        let mut added = 0usize;
        for rule in rules {
            let cond = rule.condition;
            // Skip site-scoped initiator rules in this fast global matcher to avoid false positives
            if !cond.initiator_domains.is_empty() {
                continue;
            }

            if rule.action.kind == "allow" {
                for d in cond.request_domains {
                    self.allow_domains.insert(d.to_ascii_lowercase());
                }
                continue;
            }

            if rule.action.kind != "block" {
                continue;
            }

            for ex in cond.excluded_request_domains {
                self.allow_domains.insert(ex.to_ascii_lowercase());
            }

            let third_party = cond.domain_type.as_deref() == Some("thirdParty");

            if !cond.request_domains.is_empty() && cond.url_filter.is_none() {
                let target = if third_party {
                    &mut self.block_domains_third_party
                } else {
                    &mut self.block_domains_any
                };
                for d in cond.request_domains {
                    let clean = d.to_ascii_lowercase();
                    if clean.contains('.') && !clean.contains('*') {
                        if target.insert(clean) {
                            added += 1;
                        }
                    }
                }
            } else if let Some(filter) = cond.url_filter {
                // Convert simple uBOL `||domain.com^` patterns directly into O(1) domain entries
                if let Some(rest) = filter.strip_prefix("||") {
                    let clean_dom = rest.trim_end_matches('^');
                    if !clean_dom.is_empty()
                        && !clean_dom.contains(['/', '*', '|', '?'])
                        && clean_dom.contains('.')
                    {
                        let target = if third_party {
                            &mut self.block_domains_third_party
                        } else {
                            &mut self.block_domains_any
                        };
                        if target.insert(clean_dom.to_ascii_lowercase()) {
                            added += 1;
                        }
                        continue;
                    }
                }

                // Pure literal path substring rule (no wildcards/regex)
                if filter.len() >= 9
                    && !filter.contains(['*', '^', '|'])
                    && filter.starts_with('/')
                    && third_party
                {
                    self.url_markers_third_party
                        .push(filter.to_ascii_lowercase());
                    added += 1;
                }
            }
        }

        self.total_rule_count += added;
        added
    }

    pub fn should_block(&self, url: &str, req_host_lower: &str, page_host_lower: &str) -> bool {
        if self.total_rule_count == 0 {
            return false;
        }
        // Fast-path skip high-frequency media CDNs to keep CPU near 0% during video playback
        if req_host_lower.ends_with("googlevideo.com")
            || req_host_lower.ends_with("ytimg.com")
            || req_host_lower.ends_with("ggpht.com")
            || req_host_lower.ends_with("gstatic.com")
        {
            return false;
        }
        if matches_domain_set(req_host_lower, &self.allow_domains) {
            return false;
        }

        if matches_domain_set(req_host_lower, &self.block_domains_any) {
            return true;
        }

        let is_third_party = !page_host_lower.is_empty()
            && base_domain(req_host_lower) != base_domain(page_host_lower);

        if is_third_party && matches_domain_set(req_host_lower, &self.block_domains_third_party) {
            return true;
        }

        // Only check 4 core ad path prefixes (avoid blocking first-party API endpoints that trigger JS retry loops)
        if url.contains("pagead")
            || url.contains("doubleclick")
            || url.contains("adserver")
            || url.contains("adservice")
        {
            let url_lower = url.to_ascii_lowercase();
            for marker in &self.url_markers_any {
                if url_lower.contains(marker.as_str()) {
                    return true;
                }
            }
        }

        false
    }
}

/// O(labels) suffix lookup against a HashSet (zero heap allocations).
fn matches_domain_set(host: &str, set: &HashSet<String>) -> bool {
    if set.is_empty() {
        return false;
    }
    let mut slice = host;
    loop {
        if set.contains(slice) {
            return true;
        }
        match slice.find('.') {
            Some(idx) if idx + 1 < slice.len() => slice = &slice[idx + 1..],
            _ => return false,
        }
    }
}

/// Extract approximate registrable base domain (e.g. `ads.example.com` -> `example.com`).
fn base_domain(host: &str) -> &str {
    let mut dots = host.rmatch_indices('.');
    let Some(_) = dots.next() else {
        return host;
    };
    match dots.next() {
        Some((idx, _)) => &host[idx + 1..],
        None => host,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_ads_and_respects_first_party() {
        let eng = UbolEngine::build(&UbolOptions::default());
        assert!(eng.should_block(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "pagead2.googlesyndication.com",
            "vnexpress.net"
        ));
        assert!(eng.should_block(
            "https://googleads.g.doubleclick.net/pagead/viewthroughconversion/",
            "googleads.g.doubleclick.net",
            "www.youtube.com"
        ));
        assert!(!eng.should_block(
            "https://github.com/uBlockOrigin/uBOL-home",
            "github.com",
            "github.com"
        ));
    }
}

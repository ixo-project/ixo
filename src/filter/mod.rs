use crate::ipc::{CurlDoh, NoConsole};

pub mod threats;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{OnceLock, RwLock};

use crate::storage::SitePrefsStore;

/// Built-in high-signal ad, analytics, and tracker host suffixes (zero external runtime overhead).
const BLOCKED_HOST_SUFFIXES: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "googletagmanager.com",
    "google-analytics.com",
    "adservice.google.com",
    "pagead2.googlesyndication.com",
    "tpc.googlesyndication.com",
    "ads.youtube.com",
    "connect.facebook.net",
    "pixel.facebook.com",
    "an.facebook.com",
    "ads.twitter.com",
    "analytics.twitter.com",
    "static.ads-twitter.com",
    "analytics.tiktok.com",
    "ads.tiktok.com",
    "amazon-adsystem.com",
    "aax.amazon-adsystem.com",
    "taboola.com",
    "outbrain.com",
    "criteo.com",
    "criteo.net",
    "pubmatic.com",
    "rubiconproject.com",
    "adnxs.com",
    "openx.net",
    "casalemedia.com",
    "indexww.com",
    "sharethrough.com",
    "smartadserver.com",
    "advertising.com",
    "adroll.com",
    "quantserve.com",
    "scorecardresearch.com",
    "hotjar.com",
    "hotjar.io",
    "mixpanel.com",
    "segment.io",
    "segment.com",
    "amplitude.com",
    "fullstory.com",
    "clarity.ms",
    "newrelic.com",
    "nr-data.net",
    "sentry-cdn.com",
    "bugsnag.com",
    "popads.net",
    "popcash.net",
    "exoclick.com",
    "propellerads.com",
    "mgid.com",
    "revcontent.com",
    "zedo.com",
    "bidswitch.net",
    "demdex.net",
    "krxd.net",
    "bluekai.com",
    "mathtag.com",
    "rlcdn.com",
    "tapad.com",
    "chartbeat.com",
    "chartbeat.net",
    "optimizely.com",
    "omtrdc.net",
    "2o7.net",
    "moatads.com",
    "adsafeprotected.com",
    "doubleverify.com",
    "yieldmo.com",
    "teads.tv",
    "spotxchange.com",
    "media.net",
    "adcolony.com",
    "applovin.com",
    "unityads.unity3d.com",
    "vungle.com",
    // File-host, streaming, and popunder ad networks (Mediafire, etc.)
    "adsterra.com",
    "juicyads.com",
    "hilltopads.net",
    "monetag.com",
    "clickadu.com",
    "onclickalgo.com",
    "trafficjunky.net",
    "pushame.com",
    "alwingulla.com",
    "highcpmrevenuegate.com",
    "profitablegatecpm.com",
    "effectivegatecpm.com",
    "topcreativeformat.com",
    "wayfarerorthodox.com",
    "a-ads.com",
    "adskeeper.com",
    "popmyads.com",
    "admaven.com",
    "pemsrv.com",
    "realsrv.com",
    "exdynsrv.com",
    "tsyndicate.com",
    "trafficstars.com",
    "adcash.com",
    "acscdn.com",
    "popunder.net",
    "onclasrv.com",
    "dolohen.com",
    "in-page-push.com",
    "pushnotifications.click",
    "richpush.co",
    "evadav.com",
    "galaksion.com",
    "zeroredirect1.com",
    "zeropark.com",
    "adform.net",
    "adition.com",
    "serving-sys.com",
    "flashtalking.com",
    "mediavine.com",
    "adthrive.com",
    "cafemedia.com",
    "raptive.com",
    "ezoic.net",
    "ezodn.com",
    "buysellads.com",
    "carbonads.com",
    "ethicalads.io",
    "mgid.io",
    "outbrainimg.com",
    "taboolasyndication.com",
    "2mdn.net",
    "innovid.com",
    "celtra.com",
    "bingads.com",
    "bat.bing.com",
    "ads-api.twitter.com",
    "ads.linkedin.com",
    "px.ads.linkedin.com",
    "ads.pinterest.com",
    "analytics.reddit.com",
    "events.reddit.com",
    "app-measurement.com",
    "ads.yahoo.com",
    "gemini.yahoo.com",
    "yandexadexchange.net",
    "an.yandex.ru",
];

const BLOCKED_URL_PATTERNS: &[&str] = &[
    "/pagead/",
    "/adserver/",
    "/ads/js/",
    "/ads.js",
    "/adsbygoogle",
    "/gtag/js",
    "/gtm.js",
    "/fbevents.js",
    "/prebid.js",
    "/popunder",
    "/afu.php",
    "/pop.js",
    "/adclick",
    "click.php?",
    "/redirect?ad",
    "/jump/next.php",
    "/ad_break",
    "/pagead/",
    "/get_midroll_info",
    "/ptracking",
    "/api/stats/ads",
    "/interstitial",
    "/popunder.js",
    "/bannerads/",
];

pub const COSMETIC_AD_HIDE_JS: &str = r#"(function(){
    if (window.__ixoCosmeticInjected) return;
    window.__ixoCosmeticInjected = true;
    const style = document.createElement('style');
    style.id = '__ixo_shield_css';
    const isYt = /(^|\.)youtube\.com$/.test(location.hostname);
    style.textContent = isYt ? `
        ytd-rich-item-renderer:has(ytd-ad-slot-renderer),
        ytd-rich-item-renderer:has(ytd-in-feed-ad-layout-renderer),
        ytd-rich-item-renderer:has(ytd-display-ad-renderer),
        ytd-rich-section-renderer:has(ytd-statement-banner-renderer),
        ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer,
        ytd-promoted-sparkles-web-renderer, ytd-promoted-video-renderer,
        ytd-search-pyv-renderer, ytd-banner-promo-renderer,
        .ytp-ad-overlay-container, .ytp-ad-text-overlay {
            display: none !important;
            visibility: hidden !important;
            height: 0 !important;
            min-height: 0 !important;
        }
    ` : `
        ins.adsbygoogle, [id^="google_ads_iframe"], [id^="div-gpt-ad"],
        .adsbygoogle, .ad-banner, .ad-container, .ad-slot, .ad-wrapper,
        .sponsored-content, [data-ad-slot], [data-google-query-id] {
            display: none !important;
            visibility: hidden !important;
            height: 0 !important;
            min-height: 0 !important;
        }
    `;
    (document.head || document.documentElement).appendChild(style);
})();"#;

/// Local in-memory `200 OK` surrogate returned by CEF `ResourceHandler` instead of
/// `ERR_BLOCKED_BY_CLIENT` for YouTube anti-adblock bait and ad-telemetry probes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StealthSurrogate {
    pub mime: &'static str,
    pub body: &'static [u8],
}

const SURROGATE_YT_AD_STATUS_JS: &[u8] = b"window.google_ad_status=1;\n";
const SURROGATE_YT_ADSBYGOOGLE_JS: &[u8] = b"(function(){var a=window.adsbygoogle=window.adsbygoogle||[];a.loaded=true;if(typeof a.push!=='function'){a.push=function(){return 0};}})();\n";
const SURROGATE_EMPTY_JS: &[u8] = b"/*ok*/\n";
const SURROGATE_EMPTY_JSON: &[u8] = b"{}";
const SURROGATE_EMPTY_TEXT: &[u8] = b"";
/// Minimal valid 1x1 transparent GIF (43 bytes).
const SURROGATE_PIXEL_GIF: &[u8] = &[
    0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00,
    0x00, 0xFF, 0xFF, 0xFF, 0x21, 0xF9, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2C, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02, 0x02, 0x44, 0x01, 0x00, 0x3B,
];

fn is_youtube_host(host: &str) -> bool {
    host == "youtube.com" || host.ends_with(".youtube.com")
}

/// Returns a local in-memory `200 OK` surrogate for YouTube ad-bait / ad-telemetry requests
/// when Ixo Shield is active on a YouTube page. Zero network requests leave to ad servers,
/// zero ads are loaded, and YouTube's anti-adblock scripts never observe `ERR_BLOCKED_BY_CLIENT`.
pub fn youtube_stealth_surrogate(
    request_url: &str,
    page_url: &str,
    resource_type: &str,
) -> Option<StealthSurrogate> {
    if resource_type == "main_frame" || !is_global_shield_enabled() {
        return None;
    }
    if !(request_url.starts_with("https://") || request_url.starts_with("http://")) {
        return None;
    }
    let page_host = extract_host_lower(page_url)?;
    if !is_youtube_host(&page_host) || !is_shield_enabled_for_host(&page_host) {
        return None;
    }
    let req_host = extract_host_lower(request_url)?;
    let lower_url = request_url.to_ascii_lowercase();
    let path_q = lower_url
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|i| &rest[i..]))
        .unwrap_or("/");

    let is_doubleclick = host_matches_suffix(&req_host, "doubleclick.net");
    let is_googlesynd = host_matches_suffix(&req_host, "googlesyndication.com");
    let is_googleads = host_matches_suffix(&req_host, "googleadservices.com")
        || host_matches_suffix(&req_host, "adservice.google.com");
    let is_google_pagead = path_q.starts_with("/pagead/")
        && (req_host == "google.com"
            || req_host.ends_with(".google.com")
            || req_host.starts_with("www.google.")
            || req_host.starts_with("google."));

    if is_doubleclick && path_q.contains("/instream/ad_status.js") {
        return Some(StealthSurrogate {
            mime: "application/javascript",
            body: SURROGATE_YT_AD_STATUS_JS,
        });
    }
    if (is_googlesynd || is_doubleclick) && path_q.contains("adsbygoogle") {
        return Some(StealthSurrogate {
            mime: "application/javascript",
            body: SURROGATE_YT_ADSBYGOOGLE_JS,
        });
    }
    if is_doubleclick && path_q.starts_with("/pagead/id") {
        return Some(StealthSurrogate {
            mime: "application/json",
            body: SURROGATE_EMPTY_JSON,
        });
    }
    if is_doubleclick || is_googlesynd || is_googleads || is_google_pagead {
        return match resource_type {
            "script" => Some(StealthSurrogate {
                mime: "application/javascript",
                body: SURROGATE_EMPTY_JS,
            }),
            "image" => Some(StealthSurrogate {
                mime: "image/gif",
                body: SURROGATE_PIXEL_GIF,
            }),
            "xmlhttprequest" => Some(StealthSurrogate {
                mime: "application/json",
                body: SURROGATE_EMPTY_JSON,
            }),
            _ => Some(StealthSurrogate {
                mime: "text/plain",
                body: SURROGATE_EMPTY_TEXT,
            }),
        };
    }

    if is_youtube_host(&req_host) {
        let is_yt_ad_endpoint = path_q.starts_with("/pagead/")
            || path_q.starts_with("/api/stats/ads")
            || path_q.starts_with("/ptracking")
            || path_q.starts_with("/get_midroll_info")
            || path_q.starts_with("/pcs/activeview")
            || path_q.starts_with("/youtubei/v1/ad_break")
            || path_q.contains("/ad_break");
        if is_yt_ad_endpoint {
            if resource_type == "image" {
                return Some(StealthSurrogate {
                    mime: "image/gif",
                    body: SURROGATE_PIXEL_GIF,
                });
            }
            if resource_type == "script" {
                return Some(StealthSurrogate {
                    mime: "application/javascript",
                    body: SURROGATE_EMPTY_JS,
                });
            }
            if path_q.starts_with("/get_midroll_info")
                || path_q.contains("/ad_break")
                || resource_type == "xmlhttprequest"
            {
                return Some(StealthSurrogate {
                    mime: "application/json",
                    body: SURROGATE_EMPTY_JSON,
                });
            }
            return Some(StealthSurrogate {
                mime: "text/plain",
                body: SURROGATE_EMPTY_TEXT,
            });
        }
    }

    None
}

const STRICT_THIRD_PARTY_DOMAINS: &[&str] = &[
    "connect.facebook.net",
    "platform.twitter.com",
    "cdn.segment.com",
    "sentry.io",
];

const STRICT_THIRD_PARTY_PATHS: &[&str] = &[
    "/analytics",
    "/telemetry",
    "/pixel",
    "/beacon",
    "/collect?",
    "sentry.io/api",
];

struct ShieldRuntime {
    disabled_hosts: HashSet<String>,
    tab_blocked_counts: HashMap<u64, u32>,
}

static SHIELD_RUNTIME: OnceLock<RwLock<ShieldRuntime>> = OnceLock::new();
static ADBLOCK_ENGINE: OnceLock<RwLock<adblock::Engine>> = OnceLock::new();
static FILTER_SYNC_STARTED: AtomicBool = AtomicBool::new(false);
static GLOBAL_SHIELD_ENABLED: AtomicBool = AtomicBool::new(true);
static STRICT_MODE: AtomicBool = AtomicBool::new(false);
static SEND_DNT_GPC: AtomicBool = AtomicBool::new(true);
static TOTAL_BLOCKED_COUNT: AtomicU64 = AtomicU64::new(0);

pub fn set_global_shield_enabled(enabled: bool) {
    GLOBAL_SHIELD_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn is_global_shield_enabled() -> bool {
    GLOBAL_SHIELD_ENABLED.load(Ordering::Relaxed)
}

pub fn set_tracking_level(level: &str) {
    match level {
        "off" => {
            GLOBAL_SHIELD_ENABLED.store(false, Ordering::Relaxed);
            STRICT_MODE.store(false, Ordering::Relaxed);
        }
        "strict" => {
            GLOBAL_SHIELD_ENABLED.store(true, Ordering::Relaxed);
            STRICT_MODE.store(true, Ordering::Relaxed);
        }
        _ => {
            GLOBAL_SHIELD_ENABLED.store(true, Ordering::Relaxed);
            STRICT_MODE.store(false, Ordering::Relaxed);
        }
    }
}

pub fn set_send_dnt_gpc(enabled: bool) {
    SEND_DNT_GPC.store(enabled, Ordering::Relaxed);
}

pub fn should_send_dnt_gpc() -> bool {
    SEND_DNT_GPC.load(Ordering::Relaxed)
}

pub fn total_blocked_count() -> u64 {
    TOTAL_BLOCKED_COUNT.load(Ordering::Relaxed)
}

fn runtime() -> &'static RwLock<ShieldRuntime> {
    SHIELD_RUNTIME.get_or_init(|| {
        let prefs = SitePrefsStore::load();
        let mut disabled_hosts = HashSet::new();
        for (host, site) in prefs.sites {
            if !site.shield_enabled {
                disabled_hosts.insert(host);
            }
        }
        RwLock::new(ShieldRuntime {
            disabled_hosts,
            tab_blocked_counts: HashMap::new(),
        })
    })
}

pub fn extract_host_lower(url: &str) -> Option<String> {
    let after_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host_port = after_scheme.split('/').next()?;
    let host = host_port.split(':').next()?;
    if host.is_empty() {
        None
    } else {
        Some(host.to_lowercase())
    }
}

pub fn is_shield_enabled_for_host(host: &str) -> bool {
    runtime()
        .read()
        .map(|rt| {
            if rt.disabled_hosts.is_empty() {
                return true;
            }
            if !host.bytes().any(|b| b.is_ascii_uppercase()) {
                !rt.disabled_hosts.contains(host)
            } else {
                !rt.disabled_hosts.contains(&host.to_ascii_lowercase())
            }
        })
        .unwrap_or(true)
}

pub fn set_shield_enabled_for_host(host: &str, enabled: bool) {
    let key = host.to_lowercase();
    if let Ok(mut rt) = runtime().write() {
        if enabled {
            rt.disabled_hosts.remove(&key);
        } else {
            rt.disabled_hosts.insert(key);
        }
    }
}

/// Returns a sorted snapshot of lowercase hosts where Ixo Shield is disabled.
pub fn disabled_shield_hosts_snapshot() -> Vec<String> {
    let mut hosts: Vec<String> = runtime()
        .read()
        .map(|rt| rt.disabled_hosts.iter().cloned().collect())
        .unwrap_or_default();
    hosts.sort();
    hosts
}

/// Serializes disabled Shield hosts as a compact JSON array for CEF renderer `extra_info`.
pub fn disabled_shield_hosts_json() -> String {
    serde_json::to_string(&disabled_shield_hosts_snapshot()).unwrap_or_else(|_| "[]".to_string())
}

pub fn reset_tab_blocked_count(tab_id: u64) {
    if let Ok(mut rt) = runtime().write() {
        rt.tab_blocked_counts.insert(tab_id, 0);
    }
}

pub fn clear_tab_blocked_count(tab_id: u64) {
    if let Ok(mut rt) = runtime().write() {
        rt.tab_blocked_counts.remove(&tab_id);
    }
}

pub fn record_blocked_for_tab(tab_id: u64) -> u32 {
    TOTAL_BLOCKED_COUNT.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut rt) = runtime().write() {
        let entry = rt.tab_blocked_counts.entry(tab_id).or_insert(0);
        *entry = entry.saturating_add(1);
        return *entry;
    }
    0
}

pub fn tab_blocked_count(tab_id: u64) -> u32 {
    runtime()
        .read()
        .ok()
        .and_then(|rt| rt.tab_blocked_counts.get(&tab_id).copied())
        .unwrap_or(0)
}

fn host_matches_suffix(host: &str, suffix: &str) -> bool {
    host == suffix || (host.len() > suffix.len() && host.ends_with(suffix) && host.as_bytes()[host.len() - suffix.len() - 1] == b'.')
}

/// Evaluates whether a subresource request URL should be blocked for a given page host.
pub fn should_block_request(request_url: &str, page_host: Option<&str>) -> bool {
    let page_url = page_host
        .map(|h| format!("https://{}/", h))
        .unwrap_or_default();
    should_block_request_typed(request_url, &page_url, "other")
}

const CURATED_ABP_RULES: &[&str] = &[
    "||doubleclick.net^",
    "||googlesyndication.com^",
    "||googleadservices.com^",
    "||googletagmanager.com^",
    "||google-analytics.com^",
    "||adservice.google.com^",
    "||youtube.com/api/stats/ads",
    "||youtube.com/pagead/",
    "||youtube.com/ptracking",
    "||youtube.com/get_midroll_info",
    "/pagead/js/adsbygoogle.js$script",
    "/gtag/js?$script",
    "/gtm.js?$script",
    "/fbevents.js$script",
    "/prebid.js$script",
    "/popunder$subdocument,script",
    "/interstitial$subdocument,script",
    "/adserver/$subdocument,script,xmlhttprequest",
    "||taboola.com^$third-party",
    "||outbrain.com^$third-party",
    "||criteo.com^$third-party",
    "||criteo.net^$third-party",
    "||pubmatic.com^$third-party",
    "||rubiconproject.com^$third-party",
    "||adnxs.com^$third-party",
    "||openx.net^$third-party",
    "||casalemedia.com^$third-party",
    "||adsterra.com^$third-party",
    "||juicyads.com^$third-party",
    "||hilltopads.net^$third-party",
    "||monetag.com^$third-party",
    "||clickadu.com^$third-party",
    "||exoclick.com^$third-party",
    "||propellerads.com^$third-party",
    "||trafficjunky.net^$third-party",
    "||trafficstars.com^$third-party",
    "||mgid.com^$third-party",
    "||revcontent.com^$third-party",
    "||adskeeper.com^$third-party",
    "||popads.net^$third-party",
    "||popcash.net^$third-party",
    "||adcash.com^$third-party",
    "||hotjar.com^$third-party",
    "||mixpanel.com^$third-party",
    "||segment.io^$third-party",
    "||segment.com^$third-party",
    "||amplitude.com^$third-party",
    "||fullstory.com^$third-party",
    "||clarity.ms^$third-party",
    "||scorecardresearch.com^$third-party",
    "||quantserve.com^$third-party",
    "||moatads.com^$third-party",
    "||doubleverify.com^$third-party",
    "||adsafeprotected.com^$third-party",
];

const ENGINE_CACHE_FILE: &str = "engine.dat";
const ENGINE_CACHE_META_FILE: &str = "engine.dat.meta";
const ENGINE_CACHE_VERSION: &str = "ixo-adblock-cache-v1";
const EXTERNAL_FILTER_FILES: &[&str] = &["easylist.txt", "easyprivacy.txt", "custom.txt"];

fn compute_filter_fingerprint(filters_dir: &std::path::Path) -> String {
    let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
    ctx.update(ENGINE_CACHE_VERSION.as_bytes());
    ctx.update(&[0]);
    ctx.update(env!("CARGO_PKG_VERSION").as_bytes());
    ctx.update(&[0]);

    for &suffix in BLOCKED_HOST_SUFFIXES {
        ctx.update(suffix.as_bytes());
        ctx.update(&[0]);
    }
    ctx.update(&[1]);
    for &pat in BLOCKED_URL_PATTERNS {
        ctx.update(pat.as_bytes());
        ctx.update(&[0]);
    }
    ctx.update(&[2]);
    for &rule in CURATED_ABP_RULES {
        ctx.update(rule.as_bytes());
        ctx.update(&[0]);
    }
    ctx.update(&[3]);

    for &fname in EXTERNAL_FILTER_FILES {
        ctx.update(fname.as_bytes());
        ctx.update(&[0]);
        let fpath = filters_dir.join(fname);
        if let Ok(meta) = std::fs::metadata(&fpath) {
            ctx.update(b"present");
            ctx.update(&meta.len().to_le_bytes());
            if let Ok(modified) = meta.modified() {
                if let Ok(dur) = modified.duration_since(std::time::UNIX_EPOCH) {
                    ctx.update(&dur.as_secs().to_le_bytes());
                    ctx.update(&dur.subsec_nanos().to_le_bytes());
                }
            }
        } else {
            ctx.update(b"missing");
        }
        ctx.update(&[0]);
    }

    let digest = ctx.finish();
    let mut hex = String::with_capacity(64);
    for byte in digest.as_ref() {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

fn build_adblock_engine_from_text(filters_dir: &std::path::Path) -> adblock::Engine {
    let mut filter_set = adblock::lists::FilterSet::new(false);
    let parse_opts = adblock::lists::ParseOptions {
        rule_types: adblock::lists::RuleTypes::NetworkOnly,
        ..adblock::lists::ParseOptions::default()
    };
    let mut rules_buf = String::with_capacity(8192);
    for &suffix in BLOCKED_HOST_SUFFIXES {
        rules_buf.push_str("||");
        rules_buf.push_str(suffix);
        rules_buf.push_str("^$third-party\n");
    }
    for &pat in BLOCKED_URL_PATTERNS {
        rules_buf.push_str(pat);
        rules_buf.push('\n');
    }
    for &rule in CURATED_ABP_RULES {
        rules_buf.push_str(rule);
        rules_buf.push('\n');
    }
    filter_set.add_filter_list(rules_buf, parse_opts);

    for fname in EXTERNAL_FILTER_FILES {
        let fpath = filters_dir.join(fname);
        if let Ok(text) = std::fs::read_to_string(&fpath) {
            filter_set.add_filter_list(text, parse_opts);
        }
    }
    adblock::Engine::new_with_filter_set(filter_set)
}

fn load_or_build_adblock_engine_in(filters_dir: &std::path::Path) -> (adblock::Engine, bool) {
    let expected_fp = compute_filter_fingerprint(filters_dir);
    let dat_path = filters_dir.join(ENGINE_CACHE_FILE);
    let meta_path = filters_dir.join(ENGINE_CACHE_META_FILE);

    if std::fs::read_to_string(&meta_path)
        .ok()
        .as_deref()
        .map(str::trim)
        == Some(expected_fp.as_str())
    {
        if let Ok(bytes) = std::fs::read(&dat_path) {
            if !bytes.is_empty() {
                let mut engine = adblock::Engine::default();
                if engine.deserialize(&bytes).is_ok() {
                    drop(bytes);
                    return (engine, true);
                }
            }
        }
    }

    let engine = build_adblock_engine_from_text(filters_dir);
    let serialized = engine.serialize();
    if crate::storage::atomic_write(&dat_path, &serialized).is_ok() {
        let _ = crate::storage::atomic_write(&meta_path, expected_fp.as_bytes());
    }
    drop(serialized);
    crate::ui::app::trim_process_heap();
    (engine, false)
}

fn build_adblock_engine() -> adblock::Engine {
    let filters_dir = crate::storage::data_dir().join("filters");
    let (engine, _) = load_or_build_adblock_engine_in(&filters_dir);
    engine
}

fn adblock_engine() -> &'static RwLock<adblock::Engine> {
    ADBLOCK_ENGINE.get_or_init(|| RwLock::new(build_adblock_engine()))
}

/// Spawns a one-time background sync of full EasyList + EasyPrivacy lists when missing or >7 days old,
/// then hot-reloads the native `adblock::Engine` without blocking startup or UI.
pub fn start_filter_list_sync() {
    if FILTER_SYNC_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let filters_dir = crate::storage::data_dir().join("filters");
        let _ = std::fs::create_dir_all(&filters_dir);
        let max_age = std::time::Duration::from_secs(7 * 86_400);
        let sources = [
            ("easylist.txt", "https://easylist.to/easylist/easylist.txt"),
            ("easyprivacy.txt", "https://easylist.to/easylist/easyprivacy.txt"),
        ];
        let mut updated = false;
        for (fname, url) in sources {
            let dest = filters_dir.join(fname);
            let needs_fetch = std::fs::metadata(&dest)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map(|age| age > max_age)
                .unwrap_or(true);
            if !needs_fetch {
                continue;
            }
            let tmp = filters_dir.join(format!("{}.tmp", fname));
            let ok = std::process::Command::new("curl")
                .args(["-fsSL", "--max-time", "25", "-o"])
                .arg(&tmp)
                .arg(url)
                .with_doh()
                .no_console()
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                let len = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
                if len > 10_240 && std::fs::rename(&tmp, &dest).is_ok() {
                    updated = true;
                    continue;
                }
            }
            let _ = std::fs::remove_file(&tmp);
        }
        let mut threats_updated = false;
        for (fname, urls) in threats::SOURCES {
            let dest = filters_dir.join(fname);
            let needs_fetch = std::fs::metadata(&dest)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map(|age| age > max_age)
                .unwrap_or(true);
            if !needs_fetch {
                continue;
            }
            let tmp = filters_dir.join(format!("{}.tmp", fname));
            for url in urls.iter() {
                let ok = std::process::Command::new("curl")
                    .args(["-fsSL", "--max-time", "40", "-o"])
                    .arg(&tmp)
                    .arg(url)
                    .with_doh()
                    .no_console()
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                let len = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
                if ok && len > 512 && std::fs::rename(&tmp, &dest).is_ok() {
                    threats_updated = true;
                    break;
                }
            }
            let _ = std::fs::remove_file(&tmp);
        }
        if threats_updated {
            threats::reload();
        }

        if updated {
            let fresh = build_adblock_engine();
            if let Ok(mut guard) = adblock_engine().write() {
                *guard = fresh;
                println!("[Shield] Hot-reloaded EasyList + EasyPrivacy filter engine");
            }
        }
    });
}

fn matches_strict_third_party(
    request_url: &str,
    req_host: &str,
    page_host: Option<&str>,
) -> bool {
    let is_same_site = page_host
        .map(|ph| req_host == ph || host_matches_suffix(req_host, ph))
        .unwrap_or(false);
    if is_same_site {
        return false;
    }
    for suffix in STRICT_THIRD_PARTY_DOMAINS {
        if host_matches_suffix(req_host, suffix) {
            return true;
        }
    }
    let lower_url = request_url.to_lowercase();
    for pat in STRICT_THIRD_PARTY_PATHS {
        if lower_url.contains(pat) {
            return true;
        }
    }
    false
}

pub fn should_block_request_typed(
    request_url: &str,
    page_url: &str,
    resource_type: &str,
) -> bool {
    if resource_type == "main_frame" || !is_global_shield_enabled() {
        return false;
    }
    if !(request_url.starts_with("https://") || request_url.starts_with("http://")) {
        return false;
    }
    let page_host = extract_host_lower(page_url);
    if let Some(ref ph) = page_host {
        if !is_shield_enabled_for_host(ph) {
            return false;
        }
    }

    let Ok(req) = adblock::request::Request::new(request_url, page_url, resource_type, "GET") else {
        return false;
    };
    if let Ok(engine) = adblock_engine().read() {
        if engine.check_network_request(&req).should_block() {
            return true;
        }
    }

    // Strict mode extra third-party domain/path rules are not compiled into `adblock::Engine`.
    if STRICT_MODE.load(Ordering::Relaxed) {
        let req_host = if req.hostname.bytes().any(|b| b.is_ascii_uppercase()) {
            req.hostname.to_ascii_lowercase()
        } else {
            req.hostname
        };
        if matches_strict_third_party(request_url, &req_host, page_host.as_deref()) {
            return true;
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_blocks_known_ad_domains() {
        assert!(should_block_request(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            Some("example.com")
        ));
        assert!(should_block_request(
            "https://stats.g.doubleclick.net/r/collect",
            Some("github.com")
        ));
    }

    #[test]
    fn test_allows_normal_resources() {
        assert!(!should_block_request(
            "https://github.githubassets.com/assets/app.js",
            Some("github.com")
        ));
        assert!(!should_block_request(
            "https://fonts.googleapis.com/css2?family=Inter",
            Some("example.com")
        ));
    }

    #[test]
    fn test_per_site_shield_toggle() {
        set_shield_enabled_for_host("shield-test.example", false);
        assert!(!should_block_request(
            "https://doubleclick.net/ad.js",
            Some("shield-test.example")
        ));
        set_shield_enabled_for_host("shield-test.example", true);
        assert!(should_block_request(
            "https://doubleclick.net/ad.js",
            Some("shield-test.example")
        ));
    }

    #[test]
    fn test_adblock_engine_typed_subframe_and_script_blocking() {
        assert!(should_block_request_typed(
            "https://securepubads.g.doubleclick.net/tag/js/gpt.js",
            "https://news.example.com/",
            "script"
        ));
        assert!(should_block_request_typed(
            "https://cdn.taboola.com/libtrc/unip.html",
            "https://blog.example.com/",
            "sub_frame"
        ));
        assert!(!should_block_request_typed(
            "https://doubleclick.net/",
            "https://example.com/",
            "main_frame"
        ));
        assert!(!should_block_request_typed(
            "https://cdn.example.com/assets/main.js",
            "https://example.com/",
            "script"
        ));
    }

    #[test]
    fn test_engine_blocks_builtin_suffixes_and_url_patterns_without_linear_scan() {
        assert!(should_block_request_typed(
            "https://cdn.adsterra.com/script.js",
            "https://example.com/",
            "script"
        ));
        assert!(should_block_request_typed(
            "https://example.com/assets/ads.js",
            "https://example.com/",
            "script"
        ));
        assert!(should_block_request_typed(
            "https://other.example/click.php?id=123",
            "https://example.com/",
            "other"
        ));
        assert!(should_block_request(
            "https://metrics.hotjar.com/collect",
            None
        ));
    }

    #[test]
    fn test_strict_third_party_rules_intact() {
        assert!(matches_strict_third_party(
            "https://sentry.io/api/1/envelope/",
            "sentry.io",
            Some("example.com")
        ));
        assert!(matches_strict_third_party(
            "https://other.example/telemetry/ping",
            "other.example",
            Some("example.com")
        ));
        assert!(!matches_strict_third_party(
            "https://example.com/telemetry/ping",
            "example.com",
            Some("example.com")
        ));
        assert!(!matches_strict_third_party(
            "https://sub.example.com/beacon/v1",
            "sub.example.com",
            Some("example.com")
        ));
    }

    #[test]
    fn test_clear_tab_blocked_count_removes_entry() {
        let tab_id = 987_654_321;
        assert_eq!(record_blocked_for_tab(tab_id), 1);
        assert_eq!(tab_blocked_count(tab_id), 1);
        clear_tab_blocked_count(tab_id);
        assert_eq!(tab_blocked_count(tab_id), 0);
        let still_present = runtime()
            .read()
            .map(|rt| rt.tab_blocked_counts.contains_key(&tab_id))
            .unwrap_or(true);
        assert!(!still_present);
    }

    #[test]
    fn test_engine_dat_cache_roundtrip_invalidation_and_corrupt_fallback() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ixo_adblock_cache_test_{}_{}",
            std::process::id(),
            nanos
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let custom_path = dir.join("custom.txt");
        std::fs::write(&custom_path, "||custom-blocked-one.test^\n").unwrap();

        // 1. Cold build writes engine.dat + engine.dat.meta
        let (eng1, hit1) = load_or_build_adblock_engine_in(&dir);
        assert!(!hit1);
        assert!(dir.join(ENGINE_CACHE_FILE).is_file());
        assert!(dir.join(ENGINE_CACHE_META_FILE).is_file());
        let req1 = adblock::request::Request::new(
            "https://custom-blocked-one.test/a.js",
            "https://example.com/",
            "script",
            "GET",
        )
        .unwrap();
        assert!(eng1.check_network_request(&req1).should_block());

        // 2. Warm load deserializes from engine.dat cache hit
        let (eng2, hit2) = load_or_build_adblock_engine_in(&dir);
        assert!(hit2);
        assert!(eng2.check_network_request(&req1).should_block());

        // 3. Modifying custom.txt changes fingerprint -> auto-invalidates cache
        std::fs::write(
            &custom_path,
            "||custom-blocked-one.test^\n||custom-blocked-two.test^\n",
        )
        .unwrap();
        let (eng3, hit3) = load_or_build_adblock_engine_in(&dir);
        assert!(!hit3);
        let req2 = adblock::request::Request::new(
            "https://custom-blocked-two.test/b.js",
            "https://example.com/",
            "script",
            "GET",
        )
        .unwrap();
        assert!(eng3.check_network_request(&req2).should_block());

        // 4. Corrupt engine.dat falls back cleanly to text parsing and heals cache
        std::fs::write(dir.join(ENGINE_CACHE_FILE), b"corrupt-binary-garbage").unwrap();
        let (eng4, hit4) = load_or_build_adblock_engine_in(&dir);
        assert!(!hit4);
        assert!(eng4.check_network_request(&req2).should_block());

        // 5. Next load after healing is a valid cache hit again
        let (_eng5, hit5) = load_or_build_adblock_engine_in(&dir);
        assert!(hit5);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn youtube_stealth_surrogate_handles_baits_without_blocking_video_or_non_yt() {
        let yt = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";

        let ad_status = youtube_stealth_surrogate(
            "https://static.doubleclick.net/instream/ad_status.js",
            yt,
            "script",
        )
        .expect("ad_status.js should get 200 OK JS surrogate");
        assert_eq!(ad_status.mime, "application/javascript");
        assert!(std::str::from_utf8(ad_status.body)
            .unwrap()
            .contains("google_ad_status=1"));

        let adsbygoogle = youtube_stealth_surrogate(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            yt,
            "script",
        )
        .expect("adsbygoogle.js should get 200 OK JS surrogate");
        assert_eq!(adsbygoogle.mime, "application/javascript");
        assert!(std::str::from_utf8(adsbygoogle.body)
            .unwrap()
            .contains("adsbygoogle"));

        let pagead_id = youtube_stealth_surrogate(
            "https://googleads.g.doubleclick.net/pagead/id",
            yt,
            "xmlhttprequest",
        )
        .expect("pagead/id should get 200 OK JSON surrogate");
        assert_eq!(pagead_id.mime, "application/json");
        assert_eq!(pagead_id.body, b"{}");

        for url in [
            "https://www.youtube.com/pagead/interaction/?ai=1",
            "https://www.youtube.com/api/stats/ads?ns=yt",
            "https://www.youtube.com/ptracking?video_id=abc",
            "https://www.youtube.com/get_midroll_info?v=abc",
            "https://www.youtube.com/pcs/activeview?x=1",
            "https://www.google.com/pagead/lvz?evtid=abc",
            "https://www.google.co.id/pagead/lvz?evtid=abc",
        ] {
            assert!(
                youtube_stealth_surrogate(url, yt, "xmlhttprequest").is_some(),
                "expected stealth surrogate for {url}"
            );
        }

        // Normal YouTube video streams and API calls are never intercepted by surrogates.
        assert!(youtube_stealth_surrogate(
            "https://rr1---sn-abc.googlevideo.com/videoplayback?id=1",
            yt,
            "media"
        )
        .is_none());
        assert!(youtube_stealth_surrogate(
            "https://www.youtube.com/youtubei/v1/player",
            yt,
            "xmlhttprequest"
        )
        .is_none());

        // Non-YouTube pages continue normal hard-blocking (no YouTube surrogates).
        assert!(youtube_stealth_surrogate(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://example.com/article",
            "script"
        )
        .is_none());

        // Bait-sensitive `#masthead-ad` must not be hidden via CSS on YouTube.
        assert!(!COSMETIC_AD_HIDE_JS.contains("#masthead-ad"));
    }
}

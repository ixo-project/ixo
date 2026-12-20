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
        ytd-rich-grid-row, #contents.ytd-rich-grid-row {
            display: contents !important;
        }
        ytd-rich-item-renderer:has(ytd-ad-slot-renderer),
        ytd-rich-item-renderer:has(ytd-in-feed-ad-layout-renderer),
        ytd-rich-item-renderer:has(ytd-display-ad-renderer),
        ytd-rich-section-renderer:has(ytd-statement-banner-renderer),
        ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer,
        ytd-promoted-sparkles-web-renderer, ytd-promoted-video-renderer,
        ytd-search-pyv-renderer, ytd-banner-promo-renderer, #masthead-ad,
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
    let key = host.to_lowercase();
    runtime()
        .read()
        .map(|rt| !rt.disabled_hosts.contains(&key))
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

pub fn reset_tab_blocked_count(tab_id: u64) {
    if let Ok(mut rt) = runtime().write() {
        rt.tab_blocked_counts.insert(tab_id, 0);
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

fn build_adblock_engine() -> adblock::Engine {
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

    let filters_dir = crate::storage::data_dir().join("filters");
    for fname in ["easylist.txt", "easyprivacy.txt", "custom.txt"] {
        let fpath = filters_dir.join(fname);
        if let Ok(text) = std::fs::read_to_string(&fpath) {
            filter_set.add_filter_list(text, parse_opts);
        }
    }
    let engine = adblock::Engine::new_with_filter_set(filter_set);
    crate::ui::app::trim_process_heap();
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

pub fn should_block_request_typed(
    request_url: &str,
    page_url: &str,
    resource_type: &str,
) -> bool {
    if resource_type == "main_frame" || !is_global_shield_enabled() {
        return false;
    }
    let page_host = extract_host_lower(page_url);
    if let Some(ref ph) = page_host {
        if !is_shield_enabled_for_host(ph) {
            return false;
        }
    }
    let Some(req_host) = extract_host_lower(request_url) else {
        return false;
    };

    if let Ok(req) = adblock::request::Request::new(request_url, page_url, resource_type, "GET") {
        if let Ok(engine) = adblock_engine().read() {
            if engine.check_network_request(&req).should_block() {
                return true;
            }
        }
    }

    let is_same_site = page_host
        .as_deref()
        .map(|ph| {
            let ph_l = ph.to_lowercase();
            req_host == ph_l || host_matches_suffix(&req_host, &ph_l)
        })
        .unwrap_or(false);

    if !is_same_site {
        for suffix in BLOCKED_HOST_SUFFIXES {
            if host_matches_suffix(&req_host, suffix) {
                return true;
            }
        }
        if STRICT_MODE.load(Ordering::Relaxed) {
            for suffix in STRICT_THIRD_PARTY_DOMAINS {
                if host_matches_suffix(&req_host, suffix) {
                    return true;
                }
            }
            let lower_url = request_url.to_lowercase();
            for pat in STRICT_THIRD_PARTY_PATHS {
                if lower_url.contains(pat) {
                    return true;
                }
            }
        }
    }

    let lower_url = request_url.to_lowercase();
    for pat in BLOCKED_URL_PATTERNS {
        if lower_url.contains(pat) {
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
}

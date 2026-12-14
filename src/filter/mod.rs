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
    if (window.__shoclawCosmeticInjected) return;
    window.__shoclawCosmeticInjected = true;
    const style = document.createElement('style');
    style.id = '__shoclaw_shield_css';
    style.textContent = `
        ins.adsbygoogle, [id^="google_ads_iframe"], [id^="div-gpt-ad"],
        .adsbygoogle, .ad-banner, .ad-container, .ad-slot, .ad-wrapper,
        .sponsored-content, [data-ad-slot], [data-google-query-id],
        ytd-ad-slot-renderer, ytd-banner-promo-renderer, #masthead-ad,
        .ytp-ad-overlay-container, .ytp-ad-text-overlay {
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
    if !is_global_shield_enabled() {
        return false;
    }
    if let Some(ph) = page_host {
        if !is_shield_enabled_for_host(ph) {
            return false;
        }
    }
    let Some(req_host) = extract_host_lower(request_url) else {
        return false;
    };
    // Never block first-party main host directly unless a specific ad path matches
    let is_same_site = page_host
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
}

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};

use super::data_dir;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionState {
    Ask,
    Allow,
    Block,
}

impl Default for PermissionState {
    fn default() -> Self {
        Self::Ask
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SitePermissionKind {
    Notifications,
    Camera,
    Microphone,
    Location,
    Clipboard,
    ScreenShare,
}

impl SitePermissionKind {
    pub const ALL: [SitePermissionKind; 5] = [
        SitePermissionKind::Notifications,
        SitePermissionKind::Camera,
        SitePermissionKind::Microphone,
        SitePermissionKind::Location,
        SitePermissionKind::Clipboard,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Notifications => "Send notifications",
            Self::Camera => "Use the camera",
            Self::Microphone => "Use the microphone",
            Self::Location => "Access your location",
            Self::Clipboard => "Read & write clipboard",
            Self::ScreenShare => "Share your screen",
        }
    }
}

fn default_true() -> bool {
    true
}

/// Extract a normalized lowercase host from an `http://` or `https://` URL.
pub fn host_from_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let after_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let authority = after_scheme.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next()?;
    let host = if host_port.starts_with('[') {
        host_port.split(']').next()?.trim_start_matches('[')
    } else {
        host_port.split(':').next()?
    };
    let host = host.trim().to_ascii_lowercase();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SitePref {
    #[serde(default = "default_true")]
    pub shield_enabled: bool,
    #[serde(default)]
    pub permissions: HashMap<SitePermissionKind, PermissionState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom_level: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pwa_prompt_dismissed_at: Option<u64>,
}

impl Default for SitePref {
    fn default() -> Self {
        Self {
            shield_enabled: true,
            permissions: HashMap::new(),
            zoom_level: None,
            pwa_prompt_dismissed_at: None,
        }
    }
}

impl SitePref {
    fn is_default(&self) -> bool {
        self.shield_enabled
            && self.permissions.is_empty()
            && self.zoom_level.is_none()
            && self.pwa_prompt_dismissed_at.is_none()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SitePrefsStore {
    pub sites: HashMap<String, SitePref>,
}

static SITE_PREFS_CACHE: OnceLock<RwLock<SitePrefsStore>> = OnceLock::new();
static SITE_PREFS_SAVE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn load_cached(cache: &OnceLock<RwLock<SitePrefsStore>>, path: &Path) -> SitePrefsStore {
    let lock = cache.get_or_init(|| RwLock::new(SitePrefsStore::load_from(path)));
    lock.read().unwrap_or_else(|e| e.into_inner()).clone()
}

fn save_cached(
    cache: &OnceLock<RwLock<SitePrefsStore>>,
    save_lock: &Mutex<()>,
    path: &Path,
    store: &SitePrefsStore,
) {
    let _save_guard = save_lock.lock().unwrap_or_else(|e| e.into_inner());
    let lock = cache.get_or_init(|| RwLock::new(store.clone()));
    {
        let mut guard = lock.write().unwrap_or_else(|e| e.into_inner());
        *guard = store.clone();
    }
    store.save_to(path);
}

impl SitePrefsStore {
    fn file_path() -> PathBuf {
        data_dir().join("site_prefs.json")
    }

    pub fn load() -> Self {
        load_cached(&SITE_PREFS_CACHE, &Self::file_path())
    }

    pub fn load_from(path: &Path) -> Self {
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(store) = serde_json::from_str::<SitePrefsStore>(&content) {
                return store;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let save_lock = SITE_PREFS_SAVE_LOCK.get_or_init(|| Mutex::new(()));
        save_cached(&SITE_PREFS_CACHE, save_lock, &Self::file_path(), self);
    }

    pub fn save_to(&self, path: &Path) {
        if let Ok(json) = serde_json::to_string_pretty(&self) {
            let _ = crate::storage::atomic_write(path, json.as_bytes());
        }
    }

    pub fn shield_enabled(&self, host: &str) -> bool {
        self.sites
            .get(&host.to_lowercase())
            .map(|p| p.shield_enabled)
            .unwrap_or(true)
    }

    pub fn set_shield_enabled(&mut self, host: &str, enabled: bool) {
        let entry = self.sites.entry(host.to_lowercase()).or_default();
        entry.shield_enabled = enabled;
        self.save();
    }

    pub fn permission(&self, host: &str, kind: SitePermissionKind) -> PermissionState {
        self.sites
            .get(&host.to_lowercase())
            .and_then(|p| p.permissions.get(&kind).copied())
            .unwrap_or(PermissionState::Ask)
    }

    pub fn set_permission(&mut self, host: &str, kind: SitePermissionKind, state: PermissionState) {
        let entry = self.sites.entry(host.to_lowercase()).or_default();
        if state == PermissionState::Ask {
            entry.permissions.remove(&kind);
        } else {
            entry.permissions.insert(kind, state);
        }
        self.save();
    }

    pub fn shield_disabled_hosts(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .sites
            .iter()
            .filter(|(_, pref)| !pref.shield_enabled)
            .map(|(h, _)| h.clone())
            .collect();
        out.sort();
        out
    }

    /// Returns the per-site zoom override if one is stored (non-zero), or `None`.
    pub fn zoom_level_override(&self, host: &str) -> Option<f64> {
        let key = host.trim().to_ascii_lowercase();
        if key.is_empty() {
            return None;
        }
        self.sites
            .get(&key)
            .and_then(|p| p.zoom_level)
            .filter(|z| z.is_finite() && z.abs() > 1e-6)
    }

    /// Returns the saved zoom level for `host`, falling back to `0.0`.
    pub fn zoom_level(&self, host: &str) -> f64 {
        self.zoom_level_override(host).unwrap_or(0.0)
    }

    fn update_zoom_level(&mut self, host: &str, zoom: f64) -> bool {
        let key = host.trim().to_ascii_lowercase();
        if key.is_empty() || !zoom.is_finite() {
            return false;
        }
        if zoom.abs() < 1e-6 {
            if let Some(entry) = self.sites.get_mut(&key) {
                if entry.zoom_level.take().is_some() {
                    if entry.is_default() {
                        self.sites.remove(&key);
                    }
                    return true;
                }
            }
            return false;
        }
        let entry = self.sites.entry(key).or_default();
        let changed = entry
            .zoom_level
            .map(|prev| (prev - zoom).abs() > 1e-9)
            .unwrap_or(true);
        if changed {
            entry.zoom_level = Some(zoom);
        }
        changed
    }

    /// Persist a per-site zoom level for `host`. Passing `0.0` clears the override.
    pub fn set_zoom_level(&mut self, host: &str, zoom: f64) {
        if self.update_zoom_level(host, zoom) {
            self.save();
        }
    }

    /// Returns `true` if the user previously dismissed the auto PWA install prompt for `host`.
    pub fn is_pwa_prompt_dismissed(&self, host: &str) -> bool {
        let key = host.trim().to_ascii_lowercase();
        if key.is_empty() {
            return false;
        }
        self.sites
            .get(&key)
            .and_then(|p| p.pwa_prompt_dismissed_at)
            .is_some()
    }

    fn update_pwa_prompt_dismissed(&mut self, host: &str, timestamp: Option<u64>) -> bool {
        let key = host.trim().to_ascii_lowercase();
        if key.is_empty() {
            return false;
        }
        match timestamp {
            Some(ts) => {
                let entry = self.sites.entry(key).or_default();
                if entry.pwa_prompt_dismissed_at == Some(ts) {
                    return false;
                }
                entry.pwa_prompt_dismissed_at = Some(ts);
                true
            }
            None => {
                if let Some(entry) = self.sites.get_mut(&key) {
                    if entry.pwa_prompt_dismissed_at.take().is_some() {
                        if entry.is_default() {
                            self.sites.remove(&key);
                        }
                        return true;
                    }
                }
                false
            }
        }
    }

    /// Records that the user dismissed the auto PWA install prompt for `host`.
    pub fn dismiss_pwa_prompt(&mut self, host: &str) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1)
            .max(1);
        if self.update_pwa_prompt_dismissed(host, Some(now)) {
            self.save();
        }
    }

    /// Resets the PWA auto-prompt dismissal for a single host (e.g. when clearing site data for a domain).
    pub fn clear_pwa_prompt_dismissal(&mut self, host: &str) {
        if self.update_pwa_prompt_dismissed(host, None) {
            self.save();
        }
    }

    fn clear_all_pwa_prompt_dismissals_in_memory(&mut self) -> bool {
        let mut changed = false;
        self.sites.retain(|_, pref| {
            if pref.pwa_prompt_dismissed_at.take().is_some() {
                changed = true;
            }
            !pref.is_default()
        });
        changed
    }

    /// Resets all stored PWA auto-prompt dismissals (e.g. on Clear History / Clear Cookies / Clear Cache).
    pub fn clear_all_pwa_prompt_dismissals(&mut self) {
        if self.clear_all_pwa_prompt_dismissals_in_memory() {
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_prefs_path(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "ixo_site_prefs_test_{}_{}_{}.json",
            tag,
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn zoom_level_defaults_to_zero_for_unknown_host() {
        let store = SitePrefsStore::default();
        assert_eq!(store.zoom_level("example.com"), 0.0);
        assert_eq!(store.zoom_level_override("example.com"), None);
        assert_eq!(store.zoom_level(""), 0.0);
    }

    #[test]
    fn zoom_level_persists_per_host_and_reloads_from_disk() {
        let path = temp_prefs_path("persist");
        let mut store = SitePrefsStore::default();
        assert!(store.update_zoom_level("GitHub.com", 1.5));
        assert!(store.update_zoom_level("docs.rs", -0.5));
        store.save_to(&path);

        let reloaded = SitePrefsStore::load_from(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(reloaded.zoom_level("github.com"), 1.5);
        assert_eq!(reloaded.zoom_level("GITHUB.COM"), 1.5);
        assert_eq!(reloaded.zoom_level("docs.rs"), -0.5);
        assert_eq!(reloaded.zoom_level("example.org"), 0.0);
    }

    #[test]
    fn zoom_level_reset_to_zero_clears_override_and_prunes_default_entry() {
        let path = temp_prefs_path("reset");
        let mut store = SitePrefsStore::default();
        assert!(store.update_zoom_level("example.com", 1.0));
        assert_eq!(store.zoom_level("example.com"), 1.0);
        assert!(store.sites.contains_key("example.com"));

        // Resetting to 0.0 removes zoom_level and prunes the now-default site entry.
        assert!(store.update_zoom_level("example.com", 0.0));
        assert_eq!(store.zoom_level("example.com"), 0.0);
        assert_eq!(store.zoom_level_override("example.com"), None);
        assert!(!store.sites.contains_key("example.com"));

        // Resetting an already-default host is a no-op.
        assert!(!store.update_zoom_level("example.com", 0.0));

        // When another preference exists, resetting zoom keeps the other pref and omits zoom_level in JSON.
        store.sites.entry("shield-off.test".to_string()).or_default().shield_enabled = false;
        assert!(store.update_zoom_level("shield-off.test", 0.5));
        assert!(store.update_zoom_level("shield-off.test", 0.0));
        assert!(store.sites.contains_key("shield-off.test"));
        assert!(!store.shield_enabled("shield-off.test"));
        assert_eq!(store.zoom_level("shield-off.test"), 0.0);

        store.save_to(&path);
        let raw = fs::read_to_string(&path).expect("saved json");
        let _ = fs::remove_file(&path);
        assert!(!raw.contains("zoom_level"));
    }

    #[test]
    fn legacy_json_without_zoom_level_deserializes_with_default_zero() {
        let legacy = r#"{"sites":{"example.com":{"shield_enabled":false,"permissions":{}}}}"#;
        let store: SitePrefsStore = serde_json::from_str(legacy).expect("deserialize legacy");
        assert!(!store.shield_enabled("example.com"));
        assert_eq!(store.zoom_level("example.com"), 0.0);
        assert_eq!(store.zoom_level_override("example.com"), None);
    }

    #[test]
    fn host_from_url_normalizes_http_and_ignores_internal_pages() {
        assert_eq!(
            host_from_url("https://GitHub.com:443/ixo/browser?tab=1"),
            Some("github.com".to_string())
        );
        assert_eq!(
            host_from_url("http://localhost:3000/app"),
            Some("localhost".to_string())
        );
        assert_eq!(
            host_from_url("https://user@Example.Org?foo=bar"),
            Some("example.org".to_string())
        );
        assert_eq!(host_from_url("ixo://settings"), None);
        assert_eq!(host_from_url("about:blank"), None);
        assert_eq!(host_from_url(""), None);
    }

    #[test]
    fn cached_site_prefs_serves_memory_clones_and_updates_atomically_on_save() {
        let path = temp_prefs_path("cached");
        let _ = fs::remove_file(&path);

        // Seed initial state on disk.
        let mut initial = SitePrefsStore::default();
        initial.sites.insert(
            "example.com".to_string(),
            SitePref {
                shield_enabled: false,
                permissions: HashMap::new(),
                zoom_level: Some(1.25),
                pwa_prompt_dismissed_at: None,
            },
        );
        initial.save_to(&path);

        let local_cache: OnceLock<RwLock<SitePrefsStore>> = OnceLock::new();
        let local_save_lock = Mutex::new(());

        // First load populates cache from disk.
        let first = load_cached(&local_cache, &path);
        assert!(!first.shield_enabled("example.com"));
        assert_eq!(first.zoom_level("example.com"), 1.25);

        // External disk overwrite does NOT cause cache to re-read JSON from disk.
        fs::write(&path, r#"{"sites":{}}"#).unwrap();
        let second = load_cached(&local_cache, &path);
        assert!(!second.shield_enabled("example.com"));
        assert_eq!(second.zoom_level("example.com"), 1.25);

        // Saving updates both in-memory cache and disk atomically.
        let mut updated = second;
        updated
            .sites
            .entry("docs.rs".to_string())
            .or_default()
            .permissions
            .insert(SitePermissionKind::Notifications, PermissionState::Allow);
        save_cached(&local_cache, &local_save_lock, &path, &updated);

        let third = load_cached(&local_cache, &path);
        assert_eq!(
            third.permission("docs.rs", SitePermissionKind::Notifications),
            PermissionState::Allow
        );

        let reloaded_disk = SitePrefsStore::load_from(&path);
        assert_eq!(
            reloaded_disk.permission("docs.rs", SitePermissionKind::Notifications),
            PermissionState::Allow
        );
        assert_eq!(reloaded_disk.zoom_level("example.com"), 1.25);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn pwa_prompt_dismissal_persists_and_clears_cleanly() {
        let path = temp_prefs_path("pwa_dismiss");
        let mut store = SitePrefsStore::default();
        assert!(!store.is_pwa_prompt_dismissed("app.example.com"));

        assert!(store.update_pwa_prompt_dismissed("App.Example.com", Some(1_700_000_000)));
        assert!(store.update_pwa_prompt_dismissed("shield.test", Some(1_700_000_001)));
        store
            .sites
            .entry("shield.test".to_string())
            .or_default()
            .shield_enabled = false;
        store.save_to(&path);

        let mut reloaded = SitePrefsStore::load_from(&path);
        let _ = fs::remove_file(&path);
        assert!(reloaded.is_pwa_prompt_dismissed("app.example.com"));
        assert!(reloaded.is_pwa_prompt_dismissed("SHIELD.TEST"));

        // Per-host clear removes the entry completely when it has no other overrides.
        assert!(reloaded.update_pwa_prompt_dismissed("app.example.com", None));
        assert!(!reloaded.is_pwa_prompt_dismissed("app.example.com"));
        assert!(!reloaded.sites.contains_key("app.example.com"));

        // Clear-all clears remaining dismissals while preserving non-default shield prefs.
        assert!(reloaded.clear_all_pwa_prompt_dismissals_in_memory());
        assert!(!reloaded.is_pwa_prompt_dismissed("shield.test"));
        assert!(!reloaded.shield_enabled("shield.test"));
        assert!(!reloaded.clear_all_pwa_prompt_dismissals_in_memory());
    }
}

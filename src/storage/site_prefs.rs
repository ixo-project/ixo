use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SitePref {
    #[serde(default = "default_true")]
    pub shield_enabled: bool,
    #[serde(default)]
    pub permissions: HashMap<SitePermissionKind, PermissionState>,
}

impl Default for SitePref {
    fn default() -> Self {
        Self {
            shield_enabled: true,
            permissions: HashMap::new(),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SitePrefsStore {
    pub sites: HashMap<String, SitePref>,
}

impl SitePrefsStore {
    fn file_path() -> PathBuf {
        data_dir().join("site_prefs.json")
    }

    pub fn load() -> Self {
        let path = Self::file_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(store) = serde_json::from_str::<SitePrefsStore>(&content) {
                return store;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::file_path();
        if let Ok(json) = serde_json::to_string_pretty(&self) {
            let _ = crate::storage::atomic_write(&path, json.as_bytes());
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
}

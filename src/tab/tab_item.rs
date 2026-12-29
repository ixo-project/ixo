use std::fmt;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::engine::CefTabHandle;

pub const DEFAULT_WORKSPACE_ID: &str = "default";

pub fn default_workspace_id() -> String {
    DEFAULT_WORKSPACE_ID.to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    #[serde(default = "default_workspace_color")]
    pub color_hex: String,
    #[serde(default = "default_workspace_icon")]
    pub icon: String,
    #[serde(default)]
    pub theme_override: Option<String>,
    #[serde(default)]
    pub wallpaper_override: Option<String>,
}

fn default_workspace_color() -> String {
    "#f97316".to_string()
}

fn default_workspace_icon() -> String {
    "compass".to_string()
}

pub fn default_workspaces() -> Vec<Workspace> {
    let presets = [
        (DEFAULT_WORKSPACE_ID, "Personal", "#f97316", "compass"),
        ("work", "Work", "#3b82f6", "terminal"),
        ("ws-3", "Study", "#10b981", "book"),
        ("ws-4", "Gaming", "#a855f7", "gamepad"),
        ("ws-5", "Media", "#ec4899", "play"),
        ("ws-6", "Dev", "#06b6d4", "code"),
        ("ws-7", "Research", "#eab308", "flask"),
        ("ws-8", "Social", "#f43f5e", "chat"),
        ("ws-9", "Lab", "#84cc16", "rocket"),
    ];
    presets
        .into_iter()
        .map(|(id, name, color, icon)| Workspace {
            id: id.to_string(),
            name: name.to_string(),
            color_hex: color.to_string(),
            icon: icon.to_string(),
            theme_override: None,
            wallpaper_override: None,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabLoadError {
    pub url: String,
    pub code: String,
    pub detail: String,
    pub is_crash: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabState {
    Active,
    Idle,
    Sleeping,
}

pub struct Tab {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub state: TabState,
    pub scroll_pos: (i32, i32),
    pub is_pinned: bool,
    pub is_audio_playing: bool,
    pub is_muted: bool,
    pub is_loading: bool,
    pub mem_bytes: u64,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub last_accessed: Instant,
    pub webview: Option<CefTabHandle>,
    pub container_id: Option<String>,
    pub workspace_id: String,
    pub keep_awake_session: bool,
    pub typing_chars: u8,
    pub active_work_at: Option<Instant>,
    pub is_frozen: bool,
    pub hidden_since: Option<Instant>,
    pub load_error: Option<TabLoadError>,
}

impl fmt::Debug for Tab {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tab")
            .field("id", &self.id)
            .field("title", &self.title)
            .field("url", &self.url)
            .field("state", &self.state)
            .field("scroll_pos", &self.scroll_pos)
            .field("is_pinned", &self.is_pinned)
            .field("is_audio_playing", &self.is_audio_playing)
            .field("keep_awake_session", &self.keep_awake_session)
            .field("is_frozen", &self.is_frozen)
            .field("has_hidden_since", &self.hidden_since.is_some())
            .field("has_webview", &self.webview.is_some())
            .finish()
    }
}

impl Tab {
    pub fn new(id: u64, url: impl Into<String>) -> Self {
        let url = url.into();
        Self {
            id,
            title: url.clone(),
            url,
            state: TabState::Active,
            scroll_pos: (0, 0),
            is_pinned: false,
            is_audio_playing: false,
            is_muted: false,
            is_loading: false,
            mem_bytes: 0,
            can_go_back: false,
            can_go_forward: false,
            last_accessed: Instant::now(),
            webview: None,
            container_id: None,
            workspace_id: default_workspace_id(),
            keep_awake_session: false,
            typing_chars: 0,
            active_work_at: None,
            is_frozen: false,
            hidden_since: None,
            load_error: None,
        }
    }

    pub fn note_typed_char(&mut self) {
        let now = Instant::now();
        self.last_accessed = now;
        self.typing_chars = self.typing_chars.saturating_add(1);
        if self.typing_chars >= 5 {
            self.active_work_at = Some(now);
        }
    }

    pub fn clear_active_work(&mut self) {
        self.typing_chars = 0;
        self.active_work_at = None;
    }

    pub fn has_active_work_grace(&self, now: Instant, grace_secs: u64) -> bool {
        self.active_work_at
            .is_some_and(|t| now.saturating_duration_since(t).as_secs() < grace_secs)
    }

    pub fn mark_active(&mut self) {
        self.state = TabState::Active;
        self.is_frozen = false;
        self.hidden_since = None;
        self.last_accessed = Instant::now();
    }

    /// The tab stops being the one in front. Its idle time starts now: the time it was in
    /// front counts as use, so the tab just left is not the first to fall asleep.
    pub fn mark_idle(&mut self) {
        if self.state == TabState::Active {
            self.state = TabState::Idle;
            let now = Instant::now();
            self.last_accessed = now;
            if self.hidden_since.is_none() {
                self.hidden_since = Some(now);
            }
        }
    }

    pub fn mark_sleeping(&mut self) {
        self.state = TabState::Sleeping;
        self.is_loading = false;
        self.is_audio_playing = false;
        self.can_go_back = false;
        self.can_go_forward = false;
        self.is_frozen = false;
        self.hidden_since = None;
        self.load_error = None;
        self.clear_active_work();
        self.webview = None;
        crate::ui::viewport::evict_gpu_tab(self.id);
    }

    pub fn is_sleeping(&self) -> bool {
        self.state == TabState::Sleeping
    }

    pub fn can_hibernate(&self) -> bool {
        // Pinned tabs, audio-playing tabs, or session keep-awake tabs must never hibernate
        !self.is_pinned
            && !self.is_audio_playing
            && !self.keep_awake_session
            && self.state != TabState::Active
    }

    pub fn attach_webview(&mut self, webview: CefTabHandle) {
        self.webview = Some(webview);
        self.state = TabState::Active;
        self.is_frozen = false;
        self.hidden_since = None;
        self.last_accessed = Instant::now();
    }

    pub fn detach_webview(&mut self) {
        self.mark_sleeping();
    }
}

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
}

fn default_workspace_color() -> String {
    "#f97316".to_string()
}

fn default_workspace_icon() -> String {
    "home".to_string()
}

pub fn default_workspaces() -> Vec<Workspace> {
    vec![
        Workspace {
            id: DEFAULT_WORKSPACE_ID.to_string(),
            name: "Personal".to_string(),
            color_hex: "#f97316".to_string(),
            icon: "home".to_string(),
        },
        Workspace {
            id: "work".to_string(),
            name: "Work".to_string(),
            color_hex: "#3b82f6".to_string(),
            icon: "briefcase".to_string(),
        },
    ]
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
        }
    }

    pub fn mark_active(&mut self) {
        self.state = TabState::Active;
        self.last_accessed = Instant::now();
    }

    pub fn mark_idle(&mut self) {
        if self.state == TabState::Active {
            self.state = TabState::Idle;
        }
    }

    pub fn mark_sleeping(&mut self) {
        self.state = TabState::Sleeping;
        self.is_loading = false;
        self.is_audio_playing = false;
        self.can_go_back = false;
        self.can_go_forward = false;
        self.webview = None;
    }

    pub fn is_sleeping(&self) -> bool {
        self.state == TabState::Sleeping
    }

    pub fn can_hibernate(&self) -> bool {
        // Pinned tabs or tabs actively playing audio must never hibernate
        !self.is_pinned && !self.is_audio_playing && self.state != TabState::Active
    }

    pub fn attach_webview(&mut self, webview: CefTabHandle) {
        self.webview = Some(webview);
        self.state = TabState::Active;
        self.last_accessed = Instant::now();
    }

    pub fn detach_webview(&mut self) {
        self.mark_sleeping();
    }
}

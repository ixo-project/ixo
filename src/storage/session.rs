use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use super::data_dir;
use crate::tab::{default_workspace_id, Workspace};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTab {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default = "default_workspace_id")]
    pub workspace_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionState {
    #[serde(default)]
    pub tabs: Vec<SessionTab>,
    #[serde(default)]
    pub active_index: usize,
    #[serde(default)]
    pub closed_tabs: Vec<String>,
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
    #[serde(default = "default_workspace_id")]
    pub active_workspace_id: String,
    #[serde(default)]
    pub window_width: Option<f32>,
    #[serde(default)]
    pub window_height: Option<f32>,
    #[serde(default)]
    pub window_maximized: bool,
}

impl SessionState {
    fn file_path() -> PathBuf {
        data_dir().join("session.json")
    }

    pub fn load_raw() -> Option<Self> {
        let content = fs::read_to_string(Self::file_path()).ok()?;
        serde_json::from_str::<SessionState>(&content).ok()
    }

    pub fn load() -> Option<Self> {
        let state = Self::load_raw()?;
        if state.tabs.is_empty() {
            None
        } else {
            Some(state)
        }
    }

    pub fn save_to_path_if_allowed(&self, path: &std::path::Path, is_private: bool) {
        if is_private {
            return;
        }
        let tmp = path.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            if fs::write(&tmp, &json).is_ok() {
                if fs::rename(&tmp, path).is_err() {
                    let _ = fs::write(path, &json);
                    let _ = fs::remove_file(&tmp);
                }
            }
        }
    }

    pub fn save(&self) {
        self.save_to_path_if_allowed(&Self::file_path(), super::is_private_mode());
    }
}

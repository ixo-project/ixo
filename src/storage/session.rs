use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use super::data_dir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTab {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub is_pinned: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionState {
    pub tabs: Vec<SessionTab>,
    pub active_index: usize,
}

impl SessionState {
    fn file_path() -> PathBuf {
        data_dir().join("session.json")
    }

    pub fn load() -> Option<Self> {
        let content = fs::read_to_string(Self::file_path()).ok()?;
        let state = serde_json::from_str::<SessionState>(&content).ok()?;
        if state.tabs.is_empty() {
            None
        } else {
            Some(state)
        }
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(Self::file_path(), json);
        }
    }
}

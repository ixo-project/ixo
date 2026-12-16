use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use super::data_dir;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadStatus {
    InProgress,
    Paused,
    Completed,
    Canceled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadEntry {
    pub id: u64,
    pub filename: String,
    pub url: String,
    pub destination: String,
    pub progress: f64,
    pub received_bytes: u64,
    #[serde(default)]
    pub total_bytes: u64,
    #[serde(default)]
    pub speed_bytes_per_sec: u64,
    pub status: DownloadStatus,
    pub started_at: String,
    #[serde(default)]
    pub is_turbo: bool,
    #[serde(default)]
    pub turbo_segments: u8,
    #[serde(default)]
    pub segment_progress: Vec<f32>,
}

#[derive(Debug, Default)]
pub struct DownloadStore {
    pub entries: Vec<DownloadEntry>,
    next_id: u64,
}

impl DownloadStore {
    fn file_path() -> PathBuf {
        data_dir().join("downloads.json")
    }

    pub fn load() -> Self {
        let path = Self::file_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(entries) = serde_json::from_str::<Vec<DownloadEntry>>(&content) {
                let next_id = entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
                return Self { entries, next_id };
            }
        }
        Self {
            entries: Vec::new(),
            next_id: 1,
        }
    }

    pub fn save(&self) {
        let path = Self::file_path();
        if let Ok(json) = serde_json::to_string(&self.entries) {
            std::thread::spawn(move || {
                let _ = fs::write(path, json);
            });
        }
    }

    pub fn allocate_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }

    pub fn upsert(&mut self, entry: DownloadEntry) {
        if let Some(existing) = self.entries.iter_mut().find(|e| e.id == entry.id) {
            *existing = entry;
        } else {
            self.entries.insert(0, entry);
        }
        if self.entries.len() > 200 {
            self.entries.truncate(200);
        }
        self.save();
    }

    pub fn active_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.status == DownloadStatus::InProgress)
            .count()
    }

    pub fn mark_canceled(&mut self, id: u64) {
        if let Some(existing) = self.entries.iter_mut().find(|e| e.id == id) {
            existing.status = DownloadStatus::Canceled;
            existing.speed_bytes_per_sec = 0;
            self.save();
        }
    }

    pub fn remove_entry(&mut self, id: u64) {
        self.entries.retain(|e| e.id != id);
        self.save();
    }

    pub fn clear_completed(&mut self) {
        self.entries.retain(|e| {
            matches!(
                e.status,
                DownloadStatus::InProgress | DownloadStatus::Paused
            )
        });
        self.save();
    }
}

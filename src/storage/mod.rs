use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
    pub visited_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadStatus {
    InProgress,
    Completed,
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
    pub status: DownloadStatus,
    pub started_at: String,
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("shoclaw");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn downloads_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = home.join("Downloads");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

#[derive(Debug, Default)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
}

impl HistoryStore {
    fn file_path() -> PathBuf {
        data_dir().join("history.json")
    }

    pub fn load() -> Self {
        let path = Self::file_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(entries) = serde_json::from_str::<Vec<HistoryEntry>>(&content) {
                return Self { entries };
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::file_path();
        if let Ok(json) = serde_json::to_string_pretty(&self.entries) {
            let _ = fs::write(path, json);
        }
    }

    pub fn record(&mut self, title: String, url: String, visited_at: String) {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return;
        }
        // Avoid duplicate consecutive entries for the same URL
        if let Some(first) = self.entries.first_mut() {
            if first.url == url {
                if !title.is_empty() && title != url {
                    first.title = title;
                }
                first.visited_at = visited_at;
                self.save();
                return;
            }
        }
        let clean_title = if title.is_empty() { url.clone() } else { title };
        self.entries.insert(
            0,
            HistoryEntry {
                title: clean_title,
                url,
                visited_at,
            },
        );
        if self.entries.len() > 500 {
            self.entries.truncate(500);
        }
        self.save();
    }

    pub fn update_title_for_url(&mut self, url: &str, title: &str) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.url == url) {
            entry.title = title.to_string();
            self.save();
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.save();
    }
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
        if let Ok(json) = serde_json::to_string_pretty(&self.entries) {
            let _ = fs::write(path, json);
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

    pub fn clear_completed(&mut self) {
        self.entries
            .retain(|e| e.status == DownloadStatus::InProgress);
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn test_history_ignores_internal_urls() {
        let mut store = HistoryStore::default();
        store.record("New Tab".into(), "shoclaw://start".into(), "19:50".into());
        assert!(store.entries.is_empty());
    }
}

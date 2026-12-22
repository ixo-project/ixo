use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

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
    last_progress_save: Option<Instant>,
}

fn reconcile_stale_entries(entries: &mut [DownloadEntry]) -> bool {
    let mut changed = false;
    for entry in entries.iter_mut() {
        if entry.status == DownloadStatus::InProgress {
            entry.speed_bytes_per_sec = 0;
            let dest_len = fs::metadata(&entry.destination).ok().map(|m| m.len());
            let completed_on_disk = dest_len
                .map(|len| {
                    (entry.total_bytes > 0 && len >= entry.total_bytes)
                        || (entry.progress >= 0.999 && len > 0)
                })
                .unwrap_or(false);
            if completed_on_disk {
                entry.status = DownloadStatus::Completed;
                entry.progress = 1.0;
                if let Some(len) = dest_len {
                    entry.received_bytes = entry.received_bytes.max(len);
                }
            } else {
                entry.status = DownloadStatus::Failed;
            }
            changed = true;
        }
    }
    changed
}

impl DownloadStore {
    fn file_path() -> PathBuf {
        data_dir().join("downloads.json")
    }

    pub fn load() -> Self {
        if super::is_private_mode() {
            return Self {
                entries: Vec::new(),
                next_id: 1,
                last_progress_save: None,
            };
        }
        let path = Self::file_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(mut entries) = serde_json::from_str::<Vec<DownloadEntry>>(&content) {
                let changed = reconcile_stale_entries(&mut entries);
                let next_id = entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
                let store = Self {
                    entries,
                    next_id,
                    last_progress_save: None,
                };
                if changed {
                    store.save();
                }
                return store;
            }
        }
        Self {
            entries: Vec::new(),
            next_id: 1,
            last_progress_save: None,
        }
    }

    pub fn save(&self) {
        if super::is_private_mode() {
            return;
        }
        let path = Self::file_path();
        let tmp = path.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_string(&self.entries) {
            if fs::write(&tmp, &json).is_ok() {
                if fs::rename(&tmp, &path).is_err() {
                    let _ = fs::write(&path, &json);
                    let _ = fs::remove_file(&tmp);
                }
            }
        }
    }

    pub fn allocate_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }

    pub fn upsert(&mut self, entry: DownloadEntry) {
        let is_in_progress = entry.status == DownloadStatus::InProgress;
        let prev_status = self
            .entries
            .iter()
            .find(|e| e.id == entry.id)
            .map(|e| e.status.clone());
        if let Some(existing) = self.entries.iter_mut().find(|e| e.id == entry.id) {
            *existing = entry;
        } else {
            self.entries.insert(0, entry);
        }
        if self.entries.len() > 200 {
            self.entries.truncate(200);
        }
        let status_changed = prev_status.as_ref() != Some(&DownloadStatus::InProgress) || !is_in_progress;
        let due_for_progress_flush = self
            .last_progress_save
            .map(|t| t.elapsed().as_millis() >= 1000)
            .unwrap_or(true);
        if status_changed || due_for_progress_flush {
            self.last_progress_save = Some(Instant::now());
            self.save();
        }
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

    pub fn mark_paused(&mut self, id: u64) {
        if let Some(existing) = self.entries.iter_mut().find(|e| e.id == id) {
            if existing.status == DownloadStatus::InProgress {
                existing.status = DownloadStatus::Paused;
                existing.speed_bytes_per_sec = 0;
                self.save();
            }
        }
    }

    pub fn mark_resumed(&mut self, id: u64) {
        if let Some(existing) = self.entries.iter_mut().find(|e| e.id == id) {
            if existing.status == DownloadStatus::Paused {
                existing.status = DownloadStatus::InProgress;
                self.save();
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reconcile_stale_downloads_promotes_finished_and_fails_incomplete() {
        let dir = std::env::temp_dir().join(format!("ixo-dl-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let done_path = dir.join("done.bin");
        fs::write(&done_path, vec![0u8; 1024]).unwrap();
        let missing_path = dir.join("missing.bin");

        let mut entries = vec![
            DownloadEntry {
                id: 1,
                filename: "done.bin".into(),
                url: "https://example.com/done.bin".into(),
                destination: done_path.to_string_lossy().into(),
                progress: 1.0,
                received_bytes: 1024,
                total_bytes: 1024,
                speed_bytes_per_sec: 5000,
                status: DownloadStatus::InProgress,
                started_at: "12:00".into(),
                is_turbo: false,
                turbo_segments: 0,
                segment_progress: vec![],
            },
            DownloadEntry {
                id: 2,
                filename: "missing.bin".into(),
                url: "https://example.com/missing.bin".into(),
                destination: missing_path.to_string_lossy().into(),
                progress: 0.5,
                received_bytes: 512,
                total_bytes: 1024,
                speed_bytes_per_sec: 5000,
                status: DownloadStatus::InProgress,
                started_at: "12:01".into(),
                is_turbo: false,
                turbo_segments: 0,
                segment_progress: vec![],
            },
        ];

        assert!(reconcile_stale_entries(&mut entries));
        assert_eq!(entries[0].status, DownloadStatus::Completed);
        assert_eq!(entries[0].speed_bytes_per_sec, 0);
        assert_eq!(entries[1].status, DownloadStatus::Failed);
        assert_eq!(entries[1].speed_bytes_per_sec, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::params;

use super::{data_dir, db};

fn default_history_date() -> String {
    "Today".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
    pub visited_at: String,
    #[serde(default = "default_history_date")]
    pub visited_date: String,
}

#[derive(Debug, Default)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
    db_path: Option<PathBuf>,
}

impl HistoryStore {
    fn legacy_file_path() -> PathBuf {
        data_dir().join("history.json")
    }

    pub fn in_memory() -> Self {
        Self {
            entries: Vec::new(),
            db_path: None,
        }
    }

    pub fn load() -> Self {
        if super::is_private_mode() {
            return Self::in_memory();
        }
        Self::load_from_path(db::default_db_path(), Some(Self::legacy_file_path()))
    }

    pub fn load_from_path(db_path: PathBuf, legacy_json: Option<PathBuf>) -> Self {
        let mut entries = Self::read_from_sqlite(&db_path).unwrap_or_default();

        if entries.is_empty() {
            if let Some(ref legacy_path) = legacy_json {
                if legacy_path.exists() {
                    if let Ok(content) = fs::read_to_string(legacy_path) {
                        if let Ok(legacy_entries) =
                            serde_json::from_str::<Vec<HistoryEntry>>(&content)
                        {
                            let count = legacy_entries.len();
                            entries = legacy_entries;
                            if Self::write_to_sqlite(&db_path, &entries).is_ok() {
                                let backup = legacy_path.with_extension("json.migrated");
                                let _ = fs::rename(legacy_path, backup);
                                println!(
                                    "[Storage] Migrated {} history entries from history.json to SQLite",
                                    count
                                );
                            }
                        }
                    }
                }
            }
        }

        Self {
            entries,
            db_path: Some(db_path),
        }
    }

    fn read_from_sqlite(db_path: &Path) -> rusqlite::Result<Vec<HistoryEntry>> {
        let conn = db::open_at(db_path)?;
        let mut stmt = conn.prepare(
            "SELECT title, url, visited_at, visited_date FROM history ORDER BY seq ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(HistoryEntry {
                title: row.get(0)?,
                url: row.get(1)?,
                visited_at: row.get(2)?,
                visited_date: row.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for item in rows.flatten() {
            out.push(item);
        }
        Ok(out)
    }

    fn write_to_sqlite(db_path: &Path, entries: &[HistoryEntry]) -> rusqlite::Result<()> {
        let _guard = db::write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut conn = db::open_at(db_path)?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM history", [])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO history (seq, title, url, visited_at, visited_date)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (seq, e) in entries.iter().enumerate() {
                stmt.execute(params![
                    seq as i64,
                    &e.title,
                    &e.url,
                    &e.visited_at,
                    &e.visited_date
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn save(&self) {
        if super::is_private_mode() {
            return;
        }
        let Some(path) = self.db_path.clone() else {
            return;
        };
        let entries = self.entries.clone();
        std::thread::spawn(move || {
            if let Err(err) = Self::write_to_sqlite(&path, &entries) {
                eprintln!("[Storage] Failed to save history to SQLite: {}", err);
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn save_sync(&self) {
        if let Some(ref path) = self.db_path {
            let _ = Self::write_to_sqlite(path, &self.entries);
        }
    }

    pub fn record(&mut self, title: String, url: String, visited_at: String, visited_date: String) {
        if super::is_private_mode() {
            return;
        }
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
                first.visited_date = visited_date;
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
                visited_date,
            },
        );
        if self.entries.len() > 2000 {
            self.entries.truncate(2000);
        }
        self.save();
    }

    pub fn update_title_for_url(&mut self, url: &str, title: &str) {
        if super::is_private_mode() {
            return;
        }
        if let Some(entry) = self.entries.iter_mut().find(|e| e.url == url) {
            entry.title = title.to_string();
            self.save();
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.save();
    }

    pub fn remove_for_host(&mut self, host: &str) {
        let host_l = host.trim().to_lowercase();
        if host_l.is_empty() {
            return;
        }
        self.entries.retain(|e| !e.url.to_lowercase().contains(&host_l));
        self.save();
    }
}

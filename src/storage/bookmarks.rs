use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::params;

use super::{data_dir, db};

pub const ROOT_BOOKMARK_FOLDERS: [&str; 3] =
    ["Bookmarks Toolbar", "Bookmarks Menu", "Other Bookmarks"];

fn default_bookmark_folder() -> String {
    "Bookmarks Toolbar".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookmarkEntry {
    pub title: String,
    pub url: String,
    #[serde(default = "default_bookmark_folder")]
    pub folder: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub created_at: String,
}

impl BookmarkEntry {
    pub fn is_separator(&self) -> bool {
        self.url.starts_with("shoclaw://separator")
    }
}

#[derive(Debug, Default)]
pub struct BookmarkStore {
    pub entries: Vec<BookmarkEntry>,
    pub folders: Vec<String>,
    db_path: Option<PathBuf>,
}

impl BookmarkStore {
    fn legacy_file_path() -> PathBuf {
        data_dir().join("bookmarks.json")
    }

    fn legacy_folders_path() -> PathBuf {
        data_dir().join("bookmark_folders.json")
    }

    pub fn load() -> Self {
        Self::load_from_path(
            db::default_db_path(),
            Some(Self::legacy_file_path()),
            Some(Self::legacy_folders_path()),
        )
    }

    pub fn load_from_path(
        db_path: PathBuf,
        legacy_bookmarks: Option<PathBuf>,
        legacy_folders: Option<PathBuf>,
    ) -> Self {
        let (mut entries, mut folders) = Self::read_from_sqlite(&db_path).unwrap_or_default();

        let mut migrated = false;
        if entries.is_empty() {
            if let Some(ref bm_path) = legacy_bookmarks {
                if bm_path.exists() {
                    if let Ok(content) = fs::read_to_string(bm_path) {
                        if let Ok(legacy_bm) =
                            serde_json::from_str::<Vec<BookmarkEntry>>(&content)
                        {
                            entries = legacy_bm;
                            migrated = true;
                        }
                    }
                }
            }
        }
        if folders.is_empty() {
            if let Some(ref f_path) = legacy_folders {
                if f_path.exists() {
                    if let Ok(content) = fs::read_to_string(f_path) {
                        if let Ok(legacy_f) = serde_json::from_str::<Vec<String>>(&content) {
                            folders = legacy_f;
                            migrated = true;
                        }
                    }
                }
            }
        }

        if migrated && Self::write_all_to_sqlite(&db_path, &entries, &folders).is_ok() {
            if let Some(ref bm_path) = legacy_bookmarks {
                if bm_path.exists() {
                    let _ = fs::rename(bm_path, bm_path.with_extension("json.migrated"));
                }
            }
            if let Some(ref f_path) = legacy_folders {
                if f_path.exists() {
                    let _ = fs::rename(f_path, f_path.with_extension("json.migrated"));
                }
            }
            println!(
                "[Storage] Migrated {} bookmarks & {} folders to SQLite",
                entries.len(),
                folders.len()
            );
        }

        Self {
            entries,
            folders,
            db_path: Some(db_path),
        }
    }

    fn read_from_sqlite(db_path: &Path) -> rusqlite::Result<(Vec<BookmarkEntry>, Vec<String>)> {
        let conn = db::open_at(db_path)?;
        let mut entries = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT title, url, folder, tags_json, created_at FROM bookmarks ORDER BY seq ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                let tags_json: String = row.get(3)?;
                let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
                Ok(BookmarkEntry {
                    title: row.get(0)?,
                    url: row.get(1)?,
                    folder: row.get(2)?,
                    tags,
                    created_at: row.get(4)?,
                })
            })?;
            for item in rows.flatten() {
                entries.push(item);
            }
        }

        let mut folders = Vec::new();
        {
            let mut stmt =
                conn.prepare("SELECT path FROM bookmark_folders ORDER BY seq ASC")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            for item in rows.flatten() {
                folders.push(item);
            }
        }

        Ok((entries, folders))
    }

    fn write_entries_to_sqlite(db_path: &Path, entries: &[BookmarkEntry]) -> rusqlite::Result<()> {
        let _guard = db::write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut conn = db::open_at(db_path)?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM bookmarks", [])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO bookmarks (seq, title, url, folder, tags_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (seq, e) in entries.iter().enumerate() {
                let tags_json = serde_json::to_string(&e.tags).unwrap_or_else(|_| "[]".into());
                stmt.execute(params![
                    seq as i64,
                    &e.title,
                    &e.url,
                    &e.folder,
                    &tags_json,
                    &e.created_at
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn write_folders_to_sqlite(db_path: &Path, folders: &[String]) -> rusqlite::Result<()> {
        let _guard = db::write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut conn = db::open_at(db_path)?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM bookmark_folders", [])?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO bookmark_folders (seq, path) VALUES (?1, ?2)",
            )?;
            for (seq, f) in folders.iter().enumerate() {
                stmt.execute(params![seq as i64, f])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn write_all_to_sqlite(
        db_path: &Path,
        entries: &[BookmarkEntry],
        folders: &[String],
    ) -> rusqlite::Result<()> {
        Self::write_entries_to_sqlite(db_path, entries)?;
        Self::write_folders_to_sqlite(db_path, folders)?;
        Ok(())
    }

    pub fn save(&self) {
        let Some(path) = self.db_path.clone() else {
            return;
        };
        let entries = self.entries.clone();
        std::thread::spawn(move || {
            if let Err(err) = Self::write_entries_to_sqlite(&path, &entries) {
                eprintln!("[Storage] Failed to save bookmarks to SQLite: {}", err);
            }
        });
    }

    pub fn save_folders(&self) {
        let Some(path) = self.db_path.clone() else {
            return;
        };
        let folders = self.folders.clone();
        std::thread::spawn(move || {
            if let Err(err) = Self::write_folders_to_sqlite(&path, &folders) {
                eprintln!("[Storage] Failed to save bookmark folders to SQLite: {}", err);
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn save_sync(&self) {
        if let Some(ref path) = self.db_path {
            let _ = Self::write_all_to_sqlite(path, &self.entries, &self.folders);
        }
    }

    pub fn folder_display_name(path: &str) -> &str {
        path.rsplit('/').next().unwrap_or(path)
    }

    pub fn folder_parent(path: &str) -> Option<&str> {
        path.rsplit_once('/').map(|(p, _)| p)
    }

    pub fn all_folders(&self) -> Vec<String> {
        let mut custom: Vec<String> = self
            .folders
            .iter()
            .chain(self.entries.iter().map(|e| &e.folder))
            .filter(|f| !f.trim().is_empty() && !ROOT_BOOKMARK_FOLDERS.contains(&f.as_str()))
            .cloned()
            .collect();
        custom.sort();
        custom.dedup();

        fn append_children(parent: &str, custom: &[String], out: &mut Vec<String>) {
            let prefix = format!("{}/", parent);
            for c in custom {
                if let Some(rest) = c.strip_prefix(&prefix) {
                    if !rest.contains('/') && !out.contains(c) {
                        out.push(c.clone());
                        append_children(c, custom, out);
                    }
                }
            }
        }

        let mut out = Vec::new();
        for root in ROOT_BOOKMARK_FOLDERS {
            out.push(root.to_string());
            append_children(root, &custom, &mut out);
        }
        for c in custom {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }

    pub fn child_folders(&self, parent: &str) -> Vec<String> {
        let prefix = format!("{}/", parent);
        let mut children: Vec<String> = self
            .folders
            .iter()
            .chain(self.entries.iter().map(|e| &e.folder))
            .filter(|f| {
                f.strip_prefix(&prefix)
                    .map(|rest| !rest.is_empty() && !rest.contains('/'))
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        children.dedup();
        children
    }

    pub fn create_folder(&mut self, parent: &str, name: &str) -> Option<String> {
        let clean = name.trim().replace('/', "-");
        if clean.is_empty() {
            return None;
        }
        let parent_clean = if parent.trim().is_empty() {
            "Bookmarks Toolbar"
        } else {
            parent.trim()
        };
        let full = format!("{}/{}", parent_clean, clean);
        if !self.folders.contains(&full) && !ROOT_BOOKMARK_FOLDERS.contains(&full.as_str()) {
            self.folders.push(full.clone());
            self.save_folders();
        }
        Some(full)
    }

    pub fn rename_folder(&mut self, old_path: &str, new_name: &str) -> Option<String> {
        if ROOT_BOOKMARK_FOLDERS.contains(&old_path) {
            return None;
        }
        let clean = new_name.trim().replace('/', "-");
        if clean.is_empty() {
            return None;
        }
        let new_path = match Self::folder_parent(old_path) {
            Some(parent) if !parent.is_empty() => format!("{}/{}", parent, clean),
            _ => clean,
        };
        if new_path == old_path {
            return Some(new_path);
        }
        let old_prefix = format!("{}/", old_path);
        for f in &mut self.folders {
            if f == old_path {
                *f = new_path.clone();
            } else if let Some(rest) = f.strip_prefix(&old_prefix) {
                *f = format!("{}/{}", new_path, rest);
            }
        }
        self.folders.dedup();
        for e in &mut self.entries {
            if e.folder == old_path {
                e.folder = new_path.clone();
            } else if let Some(rest) = e.folder.strip_prefix(&old_prefix) {
                e.folder = format!("{}/{}", new_path, rest);
            }
        }
        self.save_folders();
        self.save();
        Some(new_path)
    }

    pub fn delete_folder(&mut self, path: &str) {
        if ROOT_BOOKMARK_FOLDERS.contains(&path) {
            return;
        }
        let prefix = format!("{}/", path);
        self.folders
            .retain(|f| f != path && !f.starts_with(&prefix));
        self.entries
            .retain(|e| e.folder != path && !e.folder.starts_with(&prefix));
        self.save_folders();
        self.save();
    }

    pub fn add_separator(&mut self, folder: &str) {
        let next_seq = self
            .entries
            .iter()
            .filter_map(|e| {
                e.url
                    .strip_prefix("shoclaw://separator/")
                    .and_then(|s| s.parse::<u64>().ok())
            })
            .max()
            .unwrap_or(0)
            + 1;
        let clean_folder = if folder.trim().is_empty() {
            default_bookmark_folder()
        } else {
            folder.trim().to_string()
        };
        self.entries.push(BookmarkEntry {
            title: "---".to_string(),
            url: format!("shoclaw://separator/{}", next_seq),
            folder: clean_folder,
            tags: Vec::new(),
            created_at: String::new(),
        });
        self.save();
    }

    pub fn all_urls_in_folder_recursive(&self, folder: &str) -> Vec<String> {
        let prefix = format!("{}/", folder);
        self.entries
            .iter()
            .filter(|b| {
                !b.is_separator() && (b.folder == folder || b.folder.starts_with(&prefix))
            })
            .map(|b| b.url.clone())
            .collect()
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.entries
            .iter()
            .any(|b| !b.is_separator() && b.url == url)
    }

    pub fn get(&self, url: &str) -> Option<&BookmarkEntry> {
        self.entries
            .iter()
            .find(|b| !b.is_separator() && b.url == url)
    }

    pub fn upsert(
        &mut self,
        title: String,
        url: String,
        folder: String,
        tags: Vec<String>,
        created_at: String,
    ) {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return;
        }
        let clean_title = if title.trim().is_empty() {
            url.clone()
        } else {
            title.trim().to_string()
        };
        let clean_folder = if folder.trim().is_empty() {
            default_bookmark_folder()
        } else {
            folder.trim().to_string()
        };
        if !ROOT_BOOKMARK_FOLDERS.contains(&clean_folder.as_str())
            && !self.folders.contains(&clean_folder)
        {
            self.folders.push(clean_folder.clone());
            self.save_folders();
        }
        if let Some(existing) = self.entries.iter_mut().find(|b| b.url == url) {
            existing.title = clean_title;
            existing.folder = clean_folder;
            existing.tags = tags;
        } else {
            self.entries.insert(
                0,
                BookmarkEntry {
                    title: clean_title,
                    url,
                    folder: clean_folder,
                    tags,
                    created_at,
                },
            );
        }
        self.save();
    }

    pub fn remove(&mut self, url: &str) {
        self.entries.retain(|b| b.url != url);
        self.save();
    }

    pub fn import_html(
        &mut self,
        path: &std::path::Path,
        created_at: String,
    ) -> std::io::Result<usize> {
        let content = fs::read_to_string(path)?;
        let mut count = 0usize;
        for line in content.lines() {
            let low = line.to_ascii_lowercase();
            let Some(a_idx) = low.find("<a ") else { continue };
            let Some(href_rel) = low[a_idx..].find("href=\"") else { continue };
            let url_start = a_idx + href_rel + 6;
            let Some(url_rel_end) = line[url_start..].find('"') else { continue };
            let url = line[url_start..url_start + url_rel_end].trim().to_string();
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                continue;
            }
            let title = if let Some(gt_rel) = line[url_start + url_rel_end..].find('>') {
                let t_start = url_start + url_rel_end + gt_rel + 1;
                let t_end = low[t_start..]
                    .find("</a>")
                    .map(|e| t_start + e)
                    .unwrap_or(line.len());
                line[t_start..t_end].trim().to_string()
            } else {
                url.clone()
            };
            self.upsert(
                title,
                url,
                "Bookmarks Toolbar".to_string(),
                Vec::new(),
                created_at.clone(),
            );
            count += 1;
        }
        Ok(count)
    }
}

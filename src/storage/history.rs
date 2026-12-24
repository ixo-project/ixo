use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use rusqlite::{params, Connection};

use super::{data_dir, db};

const MAX_HISTORY_ENTRIES: usize = 2000;
const WORKER_IDLE_TIMEOUT: Duration = Duration::from_secs(5);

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

enum HistoryOp {
    Insert {
        path: PathBuf,
        entry: HistoryEntry,
    },
    UpdateLatest {
        path: PathBuf,
        entry: HistoryEntry,
    },
    UpdateTitle {
        path: PathBuf,
        url: String,
        title: String,
    },
    Clear {
        path: PathBuf,
    },
    RemoveHost {
        path: PathBuf,
        host_lower: String,
    },
    ReplaceAll {
        path: PathBuf,
        entries: Vec<HistoryEntry>,
    },
    Flush(mpsc::Sender<()>),
}

struct HistoryQueueState {
    pending: VecDeque<HistoryOp>,
    worker_running: bool,
}

static HISTORY_QUEUE: OnceLock<(Mutex<HistoryQueueState>, Condvar)> = OnceLock::new();

fn history_queue() -> &'static (Mutex<HistoryQueueState>, Condvar) {
    HISTORY_QUEUE.get_or_init(|| {
        (
            Mutex::new(HistoryQueueState {
                pending: VecDeque::new(),
                worker_running: false,
            }),
            Condvar::new(),
        )
    })
}

fn enqueue_op(op: HistoryOp) {
    let (lock, cv) = history_queue();
    let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
    state.pending.push_back(op);
    if !state.worker_running {
        state.worker_running = true;
        drop(state);
        let _ = std::thread::Builder::new()
            .name("ixo-history-db".to_string())
            .spawn(history_worker_loop);
    } else {
        cv.notify_one();
    }
}

fn history_worker_loop() {
    let (lock, cv) = history_queue();
    let mut cached_conn: Option<(PathBuf, Connection)> = None;

    loop {
        let op = {
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(op) = state.pending.pop_front() {
                op
            } else {
                // Release open SQLite handle whenever queue drains (0 idle cache/FDs).
                drop(state);
                cached_conn = None;
                let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if let Some(op) = state.pending.pop_front() {
                        break op;
                    }
                    let (guard, timeout) = cv
                        .wait_timeout(state, WORKER_IDLE_TIMEOUT)
                        .unwrap_or_else(|e| e.into_inner());
                    state = guard;
                    if let Some(op) = state.pending.pop_front() {
                        break op;
                    }
                    if timeout.timed_out() {
                        state.worker_running = false;
                        return;
                    }
                }
            }
        };

        if let HistoryOp::Flush(done_tx) = op {
            cached_conn = None;
            let _ = done_tx.send(());
            continue;
        }

        if let Err(err) = execute_history_op(op, &mut cached_conn) {
            cached_conn = None;
            eprintln!("[Storage] Failed to update history in SQLite: {}", err);
        }
    }
}

fn with_connection<'a>(
    cached: &'a mut Option<(PathBuf, Connection)>,
    path: &Path,
) -> rusqlite::Result<&'a mut Connection> {
    let needs_open = match cached {
        Some((ref p, _)) => p != path,
        None => true,
    };
    if needs_open {
        *cached = None;
        let conn = db::open_at(path)?;
        *cached = Some((path.to_path_buf(), conn));
    }
    Ok(&mut cached.as_mut().expect("connection initialized").1)
}

fn insert_and_prune(conn: &mut Connection, entry: &HistoryEntry) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    let next_seq: i64 = tx.query_row(
        "SELECT COALESCE(MIN(seq) - 1, 0) FROM history",
        [],
        |row| row.get(0),
    )?;
    tx.execute(
        "INSERT INTO history (seq, title, url, visited_at, visited_date)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            next_seq,
            &entry.title,
            &entry.url,
            &entry.visited_at,
            &entry.visited_date
        ],
    )?;
    tx.execute(
        "DELETE FROM history
         WHERE seq > (SELECT seq FROM history ORDER BY seq ASC LIMIT 1 OFFSET ?1)",
        params![(MAX_HISTORY_ENTRIES - 1) as i64],
    )?;
    tx.commit()?;
    Ok(())
}

fn execute_history_op(
    op: HistoryOp,
    cached_conn: &mut Option<(PathBuf, Connection)>,
) -> rusqlite::Result<()> {
    let _guard = db::write_lock().lock().unwrap_or_else(|e| e.into_inner());
    match op {
        HistoryOp::Insert { path, entry } => {
            let conn = with_connection(cached_conn, &path)?;
            insert_and_prune(conn, &entry)?;
        }
        HistoryOp::UpdateLatest { path, entry } => {
            let conn = with_connection(cached_conn, &path)?;
            let updated = conn.execute(
                "UPDATE history
                 SET title = ?1, visited_at = ?2, visited_date = ?3
                 WHERE seq = (SELECT MIN(seq) FROM history) AND url = ?4",
                params![
                    &entry.title,
                    &entry.visited_at,
                    &entry.visited_date,
                    &entry.url
                ],
            )?;
            if updated == 0 {
                insert_and_prune(conn, &entry)?;
            }
        }
        HistoryOp::UpdateTitle { path, url, title } => {
            let conn = with_connection(cached_conn, &path)?;
            conn.execute(
                "UPDATE history
                 SET title = ?1
                 WHERE seq = (SELECT MIN(seq) FROM history WHERE url = ?2)",
                params![&title, &url],
            )?;
        }
        HistoryOp::Clear { path } => {
            let conn = with_connection(cached_conn, &path)?;
            conn.execute("DELETE FROM history", [])?;
        }
        HistoryOp::RemoveHost { path, host_lower } => {
            let conn = with_connection(cached_conn, &path)?;
            conn.execute(
                "DELETE FROM history WHERE instr(lower(url), ?1) > 0",
                params![&host_lower],
            )?;
        }
        HistoryOp::ReplaceAll { path, entries } => {
            let conn = with_connection(cached_conn, &path)?;
            replace_all_with_conn(conn, &entries)?;
        }
        HistoryOp::Flush(_) => {}
    }
    Ok(())
}

fn replace_all_with_conn(conn: &mut Connection, entries: &[HistoryEntry]) -> rusqlite::Result<()> {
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
        replace_all_with_conn(&mut conn, entries)
    }

    pub fn save(&self) {
        if super::is_private_mode() {
            return;
        }
        let Some(path) = self.db_path.clone() else {
            return;
        };
        enqueue_op(HistoryOp::ReplaceAll {
            path,
            entries: self.entries.clone(),
        });
    }

    /// Waits for all queued incremental history writes to commit to SQLite.
    pub fn flush_pending_writes() {
        let (lock, _) = history_queue();
        {
            let state = lock.lock().unwrap_or_else(|e| e.into_inner());
            if !state.worker_running && state.pending.is_empty() {
                return;
            }
        }
        let (tx, rx) = mpsc::channel();
        enqueue_op(HistoryOp::Flush(tx));
        let _ = rx.recv();
    }

    #[cfg(test)]
    pub(crate) fn save_sync(&self) {
        if self.db_path.is_some() {
            Self::flush_pending_writes();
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
                if let Some(path) = self.db_path.clone() {
                    enqueue_op(HistoryOp::UpdateLatest {
                        path,
                        entry: first.clone(),
                    });
                }
                return;
            }
        }
        let clean_title = if title.is_empty() { url.clone() } else { title };
        let entry = HistoryEntry {
            title: clean_title,
            url,
            visited_at,
            visited_date,
        };
        self.entries.insert(0, entry.clone());
        if self.entries.len() > MAX_HISTORY_ENTRIES {
            self.entries.truncate(MAX_HISTORY_ENTRIES);
        }
        if let Some(path) = self.db_path.clone() {
            enqueue_op(HistoryOp::Insert { path, entry });
        }
    }

    pub fn update_title_for_url(&mut self, url: &str, title: &str) {
        if super::is_private_mode() {
            return;
        }
        if let Some(entry) = self.entries.iter_mut().find(|e| e.url == url) {
            if entry.title == title {
                return;
            }
            entry.title = title.to_string();
            if let Some(path) = self.db_path.clone() {
                enqueue_op(HistoryOp::UpdateTitle {
                    path,
                    url: url.to_string(),
                    title: title.to_string(),
                });
            }
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        if super::is_private_mode() {
            return;
        }
        if let Some(path) = self.db_path.clone() {
            enqueue_op(HistoryOp::Clear { path });
        }
    }

    pub fn remove_for_host(&mut self, host: &str) {
        let host_l = host.trim().to_lowercase();
        if host_l.is_empty() {
            return;
        }
        let before = self.entries.len();
        self.entries
            .retain(|e| !e.url.to_lowercase().contains(&host_l));
        if self.entries.len() == before || super::is_private_mode() {
            return;
        }
        if let Some(path) = self.db_path.clone() {
            if host_l.is_ascii() {
                enqueue_op(HistoryOp::RemoveHost {
                    path,
                    host_lower: host_l,
                });
            } else {
                enqueue_op(HistoryOp::ReplaceAll {
                    path,
                    entries: self.entries.clone(),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "ixo_history_inc_{}_{}_{}",
            tag,
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn incremental_record_update_title_remove_host_and_clear() {
        let dir = temp_db_dir("crud");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("ixo.db");

        // Seed two legacy rows at seq 0 and 1 to verify existing seqs are preserved (no table rewrite).
        {
            let conn = db::open_at(&db_path).unwrap();
            conn.execute(
                "INSERT INTO history (seq, title, url, visited_at, visited_date)
                 VALUES (0, 'Old Latest', 'https://old-latest.example', '09:00', 'Yesterday')",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO history (seq, title, url, visited_at, visited_date)
                 VALUES (1, 'Oldest', 'https://oldest.example', '08:00', 'Yesterday')",
                [],
            )
            .unwrap();
        }

        let mut store = HistoryStore::load_from_path(db_path.clone(), None);
        assert_eq!(store.entries.len(), 2);

        // Incremental insert prepends at seq = -1 without touching legacy seq 0 & 1.
        store.record(
            "https://rust-lang.org".into(),
            "https://rust-lang.org".into(),
            "10:00".into(),
            "Today".into(),
        );
        // Consecutive duplicate updates the newest row in place.
        store.record(
            "Rust".into(),
            "https://rust-lang.org".into(),
            "10:01".into(),
            "Today".into(),
        );
        // Another URL at seq = -2.
        store.record(
            "Initial".into(),
            "https://github.com/ixo".into(),
            "10:02".into(),
            "Today".into(),
        );
        // Revisit rust-lang.org at seq = -3 so there are two rows for rust-lang.org.
        store.record(
            "Rust Again".into(),
            "https://rust-lang.org".into(),
            "10:03".into(),
            "Today".into(),
        );
        // Title update only updates the most recent matching URL row.
        store.update_title_for_url("https://rust-lang.org", "Rust Programming Language");
        store.save_sync();

        // Confirm legacy rows kept their original seq numbers (0 and 1).
        {
            let conn = db::open_at(&db_path).unwrap();
            let seq_oldest: i64 = conn
                .query_row(
                    "SELECT seq FROM history WHERE url = 'https://oldest.example'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(seq_oldest, 1);
        }

        let reloaded = HistoryStore::load_from_path(db_path.clone(), None);
        assert_eq!(reloaded.entries.len(), 5);
        assert_eq!(reloaded.entries[0].url, "https://rust-lang.org");
        assert_eq!(reloaded.entries[0].title, "Rust Programming Language");
        assert_eq!(reloaded.entries[1].url, "https://github.com/ixo");
        assert_eq!(reloaded.entries[2].url, "https://rust-lang.org");
        assert_eq!(reloaded.entries[2].title, "Rust");
        assert_eq!(reloaded.entries[3].url, "https://old-latest.example");
        assert_eq!(reloaded.entries[4].url, "https://oldest.example");

        // Host removal deletes matching rows incrementally.
        store.remove_for_host("rust-lang.org");
        store.save_sync();
        let after_host = HistoryStore::load_from_path(db_path.clone(), None);
        assert_eq!(after_host.entries.len(), 3);
        assert!(after_host
            .entries
            .iter()
            .all(|e| !e.url.contains("rust-lang.org")));

        // Clear empties table.
        store.clear();
        store.save_sync();
        let after_clear = HistoryStore::load_from_path(db_path, None);
        assert!(after_clear.entries.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn incremental_insert_prunes_sqlite_to_2000_rows() {
        let dir = temp_db_dir("prune");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("ixo.db");

        // Pre-seed 1998 entries directly so test stays fast while crossing the 2000 boundary.
        let mut seed = Vec::with_capacity(1998);
        for i in (0..1998).rev() {
            seed.push(HistoryEntry {
                title: format!("Page {i}"),
                url: format!("https://site.example/page/{i}"),
                visited_at: "09:00".into(),
                visited_date: "Today".into(),
            });
        }
        HistoryStore::write_to_sqlite(&db_path, &seed).unwrap();

        let mut store = HistoryStore::load_from_path(db_path.clone(), None);
        assert_eq!(store.entries.len(), 1998);

        // Insert 7 more distinct URLs -> total attempted 2005, pruned to 2000.
        for i in 1998..2005 {
            store.record(
                format!("Page {i}"),
                format!("https://site.example/page/{i}"),
                "10:00".into(),
                "Today".into(),
            );
        }
        store.save_sync();

        let reloaded = HistoryStore::load_from_path(db_path, None);
        assert_eq!(reloaded.entries.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(reloaded.entries[0].url, "https://site.example/page/2004");
        assert_eq!(
            reloaded.entries[MAX_HISTORY_ENTRIES - 1].url,
            "https://site.example/page/5"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use rusqlite::Connection;

use super::data_dir;

static DB_WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static INITIALIZED_DB_PATHS: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();

pub(crate) fn write_lock() -> &'static Mutex<()> {
    DB_WRITE_LOCK.get_or_init(|| Mutex::new(()))
}

fn initialized_paths() -> &'static Mutex<HashSet<PathBuf>> {
    INITIALIZED_DB_PATHS.get_or_init(|| Mutex::new(HashSet::new()))
}

pub fn default_db_path() -> PathBuf {
    data_dir().join("ixo.db")
}

pub fn open_at(path: &Path) -> rusqlite::Result<Connection> {
    let existed = std::fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false);
    let already_init = existed
        && initialized_paths()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(path);

    if !existed {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
    }

    let conn = Connection::open(path)?;
    configure_connection(&conn)?;

    if !already_init {
        let mut guard = initialized_paths()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if !(existed && guard.contains(path)) {
            init_schema(&conn)?;
            if !path.as_os_str().is_empty() && path != Path::new(":memory:") {
                guard.insert(path.to_path_buf());
            }
        }
    }

    Ok(conn)
}

fn configure_connection(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(Duration::from_millis(3000))?;
    conn.execute_batch(
        "PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA temp_store = MEMORY;
         PRAGMA cache_size = -512;",
    )
}

fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;

         CREATE TABLE IF NOT EXISTS history (
             seq          INTEGER PRIMARY KEY,
             title        TEXT NOT NULL,
             url          TEXT NOT NULL,
             visited_at   TEXT NOT NULL,
             visited_date TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_history_url ON history(url);

         CREATE TABLE IF NOT EXISTS bookmarks (
             seq        INTEGER PRIMARY KEY,
             title      TEXT NOT NULL,
             url        TEXT NOT NULL,
             folder     TEXT NOT NULL,
             tags_json  TEXT NOT NULL,
             created_at TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_bookmarks_url ON bookmarks(url);

         CREATE TABLE IF NOT EXISTS bookmark_folders (
             seq  INTEGER PRIMARY KEY,
             path TEXT NOT NULL UNIQUE
         );

         CREATE TABLE IF NOT EXISTS reminders (
             id       INTEGER PRIMARY KEY AUTOINCREMENT,
             title    TEXT NOT NULL,
             due_at   INTEGER NOT NULL,
             repeat   TEXT NOT NULL DEFAULT 'none',
             done     INTEGER NOT NULL DEFAULT 0,
             notified INTEGER NOT NULL DEFAULT 0,
             tab_url  TEXT NOT NULL DEFAULT ''
         );
         CREATE INDEX IF NOT EXISTS idx_reminders_due ON reminders(done, due_at);",
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_at_applies_lean_pragmas_and_tracks_schema_init() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ixo_db_init_test_{}_{}",
            std::process::id(),
            nanos
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let db_path = dir.join("ixo.db");

        let conn1 = open_at(&db_path).expect("initial open");
        let temp_store: i64 = conn1
            .query_row("PRAGMA temp_store", [], |r| r.get(0))
            .unwrap();
        let cache_size: i64 = conn1
            .query_row("PRAGMA cache_size", [], |r| r.get(0))
            .unwrap();
        let journal: String = conn1
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(temp_store, 2); // MEMORY
        assert_eq!(cache_size, -512);
        assert_eq!(journal.to_ascii_lowercase(), "wal");
        drop(conn1);

        assert!(initialized_paths()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&db_path));

        // Second open hits fast path and still sets per-connection pragmas.
        let conn2 = open_at(&db_path).expect("repeat open");
        let cache_size2: i64 = conn2
            .query_row("PRAGMA cache_size", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cache_size2, -512);
        drop(conn2);

        // Deleting and recreating at the same path re-runs schema initialization cleanly.
        let _ = std::fs::remove_dir_all(&dir);
        let conn3 = open_at(&db_path).expect("recreate open");
        let count: i64 = conn3
            .query_row("SELECT COUNT(*) FROM history", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
        drop(conn3);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

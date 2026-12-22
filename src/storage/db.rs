use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use rusqlite::Connection;

use super::data_dir;

static DB_WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

pub(crate) fn write_lock() -> &'static Mutex<()> {
    DB_WRITE_LOCK.get_or_init(|| Mutex::new(()))
}

pub fn default_db_path() -> PathBuf {
    data_dir().join("ixo.db")
}

pub fn open_at(path: &Path) -> rusqlite::Result<Connection> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(path)?;
    configure_and_init(&conn)?;
    Ok(conn)
}

fn configure_and_init(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(Duration::from_millis(3000))?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;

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

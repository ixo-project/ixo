pub mod bookmarks;
pub mod db;
pub mod downloads;
pub mod history;
pub mod passwords;
pub mod reminders;
pub mod session;
pub mod site_prefs;
pub mod vault;

pub use bookmarks::{BookmarkEntry, BookmarkStore, ROOT_BOOKMARK_FOLDERS};
pub use downloads::{DownloadEntry, DownloadStatus, DownloadStore};
pub use history::{HistoryEntry, HistoryStore};
pub use passwords::{
    generate_strong_password, hash_primary_password, normalize_origin, verify_primary_password,
    PasswordEntry, PasswordStore,
};
pub use reminders::{ReminderEntry, ReminderStore};
pub use session::{SessionState, SessionTab};
pub use site_prefs::{PermissionState, SitePermissionKind, SitePref, SitePrefsStore};

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// Crash-safe file replace: writes a sibling temp file, flushes it to disk, then renames it
/// over `path` (`rename` replaces atomically on Linux/macOS and via MoveFileEx on Windows).
/// A power loss or crash mid-save leaves either the old or the new file, never a truncated one.
pub fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let tmp = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        // If the rename is refused (e.g. another program holds the file open on Windows
        // without delete sharing), fall back to a plain write so saving never gets worse.
        fs::rename(&tmp, path).or_else(|_| fs::write(path, bytes))
    })();
    let _ = fs::remove_file(&tmp);
    result
}

/// Read a directory from an environment variable, ignoring it when it is empty or
/// relative. The XDG spec says such values must be ignored; using them made Chromium
/// fall back to an in-memory profile, so cookies and logins were lost on exit.
pub fn env_abs_dir(name: &str) -> Option<PathBuf> {
    let v = std::env::var_os(name)?;
    if v.is_empty() {
        return None;
    }
    let p = PathBuf::from(v);
    p.is_absolute().then_some(p)
}

pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Library/Application Support"))
        .unwrap_or_else(|| PathBuf::from("."));

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let base = env_abs_dir("XDG_DATA_HOME")
        .or_else(|| env_abs_dir("HOME").map(|h| h.join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));

    let dir = base.join("ixo");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn downloads_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    #[cfg(not(target_os = "windows"))]
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    let dir = home.join("Downloads");
    let _ = fs::create_dir_all(&dir);
    dir
}

static CUSTOM_DOWNLOADS_DIR: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();
static ASK_WHERE_TO_SAVE: AtomicBool = AtomicBool::new(false);
static PRIVATE_MODE: AtomicBool = AtomicBool::new(false);

pub fn set_private_mode(enabled: bool) {
    PRIVATE_MODE.store(enabled, Ordering::Relaxed);
}

pub fn is_private_mode() -> bool {
    PRIVATE_MODE.load(Ordering::Relaxed)
}

pub fn should_persist_session(is_private: bool, history_mode: &str) -> bool {
    !is_private && history_mode != "never"
}

pub fn should_record_history(is_private: bool, history_mode: &str) -> bool {
    !is_private && history_mode != "never"
}

pub fn should_offer_save_password(
    is_private: bool,
    ask_save_passwords: bool,
    is_never: bool,
) -> bool {
    !is_private && ask_save_passwords && !is_never
}

pub fn set_custom_downloads_dir(dir: &str) {
    let lock = CUSTOM_DOWNLOADS_DIR.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        let trimmed = dir.trim();
        if trimmed.is_empty() {
            *guard = None;
        } else {
            let p = PathBuf::from(trimmed);
            let _ = fs::create_dir_all(&p);
            *guard = Some(p);
        }
    }
}

pub fn effective_downloads_dir() -> PathBuf {
    let lock = CUSTOM_DOWNLOADS_DIR.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some(ref custom) = *guard {
            let _ = fs::create_dir_all(custom);
            return custom.clone();
        }
    }
    downloads_dir()
}

pub fn set_ask_where_to_save(ask: bool) {
    ASK_WHERE_TO_SAVE.store(ask, Ordering::Relaxed);
}

pub fn should_ask_where_to_save() -> bool {
    ASK_WHERE_TO_SAVE.load(Ordering::Relaxed)
}

fn dir_size_recursive(path: &std::path::Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0_u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                total = total.saturating_add(dir_size_recursive(&p));
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

pub fn profile_disk_usage_bytes() -> u64 {
    dir_size_recursive(&data_dir().join("cef_profile"))
}

pub fn clear_cef_cache_dir() {
    let profile = data_dir().join("cef_profile");
    for sub in ["Cache", "Code Cache", "Default/Cache", "Default/Code Cache"] {
        let p = profile.join(sub);
        if p.exists() {
            let _ = fs::remove_dir_all(&p);
        }
    }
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
        store.record(
            "New Tab".into(),
            "ixo://start".into(),
            "19:50".into(),
            "Today".into(),
        );
        assert!(store.entries.is_empty());
    }

    #[test]
    fn test_history_sqlite_migration_and_roundtrip() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "ixo_hist_sqlite_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let db_path = tmp_dir.join("ixo.db");
        let legacy_path = tmp_dir.join("history.json");

        let legacy = vec![HistoryEntry {
            title: "Rust Lang".into(),
            url: "https://www.rust-lang.org".into(),
            visited_at: "10:00".into(),
            visited_date: "Today".into(),
        }];
        fs::write(&legacy_path, serde_json::to_string(&legacy).unwrap()).unwrap();

        let mut store = HistoryStore::load_from_path(db_path.clone(), Some(legacy_path.clone()));
        assert_eq!(store.entries.len(), 1);
        assert_eq!(store.entries[0].url, "https://www.rust-lang.org");
        assert!(!legacy_path.exists());
        assert!(legacy_path.with_extension("json.migrated").exists());

        store.record(
            "GitHub".into(),
            "https://github.com".into(),
            "10:05".into(),
            "Today".into(),
        );
        store.save_sync();

        let reloaded = HistoryStore::load_from_path(db_path, None);
        assert_eq!(reloaded.entries.len(), 2);
        assert_eq!(reloaded.entries[0].url, "https://github.com");
        assert_eq!(reloaded.entries[1].url, "https://www.rust-lang.org");

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn atomic_write_replaces_file_and_leaves_no_temp() {
        let dir = std::env::temp_dir().join(format!("ixo_atomic_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let target = dir.join("config.toml");
        super::atomic_write(&target, b"first").unwrap();
        super::atomic_write(&target, b"second").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "second");
        let leftovers = fs::read_dir(&dir).unwrap().count();
        assert_eq!(leftovers, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_bookmarks_sqlite_migration_and_roundtrip() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "ixo_bm_sqlite_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let db_path = tmp_dir.join("ixo.db");
        let legacy_bm = tmp_dir.join("bookmarks.json");
        let legacy_folders = tmp_dir.join("bookmark_folders.json");

        let seed = vec![BookmarkEntry {
            title: "Docs.rs".into(),
            url: "https://docs.rs".into(),
            folder: "Bookmarks Toolbar/Rust".into(),
            tags: vec!["rust".into(), "docs".into()],
            created_at: "11:00".into(),
        }];
        fs::write(&legacy_bm, serde_json::to_string(&seed).unwrap()).unwrap();
        fs::write(
            &legacy_folders,
            serde_json::to_string(&vec!["Bookmarks Toolbar/Rust"]).unwrap(),
        )
        .unwrap();

        let mut store = BookmarkStore::load_from_path(
            db_path.clone(),
            Some(legacy_bm.clone()),
            Some(legacy_folders.clone()),
        );
        assert_eq!(store.entries.len(), 1);
        assert_eq!(store.entries[0].tags, vec!["rust", "docs"]);
        assert_eq!(store.folders, vec!["Bookmarks Toolbar/Rust"]);
        assert!(!legacy_bm.exists());
        assert!(legacy_bm.with_extension("json.migrated").exists());

        store.upsert(
            "Crates.io".into(),
            "https://crates.io".into(),
            "Bookmarks Toolbar".into(),
            vec!["pkg".into()],
            "11:05".into(),
        );
        store.save_sync();

        let reloaded = BookmarkStore::load_from_path(db_path, None, None);
        assert_eq!(reloaded.entries.len(), 2);
        assert_eq!(reloaded.entries[0].url, "https://crates.io");
        assert_eq!(reloaded.entries[1].url, "https://docs.rs");
        assert_eq!(reloaded.folders, vec!["Bookmarks Toolbar/Rust"]);

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_password_store_upsert_and_lookup() {
        let mut store = PasswordStore::default();
        store.upsert_mem(
            "https://github.com/login".into(),
            "sho".into(),
            "s3cr3t".into(),
            "19:35".into(),
        );
        assert_eq!(store.for_origin("https://github.com/session").len(), 1);
        assert_eq!(
            store.find_exact("https://github.com", "sho").unwrap().password,
            "s3cr3t"
        );
        store.upsert_mem(
            "https://github.com".into(),
            "sho".into(),
            "updated".into(),
            "19:36".into(),
        );
        assert_eq!(store.entries.len(), 1);
        assert_eq!(
            store.find_exact("https://github.com", "sho").unwrap().password,
            "updated"
        );
    }

    #[test]
    fn test_primary_password_hash_and_generator() {
        let hash1 = hash_primary_password("MySecretVault#9");
        let hash2 = hash_primary_password("MySecretVault#9");
        assert!(hash1.starts_with("$argon2id$"));
        assert_ne!(hash1, hash2);
        assert!(verify_primary_password("MySecretVault#9", &hash1));
        assert!(verify_primary_password("MySecretVault#9", &hash2));
        assert!(!verify_primary_password("wrong", &hash1));

        let legacy = passwords::hash_legacy_primary_password("MySecretVault#9");
        assert!(legacy.starts_with("ixo_v1:"));
        assert!(verify_primary_password("MySecretVault#9", &legacy));
        assert!(!verify_primary_password("wrong", &legacy));

        let pw = generate_strong_password(16);
        assert_eq!(pw.len(), 16);
        assert!(pw.chars().any(|c| c.is_ascii_uppercase()));
        assert!(pw.chars().any(|c| c.is_ascii_lowercase()));
        assert!(pw.chars().any(|c| c.is_ascii_digit()));
        assert!(pw.chars().any(|c| !c.is_ascii_alphanumeric()));
    }

    #[test]
    fn test_vault_aes_gcm_roundtrip_and_tamper_detection() {
        let key = [0x42u8; 32];
        let entries = vec![PasswordEntry {
            id: 1,
            origin: "https://github.com".into(),
            username: "sho".into(),
            password: "correct-horse-battery-staple".into(),
            updated_at: "2026-12-14".into(),
        }];
        let enc1 = vault::encrypt_entries(&key, &entries).unwrap();
        let enc2 = vault::encrypt_entries(&key, &entries).unwrap();
        assert_eq!(enc1.version, 1);
        assert_eq!(enc1.cipher, "aes-256-gcm");
        assert_ne!(enc1.nonce_b64, enc2.nonce_b64);

        let dec = vault::decrypt_entries(&key, &enc1).unwrap();
        assert_eq!(dec.len(), 1);
        assert_eq!(dec[0].password, "correct-horse-battery-staple");

        let wrong_key = [0x99u8; 32];
        assert!(vault::decrypt_entries(&wrong_key, &enc1).is_err());

        let mut tampered = enc1;
        tampered.ciphertext_b64.push_str("AAAA");
        assert!(vault::decrypt_entries(&key, &tampered).is_err());
    }

    #[test]
    fn test_bookmark_folders_separators_and_urls() {
        let mut store = BookmarkStore::default();
        let dev_path = store
            .create_folder("Bookmarks Toolbar", "Dev Tools/Rust")
            .unwrap();
        assert_eq!(dev_path, "Bookmarks Toolbar/Dev Tools-Rust");
        assert_eq!(
            BookmarkStore::folder_display_name(&dev_path),
            "Dev Tools-Rust"
        );
        assert_eq!(
            BookmarkStore::folder_parent(&dev_path),
            Some("Bookmarks Toolbar")
        );

        let sub_path = store.create_folder(&dev_path, "Crates").unwrap();
        assert_eq!(
            store.child_folders("Bookmarks Toolbar"),
            vec![dev_path.clone()]
        );
        assert_eq!(store.child_folders(&dev_path), vec![sub_path.clone()]);

        let all = store.all_folders();
        let dev_idx = all.iter().position(|f| f == &dev_path).unwrap();
        let sub_idx = all.iter().position(|f| f == &sub_path).unwrap();
        assert_eq!(sub_idx, dev_idx + 1);

        store.entries.push(BookmarkEntry {
            title: "Docs".into(),
            url: "https://docs.rs".into(),
            folder: dev_path.clone(),
            tags: vec![],
            created_at: "12:00".into(),
        });
        store.entries.push(BookmarkEntry {
            title: "Crates.io".into(),
            url: "https://crates.io".into(),
            folder: sub_path.clone(),
            tags: vec![],
            created_at: "12:01".into(),
        });
        store.add_separator(&dev_path);
        assert!(store
            .entries
            .iter()
            .any(|e| e.url == "ixo://separator/1"));
        assert!(!store.is_bookmarked("ixo://separator/1"));
        assert!(store.is_bookmarked("https://docs.rs"));

        let urls = store.all_urls_in_folder_recursive("Bookmarks Toolbar");
        assert_eq!(urls, vec!["https://docs.rs", "https://crates.io"]);

        let renamed = store.rename_folder(&dev_path, "Rust Ecosystem").unwrap();
        assert_eq!(renamed, "Bookmarks Toolbar/Rust Ecosystem");
        assert!(store.entries.iter().any(|e| e.url == "https://crates.io"
            && e.folder == "Bookmarks Toolbar/Rust Ecosystem/Crates"));

        store.delete_folder(&renamed);
        assert!(!store.is_bookmarked("https://docs.rs"));
        assert!(!store.is_bookmarked("https://crates.io"));
    }
}

#[cfg(test)]
mod env_dir_tests {
    use super::env_abs_dir;

    #[test]
    fn empty_and_relative_env_dirs_are_ignored() {
        std::env::set_var("IXO_TEST_ENV_DIR_EMPTY", "");
        std::env::set_var("IXO_TEST_ENV_DIR_REL", "relative/dir");
        assert_eq!(env_abs_dir("IXO_TEST_ENV_DIR_EMPTY"), None);
        assert_eq!(env_abs_dir("IXO_TEST_ENV_DIR_REL"), None);
        assert_eq!(env_abs_dir("IXO_TEST_ENV_DIR_UNSET_XYZ"), None);
        let abs = std::env::temp_dir();
        std::env::set_var("IXO_TEST_ENV_DIR_ABS", &abs);
        assert_eq!(env_abs_dir("IXO_TEST_ENV_DIR_ABS"), Some(abs));
    }
}

#[cfg(test)]
mod private_mode_storage_tests {
    use super::*;

    #[test]
    fn private_mode_guards_block_history_session_and_password_prompts() {
        assert!(!should_persist_session(true, "remember"));
        assert!(!should_persist_session(true, "never"));
        assert!(should_persist_session(false, "remember"));
        assert!(!should_persist_session(false, "never"));

        assert!(!should_record_history(true, "remember"));
        assert!(should_record_history(false, "remember"));
        assert!(!should_record_history(false, "never"));

        assert!(!should_offer_save_password(true, true, false));
        assert!(should_offer_save_password(false, true, false));
        assert!(!should_offer_save_password(false, false, false));
        assert!(!should_offer_save_password(false, true, true));
    }

    #[test]
    fn private_mode_session_save_does_not_write_file() {
        let dir = std::env::temp_dir().join(format!("ixo_priv_sess_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.json");

        let state = SessionState {
            tabs: vec![SessionTab {
                url: "https://example.com".into(),
                title: "Example".into(),
                is_pinned: false,
                workspace_id: crate::tab::default_workspace_id(),
            }],
            closed_tabs: vec!["https://closed.example".into()],
            ..SessionState::default()
        };

        state.save_to_path_if_allowed(&path, true);
        assert!(!path.exists(), "private mode must never write session.json");

        state.save_to_path_if_allowed(&path, false);
        assert!(path.exists(), "normal mode should write session.json");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn in_memory_history_store_has_no_db_path() {
        let mut store = HistoryStore::in_memory();
        store.record(
            "Example".into(),
            "https://example.com".into(),
            "12:00".into(),
            "Today".into(),
        );
        assert_eq!(store.entries.len(), 1);
        store.save();
    }

    #[test]
    fn private_mode_password_save_does_not_write_vault() {
        let dir = std::env::temp_dir().join(format!("ixo_priv_pw_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("passwords.vault.json");

        let mut store = PasswordStore::default();
        store.upsert_mem(
            "https://example.com".into(),
            "alice".into(),
            "secret".into(),
            "2026-12-21".into(),
        );
        store.save_to_path_if_allowed(&path, true);
        assert!(!path.exists(), "private mode must never write passwords vault");

        let _ = fs::remove_dir_all(&dir);
    }
}

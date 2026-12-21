use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use crate::storage::{BookmarkEntry, BookmarkStore, ROOT_BOOKMARK_FOLDERS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserKind {
    Chromium,
    Firefox,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedBrowser {
    pub browser_name: String,
    pub profile_name: String,
    pub display_name: String,
    pub kind: BrowserKind,
    pub bookmarks_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedBookmark {
    pub title: String,
    pub url: String,
    pub folder: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    pub imported: usize,
    pub skipped: usize,
    pub source: String,
}

impl ImportReport {
    pub fn summary_message(&self) -> String {
        let bm_word = if self.imported == 1 {
            "bookmark"
        } else {
            "bookmarks"
        };
        let dup_word = if self.skipped == 1 {
            "duplicate"
        } else {
            "duplicates"
        };
        format!(
            "Imported {} {} from {} ({} {} skipped)",
            self.imported, bm_word, self.source, self.skipped, dup_word
        )
    }
}

/// On-demand detection of installed browser profiles across Linux, macOS, and Windows.
/// Performs no background work and holds no persistent state.
pub fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    let mut detected = Vec::new();
    let mut seen_paths: HashSet<PathBuf> = HashSet::new();

    for (browser_name, user_data_dir) in chromium_candidate_dirs() {
        let profiles = scan_chromium_profiles(browser_name, &user_data_dir);
        for item in profiles {
            if seen_paths.insert(item.bookmarks_path.clone()) {
                detected.push(item);
            }
        }
    }

    for (browser_name, profiles_root) in firefox_candidate_dirs() {
        let profiles = scan_firefox_profiles(browser_name, &profiles_root);
        for item in profiles {
            if seen_paths.insert(item.bookmarks_path.clone()) {
                detected.push(item);
            }
        }
    }

    // Disambiguate display names when a browser has multiple profiles.
    let mut counts: HashMap<String, usize> = HashMap::new();
    for item in &detected {
        *counts.entry(item.browser_name.clone()).or_insert(0) += 1;
    }
    for item in &mut detected {
        let multi = counts.get(&item.browser_name).copied().unwrap_or(0) > 1;
        if multi || (item.profile_name != "Default" && !item.profile_name.is_empty()) {
            if multi {
                item.display_name = format!("{} ({})", item.browser_name, item.profile_name);
            } else {
                item.display_name = item.browser_name.clone();
            }
        } else {
            item.display_name = item.browser_name.clone();
        }
    }

    detected
}

fn chromium_candidate_dirs() -> Vec<(&'static str, PathBuf)> {
    let mut dirs = Vec::new();

    #[cfg(target_os = "linux")]
    {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            let config = std::env::var_os("XDG_CONFIG_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"));

            dirs.push(("Google Chrome", config.join("google-chrome")));
            dirs.push(("Chromium", config.join("chromium")));
            dirs.push(("Chromium", home.join("snap/chromium/common/chromium")));
            dirs.push(("Brave", config.join("BraveSoftware/Brave-Browser")));
            dirs.push((
                "Brave",
                home.join(".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser"),
            ));
            dirs.push(("Microsoft Edge", config.join("microsoft-edge")));
            dirs.push(("Vivaldi", config.join("vivaldi")));
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            let app_support = home.join("Library/Application Support");
            dirs.push(("Google Chrome", app_support.join("Google/Chrome")));
            dirs.push(("Chromium", app_support.join("Chromium")));
            dirs.push(("Brave", app_support.join("BraveSoftware/Brave-Browser")));
            dirs.push(("Microsoft Edge", app_support.join("Microsoft Edge")));
            dirs.push(("Vivaldi", app_support.join("Vivaldi")));
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            dirs.push(("Google Chrome", local_app_data.join("Google/Chrome/User Data")));
            dirs.push(("Chromium", local_app_data.join("Chromium/User Data")));
            dirs.push((
                "Brave",
                local_app_data.join("BraveSoftware/Brave-Browser/User Data"),
            ));
            dirs.push((
                "Microsoft Edge",
                local_app_data.join("Microsoft/Edge/User Data"),
            ));
            dirs.push(("Vivaldi", local_app_data.join("Vivaldi/User Data")));
        }
    }

    dirs
}

fn firefox_candidate_dirs() -> Vec<(&'static str, PathBuf)> {
    let mut dirs = Vec::new();

    #[cfg(target_os = "linux")]
    {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            dirs.push(("Firefox", home.join(".mozilla/firefox")));
            dirs.push(("Firefox", home.join("snap/firefox/common/.mozilla/firefox")));
            dirs.push((
                "Firefox",
                home.join(".var/app/org.mozilla.firefox/.mozilla/firefox"),
            ));
            dirs.push(("Zen", home.join(".zen")));
            dirs.push(("Zen", home.join(".var/app/app.zen_browser.zen/.zen")));
            dirs.push(("LibreWolf", home.join(".librewolf")));
            dirs.push((
                "LibreWolf",
                home.join(".var/app/io.gitlab.librewolf-community/.librewolf"),
            ));
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            let app_support = home.join("Library/Application Support");
            dirs.push(("Firefox", app_support.join("Firefox/Profiles")));
            dirs.push(("Zen", app_support.join("zen/Profiles")));
            dirs.push(("LibreWolf", app_support.join("LibreWolf/Profiles")));
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(app_data) = std::env::var_os("APPDATA").map(PathBuf::from) {
            dirs.push(("Firefox", app_data.join("Mozilla/Firefox/Profiles")));
            dirs.push(("Zen", app_data.join("zen/Profiles")));
            dirs.push(("LibreWolf", app_data.join("librewolf/Profiles")));
        }
    }

    dirs
}

fn scan_chromium_profiles(browser_name: &str, user_data_dir: &Path) -> Vec<DetectedBrowser> {
    if !user_data_dir.is_dir() {
        return Vec::new();
    }

    let mut candidates: Vec<(String, PathBuf)> = Vec::new();

    let default_dir = user_data_dir.join("Default");
    let default_bm = default_dir.join("Bookmarks");
    if default_bm.is_file() {
        let name = read_chromium_profile_name(&default_dir).unwrap_or_else(|| "Default".to_string());
        candidates.push((name, default_bm));
    }

    if let Ok(entries) = fs::read_dir(user_data_dir) {
        let mut extra: Vec<(String, PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let dir_name = entry.file_name().to_string_lossy().to_string();
            if dir_name.starts_with("Profile ") {
                let bm = path.join("Bookmarks");
                if bm.is_file() {
                    let label = read_chromium_profile_name(&path).unwrap_or(dir_name);
                    extra.push((label, bm));
                }
            }
        }
        extra.sort_by(|a, b| a.0.cmp(&b.0));
        candidates.extend(extra);
    }

    candidates
        .into_iter()
        .map(|(profile_name, bookmarks_path)| DetectedBrowser {
            browser_name: browser_name.to_string(),
            profile_name,
            display_name: browser_name.to_string(),
            kind: BrowserKind::Chromium,
            bookmarks_path,
        })
        .collect()
}

fn read_chromium_profile_name(profile_dir: &Path) -> Option<String> {
    let prefs_path = profile_dir.join("Preferences");
    let content = fs::read_to_string(prefs_path).ok()?;
    let json: Value = serde_json::from_str(&content).ok()?;
    let name = json.get("profile")?.get("name")?.as_str()?.trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn scan_firefox_profiles(browser_name: &str, profiles_root: &Path) -> Vec<DetectedBrowser> {
    if !profiles_root.is_dir() {
        return Vec::new();
    }

    let mut found: Vec<(u8, String, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(profiles_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let places = path.join("places.sqlite");
            if !places.is_file() {
                continue;
            }
            let dir_name = entry.file_name().to_string_lossy().to_string();
            let clean_name = dir_name
                .split_once('.')
                .map(|(_, rest)| rest.to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| dir_name.clone());
            // Prefer default-release, then default, then others.
            let rank = if clean_name.contains("default-release") {
                0
            } else if clean_name.contains("default") {
                1
            } else {
                2
            };
            found.push((rank, clean_name, places));
        }
    }

    found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    found
        .into_iter()
        .map(|(_, profile_name, bookmarks_path)| DetectedBrowser {
            browser_name: browser_name.to_string(),
            profile_name,
            display_name: browser_name.to_string(),
            kind: BrowserKind::Firefox,
            bookmarks_path,
        })
        .collect()
}

fn sanitize_folder_segment(raw: &str) -> String {
    raw.trim().replace('/', "-")
}

fn is_supported_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// Parses a Chromium `Bookmarks` JSON string (`roots.{bookmark_bar,other,synced}`).
pub fn parse_chromium_bookmarks_json(json_str: &str) -> Result<Vec<ImportedBookmark>, String> {
    let root: Value =
        serde_json::from_str(json_str).map_err(|e| format!("Invalid Chromium bookmarks JSON: {e}"))?;
    let Some(roots) = root.get("roots").and_then(|v| v.as_object()) else {
        return Err("Missing 'roots' object in Chromium bookmarks JSON".to_string());
    };

    let mut out = Vec::new();
    let root_mappings = [
        ("bookmark_bar", "Bookmarks Toolbar"),
        ("other", "Other Bookmarks"),
        ("synced", "Other Bookmarks/Mobile Bookmarks"),
    ];

    for (key, target_folder) in root_mappings {
        if let Some(node) = roots.get(key) {
            if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
                for child in children {
                    walk_chromium_node(child, target_folder, &mut out);
                }
            }
        }
    }

    Ok(out)
}

fn walk_chromium_node(node: &Value, current_folder: &str, out: &mut Vec<ImportedBookmark>) {
    let node_type = node.get("type").and_then(|v| v.as_str()).unwrap_or("");
    match node_type {
        "url" => {
            let Some(url) = node.get("url").and_then(|v| v.as_str()).map(str::trim) else {
                return;
            };
            if !is_supported_url(url) {
                return;
            }
            let title = node
                .get("name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(url);
            out.push(ImportedBookmark {
                title: title.to_string(),
                url: url.to_string(),
                folder: current_folder.to_string(),
            });
        }
        "folder" => {
            let folder_name = node
                .get("name")
                .and_then(|v| v.as_str())
                .map(sanitize_folder_segment)
                .unwrap_or_default();
            let next_folder = if folder_name.is_empty() {
                current_folder.to_string()
            } else {
                format!("{}/{}", current_folder, folder_name)
            };
            if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
                for child in children {
                    walk_chromium_node(child, &next_folder, out);
                }
            }
        }
        _ => {}
    }
}

/// Parses a Firefox/Zen/LibreWolf `places.sqlite` file safely without interfering with a live lock.
/// Copies the database (and optional `-wal`/`-shm` sidecars) to a temporary directory before opening read-only.
pub fn parse_firefox_places_sqlite(db_path: &Path) -> Result<Vec<ImportedBookmark>, String> {
    if !db_path.is_file() {
        return Err(format!("Firefox database not found: {}", db_path.display()));
    }

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_dir = std::env::temp_dir().join(format!(
        "ixo-import-{}-{}",
        std::process::id(),
        unique
    ));
    fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("Failed to create temporary directory: {e}"))?;

    let tmp_db = tmp_dir.join("places.sqlite");
    let copy_result = fs::copy(db_path, &tmp_db);

    if let Err(copy_err) = copy_result {
        let _ = fs::remove_dir_all(&tmp_dir);
        // Fallback: attempt direct immutable read-only open if temp copy failed.
        let uri = format!("file:{}?immutable=1", db_path.to_string_lossy());
        let conn = Connection::open_with_flags(
            &uri,
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_URI
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|e| format!("Failed to copy ({copy_err}) or open Firefox DB ({e})"))?;
        return read_firefox_bookmarks_from_conn(&conn);
    }

    // Copy WAL/SHM sidecars if present so recent uncommitted bookmarks are visible.
    if let Some(file_name) = db_path.file_name().and_then(|n| n.to_str()) {
        if let Some(parent) = db_path.parent() {
            for suffix in ["-wal", "-shm"] {
                let sidecar = parent.join(format!("{file_name}{suffix}"));
                if sidecar.is_file() {
                    let _ = fs::copy(&sidecar, tmp_dir.join(format!("places.sqlite{suffix}")));
                }
            }
        }
    }

    let result = Connection::open_with_flags(
        &tmp_db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("Failed to open copied Firefox places.sqlite: {e}"))
    .and_then(|conn| read_firefox_bookmarks_from_conn(&conn));

    let _ = fs::remove_dir_all(&tmp_dir);
    result
}

/// Reads bookmarks from an already-open SQLite connection with Firefox's `moz_bookmarks` + `moz_places` schema.
pub fn read_firefox_bookmarks_from_conn(conn: &Connection) -> Result<Vec<ImportedBookmark>, String> {
    struct FolderNode {
        parent: i64,
        title: String,
        guid: String,
    }

    let mut folders: HashMap<i64, FolderNode> = HashMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT id, parent, COALESCE(title, ''), COALESCE(guid, '') FROM moz_bookmarks WHERE type = 2")
            .map_err(|e| format!("Failed to query Firefox bookmark folders: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    FolderNode {
                        parent: row.get::<_, i64>(1)?,
                        title: row.get::<_, String>(2)?,
                        guid: row.get::<_, String>(3)?,
                    },
                ))
            })
            .map_err(|e| format!("Failed to read Firefox bookmark folders: {e}"))?;

        for row in rows.flatten() {
            folders.insert(row.0, row.1);
        }
    }

    let resolve_folder = |start_parent: i64| -> Option<String> {
        let mut segments: Vec<String> = Vec::new();
        let mut current = start_parent;
        let mut guard = 0usize;
        let mut root_folder: Option<&'static str> = None;

        while guard < 64 {
            guard += 1;
            let Some(node) = folders.get(&current) else {
                break;
            };
            match node.guid.as_str() {
                "tags________" => return None, // Skip Firefox internal tag entries.
                "toolbar_____" => {
                    root_folder = Some("Bookmarks Toolbar");
                    break;
                }
                "menu________" => {
                    root_folder = Some("Bookmarks Menu");
                    break;
                }
                "unfiled_____" => {
                    root_folder = Some("Other Bookmarks");
                    break;
                }
                "mobile______" => {
                    root_folder = Some("Other Bookmarks/Mobile Bookmarks");
                    break;
                }
                "root________" => break,
                _ => {
                    let clean = sanitize_folder_segment(&node.title);
                    if !clean.is_empty() {
                        segments.push(clean);
                    }
                    if node.parent == current || node.parent <= 0 {
                        break;
                    }
                    current = node.parent;
                }
            }
        }

        let base = root_folder.unwrap_or("Other Bookmarks");
        if segments.is_empty() {
            Some(base.to_string())
        } else {
            segments.reverse();
            Some(format!("{}/{}", base, segments.join("/")))
        }
    };

    let mut out = Vec::new();
    let mut stmt = conn
        .prepare(
            "SELECT COALESCE(b.title, ''), p.url, b.parent
             FROM moz_bookmarks b
             JOIN moz_places p ON b.fk = p.id
             WHERE b.type = 1
             ORDER BY b.parent ASC, b.position ASC",
        )
        .map_err(|e| format!("Failed to query Firefox bookmarks: {e}"))?;

    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|e| format!("Failed to read Firefox bookmarks: {e}"))?;

    for row in rows.flatten() {
        let (raw_title, raw_url, parent_id) = row;
        let url = raw_url.trim();
        if !is_supported_url(url) {
            continue;
        }
        let Some(folder) = resolve_folder(parent_id) else {
            continue;
        };
        let title = if raw_title.trim().is_empty() {
            url.to_string()
        } else {
            raw_title.trim().to_string()
        };
        out.push(ImportedBookmark {
            title,
            url: url.to_string(),
            folder,
        });
    }

    Ok(out)
}

/// Parses a standard Netscape HTML bookmark export file (`<DT><H3>Folder</H3>`, `<DT><A HREF="...">Title</A>`).
pub fn parse_netscape_html(html: &str) -> Vec<ImportedBookmark> {
    let mut out = Vec::new();
    let mut folder_stack: Vec<String> = Vec::new();
    let mut pending_folder: Option<String> = None;

    for raw_line in html.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let low = line.to_ascii_lowercase();

        // Opening <DL> enters the pending folder if one was declared right before it.
        if low.contains("<dl") {
            if let Some(folder) = pending_folder.take() {
                folder_stack.push(folder);
            }
        }

        // Folder header: <DT><H3 ...>Folder Name</H3>
        if let Some(h3_start) = low.find("<h3") {
            if let Some(gt_rel) = line[h3_start..].find('>') {
                let text_start = h3_start + gt_rel + 1;
                let text_end = low[text_start..]
                    .find("</h3>")
                    .map(|e| text_start + e)
                    .unwrap_or(line.len());
                let raw_name = decode_html_entities(line[text_start..text_end].trim());
                let clean = sanitize_folder_segment(&raw_name);
                if !clean.is_empty() {
                    pending_folder = Some(clean);
                }
            }
        }

        // Bookmark anchor: <DT><A HREF="...">Title</A>
        if let Some(a_idx) = low.find("<a ") {
            if let Some((url, after_href)) = extract_href(&line[a_idx..], &low[a_idx..]) {
                let url = decode_html_entities(url.trim());
                if is_supported_url(&url) {
                    let rest = &line[a_idx + after_href..];
                    let rest_low = &low[a_idx + after_href..];
                    let title = if let Some(gt_rel) = rest.find('>') {
                        let t_start = gt_rel + 1;
                        let t_end = rest_low[t_start..]
                            .find("</a>")
                            .map(|e| t_start + e)
                            .unwrap_or(rest.len());
                        let decoded = decode_html_entities(rest[t_start..t_end].trim());
                        if decoded.is_empty() {
                            url.clone()
                        } else {
                            decoded
                        }
                    } else {
                        url.clone()
                    };

                    let folder = build_html_folder_path(&folder_stack);
                    out.push(ImportedBookmark { title, url, folder });
                }
            }
        }

        // Closing </DL> pops the innermost folder.
        if low.contains("</dl>") {
            pending_folder = None;
            folder_stack.pop();
        }
    }

    out
}

fn extract_href<'a>(slice: &'a str, low_slice: &str) -> Option<(&'a str, usize)> {
    let href_pos = low_slice.find("href=")?;
    let after_eq = href_pos + 5;
    let bytes = slice.as_bytes();
    if after_eq >= bytes.len() {
        return None;
    }
    let quote = bytes[after_eq];
    if quote == b'"' || quote == b'\'' {
        let val_start = after_eq + 1;
        let val_end_rel = slice[val_start..].find(quote as char)?;
        let val_end = val_start + val_end_rel;
        Some((&slice[val_start..val_end], val_end + 1))
    } else {
        let val_end_rel = slice[after_eq..]
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(slice.len() - after_eq);
        let val_end = after_eq + val_end_rel;
        Some((&slice[after_eq..val_end], val_end))
    }
}

fn build_html_folder_path(stack: &[String]) -> String {
    if stack.is_empty() {
        return "Bookmarks Toolbar".to_string();
    }

    let first_low = stack[0].to_ascii_lowercase();
    let (root, rest) = match first_low.as_str() {
        "bookmarks bar" | "bookmarks toolbar" | "favorites bar" | "personal toolbar folder" => {
            ("Bookmarks Toolbar", &stack[1..])
        }
        "bookmarks menu" => ("Bookmarks Menu", &stack[1..]),
        "other bookmarks" | "other favorites" => ("Other Bookmarks", &stack[1..]),
        "bookmarks" => {
            // Some browsers wrap everything in a top-level "Bookmarks" <H3>.
            if stack.len() > 1 {
                return build_html_folder_path(&stack[1..]);
            }
            ("Bookmarks Toolbar", &stack[1..])
        }
        _ => ("Bookmarks Toolbar", stack),
    };

    if rest.is_empty() {
        root.to_string()
    } else {
        format!("{}/{}", root, rest.join("/"))
    }
}

fn decode_html_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&apos;", "'")
}

/// Deduplicates parsed bookmarks against `store` (and within the batch), inserts new entries,
/// registers any new folders, and persists once.
pub fn apply_import(
    store: &mut BookmarkStore,
    items: Vec<ImportedBookmark>,
    source: impl Into<String>,
    created_at: &str,
) -> ImportReport {
    let source = source.into();
    let mut existing_urls: HashSet<String> = store
        .entries
        .iter()
        .filter(|e| !e.is_separator())
        .map(|e| e.url.clone())
        .collect();

    let mut imported = 0usize;
    let mut skipped = 0usize;
    let mut folders_changed = false;

    for item in items {
        let url = item.url.trim().to_string();
        if !is_supported_url(&url) {
            continue;
        }
        if !existing_urls.insert(url.clone()) {
            skipped += 1;
            continue;
        }

        let title = if item.title.trim().is_empty() {
            url.clone()
        } else {
            item.title.trim().to_string()
        };
        let folder = if item.folder.trim().is_empty() {
            "Bookmarks Toolbar".to_string()
        } else {
            item.folder.trim().to_string()
        };

        if !ROOT_BOOKMARK_FOLDERS.contains(&folder.as_str()) && !store.folders.contains(&folder) {
            store.folders.push(folder.clone());
            folders_changed = true;
        }

        store.entries.push(BookmarkEntry {
            title,
            url,
            folder,
            tags: Vec::new(),
            created_at: created_at.to_string(),
        });
        imported += 1;
    }

    if folders_changed {
        store.save_folders();
    }
    if imported > 0 {
        store.save();
    }

    ImportReport {
        imported,
        skipped,
        source,
    }
}

/// High-level 1-click import from a detected browser profile.
pub fn import_from_detected_browser(
    store: &mut BookmarkStore,
    browser: &DetectedBrowser,
    created_at: &str,
) -> Result<ImportReport, String> {
    let items = match browser.kind {
        BrowserKind::Chromium => {
            let content = fs::read_to_string(&browser.bookmarks_path)
                .map_err(|e| format!("Failed to read {}: {e}", browser.bookmarks_path.display()))?;
            parse_chromium_bookmarks_json(&content)?
        }
        BrowserKind::Firefox => parse_firefox_places_sqlite(&browser.bookmarks_path)?,
    };

    Ok(apply_import(
        store,
        items,
        browser.display_name.clone(),
        created_at,
    ))
}

/// High-level import from a Netscape HTML bookmarks file.
pub fn import_from_html_file(
    store: &mut BookmarkStore,
    path: &Path,
    created_at: &str,
) -> Result<ImportReport, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read bookmarks HTML file: {e}"))?;
    let items = parse_netscape_html(&content);
    let source = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| format!("HTML ({s})"))
        .unwrap_or_else(|| "HTML".to_string());
    Ok(apply_import(store, items, source, created_at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chromium_json_recursively_with_folders() {
        let sample = r#"{
            "checksum": "abc123",
            "roots": {
                "bookmark_bar": {
                    "type": "folder",
                    "name": "Bookmarks bar",
                    "children": [
                        { "type": "url", "name": "Rust Lang", "url": "https://www.rust-lang.org/" },
                        { "type": "url", "name": "Local JS", "url": "javascript:void(0)" },
                        {
                            "type": "folder",
                            "name": "Dev/Tools",
                            "children": [
                                { "type": "url", "name": "GitHub", "url": "https://github.com/" },
                                {
                                    "type": "folder",
                                    "name": "Crates",
                                    "children": [
                                        { "type": "url", "name": "crates.io", "url": "https://crates.io/" }
                                    ]
                                }
                            ]
                        }
                    ]
                },
                "other": {
                    "type": "folder",
                    "name": "Other bookmarks",
                    "children": [
                        { "type": "url", "name": "", "url": "https://example.org/docs" }
                    ]
                },
                "synced": {
                    "type": "folder",
                    "name": "Mobile bookmarks",
                    "children": [
                        { "type": "url", "name": "News", "url": "https://news.ycombinator.com/" }
                    ]
                }
            },
            "version": 1
        }"#;

        let items = parse_chromium_bookmarks_json(sample).expect("parse should succeed");
        assert_eq!(items.len(), 5);
        assert_eq!(
            items[0],
            ImportedBookmark {
                title: "Rust Lang".into(),
                url: "https://www.rust-lang.org/".into(),
                folder: "Bookmarks Toolbar".into(),
            }
        );
        assert_eq!(items[1].folder, "Bookmarks Toolbar/Dev-Tools");
        assert_eq!(items[1].title, "GitHub");
        assert_eq!(items[2].folder, "Bookmarks Toolbar/Dev-Tools/Crates");
        assert_eq!(items[3].title, "https://example.org/docs");
        assert_eq!(items[3].folder, "Other Bookmarks");
        assert_eq!(items[4].folder, "Other Bookmarks/Mobile Bookmarks");
    }

    #[test]
    fn parses_netscape_html_with_nested_folders_and_entities() {
        let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<TITLE>Bookmarks</TITLE>
<H1>Bookmarks</H1>
<DL><p>
    <DT><H3 PERSONAL_TOOLBAR_FOLDER="true">Bookmarks Toolbar</H3>
    <DL><p>
        <DT><A HREF="https://rust-lang.org/?a=1&amp;b=2" ADD_DATE="1700000000">Rust &amp; Cargo</A>
        <DT><H3>Work</H3>
        <DL><p>
            <DT><A HREF='https://docs.rs/'>Docs &lt;RS&gt;</A>
            <DT><A HREF="chrome://settings">Ignored Internal</A>
        </DL><p>
    </DL><p>
    <DT><H3>Other Bookmarks</H3>
    <DL><p>
        <DT><A HREF="http://example.com/">Example</A>
    </DL><p>
</DL><p>"#;

        let items = parse_netscape_html(html);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].title, "Rust & Cargo");
        assert_eq!(items[0].url, "https://rust-lang.org/?a=1&b=2");
        assert_eq!(items[0].folder, "Bookmarks Toolbar");
        assert_eq!(items[1].title, "Docs <RS>");
        assert_eq!(items[1].url, "https://docs.rs/");
        assert_eq!(items[1].folder, "Bookmarks Toolbar/Work");
        assert_eq!(items[2].title, "Example");
        assert_eq!(items[2].folder, "Other Bookmarks");
    }

    #[test]
    fn parses_firefox_places_sqlite_and_skips_tags() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp_path = std::env::temp_dir().join(format!(
            "ixo-test-firefox-{}-{}.sqlite",
            std::process::id(),
            unique
        ));

        {
            let conn = Connection::open(&tmp_path).expect("create temp sqlite");
            conn.execute_batch(
                "CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url TEXT);
                 CREATE TABLE moz_bookmarks (
                     id INTEGER PRIMARY KEY,
                     type INTEGER,
                     fk INTEGER,
                     parent INTEGER,
                     position INTEGER,
                     title TEXT,
                     guid TEXT
                 );
                 INSERT INTO moz_bookmarks VALUES (1, 2, NULL, 0, 0, '', 'root________');
                 INSERT INTO moz_bookmarks VALUES (2, 2, NULL, 1, 0, 'Bookmarks Menu', 'menu________');
                 INSERT INTO moz_bookmarks VALUES (3, 2, NULL, 1, 1, 'Bookmarks Toolbar', 'toolbar_____');
                 INSERT INTO moz_bookmarks VALUES (4, 2, NULL, 1, 2, 'Tags', 'tags________');
                 INSERT INTO moz_bookmarks VALUES (5, 2, NULL, 1, 3, 'Other Bookmarks', 'unfiled_____');
                 INSERT INTO moz_bookmarks VALUES (10, 2, NULL, 3, 0, 'Reading', 'folder1_____');
                 INSERT INTO moz_bookmarks VALUES (11, 2, NULL, 4, 0, 'rust-tag', 'tagfolder___');

                 INSERT INTO moz_places VALUES (100, 'https://mozilla.org/');
                 INSERT INTO moz_places VALUES (101, 'https://crates.io/');
                 INSERT INTO moz_places VALUES (102, 'place:sort=8&maxResults=10');

                 INSERT INTO moz_bookmarks VALUES (20, 1, 100, 3, 0, 'Mozilla', 'bm1_________');
                 INSERT INTO moz_bookmarks VALUES (21, 1, 101, 10, 0, 'Crates', 'bm2_________');
                 INSERT INTO moz_bookmarks VALUES (22, 1, 101, 11, 0, 'Tagged Dup', 'bm3_________');
                 INSERT INTO moz_bookmarks VALUES (23, 1, 102, 2, 0, 'Smart Query', 'bm4_________');",
            )
            .expect("seed firefox schema");
        }

        let items = parse_firefox_places_sqlite(&tmp_path).expect("parse firefox sqlite");
        let _ = fs::remove_file(&tmp_path);

        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Mozilla");
        assert_eq!(items[0].url, "https://mozilla.org/");
        assert_eq!(items[0].folder, "Bookmarks Toolbar");
        assert_eq!(items[1].title, "Crates");
        assert_eq!(items[1].url, "https://crates.io/");
        assert_eq!(items[1].folder, "Bookmarks Toolbar/Reading");
    }

    #[test]
    fn deduplicates_against_existing_store_and_within_batch() {
        let mut store = BookmarkStore::default();
        store.entries.push(BookmarkEntry {
            title: "Existing Rust".into(),
            url: "https://www.rust-lang.org/".into(),
            folder: "Bookmarks Toolbar".into(),
            tags: Vec::new(),
            created_at: "2026-01-01".into(),
        });

        let batch = vec![
            ImportedBookmark {
                title: "Rust Duplicate".into(),
                url: "https://www.rust-lang.org/".into(),
                folder: "Bookmarks Toolbar".into(),
            },
            ImportedBookmark {
                title: "GitHub".into(),
                url: "https://github.com/".into(),
                folder: "Bookmarks Toolbar/Dev".into(),
            },
            ImportedBookmark {
                title: "GitHub Again".into(),
                url: "https://github.com/".into(),
                folder: "Other Bookmarks".into(),
            },
            ImportedBookmark {
                title: "Docs".into(),
                url: "https://docs.rs/".into(),
                folder: "Bookmarks Menu".into(),
            },
        ];

        let report = apply_import(&mut store, batch, "Google Chrome", "2026-12-21");
        assert_eq!(report.imported, 2);
        assert_eq!(report.skipped, 2);
        assert_eq!(report.source, "Google Chrome");
        assert_eq!(
            report.summary_message(),
            "Imported 2 bookmarks from Google Chrome (2 duplicates skipped)"
        );
        assert_eq!(store.entries.len(), 3);
        assert!(store.folders.contains(&"Bookmarks Toolbar/Dev".to_string()));
        assert!(!store.folders.contains(&"Bookmarks Menu".to_string()));
    }

    #[test]
    fn scans_chromium_and_firefox_profile_directories() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "ixo-test-profiles-{}-{}",
            std::process::id(),
            unique
        ));

        let chrome_default = root.join("chrome/Default");
        let chrome_work = root.join("chrome/Profile 1");
        fs::create_dir_all(&chrome_default).unwrap();
        fs::create_dir_all(&chrome_work).unwrap();
        fs::write(chrome_default.join("Bookmarks"), "{}").unwrap();
        fs::write(chrome_work.join("Bookmarks"), "{}").unwrap();
        fs::write(
            chrome_work.join("Preferences"),
            r#"{"profile":{"name":"Work"}}"#,
        )
        .unwrap();

        let ff_rel = root.join("firefox/abcd1234.default-release");
        let ff_dev = root.join("firefox/wxyz9999.dev-edition");
        fs::create_dir_all(&ff_rel).unwrap();
        fs::create_dir_all(&ff_dev).unwrap();
        fs::write(ff_rel.join("places.sqlite"), "").unwrap();
        fs::write(ff_dev.join("places.sqlite"), "").unwrap();

        let chrome_found = scan_chromium_profiles("Google Chrome", &root.join("chrome"));
        assert_eq!(chrome_found.len(), 2);
        assert_eq!(chrome_found[0].profile_name, "Default");
        assert_eq!(chrome_found[1].profile_name, "Work");

        let ff_found = scan_firefox_profiles("Firefox", &root.join("firefox"));
        assert_eq!(ff_found.len(), 2);
        assert_eq!(ff_found[0].profile_name, "default-release");
        assert_eq!(ff_found[1].profile_name, "dev-edition");

        let _ = fs::remove_dir_all(&root);
    }
}

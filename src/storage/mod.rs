use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadStatus {
    InProgress,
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

static CUSTOM_DOWNLOADS_DIR: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();
static ASK_WHERE_TO_SAVE: AtomicBool = AtomicBool::new(false);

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
        if let Ok(json) = serde_json::to_string(&self.entries) {
            std::thread::spawn(move || {
                let _ = fs::write(path, json);
            });
        }
    }

    pub fn record(&mut self, title: String, url: String, visited_at: String, visited_date: String) {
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

    pub fn remove_for_host(&mut self, host: &str) {
        let host_l = host.trim().to_lowercase();
        if host_l.is_empty() {
            return;
        }
        self.entries.retain(|e| !e.url.to_lowercase().contains(&host_l));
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
        self.entries
            .retain(|e| e.status == DownloadStatus::InProgress);
        self.save();
    }
}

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
}

impl BookmarkStore {
    fn file_path() -> PathBuf {
        data_dir().join("bookmarks.json")
    }

    fn folders_file_path() -> PathBuf {
        data_dir().join("bookmark_folders.json")
    }

    pub fn load() -> Self {
        let entries = fs::read_to_string(Self::file_path())
            .ok()
            .and_then(|c| serde_json::from_str::<Vec<BookmarkEntry>>(&c).ok())
            .unwrap_or_default();
        let folders = fs::read_to_string(Self::folders_file_path())
            .ok()
            .and_then(|c| serde_json::from_str::<Vec<String>>(&c).ok())
            .unwrap_or_default();
        Self { entries, folders }
    }

    pub fn save(&self) {
        let path = Self::file_path();
        if let Ok(json) = serde_json::to_string(&self.entries) {
            std::thread::spawn(move || {
                let _ = fs::write(path, json);
            });
        }
    }

    pub fn save_folders(&self) {
        let path = Self::folders_file_path();
        if let Ok(json) = serde_json::to_string_pretty(&self.folders) {
            let _ = fs::write(path, json);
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
        // Include any orphan non-root folder if present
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionState {
    Ask,
    Allow,
    Block,
}

impl Default for PermissionState {
    fn default() -> Self {
        Self::Ask
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SitePermissionKind {
    Notifications,
    Camera,
    Microphone,
    Location,
    Clipboard,
}

impl SitePermissionKind {
    pub const ALL: [SitePermissionKind; 5] = [
        SitePermissionKind::Notifications,
        SitePermissionKind::Camera,
        SitePermissionKind::Microphone,
        SitePermissionKind::Location,
        SitePermissionKind::Clipboard,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Notifications => "Send notifications",
            Self::Camera => "Use the camera",
            Self::Microphone => "Use the microphone",
            Self::Location => "Access your location",
            Self::Clipboard => "Read & write clipboard",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SitePref {
    #[serde(default = "default_true")]
    pub shield_enabled: bool,
    #[serde(default)]
    pub permissions: std::collections::HashMap<SitePermissionKind, PermissionState>,
}

fn default_true() -> bool {
    true
}

impl Default for SitePref {
    fn default() -> Self {
        Self {
            shield_enabled: true,
            permissions: std::collections::HashMap::new(),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SitePrefsStore {
    pub sites: std::collections::HashMap<String, SitePref>,
}

impl SitePrefsStore {
    fn file_path() -> PathBuf {
        data_dir().join("site_prefs.json")
    }

    pub fn load() -> Self {
        let path = Self::file_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(store) = serde_json::from_str::<SitePrefsStore>(&content) {
                return store;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::file_path();
        if let Ok(json) = serde_json::to_string_pretty(&self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn shield_enabled(&self, host: &str) -> bool {
        self.sites
            .get(&host.to_lowercase())
            .map(|p| p.shield_enabled)
            .unwrap_or(true)
    }

    pub fn set_shield_enabled(&mut self, host: &str, enabled: bool) {
        let entry = self.sites.entry(host.to_lowercase()).or_default();
        entry.shield_enabled = enabled;
        self.save();
    }

    pub fn permission(&self, host: &str, kind: SitePermissionKind) -> PermissionState {
        self.sites
            .get(&host.to_lowercase())
            .and_then(|p| p.permissions.get(&kind).copied())
            .unwrap_or(PermissionState::Ask)
    }

    pub fn set_permission(&mut self, host: &str, kind: SitePermissionKind, state: PermissionState) {
        let entry = self.sites.entry(host.to_lowercase()).or_default();
        if state == PermissionState::Ask {
            entry.permissions.remove(&kind);
        } else {
            entry.permissions.insert(kind, state);
        }
        self.save();
    }

    pub fn shield_disabled_hosts(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .sites
            .iter()
            .filter(|(_, pref)| !pref.shield_enabled)
            .map(|(h, _)| h.clone())
            .collect();
        out.sort();
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTab {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub is_pinned: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionState {
    pub tabs: Vec<SessionTab>,
    pub active_index: usize,
}

impl SessionState {
    fn file_path() -> PathBuf {
        data_dir().join("session.json")
    }

    pub fn load() -> Option<Self> {
        let content = fs::read_to_string(Self::file_path()).ok()?;
        let state = serde_json::from_str::<SessionState>(&content).ok()?;
        if state.tabs.is_empty() {
            None
        } else {
            Some(state)
        }
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(Self::file_path(), json);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordEntry {
    pub id: u64,
    pub origin: String,
    pub username: String,
    pub password: String,
    pub updated_at: String,
}

/// Extracts normalized `scheme://host[:port]` from a URL for credential matching.
pub fn normalize_origin(url: &str) -> Option<String> {
    let (scheme, rest) = if let Some(r) = url.strip_prefix("https://") {
        ("https", r)
    } else if let Some(r) = url.strip_prefix("http://") {
        ("http", r)
    } else {
        return None;
    };
    let host_port = rest.split(['/', '?', '#']).next()?;
    if host_port.is_empty() {
        None
    } else {
        Some(format!("{}://{}", scheme, host_port.to_lowercase()))
    }
}

#[derive(Debug)]
pub struct PasswordStore {
    pub entries: Vec<PasswordEntry>,
    next_id: u64,
}

impl Default for PasswordStore {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            next_id: 1,
        }
    }
}

impl PasswordStore {
    fn file_path() -> PathBuf {
        data_dir().join("passwords.json")
    }

    pub fn load() -> Self {
        let path = Self::file_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(entries) = serde_json::from_str::<Vec<PasswordEntry>>(&content) {
                let next_id = entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
                return Self { entries, next_id };
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = Self::file_path();
        if let Ok(json) = serde_json::to_string_pretty(&self.entries) {
            if fs::write(&path, json).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
                }
            }
        }
    }

    fn upsert_mem(
        &mut self,
        origin: String,
        username: String,
        password: String,
        updated_at: String,
    ) {
        let norm_origin = normalize_origin(&origin).unwrap_or_else(|| origin.to_lowercase());
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.origin.eq_ignore_ascii_case(&norm_origin) && e.username == username)
        {
            existing.password = password;
            existing.updated_at = updated_at;
        } else {
            let id = self.next_id.max(1);
            self.next_id = id + 1;
            self.entries.insert(
                0,
                PasswordEntry {
                    id,
                    origin: norm_origin,
                    username,
                    password,
                    updated_at,
                },
            );
        }
    }

    pub fn upsert(
        &mut self,
        origin: String,
        username: String,
        password: String,
        updated_at: String,
    ) {
        self.upsert_mem(origin, username, password, updated_at);
        self.save();
    }

    pub fn update_by_id(
        &mut self,
        id: u64,
        origin: String,
        username: String,
        password: String,
        updated_at: String,
    ) {
        let norm_origin = normalize_origin(&origin).unwrap_or_else(|| origin.to_lowercase());
        if let Some(existing) = self.entries.iter_mut().find(|e| e.id == id) {
            existing.origin = norm_origin;
            existing.username = username;
            existing.password = password;
            existing.updated_at = updated_at;
            self.save();
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.entries.retain(|e| e.id != id);
        self.save();
    }

    pub fn for_origin(&self, url_or_origin: &str) -> Vec<&PasswordEntry> {
        let target = normalize_origin(url_or_origin).unwrap_or_else(|| url_or_origin.to_lowercase());
        self.entries
            .iter()
            .filter(|e| e.origin.eq_ignore_ascii_case(&target))
            .collect()
    }

    pub fn find_exact(&self, url_or_origin: &str, username: &str) -> Option<&PasswordEntry> {
        let target = normalize_origin(url_or_origin).unwrap_or_else(|| url_or_origin.to_lowercase());
        self.entries
            .iter()
            .find(|e| e.origin.eq_ignore_ascii_case(&target) && e.username == username)
    }

    pub fn export_csv(&self, path: &std::path::Path) -> std::io::Result<usize> {
        let mut out = String::from("url,username,password\n");
        let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        for e in &self.entries {
            out.push_str(&format!("{},{},{}\n", esc(&e.origin), esc(&e.username), esc(&e.password)));
        }
        fs::write(path, out)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        }
        Ok(self.entries.len())
    }

    pub fn import_csv(&mut self, path: &std::path::Path, updated_at: String) -> std::io::Result<usize> {
        let content = fs::read_to_string(path)?;
        let mut count = 0usize;
        for (idx, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() || (idx == 0 && trimmed.to_lowercase().contains("username")) {
                continue;
            }
            let cols = parse_csv_line(trimmed);
            if cols.len() >= 3 {
                let origin = cols[0].trim().to_string();
                let user = cols[1].trim().to_string();
                let pass = cols[2].clone();
                if !origin.is_empty() && !pass.is_empty() {
                    self.upsert_mem(origin, user, pass, updated_at.clone());
                    count += 1;
                }
            }
        }
        if count > 0 {
            self.save();
        }
        Ok(count)
    }
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_quotes = true;
        } else if c == ',' {
            fields.push(cur.clone());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    fields.push(cur);
    fields
}

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        let vals = [a, b, c, d, e, f, g, hh];
        for (slot, val) in h.iter_mut().zip(vals) {
            *slot = slot.wrapping_add(val);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn hash_primary_password(pass: &str) -> String {
    if pass.is_empty() {
        return String::new();
    }
    let salted = format!("shoclaw_vault_salt_v1:{}", pass);
    let digest = sha256_bytes(salted.as_bytes());
    let mut hex = String::from("shoclaw_v1:");
    for b in digest {
        hex.push_str(&format!("{:02x}", b));
    }
    hex
}

pub fn verify_primary_password(pass: &str, stored: &str) -> bool {
    if stored.is_empty() {
        return true;
    }
    hash_primary_password(pass) == stored
}

pub fn generate_strong_password(len: usize) -> String {
    const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
    const DIGITS: &[u8] = b"23456789";
    const SYMBOLS: &[u8] = b"!@#$%^&*-_+=";
    const ALL: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_+=";

    let target_len = len.max(12);
    let mut rand_bytes = vec![0u8; target_len + 8];
    if let Ok(mut f) = fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = f.read_exact(&mut rand_bytes);
    } else {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x517cc1b727220a95);
        for (i, slot) in rand_bytes.iter_mut().enumerate() {
            *slot = ((nanos.wrapping_mul((i as u64) + 17) >> ((i % 7) * 5)) & 0xff) as u8;
        }
    }

    let mut chars = Vec::with_capacity(target_len);
    chars.push(UPPER[rand_bytes[0] as usize % UPPER.len()] as char);
    chars.push(LOWER[rand_bytes[1] as usize % LOWER.len()] as char);
    chars.push(DIGITS[rand_bytes[2] as usize % DIGITS.len()] as char);
    chars.push(SYMBOLS[rand_bytes[3] as usize % SYMBOLS.len()] as char);
    for i in 4..target_len {
        chars.push(ALL[rand_bytes[i] as usize % ALL.len()] as char);
    }
    // Fisher-Yates shuffle using remaining entropy
    for i in (1..chars.len()).rev() {
        let j = (rand_bytes[i % rand_bytes.len()] as usize + rand_bytes[(i + 3) % rand_bytes.len()] as usize) % (i + 1);
        chars.swap(i, j);
    }
    chars.into_iter().collect()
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
            "shoclaw://start".into(),
            "19:50".into(),
            "Today".into(),
        );
        assert!(store.entries.is_empty());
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
        let hash = hash_primary_password("MySecretVault#9");
        assert!(hash.starts_with("shoclaw_v1:"));
        assert!(verify_primary_password("MySecretVault#9", &hash));
        assert!(!verify_primary_password("wrong", &hash));

        let pw = generate_strong_password(16);
        assert_eq!(pw.len(), 16);
        assert!(pw.chars().any(|c| c.is_ascii_uppercase()));
        assert!(pw.chars().any(|c| c.is_ascii_lowercase()));
        assert!(pw.chars().any(|c| c.is_ascii_digit()));
        assert!(pw.chars().any(|c| !c.is_ascii_alphanumeric()));
    }

    #[test]
    fn test_bookmark_folders_separators_and_urls() {
        let mut store = BookmarkStore::default();
        let dev_path = store
            .create_folder("Bookmarks Toolbar", "Dev Tools/Rust")
            .unwrap();
        assert_eq!(dev_path, "Bookmarks Toolbar/Dev Tools-Rust");
        assert_eq!(BookmarkStore::folder_display_name(&dev_path), "Dev Tools-Rust");
        assert_eq!(BookmarkStore::folder_parent(&dev_path), Some("Bookmarks Toolbar"));

        let sub_path = store.create_folder(&dev_path, "Crates").unwrap();
        assert_eq!(store.child_folders("Bookmarks Toolbar"), vec![dev_path.clone()]);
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
        assert!(store.entries.iter().any(|e| e.url == "shoclaw://separator/1"));
        assert!(!store.is_bookmarked("shoclaw://separator/1"));
        assert!(store.is_bookmarked("https://docs.rs"));

        let urls = store.all_urls_in_folder_recursive("Bookmarks Toolbar");
        assert_eq!(urls, vec!["https://docs.rs", "https://crates.io"]);

        let renamed = store.rename_folder(&dev_path, "Rust Ecosystem").unwrap();
        assert_eq!(renamed, "Bookmarks Toolbar/Rust Ecosystem");
        assert!(store
            .entries
            .iter()
            .any(|e| e.url == "https://crates.io" && e.folder == "Bookmarks Toolbar/Rust Ecosystem/Crates"));

        store.delete_folder(&renamed);
        assert!(!store.is_bookmarked("https://docs.rs"));
        assert!(!store.is_bookmarked("https://crates.io"));
    }
}

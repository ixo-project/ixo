//! Phishing and malware site protection, Ixo's take on Safe Browsing.
//!
//! Google Safe Browsing needs an API key (which anyone could pull out of the app) and its simple
//! lookup mode sends every visited URL to Google. Ixo instead downloads two public, community
//! maintained blocklists once a week (the same ones uBlock Origin offers: the Phishing URL
//! Blocklist and URLhaus' online malware URLs) and matches pages locally, so no browsing data
//! leaves the device.
//!
//! Matching covers whole hosts (and their subdomains) and host + path prefixes. A match on a top
//! level navigation shows a warning; a match inside an iframe is cancelled silently.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatKind {
    Phishing,
    Malware,
}

impl ThreatKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ThreatKind::Phishing => "phishing",
            ThreatKind::Malware => "malware",
        }
    }
}

#[derive(Default)]
struct ThreatDb {
    hosts: HashMap<String, ThreatKind>,
    /// host -> lowercase path prefixes (starting with '/') listed for that host.
    paths: HashMap<String, Vec<(String, ThreatKind)>>,
}

impl ThreatDb {
    fn len(&self) -> usize {
        self.hosts.len() + self.paths.values().map(Vec::len).sum::<usize>()
    }
}

/// File names in `<data>/filters/` and where they are fetched from (primary, then mirror).
pub const SOURCES: &[(&str, &[&str])] = &[
    (
        "threats-phishing.txt",
        &[
            "https://malware-filter.gitlab.io/malware-filter/phishing-filter.txt",
            "https://malware-filter.pages.dev/phishing-filter.txt",
        ],
    ),
    (
        "threats-malware.txt",
        &[
            "https://malware-filter.gitlab.io/malware-filter/urlhaus-filter-online.txt",
            "https://malware-filter.pages.dev/urlhaus-filter-online.txt",
        ],
    ),
];

static ENABLED: AtomicBool = AtomicBool::new(true);
static DB: OnceLock<RwLock<ThreatDb>> = OnceLock::new();
static SESSION_ALLOWED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

fn db() -> &'static RwLock<ThreatDb> {
    DB.get_or_init(|| RwLock::new(load_from_disk()))
}

fn kind_for_file(name: &str) -> ThreatKind {
    if name.contains("malware") {
        ThreatKind::Malware
    } else {
        ThreatKind::Phishing
    }
}

fn load_from_disk() -> ThreatDb {
    let mut db = ThreatDb::default();
    let dir = crate::storage::data_dir().join("filters");
    for (name, _) in SOURCES {
        if let Ok(text) = std::fs::read_to_string(dir.join(name)) {
            parse_list_into(&text, kind_for_file(name), &mut db);
        }
    }
    db
}

/// Re-reads the lists after a download.
pub fn reload() {
    let fresh = load_from_disk();
    let count = fresh.len();
    if let Ok(mut guard) = db().write() {
        *guard = fresh;
    }
    println!("[Shield] Loaded {count} phishing/malware entries");
}

/// Loads the lists in the background so the first navigation never waits on disk.
pub fn warm_up() {
    let _ = std::thread::Builder::new()
        .name("ixo-threat-db".to_string())
        .spawn(|| {
            let _ = db();
        });
}

fn is_host_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || c == '-'
        || c == '.'
        || c == '_'
        || c == ':'
        || c == '['
        || c == ']'
}

/// Parses uBlock/ABP network lines (`||host^`, `||host/path`), hosts-file lines
/// (`0.0.0.0 host`) and plain domains. Cosmetic rules, exceptions and comments are ignored.
fn parse_list_into(text: &str, kind: ThreatKind, db: &mut ThreatDb) {
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty()
            || line.starts_with('!')
            || line.starts_with('#')
            || line.starts_with('[')
            || line.starts_with("@@")
            || line.contains("##")
            || line.contains("#@#")
            || line.contains("#?#")
        {
            continue;
        }
        let mut entry = line;
        if let Some((first, rest)) = entry.split_once(char::is_whitespace) {
            // hosts-file format: "0.0.0.0 example.com"
            if matches!(first, "0.0.0.0" | "127.0.0.1" | "::") {
                entry = rest.trim();
            }
        }
        let entry = entry
            .trim_start_matches("||")
            .trim_start_matches('|')
            .split('$')
            .next()
            .unwrap_or("")
            .trim_end_matches('|')
            .trim_end_matches('^');
        let entry = entry
            .strip_prefix("https://")
            .or_else(|| entry.strip_prefix("http://"))
            .unwrap_or(entry);
        if entry.contains('*') || entry.is_empty() {
            continue;
        }
        let (host, path) = match entry.find('/') {
            Some(i) => (&entry[..i], &entry[i..]),
            None => (entry, ""),
        };
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        // A bare TLD or a host without a dot (except IPv6) would block far too much.
        if host.is_empty()
            || !host.chars().all(is_host_char)
            || (!host.contains('.') && !host.contains(':'))
        {
            continue;
        }
        let path = path.trim_end_matches('^').to_ascii_lowercase();
        if path.is_empty() || path == "/" {
            db.hosts.insert(host, kind);
        } else {
            db.paths.entry(host).or_default().push((path, kind));
        }
    }
}

fn split_url(url: &str) -> Option<(String, String)> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let authority = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority);
    let host = if authority.starts_with('[') {
        authority.split(']').next().map(|h| format!("{h}]"))?
    } else {
        authority.split(':').next()?.to_string()
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    let path = rest[end..]
        .split('#')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let path = if path.is_empty() {
        "/".to_string()
    } else {
        path
    };
    Some((host, path))
}

fn lookup(db: &ThreatDb, url: &str) -> Option<ThreatKind> {
    let (host, path) = split_url(url)?;
    let mut candidate: &str = &host;
    loop {
        if let Some(kind) = db.hosts.get(candidate) {
            return Some(*kind);
        }
        if let Some(prefixes) = db.paths.get(candidate) {
            for (prefix, kind) in prefixes {
                if path.starts_with(prefix.as_str()) {
                    return Some(*kind);
                }
            }
        }
        match candidate.split_once('.') {
            Some((_, parent)) if parent.contains('.') => candidate = parent,
            _ => return None,
        }
    }
}

/// The host part of `url` (lowercase), for messages and the "visit anyway" list.
pub fn host_of(url: &str) -> Option<String> {
    split_url(url).map(|(h, _)| h)
}

fn session_allowed(host: &str) -> bool {
    SESSION_ALLOWED
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|s| s.contains(host)))
        .unwrap_or(false)
}

/// The user chose "Visit anyway": stop warning about this host until Ixo restarts.
pub fn allow_for_session(host: &str) {
    if let Ok(mut g) = SESSION_ALLOWED.lock() {
        g.get_or_insert_with(HashSet::new)
            .insert(host.to_ascii_lowercase());
    }
}

/// Returns the threat type when `url` is on a phishing or malware list and the user has not
/// chosen to visit that host anyway.
pub fn check_url(url: &str) -> Option<ThreatKind> {
    if !is_enabled() {
        return None;
    }
    let kind = {
        let guard = db().read().ok()?;
        lookup(&guard, url)?
    };
    let host = host_of(url)?;
    if session_allowed(&host) {
        return None;
    }
    Some(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_db() -> ThreatDb {
        let mut db = ThreatDb::default();
        parse_list_into(
            "! Title: Phishing URL Blocklist\n\
             ||login-paypa1.example^$all\n\
             ||sites.google.com/view/fake-bank\n\
             0.0.0.0 bad-hosts-format.test\n\
             plain-domain.test\n\
             example.com##.ad\n\
             @@||allowed.test^\n\
             ||com^\n\
             ||*.wild.test^\n",
            ThreatKind::Phishing,
            &mut db,
        );
        parse_list_into(
            "||203.0.113.9/bins/x86\n||malware-cdn.test^\n",
            ThreatKind::Malware,
            &mut db,
        );
        db
    }

    #[test]
    fn blocks_listed_hosts_and_subdomains() {
        let db = sample_db();
        assert_eq!(
            lookup(&db, "https://login-paypa1.example/"),
            Some(ThreatKind::Phishing)
        );
        assert_eq!(
            lookup(&db, "https://secure.login-paypa1.example/x?y"),
            Some(ThreatKind::Phishing)
        );
        assert_eq!(
            lookup(&db, "http://bad-hosts-format.test/"),
            Some(ThreatKind::Phishing)
        );
        assert_eq!(
            lookup(&db, "https://plain-domain.test"),
            Some(ThreatKind::Phishing)
        );
        assert_eq!(
            lookup(&db, "https://malware-cdn.test:8443/a"),
            Some(ThreatKind::Malware)
        );
        assert_eq!(
            lookup(&db, "https://user@malware-cdn.test/"),
            Some(ThreatKind::Malware)
        );
    }

    #[test]
    fn path_entries_only_match_their_prefix() {
        let db = sample_db();
        assert_eq!(
            lookup(&db, "https://sites.google.com/view/fake-bank/login"),
            Some(ThreatKind::Phishing)
        );
        assert_eq!(
            lookup(&db, "https://sites.google.com/view/my-real-site"),
            None
        );
        assert_eq!(lookup(&db, "https://google.com/"), None);
        assert_eq!(
            lookup(&db, "http://203.0.113.9/bins/x86"),
            Some(ThreatKind::Malware)
        );
        assert_eq!(lookup(&db, "http://203.0.113.9/"), None);
    }

    #[test]
    fn ignores_comments_cosmetics_exceptions_and_overly_broad_rules() {
        let db = sample_db();
        assert_eq!(lookup(&db, "https://example.com/"), None);
        assert_eq!(lookup(&db, "https://allowed.test/"), None);
        assert_eq!(lookup(&db, "https://anything.com/"), None);
        assert_eq!(lookup(&db, "https://a.wild.test/"), None);
        assert_eq!(lookup(&db, "ixo://settings"), None);
        assert_eq!(lookup(&db, "file:///etc/passwd"), None);
    }

    #[test]
    fn host_of_handles_ports_and_userinfo() {
        assert_eq!(
            host_of("https://User@Example.COM:8080/a").as_deref(),
            Some("example.com")
        );
        assert_eq!(host_of("http://[::1]:80/").as_deref(), Some("[::1]"));
        assert_eq!(host_of("about:blank"), None);
    }
}

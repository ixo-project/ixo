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
//!
//! Memory layout: hosts are stored as sorted, deduplicated 128-bit truncated SHA-256 hashes in
//! flat `Vec<u128>` buffers (16 bytes/host, zero per-entry heap `String`s) and path prefixes are
//! packed into a single contiguous string arena, queried via `binary_search` / `partition_point`.

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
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

    /// Lower rank takes precedence when the same host/path appears in both lists.
    #[inline]
    fn precedence_rank(self) -> u8 {
        match self {
            ThreatKind::Malware => 0,
            ThreatKind::Phishing => 1,
        }
    }
}

#[derive(Clone, Copy)]
struct PathSpan {
    offset: u32,
    len: u32,
    kind: ThreatKind,
}

#[derive(Default)]
struct ThreatDb {
    /// Sorted 128-bit hashes of lowercase malware hosts (takes precedence over phishing).
    malware_hosts: Vec<u128>,
    /// Sorted 128-bit hashes of lowercase phishing hosts (disjoint from `malware_hosts`).
    phishing_hosts: Vec<u128>,
    /// Sorted 128-bit host hashes parallel to `path_spans`; for equal hashes, malware rules
    /// appear before phishing rules.
    path_hosts: Vec<u128>,
    path_spans: Vec<PathSpan>,
    /// Contiguous UTF-8 arena storing all lowercase path prefixes (each starting with '/').
    path_arena: String,
}

impl ThreatDb {
    fn len(&self) -> usize {
        self.malware_hosts.len() + self.phishing_hosts.len() + self.path_hosts.len()
    }
}

#[derive(Default)]
struct ThreatDbBuilder {
    malware_hosts: Vec<u128>,
    phishing_hosts: Vec<u128>,
    paths: Vec<(u128, u8, String)>,
}

impl ThreatDbBuilder {
    fn build(mut self) -> ThreatDb {
        self.malware_hosts.sort_unstable();
        self.malware_hosts.dedup();
        self.malware_hosts.shrink_to_fit();

        self.phishing_hosts.sort_unstable();
        self.phishing_hosts.dedup();
        if !self.malware_hosts.is_empty() {
            // Two-pointer O(P + M) removal of any host already present in `malware_hosts`
            // so Malware strictly takes precedence and `len()` never double-counts.
            let malware = &self.malware_hosts;
            let mut mi = 0;
            self.phishing_hosts.retain(|&h| {
                while mi < malware.len() && malware[mi] < h {
                    mi += 1;
                }
                mi >= malware.len() || malware[mi] != h
            });
        }
        self.phishing_hosts.shrink_to_fit();

        // Deduplicate identical (host_hash, path) pairs keeping the highest-precedence kind.
        self.paths
            .sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.2.cmp(&b.2)).then_with(|| a.1.cmp(&b.1)));
        self.paths
            .dedup_by(|later, earlier| later.0 == earlier.0 && later.2 == earlier.2);
        // Order by (host_hash, precedence_rank, path) so malware path rules match before phishing.
        self.paths
            .sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));

        let total_arena_bytes: usize = self.paths.iter().map(|(_, _, p)| p.len()).sum();
        let mut path_hosts = Vec::with_capacity(self.paths.len());
        let mut path_spans = Vec::with_capacity(self.paths.len());
        let mut path_arena = String::with_capacity(total_arena_bytes);

        for (host_hash, rank, prefix) in self.paths {
            let Ok(offset) = u32::try_from(path_arena.len()) else {
                break;
            };
            let Ok(len) = u32::try_from(prefix.len()) else {
                continue;
            };
            let kind = if rank == 0 {
                ThreatKind::Malware
            } else {
                ThreatKind::Phishing
            };
            path_arena.push_str(&prefix);
            path_hosts.push(host_hash);
            path_spans.push(PathSpan { offset, len, kind });
        }

        path_hosts.shrink_to_fit();
        path_spans.shrink_to_fit();
        path_arena.shrink_to_fit();

        ThreatDb {
            malware_hosts: self.malware_hosts,
            phishing_hosts: self.phishing_hosts,
            path_hosts,
            path_spans,
            path_arena,
        }
    }
}

/// Deterministic 128-bit truncated SHA-256 hash of a lowercase host string.
#[inline]
fn hash_host(host_lower: &str) -> u128 {
    let digest = ring::digest::digest(&ring::digest::SHA256, host_lower.as_bytes());
    let bytes: [u8; 16] = digest.as_ref()[..16]
        .try_into()
        .expect("SHA-256 digest is always 32 bytes");
    u128::from_le_bytes(bytes)
}

/// Hashes an ASCII host case-insensitively without heap allocation for normal DNS lengths.
#[inline]
fn hash_host_ascii_ci(host: &str) -> u128 {
    if !host.bytes().any(|b| b.is_ascii_uppercase()) {
        return hash_host(host);
    }
    if host.len() <= 256 {
        let mut buf = [0u8; 256];
        for (dst, &src) in buf[..host.len()].iter_mut().zip(host.as_bytes()) {
            *dst = src.to_ascii_lowercase();
        }
        let digest = ring::digest::digest(&ring::digest::SHA256, &buf[..host.len()]);
        let bytes: [u8; 16] = digest.as_ref()[..16]
            .try_into()
            .expect("SHA-256 digest is always 32 bytes");
        return u128::from_le_bytes(bytes);
    }
    let lowered = host.to_ascii_lowercase();
    hash_host(&lowered)
}

fn trim_heap_after_load() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> std::os::raw::c_int;
        }
        unsafe {
            let _ = malloc_trim(0);
        }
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
    let mut builder = ThreatDbBuilder::default();
    let dir = crate::storage::data_dir().join("filters");
    let mut line = String::new();
    for (name, _) in SOURCES {
        let Ok(file) = std::fs::File::open(dir.join(name)) else {
            continue;
        };
        let kind = kind_for_file(name);
        let mut reader = BufReader::new(file);
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => parse_line_into(&line, kind, &mut builder),
            }
        }
    }
    drop(line);
    let db = builder.build();
    trim_heap_after_load();
    db
}

/// Re-reads the lists after a download.
pub fn reload() {
    let fresh = load_from_disk();
    let count = fresh.len();
    let old = db()
        .write()
        .ok()
        .map(|mut guard| std::mem::replace(&mut *guard, fresh));
    drop(old);
    trim_heap_after_load();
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

fn parse_line_into(raw: &str, kind: ThreatKind, builder: &mut ThreatDbBuilder) {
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
        return;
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
        return;
    }
    let (host, path) = match entry.find('/') {
        Some(i) => (&entry[..i], &entry[i..]),
        None => (entry, ""),
    };
    let host = host.trim_end_matches('.');
    // A bare TLD or a host without a dot (except IPv6) would block far too much.
    if host.is_empty()
        || !host.chars().all(is_host_char)
        || (!host.contains('.') && !host.contains(':'))
    {
        return;
    }
    let host_hash = hash_host_ascii_ci(host);
    let path = path.trim_end_matches('^');
    if path.is_empty() || path == "/" {
        match kind {
            ThreatKind::Malware => builder.malware_hosts.push(host_hash),
            ThreatKind::Phishing => builder.phishing_hosts.push(host_hash),
        }
    } else {
        builder
            .paths
            .push((host_hash, kind.precedence_rank(), path.to_ascii_lowercase()));
    }
}

/// Parses uBlock/ABP network lines (`||host^`, `||host/path`), hosts-file lines
/// (`0.0.0.0 host`) and plain domains. Cosmetic rules, exceptions and comments are ignored.
#[cfg(test)]
fn parse_list_into(text: &str, kind: ThreatKind, builder: &mut ThreatDbBuilder) {
    for raw in text.lines() {
        parse_line_into(raw, kind, builder);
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
        let hash = hash_host(candidate);
        if db.malware_hosts.binary_search(&hash).is_ok() {
            return Some(ThreatKind::Malware);
        }
        if db.phishing_hosts.binary_search(&hash).is_ok() {
            return Some(ThreatKind::Phishing);
        }
        let start = db.path_hosts.partition_point(|&h| h < hash);
        let mut i = start;
        while i < db.path_hosts.len() && db.path_hosts[i] == hash {
            let span = db.path_spans[i];
            let prefix =
                &db.path_arena[span.offset as usize..(span.offset + span.len) as usize];
            if path.starts_with(prefix) {
                return Some(span.kind);
            }
            i += 1;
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
        let mut builder = ThreatDbBuilder::default();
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
            &mut builder,
        );
        parse_list_into(
            "||203.0.113.9/bins/x86\n||malware-cdn.test^\n",
            ThreatKind::Malware,
            &mut builder,
        );
        builder.build()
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

    #[test]
    fn threat_kind_precedence_and_subdomain_specificity() {
        // Order-independent precedence: Malware overrides Phishing for the same host or path.
        let mut builder = ThreatDbBuilder::default();
        parse_list_into(
            "||both-a.test^\n\
             ||both-b.test^\n\
             ||parent-mal.test^\n\
             ||shared.test/drop\n\
             ||shared.test/drop/payload\n",
            ThreatKind::Malware,
            &mut builder,
        );
        parse_list_into(
            "||BOTH-A.test^\n\
             ||both-b.test^\n\
             ||sub.parent-mal.test^\n\
             ||shared.test/drop\n",
            ThreatKind::Phishing,
            &mut builder,
        );
        let db = builder.build();

        assert_eq!(lookup(&db, "https://both-a.test/"), Some(ThreatKind::Malware));
        assert_eq!(lookup(&db, "https://both-b.test/"), Some(ThreatKind::Malware));
        // More specific subdomain match wins over parent domain's threat kind.
        assert_eq!(
            lookup(&db, "https://sub.parent-mal.test/login"),
            Some(ThreatKind::Phishing)
        );
        assert_eq!(
            lookup(&db, "https://deep.sub.parent-mal.test/"),
            Some(ThreatKind::Phishing)
        );
        // Sibling subdomain falls back to parent Malware rule.
        assert_eq!(
            lookup(&db, "https://other.parent-mal.test/"),
            Some(ThreatKind::Malware)
        );
        // Path prefix precedence: Malware wins over Phishing on the same host+path.
        assert_eq!(
            lookup(&db, "https://shared.test/drop/payload/exe"),
            Some(ThreatKind::Malware)
        );
        // Deduplication ensures overlapping entries aren't double-counted.
        assert_eq!(db.malware_hosts.len(), 3);
        assert_eq!(db.phishing_hosts.len(), 1);
        assert_eq!(db.path_hosts.len(), 2);
        assert_eq!(db.len(), 6);
    }

    #[test]
    fn compact_table_has_no_false_negatives_across_thousands_of_entries() {
        let mut builder = ThreatDbBuilder::default();
        let mut phishing_list = String::new();
        let mut malware_list = String::new();
        for i in 0..2000 {
            use std::fmt::Write as _;
            let _ = writeln!(phishing_list, "||Phish-{i}.bad-example.test^");
            let _ = writeln!(malware_list, "||mal-{i}.evil-example.test^");
        }
        for i in 0..500 {
            use std::fmt::Write as _;
            let _ = writeln!(phishing_list, "||cdn-host-{i}.test/fake/login/{i}");
        }
        parse_list_into(&phishing_list, ThreatKind::Phishing, &mut builder);
        parse_list_into(&malware_list, ThreatKind::Malware, &mut builder);
        let db = builder.build();

        assert_eq!(db.len(), 4500);
        for i in 0..2000 {
            let p_url = format!("https://phish-{i}.bad-example.test/auth");
            let p_sub = format!("https://a.b.phish-{i}.bad-example.test/");
            assert_eq!(lookup(&db, &p_url), Some(ThreatKind::Phishing));
            assert_eq!(lookup(&db, &p_sub), Some(ThreatKind::Phishing));

            let m_url = format!("http://mal-{i}.evil-example.test/bin");
            let m_sub = format!("https://dl.mal-{i}.evil-example.test/x");
            assert_eq!(lookup(&db, &m_url), Some(ThreatKind::Malware));
            assert_eq!(lookup(&db, &m_sub), Some(ThreatKind::Malware));
        }
        for i in 0..500 {
            let hit = format!("https://cdn-host-{i}.test/fake/login/{i}/submit");
            let miss = format!("https://cdn-host-{i}.test/clean");
            assert_eq!(lookup(&db, &hit), Some(ThreatKind::Phishing));
            assert_eq!(lookup(&db, &miss), None);
        }
        for i in 0..500 {
            let clean = format!("https://safe-site-{i}.example.org/");
            assert_eq!(lookup(&db, &clean), None);
        }
    }
}

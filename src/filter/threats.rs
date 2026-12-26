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
//! flat `Vec<u128>` buffers (16 bytes/host, zero per-entry heap `String`s). Path-prefix rules
//! (~290k rules spanning only ~463 unique hosts) are compiled once into an indexed binary file
//! (`threats.bin` + `threats.bin.meta`) and kept on disk; RAM retains only the sorted unique
//! path-host bucket index (~15 KB), seeking the single matching host's slice on demand on the
//! <0.01% of navigations hitting one of those hosts.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};

const THREATS_BIN_FILE: &str = "threats.bin";
const THREATS_BIN_META_FILE: &str = "threats.bin.meta";
const THREATS_BIN_MAGIC: &[u8; 8] = b"IXOTDB01";
const THREATS_BIN_VERSION: &str = "ixo-threats-bin-v1";
const THREATS_BIN_HEADER_LEN: usize = 24;
const THREATS_BIN_BUCKET_LEN: usize = 28;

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

    #[inline]
    fn from_rank(rank: u8) -> Option<Self> {
        match rank {
            0 => Some(ThreatKind::Malware),
            1 => Some(ThreatKind::Phishing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PathHostBucket {
    host_hash: u128,
    /// Byte offset from the start of the blob section (when `inline_blobs` is used) or
    /// absolute byte offset inside `bin_path` (when backed by `threats.bin` on disk).
    blob_offset: u64,
    blob_len: u32,
}

#[derive(Default)]
struct ThreatDb {
    /// Sorted 128-bit hashes of lowercase malware hosts (takes precedence over phishing).
    malware_hosts: Vec<u128>,
    /// Sorted 128-bit hashes of lowercase phishing hosts (disjoint from `malware_hosts`).
    phishing_hosts: Vec<u128>,
    /// Sorted unique host hashes that have one or more path-prefix rules, with byte slice
    /// pointers into `threats.bin` (or `inline_blobs` for unit tests / read-only fallback).
    path_buckets: Vec<PathHostBucket>,
    /// Total deduplicated path rules represented by `path_buckets`.
    total_path_rules: usize,
    /// On-disk indexed binary path (`<data>/filters/threats.bin`) queried only when a host
    /// matches `path_buckets`.
    bin_path: Option<PathBuf>,
    /// Optional in-memory blob fallback used in unit tests and if `threats.bin` cannot be
    /// persisted to disk.
    inline_blobs: Option<Vec<u8>>,
}

impl ThreatDb {
    fn len(&self) -> usize {
        self.malware_hosts.len() + self.phishing_hosts.len() + self.total_path_rules
    }

    #[cfg(test)]
    fn estimated_ram_bytes(&self) -> usize {
        self.malware_hosts.len() * std::mem::size_of::<u128>()
            + self.phishing_hosts.len() * std::mem::size_of::<u128>()
            + self.path_buckets.len() * std::mem::size_of::<PathHostBucket>()
            + self.inline_blobs.as_ref().map_or(0, Vec::len)
    }
}

#[derive(Default)]
struct ThreatDbBuilder {
    malware_hosts: Vec<u128>,
    phishing_hosts: Vec<u128>,
    paths: Vec<(u128, u8, String)>,
}

struct BuiltThreatIndex {
    malware_hosts: Vec<u128>,
    phishing_hosts: Vec<u128>,
    /// Offsets in `path_buckets` are relative to the start of `path_blobs`.
    path_buckets: Vec<PathHostBucket>,
    total_path_rules: usize,
    path_blobs: Vec<u8>,
}

impl ThreatDbBuilder {
    fn build_index(mut self) -> BuiltThreatIndex {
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
        self.paths.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.1.cmp(&b.1))
        });
        self.paths
            .dedup_by(|later, earlier| later.0 == earlier.0 && later.2 == earlier.2);
        // Order by (host_hash, precedence_rank, path) so malware path rules match before phishing.
        self.paths.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });

        let total_blob_est: usize = self.paths.iter().map(|(_, _, p)| 3 + p.len()).sum();
        let mut path_buckets: Vec<PathHostBucket> = Vec::new();
        let mut path_blobs: Vec<u8> = Vec::with_capacity(total_blob_est);
        let mut total_path_rules = 0usize;

        let mut i = 0usize;
        while i < self.paths.len() {
            let host_hash = self.paths[i].0;
            let start_off = path_blobs.len() as u64;
            while i < self.paths.len() && self.paths[i].0 == host_hash {
                let (_, rank, ref prefix) = self.paths[i];
                let bytes = prefix.as_bytes();
                if let Ok(plen) = u16::try_from(bytes.len()) {
                    if path_blobs.len().saturating_add(3 + bytes.len()) <= u32::MAX as usize {
                        path_blobs.push(rank);
                        path_blobs.extend_from_slice(&plen.to_le_bytes());
                        path_blobs.extend_from_slice(bytes);
                        total_path_rules += 1;
                    }
                }
                i += 1;
            }
            let blob_len = (path_blobs.len() as u64).saturating_sub(start_off);
            if let Ok(len_u32) = u32::try_from(blob_len) {
                if len_u32 > 0 {
                    path_buckets.push(PathHostBucket {
                        host_hash,
                        blob_offset: start_off,
                        blob_len: len_u32,
                    });
                }
            }
        }

        path_buckets.shrink_to_fit();
        path_blobs.shrink_to_fit();

        BuiltThreatIndex {
            malware_hosts: self.malware_hosts,
            phishing_hosts: self.phishing_hosts,
            path_buckets,
            total_path_rules,
            path_blobs,
        }
    }

    #[cfg(test)]
    fn build(self) -> ThreatDb {
        let idx = self.build_index();
        ThreatDb {
            malware_hosts: idx.malware_hosts,
            phishing_hosts: idx.phishing_hosts,
            path_buckets: idx.path_buckets,
            total_path_rules: idx.total_path_rules,
            bin_path: None,
            inline_blobs: Some(idx.path_blobs),
        }
    }
}

fn compute_sources_fingerprint(filters_dir: &Path) -> String {
    let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
    ctx.update(THREATS_BIN_VERSION.as_bytes());
    ctx.update(&[0]);
    for &(fname, _) in SOURCES {
        ctx.update(fname.as_bytes());
        ctx.update(&[0]);
        let fpath = filters_dir.join(fname);
        if let Ok(meta) = std::fs::metadata(&fpath) {
            ctx.update(b"present");
            ctx.update(&meta.len().to_le_bytes());
            if let Ok(modified) = meta.modified() {
                if let Ok(dur) = modified.duration_since(std::time::UNIX_EPOCH) {
                    ctx.update(&dur.as_secs().to_le_bytes());
                    ctx.update(&dur.subsec_nanos().to_le_bytes());
                }
            }
        } else {
            ctx.update(b"missing");
        }
        ctx.update(&[0]);
    }
    let digest = ctx.finish();
    let mut hex = String::with_capacity(64);
    for byte in digest.as_ref() {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

fn write_threats_bin(bin_path: &Path, idx: &BuiltThreatIndex) -> std::io::Result<Vec<PathHostBucket>> {
    let mal_cnt = u32::try_from(idx.malware_hosts.len()).unwrap_or(u32::MAX);
    let phish_cnt = u32::try_from(idx.phishing_hosts.len()).unwrap_or(u32::MAX);
    let bucket_cnt = u32::try_from(idx.path_buckets.len()).unwrap_or(u32::MAX);
    let rule_cnt = u32::try_from(idx.total_path_rules).unwrap_or(u32::MAX);

    let blobs_base = (THREATS_BIN_HEADER_LEN
        + (mal_cnt as usize) * 16
        + (phish_cnt as usize) * 16
        + (bucket_cnt as usize) * THREATS_BIN_BUCKET_LEN) as u64;

    let mut disk_buckets = Vec::with_capacity(bucket_cnt as usize);
    let mut raw = Vec::with_capacity((blobs_base as usize).saturating_add(idx.path_blobs.len()));
    raw.extend_from_slice(THREATS_BIN_MAGIC);
    raw.extend_from_slice(&mal_cnt.to_le_bytes());
    raw.extend_from_slice(&phish_cnt.to_le_bytes());
    raw.extend_from_slice(&bucket_cnt.to_le_bytes());
    raw.extend_from_slice(&rule_cnt.to_le_bytes());

    for &h in idx.malware_hosts.iter().take(mal_cnt as usize) {
        raw.extend_from_slice(&h.to_le_bytes());
    }
    for &h in idx.phishing_hosts.iter().take(phish_cnt as usize) {
        raw.extend_from_slice(&h.to_le_bytes());
    }
    for b in idx.path_buckets.iter().take(bucket_cnt as usize) {
        let abs_off = blobs_base.saturating_add(b.blob_offset);
        raw.extend_from_slice(&b.host_hash.to_le_bytes());
        raw.extend_from_slice(&abs_off.to_le_bytes());
        raw.extend_from_slice(&b.blob_len.to_le_bytes());
        disk_buckets.push(PathHostBucket {
            host_hash: b.host_hash,
            blob_offset: abs_off,
            blob_len: b.blob_len,
        });
    }
    raw.extend_from_slice(&idx.path_blobs);
    crate::storage::atomic_write(bin_path, &raw)?;
    disk_buckets.shrink_to_fit();
    Ok(disk_buckets)
}

fn load_index_from_threats_bin(bin_path: &Path) -> Option<ThreatDb> {
    let mut file = std::fs::File::open(bin_path).ok()?;
    let file_len = file.metadata().ok()?.len();
    if file_len < THREATS_BIN_HEADER_LEN as u64 {
        return None;
    }
    let mut hdr = [0u8; THREATS_BIN_HEADER_LEN];
    file.read_exact(&mut hdr).ok()?;
    if &hdr[0..8] != THREATS_BIN_MAGIC {
        return None;
    }
    let mal_cnt = u32::from_le_bytes(hdr[8..12].try_into().ok()?) as usize;
    let phish_cnt = u32::from_le_bytes(hdr[12..16].try_into().ok()?) as usize;
    let bucket_cnt = u32::from_le_bytes(hdr[16..20].try_into().ok()?) as usize;
    let total_path_rules = u32::from_le_bytes(hdr[20..24].try_into().ok()?) as usize;

    let index_bytes = mal_cnt
        .checked_mul(16)?
        .checked_add(phish_cnt.checked_mul(16)?)?
        .checked_add(bucket_cnt.checked_mul(THREATS_BIN_BUCKET_LEN)?)?;
    let blobs_base = (THREATS_BIN_HEADER_LEN as u64).checked_add(index_bytes as u64)?;
    if blobs_base > file_len {
        return None;
    }

    let mut index_buf = vec![0u8; index_bytes];
    file.read_exact(&mut index_buf).ok()?;
    let mut pos = 0usize;

    let mut malware_hosts = Vec::with_capacity(mal_cnt);
    for _ in 0..mal_cnt {
        let h = u128::from_le_bytes(index_buf[pos..pos + 16].try_into().ok()?);
        malware_hosts.push(h);
        pos += 16;
    }

    let mut phishing_hosts = Vec::with_capacity(phish_cnt);
    for _ in 0..phish_cnt {
        let h = u128::from_le_bytes(index_buf[pos..pos + 16].try_into().ok()?);
        phishing_hosts.push(h);
        pos += 16;
    }

    let mut path_buckets = Vec::with_capacity(bucket_cnt);
    for _ in 0..bucket_cnt {
        let host_hash = u128::from_le_bytes(index_buf[pos..pos + 16].try_into().ok()?);
        let blob_offset = u64::from_le_bytes(index_buf[pos + 16..pos + 24].try_into().ok()?);
        let blob_len = u32::from_le_bytes(index_buf[pos + 24..pos + 28].try_into().ok()?);
        if blob_offset < blobs_base || blob_offset.checked_add(u64::from(blob_len))? > file_len {
            return None;
        }
        path_buckets.push(PathHostBucket {
            host_hash,
            blob_offset,
            blob_len,
        });
        pos += THREATS_BIN_BUCKET_LEN;
    }

    Some(ThreatDb {
        malware_hosts,
        phishing_hosts,
        path_buckets,
        total_path_rules,
        bin_path: Some(bin_path.to_path_buf()),
        inline_blobs: None,
    })
}

fn scan_path_blob(blob: &[u8], path: &str) -> Option<ThreatKind> {
    let mut pos = 0usize;
    while pos + 3 <= blob.len() {
        let rank = blob[pos];
        let plen = u16::from_le_bytes([blob[pos + 1], blob[pos + 2]]) as usize;
        pos += 3;
        if pos + plen > blob.len() {
            break;
        }
        if let Ok(prefix) = std::str::from_utf8(&blob[pos..pos + plen]) {
            if path.starts_with(prefix) {
                return ThreatKind::from_rank(rank);
            }
        }
        pos += plen;
    }
    None
}

fn lookup_path_bucket(db: &ThreatDb, bucket: PathHostBucket, path: &str) -> Option<ThreatKind> {
    let len = bucket.blob_len as usize;
    if len == 0 {
        return None;
    }
    if let Some(ref inline) = db.inline_blobs {
        let start = bucket.blob_offset as usize;
        let end = start.checked_add(len)?;
        return scan_path_blob(inline.get(start..end)?, path);
    }
    let bin_path = db.bin_path.as_ref()?;
    let mut file = std::fs::File::open(bin_path).ok()?;
    file.seek(SeekFrom::Start(bucket.blob_offset)).ok()?;
    let mut buf = vec![0u8; len];
    file.read_exact(&mut buf).ok()?;
    scan_path_blob(&buf, path)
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

fn load_or_build_from_dir(dir: &Path) -> (ThreatDb, bool) {
    let expected_fp = compute_sources_fingerprint(dir);
    let bin_path = dir.join(THREATS_BIN_FILE);
    let meta_path = dir.join(THREATS_BIN_META_FILE);

    if std::fs::read_to_string(&meta_path)
        .ok()
        .as_deref()
        .map(str::trim)
        == Some(expected_fp.as_str())
    {
        if let Some(db) = load_index_from_threats_bin(&bin_path) {
            return (db, true);
        }
    }

    let mut builder = ThreatDbBuilder::default();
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
    let idx = builder.build_index();

    let db = match write_threats_bin(&bin_path, &idx) {
        Ok(disk_buckets) => {
            let _ = crate::storage::atomic_write(&meta_path, expected_fp.as_bytes());
            ThreatDb {
                malware_hosts: idx.malware_hosts,
                phishing_hosts: idx.phishing_hosts,
                path_buckets: disk_buckets,
                total_path_rules: idx.total_path_rules,
                bin_path: Some(bin_path),
                inline_blobs: None,
            }
        }
        Err(_) => ThreatDb {
            malware_hosts: idx.malware_hosts,
            phishing_hosts: idx.phishing_hosts,
            path_buckets: idx.path_buckets,
            total_path_rules: idx.total_path_rules,
            bin_path: None,
            inline_blobs: Some(idx.path_blobs),
        },
    };
    trim_heap_after_load();
    (db, false)
}

fn load_from_disk() -> ThreatDb {
    let dir = crate::storage::data_dir().join("filters");
    let (db, _) = load_or_build_from_dir(&dir);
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
        if let Ok(idx) = db.path_buckets.binary_search_by_key(&hash, |b| b.host_hash) {
            if let Some(kind) = lookup_path_bucket(db, db.path_buckets[idx], &path) {
                return Some(kind);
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
        assert_eq!(db.path_buckets.len(), 1);
        assert_eq!(db.total_path_rules, 2);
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

    #[test]
    fn threats_bin_indexed_disk_roundtrip_and_tiny_ram_footprint() {
        let dir = std::env::temp_dir().join(format!("ixo-threats-bin-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut malware_txt = String::from("||evil-root.test^\n||shared-host.test/bad/bin\n");
        for i in 0..1500 {
            use std::fmt::Write as _;
            let _ = writeln!(malware_txt, "||bulk-host.test/drop/payload-{i:04}/very-long-malware-path-segment-for-ram-test");
        }
        std::fs::write(dir.join("threats-malware.txt"), &malware_txt).unwrap();
        std::fs::write(
            dir.join("threats-phishing.txt"),
            "||phish-root.test^\n||shared-host.test/bad/bin\n||shared-host.test/phish/login\n",
        )
        .unwrap();

        // 1. Cold build writes `threats.bin` + meta and discards raw path blobs from RAM
        let (db1, hit1) = load_or_build_from_dir(&dir);
        assert!(!hit1);
        assert!(db1.inline_blobs.is_none());
        assert!(db1.bin_path.as_ref().is_some_and(|p| p.exists()));
        assert_eq!(db1.path_buckets.len(), 2); // only `bulk-host.test` and `shared-host.test`!
        assert_eq!(db1.total_path_rules, 1502);
        // 1502 long path strings (~130 KB on disk) occupy only ~128 bytes of RAM in the index!
        assert!(db1.estimated_ram_bytes() < 2048);

        assert_eq!(lookup(&db1, "https://sub.evil-root.test/"), Some(ThreatKind::Malware));
        assert_eq!(lookup(&db1, "https://phish-root.test/auth"), Some(ThreatKind::Phishing));
        assert_eq!(
            lookup(&db1, "https://shared-host.test/bad/bin/exe"),
            Some(ThreatKind::Malware)
        );
        assert_eq!(
            lookup(&db1, "https://shared-host.test/phish/login/step2"),
            Some(ThreatKind::Phishing)
        );
        assert_eq!(
            lookup(&db1, "https://bulk-host.test/drop/payload-1499/very-long-malware-path-segment-for-ram-test/a"),
            Some(ThreatKind::Malware)
        );
        assert_eq!(lookup(&db1, "https://bulk-host.test/safe"), None);

        // 2. Warm reload hits `threats.bin` directly without reparsing text lists
        let (db2, hit2) = load_or_build_from_dir(&dir);
        assert!(hit2);
        assert!(db2.inline_blobs.is_none());
        assert_eq!(
            lookup(&db2, "https://shared-host.test/phish/login"),
            Some(ThreatKind::Phishing)
        );
        assert_eq!(
            lookup(&db2, "https://bulk-host.test/drop/payload-0042/very-long-malware-path-segment-for-ram-test"),
            Some(ThreatKind::Malware)
        );

        // 3. Corrupt `threats.bin` self-heals from text files
        std::fs::write(dir.join(THREATS_BIN_FILE), b"bad-magic").unwrap();
        let (db3, hit3) = load_or_build_from_dir(&dir);
        assert!(!hit3);
        assert_eq!(lookup(&db3, "https://evil-root.test/"), Some(ThreatKind::Malware));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

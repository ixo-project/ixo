use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use super::{data_dir, vault};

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
    fn vault_path() -> PathBuf {
        data_dir().join("passwords.vault.json")
    }

    fn legacy_file_path() -> PathBuf {
        data_dir().join("passwords.json")
    }

    pub fn load() -> Self {
        let vpath = Self::vault_path();
        if vpath.exists() {
            if let Ok(content) = fs::read_to_string(&vpath) {
                if let Ok(vault_file) = serde_json::from_str::<vault::EncryptedVaultFile>(&content) {
                    match vault::load_or_create_vault_key()
                        .and_then(|key| vault::decrypt_entries(&key, &vault_file))
                    {
                        Ok(entries) => {
                            let next_id = entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
                            return Self { entries, next_id };
                        }
                        Err(err) => {
                            eprintln!("[Vault] Failed to decrypt {}: {}", vpath.display(), err);
                        }
                    }
                }
            }
            return Self::default();
        }

        let legacy_path = Self::legacy_file_path();
        if let Ok(content) = fs::read_to_string(&legacy_path) {
            if let Ok(entries) = serde_json::from_str::<Vec<PasswordEntry>>(&content) {
                let count = entries.len();
                let next_id = entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
                let store = Self { entries, next_id };
                store.save();
                if vpath.exists() {
                    let zeros = vec![0u8; content.len().max(64)];
                    let _ = fs::write(&legacy_path, &zeros);
                    let _ = fs::remove_file(&legacy_path);
                    println!(
                        "[Vault] Migrated {} credentials from plaintext passwords.json to AES-256-GCM encrypted vault",
                        count
                    );
                }
                return store;
            }
        }
        Self::default()
    }

    pub fn save_to_path_if_allowed(&self, path: &std::path::Path, is_private: bool) {
        if is_private {
            return;
        }
        let tmp_path = path.with_extension("json.tmp");
        let key = match vault::load_or_create_vault_key() {
            Ok(k) => k,
            Err(err) => {
                eprintln!("[Vault] Failed to obtain vault key: {}", err);
                return;
            }
        };
        let encrypted = match vault::encrypt_entries(&key, &self.entries) {
            Ok(v) => v,
            Err(err) => {
                eprintln!("[Vault] {}", err);
                return;
            }
        };
        if let Ok(json) = serde_json::to_string_pretty(&encrypted) {
            if fs::write(&tmp_path, json).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
                }
                if fs::rename(&tmp_path, path).is_err() {
                    let _ = fs::remove_file(&tmp_path);
                }
            }
        }
    }

    pub fn save(&self) {
        self.save_to_path_if_allowed(&Self::vault_path(), super::is_private_mode());
    }

    pub(crate) fn upsert_mem(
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

    /// Returns saved credentials matching the target URL's origin (exact host first, then
    /// `www.`-equivalent host on the same scheme/port, plus scheme-less legacy entries).
    /// Never matches `https://` credentials onto insecure `http://` pages.
    pub fn matching_for_url(&self, url_or_origin: &str) -> Vec<&PasswordEntry> {
        let Some(target) = normalize_origin(url_or_origin) else {
            return Vec::new();
        };
        let Some((t_scheme, t_host_port)) = target.split_once("://") else {
            return Vec::new();
        };
        let t_bare = t_host_port.strip_prefix("www.").unwrap_or(t_host_port);

        let mut exact = Vec::new();
        let mut equiv = Vec::new();
        for e in &self.entries {
            let entry_raw = e.origin.trim();
            if let Some(norm) = normalize_origin(entry_raw) {
                let Some((e_scheme, e_host_port)) = norm.split_once("://") else {
                    continue;
                };
                if e_scheme == "https" && t_scheme != "https" {
                    continue;
                }
                if e_scheme != t_scheme {
                    continue;
                }
                if e_host_port == t_host_port {
                    exact.push(e);
                } else {
                    let e_bare = e_host_port.strip_prefix("www.").unwrap_or(e_host_port);
                    if e_bare == t_bare {
                        equiv.push(e);
                    }
                }
            } else if !entry_raw.contains("://") && !entry_raw.is_empty() {
                let e_hp = entry_raw
                    .split(['/', '?', '#'])
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if e_hp == t_host_port {
                    exact.push(e);
                } else {
                    let e_bare = e_hp.strip_prefix("www.").unwrap_or(&e_hp);
                    if e_bare == t_bare {
                        equiv.push(e);
                    }
                }
            }
        }
        exact.extend(equiv);
        exact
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

pub(crate) fn hash_legacy_primary_password(pass: &str) -> String {
    if pass.is_empty() {
        return String::new();
    }
    let salted = format!("ixo_vault_salt_v1:{}", pass);
    let digest = sha256_bytes(salted.as_bytes());
    let mut hex = String::from("ixo_v1:");
    for b in digest {
        hex.push_str(&format!("{:02x}", b));
    }
    hex
}

pub fn hash_primary_password(pass: &str) -> String {
    vault::hash_primary_password_argon2(pass)
}

pub fn verify_primary_password(pass: &str, stored: &str) -> bool {
    if stored.is_empty() {
        return true;
    }
    if stored.starts_with("$argon2") {
        return vault::verify_primary_password_argon2(pass, stored);
    }
    if stored.starts_with("ixo_v1:") {
        return hash_legacy_primary_password(pass) == stored;
    }
    false
}

pub fn generate_strong_password(len: usize) -> String {
    const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
    const DIGITS: &[u8] = b"23456789";
    const SYMBOLS: &[u8] = b"!@#$%^&*-_+=";
    const ALL: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_+=";

    let target_len = len.max(12);
    let mut rand_bytes = vec![0u8; target_len + 8];
    vault::fill_os_random(&mut rand_bytes);

    let mut chars = Vec::with_capacity(target_len);
    chars.push(UPPER[rand_bytes[0] as usize % UPPER.len()] as char);
    chars.push(LOWER[rand_bytes[1] as usize % LOWER.len()] as char);
    chars.push(DIGITS[rand_bytes[2] as usize % DIGITS.len()] as char);
    chars.push(SYMBOLS[rand_bytes[3] as usize % SYMBOLS.len()] as char);
    for i in 4..target_len {
        chars.push(ALL[rand_bytes[i] as usize % ALL.len()] as char);
    }
    for i in (1..chars.len()).rev() {
        let j = (rand_bytes[i % rand_bytes.len()] as usize
            + rand_bytes[(i + 3) % rand_bytes.len()] as usize)
            % (i + 1);
        chars.swap(i, j);
    }
    chars.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_for_url_matches_exact_www_legacy_and_blocks_https_on_http() {
        let mut store = PasswordStore::default();
        store.upsert_mem(
            "https://surel2.widyatama.ac.id".to_string(),
            "muh.caesar".to_string(),
            "secret1".to_string(),
            "2026-12-31".to_string(),
        );
        store.upsert_mem(
            "https://accounts.google.com".to_string(),
            "ryhndastra@gmail.com".to_string(),
            "secret2".to_string(),
            "2026-12-31".to_string(),
        );
        store.upsert_mem(
            "https://accounts.google.com".to_string(),
            "reyhandastraa@gmail.com".to_string(),
            "secret3".to_string(),
            "2026-12-31".to_string(),
        );
        store.upsert_mem(
            "https://example.com".to_string(),
            "alice".to_string(),
            "secret4".to_string(),
            "2026-12-31".to_string(),
        );
        store.entries.push(PasswordEntry {
            id: 99,
            origin: "legacy.example.org".to_string(),
            username: "bob".to_string(),
            password: "secret5".to_string(),
            updated_at: "2026-12-31".to_string(),
        });

        let uni = store.matching_for_url(
            "https://surel2.widyatama.ac.id/unyu/module.php/core/loginuserpass?AuthState=_84f404",
        );
        assert_eq!(uni.len(), 1);
        assert_eq!(uni[0].username, "muh.caesar");

        let goog = store.matching_for_url(
            "https://accounts.google.com/v3/signin/identifier?continue=https%3A%2F%2Fmail.google.com",
        );
        assert_eq!(goog.len(), 2);

        let www = store.matching_for_url("https://www.example.com/login");
        assert_eq!(www.len(), 1);
        assert_eq!(www[0].username, "alice");

        let legacy = store.matching_for_url("https://legacy.example.org/signin");
        assert_eq!(legacy.len(), 1);
        assert_eq!(legacy[0].username, "bob");

        // Security invariant: HTTPS credentials must never be offered on plain HTTP pages.
        assert!(store
            .matching_for_url("http://surel2.widyatama.ac.id/login")
            .is_empty());
        assert!(store
            .matching_for_url("http://accounts.google.com/")
            .is_empty());
    }
}

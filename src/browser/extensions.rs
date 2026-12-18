//! Ixo Userscripts & Micro-Extensions Engine (`ixo://extensions`).
//!
//! Supports `.user.js` Userscripts (`==UserScript==` header + lightweight `GM_*` shim)
//! and unpacked Manifest V3 extensions (`content_scripts` JS/CSS + URL match patterns)
//! with < 1 MB overhead and zero background renderer processes.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::storage::data_dir;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExtensionKind {
    Userscript,
    UnpackedMv3,
    Chrome,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentRule {
    pub matches: Vec<String>,
    #[serde(default)]
    pub excludes: Vec<String>,
    #[serde(default)]
    pub js_files: Vec<String>,
    #[serde(default)]
    pub css_files: Vec<String>,
    #[serde(default = "default_run_at")]
    pub run_at: String,
}

fn default_run_at() -> String {
    "document_end".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionRecord {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub kind: ExtensionKind,
    pub enabled: bool,
    pub dir_path: String,
    #[serde(default)]
    pub rules: Vec<ContentRule>,
}

impl ExtensionRecord {
    pub fn matched_summary(&self) -> String {
        let mut patterns: Vec<&str> = Vec::new();
        for r in &self.rules {
            for m in &r.matches {
                if !patterns.contains(&m.as_str()) {
                    patterns.push(m.as_str());
                }
            }
        }
        if patterns.is_empty() {
            "All sites".to_string()
        } else if patterns.len() <= 2 {
            patterns.join(", ")
        } else {
            format!("{}, {} (+{})", patterns[0], patterns[1], patterns.len() - 2)
        }
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ExtensionStore {
    pub items: Vec<ExtensionRecord>,
}

fn extensions_root() -> PathBuf {
    let dir = data_dir().join("extensions");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn store_path() -> PathBuf {
    data_dir().join("extensions.json")
}

fn cached_store() -> &'static Mutex<ExtensionStore> {
    static CACHE: OnceLock<Mutex<ExtensionStore>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(ExtensionStore::load_from_disk()))
}

impl ExtensionStore {
    fn load_from_disk() -> Self {
        let path = store_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(store) = serde_json::from_str::<ExtensionStore>(&raw) {
                return store;
            }
        }
        Self::default()
    }

    fn save_to_disk(&self) {
        let path = store_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = crate::storage::atomic_write(&path, json.as_bytes());
        }
    }

    pub fn snapshot() -> Vec<ExtensionRecord> {
        cached_store()
            .lock()
            .map(|s| s.items.clone())
            .unwrap_or_default()
    }

    pub fn toggle(id: &str, enabled: bool) {
        if let Ok(mut s) = cached_store().lock() {
            if let Some(item) = s.items.iter_mut().find(|e| e.id == id) {
                item.enabled = enabled;
                s.save_to_disk();
            }
        }
    }

    pub fn remove(id: &str) {
        if let Ok(mut s) = cached_store().lock() {
            if let Some(pos) = s.items.iter().position(|e| e.id == id) {
                let removed = s.items.remove(pos);
                let _ = fs::remove_dir_all(&removed.dir_path);
                s.save_to_disk();
            }
        }
    }

    pub fn install_userscript(path: &Path) -> Result<ExtensionRecord, String> {
        let content =
            fs::read_to_string(path).map_err(|e| format!("Failed to read userscript: {e}"))?;
        let fallback_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Userscript")
            .to_string();
        let meta = parse_userscript_meta(&content, &fallback_name);
        let id = make_extension_id(&meta.name);
        let dest_dir = extensions_root().join(&id);
        fs::create_dir_all(&dest_dir).map_err(|e| format!("Failed to create folder: {e}"))?;
        let script_file = dest_dir.join("script.user.js");
        fs::write(&script_file, &content).map_err(|e| format!("Failed to copy script: {e}"))?;

        let record = ExtensionRecord {
            id: id.clone(),
            name: meta.name,
            version: meta.version,
            description: meta.description,
            kind: ExtensionKind::Userscript,
            enabled: true,
            dir_path: dest_dir.to_string_lossy().to_string(),
            rules: vec![ContentRule {
                matches: if meta.matches.is_empty() {
                    vec!["*://*/*".to_string()]
                } else {
                    meta.matches
                },
                excludes: meta.excludes,
                js_files: vec!["script.user.js".to_string()],
                css_files: Vec::new(),
                run_at: meta.run_at,
            }],
        };

        if let Ok(mut s) = cached_store().lock() {
            s.items.retain(|e| e.id != id);
            s.items.insert(0, record.clone());
            s.save_to_disk();
        }
        Ok(record)
    }

    pub fn install_chrome_unpacked(dir: &Path) -> Result<ExtensionRecord, String> {
        let raw = fs::read_to_string(dir.join("manifest.json"))
            .map_err(|_| "Selected folder does not contain a readable manifest.json".to_string())?;
        let manifest = read_chrome_manifest(&raw, dir)?;
        let id = make_extension_id(&manifest.0);
        let dest_dir = extensions_root().join(&id);
        if dest_dir.exists() {
            let _ = fs::remove_dir_all(&dest_dir);
        }
        copy_dir_recursive(dir, &dest_dir)
            .map_err(|e| format!("Failed to copy extension: {e}"))?;
        Ok(Self::register_chrome(id, dest_dir, manifest))
    }

    pub fn install_chrome_store(input: &str) -> Result<ExtensionRecord, String> {
        let store_id = parse_store_extension_id(input)
            .ok_or_else(|| "Not a Chrome Web Store link or extension ID".to_string())?;
        let url = format!(
            "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=158.0.0.0&acceptformat=crx2,crx3&x=id%3D{store_id}%26installsource%3Dondemand%26uc"
        );
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_secs(8))
            .timeout_read(std::time::Duration::from_secs(60))
            .redirects(8)
            .resolver(|addr: &str| {
                let mut addrs: Vec<std::net::SocketAddr> =
                    std::net::ToSocketAddrs::to_socket_addrs(addr)?.collect();
                addrs.sort_by_key(|a| a.is_ipv6());
                Ok(addrs)
            })
            .build();
        let resp = agent
            .get(&url)
            .call()
            .map_err(|e| format!("Download failed: {e}"))?;
        let mut crx = Vec::new();
        std::io::Read::read_to_end(
            &mut std::io::Read::take(resp.into_reader(), MAX_CRX_BYTES + 1),
            &mut crx,
        )
        .map_err(|e| format!("Download failed: {e}"))?;
        if crx.len() as u64 > MAX_CRX_BYTES {
            return Err("Extension package is too large".to_string());
        }
        let zip = crx_zip_payload(&crx)?;
        let dest_dir = extensions_root().join(&store_id);
        if dest_dir.exists() {
            let _ = fs::remove_dir_all(&dest_dir);
        }
        if let Err(e) = unzip_into(zip, &dest_dir) {
            let _ = fs::remove_dir_all(&dest_dir);
            return Err(e);
        }
        let raw = fs::read_to_string(dest_dir.join("manifest.json"))
            .map_err(|_| "Package has no manifest.json".to_string())?;
        let manifest = read_chrome_manifest(&raw, &dest_dir)?;
        Ok(Self::register_chrome(store_id, dest_dir, manifest))
    }

    fn register_chrome(
        id: String,
        dest_dir: PathBuf,
        (name, version, description): (String, String, String),
    ) -> ExtensionRecord {
        let record = ExtensionRecord {
            id: id.clone(),
            name,
            version,
            description,
            kind: ExtensionKind::Chrome,
            enabled: true,
            dir_path: dest_dir.to_string_lossy().to_string(),
            rules: Vec::new(),
        };
        if let Ok(mut s) = cached_store().lock() {
            s.items.retain(|e| e.id != id);
            s.items.insert(0, record.clone());
            s.save_to_disk();
        }
        record
    }

    pub fn install_userscript_source(
        fallback_name: &str,
        content: &str,
    ) -> Result<ExtensionRecord, String> {
        let meta = parse_userscript_meta(content, fallback_name);
        let id = make_extension_id(&meta.name);
        let dest_dir = extensions_root().join(&id);
        fs::create_dir_all(&dest_dir).map_err(|e| format!("Failed to create folder: {e}"))?;
        let script_file = dest_dir.join("script.user.js");
        fs::write(&script_file, content).map_err(|e| format!("Failed to write script: {e}"))?;

        let record = ExtensionRecord {
            id: id.clone(),
            name: meta.name,
            version: meta.version,
            description: meta.description,
            kind: ExtensionKind::Userscript,
            enabled: true,
            dir_path: dest_dir.to_string_lossy().to_string(),
            rules: vec![ContentRule {
                matches: if meta.matches.is_empty() {
                    vec!["*://*/*".to_string()]
                } else {
                    meta.matches
                },
                excludes: meta.excludes,
                js_files: vec!["script.user.js".to_string()],
                css_files: Vec::new(),
                run_at: meta.run_at,
            }],
        };

        if let Ok(mut s) = cached_store().lock() {
            s.items.retain(|e| e.id != id);
            s.items.insert(0, record.clone());
            s.save_to_disk();
        }
        Ok(record)
    }

    pub fn install_userscript_url(url: &str) -> Result<ExtensionRecord, String> {
        let trimmed = url.trim();
        if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
            return Err("Enter a valid http:// or https:// .user.js URL".to_string());
        }
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_secs(5))
            .timeout_read(std::time::Duration::from_secs(12))
            .redirects(8)
            .build();
        let resp = agent
            .get(trimmed)
            .call()
            .map_err(|e| format!("Download failed: {e}"))?;
        let body = resp
            .into_string()
            .map_err(|e| format!("Failed to read script body: {e}"))?;
        if body.trim().is_empty() {
            return Err("Downloaded script is empty".to_string());
        }
        let fallback = trimmed
            .split('?')
            .next()
            .unwrap_or(trimmed)
            .rsplit('/')
            .next()
            .unwrap_or("Userscript")
            .trim_end_matches(".user.js")
            .trim_end_matches(".js");
        Self::install_userscript_source(fallback, &body)
    }

    pub fn install_curated(curated_id: &str) -> Result<ExtensionRecord, String> {
        let item = CURATED_EXTENSIONS
            .iter()
            .find(|c| c.id == curated_id)
            .ok_or_else(|| "Unknown gallery extension".to_string())?;
        Self::install_userscript_source(item.name, item.source)
    }

    pub fn is_installed(id: &str) -> bool {
        cached_store()
            .lock()
            .map(|s| s.items.iter().any(|e| e.id == id))
            .unwrap_or(false)
    }
}

pub struct CuratedExtension {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub source: &'static str,
}

pub const CURATED_EXTENSIONS: &[CuratedExtension] = &[
    CuratedExtension {
        id: "video-speed-controller",
        name: "Video Speed Controller",
        category: "Media",
        description: "Control HTML5 video speed (0.25x–4.0x) on any site using S (slower), D (faster), and R (reset).",
        source: r#"// ==UserScript==
// @name        Video Speed Controller
// @version     1.0.0
// @description Control HTML5 video speed with S / D / R keys on any website.
// @match       *://*/*
// @run-at      document-end
// ==/UserScript==
(function(){
  if (window.__ixoVsc) return;
  window.__ixoVsc = true;
  let toast = null, timer = null;
  function showRate(r) {
    if (!toast) {
      toast = document.createElement('div');
      toast.style.cssText = 'position:fixed;top:18px;right:18px;z-index:2147483647;background:rgba(14,17,23,0.88);color:#fff;font:600 13px/1 system-ui,sans-serif;padding:7px 11px;border-radius:8px;border:1px solid rgba(255,255,255,0.16);pointer-events:none;transition:opacity .15s;';
      document.documentElement.appendChild(toast);
    }
    toast.textContent = r.toFixed(2) + 'x';
    toast.style.opacity = '1';
    clearTimeout(timer);
    timer = setTimeout(function(){ if (toast) toast.style.opacity = '0'; }, 900);
  }
  document.addEventListener('keydown', function(e) {
    const tag = (e.target && e.target.tagName) ? e.target.tagName.toLowerCase() : '';
    if (tag === 'input' || tag === 'textarea' || (e.target && e.target.isContentEditable)) return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const vids = document.querySelectorAll('video');
    if (!vids.length) return;
    const k = e.key.toLowerCase();
    if (k !== 's' && k !== 'd' && k !== 'r') return;
    let next = 1.0;
    vids.forEach(function(v) {
      if (k === 's') next = Math.max(0.25, +(v.playbackRate - 0.25).toFixed(2));
      else if (k === 'd') next = Math.min(4.0, +(v.playbackRate + 0.25).toFixed(2));
      else next = 1.0;
      v.playbackRate = next;
    });
    showRate(next);
  }, true);
})();"#,
    },
    CuratedExtension {
        id: "smart-dark-mode",
        name: "Smart Dark Mode",
        category: "Appearance",
        description: "Applies a gentle invert-and-hue-rotate dark filter on bright light-only websites while preserving photos and videos.",
        source: r#"// ==UserScript==
// @name        Smart Dark Mode
// @version     1.0.0
// @description Smart dark filter for light-only pages while keeping images and videos natural.
// @match       *://*/*
// @run-at      document-end
// ==/UserScript==
(function(){
  const bg = getComputedStyle(document.body || document.documentElement).backgroundColor;
  const m = bg && bg.match(/\d+/g);
  if (m && m.length >= 3) {
    const lum = (0.299 * +m[0] + 0.587 * +m[1] + 0.114 * +m[2]);
    if (lum < 130) return;
  }
  GM_addStyle('html{filter:invert(0.92) hue-rotate(180deg)!important;background:#111!important;}img,video,picture,canvas,iframe,svg{filter:invert(1) hue-rotate(180deg)!important;}');
})();"#,
    },
    CuratedExtension {
        id: "tracking-link-cleaner",
        name: "Tracking Link Cleaner",
        category: "Privacy",
        description: "Automatically strips tracking parameters (utm_*, fbclid, gclid, si, ref_src) from page URLs and clicked links.",
        source: r#"// ==UserScript==
// @name        Tracking Link Cleaner
// @version     1.0.0
// @description Strips tracking query parameters from URLs automatically.
// @match       *://*/*
// @run-at      document-start
// ==/UserScript==
(function(){
  const DROP = ['fbclid','gclid','dclid','msclkid','mc_cid','mc_eid','si','igshid','ref_src','ref_url'];
  function cleanUrl(raw) {
    try {
      const u = new URL(raw, location.href);
      let changed = false;
      for (const k of Array.from(u.searchParams.keys())) {
        if (k.startsWith('utm_') || DROP.includes(k)) { u.searchParams.delete(k); changed = true; }
      }
      return changed ? u.toString() : null;
    } catch (_) { return null; }
  }
  const cleaned = cleanUrl(location.href);
  if (cleaned) { try { history.replaceState(null, '', cleaned); } catch (_) {} }
})();"#,
    },
    CuratedExtension {
        id: "quick-scroll-top",
        name: "Quick Scroll-to-Top",
        category: "Navigation",
        description: "Shows a minimal floating Back-to-Top button on long pages after scrolling down.",
        source: r#"// ==UserScript==
// @name        Quick Scroll-to-Top
// @version     1.0.0
// @description Minimal floating back-to-top button on long pages.
// @match       *://*/*
// @run-at      document-end
// ==/UserScript==
(function(){
  if (window.__ixoScrollTop) return;
  window.__ixoScrollTop = true;
  const btn = document.createElement('button');
  btn.textContent = '↑';
  btn.title = 'Back to top';
  btn.style.cssText = 'position:fixed;right:20px;bottom:22px;z-index:2147483646;width:36px;height:36px;border-radius:999px;border:1px solid rgba(255,255,255,0.18);background:rgba(18,22,30,0.86);color:#fff;font:600 15px/1 system-ui,sans-serif;cursor:pointer;opacity:0;pointer-events:none;transition:opacity .18s,transform .18s;transform:translateY(8px);';
  btn.onclick = function(){ window.scrollTo({ top: 0, behavior: 'smooth' }); };
  document.documentElement.appendChild(btn);
  window.addEventListener('scroll', function(){
    const show = window.scrollY > 520;
    btn.style.opacity = show ? '1' : '0';
    btn.style.pointerEvents = show ? 'auto' : 'none';
    btn.style.transform = show ? 'translateY(0)' : 'translateY(8px)';
  }, { passive: true });
})();"#,
    },
];

#[derive(Debug, Clone)]
pub struct ParsedUserscriptMeta {
    pub name: String,
    pub version: String,
    pub description: String,
    pub matches: Vec<String>,
    pub excludes: Vec<String>,
    pub run_at: String,
}

pub fn parse_userscript_meta(source: &str, fallback_name: &str) -> ParsedUserscriptMeta {
    let mut name = fallback_name.to_string();
    let mut version = "1.0".to_string();
    let mut description = String::new();
    let mut matches = Vec::new();
    let mut excludes = Vec::new();
    let mut run_at = "document_end".to_string();

    let mut in_block = false;
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.contains("==UserScript==") {
            in_block = true;
            continue;
        }
        if trimmed.contains("==/UserScript==") {
            break;
        }
        if !in_block {
            continue;
        }
        let Some(rest) = trimmed.strip_prefix("//").map(|s| s.trim()) else {
            continue;
        };
        if !rest.starts_with('@') {
            continue;
        }
        let mut parts = rest.splitn(2, char::is_whitespace);
        let key = parts.next().unwrap_or("").trim();
        let val = parts.next().unwrap_or("").trim();
        if val.is_empty() {
            continue;
        }
        match key {
            "@name" => name = val.to_string(),
            "@version" => version = val.to_string(),
            "@description" => description = val.to_string(),
            "@match" | "@include" => matches.push(val.to_string()),
            "@exclude" | "@exclude-match" => excludes.push(val.to_string()),
            "@run-at" => {
                run_at = match val {
                    "document-start" => "document_start".to_string(),
                    "document-idle" => "document_idle".to_string(),
                    _ => "document_end".to_string(),
                };
            }
            _ => {}
        }
    }

    ParsedUserscriptMeta {
        name,
        version,
        description,
        matches,
        excludes,
        run_at,
    }
}

const MAX_CRX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_UNZIPPED_BYTES: u64 = 256 * 1024 * 1024;

pub fn chrome_load_paths() -> Vec<String> {
    ExtensionStore::snapshot()
        .into_iter()
        .filter(|e| e.enabled && e.kind == ExtensionKind::Chrome && !e.dir_path.contains(','))
        .filter(|e| Path::new(&e.dir_path).join("manifest.json").is_file())
        .map(|e| e.dir_path)
        .collect()
}

pub fn parse_store_extension_id(input: &str) -> Option<String> {
    input
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find(|t| t.len() == 32 && t.bytes().all(|b| (b'a'..=b'p').contains(&b)))
        .map(str::to_string)
}

fn read_chrome_manifest(raw_json: &str, dir: &Path) -> Result<(String, String, String), String> {
    let v: serde_json::Value =
        serde_json::from_str(raw_json.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("Invalid manifest.json: {e}"))?;
    if v.get("manifest_version").and_then(|x| x.as_u64()) != Some(3) {
        return Err("Only Manifest V3 extensions are supported".to_string());
    }
    let field = |key: &str| {
        let raw = v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string();
        localize_manifest_string(&raw, &v, dir).unwrap_or(raw)
    };
    let name = field("name");
    if name.trim().is_empty() {
        return Err("manifest.json missing 'name'".to_string());
    }
    let version = v
        .get("version")
        .and_then(|x| x.as_str())
        .unwrap_or("1.0")
        .to_string();
    Ok((name, version, field("description")))
}

fn localize_manifest_string(raw: &str, manifest: &serde_json::Value, dir: &Path) -> Option<String> {
    let key = raw.strip_prefix("__MSG_")?.strip_suffix("__")?.to_ascii_lowercase();
    let locale = manifest.get("default_locale").and_then(|x| x.as_str())?;
    let messages = fs::read_to_string(dir.join("_locales").join(locale).join("messages.json")).ok()?;
    let parsed: serde_json::Value =
        serde_json::from_str(messages.trim_start_matches('\u{feff}')).ok()?;
    parsed
        .as_object()?
        .iter()
        .find(|(k, _)| k.to_ascii_lowercase() == key)?
        .1
        .get("message")?
        .as_str()
        .map(str::to_string)
}

pub(crate) fn crx_zip_payload(crx: &[u8]) -> Result<&[u8], String> {
    let u32_at = |i: usize| crx.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if crx.get(..4) != Some(b"Cr24") {
        return Err("Not a CRX package".to_string());
    }
    let start = match u32_at(4) {
        Some(3) => u32_at(8).map(|h| 12 + h),
        Some(2) => u32_at(8).zip(u32_at(12)).map(|(k, s)| 16 + k + s),
        _ => None,
    }
    .ok_or_else(|| "Unsupported CRX version".to_string())?;
    crx.get(start..)
        .filter(|z| z.starts_with(b"PK\x03\x04"))
        .ok_or_else(|| "Corrupt CRX package".to_string())
}

pub(crate) fn unzip_into(zip: &[u8], dest: &Path) -> Result<(), String> {
    let corrupt = || "Corrupt extension archive".to_string();
    let u16_at = |i: usize| zip.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_at = |i: usize| zip.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let search_from = zip.len().saturating_sub(22 + 65535);
    let eocd = (search_from..zip.len().saturating_sub(21))
        .rev()
        .find(|&i| zip[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
        .ok_or_else(corrupt)?;
    let entries = u16_at(eocd + 10).ok_or_else(corrupt)?;
    let mut pos = u32_at(eocd + 16).ok_or_else(corrupt)?;
    let mut total: u64 = 0;
    for _ in 0..entries {
        if u32_at(pos) != Some(0x0201_4b50) {
            return Err(corrupt());
        }
        let method = u16_at(pos + 10).ok_or_else(corrupt)?;
        let comp_size = u32_at(pos + 20).ok_or_else(corrupt)?;
        let size = u32_at(pos + 24).ok_or_else(corrupt)?;
        let name_len = u16_at(pos + 28).ok_or_else(corrupt)?;
        let extra_len = u16_at(pos + 30).ok_or_else(corrupt)?;
        let comment_len = u16_at(pos + 32).ok_or_else(corrupt)?;
        let local = u32_at(pos + 42).ok_or_else(corrupt)?;
        let name = zip
            .get(pos + 46..pos + 46 + name_len)
            .and_then(|b| std::str::from_utf8(b).ok())
            .ok_or_else(corrupt)?;
        pos += 46 + name_len + extra_len + comment_len;
        if comp_size == 0xFFFF_FFFF || size == 0xFFFF_FFFF {
            return Err("ZIP64 archives are not supported".to_string());
        }
        let rel = safe_zip_path(name).ok_or_else(|| format!("Unsafe path in archive: {name}"))?;
        let out = dest.join(&rel);
        if name.ends_with('/') {
            fs::create_dir_all(&out).map_err(|e| format!("Failed to extract: {e}"))?;
            continue;
        }
        total += size as u64;
        if total > MAX_UNZIPPED_BYTES {
            return Err("Extension archive is too large".to_string());
        }
        if u32_at(local) != Some(0x0403_4b50) {
            return Err(corrupt());
        }
        let data_start = local + 30 + u16_at(local + 26).ok_or_else(corrupt)? + u16_at(local + 28).ok_or_else(corrupt)?;
        let data = zip.get(data_start..data_start + comp_size).ok_or_else(corrupt)?;
        let bytes = match method {
            0 => data.to_vec(),
            8 => {
                let mut buf = Vec::with_capacity(size);
                std::io::Read::read_to_end(
                    &mut std::io::Read::take(flate2::read::DeflateDecoder::new(data), size as u64),
                    &mut buf,
                )
                .map_err(|_| corrupt())?;
                buf
            }
            _ => return Err(format!("Unsupported compression in {name}")),
        };
        if bytes.len() != size {
            return Err(corrupt());
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to extract: {e}"))?;
        }
        fs::write(&out, bytes).map_err(|e| format!("Failed to extract: {e}"))?;
    }
    Ok(())
}

fn safe_zip_path(name: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in name.split(['/', '\\']) {
        match part {
            "" | "." => continue,
            ".." => return None,
            p if p.contains(':') => return None,
            p => out.push(p),
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Wildcard matcher supporting `<all_urls>`, `*://*/*`, `https://*.domain.com/*`, and `*` globs.
pub fn url_matches_pattern(url: &str, pattern: &str) -> bool {
    let p = pattern.trim();
    if p == "<all_urls>" || p == "*" || p == "*://*/*" {
        return url.starts_with("http://") || url.starts_with("https://");
    }
    wildcard_match(p, url)
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_idx, mut match_idx) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi].eq_ignore_ascii_case(&t[ti])) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Builds ready-to-execute JS payloads (including CSS injection & lightweight `GM_*` shims)
/// for all enabled extensions matching `url` and lifecycle `phase` (`"document_start"` or `"document_end"`).
pub fn build_injection_scripts_for_url(url: &str, phase: &str) -> Vec<String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Vec::new();
    }
    let items = ExtensionStore::snapshot();
    if items.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for ext in items.iter().filter(|e| e.enabled) {
        let base = Path::new(&ext.dir_path);
        for rule in &ext.rules {
            let phase_match = if phase == "document_start" {
                rule.run_at == "document_start"
            } else {
                rule.run_at != "document_start"
            };
            if !phase_match {
                continue;
            }
            let matched = rule.matches.iter().any(|pat| url_matches_pattern(url, pat));
            if !matched {
                continue;
            }
            let excluded = rule.excludes.iter().any(|pat| url_matches_pattern(url, pat));
            if excluded {
                continue;
            }
            for css_rel in &rule.css_files {
                let p = base.join(css_rel);
                if let Ok(css) = fs::read_to_string(&p) {
                    if let Ok(css_json) = serde_json::to_string(&css) {
                        out.push(format!(
                            "(function(){{try{{var s=document.createElement('style');s.setAttribute('data-ixo-ext',{id:?});s.textContent={css_json};(document.head||document.documentElement).appendChild(s);}}catch(_){{}}}})();",
                            id = ext.id
                        ));
                    }
                }
            }
            for js_rel in &rule.js_files {
                let p = base.join(js_rel);
                if let Ok(js) = fs::read_to_string(&p) {
                    let ext_id_json = serde_json::to_string(&ext.id).unwrap_or_else(|_| "\"ext\"".to_string());
                    let ext_name_json = serde_json::to_string(&ext.name).unwrap_or_else(|_| "\"Extension\"".to_string());
                    let ext_ver_json = serde_json::to_string(&ext.version).unwrap_or_else(|_| "\"1.0\"".to_string());
                    out.push(format!(
                        r#"(function(){{
                            const __ixoExtPrefix = '__ixo_gm_' + {ext_id_json} + '_';
                            const GM_info = {{ script: {{ name: {ext_name_json}, version: {ext_ver_json} }}, scriptHandler: 'Ixo' }};
                            const GM_addStyle = function(css){{ try {{ var s=document.createElement('style'); s.textContent=String(css||''); (document.head||document.documentElement).appendChild(s); return s; }} catch(_){{ return null; }} }};
                            const GM_getValue = function(k, def){{ try {{ var v=localStorage.getItem(__ixoExtPrefix+k); return v===null?def:JSON.parse(v); }} catch(_){{ return def; }} }};
                            const GM_setValue = function(k, v){{ try {{ localStorage.setItem(__ixoExtPrefix+k, JSON.stringify(v)); }} catch(_){{}} }};
                            const GM_deleteValue = function(k){{ try {{ localStorage.removeItem(__ixoExtPrefix+k); }} catch(_){{}} }};
                            const GM = {{ info: GM_info, addStyle: GM_addStyle, getValue: function(k,d){{ return Promise.resolve(GM_getValue(k,d)); }}, setValue: function(k,v){{ GM_setValue(k,v); return Promise.resolve(); }}, deleteValue: function(k){{ GM_deleteValue(k); return Promise.resolve(); }} }};
                            try {{
{js}
                            }} catch (e) {{
                                console.error('[ixo][ext:' + {ext_name_json} + ']', e);
                            }}
                        }})();"#,
                    ));
                }
            }
        }
    }
    out
}

fn make_extension_id(name: &str) -> String {
    let slug: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        format!("ext-{}", chrono::Utc::now().timestamp())
    } else {
        trimmed.chars().take(40).collect()
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_path)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_userscript_metadata() {
        let src = r#"
// ==UserScript==
// @name        Dark Clean Reader
// @version     2.1.0
// @description Clean dark tweaks for articles
// @match       https://*.example.com/*
// @exclude     https://admin.example.com/*
// @run-at      document-start
// ==/UserScript==
console.log('hi');
"#;
        let meta = parse_userscript_meta(src, "fallback");
        assert_eq!(meta.name, "Dark Clean Reader");
        assert_eq!(meta.version, "2.1.0");
        assert_eq!(meta.matches, vec!["https://*.example.com/*"]);
        assert_eq!(meta.excludes, vec!["https://admin.example.com/*"]);
        assert_eq!(meta.run_at, "document_start");
    }

    #[test]
    fn test_parse_store_extension_id() {
        let id = "ddkjiahejlhfcafbddmgiahcphecmpfh";
        assert_eq!(
            parse_store_extension_id(&format!("https://chromewebstore.google.com/detail/ublock-origin-lite/{id}?hl=en")),
            Some(id.to_string())
        );
        assert_eq!(parse_store_extension_id(id), Some(id.to_string()));
        assert_eq!(parse_store_extension_id("https://example.com/script.user.js"), None);
    }

    #[test]
    fn test_read_chrome_manifest_localized_name() {
        let dir = std::env::temp_dir().join(format!("ixo_manifest_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("_locales").join("en")).unwrap();
        fs::write(
            dir.join("_locales").join("en").join("messages.json"),
            r#"{"ExtName":{"message":"Real Name"}}"#,
        )
        .unwrap();
        let raw = r#"{"manifest_version":3,"name":"__MSG_extName__","default_locale":"en","version":"2.0"}"#;
        let (name, version, _) = read_chrome_manifest(raw, &dir).expect("manifest");
        assert_eq!(name, "Real Name");
        assert_eq!(version, "2.0");
        assert!(read_chrome_manifest(r#"{"manifest_version":2,"name":"Old"}"#, &dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_safe_zip_path() {
        assert_eq!(safe_zip_path("js/bg.js"), Some(PathBuf::from("js").join("bg.js")));
        assert_eq!(safe_zip_path("../evil.js"), None);
        assert_eq!(safe_zip_path("a/../../evil.js"), None);
        assert_eq!(safe_zip_path("C:/Windows/evil.js"), None);
        assert_eq!(safe_zip_path("/"), None);
    }

    #[test]
    fn test_crx_and_zip_roundtrip() {
        let content = b"{\"manifest_version\":3,\"name\":\"T\"}";
        let mut zip = Vec::new();
        zip.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        zip.extend_from_slice(&(content.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(content.len() as u32).to_le_bytes());
        zip.extend_from_slice(&13u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(b"manifest.json");
        zip.extend_from_slice(content);
        let cd = zip.len();
        zip.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02, 20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        zip.extend_from_slice(&(content.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(content.len() as u32).to_le_bytes());
        zip.extend_from_slice(&13u16.to_le_bytes());
        zip.extend_from_slice(&[0; 12]);
        zip.extend_from_slice(&0u32.to_le_bytes());
        zip.extend_from_slice(b"manifest.json");
        let cd_len = zip.len() - cd;
        zip.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0, 1, 0, 1, 0]);
        zip.extend_from_slice(&(cd_len as u32).to_le_bytes());
        zip.extend_from_slice(&(cd as u32).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());

        let mut crx = b"Cr24".to_vec();
        crx.extend_from_slice(&3u32.to_le_bytes());
        crx.extend_from_slice(&4u32.to_le_bytes());
        crx.extend_from_slice(&[9, 9, 9, 9]);
        crx.extend_from_slice(&zip);
        assert_eq!(crx_zip_payload(&crx).expect("crx3"), &zip[..]);
        assert!(crx_zip_payload(b"Cr24\x03\x00\x00\x00\xff\xff\x00\x00").is_err());

        let dir = std::env::temp_dir().join(format!("ixo_unzip_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        unzip_into(&zip, &dir).expect("unzip");
        assert_eq!(fs::read(dir.join("manifest.json")).unwrap(), content);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_url_match_patterns() {
        assert!(url_matches_pattern("https://docs.example.com/guide", "https://*.example.com/*"));
        assert!(!url_matches_pattern("https://other.org/guide", "https://*.example.com/*"));
        assert!(url_matches_pattern("https://any.site/page", "<all_urls>"));
        assert!(!url_matches_pattern("ixo://settings", "<all_urls>"));
    }
}

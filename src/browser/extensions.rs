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

    pub fn install_chrome_unpacked(picked: &Path) -> Result<ExtensionRecord, String> {
        let dir = find_manifest_dir(picked).ok_or_else(|| {
            "Selected folder does not contain a manifest.json (pick the folder that has it)"
                .to_string()
        })?;
        let dir = dir.as_path();
        let raw = fs::read_to_string(dir.join("manifest.json"))
            .map_err(|_| "Selected folder does not contain a readable manifest.json".to_string())?;
        let manifest = read_chrome_manifest(&raw, dir)?;
        let id = make_extension_id(&manifest.0);
        let dest_dir = extensions_root().join(&id);
        if dest_dir.exists() {
            let _ = fs::remove_dir_all(&dest_dir);
        }
        let mut budget = MAX_UNZIPPED_BYTES;
        if let Err(e) = copy_dir_limited(dir, &dest_dir, &mut budget, 0) {
            let _ = fs::remove_dir_all(&dest_dir);
            return Err(format!("Failed to copy extension: {e}"));
        }
        Ok(Self::register_chrome(id, dest_dir, manifest))
    }

    /// Installs one of the popular Web Store extensions listed in [`STORE_PICKS`], and refuses
    /// it if the package's name does not match the listing.
    pub fn install_store_pick(store_id: &str) -> Result<ExtensionRecord, String> {
        let pick = STORE_PICKS
            .iter()
            .find(|p| p.store_id == store_id)
            .ok_or_else(|| "Unknown extension".to_string())?;
        let rec = Self::install_chrome_store(store_id)?;
        if !rec
            .name
            .to_ascii_lowercase()
            .contains(&pick.name_check.to_ascii_lowercase())
        {
            Self::remove(&rec.id);
            let _ = fs::remove_dir_all(&rec.dir_path);
            return Err(format!(
                "The Web Store returned '{}' instead of {}, so Ixo did not install it",
                rec.name, pick.name
            ));
        }
        Ok(rec)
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
        // Check the package really is this extension, signed by its own key, before unpacking.
        let public_key = verify_crx3(&crx, &store_id)?;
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
        // Chromium gives an unpacked extension an ID from its folder path unless the manifest
        // carries its public key. Writing the store key keeps the real Web Store ID, which
        // extensions rely on for messaging and sign-in, and lets Ixo open its pages.
        if let Err(e) = write_manifest_key(&dest_dir, &raw, &public_key) {
            let _ = fs::remove_dir_all(&dest_dir);
            return Err(e);
        }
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

/// A popular Manifest V3 extension from the Chrome Web Store that the Extensions page lists
/// for one-click install. `name_check` must appear in the downloaded package's name.
pub struct StorePick {
    pub store_id: &'static str,
    pub name: &'static str,
    pub name_check: &'static str,
    pub category: &'static str,
    pub description: &'static str,
}

pub const STORE_PICKS: &[StorePick] = &[
    StorePick { store_id: "ddkjiahejlhfcafbddmgiahcphecmpfh", name: "uBlock Origin Lite", name_check: "ublock", category: "Privacy", description: "Content blocker that needs no broad permissions." },
    StorePick { store_id: "eimadpbcbfnmbkopoojfekhnkhdbieeh", name: "Dark Reader", name_check: "dark reader", category: "Appearance", description: "Dark mode for every website." },
    StorePick { store_id: "nngceckbapebfimnlniiiahkandclblb", name: "Bitwarden Password Manager", name_check: "bitwarden", category: "Passwords", description: "Open source password manager." },
    StorePick { store_id: "aeblfdkhhhdcdjpifhhbdiojplfjncoa", name: "1Password", name_check: "1password", category: "Passwords", description: "Password manager and autofill." },
    StorePick { store_id: "pkehgijcmpdhfbdbbnkijodmdjhbjlgp", name: "Privacy Badger", name_check: "privacy badger", category: "Privacy", description: "Learns to block invisible trackers." },
    StorePick { store_id: "bkdgflcldnnnapblkhphbgpggdiikppg", name: "DuckDuckGo Privacy Essentials", name_check: "duckduckgo", category: "Privacy", description: "Tracker blocking and private search." },
    StorePick { store_id: "mnjggcdmjocbbbhaepdhchncahnbgone", name: "SponsorBlock for YouTube", name_check: "sponsorblock", category: "Video", description: "Skips sponsor segments in YouTube videos." },
    StorePick { store_id: "gebbhagfogifgggkldgodflihgfeippi", name: "Return YouTube Dislike", name_check: "dislike", category: "Video", description: "Shows the dislike count on YouTube again." },
    StorePick { store_id: "nffaoalbilbmmfgbnbgppjihopabppdk", name: "Video Speed Controller", name_check: "speed", category: "Video", description: "Speed up or slow down any HTML5 video." },
    StorePick { store_id: "kbfnbcaeplbcioakkpcpgfkobkghlhen", name: "Grammarly", name_check: "grammarly", category: "Writing", description: "Grammar and spelling help as you type." },
    StorePick { store_id: "aapbdbdomjkkjkaonfhkkikfgjllcleb", name: "Google Translate", name_check: "translate", category: "Language", description: "Translate words and pages." },
    StorePick { store_id: "bhlhnicpbhignbdhedgjhgdocnmhomnp", name: "ColorZilla", name_check: "colorzilla", category: "Developer", description: "Eyedropper and color picker." },
    StorePick { store_id: "nkbihfbeogaeaoehlefnkodbefgpgknn", name: "MetaMask", name_check: "metamask", category: "Crypto", description: "Ethereum wallet." },
];

/// The Chrome Web Store page for a search, opened when the user searches beyond the list.
pub fn web_store_search_url(query: &str) -> String {
    let q = query.trim();
    if q.is_empty() {
        "https://chromewebstore.google.com/".to_string()
    } else {
        let enc = percent_encoding::utf8_percent_encode(q, percent_encoding::NON_ALPHANUMERIC);
        format!("https://chromewebstore.google.com/search/{enc}")
    }
}

/// The extension ID of a Chrome Web Store detail page, so Ixo can offer "Add to Ixo" there.
pub fn web_store_detail_id(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://chromewebstore.google.com/detail/")
        .or_else(|| url.strip_prefix("https://chrome.google.com/webstore/detail/"))?;
    let path = rest.split(['?', '#']).next().unwrap_or("");
    path.split('/')
        .find(|t| t.len() == 32 && t.bytes().all(|b| (b'a'..=b'p').contains(&b)))
        .map(str::to_string)
}

/// Chromium's extension ID for a public key: the first 16 bytes of its SHA-256, written with
/// the letters a to p.
fn extension_id_for_key(public_key_der: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, public_key_der);
    digest.as_ref()[..16]
        .iter()
        .flat_map(|b| [b >> 4, b & 0x0f])
        .map(|n| (b'a' + n) as char)
        .collect()
}

/// The page of an installed Chrome extension that Ixo can open in a tab (its toolbar popup,
/// or else its options page). Ixo has no extension toolbar, so this is how users reach them.
/// Only extensions with a fixed ID (a `key` in the manifest, which Web Store installs get)
/// have a known address.
pub fn chrome_extension_page(rec: &ExtensionRecord) -> Option<String> {
    if rec.kind != ExtensionKind::Chrome {
        return None;
    }
    let raw = fs::read_to_string(Path::new(&rec.dir_path).join("manifest.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    use base64::Engine as _;
    let key = base64::engine::general_purpose::STANDARD
        .decode(v.get("key")?.as_str()?.trim())
        .ok()?;
    let id = extension_id_for_key(&key);
    let page = v
        .pointer("/action/default_popup")
        .or_else(|| v.pointer("/options_ui/page"))
        .or_else(|| v.get("options_page"))
        .and_then(|x| x.as_str())?
        .trim()
        .trim_start_matches('/');
    if page.is_empty() || page.contains("..") || page.contains("://") {
        return None;
    }
    Some(format!("chrome-extension://{id}/{page}"))
}

fn write_manifest_key(dir: &Path, raw: &str, public_key_der: &[u8]) -> Result<(), String> {
    use base64::Engine as _;
    let mut v: serde_json::Value = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Invalid manifest.json: {e}"))?;
    let obj = v
        .as_object_mut()
        .ok_or_else(|| "Invalid manifest.json".to_string())?;
    obj.insert(
        "key".to_string(),
        serde_json::Value::String(base64::engine::general_purpose::STANDARD.encode(public_key_der)),
    );
    let out = serde_json::to_string_pretty(&v).map_err(|e| format!("Invalid manifest.json: {e}"))?;
    fs::write(dir.join("manifest.json"), out).map_err(|e| format!("Failed to write manifest: {e}"))
}

/// Reads one protobuf field (number, wire type, payload) for the small CRX3 header format.
fn pb_next<'a>(buf: &'a [u8], pos: &mut usize) -> Option<(u64, u8, &'a [u8])> {
    fn varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = *buf.get(*pos)?;
            *pos += 1;
            v |= u64::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    let key = varint(buf, pos)?;
    let wire = (key & 7) as u8;
    let empty: &'a [u8] = &[];
    match wire {
        0 => {
            varint(buf, pos)?;
            Some((key >> 3, 0, empty))
        }
        2 => {
            let len = usize::try_from(varint(buf, pos)?).ok()?;
            let start = *pos;
            let end = start.checked_add(len)?;
            let slice = buf.get(start..end)?;
            *pos = end;
            Some((key >> 3, 2, slice))
        }
        5 | 1 => {
            let n = if wire == 5 { 4 } else { 8 };
            let end = pos.checked_add(n)?;
            if end > buf.len() {
                return None;
            }
            *pos = end;
            Some((key >> 3, wire, empty))
        }
        _ => None,
    }
}

/// The RSAPublicKey inside a DER SubjectPublicKeyInfo (what `ring` verifies with).
fn spki_rsa_public_key(spki: &[u8]) -> Option<&[u8]> {
    fn tlv(buf: &[u8], pos: usize) -> Option<(u8, usize, usize)> {
        let tag = *buf.get(pos)?;
        let first = *buf.get(pos + 1)? as usize;
        let (len, hdr) = if first < 0x80 {
            (first, 2)
        } else {
            let n = first & 0x7f;
            if n == 0 || n > 4 {
                return None;
            }
            let mut len = 0usize;
            for i in 0..n {
                len = (len << 8) | *buf.get(pos + 2 + i)? as usize;
            }
            (len, 2 + n)
        };
        let start = pos + hdr;
        if start.checked_add(len)? > buf.len() {
            return None;
        }
        Some((tag, start, len))
    }
    let (t, body, blen) = tlv(spki, 0)?;
    if t != 0x30 || body + blen != spki.len() {
        return None;
    }
    let (t_alg, alg_start, alg_len) = tlv(spki, body)?;
    if t_alg != 0x30 {
        return None;
    }
    let (t_bits, bits_start, bits_len) = tlv(spki, alg_start + alg_len)?;
    if t_bits != 0x03 || bits_len < 2 || spki[bits_start] != 0 {
        return None;
    }
    Some(&spki[bits_start + 1..bits_start + bits_len])
}

/// Verifies a CRX3 package for `expected_id`: one of its RSA proofs must come from the key
/// whose ID is `expected_id` and must sign this exact package. Returns that public key.
pub(crate) fn verify_crx3(crx: &[u8], expected_id: &str) -> Result<Vec<u8>, String> {
    let bad = |m: &str| format!("Extension package failed verification: {m}");
    let u32_at = |i: usize| crx.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if crx.get(..4) != Some(b"Cr24") || u32_at(4) != Some(3) {
        return Err(bad("not a CRX3 package"));
    }
    let header_len = u32_at(8).ok_or_else(|| bad("truncated"))?;
    let header = crx.get(12..12 + header_len).ok_or_else(|| bad("truncated"))?;
    let archive = &crx[12 + header_len..];

    let mut rsa_proofs: Vec<(&[u8], &[u8])> = Vec::new();
    let mut signed_header_data: Option<&[u8]> = None;
    let mut pos = 0;
    while pos < header.len() {
        let (field, wire, payload) = pb_next(header, &mut pos).ok_or_else(|| bad("bad header"))?;
        match (field, wire) {
            (2, 2) => {
                let (mut key, mut sig) = (None, None);
                let mut p = 0;
                while p < payload.len() {
                    let (f, w, val) = pb_next(payload, &mut p).ok_or_else(|| bad("bad proof"))?;
                    match (f, w) {
                        (1, 2) => key = Some(val),
                        (2, 2) => sig = Some(val),
                        _ => {}
                    }
                }
                if let (Some(k), Some(s)) = (key, sig) {
                    rsa_proofs.push((k, s));
                }
            }
            (10000, 2) => signed_header_data = Some(payload),
            _ => {}
        }
    }
    let shd = signed_header_data.ok_or_else(|| bad("no signed header"))?;
    let mut crx_id: Option<&[u8]> = None;
    let mut p = 0;
    while p < shd.len() {
        let (f, w, val) = pb_next(shd, &mut p).ok_or_else(|| bad("bad signed header"))?;
        if (f, w) == (1, 2) {
            crx_id = Some(val);
        }
    }
    let expected_bytes: Vec<u8> = expected_id
        .as_bytes()
        .chunks(2)
        .map(|c| ((c[0] - b'a') << 4) | (c[1] - b'a'))
        .collect();
    if expected_id.len() != 32 || crx_id != Some(expected_bytes.as_slice()) {
        return Err(bad("package is for a different extension"));
    }
    let mut message = Vec::with_capacity(20 + shd.len() + archive.len());
    message.extend_from_slice(b"CRX3 SignedData\x00");
    message.extend_from_slice(&(shd.len() as u32).to_le_bytes());
    message.extend_from_slice(shd);
    message.extend_from_slice(archive);
    for (key, sig) in rsa_proofs {
        if extension_id_for_key(key) != expected_id {
            continue;
        }
        let rsa = spki_rsa_public_key(key).ok_or_else(|| bad("unreadable key"))?;
        let verifier =
            ring::signature::UnparsedPublicKey::new(&ring::signature::RSA_PKCS1_2048_8192_SHA256, rsa);
        if verifier.verify(&message, sig).is_ok() {
            return Ok(key.to_vec());
        }
        return Err(bad("signature does not match"));
    }
    Err(bad("not signed by the extension's own key"))
}

/// The folder that holds manifest.json: the picked folder, or its only subfolder with one
/// (a downloaded zip usually unpacks into a folder inside the folder).
fn find_manifest_dir(picked: &Path) -> Option<PathBuf> {
    if picked.join("manifest.json").is_file() {
        return Some(picked.to_path_buf());
    }
    let mut found = None;
    for entry in fs::read_dir(picked).ok()?.flatten().take(200) {
        let path = entry.path();
        if path.is_dir() && path.join("manifest.json").is_file() {
            if found.is_some() {
                return None;
            }
            found = Some(path);
        }
    }
    found
}

fn copy_dir_limited(src: &Path, dst: &Path, budget: &mut u64, depth: u32) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    if depth > 24 {
        return Err(Error::new(ErrorKind::Other, "folder is nested too deeply"));
    }
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_limited(&entry.path(), &dst_path, budget, depth + 1)?;
        } else if ty.is_file() {
            let len = entry.metadata()?.len();
            if len > *budget {
                return Err(Error::new(ErrorKind::Other, "folder is larger than 256 MB"));
            }
            *budget -= len;
            fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    // Throwaway RSA key used only to build test packages.
    const TEST_PK8_B64: &str = "MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSkAgEAAoIBAQDpTr07akbVLw26D0RAlpG/4uGyqha+0MVVA7oY+kIs3nsAQ3O5TO7clMVbFqONLM7IzrH6LKdMVXPufUT9oJBXw7gGvC6x/I+7pFiPe9yv2MHx60pqHa2OGLTclTrgL3hSnApi2QbgUPGF0XIAHzRCjnL5LLNV18094dheKO2dVOwx9LhAUCc/qY7PyeIiL8JxRf3VIgsypIMassdZTWBIZFk6Kiqs/7eSEjdicul9No8w1f1VXe1wD4V14FQUxWHM6SlEThW3iHRl9Za+HNSzBNlz1XZF3dAfPByKiopwI+oxBZwlNFPaXzoYzxhHLSjTe850o15jtiLcJzG3g82jAgMBAAECggEACcUH/DadaWHuCOOIxSJI+ihjBnCZlpCheBzkLGrrsyX3L/H4ekL0IafX19JL3lEzsN75lEijEiQ7QDpeADeQCSIjUPeNBluqx9MVo58uhO07ud3+ILwbahQzcU/icO7WnVxMEbWVfyEvQUjy+s7+Xjx0KLusICUdmBYepwVpuykgZIQFs4VjCAO/zWpoZgHRK+SOKfJngVq8ACltgLIoZiwWvN2lXyUp51g1dF6NVTdvNk+PXjqX6lPytR4F7iU4IteqafTJ7JVI3L2sQbSkGUF0HAa1EGQQUNi68cZa6fOxVdGgsMymasbTNw/te0fn5x6tphxCMmJrmDLohdf7QQKBgQD/nyQeTZfK6fd/J4Zd0SgB/+2J8OzLFrjmPNxRCNwFw3GtbxdzTNYrcaQUHJUbrjagC8bgDCVfW1Mdip2W1emK64l6fLSj2IaXESEZABvZHoZIFuNTdIvCJX30LhAbAiyJ2HeeU9RWi5uQJMfyePm1jDrllsKdjRX8n7RY3eWkAwKBgQDppySZHr3YDYvFG9JpsS9hYhqJ3AIexG31Vvj6JJG2xtKPGO3BCMyiADS5p1DJoedMa6oeZN4Okf8xf2tgCjutVSAiDPuu3+uvD4B5cmxGzpbhctKBLhApcLShlQrF97hSPlh2LOqGnJofYEkEXAxo4/IzQ6CbptaRBMYc2HON4QKBgQD5Q5Mx5ZImcZ5BpSY2p/VudcWJpKETrVWiVii08IG1MQ/SAqmIap3SAV/xqKmSM4Da8oD9C3sKEIDtJrVjV7cEG4iVI7P2rfcYqsBuo5eEUmq5M3B7egOqz2qSSLS10Zni1W5XuwEtX7fTiLpdbLB744GvTiL7BZAyJv3zRnZfRwKBgFMxr0dR+di+4gB56o61hyBOlRJ3Is4ftONBZ39xm+yPmJNZFfbAklQwbJWaLJrOqhO81iLiWWqos0vFic71ddA+2iUlqEvY8QsxItabVlBT6Mc3Yhqa8yg+OCK8dcyNarTl/At/7LWndv0rBHSn7cc/OpLkRoCFhCq4n23P6D0hAoGBANGi05DcTpb8ozqnVhVomOe6wsheBgp1CP3tj7aPcMeHZ9hEMRfbx4SNbugREg6XuSg9Xok9nZ/XN69TA9WWCfyCQPiUnnvfxw3FMzr+pn/w/KYvotPwMA5MizE9U0E9Cg2Ip02dY054g/CtXQTRFTr4mTg26T5tLTFWEGQ/HwGk";
    const TEST_SPKI_B64: &str = "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA6U69O2pG1S8Nug9EQJaRv+LhsqoWvtDFVQO6GPpCLN57AENzuUzu3JTFWxajjSzOyM6x+iynTFVz7n1E/aCQV8O4BrwusfyPu6RYj3vcr9jB8etKah2tjhi03JU64C94UpwKYtkG4FDxhdFyAB80Qo5y+SyzVdfNPeHYXijtnVTsMfS4QFAnP6mOz8niIi/CcUX91SILMqSDGrLHWU1gSGRZOioqrP+3khI3YnLpfTaPMNX9VV3tcA+FdeBUFMVhzOkpRE4Vt4h0ZfWWvhzUswTZc9V2Rd3QHzwcioqKcCPqMQWcJTRT2l86GM8YRy0o03vOdKNeY7Yi3Ccxt4PNowIDAQAB";

    fn pb_bytes(field: u64, data: &[u8]) -> Vec<u8> {
        fn varint(mut v: u64, out: &mut Vec<u8>) {
            loop {
                let b = (v & 0x7f) as u8;
                v >>= 7;
                if v == 0 {
                    out.push(b);
                    break;
                }
                out.push(b | 0x80);
            }
        }
        let mut out = Vec::new();
        varint((field << 3) | 2, &mut out);
        varint(data.len() as u64, &mut out);
        out.extend_from_slice(data);
        out
    }

    fn build_test_crx(archive: &[u8]) -> (Vec<u8>, String) {
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD;
        let pk8 = b64.decode(TEST_PK8_B64).unwrap();
        let spki = b64.decode(TEST_SPKI_B64).unwrap();
        let id = extension_id_for_key(&spki);
        let id_bytes: Vec<u8> = id
            .as_bytes()
            .chunks(2)
            .map(|c| ((c[0] - b'a') << 4) | (c[1] - b'a'))
            .collect();
        let shd = pb_bytes(1, &id_bytes);
        let mut msg = b"CRX3 SignedData\x00".to_vec();
        msg.extend_from_slice(&(shd.len() as u32).to_le_bytes());
        msg.extend_from_slice(&shd);
        msg.extend_from_slice(archive);
        let kp = ring::signature::RsaKeyPair::from_pkcs8(&pk8).unwrap();
        let mut sig = vec![0u8; kp.public().modulus_len()];
        kp.sign(
            &ring::signature::RSA_PKCS1_SHA256,
            &ring::rand::SystemRandom::new(),
            &msg,
            &mut sig,
        )
        .unwrap();
        let mut proof = pb_bytes(1, &spki);
        proof.extend(pb_bytes(2, &sig));
        let mut header = pb_bytes(2, &proof);
        header.extend(pb_bytes(10000, &shd));
        let mut crx = b"Cr24".to_vec();
        crx.extend_from_slice(&3u32.to_le_bytes());
        crx.extend_from_slice(&(header.len() as u32).to_le_bytes());
        crx.extend_from_slice(&header);
        crx.extend_from_slice(archive);
        (crx, id)
    }

    #[test]
    fn crx3_verifies_and_returns_key() {
        let (crx, id) = build_test_crx(b"PK\x03\x04 test archive");
        let key = verify_crx3(&crx, &id).expect("valid package");
        assert_eq!(extension_id_for_key(&key), id);
        assert!(crx_zip_payload(&crx).is_ok());
    }

    #[test]
    fn crx3_rejects_tampered_or_wrong_id() {
        let (mut crx, id) = build_test_crx(b"PK\x03\x04 test archive");
        assert!(verify_crx3(&crx, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").is_err());
        let last = crx.len() - 1;
        crx[last] ^= 1;
        assert!(verify_crx3(&crx, &id).is_err());
        assert!(verify_crx3(b"Cr24", &id).is_err());
    }

    #[test]
    fn web_store_detail_urls() {
        assert_eq!(
            web_store_detail_id("https://chromewebstore.google.com/detail/dark-reader/eimadpbcbfnmbkopoojfekhnkhdbieeh?hl=en"),
            Some("eimadpbcbfnmbkopoojfekhnkhdbieeh".to_string())
        );
        assert_eq!(
            web_store_detail_id("https://chrome.google.com/webstore/detail/eimadpbcbfnmbkopoojfekhnkhdbieeh"),
            Some("eimadpbcbfnmbkopoojfekhnkhdbieeh".to_string())
        );
        assert_eq!(web_store_detail_id("https://chromewebstore.google.com/search/dark"), None);
        assert_eq!(web_store_detail_id("https://evil.example/detail/eimadpbcbfnmbkopoojfekhnkhdbieeh"), None);
        assert!(web_store_search_url("dark mode").ends_with("/search/dark%20mode"));
        for p in STORE_PICKS {
            assert!(parse_store_extension_id(p.store_id).as_deref() == Some(p.store_id));
        }
    }

    #[test]
    fn extension_page_uses_key_id() {
        use base64::Engine as _;
        let dir = std::env::temp_dir().join(format!("ixo-ext-page-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("inner")).unwrap();
        let spki = base64::engine::general_purpose::STANDARD.decode(TEST_SPKI_B64).unwrap();
        let id = extension_id_for_key(&spki);
        let manifest = format!(
            r#"{{"manifest_version":3,"name":"T","version":"1","key":"{TEST_SPKI_B64}","action":{{"default_popup":"popup.html"}}}}"#
        );
        fs::write(dir.join("inner").join("manifest.json"), &manifest).unwrap();
        assert_eq!(find_manifest_dir(&dir), Some(dir.join("inner")));
        let rec = ExtensionRecord {
            id: "x".into(),
            name: "T".into(),
            version: "1".into(),
            description: String::new(),
            kind: ExtensionKind::Chrome,
            enabled: true,
            dir_path: dir.join("inner").to_string_lossy().to_string(),
            rules: Vec::new(),
        };
        assert_eq!(chrome_extension_page(&rec), Some(format!("chrome-extension://{id}/popup.html")));
        let _ = fs::remove_dir_all(&dir);
    }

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

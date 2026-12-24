use crate::ipc::{CurlDoh, NoConsole};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use iced::widget::image;

static IN_FLIGHT: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
static FAILED_HOSTS: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
const NEGATIVE_CACHE_TTL: Duration = Duration::from_secs(600);
pub const MAX_FAVICON_HANDLES: usize = 128;

fn prune_failed_hosts_map(failed: &mut HashMap<String, Instant>, now: Instant) {
    failed.retain(|_, at| now.saturating_duration_since(*at) < NEGATIVE_CACHE_TTL);
    if failed.capacity() > 64 && failed.len().saturating_mul(4) < failed.capacity() {
        failed.shrink_to_fit();
    }
}

/// Removes expired (>10m) negative-cache entries so `FAILED_HOSTS` never grows unbounded.
pub fn prune_failed_hosts() {
    if let Some(m) = FAILED_HOSTS.get() {
        if let Ok(mut failed) = m.lock() {
            prune_failed_hosts_map(&mut failed, Instant::now());
        }
    }
}

pub fn extract_host(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return None;
    }
    let after_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let authority = after_scheme.split('/').next()?;
    let host_port = authority.rsplit('@').next()?;
    let host = host_port.split(':').next()?.trim().to_ascii_lowercase();
    if host.is_empty() || host == "localhost" {
        None
    } else {
        Some(host)
    }
}

fn cache_path_for_host_readonly(host: &str) -> PathBuf {
    let dir = crate::storage::data_dir().join("favicons");
    let safe: String = host
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if host == "github.com" || host.ends_with(".github.com") {
        return dir.join("github.com_dark.png");
    }
    if host == "duckduckgo.com" || host.ends_with(".duckduckgo.com") {
        return dir.join("duckduckgo.com_transparent.png");
    }
    dir.join(format!("{}.png", safe))
}

fn cache_path_for_host(host: &str) -> PathBuf {
    let path = cache_path_for_host_readonly(host);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    path
}

pub fn is_valid_raster_image(bytes: &[u8]) -> bool {
    if bytes.len() < 16 {
        return false;
    }
    // PNG
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return true;
    }
    // JPEG
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return true;
    }
    // GIF
    if bytes.starts_with(b"GIF8") {
        return true;
    }
    // WEBP
    if bytes.starts_with(b"RIFF") && bytes.len() >= 12 && &bytes[8..12] == b"WEBP" {
        return true;
    }
    false
}

pub fn cached_favicon_path(url: &str) -> Option<PathBuf> {
    let host = extract_host(url)?;
    let p = cache_path_for_host_readonly(&host);
    if p.exists() {
        if let Ok(bytes) = std::fs::read(&p) {
            if is_valid_raster_image(&bytes) {
                return Some(p);
            }
            let _ = std::fs::remove_file(&p);
        }
    }
    None
}

struct CachedFavicon {
    sig: u64,
    handle: image::Handle,
    last_used: AtomicU64,
}

#[derive(Default)]
pub struct FaviconCache {
    handles: HashMap<String, CachedFavicon>,
    access_clock: AtomicU64,
}

fn file_signature(path: &std::path::Path) -> Option<u64> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    Some(meta.len() ^ mtime.rotate_left(17))
}

fn decode_dib_ico_entry_to_png(entry: &[u8], fallback_w: u32, fallback_h: u32) -> Option<Vec<u8>> {
    if entry.len() < 40 {
        return None;
    }
    let header_size = u32::from_le_bytes(entry[0..4].try_into().ok()?) as usize;
    if header_size < 40 || header_size > entry.len() {
        return None;
    }
    let raw_w = i32::from_le_bytes(entry[4..8].try_into().ok()?);
    let raw_h = i32::from_le_bytes(entry[8..12].try_into().ok()?);
    let bpp = u16::from_le_bytes(entry[14..16].try_into().ok()?);
    let compression = u32::from_le_bytes(entry[16..20].try_into().ok()?);
    let colors_used = u32::from_le_bytes(entry[32..36].try_into().ok()?) as usize;
    if compression != 0 {
        return None;
    }
    let w = if raw_w > 0 { raw_w as u32 } else { fallback_w };
    let top_down = raw_h < 0;
    let abs_h = raw_h.unsigned_abs();
    let h = if abs_h >= 2 { abs_h / 2 } else { fallback_h };
    if w == 0 || h == 0 || w > 512 || h > 512 {
        return None;
    }

    let palette_entries = match bpp {
        1 | 4 | 8 => {
            if colors_used > 0 {
                colors_used.min(256)
            } else {
                1usize << bpp
            }
        }
        24 | 32 => colors_used.min(256),
        _ => return None,
    };
    let palette_bytes = palette_entries * 4;
    let xor_offset = header_size.checked_add(palette_bytes)?;
    let xor_stride = (((w as usize) * (bpp as usize) + 31) / 32) * 4;
    let xor_len = xor_stride.checked_mul(h as usize)?;
    let and_offset = xor_offset.checked_add(xor_len)?;
    if and_offset > entry.len() {
        return None;
    }
    let palette = &entry[header_size..xor_offset];
    let xor_data = &entry[xor_offset..and_offset];
    let and_stride = (((w as usize) + 31) / 32) * 4;
    let has_and_mask = and_offset
        .checked_add(and_stride.checked_mul(h as usize)?)
        .map_or(false, |end| end <= entry.len());
    let and_data = if has_and_mask { &entry[and_offset..] } else { &[] };

    let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
    let mut any_nonzero_alpha = false;
    for y in 0..(h as usize) {
        let src_row = if top_down { y } else { (h as usize) - 1 - y };
        let row_slice = &xor_data[src_row * xor_stride..(src_row + 1) * xor_stride];
        for x in 0..(w as usize) {
            let (r, g, b, mut a) = match bpp {
                32 => {
                    let i = x * 4;
                    let a_val = row_slice[i + 3];
                    if a_val != 0 {
                        any_nonzero_alpha = true;
                    }
                    (row_slice[i + 2], row_slice[i + 1], row_slice[i], a_val)
                }
                24 => {
                    let i = x * 3;
                    (row_slice[i + 2], row_slice[i + 1], row_slice[i], 255)
                }
                8 => {
                    let idx = (row_slice[x] as usize).min(palette_entries.saturating_sub(1)) * 4;
                    (palette[idx + 2], palette[idx + 1], palette[idx], 255)
                }
                4 => {
                    let byte = row_slice[x / 2];
                    let nib = if x % 2 == 0 { byte >> 4 } else { byte & 0x0f } as usize;
                    let idx = nib.min(palette_entries.saturating_sub(1)) * 4;
                    (palette[idx + 2], palette[idx + 1], palette[idx], 255)
                }
                1 => {
                    let bit = ((row_slice[x / 8] >> (7 - (x % 8))) & 1) as usize;
                    let idx = bit.min(palette_entries.saturating_sub(1)) * 4;
                    (palette[idx + 2], palette[idx + 1], palette[idx], 255)
                }
                _ => return None,
            };
            if bpp != 32 && has_and_mask {
                let mask_byte = and_data[src_row * and_stride + (x / 8)];
                if ((mask_byte >> (7 - (x % 8))) & 1) != 0 {
                    a = 0;
                }
            }
            let dst = (y * (w as usize) + x) * 4;
            rgba[dst] = r;
            rgba[dst + 1] = g;
            rgba[dst + 2] = b;
            rgba[dst + 3] = a;
        }
    }

    // Legacy 32-bit ICOs sometimes leave alpha=0 everywhere and rely on the AND mask.
    if bpp == 32 && !any_nonzero_alpha {
        for y in 0..(h as usize) {
            let src_row = if top_down { y } else { (h as usize) - 1 - y };
            for x in 0..(w as usize) {
                let transparent = has_and_mask
                    && ((and_data[src_row * and_stride + (x / 8)] >> (7 - (x % 8))) & 1) != 0;
                rgba[(y * (w as usize) + x) * 4 + 3] = if transparent { 0 } else { 255 };
            }
        }
    }

    let img = ::image::RgbaImage::from_raw(w, h, rgba)?;
    let mut out = Vec::new();
    ::image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut out), ::image::ImageOutputFormat::Png)
        .ok()?;
    Some(out)
}

fn decode_ico_to_png(bytes: &[u8]) -> Option<Vec<u8>> {
    if !bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) || bytes.len() < 22 {
        return None;
    }
    const PNG_SIG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    let mut entries: Vec<(u32, u32, u16, usize, usize)> = Vec::new();
    for i in 0..count.min(32) {
        let base = 6 + i * 16;
        if base + 16 > bytes.len() {
            break;
        }
        let w = if bytes[base] == 0 { 256 } else { bytes[base] as u32 };
        let h = if bytes[base + 1] == 0 { 256 } else { bytes[base + 1] as u32 };
        let bpp = u16::from_le_bytes([bytes[base + 6], bytes[base + 7]]);
        let size = u32::from_le_bytes(bytes[base + 8..base + 12].try_into().ok()?) as usize;
        let offset = u32::from_le_bytes(bytes[base + 12..base + 16].try_into().ok()?) as usize;
        if size > 0 && offset.checked_add(size).map_or(false, |end| end <= bytes.len()) {
            entries.push((w, h, bpp, offset, size));
        }
    }
    // Prefer icons closest to 32..=64px with highest bit depth.
    entries.sort_by_key(|&(w, _, bpp, _, _)| {
        let size_penalty = if w >= 32 { (w as i32 - 48).abs() } else { 100 + (32 - w as i32) };
        (size_penalty, std::cmp::Reverse(bpp))
    });
    for (w, h, _, offset, size) in entries {
        let slice = &bytes[offset..offset + size];
        if slice.starts_with(PNG_SIG) {
            return Some(slice.to_vec());
        }
        if let Some(png) = decode_dib_ico_entry_to_png(slice, w, h) {
            return Some(png);
        }
    }
    if let Some(pos) = bytes.windows(PNG_SIG.len()).position(|w| w == PNG_SIG) {
        return Some(bytes[pos..].to_vec());
    }
    None
}

fn reencode_webp_as_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let decoded = ::image::load_from_memory(bytes).ok()?;
    let mut out = Vec::new();
    decoded
        .write_to(&mut std::io::Cursor::new(&mut out), ::image::ImageOutputFormat::Png)
        .ok()?;
    Some(out)
}

fn decode_or_rasterize_favicon(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        return reencode_webp_as_png(bytes);
    }
    if bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) {
        return decode_ico_to_png(bytes);
    }
    if is_valid_raster_image(bytes) {
        return Some(bytes.to_vec());
    }
    // Support SVG favicons by rasterizing to 64x64 PNG via resvg
    let trimmed = std::str::from_utf8(bytes).ok()?.trim_start();
    if !(trimmed.starts_with("<svg") || trimmed.starts_with("<?xml")) {
        return None;
    }
    let opts = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(trimmed, &opts).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(64, 64)?;
    let sz = tree.size();
    let scale = (64.0 / sz.width().max(1.0)).min(64.0 / sz.height().max(1.0));
    let dx = (64.0 - sz.width() * scale) * 0.5;
    let dy = (64.0 - sz.height() * scale) * 0.5;
    let tf = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
    resvg::render(&tree, tf, &mut pixmap.as_mut());
    pixmap.encode_png().ok()
}

fn decode_data_image_url(data_url: &str) -> Option<Vec<u8>> {
    use base64::Engine as _;
    let rest = data_url.strip_prefix("data:image/")?;
    let (meta, payload) = rest.split_once(',')?;
    let raw = if meta.to_ascii_lowercase().contains(";base64") {
        let cleaned: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
        base64::engine::general_purpose::STANDARD
            .decode(cleaned.as_bytes())
            .ok()?
    } else {
        percent_encoding::percent_decode_str(payload)
            .collect::<Vec<u8>>()
    };
    decode_or_rasterize_favicon(&raw)
}

impl FaviconCache {
    fn next_tick(&self) -> u64 {
        self.access_clock.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
    }

    fn insert_handle(&mut self, host: String, sig: u64, handle: image::Handle) {
        let tick = self.next_tick();
        self.handles.insert(
            host,
            CachedFavicon {
                sig,
                handle,
                last_used: AtomicU64::new(tick),
            },
        );
        // Hard safety ceiling so handles can never grow unbounded even between explicit prunes.
        if self.handles.len() > MAX_FAVICON_HANDLES * 2 {
            let empty = HashSet::new();
            self.prune_handles_to(MAX_FAVICON_HANDLES * 2, &empty);
        }
    }

    pub fn len(&self) -> usize {
        self.handles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handles.is_empty()
    }

    /// Evicts least-recently-used handles above `MAX_FAVICON_HANDLES` (128), while strictly
    /// preserving any host present in `keep_hosts` (active tabs, bookmarks toolbar, shortcuts).
    pub fn prune_handles(&mut self, keep_hosts: &HashSet<String>) {
        self.prune_handles_to(MAX_FAVICON_HANDLES, keep_hosts);
        prune_failed_hosts();
    }

    fn prune_handles_to(&mut self, max_entries: usize, keep_hosts: &HashSet<String>) {
        if self.handles.len() <= max_entries {
            return;
        }
        let excess = self.handles.len() - max_entries;
        let mut evictable: Vec<(u64, String)> = self
            .handles
            .iter()
            .filter(|(host, _)| !keep_hosts.contains(host.as_str()))
            .map(|(host, entry)| (entry.last_used.load(Ordering::Relaxed), host.clone()))
            .collect();
        evictable.sort_by_key(|(used, _)| *used);
        for (_, host) in evictable.into_iter().take(excess) {
            self.handles.remove(&host);
        }
    }

    pub fn has_handle(&self, url: &str) -> bool {
        let Some(host) = extract_host(url) else {
            return false;
        };
        self.handles.contains_key(&host)
    }

    pub fn get_cached_handle(&self, url: &str) -> Option<image::Handle> {
        let host = extract_host(url)?;
        let entry = self.handles.get(&host)?;
        entry.last_used.store(self.next_tick(), Ordering::Relaxed);
        Some(entry.handle.clone())
    }

    pub fn get_or_fetch(&mut self, url: &str) -> Option<image::Handle> {
        let host = extract_host(url)?;
        if host == "duckduckgo.com" || host.ends_with(".duckduckgo.com") {
            if let Some(entry) = self.handles.get(&host) {
                entry.last_used.store(self.next_tick(), Ordering::Relaxed);
                return Some(entry.handle.clone());
            }
            let handle = crate::ui::icons::icon_handle(crate::ui::icons::ENGINE_DUCKDUCKGO, 24);
            self.insert_handle(host, 1, handle.clone());
            return Some(handle);
        }
        let path = cache_path_for_host_readonly(&host);
        if let Some(sig) = file_signature(&path) {
            if let Some(entry) = self.handles.get(&host) {
                if entry.sig == sig {
                    entry.last_used.store(self.next_tick(), Ordering::Relaxed);
                    return Some(entry.handle.clone());
                }
            }
            if let Ok(bytes) = std::fs::read(&path) {
                if is_valid_raster_image(&bytes) {
                    let handle = image::Handle::from_bytes(bytes);
                    self.insert_handle(host, sig, handle.clone());
                    return Some(handle);
                } else {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        self.request_download(&host, None);
        None
    }

    pub fn cache_from_url(&mut self, page_url: &str, icon_url: &str) {
        self.cache_from_url_with_force(page_url, icon_url, false);
    }

    pub fn cache_from_url_with_force(&mut self, page_url: &str, icon_url: &str, force: bool) {
        if let Some(host) = extract_host(page_url) {
            if host == "duckduckgo.com" || host.ends_with(".duckduckgo.com") {
                return;
            }
            if !force {
                // If we already hold a valid handle in memory for this host, keep it and skip curl.
                if let Some(entry) = self.handles.get(&host) {
                    entry.last_used.store(self.next_tick(), Ordering::Relaxed);
                    return;
                }
                // If a valid raster icon is already cached on disk for this host, load it instead
                // of clearing the cache and spawning curl on every navigation.
                let path = cache_path_for_host_readonly(&host);
                if let Some(sig) = file_signature(&path) {
                    if let Ok(bytes) = std::fs::read(&path) {
                        if is_valid_raster_image(&bytes) {
                            self.insert_handle(host, sig, image::Handle::from_bytes(bytes));
                            return;
                        } else {
                            let _ = std::fs::remove_file(&path);
                        }
                    }
                }
            }
            // Evict any previous fallback handle and clear negative cache so the real favicon wins.
            self.handles.remove(&host);
            if let Ok(mut failed) = FAILED_HOSTS.get_or_init(|| Mutex::new(HashMap::new())).lock() {
                failed.remove(&host);
                failed.remove(&format!("explicit:{}", host));
            }
            if icon_url.starts_with("data:image/") {
                if let Some(valid_bytes) = decode_data_image_url(icon_url) {
                    let dest = cache_path_for_host(&host);
                    let tmp = dest.with_extension("png.tmp");
                    if std::fs::write(&tmp, &valid_bytes).is_ok() {
                        let _ = std::fs::rename(&tmp, &dest);
                    }
                    let sig = file_signature(&dest).unwrap_or(1);
                    self.insert_handle(host, sig, image::Handle::from_bytes(valid_bytes));
                }
                return;
            }
            self.request_download(&host, Some(icon_url.to_string()));
        }
    }

    pub fn reload_if_cached(&mut self, url: &str) {
        let Some(host) = extract_host(url) else {
            return;
        };
        let path = cache_path_for_host_readonly(&host);
        let Some(sig) = file_signature(&path) else {
            return;
        };
        if let Some(entry) = self.handles.get(&host) {
            if entry.sig == sig {
                entry.last_used.store(self.next_tick(), Ordering::Relaxed);
                return;
            }
        }
        if let Ok(bytes) = std::fs::read(&path) {
            if is_valid_raster_image(&bytes) {
                self.insert_handle(host, sig, image::Handle::from_bytes(bytes));
            }
        }
    }

    fn request_download(&self, host: &str, explicit_url: Option<String>) {
        let is_explicit = explicit_url.is_some();
        let flight_key = if is_explicit {
            format!("explicit:{}", host)
        } else {
            host.to_string()
        };
        if !is_explicit {
            if let Ok(failed) = FAILED_HOSTS.get_or_init(|| Mutex::new(HashMap::new())).lock() {
                if let Some(&at) = failed.get(&flight_key) {
                    if at.elapsed() < NEGATIVE_CACHE_TTL {
                        return;
                    }
                }
            }
        }
        let set = IN_FLIGHT.get_or_init(|| Mutex::new(HashSet::new()));
        if let Ok(mut guard) = set.lock() {
            if !guard.insert(flight_key.clone()) {
                return;
            }
        }
        let host_owned = host.to_string();
        let dest = cache_path_for_host(host);
        std::thread::spawn(move || {
            let referer = format!("https://{}/", host_owned);
            let ua = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";
            let fetch_url = |target: &str| -> Option<Vec<u8>> {
                let out = std::process::Command::new("curl")
                    .args(["-fsSL", "--max-time", "5", "-e", &referer, "-A", ua, target])
                    .with_doh()
                    .no_console()
                    .output()
                    .ok()?;
                if out.status.success() {
                    Some(out.stdout)
                } else {
                    None
                }
            };
            let try_save_icon = |target: &str| -> bool {
                let Some(raw) = fetch_url(target) else {
                    return false;
                };
                let Some(valid_bytes) = decode_or_rasterize_favicon(&raw) else {
                    return false;
                };
                let tmp = dest.with_extension("png.tmp");
                if std::fs::write(&tmp, &valid_bytes).is_ok() {
                    let _ = std::fs::rename(&tmp, &dest);
                    return true;
                }
                false
            };

            let mut candidates = Vec::new();
            if host_owned == "github.com" || host_owned.ends_with(".github.com") {
                candidates.push("https://github.githubassets.com/favicons/favicon-dark.png".to_string());
            }
            if let Some(u) = explicit_url {
                candidates.push(u);
            }
            // Only the site's own icons (no third-party favicon proxy).
            candidates.push(format!("https://{}/favicon.png", host_owned));
            candidates.push(format!("https://{}/favicon.ico", host_owned));
            candidates.push(format!("https://{}/apple-touch-icon.png", host_owned));

            let mut saved = false;
            for target in candidates {
                if try_save_icon(&target) {
                    saved = true;
                    break;
                }
            }

            // Fallback: inspect homepage HTML <link rel="icon"> for unvisited Startpage shortcuts
            // whose icons live on a CDN or custom path (e.g. Linear, Figma, Rust Docs).
            if !saved {
                let page_url = format!("https://{}/", host_owned);
                if let Ok(out) = std::process::Command::new("curl")
                    .args([
                        "-fsSL",
                        "--max-time",
                        "5",
                        "--max-filesize",
                        "524288",
                        "-A",
                        ua,
                        &page_url,
                    ])
                    .with_doh()
                    .no_console()
                    .output()
                {
                    if out.status.success() {
                        let html = String::from_utf8_lossy(&out.stdout);
                        if let Some(icon_href) = crate::engine::page_icon::pick_icon_href(&html, &page_url) {
                            if icon_href.starts_with("data:image/") {
                                if let Some(valid_bytes) = decode_data_image_url(&icon_href) {
                                    let tmp = dest.with_extension("png.tmp");
                                    if std::fs::write(&tmp, &valid_bytes).is_ok() {
                                        let _ = std::fs::rename(&tmp, &dest);
                                        saved = true;
                                    }
                                }
                            } else {
                                saved = try_save_icon(&icon_href);
                            }
                        }
                    }
                }
            }

            if !saved {
                if let Ok(mut failed) = FAILED_HOSTS.get_or_init(|| Mutex::new(HashMap::new())).lock() {
                    let now = Instant::now();
                    if failed.len() >= 32 {
                        prune_failed_hosts_map(&mut failed, now);
                    }
                    failed.insert(flight_key.clone(), now);
                }
            }
            if let Some(m) = IN_FLIGHT.get() {
                if let Ok(mut g) = m.lock() {
                    g.remove(&flight_key);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_single_dib_ico(w: u8, h: u8, bpp: u16, xor_pixels: &[u8], and_mask: &[u8]) -> Vec<u8> {
        let mut dib = Vec::new();
        dib.extend_from_slice(&40u32.to_le_bytes());
        dib.extend_from_slice(&(w as i32).to_le_bytes());
        dib.extend_from_slice(&((h as i32) * 2).to_le_bytes());
        dib.extend_from_slice(&1u16.to_le_bytes());
        dib.extend_from_slice(&bpp.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());
        dib.extend_from_slice(&((xor_pixels.len() + and_mask.len()) as u32).to_le_bytes());
        dib.extend_from_slice(&[0u8; 16]);
        dib.extend_from_slice(xor_pixels);
        dib.extend_from_slice(and_mask);

        let mut ico = Vec::new();
        ico.extend_from_slice(&[0x00, 0x00, 0x01, 0x00, 0x01, 0x00]);
        ico.push(w);
        ico.push(h);
        ico.push(0);
        ico.push(0);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&bpp.to_le_bytes());
        ico.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        ico.extend_from_slice(&22u32.to_le_bytes());
        ico.extend_from_slice(&dib);
        ico
    }

    #[test]
    fn decodes_32bit_bmp_ico_to_valid_png() {
        // 2x2 BGRA bottom-up orange pixels
        let xor = [
            0x16, 0x73, 0xf9, 0xff, 0x16, 0x73, 0xf9, 0xff,
            0x16, 0x73, 0xf9, 0xff, 0x16, 0x73, 0xf9, 0xff,
        ];
        let and = [0u8; 8];
        let ico = build_single_dib_ico(2, 2, 32, &xor, &and);
        let png = decode_or_rasterize_favicon(&ico).expect("BMP ICO should decode to PNG");
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
        let decoded = ::image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(decoded.dimensions(), (2, 2));
        assert_eq!(decoded.get_pixel(0, 0).0, [0xf9, 0x73, 0x16, 0xff]);
    }

    #[test]
    fn decodes_24bit_bmp_ico_with_and_mask_transparency() {
        // 2x2 BGR bottom-up (row stride padded to 8 bytes); top-left pixel masked transparent.
        let xor = [
            0x00, 0xff, 0x00, 0x00, 0xff, 0x00, 0, 0, // bottom row
            0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0, 0, // top row
        ];
        let and = [
            0x00, 0, 0, 0, // bottom row: both opaque
            0x80, 0, 0, 0, // top row: x=0 transparent, x=1 opaque
        ];
        let ico = build_single_dib_ico(2, 2, 24, &xor, &and);
        let png = decode_or_rasterize_favicon(&ico).expect("24-bit BMP ICO should decode");
        let decoded = ::image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(decoded.get_pixel(0, 0).0[3], 0);
        assert_eq!(decoded.get_pixel(1, 0).0, [0xff, 0x00, 0x00, 0xff]);
    }

    #[test]
    fn prune_handles_caps_to_128_mru_and_preserves_keep_hosts() {
        let mut cache = FaviconCache::default();
        let dummy = image::Handle::from_rgba(1, 1, vec![255, 0, 0, 255]);
        for i in 0..160 {
            cache.insert_handle(format!("site-{i}.example"), i as u64 + 1, dummy.clone());
        }
        assert_eq!(cache.len(), 160);

        // Touch oldest non-kept host `site-5.example` so it becomes MRU.
        assert!(cache.get_cached_handle("https://site-5.example/").is_some());

        // Pin three of the oldest untouched hosts in keep_hosts.
        let keep: HashSet<String> = [
            "site-0.example".to_string(),
            "site-1.example".to_string(),
            "site-2.example".to_string(),
        ]
        .into_iter()
        .collect();

        cache.prune_handles(&keep);
        assert_eq!(cache.len(), MAX_FAVICON_HANDLES);

        // Kept hosts survive despite being oldest.
        for h in &keep {
            assert!(
                cache.has_handle(&format!("https://{h}/")),
                "kept host {h} must not be evicted"
            );
        }
        // MRU-touched host survives.
        assert!(cache.has_handle("https://site-5.example/"));
        // Most recently inserted host survives.
        assert!(cache.has_handle("https://site-159.example/"));
        // Untouched, unkept old hosts were evicted.
        assert!(!cache.has_handle("https://site-3.example/"));
        assert!(!cache.has_handle("https://site-4.example/"));
    }

    #[test]
    fn cache_from_url_keeps_existing_cached_handle_without_refetch() {
        let mut cache = FaviconCache::default();
        let dummy = image::Handle::from_rgba(1, 1, vec![0, 255, 0, 255]);
        cache.insert_handle("already-cached.example".to_string(), 42, dummy);

        // Should NOT evict the cached handle or spawn a re-download when not forced.
        cache.cache_from_url(
            "https://already-cached.example/article",
            "https://already-cached.example/favicon.ico",
        );
        assert!(cache.has_handle("https://already-cached.example/"));
        assert_eq!(cache.handles.get("already-cached.example").unwrap().sig, 42);
    }

    #[test]
    fn prune_failed_hosts_removes_expired_entries_only() {
        let mut failed = HashMap::new();
        let now = Instant::now();
        let expired = now.checked_sub(NEGATIVE_CACHE_TTL + Duration::from_secs(5));
        let fresh = now.checked_sub(Duration::from_secs(30)).unwrap_or(now);
        failed.insert("fresh.example".to_string(), fresh);
        if let Some(exp) = expired {
            failed.insert("expired.example".to_string(), exp);
            prune_failed_hosts_map(&mut failed, now);
            assert!(!failed.contains_key("expired.example"));
            assert!(failed.contains_key("fresh.example"));
        } else {
            // Fallback for environments with very small system uptime: advance `now` forward.
            failed.insert("expired.example".to_string(), now);
            let future = now + NEGATIVE_CACHE_TTL + Duration::from_secs(5);
            failed.insert("fresh.example".to_string(), future - Duration::from_secs(30));
            prune_failed_hosts_map(&mut failed, future);
            assert!(!failed.contains_key("expired.example"));
            assert!(failed.contains_key("fresh.example"));
        }
    }
}

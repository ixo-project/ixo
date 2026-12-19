use crate::ipc::{CurlDoh, NoConsole};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use iced::widget::image;

static IN_FLIGHT: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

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

fn cache_path_for_host(host: &str) -> PathBuf {
    let dir = crate::storage::data_dir().join("favicons");
    let _ = std::fs::create_dir_all(&dir);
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
    // ICO
    if bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) {
        return true;
    }
    false
}

pub fn cached_favicon_path(url: &str) -> Option<PathBuf> {
    let host = extract_host(url)?;
    let p = cache_path_for_host(&host);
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

#[derive(Default)]
pub struct FaviconCache {
    handles: HashMap<String, (u64, image::Handle)>,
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

fn extract_embedded_png_from_ico(bytes: &[u8]) -> Option<Vec<u8>> {
    if !bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) || bytes.len() < 22 {
        return None;
    }
    const PNG_SIG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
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
    if let Some(png) = extract_embedded_png_from_ico(bytes) {
        return Some(png);
    }
    if is_valid_raster_image(bytes) && !bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) {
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
    pub fn has_handle(&self, url: &str) -> bool {
        let Some(host) = extract_host(url) else {
            return false;
        };
        self.handles.contains_key(&host)
    }

    pub fn get_cached_handle(&self, url: &str) -> Option<image::Handle> {
        let host = extract_host(url)?;
        self.handles.get(&host).map(|(_, h)| h.clone())
    }

    pub fn get_or_fetch(&mut self, url: &str) -> Option<image::Handle> {
        let host = extract_host(url)?;
        if host == "duckduckgo.com" || host.ends_with(".duckduckgo.com") {
            if let Some((_, h)) = self.handles.get(&host) {
                return Some(h.clone());
            }
            let handle = crate::ui::icons::icon_handle(crate::ui::icons::ENGINE_DUCKDUCKGO, 24);
            self.handles.insert(host, (1, handle.clone()));
            return Some(handle);
        }
        let path = cache_path_for_host(&host);
        if let Some(sig) = file_signature(&path) {
            if let Some((cached_sig, h)) = self.handles.get(&host) {
                if *cached_sig == sig {
                    return Some(h.clone());
                }
            }
            if let Ok(bytes) = std::fs::read(&path) {
                if is_valid_raster_image(&bytes) {
                    let handle = image::Handle::from_bytes(bytes);
                    self.handles.insert(host, (sig, handle.clone()));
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
        if let Some(host) = extract_host(page_url) {
            if host == "duckduckgo.com" || host.ends_with(".duckduckgo.com") {
                return;
            }
            // Evict any previous fallback handle so the real site favicon replaces it
            self.handles.remove(&host);
            if icon_url.starts_with("data:image/") {
                if let Some(valid_bytes) = decode_data_image_url(icon_url) {
                    let dest = cache_path_for_host(&host);
                    let tmp = dest.with_extension("png.tmp");
                    if std::fs::write(&tmp, &valid_bytes).is_ok() {
                        let _ = std::fs::rename(&tmp, &dest);
                    }
                    let sig = file_signature(&dest).unwrap_or(1);
                    self.handles
                        .insert(host, (sig, image::Handle::from_bytes(valid_bytes)));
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
        let path = cache_path_for_host(&host);
        let Some(sig) = file_signature(&path) else {
            return;
        };
        if let Some((cached_sig, _)) = self.handles.get(&host) {
            if *cached_sig == sig {
                return;
            }
        }
        if let Ok(bytes) = std::fs::read(&path) {
            if is_valid_raster_image(&bytes) {
                self.handles.insert(host, (sig, image::Handle::from_bytes(bytes)));
            }
        }
    }

    fn request_download(&self, host: &str, explicit_url: Option<String>) {
        let flight_key = if explicit_url.is_some() {
            format!("explicit:{}", host)
        } else {
            host.to_string()
        };
        let set = IN_FLIGHT.get_or_init(|| Mutex::new(HashSet::new()));
        if let Ok(mut guard) = set.lock() {
            if !guard.insert(flight_key.clone()) {
                return;
            }
        }
        let host_owned = host.to_string();
        let dest = cache_path_for_host(host);
        std::thread::spawn(move || {
            let mut candidates = Vec::new();
            if host_owned == "github.com" || host_owned.ends_with(".github.com") {
                candidates.push("https://github.githubassets.com/favicons/favicon-dark.png".to_string());
            }
            if let Some(u) = explicit_url {
                candidates.push(u);
            }
            // Prefer transparent PNG/ICO favicons & Google S2 before opaque iOS apple-touch-icon
            candidates.push(format!("https://{}/favicon.png", host_owned));
            candidates.push(format!("https://{}/favicon.ico", host_owned));
            candidates.push(format!(
                "https://www.google.com/s2/favicons?domain={}&sz=64",
                host_owned
            ));
            candidates.push(format!("https://{}/apple-touch-icon.png", host_owned));
            let referer = format!("https://{}/", host_owned);
            for target in candidates {
                let Ok(out) = std::process::Command::new("curl")
                    .args([
                        "-fsSL",
                        "--max-time",
                        "5",
                        "-e",
                        &referer,
                        "-A",
                        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36",
                        &target,
                    ])
                    .with_doh()
                    .no_console()
                    .output()
                else {
                    continue;
                };
                if out.status.success() {
                    if let Some(valid_bytes) = decode_or_rasterize_favicon(&out.stdout) {
                        let tmp = dest.with_extension("png.tmp");
                        if std::fs::write(&tmp, &valid_bytes).is_ok() {
                            let _ = std::fs::rename(&tmp, &dest);
                        }
                        break;
                    }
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

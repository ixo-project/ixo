use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::ipc::{CurlDoh, NoConsole};

const FALLBACK_APP_ICON_PNG: &[u8] = include_bytes!("../../assets/logo_128.png");

/// Manifest metadata detected from a live web page (`<link rel="manifest">`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PwaCandidate {
    pub manifest_url: String,
    pub start_url: String,
    pub name: String,
    pub scope: String,
    pub icon_url: Option<String>,
    pub theme_color: Option<String>,
    pub host: String,
    /// `true` only when the Web App Manifest explicitly declares an app display mode
    /// (`standalone`, `minimal-ui`, `fullscreen`, or `window-controls-overlay`) AND icons.
    /// Plain websites that only expose a favicon manifest keep this `false` so they remain
    /// installable from the hamburger menu without triggering an auto-install prompt.
    pub auto_prompt_eligible: bool,
}

impl PwaCandidate {
    /// Builds a fallback candidate for any `http://`/`https://` page even when the site
    /// does not advertise a Web App Manifest (for App Menu "Install page as app").
    pub fn from_page(url: &str, title: &str) -> Option<Self> {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return None;
        }
        let host = crate::filter::extract_host_lower(url)?;
        let clean_title = title.trim();
        let name = if !clean_title.is_empty() && !clean_title.eq_ignore_ascii_case("New Tab") {
            clean_title.chars().take(48).collect()
        } else {
            host.clone()
        };
        let scope = origin_of_url(url).unwrap_or_else(|| format!("https://{host}/"));
        Some(Self {
            manifest_url: String::new(),
            start_url: url.to_string(),
            name,
            scope,
            icon_url: None,
            theme_color: None,
            host,
            auto_prompt_eligible: false,
        })
    }
}

/// Persisted installed PWA entry stored in `data_dir()/pwa_apps.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledPwa {
    pub id: String,
    pub name: String,
    pub start_url: String,
    pub scope: String,
    pub host: String,
    #[serde(default)]
    pub icon_path: Option<String>,
    #[serde(default)]
    pub theme_color: Option<String>,
    #[serde(default)]
    pub installed_at: u64,
    #[serde(default)]
    pub desktop_shortcut: bool,
}

/// Human-readable OS launcher destination label shown in the PWA install prompt.
pub fn install_destination_label() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Adding to Start Menu"
    }
    #[cfg(target_os = "macos")]
    {
        "Adding to Applications"
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        "Adding to Applications"
    }
}

/// Default state for the "Add desktop shortcut" checkbox.
/// Enabled on Windows/macOS and on Linux desktops where a `Desktop` directory exists.
pub fn default_add_desktop_shortcut() -> bool {
    #[cfg(target_os = "linux")]
    {
        linux_desktop_dir().is_some_and(|d| d.is_dir())
    }
    #[cfg(not(target_os = "linux"))]
    {
        true
    }
}

/// Standalone App Window launch configuration shared across CLI, IPC, and `IxoDaemon`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PwaWindowConfig {
    pub app_id: String,
    pub name: String,
    pub start_url: String,
    pub scope: String,
    pub icon_path: Option<String>,
}

impl PwaWindowConfig {
    pub fn from_installed(app: &InstalledPwa) -> Self {
        Self {
            app_id: app.id.clone(),
            name: app.name.clone(),
            start_url: app.start_url.clone(),
            scope: app.scope.clone(),
            icon_path: app.icon_path.clone(),
        }
    }

    pub fn from_ad_hoc(url: &str, app_id: Option<&str>) -> Self {
        let host = crate::filter::extract_host_lower(url).unwrap_or_else(|| "app".to_string());
        let id = app_id
            .map(sanitize_app_id)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| make_pwa_id(&host, url));
        let scope = origin_of_url(url).unwrap_or_else(|| url.to_string());
        Self {
            app_id: id,
            name: host,
            start_url: url.to_string(),
            scope,
            icon_path: None,
        }
    }

    pub fn wm_class(&self) -> String {
        format!("ixo-pwa-{}", sanitize_app_id(&self.app_id))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PwaStore {
    #[serde(default)]
    pub apps: Vec<InstalledPwa>,
}

impl PwaStore {
    fn store_path() -> PathBuf {
        crate::storage::data_dir().join("pwa_apps.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::store_path())
    }

    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        #[cfg(test)]
        {
            return;
        }
        #[cfg(not(test))]
        self.save_to(&Self::store_path());
    }

    pub fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, &json).is_ok() {
                if std::fs::rename(&tmp, path).is_err() {
                    let _ = std::fs::write(path, json);
                    let _ = std::fs::remove_file(&tmp);
                }
            }
        }
    }

    pub fn find_by_id(&self, id: &str) -> Option<&InstalledPwa> {
        self.apps.iter().find(|a| a.id == id)
    }

    pub fn find_for_url(&self, url: &str) -> Option<&InstalledPwa> {
        let norm_url = normalize_scope_url(url);
        let url_host = crate::filter::extract_host_lower(url)?;
        // Prefer longest matching scope prefix on the same host, falling back to exact host match.
        let mut best: Option<(&InstalledPwa, usize)> = None;
        for app in &self.apps {
            if !app.host.eq_ignore_ascii_case(&url_host) {
                continue;
            }
            let norm_scope = normalize_scope_url(&app.scope);
            if !norm_scope.is_empty() && norm_url.starts_with(&norm_scope) {
                let score = norm_scope.len();
                if best.is_none_or(|(_, s)| score > s) {
                    best = Some((app, score));
                }
            } else if best.is_none() {
                best = Some((app, 0));
            }
        }
        best.map(|(a, _)| a)
    }

    pub fn upsert(&mut self, app: InstalledPwa) {
        if let Some(existing) = self.apps.iter_mut().find(|a| a.id == app.id) {
            *existing = app;
        } else {
            self.apps.push(app);
        }
        self.save();
    }

    pub fn remove_by_id(&mut self, id: &str) -> Option<InstalledPwa> {
        let idx = self.apps.iter().position(|a| a.id == id)?;
        let removed = self.apps.remove(idx);
        self.save();
        Some(removed)
    }
}

pub fn origin_of_url(url: &str) -> Option<String> {
    let scheme_end = url.find("://")?;
    let scheme = &url[..scheme_end];
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let after = &url[scheme_end + 3..];
    let authority = after.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return None;
    }
    Some(format!("{scheme}://{authority}/"))
}

fn normalize_scope_url(url: &str) -> String {
    url.split(['?', '#']).next().unwrap_or(url).to_string()
}

pub fn sanitize_app_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(48));
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch.to_ascii_lowercase());
            if out.len() >= 48 {
                break;
            }
        }
    }
    out.trim_matches(['-', '_']).to_string()
}

/// Generates a deterministic, filesystem-safe app ID from `(host, start_url)`.
pub fn make_pwa_id(host: &str, start_url: &str) -> String {
    let mut slug = String::new();
    for ch in host.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
        if slug.len() >= 24 {
            break;
        }
    }
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "app" } else { slug };

    // FNV-1a 64-bit short hash of normalized start_url so two apps on the same host
    // (different paths/scopes) get distinct IDs while re-installing the same app updates it.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in normalize_scope_url(start_url).as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{slug}-{:08x}", (h & 0xffff_ffff) as u32)
}

fn pwa_icons_dir() -> PathBuf {
    crate::storage::data_dir().join("pwa_icons")
}

/// Decodes PNG/JPEG/WebP/SVG bytes into a crisp 128×128 PNG suitable for OS launchers and
/// window icons.
pub fn normalize_icon_to_png_128(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.is_empty() {
        return None;
    }
    if let Ok(dyn_img) = ::image::load_from_memory(bytes) {
        let resized = dyn_img
            .resize_exact(128, 128, ::image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        return encode_rgba_png(&resized, 128, 128);
    }
    // Try SVG via `resvg`.
    let head = std::str::from_utf8(&bytes[..bytes.len().min(512)]).unwrap_or("");
    if head.contains("<svg") || head.contains("<?xml") {
        let opt = resvg::usvg::Options::default();
        if let Ok(tree) = resvg::usvg::Tree::from_data(bytes, &opt) {
            let mut pixmap = resvg::tiny_skia::Pixmap::new(128, 128)?;
            let sz = tree.size();
            if sz.width() > 0.0 && sz.height() > 0.0 {
                let sx = 128.0 / sz.width();
                let sy = 128.0 / sz.height();
                let transform = resvg::tiny_skia::Transform::from_scale(sx, sy);
                resvg::render(&tree, transform, &mut pixmap.as_mut());
                return pixmap.encode_png().ok();
            }
        }
    }
    None
}

fn encode_rgba_png(rgba: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    let mut buf = std::io::Cursor::new(Vec::new());
    let img = ::image::RgbaImage::from_raw(w, h, rgba.to_vec())?;
    ::image::DynamicImage::ImageRgba8(img)
        .write_to(&mut buf, ::image::ImageOutputFormat::Png)
        .ok()?;
    Some(buf.into_inner())
}

fn fetch_url_bytes(url: &str) -> Option<Vec<u8>> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return None;
    }
    let out = std::process::Command::new("curl")
        .args([
            "-sSL",
            "--max-time",
            "6",
            "--max-filesize",
            "2097152",
            "--user-agent",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/135.0.0.0 Safari/537.36",
            url,
        ])
        .with_doh()
        .no_console()
        .output()
        .ok()?;
    if out.status.success() && !out.stdout.is_empty() {
        Some(out.stdout)
    } else {
        None
    }
}

fn save_pwa_icon(app_id: &str, icon_url: Option<&str>, start_url: &str) -> Option<PathBuf> {
    let dir = pwa_icons_dir();
    let _ = std::fs::create_dir_all(&dir);
    let png_path = dir.join(format!("{app_id}.png"));

    let mut png_bytes = icon_url
        .and_then(fetch_url_bytes)
        .and_then(|raw| normalize_icon_to_png_128(&raw));

    if png_bytes.is_none() {
        if let Some(cached) = crate::ui::favicon_cache::cached_favicon_path(start_url) {
            if let Ok(raw) = std::fs::read(&cached) {
                png_bytes = normalize_icon_to_png_128(&raw);
            }
        }
    }

    let final_bytes = png_bytes.unwrap_or_else(|| FALLBACK_APP_ICON_PNG.to_vec());
    std::fs::write(&png_path, final_bytes).ok()?;
    Some(png_path)
}

/// Loads a saved PWA PNG icon into an `iced::window::Icon` for the standalone App Window.
pub fn load_pwa_window_icon(icon_path: Option<&str>) -> Option<iced::window::Icon> {
    let path = icon_path?;
    let bytes = std::fs::read(path).ok()?;
    let dyn_img = ::image::load_from_memory(&bytes).ok()?;
    let rgba = dyn_img
        .resize_exact(128, 128, ::image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    iced::window::icon::from_rgba(rgba.into_raw(), 128, 128).ok()
}

/// Installs a PWA: materializes its icon, creates the native OS application launcher entry
/// (and optional Desktop shortcut), and returns the persisted [`InstalledPwa`] record.
pub fn install_pwa(
    candidate: &PwaCandidate,
    custom_name: &str,
    add_desktop_shortcut: bool,
) -> Result<InstalledPwa, String> {
    let name = custom_name.trim();
    let final_name = if name.is_empty() {
        candidate.name.trim().to_string()
    } else {
        name.chars().take(64).collect()
    };
    if final_name.is_empty() {
        return Err("App name cannot be empty".to_string());
    }
    if !(candidate.start_url.starts_with("http://") || candidate.start_url.starts_with("https://")) {
        return Err("Only HTTP/HTTPS web apps can be installed".to_string());
    }
    let host = if !candidate.host.is_empty() {
        candidate.host.to_ascii_lowercase()
    } else {
        crate::filter::extract_host_lower(&candidate.start_url)
            .ok_or_else(|| "Invalid app URL".to_string())?
    };
    let id = make_pwa_id(&host, &candidate.start_url);
    let icon_path = save_pwa_icon(&id, candidate.icon_url.as_deref(), &candidate.start_url);
    let scope = if candidate.scope.starts_with("http://") || candidate.scope.starts_with("https://")
    {
        candidate.scope.clone()
    } else {
        origin_of_url(&candidate.start_url).unwrap_or_else(|| candidate.start_url.clone())
    };
    let installed_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let entry = InstalledPwa {
        id: id.clone(),
        name: final_name,
        start_url: candidate.start_url.clone(),
        scope,
        host,
        icon_path: icon_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
        theme_color: candidate.theme_color.clone(),
        installed_at,
        desktop_shortcut: add_desktop_shortcut,
    };

    install_os_shortcut(&entry)?;
    Ok(entry)
}

/// Removes the OS launcher shortcut and cached icon for an installed PWA.
pub fn uninstall_pwa_files(app: &InstalledPwa) {
    uninstall_os_shortcut(app);
    if let Some(ref icon_path) = app.icon_path {
        let _ = std::fs::remove_file(icon_path);
    }
}

fn current_ixo_exe_path() -> String {
    std::env::current_exe()
        .ok()
        .map(|p| p.canonicalize().unwrap_or(p))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "ixo".to_string())
}

/// Escapes a single argument for freedesktop `.desktop` `Exec=` values.
pub fn escape_desktop_exec_arg(arg: &str) -> String {
    let cleaned: String = arg.chars().filter(|&c| !c.is_control()).collect();
    let mut out = String::with_capacity(cleaned.len() + 2);
    out.push('"');
    for ch in cleaned.chars() {
        match ch {
            '"' | '`' | '$' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            '%' => out.push_str("%%"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

/// Builds a freedesktop `.desktop` file for an installed PWA.
pub fn format_linux_desktop_entry(app: &InstalledPwa, exe_path: &str) -> String {
    let clean_name: String = app.name.chars().filter(|&c| !c.is_control()).collect();
    let wm_class = format!("ixo-pwa-{}", sanitize_app_id(&app.id));
    let exec_line = format!(
        "{} {} {}",
        escape_desktop_exec_arg(exe_path),
        escape_desktop_exec_arg(&format!("--app={}", app.start_url)),
        escape_desktop_exec_arg(&format!("--app-id={}", app.id)),
    );
    let icon_val = app
        .icon_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("ixo");
    format!(
        "[Desktop Entry]\n\
         Version=1.0\n\
         Type=Application\n\
         Name={clean_name}\n\
         Comment={clean_name} (Ixo Web App)\n\
         Exec={exec_line}\n\
         Icon={icon_val}\n\
         Terminal=false\n\
         Categories=Network;WebBrowser;\n\
         StartupNotify=true\n\
         StartupWMClass={wm_class}\n"
    )
}

#[cfg(target_os = "linux")]
fn linux_desktop_file_path(app_id: &str) -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var_os("HOME").unwrap_or_default();
            PathBuf::from(home).join(".local/share")
        });
    base.join("applications")
        .join(format!("ixo-pwa-{}.desktop", sanitize_app_id(app_id)))
}

#[cfg(target_os = "linux")]
fn linux_desktop_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_DESKTOP_DIR") {
        let p = PathBuf::from(dir);
        if !p.as_os_str().is_empty() {
            return Some(p);
        }
    }
    if let Ok(out) = std::process::Command::new("xdg-user-dir")
        .arg("DESKTOP")
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                let p = PathBuf::from(s);
                let home = std::env::var_os("HOME").map(PathBuf::from);
                if home.as_ref() != Some(&p) {
                    return Some(p);
                }
            }
        }
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Desktop"))
}

#[cfg(target_os = "linux")]
fn linux_desktop_shortcut_path(app_id: &str) -> Option<PathBuf> {
    Some(
        linux_desktop_dir()?
            .join(format!("ixo-pwa-{}.desktop", sanitize_app_id(app_id))),
    )
}

#[cfg(target_os = "linux")]
fn install_os_shortcut(app: &InstalledPwa) -> Result<(), String> {
    let desktop_path = linux_desktop_file_path(&app.id);
    if let Some(parent) = desktop_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create applications directory: {e}"))?;
    }
    let content = format_linux_desktop_entry(app, &current_ixo_exe_path());
    std::fs::write(&desktop_path, &content)
        .map_err(|e| format!("Failed to write desktop entry: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&desktop_path, std::fs::Permissions::from_mode(0o755));
    }
    if app.desktop_shortcut {
        if let Some(shortcut_path) = linux_desktop_shortcut_path(&app.id) {
            if shortcut_path.parent().is_some_and(|p| p.is_dir()) {
                if std::fs::write(&shortcut_path, &content).is_ok() {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = std::fs::set_permissions(
                            &shortcut_path,
                            std::fs::Permissions::from_mode(0o755),
                        );
                    }
                }
            }
        }
    }
    if let Some(dir) = desktop_path.parent() {
        let _ = std::process::Command::new("update-desktop-database")
            .arg(dir)
            .output();
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn uninstall_os_shortcut(app: &InstalledPwa) {
    let desktop_path = linux_desktop_file_path(&app.id);
    let _ = std::fs::remove_file(&desktop_path);
    if let Some(shortcut_path) = linux_desktop_shortcut_path(&app.id) {
        let _ = std::fs::remove_file(shortcut_path);
    }
    if let Some(dir) = desktop_path.parent() {
        let _ = std::process::Command::new("update-desktop-database")
            .arg(dir)
            .output();
    }
}

#[cfg(target_os = "windows")]
fn windows_shortcut_filename(app_id: &str, name: &str) -> String {
    let safe_name: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .take(48)
        .collect();
    if safe_name.trim().is_empty() {
        format!("ixo-pwa-{}.lnk", sanitize_app_id(app_id))
    } else {
        format!("{}.lnk", safe_name.trim())
    }
}

#[cfg(target_os = "windows")]
fn windows_shortcut_path(app_id: &str, name: &str) -> PathBuf {
    let appdata = std::env::var_os("APPDATA").unwrap_or_default();
    PathBuf::from(appdata)
        .join("Microsoft\\Windows\\Start Menu\\Programs\\Ixo Apps")
        .join(windows_shortcut_filename(app_id, name))
}

#[cfg(target_os = "windows")]
fn windows_desktop_shortcut_path(app_id: &str, name: &str) -> Option<PathBuf> {
    let profile = std::env::var_os("USERPROFILE")?;
    Some(
        PathBuf::from(profile)
            .join("Desktop")
            .join(windows_shortcut_filename(app_id, name)),
    )
}

#[cfg(target_os = "windows")]
fn write_ico_from_png(png_path: &str, ico_path: &Path) -> bool {
    let Ok(png_bytes) = std::fs::read(png_path) else {
        return false;
    };
    // Modern Windows ICO format embeds raw PNG bytes directly for 128×128 icons.
    let mut ico = Vec::with_capacity(22 + png_bytes.len());
    ico.extend_from_slice(&[0, 0, 1, 0, 1, 0]); // ICONDIR: reserved=0, type=1(ICO), count=1
    ico.push(128); // width
    ico.push(128); // height
    ico.push(0); // color count
    ico.push(0); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // planes
    ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
    ico.extend_from_slice(&(png_bytes.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes()); // image offset
    ico.extend_from_slice(&png_bytes);
    std::fs::write(ico_path, ico).is_ok()
}

#[cfg(target_os = "windows")]
fn install_os_shortcut(app: &InstalledPwa) -> Result<(), String> {
    let lnk_path = windows_shortcut_path(&app.id, &app.name);
    if let Some(parent) = lnk_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let ico_path = pwa_icons_dir().join(format!("{}.ico", sanitize_app_id(&app.id)));
    let has_ico = app
        .icon_path
        .as_deref()
        .map(|p| write_ico_from_png(p, &ico_path))
        .unwrap_or(false);
    let ps_esc = |s: &str| s.replace('\'', "''");
    let exe = current_ixo_exe_path();
    let args = format!("--app={} --app-id={}", app.start_url, app.id);
    let icon_line = if has_ico {
        format!("$s.IconLocation = '{}';", ps_esc(&ico_path.to_string_lossy()))
    } else {
        String::new()
    };
    let desktop_block = if app.desktop_shortcut {
        windows_desktop_shortcut_path(&app.id, &app.name)
            .filter(|p| p.parent().is_some_and(|d| d.is_dir()))
            .map(|dp| {
                format!(
                    " $d = $ws.CreateShortcut('{}'); \
                     $d.TargetPath = '{}'; \
                     $d.Arguments = '{}'; \
                     $d.Description = '{}'; \
                     {} \
                     $d.Save();",
                    ps_esc(&dp.to_string_lossy()),
                    ps_esc(&exe),
                    ps_esc(&args),
                    ps_esc(&app.name),
                    if has_ico {
                        format!("$d.IconLocation = '{}';", ps_esc(&ico_path.to_string_lossy()))
                    } else {
                        String::new()
                    }
                )
            })
            .unwrap_or_default()
    } else {
        String::new()
    };
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $s = $ws.CreateShortcut('{}'); \
         $s.TargetPath = '{}'; \
         $s.Arguments = '{}'; \
         $s.Description = '{}'; \
         {icon_line} \
         $s.Save();{desktop_block}",
        ps_esc(&lnk_path.to_string_lossy()),
        ps_esc(&exe),
        ps_esc(&args),
        ps_esc(&app.name),
    );
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .no_console()
        .output();
    Ok(())
}

#[cfg(target_os = "windows")]
fn uninstall_os_shortcut(app: &InstalledPwa) {
    let _ = std::fs::remove_file(windows_shortcut_path(&app.id, &app.name));
    if let Some(dp) = windows_desktop_shortcut_path(&app.id, &app.name) {
        let _ = std::fs::remove_file(dp);
    }
    let _ = std::fs::remove_file(pwa_icons_dir().join(format!("{}.ico", sanitize_app_id(&app.id))));
}

#[cfg(target_os = "macos")]
fn macos_app_bundle_path(app: &InstalledPwa) -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    let safe_name: String = app
        .name
        .chars()
        .map(|c| if c == '/' || c == ':' || c.is_control() { '_' } else { c })
        .take(48)
        .collect();
    let dir_name = if safe_name.trim().is_empty() {
        format!("ixo-pwa-{}.app", sanitize_app_id(&app.id))
    } else {
        format!("{}.app", safe_name.trim())
    };
    PathBuf::from(home).join("Applications/Ixo Apps").join(dir_name)
}

#[cfg(target_os = "macos")]
fn install_os_shortcut(app: &InstalledPwa) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let bundle = macos_app_bundle_path(app);
    let macos_dir = bundle.join("Contents/MacOS");
    std::fs::create_dir_all(&macos_dir)
        .map_err(|e| format!("Failed to create macOS app bundle: {e}"))?;
    let exe = current_ixo_exe_path().replace('\'', "'\\''");
    let url = app.start_url.replace('\'', "'\\''");
    let id = app.id.replace('\'', "'\\''");
    let launcher = format!("#!/bin/sh\nexec '{exe}' '--app={url}' '--app-id={id}'\n");
    let launch_path = macos_dir.join("launch");
    std::fs::write(&launch_path, launcher)
        .map_err(|e| format!("Failed to write macOS launcher: {e}"))?;
    let _ = std::fs::set_permissions(&launch_path, std::fs::Permissions::from_mode(0o755));
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\"><dict>\n\
         <key>CFBundleExecutable</key><string>launch</string>\n\
         <key>CFBundleIdentifier</key><string>org.ixo.pwa.{}</string>\n\
         <key>CFBundleName</key><string>{}</string>\n\
         <key>CFBundlePackageType</key><string>APPL</string>\n\
         </dict></plist>\n",
        sanitize_app_id(&app.id),
        app.name.replace('&', "&amp;").replace('<', "&lt;")
    );
    let _ = std::fs::write(bundle.join("Contents/Info.plist"), plist);
    if app.desktop_shortcut {
        if let Some(home) = std::env::var_os("HOME") {
            if let Some(name) = bundle.file_name() {
                let desktop_link = PathBuf::from(home).join("Desktop").join(name);
                let _ = std::fs::remove_file(&desktop_link);
                let _ = std::os::unix::fs::symlink(&bundle, &desktop_link);
            }
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn uninstall_os_shortcut(app: &InstalledPwa) {
    let bundle = macos_app_bundle_path(app);
    if let Some(home) = std::env::var_os("HOME") {
        if let Some(name) = bundle.file_name() {
            let _ = std::fs::remove_file(PathBuf::from(home).join("Desktop").join(name));
        }
    }
    let _ = std::fs::remove_dir_all(bundle);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn make_pwa_id_is_deterministic_and_filesystem_safe() {
        let a = make_pwa_id("web.whatsapp.com", "https://web.whatsapp.com/");
        let b = make_pwa_id("web.whatsapp.com", "https://web.whatsapp.com/?utm=1");
        let c = make_pwa_id("web.whatsapp.com", "https://web.whatsapp.com/sub");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.starts_with("web-whatsapp-com-"));
        assert!(a.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-'));
    }

    #[test]
    fn desktop_entry_escapes_exec_and_sets_wm_class() {
        let app = InstalledPwa {
            id: "web-whatsapp-com-12345678".to_string(),
            name: "WhatsApp".to_string(),
            start_url: "https://web.whatsapp.com/?a=1&b=100%".to_string(),
            scope: "https://web.whatsapp.com/".to_string(),
            host: "web.whatsapp.com".to_string(),
            icon_path: Some("/tmp/whatsapp.png".to_string()),
            theme_color: None,
            installed_at: 1,
            desktop_shortcut: true,
        };
        let entry = format_linux_desktop_entry(&app, "/opt/ixo/ixo");
        assert!(entry.contains("Name=WhatsApp\n"));
        assert!(entry.contains("StartupWMClass=ixo-pwa-web-whatsapp-com-12345678\n"));
        assert!(entry.contains("Icon=/tmp/whatsapp.png\n"));
        assert!(entry.contains("\"--app=https://web.whatsapp.com/?a=1&b=100%%\""));
        assert!(entry.contains("\"--app-id=web-whatsapp-com-12345678\""));
    }

    #[test]
    fn pwa_store_roundtrip_and_scope_lookup() {
        let dir = std::env::temp_dir().join(format!("ixo_pwa_store_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("pwa_apps.json");

        let mut store = PwaStore::default();
        store.apps.push(InstalledPwa {
            id: "wa-1".to_string(),
            name: "WhatsApp".to_string(),
            start_url: "https://web.whatsapp.com/".to_string(),
            scope: "https://web.whatsapp.com/".to_string(),
            host: "web.whatsapp.com".to_string(),
            icon_path: None,
            theme_color: None,
            installed_at: 42,
            desktop_shortcut: false,
        });
        store.save_to(&path);

        let loaded = PwaStore::load_from(&path);
        assert_eq!(loaded.apps.len(), 1);
        assert_eq!(
            loaded
                .find_for_url("https://web.whatsapp.com/chat/123")
                .map(|a| a.id.as_str()),
            Some("wa-1")
        );
        assert!(loaded.find_for_url("https://example.com/").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_icon_decodes_png_and_svg() {
        let png = normalize_icon_to_png_128(FALLBACK_APP_ICON_PNG).expect("png normalize");
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><rect width="32" height="32" fill="#f97316"/></svg>"##;
        let from_svg = normalize_icon_to_png_128(svg).expect("svg normalize");
        assert_eq!(&from_svg[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    }

    #[test]
    fn fallback_page_candidate_never_auto_prompts() {
        let cand = PwaCandidate::from_page("https://example.com/docs", "Docs")
            .expect("http page candidate");
        assert!(!cand.auto_prompt_eligible);
        assert_eq!(cand.host, "example.com");
    }
}

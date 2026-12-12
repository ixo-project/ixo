use std::path::PathBuf;

/// Extracts a clean hostname from a URL for favicon lookup and cache keying.
pub fn extract_host(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.starts_with("shoclaw://") || trimmed.starts_with("about:") {
        return None;
    }
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let host_port = without_scheme.split('/').next()?;
    let host = host_port.split(':').next()?.trim();
    if host.is_empty() || !host.contains('.') {
        return None;
    }
    Some(host.to_lowercase())
}

pub fn favicon_cache_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("shoclaw").join("favicons")
}

pub fn favicon_cache_path(host: &str) -> PathBuf {
    let safe_name: String = host
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    favicon_cache_dir().join(format!("{}_v2.png", safe_name))
}

pub fn resolve_favicon_url(host: &str) -> String {
    match host {
        "github.com" | "www.github.com" => {
            "https://github.githubassets.com/favicons/favicon-dark.png".to_string()
        }
        _ => format!("https://www.google.com/s2/favicons?domain={}&sz=64", host),
    }
}

#[cfg(target_os = "linux")]
fn load_pixbuf_from_file(path: &std::path::Path, size: i32) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(path, size, size, true).ok()
}

/// Creates a `gtk::Image` that displays the cached website favicon immediately or fetches
/// it asynchronously in a background thread without blocking the UI.
#[cfg(target_os = "linux")]
pub fn favicon_image(url: &str, size: i32) -> gtk::Image {
    use crate::ui::icons;
    use gtk::prelude::*;

    let img = icons::svg_image(icons::ICON_GLOBE, size);
    let Some(host) = extract_host(url) else {
        return img;
    };

    let cache_path = favicon_cache_path(&host);
    if cache_path.exists() {
        if let Some(pb) = load_pixbuf_from_file(&cache_path, size) {
            img.set_from_pixbuf(Some(&pb));
            return img;
        }
    }

    #[allow(deprecated)]
    let (tx, rx) = gtk::glib::MainContext::channel::<PathBuf>(gtk::glib::Priority::DEFAULT);
    let img_clone = img.clone();
    rx.attach(None, move |path| {
        if let Some(pb) = load_pixbuf_from_file(&path, size) {
            img_clone.set_from_pixbuf(Some(&pb));
        }
        gtk::glib::ControlFlow::Break
    });

    let host_owned = host.clone();
    std::thread::spawn(move || {
        let _ = std::fs::create_dir_all(favicon_cache_dir());
        let favicon_url = resolve_favicon_url(&host_owned);

        let status = std::process::Command::new("curl")
            .args(["-fsSL", "--max-time", "5", "-o"])
            .arg(&cache_path)
            .arg(&favicon_url)
            .status();

        let ok = status.map(|s| s.success()).unwrap_or(false)
            && std::fs::metadata(&cache_path)
                .map(|m| m.len() > 64)
                .unwrap_or(false);

        if !ok {
            let _ = std::fs::remove_file(&cache_path);
            return;
        }

        let _ = tx.send(cache_path);
    });

    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_host() {
        assert_eq!(extract_host("https://github.com/ryhndastra"), Some("github.com".to_string()));
        assert_eq!(extract_host("https://www.youtube.com/watch?v=1"), Some("www.youtube.com".to_string()));
        assert_eq!(extract_host("http://doc.rust-lang.org:8080/std/"), Some("doc.rust-lang.org".to_string()));
        assert_eq!(extract_host("shoclaw://start"), None);
        assert_eq!(extract_host("shoclaw://settings"), None);
    }

    #[test]
    fn test_favicon_cache_path() {
        let path = favicon_cache_path("github.com");
        assert!(path.to_string_lossy().ends_with("shoclaw/favicons/github.com_v2.png"));
        assert!(resolve_favicon_url("github.com").contains("favicon-dark.png"));
    }
}

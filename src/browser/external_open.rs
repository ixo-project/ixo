//! Hand a page off to another installed browser.
//!
//! Used for DRM streaming sites (Netflix and friends) on platforms where Ixo cannot
//! load a Widevine CDM with a signed VMP host, and as a general "open elsewhere"
//! escape hatch. Only plain `http(s)` URLs are ever passed on, and every launcher
//! is spawned directly (no shell), so characters like `&` in a URL stay intact.

/// Streaming services that require Widevine/PlayReady with a verified media path.
const DRM_STREAMING_DOMAINS: &[&str] = &[
    "netflix.com",
    "primevideo.com",
    "disneyplus.com",
    "hotstar.com",
    "max.com",
    "hbomax.com",
    "hulu.com",
    "paramountplus.com",
    "peacocktv.com",
    "tv.apple.com",
    "crunchyroll.com",
    "viu.com",
    "vidio.com",
    "catchplay.com",
    "wetv.vip",
    "iq.com",
];

fn url_host(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    let host = host_port.split(':').next().unwrap_or("");
    if host.is_empty() {
        None
    } else {
        Some(host.trim_end_matches('.').to_ascii_lowercase())
    }
}

/// True when `url` belongs to a known DRM streaming service.
pub fn is_drm_streaming_url(url: &str) -> bool {
    let Some(host) = url_host(url) else {
        return false;
    };
    DRM_STREAMING_DOMAINS.iter().any(|d| {
        host == *d
            || host
                .strip_suffix(d)
                .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

/// Only well-formed http(s) URLs without whitespace or control characters are handed off.
pub fn is_handoff_safe_url(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && url_host(url).is_some()
        && url.len() <= 8192
        && !url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"')
}

/// Short label for the browser `open_in_external_browser` prefers on this OS.
pub fn external_browser_label() -> &'static str {
    if cfg!(target_os = "windows") {
        "Microsoft Edge"
    } else if cfg!(target_os = "macos") {
        "Safari"
    } else {
        "another browser"
    }
}

/// Open `url` outside Ixo: Microsoft Edge on Windows, Safari on macOS, and on Linux
/// the first other installed browser (falling back to the system default handler).
pub fn open_in_external_browser(url: &str) -> Result<(), String> {
    if !is_handoff_safe_url(url) {
        return Err("Only http(s) pages can be opened in another browser".to_string());
    }
    launch(url)
}

#[cfg(target_os = "windows")]
fn launch(url: &str) -> Result<(), String> {
    use crate::ipc::NoConsole;
    use std::path::PathBuf;
    use std::process::Command;

    let candidates = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
        .iter()
        .filter_map(|var| std::env::var_os(var))
        .map(|base| {
            PathBuf::from(base)
                .join("Microsoft")
                .join("Edge")
                .join("Application")
                .join("msedge.exe")
        });
    for exe in candidates {
        if exe.is_file() && Command::new(&exe).arg(url).spawn().is_ok() {
            return Ok(());
        }
    }
    let reg_has = |key: &str, value: Option<&str>| -> Option<String> {
        let mut cmd = Command::new("reg");
        cmd.args(["query", key]);
        if let Some(v) = value {
            cmd.args(["/v", v]);
        }
        let out = cmd.no_console().output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).to_ascii_lowercase())
    };
    let open_with_handler = |target: &str| -> Result<(), String> {
        // url.dll hands the string to ShellExecute directly, with no command-line parsing.
        Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", target])
            .no_console()
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Could not open another browser: {e}"))
    };
    // Edge installed somewhere unusual (per-user, other drive): its URL protocol still works.
    if reg_has(r"HKCR\microsoft-edge", None).is_some() {
        return open_with_handler(&format!("microsoft-edge:{url}"));
    }
    // Last resort: the default browser, unless that is Ixo itself (it would just reopen here).
    let default_is_ixo = reg_has(
        r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
        Some("ProgId"),
    )
    .map(|text| text.contains("ixo"))
    .unwrap_or(false);
    if default_is_ixo {
        return Err("No other browser is installed. Install Microsoft Edge or another browser to open this site.".to_string());
    }
    open_with_handler(url)
}

#[cfg(target_os = "macos")]
fn launch(url: &str) -> Result<(), String> {
    use std::process::Command;
    let safari_ok = Command::new("open")
        .args(["-a", "Safari", url])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if safari_ok {
        return Ok(());
    }
    Command::new("open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open another browser: {e}"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn launch(url: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};

    const BROWSERS: &[&str] = &[
        "google-chrome-stable",
        "google-chrome",
        "microsoft-edge-stable",
        "microsoft-edge",
        "firefox",
        "brave-browser",
        "chromium",
        "chromium-browser",
    ];
    let path = std::env::var_os("PATH").unwrap_or_default();
    for name in BROWSERS {
        let found = std::env::split_paths(&path).any(|dir| dir.join(name).is_file());
        if found
            && Command::new(name)
                .arg(url)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok()
        {
            return Ok(());
        }
    }
    // The system default may be Ixo itself, which would just reopen the page here.
    let default_is_ixo = Command::new("xdg-settings")
        .args(["get", "default-web-browser"])
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("ixo"))
        .unwrap_or(false);
    if default_is_ixo {
        return Err("No other browser is installed. Install another browser to open this site.".to_string());
    }
    Command::new("xdg-open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open another browser: {e}"))
}

#[cfg(not(any(unix, target_os = "windows")))]
fn launch(_url: &str) -> Result<(), String> {
    Err("Opening another browser is not supported on this platform".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_drm_streaming_hosts() {
        assert!(is_drm_streaming_url("https://www.netflix.com/watch/81234?trackId=1&tctx=0"));
        assert!(is_drm_streaming_url("https://netflix.com/"));
        assert!(is_drm_streaming_url("https://www.primevideo.com/detail/x"));
        assert!(is_drm_streaming_url("https://tv.apple.com/id/show"));
        assert!(!is_drm_streaming_url("https://notnetflix.com/"));
        assert!(!is_drm_streaming_url("https://netflix.com.evil.example/"));
        assert!(!is_drm_streaming_url("https://www.youtube.com/watch?v=1"));
        assert!(!is_drm_streaming_url("ixo://settings"));
        assert!(!is_drm_streaming_url("https://user@evil.example/?netflix.com"));
    }

    #[test]
    fn only_plain_http_urls_are_handed_off() {
        assert!(is_handoff_safe_url("https://www.netflix.com/watch/1?a=1&b=2"));
        assert!(!is_handoff_safe_url("file:///etc/passwd"));
        assert!(!is_handoff_safe_url("javascript:alert(1)"));
        assert!(!is_handoff_safe_url("https://a b.com/"));
        assert!(!is_handoff_safe_url("https://x.com/\"--flag"));
        assert!(!is_handoff_safe_url("https:///nohost"));
    }
}

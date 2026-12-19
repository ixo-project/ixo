use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};

use crate::config::SearchEngineEntry;
use crate::engine::CefTabHandle;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationAction {
    LoadUrl(String),
    Reload,
    Back,
    Forward,
    Stop,
}

/// Normalizes user input into a valid URL or search engine query.
///
/// If the input is already a complete URL or resembles a domain name (e.g. `github.com`),
/// it is formatted into an HTTP/HTTPS URL. Otherwise, it is encoded as a search query.
pub fn normalize_url(input: &str, search_template: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return "about:blank".to_string();
    }

    // Direct protocol matches
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("file://")
        || trimmed.starts_with("about:")
        || trimmed.starts_with("ixo://")
        || trimmed.starts_with("chrome-extension://")
    {
        return trimmed.to_string();
    }

    // Localhost special casing
    if trimmed.starts_with("localhost") || trimmed.starts_with("127.0.0.1") {
        return format!("http://{}", trimmed);
    }

    // Check if input looks like a domain name (contains dot, no spaces)
    let has_whitespace = trimmed.chars().any(char::is_whitespace);
    let parts: Vec<&str> = trimmed.split('/').collect();
    let host_candidate = parts.first().copied().unwrap_or("");

    if !has_whitespace && host_candidate.contains('.') && host_candidate.len() > 3 {
        return format!("https://{}", trimmed);
    }

    // Fall back to search engine query
    let encoded_query = utf8_percent_encode(trimmed, NON_ALPHANUMERIC).to_string();
    if search_template.contains("{}") {
        search_template.replace("{}", &encoded_query)
    } else {
        format!("{}/?q={}", search_template.trim_end_matches('/'), encoded_query)
    }
}

/// Resolves `@keyword query` shortcuts against enabled search engines and optionally upgrades
/// external `http://` URLs to `https://` when HTTPS-Only Mode is active.
pub fn resolve_url_with_engines(
    input: &str,
    default_template: &str,
    engines: &[SearchEngineEntry],
    https_only: bool,
) -> String {
    let trimmed = input.trim();
    if let Some((kw, rest)) = trimmed.split_once(char::is_whitespace) {
        let kw_l = kw.to_lowercase();
        let query = rest.trim();
        if !query.is_empty() {
            if let Some(engine) = engines
                .iter()
                .find(|e| e.enabled && e.keyword.eq_ignore_ascii_case(&kw_l))
            {
                let encoded = utf8_percent_encode(query, NON_ALPHANUMERIC).to_string();
                let target = if engine.url_template.contains("{}") {
                    engine.url_template.replace("{}", &encoded)
                } else {
                    format!("{}/?q={}", engine.url_template.trim_end_matches('/'), encoded)
                };
                return apply_https_only(target, https_only);
            }
        }
    }

    let resolved = normalize_url(trimmed, default_template);
    apply_https_only(resolved, https_only)
}

fn apply_https_only(url: String, https_only: bool) -> String {
    if !https_only {
        return url;
    }
    if let Some(rest) = url.strip_prefix("http://") {
        let host = rest.split(['/', ':', '?']).next().unwrap_or("").to_lowercase();
        let is_local = host == "localhost"
            || host.starts_with("127.")
            || host.starts_with("192.168.")
            || host.starts_with("10.")
            || host == "[::1]";
        if !is_local {
            return format!("https://{}", rest);
        }
    }
    url
}

/// Executes a navigation action on an active CEF browser tab handle.
pub fn execute_navigation(
    webview: &CefTabHandle,
    action: &NavigationAction,
) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        NavigationAction::LoadUrl(url) => {
            webview.load_url(url);
        }
        NavigationAction::Reload => {
            webview.reload();
        }
        NavigationAction::Back => {
            webview.go_back();
        }
        NavigationAction::Forward => {
            webview.go_forward();
        }
        NavigationAction::Stop => {
            webview.stop();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUCKDUCKGO: &str = "https://duckduckgo.com/?q={}";

    #[test]
    fn test_direct_url_preserved() {
        assert_eq!(
            normalize_url("https://github.com/ryhndastra", DUCKDUCKGO),
            "https://github.com/ryhndastra"
        );
        assert_eq!(
            normalize_url("http://insecure.example.com", DUCKDUCKGO),
            "http://insecure.example.com"
        );
        assert_eq!(
            normalize_url("ixo://start", DUCKDUCKGO),
            "ixo://start"
        );
    }

    #[test]
    fn test_domain_names_auto_prefix_https() {
        assert_eq!(
            normalize_url("github.com", DUCKDUCKGO),
            "https://github.com"
        );
        assert_eq!(
            normalize_url("crates.io/crates/wry", DUCKDUCKGO),
            "https://crates.io/crates/wry"
        );
    }

    #[test]
    fn test_resolve_url_with_engines_and_https_only() {
        let engines = crate::config::default_search_engines();
        assert_eq!(
            resolve_url_with_engines("@google rust lang", DUCKDUCKGO, &engines, true),
            "https://www.google.com/search?q=rust%20lang"
        );
        assert_eq!(
            resolve_url_with_engines("http://example.com/docs", DUCKDUCKGO, &engines, true),
            "https://example.com/docs"
        );
        assert_eq!(
            resolve_url_with_engines("http://localhost:8000/login", DUCKDUCKGO, &engines, true),
            "http://localhost:8000/login"
        );
    }

    #[test]
    fn test_localhost_uses_http() {
        assert_eq!(
            normalize_url("localhost:3000", DUCKDUCKGO),
            "http://localhost:3000"
        );
        assert_eq!(
            normalize_url("127.0.0.1:8080/api", DUCKDUCKGO),
            "http://127.0.0.1:8080/api"
        );
    }

    #[test]
    fn test_search_queries_encoded() {
        assert_eq!(
            normalize_url("rust async await", DUCKDUCKGO),
            "https://duckduckgo.com/?q=rust%20async%20await"
        );
        assert_eq!(
            normalize_url("how to use wry?", DUCKDUCKGO),
            "https://duckduckgo.com/?q=how%20to%20use%20wry%3F"
        );
    }

    #[test]
    fn test_empty_input_defaults_to_blank() {
        assert_eq!(normalize_url("", DUCKDUCKGO), "about:blank");
        assert_eq!(
            normalize_url("chrome-extension://abc/popup.html", DUCKDUCKGO),
            "chrome-extension://abc/popup.html"
        );
        assert_eq!(normalize_url("   ", DUCKDUCKGO), "about:blank");
    }
}

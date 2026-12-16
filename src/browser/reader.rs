use std::fs;
use std::path::PathBuf;

use crate::storage::data_dir;

pub fn scratchpad_path() -> PathBuf {
    data_dir().join("scratchpad.md")
}

pub fn load_scratchpad() -> String {
    fs::read_to_string(scratchpad_path()).unwrap_or_default()
}

pub fn save_scratchpad(content: &str) {
    let path = scratchpad_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, content);
}

pub fn format_page_clip(title: &str, url: &str) -> String {
    let clean_title = title.trim();
    let clean_url = url.trim();
    if clean_url.is_empty() {
        return String::new();
    }
    if clean_title.is_empty() || clean_title == clean_url {
        format!("- {clean_url}\n")
    } else {
        format!("- [{clean_title}]({clean_url})\n")
    }
}

pub fn format_selection_clip(selection: &str, title: &str, url: &str) -> String {
    let clean_sel = selection.trim();
    if clean_sel.is_empty() {
        return format_page_clip(title, url);
    }
    let quoted = clean_sel
        .lines()
        .map(|l| format!("> {}", l.trim()))
        .collect::<Vec<_>>()
        .join("\n");
    let clean_url = url.trim();
    let clean_title = title.trim();
    if clean_url.is_empty() {
        format!("{quoted}\n\n")
    } else if clean_title.is_empty() {
        format!("{quoted}\n— {clean_url}\n\n")
    } else {
        format!("{quoted}\n— [{clean_title}]({clean_url})\n\n")
    }
}

/// Returns `true` only for HTTP(S) pages that look like readable articles or documentation,
/// excluding internal pages, search results, root web-app homepages, chat/messaging apps,
/// video/streaming apps, social feeds, email, maps, and interactive web tools.
pub fn is_reader_eligible_url(url: &str) -> bool {
    let u = url.trim();
    let rest = if let Some(r) = u.strip_prefix("https://") {
        r
    } else if let Some(r) = u.strip_prefix("http://") {
        r
    } else {
        return false;
    };
    let (host_port, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let host = host_port
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host.is_empty() || host == "localhost" || host == "127.0.0.1" {
        return false;
    }

    let (path, query) = match path_and_query.find('?') {
        Some(idx) => (&path_and_query[..idx], &path_and_query[idx + 1..]),
        None => (path_and_query, ""),
    };
    let path_lower = path.to_ascii_lowercase();
    let query_lower = query.to_ascii_lowercase();

    // Reject search result pages across all engines
    if path_lower == "/search"
        || path_lower.starts_with("/search/")
        || path_lower == "/results"
        || query_lower.starts_with("q=")
        || query_lower.contains("&q=")
        || query_lower.starts_with("search_query=")
        || query_lower.contains("&search_query=")
    {
        return false;
    }

    // Reject root homepages with no article/doc path (e.g. https://site.com/)
    let trimmed_path = path_lower.trim_matches('/');
    if trimmed_path.is_empty() {
        return false;
    }

    // Reject interactive web-app hosts (messaging, video, social, mail, design, maps, meetings)
    const NON_ARTICLE_DOMAINS: &[&str] = &[
        "whatsapp.com",
        "telegram.org",
        "discord.com",
        "slack.com",
        "youtube.com",
        "youtu.be",
        "twitch.tv",
        "netflix.com",
        "spotify.com",
        "music.youtube.com",
        "instagram.com",
        "tiktok.com",
        "facebook.com",
        "messenger.com",
        "x.com",
        "twitter.com",
        "mail.google.com",
        "outlook.live.com",
        "outlook.office.com",
        "maps.google.com",
        "drive.google.com",
        "docs.google.com",
        "sheets.google.com",
        "meet.google.com",
        "figma.com",
        "canva.com",
        "notion.so",
        "linear.app",
        "trello.com",
        "miro.com",
        "excalidraw.com",
        "chatgpt.com",
        "claude.ai",
        "gemini.google.com",
        "perplexity.ai",
    ];
    for blocked in NON_ARTICLE_DOMAINS {
        if host == *blocked || host.ends_with(&format!(".{blocked}")) {
            return false;
        }
    }
    true
}

/// Returns a self-contained JavaScript snippet that toggles Ixo's built-in
/// distraction-free Reader Mode overlay on the active document (0 MB extra process RAM).
pub fn build_reader_toggle_js(default_dark: bool) -> String {
    let init_theme = if default_dark { "dark" } else { "light" };
    format!(
        r##"(function() {{
  var ID = '__ixo_reader_overlay';
  var existing = document.getElementById(ID);
  if (existing) {{
    existing.remove();
    document.documentElement.style.overflow = document.documentElement.dataset.ixoPrevOverflow || '';
    delete document.documentElement.dataset.ixoPrevOverflow;
    return;
  }}

  function pickContent() {{
    var selectors = ['article', 'main', '[role="main"]', '.post-content', '.article-content', '.entry-content', '#content', '.content'];
    for (var i = 0; i < selectors.length; i++) {{
      var el = document.querySelector(selectors[i]);
      if (el && (el.innerText || '').trim().length > 260) return el;
    }}
    var best = document.body;
    var bestScore = 0;
    var nodes = document.querySelectorAll('section, div');
    for (var j = 0; j < nodes.length && j < 400; j++) {{
      var n = nodes[j];
      var ps = n.querySelectorAll('p');
      if (ps.length < 2) continue;
      var len = 0;
      for (var k = 0; k < ps.length; k++) len += (ps[k].innerText || '').trim().length;
      if (len > bestScore) {{ bestScore = len; best = n; }}
    }}
    return best || document.body;
  }}

  var root = pickContent();
  var clone = root.cloneNode(true);
  var junk = clone.querySelectorAll('script,style,noscript,iframe,nav,footer,aside,form,button,input,select,textarea,svg,[aria-hidden="true"],.ad,.ads,.advertisement,.social-share,.comments,#comments');
  for (var i = 0; i < junk.length; i++) junk[i].remove();

  var title = (document.querySelector('h1') && document.querySelector('h1').innerText.trim()) || document.title || location.hostname;
  var textLen = (clone.innerText || '').trim().split(/\s+/).filter(Boolean).length;
  if (textLen < 80) {{
    var toast = document.createElement('div');
    toast.textContent = 'Reader Mode works best on article pages';
    toast.style.cssText = 'position:fixed;bottom:24px;left:50%;transform:translateX(-50%);z-index:2147483647;background:#181b22;color:#e5e7eb;border:1px solid #3f3f46;border-radius:10px;padding:8px 16px;font:13px Inter,system-ui,sans-serif;box-shadow:0 8px 24px rgba(0,0,0,0.4);';
    document.documentElement.appendChild(toast);
    setTimeout(function() {{ toast.remove(); }}, 2200);
    return;
  }}
  var mins = Math.max(1, Math.round(textLen / 220));
  var domain = location.hostname.replace(/^www\./, '');

  var prefs = {{ theme: '{init_theme}', size: 19, font: 'serif' }};
  try {{
    var saved = JSON.parse(localStorage.getItem('__ixo_reader_prefs') || 'null');
    if (saved) {{
      if (saved.theme) prefs.theme = saved.theme;
      if (saved.size) prefs.size = saved.size;
      if (saved.font) prefs.font = saved.font;
    }}
  }} catch (e) {{}}

  var themes = {{
    dark:  {{ bg: '#111318', fg: '#e5e7eb', muted: '#9ca3af', bar: '#181b22', border: '#272b36', link: '#fb923c', code: '#1c2029' }},
    sepia: {{ bg: '#f5efe0', fg: '#2f271e', muted: '#6e5f4f', bar: '#ebe2ce', border: '#d8ccb2', link: '#b45309', code: '#eae0ca' }},
    light: {{ bg: '#ffffff', fg: '#18181b', muted: '#71717a', bar: '#f4f4f5', border: '#e4e4e7', link: '#ea580c', code: '#f4f4f5' }}
  }};

  document.documentElement.dataset.ixoPrevOverflow = document.documentElement.style.overflow || '';
  document.documentElement.style.overflow = 'hidden';

  var host = document.createElement('div');
  host.id = ID;
  host.style.cssText = 'position:fixed;inset:0;z-index:2147483647;overflow-y:auto;box-sizing:border-box;';

  var styleEl = document.createElement('style');
  host.appendChild(styleEl);

  var bar = document.createElement('div');
  bar.className = 'ixo-r-bar';
  bar.innerHTML =
    '<div class="ixo-r-bar-in">' +
      '<span class="ixo-r-meta">' + domain + ' · ' + mins + ' min read</span>' +
      '<div class="ixo-r-ctrl">' +
        '<button data-act="size-dec" title="Smaller text">A-</button>' +
        '<button data-act="size-inc" title="Larger text">A+</button>' +
        '<button data-act="font" title="Toggle Serif / Sans">Aa</button>' +
        '<button data-theme="dark">Dark</button>' +
        '<button data-theme="sepia">Sepia</button>' +
        '<button data-theme="light">Light</button>' +
        '<button data-act="close" class="ixo-r-close">Exit</button>' +
      '</div>' +
    '</div>';

  var article = document.createElement('article');
  article.className = 'ixo-r-article';
  var h1 = document.createElement('h1');
  h1.className = 'ixo-r-title';
  h1.textContent = title;
  article.appendChild(h1);

  var bodyWrap = document.createElement('div');
  bodyWrap.className = 'ixo-r-body';
  bodyWrap.innerHTML = clone.innerHTML;
  article.appendChild(bodyWrap);

  host.appendChild(bar);
  host.appendChild(article);
  document.documentElement.appendChild(host);

  function applyTheme() {{
    var t = themes[prefs.theme] || themes.dark;
    var fam = prefs.font === 'sans'
      ? 'Inter, system-ui, -apple-system, sans-serif'
      : 'Georgia, "Charter", "Iowan Old Style", Cambria, serif';
    styleEl.textContent =
      '#' + ID + '{{background:' + t.bg + ';color:' + t.fg + ';font-family:' + fam + ';}}' +
      '#' + ID + ' .ixo-r-bar{{position:sticky;top:0;z-index:10;background:' + t.bar + ';border-bottom:1px solid ' + t.border + ';padding:10px 20px;font-family:Inter,system-ui,sans-serif;}}' +
      '#' + ID + ' .ixo-r-bar-in{{max-width:740px;margin:0 auto;display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap;}}' +
      '#' + ID + ' .ixo-r-meta{{font-size:12px;color:' + t.muted + ';}}' +
      '#' + ID + ' .ixo-r-ctrl{{display:flex;align-items:center;gap:6px;}}' +
      '#' + ID + ' .ixo-r-ctrl button{{background:transparent;color:' + t.fg + ';border:1px solid ' + t.border + ';border-radius:7px;padding:4px 9px;font-size:12px;cursor:pointer;}}' +
      '#' + ID + ' .ixo-r-ctrl button.active{{border-color:' + t.link + ';color:' + t.link + ';}}' +
      '#' + ID + ' .ixo-r-ctrl button.ixo-r-close{{background:' + t.link + ';color:#fff;border-color:' + t.link + ';font-weight:600;}}' +
      '#' + ID + ' .ixo-r-article{{max-width:720px;margin:38px auto 90px;padding:0 24px;font-size:' + prefs.size + 'px;line-height:1.78;}}' +
      '#' + ID + ' .ixo-r-title{{font-size:1.85em;line-height:1.25;margin:0 0 24px;font-weight:700;}}' +
      '#' + ID + ' .ixo-r-body img{{max-width:100%;height:auto;border-radius:10px;margin:18px 0;display:block;}}' +
      '#' + ID + ' .ixo-r-body a{{color:' + t.link + ';text-decoration:underline;}}' +
      '#' + ID + ' .ixo-r-body p{{margin:0 0 1.15em;}}' +
      '#' + ID + ' .ixo-r-body h1,#' + ID + ' .ixo-r-body h2,#' + ID + ' .ixo-r-body h3{{line-height:1.35;margin:1.5em 0 0.6em;}}' +
      '#' + ID + ' .ixo-r-body blockquote{{border-left:3px solid ' + t.link + ';margin:1.2em 0;padding:4px 16px;color:' + t.muted + ';}}' +
      '#' + ID + ' .ixo-r-body pre,#' + ID + ' .ixo-r-body code{{background:' + t.code + ';border-radius:6px;font-family:ui-monospace,SFMono-Regular,monospace;font-size:0.86em;}}' +
      '#' + ID + ' .ixo-r-body pre{{padding:14px;overflow-x:auto;}}';
    var btns = bar.querySelectorAll('button[data-theme]');
    for (var i = 0; i < btns.length; i++) {{
      btns[i].classList.toggle('active', btns[i].getAttribute('data-theme') === prefs.theme);
    }}
    try {{ localStorage.setItem('__ixo_reader_prefs', JSON.stringify(prefs)); }} catch (e) {{}}
  }}

  bar.addEventListener('click', function(ev) {{
    var b = ev.target.closest('button');
    if (!b) return;
    var act = b.getAttribute('data-act');
    var th = b.getAttribute('data-theme');
    if (th) {{ prefs.theme = th; applyTheme(); return; }}
    if (act === 'size-dec') {{ prefs.size = Math.max(15, prefs.size - 2); applyTheme(); }}
    else if (act === 'size-inc') {{ prefs.size = Math.min(26, prefs.size + 2); applyTheme(); }}
    else if (act === 'font') {{ prefs.font = prefs.font === 'serif' ? 'sans' : 'serif'; applyTheme(); }}
    else if (act === 'close') {{
      host.remove();
      document.documentElement.style.overflow = document.documentElement.dataset.ixoPrevOverflow || '';
      delete document.documentElement.dataset.ixoPrevOverflow;
    }}
  }});

  function onKey(ev) {{
    if (ev.key === 'Escape' && document.getElementById(ID)) {{
      host.remove();
      document.documentElement.style.overflow = document.documentElement.dataset.ixoPrevOverflow || '';
      delete document.documentElement.dataset.ixoPrevOverflow;
      window.removeEventListener('keydown', onKey);
    }}
  }}
  window.addEventListener('keydown', onKey);
  applyTheme();
}})();"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_page_clip() {
        assert_eq!(
            format_page_clip("Rust Docs", "https://doc.rust-lang.org/"),
            "- [Rust Docs](https://doc.rust-lang.org/)\n"
        );
        assert_eq!(
            format_page_clip("", "https://example.com"),
            "- https://example.com\n"
        );
        assert_eq!(format_page_clip("No URL", "   "), "");
    }

    #[test]
    fn test_reader_toggle_js_contains_themes_and_id() {
        let js_dark = build_reader_toggle_js(true);
        assert!(js_dark.contains("__ixo_reader_overlay"));
        assert!(js_dark.contains("theme: 'dark'"));
        assert!(js_dark.contains("sepia"));
        let js_light = build_reader_toggle_js(false);
        assert!(js_light.contains("theme: 'light'"));
    }

    #[test]
    fn test_reader_mode_url_boundaries() {
        assert!(is_reader_eligible_url("https://doc.rust-lang.org/book/ch01-01-installation.html"));
        assert!(is_reader_eligible_url("https://en.wikipedia.org/wiki/Rust_(programming_language)"));
        assert!(!is_reader_eligible_url("ixo://start"));
        assert!(!is_reader_eligible_url("https://example.com/"));
        assert!(!is_reader_eligible_url("https://duckduckgo.com/?q=rust"));
        assert!(!is_reader_eligible_url("https://www.google.com/search?q=ixo"));
        assert!(!is_reader_eligible_url("https://web.whatsapp.com/"));
        assert!(!is_reader_eligible_url("https://www.youtube.com/watch?v=123"));
    }

    #[test]
    fn test_format_selection_clip() {
        let out = format_selection_clip("Hello world", "Docs", "https://example.com/docs");
        assert!(out.starts_with("> Hello world\n"));
        assert!(out.contains("[Docs](https://example.com/docs)"));
    }
}

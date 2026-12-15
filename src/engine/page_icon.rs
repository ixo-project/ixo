fn tag_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{name}=");
    let mut from = 0;
    while let Some(rel) = lower[from..].find(&needle) {
        let at = from + rel;
        let boundary = at == 0 || lower.as_bytes()[at - 1].is_ascii_whitespace();
        if boundary {
            let rest = &tag[at + needle.len()..];
            let value = match rest.chars().next()? {
                quote @ ('"' | '\'') => rest[1..].split(quote).next()?,
                _ => rest
                    .split(|c: char| c.is_ascii_whitespace() || c == '>')
                    .next()?,
            };
            return Some(value.replace("&amp;", "&"));
        }
        from = at + needle.len();
    }
    None
}

fn declared_size(sizes: Option<&str>) -> i32 {
    sizes
        .and_then(|s| s.split('x').next())
        .and_then(|n| n.trim().parse::<i32>().ok())
        .unwrap_or(32)
}

fn resolve_href(href: &str, page_url: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty() {
        return None;
    }
    if href.starts_with("http://") || href.starts_with("https://") || href.starts_with("data:image/")
    {
        return Some(href.to_string());
    }
    let (scheme, rest) = page_url.split_once("://")?;
    let authority_end = rest.find('/').unwrap_or(rest.len());
    let origin = format!("{scheme}://{}", &rest[..authority_end]);
    if let Some(stripped) = href.strip_prefix("//") {
        return Some(format!("{scheme}://{stripped}"));
    }
    if href.starts_with('/') {
        return Some(format!("{origin}{href}"));
    }
    let path = rest[authority_end..]
        .split(['?', '#'])
        .next()
        .unwrap_or("");
    let dir = match path.rfind('/') {
        Some(i) => &path[..=i],
        None => "/",
    };
    Some(format!("{origin}{dir}{href}"))
}

pub fn pick_icon_href(html: &str, page_url: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut best: Option<(i32, String)> = None;
    let mut cursor = 0;
    while let Some(rel) = lower[cursor..].find("<link") {
        let start = cursor + rel;
        let end = lower[start..].find('>').map(|i| start + i)?;
        let tag = &html[start..end];
        cursor = end;
        let is_icon = tag_attr(tag, "rel")
            .map(|r| {
                r.to_ascii_lowercase()
                    .split_ascii_whitespace()
                    .any(|token| token == "icon")
            })
            .unwrap_or(false);
        if !is_icon {
            continue;
        }
        let Some(href) = tag_attr(tag, "href").and_then(|h| resolve_href(&h, page_url)) else {
            continue;
        };
        let distance = (declared_size(tag_attr(tag, "sizes").as_deref()) - 32).abs();
        if best.as_ref().map_or(true, |(d, _)| distance < *d) {
            best = Some((distance, href));
        }
    }
    best.map(|(_, href)| href)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_closest_icon_and_skips_apple_touch() {
        let html = r#"<head><link rel="apple-touch-icon" href="/a.png">
            <link rel="shortcut icon" sizes="16x16" href="/small.png">
            <link rel="icon" sizes="32x32" href="big.png"></head>"#;
        assert_eq!(
            pick_icon_href(html, "https://example.com/dir/page").as_deref(),
            Some("https://example.com/dir/big.png")
        );
    }

    #[test]
    fn resolves_absolute_and_protocol_relative() {
        let html = r#"<link href="//cdn.example.com/i.webp" rel=icon>"#;
        assert_eq!(
            pick_icon_href(html, "https://example.com/").as_deref(),
            Some("https://cdn.example.com/i.webp")
        );
    }

    #[test]
    fn returns_none_without_icon() {
        assert!(pick_icon_href("<link rel=\"stylesheet\" href=\"/a.css\">", "https://x.io/").is_none());
    }
}

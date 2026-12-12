pub const SHOCLAW_GTK_CSS: &str = r#"
* {
    outline-style: none;
}

.shoclaw-shell {
    background-color: #101116;
    color: #f4f4f5;
}

.shoclaw-topbar {
    background-color: #0d0e13;
    border-bottom: 1px solid rgba(255, 255, 255, 0.07);
    padding: 3px 6px;
    min-height: 0;
}

.shoclaw-topbar-url {
    background-color: #191b23;
    background-image: none;
    color: #e4e4e7;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 7px;
    padding: 2px 10px;
    min-height: 24px;
    font-size: 12px;
    box-shadow: none;
    transition: all 150ms ease;
}

.shoclaw-topbar-url:hover {
    background-color: #212430;
    border-color: rgba(255, 255, 255, 0.16);
}

.shoclaw-topbar-url:focus {
    border-color: rgba(249, 115, 22, 0.78);
    background-color: #232734;
    color: #ffffff;
    box-shadow: 0 0 0 2px rgba(249, 115, 22, 0.18);
}

.shoclaw-win-btn {
    background-color: transparent;
    background-image: none;
    color: #9ca3af;
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 2px 7px;
    min-height: 22px;
    min-width: 24px;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-win-btn:hover {
    background-color: rgba(255, 255, 255, 0.12);
    border-color: rgba(255, 255, 255, 0.08);
    color: #ffffff;
}

.shoclaw-win-btn:active {
    background-color: rgba(255, 255, 255, 0.18);
}

.shoclaw-win-close:hover {
    background-color: #dc2626;
    border-color: #ef4444;
    color: #ffffff;
}

paned > separator {
    background-color: rgba(255, 255, 255, 0.14);
    min-width: 1px;
    min-height: 1px;
}

paned > separator:hover {
    background-color: rgba(255, 255, 255, 0.30);
}

.shoclaw-viewport {
    background-color: #14151a;
}

.shoclaw-sidebar {
    background-color: #0d0e13;
    border-right: 1px solid rgba(255, 255, 255, 0.06);
    color: #e4e4e7;
}

.shoclaw-icon-btn {
    background-color: transparent;
    background-image: none;
    color: #9ca3af;
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 2px 5px;
    min-height: 22px;
    min-width: 22px;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-icon-btn:hover {
    background-color: rgba(255, 255, 255, 0.11);
    border-color: rgba(255, 255, 255, 0.09);
    color: #ffffff;
}

.shoclaw-icon-btn:active {
    background-color: rgba(255, 255, 255, 0.18);
}

.shoclaw-tab-row {
    background-color: transparent;
    border-radius: 8px;
    border: 1px solid transparent;
    padding: 2px 3px;
    transition: all 140ms ease;
}

.shoclaw-tab-row.is-hovered {
    background-color: #1f2330;
    border-color: rgba(255, 255, 255, 0.12);
}

.shoclaw-tab-row-active {
    background-color: #1e212c;
    border: 1px solid rgba(249, 115, 22, 0.55);
    border-radius: 8px;
    padding: 2px 3px;
    transition: all 140ms ease;
}

.shoclaw-tab-row-active.is-hovered {
    background-color: #272b3b;
    border-color: rgba(249, 115, 22, 0.80);
}

.shoclaw-tab-btn {
    background-color: transparent;
    background-image: none;
    border: none;
    border-radius: 6px;
    box-shadow: none;
    color: #e4e4e7;
    font-size: 12.5px;
    padding: 4px 5px;
    transition: all 140ms ease;
}

.shoclaw-tab-btn:hover {
    color: #ffffff;
}

.shoclaw-tab-sleeping {
    color: #71717a;
}

.shoclaw-tab-close {
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    color: #9ca3af;
    min-width: 20px;
    min-height: 20px;
    padding: 2px;
    border-radius: 6px;
    transition: all 130ms ease;
}

.shoclaw-tab-close:hover {
    background-color: rgba(255, 255, 255, 0.16);
    color: #ffffff;
}

button.shoclaw-pinned-pill {
    background-color: transparent;
    background-image: none;
    border: 1px solid transparent;
    border-radius: 8px;
    min-height: 30px;
    padding: 4px 8px;
    box-shadow: none;
    transition: all 140ms ease;
}

button.shoclaw-pinned-pill:hover {
    background-color: rgba(255, 255, 255, 0.09);
    border-color: rgba(255, 255, 255, 0.14);
}

button.shoclaw-pinned-pill-active {
    background-color: #1e212c;
    border: 1.5px solid #f97316;
}

button.shoclaw-pinned-circle {
    background-color: transparent;
    background-image: none;
    border: 1px solid transparent;
    border-radius: 8px;
    min-width: 32px;
    min-height: 32px;
    padding: 4px;
    box-shadow: none;
    transition: all 140ms ease;
}

button.shoclaw-pinned-circle:hover {
    background-color: rgba(255, 255, 255, 0.09);
    border-color: rgba(255, 255, 255, 0.14);
}

button.shoclaw-pinned-circle-active {
    background-color: #1e212c;
    border: 1.5px solid #f97316;
    border-radius: 8px;
}

.shoclaw-pinned-divider {
    background-color: #f97316;
    min-height: 2px;
    border-radius: 2px;
    margin: 4px 6px;
}

.shoclaw-resizer {
    background-color: transparent;
    min-width: 4px;
    transition: background-color 140ms ease;
}

.shoclaw-resizer:hover {
    background-color: rgba(249, 115, 22, 0.55);
}

.shoclaw-dl-active {
    background-color: rgba(249, 115, 22, 0.20);
    border-color: rgba(249, 115, 22, 0.55);
    color: #fb923c;
}

.shoclaw-progress trough {
    background-color: rgba(255, 255, 255, 0.08);
    border-radius: 9999px;
    min-height: 5px;
}

.shoclaw-progress progress {
    background-color: #f97316;
    border-radius: 9999px;
    min-height: 5px;
}

.shoclaw-rdm-bar {
    background-color: #101218;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    padding: 4px 10px;
}

.shoclaw-rdm-active {
    border: 1px solid rgba(249, 115, 22, 0.55);
    box-shadow: 0 12px 36px rgba(0, 0, 0, 0.6);
}

.shoclaw-devtools {
    background-color: #0e1016;
    border-top: 1px solid rgba(255, 255, 255, 0.14);
    color: #e4e4e7;
}

button.shoclaw-dt-node {
    background-color: transparent;
    background-image: none;
    color: #cbd5e1;
    border: none;
    border-radius: 4px;
    padding: 2px 6px;
    font-family: monospace;
    font-size: 12px;
    box-shadow: none;
    transition: background-color 100ms ease;
}

button.shoclaw-dt-node:hover {
    background-color: rgba(255, 255, 255, 0.09);
    color: #ffffff;
}

.shoclaw-devtools-header {
    background-color: #13151d;
    border-bottom: 1px solid rgba(255, 255, 255, 0.07);
    padding: 3px 8px;
}

button.shoclaw-dt-tab {
    background-color: transparent;
    background-image: none;
    color: #8b90a0;
    border: none;
    border-bottom: 2px solid transparent;
    border-radius: 0;
    padding: 4px 10px;
    font-size: 12px;
    font-weight: 500;
    box-shadow: none;
    transition: all 130ms ease;
}

button.shoclaw-dt-tab:hover {
    color: #f4f4f5;
    background-color: rgba(255, 255, 255, 0.05);
}

button.shoclaw-dt-tab-active {
    color: #f97316;
    border-bottom: 2px solid #f97316;
}

.shoclaw-dt-repl {
    background-color: #13151d;
    border-top: 1px solid rgba(255, 255, 255, 0.07);
    padding: 2px 8px;
}

.shoclaw-dt-prompt {
    color: #f97316;
    font-weight: 700;
}

.shoclaw-dt-text {
    background-color: #0e1016;
    color: #d4d4d8;
    font-size: 12px;
    padding: 8px;
}

.shoclaw-dt-log {
    color: #e4e4e7;
    font-family: monospace;
    font-size: 12px;
}

.shoclaw-dt-res {
    color: #38bdf8;
    font-family: monospace;
    font-size: 12px;
}

.shoclaw-dt-warn {
    color: #fbbf24;
    font-family: monospace;
    font-size: 12px;
}

.shoclaw-dt-err {
    color: #f87171;
    font-family: monospace;
    font-size: 12px;
}

.shoclaw-newtab-btn {
    background-color: transparent;
    background-image: none;
    color: #9ca3af;
    border: 1px solid transparent;
    border-radius: 8px;
    padding: 6px 8px;
    font-size: 12.5px;
    font-weight: 500;
    box-shadow: none;
    transition: all 150ms ease;
}

.shoclaw-newtab-btn:hover {
    background-color: rgba(255, 255, 255, 0.10);
    border-color: rgba(255, 255, 255, 0.10);
    color: #ffffff;
}

.shoclaw-newtab-btn:active {
    background-color: rgba(255, 255, 255, 0.16);
}

.shoclaw-startpage {
    background-color: #14151a;
    color: #f4f4f5;
}

.shoclaw-brand-hero {
    color: #f4f4f5;
    font-size: 32px;
    font-weight: 700;
}

.shoclaw-omnibar-box {
    background-color: #1f212a;
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 9999px;
    padding: 6px 16px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.28);
    transition: all 160ms ease;
}

.shoclaw-omnibar-box:hover {
    background-color: #252834;
    border-color: rgba(255, 255, 255, 0.19);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.36);
}

.shoclaw-omnibar-box:focus-within {
    border-color: rgba(249, 115, 22, 0.78);
    background-color: #262a37;
    box-shadow: 0 0 0 3px rgba(249, 115, 22, 0.18), 0 12px 30px rgba(0, 0, 0, 0.40);
}

.shoclaw-omnibar {
    background-color: transparent;
    background-image: none;
    color: #f4f4f5;
    border: none;
    padding: 6px 4px;
    font-size: 14px;
    box-shadow: none;
}

.shoclaw-shortcut-btn {
    background-color: #1e2029;
    background-image: none;
    color: #d4d4d8;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 14px;
    min-width: 68px;
    min-height: 68px;
    padding: 12px;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.22);
    transition: all 160ms ease;
}

.shoclaw-shortcut-btn:hover {
    background-color: #292d3b;
    border-color: rgba(255, 255, 255, 0.24);
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.36);
    color: #ffffff;
}

.shoclaw-shortcut-btn:active {
    background-color: #303546;
}

.shoclaw-shortcut-label {
    color: #b4b8c5;
    font-size: 11.5px;
    font-weight: 500;
    transition: color 140ms ease;
}

.shoclaw-shortcut-menu-btn {
    background-color: #2b2f3e;
    background-image: none;
    color: #e4e4e7;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 9999px;
    min-width: 20px;
    min-height: 20px;
    padding: 0 3px;
    margin: 4px;
    font-size: 11px;
    font-weight: 700;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.45);
    opacity: 0;
    transition: all 140ms ease;
}

.shoclaw-shortcut-menu-btn.is-visible,
.shoclaw-shortcut-menu-btn:hover,
.shoclaw-shortcut-menu-btn:focus {
    opacity: 1;
}

.shoclaw-shortcut-menu-btn:hover {
    background-color: #f97316;
    border-color: #fb923c;
    color: #090a0d;
}

.shoclaw-popover {
    background-color: #1c1e27;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 12px;
    color: #f4f4f5;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.55);
}

button.shoclaw-menu-item {
    background-color: transparent;
    background-image: none;
    color: #e4e4e7;
    border: 1px solid transparent;
    border-radius: 7px;
    padding: 7px 12px;
    font-size: 12.5px;
    box-shadow: none;
    transition: all 130ms ease;
}

button.shoclaw-menu-item:hover {
    background-color: rgba(255, 255, 255, 0.13);
    border-color: rgba(255, 255, 255, 0.08);
    color: #ffffff;
}

button.shoclaw-menu-danger {
    color: #f87171;
}

button.shoclaw-menu-danger:hover {
    background-color: rgba(239, 68, 68, 0.24);
    border-color: rgba(239, 68, 68, 0.35);
    color: #fecaca;
}

.shoclaw-divider {
    background-color: rgba(255, 255, 255, 0.08);
    min-height: 1px;
}

.shoclaw-input {
    background-color: #121319;
    background-image: none;
    color: #f4f4f5;
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 8px;
    padding: 7px 10px;
    font-size: 13px;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-input:hover {
    border-color: rgba(255, 255, 255, 0.22);
}

.shoclaw-input:focus {
    border-color: #f97316;
}

.shoclaw-palette-backdrop {
    background-color: rgba(7, 8, 12, 0.66);
}

.shoclaw-palette-modal {
    background-color: #171922;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 14px;
    color: #f4f4f5;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.72);
}

.shoclaw-palette-header {
    background-color: #1d202b;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 14px 14px 0 0;
    padding: 6px 14px;
}

.shoclaw-palette-entry {
    background-color: transparent;
    background-image: none;
    color: #f4f4f5;
    border: none;
    padding: 10px 8px;
    font-size: 15px;
    box-shadow: none;
}

.shoclaw-palette-list {
    background-color: #171922;
    padding: 6px;
}

.shoclaw-palette-row {
    padding: 9px 12px;
    border-radius: 9px;
    color: #e4e4e7;
    transition: all 120ms ease;
}

.shoclaw-palette-row:hover {
    background-color: rgba(255, 255, 255, 0.08);
}

.shoclaw-palette-row:selected {
    background-color: #272b3b;
    color: #ffffff;
}

.shoclaw-kbd {
    background-color: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 5px;
    color: #b4b8c5;
    font-size: 10.5px;
    padding: 2px 6px;
}

.shoclaw-palette-footer {
    background-color: #12141c;
    border-top: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 0 0 14px 14px;
    color: #71717a;
    font-size: 11px;
    padding: 8px 14px;
}

.shoclaw-settings {
    background-color: #14151a;
    color: #f4f4f5;
}

.shoclaw-settings-rail {
    background-color: #101116;
    border-right: 1px solid rgba(255, 255, 255, 0.07);
}

.shoclaw-settings-heading {
    color: #f4f4f5;
    font-size: 20px;
    font-weight: 600;
}

.shoclaw-settings-section {
    color: #b4b8c5;
    font-size: 12px;
    font-weight: 600;
}

.shoclaw-settings-nav-btn {
    background-color: transparent;
    background-image: none;
    color: #a1a1aa;
    border: 1px solid transparent;
    border-radius: 9px;
    padding: 8px 12px;
    font-size: 13px;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-settings-nav-btn:hover {
    background-color: rgba(255, 255, 255, 0.09);
    color: #ffffff;
}

.shoclaw-settings-nav-active {
    background-color: #222532;
    border: 1px solid rgba(255, 255, 255, 0.14);
    color: #ffffff;
}

.shoclaw-settings-card {
    background-color: #1b1d26;
    border: 1px solid rgba(255, 255, 255, 0.09);
    border-radius: 12px;
    padding: 16px;
}

.shoclaw-muted {
    color: #8b90a0;
    font-size: 12px;
}

.shoclaw-primary-btn {
    background-color: #f97316;
    background-image: none;
    color: #090a0d;
    border: none;
    border-radius: 9px;
    padding: 8px 14px;
    font-weight: 600;
    font-size: 12.5px;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-primary-btn:hover {
    background-color: #fb923c;
}

.shoclaw-secondary-btn {
    background-color: #232633;
    background-image: none;
    color: #e4e4e7;
    border: 1px solid rgba(255, 255, 255, 0.11);
    border-radius: 9px;
    padding: 8px 14px;
    font-weight: 500;
    font-size: 12.5px;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-secondary-btn:hover {
    background-color: #2f3447;
    border-color: rgba(255, 255, 255, 0.22);
    color: #ffffff;
}
"#;

pub const LOGO_PNG_BYTES: &[u8] = include_bytes!("../../assets/logo_128.png");

#[cfg(target_os = "linux")]
pub fn load_logo_pixbuf(size: i32) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    use gtk::gdk_pixbuf::prelude::PixbufLoaderExt;

    let loader = gtk::gdk_pixbuf::PixbufLoader::new();
    loader.set_size(size, size);
    loader.write(LOGO_PNG_BYTES).ok()?;
    loader.close().ok()?;
    loader.pixbuf()
}

#[cfg(target_os = "linux")]
pub fn create_logo_image(size: i32) -> gtk::Image {
    match load_logo_pixbuf(size) {
        Some(pb) => gtk::Image::from_pixbuf(Some(&pb)),
        None => gtk::Image::from_icon_name(Some("web-browser"), gtk::IconSize::Dialog),
    }
}

#[cfg(target_os = "linux")]
pub fn install_global_css() {
    use gtk::prelude::*;

    let provider = gtk::CssProvider::new();
    if let Err(err) = provider.load_from_data(SHOCLAW_GTK_CSS.as_bytes()) {
        eprintln!("[UI Theme] Failed to parse GTK CSS: {}", err);
        return;
    }

    if let Some(screen) = gtk::gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gtk_css_contains_core_selectors() {
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-shell"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-topbar"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-sidebar"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-startpage"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-shortcut-menu-btn"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-settings"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-palette-modal"));
    }

    #[test]
    fn test_embedded_logo_is_valid_png() {
        assert!(LOGO_PNG_BYTES.len() > 100);
        assert_eq!(&LOGO_PNG_BYTES[0..4], b"\x89PNG");
    }
}

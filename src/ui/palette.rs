use crate::tab::TabState;

#[derive(Debug, Clone, Copy)]
pub struct PaletteCommand {
    pub id: &'static str,
    pub title: &'static str,
    pub cmd: &'static str,
    pub shortcut: &'static str,
}

pub const BUILT_IN_COMMANDS: &[PaletteCommand] = &[
    PaletteCommand {
        id: "sleep_all",
        title: "Sleep inactive tabs",
        cmd: "> sleep all",
        shortcut: "Ctrl+H",
    },
    PaletteCommand {
        id: "open_settings",
        title: "Open Settings",
        cmd: "> settings",
        shortcut: "Ctrl+,",
    },
    PaletteCommand {
        id: "toggle_devtools",
        title: "Toggle Developer Tools",
        cmd: "> devtools",
        shortcut: "F12",
    },
    PaletteCommand {
        id: "toggle_responsive",
        title: "Toggle Responsive Design Mode",
        cmd: "> responsive",
        shortcut: "Ctrl+Shift+M",
    },
    PaletteCommand {
        id: "sidebar_expanded",
        title: "Sidebar: Expanded",
        cmd: "> sidebar expanded",
        shortcut: "Ctrl+B",
    },
    PaletteCommand {
        id: "sidebar_compact",
        title: "Sidebar: Compact",
        cmd: "> sidebar compact",
        shortcut: "Ctrl+B",
    },
    PaletteCommand {
        id: "sidebar_hidden",
        title: "Sidebar: Hidden",
        cmd: "> sidebar hidden",
        shortcut: "Ctrl+Shift+B",
    },
    PaletteCommand {
        id: "new_tab",
        title: "New Tab",
        cmd: "> new tab",
        shortcut: "Ctrl+T",
    },
    PaletteCommand {
        id: "close_tab",
        title: "Close Tab",
        cmd: "> close tab",
        shortcut: "Ctrl+W",
    },
    PaletteCommand {
        id: "reload",
        title: "Reload Page",
        cmd: "> reload",
        shortcut: "Ctrl+R",
    },
    PaletteCommand {
        id: "go_back",
        title: "Go Back",
        cmd: "> back",
        shortcut: "Alt+←",
    },
    PaletteCommand {
        id: "go_forward",
        title: "Go Forward",
        cmd: "> forward",
        shortcut: "Alt+→",
    },
    PaletteCommand {
        id: "quit",
        title: "Quit Shoclaw",
        cmd: "> quit",
        shortcut: "",
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteTabInfo {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub state: TabState,
}

#[derive(Debug, Clone)]
pub enum PaletteEntry {
    Tab(PaletteTabInfo),
    Command(&'static PaletteCommand),
    Navigate { input: String, is_url: bool },
}

/// Checks whether user input looks like a URL or domain rather than a search query.
pub fn is_likely_url(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("shoclaw://")
        || trimmed.starts_with("localhost")
        || trimmed.starts_with("127.0.0.1")
    {
        return true;
    }

    let host_part = trimmed.split('/').next().unwrap_or("");
    let host_no_port = host_part.split(':').next().unwrap_or("");
    let segments: Vec<&str> = host_no_port.split('.').collect();
    segments.len() >= 2
        && segments
            .iter()
            .all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

/// Builds matching palette items for tabs, commands (`>`), and direct URL/search navigation.
pub fn build_palette_results(query: &str, tabs: &[PaletteTabInfo]) -> Vec<PaletteEntry> {
    let trimmed = query.trim();
    let mut results = Vec::new();

    if let Some(rest) = trimmed.strip_prefix('>') {
        let needle = rest.trim().to_lowercase();
        for cmd in BUILT_IN_COMMANDS {
            if needle.is_empty()
                || cmd.title.to_lowercase().contains(&needle)
                || cmd.cmd.to_lowercase().contains(&needle)
            {
                results.push(PaletteEntry::Command(cmd));
            }
        }
        return results;
    }

    let needle = trimmed.to_lowercase();
    for tab in tabs {
        if needle.is_empty()
            || tab.title.to_lowercase().contains(&needle)
            || tab.url.to_lowercase().contains(&needle)
        {
            results.push(PaletteEntry::Tab(tab.clone()));
        }
    }

    if !trimmed.is_empty() {
        results.push(PaletteEntry::Navigate {
            input: trimmed.to_string(),
            is_url: is_likely_url(trimmed),
        });
    }

    results
}

#[cfg(target_os = "linux")]
pub struct NativePalette {
    pub backdrop: gtk::EventBox,
    revealer: gtk::Revealer,
    entry: gtk::Entry,
    list_box: gtk::ListBox,
    tabs_cache: std::rc::Rc<std::cell::RefCell<Vec<PaletteTabInfo>>>,
    entries_cache: std::rc::Rc<std::cell::RefCell<Vec<PaletteEntry>>>,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
}

#[cfg(target_os = "linux")]
impl NativePalette {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>) -> Self {
        use crate::browser::AppEvent;
        use crate::ui::theme;
        use gtk::prelude::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        let backdrop = gtk::EventBox::new();
        backdrop.style_context().add_class("shoclaw-palette-backdrop");
        backdrop.set_visible_window(true);
        backdrop.set_hexpand(true);
        backdrop.set_vexpand(true);

        let outer_center = gtk::Box::new(gtk::Orientation::Vertical, 0);
        outer_center.set_halign(gtk::Align::Center);
        outer_center.set_valign(gtk::Align::Start);
        outer_center.set_margin_top(72);

        let revealer = gtk::Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideDown);
        revealer.set_transition_duration(150);
        revealer.set_reveal_child(false);

        let modal_guard = gtk::EventBox::new();
        modal_guard.connect_button_press_event(|_, _| gtk::glib::Propagation::Stop);

        let modal = gtk::Box::new(gtk::Orientation::Vertical, 0);
        modal.style_context().add_class("shoclaw-palette-modal");
        modal.set_size_request(620, -1);

        let header_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        header_row.style_context().add_class("shoclaw-palette-header");
        let logo_img = theme::create_logo_image(18);

        let entry = gtk::Entry::new();
        entry.style_context().add_class("shoclaw-palette-entry");
        entry.set_placeholder_text(Some("Search tabs, enter URL, or type > for commands"));
        entry.set_hexpand(true);

        let esc_kbd = gtk::Label::new(Some("Esc"));
        esc_kbd.style_context().add_class("shoclaw-kbd");

        header_row.pack_start(&logo_img, false, false, 0);
        header_row.pack_start(&entry, true, true, 0);
        header_row.pack_end(&esc_kbd, false, false, 0);

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_max_content_height(360);
        scroll.set_propagate_natural_height(true);

        let list_box = gtk::ListBox::new();
        list_box.style_context().add_class("shoclaw-palette-list");
        list_box.set_selection_mode(gtk::SelectionMode::Single);
        scroll.add(&list_box);

        let footer = gtk::Label::new(Some("↑↓  Navigate    ↵  Open    >  Commands    Esc  Close"));
        footer.style_context().add_class("shoclaw-palette-footer");
        footer.set_xalign(0.0);

        modal.pack_start(&header_row, false, false, 0);
        modal.pack_start(&scroll, true, true, 0);
        modal.pack_end(&footer, false, false, 0);

        modal_guard.add(&modal);
        revealer.add(&modal_guard);
        outer_center.pack_start(&revealer, false, false, 0);
        backdrop.add(&outer_center);

        let tabs_cache: Rc<RefCell<Vec<PaletteTabInfo>>> = Rc::new(RefCell::new(Vec::new()));
        let entries_cache: Rc<RefCell<Vec<PaletteEntry>>> = Rc::new(RefCell::new(Vec::new()));

        let p_bg = proxy.clone();
        backdrop.connect_button_press_event(move |_, _| {
            let _ = p_bg.send_event(AppEvent::ClosePalette);
            gtk::glib::Propagation::Stop
        });

        let lb_changed = list_box.clone();
        let tabs_changed = tabs_cache.clone();
        let entries_changed = entries_cache.clone();
        entry.connect_changed(move |e| {
            let query = e.text().to_string();
            let tabs = tabs_changed.borrow();
            let items = build_palette_results(&query, &tabs);
            Self::populate_list_box(&lb_changed, &items);
            *entries_changed.borrow_mut() = items;
        });

        let entries_act = entries_cache.clone();
        let p_act = proxy.clone();
        list_box.connect_row_activated(move |_, row| {
            let idx = row.index();
            if idx >= 0 {
                if let Some(entry_item) = entries_act.borrow().get(idx as usize) {
                    Self::dispatch_entry(entry_item, &p_act);
                }
            }
        });

        let lb_enter = list_box.clone();
        let entries_enter = entries_cache.clone();
        let p_enter = proxy.clone();
        entry.connect_activate(move |_| {
            let idx = lb_enter
                .selected_row()
                .map(|r| r.index())
                .unwrap_or(0)
                .max(0) as usize;
            if let Some(entry_item) = entries_enter.borrow().get(idx) {
                Self::dispatch_entry(entry_item, &p_enter);
            }
        });

        let lb_keys = list_box.clone();
        let entries_keys = entries_cache.clone();
        let p_keys = proxy.clone();
        entry.connect_key_press_event(move |_, event| {
            use gtk::gdk::keys::constants as keys;
            let keyval = event.keyval();
            let ctrl = event
                .state()
                .contains(gtk::gdk::ModifierType::CONTROL_MASK);

            if keyval == keys::Escape || (ctrl && (keyval == keys::k || keyval == keys::K)) {
                let _ = p_keys.send_event(AppEvent::ClosePalette);
                return gtk::glib::Propagation::Stop;
            }

            let count = entries_keys.borrow().len() as i32;
            if count > 0 && (keyval == keys::Down || keyval == keys::Up) {
                let curr = lb_keys.selected_row().map(|r| r.index()).unwrap_or(0);
                let next = if keyval == keys::Down {
                    (curr + 1) % count
                } else if curr <= 0 {
                    count - 1
                } else {
                    curr - 1
                };
                if let Some(row) = lb_keys.row_at_index(next) {
                    lb_keys.select_row(Some(&row));
                }
                return gtk::glib::Propagation::Stop;
            }

            gtk::glib::Propagation::Proceed
        });

        backdrop.show_all();
        backdrop.set_visible(false);

        Self {
            backdrop,
            revealer,
            entry,
            list_box,
            tabs_cache,
            entries_cache,
            proxy,
        }
    }

    fn populate_list_box(list_box: &gtk::ListBox, items: &[PaletteEntry]) {
        use gtk::prelude::*;

        list_box.foreach(|child| {
            list_box.remove(child);
        });

        for item in items {
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row_box.style_context().add_class("shoclaw-palette-row");

            match item {
                PaletteEntry::Tab(tab) => {
                    let title_lbl = gtk::Label::new(Some(&tab.title));
                    title_lbl.set_xalign(0.0);
                    title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);

                    let url_lbl = gtk::Label::new(Some(&tab.url));
                    url_lbl.style_context().add_class("shoclaw-muted");
                    url_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    url_lbl.set_max_width_chars(28);

                    row_box.pack_start(&title_lbl, true, true, 0);
                    row_box.pack_end(&url_lbl, false, false, 0);

                    if tab.state == TabState::Sleeping {
                        let moon = crate::ui::icons::svg_image(crate::ui::icons::ICON_MOON, 12);
                        row_box.pack_end(&moon, false, false, 0);
                    }
                }
                PaletteEntry::Command(cmd) => {
                    let title_lbl = gtk::Label::new(Some(cmd.title));
                    title_lbl.set_xalign(0.0);
                    title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    row_box.pack_start(&title_lbl, true, true, 0);

                    if !cmd.shortcut.is_empty() {
                        let kbd = gtk::Label::new(Some(cmd.shortcut));
                        kbd.style_context().add_class("shoclaw-kbd");
                        row_box.pack_end(&kbd, false, false, 0);
                    }
                }
                PaletteEntry::Navigate { input, is_url } => {
                    let text = if *is_url {
                        format!("Open {}", input)
                    } else {
                        format!("Search for \"{}\"", input)
                    };
                    let title_lbl = gtk::Label::new(Some(&text));
                    title_lbl.set_xalign(0.0);
                    title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);

                    let kbd = gtk::Label::new(Some("↵"));
                    kbd.style_context().add_class("shoclaw-kbd");

                    row_box.pack_start(&title_lbl, true, true, 0);
                    row_box.pack_end(&kbd, false, false, 0);
                }
            }

            list_box.add(&row_box);
        }

        list_box.show_all();
        if let Some(first) = list_box.row_at_index(0) {
            list_box.select_row(Some(&first));
        }
    }

    fn dispatch_entry(
        item: &PaletteEntry,
        proxy: &tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
    ) {
        use crate::browser::AppEvent;

        match item {
            PaletteEntry::Tab(tab) => {
                let _ = proxy.send_event(AppEvent::SwitchTab(tab.id));
            }
            PaletteEntry::Command(cmd) => {
                let _ = proxy.send_event(AppEvent::ExecuteCommand(cmd.id.to_string()));
            }
            PaletteEntry::Navigate { input, .. } => {
                let _ = proxy.send_event(AppEvent::Navigate(input.clone()));
            }
        }
        let _ = proxy.send_event(AppEvent::ClosePalette);
    }

    pub fn open(&self, tabs: Vec<PaletteTabInfo>) {
        use gtk::prelude::*;

        *self.tabs_cache.borrow_mut() = tabs;
        self.entry.set_text("");

        let items = {
            let tabs_ref = self.tabs_cache.borrow();
            build_palette_results("", &tabs_ref)
        };
        Self::populate_list_box(&self.list_box, &items);
        *self.entries_cache.borrow_mut() = items;

        self.backdrop.set_visible(true);
        self.backdrop.show_all();
        self.revealer.set_reveal_child(true);
        self.entry.grab_focus();
    }

    pub fn close(&self) {
        use gtk::prelude::*;
        let _ = &self.proxy;
        self.revealer.set_reveal_child(false);
        self.backdrop.set_visible(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_palette_built_in_commands_present() {
        let cmds: Vec<&str> = BUILT_IN_COMMANDS.iter().map(|c| c.cmd).collect();
        assert!(cmds.contains(&"> sleep all"));
        assert!(cmds.contains(&"> settings"));
        assert!(cmds.contains(&"> sidebar expanded"));
        assert!(cmds.contains(&"> sidebar compact"));
        assert!(cmds.contains(&"> sidebar hidden"));
        assert!(cmds.contains(&"> new tab"));
        assert!(cmds.contains(&"> close tab"));
        assert!(cmds.contains(&"> reload"));
        assert!(cmds.contains(&"> back"));
        assert!(cmds.contains(&"> forward"));
        assert!(cmds.contains(&"> quit"));
    }

    #[test]
    fn test_is_likely_url() {
        assert!(is_likely_url("https://github.com"));
        assert!(is_likely_url("github.com/ryhndastra"));
        assert!(is_likely_url("localhost:3000"));
        assert!(is_likely_url("shoclaw://start"));
        assert!(is_likely_url("shoclaw://settings"));
        assert!(!is_likely_url("rust async await"));
        assert!(!is_likely_url(""));
    }

    #[test]
    fn test_build_palette_results_command_and_tab_modes() {
        let tabs = vec![
            PaletteTabInfo {
                id: 1,
                title: "GitHub".to_string(),
                url: "https://github.com".to_string(),
                state: TabState::Active,
            },
            PaletteTabInfo {
                id: 2,
                title: "Rust Docs".to_string(),
                url: "https://doc.rust-lang.org".to_string(),
                state: TabState::Sleeping,
            },
        ];

        let cmd_results = build_palette_results("> sleep", &tabs);
        assert_eq!(cmd_results.len(), 1);
        assert!(matches!(cmd_results[0], PaletteEntry::Command(c) if c.id == "sleep_all"));

        let tab_results = build_palette_results("github", &tabs);
        assert_eq!(tab_results.len(), 2);
        assert!(matches!(&tab_results[0], PaletteEntry::Tab(t) if t.id == 1));
    }
}

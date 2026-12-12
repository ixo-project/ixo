use crate::storage::{DownloadEntry, DownloadStatus, HistoryEntry};

#[cfg(target_os = "linux")]
pub fn open_downloads_folder() {
    let dir = crate::storage::downloads_dir();
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

#[cfg(target_os = "linux")]
pub struct NativeHistoryView {
    pub root: gtk::Box,
    list_box: gtk::Box,
    entries_cache: std::rc::Rc<std::cell::RefCell<Vec<HistoryEntry>>>,
    search_entry: gtk::Entry,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
}

#[cfg(target_os = "linux")]
impl NativeHistoryView {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>) -> Self {
        use crate::browser::AppEvent;
        use gtk::prelude::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        let root = gtk::Box::new(gtk::Orientation::Vertical, 16);
        root.style_context().add_class("shoclaw-settings");
        root.set_border_width(28);
        root.set_hexpand(true);
        root.set_vexpand(true);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let title = gtk::Label::new(Some("History"));
        title.style_context().add_class("shoclaw-settings-heading");
        title.set_xalign(0.0);

        let search_entry = gtk::Entry::new();
        search_entry.style_context().add_class("shoclaw-input");
        search_entry.set_placeholder_text(Some("Search history..."));
        search_entry.set_size_request(280, -1);

        let clear_btn = gtk::Button::with_label("Clear History");
        clear_btn.style_context().add_class("shoclaw-secondary-btn");
        let p_clear = proxy.clone();
        clear_btn.connect_clicked(move |_| {
            let _ = p_clear.send_event(AppEvent::ClearHistory);
        });

        header.pack_start(&title, true, true, 0);
        header.pack_end(&clear_btn, false, false, 0);
        header.pack_end(&search_entry, false, false, 0);

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_hexpand(true);
        scroll.set_vexpand(true);

        let list_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        scroll.add(&list_box);

        root.pack_start(&header, false, false, 0);
        root.pack_start(&scroll, true, true, 0);
        root.show_all();

        let entries_cache: Rc<RefCell<Vec<HistoryEntry>>> = Rc::new(RefCell::new(Vec::new()));

        let lb_c = list_box.clone();
        let ec_c = entries_cache.clone();
        let p_c = proxy.clone();
        search_entry.connect_changed(move |entry| {
            let q = entry.text().trim().to_lowercase();
            Self::render_list(&lb_c, &ec_c.borrow(), &q, &p_c);
        });

        Self {
            root,
            list_box,
            entries_cache,
            search_entry,
            proxy,
        }
    }

    pub fn update(&self, entries: &[HistoryEntry]) {
        use gtk::prelude::*;
        *self.entries_cache.borrow_mut() = entries.to_vec();
        let q = self.search_entry.text().trim().to_lowercase();
        Self::render_list(&self.list_box, entries, &q, &self.proxy);
    }

    fn render_list(
        list_box: &gtk::Box,
        entries: &[HistoryEntry],
        query: &str,
        proxy: &tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
    ) {
        use crate::browser::AppEvent;
        use crate::ui::favicon;
        use gtk::prelude::*;

        list_box.foreach(|c| list_box.remove(c));

        let filtered: Vec<&HistoryEntry> = entries
            .iter()
            .filter(|e| {
                query.is_empty()
                    || e.title.to_lowercase().contains(query)
                    || e.url.to_lowercase().contains(query)
            })
            .take(100)
            .collect();

        if filtered.is_empty() {
            let empty = gtk::Label::new(Some("No browsing history yet."));
            empty.style_context().add_class("shoclaw-muted");
            empty.set_halign(gtk::Align::Start);
            list_box.pack_start(&empty, false, false, 8);
            list_box.show_all();
            return;
        }

        for entry in filtered {
            let btn = gtk::Button::new();
            btn.style_context().add_class("shoclaw-menu-item");
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);

            let fav = favicon::favicon_image(&entry.url, 16);
            let title_lbl = gtk::Label::new(Some(&entry.title));
            title_lbl.set_xalign(0.0);
            title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            title_lbl.set_max_width_chars(45);

            let url_lbl = gtk::Label::new(Some(&entry.url));
            url_lbl.style_context().add_class("shoclaw-muted");
            url_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            url_lbl.set_max_width_chars(38);

            let time_lbl = gtk::Label::new(Some(&entry.visited_at));
            time_lbl.style_context().add_class("shoclaw-muted");

            row.pack_start(&fav, false, false, 0);
            row.pack_start(&title_lbl, false, false, 0);
            row.pack_start(&url_lbl, true, true, 6);
            row.pack_end(&time_lbl, false, false, 0);
            btn.add(&row);

            let p_nav = proxy.clone();
            let target = entry.url.clone();
            btn.connect_clicked(move |_| {
                let _ = p_nav.send_event(AppEvent::OpenUrlInNewTab(target.clone()));
            });

            list_box.pack_start(&btn, false, false, 0);
        }

        list_box.show_all();
    }
}

#[cfg(target_os = "linux")]
pub struct NativeDownloadsView {
    pub root: gtk::Box,
    list_box: gtk::Box,
}

#[cfg(target_os = "linux")]
impl NativeDownloadsView {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>) -> Self {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let root = gtk::Box::new(gtk::Orientation::Vertical, 16);
        root.style_context().add_class("shoclaw-settings");
        root.set_border_width(28);
        root.set_hexpand(true);
        root.set_vexpand(true);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let title = gtk::Label::new(Some("Downloads"));
        title.style_context().add_class("shoclaw-settings-heading");
        title.set_xalign(0.0);

        let folder_btn = gtk::Button::with_label("Open Downloads Folder");
        folder_btn.style_context().add_class("shoclaw-secondary-btn");
        folder_btn.connect_clicked(|_| open_downloads_folder());

        let clear_btn = gtk::Button::with_label("Clear Completed");
        clear_btn.style_context().add_class("shoclaw-secondary-btn");
        let p_clear = proxy.clone();
        clear_btn.connect_clicked(move |_| {
            let _ = p_clear.send_event(AppEvent::ClearDownloads);
        });

        header.pack_start(&title, true, true, 0);
        header.pack_end(&clear_btn, false, false, 0);
        header.pack_end(&folder_btn, false, false, 0);

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_hexpand(true);
        scroll.set_vexpand(true);

        let list_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        scroll.add(&list_box);

        root.pack_start(&header, false, false, 0);
        root.pack_start(&scroll, true, true, 0);
        root.show_all();

        Self { root, list_box }
    }

    pub fn update(&self, entries: &[DownloadEntry]) {
        use crate::storage::format_bytes;
        use crate::ui::icons;
        use gtk::prelude::*;

        self.list_box.foreach(|c| self.list_box.remove(c));

        if entries.is_empty() {
            let empty = gtk::Label::new(Some("No downloads yet. Files save to ~/Downloads."));
            empty.style_context().add_class("shoclaw-muted");
            empty.set_halign(gtk::Align::Start);
            self.list_box.pack_start(&empty, false, false, 8);
            self.list_box.show_all();
            return;
        }

        for item in entries {
            let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
            card.style_context().add_class("shoclaw-settings-card");

            let top = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            let name_lbl = gtk::Label::new(Some(&item.filename));
            name_lbl.set_xalign(0.0);
            name_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);

            let status_text = match item.status {
                DownloadStatus::InProgress => format!(
                    "{:.0}% · {}",
                    (item.progress * 100.0).clamp(0.0, 100.0),
                    format_bytes(item.received_bytes)
                ),
                DownloadStatus::Completed => {
                    format!("Completed · {} · {}", format_bytes(item.received_bytes), item.started_at)
                }
                DownloadStatus::Failed => format!("Failed · {}", item.started_at),
            };
            let status_lbl = gtk::Label::new(Some(&status_text));
            status_lbl.style_context().add_class("shoclaw-muted");

            let open_btn = gtk::Button::new();
            open_btn.set_image(Some(&icons::svg_image(icons::ICON_FOLDER, 14)));
            open_btn.style_context().add_class("shoclaw-icon-btn");
            open_btn.set_tooltip_text(Some("Open Downloads Folder"));
            open_btn.connect_clicked(|_| open_downloads_folder());

            top.pack_start(&name_lbl, true, true, 0);
            top.pack_end(&open_btn, false, false, 0);
            top.pack_end(&status_lbl, false, false, 4);

            card.pack_start(&top, false, false, 0);

            if item.status == DownloadStatus::InProgress {
                let pb = gtk::ProgressBar::new();
                pb.style_context().add_class("shoclaw-progress");
                pb.set_fraction(item.progress.clamp(0.0, 1.0));
                card.pack_start(&pb, false, false, 2);
            } else {
                let url_lbl = gtk::Label::new(Some(&item.url));
                url_lbl.style_context().add_class("shoclaw-muted");
                url_lbl.set_xalign(0.0);
                url_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                card.pack_start(&url_lbl, false, false, 0);
            }

            self.list_box.pack_start(&card, false, false, 0);
        }

        self.list_box.show_all();
    }
}

#[cfg(target_os = "linux")]
pub struct DownloadsPopover {
    pub button: gtk::Button,
    badge_label: gtk::Label,
    popover: gtk::Popover,
    list_box: gtk::Box,
}

#[cfg(target_os = "linux")]
impl DownloadsPopover {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>) -> Self {
        use crate::browser::AppEvent;
        use crate::ui::icons;
        use gtk::prelude::*;

        let button = gtk::Button::new();
        button.style_context().add_class("shoclaw-icon-btn");
        button.set_tooltip_text(Some("Downloads (Ctrl+J)"));

        let btn_inner = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let dl_icon = icons::svg_image(icons::ICON_DOWNLOAD, 14);
        let badge_label = gtk::Label::new(None);
        btn_inner.pack_start(&dl_icon, false, false, 0);
        btn_inner.pack_start(&badge_label, false, false, 0);
        button.add(&btn_inner);

        let popover = gtk::Popover::new(Some(&button));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Bottom);

        let container = gtk::Box::new(gtk::Orientation::Vertical, 8);
        container.set_border_width(12);
        container.set_size_request(300, -1);

        let title = gtk::Label::new(Some("Downloads"));
        title.style_context().add_class("shoclaw-settings-section");
        title.set_xalign(0.0);

        let list_box = gtk::Box::new(gtk::Orientation::Vertical, 6);

        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep.style_context().add_class("shoclaw-divider");

        let show_all_btn = gtk::Button::with_label("Show All Downloads");
        show_all_btn.style_context().add_class("shoclaw-menu-item");
        let p_all = proxy.clone();
        let pop_all = popover.clone();
        show_all_btn.connect_clicked(move |_| {
            let _ = p_all.send_event(AppEvent::OpenDownloads);
            pop_all.popdown();
        });

        container.pack_start(&title, false, false, 0);
        container.pack_start(&list_box, false, false, 0);
        container.pack_start(&sep, false, false, 2);
        container.pack_start(&show_all_btn, false, false, 0);
        container.show_all();
        popover.add(&container);

        let pop_open = popover.clone();
        button.connect_clicked(move |_| {
            pop_open.popup();
        });

        badge_label.set_visible(false);

        Self {
            button,
            badge_label,
            popover,
            list_box,
        }
    }

    pub fn update(&self, entries: &[DownloadEntry]) {
        use crate::storage::format_bytes;
        use gtk::prelude::*;

        let active: Vec<&DownloadEntry> = entries
            .iter()
            .filter(|e| e.status == DownloadStatus::InProgress)
            .collect();

        if let Some(first_active) = active.first() {
            let pct = (first_active.progress * 100.0).clamp(0.0, 100.0).round() as u32;
            self.badge_label.set_text(&format!("{}%", pct));
            self.badge_label.set_visible(true);
            self.button.style_context().add_class("shoclaw-dl-active");
        } else {
            self.badge_label.set_visible(false);
            self.button.style_context().remove_class("shoclaw-dl-active");
        }

        self.list_box.foreach(|c| self.list_box.remove(c));

        if entries.is_empty() {
            let empty = gtk::Label::new(Some("No recent downloads"));
            empty.style_context().add_class("shoclaw-muted");
            empty.set_xalign(0.0);
            self.list_box.pack_start(&empty, false, false, 4);
            self.list_box.show_all();
            return;
        }

        for item in entries.iter().take(5) {
            let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
            let name = gtk::Label::new(Some(&item.filename));
            name.set_xalign(0.0);
            name.set_ellipsize(gtk::pango::EllipsizeMode::End);
            name.set_max_width_chars(32);

            let meta_str = match item.status {
                DownloadStatus::InProgress => format!(
                    "{:.0}% · {}",
                    (item.progress * 100.0).clamp(0.0, 100.0),
                    format_bytes(item.received_bytes)
                ),
                DownloadStatus::Completed => format!("Done · {}", format_bytes(item.received_bytes)),
                DownloadStatus::Failed => "Failed".to_string(),
            };
            let meta = gtk::Label::new(Some(&meta_str));
            meta.style_context().add_class("shoclaw-muted");
            meta.set_xalign(0.0);

            row.pack_start(&name, false, false, 0);
            if item.status == DownloadStatus::InProgress {
                let pb = gtk::ProgressBar::new();
                pb.style_context().add_class("shoclaw-progress");
                pb.set_fraction(item.progress.clamp(0.0, 1.0));
                row.pack_start(&pb, false, false, 0);
            }
            row.pack_start(&meta, false, false, 0);
            self.list_box.pack_start(&row, false, false, 2);
        }

        self.list_box.show_all();
        let _ = &self.popover;
    }
}

use crate::storage::{BookmarkEntry, DownloadEntry, DownloadStatus, HistoryEntry};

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
#[derive(Clone)]
struct LiveDlRow {
    id: u64,
    status: DownloadStatus,
    progress_bar: Option<gtk::ProgressBar>,
    meta_label: gtk::Label,
}

#[cfg(target_os = "linux")]
pub struct NativeDownloadsView {
    pub root: gtk::Box,
    list_box: gtk::Box,
    entries_cache: std::rc::Rc<std::cell::RefCell<Vec<DownloadEntry>>>,
    live_rows: std::rc::Rc<std::cell::RefCell<Vec<LiveDlRow>>>,
    search_entry: gtk::Entry,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
}

#[cfg(target_os = "linux")]
impl NativeDownloadsView {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>) -> Self {
        use crate::browser::AppEvent;
        use gtk::prelude::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        let root = gtk::Box::new(gtk::Orientation::Vertical, 14);
        root.style_context().add_class("shoclaw-settings");
        root.set_border_width(28);
        root.set_hexpand(true);
        root.set_vexpand(true);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let title = gtk::Label::new(Some("Downloads"));
        title.style_context().add_class("shoclaw-settings-heading");
        title.set_xalign(0.0);

        let search_entry = gtk::Entry::new();
        search_entry.style_context().add_class("shoclaw-search-input");
        search_entry.set_placeholder_text(Some("Search Downloads"));
        search_entry.set_width_chars(26);

        let folder_btn = gtk::Button::with_label("Open Downloads Folder");
        folder_btn.style_context().add_class("shoclaw-secondary-btn");
        folder_btn.connect_clicked(|_| open_downloads_folder());

        let clear_btn = gtk::Button::with_label("Clear Downloads");
        clear_btn.style_context().add_class("shoclaw-secondary-btn");
        let p_clear = proxy.clone();
        clear_btn.connect_clicked(move |_| {
            let _ = p_clear.send_event(AppEvent::ClearDownloads);
        });

        header.pack_start(&title, true, true, 0);
        header.pack_end(&clear_btn, false, false, 0);
        header.pack_end(&folder_btn, false, false, 0);
        header.pack_end(&search_entry, false, false, 0);

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_hexpand(true);
        scroll.set_vexpand(true);

        let list_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        scroll.add(&list_box);

        root.pack_start(&header, false, false, 0);
        root.pack_start(&scroll, true, true, 0);
        root.show_all();

        let entries_cache: Rc<RefCell<Vec<DownloadEntry>>> = Rc::new(RefCell::new(Vec::new()));
        let live_rows: Rc<RefCell<Vec<LiveDlRow>>> = Rc::new(RefCell::new(Vec::new()));

        let cache_s = entries_cache.clone();
        let live_s = live_rows.clone();
        let list_s = list_box.clone();
        let proxy_s = proxy.clone();
        search_entry.connect_changed(move |entry| {
            let q = entry.text().to_string();
            Self::render_list(&list_s, &live_s, &cache_s.borrow(), &q, &proxy_s);
        });

        Self {
            root,
            list_box,
            entries_cache,
            live_rows,
            search_entry,
            proxy,
        }
    }

    pub fn update(&self, entries: &[DownloadEntry]) {
        use gtk::prelude::*;
        *self.entries_cache.borrow_mut() = entries.to_vec();
        let q = self.search_entry.text().to_string();
        Self::render_list(&self.list_box, &self.live_rows, entries, &q, &self.proxy);
    }

    fn render_list(
        list_box: &gtk::Box,
        live_rows: &std::rc::Rc<std::cell::RefCell<Vec<LiveDlRow>>>,
        entries: &[DownloadEntry],
        query: &str,
        proxy: &tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
    ) {
        use gtk::prelude::*;

        let q = query.trim().to_lowercase();
        let filtered: Vec<&DownloadEntry> = entries
            .iter()
            .filter(|e| {
                q.is_empty()
                    || e.filename.to_lowercase().contains(&q)
                    || e.url.to_lowercase().contains(&q)
            })
            .collect();

        // Fast in-place update when row IDs & statuses match (prevents Cancel button flicker!)
        {
            let rows = live_rows.borrow();
            if !filtered.is_empty()
                && rows.len() == filtered.len()
                && rows
                    .iter()
                    .zip(filtered.iter())
                    .all(|(r, e)| r.id == e.id && r.status == e.status)
            {
                for (r, item) in rows.iter().zip(filtered.iter()) {
                    if let Some(ref pb) = r.progress_bar {
                        pb.set_fraction(item.progress.clamp(0.0, 1.0));
                    }
                    r.meta_label.set_text(&build_download_subtitle(item, false));
                }
                return;
            }
        }

        list_box.foreach(|c| list_box.remove(c));
        live_rows.borrow_mut().clear();

        if filtered.is_empty() {
            let msg = if entries.is_empty() {
                "No downloads yet. Files save to ~/Downloads."
            } else {
                "No matching downloads."
            };
            let empty = gtk::Label::new(Some(msg));
            empty.style_context().add_class("shoclaw-muted");
            empty.set_halign(gtk::Align::Start);
            list_box.pack_start(&empty, false, false, 8);
            list_box.show_all();
            return;
        }

        let mut built = Vec::with_capacity(filtered.len());
        for item in filtered {
            let (row_w, live) = build_download_row(item, proxy, None, false);
            list_box.pack_start(&row_w, false, false, 2);
            built.push(live);
        }
        *live_rows.borrow_mut() = built;

        list_box.show_all();
    }
}

#[cfg(target_os = "linux")]
fn extract_domain(url: &str) -> String {
    crate::filter::extract_host_lower(url)
        .map(|h| h.trim_start_matches("www.").to_string())
        .unwrap_or_default()
}

#[cfg(target_os = "linux")]
fn file_type_badge_image(filename: &str, size: i32) -> gtk::Image {
    use gtk::gdk_pixbuf::prelude::PixbufLoaderExt;
    let ext = std::path::Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let svg = match ext.as_str() {
        "jpg" | "jpeg" | "webp" | "bmp" => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28"><rect x="1" y="3" width="26" height="22" rx="3" fill="#22c55e"/><circle cx="9.5" cy="10.5" r="2.2" fill="#dcfce7"/><path d="M3 22l7-7 5 5 4-4 6 6H3z" fill="#dcfce7" opacity="0.9"/></svg>"##
        }
        "png" | "gif" | "svg" | "ico" | "avif" => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28"><rect x="1" y="3" width="26" height="22" rx="3" fill="#a855f7"/><circle cx="9.5" cy="10.5" r="2.2" fill="#f3e8ff"/><path d="M3 22l7-7 5 5 4-4 6 6H3z" fill="#f3e8ff" opacity="0.9"/></svg>"##
        }
        "mp4" | "mkv" | "webm" | "avi" | "mov" => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28"><rect x="1" y="3" width="26" height="22" rx="3" fill="#3b82f6"/><polygon points="11,9 20,14 11,19" fill="#eff6ff"/></svg>"##
        }
        "mp3" | "wav" | "flac" | "ogg" | "m4a" => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28"><rect x="1" y="3" width="26" height="22" rx="3" fill="#8b5cf6"/><path d="M12 19V9l8-2v10" fill="none" stroke="#f5f3ff" stroke-width="2" stroke-linecap="round"/><circle cx="10" cy="19" r="2.2" fill="#f5f3ff"/><circle cx="18" cy="17" r="2.2" fill="#f5f3ff"/></svg>"##
        }
        "exe" | "msi" | "deb" | "rpm" | "appimage" | "zip" | "tar" | "gz" | "xz" | "7z" | "rar" => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28"><path d="M5 2h12l6 6v18H5z" fill="#64748b"/><path d="M17 2v6h6" fill="#94a3b8"/><rect x="9" y="12" width="10" height="9" rx="1.5" fill="#e2e8f0" opacity="0.85"/><path d="M9 15h10" stroke="#64748b" stroke-width="1.5"/></svg>"##
        }
        _ => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28"><path d="M5 2h12l6 6v18H5z" fill="#52525b"/><path d="M17 2v6h6" fill="#71717a"/><path d="M9 14h10M9 18h7" stroke="#e4e4e7" stroke-width="1.8" stroke-linecap="round"/></svg>"##
        }
    };

    let loader = gtk::gdk_pixbuf::PixbufLoader::with_type("svg").ok();
    if let Some(l) = loader {
        l.set_size(size, size);
        if l.write(svg.as_bytes()).is_ok() && l.close().is_ok() {
            if let Some(pb) = l.pixbuf() {
                return gtk::Image::from_pixbuf(Some(&pb));
            }
        }
    }
    gtk::Image::new()
}

#[cfg(target_os = "linux")]
fn open_containing_folder(dest: &str) {
    let dir = std::path::Path::new(dest)
        .parent()
        .filter(|p| p.exists())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(crate::storage::effective_downloads_dir);
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

#[cfg(target_os = "linux")]
fn attach_download_context_menu<W: gtk::prelude::WidgetExt + Clone + 'static>(
    widget: &W,
    item: &DownloadEntry,
    file_exists: bool,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
    parent_pop: Option<gtk::Popover>,
) {
    use crate::browser::AppEvent;
    use gtk::prelude::*;

    let id = item.id;
    let url = item.url.clone();
    let dest = item.destination.clone();

    widget.connect_button_press_event(move |_w, ev| {
        if ev.button() != 3 {
            return gtk::glib::Propagation::Proceed;
        }
        let menu = gtk::Menu::new();
        menu.style_context().add_class("shoclaw-popover");

        if file_exists {
            let show_folder = gtk::MenuItem::with_label("Show in Folder");
            let d = dest.clone();
            let pp = parent_pop.clone();
            show_folder.connect_activate(move |_| {
                if let Some(ref p) = pp {
                    p.popdown();
                }
                open_containing_folder(&d);
            });
            menu.append(&show_folder);
            menu.append(&gtk::SeparatorMenuItem::new());
        }

        if !url.is_empty() {
            let go_page = gtk::MenuItem::with_label("Go To Download Page");
            let u = url.clone();
            let p_c = proxy.clone();
            let pp = parent_pop.clone();
            go_page.connect_activate(move |_| {
                if let Some(ref p) = pp {
                    p.popdown();
                }
                let _ = p_c.send_event(AppEvent::OpenUrlInNewTab(u.clone()));
            });
            menu.append(&go_page);

            let copy_link = gtk::MenuItem::with_label("Copy Download Link");
            let u2 = url.clone();
            copy_link.connect_activate(move |_| {
                let clip = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
                clip.set_text(&u2);
            });
            menu.append(&copy_link);
            menu.append(&gtk::SeparatorMenuItem::new());
        }

        if file_exists {
            let del_file = gtk::MenuItem::with_label("Delete");
            let d = dest.clone();
            let p_c = proxy.clone();
            del_file.connect_activate(move |_| {
                let _ = std::fs::remove_file(&d);
                let _ = p_c.send_event(AppEvent::RemoveDownloadEntry(id));
            });
            menu.append(&del_file);
        }

        let rem_hist = gtk::MenuItem::with_label("Remove From History");
        {
            let p_c = proxy.clone();
            rem_hist.connect_activate(move |_| {
                let _ = p_c.send_event(AppEvent::RemoveDownloadEntry(id));
            });
        }
        menu.append(&rem_hist);

        let clr_panel = gtk::MenuItem::with_label("Clear Preview Panel");
        {
            let p_c = proxy.clone();
            clr_panel.connect_activate(move |_| {
                let _ = p_c.send_event(AppEvent::ClearDownloads);
            });
        }
        menu.append(&clr_panel);

        menu.show_all();
        menu.popup_at_pointer(Some(ev));
        gtk::glib::Propagation::Stop
    });
}

#[cfg(target_os = "linux")]
fn build_download_subtitle(item: &DownloadEntry, compact: bool) -> String {
    use crate::storage::format_bytes;
    let file_exists =
        !item.destination.is_empty() && std::path::Path::new(&item.destination).exists();
    let domain = extract_domain(&item.url);
    match item.status {
        DownloadStatus::InProgress => format_download_meta(item),
        DownloadStatus::Completed => {
            if file_exists {
                let sz = item.received_bytes.max(item.total_bytes);
                let sz_str = format_bytes(sz);
                if compact {
                    format!("Completed — {}", sz_str)
                } else if !domain.is_empty() {
                    format!("{} — {} — {}", sz_str, domain, item.started_at)
                } else {
                    format!("{} — {}", sz_str, item.started_at)
                }
            } else if compact {
                "File moved or missing".to_string()
            } else if !domain.is_empty() {
                format!("File moved or missing — {} — {}", domain, item.started_at)
            } else {
                format!("File moved or missing — {}", item.started_at)
            }
        }
        DownloadStatus::Canceled => {
            if !domain.is_empty() {
                format!("Canceled — {} — {}", domain, item.started_at)
            } else {
                format!("Canceled — {}", item.started_at)
            }
        }
        DownloadStatus::Failed => {
            if !domain.is_empty() {
                format!("Failed — {} — {}", domain, item.started_at)
            } else {
                format!("Failed — {}", item.started_at)
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn build_download_row(
    item: &DownloadEntry,
    proxy: &tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
    popover: Option<&gtk::Popover>,
    compact: bool,
) -> (gtk::EventBox, LiveDlRow) {
    use crate::browser::AppEvent;
    use crate::ui::icons;
    use gtk::prelude::*;

    let wrapper = gtk::EventBox::new();
    wrapper.style_context().add_class(if compact {
        "shoclaw-dl-row"
    } else {
        "shoclaw-settings-card"
    });
    wrapper.add_events(
        gtk::gdk::EventMask::ENTER_NOTIFY_MASK | gtk::gdk::EventMask::LEAVE_NOTIFY_MASK,
    );

    let hover_count = std::rc::Rc::new(std::cell::Cell::new(0i32));
    let wire_hover = |w: &gtk::Widget, wrap: &gtk::EventBox, cnt: &std::rc::Rc<std::cell::Cell<i32>>| {
        let wrap_e = wrap.clone();
        let cnt_e = cnt.clone();
        w.connect_enter_notify_event(move |_, _| {
            cnt_e.set(cnt_e.get() + 1);
            wrap_e.style_context().add_class("is-hovered");
            gtk::glib::Propagation::Proceed
        });
        let wrap_l = wrap.clone();
        let cnt_l = cnt.clone();
        w.connect_leave_notify_event(move |_, _| {
            let next = (cnt_l.get() - 1).max(0);
            cnt_l.set(next);
            if next == 0 {
                wrap_l.style_context().remove_class("is-hovered");
            }
            gtk::glib::Propagation::Proceed
        });
    };
    wire_hover(wrapper.upcast_ref::<gtk::Widget>(), &wrapper, &hover_count);

    let outer = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    outer.set_margin_top(2);
    outer.set_margin_bottom(2);

    let file_exists = !item.destination.is_empty() && std::path::Path::new(&item.destination).exists();

    let icon = file_type_badge_image(&item.filename, 28);
    icon.set_valign(gtk::Align::Center);

    let info = gtk::Box::new(gtk::Orientation::Vertical, 3);
    info.set_valign(gtk::Align::Center);

    let name_lbl = gtk::Label::new(Some(&item.filename));
    name_lbl.set_xalign(0.0);
    name_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
    if compact {
        name_lbl.set_max_width_chars(30);
    }

    let meta_str = build_download_subtitle(item, compact);
    let meta_lbl = gtk::Label::new(Some(&meta_str));
    meta_lbl.style_context().add_class("shoclaw-muted");
    meta_lbl.set_xalign(0.0);
    meta_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);

    info.pack_start(&name_lbl, false, false, 0);
    let progress_bar = if item.status == DownloadStatus::InProgress {
        let pb = gtk::ProgressBar::new();
        pb.style_context().add_class("shoclaw-progress");
        pb.set_fraction(item.progress.clamp(0.0, 1.0));
        info.pack_start(&pb, false, false, 1);
        Some(pb)
    } else {
        None
    };
    info.pack_start(&meta_lbl, false, false, 0);

    // Clickable main area for completed existing files
    let main_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    main_box.pack_start(&icon, false, false, 0);
    main_box.pack_start(&info, true, true, 0);

    if item.status == DownloadStatus::Completed && file_exists {
        let open_row = gtk::Button::new();
        open_row.style_context().add_class("shoclaw-dl-main-btn");
        open_row.set_relief(gtk::ReliefStyle::None);
        open_row.add(&main_box);
        let dest = item.destination.clone();
        let pop_opt = popover.cloned();
        open_row.connect_clicked(move |_| {
            if let Some(ref p) = pop_opt {
                p.popdown();
            }
            open_downloaded_file(&dest);
        });
        attach_download_context_menu(&open_row, item, file_exists, proxy.clone(), popover.cloned());
        wire_hover(open_row.upcast_ref::<gtk::Widget>(), &wrapper, &hover_count);
        outer.pack_start(&open_row, true, true, 0);
    } else {
        main_box.set_margin_start(4);
        main_box.set_margin_end(4);
        main_box.set_margin_top(4);
        main_box.set_margin_bottom(4);
        outer.pack_start(&main_box, true, true, 0);
    }

    attach_download_context_menu(&wrapper, item, file_exists, proxy.clone(), popover.cloned());

    // Right-side action button: Cancel (active), Folder (completed & exists), Retry (canceled/failed)
    match item.status {
        DownloadStatus::InProgress => {
            let cancel_btn = gtk::Button::new();
            cancel_btn.style_context().add_class("shoclaw-icon-btn");
            cancel_btn.set_relief(gtk::ReliefStyle::None);
            cancel_btn.set_valign(gtk::Align::Center);
            cancel_btn.set_image(Some(&icons::svg_image_colored(
                icons::ICON_CLOSE,
                13,
                "#ef4444",
            )));
            cancel_btn.set_tooltip_text(Some("Cancel Download"));
            let id = item.id;
            let p_c = proxy.clone();
            cancel_btn.connect_clicked(move |_| {
                let _ = p_c.send_event(AppEvent::CancelDownload(id));
            });
            wire_hover(cancel_btn.upcast_ref::<gtk::Widget>(), &wrapper, &hover_count);
            outer.pack_end(&cancel_btn, false, false, 2);
        }
        DownloadStatus::Completed if file_exists => {
            let folder_btn = gtk::Button::new();
            folder_btn.style_context().add_class("shoclaw-icon-btn");
            folder_btn.set_relief(gtk::ReliefStyle::None);
            folder_btn.set_valign(gtk::Align::Center);
            folder_btn.set_image(Some(&icons::svg_image_colored(
                icons::ICON_FOLDER,
                14,
                "#d4d4d8",
            )));
            folder_btn.set_tooltip_text(Some("Show in Folder"));
            let dest = item.destination.clone();
            let pop_opt = popover.cloned();
            folder_btn.connect_clicked(move |_| {
                if let Some(ref p) = pop_opt {
                    p.popdown();
                }
                open_containing_folder(&dest);
            });
            wire_hover(folder_btn.upcast_ref::<gtk::Widget>(), &wrapper, &hover_count);
            outer.pack_end(&folder_btn, false, false, 2);
        }
        DownloadStatus::Canceled | DownloadStatus::Failed => {
            let retry_btn = gtk::Button::new();
            retry_btn.style_context().add_class("shoclaw-icon-btn");
            retry_btn.set_relief(gtk::ReliefStyle::None);
            retry_btn.set_valign(gtk::Align::Center);
            retry_btn.set_image(Some(&icons::svg_image_colored(
                icons::ICON_RELOAD,
                14,
                "#e4e4e7",
            )));
            retry_btn.set_tooltip_text(Some("Retry Download"));
            let url = item.url.clone();
            let p_c = proxy.clone();
            retry_btn.connect_clicked(move |_| {
                if !url.is_empty() {
                    let _ = p_c.send_event(AppEvent::RetryDownload(url.clone()));
                }
            });
            wire_hover(retry_btn.upcast_ref::<gtk::Widget>(), &wrapper, &hover_count);
            outer.pack_end(&retry_btn, false, false, 2);
        }
        _ => {}
    }

    wrapper.add(&outer);
    (
        wrapper,
        LiveDlRow {
            id: item.id,
            status: item.status.clone(),
            progress_bar,
            meta_label: meta_lbl,
        },
    )
}

#[cfg(target_os = "linux")]
fn format_download_meta(item: &DownloadEntry) -> String {
    use crate::storage::format_bytes;
    match item.status {
        DownloadStatus::InProgress => {
            let speed_part = if item.speed_bytes_per_sec > 0 {
                format!("{}/s · ", format_bytes(item.speed_bytes_per_sec))
            } else {
                String::new()
            };
            if item.total_bytes > 0 {
                format!(
                    "{}{} / {} ({:.0}%)",
                    speed_part,
                    format_bytes(item.received_bytes),
                    format_bytes(item.total_bytes),
                    (item.progress * 100.0).clamp(0.0, 100.0)
                )
            } else {
                format!("{}{}", speed_part, format_bytes(item.received_bytes))
            }
        }
        DownloadStatus::Completed => {
            let sz = item.received_bytes.max(item.total_bytes);
            format!("Completed — {}", format_bytes(sz))
        }
        DownloadStatus::Canceled => "Canceled".to_string(),
        DownloadStatus::Failed => "Failed".to_string(),
    }
}

#[cfg(target_os = "linux")]
fn open_downloaded_file(path: &str) {
    if !path.is_empty() {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone)]
struct DlIconAnim {
    active_ids: Vec<u64>,
    progress: f64,
    indeterminate: bool,
    drop_started: Option<std::time::Instant>,
    completed_at: Option<std::time::Instant>,
    timer_running: bool,
}

#[cfg(target_os = "linux")]
pub struct DownloadsPopover {
    pub button: gtk::Button,
    icon_canvas: gtk::DrawingArea,
    anim: std::rc::Rc<std::cell::RefCell<DlIconAnim>>,
    popover: gtk::Popover,
    list_box: gtk::Box,
    live_rows: std::rc::Rc<std::cell::RefCell<Vec<LiveDlRow>>>,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
}

#[cfg(target_os = "linux")]
impl DownloadsPopover {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>) -> Self {
        use crate::browser::AppEvent;
        use gtk::prelude::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        let button = gtk::Button::new();
        button.style_context().add_class("shoclaw-icon-btn");
        button.set_tooltip_text(Some("Downloads (Ctrl+J)"));

        let anim = Rc::new(RefCell::new(DlIconAnim {
            active_ids: Vec::new(),
            progress: 0.0,
            indeterminate: false,
            drop_started: None,
            completed_at: None,
            timer_running: false,
        }));

        let icon_canvas = gtk::DrawingArea::new();
        icon_canvas.set_size_request(20, 20);
        icon_canvas.set_halign(gtk::Align::Center);
        icon_canvas.set_valign(gtk::Align::Center);

        {
            let anim_d = anim.clone();
            icon_canvas.connect_draw(move |da, cr| {
                let w = da.allocated_width().max(18) as f64;
                let h = da.allocated_height().max(18) as f64;
                let cx = w * 0.5;
                let cy = h * 0.5;
                let st = anim_d.borrow();
                let now = std::time::Instant::now();

                cr.set_line_cap(gtk::cairo::LineCap::Round);
                cr.set_line_join(gtk::cairo::LineJoin::Round);

                // 1) File drop-in animation (0..450ms when a new download starts)
                if let Some(ds) = st.drop_started {
                    let t = (now.duration_since(ds).as_secs_f64() / 0.45).clamp(0.0, 1.0);
                    if t < 1.0 {
                        let ease = 1.0 - (1.0 - t).powi(3);
                        let r = 3.0 + ease * 7.5;
                        cr.set_source_rgba(0.98, 0.57, 0.24, (1.0 - t) * 0.75);
                        cr.set_line_width(1.6);
                        cr.arc(cx, cy, r, 0.0, std::f64::consts::TAU);
                        let _ = cr.stroke();

                        let fy = 2.0 + ease * (cy - 2.0);
                        cr.set_source_rgba(0.98, 0.57, 0.24, 1.0 - t * 0.3);
                        cr.rectangle(cx - 2.5, fy - 3.0, 5.0, 6.0);
                        let _ = cr.fill();
                    }
                }

                // 2) Active download circular progress ring
                if !st.active_ids.is_empty() {
                    let radius = (w.min(h) * 0.5) - 2.0;
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
                    cr.set_line_width(2.0);
                    cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
                    let _ = cr.stroke();

                    cr.set_source_rgb(0.98, 0.57, 0.24);
                    cr.set_line_width(2.2);
                    let start = -std::f64::consts::FRAC_PI_2;
                    if st.indeterminate {
                        let secs = now
                            .duration_since(st.drop_started.unwrap_or(now))
                            .as_secs_f64();
                        let a0 = start + (secs * 3.8) % std::f64::consts::TAU;
                        cr.arc(cx, cy, radius, a0, a0 + 1.9);
                    } else {
                        let sweep = st.progress.clamp(0.04, 1.0) * std::f64::consts::TAU;
                        cr.arc(cx, cy, radius, start, start + sweep);
                    }
                    let _ = cr.stroke();

                    cr.set_line_width(1.6);
                    cr.move_to(cx, cy - 3.2);
                    cr.line_to(cx, cy + 2.8);
                    cr.move_to(cx - 2.6, cy + 0.4);
                    cr.line_to(cx, cy + 3.0);
                    cr.line_to(cx + 2.6, cy + 0.4);
                    let _ = cr.stroke();
                    return gtk::glib::Propagation::Stop;
                }

                // 3) Smooth completion checkmark for 3.5 seconds
                if let Some(ca) = st.completed_at {
                    let elapsed = now.duration_since(ca).as_secs_f64();
                    if elapsed < 3.5 {
                        let fade_in = (elapsed / 0.22).clamp(0.0, 1.0);
                        let fade_out = if elapsed > 3.0 {
                            ((3.5 - elapsed) / 0.5).clamp(0.0, 1.0)
                        } else {
                            1.0
                        };
                        let alpha = fade_in * fade_out;
                        let radius = (w.min(h) * 0.5) - 2.0;

                        cr.set_source_rgba(0.13, 0.77, 0.37, alpha * 0.22);
                        cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
                        let _ = cr.fill();

                        cr.set_source_rgba(0.13, 0.77, 0.37, alpha);
                        cr.set_line_width(1.9);
                        cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
                        let _ = cr.stroke();

                        cr.set_line_width(2.0);
                        cr.move_to(cx - 3.6, cy + 0.2);
                        cr.line_to(cx - 1.0, cy + 2.8);
                        cr.line_to(cx + 3.8, cy - 2.6);
                        let _ = cr.stroke();
                        return gtk::glib::Propagation::Stop;
                    }
                }

                // 4) Idle standard Ember Orange download arrow + tray
                cr.set_source_rgb(0.98, 0.57, 0.24);
                cr.set_line_width(1.65);
                cr.move_to(cx, cy - 5.2);
                cr.line_to(cx, cy + 2.2);
                cr.move_to(cx - 3.4, cy - 1.0);
                cr.line_to(cx, cy + 2.4);
                cr.line_to(cx + 3.4, cy - 1.0);
                cr.move_to(cx - 5.5, cy + 3.0);
                cr.line_to(cx - 5.5, cy + 5.4);
                cr.line_to(cx + 5.5, cy + 5.4);
                cr.line_to(cx + 5.5, cy + 3.0);
                let _ = cr.stroke();

                gtk::glib::Propagation::Stop
            });
        }

        button.add(&icon_canvas);

        let popover = gtk::Popover::new(Some(&button));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Bottom);

        let container = gtk::Box::new(gtk::Orientation::Vertical, 8);
        container.set_border_width(12);
        container.set_size_request(320, -1);

        let title = gtk::Label::new(Some("Downloads"));
        title.style_context().add_class("shoclaw-settings-section");
        title.set_xalign(0.0);

        let list_box = gtk::Box::new(gtk::Orientation::Vertical, 6);

        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep.style_context().add_class("shoclaw-divider");

        let show_all_btn = gtk::Button::with_label("Show all downloads");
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

        Self {
            button,
            icon_canvas,
            anim,
            popover,
            list_box,
            live_rows: Rc::new(RefCell::new(Vec::new())),
            proxy,
        }
    }

    fn ensure_anim_timer(&self) {
        use gtk::prelude::*;
        {
            let mut st = self.anim.borrow_mut();
            if st.timer_running {
                return;
            }
            st.timer_running = true;
        }
        let anim_c = self.anim.clone();
        let canvas_w = self.icon_canvas.downgrade();
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(20), move || {
            let Some(canvas) = canvas_w.upgrade() else {
                anim_c.borrow_mut().timer_running = false;
                return gtk::glib::ControlFlow::Break;
            };
            canvas.queue_draw();
            let now = std::time::Instant::now();
            let mut st = anim_c.borrow_mut();
            let drop_active = st
                .drop_started
                .map(|d| now.duration_since(d).as_secs_f64() < 0.45)
                .unwrap_or(false);
            let check_active = st
                .completed_at
                .map(|c| now.duration_since(c).as_secs_f64() < 3.5)
                .unwrap_or(false);
            if !drop_active {
                st.drop_started = None;
            }
            if !check_active {
                st.completed_at = None;
            }
            let keep_running = !st.active_ids.is_empty() || drop_active || check_active;
            if !keep_running {
                st.timer_running = false;
                return gtk::glib::ControlFlow::Break;
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    pub fn update(&self, entries: &[DownloadEntry]) {
        use gtk::prelude::*;

        let active: Vec<&DownloadEntry> = entries
            .iter()
            .filter(|e| e.status == DownloadStatus::InProgress)
            .collect();

        let mut should_animate = false;
        {
            let mut st = self.anim.borrow_mut();
            let prev_active = st.active_ids.clone();
            let new_ids: Vec<u64> = active.iter().map(|e| e.id).collect();

            if new_ids.iter().any(|id| !prev_active.contains(id)) {
                st.drop_started = Some(std::time::Instant::now());
                should_animate = true;
            }

            let any_just_completed = prev_active.iter().any(|old_id| {
                entries
                    .iter()
                    .any(|e| e.id == *old_id && e.status == DownloadStatus::Completed)
            });
            if any_just_completed && new_ids.is_empty() {
                st.completed_at = Some(std::time::Instant::now());
                should_animate = true;
            }

            st.active_ids = new_ids;
            if let Some(first) = active.first() {
                st.progress = first.progress.clamp(0.0, 1.0);
                st.indeterminate = first.total_bytes == 0 && first.progress <= 0.01;
                should_animate = true;
            }
        }

        if let Some(first_active) = active.first() {
            self.button.style_context().add_class("shoclaw-dl-active");
            let tip = format!(
                "Downloading {} — {}",
                first_active.filename,
                format_download_meta(first_active)
            );
            self.button.set_tooltip_text(Some(&tip));
        } else {
            self.button.style_context().remove_class("shoclaw-dl-active");
            self.button.set_tooltip_text(Some("Downloads (Ctrl+J)"));
        }

        if should_animate {
            self.ensure_anim_timer();
        }
        self.icon_canvas.queue_draw();

        let visible: Vec<&DownloadEntry> = entries.iter().take(6).collect();
        // Fast in-place update when row IDs & statuses match (zero Cancel button flicker!)
        {
            let rows = self.live_rows.borrow();
            if !visible.is_empty()
                && rows.len() == visible.len()
                && rows
                    .iter()
                    .zip(visible.iter())
                    .all(|(r, e)| r.id == e.id && r.status == e.status)
            {
                for (r, item) in rows.iter().zip(visible.iter()) {
                    if let Some(ref pb) = r.progress_bar {
                        pb.set_fraction(item.progress.clamp(0.0, 1.0));
                    }
                    r.meta_label.set_text(&build_download_subtitle(item, true));
                }
                return;
            }
        }

        self.list_box.foreach(|c| self.list_box.remove(c));
        self.live_rows.borrow_mut().clear();

        if visible.is_empty() {
            let empty = gtk::Label::new(Some("No recent downloads"));
            empty.style_context().add_class("shoclaw-muted");
            empty.set_xalign(0.0);
            self.list_box.pack_start(&empty, false, false, 4);
            self.list_box.show_all();
            return;
        }

        let mut built = Vec::with_capacity(visible.len());
        for item in visible {
            let (row_w, live) = build_download_row(item, &self.proxy, Some(&self.popover), true);
            self.list_box.pack_start(&row_w, false, false, 1);
            built.push(live);
        }
        *self.live_rows.borrow_mut() = built;

        self.list_box.show_all();
    }
}

#[cfg(target_os = "linux")]
pub struct NativeBookmarksView {
    pub root: gtk::Box,
    list_box: gtk::Box,
    entries_cache: std::rc::Rc<std::cell::RefCell<Vec<BookmarkEntry>>>,
    search_entry: gtk::Entry,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
}

#[cfg(target_os = "linux")]
impl NativeBookmarksView {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>) -> Self {
        use gtk::prelude::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        let root = gtk::Box::new(gtk::Orientation::Vertical, 16);
        root.style_context().add_class("shoclaw-settings");
        root.set_border_width(28);
        root.set_hexpand(true);
        root.set_vexpand(true);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let title = gtk::Label::new(Some("Bookmarks"));
        title.style_context().add_class("shoclaw-settings-heading");
        title.set_xalign(0.0);

        let search_entry = gtk::Entry::new();
        search_entry.style_context().add_class("shoclaw-input");
        search_entry.set_placeholder_text(Some("Search bookmarks..."));
        search_entry.set_size_request(280, -1);

        header.pack_start(&title, true, true, 0);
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

        let entries_cache: Rc<RefCell<Vec<BookmarkEntry>>> = Rc::new(RefCell::new(Vec::new()));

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

    pub fn update(&self, entries: &[BookmarkEntry]) {
        use gtk::prelude::*;
        *self.entries_cache.borrow_mut() = entries.to_vec();
        let q = self.search_entry.text().trim().to_lowercase();
        Self::render_list(&self.list_box, entries, &q, &self.proxy);
    }

    fn render_list(
        list_box: &gtk::Box,
        entries: &[BookmarkEntry],
        query: &str,
        proxy: &tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
    ) {
        use crate::browser::AppEvent;
        use crate::ui::{favicon, icons};
        use gtk::prelude::*;

        list_box.foreach(|c| list_box.remove(c));

        let filtered: Vec<&BookmarkEntry> = entries
            .iter()
            .filter(|e| !e.is_separator())
            .filter(|e| {
                query.is_empty()
                    || e.title.to_lowercase().contains(query)
                    || e.url.to_lowercase().contains(query)
            })
            .collect();

        if filtered.is_empty() {
            let empty = gtk::Label::new(Some("No bookmarks yet. Press Ctrl+D or click the star icon to save a page."));
            empty.style_context().add_class("shoclaw-muted");
            empty.set_halign(gtk::Align::Start);
            list_box.pack_start(&empty, false, false, 8);
            list_box.show_all();
            return;
        }

        for entry in filtered {
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row_box.style_context().add_class("shoclaw-card");

            let open_btn = gtk::Button::new();
            open_btn.set_relief(gtk::ReliefStyle::None);
            open_btn.style_context().add_class("shoclaw-tab-btn");
            let inner = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            let fav = favicon::favicon_image(&entry.url, 16);
            let text_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let t_lbl = gtk::Label::new(Some(&entry.title));
            t_lbl.set_xalign(0.0);
            t_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let u_lbl = gtk::Label::new(Some(&entry.url));
            u_lbl.style_context().add_class("shoclaw-muted");
            u_lbl.set_xalign(0.0);
            u_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            text_col.pack_start(&t_lbl, false, false, 0);
            text_col.pack_start(&u_lbl, false, false, 0);
            inner.pack_start(&fav, false, false, 0);
            inner.pack_start(&text_col, true, true, 0);
            open_btn.add(&inner);

            let url_open = entry.url.clone();
            let p_open = proxy.clone();
            open_btn.connect_clicked(move |_| {
                let _ = p_open.send_event(AppEvent::OpenUrlInNewTab(url_open.clone()));
            });

            let del_btn = gtk::Button::new();
            del_btn.set_image(Some(&icons::svg_image_colored(icons::ICON_CLOSE, 12, "#fb923c")));
            del_btn.style_context().add_class("shoclaw-icon-btn");
            del_btn.set_tooltip_text(Some("Remove bookmark"));
            let url_del = entry.url.clone();
            let p_del = proxy.clone();
            del_btn.connect_clicked(move |_| {
                let _ = p_del.send_event(AppEvent::RemoveBookmark(url_del.clone()));
            });

            row_box.pack_start(&open_btn, true, true, 0);
            row_box.pack_end(&del_btn, false, false, 0);
            list_box.pack_start(&row_box, false, false, 0);
        }

        list_box.show_all();
    }
}

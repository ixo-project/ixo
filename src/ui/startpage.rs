use crate::config::{ShortcutConfig, StartpageConfig};
use crate::storage::{BookmarkEntry, DownloadEntry, HistoryEntry};

#[cfg(target_os = "linux")]
pub const WALLPAPER_BG1_BYTES: &[u8] = include_bytes!("../../assets/shoclaw_bg1.png");
#[cfg(target_os = "linux")]
pub const WALLPAPER_BG2_BYTES: &[u8] = include_bytes!("../../assets/shoclaw_bg2.png");

#[cfg(target_os = "linux")]
enum WallpaperKind {
    Image(gtk::gdk_pixbuf::Pixbuf),
    ObsidianDark,
    SolidBlack,
}

#[cfg(target_os = "linux")]
fn decode_pixbuf_bytes(bytes: &[u8]) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    use gtk::gdk_pixbuf::prelude::PixbufLoaderExt;
    let loader = gtk::gdk_pixbuf::PixbufLoader::new();
    loader.write(bytes).ok()?;
    loader.close().ok()?;
    loader.pixbuf()
}

#[cfg(target_os = "linux")]
fn resolve_wallpaper(key: &str) -> WallpaperKind {
    match key.trim() {
        "bg1" => decode_pixbuf_bytes(WALLPAPER_BG1_BYTES)
            .map(WallpaperKind::Image)
            .unwrap_or(WallpaperKind::ObsidianDark),
        "default" | "bg2" | "" => decode_pixbuf_bytes(WALLPAPER_BG2_BYTES)
            .map(WallpaperKind::Image)
            .unwrap_or(WallpaperKind::ObsidianDark),
        "dark" => WallpaperKind::ObsidianDark,
        "pure_black" => WallpaperKind::SolidBlack,
        path => gtk::gdk_pixbuf::Pixbuf::from_file(path)
            .ok()
            .or_else(|| decode_pixbuf_bytes(WALLPAPER_BG2_BYTES))
            .map(WallpaperKind::Image)
            .unwrap_or(WallpaperKind::ObsidianDark),
    }
}

#[cfg(target_os = "linux")]
pub struct NativeStartpage {
    pub root: gtk::Box,
    brand_row: gtk::Box,
    omnibar_box: gtk::Box,
    engine_icon_slot: gtk::Box,
    search_entry: gtk::Entry,
    dock: gtk::FlowBox,
    recent_box: gtk::Box,
    bg_area: gtk::DrawingArea,
    wallpaper_state: std::rc::Rc<std::cell::RefCell<WallpaperKind>>,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
}

#[cfg(target_os = "linux")]
impl NativeStartpage {
    pub fn new(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        initial_shortcuts: &[ShortcutConfig],
    ) -> Self {
        use crate::browser::AppEvent;
        use crate::ui::theme;
        use gtk::prelude::*;

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.style_context().add_class("shoclaw-startpage");
        root.set_hexpand(true);
        root.set_vexpand(true);

        let center = gtk::Box::new(gtk::Orientation::Vertical, 28);
        center.set_halign(gtk::Align::Center);
        center.set_valign(gtk::Align::Center);
        center.set_hexpand(true);
        center.set_vexpand(true);

        let brand_row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        brand_row.set_halign(gtk::Align::Center);
        let logo_img = theme::create_logo_image(68);
        let wordmark = gtk::Label::new(Some("Shoclaw"));
        wordmark.style_context().add_class("shoclaw-brand-hero");
        brand_row.pack_start(&logo_img, false, false, 0);
        brand_row.pack_start(&wordmark, false, false, 0);

        let omnibar_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        omnibar_box.style_context().add_class("shoclaw-omnibar-box");
        omnibar_box.set_size_request(560, -1);

        let engine_icon_slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        engine_icon_slot.set_valign(gtk::Align::Center);
        let init_ic = crate::ui::icons::svg_image(crate::ui::icons::ICON_SEARCH, 20);
        engine_icon_slot.pack_start(&init_ic, false, false, 0);

        let search_entry = gtk::Entry::new();
        search_entry.style_context().add_class("shoclaw-omnibar");
        search_entry.set_hexpand(true);
        search_entry.set_placeholder_text(Some("Search with Brave Search or enter address"));

        omnibar_box.pack_start(&engine_icon_slot, false, false, 2);
        omnibar_box.pack_start(&search_entry, true, true, 0);

        let p_search = proxy.clone();
        search_entry.connect_activate(move |entry| {
            let text = entry.text().to_string();
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                let _ = p_search.send_event(AppEvent::Navigate(trimmed.to_string()));
            }
        });

        let dock = gtk::FlowBox::new();
        dock.set_selection_mode(gtk::SelectionMode::None);
        dock.set_homogeneous(true);
        dock.set_max_children_per_line(8);
        dock.set_row_spacing(16);
        dock.set_column_spacing(14);
        dock.set_halign(gtk::Align::Center);

        let recent_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        recent_box.set_halign(gtk::Align::Center);
        recent_box.set_no_show_all(true);
        recent_box.set_visible(false);

        center.pack_start(&brand_row, false, false, 0);
        center.pack_start(&omnibar_box, false, false, 4);
        center.pack_start(&dock, false, false, 8);
        center.pack_start(&recent_box, false, false, 4);

        let wallpaper_state = std::rc::Rc::new(std::cell::RefCell::new(resolve_wallpaper("bg2")));
        let bg_area = gtk::DrawingArea::new();
        bg_area.set_hexpand(true);
        bg_area.set_vexpand(true);
        {
            let ws = wallpaper_state.clone();
            bg_area.connect_draw(move |w, cr| {
                let aw = w.allocated_width().max(1) as f64;
                let ah = w.allocated_height().max(1) as f64;
                match &*ws.borrow() {
                    WallpaperKind::Image(pb) => {
                        let pw = pb.width().max(1) as f64;
                        let ph = pb.height().max(1) as f64;
                        let scale = (aw / pw).max(ah / ph);
                        let dx = (aw / scale - pw) * 0.5;
                        let dy = (ah / scale - ph) * 0.5;
                        let _ = cr.save();
                        cr.scale(scale, scale);
                        cr.set_source_pixbuf(pb, dx, dy);
                        let _ = cr.paint();
                        let _ = cr.restore();
                        cr.set_source_rgba(0.04, 0.047, 0.07, 0.22);
                        let _ = cr.paint();
                    }
                    WallpaperKind::SolidBlack => {
                        cr.set_source_rgb(0.0, 0.0, 0.0);
                        let _ = cr.paint();
                    }
                    WallpaperKind::ObsidianDark => {
                        // Let GTK theme (.shoclaw-startpage) paint dark/light surface natively
                        return gtk::glib::Propagation::Proceed;
                    }
                }
                gtk::glib::Propagation::Stop
            });
        }

        let sp_overlay = gtk::Overlay::new();
        sp_overlay.set_hexpand(true);
        sp_overlay.set_vexpand(true);
        sp_overlay.add(&bg_area);
        sp_overlay.add_overlay(&center);

        root.pack_start(&sp_overlay, true, true, 0);
        root.show_all();

        let sp = Self {
            root,
            brand_row,
            omnibar_box,
            engine_icon_slot,
            search_entry,
            dock,
            recent_box,
            bg_area,
            wallpaper_state,
            proxy,
        };
        sp.render_shortcuts(initial_shortcuts);
        sp
    }

    pub fn update_search_engine(
        &self,
        active_template: &str,
        engines: &[crate::config::SearchEngineEntry],
    ) {
        use crate::ui::{favicon, icons};
        use gtk::prelude::*;

        let active = engines
            .iter()
            .find(|e| e.url_template == active_template)
            .or_else(|| engines.iter().find(|e| e.enabled))
            .or_else(|| engines.first());

        let (name, active_url) = if let Some(eng) = active {
            (eng.name.clone(), eng.url_template.clone())
        } else {
            ("Search".to_string(), active_template.to_string())
        };

        self.engine_icon_slot
            .foreach(|c| self.engine_icon_slot.remove(c));
        let icon = icons::search_engine_icon(&active_url, 22)
            .unwrap_or_else(|| favicon::favicon_image(&active_url, 22));
        icon.set_valign(gtk::Align::Center);
        self.engine_icon_slot.pack_start(&icon, false, false, 0);
        self.engine_icon_slot.show_all();

        self.search_entry
            .set_placeholder_text(Some(&format!("Search with {} or enter address", name)));
    }

    pub fn render_shortcuts(&self, shortcuts: &[ShortcutConfig]) {
        self.render_shortcuts_limit(shortcuts, 0);
    }

    pub fn apply_settings(
        &self,
        cfg: &StartpageConfig,
        shortcuts: &[ShortcutConfig],
        history: &[HistoryEntry],
        bookmarks: &[BookmarkEntry],
        downloads: &[DownloadEntry],
    ) {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        *self.wallpaper_state.borrow_mut() = resolve_wallpaper(&cfg.wallpaper);
        self.bg_area.queue_draw();

        self.brand_row.set_visible(cfg.show_logo);
        self.omnibar_box.set_visible(cfg.show_search);
        self.dock.set_visible(cfg.show_shortcuts);
        self.render_shortcuts_limit(shortcuts, cfg.shortcut_rows);

        self.recent_box.foreach(|c| self.recent_box.remove(c));
        let mut added_recent = false;
        if cfg.show_recent_activity {
            let make_card = |tag: &str, title: &str, target: String, is_nav: bool| {
                let btn = gtk::Button::new();
                btn.style_context().add_class("shoclaw-recent-card");
                btn.set_relief(gtk::ReliefStyle::None);
                let bx = gtk::Box::new(gtk::Orientation::Vertical, 2);
                bx.set_size_request(160, -1);
                let t1 = gtk::Label::new(Some(tag));
                t1.style_context().add_class("shoclaw-pw-field-lbl");
                t1.set_xalign(0.0);
                let t2 = gtk::Label::new(Some(title));
                t2.set_xalign(0.0);
                t2.set_ellipsize(gtk::pango::EllipsizeMode::End);
                t2.set_max_width_chars(22);
                bx.pack_start(&t1, false, false, 0);
                bx.pack_start(&t2, false, false, 0);
                btn.add(&bx);
                let p = self.proxy.clone();
                btn.connect_clicked(move |_| {
                    if is_nav {
                        let _ = p.send_event(AppEvent::Navigate(target.clone()));
                    } else {
                        let _ = p.send_event(AppEvent::OpenDownloads);
                    }
                });
                btn
            };
            if cfg.recent_visited {
                if let Some(h) = history.first() {
                    self.recent_box.pack_start(
                        &make_card("RECENT VISIT", &h.title, h.url.clone(), true),
                        false,
                        false,
                        0,
                    );
                    added_recent = true;
                }
            }
            if cfg.recent_bookmarks {
                if let Some(bm) = bookmarks.iter().find(|b| !b.is_separator()) {
                    self.recent_box.pack_start(
                        &make_card("RECENT BOOKMARK", &bm.title, bm.url.clone(), true),
                        false,
                        false,
                        0,
                    );
                    added_recent = true;
                }
            }
            if cfg.recent_download {
                if let Some(dl) = downloads.first() {
                    self.recent_box.pack_start(
                        &make_card("RECENT DOWNLOAD", &dl.filename, String::new(), false),
                        false,
                        false,
                        0,
                    );
                    added_recent = true;
                }
            }
        }
        if added_recent {
            self.recent_box.show_all();
            self.recent_box.set_visible(true);
        } else {
            self.recent_box.set_visible(false);
        }
    }

    pub fn render_shortcuts_limit(&self, shortcuts: &[ShortcutConfig], max_rows: usize) {
        use crate::browser::AppEvent;
        use crate::ui::{favicon, icons};
        use gtk::prelude::*;

        self.dock.foreach(|child| {
            self.dock.remove(child);
        });

        let limit = match max_rows {
            1 => 7,
            2 => 15,
            _ => usize::MAX,
        };
        for (idx, shortcut) in shortcuts.iter().take(limit).enumerate() {
            let col = gtk::Box::new(gtk::Orientation::Vertical, 6);
            col.set_halign(gtk::Align::Center);

            let wrap = gtk::Box::new(gtk::Orientation::Vertical, 0);
            wrap.style_context().add_class("shoclaw-shortcut-wrap");
            wrap.set_halign(gtk::Align::Center);

            let tile_overlay = gtk::Overlay::new();
            tile_overlay.set_halign(gtk::Align::Center);

            let btn = gtk::Button::new();
            btn.style_context().add_class("shoclaw-shortcut-btn");
            btn.set_tooltip_text(Some(&shortcut.url));
            let icon = favicon::favicon_image(&shortcut.url, 28);
            btn.set_image(Some(&icon));

            let p_nav = self.proxy.clone();
            let target_url = shortcut.url.clone();
            btn.connect_clicked(move |_| {
                let _ = p_nav.send_event(AppEvent::Navigate(target_url.clone()));
            });

            // Hover-revealed "..." circular menu button
            let menu_btn = gtk::Button::with_label("⋯");
            menu_btn.style_context().add_class("shoclaw-shortcut-menu-btn");
            menu_btn.set_halign(gtk::Align::End);
            menu_btn.set_valign(gtk::Align::Start);
            menu_btn.set_tooltip_text(Some("Options"));

            let menu_popover = gtk::Popover::new(Some(&menu_btn));
            menu_popover.style_context().add_class("shoclaw-popover");
            menu_popover.set_position(gtk::PositionType::Bottom);

            let menu_stack = gtk::Stack::new();
            menu_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
            menu_stack.set_transition_duration(120);

            // Menu view
            let menu_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
            menu_box.set_border_width(8);
            menu_box.set_size_request(180, -1);

            let make_menu_item = |label: &str, danger: bool| {
                let b = gtk::Button::with_label(label);
                b.style_context().add_class("shoclaw-menu-item");
                if danger {
                    b.style_context().add_class("shoclaw-menu-danger");
                }
                if let Some(child) = b.child() {
                    if let Ok(l) = child.downcast::<gtk::Label>() {
                        l.set_xalign(0.0);
                    }
                }
                b
            };

            let open_tab_item = make_menu_item("Open in New Tab", false);
            let p_open = self.proxy.clone();
            let open_url = shortcut.url.clone();
            let pop_open_tab = menu_popover.clone();
            open_tab_item.connect_clicked(move |_| {
                let _ = p_open.send_event(AppEvent::OpenUrlInNewTab(open_url.clone()));
                pop_open_tab.popdown();
            });

            let edit_item = make_menu_item("Edit Shortcut", false);
            let stack_to_edit = menu_stack.clone();
            edit_item.connect_clicked(move |_| {
                stack_to_edit.set_visible_child_name("edit");
            });

            let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
            sep.style_context().add_class("shoclaw-divider");

            let remove_item = make_menu_item("Remove", true);
            let p_del = self.proxy.clone();
            let pop_del = menu_popover.clone();
            remove_item.connect_clicked(move |_| {
                let _ = p_del.send_event(AppEvent::RemoveShortcut(idx));
                pop_del.popdown();
            });

            menu_box.pack_start(&open_tab_item, false, false, 0);
            menu_box.pack_start(&edit_item, false, false, 0);
            menu_box.pack_start(&sep, false, false, 2);
            menu_box.pack_start(&remove_item, false, false, 0);

            // Inline edit view inside the same popover
            let edit_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
            edit_box.set_border_width(12);
            edit_box.set_size_request(240, -1);

            let edit_title = gtk::Label::new(Some("Edit Shortcut"));
            edit_title.style_context().add_class("shoclaw-settings-section");
            edit_title.set_xalign(0.0);

            let edit_name = gtk::Entry::new();
            edit_name.style_context().add_class("shoclaw-input");
            edit_name.set_text(&shortcut.name);

            let edit_url = gtk::Entry::new();
            edit_url.style_context().add_class("shoclaw-input");
            edit_url.set_text(&shortcut.url);

            let edit_actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let cancel_btn = gtk::Button::with_label("Cancel");
            cancel_btn.style_context().add_class("shoclaw-secondary-btn");
            let stack_back = menu_stack.clone();
            cancel_btn.connect_clicked(move |_| {
                stack_back.set_visible_child_name("menu");
            });

            let save_edit_btn = gtk::Button::with_label("Save");
            save_edit_btn.style_context().add_class("shoclaw-primary-btn");
            let p_edit = self.proxy.clone();
            let en_c = edit_name.clone();
            let eu_c = edit_url.clone();
            let pop_edit = menu_popover.clone();
            save_edit_btn.connect_clicked(move |_| {
                let name = en_c.text().trim().to_string();
                let raw_url = eu_c.text().trim().to_string();
                if name.is_empty() || raw_url.is_empty() {
                    return;
                }
                let url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
                    raw_url
                } else {
                    format!("https://{}", raw_url)
                };
                let _ = p_edit.send_event(AppEvent::EditShortcut {
                    index: idx,
                    name,
                    url,
                });
                pop_edit.popdown();
            });

            edit_actions.pack_start(&cancel_btn, true, true, 0);
            edit_actions.pack_start(&save_edit_btn, true, true, 0);

            edit_box.pack_start(&edit_title, false, false, 0);
            edit_box.pack_start(&edit_name, false, false, 0);
            edit_box.pack_start(&edit_url, false, false, 0);
            edit_box.pack_start(&edit_actions, false, false, 2);

            menu_stack.add_named(&menu_box, "menu");
            menu_stack.add_named(&edit_box, "edit");
            menu_stack.show_all();
            menu_popover.add(&menu_stack);

            let pop_trigger = menu_popover.clone();
            let stack_reset = menu_stack.clone();
            menu_btn.connect_clicked(move |_| {
                stack_reset.set_visible_child_name("menu");
                pop_trigger.popup();
            });

            // Track hover across both the tile button and the "..." overlay button
            let btn_hovered = std::rc::Rc::new(std::cell::Cell::new(false));
            let menu_hovered = std::rc::Rc::new(std::cell::Cell::new(false));
            let sync_vis = {
                let bh = btn_hovered.clone();
                let mh = menu_hovered.clone();
                let mb = menu_btn.clone();
                move || {
                    let ctx = mb.style_context();
                    if bh.get() || mh.get() {
                        ctx.add_class("is-visible");
                    } else {
                        ctx.remove_class("is-visible");
                    }
                }
            };

            {
                let bh = btn_hovered.clone();
                let sync = sync_vis.clone();
                btn.connect_enter_notify_event(move |_, _| {
                    bh.set(true);
                    sync();
                    gtk::glib::Propagation::Proceed
                });
            }
            {
                let bh = btn_hovered.clone();
                let sync = sync_vis.clone();
                btn.connect_leave_notify_event(move |_, _| {
                    bh.set(false);
                    sync();
                    gtk::glib::Propagation::Proceed
                });
            }
            {
                let mh = menu_hovered.clone();
                let sync = sync_vis.clone();
                menu_btn.connect_enter_notify_event(move |_, _| {
                    mh.set(true);
                    sync();
                    gtk::glib::Propagation::Proceed
                });
            }
            {
                let mh = menu_hovered.clone();
                let sync = sync_vis.clone();
                menu_btn.connect_leave_notify_event(move |_, _| {
                    mh.set(false);
                    sync();
                    gtk::glib::Propagation::Proceed
                });
            }

            tile_overlay.add(&btn);
            tile_overlay.add_overlay(&menu_btn);
            wrap.pack_start(&tile_overlay, false, false, 0);

            let lbl = gtk::Label::new(Some(&shortcut.name));
            lbl.style_context().add_class("shoclaw-shortcut-label");
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            lbl.set_max_width_chars(10);

            col.pack_start(&wrap, false, false, 0);
            col.pack_start(&lbl, false, false, 0);
            self.dock.insert(&col, -1);
        }

        // "+" Add tile
        let add_col = gtk::Box::new(gtk::Orientation::Vertical, 6);
        add_col.set_halign(gtk::Align::Center);

        let add_btn = gtk::Button::new();
        add_btn.style_context().add_class("shoclaw-shortcut-btn");
        add_btn.set_halign(gtk::Align::Center);
        add_btn.set_tooltip_text(Some("Add shortcut"));
        add_btn.set_image(Some(&icons::svg_image(icons::ICON_PLUS, 22)));

        let popover = gtk::Popover::new(Some(&add_btn));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Bottom);

        let pop_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        pop_box.set_border_width(14);
        pop_box.set_size_request(260, -1);

        let pop_title = gtk::Label::new(Some("Add Shortcut"));
        pop_title.style_context().add_class("shoclaw-settings-section");
        pop_title.set_xalign(0.0);

        let name_entry = gtk::Entry::new();
        name_entry.style_context().add_class("shoclaw-input");
        name_entry.set_placeholder_text(Some("Name (e.g. ChatGPT)"));

        let url_entry = gtk::Entry::new();
        url_entry.style_context().add_class("shoclaw-input");
        url_entry.set_placeholder_text(Some("URL (e.g. chatgpt.com)"));

        let save_btn = gtk::Button::with_label("Add");
        save_btn.style_context().add_class("shoclaw-primary-btn");

        let p_save = self.proxy.clone();
        let name_c = name_entry.clone();
        let url_c = url_entry.clone();
        let pop_c = popover.clone();
        let submit_fn = move || {
            let name = name_c.text().trim().to_string();
            let raw_url = url_c.text().trim().to_string();
            if name.is_empty() || raw_url.is_empty() {
                return;
            }
            let url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
                raw_url
            } else {
                format!("https://{}", raw_url)
            };
            let _ = p_save.send_event(AppEvent::AddShortcut { name, url });
            name_c.set_text("");
            url_c.set_text("");
            pop_c.popdown();
        };

        let submit_btn = submit_fn.clone();
        save_btn.connect_clicked(move |_| submit_btn());
        url_entry.connect_activate(move |_| submit_fn());

        pop_box.pack_start(&pop_title, false, false, 0);
        pop_box.pack_start(&name_entry, false, false, 0);
        pop_box.pack_start(&url_entry, false, false, 0);
        pop_box.pack_start(&save_btn, false, false, 2);
        pop_box.show_all();
        popover.add(&pop_box);

        let pop_open = popover.clone();
        let name_focus = name_entry.clone();
        add_btn.connect_clicked(move |_| {
            pop_open.popup();
            name_focus.grab_focus();
        });

        let add_lbl = gtk::Label::new(Some("Add"));
        add_lbl.style_context().add_class("shoclaw-shortcut-label");

        add_col.pack_start(&add_btn, false, false, 0);
        add_col.pack_start(&add_lbl, false, false, 0);
        self.dock.insert(&add_col, -1);
        self.dock.show_all();
    }

    pub fn focus_search(&self) {
        use gtk::prelude::*;
        self.search_entry.set_text("");
        self.search_entry.grab_focus();
    }
}

#[cfg(test)]
mod tests {
    use crate::config::default_shortcuts;

    #[test]
    fn test_default_shortcuts_valid() {
        let defaults = default_shortcuts();
        assert_eq!(defaults.len(), 6);
        assert!(defaults.iter().all(|s| s.url.starts_with("https://")));
    }
}

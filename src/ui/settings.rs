pub const SETTINGS_CATEGORIES: &[(&str, &str)] = &[
    ("home", "Home & Startup"),
    ("search", "Search"),
    ("privacy", "Privacy & Security"),
    ("passwords", "Passwords & Autofill"),
    ("appearance", "Appearance"),
    ("downloads", "Downloads"),
    ("tabs", "Tabs & Browsing"),
    ("shortcuts", "Shortcuts"),
];

pub const SHORTCUT_ROWS: &[(&str, &str)] = &[
    ("Command Palette", "Ctrl + K"),
    ("New Tab", "Ctrl + T"),
    ("Close Tab", "Ctrl + W"),
    ("Reopen Closed Tab", "Ctrl + Shift + T"),
    ("Toggle Sidebar", "Ctrl + B"),
    ("Zen Mode (Hide Sidebar)", "Ctrl + Shift + B"),
    ("Toggle Split View", "Ctrl + Shift + S"),
    ("Find in Page", "Ctrl + F"),
    ("Zoom In / Out / Reset", "Ctrl + / - / 0"),
    ("Bookmark Page", "Ctrl + D"),
    ("Bookmarks Drawer", "Ctrl + Shift + O"),
    ("History Drawer / Full", "Ctrl + H / Ctrl + Shift + H"),
    ("Downloads", "Ctrl + J"),
    ("Developer Tools", "F12 / Ctrl + Shift + I"),
    ("Responsive Design Mode", "Ctrl + Shift + M"),
    ("Open Settings", "Ctrl + ,"),
    ("Reload Page", "Ctrl + R"),
    ("Back / Forward", "Alt + ← / →"),
    ("Quit Shoclaw", "Ctrl + Q"),
];

#[cfg(target_os = "linux")]
pub struct NativeSettings {
    pub root: gtk::Box,
    stack: gtk::Stack,
    nav_buttons: Vec<(String, gtk::Button)>,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
}

#[cfg(target_os = "linux")]
impl NativeSettings {
    pub fn new(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        config: &crate::config::Config,
        site_prefs: &crate::storage::SitePrefsStore,
        password_count: usize,
    ) -> Self {
        use gtk::prelude::*;

        let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        root.style_context().add_class("shoclaw-settings");
        root.set_hexpand(true);
        root.set_vexpand(true);

        let rail = gtk::Box::new(gtk::Orientation::Vertical, 6);
        rail.style_context().add_class("shoclaw-settings-rail");
        rail.set_size_request(230, -1);
        rail.set_border_width(20);

        let heading = gtk::Label::new(Some("Settings"));
        heading.style_context().add_class("shoclaw-settings-heading");
        heading.set_xalign(0.0);
        rail.pack_start(&heading, false, false, 8);

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(140);
        stack.set_hexpand(true);
        stack.set_vexpand(true);

        let mut nav_buttons: Vec<(String, gtk::Button)> = Vec::new();
        for &(id, label) in SETTINGS_CATEGORIES {
            let btn = gtk::Button::with_label(label);
            btn.style_context().add_class("shoclaw-settings-nav-btn");
            if id == "home" {
                btn.style_context().add_class("shoclaw-settings-nav-active");
            }
            if let Some(child) = btn.child() {
                if let Ok(lbl) = child.downcast::<gtk::Label>() {
                    lbl.set_xalign(0.0);
                }
            }
            rail.pack_start(&btn, false, false, 0);
            nav_buttons.push((id.to_string(), btn));
        }

        let switch_category = {
            let stack_c = stack.clone();
            let btns_c = nav_buttons.clone();
            move |target_id: &str| {
                stack_c.set_visible_child_name(target_id);
                for (bid, b) in &btns_c {
                    let ctx = b.style_context();
                    if bid == target_id {
                        ctx.add_class("shoclaw-settings-nav-active");
                    } else {
                        ctx.remove_class("shoclaw-settings-nav-active");
                    }
                }
            }
        };

        for (target_id, btn) in &nav_buttons {
            let sw = switch_category.clone();
            let id_owned = target_id.clone();
            btn.connect_clicked(move |_| sw(&id_owned));
        }

        let right_col = gtk::Box::new(gtk::Orientation::Vertical, 0);
        right_col.set_hexpand(true);
        right_col.set_vexpand(true);

        let search_bar_wrap = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        search_bar_wrap.set_margin_start(28);
        search_bar_wrap.set_margin_top(20);
        search_bar_wrap.set_margin_bottom(4);
        let find_entry = gtk::Entry::new();
        find_entry.style_context().add_class("shoclaw-bm-search");
        find_entry.set_placeholder_text(Some("Find in Settings"));
        find_entry.set_size_request(460, -1);
        let sw_search = switch_category;
        find_entry.connect_changed(move |e| {
            let q = e.text().trim().to_lowercase();
            if q.is_empty() {
                return;
            }
            if ["password", "autofill", "login", "credential", "primary", "csv", "generate"]
                .iter()
                .any(|k| q.contains(k))
            {
                sw_search("passwords");
            } else if [
                "adblock", "shield", "cookie", "privacy", "history", "tracker", "doh", "dns",
                "https", "dnt", "gpc",
            ]
            .iter()
            .any(|k| q.contains(k))
            {
                sw_search("privacy");
            } else if ["search", "google", "brave", "duck", "bing", "perplexity", "keyword", "suggest"]
                .iter()
                .any(|k| q.contains(k))
            {
                sw_search("search");
            } else if ["home", "startup", "session", "bookmark", "wallpaper", "recent"]
                .iter()
                .any(|k| q.contains(k))
            {
                sw_search("home");
            } else if ["download", "folder", "pdf"]
                .iter()
                .any(|k| q.contains(k))
            {
                sw_search("downloads");
            } else if ["tab", "sleep", "memory", "ram", "audio", "pin", "hibernate", "mute", "gpu", "hardware", "scroll"]
                .iter()
                .any(|k| q.contains(k))
            {
                sw_search("tabs");
            } else if ["shortcut", "key", "ctrl"]
                .iter()
                .any(|k| q.contains(k))
            {
                sw_search("shortcuts");
            } else if ["zoom", "sidebar", "theme", "appearance", "accent", "color", "density", "font"]
                .iter()
                .any(|k| q.contains(k))
            {
                sw_search("appearance");
            }
        });
        search_bar_wrap.pack_start(&find_entry, false, false, 0);

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_overlay_scrolling(true);
        scroll.style_context().add_class("shoclaw-clean-scroll");
        scroll.set_hexpand(true);
        scroll.set_vexpand(true);
        scroll.add(&stack);

        right_col.pack_start(&search_bar_wrap, false, false, 0);
        right_col.pack_start(&scroll, true, true, 0);

        root.pack_start(&rail, false, false, 0);
        root.pack_start(&right_col, true, true, 0);

        let inst = Self {
            root,
            stack,
            nav_buttons,
            proxy,
        };
        inst.refresh(config, site_prefs, password_count);
        inst.root.show_all();
        inst
    }

    pub fn refresh(
        &self,
        config: &crate::config::Config,
        site_prefs: &crate::storage::SitePrefsStore,
        password_count: usize,
    ) {
        use gtk::prelude::*;

        let current_name = self
            .stack
            .visible_child_name()
            .map(|s| s.to_string())
            .unwrap_or_else(|| "home".to_string());

        self.stack.foreach(|c| self.stack.remove(c));

        self.stack
            .add_named(&Self::build_home_page(self.proxy.clone(), config), "home");
        self.stack
            .add_named(&Self::build_search_page(self.proxy.clone(), config), "search");
        self.stack.add_named(
            &Self::build_privacy_page(self.proxy.clone(), config, site_prefs),
            "privacy",
        );
        self.stack.add_named(
            &Self::build_passwords_page(self.proxy.clone(), config, password_count),
            "passwords",
        );
        self.stack.add_named(
            &Self::build_appearance_page(self.proxy.clone(), config),
            "appearance",
        );
        self.stack.add_named(
            &Self::build_downloads_page(self.proxy.clone(), config),
            "downloads",
        );
        self.stack
            .add_named(&Self::build_tabs_page(self.proxy.clone(), config), "tabs");
        self.stack.add_named(
            &Self::build_shortcuts_page(self.proxy.clone(), config),
            "shortcuts",
        );

        self.stack.show_all();
        self.stack.set_visible_child_name(&current_name);
        for (bid, b) in &self.nav_buttons {
            let ctx = b.style_context();
            if bid == &current_name {
                ctx.add_class("shoclaw-settings-nav-active");
            } else {
                ctx.remove_class("shoclaw-settings-nav-active");
            }
        }
    }

    fn make_page(title_text: &str) -> gtk::Box {
        use gtk::prelude::*;
        let page = gtk::Box::new(gtk::Orientation::Vertical, 16);
        page.set_border_width(28);
        page.set_halign(gtk::Align::Start);
        page.set_size_request(620, -1);

        let title = gtk::Label::new(Some(title_text));
        title.style_context().add_class("shoclaw-settings-heading");
        title.set_xalign(0.0);
        page.pack_start(&title, false, false, 0);
        page
    }

    fn make_card() -> gtk::Box {
        use gtk::prelude::*;
        let card = gtk::Box::new(gtk::Orientation::Vertical, 12);
        card.style_context().add_class("shoclaw-settings-card");
        card
    }

    fn make_section(text: &str) -> gtk::Label {
        use gtk::prelude::*;
        let lbl = gtk::Label::new(Some(text));
        lbl.style_context().add_class("shoclaw-settings-section");
        lbl.set_xalign(0.0);
        lbl
    }

    fn make_switch_row<F>(label: &str, subtitle: Option<&str>, active: bool, on_toggle: F) -> gtk::Box
    where
        F: Fn(bool) + 'static,
    {
        use gtk::prelude::*;
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let text_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let l = gtk::Label::new(Some(label));
        l.set_xalign(0.0);
        text_col.pack_start(&l, false, false, 0);
        if let Some(sub) = subtitle {
            let s = gtk::Label::new(Some(sub));
            s.style_context().add_class("shoclaw-muted");
            s.set_xalign(0.0);
            s.set_line_wrap(true);
            text_col.pack_start(&s, false, false, 0);
        }
        let sw = gtk::Switch::new();
        sw.set_valign(gtk::Align::Center);
        sw.set_active(active);
        sw.connect_state_set(move |_, val| {
            on_toggle(val);
            gtk::glib::Propagation::Proceed
        });
        row.pack_start(&text_col, true, true, 0);
        row.pack_end(&sw, false, false, 0);
        row
    }

    fn build_home_page(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        config: &crate::config::Config,
    ) -> gtk::Box {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let page = Self::make_page("Home & Startup");

        // Card 1: Default Browser
        let def_card = Self::make_card();
        def_card.pack_start(&Self::make_section("Default Browser"), false, false, 0);
        let def_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        def_row.style_context().add_class("shoclaw-settings-subrow");
        let is_def = crate::ui::theme::is_default_browser();
        let def_lbl = gtk::Label::new(Some(if is_def {
            "Shoclaw is currently your default browser."
        } else {
            "Shoclaw is not currently your default browser."
        }));
        def_lbl.set_xalign(0.0);
        def_row.pack_start(&def_lbl, true, true, 0);
        if !is_def {
            let set_def = gtk::Button::with_label("Make Default");
            set_def.style_context().add_class("shoclaw-primary-btn");
            let p_def = proxy.clone();
            let lbl_c = def_lbl.clone();
            set_def.connect_clicked(move |b| {
                let _ = p_def.send_event(AppEvent::SetDefaultBrowser);
                lbl_c.set_text("Shoclaw set as your default browser.");
                b.set_visible(false);
            });
            def_row.pack_end(&set_def, false, false, 0);
        }
        def_card.pack_start(&def_row, false, false, 0);
        page.pack_start(&def_card, false, false, 0);

        // Card 2: Startup
        let start_card = Self::make_card();
        start_card.pack_start(&Self::make_section("Startup"), false, false, 0);
        let p_res = proxy.clone();
        start_card.pack_start(
            &Self::make_switch_row(
                "Open previous windows and tabs",
                Some("Restores tabs as 0-MB sleeping entries until clicked"),
                config.general.restore_session,
                move |a| {
                    let _ = p_res.send_event(AppEvent::SetRestoreSession(a));
                },
            ),
            false,
            false,
            0,
        );
        let p_bm = proxy.clone();
        start_card.pack_start(
            &Self::make_switch_row(
                "Show Bookmarks Toolbar on Start Page",
                None,
                config.general.show_bookmarks_bar,
                move |a| {
                    let _ = p_bm.send_event(AppEvent::SetShowBookmarksBar(a));
                },
            ),
            false,
            false,
            0,
        );
        page.pack_start(&start_card, false, false, 0);

        // Card 3: Homepage and new windows / new tabs
        let hp_card = Self::make_card();
        hp_card.pack_start(&Self::make_section("Homepage & New Tabs"), false, false, 0);

        let hp_lbl = gtk::Label::new(Some("Homepage URL"));
        hp_lbl.style_context().add_class("shoclaw-muted");
        hp_lbl.set_xalign(0.0);
        let home_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let home_entry = gtk::Entry::new();
        home_entry.style_context().add_class("shoclaw-input");
        home_entry.set_text(&config.general.homepage);

        let save_home = gtk::Button::with_label("Save");
        save_home.style_context().add_class("shoclaw-primary-btn");
        {
            let he = home_entry.clone();
            let p = proxy.clone();
            save_home.connect_clicked(move |_| {
                let u = he.text().trim().to_string();
                if !u.is_empty() {
                    let _ = p.send_event(AppEvent::UpdateHomepage(u));
                }
            });
        }
        let reset_home = gtk::Button::with_label("Restore Defaults");
        reset_home.style_context().add_class("shoclaw-secondary-btn");
        {
            let he = home_entry.clone();
            let p = proxy.clone();
            reset_home.connect_clicked(move |_| {
                he.set_text("shoclaw://start");
                let _ = p.send_event(AppEvent::UpdateHomepage("shoclaw://start".to_string()));
                let _ = p.send_event(AppEvent::UpdateNewTabUrl("shoclaw://start".to_string()));
            });
        }
        home_row.pack_start(&home_entry, true, true, 0);
        home_row.pack_end(&reset_home, false, false, 0);
        home_row.pack_end(&save_home, false, false, 0);

        let nt_lbl = gtk::Label::new(Some("New tabs open with"));
        nt_lbl.style_context().add_class("shoclaw-muted");
        nt_lbl.set_xalign(0.0);
        let nt_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let nt_choices = [
            ("Shoclaw Home", "shoclaw://start"),
            ("Blank Page", "about:blank"),
            ("Homepage", config.general.homepage.as_str()),
        ];
        let mut nt_btns: Vec<(String, gtk::Button)> = Vec::new();
        for (lbl, target) in nt_choices {
            let b = gtk::Button::with_label(lbl);
            let active = config.general.new_tab_url == target;
            b.style_context().add_class(if active {
                "shoclaw-primary-btn"
            } else {
                "shoclaw-secondary-btn"
            });
            nt_row.pack_start(&b, false, false, 0);
            nt_btns.push((target.to_string(), b));
        }
        let all_nt = nt_btns.clone();
        for (target, btn) in nt_btns {
            let p = proxy.clone();
            let siblings = all_nt.clone();
            btn.connect_clicked(move |_| {
                for (t, sb) in &siblings {
                    let ctx = sb.style_context();
                    if t == &target {
                        ctx.remove_class("shoclaw-secondary-btn");
                        ctx.add_class("shoclaw-primary-btn");
                    } else {
                        ctx.remove_class("shoclaw-primary-btn");
                        ctx.add_class("shoclaw-secondary-btn");
                    }
                }
                let _ = p.send_event(AppEvent::UpdateNewTabUrl(target.clone()));
            });
        }

        hp_card.pack_start(&hp_lbl, false, false, 0);
        hp_card.pack_start(&home_row, false, false, 0);
        hp_card.pack_start(&nt_lbl, false, false, 4);
        hp_card.pack_start(&nt_row, false, false, 0);
        page.pack_start(&hp_card, false, false, 0);

        // Card 4: Shoclaw Home customization
        let sp_card = Self::make_card();
        sp_card.pack_start(&Self::make_section("Shoclaw Home Content"), false, false, 0);

        let sp_state = std::rc::Rc::new(std::cell::RefCell::new(config.startpage.clone()));
        let emit_sp = {
            let st = sp_state.clone();
            let p = proxy.clone();
            move || {
                let _ = p.send_event(AppEvent::UpdateStartpageConfig(st.borrow().clone()));
            }
        };

        let wp_lbl = gtk::Label::new(Some("Wallpaper"));
        wp_lbl.style_context().add_class("shoclaw-muted");
        wp_lbl.set_xalign(0.0);
        let wp_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let wp_presets = [
            ("Shoclaw Ember", "bg2"),
            ("Shoclaw Crimson", "bg1"),
            ("Obsidian / Theme", "dark"),
            ("Pure Black", "pure_black"),
        ];
        let cur_wp = if config.startpage.wallpaper == "default" {
            "bg2"
        } else {
            config.startpage.wallpaper.as_str()
        };
        let mut wp_btns: Vec<(String, gtk::Button)> = Vec::new();
        for (lbl, key) in wp_presets {
            let b = gtk::Button::with_label(lbl);
            b.style_context().add_class(if cur_wp == key {
                "shoclaw-primary-btn"
            } else {
                "shoclaw-secondary-btn"
            });
            wp_row.pack_start(&b, false, false, 0);
            wp_btns.push((key.to_string(), b));
        }
        let custom_wp_btn = gtk::Button::with_label("Choose Image...");
        custom_wp_btn.style_context().add_class("shoclaw-secondary-btn");
        wp_row.pack_end(&custom_wp_btn, false, false, 0);

        let all_wp = wp_btns.clone();
        for (key, btn) in wp_btns {
            let st = sp_state.clone();
            let em = emit_sp.clone();
            let siblings = all_wp.clone();
            btn.connect_clicked(move |_| {
                st.borrow_mut().wallpaper = key.clone();
                for (k, sb) in &siblings {
                    let ctx = sb.style_context();
                    if k == &key {
                        ctx.remove_class("shoclaw-secondary-btn");
                        ctx.add_class("shoclaw-primary-btn");
                    } else {
                        ctx.remove_class("shoclaw-primary-btn");
                        ctx.add_class("shoclaw-secondary-btn");
                    }
                }
                em();
            });
        }
        {
            let st = sp_state.clone();
            let em = emit_sp.clone();
            let siblings = all_wp;
            custom_wp_btn.connect_clicked(move |b| {
                let win = b.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok());
                let dlg = gtk::FileChooserDialog::new(
                    Some("Choose Wallpaper Image"),
                    win.as_ref(),
                    gtk::FileChooserAction::Open,
                );
                dlg.add_buttons(&[
                    ("Cancel", gtk::ResponseType::Cancel),
                    ("Open", gtk::ResponseType::Accept),
                ]);
                let filter = gtk::FileFilter::new();
                filter.set_name(Some("Images"));
                filter.add_mime_type("image/png");
                filter.add_mime_type("image/jpeg");
                filter.add_mime_type("image/webp");
                dlg.add_filter(filter);
                if dlg.run() == gtk::ResponseType::Accept {
                    if let Some(path) = dlg.filename() {
                        st.borrow_mut().wallpaper = path.to_string_lossy().to_string();
                        for (_, sb) in &siblings {
                            sb.style_context().remove_class("shoclaw-primary-btn");
                            sb.style_context().add_class("shoclaw-secondary-btn");
                        }
                        em();
                    }
                }
                dlg.close();
            });
        }

        sp_card.pack_start(&wp_lbl, false, false, 0);
        sp_card.pack_start(&wp_row, false, false, 0);

        {
            let st = sp_state.clone();
            let em = emit_sp.clone();
            sp_card.pack_start(
                &Self::make_switch_row("Shoclaw logo", None, config.startpage.show_logo, move |v| {
                    st.borrow_mut().show_logo = v;
                    em();
                }),
                false,
                false,
                0,
            );
        }
        {
            let st = sp_state.clone();
            let em = emit_sp.clone();
            sp_card.pack_start(
                &Self::make_switch_row("Web search bar", None, config.startpage.show_search, move |v| {
                    st.borrow_mut().show_search = v;
                    em();
                }),
                false,
                false,
                0,
            );
        }
        {
            let st = sp_state.clone();
            let em = emit_sp.clone();
            sp_card.pack_start(
                &Self::make_switch_row("Shortcuts dock", None, config.startpage.show_shortcuts, move |v| {
                    st.borrow_mut().show_shortcuts = v;
                    em();
                }),
                false,
                false,
                0,
            );
        }

        let rows_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let rows_lbl = gtk::Label::new(Some("Shortcut rows"));
        rows_lbl.set_xalign(0.0);
        rows_row.pack_start(&rows_lbl, true, true, 0);
        let row_choices = [("1 Row", 1usize), ("2 Rows", 2), ("All", 0)];
        let mut row_btns: Vec<(usize, gtk::Button)> = Vec::new();
        for (lbl, cnt) in row_choices {
            let b = gtk::Button::with_label(lbl);
            b.style_context().add_class(if config.startpage.shortcut_rows == cnt {
                "shoclaw-primary-btn"
            } else {
                "shoclaw-secondary-btn"
            });
            rows_row.pack_start(&b, false, false, 0);
            row_btns.push((cnt, b));
        }
        let all_rb = row_btns.clone();
        for (cnt, b) in row_btns {
            let st = sp_state.clone();
            let em = emit_sp.clone();
            let siblings = all_rb.clone();
            b.connect_clicked(move |_| {
                st.borrow_mut().shortcut_rows = cnt;
                for (c, sb) in &siblings {
                    let ctx = sb.style_context();
                    if *c == cnt {
                        ctx.remove_class("shoclaw-secondary-btn");
                        ctx.add_class("shoclaw-primary-btn");
                    } else {
                        ctx.remove_class("shoclaw-primary-btn");
                        ctx.add_class("shoclaw-secondary-btn");
                    }
                }
                em();
            });
        }
        sp_card.pack_start(&rows_row, false, false, 0);

        {
            let st = sp_state.clone();
            let em = emit_sp.clone();
            sp_card.pack_start(
                &Self::make_switch_row(
                    "Recent activity cards",
                    Some("Show recent visit, bookmark, and download on Start Page"),
                    config.startpage.show_recent_activity,
                    move |v| {
                        st.borrow_mut().show_recent_activity = v;
                        em();
                    },
                ),
                false,
                false,
                0,
            );
        }

        let recent_sub = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        let cb_vis = gtk::CheckButton::with_label("Visited pages");
        cb_vis.set_active(config.startpage.recent_visited);
        let cb_bm = gtk::CheckButton::with_label("Bookmarks");
        cb_bm.set_active(config.startpage.recent_bookmarks);
        let cb_dl = gtk::CheckButton::with_label("Most recent download");
        cb_dl.set_active(config.startpage.recent_download);
        {
            let st = sp_state.clone();
            let em = emit_sp.clone();
            cb_vis.connect_toggled(move |c| {
                st.borrow_mut().recent_visited = c.is_active();
                em();
            });
        }
        {
            let st = sp_state.clone();
            let em = emit_sp.clone();
            cb_bm.connect_toggled(move |c| {
                st.borrow_mut().recent_bookmarks = c.is_active();
                em();
            });
        }
        {
            let st = sp_state;
            let em = emit_sp;
            cb_dl.connect_toggled(move |c| {
                st.borrow_mut().recent_download = c.is_active();
                em();
            });
        }
        recent_sub.pack_start(&cb_vis, false, false, 0);
        recent_sub.pack_start(&cb_bm, false, false, 0);
        recent_sub.pack_start(&cb_dl, false, false, 0);
        sp_card.pack_start(&recent_sub, false, false, 0);

        page.pack_start(&sp_card, false, false, 0);
        page
    }

    fn build_search_page(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        config: &crate::config::Config,
    ) -> gtk::Box {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let page = Self::make_page("Search");

        // Card 1: Default Search Engine
        let def_card = Self::make_card();
        def_card.pack_start(&Self::make_section("Default Search Engine"), false, false, 0);

        let engines_flow = gtk::FlowBox::new();
        engines_flow.set_selection_mode(gtk::SelectionMode::None);
        engines_flow.set_max_children_per_line(4);
        engines_flow.set_row_spacing(6);
        engines_flow.set_column_spacing(6);

        let custom_entry = gtk::Entry::new();
        custom_entry.style_context().add_class("shoclaw-input");
        custom_entry.set_text(&config.general.search_engine);

        let mut engine_btns: Vec<(String, gtk::Button)> = Vec::new();
        for eng in &config.search.engines {
            let b = gtk::Button::with_label(&eng.name);
            let is_active = config.general.search_engine == eng.url_template;
            b.style_context().add_class(if is_active {
                "shoclaw-primary-btn"
            } else {
                "shoclaw-secondary-btn"
            });
            engines_flow.insert(&b, -1);
            engine_btns.push((eng.url_template.clone(), b));
        }

        let all_btns = engine_btns.clone();
        for (tmpl, btn) in engine_btns {
            let p = proxy.clone();
            let ce = custom_entry.clone();
            let siblings = all_btns.clone();
            btn.connect_clicked(move |_| {
                ce.set_text(&tmpl);
                for (t, sb) in &siblings {
                    let ctx = sb.style_context();
                    if t == &tmpl {
                        ctx.remove_class("shoclaw-secondary-btn");
                        ctx.add_class("shoclaw-primary-btn");
                    } else {
                        ctx.remove_class("shoclaw-primary-btn");
                        ctx.add_class("shoclaw-secondary-btn");
                    }
                }
                let _ = p.send_event(AppEvent::UpdateSearchEngine(tmpl.clone()));
            });
        }

        let custom_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let apply_btn = gtk::Button::with_label("Apply URL Template");
        apply_btn.style_context().add_class("shoclaw-secondary-btn");
        {
            let ce = custom_entry.clone();
            let p = proxy.clone();
            apply_btn.connect_clicked(move |_| {
                let t = ce.text().trim().to_string();
                if !t.is_empty() {
                    let _ = p.send_event(AppEvent::UpdateSearchEngine(t));
                }
            });
        }
        custom_row.pack_start(&custom_entry, true, true, 0);
        custom_row.pack_end(&apply_btn, false, false, 0);

        def_card.pack_start(&engines_flow, false, false, 0);
        def_card.pack_start(&custom_row, false, false, 0);
        page.pack_start(&def_card, false, false, 0);

        // Card 2: Search Shortcuts (@keyword) + Add custom engine
        let list_card = Self::make_card();
        list_card.pack_start(&Self::make_section("Search Shortcuts (@keyword)"), false, false, 0);
        let hint = gtk::Label::new(Some("Type e.g. \"@google rust\" or \"@wiki linux\" in the address bar to search directly."));
        hint.style_context().add_class("shoclaw-muted");
        hint.set_xalign(0.0);
        hint.set_line_wrap(true);
        list_card.pack_start(&hint, false, false, 0);

        for (idx, eng) in config.search.engines.iter().enumerate() {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row.style_context().add_class("shoclaw-engine-row");
            let cb = gtk::CheckButton::new();
            cb.set_active(eng.enabled);
            let p_tog = proxy.clone();
            cb.connect_toggled(move |c| {
                let _ = p_tog.send_event(AppEvent::ToggleSearchEngine {
                    index: idx,
                    enabled: c.is_active(),
                });
            });
            let name_lbl = gtk::Label::new(Some(&eng.name));
            name_lbl.set_xalign(0.0);
            let kw_lbl = gtk::Label::new(Some(&eng.keyword));
            kw_lbl.style_context().add_class("shoclaw-kbd");
            row.pack_start(&cb, false, false, 0);
            row.pack_start(&name_lbl, true, true, 0);
            row.pack_start(&kw_lbl, false, false, 0);
            if config.search.engines.len() > 1 {
                let del_btn = gtk::Button::with_label("Remove");
                del_btn.style_context().add_class("shoclaw-menu-danger");
                del_btn.set_relief(gtk::ReliefStyle::None);
                let p_del = proxy.clone();
                del_btn.connect_clicked(move |_| {
                    let _ = p_del.send_event(AppEvent::RemoveSearchEngine(idx));
                });
                row.pack_end(&del_btn, false, false, 0);
            }
            list_card.pack_start(&row, false, false, 0);
        }

        let add_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let new_name = gtk::Entry::new();
        new_name.style_context().add_class("shoclaw-input");
        new_name.set_placeholder_text(Some("Name (GitHub)"));
        new_name.set_size_request(110, -1);
        let new_kw = gtk::Entry::new();
        new_kw.style_context().add_class("shoclaw-input");
        new_kw.set_placeholder_text(Some("@gh"));
        new_kw.set_size_request(70, -1);
        let new_url = gtk::Entry::new();
        new_url.style_context().add_class("shoclaw-input");
        new_url.set_placeholder_text(Some("https://github.com/search?q={}"));
        let add_eng = gtk::Button::with_label("+ Add");
        add_eng.style_context().add_class("shoclaw-primary-btn");
        {
            let nn = new_name.clone();
            let nk = new_kw.clone();
            let nu = new_url.clone();
            let p_add = proxy.clone();
            add_eng.connect_clicked(move |_| {
                let name = nn.text().trim().to_string();
                let mut keyword = nk.text().trim().to_string();
                let url_template = nu.text().trim().to_string();
                if name.is_empty() || url_template.is_empty() {
                    return;
                }
                if keyword.is_empty() {
                    keyword = format!("@{}", name.to_lowercase());
                } else if !keyword.starts_with('@') {
                    keyword = format!("@{}", keyword);
                }
                let _ = p_add.send_event(AppEvent::AddSearchEngine {
                    name,
                    keyword,
                    url_template,
                });
                nn.set_text("");
                nk.set_text("");
                nu.set_text("");
            });
        }
        add_box.pack_start(&new_name, false, false, 0);
        add_box.pack_start(&new_kw, false, false, 0);
        add_box.pack_start(&new_url, true, true, 0);
        add_box.pack_end(&add_eng, false, false, 0);
        list_card.pack_start(&add_box, false, false, 4);
        page.pack_start(&list_card, false, false, 0);

        // Card 3: Address Bar Suggestions
        let sug_card = Self::make_card();
        sug_card.pack_start(&Self::make_section("Address Bar Suggestions"), false, false, 0);
        let sug_sub = gtk::Label::new(Some("Choose which local suggestions appear while typing in the URL bar:"));
        sug_sub.style_context().add_class("shoclaw-muted");
        sug_sub.set_xalign(0.0);
        sug_card.pack_start(&sug_sub, false, false, 0);

        let sh_cb = gtk::CheckButton::with_label("Browsing history");
        sh_cb.set_active(config.search.suggest_history);
        let sb_cb = gtk::CheckButton::with_label("Bookmarks");
        sb_cb.set_active(config.search.suggest_bookmarks);
        let st_cb = gtk::CheckButton::with_label("Open tabs (switch directly)");
        st_cb.set_active(config.search.suggest_open_tabs);
        let ss_cb = gtk::CheckButton::with_label("Startpage shortcuts");
        ss_cb.set_active(config.search.suggest_shortcuts);

        let emit_sug = {
            let c1 = sh_cb.clone();
            let c2 = sb_cb.clone();
            let c3 = st_cb.clone();
            let c4 = ss_cb.clone();
            let p = proxy;
            move || {
                let _ = p.send_event(AppEvent::UpdateSearchSuggestions {
                    history: c1.is_active(),
                    bookmarks: c2.is_active(),
                    open_tabs: c3.is_active(),
                    shortcuts: c4.is_active(),
                });
            }
        };
        for cb in [&sh_cb, &sb_cb, &st_cb, &ss_cb] {
            let em = emit_sug.clone();
            cb.connect_toggled(move |_| em());
            sug_card.pack_start(cb, false, false, 0);
        }
        page.pack_start(&sug_card, false, false, 0);

        page
    }

    fn build_privacy_page(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        config: &crate::config::Config,
        site_prefs: &crate::storage::SitePrefsStore,
    ) -> gtk::Box {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let page = Self::make_page("Privacy & Security");

        // Banner
        let banner = Self::make_card();
        let blocked = crate::filter::total_blocked_count();
        let b_title = gtk::Label::new(Some(&format!(
            "Shoclaw Shield — {} trackers blocked this session",
            blocked
        )));
        b_title.style_context().add_class("shoclaw-settings-section");
        b_title.set_xalign(0.0);
        banner.pack_start(&b_title, false, false, 0);
        page.pack_start(&banner, false, false, 0);

        // Card 1: Tracking Protection Level
        let tp_card = Self::make_card();
        tp_card.pack_start(&Self::make_section("Enhanced Tracking Protection"), false, false, 0);
        let tp_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let levels = [
            ("Standard", "Blocks known ad networks & scripts", "standard"),
            ("Strict", "Also blocks 3rd-party telemetry & analytics", "strict"),
            ("Off", "Disables Shield across all sites", "off"),
        ];
        let mut tp_btns: Vec<(String, gtk::Button)> = Vec::new();
        for (title, desc, key) in levels {
            let b = gtk::Button::new();
            b.set_relief(gtk::ReliefStyle::None);
            b.style_context().add_class(if config.privacy.tracking_protection == key {
                "shoclaw-choice-card-active"
            } else {
                "shoclaw-choice-card"
            });
            let bx = gtk::Box::new(gtk::Orientation::Vertical, 3);
            bx.set_size_request(165, -1);
            let t = gtk::Label::new(Some(title));
            t.style_context().add_class("shoclaw-settings-section");
            t.set_xalign(0.0);
            let d = gtk::Label::new(Some(desc));
            d.style_context().add_class("shoclaw-muted");
            d.set_line_wrap(true);
            d.set_xalign(0.0);
            bx.pack_start(&t, false, false, 0);
            bx.pack_start(&d, false, false, 0);
            b.add(&bx);
            tp_row.pack_start(&b, true, true, 0);
            tp_btns.push((key.to_string(), b));
        }
        let all_tp = tp_btns.clone();
        for (key, b) in tp_btns {
            let p = proxy.clone();
            let siblings = all_tp.clone();
            b.connect_clicked(move |_| {
                for (k, sb) in &siblings {
                    let ctx = sb.style_context();
                    if k == &key {
                        ctx.remove_class("shoclaw-choice-card");
                        ctx.add_class("shoclaw-choice-card-active");
                    } else {
                        ctx.remove_class("shoclaw-choice-card-active");
                        ctx.add_class("shoclaw-choice-card");
                    }
                }
                let _ = p.send_event(AppEvent::SetTrackingProtection(key.clone()));
            });
        }
        tp_card.pack_start(&tp_row, false, false, 0);

        let p_dnt = proxy.clone();
        tp_card.pack_start(
            &Self::make_switch_row(
                "Send DNT & Global Privacy Control (Sec-GPC: 1) headers",
                Some("Requests websites not to sell or track your personal data"),
                config.privacy.send_dnt_gpc,
                move |v| {
                    let _ = p_dnt.send_event(AppEvent::SetSendDntGpc(v));
                },
            ),
            false,
            false,
            0,
        );
        let p_https = proxy.clone();
        tp_card.pack_start(
            &Self::make_switch_row(
                "HTTPS-Only Mode",
                Some("Automatically upgrades external HTTP links to HTTPS"),
                config.privacy.https_only,
                move |v| {
                    let _ = p_https.send_event(AppEvent::SetHttpsOnly(v));
                },
            ),
            false,
            false,
            0,
        );
        page.pack_start(&tp_card, false, false, 0);

        // Card 2: Cookies & Site Data + Exceptions
        let data_card = Self::make_card();
        data_card.pack_start(&Self::make_section("Cookies and Site Data"), false, false, 0);
        let disk_bytes = crate::storage::profile_disk_usage_bytes();
        let disk_lbl = gtk::Label::new(Some(&format!(
            "Stored cookies, cache, and site data currently use {} of disk space.",
            crate::storage::format_bytes(disk_bytes)
        )));
        disk_lbl.style_context().add_class("shoclaw-muted");
        disk_lbl.set_xalign(0.0);
        data_card.pack_start(&disk_lbl, false, false, 0);

        let btn_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let clear_data_btn = gtk::Button::with_label("Clear Data...");
        clear_data_btn.style_context().add_class("shoclaw-secondary-btn");
        {
            let p = proxy.clone();
            let dl_c = disk_lbl.clone();
            clear_data_btn.connect_clicked(move |b| {
                let win = b.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok());
                let dlg = gtk::Dialog::with_buttons(
                    Some("Clear Browsing Data"),
                    win.as_ref(),
                    gtk::DialogFlags::MODAL,
                    &[
                        ("Cancel", gtk::ResponseType::Cancel),
                        ("Clear Now", gtk::ResponseType::Accept),
                    ],
                );
                let ca = dlg.content_area();
                ca.set_border_width(14);
                ca.set_spacing(8);
                let c_ck = gtk::CheckButton::with_label("Cookies and Site Data");
                c_ck.set_active(true);
                let c_ca = gtk::CheckButton::with_label("Cached Web Content");
                c_ca.set_active(true);
                let c_hi = gtk::CheckButton::with_label("Browsing History");
                let c_dl = gtk::CheckButton::with_label("Downloads List");
                ca.pack_start(&c_ck, false, false, 0);
                ca.pack_start(&c_ca, false, false, 0);
                ca.pack_start(&c_hi, false, false, 0);
                ca.pack_start(&c_dl, false, false, 0);
                ca.show_all();
                if dlg.run() == gtk::ResponseType::Accept {
                    let _ = p.send_event(AppEvent::ClearBrowsingData {
                        cookies: c_ck.is_active(),
                        cache: c_ca.is_active(),
                        history: c_hi.is_active(),
                        downloads: c_dl.is_active(),
                    });
                    dl_c.set_text("Selected browsing data cleared.");
                }
                dlg.close();
            });
        }
        btn_row.pack_start(&clear_data_btn, false, false, 0);
        data_card.pack_start(&btn_row, false, false, 0);

        let site_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let site_entry = gtk::Entry::new();
        site_entry.style_context().add_class("shoclaw-input");
        site_entry.set_placeholder_text(Some("Specific domain (e.g. github.com)"));
        let clear_site_btn = gtk::Button::with_label("Clear Site Data");
        clear_site_btn.style_context().add_class("shoclaw-secondary-btn");
        {
            let se = site_entry.clone();
            let p = proxy.clone();
            clear_site_btn.connect_clicked(move |_| {
                let h = se.text().trim().to_string();
                if !h.is_empty() {
                    let _ = p.send_event(AppEvent::ClearSpecificSiteData(h));
                    se.set_text("");
                }
            });
        }
        site_row.pack_start(&site_entry, true, true, 0);
        site_row.pack_end(&clear_site_btn, false, false, 0);
        data_card.pack_start(&site_row, false, false, 0);

        let p_coc = proxy.clone();
        data_card.pack_start(
            &Self::make_switch_row(
                "Delete cookies and site data when Shoclaw is closed",
                None,
                config.privacy.clear_cookies_on_close,
                move |v| {
                    let _ = p_coc.send_event(AppEvent::SetClearCookiesOnClose(v));
                },
            ),
            false,
            false,
            0,
        );

        let disabled_hosts = site_prefs.shield_disabled_hosts();
        let exc_exp = gtk::Expander::new(Some(&format!(
            "Manage Shield Exceptions ({})",
            disabled_hosts.len()
        )));
        let exc_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        exc_box.set_margin_top(6);
        if disabled_hosts.is_empty() {
            let empty_l = gtk::Label::new(Some("No sites currently have Shoclaw Shield disabled."));
            empty_l.style_context().add_class("shoclaw-muted");
            empty_l.set_xalign(0.0);
            exc_box.pack_start(&empty_l, false, false, 0);
        } else {
            for host in disabled_hosts {
                let r = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                r.style_context().add_class("shoclaw-engine-row");
                let hl = gtk::Label::new(Some(&host));
                hl.set_xalign(0.0);
                let rem = gtk::Button::with_label("Re-enable Shield");
                rem.style_context().add_class("shoclaw-secondary-btn");
                let p_re = proxy.clone();
                let h_owned = host.clone();
                rem.connect_clicked(move |_| {
                    let _ = p_re.send_event(AppEvent::ToggleSiteShield {
                        host: h_owned.clone(),
                        enabled: true,
                    });
                });
                r.pack_start(&hl, true, true, 0);
                r.pack_end(&rem, false, false, 0);
                exc_box.pack_start(&r, false, false, 0);
            }
        }
        exc_exp.add(&exc_box);
        data_card.pack_start(&exc_exp, false, false, 0);
        page.pack_start(&data_card, false, false, 0);

        // Card 3: History Mode
        let hist_card = Self::make_card();
        hist_card.pack_start(&Self::make_section("History"), false, false, 0);
        let h_rem = gtk::RadioButton::with_label("Remember browsing history and session tabs");
        let h_nev = gtk::RadioButton::with_label_from_widget(
            &h_rem,
            "Never remember history (skip saving history & session)",
        );
        if config.privacy.history_mode == "never" {
            h_nev.set_active(true);
        } else {
            h_rem.set_active(true);
        }
        {
            let p = proxy.clone();
            h_rem.connect_toggled(move |r| {
                if r.is_active() {
                    let _ = p.send_event(AppEvent::SetHistoryMode("remember".to_string()));
                }
            });
        }
        {
            let p = proxy.clone();
            h_nev.connect_toggled(move |r| {
                if r.is_active() {
                    let _ = p.send_event(AppEvent::SetHistoryMode("never".to_string()));
                }
            });
        }
        hist_card.pack_start(&h_rem, false, false, 0);
        hist_card.pack_start(&h_nev, false, false, 0);
        page.pack_start(&hist_card, false, false, 0);

        // Card 4: DNS over HTTPS
        let doh_card = Self::make_card();
        doh_card.pack_start(&Self::make_section("DNS over HTTPS (DoH)"), false, false, 0);
        let doh_note = gtk::Label::new(Some("Encrypts DNS lookups inside Chromium (applied on next launch)."));
        doh_note.style_context().add_class("shoclaw-muted");
        doh_note.set_xalign(0.0);
        doh_card.pack_start(&doh_note, false, false, 0);

        let doh_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let custom_doh = gtk::Entry::new();
        custom_doh.style_context().add_class("shoclaw-input");
        custom_doh.set_placeholder_text(Some("https://dns.example.com/dns-query"));
        custom_doh.set_text(&config.privacy.doh_custom_url);

        let doh_opts = [
            ("Off", "off"),
            ("Cloudflare", "cloudflare"),
            ("Quad9", "quad9"),
            ("Google", "google"),
            ("Custom", "custom"),
        ];
        let mut doh_btns: Vec<(String, gtk::Button)> = Vec::new();
        for (lbl, key) in doh_opts {
            let b = gtk::Button::with_label(lbl);
            b.style_context().add_class(if config.privacy.doh_mode == key {
                "shoclaw-primary-btn"
            } else {
                "shoclaw-secondary-btn"
            });
            doh_row.pack_start(&b, false, false, 0);
            doh_btns.push((key.to_string(), b));
        }
        let all_doh = doh_btns.clone();
        for (key, b) in doh_btns {
            let p = proxy.clone();
            let cd = custom_doh.clone();
            let siblings = all_doh.clone();
            b.connect_clicked(move |_| {
                for (k, sb) in &siblings {
                    let ctx = sb.style_context();
                    if k == &key {
                        ctx.remove_class("shoclaw-secondary-btn");
                        ctx.add_class("shoclaw-primary-btn");
                    } else {
                        ctx.remove_class("shoclaw-primary-btn");
                        ctx.add_class("shoclaw-secondary-btn");
                    }
                }
                let _ = p.send_event(AppEvent::SetDohConfig {
                    mode: key.clone(),
                    custom_url: cd.text().trim().to_string(),
                });
            });
        }
        doh_card.pack_start(&doh_row, false, false, 0);
        doh_card.pack_start(&custom_doh, false, false, 0);
        page.pack_start(&doh_card, false, false, 0);

        page
    }

    fn build_passwords_page(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        config: &crate::config::Config,
        password_count: usize,
    ) -> gtk::Box {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let page = Self::make_page("Passwords & Autofill");

        // Card 1: Saving & Autofill
        let pw_card = Self::make_card();
        pw_card.pack_start(&Self::make_section("Passwords"), false, false, 0);

        let p_ask = proxy.clone();
        pw_card.pack_start(
            &Self::make_switch_row(
                "Ask to save passwords",
                Some("Shows save prompt popup from the URL bar after logging in"),
                config.privacy.ask_save_passwords,
                move |v| {
                    let _ = p_ask.send_event(AppEvent::SetAskSavePasswords(v));
                },
            ),
            false,
            false,
            0,
        );

        let p_fill = proxy.clone();
        pw_card.pack_start(
            &Self::make_switch_row(
                "Save and autofill usernames and passwords",
                Some("Automatically fills login fields when a single saved account matches"),
                config.privacy.autofill_passwords,
                move |v| {
                    let _ = p_fill.send_event(AppEvent::SetAutofillPasswords(v));
                },
            ),
            false,
            false,
            0,
        );

        // Exceptions expander
        let exc_exp = gtk::Expander::new(Some(&format!(
            "Manage Password Exceptions ({})",
            config.privacy.never_save_origins.len()
        )));
        let exc_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        exc_box.set_margin_top(6);
        let add_exc_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let add_exc_entry = gtk::Entry::new();
        add_exc_entry.style_context().add_class("shoclaw-input");
        add_exc_entry.set_placeholder_text(Some("https://example.com"));
        let add_exc_btn = gtk::Button::with_label("Add Exception");
        add_exc_btn.style_context().add_class("shoclaw-secondary-btn");
        {
            let e = add_exc_entry.clone();
            let p = proxy.clone();
            add_exc_btn.connect_clicked(move |_| {
                let u = e.text().trim().to_string();
                if !u.is_empty() {
                    let _ = p.send_event(AppEvent::AddPasswordException(u));
                    e.set_text("");
                }
            });
        }
        add_exc_row.pack_start(&add_exc_entry, true, true, 0);
        add_exc_row.pack_end(&add_exc_btn, false, false, 0);
        exc_box.pack_start(&add_exc_row, false, false, 0);

        for origin in &config.privacy.never_save_origins {
            let r = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            r.style_context().add_class("shoclaw-engine-row");
            let l = gtk::Label::new(Some(origin));
            l.set_xalign(0.0);
            let rm = gtk::Button::with_label("Remove");
            rm.style_context().add_class("shoclaw-secondary-btn");
            let p_rm = proxy.clone();
            let org_c = origin.clone();
            rm.connect_clicked(move |_| {
                let _ = p_rm.send_event(AppEvent::RemovePasswordException(org_c.clone()));
            });
            r.pack_start(&l, true, true, 0);
            r.pack_end(&rm, false, false, 0);
            exc_box.pack_start(&r, false, false, 0);
        }
        exc_exp.add(&exc_box);
        pw_card.pack_start(&exc_exp, false, false, 0);

        let vault_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let open_vault_btn = gtk::Button::with_label(&format!(
            "Manage Saved Passwords ({})",
            password_count
        ));
        open_vault_btn.style_context().add_class("shoclaw-primary-btn");
        {
            let p = proxy.clone();
            open_vault_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::OpenPasswords);
            });
        }
        let exp_csv_btn = gtk::Button::with_label("Export CSV");
        exp_csv_btn.style_context().add_class("shoclaw-secondary-btn");
        {
            let p = proxy.clone();
            exp_csv_btn.connect_clicked(move |b| {
                let win = b.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok());
                let dlg = gtk::FileChooserDialog::new(
                    Some("Export Passwords CSV"),
                    win.as_ref(),
                    gtk::FileChooserAction::Save,
                );
                dlg.add_buttons(&[
                    ("Cancel", gtk::ResponseType::Cancel),
                    ("Export", gtk::ResponseType::Accept),
                ]);
                dlg.set_current_name("shoclaw-passwords.csv");
                if dlg.run() == gtk::ResponseType::Accept {
                    if let Some(path) = dlg.filename() {
                        let _ = p.send_event(AppEvent::ExportPasswordsCsv(
                            path.to_string_lossy().to_string(),
                        ));
                    }
                }
                dlg.close();
            });
        }
        let imp_csv_btn = gtk::Button::with_label("Import CSV");
        imp_csv_btn.style_context().add_class("shoclaw-secondary-btn");
        {
            let p = proxy.clone();
            imp_csv_btn.connect_clicked(move |b| {
                let win = b.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok());
                let dlg = gtk::FileChooserDialog::new(
                    Some("Import Passwords CSV"),
                    win.as_ref(),
                    gtk::FileChooserAction::Open,
                );
                dlg.add_buttons(&[
                    ("Cancel", gtk::ResponseType::Cancel),
                    ("Import", gtk::ResponseType::Accept),
                ]);
                if dlg.run() == gtk::ResponseType::Accept {
                    if let Some(path) = dlg.filename() {
                        let _ = p.send_event(AppEvent::ImportPasswordsCsv(
                            path.to_string_lossy().to_string(),
                        ));
                    }
                }
                dlg.close();
            });
        }
        vault_actions.pack_start(&open_vault_btn, false, false, 0);
        vault_actions.pack_start(&exp_csv_btn, false, false, 0);
        vault_actions.pack_start(&imp_csv_btn, false, false, 0);
        pw_card.pack_start(&vault_actions, false, false, 4);
        page.pack_start(&pw_card, false, false, 0);

        // Card 2: Additional Protections (Primary Password & Generator)
        let sec_card = Self::make_card();
        sec_card.pack_start(&Self::make_section("Additional Protections"), false, false, 0);

        let has_primary = !config.privacy.primary_password_hash.is_empty();
        let pp_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let pp_lbl = gtk::Label::new(Some(if has_primary {
            "Primary Password is active — Passwords Drawer requires unlock."
        } else {
            "No Primary Password set. Protect your saved logins with a vault lock."
        }));
        pp_lbl.style_context().add_class("shoclaw-muted");
        pp_lbl.set_xalign(0.0);
        let pp_btn = gtk::Button::with_label(if has_primary {
            "Change / Remove..."
        } else {
            "Set Primary Password..."
        });
        pp_btn.style_context().add_class("shoclaw-secondary-btn");
        {
            let p = proxy;
            let cur_hash = config.privacy.primary_password_hash.clone();
            pp_btn.connect_clicked(move |b| {
                let win = b.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok());
                let dlg = gtk::Dialog::with_buttons(
                    Some("Primary Password"),
                    win.as_ref(),
                    gtk::DialogFlags::MODAL,
                    &[
                        ("Cancel", gtk::ResponseType::Cancel),
                        ("Save", gtk::ResponseType::Accept),
                    ],
                );
                let ca = dlg.content_area();
                ca.set_border_width(14);
                ca.set_spacing(8);
                let cur_e = gtk::Entry::new();
                cur_e.set_visibility(false);
                cur_e.set_placeholder_text(Some("Current primary password"));
                if !cur_hash.is_empty() {
                    ca.pack_start(&cur_e, false, false, 0);
                }
                let new_e = gtk::Entry::new();
                new_e.set_visibility(false);
                new_e.set_placeholder_text(Some("New primary password (leave empty to remove)"));
                let conf_e = gtk::Entry::new();
                conf_e.set_visibility(false);
                conf_e.set_placeholder_text(Some("Confirm new password"));
                ca.pack_start(&new_e, false, false, 0);
                ca.pack_start(&conf_e, false, false, 0);
                ca.show_all();
                if dlg.run() == gtk::ResponseType::Accept {
                    let ok_cur = cur_hash.is_empty()
                        || crate::storage::verify_primary_password(&cur_e.text(), &cur_hash);
                    if ok_cur && new_e.text() == conf_e.text() {
                        let _ = p.send_event(AppEvent::SetPrimaryPassword(new_e.text().to_string()));
                    }
                }
                dlg.close();
            });
        }
        pp_row.pack_start(&pp_lbl, true, true, 0);
        pp_row.pack_end(&pp_btn, false, false, 0);
        sec_card.pack_start(&pp_row, false, false, 0);

        let gen_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let gen_out = gtk::Entry::new();
        gen_out.style_context().add_class("shoclaw-input");
        gen_out.set_placeholder_text(Some("Click Generate for a strong 16-char password"));
        let gen_btn = gtk::Button::with_label("Generate & Copy");
        gen_btn.style_context().add_class("shoclaw-secondary-btn");
        {
            let go = gen_out.clone();
            gen_btn.connect_clicked(move |_| {
                let pw = crate::storage::generate_strong_password(16);
                go.set_text(&pw);
                let cb = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
                cb.set_text(&pw);
            });
        }
        gen_row.pack_start(&gen_out, true, true, 0);
        gen_row.pack_end(&gen_btn, false, false, 0);
        sec_card.pack_start(&gen_row, false, false, 0);
        page.pack_start(&sec_card, false, false, 0);

        page
    }

    fn build_appearance_page(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        config: &crate::config::Config,
    ) -> gtk::Box {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let page = Self::make_page("Appearance");

        // Card 1: Website Color Scheme
        let cs_card = Self::make_card();
        cs_card.pack_start(&Self::make_section("Website Appearance"), false, false, 0);
        let cs_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let cs_opts = [
            ("System", "system", crate::ui::icons::PREVIEW_THEME_SYSTEM),
            ("Light", "light", crate::ui::icons::PREVIEW_THEME_LIGHT),
            ("Dark", "dark", crate::ui::icons::PREVIEW_THEME_DARK),
        ];
        let mut cs_btns: Vec<(String, gtk::Button)> = Vec::new();
        for (lbl, key, svg) in cs_opts {
            let b = gtk::Button::new();
            b.set_relief(gtk::ReliefStyle::None);
            b.style_context().add_class(if config.appearance.website_color_scheme == key {
                "shoclaw-choice-card-active"
            } else {
                "shoclaw-choice-card"
            });
            let bx = gtk::Box::new(gtk::Orientation::Vertical, 6);
            bx.set_halign(gtk::Align::Center);
            let prev = crate::ui::icons::svg_image_rect(svg, 78, 50);
            let t = gtk::Label::new(Some(lbl));
            t.style_context().add_class("shoclaw-settings-section");
            bx.pack_start(&prev, false, false, 0);
            bx.pack_start(&t, false, false, 0);
            b.add(&bx);
            cs_row.pack_start(&b, true, true, 0);
            cs_btns.push((key.to_string(), b));
        }
        let all_cs = cs_btns.clone();
        for (key, b) in cs_btns {
            let p = proxy.clone();
            let siblings = all_cs.clone();
            b.connect_clicked(move |_| {
                for (k, sb) in &siblings {
                    let ctx = sb.style_context();
                    if k == &key {
                        ctx.remove_class("shoclaw-choice-card");
                        ctx.add_class("shoclaw-choice-card-active");
                    } else {
                        ctx.remove_class("shoclaw-choice-card-active");
                        ctx.add_class("shoclaw-choice-card");
                    }
                }
                let _ = p.send_event(AppEvent::SetWebsiteColorScheme(key.clone()));
            });
        }
        cs_card.pack_start(&cs_row, false, false, 0);

        // Accent color swatches
        let acc_lbl = gtk::Label::new(Some("Browser Accent Color"));
        acc_lbl.style_context().add_class("shoclaw-muted");
        acc_lbl.set_xalign(0.0);
        let acc_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let accents = [
            ("Ember", "#f97316"),
            ("Crimson", "#ef4444"),
            ("Cyan", "#06b6d4"),
            ("Emerald", "#10b981"),
            ("Violet", "#8b5cf6"),
        ];
        let mut acc_btns: Vec<(String, gtk::Button)> = Vec::new();
        for (lbl, hex) in accents {
            let b = gtk::Button::with_label(lbl);
            b.style_context().add_class(if config.appearance.accent_color.eq_ignore_ascii_case(hex) {
                "shoclaw-primary-btn"
            } else {
                "shoclaw-secondary-btn"
            });
            acc_row.pack_start(&b, false, false, 0);
            acc_btns.push((hex.to_string(), b));
        }
        let all_acc = acc_btns.clone();
        for (hex, b) in acc_btns {
            let p = proxy.clone();
            let siblings = all_acc.clone();
            b.connect_clicked(move |_| {
                for (h, sb) in &siblings {
                    let ctx = sb.style_context();
                    if h == &hex {
                        ctx.remove_class("shoclaw-secondary-btn");
                        ctx.add_class("shoclaw-primary-btn");
                    } else {
                        ctx.remove_class("shoclaw-primary-btn");
                        ctx.add_class("shoclaw-secondary-btn");
                    }
                }
                let _ = p.send_event(AppEvent::SetAccentColor(hex.clone()));
            });
        }
        cs_card.pack_start(&acc_lbl, false, false, 4);
        cs_card.pack_start(&acc_row, false, false, 0);
        page.pack_start(&cs_card, false, false, 0);

        // Card 2: Window Density & Zoom & Min Font Size
        let den_card = Self::make_card();
        den_card.pack_start(&Self::make_section("Window Density, Zoom & Fonts"), false, false, 0);
        let den_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let densities = [("Compact", "compact"), ("Standard", "standard"), ("Touch", "touch")];
        let mut den_btns: Vec<(String, gtk::Button)> = Vec::new();
        for (lbl, key) in densities {
            let b = gtk::Button::with_label(lbl);
            b.style_context().add_class(if config.appearance.density == key {
                "shoclaw-primary-btn"
            } else {
                "shoclaw-secondary-btn"
            });
            den_row.pack_start(&b, false, false, 0);
            den_btns.push((key.to_string(), b));
        }
        let all_den = den_btns.clone();
        for (key, b) in den_btns {
            let p = proxy.clone();
            let siblings = all_den.clone();
            b.connect_clicked(move |_| {
                for (k, sb) in &siblings {
                    let ctx = sb.style_context();
                    if k == &key {
                        ctx.remove_class("shoclaw-secondary-btn");
                        ctx.add_class("shoclaw-primary-btn");
                    } else {
                        ctx.remove_class("shoclaw-primary-btn");
                        ctx.add_class("shoclaw-secondary-btn");
                    }
                }
                let _ = p.send_event(AppEvent::SetDensity(key.clone()));
            });
        }
        den_card.pack_start(&den_row, false, false, 0);

        let z_lbl = gtk::Label::new(Some("Default Page Zoom"));
        z_lbl.style_context().add_class("shoclaw-muted");
        z_lbl.set_xalign(0.0);
        let zoom_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let zoom_levels = [
            ("80%", -1.2_f64),
            ("90%", -0.6),
            ("100%", 0.0),
            ("110%", 0.5),
            ("125%", 1.2),
            ("150%", 2.2),
        ];
        let mut z_btns: Vec<(f64, gtk::Button)> = Vec::new();
        for (label, lvl) in zoom_levels {
            let b = gtk::Button::with_label(label);
            let is_cur = (config.appearance.default_zoom - lvl).abs() < 0.15;
            b.style_context().add_class(if is_cur {
                "shoclaw-primary-btn"
            } else {
                "shoclaw-secondary-btn"
            });
            zoom_row.pack_start(&b, false, false, 0);
            z_btns.push((lvl, b));
        }
        let all_z = z_btns.clone();
        for (lvl, btn) in z_btns {
            let siblings = all_z.clone();
            let p = proxy.clone();
            btn.connect_clicked(move |_| {
                for (l, b) in &siblings {
                    let ctx = b.style_context();
                    if (*l - lvl).abs() < 0.05 {
                        ctx.remove_class("shoclaw-secondary-btn");
                        ctx.add_class("shoclaw-primary-btn");
                    } else {
                        ctx.remove_class("shoclaw-primary-btn");
                        ctx.add_class("shoclaw-secondary-btn");
                    }
                }
                let _ = p.send_event(AppEvent::SetDefaultZoom(lvl));
            });
        }
        den_card.pack_start(&z_lbl, false, false, 4);
        den_card.pack_start(&zoom_row, false, false, 0);

        let font_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let font_lbl = gtk::Label::new(Some("Minimum Web Font Size (px)"));
        font_lbl.set_xalign(0.0);
        let font_spin = gtk::SpinButton::with_range(8.0, 24.0, 1.0);
        font_spin.set_value(config.appearance.min_font_size as f64);
        let p_font = proxy;
        font_spin.connect_value_changed(move |sp| {
            let _ = p_font.send_event(AppEvent::SetMinFontSize(sp.value() as i32));
        });
        font_row.pack_start(&font_lbl, true, true, 0);
        font_row.pack_end(&font_spin, false, false, 0);
        den_card.pack_start(&font_row, false, false, 4);

        page.pack_start(&den_card, false, false, 0);
        page
    }

    fn build_downloads_page(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        config: &crate::config::Config,
    ) -> gtk::Box {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let page = Self::make_page("Downloads");
        let card = Self::make_card();
        card.pack_start(&Self::make_section("Save Files To"), false, false, 0);

        let cur_dir = if config.downloads.directory.trim().is_empty() {
            crate::storage::downloads_dir().to_string_lossy().to_string()
        } else {
            config.downloads.directory.clone()
        };
        let path_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let dir_entry = gtk::Entry::new();
        dir_entry.style_context().add_class("shoclaw-input");
        dir_entry.set_editable(false);
        dir_entry.set_text(&cur_dir);
        let browse_btn = gtk::Button::with_label("Browse...");
        browse_btn.style_context().add_class("shoclaw-secondary-btn");
        {
            let de = dir_entry.clone();
            let p = proxy.clone();
            browse_btn.connect_clicked(move |b| {
                let win = b.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok());
                let dlg = gtk::FileChooserDialog::new(
                    Some("Select Downloads Folder"),
                    win.as_ref(),
                    gtk::FileChooserAction::SelectFolder,
                );
                dlg.add_buttons(&[
                    ("Cancel", gtk::ResponseType::Cancel),
                    ("Select", gtk::ResponseType::Accept),
                ]);
                if dlg.run() == gtk::ResponseType::Accept {
                    if let Some(folder) = dlg.filename() {
                        let s = folder.to_string_lossy().to_string();
                        de.set_text(&s);
                        let _ = p.send_event(AppEvent::SetDownloadDirectory(s));
                    }
                }
                dlg.close();
            });
        }
        let open_folder = gtk::Button::with_label("Open Folder");
        open_folder.style_context().add_class("shoclaw-secondary-btn");
        {
            let de = dir_entry.clone();
            open_folder.connect_clicked(move |_| {
                let target = de.text().to_string();
                let _ = std::process::Command::new("xdg-open").arg(&target).spawn();
            });
        }
        path_row.pack_start(&dir_entry, true, true, 0);
        path_row.pack_end(&open_folder, false, false, 0);
        path_row.pack_end(&browse_btn, false, false, 0);
        card.pack_start(&path_row, false, false, 0);

        let p_ask = proxy.clone();
        card.pack_start(
            &Self::make_switch_row(
                "Always ask where to save files before downloading",
                None,
                config.downloads.ask_where_to_save,
                move |v| {
                    let _ = p_ask.send_event(AppEvent::SetAskWhereToSave(v));
                },
            ),
            false,
            false,
            0,
        );
        let p_clr = proxy.clone();
        card.pack_start(
            &Self::make_switch_row(
                "Clear completed downloads list on exit",
                None,
                config.downloads.clear_on_exit,
                move |v| {
                    let _ = p_clr.send_event(AppEvent::SetClearDownloadsOnExit(v));
                },
            ),
            false,
            false,
            0,
        );
        let p_pdf = proxy.clone();
        card.pack_start(
            &Self::make_switch_row(
                "Open PDF files directly in Shoclaw",
                None,
                config.downloads.open_pdf_internally,
                move |v| {
                    let _ = p_pdf.send_event(AppEvent::SetOpenPdfInternally(v));
                },
            ),
            false,
            false,
            0,
        );

        let open_dl = gtk::Button::with_label("View Downloads History (Ctrl+J)");
        open_dl.style_context().add_class("shoclaw-primary-btn");
        open_dl.set_halign(gtk::Align::Start);
        open_dl.connect_clicked(move |_| {
            let _ = proxy.send_event(AppEvent::OpenDownloads);
        });
        card.pack_start(&open_dl, false, false, 4);

        page.pack_start(&card, false, false, 0);
        page
    }

    fn build_tabs_page(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        config: &crate::config::Config,
    ) -> gtk::Box {
        use crate::browser::AppEvent;
        use crate::config::{SidebarMode, TabLayout};
        use gtk::prelude::*;

        let page = Self::make_page("Tabs & Browsing");

        // Card 1: Browser Layout (with visual preview cards matching Firefox)
        let lay_card = Self::make_card();
        lay_card.pack_start(&Self::make_section("Browser Layout"), false, false, 0);
        let lay_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let layouts: &[(&str, &str, &str, bool, AppEvent)] = &[
            (
                "Horizontal tabs",
                "Tabs at the top",
                crate::ui::icons::PREVIEW_LAYOUT_HORIZONTAL,
                config.tabs.tab_layout == TabLayout::Horizontal,
                AppEvent::SetTabLayout(TabLayout::Horizontal),
            ),
            (
                "Vertical tabs",
                "Expanded sidebar",
                crate::ui::icons::PREVIEW_LAYOUT_VERTICAL,
                config.tabs.tab_layout == TabLayout::Vertical
                    && config.general.sidebar_mode == SidebarMode::Expanded,
                AppEvent::SetVerticalMode(SidebarMode::Expanded),
            ),
            (
                "Compact rail",
                "Icon sidebar",
                crate::ui::icons::PREVIEW_LAYOUT_COMPACT,
                config.tabs.tab_layout == TabLayout::Vertical
                    && config.general.sidebar_mode == SidebarMode::Compact,
                AppEvent::SetVerticalMode(SidebarMode::Compact),
            ),
            (
                "Hidden (Zen)",
                "Full viewport",
                crate::ui::icons::PREVIEW_LAYOUT_ZEN,
                config.tabs.tab_layout == TabLayout::Vertical
                    && config.general.sidebar_mode == SidebarMode::Hidden,
                AppEvent::SetVerticalMode(SidebarMode::Hidden),
            ),
        ];

        let mut lay_btns: Vec<(usize, gtk::Button, AppEvent)> = Vec::new();
        for (idx, (title, sub, svg, is_active, ev)) in layouts.iter().enumerate() {
            let b = gtk::Button::new();
            b.set_relief(gtk::ReliefStyle::None);
            b.style_context().add_class(if *is_active {
                "shoclaw-choice-card-active"
            } else {
                "shoclaw-choice-card"
            });
            let bx = gtk::Box::new(gtk::Orientation::Vertical, 5);
            bx.set_halign(gtk::Align::Center);
            let prev = crate::ui::icons::svg_image_rect(svg, 76, 48);
            let t = gtk::Label::new(Some(title));
            t.style_context().add_class("shoclaw-settings-section");
            let s = gtk::Label::new(Some(sub));
            s.style_context().add_class("shoclaw-muted");
            bx.pack_start(&prev, false, false, 0);
            bx.pack_start(&t, false, false, 0);
            bx.pack_start(&s, false, false, 0);
            b.add(&bx);
            lay_row.pack_start(&b, true, true, 0);
            lay_btns.push((idx, b, ev.clone()));
        }

        let sibling_btns: Vec<(usize, gtk::Button)> =
            lay_btns.iter().map(|(i, b, _)| (*i, b.clone())).collect();
        for (idx, b, ev) in lay_btns {
            let siblings = sibling_btns.clone();
            let p = proxy.clone();
            b.connect_clicked(move |_| {
                for (si, sb) in &siblings {
                    let ctx = sb.style_context();
                    if *si == idx {
                        ctx.remove_class("shoclaw-choice-card");
                        ctx.add_class("shoclaw-choice-card-active");
                    } else {
                        ctx.remove_class("shoclaw-choice-card-active");
                        ctx.add_class("shoclaw-choice-card");
                    }
                }
                let _ = p.send_event(ev.clone());
            });
        }
        lay_card.pack_start(&lay_row, false, false, 0);
        page.pack_start(&lay_card, false, false, 0);

        // Card 2: Tab Behavior
        let tab_card = Self::make_card();
        tab_card.pack_start(&Self::make_section("Tabs & Interaction"), false, false, 0);
        let tc = std::rc::Rc::new(std::cell::RefCell::new(config.tabs.clone()));
        let emit_tc = {
            let st = tc.clone();
            let p = proxy.clone();
            move || {
                let _ = p.send_event(AppEvent::UpdateTabsConfig(st.borrow().clone()));
            }
        };

        {
            let st = tc.clone();
            let em = emit_tc.clone();
            tab_card.pack_start(
                &Self::make_switch_row(
                    "Show an image preview when you hover on a tab",
                    Some("Reuses existing tab paint buffer (~0.1 MB/tab, 0 MB for sleeping tabs)"),
                    config.tabs.show_tab_hover_preview,
                    move |v| {
                        st.borrow_mut().show_tab_hover_preview = v;
                        em();
                    },
                ),
                false,
                false,
                0,
            );
        }

        {
            let st = tc.clone();
            let em = emit_tc.clone();
            tab_card.pack_start(
                &Self::make_switch_row(
                    "Switch to newly opened links & tabs immediately",
                    None,
                    config.tabs.switch_to_new_tab,
                    move |v| {
                        st.borrow_mut().switch_to_new_tab = v;
                        em();
                    },
                ),
                false,
                false,
                0,
            );
        }
        {
            let st = tc.clone();
            let em = emit_tc.clone();
            tab_card.pack_start(
                &Self::make_switch_row(
                    "Open new tabs next to active tab",
                    None,
                    config.tabs.open_next_to_active,
                    move |v| {
                        st.borrow_mut().open_next_to_active = v;
                        em();
                    },
                ),
                false,
                false,
                0,
            );
        }
        {
            let st = tc.clone();
            let em = emit_tc.clone();
            tab_card.pack_start(
                &Self::make_switch_row(
                    "Ctrl+Tab cycles through tabs in recently used order",
                    None,
                    config.tabs.ctrl_tab_mru,
                    move |v| {
                        st.borrow_mut().ctrl_tab_mru = v;
                        em();
                    },
                ),
                false,
                false,
                0,
            );
        }
        {
            let st = tc.clone();
            let em = emit_tc.clone();
            tab_card.pack_start(
                &Self::make_switch_row(
                    "Middle-click closes tab",
                    None,
                    config.tabs.middle_click_close,
                    move |v| {
                        st.borrow_mut().middle_click_close = v;
                        em();
                    },
                ),
                false,
                false,
                0,
            );
        }
        {
            let st = tc.clone();
            let em = emit_tc.clone();
            tab_card.pack_start(
                &Self::make_switch_row(
                    "Ask before closing multiple tabs",
                    None,
                    config.tabs.confirm_close_multiple,
                    move |v| {
                        st.borrow_mut().confirm_close_multiple = v;
                        em();
                    },
                ),
                false,
                false,
                0,
            );
        }
        {
            let st = tc.clone();
            let em = emit_tc.clone();
            tab_card.pack_start(
                &Self::make_switch_row(
                    "Ask before quitting with Ctrl+Q",
                    None,
                    config.tabs.confirm_quit,
                    move |v| {
                        st.borrow_mut().confirm_quit = v;
                        em();
                    },
                ),
                false,
                false,
                0,
            );
        }
        {
            let st = tc;
            let em = emit_tc;
            tab_card.pack_start(
                &Self::make_switch_row(
                    "Mute background tabs automatically",
                    None,
                    config.tabs.mute_inactive_tabs,
                    move |v| {
                        st.borrow_mut().mute_inactive_tabs = v;
                        em();
                    },
                ),
                false,
                false,
                0,
            );
        }
        page.pack_start(&tab_card, false, false, 0);

        // Card 3: Performance & Memory (Hibernation & CEF)
        let mem_card = Self::make_card();
        mem_card.pack_start(&Self::make_section("Memory & Performance"), false, false, 0);

        let row_max = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let max_lbl = gtk::Label::new(Some("Max Active Tabs in RAM"));
        max_lbl.set_xalign(0.0);
        let spin = gtk::SpinButton::with_range(1.0, 20.0, 1.0);
        spin.set_value(config.performance.max_active_tabs as f64);
        let p_spin = proxy.clone();
        spin.connect_value_changed(move |sp| {
            let val = sp.value() as usize;
            let _ = p_spin.send_event(AppEvent::UpdateMaxActiveTabs(val));
        });
        row_max.pack_start(&max_lbl, true, true, 0);
        row_max.pack_end(&spin, false, false, 0);
        mem_card.pack_start(&row_max, false, false, 0);

        let row_idle = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let idle_lbl = gtk::Label::new(Some("Auto-hibernate idle tabs after (minutes, 0 = off)"));
        idle_lbl.set_xalign(0.0);
        let idle_spin = gtk::SpinButton::with_range(0.0, 120.0, 1.0);
        idle_spin.set_value(config.performance.hibernate_after_minutes as f64);
        let p_idle = proxy.clone();
        idle_spin.connect_value_changed(move |sp| {
            let _ = p_idle.send_event(AppEvent::SetHibernateAfterMinutes(sp.value() as u64));
        });
        row_idle.pack_start(&idle_lbl, true, true, 0);
        row_idle.pack_end(&idle_spin, false, false, 0);
        mem_card.pack_start(&row_idle, false, false, 0);

        let p_aud = proxy.clone();
        mem_card.pack_start(
            &Self::make_switch_row(
                "Keep audio-playing tabs awake",
                None,
                config.performance.keep_audio_awake,
                move |v| {
                    let _ = p_aud.send_event(AppEvent::SetKeepAudioAwake(v));
                },
            ),
            false,
            false,
            0,
        );
        let p_pin = proxy.clone();
        mem_card.pack_start(
            &Self::make_switch_row(
                "Keep pinned tabs awake",
                None,
                config.performance.keep_pinned_awake,
                move |v| {
                    let _ = p_pin.send_event(AppEvent::SetKeepPinnedAwake(v));
                },
            ),
            false,
            false,
            0,
        );
        let p_gpu = proxy.clone();
        mem_card.pack_start(
            &Self::make_switch_row(
                "Use hardware acceleration when available (applied on restart)",
                None,
                config.performance.hardware_acceleration,
                move |v| {
                    let _ = p_gpu.send_event(AppEvent::SetHardwareAcceleration(v));
                },
            ),
            false,
            false,
            0,
        );
        let p_scr = proxy.clone();
        mem_card.pack_start(
            &Self::make_switch_row(
                "Use smooth scrolling (applied on restart)",
                None,
                config.performance.smooth_scrolling,
                move |v| {
                    let _ = p_scr.send_event(AppEvent::SetSmoothScrolling(v));
                },
            ),
            false,
            false,
            0,
        );

        let sleep_btn = gtk::Button::with_label("Hibernate Inactive Tabs Now");
        sleep_btn.style_context().add_class("shoclaw-secondary-btn");
        sleep_btn.set_halign(gtk::Align::Start);
        sleep_btn.connect_clicked(move |_| {
            let _ = proxy.send_event(AppEvent::ExecuteCommand("sleep_all".to_string()));
        });
        mem_card.pack_start(&sleep_btn, false, false, 4);

        page.pack_start(&mem_card, false, false, 0);
        page
    }

    fn build_shortcuts_page(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        config: &crate::config::Config,
    ) -> gtk::Box {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let page = Self::make_page("Shortcuts");

        // Editable keybindings card
        let edit_card = Self::make_card();
        edit_card.pack_start(&Self::make_section("Customizable Keybindings"), false, false, 0);
        let customizable = [
            ("command_palette", "Command Palette", &config.keybindings.command_palette),
            ("new_tab", "New Tab", &config.keybindings.new_tab),
            ("close_tab", "Close Tab", &config.keybindings.close_tab),
            ("toggle_sidebar", "Toggle Sidebar", &config.keybindings.toggle_sidebar),
        ];
        for (action, label, current) in customizable {
            let r = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let l = gtk::Label::new(Some(label));
            l.set_xalign(0.0);
            let entry = gtk::Entry::new();
            entry.style_context().add_class("shoclaw-input");
            entry.set_size_request(150, -1);
            entry.set_text(current);
            let save = gtk::Button::with_label("Save");
            save.style_context().add_class("shoclaw-secondary-btn");
            let e_c = entry.clone();
            let p_c = proxy.clone();
            let act_owned = action.to_string();
            save.connect_clicked(move |_| {
                let b = e_c.text().trim().to_string();
                if !b.is_empty() {
                    let _ = p_c.send_event(AppEvent::UpdateKeybinding {
                        action: act_owned.clone(),
                        binding: b,
                    });
                }
            });
            r.pack_start(&l, true, true, 0);
            r.pack_end(&save, false, false, 0);
            r.pack_end(&entry, false, false, 0);
            edit_card.pack_start(&r, false, false, 0);
        }
        page.pack_start(&edit_card, false, false, 0);

        // Full reference card
        let card = Self::make_card();
        card.pack_start(&Self::make_section("All Keyboard Shortcuts"), false, false, 0);
        for &(action, keys) in SHORTCUT_ROWS {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            let act_lbl = gtk::Label::new(Some(action));
            act_lbl.set_xalign(0.0);
            let key_lbl = gtk::Label::new(Some(keys));
            key_lbl.style_context().add_class("shoclaw-kbd");
            row.pack_start(&act_lbl, true, true, 0);
            row.pack_end(&key_lbl, false, false, 0);
            card.pack_start(&row, false, false, 0);
        }

        page.pack_start(&card, false, false, 0);
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_categories_and_shortcuts_present() {
        assert_eq!(SETTINGS_CATEGORIES.len(), 8);
        assert!(SHORTCUT_ROWS.iter().any(|(name, _)| *name == "Command Palette"));
        assert!(SHORTCUT_ROWS.iter().any(|(name, _)| *name == "Open Settings"));
    }
}

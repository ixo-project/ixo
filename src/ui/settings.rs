pub const SETTINGS_CATEGORIES: &[(&str, &str)] = &[
    ("appearance", "Appearance"),
    ("tabs", "Tabs & Memory"),
    ("general", "General"),
    ("shortcuts", "Shortcuts"),
];

pub const SHORTCUT_ROWS: &[(&str, &str)] = &[
    ("Command Palette", "Ctrl + K"),
    ("New Tab", "Ctrl + T"),
    ("Close Tab", "Ctrl + W"),
    ("Toggle Sidebar", "Ctrl + B"),
    ("Zen Mode (Hide Sidebar)", "Ctrl + Shift + B"),
    ("Open Settings", "Ctrl + ,"),
    ("Reload Page", "Ctrl + R"),
    ("Back / Forward", "Alt + ← / →"),
];

pub const SEARCH_ENGINES: &[(&str, &str)] = &[
    ("Brave Search", "https://search.brave.com/search?q={}"),
    ("Google", "https://www.google.com/search?q={}"),
    ("DuckDuckGo", "https://duckduckgo.com/?q={}"),
    ("Bing", "https://www.bing.com/search?q={}"),
];

#[cfg(target_os = "linux")]
pub struct NativeSettings {
    pub root: gtk::Box,
}

#[cfg(target_os = "linux")]
impl NativeSettings {
    pub fn new(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        max_active_tabs: usize,
        homepage: &str,
        search_engine: &str,
    ) -> Self {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        root.style_context().add_class("shoclaw-settings");
        root.set_hexpand(true);
        root.set_vexpand(true);

        let rail = gtk::Box::new(gtk::Orientation::Vertical, 6);
        rail.style_context().add_class("shoclaw-settings-rail");
        rail.set_size_request(210, -1);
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
            if id == "appearance" {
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

        for (target_id, btn) in &nav_buttons {
            let stack_clone = stack.clone();
            let id_owned = target_id.clone();
            let all_btns: Vec<(String, gtk::Button)> = nav_buttons.clone();
            btn.connect_clicked(move |_| {
                stack_clone.set_visible_child_name(&id_owned);
                for (bid, b) in &all_btns {
                    let ctx = b.style_context();
                    if bid == &id_owned {
                        ctx.add_class("shoclaw-settings-nav-active");
                    } else {
                        ctx.remove_class("shoclaw-settings-nav-active");
                    }
                }
            });
        }

        let appearance_page = Self::build_appearance_page(proxy.clone());
        stack.add_named(&appearance_page, "appearance");

        let tabs_page = Self::build_tabs_page(proxy.clone(), max_active_tabs);
        stack.add_named(&tabs_page, "tabs");

        let general_page = Self::build_general_page(proxy.clone(), homepage, search_engine);
        stack.add_named(&general_page, "general");

        let shortcuts_page = Self::build_shortcuts_page();
        stack.add_named(&shortcuts_page, "shortcuts");

        stack.set_visible_child_name("appearance");

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_hexpand(true);
        scroll.set_vexpand(true);
        scroll.add(&stack);

        root.pack_start(&rail, false, false, 0);
        root.pack_start(&scroll, true, true, 0);
        root.show_all();

        let _ = AppEvent::OpenSettings;

        Self { root }
    }

    fn build_appearance_page(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
    ) -> gtk::Box {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let page = gtk::Box::new(gtk::Orientation::Vertical, 18);
        page.set_border_width(28);
        page.set_halign(gtk::Align::Start);
        page.set_size_request(560, -1);

        let title = gtk::Label::new(Some("Appearance"));
        title.style_context().add_class("shoclaw-settings-heading");
        title.set_xalign(0.0);
        page.pack_start(&title, false, false, 0);

        let sidebar_card = gtk::Box::new(gtk::Orientation::Vertical, 12);
        sidebar_card.style_context().add_class("shoclaw-settings-card");

        let sb_title = gtk::Label::new(Some("Sidebar Layout"));
        sb_title.style_context().add_class("shoclaw-settings-section");
        sb_title.set_xalign(0.0);

        let modes_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        for (label, cmd) in [
            ("Expanded", "sidebar_expanded"),
            ("Compact", "sidebar_compact"),
            ("Hidden", "sidebar_hidden"),
        ] {
            let btn = gtk::Button::with_label(label);
            btn.style_context().add_class("shoclaw-secondary-btn");
            let p = proxy.clone();
            let cmd_str = cmd.to_string();
            btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::ExecuteCommand(cmd_str.clone()));
            });
            modes_row.pack_start(&btn, true, true, 0);
        }

        sidebar_card.pack_start(&sb_title, false, false, 0);
        sidebar_card.pack_start(&modes_row, false, false, 0);
        page.pack_start(&sidebar_card, false, false, 0);

        let surface_card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        surface_card.style_context().add_class("shoclaw-settings-card");
        let surf_title = gtk::Label::new(Some("Surface"));
        surf_title.style_context().add_class("shoclaw-settings-section");
        surf_title.set_xalign(0.0);
        let surf_desc = gtk::Label::new(Some("Matte Obsidian (#0E0F13) with inset rounded viewport."));
        surf_desc.style_context().add_class("shoclaw-muted");
        surf_desc.set_xalign(0.0);
        surface_card.pack_start(&surf_title, false, false, 0);
        surface_card.pack_start(&surf_desc, false, false, 0);
        page.pack_start(&surface_card, false, false, 0);

        page
    }

    fn build_tabs_page(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        max_active_tabs: usize,
    ) -> gtk::Box {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let page = gtk::Box::new(gtk::Orientation::Vertical, 18);
        page.set_border_width(28);
        page.set_halign(gtk::Align::Start);
        page.set_size_request(560, -1);

        let title = gtk::Label::new(Some("Tabs & Memory"));
        title.style_context().add_class("shoclaw-settings-heading");
        title.set_xalign(0.0);
        page.pack_start(&title, false, false, 0);

        let card = gtk::Box::new(gtk::Orientation::Vertical, 14);
        card.style_context().add_class("shoclaw-settings-card");

        let row_max = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let max_lbl = gtk::Label::new(Some("Active tabs kept in memory"));
        max_lbl.set_xalign(0.0);
        let spin = gtk::SpinButton::with_range(1.0, 20.0, 1.0);
        spin.set_value(max_active_tabs as f64);
        let p_spin = proxy.clone();
        spin.connect_value_changed(move |s| {
            let val = s.value_as_int().max(1) as usize;
            let _ = p_spin.send_event(AppEvent::UpdateMaxActiveTabs(val));
        });
        row_max.pack_start(&max_lbl, true, true, 0);
        row_max.pack_end(&spin, false, false, 0);

        let row_audio = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let audio_lbl = gtk::Label::new(Some("Keep audio tabs awake"));
        audio_lbl.set_xalign(0.0);
        let audio_switch = gtk::Switch::new();
        audio_switch.set_active(true);
        row_audio.pack_start(&audio_lbl, true, true, 0);
        row_audio.pack_end(&audio_switch, false, false, 0);

        let row_pinned = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let pinned_lbl = gtk::Label::new(Some("Keep pinned tabs awake"));
        pinned_lbl.set_xalign(0.0);
        let pinned_switch = gtk::Switch::new();
        pinned_switch.set_active(true);
        row_pinned.pack_start(&pinned_lbl, true, true, 0);
        row_pinned.pack_end(&pinned_switch, false, false, 0);

        let sleep_btn = gtk::Button::with_label("Sleep inactive tabs now");
        sleep_btn.style_context().add_class("shoclaw-secondary-btn");
        sleep_btn.set_halign(gtk::Align::Start);
        let p_sleep = proxy.clone();
        sleep_btn.connect_clicked(move |_| {
            let _ = p_sleep.send_event(AppEvent::ExecuteCommand("sleep_all".to_string()));
        });

        card.pack_start(&row_max, false, false, 0);
        card.pack_start(&row_audio, false, false, 0);
        card.pack_start(&row_pinned, false, false, 0);
        card.pack_start(&sleep_btn, false, false, 4);
        page.pack_start(&card, false, false, 0);

        page
    }

    fn build_general_page(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        homepage: &str,
        current_engine: &str,
    ) -> gtk::Box {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let page = gtk::Box::new(gtk::Orientation::Vertical, 18);
        page.set_border_width(28);
        page.set_halign(gtk::Align::Start);
        page.set_size_request(560, -1);

        let title = gtk::Label::new(Some("General"));
        title.style_context().add_class("shoclaw-settings-heading");
        title.set_xalign(0.0);
        page.pack_start(&title, false, false, 0);

        let card = gtk::Box::new(gtk::Orientation::Vertical, 12);
        card.style_context().add_class("shoclaw-settings-card");

        let engine_lbl = gtk::Label::new(Some("Default Search Engine"));
        engine_lbl.style_context().add_class("shoclaw-settings-section");
        engine_lbl.set_xalign(0.0);

        let engine_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        for &(name, template) in SEARCH_ENGINES {
            let btn = gtk::Button::with_label(name);
            btn.style_context().add_class(if current_engine == template {
                "shoclaw-primary-btn"
            } else {
                "shoclaw-secondary-btn"
            });
            let p = proxy.clone();
            let tmpl = template.to_string();
            btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::UpdateSearchEngine(tmpl.clone()));
            });
            engine_row.pack_start(&btn, true, true, 0);
        }

        let home_lbl = gtk::Label::new(Some("Homepage"));
        home_lbl.style_context().add_class("shoclaw-settings-section");
        home_lbl.set_xalign(0.0);

        let home_entry = gtk::Entry::new();
        home_entry.style_context().add_class("shoclaw-input");
        home_entry.set_text(homepage);
        home_entry.set_editable(false);

        let cfg_hint = gtk::Label::new(Some("Config file: ~/.config/shoclaw/config.toml"));
        cfg_hint.style_context().add_class("shoclaw-muted");
        cfg_hint.set_xalign(0.0);

        card.pack_start(&engine_lbl, false, false, 0);
        card.pack_start(&engine_row, false, false, 2);
        card.pack_start(&home_lbl, false, false, 4);
        card.pack_start(&home_entry, false, false, 0);
        card.pack_start(&cfg_hint, false, false, 0);
        page.pack_start(&card, false, false, 0);

        page
    }

    fn build_shortcuts_page() -> gtk::Box {
        use gtk::prelude::*;

        let page = gtk::Box::new(gtk::Orientation::Vertical, 18);
        page.set_border_width(28);
        page.set_halign(gtk::Align::Start);
        page.set_size_request(560, -1);

        let title = gtk::Label::new(Some("Shortcuts"));
        title.style_context().add_class("shoclaw-settings-heading");
        title.set_xalign(0.0);
        page.pack_start(&title, false, false, 0);

        let card = gtk::Box::new(gtk::Orientation::Vertical, 10);
        card.style_context().add_class("shoclaw-settings-card");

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
        assert_eq!(SETTINGS_CATEGORIES.len(), 4);
        assert!(SHORTCUT_ROWS.iter().any(|(name, _)| *name == "Command Palette"));
        assert!(SHORTCUT_ROWS.iter().any(|(name, _)| *name == "Open Settings"));
    }
}

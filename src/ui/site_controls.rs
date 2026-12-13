#[cfg(target_os = "linux")]
use crate::browser::AppEvent;
#[cfg(target_os = "linux")]
use crate::storage::{PermissionState, SitePermissionKind, SitePrefsStore};
#[cfg(target_os = "linux")]
use crate::ui::icons;
#[cfg(target_os = "linux")]
use gtk::prelude::RevealerExt;

#[cfg(target_os = "linux")]
pub struct ShieldPopover {
    pub button: gtk::Button,
    popover: gtk::Popover,
    host_label: gtk::Label,
    secure_label: gtk::Label,
    banner_box: gtk::Box,
    banner_title: gtk::Label,
    blocked_label: gtk::Label,
    toggle_switch: gtk::Switch,
    updating: std::rc::Rc<std::cell::Cell<bool>>,
    current_host: std::rc::Rc<std::cell::RefCell<String>>,
    current_url: std::rc::Rc<std::cell::RefCell<String>>,
}

#[cfg(target_os = "linux")]
impl ShieldPopover {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;

        let button = gtk::Button::new();
        button.style_context().add_class("shoclaw-icon-btn");
        button.set_image(Some(&icons::svg_image_colored(icons::ICON_SHIELD, 14, "#fb923c")));
        button.set_tooltip_text(Some("Shoclaw Shield & Cookies"));

        let popover = gtk::Popover::new(Some(&button));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Bottom);

        let container = gtk::Box::new(gtk::Orientation::Vertical, 10);
        container.set_border_width(14);
        container.set_size_request(300, -1);

        let top_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let host_label = gtk::Label::new(Some("shoclaw"));
        host_label.set_xalign(0.0);
        host_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let secure_label = gtk::Label::new(Some("Internal page"));
        secure_label.style_context().add_class("shoclaw-muted");
        top_row.pack_start(&host_label, true, true, 0);
        top_row.pack_end(&secure_label, false, false, 0);

        let banner_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        banner_box.style_context().add_class("shoclaw-shield-banner");
        let banner_title = gtk::Label::new(Some("Shoclaw Shield is active"));
        banner_title.set_xalign(0.0);
        let blocked_label = gtk::Label::new(Some("0 ads & trackers blocked on this tab"));
        blocked_label.style_context().add_class("shoclaw-muted");
        blocked_label.set_xalign(0.0);
        banner_box.pack_start(&banner_title, false, false, 0);
        banner_box.pack_start(&blocked_label, false, false, 0);

        let toggle_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let toggle_lbl = gtk::Label::new(Some("Ad & Tracker Blocking"));
        toggle_lbl.set_xalign(0.0);
        let toggle_switch = gtk::Switch::new();
        toggle_switch.set_active(true);
        toggle_row.pack_start(&toggle_lbl, true, true, 0);
        toggle_row.pack_end(&toggle_switch, false, false, 0);

        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep.style_context().add_class("shoclaw-divider");

        let clear_cookies_btn = gtk::Button::with_label("Clear cookies & site data");
        clear_cookies_btn.style_context().add_class("shoclaw-menu-item");
        let settings_btn = gtk::Button::with_label("Privacy Settings");
        settings_btn.style_context().add_class("shoclaw-menu-item");

        container.pack_start(&top_row, false, false, 0);
        container.pack_start(&banner_box, false, false, 0);
        container.pack_start(&toggle_row, false, false, 2);
        container.pack_start(&sep, false, false, 2);
        container.pack_start(&clear_cookies_btn, false, false, 0);
        container.pack_start(&settings_btn, false, false, 0);
        container.show_all();
        popover.add(&container);

        let updating = Rc::new(Cell::new(false));
        let current_host = Rc::new(RefCell::new(String::new()));
        let current_url = Rc::new(RefCell::new(String::new()));

        {
            let upd = updating.clone();
            let host_c = current_host.clone();
            let p = proxy.clone();
            toggle_switch.connect_state_set(move |_, active| {
                if !upd.get() {
                    let host = host_c.borrow().clone();
                    if !host.is_empty() {
                        let _ = p.send_event(AppEvent::ToggleSiteShield {
                            host,
                            enabled: active,
                        });
                    }
                }
                gtk::glib::Propagation::Proceed
            });
        }

        {
            let url_c = current_url.clone();
            let pop_c = popover.clone();
            let p = proxy.clone();
            clear_cookies_btn.connect_clicked(move |_| {
                let url = url_c.borrow().clone();
                if !url.is_empty() {
                    let _ = p.send_event(AppEvent::ClearSiteCookies(url));
                }
                pop_c.popdown();
            });
        }

        {
            let pop_c = popover.clone();
            let p = proxy.clone();
            settings_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::OpenSettings);
                pop_c.popdown();
            });
        }

        {
            let pop_open = popover.clone();
            let p = proxy;
            button.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::RefreshSiteControls);
                pop_open.popup();
            });
        }

        Self {
            button,
            popover,
            host_label,
            secure_label,
            banner_box,
            banner_title,
            blocked_label,
            toggle_switch,
            updating,
            current_host,
            current_url,
        }
    }

    pub fn update(&self, url: &str, shield_enabled: bool, blocked_count: u32) {
        use gtk::prelude::*;

        *self.current_url.borrow_mut() = url.to_string();
        let host = crate::filter::extract_host_lower(url).unwrap_or_default();
        *self.current_host.borrow_mut() = host.clone();

        if host.is_empty() {
            self.host_label.set_text("Shoclaw Internal");
            self.secure_label.set_text("Local");
        } else {
            self.host_label.set_text(&host);
            if url.starts_with("https://") {
                self.secure_label.set_text("Connection secure");
            } else {
                self.secure_label.set_text("Not secure");
            }
        }

        self.updating.set(true);
        self.toggle_switch.set_active(shield_enabled);
        self.toggle_switch.set_sensitive(!host.is_empty());
        self.updating.set(false);

        let ctx = self.banner_box.style_context();
        if shield_enabled {
            ctx.remove_class("shoclaw-shield-banner-off");
            ctx.add_class("shoclaw-shield-banner");
            self.banner_title.set_text("Shoclaw Shield is on");
            self.button.set_image(Some(&icons::svg_image_colored(
                icons::ICON_SHIELD,
                14,
                "#fb923c",
            )));
        } else {
            ctx.remove_class("shoclaw-shield-banner");
            ctx.add_class("shoclaw-shield-banner-off");
            self.banner_title.set_text("Shield paused on this site");
            self.button.set_image(Some(&icons::svg_image_colored(
                icons::ICON_SHIELD_OFF,
                14,
                "#7c3f1d",
            )));
        }

        self.blocked_label.set_text(&format!(
            "{} ads & trackers blocked on this tab",
            blocked_count
        ));
        let _ = &self.popover;
    }
}

#[cfg(target_os = "linux")]
pub struct PermissionsPopover {
    pub button: gtk::Button,
    popover: gtk::Popover,
    header_label: gtk::Label,
    list_box: gtk::Box,
    proxy: tao::event_loop::EventLoopProxy<AppEvent>,
}

#[cfg(target_os = "linux")]
impl PermissionsPopover {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;

        let button = gtk::Button::new();
        button.style_context().add_class("shoclaw-icon-btn");
        button.set_image(Some(&icons::svg_image_colored(icons::ICON_SLIDERS, 14, "#fb923c")));
        button.set_tooltip_text(Some("Site Permissions"));

        let popover = gtk::Popover::new(Some(&button));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Bottom);

        let container = gtk::Box::new(gtk::Orientation::Vertical, 10);
        container.set_border_width(14);
        container.set_size_request(310, -1);

        let header_label = gtk::Label::new(Some("Site Permissions"));
        header_label.set_xalign(0.0);
        header_label.style_context().add_class("shoclaw-settings-section");

        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep.style_context().add_class("shoclaw-divider");

        let list_box = gtk::Box::new(gtk::Orientation::Vertical, 8);

        container.pack_start(&header_label, false, false, 0);
        container.pack_start(&sep, false, false, 0);
        container.pack_start(&list_box, false, false, 0);
        container.show_all();
        popover.add(&container);

        let pop_open = popover.clone();
        let p_open = proxy.clone();
        button.connect_clicked(move |_| {
            let _ = p_open.send_event(AppEvent::RefreshSiteControls);
            pop_open.popup();
        });

        Self {
            button,
            popover,
            header_label,
            list_box,
            proxy,
        }
    }

    pub fn update(&self, url: &str, prefs: &SitePrefsStore) {
        use gtk::prelude::*;

        self.list_box.foreach(|c| self.list_box.remove(c));
        let Some(host) = crate::filter::extract_host_lower(url) else {
            self.header_label.set_text("Permissions (Internal Page)");
            let lbl = gtk::Label::new(Some("Permissions apply to websites (http/https)."));
            lbl.style_context().add_class("shoclaw-muted");
            lbl.set_xalign(0.0);
            self.list_box.pack_start(&lbl, false, false, 4);
            self.list_box.show_all();
            return;
        };

        self.header_label
            .set_text(&format!("Permissions for {}", host));

        for kind in SitePermissionKind::ALL {
            let state = prefs.permission(&host, kind);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);

            let lbl = gtk::Label::new(Some(kind.label()));
            lbl.set_xalign(0.0);

            let (pill_text, next_state, extra_class) = match state {
                PermissionState::Ask => ("Ask", PermissionState::Allow, None),
                PermissionState::Allow => ("Allowed ×", PermissionState::Block, Some("shoclaw-perm-allow")),
                PermissionState::Block => ("Blocked ×", PermissionState::Ask, Some("shoclaw-perm-block")),
            };

            let pill = gtk::Button::with_label(pill_text);
            pill.style_context().add_class("shoclaw-perm-pill");
            if let Some(cls) = extra_class {
                pill.style_context().add_class(cls);
            }
            let host_c = host.clone();
            let p_c = self.proxy.clone();
            pill.connect_clicked(move |_| {
                let _ = p_c.send_event(AppEvent::SetSitePermission {
                    host: host_c.clone(),
                    kind,
                    state: next_state,
                });
            });

            row.pack_start(&lbl, true, true, 0);
            row.pack_end(&pill, false, false, 0);
            self.list_box.pack_start(&row, false, false, 0);
        }

        self.list_box.show_all();
        let _ = &self.popover;
    }
}

#[cfg(target_os = "linux")]
pub struct TranslatePopover {
    pub button: gtk::Button,
    popover: gtk::Popover,
}

#[cfg(target_os = "linux")]
impl TranslatePopover {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;

        let button = gtk::Button::new();
        button.style_context().add_class("shoclaw-icon-btn");
        button.set_image(Some(&icons::svg_image_colored(
            icons::ICON_TRANSLATE,
            14,
            "#fb923c",
        )));
        button.set_tooltip_text(Some("Translate Page"));

        let popover = gtk::Popover::new(Some(&button));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Bottom);

        let container = gtk::Box::new(gtk::Orientation::Vertical, 10);
        container.set_border_width(14);
        container.set_size_request(250, -1);

        let title = gtk::Label::new(Some("Translate Page"));
        title.style_context().add_class("shoclaw-settings-section");
        title.set_xalign(0.0);

        let combo = gtk::ComboBoxText::new();
        let langs = [
            ("id", "Indonesian"),
            ("en", "English"),
            ("ja", "Japanese"),
            ("ko", "Korean"),
            ("zh-CN", "Chinese (Simplified)"),
            ("es", "Spanish"),
            ("fr", "French"),
            ("de", "German"),
            ("ar", "Arabic"),
        ];
        for (code, name) in langs {
            combo.append(Some(code), name);
        }
        combo.set_active_id(Some("id"));

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let translate_btn = gtk::Button::with_label("Translate");
        translate_btn.style_context().add_class("shoclaw-primary-btn");
        let original_btn = gtk::Button::with_label("Original");
        original_btn.style_context().add_class("shoclaw-secondary-btn");
        actions.pack_start(&translate_btn, true, true, 0);
        actions.pack_start(&original_btn, true, true, 0);

        {
            let combo_c = combo.clone();
            let pop_c = popover.clone();
            let p = proxy.clone();
            translate_btn.connect_clicked(move |_| {
                let lang = combo_c
                    .active_id()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "id".to_string());
                let _ = p.send_event(AppEvent::TranslateActivePage(lang));
                pop_c.popdown();
            });
        }

        {
            let pop_c = popover.clone();
            let p = proxy;
            original_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::RestoreOriginalPage);
                pop_c.popdown();
            });
        }

        container.pack_start(&title, false, false, 0);
        container.pack_start(&combo, false, false, 0);
        container.pack_start(&actions, false, false, 0);
        container.show_all();
        popover.add(&container);

        let pop_open = popover.clone();
        button.connect_clicked(move |_| {
            pop_open.popup();
        });

        Self { button, popover }
    }

    pub fn open_popover(&self) {
        use gtk::prelude::*;
        self.popover.popup();
    }
}

#[cfg(target_os = "linux")]
fn engine_origin_url(url_template: &str) -> String {
    if let Some(idx) = url_template.find("://") {
        let rest = &url_template[idx + 3..];
        let host = rest.split('/').next().unwrap_or("");
        if !host.is_empty() {
            return format!("{}://{}/", &url_template[..idx], host);
        }
    }
    url_template.to_string()
}

#[cfg(target_os = "linux")]
pub struct SearchEnginePicker {
    pub button: gtk::Button,
    popover: gtk::Popover,
    icon_slot: gtk::Box,
    chevron: gtk::Image,
    engines_box: gtk::Box,
    target_entry: Option<gtk::Entry>,
    proxy: tao::event_loop::EventLoopProxy<AppEvent>,
}

#[cfg(target_os = "linux")]
impl SearchEnginePicker {
    pub fn new(
        proxy: tao::event_loop::EventLoopProxy<AppEvent>,
        target_entry: Option<gtk::Entry>,
    ) -> Self {
        use gtk::prelude::*;

        let button = gtk::Button::new();
        button.style_context().add_class("shoclaw-engine-pill");
        button.set_relief(gtk::ReliefStyle::None);
        button.set_tooltip_text(Some("Switch search engine or search shortcuts"));

        let btn_inner = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let icon_slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let init_icon = icons::svg_image_colored(icons::ICON_SEARCH, 14, "#fb923c");
        icon_slot.pack_start(&init_icon, false, false, 0);
        let chevron = icons::svg_image_colored(icons::ICON_CHEVRON_DOWN, 11, "#fb923c");
        btn_inner.pack_start(&icon_slot, false, false, 0);
        btn_inner.pack_start(&chevron, false, false, 0);
        btn_inner.show_all();
        button.add(&btn_inner);

        let popover = gtk::Popover::new(Some(&button));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Bottom);

        let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
        menu.set_border_width(8);
        menu.set_size_request(230, -1);

        let hdr = gtk::Label::new(Some("Search with:"));
        hdr.style_context().add_class("shoclaw-muted");
        hdr.set_xalign(0.0);
        hdr.set_margin_start(8);
        hdr.set_margin_bottom(2);
        menu.pack_start(&hdr, false, false, 0);

        let engines_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        menu.pack_start(&engines_box, false, false, 0);

        let sep1 = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep1.style_context().add_class("shoclaw-divider");
        menu.pack_start(&sep1, false, false, 4);

        let add_quick = |menu: &gtk::Box, icon_svg: &str, label: &str, accel: &str, ev: AppEvent| {
            let b = gtk::Button::new();
            b.style_context().add_class("shoclaw-menu-item");
            b.set_relief(gtk::ReliefStyle::None);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let ic = icons::svg_image_colored(icon_svg, 14, "#e4e4e7");
            let lbl = gtk::Label::new(Some(label));
            lbl.set_xalign(0.0);
            row.pack_start(&ic, false, false, 0);
            row.pack_start(&lbl, true, true, 0);
            if !accel.is_empty() {
                let acc = gtk::Label::new(Some(accel));
                acc.style_context().add_class("shoclaw-muted");
                row.pack_end(&acc, false, false, 0);
            }
            b.add(&row);
            let p = proxy.clone();
            let pop_c = popover.clone();
            b.connect_clicked(move |_| {
                pop_c.popdown();
                let _ = p.send_event(ev.clone());
            });
            menu.pack_start(&b, false, false, 0);
        };

        add_quick(&menu, icons::ICON_STAR, "Bookmarks", "", AppEvent::OpenBookmarks);
        add_quick(&menu, icons::ICON_FOLDER, "Tabs", "Ctrl+Shift+A", AppEvent::TogglePalette);
        add_quick(&menu, icons::ICON_HISTORY, "History", "", AppEvent::OpenHistory);
        add_quick(&menu, icons::ICON_BOLT, "Actions", "", AppEvent::TogglePalette);

        let sep2 = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep2.style_context().add_class("shoclaw-divider");
        menu.pack_start(&sep2, false, false, 4);

        add_quick(&menu, icons::ICON_SETTINGS, "Settings", "", AppEvent::OpenSettings);

        menu.show_all();
        popover.add(&menu);

        {
            let pop_c = popover.clone();
            button.connect_clicked(move |_| {
                pop_c.popup();
            });
        }
        {
            let chev = chevron.clone();
            popover.connect_show(move |_| {
                let up = icons::svg_image_colored(icons::ICON_CHEVRON_UP, 11, "#fb923c");
                if let Some(pb) = up.pixbuf() {
                    chev.set_from_pixbuf(Some(&pb));
                }
            });
        }
        {
            let chev = chevron.clone();
            popover.connect_closed(move |_| {
                let down = icons::svg_image_colored(icons::ICON_CHEVRON_DOWN, 11, "#fb923c");
                if let Some(pb) = down.pixbuf() {
                    chev.set_from_pixbuf(Some(&pb));
                }
            });
        }

        Self {
            button,
            popover,
            icon_slot,
            chevron,
            engines_box,
            target_entry,
            proxy,
        }
    }

    pub fn update(
        &self,
        active_template: &str,
        engines: &[crate::config::SearchEngineEntry],
    ) -> String {
        use crate::ui::favicon;
        use gtk::prelude::*;

        let active = engines
            .iter()
            .find(|e| e.url_template == active_template)
            .or_else(|| engines.iter().find(|e| e.enabled))
            .or_else(|| engines.first());

        let (active_name, active_url) = if let Some(eng) = active {
            (eng.name.clone(), eng.url_template.clone())
        } else {
            ("Search".to_string(), active_template.to_string())
        };

        self.icon_slot.foreach(|c| self.icon_slot.remove(c));
        let pill_fav = icons::search_engine_icon(&active_url, 18)
            .unwrap_or_else(|| favicon::favicon_image(&engine_origin_url(&active_url), 18));
        self.icon_slot.pack_start(&pill_fav, false, false, 0);
        self.icon_slot.show_all();

        self.engines_box.foreach(|c| self.engines_box.remove(c));
        for eng in engines.iter().filter(|e| e.enabled) {
            let item_btn = gtk::Button::new();
            item_btn.style_context().add_class("shoclaw-menu-item");
            item_btn.set_relief(gtk::ReliefStyle::None);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let fav = icons::search_engine_icon(&eng.url_template, 17)
                .unwrap_or_else(|| favicon::favicon_image(&engine_origin_url(&eng.url_template), 17));
            let lbl = gtk::Label::new(Some(&eng.name));
            lbl.set_xalign(0.0);
            row.pack_start(&fav, false, false, 0);
            row.pack_start(&lbl, true, true, 0);
            if eng.url_template == active_url {
                let dot = gtk::Label::new(Some("✓"));
                dot.style_context().add_class("shoclaw-muted");
                row.pack_end(&dot, false, false, 0);
            }
            item_btn.add(&row);

            let tmpl = eng.url_template.clone();
            let p = self.proxy.clone();
            let pop_c = self.popover.clone();
            let target_e = self.target_entry.clone();
            item_btn.connect_clicked(move |_| {
                pop_c.popdown();
                let _ = p.send_event(AppEvent::UpdateSearchEngine(tmpl.clone()));
                if let Some(ref e) = target_e {
                    e.grab_focus();
                }
            });
            self.engines_box.pack_start(&item_btn, false, false, 0);
        }
        self.engines_box.show_all();
        let _ = &self.chevron;
        active_name
    }
}

#[cfg(target_os = "linux")]
pub struct CustomizeSidebarDrawer {
    pub revealer: gtk::Revealer,
    vertical_chk: gtk::CheckButton,
    expand_hover_chk: gtk::CheckButton,
    hide_sidebar_chk: gtk::CheckButton,
    move_right_chk: gtk::CheckButton,
    tool_bookmarks_chk: gtk::CheckButton,
    tool_history_chk: gtk::CheckButton,
    tool_passwords_chk: gtk::CheckButton,
    tool_downloads_chk: gtk::CheckButton,
    syncing: std::rc::Rc<std::cell::Cell<bool>>,
}

#[cfg(target_os = "linux")]
impl CustomizeSidebarDrawer {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use crate::config::{SidebarMode, TabLayout};
        use gtk::prelude::*;
        use std::cell::Cell;
        use std::rc::Rc;

        let revealer = gtk::Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
        revealer.set_transition_duration(240);
        revealer.set_reveal_child(false);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
        root.style_context().add_class("shoclaw-bm-drawer");
        root.set_size_request(260, -1);
        root.set_border_width(14);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = gtk::Label::new(Some("Customize sidebar"));
        title.style_context().add_class("shoclaw-settings-section");
        title.set_xalign(0.0);

        let close_btn = gtk::Button::new();
        close_btn.set_image(Some(&icons::svg_image_colored(
            icons::ICON_CLOSE,
            13,
            "#fb923c",
        )));
        close_btn.style_context().add_class("shoclaw-icon-btn");
        let p_close = proxy.clone();
        close_btn.connect_clicked(move |_| {
            let _ = p_close.send_event(AppEvent::ToggleCustomizeSidebar);
        });
        header.pack_start(&title, true, true, 0);
        header.pack_end(&close_btn, false, false, 0);

        let syncing = Rc::new(Cell::new(false));

        let settings_lbl = gtk::Label::new(Some("Settings"));
        settings_lbl.style_context().add_class("shoclaw-customize-section");
        settings_lbl.set_xalign(0.0);

        let vertical_chk = gtk::CheckButton::with_label("Vertical tabs");
        let expand_hover_chk = gtk::CheckButton::with_label("Expand sidebar on hover");
        expand_hover_chk.set_margin_start(20);
        let hide_sidebar_chk = gtk::CheckButton::with_label("Hide tabs and sidebar");
        hide_sidebar_chk.set_margin_start(20);
        let move_right_chk = gtk::CheckButton::with_label("Move sidebar to the right");

        let tools_lbl = gtk::Label::new(Some("Tools"));
        tools_lbl.style_context().add_class("shoclaw-customize-section");
        tools_lbl.set_xalign(0.0);

        let make_tool_check = |icon_svg: &str, text: &str| {
            let chk = gtk::CheckButton::new();
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let ic = icons::svg_image_colored(icon_svg, 14, "#fb923c");
            let lbl = gtk::Label::new(Some(text));
            lbl.set_xalign(0.0);
            row.pack_start(&ic, false, false, 0);
            row.pack_start(&lbl, false, false, 0);
            chk.add(&row);
            chk
        };

        let tool_bookmarks_chk = make_tool_check(icons::ICON_STAR, "Bookmarks");
        let tool_history_chk = make_tool_check(icons::ICON_HISTORY, "History");
        let tool_passwords_chk = make_tool_check(icons::ICON_KEY, "Passwords");
        let tool_downloads_chk = make_tool_check(icons::ICON_DOWNLOAD, "Downloads");

        {
            let s = syncing.clone();
            let p = proxy.clone();
            vertical_chk.connect_toggled(move |chk| {
                if !s.get() {
                    let layout = if chk.is_active() {
                        TabLayout::Vertical
                    } else {
                        TabLayout::Horizontal
                    };
                    let _ = p.send_event(AppEvent::SetTabLayout(layout));
                }
            });
        }
        {
            let s = syncing.clone();
            let p = proxy.clone();
            expand_hover_chk.connect_toggled(move |chk| {
                if !s.get() {
                    let _ = p.send_event(AppEvent::SetSidebarExpandOnHover(chk.is_active()));
                }
            });
        }
        {
            let s = syncing.clone();
            let p = proxy.clone();
            hide_sidebar_chk.connect_toggled(move |chk| {
                if !s.get() {
                    let mode = if chk.is_active() {
                        SidebarMode::Hidden
                    } else {
                        SidebarMode::Expanded
                    };
                    let _ = p.send_event(AppEvent::SetVerticalMode(mode));
                }
            });
        }
        {
            let s = syncing.clone();
            let p = proxy.clone();
            move_right_chk.connect_toggled(move |chk| {
                if !s.get() {
                    let _ = p.send_event(AppEvent::SetSidebarPositionRight(chk.is_active()));
                }
            });
        }

        for (tool_name, chk) in [
            ("bookmarks", &tool_bookmarks_chk),
            ("history", &tool_history_chk),
            ("passwords", &tool_passwords_chk),
            ("downloads", &tool_downloads_chk),
        ] {
            let s = syncing.clone();
            let p = proxy.clone();
            let t = tool_name.to_string();
            chk.connect_toggled(move |c| {
                if !s.get() {
                    let _ = p.send_event(AppEvent::SetSidebarToolVisible {
                        tool: t.clone(),
                        visible: c.is_active(),
                    });
                }
            });
        }

        let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
        body.pack_start(&settings_lbl, false, false, 0);
        body.pack_start(&vertical_chk, false, false, 0);
        body.pack_start(&expand_hover_chk, false, false, 0);
        body.pack_start(&hide_sidebar_chk, false, false, 0);
        body.pack_start(&move_right_chk, false, false, 2);
        body.pack_start(&tools_lbl, false, false, 4);
        body.pack_start(&tool_bookmarks_chk, false, false, 0);
        body.pack_start(&tool_history_chk, false, false, 0);
        body.pack_start(&tool_passwords_chk, false, false, 0);
        body.pack_start(&tool_downloads_chk, false, false, 0);

        let footer_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep.style_context().add_class("shoclaw-divider");
        let manage_btn = gtk::Button::new();
        manage_btn.style_context().add_class("shoclaw-link-btn");
        manage_btn.set_relief(gtk::ReliefStyle::None);
        let manage_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let manage_ic = icons::svg_image_colored(icons::ICON_SETTINGS, 14, "#fb923c");
        let manage_lbl = gtk::Label::new(Some("Manage Shoclaw settings"));
        manage_lbl.set_xalign(0.0);
        manage_row.pack_start(&manage_ic, false, false, 0);
        manage_row.pack_start(&manage_lbl, false, false, 0);
        manage_btn.add(&manage_row);
        let p_set = proxy;
        manage_btn.connect_clicked(move |_| {
            let _ = p_set.send_event(AppEvent::OpenSettings);
        });
        footer_box.pack_start(&sep, false, false, 0);
        footer_box.pack_start(&manage_btn, false, false, 0);

        root.pack_start(&header, false, false, 0);
        root.pack_start(&body, true, true, 0);
        root.pack_end(&footer_box, false, false, 0);

        let ev_box = gtk::EventBox::new();
        ev_box.set_visible_window(true);
        ev_box.add(&root);
        ev_box.show_all();
        revealer.add(&ev_box);

        Self {
            revealer,
            vertical_chk,
            expand_hover_chk,
            hide_sidebar_chk,
            move_right_chk,
            tool_bookmarks_chk,
            tool_history_chk,
            tool_passwords_chk,
            tool_downloads_chk,
            syncing,
        }
    }

    pub fn set_slide_right(&self, slide_right: bool) {
        if slide_right {
            self.revealer
                .set_transition_type(gtk::RevealerTransitionType::SlideRight);
        } else {
            self.revealer
                .set_transition_type(gtk::RevealerTransitionType::SlideLeft);
        }
    }

    pub fn close(&self) {
        self.revealer.set_reveal_child(false);
    }

    pub fn toggle(&self) -> bool {
        let open = !self.revealer.reveals_child();
        self.revealer.set_reveal_child(open);
        open
    }

    pub fn update(&self, config: &crate::config::Config) {
        use crate::config::{SidebarMode, TabLayout};
        use gtk::prelude::*;

        self.syncing.set(true);
        let is_vertical = config.tabs.tab_layout == TabLayout::Vertical;
        self.vertical_chk.set_active(is_vertical);
        self.expand_hover_chk
            .set_active(config.sidebar.expand_on_hover);
        self.expand_hover_chk.set_sensitive(is_vertical);
        self.hide_sidebar_chk
            .set_active(config.general.sidebar_mode == SidebarMode::Hidden);
        self.hide_sidebar_chk.set_sensitive(is_vertical);
        self.move_right_chk
            .set_active(config.sidebar.position_right);

        self.tool_bookmarks_chk
            .set_active(config.sidebar.show_bookmarks);
        self.tool_history_chk.set_active(config.sidebar.show_history);
        self.tool_passwords_chk
            .set_active(config.sidebar.show_passwords);
        self.tool_downloads_chk
            .set_active(config.sidebar.show_downloads);
        self.syncing.set(false);
    }
}

#[cfg(target_os = "linux")]
pub struct BookmarkPopover {
    pub button: gtk::Button,
    popover: gtk::Popover,
    heading: gtk::Label,
    title_entry: gtk::Entry,
    selected_folder: std::rc::Rc<std::cell::RefCell<String>>,
    loc_label: gtk::Label,
    tree_wrap: gtk::Box,
    folder_list_box: gtk::Box,
    tree_expanded: std::rc::Rc<std::cell::Cell<bool>>,
    exp_chevron: gtk::Image,
    new_folder_row: gtk::Box,
    new_folder_entry: gtk::Entry,
    tags_entry: gtk::Entry,
    remove_btn: gtk::Button,
    current_url: std::rc::Rc<std::cell::RefCell<String>>,
    proxy: tao::event_loop::EventLoopProxy<AppEvent>,
}

#[cfg(target_os = "linux")]
impl BookmarkPopover {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;

        let button = gtk::Button::new();
        button.style_context().add_class("shoclaw-icon-btn");
        button.set_image(Some(&icons::svg_image_colored(icons::ICON_STAR, 14, "#fb923c")));
        button.set_tooltip_text(Some("Bookmark this page (Ctrl+D)"));

        let popover = gtk::Popover::new(Some(&button));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Bottom);

        let container = gtk::Box::new(gtk::Orientation::Vertical, 10);
        container.set_border_width(16);
        container.set_size_request(320, -1);

        let heading = gtk::Label::new(Some("Add bookmark"));
        heading.style_context().add_class("shoclaw-settings-section");
        heading.set_halign(gtk::Align::Center);

        let top_sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        top_sep.style_context().add_class("shoclaw-divider");

        let name_lbl = gtk::Label::new(Some("Name"));
        name_lbl.set_xalign(0.0);
        let title_entry = gtk::Entry::new();
        title_entry.style_context().add_class("shoclaw-input");
        title_entry.set_placeholder_text(Some("Bookmark name"));

        let loc_lbl = gtk::Label::new(Some("Location"));
        loc_lbl.set_xalign(0.0);

        let selected_folder = Rc::new(RefCell::new("Bookmarks Toolbar".to_string()));
        let tree_expanded = Rc::new(Cell::new(true));

        let loc_header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let loc_toggle_btn = gtk::Button::new();
        loc_toggle_btn.style_context().add_class("shoclaw-folder-opt");
        let loc_btn_inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let loc_icon = icons::svg_image_colored(icons::ICON_FOLDER, 14, "#fb923c");
        let loc_label = gtk::Label::new(Some("Bookmarks Toolbar"));
        loc_label.set_xalign(0.0);
        loc_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let loc_dd_chev = icons::svg_image(icons::ICON_CHEVRON_DOWN, 12);
        loc_btn_inner.pack_start(&loc_icon, false, false, 0);
        loc_btn_inner.pack_start(&loc_label, true, true, 0);
        loc_btn_inner.pack_end(&loc_dd_chev, false, false, 0);
        loc_toggle_btn.add(&loc_btn_inner);

        let exp_toggle_btn = gtk::Button::new();
        exp_toggle_btn.style_context().add_class("shoclaw-folder-opt");
        let exp_chevron = icons::svg_image(icons::ICON_CHEVRON_UP, 12);
        exp_toggle_btn.set_image(Some(&exp_chevron));
        exp_toggle_btn.set_tooltip_text(Some("Expand or collapse folder tree"));

        loc_header.pack_start(&loc_toggle_btn, true, true, 0);
        loc_header.pack_end(&exp_toggle_btn, false, false, 0);

        let tree_wrap = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let tree_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        tree_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        tree_scroll.set_min_content_height(130);
        tree_scroll.set_max_content_height(175);
        tree_scroll.style_context().add_class("shoclaw-folder-tree");

        let folder_list_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        tree_scroll.add(&folder_list_box);

        let new_folder_btn = gtk::Button::new();
        new_folder_btn.style_context().add_class("shoclaw-secondary-btn");
        new_folder_btn.set_halign(gtk::Align::Start);
        let nf_inner = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let nf_ic = icons::svg_image_colored(icons::ICON_FOLDER_PLUS, 13, "#fb923c");
        let nf_lbl = gtk::Label::new(Some("New Folder"));
        nf_inner.pack_start(&nf_ic, false, false, 0);
        nf_inner.pack_start(&nf_lbl, false, false, 0);
        new_folder_btn.add(&nf_inner);

        let new_folder_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let new_folder_entry = gtk::Entry::new();
        new_folder_entry.style_context().add_class("shoclaw-input");
        new_folder_entry.set_placeholder_text(Some("Folder name..."));
        let create_folder_btn = gtk::Button::with_label("Create");
        create_folder_btn.style_context().add_class("shoclaw-primary-btn");
        new_folder_row.pack_start(&new_folder_entry, true, true, 0);
        new_folder_row.pack_end(&create_folder_btn, false, false, 0);

        tree_wrap.pack_start(&tree_scroll, false, false, 0);
        tree_wrap.pack_start(&new_folder_btn, false, false, 0);
        tree_wrap.pack_start(&new_folder_row, false, false, 0);

        {
            let tw = tree_wrap.clone();
            let te = tree_expanded.clone();
            let chev = exp_chevron.clone();
            let toggle_tree = move || {
                let next = !te.get();
                te.set(next);
                tw.set_visible(next);
                let ic = if next {
                    icons::svg_image(icons::ICON_CHEVRON_UP, 12)
                } else {
                    icons::svg_image(icons::ICON_CHEVRON_DOWN, 12)
                };
                if let Some(pb) = ic.pixbuf() {
                    chev.set_from_pixbuf(Some(&pb));
                }
            };
            let t1 = toggle_tree.clone();
            loc_toggle_btn.connect_clicked(move |_| t1());
            let t2 = toggle_tree;
            exp_toggle_btn.connect_clicked(move |_| t2());
        }

        {
            let nfr = new_folder_row.clone();
            let nfe = new_folder_entry.clone();
            new_folder_btn.connect_clicked(move |_| {
                let vis = !nfr.is_visible();
                nfr.set_visible(vis);
                if vis {
                    nfe.set_text("");
                    nfe.grab_focus();
                }
            });
        }

        {
            let sf = selected_folder.clone();
            let nfe = new_folder_entry.clone();
            let nfr = new_folder_row.clone();
            let p_cf = proxy.clone();
            let do_create = move || {
                let name = nfe.text().trim().to_string();
                if !name.is_empty() {
                    let _ = p_cf.send_event(AppEvent::CreateBookmarkFolder {
                        parent: sf.borrow().clone(),
                        name,
                    });
                    nfe.set_text("");
                    nfr.set_visible(false);
                }
            };
            let dc1 = do_create.clone();
            create_folder_btn.connect_clicked(move |_| dc1());
            let dc2 = do_create;
            new_folder_entry.connect_activate(move |_| dc2());
        }

        let tags_lbl = gtk::Label::new(Some("Tags"));
        tags_lbl.set_xalign(0.0);
        let tags_entry = gtk::Entry::new();
        tags_entry.style_context().add_class("shoclaw-input");
        tags_entry.set_placeholder_text(Some("Separate tags with commas"));

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let remove_btn = gtk::Button::with_label("Remove");
        remove_btn.style_context().add_class("shoclaw-secondary-btn");
        let cancel_btn = gtk::Button::with_label("Cancel");
        cancel_btn.style_context().add_class("shoclaw-secondary-btn");
        let save_btn = gtk::Button::with_label("Save");
        save_btn.style_context().add_class("shoclaw-primary-btn");
        actions.pack_start(&remove_btn, false, false, 0);
        actions.pack_end(&save_btn, false, false, 0);
        actions.pack_end(&cancel_btn, false, false, 0);

        container.pack_start(&heading, false, false, 0);
        container.pack_start(&top_sep, false, false, 2);
        container.pack_start(&name_lbl, false, false, 0);
        container.pack_start(&title_entry, false, false, 0);
        container.pack_start(&loc_lbl, false, false, 0);
        container.pack_start(&loc_header, false, false, 0);
        container.pack_start(&tree_wrap, false, false, 0);
        container.pack_start(&tags_lbl, false, false, 0);
        container.pack_start(&tags_entry, false, false, 0);
        container.pack_start(&actions, false, false, 4);
        container.show_all();
        new_folder_row.set_visible(false);
        popover.add(&container);

        let current_url = Rc::new(RefCell::new(String::new()));

        {
            let t_c = title_entry.clone();
            let f_c = selected_folder.clone();
            let tg_c = tags_entry.clone();
            let u_c = current_url.clone();
            let pop_c = popover.clone();
            let p = proxy.clone();
            save_btn.connect_clicked(move |_| {
                let url = u_c.borrow().clone();
                if !url.is_empty() {
                    let folder = f_c.borrow().clone();
                    let tags: Vec<String> = tg_c
                        .text()
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let _ = p.send_event(AppEvent::SaveBookmark {
                        title: t_c.text().to_string(),
                        url,
                        folder,
                        tags,
                    });
                }
                pop_c.popdown();
            });
        }

        {
            let pop_c = popover.clone();
            cancel_btn.connect_clicked(move |_| {
                pop_c.popdown();
            });
        }

        {
            let u_c = current_url.clone();
            let pop_c = popover.clone();
            let p = proxy.clone();
            remove_btn.connect_clicked(move |_| {
                let url = u_c.borrow().clone();
                if !url.is_empty() {
                    let _ = p.send_event(AppEvent::RemoveBookmark(url));
                }
                pop_c.popdown();
            });
        }

        {
            let p = proxy.clone();
            button.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::ToggleBookmarkCurrent);
            });
        }

        Self {
            button,
            popover,
            heading,
            title_entry,
            selected_folder,
            loc_label,
            tree_wrap,
            folder_list_box,
            tree_expanded,
            exp_chevron,
            new_folder_row,
            new_folder_entry,
            tags_entry,
            remove_btn,
            current_url,
            proxy,
        }
    }

    pub fn update(
        &self,
        title: &str,
        url: &str,
        existing: Option<&crate::storage::BookmarkEntry>,
        all_folders: &[String],
        select_folder_override: Option<&str>,
    ) {
        use crate::storage::BookmarkStore;
        use gtk::prelude::*;
        use std::rc::Rc;

        *self.current_url.borrow_mut() = url.to_string();
        let active_folder = if let Some(ov) = select_folder_override {
            ov.to_string()
        } else if let Some(bm) = existing {
            bm.folder.clone()
        } else {
            "Bookmarks Toolbar".to_string()
        };

        if let Some(bm) = existing {
            self.heading.set_text("Edit bookmark");
            self.title_entry.set_text(&bm.title);
            self.tags_entry.set_text(&bm.tags.join(", "));
            self.remove_btn.set_visible(true);
            self.button.set_image(Some(&icons::svg_image_colored(
                icons::ICON_STAR_FILLED,
                14,
                "#fb923c",
            )));
        } else {
            self.heading.set_text("Add bookmark");
            self.title_entry.set_text(title);
            self.tags_entry.set_text("");
            self.remove_btn.set_visible(false);
            self.button.set_image(Some(&icons::svg_image_colored(
                icons::ICON_STAR,
                14,
                "#fb923c",
            )));
        }

        *self.selected_folder.borrow_mut() = active_folder.clone();
        self.loc_label
            .set_text(BookmarkStore::folder_display_name(&active_folder));

        self.folder_list_box
            .foreach(|c| self.folder_list_box.remove(c));

        let mut folder_buttons: Vec<(String, gtk::Button)> = Vec::new();
        for folder in all_folders {
            let depth = folder.matches('/').count() as i32;
            let disp = BookmarkStore::folder_display_name(folder);
            let b = gtk::Button::new();
            b.style_context().add_class("shoclaw-folder-opt");
            b.set_relief(gtk::ReliefStyle::None);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            row.set_margin_start(depth * 14);
            let icon_svg = match folder.as_str() {
                "Bookmarks Toolbar" => icons::ICON_STAR,
                "Bookmarks Menu" => icons::ICON_MENU,
                _ => icons::ICON_FOLDER,
            };
            let ic = icons::svg_image_colored(icon_svg, 13, "#fb923c");
            let lbl = gtk::Label::new(Some(disp));
            lbl.set_xalign(0.0);
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            row.pack_start(&ic, false, false, 0);
            row.pack_start(&lbl, true, true, 0);
            b.add(&row);
            if *folder == active_folder {
                b.style_context().add_class("shoclaw-folder-opt-active");
            }
            self.folder_list_box.pack_start(&b, false, false, 0);
            folder_buttons.push((folder.clone(), b));
        }

        let shared_btns = Rc::new(folder_buttons);
        for (folder, btn) in shared_btns.iter() {
            let sel = self.selected_folder.clone();
            let loc_lbl = self.loc_label.clone();
            let siblings = shared_btns.clone();
            let chosen = folder.clone();
            btn.connect_clicked(move |_| {
                *sel.borrow_mut() = chosen.clone();
                loc_lbl.set_text(BookmarkStore::folder_display_name(&chosen));
                for (n, sb) in siblings.iter() {
                    if *n == chosen {
                        sb.style_context().add_class("shoclaw-folder-opt-active");
                    } else {
                        sb.style_context().remove_class("shoclaw-folder-opt-active");
                    }
                }
            });
        }

        self.folder_list_box.show_all();
        self.new_folder_row.set_visible(false);
        let _ = (
            &self.tree_wrap,
            &self.tree_expanded,
            &self.exp_chevron,
            &self.new_folder_entry,
            &self.proxy,
        );
    }

    pub fn open_popover(&self) {
        use gtk::prelude::*;
        self.popover.popup();
        self.title_entry.grab_focus();
        self.title_entry.select_region(0, -1);
    }
}

#[cfg(target_os = "linux")]
fn open_folder_name_dialog<F>(
    anchor: &gtk::Widget,
    heading_text: &str,
    init_name: &str,
    submit_label: &str,
    on_submit: F,
) where
    F: Fn(String) + 'static,
{
    use gtk::prelude::*;
    use std::rc::Rc;

    let pop = gtk::Popover::new(Some(anchor));
    pop.style_context().add_class("shoclaw-popover");
    pop.set_position(gtk::PositionType::Bottom);

    let bx = gtk::Box::new(gtk::Orientation::Vertical, 8);
    bx.set_border_width(14);
    bx.set_size_request(260, -1);

    let heading = gtk::Label::new(Some(heading_text));
    heading.style_context().add_class("shoclaw-settings-section");
    heading.set_xalign(0.0);

    let entry = gtk::Entry::new();
    entry.style_context().add_class("shoclaw-input");
    entry.set_placeholder_text(Some("Folder name"));
    entry.set_text(init_name);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let cancel_btn = gtk::Button::with_label("Cancel");
    cancel_btn.style_context().add_class("shoclaw-secondary-btn");
    let ok_btn = gtk::Button::with_label(submit_label);
    ok_btn.style_context().add_class("shoclaw-primary-btn");
    actions.pack_end(&ok_btn, false, false, 0);
    actions.pack_end(&cancel_btn, false, false, 0);

    bx.pack_start(&heading, false, false, 0);
    bx.pack_start(&entry, false, false, 0);
    bx.pack_start(&actions, false, false, 2);
    bx.show_all();
    pop.add(&bx);

    let pop_c = pop.clone();
    cancel_btn.connect_clicked(move |_| pop_c.popdown());

    let cb = Rc::new(on_submit);
    let pop_ok = pop.clone();
    let e_ok = entry.clone();
    let cb1 = cb.clone();
    ok_btn.connect_clicked(move |_| {
        let txt = e_ok.text().trim().to_string();
        if !txt.is_empty() {
            cb1(txt);
        }
        pop_ok.popdown();
    });
    let pop_ent = pop.clone();
    let cb2 = cb;
    entry.connect_activate(move |e| {
        let txt = e.text().trim().to_string();
        if !txt.is_empty() {
            cb2(txt);
        }
        pop_ent.popdown();
    });

    pop.popup();
    entry.grab_focus();
    entry.select_region(0, -1);
}

/// Full-width Firefox-style Bookmarks Toolbar strip with custom folders, folder dropdowns, and right-click context menus.
#[cfg(target_os = "linux")]
pub struct BookmarksToolbarBar {
    pub root: gtk::Box,
    event_box: gtk::EventBox,
    items_box: gtk::Box,
    current_mode: std::rc::Rc<std::cell::RefCell<String>>,
    current_show_other: std::rc::Rc<std::cell::Cell<bool>>,
    all_folders_cache: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    proxy: tao::event_loop::EventLoopProxy<AppEvent>,
}

#[cfg(target_os = "linux")]
impl BookmarksToolbarBar {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;

        let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        root.style_context().add_class("shoclaw-bookmarks-bar");
        root.set_hexpand(true);
        root.set_no_show_all(true);
        root.set_visible(false);

        let event_box = gtk::EventBox::new();
        event_box.set_visible_window(true);
        event_box.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK);
        event_box.set_hexpand(true);

        let items_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        items_box.set_hexpand(true);
        event_box.add(&items_box);
        event_box.show_all();
        root.pack_start(&event_box, true, true, 0);

        let current_mode = Rc::new(RefCell::new("newtab".to_string()));
        let current_show_other = Rc::new(Cell::new(true));
        let all_folders_cache = Rc::new(RefCell::new(vec![
            "Bookmarks Toolbar".to_string(),
            "Bookmarks Menu".to_string(),
            "Other Bookmarks".to_string(),
        ]));

        {
            let eb_c = event_box.clone();
            let cm = current_mode.clone();
            let cso = current_show_other.clone();
            let af = all_folders_cache.clone();
            let p_c = proxy.clone();
            event_box.connect_button_press_event(move |_, ev| {
                if ev.button() == 3 {
                    let (ex, ey) = ev.position();
                    Self::show_toolbar_context_menu(
                        eb_c.upcast_ref(),
                        ex as i32,
                        ey as i32,
                        &cm.borrow(),
                        cso.get(),
                        &af.borrow(),
                        p_c.clone(),
                    );
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });
        }

        Self {
            root,
            event_box,
            items_box,
            current_mode,
            current_show_other,
            all_folders_cache,
            proxy,
        }
    }

    fn show_toolbar_context_menu(
        anchor: &gtk::Widget,
        x: i32,
        y: i32,
        bar_mode: &str,
        show_other: bool,
        all_folders: &[String],
        proxy: tao::event_loop::EventLoopProxy<AppEvent>,
    ) {
        use gtk::prelude::*;

        let pop = gtk::Popover::new(Some(anchor));
        pop.style_context().add_class("shoclaw-popover");
        pop.set_position(gtk::PositionType::Bottom);
        pop.set_pointing_to(&gtk::gdk::Rectangle::new(x, y, 1, 1));

        let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
        menu.set_border_width(6);
        menu.set_size_request(215, -1);

        let add_btn = |menu: &gtk::Box, label: &str| {
            let b = gtk::Button::with_label(label);
            b.style_context().add_class("shoclaw-menu-item");
            b.set_relief(gtk::ReliefStyle::None);
            if let Some(l) = b.child().and_then(|c| c.downcast::<gtk::Label>().ok()) {
                l.set_xalign(0.0);
            }
            menu.pack_start(&b, false, false, 0);
            b
        };
        let add_sep = |menu: &gtk::Box| {
            let s = gtk::Separator::new(gtk::Orientation::Horizontal);
            s.style_context().add_class("shoclaw-divider");
            menu.pack_start(&s, false, false, 3);
        };

        let open_all = add_btn(&menu, "Open All Bookmarks");
        add_sep(&menu);
        let add_bm = add_btn(&menu, "Add Bookmark...");
        let add_folder = add_btn(&menu, "Add Folder...");
        let add_sep_btn = add_btn(&menu, "Add Separator");
        add_sep(&menu);

        let mode_hdr = gtk::Label::new(Some("Bookmarks Toolbar"));
        mode_hdr.style_context().add_class("shoclaw-muted");
        mode_hdr.set_xalign(0.0);
        mode_hdr.set_margin_start(10);
        menu.pack_start(&mode_hdr, false, false, 2);

        let always_lbl = if bar_mode == "always" {
            "  ✓ Always Show"
        } else {
            "     Always Show"
        };
        let newtab_lbl = if bar_mode == "newtab" {
            "  ✓ Only Show on New Tab"
        } else {
            "     Only Show on New Tab"
        };
        let never_lbl = if bar_mode == "never" {
            "  ✓ Never Show"
        } else {
            "     Never Show"
        };
        let m_always = add_btn(&menu, always_lbl);
        let m_newtab = add_btn(&menu, newtab_lbl);
        let m_never = add_btn(&menu, never_lbl);

        add_sep(&menu);
        let other_lbl = if show_other {
            "✓ Show Other Bookmarks"
        } else {
            "   Show Other Bookmarks"
        };
        let toggle_other = add_btn(&menu, other_lbl);
        let manage_btn = add_btn(&menu, "Manage Bookmarks");

        {
            let p = proxy.clone();
            let pc = pop.clone();
            open_all.connect_clicked(move |_| {
                pc.popdown();
                let _ = p.send_event(AppEvent::OpenBookmarkFolderInTabs(
                    "Bookmarks Toolbar".to_string(),
                ));
            });
        }
        {
            let a = anchor.clone();
            let folders_c = all_folders.to_vec();
            let p = proxy.clone();
            let pc = pop.clone();
            add_bm.connect_clicked(move |_| {
                pc.popdown();
                BookmarksDrawer::open_inline_bookmark_dialog(
                    &a,
                    "Add Bookmark",
                    "",
                    "",
                    "Bookmarks Toolbar",
                    "",
                    true,
                    &folders_c,
                    p.clone(),
                );
            });
        }
        {
            let a = anchor.clone();
            let p = proxy.clone();
            let pc = pop.clone();
            add_folder.connect_clicked(move |_| {
                pc.popdown();
                let p_in = p.clone();
                open_folder_name_dialog(&a, "New Folder", "", "Add", move |name| {
                    let _ = p_in.send_event(AppEvent::CreateBookmarkFolder {
                        parent: "Bookmarks Toolbar".to_string(),
                        name,
                    });
                });
            });
        }
        {
            let p = proxy.clone();
            let pc = pop.clone();
            add_sep_btn.connect_clicked(move |_| {
                pc.popdown();
                let _ = p.send_event(AppEvent::AddBookmarkSeparator(
                    "Bookmarks Toolbar".to_string(),
                ));
            });
        }
        for (btn, mode) in [
            (&m_always, "always"),
            (&m_newtab, "newtab"),
            (&m_never, "never"),
        ] {
            let p = proxy.clone();
            let pc = pop.clone();
            let m = mode.to_string();
            btn.connect_clicked(move |_| {
                pc.popdown();
                let _ = p.send_event(AppEvent::SetBookmarksBarMode(m.clone()));
            });
        }
        {
            let p = proxy.clone();
            let pc = pop.clone();
            toggle_other.connect_clicked(move |_| {
                pc.popdown();
                let _ = p.send_event(AppEvent::SetShowOtherBookmarks(!show_other));
            });
        }
        {
            let p = proxy;
            let pc = pop.clone();
            manage_btn.connect_clicked(move |_| {
                pc.popdown();
                let _ = p.send_event(AppEvent::OpenBookmarks);
            });
        }

        menu.show_all();
        pop.add(&menu);
        pop.popup();
    }

    fn populate_folder_menu(
        menu: &gtk::Box,
        folder_path: &str,
        store: &crate::storage::BookmarkStore,
        all_folders: &[String],
        owner_pop: &gtk::Popover,
        proxy: &tao::event_loop::EventLoopProxy<AppEvent>,
        depth: usize,
    ) -> usize {
        use crate::storage::BookmarkStore;
        use crate::ui::favicon;
        use gtk::prelude::*;

        let mut item_count = 0usize;

        for sub in store.child_folders(folder_path) {
            let disp = BookmarkStore::folder_display_name(&sub);
            let exp = gtk::Expander::new(Some(disp));
            let sub_list = gtk::Box::new(gtk::Orientation::Vertical, 2);
            sub_list.set_margin_start(10);
            if depth < 4 {
                Self::populate_folder_menu(
                    &sub_list,
                    &sub,
                    store,
                    all_folders,
                    owner_pop,
                    proxy,
                    depth + 1,
                );
            }
            exp.add(&sub_list);
            menu.pack_start(&exp, false, false, 1);
            item_count += 1;
        }

        for entry in store.entries.iter().filter(|e| e.folder == folder_path) {
            if entry.is_separator() {
                let s = gtk::Separator::new(gtk::Orientation::Horizontal);
                s.style_context().add_class("shoclaw-divider");
                menu.pack_start(&s, false, false, 3);
                continue;
            }
            let b = gtk::Button::new();
            b.style_context().add_class("shoclaw-menu-item");
            b.set_relief(gtk::ReliefStyle::None);
            b.set_tooltip_text(Some(&entry.url));
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let fav = favicon::favicon_image(&entry.url, 14);
            let lbl = gtk::Label::new(Some(&entry.title));
            lbl.set_xalign(0.0);
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            lbl.set_max_width_chars(28);
            row.pack_start(&fav, false, false, 0);
            row.pack_start(&lbl, true, true, 0);
            b.add(&row);

            let url_l = entry.url.clone();
            let p_l = proxy.clone();
            let pop_l = owner_pop.clone();
            b.connect_clicked(move |_| {
                pop_l.popdown();
                let _ = p_l.send_event(AppEvent::Navigate(url_l.clone()));
            });

            let url_m = entry.url.clone();
            let p_m = proxy.clone();
            let pop_m = owner_pop.clone();
            b.connect_button_press_event(move |_, ev| {
                if ev.button() == 2 {
                    pop_m.popdown();
                    let _ = p_m.send_event(AppEvent::OpenUrlInNewTab(url_m.clone()));
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });

            BookmarksDrawer::attach_bookmark_context_menu(
                &b,
                entry,
                all_folders,
                proxy.clone(),
            );
            menu.pack_start(&b, false, false, 0);
            item_count += 1;
        }

        item_count
    }

    fn build_folder_button(
        folder_path: &str,
        display_name: &str,
        store: &crate::storage::BookmarkStore,
        all_folders: &[String],
        proxy: &tao::event_loop::EventLoopProxy<AppEvent>,
    ) -> gtk::Button {
        use crate::storage::ROOT_BOOKMARK_FOLDERS;
        use gtk::prelude::*;

        let btn = gtk::Button::new();
        btn.style_context().add_class("shoclaw-bm-bar-item");
        btn.set_relief(gtk::ReliefStyle::None);
        let inner = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let ic = icons::svg_image_colored(icons::ICON_FOLDER, 13, "#fb923c");
        let lbl = gtk::Label::new(Some(display_name));
        lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
        lbl.set_max_width_chars(22);
        inner.pack_start(&ic, false, false, 0);
        inner.pack_start(&lbl, false, false, 0);
        btn.add(&inner);

        // Left-click dropdown popover showing bookmarks & subfolders + "Open All in Tabs"
        let pop = gtk::Popover::new(Some(&btn));
        pop.style_context().add_class("shoclaw-popover");
        pop.set_position(gtk::PositionType::Bottom);

        let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
        menu.set_border_width(8);
        menu.set_size_request(240, -1);

        let count = Self::populate_folder_menu(
            &menu,
            folder_path,
            store,
            all_folders,
            &pop,
            proxy,
            0,
        );
        if count == 0 {
            let empty = gtk::Label::new(Some("Empty folder"));
            empty.style_context().add_class("shoclaw-muted");
            empty.set_xalign(0.0);
            empty.set_margin_start(8);
            empty.set_margin_top(4);
            empty.set_margin_bottom(4);
            menu.pack_start(&empty, false, false, 0);
        }

        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep.style_context().add_class("shoclaw-divider");
        menu.pack_start(&sep, false, false, 4);

        let open_all_btn = gtk::Button::with_label("Open All in Tabs");
        open_all_btn.style_context().add_class("shoclaw-menu-item");
        open_all_btn.set_relief(gtk::ReliefStyle::None);
        if let Some(l) = open_all_btn
            .child()
            .and_then(|c| c.downcast::<gtk::Label>().ok())
        {
            l.set_xalign(0.0);
        }
        {
            let fp = folder_path.to_string();
            let p = proxy.clone();
            let pc = pop.clone();
            open_all_btn.connect_clicked(move |_| {
                pc.popdown();
                let _ = p.send_event(AppEvent::OpenBookmarkFolderInTabs(fp.clone()));
            });
        }
        menu.pack_start(&open_all_btn, false, false, 0);
        menu.show_all();
        pop.add(&menu);

        let pop_open = pop.clone();
        btn.connect_clicked(move |_| {
            pop_open.popup();
        });

        // Right-click context menu on folder button
        let ctx_pop = gtk::Popover::new(Some(&btn));
        ctx_pop.style_context().add_class("shoclaw-popover");
        ctx_pop.set_position(gtk::PositionType::Bottom);
        let ctx_menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
        ctx_menu.set_border_width(6);
        ctx_menu.set_size_request(195, -1);

        let add_ctx = |m: &gtk::Box, label: &str| {
            let b = gtk::Button::with_label(label);
            b.style_context().add_class("shoclaw-menu-item");
            b.set_relief(gtk::ReliefStyle::None);
            if let Some(l) = b.child().and_then(|c| c.downcast::<gtk::Label>().ok()) {
                l.set_xalign(0.0);
            }
            m.pack_start(&b, false, false, 0);
            b
        };

        let ctx_open_all = add_ctx(&ctx_menu, "Open All in Tabs");
        let s1 = gtk::Separator::new(gtk::Orientation::Horizontal);
        s1.style_context().add_class("shoclaw-divider");
        ctx_menu.pack_start(&s1, false, false, 3);
        let ctx_add_bm = add_ctx(&ctx_menu, "Add Bookmark...");
        let ctx_add_sub = add_ctx(&ctx_menu, "Add Folder...");
        let ctx_add_sep = add_ctx(&ctx_menu, "Add Separator");

        {
            let fp = folder_path.to_string();
            let p = proxy.clone();
            let pc = ctx_pop.clone();
            ctx_open_all.connect_clicked(move |_| {
                pc.popdown();
                let _ = p.send_event(AppEvent::OpenBookmarkFolderInTabs(fp.clone()));
            });
        }
        {
            let anchor = btn.clone();
            let fp = folder_path.to_string();
            let folders_c = all_folders.to_vec();
            let p = proxy.clone();
            let pc = ctx_pop.clone();
            ctx_add_bm.connect_clicked(move |_| {
                pc.popdown();
                BookmarksDrawer::open_inline_bookmark_dialog(
                    anchor.upcast_ref(),
                    "Add Bookmark",
                    "",
                    "",
                    &fp,
                    "",
                    true,
                    &folders_c,
                    p.clone(),
                );
            });
        }
        {
            let anchor = btn.clone();
            let fp = folder_path.to_string();
            let p = proxy.clone();
            let pc = ctx_pop.clone();
            ctx_add_sub.connect_clicked(move |_| {
                pc.popdown();
                let fp_in = fp.clone();
                let p_in = p.clone();
                open_folder_name_dialog(anchor.upcast_ref(), "New Folder", "", "Add", move |name| {
                    let _ = p_in.send_event(AppEvent::CreateBookmarkFolder {
                        parent: fp_in.clone(),
                        name,
                    });
                });
            });
        }
        {
            let fp = folder_path.to_string();
            let p = proxy.clone();
            let pc = ctx_pop.clone();
            ctx_add_sep.connect_clicked(move |_| {
                pc.popdown();
                let _ = p.send_event(AppEvent::AddBookmarkSeparator(fp.clone()));
            });
        }

        if !ROOT_BOOKMARK_FOLDERS.contains(&folder_path) {
            let s2 = gtk::Separator::new(gtk::Orientation::Horizontal);
            s2.style_context().add_class("shoclaw-divider");
            ctx_menu.pack_start(&s2, false, false, 3);
            let ctx_rename = add_ctx(&ctx_menu, "Rename Folder...");
            let ctx_delete = add_ctx(&ctx_menu, "Delete Folder");

            let anchor = btn.clone();
            let fp_ren = folder_path.to_string();
            let disp_ren = display_name.to_string();
            let p_ren = proxy.clone();
            let pc_ren = ctx_pop.clone();
            ctx_rename.connect_clicked(move |_| {
                pc_ren.popdown();
                let old_path = fp_ren.clone();
                let p_in = p_ren.clone();
                open_folder_name_dialog(
                    anchor.upcast_ref(),
                    "Rename Folder",
                    &disp_ren,
                    "Save",
                    move |new_name| {
                        let _ = p_in.send_event(AppEvent::RenameBookmarkFolder {
                            old_path: old_path.clone(),
                            new_name,
                        });
                    },
                );
            });

            let fp_del = folder_path.to_string();
            let p_del = proxy.clone();
            let pc_del = ctx_pop.clone();
            ctx_delete.connect_clicked(move |_| {
                pc_del.popdown();
                let _ = p_del.send_event(AppEvent::DeleteBookmarkFolder(fp_del.clone()));
            });
        }

        ctx_menu.show_all();
        ctx_pop.add(&ctx_menu);
        btn.connect_button_press_event(move |_, ev| {
            if ev.button() == 3 {
                ctx_pop.popup();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });

        btn
    }

    pub fn update(
        &self,
        store: &crate::storage::BookmarkStore,
        show_on_page: bool,
        bar_mode: &str,
        show_other_bookmarks: bool,
    ) {
        use crate::storage::BookmarkStore;
        use crate::ui::favicon;
        use gtk::prelude::*;

        *self.current_mode.borrow_mut() = bar_mode.to_string();
        self.current_show_other.set(show_other_bookmarks);
        let all_folders = store.all_folders();
        *self.all_folders_cache.borrow_mut() = all_folders.clone();

        if !show_on_page {
            self.root.set_visible(false);
            return;
        }

        self.items_box.foreach(|c| self.items_box.remove(c));

        let subfolders = store.child_folders("Bookmarks Toolbar");
        let mut count = 0usize;

        for sub in &subfolders {
            let disp = BookmarkStore::folder_display_name(sub);
            let fbtn = Self::build_folder_button(sub, disp, store, &all_folders, &self.proxy);
            self.items_box.pack_start(&fbtn, false, false, 0);
            count += 1;
        }

        for item in store
            .entries
            .iter()
            .filter(|b| b.folder == "Bookmarks Toolbar")
        {
            if item.is_separator() {
                let sep_ev = gtk::EventBox::new();
                let sep = gtk::Separator::new(gtk::Orientation::Vertical);
                sep.style_context().add_class("shoclaw-bm-sep");
                sep_ev.add(&sep);
                let pop = gtk::Popover::new(Some(&sep_ev));
                pop.style_context().add_class("shoclaw-popover");
                let b = gtk::Button::with_label("Remove Separator");
                b.style_context().add_class("shoclaw-menu-item");
                let u = item.url.clone();
                let p = self.proxy.clone();
                let pc = pop.clone();
                b.connect_clicked(move |_| {
                    pc.popdown();
                    let _ = p.send_event(AppEvent::RemoveBookmark(u.clone()));
                });
                b.show();
                pop.add(&b);
                sep_ev.connect_button_press_event(move |_, ev| {
                    if ev.button() == 3 {
                        pop.popup();
                        return gtk::glib::Propagation::Stop;
                    }
                    gtk::glib::Propagation::Proceed
                });
                self.items_box.pack_start(&sep_ev, false, false, 0);
                count += 1;
                continue;
            }

            let btn = gtk::Button::new();
            btn.style_context().add_class("shoclaw-bm-bar-item");
            btn.set_relief(gtk::ReliefStyle::None);
            btn.set_tooltip_text(Some(&item.url));
            let inner = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let fav = favicon::favicon_image(&item.url, 14);
            let lbl = gtk::Label::new(Some(&item.title));
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            lbl.set_max_width_chars(22);
            inner.pack_start(&fav, false, false, 0);
            inner.pack_start(&lbl, false, false, 0);
            btn.add(&inner);

            let url_c = item.url.clone();
            let p_c = self.proxy.clone();
            btn.connect_clicked(move |_| {
                let _ = p_c.send_event(AppEvent::Navigate(url_c.clone()));
            });

            let url_m = item.url.clone();
            let p_m = self.proxy.clone();
            btn.connect_button_press_event(move |_, ev| {
                if ev.button() == 2 {
                    let _ = p_m.send_event(AppEvent::OpenUrlInNewTab(url_m.clone()));
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });

            BookmarksDrawer::attach_bookmark_context_menu(
                &btn,
                item,
                &all_folders,
                self.proxy.clone(),
            );
            self.items_box.pack_start(&btn, false, false, 0);
            count += 1;
        }

        let has_other = show_other_bookmarks
            && (!store.all_urls_in_folder_recursive("Other Bookmarks").is_empty()
                || !store.child_folders("Other Bookmarks").is_empty());

        if count == 0 && !has_other {
            self.root.set_visible(false);
            return;
        }

        if has_other {
            let other_btn = Self::build_folder_button(
                "Other Bookmarks",
                "Other Bookmarks",
                store,
                &all_folders,
                &self.proxy,
            );
            self.items_box.pack_end(&other_btn, false, false, 0);
        }

        self.event_box.show_all();
        self.root.set_visible(true);
    }
}

/// Firefox-style slide-out Bookmarks Sidebar Drawer (gtk::Revealer, SlideRight).
#[cfg(target_os = "linux")]
pub struct BookmarksDrawer {
    pub revealer: gtk::Revealer,
    tree_box: gtk::Box,
    search_entry: gtk::Entry,
    entries_cache: std::rc::Rc<
        std::cell::RefCell<(Vec<crate::storage::BookmarkEntry>, Vec<String>)>,
    >,
    proxy: tao::event_loop::EventLoopProxy<AppEvent>,
}

#[cfg(target_os = "linux")]
impl BookmarksDrawer {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        let revealer = gtk::Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
        revealer.set_transition_duration(240);
        revealer.set_reveal_child(false);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.style_context().add_class("shoclaw-bm-drawer");
        root.set_size_request(260, -1);
        root.set_border_width(12);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = gtk::Label::new(Some("Bookmarks"));
        title.style_context().add_class("shoclaw-settings-section");
        title.set_xalign(0.0);

        let close_btn = gtk::Button::new();
        close_btn.set_image(Some(&icons::svg_image_colored(icons::ICON_CLOSE, 13, "#fb923c")));
        close_btn.style_context().add_class("shoclaw-icon-btn");
        let p_close_drawer = proxy.clone();
        close_btn.connect_clicked(move |_| {
            let _ = p_close_drawer.send_event(AppEvent::OpenBookmarks);
        });

        header.pack_start(&title, true, true, 0);
        header.pack_end(&close_btn, false, false, 0);

        let search_entry = gtk::Entry::new();
        search_entry.style_context().add_class("shoclaw-bm-search");
        search_entry.set_placeholder_text(Some("Search bookmarks"));
        search_entry.connect_key_press_event(|w, ev| {
            if ev.keyval() == gtk::gdk::keys::constants::Escape {
                if let Some(win) = w.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()) {
                    win.set_focus(gtk::Widget::NONE);
                }
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_overlay_scrolling(true);
        scroll.style_context().add_class("shoclaw-clean-scroll");
        scroll.set_vexpand(true);

        let tree_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        scroll.add(&tree_box);

        root.pack_start(&header, false, false, 0);
        root.pack_start(&search_entry, false, false, 0);
        root.pack_start(&scroll, true, true, 0);

        let bg_ev = gtk::EventBox::new();
        bg_ev.set_visible_window(true);
        bg_ev.add(&root);
        let search_unfocus = search_entry.clone();
        bg_ev.connect_button_press_event(move |w, _| {
            if search_unfocus.has_focus() {
                if let Some(win) = w.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()) {
                    win.set_focus(gtk::Widget::NONE);
                }
            }
            gtk::glib::Propagation::Proceed
        });
        bg_ev.show_all();
        revealer.add(&bg_ev);

        let entries_cache: Rc<RefCell<(Vec<crate::storage::BookmarkEntry>, Vec<String>)>> =
            Rc::new(RefCell::new((
                Vec::new(),
                vec![
                    "Bookmarks Toolbar".to_string(),
                    "Bookmarks Menu".to_string(),
                    "Other Bookmarks".to_string(),
                ],
            )));

        {
            let tb_c = tree_box.clone();
            let ec_c = entries_cache.clone();
            let p_c = proxy.clone();
            search_entry.connect_changed(move |entry| {
                let q = entry.text().trim().to_lowercase();
                let guard = ec_c.borrow();
                Self::render_tree(&tb_c, &guard.0, &guard.1, &q, &p_c);
            });
        }

        Self {
            revealer,
            tree_box,
            search_entry,
            entries_cache,
            proxy,
        }
    }

    pub fn set_slide_right(&self, slide_right: bool) {
        if slide_right {
            self.revealer
                .set_transition_type(gtk::RevealerTransitionType::SlideRight);
        } else {
            self.revealer
                .set_transition_type(gtk::RevealerTransitionType::SlideLeft);
        }
    }

    pub fn close(&self) {
        self.revealer.set_reveal_child(false);
    }

    pub fn toggle(&self) -> bool {
        use gtk::prelude::*;
        let open = !self.revealer.reveals_child();
        self.revealer.set_reveal_child(open);
        if open {
            self.search_entry.grab_focus();
        } else if let Some(win) = self
            .revealer
            .toplevel()
            .and_then(|t| t.downcast::<gtk::Window>().ok())
        {
            win.set_focus(gtk::Widget::NONE);
        }
        open
    }

    pub fn update(&self, store: &crate::storage::BookmarkStore) {
        use gtk::prelude::*;
        let folders = store.all_folders();
        *self.entries_cache.borrow_mut() = (store.entries.clone(), folders.clone());
        let q = self.search_entry.text().trim().to_lowercase();
        Self::render_tree(&self.tree_box, &store.entries, &folders, &q, &self.proxy);
    }

    pub fn open_inline_bookmark_dialog(
        anchor: &gtk::Widget,
        heading_text: &str,
        init_title: &str,
        init_url: &str,
        init_folder: &str,
        init_tags: &str,
        editable_url: bool,
        all_folders: &[String],
        proxy: tao::event_loop::EventLoopProxy<AppEvent>,
    ) {
        use crate::storage::BookmarkStore;
        use gtk::prelude::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        let pop = gtk::Popover::new(Some(anchor));
        pop.style_context().add_class("shoclaw-popover");
        pop.set_position(gtk::PositionType::Bottom);

        let box_v = gtk::Box::new(gtk::Orientation::Vertical, 8);
        box_v.set_border_width(14);
        box_v.set_size_request(290, -1);

        let heading = gtk::Label::new(Some(heading_text));
        heading.style_context().add_class("shoclaw-settings-section");
        heading.set_xalign(0.0);

        let name_entry = gtk::Entry::new();
        name_entry.style_context().add_class("shoclaw-input");
        name_entry.set_placeholder_text(Some("Bookmark name"));
        name_entry.set_text(init_title);

        let url_entry = gtk::Entry::new();
        url_entry.style_context().add_class("shoclaw-input");
        url_entry.set_placeholder_text(Some("https://example.com"));
        url_entry.set_text(init_url);
        url_entry.set_sensitive(editable_url);

        let selected_folder = Rc::new(RefCell::new(init_folder.to_string()));
        let folder_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        folder_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        folder_scroll.set_min_content_height(110);
        folder_scroll.set_max_content_height(155);
        folder_scroll.style_context().add_class("shoclaw-folder-tree");

        let folder_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let mut f_btns: Vec<(String, gtk::Button)> = Vec::new();
        for folder in all_folders {
            let depth = folder.matches('/').count() as i32;
            let disp = BookmarkStore::folder_display_name(folder);
            let b = gtk::Button::new();
            b.style_context().add_class("shoclaw-folder-opt");
            b.set_relief(gtk::ReliefStyle::None);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            row.set_margin_start(depth * 14);
            let ic = icons::svg_image_colored(icons::ICON_FOLDER, 12, "#fb923c");
            let l = gtk::Label::new(Some(disp));
            l.set_xalign(0.0);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            row.pack_start(&ic, false, false, 0);
            row.pack_start(&l, true, true, 0);
            b.add(&row);
            if folder == init_folder {
                b.style_context().add_class("shoclaw-folder-opt-active");
            }
            folder_box.pack_start(&b, false, false, 0);
            f_btns.push((folder.clone(), b));
        }
        folder_scroll.add(&folder_box);

        let all_btns = Rc::new(f_btns);
        for (fname, btn) in all_btns.iter() {
            let sel = selected_folder.clone();
            let siblings = all_btns.clone();
            let chosen = fname.clone();
            btn.connect_clicked(move |_| {
                *sel.borrow_mut() = chosen.clone();
                for (n, sb) in siblings.iter() {
                    if *n == chosen {
                        sb.style_context().add_class("shoclaw-folder-opt-active");
                    } else {
                        sb.style_context().remove_class("shoclaw-folder-opt-active");
                    }
                }
            });
        }

        let tags_entry = gtk::Entry::new();
        tags_entry.style_context().add_class("shoclaw-input");
        tags_entry.set_placeholder_text(Some("Tags (comma separated)"));
        tags_entry.set_text(init_tags);

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let cancel_btn = gtk::Button::with_label("Cancel");
        cancel_btn.style_context().add_class("shoclaw-secondary-btn");
        let save_btn = gtk::Button::with_label("Save");
        save_btn.style_context().add_class("shoclaw-primary-btn");
        actions.pack_end(&save_btn, false, false, 0);
        actions.pack_end(&cancel_btn, false, false, 0);

        box_v.pack_start(&heading, false, false, 0);
        box_v.pack_start(&name_entry, false, false, 0);
        if editable_url {
            box_v.pack_start(&url_entry, false, false, 0);
        }
        box_v.pack_start(&folder_scroll, false, false, 0);
        box_v.pack_start(&tags_entry, false, false, 0);
        box_v.pack_start(&actions, false, false, 2);
        box_v.show_all();
        pop.add(&box_v);

        let pop_cancel = pop.clone();
        cancel_btn.connect_clicked(move |_| pop_cancel.popdown());

        let pop_save = pop.clone();
        save_btn.connect_clicked(move |_| {
            let raw_url = url_entry.text().trim().to_string();
            let final_url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
                raw_url
            } else if !raw_url.is_empty() {
                format!("https://{}", raw_url)
            } else {
                String::new()
            };
            if !final_url.is_empty() {
                let tags: Vec<String> = tags_entry
                    .text()
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                let _ = proxy.send_event(AppEvent::SaveBookmark {
                    title: name_entry.text().to_string(),
                    url: final_url,
                    folder: selected_folder.borrow().clone(),
                    tags,
                });
            }
            pop_save.popdown();
        });

        pop.popup();
    }

    pub fn attach_bookmark_context_menu(
        btn: &gtk::Button,
        item: &crate::storage::BookmarkEntry,
        all_folders: &[String],
        proxy: tao::event_loop::EventLoopProxy<AppEvent>,
    ) {
        use gtk::prelude::*;

        let pop = gtk::Popover::new(Some(btn));
        pop.style_context().add_class("shoclaw-popover");
        pop.set_position(gtk::PositionType::Bottom);

        let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
        menu.set_border_width(6);
        menu.set_size_request(190, -1);

        let add_menu_btn = |menu: &gtk::Box, label: &str| {
            let b = gtk::Button::with_label(label);
            b.style_context().add_class("shoclaw-menu-item");
            if let Some(l) = b.child().and_then(|c| c.downcast::<gtk::Label>().ok()) {
                l.set_xalign(0.0);
            }
            menu.pack_start(&b, false, false, 0);
            b
        };
        let add_sep = |menu: &gtk::Box| {
            let s = gtk::Separator::new(gtk::Orientation::Horizontal);
            s.style_context().add_class("shoclaw-divider");
            menu.pack_start(&s, false, false, 3);
        };

        let open_new = add_menu_btn(&menu, "Open in New Tab");
        let copy_url = add_menu_btn(&menu, "Copy URL");
        add_sep(&menu);
        let edit_bm = add_menu_btn(&menu, "Edit Bookmark...");
        let del_bm = add_menu_btn(&menu, "Delete Bookmark");
        add_sep(&menu);
        let add_bm = add_menu_btn(&menu, "Add Bookmark...");

        {
            let u = item.url.clone();
            let p = proxy.clone();
            let pop_c = pop.clone();
            open_new.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::OpenUrlInNewTab(u.clone()));
                pop_c.popdown();
            });
        }
        {
            let u = item.url.clone();
            let pop_c = pop.clone();
            copy_url.connect_clicked(move |_| {
                let clip = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
                clip.set_text(&u);
                pop_c.popdown();
            });
        }
        {
            let anchor = btn.clone();
            let t = item.title.clone();
            let u = item.url.clone();
            let f = item.folder.clone();
            let tg = item.tags.join(", ");
            let folders_c = all_folders.to_vec();
            let p = proxy.clone();
            let pop_c = pop.clone();
            edit_bm.connect_clicked(move |_| {
                pop_c.popdown();
                Self::open_inline_bookmark_dialog(
                    anchor.upcast_ref(),
                    "Edit Bookmark",
                    &t,
                    &u,
                    &f,
                    &tg,
                    false,
                    &folders_c,
                    p.clone(),
                );
            });
        }
        {
            let u = item.url.clone();
            let p = proxy.clone();
            let pop_c = pop.clone();
            del_bm.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::RemoveBookmark(u.clone()));
                pop_c.popdown();
            });
        }
        {
            let anchor = btn.clone();
            let f = item.folder.clone();
            let folders_c = all_folders.to_vec();
            let p = proxy;
            let pop_c = pop.clone();
            add_bm.connect_clicked(move |_| {
                pop_c.popdown();
                Self::open_inline_bookmark_dialog(
                    anchor.upcast_ref(),
                    "Add Bookmark",
                    "",
                    "",
                    &f,
                    "",
                    true,
                    &folders_c,
                    p.clone(),
                );
            });
        }

        menu.show_all();
        pop.add(&menu);

        btn.connect_button_press_event(move |_, ev| {
            if ev.button() == 3 {
                pop.popup();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }

    fn render_folder_node(
        parent_box: &gtk::Box,
        folder: &str,
        entries: &[crate::storage::BookmarkEntry],
        all_folders: &[String],
        query: &str,
        proxy: &tao::event_loop::EventLoopProxy<AppEvent>,
        depth: usize,
    ) {
        use crate::storage::BookmarkStore;
        use crate::ui::favicon;
        use gtk::prelude::*;

        let disp = BookmarkStore::folder_display_name(folder);
        let exp = gtk::Expander::new(Some(disp));

        let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
        list.set_margin_start(12);
        list.set_margin_top(4);

        let prefix = format!("{}/", folder);
        let direct_children: Vec<String> = all_folders
            .iter()
            .filter(|f| {
                f.strip_prefix(&prefix)
                    .map(|r| !r.is_empty() && !r.contains('/'))
                    .unwrap_or(false)
            })
            .cloned()
            .collect();

        let items: Vec<&crate::storage::BookmarkEntry> = entries
            .iter()
            .filter(|b| !b.is_separator() && b.folder == folder)
            .filter(|b| {
                query.is_empty()
                    || b.title.to_lowercase().contains(query)
                    || b.url.to_lowercase().contains(query)
                    || b.tags.iter().any(|t| t.to_lowercase().contains(query))
            })
            .collect();

        exp.set_expanded(
            !items.is_empty() || !direct_children.is_empty() || folder == "Bookmarks Toolbar",
        );

        if depth < 4 {
            for child_folder in &direct_children {
                Self::render_folder_node(
                    &list,
                    child_folder,
                    entries,
                    all_folders,
                    query,
                    proxy,
                    depth + 1,
                );
            }
        }

        if items.is_empty() && direct_children.is_empty() {
            let empty = gtk::Label::new(Some("Empty"));
            empty.style_context().add_class("shoclaw-muted");
            empty.set_xalign(0.0);
            list.pack_start(&empty, false, false, 2);
        } else {
            for item in items {
                let btn = gtk::Button::new();
                btn.set_relief(gtk::ReliefStyle::None);
                btn.style_context().add_class("shoclaw-bm-item");
                btn.set_tooltip_text(Some(&item.url));
                let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let fav = favicon::favicon_image(&item.url, 14);
                let lbl = gtk::Label::new(Some(&item.title));
                lbl.set_xalign(0.0);
                lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                lbl.set_max_width_chars(24);
                inner.pack_start(&fav, false, false, 0);
                inner.pack_start(&lbl, true, true, 0);
                btn.add(&inner);

                let url_open = item.url.clone();
                let p_open = proxy.clone();
                btn.connect_clicked(move |_| {
                    let _ = p_open.send_event(AppEvent::Navigate(url_open.clone()));
                });

                Self::attach_bookmark_context_menu(&btn, item, all_folders, proxy.clone());
                list.pack_start(&btn, false, false, 0);
            }
        }

        exp.add(&list);
        parent_box.pack_start(&exp, false, false, 2);
    }

    fn render_tree(
        tree_box: &gtk::Box,
        entries: &[crate::storage::BookmarkEntry],
        all_folders: &[String],
        query: &str,
        proxy: &tao::event_loop::EventLoopProxy<AppEvent>,
    ) {
        use crate::storage::ROOT_BOOKMARK_FOLDERS;
        use gtk::prelude::*;

        tree_box.foreach(|c| tree_box.remove(c));

        for folder in ROOT_BOOKMARK_FOLDERS {
            Self::render_folder_node(tree_box, folder, entries, all_folders, query, proxy, 0);
        }

        tree_box.show_all();
    }
}

/// Firefox-style slide-out History Sidebar Drawer (Ctrl+H / sidebar History icon).
#[cfg(target_os = "linux")]
pub struct HistoryDrawer {
    pub revealer: gtk::Revealer,
    tree_box: gtk::Box,
    search_entry: gtk::Entry,
    entries_cache: std::rc::Rc<std::cell::RefCell<Vec<crate::storage::HistoryEntry>>>,
    proxy: tao::event_loop::EventLoopProxy<AppEvent>,
}

#[cfg(target_os = "linux")]
impl HistoryDrawer {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        let revealer = gtk::Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
        revealer.set_transition_duration(240);
        revealer.set_reveal_child(false);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.style_context().add_class("shoclaw-bm-drawer");
        root.set_size_request(260, -1);
        root.set_border_width(12);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = gtk::Label::new(Some("History"));
        title.style_context().add_class("shoclaw-settings-section");
        title.set_xalign(0.0);

        let close_btn = gtk::Button::new();
        close_btn.set_image(Some(&icons::svg_image_colored(
            icons::ICON_CLOSE,
            13,
            "#fb923c",
        )));
        close_btn.style_context().add_class("shoclaw-icon-btn");
        let p_close = proxy.clone();
        close_btn.connect_clicked(move |_| {
            let _ = p_close.send_event(AppEvent::OpenHistory);
        });

        header.pack_start(&title, true, true, 0);
        header.pack_end(&close_btn, false, false, 0);

        let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let search_entry = gtk::Entry::new();
        search_entry.style_context().add_class("shoclaw-bm-search");
        search_entry.set_placeholder_text(Some("Search history"));
        search_entry.connect_key_press_event(|w, ev| {
            if ev.keyval() == gtk::gdk::keys::constants::Escape {
                if let Some(win) = w.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()) {
                    win.set_focus(gtk::Widget::NONE);
                }
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });

        let more_btn = gtk::Button::with_label("···");
        more_btn.style_context().add_class("shoclaw-icon-btn");
        more_btn.set_tooltip_text(Some("History options"));

        let more_pop = gtk::Popover::new(Some(&more_btn));
        more_pop.style_context().add_class("shoclaw-popover");
        more_pop.set_position(gtk::PositionType::Bottom);
        let more_menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
        more_menu.set_border_width(6);

        let full_btn = gtk::Button::with_label("Open Full History (Ctrl+Shift+H)");
        full_btn.style_context().add_class("shoclaw-menu-item");
        let clear_btn = gtk::Button::with_label("Clear History");
        clear_btn.style_context().add_class("shoclaw-menu-item");
        more_menu.pack_start(&full_btn, false, false, 0);
        more_menu.pack_start(&clear_btn, false, false, 0);
        more_menu.show_all();
        more_pop.add(&more_menu);

        {
            let p = proxy.clone();
            let pop = more_pop.clone();
            full_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::OpenHistoryPage);
                pop.popdown();
            });
        }
        {
            let p = proxy.clone();
            let pop = more_pop.clone();
            clear_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::ClearHistory);
                pop.popdown();
            });
        }
        {
            let pop = more_pop.clone();
            more_btn.connect_clicked(move |_| pop.popup());
        }

        search_row.pack_start(&search_entry, true, true, 0);
        search_row.pack_end(&more_btn, false, false, 0);

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_overlay_scrolling(true);
        scroll.style_context().add_class("shoclaw-clean-scroll");
        scroll.set_vexpand(true);

        let tree_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        scroll.add(&tree_box);

        root.pack_start(&header, false, false, 0);
        root.pack_start(&search_row, false, false, 0);
        root.pack_start(&scroll, true, true, 0);

        let bg_ev = gtk::EventBox::new();
        bg_ev.set_visible_window(true);
        bg_ev.add(&root);
        let search_unfocus = search_entry.clone();
        bg_ev.connect_button_press_event(move |w, _| {
            if search_unfocus.has_focus() {
                if let Some(win) = w.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()) {
                    win.set_focus(gtk::Widget::NONE);
                }
            }
            gtk::glib::Propagation::Proceed
        });
        bg_ev.show_all();
        revealer.add(&bg_ev);

        let entries_cache: Rc<RefCell<Vec<crate::storage::HistoryEntry>>> =
            Rc::new(RefCell::new(Vec::new()));

        {
            let tb_c = tree_box.clone();
            let ec_c = entries_cache.clone();
            let p_c = proxy.clone();
            search_entry.connect_changed(move |entry| {
                let q = entry.text().trim().to_lowercase();
                Self::render_tree(&tb_c, &ec_c.borrow(), &q, &p_c);
            });
        }

        Self {
            revealer,
            tree_box,
            search_entry,
            entries_cache,
            proxy,
        }
    }

    pub fn set_slide_right(&self, slide_right: bool) {
        if slide_right {
            self.revealer
                .set_transition_type(gtk::RevealerTransitionType::SlideRight);
        } else {
            self.revealer
                .set_transition_type(gtk::RevealerTransitionType::SlideLeft);
        }
    }

    pub fn close(&self) {
        use gtk::prelude::*;
        self.revealer.set_reveal_child(false);
    }

    pub fn toggle(&self) -> bool {
        use gtk::prelude::*;
        let open = !self.revealer.reveals_child();
        self.revealer.set_reveal_child(open);
        if open {
            self.search_entry.grab_focus();
        } else if let Some(win) = self
            .revealer
            .toplevel()
            .and_then(|t| t.downcast::<gtk::Window>().ok())
        {
            win.set_focus(gtk::Widget::NONE);
        }
        open
    }

    pub fn update(&self, entries: &[crate::storage::HistoryEntry]) {
        use gtk::prelude::*;
        *self.entries_cache.borrow_mut() = entries.to_vec();
        let q = self.search_entry.text().trim().to_lowercase();
        Self::render_tree(&self.tree_box, entries, &q, &self.proxy);
    }

    fn render_tree(
        tree_box: &gtk::Box,
        entries: &[crate::storage::HistoryEntry],
        query: &str,
        proxy: &tao::event_loop::EventLoopProxy<AppEvent>,
    ) {
        use crate::ui::favicon;
        use gtk::prelude::*;

        tree_box.foreach(|c| tree_box.remove(c));

        let filtered: Vec<&crate::storage::HistoryEntry> = entries
            .iter()
            .filter(|e| {
                query.is_empty()
                    || e.title.to_lowercase().contains(query)
                    || e.url.to_lowercase().contains(query)
            })
            .take(120)
            .collect();

        if filtered.is_empty() {
            let empty = gtk::Label::new(Some("No browsing history yet."));
            empty.style_context().add_class("shoclaw-muted");
            empty.set_xalign(0.0);
            tree_box.pack_start(&empty, false, false, 6);
            tree_box.show_all();
            return;
        }

        // Preserve insertion order of date groups
        let mut groups: Vec<(String, Vec<&crate::storage::HistoryEntry>)> = Vec::new();
        for item in filtered {
            let key = if item.visited_date.is_empty() {
                "Today".to_string()
            } else {
                item.visited_date.clone()
            };
            if let Some(g) = groups.iter_mut().find(|(k, _)| k == &key) {
                g.1.push(item);
            } else {
                groups.push((key, vec![item]));
            }
        }

        for (idx, (date_label, items)) in groups.into_iter().enumerate() {
            let exp = gtk::Expander::new(Some(&date_label));
            exp.set_expanded(idx == 0 || !query.is_empty());

            let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
            list.set_margin_start(12);
            list.set_margin_top(4);

            for item in items {
                let btn = gtk::Button::new();
                btn.set_relief(gtk::ReliefStyle::None);
                btn.style_context().add_class("shoclaw-bm-item");
                btn.set_tooltip_text(Some(&item.url));
                let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let fav = favicon::favicon_image(&item.url, 14);
                let lbl = gtk::Label::new(Some(&item.title));
                lbl.set_xalign(0.0);
                lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                lbl.set_max_width_chars(20);
                let time_lbl = gtk::Label::new(Some(&item.visited_at));
                time_lbl.style_context().add_class("shoclaw-muted");
                inner.pack_start(&fav, false, false, 0);
                inner.pack_start(&lbl, true, true, 0);
                inner.pack_end(&time_lbl, false, false, 0);
                btn.add(&inner);

                let url_open = item.url.clone();
                let p_open = proxy.clone();
                btn.connect_clicked(move |_| {
                    let _ = p_open.send_event(AppEvent::Navigate(url_open.clone()));
                });

                // Right-click menu for history items
                let pop = gtk::Popover::new(Some(&btn));
                pop.style_context().add_class("shoclaw-popover");
                pop.set_position(gtk::PositionType::Right);
                let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
                menu.set_border_width(6);
                let open_new = gtk::Button::with_label("Open in New Tab");
                open_new.style_context().add_class("shoclaw-menu-item");
                let copy_url = gtk::Button::with_label("Copy URL");
                copy_url.style_context().add_class("shoclaw-menu-item");
                menu.pack_start(&open_new, false, false, 0);
                menu.pack_start(&copy_url, false, false, 0);
                menu.show_all();
                pop.add(&menu);

                {
                    let u = item.url.clone();
                    let p = proxy.clone();
                    let pop_c = pop.clone();
                    open_new.connect_clicked(move |_| {
                        let _ = p.send_event(AppEvent::OpenUrlInNewTab(u.clone()));
                        pop_c.popdown();
                    });
                }
                {
                    let u = item.url.clone();
                    let pop_c = pop.clone();
                    copy_url.connect_clicked(move |_| {
                        let clip = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
                        clip.set_text(&u);
                        pop_c.popdown();
                    });
                }
                btn.connect_button_press_event(move |_, ev| {
                    if ev.button() == 3 {
                        pop.popup();
                        return gtk::glib::Propagation::Stop;
                    }
                    gtk::glib::Propagation::Proceed
                });

                list.pack_start(&btn, false, false, 0);
            }

            exp.add(&list);
            tree_box.pack_start(&exp, false, false, 2);
        }

        tree_box.show_all();
    }
}

/// Slim 2px Ember Orange glowing progress sweep bar shown at the top of the viewport while loading.
#[cfg(target_os = "linux")]
pub struct LoadingProgressBar {
    pub widget: gtk::DrawingArea,
    active: std::rc::Rc<std::cell::Cell<bool>>,
    started: std::rc::Rc<std::cell::Cell<std::time::Instant>>,
}

#[cfg(target_os = "linux")]
impl LoadingProgressBar {
    pub fn new() -> Self {
        use gtk::prelude::*;
        use std::cell::Cell;
        use std::rc::Rc;
        use std::time::Instant;

        let widget = gtk::DrawingArea::new();
        widget.set_size_request(-1, 2);
        widget.set_hexpand(true);
        widget.set_no_show_all(true);
        widget.set_visible(false);

        let active = Rc::new(Cell::new(false));
        let started = Rc::new(Cell::new(Instant::now()));

        let act_draw = active.clone();
        let st_draw = started.clone();
        widget.connect_draw(move |w, cr| {
            if !act_draw.get() {
                return gtk::glib::Propagation::Stop;
            }
            let aw = w.allocated_width().max(1) as f64;
            let ah = w.allocated_height().max(1) as f64;

            // Dark track
            cr.set_source_rgba(0.976, 0.451, 0.086, 0.14);
            cr.rectangle(0.0, 0.0, aw, ah);
            let _ = cr.fill();

            // Smooth looping Ember Orange comet
            let elapsed = st_draw.get().elapsed().as_secs_f64();
            let cycle = (elapsed * 1.15) % 1.0;
            let seg_w = (aw * 0.32).max(120.0);
            let x = -seg_w + cycle * (aw + seg_w);

            let grad = gtk::cairo::LinearGradient::new(x, 0.0, x + seg_w, 0.0);
            grad.add_color_stop_rgba(0.0, 0.976, 0.451, 0.086, 0.0);
            grad.add_color_stop_rgba(0.55, 0.976, 0.451, 0.086, 0.95);
            grad.add_color_stop_rgba(0.9, 0.992, 0.729, 0.455, 1.0);
            grad.add_color_stop_rgba(1.0, 1.0, 0.929, 0.835, 0.0);
            let _ = cr.set_source(&grad);
            cr.rectangle(x, 0.0, seg_w, ah);
            let _ = cr.fill();

            gtk::glib::Propagation::Stop
        });

        Self {
            widget,
            active,
            started,
        }
    }

    pub fn set_loading(&self, loading: bool) {
        use gtk::prelude::*;
        let was_active = self.active.get();
        self.active.set(loading);
        if loading {
            self.widget.set_visible(true);
            if !was_active {
                self.started.set(std::time::Instant::now());
                let act = self.active.clone();
                let weak_w = self.widget.downgrade();
                gtk::glib::timeout_add_local(std::time::Duration::from_millis(20), move || {
                    if !act.get() {
                        return gtk::glib::ControlFlow::Break;
                    }
                    let Some(w) = weak_w.upgrade() else {
                        return gtk::glib::ControlFlow::Break;
                    };
                    w.queue_draw();
                    gtk::glib::ControlFlow::Continue
                });
            }
        } else {
            self.widget.set_visible(false);
        }
    }
}

#[cfg(target_os = "linux")]
pub struct FindBar {
    pub root: gtk::Box,
    entry: gtk::Entry,
}

#[cfg(target_os = "linux")]
impl FindBar {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;

        let root = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        root.style_context().add_class("shoclaw-find-bar");
        root.set_no_show_all(true);
        root.set_visible(false);

        let entry = gtk::Entry::new();
        entry.style_context().add_class("shoclaw-bm-search");
        entry.set_placeholder_text(Some("Find in page..."));
        entry.set_size_request(260, -1);

        let prev_btn = gtk::Button::with_label("↑");
        prev_btn.style_context().add_class("shoclaw-icon-btn");
        prev_btn.set_tooltip_text(Some("Previous match (Shift+Enter)"));

        let next_btn = gtk::Button::with_label("↓");
        next_btn.style_context().add_class("shoclaw-icon-btn");
        next_btn.set_tooltip_text(Some("Next match (Enter)"));

        let close_btn = gtk::Button::new();
        close_btn.set_image(Some(&icons::svg_image_colored(
            icons::ICON_CLOSE,
            12,
            "#fb923c",
        )));
        close_btn.style_context().add_class("shoclaw-icon-btn");
        close_btn.set_tooltip_text(Some("Close Find bar (Esc)"));

        {
            let p = proxy.clone();
            entry.connect_changed(move |e| {
                let _ = p.send_event(AppEvent::FindInPage {
                    query: e.text().to_string(),
                    forward: true,
                    find_next: false,
                });
            });
        }
        {
            let p = proxy.clone();
            entry.connect_key_press_event(move |e, ev| {
                use gtk::gdk::keys::constants as keys;
                if ev.keyval() == keys::Escape {
                    let _ = p.send_event(AppEvent::CloseFindBar);
                    return gtk::glib::Propagation::Stop;
                }
                if ev.keyval() == keys::Return || ev.keyval() == keys::KP_Enter {
                    let shift = ev.state().contains(gtk::gdk::ModifierType::SHIFT_MASK);
                    let _ = p.send_event(AppEvent::FindInPage {
                        query: e.text().to_string(),
                        forward: !shift,
                        find_next: true,
                    });
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });
        }
        {
            let p = proxy.clone();
            let e = entry.clone();
            prev_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::FindInPage {
                    query: e.text().to_string(),
                    forward: false,
                    find_next: true,
                });
            });
        }
        {
            let p = proxy.clone();
            let e = entry.clone();
            next_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::FindInPage {
                    query: e.text().to_string(),
                    forward: true,
                    find_next: true,
                });
            });
        }
        {
            let p = proxy;
            close_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::CloseFindBar);
            });
        }

        root.pack_start(&entry, false, false, 0);
        root.pack_start(&prev_btn, false, false, 0);
        root.pack_start(&next_btn, false, false, 0);
        root.pack_end(&close_btn, false, false, 0);
        entry.show();
        prev_btn.show();
        next_btn.show();
        close_btn.show();

        Self { root, entry }
    }

    pub fn open(&self) {
        use gtk::prelude::*;
        self.root.set_visible(true);
        self.entry.grab_focus();
        self.entry.select_region(0, -1);
    }

    pub fn close(&self) {
        use gtk::prelude::*;
        self.entry.set_text("");
        self.root.set_visible(false);
    }
}

#[cfg(target_os = "linux")]
pub struct AppMenuPopover {
    pub button: gtk::Button,
    zoom_label: gtk::Label,
    _popover: gtk::Popover,
}

#[cfg(target_os = "linux")]
impl AppMenuPopover {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;

        let button = gtk::Button::new();
        button.style_context().add_class("shoclaw-icon-btn");
        button.set_image(Some(&icons::svg_image_colored(icons::ICON_MENU, 14, "#fb923c")));
        button.set_tooltip_text(Some("Application Menu"));

        let popover = gtk::Popover::new(Some(&button));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Bottom);

        let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
        menu.set_border_width(8);
        menu.set_size_request(255, -1);

        let add_item = |menu: &gtk::Box, label: &str, accel: &str, ev: AppEvent| {
            let btn = gtk::Button::new();
            btn.style_context().add_class("shoclaw-menu-item");
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            let lbl = gtk::Label::new(Some(label));
            lbl.set_xalign(0.0);
            row.pack_start(&lbl, true, true, 0);
            if !accel.is_empty() {
                let acc = gtk::Label::new(Some(accel));
                acc.style_context().add_class("shoclaw-muted");
                row.pack_end(&acc, false, false, 0);
            }
            btn.add(&row);
            let p = proxy.clone();
            let pop = popover.clone();
            btn.connect_clicked(move |_| {
                let _ = p.send_event(ev.clone());
                pop.popdown();
            });
            menu.pack_start(&btn, false, false, 0);
        };

        let add_sep = |menu: &gtk::Box| {
            let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
            sep.style_context().add_class("shoclaw-divider");
            menu.pack_start(&sep, false, false, 4);
        };

        add_item(&menu, "New Tab", "Ctrl+T", AppEvent::NewTab);
        add_item(&menu, "Split View", "Ctrl+Shift+S", AppEvent::ToggleSplitView);
        add_sep(&menu);
        add_item(&menu, "History", "Ctrl+H", AppEvent::OpenHistory);
        add_item(&menu, "Bookmarks", "Ctrl+Shift+O", AppEvent::OpenBookmarks);
        add_item(&menu, "Downloads", "Ctrl+J", AppEvent::OpenDownloads);
        add_item(&menu, "Passwords", "", AppEvent::OpenPasswords);
        add_sep(&menu);
        add_item(&menu, "Find in Page...", "Ctrl+F", AppEvent::OpenFindBar);
        add_item(&menu, "Translate Page...", "", AppEvent::OpenTranslatePopover);

        // Zoom controls row (stay open so user can step zoom multiple times)
        let zoom_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        zoom_row.set_margin_start(10);
        zoom_row.set_margin_end(6);
        zoom_row.set_margin_top(2);
        zoom_row.set_margin_bottom(2);
        let zoom_title = gtk::Label::new(Some("Zoom"));
        zoom_title.set_xalign(0.0);
        let zoom_out = gtk::Button::with_label("−");
        zoom_out.style_context().add_class("shoclaw-icon-btn");
        let zoom_label = gtk::Label::new(Some("100%"));
        zoom_label.set_width_chars(5);
        let zoom_reset_btn = gtk::Button::new();
        zoom_reset_btn.set_relief(gtk::ReliefStyle::None);
        zoom_reset_btn.style_context().add_class("shoclaw-icon-btn");
        zoom_reset_btn.add(&zoom_label);
        zoom_reset_btn.set_tooltip_text(Some("Reset zoom (Ctrl+0)"));
        let zoom_in = gtk::Button::with_label("+");
        zoom_in.style_context().add_class("shoclaw-icon-btn");

        {
            let p = proxy.clone();
            zoom_out.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::ZoomOut);
            });
        }
        {
            let p = proxy.clone();
            zoom_reset_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::ZoomReset);
            });
        }
        {
            let p = proxy.clone();
            zoom_in.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::ZoomIn);
            });
        }

        zoom_row.pack_start(&zoom_title, true, true, 0);
        zoom_row.pack_end(&zoom_in, false, false, 0);
        zoom_row.pack_end(&zoom_reset_btn, false, false, 0);
        zoom_row.pack_end(&zoom_out, false, false, 0);
        menu.pack_start(&zoom_row, false, false, 0);

        add_sep(&menu);
        add_item(&menu, "Developer Tools", "F12", AppEvent::ToggleDevTools);
        add_item(
            &menu,
            "Responsive Mode",
            "Ctrl+Shift+M",
            AppEvent::ToggleResponsiveMode,
        );
        add_sep(&menu);
        add_item(&menu, "Settings", "Ctrl+,", AppEvent::OpenSettings);
        add_item(&menu, "Quit", "Ctrl+Q", AppEvent::Quit);

        menu.show_all();
        popover.add(&menu);

        let pop_open = popover.clone();
        button.connect_clicked(move |_| {
            pop_open.popup();
        });

        Self {
            button,
            zoom_label,
            _popover: popover,
        }
    }

    pub fn set_zoom_percent(&self, pct: i32) {
        use gtk::prelude::*;
        self.zoom_label.set_text(&format!("{}%", pct));
    }
}

/// Topbar Key button & Save/Autofill Password prompt popover (like Firefox/Chrome Save Password popup).
#[cfg(target_os = "linux")]
pub struct PasswordPromptPopover {
    pub button: gtk::Button,
    popover: gtk::Popover,
    prompt_box: gtk::Box,
    saved_box: gtk::Box,
    prompt_heading: gtk::Label,
    user_entry: gtk::Entry,
    pass_entry: gtk::Entry,
    saved_list: gtk::Box,
    pending_origin: std::rc::Rc<std::cell::RefCell<String>>,
}

#[cfg(target_os = "linux")]
impl PasswordPromptPopover {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;

        let button = gtk::Button::new();
        button.style_context().add_class("shoclaw-icon-btn");
        button.set_image(Some(&icons::svg_image_colored(icons::ICON_KEY, 14, "#fb923c")));
        button.set_tooltip_text(Some("Saved Passwords for this site"));
        button.set_no_show_all(true);
        button.set_visible(false);

        let popover = gtk::Popover::new(Some(&button));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Bottom);

        let container = gtk::Box::new(gtk::Orientation::Vertical, 10);
        container.set_border_width(14);
        container.set_size_request(300, -1);

        // Save/Update credential form section
        let prompt_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let prompt_heading = gtk::Label::new(Some("Save password?"));
        prompt_heading.style_context().add_class("shoclaw-settings-section");
        prompt_heading.set_xalign(0.0);

        let u_lbl = gtk::Label::new(Some("Username"));
        u_lbl.style_context().add_class("shoclaw-pw-field-lbl");
        u_lbl.set_xalign(0.0);
        let user_entry = gtk::Entry::new();
        user_entry.style_context().add_class("shoclaw-input");
        user_entry.set_placeholder_text(Some("Username or email"));

        let p_lbl = gtk::Label::new(Some("Password"));
        p_lbl.style_context().add_class("shoclaw-pw-field-lbl");
        p_lbl.set_xalign(0.0);
        let pw_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let pass_entry = gtk::Entry::new();
        pass_entry.style_context().add_class("shoclaw-input");
        pass_entry.set_visibility(false);
        let eye_btn = gtk::Button::new();
        eye_btn.style_context().add_class("shoclaw-icon-btn");
        eye_btn.set_image(Some(&icons::svg_image_colored(icons::ICON_EYE, 14, "#fb923c")));
        let shown = Rc::new(Cell::new(false));
        {
            let pe = pass_entry.clone();
            let sh = shown;
            eye_btn.connect_clicked(move |b| {
                let next = !sh.get();
                sh.set(next);
                pe.set_visibility(next);
                let ic = if next { icons::ICON_EYE_OFF } else { icons::ICON_EYE };
                b.set_image(Some(&icons::svg_image_colored(ic, 14, "#fb923c")));
            });
        }
        pw_row.pack_start(&pass_entry, true, true, 0);
        pw_row.pack_end(&eye_btn, false, false, 0);

        let prompt_actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let never_btn = gtk::Button::with_label("Never");
        never_btn.style_context().add_class("shoclaw-secondary-btn");
        let not_now_btn = gtk::Button::with_label("Not Now");
        not_now_btn.style_context().add_class("shoclaw-secondary-btn");
        let save_btn = gtk::Button::with_label("Save");
        save_btn.style_context().add_class("shoclaw-primary-btn");
        prompt_actions.pack_start(&never_btn, false, false, 0);
        prompt_actions.pack_end(&save_btn, false, false, 0);
        prompt_actions.pack_end(&not_now_btn, false, false, 0);

        prompt_box.pack_start(&prompt_heading, false, false, 0);
        prompt_box.pack_start(&u_lbl, false, false, 0);
        prompt_box.pack_start(&user_entry, false, false, 0);
        prompt_box.pack_start(&p_lbl, false, false, 0);
        prompt_box.pack_start(&pw_row, false, false, 0);
        prompt_box.pack_start(&prompt_actions, false, false, 4);

        // Saved logins quick-autofill section
        let saved_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let saved_heading = gtk::Label::new(Some("Saved Logins"));
        saved_heading.style_context().add_class("shoclaw-settings-section");
        saved_heading.set_xalign(0.0);
        let saved_list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let manage_btn = gtk::Button::with_label("Manage Passwords");
        manage_btn.style_context().add_class("shoclaw-menu-item");
        saved_box.pack_start(&saved_heading, false, false, 0);
        saved_box.pack_start(&saved_list, false, false, 0);
        saved_box.pack_start(&manage_btn, false, false, 2);

        container.pack_start(&prompt_box, false, false, 0);
        container.pack_start(&saved_box, false, false, 0);
        container.show_all();
        prompt_box.set_visible(false);
        popover.add(&container);

        let pending_origin = Rc::new(RefCell::new(String::new()));

        {
            let org = pending_origin.clone();
            let ue = user_entry.clone();
            let pe = pass_entry.clone();
            let pop = popover.clone();
            let pb = prompt_box.clone();
            let sb = saved_box.clone();
            let p = proxy.clone();
            save_btn.connect_clicked(move |_| {
                let origin = org.borrow().clone();
                if !origin.is_empty() && !pe.text().is_empty() {
                    let _ = p.send_event(AppEvent::SavePassword {
                        origin,
                        username: ue.text().to_string(),
                        password: pe.text().to_string(),
                    });
                }
                pb.set_visible(false);
                sb.set_visible(true);
                pop.popdown();
            });
        }
        {
            let org = pending_origin.clone();
            let pop = popover.clone();
            let pb = prompt_box.clone();
            let sb = saved_box.clone();
            let btn_c = button.clone();
            let p = proxy.clone();
            never_btn.connect_clicked(move |_| {
                let origin = org.borrow().clone();
                if !origin.is_empty() {
                    let _ = p.send_event(AppEvent::AddPasswordException(origin));
                }
                pb.set_visible(false);
                sb.set_visible(true);
                btn_c.set_visible(false);
                pop.popdown();
            });
        }
        {
            let pop = popover.clone();
            let pb = prompt_box.clone();
            let sb = saved_box.clone();
            not_now_btn.connect_clicked(move |_| {
                pb.set_visible(false);
                sb.set_visible(true);
                pop.popdown();
            });
        }
        {
            let pop = popover.clone();
            let p = proxy;
            manage_btn.connect_clicked(move |_| {
                pop.popdown();
                let _ = p.send_event(AppEvent::OpenPasswords);
            });
        }
        {
            let pop = popover.clone();
            let pb = prompt_box.clone();
            let sb = saved_box.clone();
            button.connect_clicked(move |_| {
                pb.set_visible(false);
                sb.set_visible(true);
                pop.popup();
            });
        }

        Self {
            button,
            popover,
            prompt_box,
            saved_box,
            prompt_heading,
            user_entry,
            pass_entry,
            saved_list,
            pending_origin,
        }
    }

    pub fn show_save_prompt(&self, origin: &str, username: &str, password: &str, is_update: bool) {
        use gtk::prelude::*;

        *self.pending_origin.borrow_mut() = origin.to_string();
        let host = crate::filter::extract_host_lower(origin).unwrap_or_else(|| origin.to_string());
        self.prompt_heading.set_text(&if is_update {
            format!("Update password for {}?", host)
        } else {
            format!("Save password for {}?", host)
        });
        self.user_entry.set_text(username);
        self.pass_entry.set_text(password);
        self.saved_box.set_visible(false);
        self.prompt_box.set_visible(true);
        self.button.set_visible(true);
        self.popover.popup();
    }

    pub fn update_for_site(
        &self,
        is_web: bool,
        entries: &[&crate::storage::PasswordEntry],
        proxy: &tao::event_loop::EventLoopProxy<AppEvent>,
    ) {
        use gtk::prelude::*;

        if !self.prompt_box.is_visible() {
            self.button.set_visible(is_web && !entries.is_empty());
        }
        self.saved_list.foreach(|c| self.saved_list.remove(c));
        for entry in entries {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let lbl = gtk::Label::new(Some(if entry.username.is_empty() {
                "(no username)"
            } else {
                &entry.username
            }));
            lbl.set_xalign(0.0);
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let fill_btn = gtk::Button::with_label("Autofill");
            fill_btn.style_context().add_class("shoclaw-secondary-btn");
            let u = entry.username.clone();
            let pw = entry.password.clone();
            let p = proxy.clone();
            let pop = self.popover.clone();
            fill_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::AutofillActivePage {
                    username: u.clone(),
                    password: pw.clone(),
                });
                pop.popdown();
            });
            row.pack_start(&lbl, true, true, 0);
            row.pack_end(&fill_btn, false, false, 0);
            self.saved_list.pack_start(&row, false, false, 0);
        }
        self.saved_list.show_all();
    }
}

/// Firefox-style slide-out Passwords Sidebar Drawer (matching uploaded card layout with Ember Orange accents).
#[cfg(target_os = "linux")]
pub struct PasswordsDrawer {
    pub revealer: gtk::Revealer,
    list_box: gtk::Box,
    count_label: gtk::Label,
    search_entry: gtk::Entry,
    lock_menu_btn: gtk::Button,
    entries_cache: std::rc::Rc<std::cell::RefCell<Vec<crate::storage::PasswordEntry>>>,
    primary_hash: std::rc::Rc<std::cell::RefCell<String>>,
    vault_unlocked: std::rc::Rc<std::cell::Cell<bool>>,
    proxy: tao::event_loop::EventLoopProxy<AppEvent>,
}

#[cfg(target_os = "linux")]
impl PasswordsDrawer {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;

        let revealer = gtk::Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
        revealer.set_transition_duration(240);
        revealer.set_reveal_child(false);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.style_context().add_class("shoclaw-bm-drawer");
        root.set_size_request(280, -1);
        root.set_border_width(12);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = gtk::Label::new(Some("Passwords"));
        title.style_context().add_class("shoclaw-settings-section");
        title.set_xalign(0.0);

        let close_btn = gtk::Button::new();
        close_btn.set_image(Some(&icons::svg_image_colored(
            icons::ICON_CLOSE,
            13,
            "#fb923c",
        )));
        close_btn.style_context().add_class("shoclaw-icon-btn");
        let p_close = proxy.clone();
        close_btn.connect_clicked(move |_| {
            let _ = p_close.send_event(AppEvent::OpenPasswords);
        });

        header.pack_start(&title, true, true, 0);
        header.pack_end(&close_btn, false, false, 0);

        let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let search_entry = gtk::Entry::new();
        search_entry.style_context().add_class("shoclaw-bm-search");
        search_entry.set_placeholder_text(Some("Search passwords"));
        search_entry.connect_key_press_event(|w, ev| {
            if ev.keyval() == gtk::gdk::keys::constants::Escape {
                if let Some(win) = w.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()) {
                    win.set_focus(gtk::Widget::NONE);
                }
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });

        let more_btn = gtk::Button::with_label("···");
        more_btn.style_context().add_class("shoclaw-icon-btn");
        more_btn.set_tooltip_text(Some("Password options"));

        let more_pop = gtk::Popover::new(Some(&more_btn));
        more_pop.style_context().add_class("shoclaw-popover");
        more_pop.set_position(gtk::PositionType::Bottom);
        let more_menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
        more_menu.set_border_width(6);
        let add_pw_btn = gtk::Button::with_label("Add Password...");
        add_pw_btn.style_context().add_class("shoclaw-menu-item");
        let lock_menu_btn = gtk::Button::with_label("Lock Vault");
        lock_menu_btn.style_context().add_class("shoclaw-menu-item");
        lock_menu_btn.set_no_show_all(true);
        lock_menu_btn.set_visible(false);
        let pw_settings_btn = gtk::Button::with_label("Password Settings");
        pw_settings_btn.style_context().add_class("shoclaw-menu-item");
        more_menu.pack_start(&add_pw_btn, false, false, 0);
        more_menu.pack_start(&lock_menu_btn, false, false, 0);
        more_menu.pack_start(&pw_settings_btn, false, false, 0);
        more_menu.show_all();
        more_pop.add(&more_menu);

        let entries_cache: Rc<RefCell<Vec<crate::storage::PasswordEntry>>> =
            Rc::new(RefCell::new(Vec::new()));
        let primary_hash = Rc::new(RefCell::new(String::new()));
        let vault_unlocked = Rc::new(Cell::new(true));

        {
            let anchor = more_btn.clone();
            let pop = more_pop.clone();
            let p = proxy.clone();
            add_pw_btn.connect_clicked(move |_| {
                pop.popdown();
                Self::open_edit_popover(anchor.upcast_ref(), None, p.clone());
            });
        }
        {
            let pop = more_pop.clone();
            let p = proxy.clone();
            pw_settings_btn.connect_clicked(move |_| {
                pop.popdown();
                let _ = p.send_event(AppEvent::OpenSettings);
            });
        }
        {
            let pop = more_pop.clone();
            more_btn.connect_clicked(move |_| pop.popup());
        }

        search_row.pack_start(&search_entry, true, true, 0);
        search_row.pack_end(&more_btn, false, false, 0);

        let count_label = gtk::Label::new(Some("All (0)"));
        count_label.style_context().add_class("shoclaw-muted");
        count_label.set_xalign(0.0);

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_overlay_scrolling(true);
        scroll.style_context().add_class("shoclaw-clean-scroll");
        scroll.set_vexpand(true);

        let list_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        scroll.add(&list_box);

        root.pack_start(&header, false, false, 0);
        root.pack_start(&search_row, false, false, 0);
        root.pack_start(&count_label, false, false, 0);
        root.pack_start(&scroll, true, true, 0);

        let bg_ev = gtk::EventBox::new();
        bg_ev.set_visible_window(true);
        bg_ev.add(&root);
        let search_unfocus = search_entry.clone();
        bg_ev.connect_button_press_event(move |w, _| {
            if search_unfocus.has_focus() {
                if let Some(win) = w.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()) {
                    win.set_focus(gtk::Widget::NONE);
                }
            }
            gtk::glib::Propagation::Proceed
        });
        bg_ev.show_all();
        revealer.add(&bg_ev);

        {
            let lb_c = list_box.clone();
            let cl_c = count_label.clone();
            let ec_c = entries_cache.clone();
            let ph_c = primary_hash.clone();
            let vu_c = vault_unlocked.clone();
            let se_c = search_entry.clone();
            let pop = more_pop.clone();
            let p_c = proxy.clone();
            lock_menu_btn.connect_clicked(move |_| {
                pop.popdown();
                if !ph_c.borrow().is_empty() {
                    vu_c.set(false);
                    let q = se_c.text().trim().to_lowercase();
                    Self::render_vault_or_list(&lb_c, &cl_c, &ec_c, &ph_c, &vu_c, &q, &p_c);
                }
            });
        }

        {
            let lb_c = list_box.clone();
            let cl_c = count_label.clone();
            let ec_c = entries_cache.clone();
            let ph_c = primary_hash.clone();
            let vu_c = vault_unlocked.clone();
            let p_c = proxy.clone();
            search_entry.connect_changed(move |entry| {
                let q = entry.text().trim().to_lowercase();
                Self::render_vault_or_list(&lb_c, &cl_c, &ec_c, &ph_c, &vu_c, &q, &p_c);
            });
        }

        Self {
            revealer,
            list_box,
            count_label,
            search_entry,
            lock_menu_btn,
            entries_cache,
            primary_hash,
            vault_unlocked,
            proxy,
        }
    }

    pub fn set_slide_right(&self, slide_right: bool) {
        if slide_right {
            self.revealer
                .set_transition_type(gtk::RevealerTransitionType::SlideRight);
        } else {
            self.revealer
                .set_transition_type(gtk::RevealerTransitionType::SlideLeft);
        }
    }

    pub fn close(&self) {
        use gtk::prelude::*;
        self.revealer.set_reveal_child(false);
    }

    pub fn toggle(&self) -> bool {
        use gtk::prelude::*;
        let open = !self.revealer.reveals_child();
        self.revealer.set_reveal_child(open);
        if open {
            self.search_entry.grab_focus();
        } else if let Some(win) = self
            .revealer
            .toplevel()
            .and_then(|t| t.downcast::<gtk::Window>().ok())
        {
            win.set_focus(gtk::Widget::NONE);
        }
        open
    }

    pub fn set_primary_password_hash(&self, hash: &str) {
        use gtk::prelude::*;
        let changed = *self.primary_hash.borrow() != hash;
        *self.primary_hash.borrow_mut() = hash.to_string();
        if hash.is_empty() {
            self.vault_unlocked.set(true);
            self.lock_menu_btn.set_visible(false);
        } else {
            if changed {
                self.vault_unlocked.set(false);
            }
            self.lock_menu_btn.set_visible(true);
        }
        let q = self.search_entry.text().trim().to_lowercase();
        Self::render_vault_or_list(
            &self.list_box,
            &self.count_label,
            &self.entries_cache,
            &self.primary_hash,
            &self.vault_unlocked,
            &q,
            &self.proxy,
        );
    }

    pub fn update(&self, entries: &[crate::storage::PasswordEntry]) {
        use gtk::prelude::*;
        *self.entries_cache.borrow_mut() = entries.to_vec();
        let q = self.search_entry.text().trim().to_lowercase();
        Self::render_vault_or_list(
            &self.list_box,
            &self.count_label,
            &self.entries_cache,
            &self.primary_hash,
            &self.vault_unlocked,
            &q,
            &self.proxy,
        );
    }

    fn render_vault_or_list(
        list_box: &gtk::Box,
        count_label: &gtk::Label,
        entries_cache: &std::rc::Rc<std::cell::RefCell<Vec<crate::storage::PasswordEntry>>>,
        primary_hash: &std::rc::Rc<std::cell::RefCell<String>>,
        vault_unlocked: &std::rc::Rc<std::cell::Cell<bool>>,
        query: &str,
        proxy: &tao::event_loop::EventLoopProxy<AppEvent>,
    ) {
        use gtk::prelude::*;
        let hash = primary_hash.borrow().clone();
        if !hash.is_empty() && !vault_unlocked.get() {
            list_box.foreach(|c| list_box.remove(c));
            count_label.set_text("Locked");

            let card = gtk::Box::new(gtk::Orientation::Vertical, 10);
            card.style_context().add_class("shoclaw-pw-card");
            let t = gtk::Label::new(Some("Vault Protected"));
            t.style_context().add_class("shoclaw-settings-section");
            t.set_xalign(0.0);
            let sub = gtk::Label::new(Some("Enter your Primary Password to view or autofill saved logins."));
            sub.style_context().add_class("shoclaw-muted");
            sub.set_line_wrap(true);
            sub.set_xalign(0.0);
            let pw_entry = gtk::Entry::new();
            pw_entry.style_context().add_class("shoclaw-input");
            pw_entry.set_visibility(false);
            pw_entry.set_placeholder_text(Some("Primary password"));
            let err_lbl = gtk::Label::new(None);
            err_lbl.style_context().add_class("shoclaw-muted");
            err_lbl.set_xalign(0.0);
            let unlock_btn = gtk::Button::with_label("Unlock Vault");
            unlock_btn.style_context().add_class("shoclaw-primary-btn");

            let lb_c = list_box.clone();
            let cl_c = count_label.clone();
            let ec_c = entries_cache.clone();
            let ph_c = primary_hash.clone();
            let vu_c = vault_unlocked.clone();
            let p_c = proxy.clone();
            let q_owned = query.to_string();
            let pe_c = pw_entry.clone();
            let err_c = err_lbl.clone();
            let try_unlock = move || {
                let candidate = pe_c.text().to_string();
                let stored = ph_c.borrow().clone();
                if crate::storage::verify_primary_password(&candidate, &stored) {
                    vu_c.set(true);
                    Self::render_vault_or_list(&lb_c, &cl_c, &ec_c, &ph_c, &vu_c, &q_owned, &p_c);
                } else {
                    err_c.set_text("Incorrect primary password.");
                    pe_c.set_text("");
                }
            };
            let tu2 = try_unlock.clone();
            unlock_btn.connect_clicked(move |_| try_unlock());
            pw_entry.connect_activate(move |_| tu2());

            card.pack_start(&t, false, false, 0);
            card.pack_start(&sub, false, false, 0);
            card.pack_start(&pw_entry, false, false, 0);
            card.pack_start(&err_lbl, false, false, 0);
            card.pack_start(&unlock_btn, false, false, 2);
            list_box.pack_start(&card, false, false, 0);
            list_box.show_all();
            return;
        }
        Self::render_list(list_box, count_label, &entries_cache.borrow(), query, proxy);
    }

    fn open_edit_popover(
        anchor: &gtk::Widget,
        existing: Option<&crate::storage::PasswordEntry>,
        proxy: tao::event_loop::EventLoopProxy<AppEvent>,
    ) {
        use gtk::prelude::*;

        let pop = gtk::Popover::new(Some(anchor));
        pop.style_context().add_class("shoclaw-popover");
        pop.set_position(gtk::PositionType::Right);

        let box_v = gtk::Box::new(gtk::Orientation::Vertical, 8);
        box_v.set_border_width(14);
        box_v.set_size_request(280, -1);

        let heading = gtk::Label::new(Some(if existing.is_some() {
            "Edit Login"
        } else {
            "Add Login"
        }));
        heading.style_context().add_class("shoclaw-settings-section");
        heading.set_xalign(0.0);

        let origin_entry = gtk::Entry::new();
        origin_entry.style_context().add_class("shoclaw-input");
        origin_entry.set_placeholder_text(Some("https://example.com"));

        let user_entry = gtk::Entry::new();
        user_entry.style_context().add_class("shoclaw-input");
        user_entry.set_placeholder_text(Some("Username or email"));

        let pass_entry = gtk::Entry::new();
        pass_entry.style_context().add_class("shoclaw-input");
        pass_entry.set_placeholder_text(Some("Password"));

        if let Some(e) = existing {
            origin_entry.set_text(&e.origin);
            user_entry.set_text(&e.username);
            pass_entry.set_text(&e.password);
        }

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        if let Some(e) = existing {
            let del_btn = gtk::Button::with_label("Delete");
            del_btn.style_context().add_class("shoclaw-secondary-btn");
            let id = e.id;
            let p_del = proxy.clone();
            let pop_del = pop.clone();
            del_btn.connect_clicked(move |_| {
                let _ = p_del.send_event(AppEvent::DeletePassword(id));
                pop_del.popdown();
            });
            actions.pack_start(&del_btn, false, false, 0);
        }
        let cancel_btn = gtk::Button::with_label("Cancel");
        cancel_btn.style_context().add_class("shoclaw-secondary-btn");
        let save_btn = gtk::Button::with_label("Save");
        save_btn.style_context().add_class("shoclaw-primary-btn");
        actions.pack_end(&save_btn, false, false, 0);
        actions.pack_end(&cancel_btn, false, false, 0);

        box_v.pack_start(&heading, false, false, 0);
        box_v.pack_start(&origin_entry, false, false, 0);
        box_v.pack_start(&user_entry, false, false, 0);
        box_v.pack_start(&pass_entry, false, false, 0);
        box_v.pack_start(&actions, false, false, 4);
        box_v.show_all();
        pop.add(&box_v);

        let pop_c = pop.clone();
        cancel_btn.connect_clicked(move |_| pop_c.popdown());

        let existing_id = existing.map(|e| e.id);
        let pop_s = pop.clone();
        save_btn.connect_clicked(move |_| {
            let raw = origin_entry.text().trim().to_string();
            let origin = if raw.starts_with("http://") || raw.starts_with("https://") {
                raw
            } else if !raw.is_empty() {
                format!("https://{}", raw)
            } else {
                String::new()
            };
            let pass = pass_entry.text().to_string();
            if !origin.is_empty() && !pass.is_empty() {
                if let Some(id) = existing_id {
                    let _ = proxy.send_event(AppEvent::UpdatePassword {
                        id,
                        origin,
                        username: user_entry.text().to_string(),
                        password: pass,
                    });
                } else {
                    let _ = proxy.send_event(AppEvent::SavePassword {
                        origin,
                        username: user_entry.text().to_string(),
                        password: pass,
                    });
                }
            }
            pop_s.popdown();
        });

        pop.popup();
    }

    fn render_list(
        list_box: &gtk::Box,
        count_label: &gtk::Label,
        entries: &[crate::storage::PasswordEntry],
        query: &str,
        proxy: &tao::event_loop::EventLoopProxy<AppEvent>,
    ) {
        use crate::ui::favicon;
        use gtk::prelude::*;
        use std::cell::Cell;
        use std::rc::Rc;

        list_box.foreach(|c| list_box.remove(c));

        let filtered: Vec<&crate::storage::PasswordEntry> = entries
            .iter()
            .filter(|e| {
                query.is_empty()
                    || e.origin.to_lowercase().contains(query)
                    || e.username.to_lowercase().contains(query)
            })
            .collect();

        count_label.set_text(&format!("All ({})", filtered.len()));

        if filtered.is_empty() {
            let empty = gtk::Label::new(Some(
                "No saved passwords yet.\nSign in on any site to save logins.",
            ));
            empty.style_context().add_class("shoclaw-muted");
            empty.set_xalign(0.0);
            list_box.pack_start(&empty, false, false, 6);
            list_box.show_all();
            return;
        }

        for entry in filtered {
            let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
            card.style_context().add_class("shoclaw-pw-card");

            let web_lbl = gtk::Label::new(Some("WEBSITE"));
            web_lbl.style_context().add_class("shoclaw-pw-field-lbl");
            web_lbl.set_xalign(0.0);

            let site_btn = gtk::Button::new();
            site_btn.set_relief(gtk::ReliefStyle::None);
            site_btn.style_context().add_class("shoclaw-tab-btn");
            let site_inner = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let fav = favicon::favicon_image(&entry.origin, 14);
            let host_text = entry
                .origin
                .trim_start_matches("https://")
                .trim_start_matches("http://");
            let site_lbl = gtk::Label::new(Some(host_text));
            site_lbl.style_context().add_class("shoclaw-pw-origin");
            site_lbl.set_xalign(0.0);
            site_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            site_inner.pack_start(&fav, false, false, 0);
            site_inner.pack_start(&site_lbl, true, true, 0);
            site_btn.add(&site_inner);
            {
                let u = entry.origin.clone();
                let p = proxy.clone();
                site_btn.connect_clicked(move |_| {
                    let _ = p.send_event(AppEvent::Navigate(u.clone()));
                });
            }

            let user_lbl = gtk::Label::new(Some("USERNAME"));
            user_lbl.style_context().add_class("shoclaw-pw-field-lbl");
            user_lbl.set_xalign(0.0);

            let user_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            let user_val = gtk::Label::new(Some(if entry.username.is_empty() {
                "(none)"
            } else {
                &entry.username
            }));
            user_val.set_xalign(0.0);
            user_val.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let copy_user = gtk::Button::new();
            copy_user.style_context().add_class("shoclaw-icon-btn");
            copy_user.set_tooltip_text(Some("Copy username"));
            copy_user.set_image(Some(&icons::svg_image_colored(
                icons::ICON_COPY,
                13,
                "#fb923c",
            )));
            {
                let u = entry.username.clone();
                copy_user.connect_clicked(move |_| {
                    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(&u);
                });
            }
            user_row.pack_start(&user_val, true, true, 0);
            user_row.pack_end(&copy_user, false, false, 0);

            let pass_lbl = gtk::Label::new(Some("PASSWORD"));
            pass_lbl.style_context().add_class("shoclaw-pw-field-lbl");
            pass_lbl.set_xalign(0.0);

            let pass_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            let pass_val = gtk::Label::new(Some("••••••••"));
            pass_val.set_xalign(0.0);
            pass_val.set_ellipsize(gtk::pango::EllipsizeMode::End);

            let copy_pw = gtk::Button::new();
            copy_pw.style_context().add_class("shoclaw-icon-btn");
            copy_pw.set_tooltip_text(Some("Copy password"));
            copy_pw.set_image(Some(&icons::svg_image_colored(
                icons::ICON_COPY,
                13,
                "#fb923c",
            )));
            {
                let pw = entry.password.clone();
                copy_pw.connect_clicked(move |_| {
                    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(&pw);
                });
            }

            let eye_pw = gtk::Button::new();
            eye_pw.style_context().add_class("shoclaw-icon-btn");
            eye_pw.set_tooltip_text(Some("Show/hide password"));
            eye_pw.set_image(Some(&icons::svg_image_colored(
                icons::ICON_EYE,
                13,
                "#fb923c",
            )));
            let shown = Rc::new(Cell::new(false));
            {
                let pw_real = entry.password.clone();
                let lbl_ref = pass_val.clone();
                let sh = shown;
                eye_pw.connect_clicked(move |b| {
                    let next = !sh.get();
                    sh.set(next);
                    lbl_ref.set_text(if next { &pw_real } else { "••••••••" });
                    let ic = if next { icons::ICON_EYE_OFF } else { icons::ICON_EYE };
                    b.set_image(Some(&icons::svg_image_colored(ic, 13, "#fb923c")));
                });
            }

            pass_row.pack_start(&pass_val, true, true, 0);
            pass_row.pack_end(&eye_pw, false, false, 0);
            pass_row.pack_end(&copy_pw, false, false, 0);

            let footer_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let fill_btn = gtk::Button::with_label("Autofill");
            fill_btn.style_context().add_class("shoclaw-secondary-btn");
            {
                let u = entry.username.clone();
                let pw = entry.password.clone();
                let p = proxy.clone();
                fill_btn.connect_clicked(move |_| {
                    let _ = p.send_event(AppEvent::AutofillActivePage {
                        username: u.clone(),
                        password: pw.clone(),
                    });
                });
            }
            let edit_btn = gtk::Button::with_label("Edit");
            edit_btn.style_context().add_class("shoclaw-perm-pill");
            {
                let entry_c = entry.clone();
                let p = proxy.clone();
                edit_btn.connect_clicked(move |b| {
                    Self::open_edit_popover(b.upcast_ref(), Some(&entry_c), p.clone());
                });
            }
            footer_row.pack_start(&fill_btn, false, false, 0);
            footer_row.pack_end(&edit_btn, false, false, 0);

            card.pack_start(&web_lbl, false, false, 0);
            card.pack_start(&site_btn, false, false, 0);
            card.pack_start(&user_lbl, false, false, 2);
            card.pack_start(&user_row, false, false, 0);
            card.pack_start(&pass_lbl, false, false, 2);
            card.pack_start(&pass_row, false, false, 0);
            card.pack_start(&footer_row, false, false, 4);
            list_box.pack_start(&card, false, false, 0);
        }

        list_box.show_all();
    }
}

/// Live address-bar autocomplete dropdown driven by Settings -> Search checkboxes
/// (`suggest_open_tabs`, `suggest_bookmarks`, `suggest_history`, `suggest_shortcuts`) + `@keyword` engines.
#[cfg(target_os = "linux")]
pub struct UrlSuggestPopover {
    pub popover: gtk::Popover,
    list_box: gtk::Box,
    proxy: tao::event_loop::EventLoopProxy<AppEvent>,
    items: std::rc::Rc<std::cell::RefCell<Vec<(gtk::Button, AppEvent)>>>,
    selected_idx: std::rc::Rc<std::cell::Cell<usize>>,
}

#[cfg(target_os = "linux")]
impl UrlSuggestPopover {
    pub fn new(anchor: &gtk::Entry, proxy: tao::event_loop::EventLoopProxy<AppEvent>) -> Self {
        use gtk::prelude::*;
        let popover = gtk::Popover::new(Some(anchor));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Bottom);
        popover.set_modal(false);

        let list_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        list_box.set_border_width(8);
        list_box.set_size_request(520, -1);
        popover.add(&list_box);

        Self {
            popover,
            list_box,
            proxy,
            items: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
            selected_idx: std::rc::Rc::new(std::cell::Cell::new(0)),
        }
    }

    pub fn hide(&self) {
        use gtk::prelude::*;
        self.popover.popdown();
    }

    pub fn is_visible(&self) -> bool {
        use gtk::prelude::*;
        self.popover.is_visible() && !self.items.borrow().is_empty()
    }

    fn apply_selection_highlight(&self, idx: usize) {
        use gtk::prelude::*;
        let items = self.items.borrow();
        for (i, (btn, _)) in items.iter().enumerate() {
            if i == idx {
                btn.style_context().add_class("shoclaw-suggest-primary");
            } else {
                btn.style_context().remove_class("shoclaw-suggest-primary");
            }
        }
    }

    pub fn move_selection(&self, delta: isize) -> bool {
        let len = self.items.borrow().len();
        if len == 0 || !self.is_visible() {
            return false;
        }
        let cur = self.selected_idx.get() as isize;
        let next = (cur + delta).rem_euclid(len as isize) as usize;
        self.selected_idx.set(next);
        self.apply_selection_highlight(next);
        true
    }

    pub fn activate_selected(&self) -> bool {
        use gtk::prelude::*;
        if !self.is_visible() {
            return false;
        }
        let idx = self.selected_idx.get();
        let ev_opt = self.items.borrow().get(idx).map(|(_, ev)| ev.clone());
        if let Some(ev) = ev_opt {
            self.popover.popdown();
            let _ = self.proxy.send_event(ev);
            return true;
        }
        false
    }

    pub fn update_suggestions(
        &self,
        raw_query: &str,
        active_engine_name: &str,
        web_suggestions: &[String],
        cfg: &crate::config::SearchConfig,
        open_tabs: &[(u64, String, String)],
        bookmarks: &[crate::storage::BookmarkEntry],
        history: &[crate::storage::HistoryEntry],
        shortcuts: &[crate::config::ShortcutConfig],
    ) {
        use gtk::prelude::*;

        let raw_trimmed = raw_query.trim();
        let q = raw_trimmed.to_lowercase();
        if q.is_empty()
            || q.starts_with("http://")
            || q.starts_with("https://")
            || q.starts_with("shoclaw://")
            || q.starts_with("view-source:")
        {
            self.items.borrow_mut().clear();
            self.selected_idx.set(0);
            self.popover.popdown();
            return;
        }

        self.list_box.foreach(|c| self.list_box.remove(c));
        self.items.borrow_mut().clear();
        self.selected_idx.set(0);
        let mut count = 0usize;

        // 1. Primary highlighted "Search with <Engine>" row
        {
            let row_btn = gtk::Button::new();
            row_btn.style_context().add_class("shoclaw-menu-item");
            row_btn.style_context().add_class("shoclaw-suggest-primary");
            row_btn.set_relief(gtk::ReliefStyle::None);
            let h = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let ico = icons::svg_image_colored(icons::ICON_SEARCH, 14, "#ffffff");
            let q_lbl = gtk::Label::new(Some(raw_trimmed));
            q_lbl.set_xalign(0.0);
            q_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let dot = gtk::Label::new(Some("·"));
            dot.style_context().add_class("shoclaw-muted");
            let eng_lbl = gtk::Label::new(Some(&format!("Search with {}", active_engine_name)));
            eng_lbl.style_context().add_class("shoclaw-muted");
            h.pack_start(&ico, false, false, 0);
            h.pack_start(&q_lbl, false, false, 0);
            h.pack_start(&dot, false, false, 0);
            h.pack_start(&eng_lbl, false, false, 0);
            row_btn.add(&h);
            let p = self.proxy.clone();
            let pop = self.popover.clone();
            let nav_q = raw_trimmed.to_string();
            let ev = AppEvent::Navigate(nav_q.clone());
            row_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::Navigate(nav_q.clone()));
                pop.popdown();
            });
            self.items.borrow_mut().push((row_btn.clone(), ev));
            self.list_box.pack_start(&row_btn, false, false, 0);
            count += 1;
        }

        // 2. Live Web Search Suggestions
        if !q.starts_with('@') {
            for sug in web_suggestions.iter().take(5) {
                if sug.trim().eq_ignore_ascii_case(raw_trimmed) {
                    continue;
                }
                let row_btn = gtk::Button::new();
                row_btn.style_context().add_class("shoclaw-menu-item");
                row_btn.set_relief(gtk::ReliefStyle::None);
                let h = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let ico = icons::svg_image_colored(icons::ICON_SEARCH, 13, "#a1a1aa");
                let t = gtk::Label::new(Some(sug));
                t.set_xalign(0.0);
                t.set_ellipsize(gtk::pango::EllipsizeMode::End);
                h.pack_start(&ico, false, false, 0);
                h.pack_start(&t, true, true, 0);
                row_btn.add(&h);
                let p = self.proxy.clone();
                let pop = self.popover.clone();
                let nav_s = sug.clone();
                let ev = AppEvent::Navigate(nav_s.clone());
                row_btn.connect_clicked(move |_| {
                    let _ = p.send_event(AppEvent::Navigate(nav_s.clone()));
                    pop.popdown();
                });
                self.items.borrow_mut().push((row_btn.clone(), ev));
                self.list_box.pack_start(&row_btn, false, false, 0);
                count += 1;
            }
        }

        // 3. @keyword search engines
        if q.starts_with('@') {
            for eng in &cfg.engines {
                if eng.enabled
                    && (eng.keyword.to_lowercase().contains(&q)
                        || eng.name.to_lowercase().contains(q.trim_start_matches('@')))
                {
                    let row_btn = gtk::Button::new();
                    row_btn.style_context().add_class("shoclaw-menu-item");
                    row_btn.set_relief(gtk::ReliefStyle::None);
                    let h = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                    let b = gtk::Label::new(Some(&eng.keyword));
                    b.style_context().add_class("shoclaw-kbd");
                    let t = gtk::Label::new(Some(&format!("Search with {}", eng.name)));
                    t.set_xalign(0.0);
                    let s = gtk::Label::new(Some(&format!("{} <query>", eng.keyword)));
                    s.style_context().add_class("shoclaw-muted");
                    h.pack_start(&b, false, false, 0);
                    h.pack_start(&t, false, false, 0);
                    h.pack_end(&s, false, false, 0);
                    row_btn.add(&h);
                    let p = self.proxy.clone();
                    let pop = self.popover.clone();
                    row_btn.connect_clicked(move |_| {
                        let _ = p.send_event(AppEvent::FocusUrlBar);
                        pop.popdown();
                    });
                    self.items
                        .borrow_mut()
                        .push((row_btn.clone(), AppEvent::FocusUrlBar));
                    self.list_box.pack_start(&row_btn, false, false, 0);
                    count += 1;
                }
            }
        }

        // 4. Local "Shoclaw Suggest" section (Open Tabs, Bookmarks, Shortcuts, History)
        let mut local_rows: Vec<(String, String, Option<String>, AppEvent)> = Vec::new();
        let mut seen_urls = std::collections::HashSet::<String>::new();

        if cfg.suggest_open_tabs {
            for (tid, title, url) in open_tabs {
                if (title.to_lowercase().contains(&q) || url.to_lowercase().contains(&q))
                    && local_rows.len() < 6
                    && seen_urls.insert(url.clone())
                {
                    local_rows.push((
                        title.clone(),
                        url.clone(),
                        Some("Switch to Tab".to_string()),
                        AppEvent::SwitchTab(*tid),
                    ));
                }
            }
        }

        if cfg.suggest_bookmarks {
            for bm in bookmarks {
                if !bm.is_separator()
                    && (bm.title.to_lowercase().contains(&q)
                        || bm.url.to_lowercase().contains(&q))
                    && local_rows.len() < 6
                    && seen_urls.insert(bm.url.clone())
                {
                    local_rows.push((
                        bm.title.clone(),
                        bm.url.clone(),
                        Some("Bookmark".to_string()),
                        AppEvent::Navigate(bm.url.clone()),
                    ));
                }
            }
        }

        if cfg.suggest_shortcuts {
            for sc in shortcuts {
                if (sc.name.to_lowercase().contains(&q) || sc.url.to_lowercase().contains(&q))
                    && local_rows.len() < 6
                    && seen_urls.insert(sc.url.clone())
                {
                    local_rows.push((
                        sc.name.clone(),
                        sc.url.clone(),
                        None,
                        AppEvent::Navigate(sc.url.clone()),
                    ));
                }
            }
        }

        if cfg.suggest_history {
            for h in history {
                if (h.title.to_lowercase().contains(&q) || h.url.to_lowercase().contains(&q))
                    && local_rows.len() < 6
                    && seen_urls.insert(h.url.clone())
                {
                    local_rows.push((
                        h.title.clone(),
                        h.url.clone(),
                        None,
                        AppEvent::Navigate(h.url.clone()),
                    ));
                }
            }
        }

        if !local_rows.is_empty() {
            let hdr = gtk::Label::new(Some("Shoclaw Suggest"));
            hdr.style_context().add_class("shoclaw-muted");
            hdr.style_context().add_class("shoclaw-suggest-section");
            hdr.set_xalign(0.0);
            hdr.set_margin_top(6);
            hdr.set_margin_bottom(2);
            hdr.set_margin_start(6);
            self.list_box.pack_start(&hdr, false, false, 0);

            for (title, url, badge, ev) in local_rows {
                let row_btn = gtk::Button::new();
                row_btn.style_context().add_class("shoclaw-menu-item");
                row_btn.set_relief(gtk::ReliefStyle::None);
                let h = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let fav = crate::ui::favicon::favicon_image(&url, 14);
                let t = gtk::Label::new(Some(&title));
                t.set_xalign(0.0);
                t.set_ellipsize(gtk::pango::EllipsizeMode::End);
                t.set_max_width_chars(34);
                h.pack_start(&fav, false, false, 0);
                h.pack_start(&t, false, false, 0);
                if let Some(b_text) = badge {
                    let b = gtk::Label::new(Some(&b_text));
                    b.style_context().add_class("shoclaw-kbd");
                    h.pack_start(&b, false, false, 2);
                }
                let dot = gtk::Label::new(Some("·"));
                dot.style_context().add_class("shoclaw-muted");
                let u = gtk::Label::new(Some(&url));
                u.style_context().add_class("shoclaw-muted");
                u.set_xalign(0.0);
                u.set_ellipsize(gtk::pango::EllipsizeMode::End);
                u.set_max_width_chars(32);
                h.pack_start(&dot, false, false, 0);
                h.pack_start(&u, true, true, 0);
                row_btn.add(&h);
                let p = self.proxy.clone();
                let pop = self.popover.clone();
                let ev_click = ev.clone();
                row_btn.connect_clicked(move |_| {
                    let _ = p.send_event(ev_click.clone());
                    pop.popdown();
                });
                self.items.borrow_mut().push((row_btn.clone(), ev));
                self.list_box.pack_start(&row_btn, false, false, 0);
                count += 1;
            }
        }

        if count > 0 {
            self.list_box.show_all();
            self.popover.popup();
        } else {
            self.popover.popdown();
        }
    }
}

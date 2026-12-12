use crate::tab::TabState;

#[derive(Debug, Clone)]
pub struct SidebarTabItem {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub state: TabState,
    pub is_pinned: bool,
    pub is_audio_playing: bool,
}

pub fn tab_indicator(state: TabState, is_audio_playing: bool) -> Option<&'static str> {
    if is_audio_playing {
        Some("audio")
    } else if state == TabState::Sleeping {
        Some("sleep")
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
pub struct NativeSidebar {
    pub root: gtk::Box,
    pinned_box: gtk::Box,
    pinned_divider: gtk::Separator,
    tabs_box: gtk::Box,
    new_tab_label: gtk::Label,
    history_label: gtk::Label,
    downloads_label: gtk::Label,
    settings_label: gtk::Label,
    current_width: std::rc::Rc<std::cell::Cell<i32>>,
    anim_gen: std::rc::Rc<std::cell::Cell<u64>>,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
}

#[cfg(target_os = "linux")]
impl NativeSidebar {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>) -> Self {
        use crate::browser::AppEvent;
        use crate::ui::icons;
        use gtk::prelude::*;
        use std::cell::Cell;
        use std::rc::Rc;

        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.style_context().add_class("shoclaw-sidebar");
        root.set_border_width(6);
        root.set_size_request(48, -1);

        let pinned_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let pinned_divider = gtk::Separator::new(gtk::Orientation::Horizontal);
        pinned_divider.style_context().add_class("shoclaw-pinned-divider");

        root.pack_start(&pinned_box, false, false, 2);
        root.pack_start(&pinned_divider, false, false, 2);

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_vexpand(true);

        let tabs_wrap = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let tabs_box = gtk::Box::new(gtk::Orientation::Vertical, 4);

        let new_tab_btn = gtk::Button::new();
        new_tab_btn.style_context().add_class("shoclaw-newtab-btn");
        new_tab_btn.set_tooltip_text(Some("New Tab (Ctrl+T)"));
        let nt_inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        nt_inner.set_halign(gtk::Align::Center);
        let nt_icon = icons::svg_image(icons::ICON_PLUS, 14);
        let new_tab_label = gtk::Label::new(Some("New Tab"));
        nt_inner.pack_start(&nt_icon, false, false, 0);
        nt_inner.pack_start(&new_tab_label, false, false, 0);
        new_tab_btn.add(&nt_inner);
        let p_new = proxy.clone();
        new_tab_btn.connect_clicked(move |_| {
            let _ = p_new.send_event(AppEvent::NewTab);
        });

        tabs_wrap.pack_start(&tabs_box, false, false, 0);
        tabs_wrap.pack_start(&new_tab_btn, false, false, 2);
        scroll.add(&tabs_wrap);
        root.pack_start(&scroll, true, true, 0);

        // Bottom utility buttons: History, Downloads, Settings
        let footer = gtk::Box::new(gtk::Orientation::Vertical, 2);

        let make_footer_btn = |svg: &str, text: &str, tooltip: &str, ev: AppEvent| {
            let btn = gtk::Button::new();
            btn.style_context().add_class("shoclaw-newtab-btn");
            btn.set_tooltip_text(Some(tooltip));
            let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            inner.set_halign(gtk::Align::Center);
            let icon = icons::svg_image(svg, 15);
            let lbl = gtk::Label::new(Some(text));
            inner.pack_start(&icon, false, false, 0);
            inner.pack_start(&lbl, false, false, 0);
            btn.add(&inner);
            let p = proxy.clone();
            btn.connect_clicked(move |_| {
                let _ = p.send_event(ev.clone());
            });
            (btn, lbl)
        };

        let (history_btn, history_label) = make_footer_btn(
            icons::ICON_HISTORY,
            "History",
            "History (Ctrl+H)",
            AppEvent::OpenHistory,
        );
        let (downloads_btn, downloads_label) = make_footer_btn(
            icons::ICON_DOWNLOAD,
            "Downloads",
            "Downloads (Ctrl+J)",
            AppEvent::OpenDownloads,
        );
        let (settings_btn, settings_label) = make_footer_btn(
            icons::ICON_SETTINGS,
            "Settings",
            "Settings (Ctrl+,)",
            AppEvent::OpenSettings,
        );

        footer.pack_start(&history_btn, false, false, 0);
        footer.pack_start(&downloads_btn, false, false, 0);
        footer.pack_start(&settings_btn, false, false, 0);
        root.pack_end(&footer, false, false, 0);

        root.show_all();
        pinned_box.set_visible(false);
        pinned_divider.set_visible(false);

        Self {
            root,
            pinned_box,
            pinned_divider,
            tabs_box,
            new_tab_label,
            history_label,
            downloads_label,
            settings_label,
            current_width: Rc::new(Cell::new(240)),
            anim_gen: Rc::new(Cell::new(0)),
            proxy,
        }
    }

    pub fn current_width(&self) -> i32 {
        self.current_width.get()
    }

    pub fn set_width_drag(&self, raw_width: i32) -> crate::config::SidebarMode {
        use crate::config::SidebarMode;
        use gtk::prelude::*;

        let w = raw_width.clamp(48, 360);
        self.current_width.set(w);
        self.root.set_visible(true);

        let mode = if w < 110 {
            SidebarMode::Compact
        } else {
            SidebarMode::Expanded
        };
        self.apply_layout_for_mode(mode);
        mode
    }

    pub fn set_mode_immediate(
        &self,
        mode: crate::config::SidebarMode,
        paned: &gtk::Paned,
        programmatic: &std::rc::Rc<std::cell::Cell<bool>>,
    ) {
        use crate::config::SidebarMode;
        use gtk::prelude::*;

        let target = match mode {
            SidebarMode::Expanded => 240,
            SidebarMode::Compact => 52,
            SidebarMode::Hidden | SidebarMode::Autohide => 0,
        };
        self.apply_layout_for_mode(mode);
        self.current_width.set(target);
        self.root.set_visible(target > 0);
        programmatic.set(true);
        paned.set_position(target);
        programmatic.set(false);
    }

    pub fn animate_to_mode(
        &self,
        mode: crate::config::SidebarMode,
        paned: &gtk::Paned,
        programmatic: &std::rc::Rc<std::cell::Cell<bool>>,
    ) {
        use crate::browser::AppEvent;
        use crate::config::SidebarMode;
        use gtk::prelude::*;
        use std::time::{Duration, Instant};

        let target_w = match mode {
            SidebarMode::Expanded => 240,
            SidebarMode::Compact => 52,
            SidebarMode::Hidden | SidebarMode::Autohide => 0,
        };

        let start_w = self.current_width.get();
        if start_w == target_w {
            self.apply_layout_for_mode(mode);
            programmatic.set(true);
            paned.set_position(target_w);
            programmatic.set(false);
            return;
        }

        if target_w > 0 {
            self.root.set_visible(true);
        }
        self.apply_layout_for_mode(mode);

        let gen = self.anim_gen.get().wrapping_add(1);
        self.anim_gen.set(gen);

        let anim_gen = self.anim_gen.clone();
        let current_width = self.current_width.clone();
        let root = self.root.clone();
        let paned_c = paned.clone();
        let prog_c = programmatic.clone();
        let proxy = self.proxy.clone();
        let started = Instant::now();
        let duration_ms = 170.0_f64;

        gtk::glib::timeout_add_local(Duration::from_millis(16), move || {
            if anim_gen.get() != gen {
                return gtk::glib::ControlFlow::Break;
            }

            let elapsed = started.elapsed().as_secs_f64() * 1000.0;
            let t = (elapsed / duration_ms).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - t).powi(3);
            let w = (start_w as f64 + (target_w - start_w) as f64 * eased).round() as i32;

            current_width.set(w);
            prog_c.set(true);
            paned_c.set_position(w);
            prog_c.set(false);
            let _ = proxy.send_event(AppEvent::SyncContentBounds(w as f64));

            if t >= 1.0 {
                if target_w == 0 {
                    root.set_visible(false);
                }
                return gtk::glib::ControlFlow::Break;
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    fn apply_layout_for_mode(&self, mode: crate::config::SidebarMode) {
        use crate::config::SidebarMode;
        use gtk::prelude::*;

        match mode {
            SidebarMode::Expanded => {
                self.root.set_border_width(8);
                self.new_tab_label.set_visible(true);
                self.history_label.set_visible(true);
                self.downloads_label.set_visible(true);
                self.settings_label.set_visible(true);
            }
            SidebarMode::Compact => {
                self.root.set_border_width(5);
                self.new_tab_label.set_visible(false);
                self.history_label.set_visible(false);
                self.downloads_label.set_visible(false);
                self.settings_label.set_visible(false);
            }
            SidebarMode::Hidden | SidebarMode::Autohide => {}
        }
    }

    fn tab_icon(url: &str, size: i32) -> gtk::Image {
        use crate::ui::{favicon, icons, theme};
        match url {
            "shoclaw://start" => theme::create_logo_image(size),
            "shoclaw://settings" => icons::svg_image(icons::ICON_SETTINGS, size),
            "shoclaw://history" => icons::svg_image(icons::ICON_HISTORY, size),
            "shoclaw://downloads" => icons::svg_image(icons::ICON_DOWNLOAD, size),
            _ => favicon::favicon_image(url, size),
        }
    }

    /// Attaches a Firefox-style right-click context menu popover to any tab button.
    fn attach_tab_context_menu(
        btn: &gtk::Button,
        tab_id: u64,
        is_pinned: bool,
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
    ) {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        let popover = gtk::Popover::new(Some(btn));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(gtk::PositionType::Right);

        let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
        menu.set_border_width(6);
        menu.set_size_request(190, -1);

        let add_item = |menu: &gtk::Box, label: &str, danger: bool, ev: AppEvent| {
            let item = gtk::Button::with_label(label);
            item.set_relief(gtk::ReliefStyle::None);
            item.style_context().add_class("shoclaw-menu-item");
            if danger {
                item.style_context().add_class("shoclaw-menu-danger");
            }
            if let Some(child) = item.child() {
                if let Ok(l) = child.downcast::<gtk::Label>() {
                    l.set_xalign(0.0);
                }
            }
            let p = proxy.clone();
            let pop = popover.clone();
            item.connect_clicked(move |_| {
                let _ = p.send_event(ev.clone());
                pop.popdown();
            });
            menu.pack_start(&item, false, false, 0);
        };

        let add_sep = |menu: &gtk::Box| {
            let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
            sep.style_context().add_class("shoclaw-divider");
            menu.pack_start(&sep, false, false, 3);
        };

        add_item(&menu, "New Tab", false, AppEvent::NewTab);
        add_sep(&menu);
        add_item(&menu, "Reload Tab", false, AppEvent::ReloadTab(tab_id));
        add_item(
            &menu,
            if is_pinned { "Unpin Tab" } else { "Pin Tab" },
            false,
            AppEvent::TogglePinTab(tab_id),
        );
        add_item(&menu, "Unload Tab (Sleep)", false, AppEvent::UnloadTab(tab_id));
        add_item(&menu, "Duplicate Tab", false, AppEvent::DuplicateTab(tab_id));
        add_sep(&menu);
        add_item(&menu, "Close Tab", true, AppEvent::CloseTab(tab_id));
        add_item(&menu, "Close Other Tabs", false, AppEvent::CloseOtherTabs(tab_id));
        add_item(&menu, "Reopen Closed Tab", false, AppEvent::ReopenClosedTab);

        menu.show_all();
        popover.add(&menu);

        btn.connect_button_press_event(move |_, event| {
            if event.button() == 3 {
                popover.popup();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }

    pub fn update_tabs(
        &self,
        tabs: &[SidebarTabItem],
        active_id: Option<u64>,
        mode: crate::config::SidebarMode,
    ) {
        use crate::browser::AppEvent;
        use crate::config::SidebarMode;
        use crate::ui::icons;
        use gtk::prelude::*;

        self.pinned_box.foreach(|c| self.pinned_box.remove(c));
        self.tabs_box.foreach(|c| self.tabs_box.remove(c));

        let is_compact = mode == SidebarMode::Compact;

        let pinned: Vec<&SidebarTabItem> = tabs.iter().filter(|t| t.is_pinned).collect();
        let regular: Vec<&SidebarTabItem> = tabs.iter().filter(|t| !t.is_pinned).collect();

        // Render pinned tabs section (pill grid in Expanded, circular icons in Compact)
        if pinned.is_empty() {
            self.pinned_box.set_visible(false);
            self.pinned_divider.set_visible(false);
        } else {
            self.pinned_box.set_visible(true);
            self.pinned_divider.set_visible(true);

            if is_compact {
                for tab in pinned {
                    let is_active = active_id == Some(tab.id);
                    let btn = gtk::Button::new();
                    btn.set_image(Some(&Self::tab_icon(&tab.url, 18)));
                    btn.set_halign(gtk::Align::Center);
                    btn.set_tooltip_text(Some(&tab.title));
                    btn.style_context().add_class("shoclaw-pinned-circle");
                    if is_active {
                        btn.style_context().add_class("shoclaw-pinned-circle-active");
                    }
                    let p_sw = self.proxy.clone();
                    let tab_id = tab.id;
                    btn.connect_clicked(move |_| {
                        let _ = p_sw.send_event(AppEvent::SwitchTab(tab_id));
                    });
                    Self::attach_tab_context_menu(&btn, tab.id, true, self.proxy.clone());
                    self.pinned_box.pack_start(&btn, false, false, 0);
                }
            } else {
                let cols = match self.current_width.get() {
                    w if w < 175 => 2,
                    w if w < 260 => 3,
                    _ => 4,
                };
                let grid = gtk::FlowBox::new();
                grid.set_selection_mode(gtk::SelectionMode::None);
                grid.set_homogeneous(true);
                grid.set_max_children_per_line(cols);
                grid.set_row_spacing(6);
                grid.set_column_spacing(6);

                for tab in pinned {
                    let is_active = active_id == Some(tab.id);
                    let btn = gtk::Button::new();
                    btn.set_image(Some(&Self::tab_icon(&tab.url, 18)));
                    btn.set_tooltip_text(Some(&tab.title));
                    btn.style_context().add_class("shoclaw-pinned-pill");
                    if is_active {
                        btn.style_context().add_class("shoclaw-pinned-pill-active");
                    }
                    let p_sw = self.proxy.clone();
                    let tab_id = tab.id;
                    btn.connect_clicked(move |_| {
                        let _ = p_sw.send_event(AppEvent::SwitchTab(tab_id));
                    });
                    Self::attach_tab_context_menu(&btn, tab.id, true, self.proxy.clone());
                    grid.insert(&btn, -1);
                }
                self.pinned_box.pack_start(&grid, false, false, 0);
            }
            self.pinned_box.show_all();
        }

        // Render regular vertical tabs
        for tab in regular {
            let is_active = active_id == Some(tab.id);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            let row_ctx = row.style_context();
            if is_active {
                row_ctx.add_class("shoclaw-tab-row-active");
            } else {
                row_ctx.add_class("shoclaw-tab-row");
            }

            if is_compact {
                row.set_halign(gtk::Align::Center);
                let btn = gtk::Button::new();
                btn.set_image(Some(&Self::tab_icon(&tab.url, 18)));
                btn.style_context().add_class("shoclaw-tab-btn");
                btn.set_relief(gtk::ReliefStyle::None);
                btn.set_tooltip_text(Some(&tab.title));
                let p_switch = self.proxy.clone();
                let tab_id = tab.id;
                btn.connect_clicked(move |_| {
                    let _ = p_switch.send_event(AppEvent::SwitchTab(tab_id));
                });
                let row_enter = row.clone();
                btn.connect_enter_notify_event(move |_, _| {
                    row_enter.style_context().add_class("is-hovered");
                    gtk::glib::Propagation::Proceed
                });
                let row_leave = row.clone();
                btn.connect_leave_notify_event(move |_, _| {
                    row_leave.style_context().remove_class("is-hovered");
                    gtk::glib::Propagation::Proceed
                });
                Self::attach_tab_context_menu(&btn, tab.id, false, self.proxy.clone());
                row.pack_start(&btn, false, false, 0);
            } else {
                let btn = gtk::Button::new();
                btn.style_context().add_class("shoclaw-tab-btn");
                btn.set_relief(gtk::ReliefStyle::None);
                btn.set_tooltip_text(Some(&tab.url));

                let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let fav = Self::tab_icon(&tab.url, 16);
                let title_lbl = gtk::Label::new(Some(&tab.title));
                title_lbl.set_xalign(0.0);
                title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                let max_chars = ((self.current_width.get() - 80) / 8).clamp(8, 36);
                title_lbl.set_max_width_chars(max_chars);
                if tab.state == TabState::Sleeping {
                    title_lbl.style_context().add_class("shoclaw-tab-sleeping");
                }
                inner.pack_start(&fav, false, false, 0);
                inner.pack_start(&title_lbl, true, true, 0);

                if let Some(kind) = tab_indicator(tab.state, tab.is_audio_playing) {
                    let svg = if kind == "audio" {
                        icons::ICON_VOLUME
                    } else {
                        icons::ICON_MOON
                    };
                    let ind = icons::svg_image(svg, 12);
                    inner.pack_end(&ind, false, false, 0);
                }

                btn.add(&inner);
                let p_switch = self.proxy.clone();
                let tab_id = tab.id;
                btn.connect_clicked(move |_| {
                    let _ = p_switch.send_event(AppEvent::SwitchTab(tab_id));
                });
                Self::attach_tab_context_menu(&btn, tab.id, false, self.proxy.clone());

                let close_btn = gtk::Button::new();
                close_btn.set_image(Some(&icons::svg_image(icons::ICON_CLOSE, 11)));
                close_btn.style_context().add_class("shoclaw-tab-close");
                close_btn.set_relief(gtk::ReliefStyle::None);
                let p_close = self.proxy.clone();
                close_btn.connect_clicked(move |_| {
                    let _ = p_close.send_event(AppEvent::CloseTab(tab_id));
                });

                let row_e1 = row.clone();
                btn.connect_enter_notify_event(move |_, _| {
                    row_e1.style_context().add_class("is-hovered");
                    gtk::glib::Propagation::Proceed
                });
                let row_l1 = row.clone();
                btn.connect_leave_notify_event(move |_, _| {
                    row_l1.style_context().remove_class("is-hovered");
                    gtk::glib::Propagation::Proceed
                });
                let row_e2 = row.clone();
                close_btn.connect_enter_notify_event(move |_, _| {
                    row_e2.style_context().add_class("is-hovered");
                    gtk::glib::Propagation::Proceed
                });
                let row_l2 = row.clone();
                close_btn.connect_leave_notify_event(move |_, _| {
                    row_l2.style_context().remove_class("is-hovered");
                    gtk::glib::Propagation::Proceed
                });

                row.pack_start(&btn, true, true, 0);
                row.pack_end(&close_btn, false, false, 0);
            }

            self.tabs_box.pack_start(&row, false, false, 0);
        }

        self.tabs_box.show_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tab_indicator() {
        assert_eq!(tab_indicator(TabState::Active, false), None);
        assert_eq!(tab_indicator(TabState::Idle, false), None);
        assert_eq!(tab_indicator(TabState::Sleeping, false), Some("sleep"));
        assert_eq!(tab_indicator(TabState::Idle, true), Some("audio"));
    }
}

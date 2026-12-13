use crate::tab::TabState;

#[cfg(target_os = "linux")]
pub type TabThumbnailMap = std::rc::Rc<
    std::cell::RefCell<std::collections::HashMap<u64, gtk::cairo::ImageSurface>>,
>;

#[derive(Debug, Clone)]
pub struct SidebarTabItem {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub state: TabState,
    pub is_pinned: bool,
    pub is_audio_playing: bool,
    pub is_muted: bool,
    pub is_loading: bool,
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
    pub root: gtk::EventBox,
    inner_box: gtk::Box,
    pinned_box: gtk::Box,
    pinned_divider: gtk::Separator,
    tabs_scroll: gtk::ScrolledWindow,
    tabs_box: gtk::Box,
    new_tab_btn: gtk::Button,
    new_tab_label: gtk::Label,
    footer_flow: gtk::FlowBox,
    bookmarks_btn: gtk::Button,
    history_btn: gtk::Button,
    passwords_btn: gtk::Button,
    downloads_btn: gtk::Button,
    settings_btn: gtk::Button,
    tools_rail_box: gtk::Box,
    rail_bookmarks_btn: gtk::Button,
    rail_history_btn: gtk::Button,
    rail_passwords_btn: gtk::Button,
    rail_downloads_btn: gtk::Button,
    rail_settings_btn: gtk::Button,
    drag_layer: gtk::Fixed,
    split_drop_hint: gtk::Box,
    thumbnails: TabThumbnailMap,
    hover_preview_enabled: std::rc::Rc<std::cell::Cell<bool>>,
    middle_click_close: std::rc::Rc<std::cell::Cell<bool>>,
    expand_on_hover: std::rc::Rc<std::cell::Cell<bool>>,
    position_right: std::rc::Rc<std::cell::Cell<bool>>,
    tools_only_mode: std::rc::Rc<std::cell::Cell<bool>>,
    current_width: std::rc::Rc<std::cell::Cell<i32>>,
    last_mode: std::rc::Rc<std::cell::Cell<crate::config::SidebarMode>>,
    anim_gen: std::rc::Rc<std::cell::Cell<u64>>,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
}

#[cfg(target_os = "linux")]
impl NativeSidebar {
    pub fn new(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        drag_layer: gtk::Fixed,
        split_drop_hint: gtk::Box,
        thumbnails: TabThumbnailMap,
    ) -> Self {
        use crate::browser::AppEvent;
        use crate::ui::icons;
        use gtk::prelude::*;
        use std::cell::Cell;
        use std::rc::Rc;

        let root = gtk::EventBox::new();
        root.set_visible_window(true);
        root.add_events(
            gtk::gdk::EventMask::ENTER_NOTIFY_MASK | gtk::gdk::EventMask::LEAVE_NOTIFY_MASK,
        );
        root.style_context().add_class("shoclaw-sidebar");
        root.set_size_request(48, -1);

        let inner_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        inner_box.set_border_width(6);

        let pinned_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let pinned_divider = gtk::Separator::new(gtk::Orientation::Horizontal);
        pinned_divider.style_context().add_class("shoclaw-pinned-divider");

        inner_box.pack_start(&pinned_box, false, false, 2);
        inner_box.pack_start(&pinned_divider, false, false, 2);

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_overlay_scrolling(true);
        scroll.style_context().add_class("shoclaw-clean-scroll");
        scroll.set_vexpand(true);

        let tabs_wrap = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let tabs_box = gtk::Box::new(gtk::Orientation::Vertical, 4);

        let new_tab_btn = gtk::Button::new();
        new_tab_btn.style_context().add_class("shoclaw-newtab-btn");
        new_tab_btn.set_tooltip_text(Some("New Tab (Ctrl+T)"));
        let nt_inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        nt_inner.set_halign(gtk::Align::Center);
        let nt_icon = icons::svg_image_colored(icons::ICON_PLUS, 14, "#fb923c");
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
        inner_box.pack_start(&scroll, true, true, 0);

        // Tools-only vertical icon rail used when in Horizontal Tabs mode
        let tools_rail_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        tools_rail_box.set_vexpand(true);
        tools_rail_box.set_halign(gtk::Align::Center);
        tools_rail_box.set_no_show_all(true);

        let make_rail_btn = |svg: &str, tooltip: &str, ev: AppEvent| {
            let btn = gtk::Button::new();
            btn.style_context().add_class("shoclaw-icon-btn");
            btn.set_tooltip_text(Some(tooltip));
            btn.set_image(Some(&icons::svg_image_colored(svg, 15, "#fb923c")));
            btn.set_size_request(34, 34);
            btn.set_halign(gtk::Align::Center);
            let p = proxy.clone();
            btn.connect_clicked(move |_| {
                let _ = p.send_event(ev.clone());
            });
            btn
        };

        let rail_top_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        rail_top_box.set_halign(gtk::Align::Center);
        let rail_bookmarks_btn = make_rail_btn(
            icons::ICON_STAR,
            "Bookmarks (Ctrl+Shift+O)",
            AppEvent::OpenBookmarks,
        );
        let rail_history_btn = make_rail_btn(
            icons::ICON_HISTORY,
            "History (Ctrl+H)",
            AppEvent::OpenHistory,
        );
        let rail_passwords_btn = make_rail_btn(
            icons::ICON_KEY,
            "Passwords",
            AppEvent::OpenPasswords,
        );
        let rail_downloads_btn = make_rail_btn(
            icons::ICON_DOWNLOAD,
            "Downloads (Ctrl+J)",
            AppEvent::OpenDownloads,
        );
        rail_top_box.pack_start(&rail_bookmarks_btn, false, false, 0);
        rail_top_box.pack_start(&rail_history_btn, false, false, 0);
        rail_top_box.pack_start(&rail_passwords_btn, false, false, 0);
        rail_top_box.pack_start(&rail_downloads_btn, false, false, 0);
        rail_top_box.show_all();

        let rail_settings_btn = make_rail_btn(
            icons::ICON_SETTINGS,
            "Customize sidebar",
            AppEvent::ToggleCustomizeSidebar,
        );
        rail_settings_btn.show();

        tools_rail_box.pack_start(&rail_top_box, false, false, 2);
        tools_rail_box.pack_end(&rail_settings_btn, false, false, 2);
        tools_rail_box.set_visible(false);
        inner_box.pack_start(&tools_rail_box, true, true, 0);

        // Bottom icon-only utility bar (auto-wraps in compact mode)
        let footer = gtk::FlowBox::new();
        footer.set_selection_mode(gtk::SelectionMode::None);
        footer.set_homogeneous(true);
        footer.set_column_spacing(2);
        footer.set_row_spacing(4);
        footer.set_max_children_per_line(5);
        footer.set_min_children_per_line(1);
        footer.set_halign(gtk::Align::Fill);

        let make_footer_btn = |svg: &str, tooltip: &str, ev: AppEvent| {
            let btn = gtk::Button::new();
            btn.style_context().add_class("shoclaw-icon-btn");
            btn.set_tooltip_text(Some(tooltip));
            btn.set_image(Some(&icons::svg_image_colored(svg, 15, "#fb923c")));
            btn.set_halign(gtk::Align::Center);
            let p = proxy.clone();
            btn.connect_clicked(move |_| {
                let _ = p.send_event(ev.clone());
            });
            btn
        };

        let bookmarks_btn = make_footer_btn(
            icons::ICON_STAR,
            "Bookmarks (Ctrl+Shift+O)",
            AppEvent::OpenBookmarks,
        );
        let history_btn = make_footer_btn(
            icons::ICON_HISTORY,
            "History (Ctrl+H)",
            AppEvent::OpenHistory,
        );
        let passwords_btn = make_footer_btn(
            icons::ICON_KEY,
            "Passwords",
            AppEvent::OpenPasswords,
        );
        let downloads_btn = make_footer_btn(
            icons::ICON_DOWNLOAD,
            "Downloads (Ctrl+J)",
            AppEvent::OpenDownloads,
        );
        let settings_btn = make_footer_btn(
            icons::ICON_SETTINGS,
            "Customize sidebar",
            AppEvent::ToggleCustomizeSidebar,
        );

        footer.add(&bookmarks_btn);
        footer.add(&history_btn);
        footer.add(&passwords_btn);
        footer.add(&downloads_btn);
        footer.add(&settings_btn);
        inner_box.pack_end(&footer, false, false, 2);

        root.add(&inner_box);
        root.show_all();
        pinned_box.set_visible(false);
        pinned_divider.set_visible(false);

        let expand_on_hover = Rc::new(Cell::new(false));
        let position_right = Rc::new(Cell::new(false));
        let hover_gen = Rc::new(Cell::new(0_u64));
        {
            let eoh = expand_on_hover.clone();
            let hg = hover_gen.clone();
            let p_in = proxy.clone();
            root.connect_enter_notify_event(move |_, ev| {
                if eoh.get() && ev.detail() != gtk::gdk::NotifyType::Inferior {
                    hg.set(hg.get().wrapping_add(1));
                    let _ = p_in.send_event(AppEvent::SidebarHoverChanged(true));
                }
                gtk::glib::Propagation::Proceed
            });
            let eoh_out = expand_on_hover.clone();
            let hg_out = hover_gen;
            let p_out = proxy.clone();
            root.connect_leave_notify_event(move |_, ev| {
                if eoh_out.get() && ev.detail() != gtk::gdk::NotifyType::Inferior {
                    let g = hg_out.get().wrapping_add(1);
                    hg_out.set(g);
                    let hg_c = hg_out.clone();
                    let p_c = p_out.clone();
                    gtk::glib::timeout_add_local_once(
                        std::time::Duration::from_millis(160),
                        move || {
                            if hg_c.get() == g {
                                let _ = p_c.send_event(AppEvent::SidebarHoverChanged(false));
                            }
                        },
                    );
                }
                gtk::glib::Propagation::Proceed
            });
        }

        Self {
            root,
            inner_box,
            pinned_box,
            pinned_divider,
            tabs_scroll: scroll,
            tabs_box,
            new_tab_btn,
            new_tab_label,
            footer_flow: footer,
            bookmarks_btn,
            history_btn,
            passwords_btn,
            downloads_btn,
            settings_btn,
            tools_rail_box,
            rail_bookmarks_btn,
            rail_history_btn,
            rail_passwords_btn,
            rail_downloads_btn,
            rail_settings_btn,
            drag_layer,
            split_drop_hint,
            thumbnails,
            hover_preview_enabled: Rc::new(Cell::new(true)),
            middle_click_close: Rc::new(Cell::new(true)),
            expand_on_hover,
            position_right,
            tools_only_mode: Rc::new(Cell::new(false)),
            current_width: Rc::new(Cell::new(240)),
            last_mode: Rc::new(Cell::new(crate::config::SidebarMode::Expanded)),
            anim_gen: Rc::new(Cell::new(0)),
            proxy,
        }
    }

    pub fn set_middle_click_close(&self, enabled: bool) {
        self.middle_click_close.set(enabled);
    }

    pub fn set_hover_preview_enabled(&self, enabled: bool) {
        self.hover_preview_enabled.set(enabled);
    }

    pub fn set_tools_only_mode(&self, tools_only: bool) {
        use gtk::prelude::*;
        self.tools_only_mode.set(tools_only);
        if tools_only {
            self.pinned_box.set_visible(false);
            self.pinned_divider.set_visible(false);
            self.tabs_scroll.set_visible(false);
            self.footer_flow.set_visible(false);
            self.inner_box.set_border_width(6);
            self.tools_rail_box.set_visible(true);
        } else {
            self.tools_rail_box.set_visible(false);
            self.tabs_scroll.set_visible(true);
            self.footer_flow.set_visible(true);
        }
    }

    pub fn apply_sidebar_config(&self, cfg: &crate::config::SidebarConfig) {
        use gtk::prelude::*;
        self.expand_on_hover.set(cfg.expand_on_hover);
        self.position_right.set(cfg.position_right);

        let ctx = self.root.style_context();
        if cfg.position_right {
            ctx.add_class("shoclaw-sidebar-right");
        } else {
            ctx.remove_class("shoclaw-sidebar-right");
        }

        let set_btn_vis = |btn: &gtk::Button, rail: &gtk::Button, vis: bool| {
            btn.set_visible(vis);
            if let Some(parent) = btn.parent() {
                parent.set_visible(vis);
            }
            rail.set_visible(vis);
        };
        set_btn_vis(&self.bookmarks_btn, &self.rail_bookmarks_btn, cfg.show_bookmarks);
        set_btn_vis(&self.history_btn, &self.rail_history_btn, cfg.show_history);
        set_btn_vis(&self.passwords_btn, &self.rail_passwords_btn, cfg.show_passwords);
        set_btn_vis(&self.downloads_btn, &self.rail_downloads_btn, cfg.show_downloads);
    }

    fn set_pair_active(btn: &gtk::Button, rail: &gtk::Button, active: bool) {
        use gtk::prelude::*;
        for w in [btn, rail] {
            if active {
                w.style_context().add_class("shoclaw-footer-active");
            } else {
                w.style_context().remove_class("shoclaw-footer-active");
            }
        }
    }

    pub fn set_customize_active(&self, active: bool) {
        Self::set_pair_active(&self.settings_btn, &self.rail_settings_btn, active);
    }

    pub fn set_bookmarks_active(&self, active: bool) {
        Self::set_pair_active(&self.bookmarks_btn, &self.rail_bookmarks_btn, active);
    }

    pub fn set_history_active(&self, active: bool) {
        Self::set_pair_active(&self.history_btn, &self.rail_history_btn, active);
    }

    pub fn set_passwords_active(&self, active: bool) {
        Self::set_pair_active(&self.passwords_btn, &self.rail_passwords_btn, active);
    }

    pub fn current_width(&self) -> i32 {
        self.current_width.get()
    }

    pub fn set_width_drag(&self, raw_width: i32) -> crate::config::SidebarMode {
        use crate::config::SidebarMode;
        use gtk::prelude::*;

        let w = raw_width.clamp(48, 360);
        self.current_width.set(w);
        if !self.root.is_visible() {
            self.root.set_visible(true);
        }

        let mode = if w < 110 {
            SidebarMode::Compact
        } else {
            SidebarMode::Expanded
        };
        if self.last_mode.get() != mode {
            self.last_mode.set(mode);
            self.apply_layout_for_mode(mode);
        }
        mode
    }

    pub fn set_width_immediate(
        &self,
        target: i32,
        paned: &gtk::Paned,
        programmatic: &std::rc::Rc<std::cell::Cell<bool>>,
    ) {
        use gtk::prelude::*;
        self.anim_gen.set(self.anim_gen.get().wrapping_add(1));
        self.current_width.set(target);
        self.root.set_visible(target > 0);
        let pos = if self.position_right.get() {
            let total = paned.allocated_width().max(640);
            (total - target).max(0)
        } else {
            target
        };
        programmatic.set(true);
        paned.set_position(pos);
        programmatic.set(false);
    }

    pub fn set_mode_immediate(
        &self,
        mode: crate::config::SidebarMode,
        paned: &gtk::Paned,
        programmatic: &std::rc::Rc<std::cell::Cell<bool>>,
    ) {
        use crate::config::SidebarMode;

        let target = match mode {
            SidebarMode::Expanded => 240,
            SidebarMode::Compact => 52,
            SidebarMode::Hidden | SidebarMode::Autohide => 0,
        };
        self.last_mode.set(mode);
        self.apply_layout_for_mode(mode);
        self.set_width_immediate(target, paned, programmatic);
    }

    pub fn animate_to_width(
        &self,
        target_w: i32,
        paned: &gtk::Paned,
        programmatic: &std::rc::Rc<std::cell::Cell<bool>>,
    ) {
        use gtk::prelude::*;
        use std::time::Instant;

        let pos_right = self.position_right.get();
        let start_w = self.current_width.get();
        if start_w == target_w {
            self.root.set_visible(target_w > 0);
            let pos = if pos_right {
                let total = paned.allocated_width().max(640);
                (total - target_w).max(0)
            } else {
                target_w
            };
            programmatic.set(true);
            paned.set_position(pos);
            programmatic.set(false);
            return;
        }

        if target_w > 0 {
            self.root.set_visible(true);
        }

        let gen = self.anim_gen.get().wrapping_add(1);
        self.anim_gen.set(gen);

        let anim_gen = self.anim_gen.clone();
        let current_width = self.current_width.clone();
        let root = self.root.clone();
        let prog_c = programmatic.clone();
        let started = Instant::now();
        let duration_ms = 220.0_f64;

        paned.add_tick_callback(move |paned_c, _clock| {
            if anim_gen.get() != gen {
                return gtk::glib::ControlFlow::Break;
            }

            let elapsed = started.elapsed().as_secs_f64() * 1000.0;
            let t = (elapsed / duration_ms).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - t).powi(4);
            let w = (start_w as f64 + (target_w - start_w) as f64 * eased).round() as i32;

            if current_width.get() != w {
                current_width.set(w);
                let paned_pos = if pos_right {
                    let total = paned_c.allocated_width().max(640);
                    (total - w).max(0)
                } else {
                    w
                };
                prog_c.set(true);
                paned_c.set_position(paned_pos);
                prog_c.set(false);
            }

            if t >= 1.0 {
                if target_w == 0 {
                    root.set_visible(false);
                }
                return gtk::glib::ControlFlow::Break;
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    pub fn animate_to_mode(
        &self,
        mode: crate::config::SidebarMode,
        paned: &gtk::Paned,
        programmatic: &std::rc::Rc<std::cell::Cell<bool>>,
    ) {
        use crate::config::SidebarMode;

        let target_w = match mode {
            SidebarMode::Expanded => 240,
            SidebarMode::Compact => 52,
            SidebarMode::Hidden | SidebarMode::Autohide => 0,
        };
        self.last_mode.set(mode);
        self.apply_layout_for_mode(mode);
        self.animate_to_width(target_w, paned, programmatic);
    }

    fn apply_layout_for_mode(&self, mode: crate::config::SidebarMode) {
        use crate::config::SidebarMode;
        use gtk::prelude::*;

        match mode {
            SidebarMode::Expanded => {
                self.inner_box.set_border_width(8);
                self.new_tab_label.set_visible(true);
                self.new_tab_btn.set_halign(gtk::Align::Fill);
            }
            SidebarMode::Compact => {
                self.inner_box.set_border_width(5);
                self.new_tab_label.set_visible(false);
                self.new_tab_btn.set_halign(gtk::Align::Center);
            }
            SidebarMode::Hidden | SidebarMode::Autohide => {}
        }
    }

    fn tab_icon(url: &str, size: i32) -> gtk::Image {
        use crate::ui::{favicon, icons, theme};
        match url {
            "shoclaw://start" => theme::create_logo_image((size + 2).min(20)),
            "shoclaw://settings" => icons::svg_image_colored(icons::ICON_SETTINGS, size, "#fb923c"),
            "shoclaw://history" => icons::svg_image_colored(icons::ICON_HISTORY, size, "#fb923c"),
            "shoclaw://downloads" => icons::svg_image_colored(icons::ICON_DOWNLOAD, size, "#fb923c"),
            "shoclaw://bookmarks" => icons::svg_image_colored(icons::ICON_STAR_FILLED, size, "#fb923c"),
            _ => favicon::favicon_image(url, size),
        }
    }

    fn build_thumbnail_preview(
        thumb: Option<gtk::cairo::ImageSurface>,
        w: i32,
        h: i32,
        is_sleeping: bool,
    ) -> Option<gtk::Widget> {
        use gtk::prelude::*;
        if let Some(surface) = thumb {
            let area = gtk::DrawingArea::new();
            area.set_size_request(w, h);
            area.connect_draw(move |da, cr| {
                let aw = da.allocated_width().max(1) as f64;
                let ah = da.allocated_height().max(1) as f64;
                let sw = surface.width().max(1) as f64;
                let sh = surface.height().max(1) as f64;
                let r = 6.0_f64;
                cr.new_sub_path();
                cr.arc(aw - r, r, r, -std::f64::consts::FRAC_PI_2, 0.0);
                cr.arc(aw - r, ah - r, r, 0.0, std::f64::consts::FRAC_PI_2);
                cr.arc(r, ah - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
                cr.arc(r, r, r, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
                cr.close_path();
                cr.clip();
                let scale = (aw / sw).max(ah / sh);
                cr.scale(scale, scale);
                let _ = cr.set_source_surface(&surface, 0.0, 0.0);
                let _ = cr.paint();
                gtk::glib::Propagation::Stop
            });
            return Some(area.upcast());
        }
        if is_sleeping {
            let lbl = gtk::Label::new(Some("Sleeping • ~0 MB RAM"));
            lbl.style_context().add_class("shoclaw-muted");
            lbl.set_xalign(0.0);
            return Some(lbl.upcast());
        }
        None
    }

    fn attach_tab_hover_preview(
        btn: &gtk::Button,
        tab: &SidebarTabItem,
        thumbnails: TabThumbnailMap,
        hover_enabled: std::rc::Rc<std::cell::Cell<bool>>,
        position: gtk::PositionType,
        is_dragging: std::rc::Rc<std::cell::Cell<bool>>,
    ) {
        use gtk::prelude::*;
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;

        let popover = gtk::Popover::new(Some(btn));
        popover.style_context().add_class("shoclaw-popover");
        popover.set_position(position);
        popover.set_modal(false);

        let hovered = Rc::new(Cell::new(false));
        let timer_id: Rc<RefCell<Option<gtk::glib::SourceId>>> = Rc::new(RefCell::new(None));
        let tab_id = tab.id;
        let title = tab.title.clone();
        let url = tab.url.clone();
        let is_sleeping = tab.state == TabState::Sleeping;

        {
            let hov = hovered.clone();
            let tid = timer_id.clone();
            let pop = popover.clone();
            let thumbs = thumbnails;
            let en = hover_enabled;
            let drag = is_dragging;
            btn.connect_enter_notify_event(move |_, _| {
                if !en.get() || drag.get() {
                    return gtk::glib::Propagation::Proceed;
                }
                hov.set(true);
                if let Some(old) = tid.borrow_mut().take() {
                    old.remove();
                }
                let hov2 = hov.clone();
                let pop2 = pop.clone();
                let thumbs2 = thumbs.clone();
                let drag2 = drag.clone();
                let t_ref = tid.clone();
                let t_title = title.clone();
                let t_url = url.clone();
                let src = gtk::glib::timeout_add_local_once(
                    std::time::Duration::from_millis(340),
                    move || {
                        *t_ref.borrow_mut() = None;
                        if !hov2.get() || drag2.get() {
                            return;
                        }
                        pop2.foreach(|c| pop2.remove(c));
                        let box_v = gtk::Box::new(gtk::Orientation::Vertical, 6);
                        box_v.style_context().add_class("shoclaw-preview-card");
                        box_v.set_size_request(220, -1);

                        let tl = gtk::Label::new(Some(&t_title));
                        tl.set_xalign(0.0);
                        tl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                        tl.set_max_width_chars(28);
                        tl.style_context().add_class("shoclaw-settings-section");

                        let domain = crate::filter::extract_host_lower(&t_url)
                            .unwrap_or_else(|| t_url.clone());
                        let ul = gtk::Label::new(Some(&domain));
                        ul.style_context().add_class("shoclaw-muted");
                        ul.set_xalign(0.0);
                        ul.set_ellipsize(gtk::pango::EllipsizeMode::End);
                        ul.set_max_width_chars(30);

                        box_v.pack_start(&tl, false, false, 0);
                        box_v.pack_start(&ul, false, false, 0);
                        let thumb = thumbs2.borrow().get(&tab_id).cloned();
                        if let Some(prev) = Self::build_thumbnail_preview(thumb, 210, 118, is_sleeping) {
                            box_v.pack_start(&prev, false, false, 2);
                        }
                        box_v.show_all();
                        pop2.add(&box_v);
                        pop2.popup();
                    },
                );
                *tid.borrow_mut() = Some(src);
                gtk::glib::Propagation::Proceed
            });
        }

        let cancel_fn = {
            let hov = hovered;
            let tid = timer_id;
            let pop = popover;
            move || {
                hov.set(false);
                if let Some(old) = tid.borrow_mut().take() {
                    old.remove();
                }
                pop.popdown();
            }
        };

        let c_leave = cancel_fn.clone();
        btn.connect_leave_notify_event(move |_, _| {
            c_leave();
            gtk::glib::Propagation::Proceed
        });
        btn.connect_button_press_event(move |_, _| {
            cancel_fn();
            gtk::glib::Propagation::Proceed
        });
    }

    fn loading_spinner(size: i32) -> gtk::Widget {
        use gtk::prelude::*;
        use std::f64::consts::PI;
        use std::sync::OnceLock;
        use std::time::{Duration, Instant};

        static SPINNER_EPOCH: OnceLock<Instant> = OnceLock::new();
        let epoch = *SPINNER_EPOCH.get_or_init(Instant::now);

        let area = gtk::DrawingArea::new();
        area.set_size_request(size, size);
        area.set_halign(gtk::Align::Center);
        area.set_valign(gtk::Align::Center);

        area.connect_draw(move |w, cr| {
            let aw = w.allocated_width().max(1) as f64;
            let ah = w.allocated_height().max(1) as f64;
            let cx = aw / 2.0;
            let cy = ah / 2.0;
            let r = (aw.min(ah) / 2.0 - 2.0).max(3.0);
            let angle = (epoch.elapsed().as_secs_f64() * 5.2) % (2.0 * PI);

            // Subtle dark ember track
            cr.set_line_width(1.8);
            cr.set_source_rgba(0.976, 0.451, 0.086, 0.22);
            cr.arc(cx, cy, r, 0.0, 2.0 * PI);
            let _ = cr.stroke();

            // Rotating Ember Orange arc
            cr.set_line_cap(gtk::cairo::LineCap::Round);
            cr.set_line_width(2.0);
            cr.set_source_rgba(0.984, 0.573, 0.235, 0.96);
            cr.arc(cx, cy, r, angle, angle + PI * 1.15);
            let _ = cr.stroke();

            // Bright ember dot at the leading tip
            let tip_a = angle + PI * 1.15;
            let tx = cx + r * tip_a.cos();
            let ty = cy + r * tip_a.sin();
            cr.set_source_rgba(1.0, 0.929, 0.835, 1.0);
            cr.arc(tx, ty, 1.6, 0.0, 2.0 * PI);
            let _ = cr.fill();

            gtk::glib::Propagation::Stop
        });

        let weak_area = area.downgrade();
        gtk::glib::timeout_add_local(Duration::from_millis(20), move || {
            let Some(w) = weak_area.upgrade() else {
                return gtk::glib::ControlFlow::Break;
            };
            if w.parent().is_none() {
                return gtk::glib::ControlFlow::Break;
            }
            w.queue_draw();
            gtk::glib::ControlFlow::Continue
        });

        area.upcast()
    }

    fn audio_badge_button(
        tab_id: u64,
        is_muted: bool,
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        floating: bool,
    ) -> gtk::Button {
        use crate::browser::AppEvent;
        use crate::ui::icons;
        use gtk::prelude::*;

        let btn = gtk::Button::new();
        btn.set_relief(gtk::ReliefStyle::None);
        btn.style_context().add_class(if floating {
            "shoclaw-audio-badge"
        } else {
            "shoclaw-icon-btn"
        });
        if is_muted {
            btn.style_context().add_class("shoclaw-audio-badge-muted");
            btn.set_image(Some(&icons::svg_image(icons::ICON_VOLUME_MUTED, if floating { 10 } else { 12 })));
            btn.set_tooltip_text(Some("Unmute Tab"));
        } else {
            btn.set_image(Some(&icons::svg_image(icons::ICON_VOLUME, if floating { 10 } else { 12 })));
            btn.set_tooltip_text(Some("Mute Tab"));
        }
        if floating {
            btn.set_halign(gtk::Align::End);
            btn.set_valign(gtk::Align::End);
        } else {
            btn.set_valign(gtk::Align::Center);
        }
        btn.connect_clicked(move |_| {
            let _ = proxy.send_event(AppEvent::ToggleMuteTab(tab_id));
        });
        btn
    }

    fn tab_visual(url: &str, is_loading: bool, size: i32) -> gtk::Widget {
        use gtk::prelude::*;
        let w: gtk::Widget = if is_loading {
            Self::loading_spinner(size)
        } else {
            Self::tab_icon(url, size).upcast()
        };
        w.set_halign(gtk::Align::Center);
        w.set_valign(gtk::Align::Center);
        w
    }

    /// Attaches a Firefox-style right-click context menu popover to any tab button.
    fn attach_tab_context_menu_with_flag(
        btn: &gtk::Button,
        tab_id: u64,
        is_pinned: bool,
        middle_click_close: bool,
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
        add_item(
            &menu,
            "Split View with This Tab",
            false,
            AppEvent::OpenInSplitView(tab_id),
        );
        add_item(&menu, "Unload Tab (Sleep)", false, AppEvent::UnloadTab(tab_id));
        add_item(&menu, "Duplicate Tab", false, AppEvent::DuplicateTab(tab_id));
        add_sep(&menu);
        add_item(&menu, "Close Tab", true, AppEvent::CloseTab(tab_id));
        add_item(&menu, "Close Other Tabs", false, AppEvent::CloseOtherTabs(tab_id));
        add_item(&menu, "Reopen Closed Tab", false, AppEvent::ReopenClosedTab);

        menu.show_all();
        popover.add(&menu);

        let p_mid = proxy;
        let mid_enabled = std::rc::Rc::new(std::cell::Cell::new(middle_click_close));
        btn.connect_button_press_event(move |_, event| {
            if event.button() == 3 {
                popover.popup();
                return gtk::glib::Propagation::Stop;
            }
            if event.button() == 2 && !is_pinned && mid_enabled.get() {
                let _ = p_mid.send_event(AppEvent::CloseTab(tab_id));
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }

    /// True Firefox-style live in-place tab dragging using a full unclipped ghost + mini
    /// preview floating in `drag_layer` (`gtk::Fixed`), real-time `reorder_child` sibling shifting,
    /// and viewport drag-out Split View detection.
    #[allow(clippy::too_many_arguments)]
    fn attach_live_tab_drag(
        btn: &gtk::Button,
        slot_widget: gtk::Widget,
        container_box: Option<gtk::Box>,
        tab: &SidebarTabItem,
        is_compact: bool,
        initial_index: usize,
        sidebar_width: std::rc::Rc<std::cell::Cell<i32>>,
        drag_layer: gtk::Fixed,
        split_drop_hint: gtk::Box,
        thumbnails: TabThumbnailMap,
        suppress_click: std::rc::Rc<std::cell::Cell<bool>>,
        is_dragging_flag: std::rc::Rc<std::cell::Cell<bool>>,
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
    ) {
        use crate::browser::AppEvent;
        use gtk::prelude::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        btn.add_events(
            gtk::gdk::EventMask::BUTTON_PRESS_MASK
                | gtk::gdk::EventMask::BUTTON_RELEASE_MASK
                | gtk::gdk::EventMask::POINTER_MOTION_MASK,
        );

        #[derive(Clone)]
        struct DragState {
            active: bool,
            started_drag: bool,
            split_zone: bool,
            start_lx: i32,
            start_ly: i32,
            grab_dx: i32,
            grab_dy: i32,
            start_layer_x: i32,
            start_layer_y: i32,
            target_index: usize,
            ghost: Option<gtk::Box>,
        }

        let state = Rc::new(RefCell::new(DragState {
            active: false,
            started_drag: false,
            split_zone: false,
            start_lx: 0,
            start_ly: 0,
            grab_dx: 16,
            grab_dy: 16,
            start_layer_x: 0,
            start_layer_y: 0,
            target_index: initial_index,
            ghost: None,
        }));

        let tab_id = tab.id;
        let is_pinned = tab.is_pinned;
        let is_sleeping = tab.state == TabState::Sleeping;
        let tab_title = tab.title.clone();
        let tab_url = tab.url.clone();
        let tab_loading = tab.is_loading;

        {
            let st = state.clone();
            let dl = drag_layer.clone();
            let slot = slot_widget.clone();
            btn.connect_button_press_event(move |w, ev| {
                if ev.button() != 1 {
                    return gtk::glib::Propagation::Proceed;
                }
                let (px, py) = ev.position();
                let (lx, ly) = w
                    .translate_coordinates(&dl, px.round() as i32, py.round() as i32)
                    .unwrap_or((16, 16));
                let (sx, sy) = slot.translate_coordinates(&dl, 0, 0).unwrap_or((8, 8));
                let mut s = st.borrow_mut();
                s.active = true;
                s.started_drag = false;
                s.split_zone = false;
                s.start_lx = lx;
                s.start_ly = ly;
                s.grab_dx = (lx - sx).max(8);
                s.grab_dy = (ly - sy).max(8);
                s.start_layer_x = sx;
                s.start_layer_y = sy;
                s.target_index = initial_index;
                gtk::glib::Propagation::Proceed
            });
        }

        {
            let st = state.clone();
            let dl = drag_layer.clone();
            let sh = split_drop_hint.clone();
            let slot = slot_widget.clone();
            let cbox = container_box;
            let sup = suppress_click.clone();
            let idf = is_dragging_flag.clone();
            let sw = sidebar_width;
            let thumbs = thumbnails;
            btn.connect_motion_notify_event(move |w, ev| {
                let mut s = st.borrow_mut();
                if !s.active {
                    return gtk::glib::Propagation::Proceed;
                }
                let (px, py) = ev.position();
                let (cur_lx, cur_ly) = w
                    .translate_coordinates(&dl, px.round() as i32, py.round() as i32)
                    .unwrap_or((s.start_lx, s.start_ly));
                let dx = (cur_lx - s.start_lx) as f64;
                let dy = (cur_ly - s.start_ly) as f64;
                if !s.started_drag {
                    if (dx * dx + dy * dy).sqrt() < 6.0 {
                        return gtk::glib::Propagation::Proceed;
                    }
                    s.started_drag = true;
                    sup.set(true);
                    idf.set(true);
                    slot.set_opacity(0.0);

                    let aw = slot.allocated_width().max(42);
                    let ah = slot.allocated_height().max(32);
                    let ghost = gtk::Box::new(gtk::Orientation::Vertical, 6);
                    let thumb = thumbs.borrow().get(&tab_id).cloned();
                    let header_w = if is_compact || is_pinned {
                        aw.max(42)
                    } else {
                        aw.max(150)
                    };

                    let head_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                    head_row.style_context().add_class("shoclaw-drag-ghost");
                    head_row.set_size_request(header_w, ah);
                    head_row.set_halign(gtk::Align::Start);
                    let icon = Self::tab_visual(&tab_url, tab_loading, 16);
                    if is_compact || is_pinned {
                        icon.set_halign(gtk::Align::Center);
                        icon.set_valign(gtk::Align::Center);
                        head_row.pack_start(&icon, true, true, 0);
                    } else {
                        head_row.pack_start(&icon, false, false, 0);
                        let lbl = gtk::Label::new(Some(&tab_title));
                        lbl.set_xalign(0.0);
                        lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                        lbl.set_max_width_chars(22);
                        head_row.pack_start(&lbl, true, true, 0);
                    }
                    ghost.pack_start(&head_row, false, false, 0);
                    if let Some(prev) = Self::build_thumbnail_preview(thumb, 174, 98, is_sleeping) {
                        let prev_float = gtk::Box::new(gtk::Orientation::Vertical, 0);
                        prev_float.style_context().add_class("shoclaw-drag-preview-float");
                        prev_float.set_halign(gtk::Align::Start);
                        prev_float.pack_start(&prev, false, false, 0);
                        ghost.pack_start(&prev_float, false, false, 0);
                    }

                    dl.put(&ghost, s.start_layer_x, s.start_layer_y);
                    ghost.show_all();
                    s.ghost = Some(ghost);
                }

                let gx = (cur_lx - s.grab_dx).max(0);
                let gy = (cur_ly - s.grab_dy).max(0);
                if let Some(ref g) = s.ghost {
                    dl.move_(g, gx, gy);
                }

                let sb_w = sw.get();
                if !is_pinned && cur_lx > sb_w + 48 {
                    s.split_zone = true;
                    sh.set_visible(true);
                } else {
                    s.split_zone = false;
                    sh.set_visible(false);
                    if let Some(ref box_c) = cbox {
                        let (_, cy) = box_c.translate_coordinates(&dl, 0, 0).unwrap_or((0, 0));
                        let pointer_in_box = cur_ly - cy;
                        let mut new_idx = 0usize;
                        for child in box_c.children() {
                            if child == slot {
                                continue;
                            }
                            let a = child.allocation();
                            let mid_y = a.y() + a.height() / 2;
                            if mid_y < pointer_in_box {
                                new_idx += 1;
                            }
                        }
                        if new_idx != s.target_index {
                            s.target_index = new_idx;
                            box_c.reorder_child(&slot, new_idx as i32);
                        }
                    }
                }
                gtk::glib::Propagation::Proceed
            });
        }

        {
            let st = state.clone();
            let dl = drag_layer.clone();
            let sh = split_drop_hint.clone();
            let slot = slot_widget.clone();
            let idf = is_dragging_flag.clone();
            btn.connect_grab_broken_event(move |_, _| {
                let mut s = st.borrow_mut();
                if let Some(g) = s.ghost.take() {
                    dl.remove(&g);
                }
                s.active = false;
                s.started_drag = false;
                s.split_zone = false;
                idf.set(false);
                sh.set_visible(false);
                slot.set_opacity(1.0);
                gtk::glib::Propagation::Proceed
            });
        }

        {
            let st = state;
            let dl = drag_layer;
            let sh = split_drop_hint;
            let slot = slot_widget;
            let idf = is_dragging_flag;
            let p_done = proxy;
            btn.connect_button_release_event(move |_, ev| {
                if ev.button() != 1 {
                    return gtk::glib::Propagation::Proceed;
                }
                let (was_drag, in_split, final_idx, ghost_opt) = {
                    let mut s = st.borrow_mut();
                    let wd = s.started_drag;
                    let spl = s.split_zone;
                    let ti = s.target_index;
                    let gh = s.ghost.take();
                    s.active = false;
                    s.started_drag = false;
                    s.split_zone = false;
                    (wd, spl, ti, gh)
                };
                if let Some(g) = ghost_opt {
                    dl.remove(&g);
                }
                idf.set(false);
                sh.set_visible(false);
                slot.set_opacity(1.0);

                if was_drag {
                    if in_split && !is_pinned {
                        let _ = p_done.send_event(AppEvent::OpenInSplitView(tab_id));
                    } else if final_idx != initial_index {
                        let _ = p_done.send_event(AppEvent::MoveTabToSlot {
                            tab_id,
                            is_pinned,
                            target_index: final_idx,
                        });
                    }
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });
        }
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
        if pinned.is_empty() || self.tools_only_mode.get() {
            self.pinned_box.set_visible(false);
            self.pinned_divider.set_visible(false);
        } else {
            self.pinned_box.set_visible(true);
            self.pinned_divider.set_visible(true);

            if is_compact {
                for (pin_idx, tab) in pinned.into_iter().enumerate() {
                    let is_active = active_id == Some(tab.id);
                    let btn = gtk::Button::new();
                    btn.add(&Self::tab_visual(&tab.url, tab.is_loading, 18));
                    btn.set_size_request(36, 36);
                    btn.set_halign(gtk::Align::Center);
                    btn.set_valign(gtk::Align::Center);
                    btn.set_tooltip_text(Some(&tab.title));
                    btn.style_context().add_class("shoclaw-pinned-circle");
                    btn.style_context().add_class("shoclaw-pinned-pill-compact");
                    if is_active {
                        btn.style_context().add_class("shoclaw-pinned-circle-active");
                    }
                    let sup = std::rc::Rc::new(std::cell::Cell::new(false));
                    let is_drag = std::rc::Rc::new(std::cell::Cell::new(false));
                    let sup_c = sup.clone();
                    let p_sw = self.proxy.clone();
                    let tab_id = tab.id;
                    btn.connect_clicked(move |_| {
                        if sup_c.replace(false) {
                            return;
                        }
                        let _ = p_sw.send_event(AppEvent::SwitchTab(tab_id));
                    });
                    Self::attach_tab_context_menu_with_flag(
                        &btn,
                        tab.id,
                        true,
                        self.middle_click_close.get(),
                        self.proxy.clone(),
                    );
                    let hover_pos = if self.position_right.get() {
                        gtk::PositionType::Left
                    } else {
                        gtk::PositionType::Right
                    };
                    Self::attach_tab_hover_preview(
                        &btn,
                        tab,
                        self.thumbnails.clone(),
                        self.hover_preview_enabled.clone(),
                        hover_pos,
                        is_drag.clone(),
                    );
                    Self::attach_live_tab_drag(
                        &btn,
                        btn.clone().upcast(),
                        Some(self.pinned_box.clone()),
                        tab,
                        is_compact,
                        pin_idx,
                        self.current_width.clone(),
                        self.drag_layer.clone(),
                        self.split_drop_hint.clone(),
                        self.thumbnails.clone(),
                        sup,
                        is_drag,
                        self.proxy.clone(),
                    );
                    if tab.is_audio_playing || tab.is_muted {
                        let ov = gtk::Overlay::new();
                        ov.set_halign(gtk::Align::Center);
                        ov.add(&btn);
                        let badge = Self::audio_badge_button(tab.id, tab.is_muted, self.proxy.clone(), true);
                        ov.add_overlay(&badge);
                        self.pinned_box.pack_start(&ov, false, false, 0);
                    } else {
                        if tab.is_audio_playing || tab.is_muted {
                let ov = gtk::Overlay::new();
                ov.add(&btn);
                let badge = NativeSidebar::audio_badge_button(tab.id, tab.is_muted, self.proxy.clone(), true);
                ov.add_overlay(&badge);
                self.pinned_box.pack_start(&ov, false, false, 0);
            } else {
                self.pinned_box.pack_start(&btn, false, false, 0);
            }
                    }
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

                for (pin_idx, tab) in pinned.into_iter().enumerate() {
                    let is_active = active_id == Some(tab.id);
                    let btn = gtk::Button::new();
                    btn.add(&Self::tab_visual(&tab.url, tab.is_loading, 18));
                    btn.set_tooltip_text(Some(&tab.title));
                    btn.style_context().add_class("shoclaw-pinned-pill");
                    if is_active {
                        btn.style_context().add_class("shoclaw-pinned-pill-active");
                    }
                    let sup = std::rc::Rc::new(std::cell::Cell::new(false));
                    let is_drag = std::rc::Rc::new(std::cell::Cell::new(false));
                    let sup_c = sup.clone();
                    let p_sw = self.proxy.clone();
                    let tab_id = tab.id;
                    btn.connect_clicked(move |_| {
                        if sup_c.replace(false) {
                            return;
                        }
                        let _ = p_sw.send_event(AppEvent::SwitchTab(tab_id));
                    });
                    Self::attach_tab_context_menu_with_flag(
                        &btn,
                        tab.id,
                        true,
                        self.middle_click_close.get(),
                        self.proxy.clone(),
                    );
                    let hover_pos = if self.position_right.get() {
                        gtk::PositionType::Left
                    } else {
                        gtk::PositionType::Right
                    };
                    Self::attach_tab_hover_preview(
                        &btn,
                        tab,
                        self.thumbnails.clone(),
                        self.hover_preview_enabled.clone(),
                        hover_pos,
                        is_drag.clone(),
                    );
                    Self::attach_live_tab_drag(
                        &btn,
                        btn.clone().upcast(),
                        None,
                        tab,
                        is_compact,
                        pin_idx,
                        self.current_width.clone(),
                        self.drag_layer.clone(),
                        self.split_drop_hint.clone(),
                        self.thumbnails.clone(),
                        sup,
                        is_drag,
                        self.proxy.clone(),
                    );
                    grid.insert(&btn, -1);
                }
                self.pinned_box.pack_start(&grid, false, false, 0);
            }
            self.pinned_box.show_all();
        }

        // Render regular vertical tabs
        for (reg_idx, tab) in regular.into_iter().enumerate() {
            let is_active = active_id == Some(tab.id);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            let row_ctx = row.style_context();
            if is_active {
                row_ctx.add_class("shoclaw-tab-row-active");
            } else {
                row_ctx.add_class("shoclaw-tab-row");
            }

            if is_compact {
                let overlay = gtk::Overlay::new();
                overlay.set_halign(gtk::Align::Center);
                overlay.set_valign(gtk::Align::Center);
                row.style_context().add_class("shoclaw-tab-row-compact");
                row.set_halign(gtk::Align::Center);
                row.set_valign(gtk::Align::Center);
                row.set_margin_top(2);
                row.set_margin_bottom(2);
                let btn = gtk::Button::new();
                btn.add(&Self::tab_visual(&tab.url, tab.is_loading, 18));
                btn.set_size_request(34, 34);
                btn.set_halign(gtk::Align::Center);
                btn.set_valign(gtk::Align::Center);
                btn.style_context().add_class("shoclaw-tab-btn");
                btn.style_context().add_class("shoclaw-tab-btn-compact");
                btn.set_relief(gtk::ReliefStyle::None);
                btn.set_tooltip_text(Some(&tab.title));
                let sup = std::rc::Rc::new(std::cell::Cell::new(false));
                let is_drag = std::rc::Rc::new(std::cell::Cell::new(false));
                let sup_c = sup.clone();
                let p_switch = self.proxy.clone();
                let tab_id = tab.id;
                btn.connect_clicked(move |_| {
                    if sup_c.replace(false) {
                        return;
                    }
                    let _ = p_switch.send_event(AppEvent::SwitchTab(tab_id));
                });
                Self::attach_tab_context_menu_with_flag(
                    &btn,
                    tab.id,
                    false,
                    self.middle_click_close.get(),
                    self.proxy.clone(),
                );
                let hover_pos = if self.position_right.get() {
                    gtk::PositionType::Left
                } else {
                    gtk::PositionType::Right
                };
                Self::attach_tab_hover_preview(
                    &btn,
                    tab,
                    self.thumbnails.clone(),
                    self.hover_preview_enabled.clone(),
                    hover_pos,
                    is_drag.clone(),
                );
                Self::attach_live_tab_drag(
                    &btn,
                    overlay.clone().upcast(),
                    Some(self.tabs_box.clone()),
                    tab,
                    is_compact,
                    reg_idx,
                    self.current_width.clone(),
                    self.drag_layer.clone(),
                    self.split_drop_hint.clone(),
                    self.thumbnails.clone(),
                    sup,
                    is_drag,
                    self.proxy.clone(),
                );
                row.pack_start(&btn, true, true, 0);

                let close_btn = gtk::Button::new();
                close_btn.set_image(Some(&icons::svg_image_colored(
                    icons::ICON_CLOSE,
                    8,
                    "#fb923c",
                )));
                close_btn.style_context().add_class("shoclaw-compact-close");
                close_btn.set_relief(gtk::ReliefStyle::None);
                close_btn.set_halign(gtk::Align::Start);
                close_btn.set_valign(gtk::Align::Start);
                close_btn.set_no_show_all(true);
                close_btn.set_visible(false);
                let p_close = self.proxy.clone();
                close_btn.connect_clicked(move |_| {
                    let _ = p_close.send_event(AppEvent::CloseTab(tab_id));
                });

                overlay.add(&row);
                overlay.add_overlay(&close_btn);
                if tab.is_audio_playing || tab.is_muted {
                    let badge = Self::audio_badge_button(tab_id, tab.is_muted, self.proxy.clone(), true);
                    overlay.add_overlay(&badge);
                }

                let btn_hov = std::rc::Rc::new(std::cell::Cell::new(false));
                let close_hov = std::rc::Rc::new(std::cell::Cell::new(false));

                {
                    let bh = btn_hov.clone();
                    let row_e = row.clone();
                    let cb_e = close_btn.clone();
                    btn.connect_enter_notify_event(move |_, _| {
                        bh.set(true);
                        row_e.style_context().add_class("is-hovered");
                        cb_e.set_visible(true);
                        gtk::glib::Propagation::Proceed
                    });
                }
                {
                    let bh = btn_hov.clone();
                    let ch = close_hov.clone();
                    let row_l = row.clone();
                    let cb_l = close_btn.clone();
                    btn.connect_leave_notify_event(move |_, _| {
                        bh.set(false);
                        let bh2 = bh.clone();
                        let ch2 = ch.clone();
                        let r2 = row_l.clone();
                        let c2 = cb_l.clone();
                        gtk::glib::timeout_add_local_once(
                            std::time::Duration::from_millis(25),
                            move || {
                                if !bh2.get() && !ch2.get() {
                                    r2.style_context().remove_class("is-hovered");
                                    c2.set_visible(false);
                                }
                            },
                        );
                        gtk::glib::Propagation::Proceed
                    });
                }
                {
                    let ch = close_hov.clone();
                    let row_e = row.clone();
                    let cb_e = close_btn.clone();
                    close_btn.connect_enter_notify_event(move |_, _| {
                        ch.set(true);
                        row_e.style_context().add_class("is-hovered");
                        cb_e.set_visible(true);
                        gtk::glib::Propagation::Proceed
                    });
                }
                {
                    let bh = btn_hov;
                    let ch = close_hov;
                    let row_l = row.clone();
                    let cb_l = close_btn.clone();
                    close_btn.connect_leave_notify_event(move |_, _| {
                        ch.set(false);
                        let bh2 = bh.clone();
                        let ch2 = ch.clone();
                        let r2 = row_l.clone();
                        let c2 = cb_l.clone();
                        gtk::glib::timeout_add_local_once(
                            std::time::Duration::from_millis(25),
                            move || {
                                if !bh2.get() && !ch2.get() {
                                    r2.style_context().remove_class("is-hovered");
                                    c2.set_visible(false);
                                }
                            },
                        );
                        gtk::glib::Propagation::Proceed
                    });
                }
                self.tabs_box.pack_start(&overlay, false, false, 0);
                continue;
            } else {
                let btn = gtk::Button::new();
                btn.style_context().add_class("shoclaw-tab-btn");
                btn.set_relief(gtk::ReliefStyle::None);
                btn.set_tooltip_text(Some(&tab.url));

                let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let fav = Self::tab_visual(&tab.url, tab.is_loading, 16);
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

                if tab.is_audio_playing || tab.is_muted {
                    let spk_btn = Self::audio_badge_button(tab.id, tab.is_muted, self.proxy.clone(), false);
                    row.pack_end(&spk_btn, false, false, 0);
                } else if tab.state == TabState::Sleeping {
                    let ind = icons::svg_image(icons::ICON_MOON, 12);
                    inner.pack_end(&ind, false, false, 0);
                }

                btn.add(&inner);
                let sup = std::rc::Rc::new(std::cell::Cell::new(false));
                let is_drag = std::rc::Rc::new(std::cell::Cell::new(false));
                let sup_c = sup.clone();
                let p_switch = self.proxy.clone();
                let tab_id = tab.id;
                btn.connect_clicked(move |_| {
                    if sup_c.replace(false) {
                        return;
                    }
                    let _ = p_switch.send_event(AppEvent::SwitchTab(tab_id));
                });
                Self::attach_tab_context_menu_with_flag(
                    &btn,
                    tab.id,
                    false,
                    self.middle_click_close.get(),
                    self.proxy.clone(),
                );
                let hover_pos = if self.position_right.get() {
                    gtk::PositionType::Left
                } else {
                    gtk::PositionType::Right
                };
                Self::attach_tab_hover_preview(
                    &btn,
                    tab,
                    self.thumbnails.clone(),
                    self.hover_preview_enabled.clone(),
                    hover_pos,
                    is_drag.clone(),
                );
                Self::attach_live_tab_drag(
                    &btn,
                    row.clone().upcast(),
                    Some(self.tabs_box.clone()),
                    tab,
                    is_compact,
                    reg_idx,
                    self.current_width.clone(),
                    self.drag_layer.clone(),
                    self.split_drop_hint.clone(),
                    self.thumbnails.clone(),
                    sup,
                    is_drag,
                    self.proxy.clone(),
                );

                let close_btn = gtk::Button::new();
                close_btn.set_image(Some(&icons::svg_image_colored(
                    icons::ICON_CLOSE,
                    11,
                    "#fb923c",
                )));
                close_btn.style_context().add_class("shoclaw-tab-close");
                close_btn.set_relief(gtk::ReliefStyle::None);
                if !is_active {
                    close_btn.set_no_show_all(true);
                    close_btn.set_visible(false);
                }
                let p_close = self.proxy.clone();
                close_btn.connect_clicked(move |_| {
                    let _ = p_close.send_event(AppEvent::CloseTab(tab_id));
                });

                let btn_hov = std::rc::Rc::new(std::cell::Cell::new(false));
                let close_hov = std::rc::Rc::new(std::cell::Cell::new(false));

                {
                    let bh = btn_hov.clone();
                    let row_e = row.clone();
                    let cb_e = close_btn.clone();
                    btn.connect_enter_notify_event(move |_, _| {
                        bh.set(true);
                        row_e.style_context().add_class("is-hovered");
                        cb_e.set_visible(true);
                        gtk::glib::Propagation::Proceed
                    });
                }
                {
                    let bh = btn_hov.clone();
                    let ch = close_hov.clone();
                    let row_l = row.clone();
                    let cb_l = close_btn.clone();
                    btn.connect_leave_notify_event(move |_, _| {
                        bh.set(false);
                        let bh2 = bh.clone();
                        let ch2 = ch.clone();
                        let r2 = row_l.clone();
                        let c2 = cb_l.clone();
                        gtk::glib::timeout_add_local_once(
                            std::time::Duration::from_millis(25),
                            move || {
                                if !bh2.get() && !ch2.get() {
                                    r2.style_context().remove_class("is-hovered");
                                    if !is_active {
                                        c2.set_visible(false);
                                    }
                                }
                            },
                        );
                        gtk::glib::Propagation::Proceed
                    });
                }
                {
                    let ch = close_hov.clone();
                    let row_e = row.clone();
                    let cb_e = close_btn.clone();
                    close_btn.connect_enter_notify_event(move |_, _| {
                        ch.set(true);
                        row_e.style_context().add_class("is-hovered");
                        cb_e.set_visible(true);
                        gtk::glib::Propagation::Proceed
                    });
                }
                {
                    let bh = btn_hov;
                    let ch = close_hov;
                    let row_l = row.clone();
                    let cb_l = close_btn.clone();
                    close_btn.connect_leave_notify_event(move |_, _| {
                        ch.set(false);
                        let bh2 = bh.clone();
                        let ch2 = ch.clone();
                        let r2 = row_l.clone();
                        let c2 = cb_l.clone();
                        gtk::glib::timeout_add_local_once(
                            std::time::Duration::from_millis(25),
                            move || {
                                if !bh2.get() && !ch2.get() {
                                    r2.style_context().remove_class("is-hovered");
                                    if !is_active {
                                        c2.set_visible(false);
                                    }
                                }
                            },
                        );
                        gtk::glib::Propagation::Proceed
                    });
                }

                row.pack_start(&btn, true, true, 0);
                row.pack_end(&close_btn, false, false, 0);
            }

            self.tabs_box.pack_start(&row, false, false, 0);
        }

        self.tabs_box.show_all();
    }
}

/// Horizontal top tab strip alternative to vertical sidebar (`TabLayout::Horizontal`).
#[cfg(target_os = "linux")]
pub struct HorizontalTabBar {
    pub root: gtk::Box,
    pinned_box: gtk::Box,
    tabs_box: gtk::Box,
    drag_layer: gtk::Fixed,
    split_drop_hint: gtk::Box,
    thumbnails: TabThumbnailMap,
    hover_preview_enabled: std::rc::Rc<std::cell::Cell<bool>>,
    middle_click_close: std::rc::Rc<std::cell::Cell<bool>>,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
}

#[cfg(target_os = "linux")]
impl HorizontalTabBar {
    pub fn new(
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
        drag_layer: gtk::Fixed,
        split_drop_hint: gtk::Box,
        thumbnails: TabThumbnailMap,
    ) -> Self {
        use crate::browser::AppEvent;
        use crate::ui::icons;
        use gtk::prelude::*;

        let root = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        root.style_context().add_class("shoclaw-htabbar");
        root.set_hexpand(true);

        let pinned_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);

        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
        scroll.set_overlay_scrolling(true);
        scroll.style_context().add_class("shoclaw-clean-scroll");
        scroll.set_hexpand(true);

        let tabs_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        tabs_box.set_halign(gtk::Align::Start);
        let h_strip = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        h_strip.set_halign(gtk::Align::Start);

        let new_tab_btn = gtk::Button::new();
        new_tab_btn.style_context().add_class("shoclaw-icon-btn");
        new_tab_btn.set_image(Some(&icons::svg_image_colored(icons::ICON_PLUS, 14, "#fb923c")));
        new_tab_btn.set_tooltip_text(Some("New Tab (Ctrl+T)"));
        new_tab_btn.set_valign(gtk::Align::Center);
        let p_nt = proxy.clone();
        new_tab_btn.connect_clicked(move |_| {
            let _ = p_nt.send_event(AppEvent::NewTab);
        });

        h_strip.pack_start(&tabs_box, false, false, 0);
        h_strip.pack_start(&new_tab_btn, false, false, 2);
        scroll.add(&h_strip);

        root.pack_start(&pinned_box, false, false, 0);
        root.pack_start(&scroll, true, true, 0);
        root.show_all();
        root.set_no_show_all(true);
        root.set_visible(false);

        Self {
            root,
            pinned_box,
            tabs_box,
            drag_layer,
            split_drop_hint,
            thumbnails,
            hover_preview_enabled: std::rc::Rc::new(std::cell::Cell::new(true)),
            middle_click_close: std::rc::Rc::new(std::cell::Cell::new(true)),
            proxy,
        }
    }

    pub fn set_middle_click_close(&self, enabled: bool) {
        self.middle_click_close.set(enabled);
    }

    pub fn set_hover_preview_enabled(&self, enabled: bool) {
        self.hover_preview_enabled.set(enabled);
    }

    #[allow(clippy::too_many_arguments)]
    fn attach_horizontal_drag(
        btn: &gtk::Button,
        slot_widget: gtk::Widget,
        container_box: gtk::Box,
        tab: &SidebarTabItem,
        initial_index: usize,
        drag_layer: gtk::Fixed,
        split_drop_hint: gtk::Box,
        thumbnails: TabThumbnailMap,
        suppress_click: std::rc::Rc<std::cell::Cell<bool>>,
        is_dragging_flag: std::rc::Rc<std::cell::Cell<bool>>,
        proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
    ) {
        use crate::browser::AppEvent;
        use gtk::prelude::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        btn.add_events(
            gtk::gdk::EventMask::BUTTON_PRESS_MASK
                | gtk::gdk::EventMask::BUTTON_RELEASE_MASK
                | gtk::gdk::EventMask::POINTER_MOTION_MASK,
        );

        #[derive(Clone)]
        struct HDrag {
            active: bool,
            started: bool,
            split: bool,
            start_lx: i32,
            start_ly: i32,
            grab_dx: i32,
            grab_dy: i32,
            start_sx: i32,
            start_sy: i32,
            target_idx: usize,
            ghost: Option<gtk::Box>,
        }

        let st = Rc::new(RefCell::new(HDrag {
            active: false,
            started: false,
            split: false,
            start_lx: 0,
            start_ly: 0,
            grab_dx: 12,
            grab_dy: 12,
            start_sx: 0,
            start_sy: 0,
            target_idx: initial_index,
            ghost: None,
        }));
        let tab_id = tab.id;
        let is_pinned = tab.is_pinned;
        let is_sleeping = tab.state == TabState::Sleeping;
        let tab_title = tab.title.clone();
        let tab_url = tab.url.clone();
        let tab_loading = tab.is_loading;

        {
            let st_c = st.clone();
            let dl = drag_layer.clone();
            let slot = slot_widget.clone();
            btn.connect_button_press_event(move |w, ev| {
                if ev.button() != 1 {
                    return gtk::glib::Propagation::Proceed;
                }
                let (px, py) = ev.position();
                let (lx, ly) = w
                    .translate_coordinates(&dl, px.round() as i32, py.round() as i32)
                    .unwrap_or((12, 12));
                let (sx, sy) = slot.translate_coordinates(&dl, 0, 0).unwrap_or((8, 4));
                let mut s = st_c.borrow_mut();
                s.active = true;
                s.started = false;
                s.split = false;
                s.start_lx = lx;
                s.start_ly = ly;
                s.grab_dx = (lx - sx).max(8);
                s.grab_dy = (ly - sy).max(8);
                s.start_sx = sx;
                s.start_sy = sy;
                s.target_idx = initial_index;
                gtk::glib::Propagation::Proceed
            });
        }

        {
            let st_c = st.clone();
            let dl = drag_layer.clone();
            let sh = split_drop_hint.clone();
            let slot = slot_widget.clone();
            let cbox = container_box;
            let sup = suppress_click.clone();
            let idf = is_dragging_flag.clone();
            let thumbs = thumbnails;
            btn.connect_motion_notify_event(move |w, ev| {
                let mut s = st_c.borrow_mut();
                if !s.active {
                    return gtk::glib::Propagation::Proceed;
                }
                let (px, py) = ev.position();
                let (cur_lx, cur_ly) = w
                    .translate_coordinates(&dl, px.round() as i32, py.round() as i32)
                    .unwrap_or((s.start_lx, s.start_ly));
                let dx = (cur_lx - s.start_lx) as f64;
                let dy = (cur_ly - s.start_ly) as f64;
                if !s.started {
                    if (dx * dx + dy * dy).sqrt() < 6.0 {
                        return gtk::glib::Propagation::Proceed;
                    }
                    s.started = true;
                    sup.set(true);
                    idf.set(true);
                    slot.set_opacity(0.0);

                    let ghost = gtk::Box::new(gtk::Orientation::Vertical, 6);
                    let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                    head.style_context().add_class("shoclaw-drag-ghost");
                    head.set_halign(gtk::Align::Start);
                    let ic = NativeSidebar::tab_visual(&tab_url, tab_loading, 15);
                    head.pack_start(&ic, false, false, 0);
                    if !is_pinned {
                        let lbl = gtk::Label::new(Some(&tab_title));
                        lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                        lbl.set_max_width_chars(20);
                        head.pack_start(&lbl, true, true, 0);
                    }
                    ghost.pack_start(&head, false, false, 0);
                    let thumb = thumbs.borrow().get(&tab_id).cloned();
                    if let Some(prev) =
                        NativeSidebar::build_thumbnail_preview(thumb, 174, 98, is_sleeping)
                    {
                        let prev_float = gtk::Box::new(gtk::Orientation::Vertical, 0);
                        prev_float.style_context().add_class("shoclaw-drag-preview-float");
                        prev_float.set_halign(gtk::Align::Start);
                        prev_float.pack_start(&prev, false, false, 0);
                        ghost.pack_start(&prev_float, false, false, 0);
                    }
                    dl.put(&ghost, s.start_sx, s.start_sy);
                    ghost.show_all();
                    s.ghost = Some(ghost);
                }

                if let Some(ref g) = s.ghost {
                    dl.move_(g, (cur_lx - s.grab_dx).max(0), (cur_ly - s.grab_dy).max(0));
                }

                if !is_pinned && cur_ly > 90 {
                    s.split = true;
                    sh.set_visible(true);
                } else {
                    s.split = false;
                    sh.set_visible(false);
                    let (cx, _) = cbox.translate_coordinates(&dl, 0, 0).unwrap_or((0, 0));
                    let pointer_x = cur_lx - cx;
                    let mut new_idx = 0usize;
                    for child in cbox.children() {
                        if child == slot {
                            continue;
                        }
                        let a = child.allocation();
                        if a.x() + a.width() / 2 < pointer_x {
                            new_idx += 1;
                        }
                    }
                    if new_idx != s.target_idx {
                        s.target_idx = new_idx;
                        cbox.reorder_child(&slot, new_idx as i32);
                    }
                }
                gtk::glib::Propagation::Proceed
            });
        }

        {
            let st_c = st.clone();
            let dl = drag_layer.clone();
            let sh = split_drop_hint.clone();
            let slot = slot_widget.clone();
            let idf = is_dragging_flag.clone();
            btn.connect_grab_broken_event(move |_, _| {
                let mut s = st_c.borrow_mut();
                if let Some(g) = s.ghost.take() {
                    dl.remove(&g);
                }
                s.active = false;
                s.started = false;
                s.split = false;
                idf.set(false);
                sh.set_visible(false);
                slot.set_opacity(1.0);
                gtk::glib::Propagation::Proceed
            });
        }

        {
            let st_c = st;
            let dl = drag_layer;
            let sh = split_drop_hint;
            let slot = slot_widget;
            let idf = is_dragging_flag;
            let p_done = proxy;
            btn.connect_button_release_event(move |_, ev| {
                if ev.button() != 1 {
                    return gtk::glib::Propagation::Proceed;
                }
                let (wd, spl, fi, gh) = {
                    let mut s = st_c.borrow_mut();
                    let ret = (s.started, s.split, s.target_idx, s.ghost.take());
                    s.active = false;
                    s.started = false;
                    s.split = false;
                    ret
                };
                if let Some(g) = gh {
                    dl.remove(&g);
                }
                idf.set(false);
                sh.set_visible(false);
                slot.set_opacity(1.0);
                if wd {
                    if spl && !is_pinned {
                        let _ = p_done.send_event(AppEvent::OpenInSplitView(tab_id));
                    } else if fi != initial_index {
                        let _ = p_done.send_event(AppEvent::MoveTabToSlot {
                            tab_id,
                            is_pinned,
                            target_index: fi,
                        });
                    }
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });
        }
    }

    pub fn update_tabs(&self, tabs: &[SidebarTabItem], active_id: Option<u64>) {
        use crate::browser::AppEvent;
        use crate::ui::icons;
        use gtk::prelude::*;

        self.pinned_box.foreach(|c| self.pinned_box.remove(c));
        self.tabs_box.foreach(|c| self.tabs_box.remove(c));

        let pinned: Vec<&SidebarTabItem> = tabs.iter().filter(|t| t.is_pinned).collect();
        let regular: Vec<&SidebarTabItem> = tabs.iter().filter(|t| !t.is_pinned).collect();

        for (pin_idx, tab) in pinned.into_iter().enumerate() {
            let is_active = active_id == Some(tab.id);
            let btn = gtk::Button::new();
            btn.add(&NativeSidebar::tab_visual(&tab.url, tab.is_loading, 15));
            btn.set_tooltip_text(Some(&tab.title));
            btn.style_context().add_class(if is_active {
                "shoclaw-htab-pinned-active"
            } else {
                "shoclaw-htab-pinned"
            });
            let sup = std::rc::Rc::new(std::cell::Cell::new(false));
            let is_drag = std::rc::Rc::new(std::cell::Cell::new(false));
            let sup_c = sup.clone();
            let p_sw = self.proxy.clone();
            let tab_id = tab.id;
            btn.connect_clicked(move |_| {
                if sup_c.replace(false) {
                    return;
                }
                let _ = p_sw.send_event(AppEvent::SwitchTab(tab_id));
            });
            NativeSidebar::attach_tab_context_menu_with_flag(
                &btn,
                tab.id,
                true,
                self.middle_click_close.get(),
                self.proxy.clone(),
            );
            NativeSidebar::attach_tab_hover_preview(
                &btn,
                tab,
                self.thumbnails.clone(),
                self.hover_preview_enabled.clone(),
                gtk::PositionType::Bottom,
                is_drag.clone(),
            );
            Self::attach_horizontal_drag(
                &btn,
                btn.clone().upcast(),
                self.pinned_box.clone(),
                tab,
                pin_idx,
                self.drag_layer.clone(),
                self.split_drop_hint.clone(),
                self.thumbnails.clone(),
                sup,
                is_drag,
                self.proxy.clone(),
            );
            if tab.is_audio_playing || tab.is_muted {
                let ov = gtk::Overlay::new();
                ov.add(&btn);
                let badge = NativeSidebar::audio_badge_button(tab.id, tab.is_muted, self.proxy.clone(), true);
                ov.add_overlay(&badge);
                self.pinned_box.pack_start(&ov, false, false, 0);
            } else {
                self.pinned_box.pack_start(&btn, false, false, 0);
            }
        }
        self.pinned_box.show_all();

        for (reg_idx, tab) in regular.into_iter().enumerate() {
            let is_active = active_id == Some(tab.id);
            let pill = gtk::Box::new(gtk::Orientation::Horizontal, 2);
            pill.set_size_request(152, 30);
            pill.set_hexpand(false);
            pill.style_context().add_class(if is_active {
                "shoclaw-htab-pill-active"
            } else {
                "shoclaw-htab-pill"
            });

            let btn = gtk::Button::new();
            btn.style_context().add_class("shoclaw-htab-inner");
            btn.set_relief(gtk::ReliefStyle::None);
            btn.set_size_request(120, -1);

            let inner = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let fav = NativeSidebar::tab_visual(&tab.url, tab.is_loading, 15);
            let title_lbl = gtk::Label::new(Some(&tab.title));
            title_lbl.set_xalign(0.0);
            title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            title_lbl.set_max_width_chars(16);
            if tab.state == TabState::Sleeping {
                title_lbl.style_context().add_class("shoclaw-tab-sleeping");
            }

            let close_btn = gtk::Button::new();
            close_btn.set_image(Some(&icons::svg_image_colored(
                icons::ICON_CLOSE,
                10,
                "#fb923c",
            )));
            close_btn.style_context().add_class("shoclaw-tab-close");
            close_btn.set_relief(gtk::ReliefStyle::None);
            close_btn.set_valign(gtk::Align::Center);
            close_btn.set_margin_end(2);
            let p_close = self.proxy.clone();
            let tab_id = tab.id;
            close_btn.connect_clicked(move |_| {
                let _ = p_close.send_event(AppEvent::CloseTab(tab_id));
            });

            inner.pack_start(&fav, false, false, 0);
            inner.pack_start(&title_lbl, true, true, 0);
            btn.add(&inner);

            if tab.is_audio_playing || tab.is_muted {
                let spk = NativeSidebar::audio_badge_button(tab.id, tab.is_muted, self.proxy.clone(), false);
                pill.pack_end(&spk, false, false, 0);
            }

            let sup = std::rc::Rc::new(std::cell::Cell::new(false));
            let is_drag = std::rc::Rc::new(std::cell::Cell::new(false));
            let sup_c = sup.clone();
            let p_sw = self.proxy.clone();
            btn.connect_clicked(move |_| {
                if sup_c.replace(false) {
                    return;
                }
                let _ = p_sw.send_event(AppEvent::SwitchTab(tab_id));
            });
            NativeSidebar::attach_tab_context_menu_with_flag(
                &btn,
                tab.id,
                false,
                self.middle_click_close.get(),
                self.proxy.clone(),
            );
            NativeSidebar::attach_tab_hover_preview(
                &btn,
                tab,
                self.thumbnails.clone(),
                self.hover_preview_enabled.clone(),
                gtk::PositionType::Bottom,
                is_drag.clone(),
            );

            let btn_hov = std::rc::Rc::new(std::cell::Cell::new(false));
            let close_hov = std::rc::Rc::new(std::cell::Cell::new(false));
            {
                let bh = btn_hov.clone();
                let pe = pill.clone();
                btn.connect_enter_notify_event(move |_, _| {
                    bh.set(true);
                    pe.style_context().add_class("is-hovered");
                    gtk::glib::Propagation::Proceed
                });
            }
            {
                let bh = btn_hov.clone();
                let ch = close_hov.clone();
                let pl = pill.clone();
                btn.connect_leave_notify_event(move |_, _| {
                    bh.set(false);
                    let bh2 = bh.clone();
                    let ch2 = ch.clone();
                    let p2 = pl.clone();
                    gtk::glib::timeout_add_local_once(
                        std::time::Duration::from_millis(25),
                        move || {
                            if !bh2.get() && !ch2.get() {
                                p2.style_context().remove_class("is-hovered");
                            }
                        },
                    );
                    gtk::glib::Propagation::Proceed
                });
            }
            {
                let ch = close_hov.clone();
                let pe = pill.clone();
                close_btn.connect_enter_notify_event(move |_, _| {
                    ch.set(true);
                    pe.style_context().add_class("is-hovered");
                    gtk::glib::Propagation::Proceed
                });
            }
            {
                let bh = btn_hov;
                let ch = close_hov;
                let pl = pill.clone();
                close_btn.connect_leave_notify_event(move |_, _| {
                    ch.set(false);
                    let bh2 = bh.clone();
                    let ch2 = ch.clone();
                    let p2 = pl.clone();
                    gtk::glib::timeout_add_local_once(
                        std::time::Duration::from_millis(25),
                        move || {
                            if !bh2.get() && !ch2.get() {
                                p2.style_context().remove_class("is-hovered");
                            }
                        },
                    );
                    gtk::glib::Propagation::Proceed
                });
            }

            pill.pack_start(&btn, true, true, 0);
            pill.pack_end(&close_btn, false, false, 0);

            Self::attach_horizontal_drag(
                &btn,
                pill.clone().upcast(),
                self.tabs_box.clone(),
                tab,
                reg_idx,
                self.drag_layer.clone(),
                self.split_drop_hint.clone(),
                self.thumbnails.clone(),
                sup,
                is_drag,
                self.proxy.clone(),
            );

            self.tabs_box.pack_start(&pill, false, false, 0);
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

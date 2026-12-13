pub const DEVICE_PRESETS: &[(&str, i32, i32)] = &[
    ("iPhone 15 Pro", 393, 852),
    ("Pixel 8", 412, 915),
    ("Galaxy S24", 360, 780),
    ("iPad Mini", 768, 1024),
    ("Laptop", 1280, 720),
];

#[cfg(target_os = "linux")]
pub struct ResponsiveBar {
    pub root: gtk::Box,
    width_spin: gtk::SpinButton,
    height_spin: gtk::SpinButton,
    updating: std::rc::Rc<std::cell::Cell<bool>>,
}

#[cfg(target_os = "linux")]
impl ResponsiveBar {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>) -> Self {
        use crate::browser::AppEvent;
        use crate::ui::icons;
        use gtk::prelude::*;
        use std::cell::Cell;
        use std::rc::Rc;

        let root = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        root.style_context().add_class("shoclaw-rdm-bar");

        let updating = Rc::new(Cell::new(false));

        let preset_combo = gtk::ComboBoxText::new();
        for &(name, w, h) in DEVICE_PRESETS {
            preset_combo.append_text(&format!("{} ({}×{})", name, w, h));
        }
        preset_combo.set_active(Some(0));

        let width_spin = gtk::SpinButton::with_range(240.0, 2560.0, 10.0);
        width_spin.set_value(393.0);
        width_spin.set_width_chars(4);

        let x_lbl = gtk::Label::new(Some("×"));
        x_lbl.style_context().add_class("shoclaw-muted");

        let height_spin = gtk::SpinButton::with_range(320.0, 2560.0, 10.0);
        height_spin.set_value(852.0);
        height_spin.set_width_chars(4);

        let rotate_btn = gtk::Button::new();
        rotate_btn.set_image(Some(&icons::svg_image(icons::ICON_RELOAD, 13)));
        rotate_btn.style_context().add_class("shoclaw-icon-btn");
        rotate_btn.set_tooltip_text(Some("Rotate viewport"));

        let close_btn = gtk::Button::new();
        close_btn.set_image(Some(&icons::svg_image(icons::ICON_CLOSE, 12)));
        close_btn.style_context().add_class("shoclaw-icon-btn");
        close_btn.set_tooltip_text(Some("Exit Responsive Mode (Ctrl+Shift+M)"));

        {
            let ws = width_spin.clone();
            let hs = height_spin.clone();
            let upd = updating.clone();
            let p = proxy.clone();
            preset_combo.connect_changed(move |combo| {
                if let Some(idx) = combo.active() {
                    if let Some(&(_, w, h)) = DEVICE_PRESETS.get(idx as usize) {
                        upd.set(true);
                        ws.set_value(w as f64);
                        hs.set_value(h as f64);
                        upd.set(false);
                        let _ = p.send_event(AppEvent::SetResponsiveSize { width: w, height: h });
                    }
                }
            });
        }

        {
            let hs = height_spin.clone();
            let upd = updating.clone();
            let p = proxy.clone();
            width_spin.connect_value_changed(move |ws| {
                if upd.get() {
                    return;
                }
                let _ = p.send_event(AppEvent::SetResponsiveSize {
                    width: ws.value_as_int(),
                    height: hs.value_as_int(),
                });
            });
        }

        {
            let ws = width_spin.clone();
            let upd = updating.clone();
            let p = proxy.clone();
            height_spin.connect_value_changed(move |hs| {
                if upd.get() {
                    return;
                }
                let _ = p.send_event(AppEvent::SetResponsiveSize {
                    width: ws.value_as_int(),
                    height: hs.value_as_int(),
                });
            });
        }

        {
            let ws = width_spin.clone();
            let hs = height_spin.clone();
            let upd = updating.clone();
            let p = proxy.clone();
            rotate_btn.connect_clicked(move |_| {
                let w = ws.value_as_int();
                let h = hs.value_as_int();
                upd.set(true);
                ws.set_value(h as f64);
                hs.set_value(w as f64);
                upd.set(false);
                let _ = p.send_event(AppEvent::SetResponsiveSize { width: h, height: w });
            });
        }

        {
            let p = proxy.clone();
            close_btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::ToggleResponsiveMode);
            });
        }

        let center = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        center.set_halign(gtk::Align::Center);
        center.pack_start(&preset_combo, false, false, 0);
        center.pack_start(&width_spin, false, false, 0);
        center.pack_start(&x_lbl, false, false, 0);
        center.pack_start(&height_spin, false, false, 0);
        center.pack_start(&rotate_btn, false, false, 0);

        root.set_center_widget(Some(&center));
        root.pack_end(&close_btn, false, false, 0);
        root.show_all();
        root.set_visible(false);

        Self {
            root,
            width_spin,
            height_spin,
            updating,
        }
    }

    pub fn current_size(&self) -> (i32, i32) {
        use gtk::prelude::*;
        let _ = &self.updating;
        (self.width_spin.value_as_int(), self.height_spin.value_as_int())
    }

    pub fn set_size(&self, w: i32, h: i32) {
        use gtk::prelude::*;
        self.updating.set(true);
        self.width_spin.set_value(w.clamp(240, 2560) as f64);
        self.height_spin.set_value(h.clamp(320, 2560) as f64);
        self.updating.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_presets_present() {
        assert!(DEVICE_PRESETS.len() >= 4);
    }
}

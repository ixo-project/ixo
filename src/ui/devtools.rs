pub const DEVICE_PRESETS: &[(&str, i32, i32)] = &[
    ("iPhone 15 Pro", 393, 852),
    ("Pixel 8", 412, 915),
    ("Galaxy S24", 360, 780),
    ("iPad Mini", 768, 1024),
    ("Laptop", 1280, 720),
];

/// Lightweight JS bridge injected into content tabs for Shoclaw Native DevTools:
/// live console capture, interactive element picker, DOM tree (body-first), computed styles & live CSS editing.
pub const DEVTOOLS_BRIDGE_JS: &str = r#"
(function() {
    if (window.__shoclaw_dt_installed) return;
    window.__shoclaw_dt_installed = true;

    function send(payload) {
        try {
            if (window.ipc) window.ipc.postMessage(JSON.stringify(payload));
        } catch (_) {}
    }

    function fmt(args) {
        return Array.from(args).map(function(a) {
            if (typeof a === 'string') return a;
            try { return JSON.stringify(a); } catch (_) { return String(a); }
        }).join(' ');
    }

    ['log', 'warn', 'error', 'info'].forEach(function(level) {
        const orig = console[level];
        console[level] = function() {
            send({ type: 'dt_console', level: level, message: fmt(arguments) });
            if (orig) return orig.apply(console, arguments);
        };
    });

    window.addEventListener('error', function(e) {
        send({ type: 'dt_console', level: 'error', message: e.message + ' (' + (e.filename || '') + ':' + (e.lineno || 0) + ')' });
    });

    // Live fetch monitoring
    const netLog = [];
    if (window.fetch) {
        const origFetch = window.fetch;
        window.fetch = function(input, init) {
            const url = typeof input === 'string' ? input : (input && input.url) || '';
            const method = (init && init.method) || 'GET';
            const t0 = performance.now();
            return origFetch.apply(this, arguments).then(function(res) {
                netLog.push({ method: method, status: res.status, ms: Math.round(performance.now() - t0), url: url });
                if (netLog.length > 100) netLog.shift();
                return res;
            }, function(err) {
                netLog.push({ method: method, status: 'ERR', ms: Math.round(performance.now() - t0), url: url });
                throw err;
            });
        };
    }

    window.__shoclaw_nodes = [];
    window.__shoclaw_selected = null;

    function describeEl(el) {
        if (!el || !el.tagName) return null;
        const rect = el.getBoundingClientRect();
        const cs = window.getComputedStyle(el);
        const cls = (typeof el.className === 'string' ? el.className.trim() : '');
        return {
            tag: el.tagName.toLowerCase(),
            id: el.id || '',
            classes: cls,
            width: Math.round(rect.width),
            height: Math.round(rect.height),
            inline_style: el.getAttribute('style') || '',
            styles: [
                ['display', cs.display],
                ['position', cs.position],
                ['width × height', Math.round(rect.width) + 'px × ' + Math.round(rect.height) + 'px'],
                ['color', cs.color],
                ['background', cs.backgroundColor],
                ['font-family', cs.fontFamily.split(',')[0]],
                ['font-size', cs.fontSize],
                ['padding', cs.padding],
                ['margin', cs.margin],
                ['border-radius', cs.borderRadius],
                ['z-index', cs.zIndex]
            ]
        };
    }

    window.__shoclaw_select_node = function(idx) {
        const el = window.__shoclaw_nodes[idx];
        if (!el) return;
        window.__shoclaw_selected = el;
        window.__shoclaw_highlight_el(el);
        send({ type: 'dt_selected', data: describeEl(el) });
    };

    window.__shoclaw_apply_style = function(cssText) {
        if (!window.__shoclaw_selected) return;
        window.__shoclaw_selected.setAttribute('style', cssText);
        send({ type: 'dt_selected', data: describeEl(window.__shoclaw_selected) });
    };

    let hlBox = null;
    window.__shoclaw_highlight_el = function(el) {
        if (!el || !el.getBoundingClientRect) return;
        if (!hlBox) {
            hlBox = document.createElement('div');
            hlBox.id = '__shoclaw_hl_box';
            hlBox.style.cssText = 'position:fixed;pointer-events:none;z-index:2147483647;border:2px solid #f97316;background:rgba(249,115,22,0.14);border-radius:3px;transition:all 60ms ease;';
            document.documentElement.appendChild(hlBox);
        }
        const r = el.getBoundingClientRect();
        hlBox.style.left = r.left + 'px';
        hlBox.style.top = r.top + 'px';
        hlBox.style.width = r.width + 'px';
        hlBox.style.height = r.height + 'px';
        hlBox.style.display = 'block';
    };

    window.__shoclaw_clear_highlight = function() {
        if (hlBox) hlBox.style.display = 'none';
    };

    let pickerActive = false;
    function onPickerMove(e) {
        if (!pickerActive) return;
        const el = document.elementFromPoint(e.clientX, e.clientY);
        if (el && el.id !== '__shoclaw_hl_box') window.__shoclaw_highlight_el(el);
    }
    function onPickerClick(e) {
        if (!pickerActive) return;
        e.preventDefault();
        e.stopPropagation();
        pickerActive = false;
        document.removeEventListener('mousemove', onPickerMove, true);
        document.removeEventListener('click', onPickerClick, true);
        const el = document.elementFromPoint(e.clientX, e.clientY);
        if (el && el.id !== '__shoclaw_hl_box') {
            window.__shoclaw_selected = el;
            window.__shoclaw_highlight_el(el);
            send({ type: 'dt_selected', data: describeEl(el) });
        }
    }

    window.__shoclaw_toggle_picker = function() {
        pickerActive = !pickerActive;
        if (pickerActive) {
            document.addEventListener('mousemove', onPickerMove, true);
            document.addEventListener('click', onPickerClick, true);
        } else {
            document.removeEventListener('mousemove', onPickerMove, true);
            document.removeEventListener('click', onPickerClick, true);
            window.__shoclaw_clear_highlight();
        }
    };

    window.__shoclaw_eval = function(code) {
        try {
            const res = (0, eval)(code);
            let out;
            if (typeof res === 'string') out = res;
            else {
                try { out = JSON.stringify(res, null, 2); } catch (_) { out = String(res); }
            }
            send({ type: 'dt_console', level: 'result', message: out === undefined ? 'undefined' : out });
        } catch (err) {
            send({ type: 'dt_console', level: 'error', message: String(err) });
        }
    };

    window.__shoclaw_inspect_dom = function() {
        window.__shoclaw_nodes = [];
        const items = [];
        function walk(el, depth) {
            if (!el || depth > 5 || items.length >= 120) return;
            if (el.id === '__shoclaw_hl_box') return;
            const tag = el.tagName ? el.tagName.toLowerCase() : '';
            if (tag === 'script' || tag === 'style' || tag === 'noscript' || tag === 'svg') return;
            const idx = window.__shoclaw_nodes.length;
            window.__shoclaw_nodes.push(el);
            let label = '<' + tag;
            if (el.id) label += '#' + el.id;
            if (el.className && typeof el.className === 'string' && el.className.trim()) {
                const firstTwo = el.className.trim().split(/\s+/).slice(0, 2).join('.');
                label += '.' + firstTwo;
            }
            label += '>';
            items.push({ idx: idx, depth: depth, label: label });
            for (const child of el.children) {
                walk(child, depth + 1);
            }
        }
        walk(document.body || document.documentElement, 0);
        send({ type: 'dt_dom_tree', items: items });
        if (!window.__shoclaw_selected && window.__shoclaw_nodes.length > 0) {
            window.__shoclaw_selected = window.__shoclaw_nodes[0];
            send({ type: 'dt_selected', data: describeEl(window.__shoclaw_selected) });
        }
    };

    window.__shoclaw_inspect_network = function() {
        const resEntries = (performance.getEntriesByType && performance.getEntriesByType('resource')) || [];
        const rows = [];
        for (const f of netLog.slice(-40)) {
            rows.push(f.method + '  [' + f.status + ']  ' + f.ms + 'ms   ' + f.url);
        }
        for (const e of resEntries.slice(-60)) {
            const ms = Math.round(e.duration || 0);
            rows.push((e.initiatorType || 'res').toUpperCase() + '  ' + ms + 'ms   ' + e.name);
        }
        send({ type: 'dt_network', text: rows.length ? rows.join('\n') : 'No network requests recorded yet.' });
    };

    window.__shoclaw_inspect_storage = function() {
        const out = [];
        out.push('Cookies');
        out.push(document.cookie ? document.cookie.split('; ').join('\n') : '(none)');
        out.push('');
        out.push('localStorage');
        try {
            if (localStorage.length === 0) out.push('(empty)');
            for (let i = 0; i < localStorage.length; i++) {
                const k = localStorage.key(i);
                const v = (localStorage.getItem(k) || '').slice(0, 140);
                out.push(k + ' = ' + v);
            }
        } catch (e) { out.push('(unavailable)'); }
        send({ type: 'dt_storage', text: out.join('\n') });
    };
})();
"#;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct DomTreeItem {
    pub idx: usize,
    pub depth: usize,
    pub label: String,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct SelectedElementInfo {
    pub tag: String,
    pub id: String,
    pub classes: String,
    pub width: i32,
    pub height: i32,
    pub inline_style: String,
    pub styles: Vec<(String, String)>,
}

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
}

#[cfg(target_os = "linux")]
pub struct NativeDevTools {
    pub root: gtk::Box,
    console_box: gtk::Box,
    dom_list: gtk::Box,
    selected_header: gtk::Label,
    inline_style_entry: gtk::Entry,
    styles_box: gtk::Box,
    net_view: gtk::TextView,
    storage_view: gtk::TextView,
    repl_entry: gtk::Entry,
    proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>,
}

#[cfg(target_os = "linux")]
impl NativeDevTools {
    pub fn new(proxy: tao::event_loop::EventLoopProxy<crate::browser::AppEvent>) -> Self {
        use crate::browser::AppEvent;
        use crate::ui::icons;
        use gtk::prelude::*;

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.style_context().add_class("shoclaw-devtools");
        root.set_size_request(-1, 260);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        header.style_context().add_class("shoclaw-devtools-header");

        let pick_btn = gtk::Button::with_label("⌖ Pick");
        pick_btn.set_relief(gtk::ReliefStyle::None);
        pick_btn.style_context().add_class("shoclaw-icon-btn");
        pick_btn.set_tooltip_text(Some("Pick an element on the page to inspect"));
        let p_pick = proxy.clone();
        pick_btn.connect_clicked(move |_| {
            let _ = p_pick.send_event(AppEvent::ToggleElementPicker);
        });
        header.pack_start(&pick_btn, false, false, 2);

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(90);
        stack.set_vexpand(true);

        let tabs = [
            ("elements", "Elements"),
            ("console", "Console"),
            ("network", "Network"),
            ("storage", "Storage"),
        ];
        let mut tab_btns: Vec<(String, gtk::Button)> = Vec::new();

        for &(id, label) in &tabs {
            let btn = gtk::Button::with_label(label);
            btn.set_relief(gtk::ReliefStyle::None);
            btn.style_context().add_class("shoclaw-dt-tab");
            if id == "elements" {
                btn.style_context().add_class("shoclaw-dt-tab-active");
            }
            header.pack_start(&btn, false, false, 0);
            tab_btns.push((id.to_string(), btn));
        }

        for (target_id, btn) in &tab_btns {
            let stack_c = stack.clone();
            let id_owned = target_id.clone();
            let all_btns = tab_btns.clone();
            let p_ref = proxy.clone();
            btn.connect_clicked(move |_| {
                stack_c.set_visible_child_name(&id_owned);
                for (bid, b) in &all_btns {
                    let ctx = b.style_context();
                    if bid == &id_owned {
                        ctx.add_class("shoclaw-dt-tab-active");
                    } else {
                        ctx.remove_class("shoclaw-dt-tab-active");
                    }
                }
                let _ = p_ref.send_event(AppEvent::RefreshDevToolsTab(id_owned.clone()));
            });
        }

        let refresh_btn = gtk::Button::new();
        refresh_btn.set_image(Some(&icons::svg_image(icons::ICON_RELOAD, 13)));
        refresh_btn.style_context().add_class("shoclaw-icon-btn");
        refresh_btn.set_tooltip_text(Some("Refresh inspector"));
        let stack_ref = stack.clone();
        let p_refresh = proxy.clone();
        refresh_btn.connect_clicked(move |_| {
            if let Some(name) = stack_ref.visible_child_name() {
                let _ = p_refresh.send_event(AppEvent::RefreshDevToolsTab(name.to_string()));
            }
        });

        let clear_btn = gtk::Button::with_label("Clear");
        clear_btn.set_relief(gtk::ReliefStyle::None);
        clear_btn.style_context().add_class("shoclaw-icon-btn");

        let close_btn = gtk::Button::new();
        close_btn.set_image(Some(&icons::svg_image(icons::ICON_CLOSE, 12)));
        close_btn.style_context().add_class("shoclaw-icon-btn");
        let p_close = proxy.clone();
        close_btn.connect_clicked(move |_| {
            let _ = p_close.send_event(AppEvent::ToggleDevTools);
        });

        header.pack_end(&close_btn, false, false, 0);
        header.pack_end(&clear_btn, false, false, 2);
        header.pack_end(&refresh_btn, false, false, 2);

        // 1. Elements Split View (Clickable DOM Tree left | Computed Styles & Live CSS right)
        let elements_paned = gtk::Paned::new(gtk::Orientation::Horizontal);
        elements_paned.set_position(480);

        let dom_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        dom_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
        let dom_list = gtk::Box::new(gtk::Orientation::Vertical, 1);
        dom_list.set_border_width(6);
        dom_scroll.add(&dom_list);

        let inspector_scroll =
            gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        inspector_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        let inspector_pane = gtk::Box::new(gtk::Orientation::Vertical, 8);
        inspector_pane.set_border_width(10);

        let selected_header = gtk::Label::new(Some("Click a node or use ⌖ Pick"));
        selected_header.style_context().add_class("shoclaw-dt-res");
        selected_header.set_xalign(0.0);
        selected_header.set_ellipsize(gtk::pango::EllipsizeMode::End);

        let inline_style_entry = gtk::Entry::new();
        inline_style_entry.style_context().add_class("shoclaw-input");
        inline_style_entry.set_placeholder_text(Some("Live inline style (e.g. color: orange; opacity: 0.8)"));
        let p_style = proxy.clone();
        inline_style_entry.connect_activate(move |entry| {
            let css = entry.text().to_string();
            let _ = p_style.send_event(AppEvent::ApplyDevToolsStyle(css));
        });

        let styles_box = gtk::Box::new(gtk::Orientation::Vertical, 3);
        inspector_pane.pack_start(&selected_header, false, false, 0);
        inspector_pane.pack_start(&inline_style_entry, false, false, 0);
        inspector_pane.pack_start(&styles_box, false, false, 2);
        inspector_scroll.add(&inspector_pane);

        elements_paned.pack1(&dom_scroll, true, false);
        elements_paned.pack2(&inspector_scroll, true, false);

        // 2. Console tab
        let console_tab = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let console_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        console_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
        console_scroll.set_vexpand(true);
        let console_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        console_box.set_border_width(8);
        console_scroll.add(&console_box);

        let cb_clear = console_box.clone();
        clear_btn.connect_clicked(move |_| {
            cb_clear.foreach(|c| cb_clear.remove(c));
        });

        let repl_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        repl_row.style_context().add_class("shoclaw-dt-repl");
        let prompt_lbl = gtk::Label::new(Some("❯"));
        prompt_lbl.style_context().add_class("shoclaw-dt-prompt");
        let repl_entry = gtk::Entry::new();
        repl_entry.style_context().add_class("shoclaw-omnibar");
        repl_entry.set_hexpand(true);
        repl_entry.set_placeholder_text(Some("Run JavaScript in active tab..."));
        let p_eval = proxy.clone();
        repl_entry.connect_activate(move |entry| {
            let code = entry.text().trim().to_string();
            if !code.is_empty() {
                let _ = p_eval.send_event(AppEvent::EvalDevToolsJs(code));
                entry.set_text("");
            }
        });
        repl_row.pack_start(&prompt_lbl, false, false, 4);
        repl_row.pack_start(&repl_entry, true, true, 0);

        console_tab.pack_start(&console_scroll, true, true, 0);
        console_tab.pack_end(&repl_row, false, false, 0);

        let make_text_pane = || {
            let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
            scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
            scroll.set_vexpand(true);
            let tv = gtk::TextView::new();
            tv.set_editable(false);
            tv.set_monospace(true);
            tv.style_context().add_class("shoclaw-dt-text");
            scroll.add(&tv);
            (scroll, tv)
        };

        let (net_scroll, net_view) = make_text_pane();
        let (storage_scroll, storage_view) = make_text_pane();

        stack.add_named(&elements_paned, "elements");
        stack.add_named(&console_tab, "console");
        stack.add_named(&net_scroll, "network");
        stack.add_named(&storage_scroll, "storage");
        stack.set_visible_child_name("elements");

        root.pack_start(&header, false, false, 0);
        root.pack_start(&stack, true, true, 0);
        root.show_all();
        root.set_visible(false);

        Self {
            root,
            console_box,
            dom_list,
            selected_header,
            inline_style_entry,
            styles_box,
            net_view,
            storage_view,
            repl_entry,
            proxy,
        }
    }

    pub fn set_open(&self, open: bool) {
        use gtk::prelude::*;
        self.root.set_visible(open);
        if open {
            self.root.show_all();
        }
    }

    pub fn set_dom_tree(&self, items: &[DomTreeItem]) {
        use crate::browser::AppEvent;
        use gtk::prelude::*;

        self.dom_list.foreach(|c| self.dom_list.remove(c));

        for item in items {
            let indent = "  ".repeat(item.depth);
            let btn = gtk::Button::with_label(&format!("{}{}", indent, item.label));
            btn.set_relief(gtk::ReliefStyle::None);
            btn.style_context().add_class("shoclaw-dt-node");
            if let Some(child) = btn.child() {
                if let Ok(l) = child.downcast::<gtk::Label>() {
                    l.set_xalign(0.0);
                    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
                }
            }
            let p = self.proxy.clone();
            let idx = item.idx;
            btn.connect_clicked(move |_| {
                let _ = p.send_event(AppEvent::SelectDevToolsNode(idx));
            });
            self.dom_list.pack_start(&btn, false, false, 0);
        }

        self.dom_list.show_all();
    }

    pub fn set_selected_element(&self, info: &SelectedElementInfo) {
        use gtk::prelude::*;

        let mut header_str = format!("<{}", info.tag);
        if !info.id.is_empty() {
            header_str.push_str(&format!("#{}", info.id));
        }
        if !info.classes.is_empty() {
            let first = info.classes.split_whitespace().take(3).collect::<Vec<_>>().join(".");
            header_str.push_str(&format!(".{}", first));
        }
        header_str.push_str(&format!(">  ({}×{})", info.width, info.height));
        self.selected_header.set_text(&header_str);
        self.inline_style_entry.set_text(&info.inline_style);

        self.styles_box.foreach(|c| self.styles_box.remove(c));
        for (prop, val) in &info.styles {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let p_lbl = gtk::Label::new(Some(&format!("{}:", prop)));
            p_lbl.style_context().add_class("shoclaw-muted");
            p_lbl.set_xalign(0.0);
            let v_lbl = gtk::Label::new(Some(val));
            v_lbl.style_context().add_class("shoclaw-dt-log");
            v_lbl.set_xalign(0.0);
            v_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            row.pack_start(&p_lbl, false, false, 0);
            row.pack_start(&v_lbl, true, true, 0);
            self.styles_box.pack_start(&row, false, false, 0);
        }
        self.styles_box.show_all();
    }

    pub fn append_console(&self, level: &str, message: &str) {
        use gtk::prelude::*;
        let _ = &self.repl_entry;
        let prefix = match level {
            "error" => "✖ ",
            "warn" => "▲ ",
            "result" => "← ",
            _ => "› ",
        };
        let lbl = gtk::Label::new(Some(&format!("{}{}", prefix, message)));
        lbl.set_xalign(0.0);
        lbl.set_selectable(true);
        lbl.set_line_wrap(true);
        lbl.style_context().add_class(match level {
            "error" => "shoclaw-dt-err",
            "warn" => "shoclaw-dt-warn",
            "result" => "shoclaw-dt-res",
            _ => "shoclaw-dt-log",
        });
        self.console_box.pack_start(&lbl, false, false, 1);
        lbl.show();
    }

    pub fn set_network_text(&self, text: &str) {
        use gtk::prelude::*;
        if let Some(buf) = self.net_view.buffer() {
            buf.set_text(text);
        }
    }

    pub fn set_storage_text(&self, text: &str) {
        use gtk::prelude::*;
        if let Some(buf) = self.storage_view.buffer() {
            buf.set_text(text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_presets_and_bridge() {
        assert!(DEVICE_PRESETS.len() >= 4);
        assert!(DEVTOOLS_BRIDGE_JS.contains("__shoclaw_eval"));
        assert!(DEVTOOLS_BRIDGE_JS.contains("__shoclaw_inspect_dom"));
        assert!(DEVTOOLS_BRIDGE_JS.contains("__shoclaw_toggle_picker"));
        assert!(DEVTOOLS_BRIDGE_JS.contains("__shoclaw_apply_style"));
    }
}

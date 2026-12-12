use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};
use tao::{
    dpi::LogicalSize,
    event_loop::{EventLoopProxy, EventLoopWindowTarget},
    window::{Window, WindowBuilder},
};
use wry::{WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "linux")]
use gtk::prelude::*;
#[cfg(target_os = "linux")]
use tao::platform::unix::WindowExtUnix;
#[cfg(target_os = "linux")]
use wry::{WebViewBuilderExtUnix, WebViewExtUnix};

use super::navigation::{execute_navigation, normalize_url, NavigationAction};
use crate::config::{Config, ShortcutConfig, SidebarMode};
use crate::storage::{DownloadEntry, DownloadStatus, DownloadStore, HistoryStore};
use crate::tab::TabManager;
use crate::ui::UiLayout;

#[cfg(target_os = "linux")]
use crate::ui::{
    devtools::{DomTreeItem, NativeDevTools, ResponsiveBar, SelectedElementInfo, DEVTOOLS_BRIDGE_JS},
    icons,
    library::{DownloadsPopover, NativeDownloadsView, NativeHistoryView},
    palette::{NativePalette, PaletteTabInfo},
    settings::NativeSettings,
    sidebar::{NativeSidebar, SidebarTabItem},
    startpage::NativeStartpage,
    theme,
};

#[cfg(not(target_os = "linux"))]
use crate::ui::devtools::{DomTreeItem, SelectedElementInfo, DEVTOOLS_BRIDGE_JS};

#[derive(Debug, Clone)]
pub enum AppEvent {
    NewTab,
    SwitchTab(u64),
    CloseTab(u64),
    ReloadTab(u64),
    TogglePinTab(u64),
    UnloadTab(u64),
    DuplicateTab(u64),
    CloseOtherTabs(u64),
    ReopenClosedTab,
    ToggleSidebar,
    ToggleSidebarHidden,
    ResizeSidebar(i32),
    SyncContentBounds(f64),
    ToggleDevTools,
    ToggleElementPicker,
    SelectDevToolsNode(usize),
    ApplyDevToolsStyle(String),
    RefreshDevToolsTab(String),
    EvalDevToolsJs(String),
    DevToolsConsole { level: String, message: String },
    DevToolsDomTree(Vec<DomTreeItem>),
    DevToolsSelected(SelectedElementInfo),
    DevToolsNetwork(String),
    DevToolsStorage(String),
    ToggleResponsiveMode,
    SetResponsiveSize { width: i32, height: i32 },
    TogglePalette,
    ClosePalette,
    FocusUrlBar,
    OpenSettings,
    OpenHistory,
    ClearHistory,
    OpenDownloads,
    ClearDownloads,
    DownloadUpdated(DownloadEntry),
    UpdateMaxActiveTabs(usize),
    UpdateSearchEngine(String),
    AddShortcut { name: String, url: String },
    EditShortcut { index: usize, name: String, url: String },
    RemoveShortcut(usize),
    OpenUrlInNewTab(String),
    ExecuteCommand(String),
    Navigate(String),
    GoBack,
    GoForward,
    Reload,
    Quit,
    AudioState { tab_id: u64, playing: bool },
    TitleChanged { tab_id: u64, title: String },
    UrlChanged { tab_id: u64, url: String },
}

fn is_internal_page(url: &str) -> bool {
    matches!(
        url,
        "shoclaw://start" | "shoclaw://settings" | "shoclaw://history" | "shoclaw://downloads"
    )
}

fn internal_page_title(url: &str) -> &'static str {
    match url {
        "shoclaw://settings" => "Settings",
        "shoclaw://history" => "History",
        "shoclaw://downloads" => "Downloads",
        _ => "New Tab",
    }
}

fn persistent_webdata_dir() -> PathBuf {
    let dir = crate::storage::data_dir().join("webdata");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(target_os = "linux")]
fn current_time_hhmm() -> String {
    gtk::glib::DateTime::now_local()
        .ok()
        .and_then(|dt| dt.format("%H:%M").ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "--:--".to_string())
}

#[cfg(not(target_os = "linux"))]
fn current_time_hhmm() -> String {
    "--:--".to_string()
}

pub struct BrowserWindow {
    pub window: Window,
    pub config: Config,
    pub tabs: TabManager,
    pub closed_tab_urls: Vec<String>,
    pub history: HistoryStore,
    pub downloads: DownloadStore,
    pub download_hooked: bool,
    pub web_context: WebContext,
    pub current_title: Arc<Mutex<String>>,
    pub audio_states: Arc<Mutex<HashMap<u64, bool>>>,
    pub layout: UiLayout,
    pub last_sidebar_bucket: i32,
    pub is_devtools_open: bool,
    pub is_responsive_mode: bool,
    pub is_palette_open: bool,
    pub homepage: String,
    pub search_engine: String,
    pub proxy: EventLoopProxy<AppEvent>,
    #[cfg(target_os = "linux")]
    pub overlay: gtk::Overlay,
    #[cfg(target_os = "linux")]
    pub body_paned: gtk::Paned,
    #[cfg(target_os = "linux")]
    pub paned_programmatic: std::rc::Rc<std::cell::Cell<bool>>,
    #[cfg(target_os = "linux")]
    pub sidebar: NativeSidebar,
    #[cfg(target_os = "linux")]
    pub topbar: gtk::Box,
    #[cfg(target_os = "linux")]
    pub url_entry: gtk::Entry,
    #[cfg(target_os = "linux")]
    pub downloads_popover: DownloadsPopover,
    #[cfg(target_os = "linux")]
    pub startpage: NativeStartpage,
    #[cfg(target_os = "linux")]
    pub settings: NativeSettings,
    #[cfg(target_os = "linux")]
    pub history_view: NativeHistoryView,
    #[cfg(target_os = "linux")]
    pub downloads_view: NativeDownloadsView,
    #[cfg(target_os = "linux")]
    pub responsive_bar: ResponsiveBar,
    #[cfg(target_os = "linux")]
    pub devtools: NativeDevTools,
    #[cfg(target_os = "linux")]
    pub palette: NativePalette,
    #[cfg(target_os = "linux")]
    pub content_scroll: gtk::ScrolledWindow,
    #[cfg(target_os = "linux")]
    pub content_stage: gtk::Box,
    #[cfg(target_os = "linux")]
    pub content_box: gtk::Box,
}

impl BrowserWindow {
    pub fn new(
        event_loop: &EventLoopWindowTarget<AppEvent>,
        proxy: EventLoopProxy<AppEvent>,
        config: Config,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let initial_url = config.general.homepage.clone();
        let max_active_tabs = config.performance.max_active_tabs;
        let sidebar_mode = config.general.sidebar_mode;
        let homepage = config.general.homepage.clone();
        let search_engine = config.general.search_engine.clone();

        let history = HistoryStore::load();
        let downloads = DownloadStore::load();

        let window = WindowBuilder::new()
            .with_title("Shoclaw")
            .with_decorations(false)
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(640.0, 480.0))
            .build(event_loop)?;

        let web_context = WebContext::new(Some(persistent_webdata_dir()));

        #[cfg(target_os = "linux")]
        let (
            overlay,
            body_paned,
            paned_programmatic,
            sidebar,
            topbar,
            url_entry,
            downloads_popover,
            startpage,
            settings,
            history_view,
            downloads_view,
            responsive_bar,
            devtools,
            palette,
            content_scroll,
            content_stage,
            content_box,
        ) = {
            theme::install_global_css();

            let gtk_win = window.gtk_window();
            if let Some(icon_pb) = theme::load_logo_pixbuf(64) {
                gtk_win.set_icon(Some(&icon_pb));
            }

            let vbox = window
                .default_vbox()
                .ok_or("Failed to retrieve default_vbox from window")?;

            let overlay = gtk::Overlay::new();
            let root_vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);
            root_vbox.style_context().add_class("shoclaw-shell");

            let topbar_drag = gtk::EventBox::new();
            topbar_drag.set_visible_window(true);
            let win_drag = gtk_win.clone();
            topbar_drag.connect_button_press_event(move |_, event| {
                if event.button() == 1 {
                    if event.event_type() == gtk::gdk::EventType::DoubleButtonPress {
                        if win_drag.is_maximized() {
                            win_drag.unmaximize();
                        } else {
                            win_drag.maximize();
                        }
                        return gtk::glib::Propagation::Stop;
                    }
                    let (root_x, root_y) = event.root();
                    win_drag.begin_move_drag(1, root_x as i32, root_y as i32, event.time());
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });

            let topbar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            topbar.style_context().add_class("shoclaw-topbar");

            let tb_sidebar = gtk::Button::new();
            tb_sidebar.set_image(Some(&icons::svg_image(icons::ICON_SIDEBAR, 15)));
            tb_sidebar.style_context().add_class("shoclaw-icon-btn");
            tb_sidebar.set_tooltip_text(Some("Toggle Sidebar (Ctrl+B)"));
            let p_sb = proxy.clone();
            tb_sidebar.connect_clicked(move |_| {
                let _ = p_sb.send_event(AppEvent::ToggleSidebar);
            });

            let tb_back = gtk::Button::new();
            tb_back.set_image(Some(&icons::svg_image(icons::ICON_BACK, 14)));
            tb_back.style_context().add_class("shoclaw-icon-btn");
            tb_back.set_tooltip_text(Some("Back (Alt+Left)"));
            let p_back = proxy.clone();
            tb_back.connect_clicked(move |_| {
                let _ = p_back.send_event(AppEvent::GoBack);
            });

            let tb_fwd = gtk::Button::new();
            tb_fwd.set_image(Some(&icons::svg_image(icons::ICON_FORWARD, 14)));
            tb_fwd.style_context().add_class("shoclaw-icon-btn");
            tb_fwd.set_tooltip_text(Some("Forward (Alt+Right)"));
            let p_fwd = proxy.clone();
            tb_fwd.connect_clicked(move |_| {
                let _ = p_fwd.send_event(AppEvent::GoForward);
            });

            let tb_reload = gtk::Button::new();
            tb_reload.set_image(Some(&icons::svg_image(icons::ICON_RELOAD, 13)));
            tb_reload.style_context().add_class("shoclaw-icon-btn");
            tb_reload.set_tooltip_text(Some("Reload (Ctrl+R)"));
            let p_reload = proxy.clone();
            tb_reload.connect_clicked(move |_| {
                let _ = p_reload.send_event(AppEvent::Reload);
            });

            let url_entry = gtk::Entry::new();
            url_entry.style_context().add_class("shoclaw-topbar-url");
            url_entry.set_hexpand(true);
            url_entry.set_placeholder_text(Some("Search or enter address"));
            let p_nav = proxy.clone();
            url_entry.connect_activate(move |entry| {
                let text = entry.text().trim().to_string();
                if !text.is_empty() {
                    let _ = p_nav.send_event(AppEvent::Navigate(text));
                }
            });

            let downloads_popover = DownloadsPopover::new(proxy.clone());
            downloads_popover.update(&downloads.entries);

            let devtools_btn = gtk::Button::new();
            devtools_btn.set_image(Some(&icons::svg_image(icons::ICON_DEVTOOLS, 14)));
            devtools_btn.style_context().add_class("shoclaw-icon-btn");
            devtools_btn.set_tooltip_text(Some("Developer Tools (F12)"));
            let p_dt = proxy.clone();
            devtools_btn.connect_clicked(move |_| {
                let _ = p_dt.send_event(AppEvent::ToggleDevTools);
            });

            let mobile_btn = gtk::Button::new();
            mobile_btn.set_image(Some(&icons::svg_image(icons::ICON_MOBILE, 14)));
            mobile_btn.style_context().add_class("shoclaw-icon-btn");
            mobile_btn.set_tooltip_text(Some("Responsive Design Mode (Ctrl+Shift+M)"));
            let p_mob = proxy.clone();
            mobile_btn.connect_clicked(move |_| {
                let _ = p_mob.send_event(AppEvent::ToggleResponsiveMode);
            });

            let win_controls = gtk::Box::new(gtk::Orientation::Horizontal, 2);

            let min_btn = gtk::Button::new();
            min_btn.set_image(Some(&icons::svg_image(icons::ICON_MINIMIZE, 12)));
            min_btn.style_context().add_class("shoclaw-win-btn");
            let win_min = gtk_win.clone();
            min_btn.connect_clicked(move |_| {
                win_min.iconify();
            });

            let max_btn = gtk::Button::new();
            max_btn.set_image(Some(&icons::svg_image(icons::ICON_MAXIMIZE, 11)));
            max_btn.style_context().add_class("shoclaw-win-btn");
            let win_max = gtk_win.clone();
            max_btn.connect_clicked(move |_| {
                if win_max.is_maximized() {
                    win_max.unmaximize();
                } else {
                    win_max.maximize();
                }
            });

            let close_btn = gtk::Button::new();
            close_btn.set_image(Some(&icons::svg_image(icons::ICON_CLOSE, 12)));
            close_btn.style_context().add_class("shoclaw-win-btn");
            close_btn.style_context().add_class("shoclaw-win-close");
            let p_quit = proxy.clone();
            close_btn.connect_clicked(move |_| {
                let _ = p_quit.send_event(AppEvent::Quit);
            });

            win_controls.pack_start(&min_btn, false, false, 0);
            win_controls.pack_start(&max_btn, false, false, 0);
            win_controls.pack_start(&close_btn, false, false, 0);

            let actions_box = gtk::Box::new(gtk::Orientation::Horizontal, 2);
            actions_box.pack_start(&mobile_btn, false, false, 0);
            actions_box.pack_start(&devtools_btn, false, false, 0);
            actions_box.pack_start(&downloads_popover.button, false, false, 0);

            topbar.pack_start(&tb_sidebar, false, false, 0);
            topbar.pack_start(&tb_back, false, false, 0);
            topbar.pack_start(&tb_fwd, false, false, 0);
            topbar.pack_start(&tb_reload, false, false, 0);
            topbar.pack_start(&url_entry, true, true, 8);
            topbar.pack_end(&win_controls, false, false, 0);
            topbar.pack_end(&actions_box, false, false, 4);
            topbar_drag.add(&topbar);

            let body_paned = gtk::Paned::new(gtk::Orientation::Horizontal);
            body_paned.set_hexpand(true);
            body_paned.set_vexpand(true);
            let paned_programmatic = std::rc::Rc::new(std::cell::Cell::new(false));

            let sidebar = NativeSidebar::new(proxy.clone());

            let viewport = gtk::Box::new(gtk::Orientation::Vertical, 0);
            viewport.style_context().add_class("shoclaw-viewport");
            viewport.set_hexpand(true);
            viewport.set_vexpand(true);

            let startpage = NativeStartpage::new(proxy.clone(), &config.shortcuts);
            let settings = NativeSettings::new(
                proxy.clone(),
                max_active_tabs,
                &homepage,
                &search_engine,
            );
            let history_view = NativeHistoryView::new(proxy.clone());
            history_view.update(&history.entries);
            let downloads_view = NativeDownloadsView::new(proxy.clone());
            downloads_view.update(&downloads.entries);

            let responsive_bar = ResponsiveBar::new(proxy.clone());
            let devtools = NativeDevTools::new(proxy.clone());

            let content_scroll =
                gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
            content_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
            content_scroll.set_hexpand(true);
            content_scroll.set_vexpand(true);

            let content_stage = gtk::Box::new(gtk::Orientation::Vertical, 0);
            content_stage.set_hexpand(true);
            content_stage.set_vexpand(true);

            let content_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
            content_box.set_hexpand(true);
            content_box.set_vexpand(true);
            content_stage.pack_start(&content_box, true, true, 0);
            content_scroll.add(&content_stage);

            viewport.pack_start(&responsive_bar.root, false, false, 0);
            viewport.pack_start(&startpage.root, true, true, 0);
            viewport.pack_start(&settings.root, true, true, 0);
            viewport.pack_start(&history_view.root, true, true, 0);
            viewport.pack_start(&downloads_view.root, true, true, 0);
            viewport.pack_start(&content_scroll, true, true, 0);
            viewport.pack_end(&devtools.root, false, false, 0);

            body_paned.pack1(&sidebar.root, false, true);
            body_paned.pack2(&viewport, true, false);

            {
                let prog = paned_programmatic.clone();
                let p_drag = proxy.clone();
                body_paned.connect_position_notify(move |paned| {
                    if prog.get() {
                        return;
                    }
                    let pos = paned.position();
                    if pos == 0 {
                        return;
                    }
                    let clamped = pos.clamp(48, 360);
                    if clamped != pos {
                        prog.set(true);
                        paned.set_position(clamped);
                        prog.set(false);
                    }
                    let _ = p_drag.send_event(AppEvent::ResizeSidebar(clamped));
                });
            }

            root_vbox.pack_start(&topbar_drag, false, false, 0);
            root_vbox.pack_start(&body_paned, true, true, 0);

            let palette = NativePalette::new(proxy.clone());

            overlay.add(&root_vbox);
            overlay.add_overlay(&palette.backdrop);
            vbox.pack_start(&overlay, true, true, 0);

            overlay.show_all();
            palette.close();
            devtools.root.set_visible(false);
            sidebar.set_mode_immediate(sidebar_mode, &body_paned, &paned_programmatic);
            settings.root.set_visible(false);
            history_view.root.set_visible(false);
            downloads_view.root.set_visible(false);
            responsive_bar.root.set_visible(false);
            content_scroll.set_visible(false);

            (
                overlay,
                body_paned,
                paned_programmatic,
                sidebar,
                topbar,
                url_entry,
                downloads_popover,
                startpage,
                settings,
                history_view,
                downloads_view,
                responsive_bar,
                devtools,
                palette,
                content_scroll,
                content_stage,
                content_box,
            )
        };

        let current_title = Arc::new(Mutex::new("Shoclaw".to_string()));
        let audio_states = Arc::new(Mutex::new(HashMap::new()));
        let tabs = TabManager::new(max_active_tabs);
        let layout = UiLayout::new(sidebar_mode);

        let mut browser_window = Self {
            window,
            config,
            tabs,
            closed_tab_urls: Vec::new(),
            history,
            downloads,
            download_hooked: false,
            web_context,
            current_title,
            audio_states,
            layout,
            last_sidebar_bucket: 2,
            is_devtools_open: false,
            is_responsive_mode: false,
            is_palette_open: false,
            homepage,
            search_engine,
            proxy,
            #[cfg(target_os = "linux")]
            overlay,
            #[cfg(target_os = "linux")]
            body_paned,
            #[cfg(target_os = "linux")]
            paned_programmatic,
            #[cfg(target_os = "linux")]
            sidebar,
            #[cfg(target_os = "linux")]
            topbar,
            #[cfg(target_os = "linux")]
            url_entry,
            #[cfg(target_os = "linux")]
            downloads_popover,
            #[cfg(target_os = "linux")]
            startpage,
            #[cfg(target_os = "linux")]
            settings,
            #[cfg(target_os = "linux")]
            history_view,
            #[cfg(target_os = "linux")]
            downloads_view,
            #[cfg(target_os = "linux")]
            responsive_bar,
            #[cfg(target_os = "linux")]
            devtools,
            #[cfg(target_os = "linux")]
            palette,
            #[cfg(target_os = "linux")]
            content_scroll,
            #[cfg(target_os = "linux")]
            content_stage,
            #[cfg(target_os = "linux")]
            content_box,
        };

        browser_window.open_tab(&initial_url)?;
        browser_window.sync_sidebar_ui();

        Ok(browser_window)
    }

    #[cfg(target_os = "linux")]
    fn sync_active_surface(&self, focus_startpage: bool) {
        let active_url = self
            .tabs
            .active_tab()
            .map(|t| t.url.as_str())
            .unwrap_or("shoclaw://start");

        self.startpage.root.set_visible(false);
        self.settings.root.set_visible(false);
        self.history_view.root.set_visible(false);
        self.downloads_view.root.set_visible(false);
        self.content_scroll.set_visible(false);

        match active_url {
            "shoclaw://start" => {
                self.url_entry.set_text("");
                self.startpage.root.set_visible(true);
                if focus_startpage {
                    self.startpage.focus_search();
                }
            }
            "shoclaw://settings" => {
                self.url_entry.set_text("shoclaw://settings");
                self.settings.root.set_visible(true);
            }
            "shoclaw://history" => {
                self.url_entry.set_text("shoclaw://history");
                self.history_view.update(&self.history.entries);
                self.history_view.root.set_visible(true);
            }
            "shoclaw://downloads" => {
                self.url_entry.set_text("shoclaw://downloads");
                self.downloads_view.update(&self.downloads.entries);
                self.downloads_view.root.set_visible(true);
            }
            url => {
                self.url_entry.set_text(url);
                self.content_scroll.set_visible(true);
                if let Some(wv) = self.active_webview() {
                    let widget = wv.webview();
                    widget.set_visible(true);
                    widget.grab_focus();
                }
                self.apply_responsive_layout();
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn sync_active_surface(&self, _focus_startpage: bool) {}

    fn spawn_content_webview(
        &mut self,
        tab_id: u64,
        url: &str,
    ) -> Result<WebView, Box<dyn std::error::Error>> {
        let proxy = self.proxy.clone();
        let title_clone = self.current_title.clone();
        let audio_states_clone = self.audio_states.clone();

        let audio_script = r#"
            (function() {
                function checkMedia() {
                    const media = document.querySelectorAll('audio, video');
                    let playing = false;
                    for (const el of media) {
                        if (!el.paused && !el.ended && el.currentTime > 0) {
                            playing = true;
                            break;
                        }
                    }
                    if (window.ipc) {
                        window.ipc.postMessage(JSON.stringify({ type: 'audio_state', playing: playing }));
                    }
                }
                document.addEventListener('play', checkMedia, true);
                document.addEventListener('pause', checkMedia, true);
                document.addEventListener('ended', checkMedia, true);

                window.addEventListener('keydown', function(e) {
                    if ((e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === 'k' || e.code === 'KeyK')) {
                        e.preventDefault();
                        if (window.ipc) {
                            window.ipc.postMessage(JSON.stringify({ type: 'toggle_palette' }));
                        }
                    }
                }, true);
            })();
        "#;

        let proxy_title = proxy.clone();
        let builder = WebViewBuilder::new_with_web_context(&mut self.web_context)
            .with_url(url)
            .with_devtools(true)
            .with_initialization_script(audio_script)
            .with_initialization_script(DEVTOOLS_BRIDGE_JS)
            .with_document_title_changed_handler(move |title| {
                if let Ok(mut lock) = title_clone.lock() {
                    *lock = title.clone();
                }
                let _ = proxy_title.send_event(AppEvent::TitleChanged { tab_id, title });
            })
            .with_ipc_handler(move |req| {
                let body = req.body();
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
                    if let Some(msg_type) = val.get("type").and_then(|v| v.as_str()) {
                        match msg_type {
                            "audio_state" => {
                                let playing =
                                    val.get("playing").and_then(|v| v.as_bool()).unwrap_or(false);
                                if let Ok(mut states) = audio_states_clone.lock() {
                                    states.insert(tab_id, playing);
                                }
                                let _ = proxy.send_event(AppEvent::AudioState { tab_id, playing });
                            }
                            "navigate" => {
                                if let Some(target_url) = val.get("url").and_then(|v| v.as_str()) {
                                    let _ = proxy
                                        .send_event(AppEvent::Navigate(target_url.to_string()));
                                }
                            }
                            "toggle_palette" => {
                                let _ = proxy.send_event(AppEvent::TogglePalette);
                            }
                            "dt_console" => {
                                let level = val
                                    .get("level")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("log")
                                    .to_string();
                                let message = val
                                    .get("message")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let _ = proxy.send_event(AppEvent::DevToolsConsole { level, message });
                            }
                            "dt_dom_tree" => {
                                if let Some(items_val) = val.get("items") {
                                    if let Ok(items) =
                                        serde_json::from_value::<Vec<DomTreeItem>>(items_val.clone())
                                    {
                                        let _ = proxy.send_event(AppEvent::DevToolsDomTree(items));
                                    }
                                }
                            }
                            "dt_selected" => {
                                if let Some(info_val) = val.get("info") {
                                    if let Ok(info) = serde_json::from_value::<SelectedElementInfo>(
                                        info_val.clone(),
                                    ) {
                                        let _ = proxy.send_event(AppEvent::DevToolsSelected(info));
                                    }
                                }
                            }
                            "dt_network" => {
                                if let Some(text) = val.get("text").and_then(|v| v.as_str()) {
                                    let _ = proxy
                                        .send_event(AppEvent::DevToolsNetwork(text.to_string()));
                                }
                            }
                            "dt_storage" => {
                                if let Some(text) = val.get("text").and_then(|v| v.as_str()) {
                                    let _ = proxy
                                        .send_event(AppEvent::DevToolsStorage(text.to_string()));
                                }
                            }
                            _ => {}
                        }
                    }
                }
            });

        #[cfg(target_os = "linux")]
        let webview = {
            use gtk::prelude::*;
            let wv = builder.build_gtk(&self.content_box)?;
            let proxy_key = self.proxy.clone();
            let active_tab_id = tab_id;
            let widget = wv.webview();
            widget.set_hexpand(true);
            widget.set_vexpand(true);
            self.content_box
                .set_child_packing(&widget, true, true, 0, gtk::PackType::Start);

            widget.connect_key_press_event(move |_widget, event| {
                use gtk::gdk::keys::constants as keys;
                let keyval = event.keyval();
                let state = event.state();
                let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
                let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
                let alt = state.contains(gtk::gdk::ModifierType::MOD1_MASK);

                if keyval == keys::F12 || (ctrl && shift && (keyval == keys::i || keyval == keys::I)) {
                    let _ = proxy_key.send_event(AppEvent::ToggleDevTools);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && shift && (keyval == keys::m || keyval == keys::M) {
                    let _ = proxy_key.send_event(AppEvent::ToggleResponsiveMode);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && (keyval == keys::k || keyval == keys::K) {
                    let _ = proxy_key.send_event(AppEvent::TogglePalette);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && (keyval == keys::l || keyval == keys::L) {
                    let _ = proxy_key.send_event(AppEvent::FocusUrlBar);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && (keyval == keys::h || keyval == keys::H) {
                    let _ = proxy_key.send_event(AppEvent::OpenHistory);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && (keyval == keys::j || keyval == keys::J) {
                    let _ = proxy_key.send_event(AppEvent::OpenDownloads);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && keyval == keys::comma {
                    let _ = proxy_key.send_event(AppEvent::OpenSettings);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && shift && (keyval == keys::t || keyval == keys::T) {
                    let _ = proxy_key.send_event(AppEvent::ReopenClosedTab);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && !shift && (keyval == keys::t || keyval == keys::T) {
                    let _ = proxy_key.send_event(AppEvent::NewTab);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && (keyval == keys::w || keyval == keys::W) {
                    let _ = proxy_key.send_event(AppEvent::CloseTab(active_tab_id));
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && !shift && (keyval == keys::b || keyval == keys::B) {
                    let _ = proxy_key.send_event(AppEvent::ToggleSidebar);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && shift && (keyval == keys::b || keyval == keys::B) {
                    let _ = proxy_key.send_event(AppEvent::ToggleSidebarHidden);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && (keyval == keys::r || keyval == keys::R) {
                    let _ = proxy_key.send_event(AppEvent::Reload);
                    return gtk::glib::Propagation::Stop;
                }
                if alt && keyval == keys::Left {
                    let _ = proxy_key.send_event(AppEvent::GoBack);
                    return gtk::glib::Propagation::Stop;
                }
                if alt && keyval == keys::Right {
                    let _ = proxy_key.send_event(AppEvent::GoForward);
                    return gtk::glib::Propagation::Stop;
                }

                gtk::glib::Propagation::Proceed
            });
            wv
        };

        #[cfg(not(target_os = "linux"))]
        let webview = builder.build(&self.window)?;

        #[cfg(target_os = "linux")]
        {
            use webkit2gtk::{
                CookieManagerExt, DownloadExt, SettingsExt, URIRequestExt, WebContextExt,
                WebViewExt, WebsiteDataManagerExt,
            };
            let wk = webview.webview();
            if let Some(settings) = WebViewExt::settings(&wk) {
                settings.set_enable_developer_extras(true);
                settings.set_media_playback_requires_user_gesture(true);
                settings.set_enable_smooth_scrolling(true);
                settings.set_enable_back_forward_navigation_gestures(true);
                settings.set_enable_webgl(true);
            }
            if let Some(ctx) = wk.context() {
                #[allow(deprecated)]
                ctx.set_tls_errors_policy(webkit2gtk::TLSErrorsPolicy::Ignore);
                if let Some(dm) = ctx.website_data_manager() {
                    dm.set_tls_errors_policy(webkit2gtk::TLSErrorsPolicy::Ignore);
                    if let Some(cm) = dm.cookie_manager() {
                        let cookie_path = persistent_webdata_dir().join("cookies.sqlite");
                        if let Some(p) = cookie_path.to_str() {
                            cm.set_persistent_storage(
                                p,
                                webkit2gtk::CookiePersistentStorage::Sqlite,
                            );
                        }
                        cm.set_accept_policy(webkit2gtk::CookieAcceptPolicy::NoThirdParty);
                    }
                }

                if !self.download_hooked {
                    self.download_hooked = true;
                    static DL_COUNTER: AtomicU64 = AtomicU64::new(1);
                    let proxy_dl = self.proxy.clone();

                    ctx.connect_download_started(move |_ctx, download| {
                        let dl_id = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs() * 1000)
                            .unwrap_or(0)
                            + DL_COUNTER.fetch_add(1, Ordering::Relaxed);

                        let url = download
                            .request()
                            .and_then(|r| r.uri())
                            .map(|u| u.to_string())
                            .unwrap_or_default();
                        let started_at = current_time_hhmm();
                        let filename_rc = Arc::new(Mutex::new("download".to_string()));
                        let dest_rc = Arc::new(Mutex::new(String::new()));

                        {
                            let fname_c = filename_rc.clone();
                            let dest_c = dest_rc.clone();
                            let p_dec = proxy_dl.clone();
                            let url_c = url.clone();
                            let started_c = started_at.clone();
                            download.connect_decide_destination(move |dl, suggested| {
                                let clean = if suggested.is_empty() {
                                    "download.bin".to_string()
                                } else {
                                    suggested.to_string()
                                };
                                let mut dest = crate::storage::downloads_dir().join(&clean);
                                if dest.exists() {
                                    dest = crate::storage::downloads_dir()
                                        .join(format!("{}_{}", dl_id % 10000, clean));
                                }
                                let dest_str = dest.to_string_lossy().to_string();
                                dl.set_destination(&format!("file://{}", dest_str));
                                if let Ok(mut f) = fname_c.lock() {
                                    *f = clean.clone();
                                }
                                if let Ok(mut d) = dest_c.lock() {
                                    *d = dest_str.clone();
                                }
                                let _ = p_dec.send_event(AppEvent::DownloadUpdated(DownloadEntry {
                                    id: dl_id,
                                    filename: clean,
                                    url: url_c.clone(),
                                    destination: dest_str,
                                    progress: 0.0,
                                    received_bytes: 0,
                                    status: DownloadStatus::InProgress,
                                    started_at: started_c.clone(),
                                }));
                                true
                            });
                        }

                        {
                            let fname_c = filename_rc.clone();
                            let dest_c = dest_rc.clone();
                            let p_prog = proxy_dl.clone();
                            let url_c = url.clone();
                            let started_c = started_at.clone();
                            download.connect_received_data(move |dl, _chunk| {
                                let filename = fname_c
                                    .lock()
                                    .map(|f| f.clone())
                                    .unwrap_or_else(|_| "download".to_string());
                                let destination = dest_c
                                    .lock()
                                    .map(|d| d.clone())
                                    .unwrap_or_default();
                                let _ = p_prog.send_event(AppEvent::DownloadUpdated(
                                    DownloadEntry {
                                        id: dl_id,
                                        filename,
                                        url: url_c.clone(),
                                        destination,
                                        progress: dl.estimated_progress(),
                                        received_bytes: dl.received_data_length(),
                                        status: DownloadStatus::InProgress,
                                        started_at: started_c.clone(),
                                    },
                                ));
                            });
                        }

                        {
                            let fname_c = filename_rc.clone();
                            let dest_c = dest_rc.clone();
                            let p_done = proxy_dl.clone();
                            let url_c = url.clone();
                            let started_c = started_at.clone();
                            download.connect_finished(move |dl| {
                                let filename = fname_c
                                    .lock()
                                    .map(|f| f.clone())
                                    .unwrap_or_else(|_| "download".to_string());
                                let destination = dest_c
                                    .lock()
                                    .map(|d| d.clone())
                                    .unwrap_or_default();
                                let _ = p_done.send_event(AppEvent::DownloadUpdated(
                                    DownloadEntry {
                                        id: dl_id,
                                        filename,
                                        url: url_c.clone(),
                                        destination,
                                        progress: 1.0,
                                        received_bytes: dl.received_data_length(),
                                        status: DownloadStatus::Completed,
                                        started_at: started_c.clone(),
                                    },
                                ));
                            });
                        }

                        {
                            let fname_c = filename_rc.clone();
                            let dest_c = dest_rc.clone();
                            let p_fail = proxy_dl.clone();
                            let url_c = url.clone();
                            let started_c = started_at.clone();
                            download.connect_failed(move |dl, _err| {
                                let filename = fname_c
                                    .lock()
                                    .map(|f| f.clone())
                                    .unwrap_or_else(|_| "download".to_string());
                                let destination = dest_c
                                    .lock()
                                    .map(|d| d.clone())
                                    .unwrap_or_default();
                                let _ = p_fail.send_event(AppEvent::DownloadUpdated(
                                    DownloadEntry {
                                        id: dl_id,
                                        filename,
                                        url: url_c.clone(),
                                        destination,
                                        progress: dl.estimated_progress(),
                                        received_bytes: dl.received_data_length(),
                                        status: DownloadStatus::Failed,
                                        started_at: started_c.clone(),
                                    },
                                ));
                            });
                        }
                    });
                }
            }
            let proxy_uri = self.proxy.clone();
            wk.connect_uri_notify(move |wv| {
                if let Some(uri) = wv.uri() {
                    let _ = proxy_uri.send_event(AppEvent::UrlChanged {
                        tab_id,
                        url: uri.to_string(),
                    });
                }
            });
            wk.connect_load_failed_with_tls_errors(|wv, failing_uri, cert, _errors| {
                if let Some(host) = failing_uri
                    .split("://")
                    .nth(1)
                    .and_then(|s| s.split('/').next())
                    .and_then(|s| s.split(':').next())
                {
                    if let Some(ctx) = wv.context() {
                        ctx.allow_tls_certificate_for_host(cert, host);
                    }
                }
                true
            });
            wk.connect_web_process_terminated(|_wv, reason| {
                eprintln!("[WebKit Guard] WebProcess terminated: {:?}", reason);
            });
        }

        Ok(webview)
    }

    pub fn sync_audio_states(&mut self) {
        if let Ok(lock) = self.audio_states.lock() {
            for (&tab_id, &playing) in lock.iter() {
                if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                    tab.is_audio_playing = playing;
                }
            }
        }
    }

    pub fn open_tab(&mut self, url: &str) -> Result<u64, Box<dyn std::error::Error>> {
        self.sync_audio_states();

        if let Some(active_tab) = self.tabs.active_tab() {
            if let Some(wv) = &active_tab.webview {
                let _ = wv.set_visible(false);
                #[cfg(target_os = "linux")]
                wv.webview().set_visible(false);
            }
        }

        let (new_id, hibernated_ids) = self.tabs.create_tab(url);

        if is_internal_page(url) {
            if let Some(tab) = self.tabs.get_tab_mut(new_id) {
                tab.title = internal_page_title(url).to_string();
            }
            self.sync_active_surface(url == "shoclaw://start");
        } else {
            let webview = self.spawn_content_webview(new_id, url)?;
            let _ = webview.set_visible(true);
            #[cfg(target_os = "linux")]
            webview.webview().set_visible(true);

            if let Some(tab) = self.tabs.get_tab_mut(new_id) {
                tab.attach_webview(webview);
            }
            self.sync_active_surface(false);
        }

        for hib_id in hibernated_ids {
            if let Some(tab) = self.tabs.get_tab_mut(hib_id) {
                tab.detach_webview();
            }
        }

        if let Some(active) = self.tabs.active_tab() {
            self.window
                .set_title(&format!("{} - Shoclaw", active.title));
        }

        self.dump_memory_summary();
        self.sync_sidebar_ui();
        Ok(new_id)
    }

    fn open_or_switch_internal(&mut self, url: &str) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(existing) = self
            .tabs
            .tabs
            .iter()
            .find(|t| t.url == url)
            .map(|t| t.id)
        {
            self.switch_tab(existing)?;
        } else {
            self.open_tab(url)?;
        }
        Ok(())
    }

    pub fn open_settings(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.open_or_switch_internal("shoclaw://settings")
    }

    pub fn open_history(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.open_or_switch_internal("shoclaw://history")
    }

    pub fn open_downloads(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.open_or_switch_internal("shoclaw://downloads")
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        #[cfg(target_os = "linux")]
        self.history_view.update(&self.history.entries);
    }

    pub fn clear_downloads(&mut self) {
        self.downloads.clear_completed();
        #[cfg(target_os = "linux")]
        {
            self.downloads_view.update(&self.downloads.entries);
            self.downloads_popover.update(&self.downloads.entries);
        }
    }

    pub fn handle_download_updated(&mut self, entry: DownloadEntry) {
        self.downloads.upsert(entry);
        #[cfg(target_os = "linux")]
        {
            self.downloads_popover.update(&self.downloads.entries);
            self.downloads_view.update(&self.downloads.entries);
        }
    }

    pub fn toggle_devtools(&mut self) {
        self.is_devtools_open = !self.is_devtools_open;
        #[cfg(target_os = "linux")]
        {
            self.devtools.set_open(self.is_devtools_open);
            if self.is_devtools_open {
                self.refresh_devtools_tab("elements");
            } else if let Some(wv) = self.active_webview() {
                let _ = wv.evaluate_script(
                    "if (window.__shoclaw_clear_highlight) window.__shoclaw_clear_highlight();",
                );
            }
        }
    }

    pub fn toggle_element_picker(&self) {
        if let Some(wv) = self.active_webview() {
            let _ = wv.evaluate_script(
                "if (window.__shoclaw_toggle_picker) window.__shoclaw_toggle_picker();",
            );
        }
    }

    pub fn select_devtools_node(&self, idx: usize) {
        if let Some(wv) = self.active_webview() {
            let script = format!(
                "if (window.__shoclaw_select_node) window.__shoclaw_select_node({});",
                idx
            );
            let _ = wv.evaluate_script(&script);
        }
    }

    pub fn apply_devtools_style(&self, css: &str) {
        if let Some(wv) = self.active_webview() {
            if let Ok(escaped) = serde_json::to_string(css) {
                let script = format!(
                    "if (window.__shoclaw_apply_style) window.__shoclaw_apply_style({});",
                    escaped
                );
                let _ = wv.evaluate_script(&script);
            }
        }
    }

    pub fn refresh_devtools_tab(&self, tab_name: &str) {
        if let Some(wv) = self.active_webview() {
            match tab_name {
                "elements" => {
                    let _ = wv.evaluate_script(
                        "if (window.__shoclaw_inspect_dom) window.__shoclaw_inspect_dom();",
                    );
                }
                "network" => {
                    let _ = wv.evaluate_script(
                        "if (window.__shoclaw_inspect_network) window.__shoclaw_inspect_network();",
                    );
                }
                "storage" => {
                    let _ = wv.evaluate_script(
                        "if (window.__shoclaw_inspect_storage) window.__shoclaw_inspect_storage();",
                    );
                }
                _ => {}
            }
        }
    }

    pub fn eval_devtools_js(&self, code: &str) {
        #[cfg(target_os = "linux")]
        self.devtools.append_console("log", code);

        if let Some(wv) = self.active_webview() {
            if let Ok(escaped) = serde_json::to_string(code) {
                let script = format!(
                    "if (window.__shoclaw_eval) window.__shoclaw_eval({});",
                    escaped
                );
                let _ = wv.evaluate_script(&script);
            }
        }
    }

    pub fn toggle_responsive_mode(&mut self) {
        self.is_responsive_mode = !self.is_responsive_mode;
        #[cfg(target_os = "linux")]
        {
            self.responsive_bar.root.set_visible(self.is_responsive_mode);
            self.apply_responsive_layout();
        }
    }

    pub fn set_responsive_size(&self, width: i32, height: i32) {
        #[cfg(target_os = "linux")]
        if self.is_responsive_mode {
            self.apply_responsive_dimensions(width, height);
        }
    }

    #[cfg(target_os = "linux")]
    fn apply_responsive_layout(&self) {
        if self.is_responsive_mode {
            let (w, h) = self.responsive_bar.current_size();
            self.apply_responsive_dimensions(w, h);
        } else {
            self.content_box.set_hexpand(true);
            self.content_box.set_vexpand(true);
            self.content_box.set_halign(gtk::Align::Fill);
            self.content_box.set_valign(gtk::Align::Fill);
            self.content_box.set_size_request(-1, -1);
            self.content_box
                .style_context()
                .remove_class("shoclaw-rdm-active");
            self.content_stage.set_child_packing(
                &self.content_box,
                true,
                true,
                0,
                gtk::PackType::Start,
            );
            if let Some(wv) = self.active_webview() {
                let widget = wv.webview();
                widget.set_hexpand(true);
                widget.set_vexpand(true);
                widget.set_size_request(-1, -1);
                self.content_box.set_child_packing(
                    &widget,
                    true,
                    true,
                    0,
                    gtk::PackType::Start,
                );
            }
            self.content_stage.queue_resize();
        }
    }

    #[cfg(target_os = "linux")]
    fn apply_responsive_dimensions(&self, width: i32, height: i32) {
        let w = width.clamp(240, 2560);
        let h = height.clamp(320, 2560);
        self.content_box.set_hexpand(false);
        self.content_box.set_vexpand(false);
        self.content_box.set_halign(gtk::Align::Center);
        self.content_box.set_valign(gtk::Align::Center);
        self.content_box.set_size_request(w, h);
        self.content_box
            .style_context()
            .add_class("shoclaw-rdm-active");
        self.content_stage.set_child_packing(
            &self.content_box,
            false,
            false,
            16,
            gtk::PackType::Start,
        );
        if let Some(wv) = self.active_webview() {
            let widget = wv.webview();
            widget.set_hexpand(false);
            widget.set_vexpand(false);
            widget.set_size_request(w, h);
            self.content_box.set_child_packing(
                &widget,
                false,
                false,
                0,
                gtk::PackType::Start,
            );
        }
        self.content_stage.queue_resize();
    }

    pub fn resize_sidebar(&mut self, raw_width: i32) {
        #[cfg(target_os = "linux")]
        {
            let new_mode = self.sidebar.set_width_drag(raw_width);
            self.layout.mode = new_mode;
            let bucket = match raw_width {
                w if w < 110 => 0,
                w if w < 175 => 1,
                w if w < 260 => 2,
                _ => 3,
            };
            if bucket != self.last_sidebar_bucket {
                self.last_sidebar_bucket = bucket;
                self.sync_sidebar_ui();
            }
        }
    }

    pub fn focus_url_bar(&self) {
        #[cfg(target_os = "linux")]
        {
            self.url_entry.grab_focus();
            self.url_entry.select_region(0, -1);
        }
    }

    pub fn toggle_pin_tab(&mut self, tab_id: u64) {
        if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
            tab.is_pinned = !tab.is_pinned;
        }
        self.sync_sidebar_ui();
    }

    pub fn reload_tab(&self, tab_id: u64) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(tab) = self.tabs.get_tab(tab_id) {
            if let Some(wv) = &tab.webview {
                execute_navigation(wv, &NavigationAction::Reload)?;
            }
        }
        Ok(())
    }

    pub fn unload_tab(&mut self, tab_id: u64) {
        if self.tabs.active_tab_id == Some(tab_id) {
            return;
        }
        if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
            tab.detach_webview();
        }
        self.sync_sidebar_ui();
    }

    pub fn duplicate_tab(&mut self, tab_id: u64) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(url) = self.tabs.get_tab(tab_id).map(|t| t.url.clone()) {
            self.open_tab(&url)?;
        }
        Ok(())
    }

    pub fn close_other_tabs(&mut self, keep_id: u64) -> Result<(), Box<dyn std::error::Error>> {
        let to_close: Vec<u64> = self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.id != keep_id && !t.is_pinned)
            .map(|t| t.id)
            .collect();
        for id in to_close {
            let _ = self.close_tab(id);
        }
        self.switch_tab(keep_id)?;
        Ok(())
    }

    pub fn reopen_closed_tab(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(url) = self.closed_tab_urls.pop() {
            self.open_tab(&url)?;
        }
        Ok(())
    }

    pub fn update_max_active_tabs(&mut self, max_tabs: usize) {
        let clamped = max_tabs.max(1);
        self.tabs.max_active_tabs = clamped;
        self.config.performance.max_active_tabs = clamped;
        let _ = self.config.save();
        let hibernated = self.tabs.enforce_hibernation_limit();
        for hib_id in hibernated {
            if let Some(tab) = self.tabs.get_tab_mut(hib_id) {
                tab.detach_webview();
            }
        }
        self.dump_memory_summary();
        self.sync_sidebar_ui();
    }

    pub fn update_search_engine(&mut self, template: String) {
        self.search_engine = template.clone();
        self.config.general.search_engine = template;
        let _ = self.config.save();
    }

    pub fn add_shortcut(&mut self, name: String, url: String) {
        self.config.shortcuts.push(ShortcutConfig { name, url });
        let _ = self.config.save();
        #[cfg(target_os = "linux")]
        self.startpage.render_shortcuts(&self.config.shortcuts);
    }

    pub fn edit_shortcut(&mut self, index: usize, name: String, url: String) {
        if let Some(slot) = self.config.shortcuts.get_mut(index) {
            slot.name = name;
            slot.url = url;
            let _ = self.config.save();
            #[cfg(target_os = "linux")]
            self.startpage.render_shortcuts(&self.config.shortcuts);
        }
    }

    pub fn remove_shortcut(&mut self, index: usize) {
        if index < self.config.shortcuts.len() {
            self.config.shortcuts.remove(index);
            let _ = self.config.save();
            #[cfg(target_os = "linux")]
            self.startpage.render_shortcuts(&self.config.shortcuts);
        }
    }

    pub fn switch_tab(&mut self, target_id: u64) -> Result<bool, Box<dyn std::error::Error>> {
        if self.tabs.active_tab_id == Some(target_id) {
            return Ok(true);
        }

        self.sync_audio_states();

        if let Some(curr_active) = self.tabs.active_tab() {
            if let Some(wv) = &curr_active.webview {
                let _ = wv.set_visible(false);
                #[cfg(target_os = "linux")]
                wv.webview().set_visible(false);
            }
        }

        let target_url = self
            .tabs
            .get_tab(target_id)
            .map(|t| t.url.clone())
            .unwrap_or_else(|| "shoclaw://start".to_string());

        let internal = is_internal_page(&target_url);
        let needs_wake = !internal
            && self
                .tabs
                .get_tab(target_id)
                .map(|t| t.webview.is_none())
                .unwrap_or(false);

        if needs_wake {
            let webview = self.spawn_content_webview(target_id, &target_url)?;
            let _ = webview.set_visible(true);
            #[cfg(target_os = "linux")]
            webview.webview().set_visible(true);

            if let Some(tab) = self.tabs.get_tab_mut(target_id) {
                tab.attach_webview(webview);
            }
        } else if !internal {
            if let Some(tab) = self.tabs.get_tab(target_id) {
                if let Some(wv) = &tab.webview {
                    let _ = wv.set_visible(true);
                    #[cfg(target_os = "linux")]
                    wv.webview().set_visible(true);
                }
            }
        }

        let (success, hibernated_ids) = self.tabs.switch_to_tab(target_id);
        self.sync_active_surface(target_url == "shoclaw://start");

        for hib_id in hibernated_ids {
            if let Some(tab) = self.tabs.get_tab_mut(hib_id) {
                tab.detach_webview();
            }
        }

        if let Some(active) = self.tabs.active_tab() {
            self.window
                .set_title(&format!("{} - Shoclaw", active.title));
        }

        self.dump_memory_summary();
        self.sync_sidebar_ui();
        Ok(success)
    }

    pub fn close_tab(&mut self, target_id: u64) -> Result<Option<u64>, Box<dyn std::error::Error>> {
        if let Some(url) = self.tabs.get_tab(target_id).map(|t| t.url.clone()) {
            if !is_internal_page(&url) {
                self.closed_tab_urls.push(url);
                if self.closed_tab_urls.len() > 25 {
                    self.closed_tab_urls.remove(0);
                }
            }
        }

        if let Ok(mut states) = self.audio_states.lock() {
            states.remove(&target_id);
        }

        let next_active = self.tabs.close_tab(target_id);

        if let Some(next_id) = next_active {
            let next_url = self
                .tabs
                .get_tab(next_id)
                .map(|t| t.url.clone())
                .unwrap_or_else(|| "shoclaw://start".to_string());

            let internal = is_internal_page(&next_url);
            let needs_wake = !internal
                && self
                    .tabs
                    .get_tab(next_id)
                    .map(|t| t.webview.is_none())
                    .unwrap_or(false);

            if needs_wake {
                let webview = self.spawn_content_webview(next_id, &next_url)?;
                let _ = webview.set_visible(true);
                #[cfg(target_os = "linux")]
                webview.webview().set_visible(true);

                if let Some(tab) = self.tabs.get_tab_mut(next_id) {
                    tab.attach_webview(webview);
                }
            } else if !internal {
                if let Some(tab) = self.tabs.get_tab(next_id) {
                    if let Some(wv) = &tab.webview {
                        let _ = wv.set_visible(true);
                        #[cfg(target_os = "linux")]
                        wv.webview().set_visible(true);
                    }
                }
            }

            self.sync_active_surface(next_url == "shoclaw://start");

            if let Some(active) = self.tabs.active_tab() {
                self.window
                    .set_title(&format!("{} - Shoclaw", active.title));
            }
        }

        self.dump_memory_summary();
        self.sync_sidebar_ui();
        Ok(next_active)
    }

    pub fn close_active_tab(&mut self) -> Result<Option<u64>, Box<dyn std::error::Error>> {
        match self.tabs.active_tab_id {
            Some(id) => self.close_tab(id),
            None => Ok(None),
        }
    }

    pub fn next_tab(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(next_id) = self.tabs.next_tab_id() {
            self.switch_tab(next_id)?;
        }
        Ok(())
    }

    pub fn prev_tab(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(prev_id) = self.tabs.prev_tab_id() {
            self.switch_tab(prev_id)?;
        }
        Ok(())
    }

    pub fn active_webview(&self) -> Option<&WebView> {
        self.tabs.active_tab().and_then(|t| t.webview.as_ref())
    }

    pub fn navigate_active(&mut self, input: &str) -> Result<(), Box<dyn std::error::Error>> {
        let target_url = normalize_url(input, &self.search_engine);
        let active_id = match self.tabs.active_tab_id {
            Some(id) => id,
            None => return Ok(()),
        };

        if is_internal_page(&target_url) {
            let page_title = internal_page_title(&target_url);
            if let Some(tab) = self.tabs.get_tab_mut(active_id) {
                tab.url = target_url.clone();
                tab.title = page_title.to_string();
                tab.webview = None;
                tab.mark_active();
            }
            self.sync_active_surface(target_url == "shoclaw://start");
            self.window.set_title(&format!("{} - Shoclaw", page_title));
            self.sync_sidebar_ui();
            return Ok(());
        }

        let has_webview = self
            .tabs
            .get_tab(active_id)
            .map(|t| t.webview.is_some())
            .unwrap_or(false);

        if has_webview {
            if let Some(tab) = self.tabs.get_tab_mut(active_id) {
                tab.url = target_url.clone();
                if let Some(wv) = &tab.webview {
                    execute_navigation(wv, &NavigationAction::LoadUrl(target_url))?;
                }
            }
            self.sync_active_surface(false);
        } else {
            let webview = self.spawn_content_webview(active_id, &target_url)?;
            let _ = webview.set_visible(true);
            #[cfg(target_os = "linux")]
            webview.webview().set_visible(true);

            if let Some(tab) = self.tabs.get_tab_mut(active_id) {
                tab.url = target_url.clone();
                tab.title = target_url;
                tab.attach_webview(webview);
            }
            self.sync_active_surface(false);
        }

        self.sync_sidebar_ui();
        Ok(())
    }

    pub fn reload_active(&self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(wv) = self.active_webview() {
            execute_navigation(wv, &NavigationAction::Reload)?;
        }
        Ok(())
    }

    pub fn back_active(&self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(wv) = self.active_webview() {
            execute_navigation(wv, &NavigationAction::Back)?;
        }
        Ok(())
    }

    pub fn forward_active(&self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(wv) = self.active_webview() {
            execute_navigation(wv, &NavigationAction::Forward)?;
        }
        Ok(())
    }

    pub fn toggle_sidebar(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.layout.toggle_mode();
        self.update_sidebar_mode()
    }

    pub fn toggle_sidebar_hidden(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.layout.toggle_hidden();
        self.update_sidebar_mode()
    }

    pub fn handle_resize(&self, _size: LogicalSize<f64>) -> Result<(), Box<dyn std::error::Error>> {
        #[cfg(target_os = "linux")]
        self.content_box.queue_resize();
        Ok(())
    }

    pub fn toggle_palette(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.is_palette_open {
            self.hide_palette();
        } else {
            self.show_palette()?;
        }
        Ok(())
    }

    pub fn show_palette(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.is_palette_open = true;

        #[cfg(target_os = "linux")]
        {
            let tabs_info: Vec<PaletteTabInfo> = self
                .tabs
                .tabs
                .iter()
                .map(|t| PaletteTabInfo {
                    id: t.id,
                    title: t.title.clone(),
                    url: t.url.clone(),
                    state: t.state,
                })
                .collect();

            self.palette.open(tabs_info);
        }

        Ok(())
    }

    pub fn hide_palette(&mut self) {
        self.is_palette_open = false;

        #[cfg(target_os = "linux")]
        {
            self.palette.close();
            self.sync_active_surface(false);
        }
    }

    pub fn execute_command(&mut self, cmd: &str) -> Result<(), Box<dyn std::error::Error>> {
        self.hide_palette();
        match cmd {
            "sleep_all" | "hibernate_all" => {
                self.hibernate_all_background_tabs();
            }
            "open_settings" => {
                self.open_settings()?;
            }
            "toggle_devtools" => {
                self.toggle_devtools();
            }
            "toggle_responsive" => {
                self.toggle_responsive_mode();
            }
            "sidebar_expanded" => {
                self.layout.mode = SidebarMode::Expanded;
                self.update_sidebar_mode()?;
            }
            "sidebar_compact" => {
                self.layout.mode = SidebarMode::Compact;
                self.update_sidebar_mode()?;
            }
            "sidebar_hidden" => {
                self.layout.mode = SidebarMode::Hidden;
                self.update_sidebar_mode()?;
            }
            "new_tab" => {
                let home = self.homepage.clone();
                self.open_tab(&home)?;
            }
            "close_tab" => {
                self.close_active_tab()?;
            }
            "reload" => {
                self.reload_active()?;
            }
            "go_back" => {
                self.back_active()?;
            }
            "go_forward" => {
                self.forward_active()?;
            }
            "quit" => {
                let _ = self.proxy.send_event(AppEvent::Quit);
            }
            _ => {
                eprintln!("[Command Palette] Unknown command: {}", cmd);
            }
        }
        Ok(())
    }

    pub fn update_sidebar_mode(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        #[cfg(target_os = "linux")]
        self.sidebar
            .animate_to_mode(self.layout.mode, &self.body_paned, &self.paned_programmatic);

        self.sync_sidebar_ui();
        Ok(())
    }

    pub fn hibernate_all_background_tabs(&mut self) {
        let active_id = self.tabs.active_tab_id;
        for tab in self.tabs.tabs.iter_mut() {
            if Some(tab.id) != active_id && !tab.is_audio_playing && !tab.is_pinned {
                tab.detach_webview();
            }
        }
        self.dump_memory_summary();
        self.sync_sidebar_ui();
    }

    pub fn sync_sidebar_ui(&self) {
        #[cfg(target_os = "linux")]
        {
            let items: Vec<SidebarTabItem> = self
                .tabs
                .tabs
                .iter()
                .map(|t| SidebarTabItem {
                    id: t.id,
                    title: t.title.clone(),
                    url: t.url.clone(),
                    state: t.state,
                    is_pinned: t.is_pinned,
                    is_audio_playing: t.is_audio_playing,
                })
                .collect();

            self.sidebar
                .update_tabs(&items, self.tabs.active_tab_id, self.layout.mode);
        }
    }

    pub fn set_tab_audio_state(&mut self, tab_id: u64, playing: bool) {
        if let Ok(mut states) = self.audio_states.lock() {
            states.insert(tab_id, playing);
        }
        if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
            tab.is_audio_playing = playing;
        }
        self.sync_sidebar_ui();
    }

    pub fn update_tab_title(&mut self, tab_id: u64, title: String) {
        let mut tab_url = None;
        if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
            tab.title = title.clone();
            tab_url = Some(tab.url.clone());
        }
        if let Some(u) = tab_url {
            self.history.update_title_for_url(&u, &title);
        }
        if self.tabs.active_tab_id == Some(tab_id) {
            self.window.set_title(&format!("{} - Shoclaw", title));
        }
        self.sync_sidebar_ui();
    }

    pub fn update_tab_url(&mut self, tab_id: u64, url: String) {
        let mut title = url.clone();
        if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
            tab.url = url.clone();
            title = tab.title.clone();
        }
        self.history.record(title, url.clone(), current_time_hhmm());
        if self.tabs.active_tab_id == Some(tab_id) {
            #[cfg(target_os = "linux")]
            if !self.url_entry.has_focus() {
                self.url_entry.set_text(&url);
            }
        }
        self.sync_sidebar_ui();
    }

    pub fn dump_memory_summary(&self) {
        println!(
            "Shoclaw: {} tabs | {} active | {} sleeping",
            self.tabs.tab_count(),
            self.tabs.active_memory_count(),
            self.tabs.sleeping_tab_count()
        );
    }
}

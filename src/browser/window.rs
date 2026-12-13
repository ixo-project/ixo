use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tao::{
    dpi::LogicalSize,
    event_loop::{EventLoopProxy, EventLoopWindowTarget},
    window::{Window, WindowBuilder},
};

#[cfg(target_os = "linux")]
use gtk::prelude::*;
#[cfg(target_os = "linux")]
use tao::platform::unix::WindowExtUnix;

use super::navigation::{
    execute_navigation, resolve_url_with_engines, NavigationAction,
};
use crate::config::{
    Config, SearchEngineEntry, ShortcutConfig, SidebarMode, StartpageConfig, TabLayout, TabsConfig,
};
#[cfg(target_os = "linux")]
use crate::engine::DevToolsPane;
use crate::engine::CefTabHandle;
use crate::storage::{
    BookmarkStore, DownloadEntry, DownloadStore, HistoryStore, PasswordStore, PermissionState,
    SessionState, SessionTab, SitePermissionKind, SitePrefsStore,
};
use crate::tab::TabManager;
use crate::ui::UiLayout;

#[cfg(target_os = "linux")]
use crate::ui::{
    devtools::ResponsiveBar,
    icons,
    library::{DownloadsPopover, NativeBookmarksView, NativeDownloadsView, NativeHistoryView},
    palette::{NativePalette, PaletteTabInfo},
    settings::NativeSettings,
    sidebar::{HorizontalTabBar, NativeSidebar, SidebarTabItem, TabThumbnailMap},
    site_controls::{
        AppMenuPopover, BookmarkPopover, BookmarksDrawer, BookmarksToolbarBar,
        CustomizeSidebarDrawer, FindBar, HistoryDrawer, LoadingProgressBar,
        PasswordPromptPopover, PasswordsDrawer, PermissionsPopover, SearchEnginePicker,
        ShieldPopover, TranslatePopover, UrlSuggestPopover,
    },
    startpage::NativeStartpage,
    theme,
};

#[derive(Debug, Clone)]
pub enum AppEvent {
    NewTab,
    SwitchTab(u64),
    CloseTab(u64),
    ReloadTab(u64),
    TogglePinTab(u64),
    ReorderTab {
        from_id: u64,
        to_id: u64,
        insert_after: bool,
    },
    MoveTabToSlot {
        tab_id: u64,
        is_pinned: bool,
        target_index: usize,
    },
    TickIdleHibernation,
    UrlSuggestQuery(String),
    OpenInSplitView(u64),
    ToggleSplitView,
    SwapSplitPanes,
    CloseSplitView,
    OpenFindBar,
    CloseFindBar,
    FindInPage {
        query: String,
        forward: bool,
        find_next: bool,
    },
    ZoomIn,
    ZoomOut,
    ZoomReset,
    UnloadTab(u64),
    DuplicateTab(u64),
    CloseOtherTabs(u64),
    ReopenClosedTab,
    ToggleSidebar,
    ToggleSidebarHidden,
    ResizeSidebar(i32),
    SyncContentBounds(f64),
    ToggleDevTools,
    DevToolsClosed,
    ToggleResponsiveMode,
    SetResponsiveSize { width: i32, height: i32 },
    TogglePalette,
    ClosePalette,
    FocusUrlBar,
    OpenSettings,
    OpenHistory,
    OpenHistoryPage,
    ClearHistory,
    OpenDownloads,
    ClearDownloads,
    RemoveDownloadEntry(u64),
    CancelDownload(u64),
    RetryDownload(String),
    ToggleMuteTab(u64),
    WebSearchSuggestions {
        query: String,
        items: Vec<String>,
    },
    UrlSuggestMove(isize),
    UrlSuggestActivate,
    OpenExternalUrl(String),
    ConfirmExternalProtocol {
        scheme: String,
        url: String,
        origin: String,
    },
    OpenBookmarks,
    ToggleBookmarkCurrent,
    SaveBookmark {
        title: String,
        url: String,
        folder: String,
        tags: Vec<String>,
    },
    RemoveBookmark(String),
    ToggleSiteShield { host: String, enabled: bool },
    ClearSiteCookies(String),
    SetSitePermission {
        host: String,
        kind: SitePermissionKind,
        state: PermissionState,
    },
    OpenTranslatePopover,
    TranslateActivePage(String),
    ApplyTranslation {
        tab_id: u64,
        offset: usize,
        items: Vec<String>,
    },
    RestoreOriginalPage,
    RefreshSiteControls,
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
    StopOrReload,
    Quit,
    AudioState { tab_id: u64, playing: bool },
    TitleChanged { tab_id: u64, title: String },
    UrlChanged { tab_id: u64, url: String },
    NavStateChanged {
        tab_id: u64,
        is_loading: bool,
        can_go_back: bool,
        can_go_forward: bool,
    },
    FaviconChanged { tab_id: u64, icon_url: String },
    FaviconCached,
    OpenPasswords,
    OfferSavePassword {
        origin: String,
        username: String,
        password: String,
    },
    SavePassword {
        origin: String,
        username: String,
        password: String,
    },
    UpdatePassword {
        id: u64,
        origin: String,
        username: String,
        password: String,
    },
    DeletePassword(u64),
    AutofillActivePage {
        username: String,
        password: String,
    },
    PageLoadedForAutofill {
        tab_id: u64,
        url: String,
    },
    UpdateHomepage(String),
    SetRestoreSession(bool),
    SetShowBookmarksBar(bool),
    SetGlobalAdblock(bool),
    ClearAllCookies,
    SetAskSavePasswords(bool),
    SetAutofillPasswords(bool),
    SetDefaultZoom(f64),
    SetKeepAudioAwake(bool),
    SetKeepPinnedAwake(bool),
    SetDefaultBrowser,
    UpdateNewTabUrl(String),
    UpdateStartpageConfig(StartpageConfig),
    AddSearchEngine {
        name: String,
        keyword: String,
        url_template: String,
    },
    ToggleSearchEngine {
        index: usize,
        enabled: bool,
    },
    RemoveSearchEngine(usize),
    UpdateSearchSuggestions {
        history: bool,
        bookmarks: bool,
        open_tabs: bool,
        shortcuts: bool,
    },
    SetTrackingProtection(String),
    SetSendDntGpc(bool),
    SetHttpsOnly(bool),
    ClearBrowsingData {
        cookies: bool,
        cache: bool,
        history: bool,
        downloads: bool,
    },
    ClearSpecificSiteData(String),
    SetClearCookiesOnClose(bool),
    SetHistoryMode(String),
    SetDohConfig {
        mode: String,
        custom_url: String,
    },
    AddPasswordException(String),
    RemovePasswordException(String),
    SetPrimaryPassword(String),
    ExportPasswordsCsv(String),
    ImportPasswordsCsv(String),
    SetWebsiteColorScheme(String),
    SetAccentColor(String),
    SetDensity(String),
    SetMinFontSize(i32),
    SetDownloadDirectory(String),
    SetAskWhereToSave(bool),
    SetClearDownloadsOnExit(bool),
    SetOpenPdfInternally(bool),
    UpdateTabsConfig(TabsConfig),
    SetHibernateAfterMinutes(u64),
    SetHardwareAcceleration(bool),
    SetSmoothScrolling(bool),
    UpdateKeybinding {
        action: String,
        binding: String,
    },
    SetTabLayout(TabLayout),
    SetVerticalMode(SidebarMode),
    ToggleCustomizeSidebar,
    SetSidebarExpandOnHover(bool),
    SetSidebarPositionRight(bool),
    SetSidebarToolVisible {
        tool: String,
        visible: bool,
    },
    SidebarHoverChanged(bool),
    CreateBookmarkFolder {
        parent: String,
        name: String,
    },
    RenameBookmarkFolder {
        old_path: String,
        new_name: String,
    },
    DeleteBookmarkFolder(String),
    AddBookmarkSeparator(String),
    OpenBookmarkFolderInTabs(String),
    SetBookmarksBarMode(String),
    SetShowOtherBookmarks(bool),
}

fn format_display_url(url: &str) -> String {
    if url == "shoclaw://start" || url.is_empty() {
        return String::new();
    }
    if let Some(rest) = url.strip_prefix("https://") {
        let stripped = rest.trim_end_matches('/');
        if !stripped.contains('/') {
            return stripped.to_string();
        }
        return rest.to_string();
    }
    url.to_string()
}

fn is_internal_page(url: &str) -> bool {
    matches!(
        url,
        "shoclaw://start"
            | "shoclaw://settings"
            | "shoclaw://history"
            | "shoclaw://downloads"
            | "shoclaw://bookmarks"
    )
}

fn internal_page_title(url: &str) -> &'static str {
    match url {
        "shoclaw://settings" => "Settings",
        "shoclaw://history" => "History",
        "shoclaw://downloads" => "Downloads",
        "shoclaw://bookmarks" => "Bookmarks",
        _ => "New Tab",
    }
}

#[cfg(target_os = "linux")]
fn current_time_hhmm() -> String {
    gtk::glib::DateTime::now_local()
        .ok()
        .and_then(|dt| dt.format("%H:%M").ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "--:--".to_string())
}

#[cfg(target_os = "linux")]
fn current_date_label() -> String {
    gtk::glib::DateTime::now_local()
        .ok()
        .and_then(|dt| dt.format("Today - %A, %B %e, %Y").ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "Today".to_string())
}

#[cfg(not(target_os = "linux"))]
fn current_time_hhmm() -> String {
    "--:--".to_string()
}

#[cfg(not(target_os = "linux"))]
fn current_date_label() -> String {
    "Today".to_string()
}

pub struct BrowserWindow {
    pub window: Window,
    pub config: Config,
    pub tabs: TabManager,
    pub closed_tab_urls: Vec<String>,
    pub history: HistoryStore,
    pub downloads: DownloadStore,
    pub bookmarks: BookmarkStore,
    pub passwords: PasswordStore,
    pub site_prefs: SitePrefsStore,
    pub current_title: Arc<Mutex<String>>,
    pub audio_states: Arc<Mutex<HashMap<u64, bool>>>,
    pub layout: UiLayout,
    pub last_sidebar_bucket: i32,
    pub is_devtools_open: bool,
    pub is_responsive_mode: bool,
    pub is_palette_open: bool,
    pub split_tab_id: Option<u64>,
    pub zoom_level: f64,
    pub homepage: String,
    pub search_engine: String,
    pub proxy: EventLoopProxy<AppEvent>,
    #[cfg(target_os = "linux")]
    pub overlay: gtk::Overlay,
    #[cfg(target_os = "linux")]
    pub body_paned: gtk::Paned,
    #[cfg(target_os = "linux")]
    pub viewport_paned: gtk::Paned,
    #[cfg(target_os = "linux")]
    pub paned_programmatic: std::rc::Rc<std::cell::Cell<bool>>,
    #[cfg(target_os = "linux")]
    pub position_right_flag: std::rc::Rc<std::cell::Cell<bool>>,
    #[cfg(target_os = "linux")]
    pub right_area: gtk::Box,
    #[cfg(target_os = "linux")]
    pub sidebar: NativeSidebar,
    #[cfg(target_os = "linux")]
    pub horizontal_tabbar: HorizontalTabBar,
    #[cfg(target_os = "linux")]
    pub thumbnails: TabThumbnailMap,
    #[cfg(target_os = "linux")]
    pub topbar: gtk::Box,
    #[cfg(target_os = "linux")]
    pub win_controls: gtk::Box,
    #[cfg(target_os = "linux")]
    pub actions_box: gtk::Box,
    #[cfg(target_os = "linux")]
    pub tb_back: gtk::Button,
    #[cfg(target_os = "linux")]
    pub tb_fwd: gtk::Button,
    #[cfg(target_os = "linux")]
    pub tb_reload: gtk::Button,
    #[cfg(target_os = "linux")]
    pub url_engine_picker: SearchEnginePicker,
    #[cfg(target_os = "linux")]
    pub url_entry: gtk::Entry,
    #[cfg(target_os = "linux")]
    pub current_full_url: std::rc::Rc<std::cell::RefCell<String>>,
    #[cfg(target_os = "linux")]
    pub zoom_badge_btn: gtk::Button,
    #[cfg(target_os = "linux")]
    pub url_suggest: UrlSuggestPopover,
    #[cfg(target_os = "linux")]
    pub root_vbox: gtk::Box,
    #[cfg(target_os = "linux")]
    pub downloads_popover: DownloadsPopover,
    #[cfg(target_os = "linux")]
    pub shield_popover: ShieldPopover,
    #[cfg(target_os = "linux")]
    pub permissions_popover: PermissionsPopover,
    #[cfg(target_os = "linux")]
    pub translate_popover: TranslatePopover,
    #[cfg(target_os = "linux")]
    pub bookmark_popover: BookmarkPopover,
    #[cfg(target_os = "linux")]
    pub bookmarks_bar: BookmarksToolbarBar,
    #[cfg(target_os = "linux")]
    pub bookmarks_drawer: BookmarksDrawer,
    #[cfg(target_os = "linux")]
    pub history_drawer: HistoryDrawer,
    #[cfg(target_os = "linux")]
    pub customize_drawer: CustomizeSidebarDrawer,
    #[cfg(target_os = "linux")]
    pub hover_pre_mode: Option<SidebarMode>,
    #[cfg(target_os = "linux")]
    pub password_prompt: PasswordPromptPopover,
    #[cfg(target_os = "linux")]
    pub passwords_drawer: PasswordsDrawer,
    #[cfg(target_os = "linux")]
    pub loading_bar: LoadingProgressBar,
    #[cfg(target_os = "linux")]
    pub find_bar: FindBar,
    #[cfg(target_os = "linux")]
    pub app_menu: AppMenuPopover,
    #[cfg(target_os = "linux")]
    pub startpage: NativeStartpage,
    #[cfg(target_os = "linux")]
    pub settings: NativeSettings,
    #[cfg(target_os = "linux")]
    pub history_view: NativeHistoryView,
    #[cfg(target_os = "linux")]
    pub downloads_view: NativeDownloadsView,
    #[cfg(target_os = "linux")]
    pub bookmarks_view: NativeBookmarksView,
    #[cfg(target_os = "linux")]
    pub responsive_bar: ResponsiveBar,
    #[cfg(target_os = "linux")]
    pub devtools_pane: DevToolsPane,
    #[cfg(target_os = "linux")]
    pub palette: NativePalette,
    #[cfg(target_os = "linux")]
    pub content_stage: gtk::Box,
    #[cfg(target_os = "linux")]
    pub rdm_grid: gtk::Grid,
    #[cfg(target_os = "linux")]
    pub rdm_right: gtk::EventBox,
    #[cfg(target_os = "linux")]
    pub rdm_bottom: gtk::EventBox,
    #[cfg(target_os = "linux")]
    pub rdm_corner: gtk::EventBox,
    #[cfg(target_os = "linux")]
    pub content_box: gtk::Box,
    #[cfg(target_os = "linux")]
    pub split_paned: gtk::Paned,
    #[cfg(target_os = "linux")]
    pub left_pane: gtk::Box,
    #[cfg(target_os = "linux")]
    pub right_split_wrap: gtk::Box,
    #[cfg(target_os = "linux")]
    pub right_split_title: gtk::Label,
    #[cfg(target_os = "linux")]
    pub right_pane: gtk::Box,
    #[cfg(target_os = "linux")]
    pub url_suggest_gen: std::sync::Arc<std::sync::atomic::AtomicU64>,
    #[cfg(target_os = "linux")]
    pub url_suggest_query: String,
    #[cfg(target_os = "linux")]
    pub allowed_protocols: std::collections::HashSet<(String, String)>,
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
        let initial_zoom = config.appearance.default_zoom;

        crate::filter::set_global_shield_enabled(config.privacy.adblock_enabled);
        crate::filter::set_tracking_level(&config.privacy.tracking_protection);
        crate::filter::set_send_dnt_gpc(config.privacy.send_dnt_gpc);
        crate::storage::set_custom_downloads_dir(&config.downloads.directory);
        crate::storage::set_ask_where_to_save(config.downloads.ask_where_to_save);
        crate::engine::set_min_font_size(config.appearance.min_font_size);

        let history = HistoryStore::load();
        let downloads = DownloadStore::load();
        let bookmarks = BookmarkStore::load();
        let passwords = PasswordStore::load();
        let site_prefs = SitePrefsStore::load();

        let window = WindowBuilder::new()
            .with_title("Shoclaw")
            .with_visible(false)
            .with_decorations(false)
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(640.0, 480.0))
            .build(event_loop)?;

        #[cfg(target_os = "linux")]
        let (
            overlay,
            body_paned,
            viewport_paned,
            paned_programmatic,
            position_right_flag,
            right_area,
            sidebar,
            horizontal_tabbar,
            thumbnails,
            topbar,
            win_controls,
            actions_box,
            tb_back,
            tb_fwd,
            tb_reload,
            url_engine_picker,
            url_entry,
            current_full_url,
            zoom_badge_btn,
            url_suggest,
            root_vbox,
            downloads_popover,
            shield_popover,
            permissions_popover,
            translate_popover,
            bookmark_popover,
            bookmarks_bar,
            bookmarks_drawer,
            history_drawer,
            customize_drawer,
            password_prompt,
            passwords_drawer,
            loading_bar,
            find_bar,
            app_menu,
            startpage,
            settings,
            history_view,
            downloads_view,
            bookmarks_view,
            responsive_bar,
            devtools_pane,
            palette,
            content_stage,
            rdm_grid,
            rdm_right,
            rdm_bottom,
            rdm_corner,
            content_box,
            split_paned,
            left_pane,
            right_split_wrap,
            right_split_title,
            right_pane,
        ) = {
            theme::install_global_css_themed(
                &config.appearance.accent_color,
                &config.appearance.website_color_scheme,
            );

            let gtk_win = window.gtk_window();
            if let Some(icon_pb) = theme::load_logo_pixbuf(128) {
                gtk_win.set_icon(Some(&icon_pb));
            }
            {
                let p_mouse = proxy.clone();
                gtk_win.connect_button_press_event(move |_w, ev| {
                    if ev.button() == 8 {
                        let _ = p_mouse.send_event(AppEvent::GoBack);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ev.button() == 9 {
                        let _ = p_mouse.send_event(AppEvent::GoForward);
                        return gtk::glib::Propagation::Stop;
                    }
                    gtk::glib::Propagation::Proceed
                });
            }
            {
                let p_rdm_key = proxy.clone();
                gtk_win.connect_key_press_event(move |_w, ev| {
                    use gtk::gdk::keys::constants as keys;
                    let state = ev.state();
                    let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
                    let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
                    if ctrl && shift && matches!(ev.keyval(), keys::m | keys::M) {
                        let _ = p_rdm_key.send_event(AppEvent::ToggleResponsiveMode);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ctrl && shift && matches!(ev.keyval(), keys::o | keys::O) {
                        let _ = p_rdm_key.send_event(AppEvent::OpenBookmarks);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ctrl && !shift && matches!(ev.keyval(), keys::d | keys::D) {
                        let _ = p_rdm_key.send_event(AppEvent::ToggleBookmarkCurrent);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ctrl && shift && matches!(ev.keyval(), keys::h | keys::H) {
                        let _ = p_rdm_key.send_event(AppEvent::OpenHistoryPage);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ctrl && !shift && matches!(ev.keyval(), keys::h | keys::H) {
                        let _ = p_rdm_key.send_event(AppEvent::OpenHistory);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ctrl && !shift && matches!(ev.keyval(), keys::f | keys::F) {
                        let _ = p_rdm_key.send_event(AppEvent::OpenFindBar);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ctrl && shift && matches!(ev.keyval(), keys::s | keys::S) {
                        let _ = p_rdm_key.send_event(AppEvent::ToggleSplitView);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ctrl && shift && matches!(ev.keyval(), keys::a | keys::A) {
                        let _ = p_rdm_key.send_event(AppEvent::TogglePalette);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ctrl && matches!(ev.keyval(), keys::plus | keys::equal | keys::KP_Add) {
                        let _ = p_rdm_key.send_event(AppEvent::ZoomIn);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ctrl && matches!(ev.keyval(), keys::minus | keys::underscore | keys::KP_Subtract) {
                        let _ = p_rdm_key.send_event(AppEvent::ZoomOut);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ctrl && matches!(ev.keyval(), keys::_0 | keys::KP_0) {
                        let _ = p_rdm_key.send_event(AppEvent::ZoomReset);
                        return gtk::glib::Propagation::Stop;
                    }
                    if ctrl && !shift && matches!(ev.keyval(), keys::q | keys::Q) {
                        let _ = p_rdm_key.send_event(AppEvent::Quit);
                        return gtk::glib::Propagation::Stop;
                    }
                    gtk::glib::Propagation::Proceed
                });
            }

            let vbox = window
                .default_vbox()
                .ok_or("Failed to retrieve default_vbox from window")?;

            let overlay = gtk::Overlay::new();
            let root_vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);
            root_vbox.style_context().add_class("shoclaw-shell");

            let topbar_drag = gtk::EventBox::new();
            topbar_drag.set_visible_window(true);

            let topbar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            topbar.style_context().add_class("shoclaw-topbar");

            let tb_sidebar = gtk::Button::new();
            tb_sidebar.set_image(Some(&icons::svg_image_colored(
                icons::ICON_SIDEBAR,
                15,
                "#fb923c",
            )));
            tb_sidebar.style_context().add_class("shoclaw-icon-btn");
            tb_sidebar.set_tooltip_text(Some("Toggle Sidebar (Ctrl+B)"));
            let p_sb = proxy.clone();
            tb_sidebar.connect_clicked(move |_| {
                let _ = p_sb.send_event(AppEvent::ToggleSidebar);
            });

            let tb_back = gtk::Button::new();
            tb_back.set_image(Some(&icons::svg_image_colored(
                icons::ICON_BACK,
                14,
                "#7c3f1d",
            )));
            tb_back.style_context().add_class("shoclaw-icon-btn");
            tb_back.style_context().add_class("shoclaw-icon-disabled");
            tb_back.set_tooltip_text(Some("Back (Alt+Left)"));
            let p_back = proxy.clone();
            tb_back.connect_clicked(move |_| {
                let _ = p_back.send_event(AppEvent::GoBack);
            });

            let tb_fwd = gtk::Button::new();
            tb_fwd.set_image(Some(&icons::svg_image_colored(
                icons::ICON_FORWARD,
                14,
                "#7c3f1d",
            )));
            tb_fwd.style_context().add_class("shoclaw-icon-btn");
            tb_fwd.style_context().add_class("shoclaw-icon-disabled");
            tb_fwd.set_tooltip_text(Some("Forward (Alt+Right)"));
            let p_fwd = proxy.clone();
            tb_fwd.connect_clicked(move |_| {
                let _ = p_fwd.send_event(AppEvent::GoForward);
            });

            let tb_reload = gtk::Button::new();
            tb_reload.set_image(Some(&icons::svg_image_colored(
                icons::ICON_RELOAD,
                13,
                "#fb923c",
            )));
            tb_reload.style_context().add_class("shoclaw-icon-btn");
            tb_reload.set_tooltip_text(Some("Reload (Ctrl+R)"));
            let p_reload = proxy.clone();
            tb_reload.connect_clicked(move |_| {
                let _ = p_reload.send_event(AppEvent::StopOrReload);
            });

            let url_entry = gtk::Entry::new();
            url_entry.style_context().add_class("shoclaw-topbar-url");
            url_entry.set_hexpand(true);
            url_entry.set_placeholder_text(Some("Search with Brave Search or enter address"));
            let url_engine_picker =
                SearchEnginePicker::new(proxy.clone(), Some(url_entry.clone()));
            let current_full_url = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
            let url_suggest = UrlSuggestPopover::new(&url_entry, proxy.clone());
            {
                let p_nav = proxy.clone();
                let us = url_suggest.popover.clone();
                url_entry.connect_activate(move |entry| {
                    us.popdown();
                    let text = entry.text().trim().to_string();
                    if !text.is_empty() {
                        let _ = p_nav.send_event(AppEvent::Navigate(text));
                    }
                });
            }
            {
                let p_sug = proxy.clone();
                url_entry.connect_changed(move |entry| {
                    if entry.has_focus() {
                        let _ = p_sug.send_event(AppEvent::UrlSuggestQuery(entry.text().to_string()));
                    }
                });
            }
            {
                let win_esc = gtk_win.clone();
                let us = url_suggest.popover.clone();
                let p_key = proxy.clone();
                url_entry.connect_key_press_event(move |_, ev| {
                    let kv = ev.keyval();
                    if kv == gtk::gdk::keys::constants::Escape {
                        us.popdown();
                        win_esc.set_focus(gtk::Widget::NONE);
                        return gtk::glib::Propagation::Stop;
                    }
                    if us.is_visible() {
                        if kv == gtk::gdk::keys::constants::Down {
                            let _ = p_key.send_event(AppEvent::UrlSuggestMove(1));
                            return gtk::glib::Propagation::Stop;
                        }
                        if kv == gtk::gdk::keys::constants::Up {
                            let _ = p_key.send_event(AppEvent::UrlSuggestMove(-1));
                            return gtk::glib::Propagation::Stop;
                        }
                        if kv == gtk::gdk::keys::constants::Return
                            || kv == gtk::gdk::keys::constants::KP_Enter
                        {
                            let _ = p_key.send_event(AppEvent::UrlSuggestActivate);
                            return gtk::glib::Propagation::Stop;
                        }
                    }
                    gtk::glib::Propagation::Proceed
                });
            }

            let downloads_popover = DownloadsPopover::new(proxy.clone());
            downloads_popover.update(&downloads.entries);
            let shield_popover = ShieldPopover::new(proxy.clone());
            let permissions_popover = PermissionsPopover::new(proxy.clone());
            let translate_popover = TranslatePopover::new(proxy.clone());
            let bookmark_popover = BookmarkPopover::new(proxy.clone());
            let bookmarks_bar = BookmarksToolbarBar::new(proxy.clone());
            let bookmarks_drawer = BookmarksDrawer::new(proxy.clone());
            bookmarks_drawer.update(&bookmarks);
            let history_drawer = HistoryDrawer::new(proxy.clone());
            history_drawer.update(&history.entries);
            let customize_drawer = CustomizeSidebarDrawer::new(proxy.clone());
            customize_drawer.update(&config);
            let password_prompt = PasswordPromptPopover::new(proxy.clone());
            let passwords_drawer = PasswordsDrawer::new(proxy.clone());
            passwords_drawer.set_primary_password_hash(&config.privacy.primary_password_hash);
            passwords_drawer.update(&passwords.entries);
            let loading_bar = LoadingProgressBar::new();
            let find_bar = FindBar::new(proxy.clone());
            let app_menu = AppMenuPopover::new(proxy.clone());
            let init_zoom_pct = (1.2_f64.powf(initial_zoom) * 100.0).round() as i32;
            app_menu.set_zoom_percent(init_zoom_pct);

            url_engine_picker.button.set_no_show_all(true);
            shield_popover.button.set_no_show_all(true);
            permissions_popover.button.set_no_show_all(true);
            password_prompt.button.set_no_show_all(true);
            translate_popover.button.set_no_show_all(true);
            bookmark_popover.button.set_no_show_all(true);

            let zoom_badge_btn = gtk::Button::with_label(&format!("{}%", init_zoom_pct));
            zoom_badge_btn.style_context().add_class("shoclaw-zoom-pill");
            zoom_badge_btn.set_relief(gtk::ReliefStyle::None);
            zoom_badge_btn.set_tooltip_text(Some("Reset zoom to 100% (Ctrl+0)"));
            zoom_badge_btn.set_no_show_all(true);
            zoom_badge_btn.set_visible(false);
            {
                let p_zr = proxy.clone();
                zoom_badge_btn.connect_clicked(move |_| {
                    let _ = p_zr.send_event(AppEvent::ZoomReset);
                });
            }

            let url_pill = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            url_pill.style_context().add_class("shoclaw-url-pill");
            url_pill.set_size_request(720, -1);
            url_pill.set_halign(gtk::Align::Center);
            url_pill.pack_start(&url_engine_picker.button, false, false, 0);
            url_pill.pack_start(&shield_popover.button, false, false, 0);
            url_pill.pack_start(&permissions_popover.button, false, false, 0);
            url_pill.pack_start(&url_entry, true, true, 4);
            url_pill.pack_end(&bookmark_popover.button, false, false, 0);
            url_pill.pack_end(&password_prompt.button, false, false, 0);
            url_pill.pack_end(&translate_popover.button, false, false, 0);
            url_pill.pack_end(&zoom_badge_btn, false, false, 2);

            {
                let pill_in = url_pill.clone();
                let full_in = current_full_url.clone();
                url_entry.connect_focus_in_event(move |entry, _| {
                    pill_in.style_context().add_class("is-focused");
                    let full = full_in.borrow().clone();
                    if !full.is_empty() && full != "shoclaw://start" && entry.text() != full {
                        entry.set_text(&full);
                    }
                    entry.select_region(0, -1);
                    gtk::glib::Propagation::Proceed
                });
                let pill_out = url_pill.clone();
                let full_out = current_full_url.clone();
                url_entry.connect_focus_out_event(move |entry, _| {
                    pill_out.style_context().remove_class("is-focused");
                    let full = full_out.borrow().clone();
                    if entry.text() == full {
                        entry.set_text(&format_display_url(&full));
                    }
                    gtk::glib::Propagation::Proceed
                });
            }

            let win_controls = gtk::Box::new(gtk::Orientation::Horizontal, 2);

            let min_btn = gtk::Button::new();
            min_btn.set_image(Some(&icons::svg_image_colored(
                icons::ICON_MINIMIZE,
                12,
                "#fb923c",
            )));
            min_btn.style_context().add_class("shoclaw-win-btn");
            let win_min = gtk_win.clone();
            min_btn.connect_clicked(move |_| {
                win_min.iconify();
            });

            let max_btn = gtk::Button::new();
            max_btn.set_image(Some(&icons::svg_image_colored(
                icons::ICON_MAXIMIZE,
                11,
                "#fb923c",
            )));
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
            close_btn.set_image(Some(&icons::svg_image_colored(
                icons::ICON_CLOSE,
                12,
                "#fb923c",
            )));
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
            actions_box.pack_start(&downloads_popover.button, false, false, 0);
            actions_box.pack_start(&app_menu.button, false, false, 0);

            let left_nav = gtk::Box::new(gtk::Orientation::Horizontal, 2);
            left_nav.pack_start(&tb_sidebar, false, false, 0);
            left_nav.pack_start(&tb_back, false, false, 0);
            left_nav.pack_start(&tb_fwd, false, false, 0);
            left_nav.pack_start(&tb_reload, false, false, 0);

            topbar.pack_start(&left_nav, false, false, 0);
            topbar.set_center_widget(Some(&url_pill));
            topbar.pack_end(&win_controls, false, false, 0);
            topbar.pack_end(&actions_box, false, false, 4);
            topbar_drag.add(&topbar);

            // Allow window drag & double-click maximize ONLY on empty top bar spots (not buttons or URL bar).
            let interactive_widgets: Vec<gtk::Widget> = vec![
                left_nav.clone().upcast(),
                url_pill.clone().upcast(),
                actions_box.clone().upcast(),
                win_controls.clone().upcast(),
            ];
            let win_drag = gtk_win.clone();
            topbar_drag.connect_button_press_event(move |_, event| {
                if event.button() == 1 {
                    let (ex, ey) = event.position();
                    let ix = ex as i32;
                    let iy = ey as i32;
                    let on_control = interactive_widgets.iter().any(|w| {
                        let a = w.allocation();
                        ix >= a.x()
                            && ix <= a.x() + a.width()
                            && iy >= a.y()
                            && iy <= a.y() + a.height()
                    });
                    if on_control {
                        return gtk::glib::Propagation::Proceed;
                    }
                    // Clicking empty topbar space unfocuses the URL bar.
                    win_drag.set_focus(gtk::Widget::NONE);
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

            let body_paned = gtk::Paned::new(gtk::Orientation::Horizontal);
            body_paned.set_wide_handle(false);
            body_paned.set_hexpand(true);
            body_paned.set_vexpand(true);
            {
                let win_unfocus = gtk_win.clone();
                let url_ref = url_entry.clone();
                body_paned.connect_button_press_event(move |_, _| {
                    if url_ref.has_focus() {
                        win_unfocus.set_focus(gtk::Widget::NONE);
                    }
                    gtk::glib::Propagation::Proceed
                });
            }
            let paned_programmatic = std::rc::Rc::new(std::cell::Cell::new(false));

            let drag_layer = gtk::Fixed::new();
            drag_layer.set_hexpand(true);
            drag_layer.set_vexpand(true);
            drag_layer.set_visible(true);

            let thumbnails: TabThumbnailMap =
                std::rc::Rc::new(std::cell::RefCell::new(HashMap::new()));

            let split_drop_hint = gtk::Box::new(gtk::Orientation::Vertical, 6);
            split_drop_hint.style_context().add_class("shoclaw-split-drop-hint");
            split_drop_hint.set_halign(gtk::Align::End);
            split_drop_hint.set_valign(gtk::Align::Fill);
            split_drop_hint.set_size_request(460, -1);
            split_drop_hint.set_no_show_all(true);
            split_drop_hint.set_visible(false);
            let split_hint_lbl = gtk::Label::new(Some("Drop here for Split View"));
            split_hint_lbl.set_valign(gtk::Align::Center);
            split_hint_lbl.set_halign(gtk::Align::Center);
            split_drop_hint.pack_start(&split_hint_lbl, true, true, 0);
            split_hint_lbl.show();

            let position_right_flag =
                std::rc::Rc::new(std::cell::Cell::new(config.sidebar.position_right));
            let sidebar = NativeSidebar::new(
                proxy.clone(),
                drag_layer.clone(),
                split_drop_hint.clone(),
                thumbnails.clone(),
            );
            sidebar.set_middle_click_close(config.tabs.middle_click_close);
            sidebar.set_hover_preview_enabled(config.tabs.show_tab_hover_preview);
            sidebar.apply_sidebar_config(&config.sidebar);

            let horizontal_tabbar = HorizontalTabBar::new(
                proxy.clone(),
                drag_layer.clone(),
                split_drop_hint.clone(),
                thumbnails.clone(),
            );
            horizontal_tabbar.set_middle_click_close(config.tabs.middle_click_close);
            horizontal_tabbar.set_hover_preview_enabled(config.tabs.show_tab_hover_preview);

            let viewport = gtk::Box::new(gtk::Orientation::Vertical, 0);
            viewport.style_context().add_class("shoclaw-viewport");
            viewport.set_hexpand(true);
            viewport.set_vexpand(true);

            let startpage = NativeStartpage::new(proxy.clone(), &config.shortcuts);
            startpage.apply_settings(
                &config.startpage,
                &config.shortcuts,
                &history.entries,
                &bookmarks.entries,
                &downloads.entries,
            );
            let settings = NativeSettings::new(
                proxy.clone(),
                &config,
                &site_prefs,
                passwords.entries.len(),
            );
            let history_view = NativeHistoryView::new(proxy.clone());
            history_view.update(&history.entries);
            let downloads_view = NativeDownloadsView::new(proxy.clone());
            downloads_view.update(&downloads.entries);
            let bookmarks_view = NativeBookmarksView::new(proxy.clone());
            bookmarks_view.update(&bookmarks.entries);

            let responsive_bar = ResponsiveBar::new(proxy.clone());
            let devtools_pane = DevToolsPane::new();

            let content_stage = gtk::Box::new(gtk::Orientation::Vertical, 0);
            content_stage.set_hexpand(true);
            content_stage.set_vexpand(true);

            let content_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
            content_box.set_hexpand(true);
            content_box.set_vexpand(true);

            let split_paned = gtk::Paned::new(gtk::Orientation::Horizontal);
            split_paned.set_wide_handle(false);
            split_paned.set_hexpand(true);
            split_paned.set_vexpand(true);

            let left_pane = gtk::Box::new(gtk::Orientation::Vertical, 0);
            left_pane.set_hexpand(true);
            left_pane.set_vexpand(true);

            let right_split_wrap = gtk::Box::new(gtk::Orientation::Vertical, 0);
            right_split_wrap.set_hexpand(true);
            right_split_wrap.set_vexpand(true);
            right_split_wrap.set_no_show_all(true);
            right_split_wrap.set_visible(false);

            let right_split_header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            right_split_header.style_context().add_class("shoclaw-split-header");
            let right_split_title = gtk::Label::new(Some("Split View"));
            right_split_title.style_context().add_class("shoclaw-muted");
            right_split_title.set_xalign(0.0);
            right_split_title.set_ellipsize(gtk::pango::EllipsizeMode::End);

            let swap_split_btn = gtk::Button::with_label("⇄");
            swap_split_btn.style_context().add_class("shoclaw-icon-btn");
            swap_split_btn.set_tooltip_text(Some("Swap split panes"));
            let p_swap = proxy.clone();
            swap_split_btn.connect_clicked(move |_| {
                let _ = p_swap.send_event(AppEvent::SwapSplitPanes);
            });

            let close_split_btn = gtk::Button::new();
            close_split_btn.set_image(Some(&icons::svg_image_colored(
                icons::ICON_CLOSE,
                11,
                "#fb923c",
            )));
            close_split_btn.style_context().add_class("shoclaw-icon-btn");
            close_split_btn.set_tooltip_text(Some("Close Split View"));
            let p_close_split = proxy.clone();
            close_split_btn.connect_clicked(move |_| {
                let _ = p_close_split.send_event(AppEvent::CloseSplitView);
            });

            right_split_header.pack_start(&right_split_title, true, true, 0);
            right_split_header.pack_end(&close_split_btn, false, false, 0);
            right_split_header.pack_end(&swap_split_btn, false, false, 0);

            let right_pane = gtk::Box::new(gtk::Orientation::Vertical, 0);
            right_pane.set_hexpand(true);
            right_pane.set_vexpand(true);

            right_split_wrap.pack_start(&right_split_header, false, false, 0);
            right_split_wrap.pack_start(&right_pane, true, true, 0);
            right_split_header.show_all();
            right_pane.show();

            split_paned.pack1(&left_pane, true, false);
            split_paned.pack2(&right_split_wrap, true, false);
            content_box.pack_start(&split_paned, true, true, 0);

            let rdm_grid = gtk::Grid::new();
            rdm_grid.set_hexpand(true);
            rdm_grid.set_vexpand(true);
            rdm_grid.attach(&content_box, 0, 0, 1, 1);

            let make_rdm_handle =
                |cursor_name: &'static str, min_w: i32, min_h: i32, drag_w: bool, drag_h: bool| {
                    let handle = gtk::EventBox::new();
                    handle.style_context().add_class("shoclaw-rdm-handle");
                    handle.set_size_request(min_w, min_h);
                    handle.set_visible_window(true);
                    handle.add_events(
                        gtk::gdk::EventMask::BUTTON_PRESS_MASK
                            | gtk::gdk::EventMask::BUTTON_RELEASE_MASK
                            | gtk::gdk::EventMask::POINTER_MOTION_MASK
                            | gtk::gdk::EventMask::ENTER_NOTIFY_MASK,
                    );
                    handle.connect_enter_notify_event(move |w, _| {
                        if let Some(gdk_win) = w.window() {
                            let disp = gdk_win.display();
                            let cur = gtk::gdk::Cursor::from_name(&disp, cursor_name);
                            gdk_win.set_cursor(cur.as_ref());
                        }
                        gtk::glib::Propagation::Proceed
                    });

                    let active = std::rc::Rc::new(std::cell::Cell::new(false));
                    let start_pos = std::rc::Rc::new(std::cell::Cell::new((0.0_f64, 0.0_f64)));
                    let start_sz = std::rc::Rc::new(std::cell::Cell::new((393_i32, 852_i32)));

                    {
                        let act = active.clone();
                        let sp = start_pos.clone();
                        let ss = start_sz.clone();
                        let cb = content_box.clone();
                        handle.connect_button_press_event(move |_, ev| {
                            if ev.button() == 1 {
                                act.set(true);
                                sp.set(ev.root());
                                ss.set((cb.allocated_width().max(240), cb.allocated_height().max(320)));
                                return gtk::glib::Propagation::Stop;
                            }
                            gtk::glib::Propagation::Proceed
                        });
                    }
                    {
                        let act = active.clone();
                        let sp = start_pos.clone();
                        let ss = start_sz.clone();
                        let p = proxy.clone();
                        handle.connect_motion_notify_event(move |_, ev| {
                            if act.get() {
                                let (rx, ry) = ev.root();
                                let (sx, sy) = sp.get();
                                let (sw, sh) = ss.get();
                                let new_w = if drag_w {
                                    (sw + ((rx - sx) * 2.0).round() as i32).clamp(240, 2560)
                                } else {
                                    sw
                                };
                                let new_h = if drag_h {
                                    (sh + (ry - sy).round() as i32).clamp(320, 2560)
                                } else {
                                    sh
                                };
                                let _ = p.send_event(AppEvent::SetResponsiveSize {
                                    width: new_w,
                                    height: new_h,
                                });
                                return gtk::glib::Propagation::Stop;
                            }
                            gtk::glib::Propagation::Proceed
                        });
                    }
                    {
                        let act = active;
                        handle.connect_button_release_event(move |_, ev| {
                            if ev.button() == 1 && act.get() {
                                act.set(false);
                                return gtk::glib::Propagation::Stop;
                            }
                            gtk::glib::Propagation::Proceed
                        });
                    }
                    handle
                };

            let rdm_right = make_rdm_handle("ew-resize", 6, -1, true, false);
            let rdm_bottom = make_rdm_handle("ns-resize", -1, 6, false, true);
            let rdm_corner = make_rdm_handle("nwse-resize", 10, 10, true, true);
            rdm_grid.attach(&rdm_right, 1, 0, 1, 1);
            rdm_grid.attach(&rdm_bottom, 0, 1, 1, 1);
            rdm_grid.attach(&rdm_corner, 1, 1, 1, 1);

            content_stage.pack_start(&rdm_grid, true, true, 0);

            viewport.pack_start(&loading_bar.widget, false, false, 0);
            viewport.pack_start(&find_bar.root, false, false, 0);
            viewport.pack_start(&responsive_bar.root, false, false, 0);
            viewport.pack_start(&startpage.root, true, true, 0);
            viewport.pack_start(&settings.root, true, true, 0);
            viewport.pack_start(&history_view.root, true, true, 0);
            viewport.pack_start(&downloads_view.root, true, true, 0);
            viewport.pack_start(&bookmarks_view.root, true, true, 0);
            viewport.pack_start(&content_stage, true, true, 0);

            let viewport_paned = gtk::Paned::new(gtk::Orientation::Vertical);
            viewport_paned.set_hexpand(true);
            viewport_paned.set_vexpand(true);
            viewport_paned.pack1(&viewport, true, false);
            viewport_paned.pack2(&devtools_pane.widget, false, false);

            let right_area = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            right_area.set_hexpand(true);
            right_area.set_vexpand(true);
            let pos_right = position_right_flag.get();
            bookmarks_drawer.set_slide_right(!pos_right);
            history_drawer.set_slide_right(!pos_right);
            passwords_drawer.set_slide_right(!pos_right);
            customize_drawer.set_slide_right(!pos_right);
            if pos_right {
                right_area.pack_start(&viewport_paned, true, true, 0);
                right_area.pack_start(&bookmarks_drawer.revealer, false, false, 0);
                right_area.pack_start(&history_drawer.revealer, false, false, 0);
                right_area.pack_start(&passwords_drawer.revealer, false, false, 0);
                right_area.pack_start(&customize_drawer.revealer, false, false, 0);
                body_paned.pack1(&right_area, true, false);
                body_paned.pack2(&sidebar.root, false, true);
            } else {
                right_area.pack_start(&bookmarks_drawer.revealer, false, false, 0);
                right_area.pack_start(&history_drawer.revealer, false, false, 0);
                right_area.pack_start(&passwords_drawer.revealer, false, false, 0);
                right_area.pack_start(&customize_drawer.revealer, false, false, 0);
                right_area.pack_start(&viewport_paned, true, true, 0);
                body_paned.pack1(&sidebar.root, false, true);
                body_paned.pack2(&right_area, true, false);
            }

            {
                let prog = paned_programmatic.clone();
                let pr_flag = position_right_flag.clone();
                let p_drag = proxy.clone();
                body_paned.connect_position_notify(move |paned| {
                    if prog.get() {
                        return;
                    }
                    let pos = paned.position();
                    if pos == 0 {
                        return;
                    }
                    if pr_flag.get() {
                        let total = paned.allocated_width();
                        if total <= 0 {
                            return;
                        }
                        let raw_w = total - pos;
                        let clamped = raw_w.clamp(48, 360);
                        let target_pos = (total - clamped).max(0);
                        if target_pos != pos {
                            prog.set(true);
                            paned.set_position(target_pos);
                            prog.set(false);
                        }
                        let _ = p_drag.send_event(AppEvent::ResizeSidebar(clamped));
                    } else {
                        let clamped = pos.clamp(48, 360);
                        if clamped != pos {
                            prog.set(true);
                            paned.set_position(clamped);
                            prog.set(false);
                        }
                        let _ = p_drag.send_event(AppEvent::ResizeSidebar(clamped));
                    }
                });
            }

            let htab_drag = gtk::EventBox::new();
            htab_drag.set_visible_window(true);
            htab_drag.add(&horizontal_tabbar.root);
            {
                let win_hdrag = gtk_win.clone();
                let wc_c = win_controls.clone();
                htab_drag.connect_button_press_event(move |_, ev| {
                    if ev.button() == 1 {
                        let (ex, ey) = ev.position();
                        let ix = ex as i32;
                        let iy = ey as i32;
                        let on_wc = {
                            let a = wc_c.allocation();
                            wc_c.parent().is_some()
                                && ix >= a.x()
                                && ix <= a.x() + a.width()
                                && iy >= a.y()
                                && iy <= a.y() + a.height()
                        };
                        if on_wc {
                            return gtk::glib::Propagation::Proceed;
                        }
                        if ev.event_type() == gtk::gdk::EventType::DoubleButtonPress {
                            if win_hdrag.is_maximized() {
                                win_hdrag.unmaximize();
                            } else {
                                win_hdrag.maximize();
                            }
                            return gtk::glib::Propagation::Stop;
                        }
                        let (rx, ry) = ev.root();
                        win_hdrag.begin_move_drag(1, rx as i32, ry as i32, ev.time());
                        return gtk::glib::Propagation::Stop;
                    }
                    gtk::glib::Propagation::Proceed
                });
            }

            root_vbox.pack_start(&htab_drag, false, false, 0);
            root_vbox.pack_start(&topbar_drag, false, false, 0);
            root_vbox.pack_start(&bookmarks_bar.root, false, false, 0);
            root_vbox.pack_start(&body_paned, true, true, 0);

            let palette = NativePalette::new(proxy.clone());

            match config.appearance.density.as_str() {
                "compact" => root_vbox.style_context().add_class("shoclaw-density-compact"),
                "touch" => root_vbox.style_context().add_class("shoclaw-density-touch"),
                _ => {}
            }

            overlay.add(&root_vbox);
            overlay.add_overlay(&split_drop_hint);
            overlay.set_overlay_pass_through(&split_drop_hint, true);
            overlay.add_overlay(&drag_layer);
            overlay.set_overlay_pass_through(&drag_layer, true);
            overlay.add_overlay(&palette.backdrop);
            vbox.pack_start(&overlay, true, true, 0);

            overlay.show_all();
            vbox.show();
            palette.close();
            devtools_pane.widget.set_visible(false);
            sidebar.set_mode_immediate(sidebar_mode, &body_paned, &paned_programmatic);
            settings.root.set_visible(false);
            history_view.root.set_visible(false);
            downloads_view.root.set_visible(false);
            bookmarks_view.root.set_visible(false);
            responsive_bar.root.set_visible(false);
            rdm_right.set_visible(false);
            rdm_bottom.set_visible(false);
            rdm_corner.set_visible(false);
            content_stage.set_visible(false);

            (
                overlay,
                body_paned,
                viewport_paned,
                paned_programmatic,
                position_right_flag,
                right_area,
                sidebar,
                horizontal_tabbar,
                thumbnails,
                topbar,
                win_controls,
                actions_box,
                tb_back,
                tb_fwd,
                tb_reload,
                url_engine_picker,
                url_entry,
                current_full_url,
                zoom_badge_btn,
                url_suggest,
                root_vbox,
                downloads_popover,
                shield_popover,
                permissions_popover,
                translate_popover,
                bookmark_popover,
                bookmarks_bar,
                bookmarks_drawer,
                history_drawer,
                customize_drawer,
                password_prompt,
                passwords_drawer,
                loading_bar,
                find_bar,
                app_menu,
                startpage,
                settings,
                history_view,
                downloads_view,
                bookmarks_view,
                responsive_bar,
                devtools_pane,
                palette,
                content_stage,
                rdm_grid,
                rdm_right,
                rdm_bottom,
                rdm_corner,
                content_box,
                split_paned,
                left_pane,
                right_split_wrap,
                right_split_title,
                right_pane,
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
            bookmarks,
            passwords,
            site_prefs,
            current_title,
            audio_states,
            layout,
            last_sidebar_bucket: 2,
            is_devtools_open: false,
            is_responsive_mode: false,
            is_palette_open: false,
            split_tab_id: None,
            zoom_level: initial_zoom,
            homepage,
            search_engine,
            proxy,
            #[cfg(target_os = "linux")]
            overlay,
            #[cfg(target_os = "linux")]
            body_paned,
            #[cfg(target_os = "linux")]
            viewport_paned,
            #[cfg(target_os = "linux")]
            paned_programmatic,
            #[cfg(target_os = "linux")]
            position_right_flag,
            #[cfg(target_os = "linux")]
            right_area,
            #[cfg(target_os = "linux")]
            sidebar,
            #[cfg(target_os = "linux")]
            horizontal_tabbar,
            #[cfg(target_os = "linux")]
            thumbnails,
            #[cfg(target_os = "linux")]
            topbar,
            #[cfg(target_os = "linux")]
            win_controls,
            #[cfg(target_os = "linux")]
            actions_box,
            #[cfg(target_os = "linux")]
            tb_back,
            #[cfg(target_os = "linux")]
            tb_fwd,
            #[cfg(target_os = "linux")]
            tb_reload,
            #[cfg(target_os = "linux")]
            url_engine_picker,
            #[cfg(target_os = "linux")]
            url_entry,
            #[cfg(target_os = "linux")]
            current_full_url,
            #[cfg(target_os = "linux")]
            zoom_badge_btn,
            #[cfg(target_os = "linux")]
            url_suggest,
            #[cfg(target_os = "linux")]
            root_vbox,
            #[cfg(target_os = "linux")]
            downloads_popover,
            #[cfg(target_os = "linux")]
            shield_popover,
            #[cfg(target_os = "linux")]
            permissions_popover,
            #[cfg(target_os = "linux")]
            translate_popover,
            #[cfg(target_os = "linux")]
            bookmark_popover,
            #[cfg(target_os = "linux")]
            bookmarks_bar,
            #[cfg(target_os = "linux")]
            bookmarks_drawer,
            #[cfg(target_os = "linux")]
            history_drawer,
            #[cfg(target_os = "linux")]
            customize_drawer,
            #[cfg(target_os = "linux")]
            hover_pre_mode: None,
            #[cfg(target_os = "linux")]
            password_prompt,
            #[cfg(target_os = "linux")]
            passwords_drawer,
            #[cfg(target_os = "linux")]
            loading_bar,
            #[cfg(target_os = "linux")]
            find_bar,
            #[cfg(target_os = "linux")]
            app_menu,
            #[cfg(target_os = "linux")]
            startpage,
            #[cfg(target_os = "linux")]
            settings,
            #[cfg(target_os = "linux")]
            history_view,
            #[cfg(target_os = "linux")]
            downloads_view,
            #[cfg(target_os = "linux")]
            bookmarks_view,
            #[cfg(target_os = "linux")]
            responsive_bar,
            #[cfg(target_os = "linux")]
            devtools_pane,
            #[cfg(target_os = "linux")]
            palette,
            #[cfg(target_os = "linux")]
            content_stage,
            #[cfg(target_os = "linux")]
            rdm_grid,
            #[cfg(target_os = "linux")]
            rdm_right,
            #[cfg(target_os = "linux")]
            rdm_bottom,
            #[cfg(target_os = "linux")]
            rdm_corner,
            #[cfg(target_os = "linux")]
            content_box,
            #[cfg(target_os = "linux")]
            split_paned,
            #[cfg(target_os = "linux")]
            left_pane,
            #[cfg(target_os = "linux")]
            right_split_wrap,
            #[cfg(target_os = "linux")]
            right_split_title,
            #[cfg(target_os = "linux")]
            right_pane,
            #[cfg(target_os = "linux")]
            url_suggest_gen: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            #[cfg(target_os = "linux")]
            url_suggest_query: String::new(),
            #[cfg(target_os = "linux")]
            allowed_protocols: std::collections::HashSet::new(),
        };

        if browser_window.config.general.restore_session {
            if let Some(saved) = SessionState::load() {
                let mut restored_ids = Vec::with_capacity(saved.tabs.len());
                for st in &saved.tabs {
                    let id = browser_window
                        .tabs
                        .add_sleeping_tab(&st.url, &st.title, st.is_pinned);
                    restored_ids.push(id);
                }
                let target_idx = saved.active_index.min(restored_ids.len().saturating_sub(1));
                if let Some(&active_id) = restored_ids.get(target_idx) {
                    let _ = browser_window.switch_tab(active_id);
                }
            } else {
                browser_window.open_tab(&initial_url)?;
            }
        } else {
            browser_window.open_tab(&initial_url)?;
        }
        browser_window.sync_search_engine_pickers();
        browser_window.sync_sidebar_ui();
        browser_window.apply_tab_layout();
        #[cfg(target_os = "linux")]
        if browser_window.config.tabs.tab_layout == TabLayout::Horizontal {
            let w = if browser_window.config.sidebar.horizontal_rail_open {
                48
            } else {
                0
            };
            browser_window.sidebar.set_width_immediate(
                w,
                &browser_window.body_paned,
                &browser_window.paned_programmatic,
            );
        }

        #[cfg(target_os = "linux")]
        {
            let p_idle = browser_window.proxy.clone();
            gtk::glib::timeout_add_local(std::time::Duration::from_secs(30), move || {
                let _ = p_idle.send_event(AppEvent::TickIdleHibernation);
                gtk::glib::ControlFlow::Continue
            });
        }

        #[cfg(target_os = "linux")]
        browser_window.window.gtk_window().show();
        #[cfg(not(target_os = "linux"))]
        browser_window.window.set_visible(true);
        Ok(browser_window)
    }

    #[cfg(target_os = "linux")]
    fn sync_active_surface(&self, focus_startpage: bool) {
        let active_url = self
            .tabs
            .active_tab()
            .map(|t| t.url.as_str())
            .unwrap_or("shoclaw://start");

        *self.current_full_url.borrow_mut() = active_url.to_string();

        self.startpage.root.set_visible(false);
        self.settings.root.set_visible(false);
        self.history_view.root.set_visible(false);
        self.downloads_view.root.set_visible(false);
        self.bookmarks_view.root.set_visible(false);
        self.content_stage.set_visible(false);

        match active_url {
            "shoclaw://start" => {
                self.url_entry.set_text("");
                self.apply_startpage_settings();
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
            "shoclaw://bookmarks" => {
                self.url_entry.set_text("shoclaw://bookmarks");
                self.bookmarks_view.update(&self.bookmarks.entries);
                self.bookmarks_view.root.set_visible(true);
            }
            url => {
                if self.url_entry.has_focus() {
                    self.url_entry.set_text(url);
                } else {
                    self.url_entry.set_text(&format_display_url(url));
                }
                self.content_stage.set_visible(true);
                if let Some(wv) = self.active_webview() {
                    wv.set_visible(true);
                    wv.host_widget().grab_focus();
                }
                self.apply_responsive_layout();
            }
        }
        self.sync_nav_buttons();
        self.sync_site_controls();
        self.url_suggest.hide();
    }

    #[cfg(target_os = "linux")]
    pub fn sync_search_engine_pickers(&self) {
        let name = self
            .url_engine_picker
            .update(&self.search_engine, &self.config.search.engines);
        self.url_entry
            .set_placeholder_text(Some(&format!("Search with {} or enter address", name)));
        self.startpage
            .update_search_engine(&self.search_engine, &self.config.search.engines);
    }

    #[cfg(not(target_os = "linux"))]
    pub fn sync_search_engine_pickers(&self) {}

    #[cfg(target_os = "linux")]
    pub fn sync_site_controls(&self) {
        let (tab_id, title, url) = self
            .tabs
            .active_tab()
            .map(|t| (t.id, t.title.clone(), t.url.clone()))
            .unwrap_or_else(|| (0, "New Tab".to_string(), "shoclaw://start".to_string()));
        let is_web = url.starts_with("http://") || url.starts_with("https://");
        let is_start = url == "shoclaw://start";

        self.url_engine_picker.button.set_visible(is_start);
        self.shield_popover.button.set_visible(is_web);
        self.permissions_popover.button.set_visible(is_web);
        self.translate_popover.button.set_visible(is_web);
        self.bookmark_popover.button.set_visible(is_web);

        let host = crate::filter::extract_host_lower(&url).unwrap_or_default();
        let shield_on = if host.is_empty() {
            true
        } else {
            self.site_prefs.shield_enabled(&host)
        };
        let blocked = crate::filter::tab_blocked_count(tab_id);
        let existing_bm = self.bookmarks.get(&url);
        let pw_matches = self.passwords.for_origin(&url);
        let all_folders = self.bookmarks.all_folders();
        self.shield_popover.update(&url, shield_on, blocked);
        self.permissions_popover.update(&url, &self.site_prefs);
        self.password_prompt
            .update_for_site(is_web, &pw_matches, &self.proxy);
        self.bookmark_popover
            .update(&title, &url, existing_bm, &all_folders, None);

        let show_bm_bar = match self.config.general.bookmarks_bar_mode.as_str() {
            "always" => true,
            "newtab" => is_start && self.config.general.show_bookmarks_bar,
            _ => false,
        };
        self.bookmarks_bar.update(
            &self.bookmarks,
            show_bm_bar,
            &self.config.general.bookmarks_bar_mode,
            self.config.general.show_other_bookmarks,
        );
        self.bookmarks_drawer.update(&self.bookmarks);
        self.passwords_drawer.update(&self.passwords.entries);
        self.sync_zoom_badge();
    }

    #[cfg(target_os = "linux")]
    fn sync_zoom_badge(&self) {
        let is_web = self
            .tabs
            .active_tab()
            .map(|t| !is_internal_page(&t.url))
            .unwrap_or(false);
        let pct = (1.2_f64.powf(self.zoom_level) * 100.0).round() as i32;
        self.app_menu.set_zoom_percent(pct);
        if is_web && (pct - 100).abs() >= 2 {
            self.zoom_badge_btn.set_label(&format!("{}%", pct));
            self.zoom_badge_btn.set_visible(true);
        } else {
            self.zoom_badge_btn.set_visible(false);
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn sync_site_controls(&self) {}

    #[cfg(target_os = "linux")]
    fn sync_nav_buttons(&self) {
        let (is_loading, can_back, can_fwd, is_web) = self
            .tabs
            .active_tab()
            .map(|t| {
                let web = !is_internal_page(&t.url);
                (t.is_loading && web, t.can_go_back && web, t.can_go_forward && web, web)
            })
            .unwrap_or((false, false, false, false));

        let style_nav = |btn: &gtk::Button, icon: &str, size: i32, enabled: bool| {
            let color = if enabled { "#fb923c" } else { "#7c3f1d" };
            btn.set_image(Some(&icons::svg_image_colored(icon, size, color)));
            if enabled {
                btn.style_context().remove_class("shoclaw-icon-disabled");
            } else {
                btn.style_context().add_class("shoclaw-icon-disabled");
            }
        };

        style_nav(&self.tb_back, icons::ICON_BACK, 14, can_back);
        style_nav(&self.tb_fwd, icons::ICON_FORWARD, 14, can_fwd);
        self.loading_bar.set_loading(is_loading);
        if is_loading {
            style_nav(&self.tb_reload, icons::ICON_CLOSE, 12, true);
            self.tb_reload.set_tooltip_text(Some("Stop loading"));
        } else {
            style_nav(&self.tb_reload, icons::ICON_RELOAD, 13, is_web);
            self.tb_reload.set_tooltip_text(Some("Reload (Ctrl+R)"));
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn sync_active_surface(&self, _focus_startpage: bool) {}

    fn spawn_content_webview(
        &mut self,
        tab_id: u64,
        url: &str,
    ) -> Result<CefTabHandle, Box<dyn std::error::Error>> {
        #[cfg(target_os = "linux")]
        {
            CefTabHandle::create(tab_id, url, &self.left_pane, self.proxy.clone())
        }
        #[cfg(not(target_os = "linux"))]
        {
            CefTabHandle::create(tab_id, url, self.proxy.clone())
        }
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

    pub fn open_new_tab(&mut self) -> Result<u64, Box<dyn std::error::Error>> {
        let target = if self.config.general.new_tab_url.trim().is_empty() {
            "shoclaw://start".to_string()
        } else {
            self.config.general.new_tab_url.clone()
        };
        self.open_tab(&target)
    }

    pub fn open_tab(&mut self, url: &str) -> Result<u64, Box<dyn std::error::Error>> {
        self.sync_audio_states();

        let switch_now = self.config.tabs.switch_to_new_tab || self.tabs.active_tab_id.is_none();
        if switch_now {
            if let Some(active_tab) = self.tabs.active_tab() {
                #[cfg(target_os = "linux")]
                if let Some(wv) = &active_tab.webview {
                    if let Some(thumb) = wv.capture_thumbnail(220, 124) {
                        self.thumbnails.borrow_mut().insert(active_tab.id, thumb);
                    }
                    wv.set_visible(false);
                }
                #[cfg(not(target_os = "linux"))]
                if let Some(wv) = &active_tab.webview {
                    wv.set_visible(false);
                }
            }
        }

        let (new_id, hibernated_ids) = self.tabs.create_tab_with_options(
            url,
            self.config.tabs.open_next_to_active,
            switch_now,
        );

        if is_internal_page(url) {
            if let Some(tab) = self.tabs.get_tab_mut(new_id) {
                tab.title = internal_page_title(url).to_string();
            }
            if switch_now {
                self.sync_active_surface(url == "shoclaw://start");
            }
        } else {
            let webview = self.spawn_content_webview(new_id, url)?;
            webview.set_visible(switch_now);
            webview.set_zoom_level(self.zoom_level);

            if let Some(tab) = self.tabs.get_tab_mut(new_id) {
                tab.attach_webview(webview);
            }
            if switch_now {
                self.sync_active_surface(false);
            }
        }

        for hib_id in hibernated_ids {
            if Some(hib_id) != self.split_tab_id {
                if let Some(tab) = self.tabs.get_tab_mut(hib_id) {
                    tab.detach_webview();
                }
            }
        }

        if let Some(active) = self.tabs.active_tab() {
            self.window
                .set_title(&format!("{} - Shoclaw", active.title));
        }

        self.save_session();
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
        #[cfg(target_os = "linux")]
        self.settings
            .refresh(&self.config, &self.site_prefs, self.passwords.entries.len());
        self.open_or_switch_internal("shoclaw://settings")
    }

    #[cfg(target_os = "linux")]
    fn refresh_settings_if_open(&self) {
        let on_settings = self
            .tabs
            .active_tab()
            .map(|t| t.url == "shoclaw://settings")
            .unwrap_or(false);
        if on_settings {
            self.settings
                .refresh(&self.config, &self.site_prefs, self.passwords.entries.len());
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn refresh_settings_if_open(&self) {}

    pub fn open_history(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        #[cfg(target_os = "linux")]
        {
            self.bookmarks_drawer.close();
            self.sidebar.set_bookmarks_active(false);
            self.passwords_drawer.close();
            self.sidebar.set_passwords_active(false);
            self.customize_drawer.close();
            self.sidebar.set_customize_active(false);
            self.history_drawer.update(&self.history.entries);
            let is_open = self.history_drawer.toggle();
            self.sidebar.set_history_active(is_open);
            self.ensure_horizontal_rail_for_drawer(is_open);
        }
        Ok(())
    }

    pub fn open_history_page(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        #[cfg(target_os = "linux")]
        {
            self.history_drawer.close();
            self.sidebar.set_history_active(false);
        }
        self.open_or_switch_internal("shoclaw://history")
    }

    pub fn open_downloads(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.open_or_switch_internal("shoclaw://downloads")
    }

    pub fn open_bookmarks(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        #[cfg(target_os = "linux")]
        {
            self.history_drawer.close();
            self.sidebar.set_history_active(false);
            self.passwords_drawer.close();
            self.sidebar.set_passwords_active(false);
            self.customize_drawer.close();
            self.sidebar.set_customize_active(false);
            self.bookmarks_drawer.update(&self.bookmarks);
            let is_open = self.bookmarks_drawer.toggle();
            self.sidebar.set_bookmarks_active(is_open);
            self.ensure_horizontal_rail_for_drawer(is_open);
        }
        Ok(())
    }

    pub fn open_passwords(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        #[cfg(target_os = "linux")]
        {
            self.history_drawer.close();
            self.sidebar.set_history_active(false);
            self.bookmarks_drawer.close();
            self.sidebar.set_bookmarks_active(false);
            self.customize_drawer.close();
            self.sidebar.set_customize_active(false);
            self.passwords_drawer.update(&self.passwords.entries);
            let is_open = self.passwords_drawer.toggle();
            self.sidebar.set_passwords_active(is_open);
            self.ensure_horizontal_rail_for_drawer(is_open);
        }
        Ok(())
    }

    pub fn toggle_customize_sidebar(&mut self) {
        #[cfg(target_os = "linux")]
        {
            self.history_drawer.close();
            self.sidebar.set_history_active(false);
            self.bookmarks_drawer.close();
            self.sidebar.set_bookmarks_active(false);
            self.passwords_drawer.close();
            self.sidebar.set_passwords_active(false);
            self.customize_drawer.update(&self.config);
            let is_open = self.customize_drawer.toggle();
            self.sidebar.set_customize_active(is_open);
            self.ensure_horizontal_rail_for_drawer(is_open);
        }
    }

    #[cfg(target_os = "linux")]
    fn ensure_horizontal_rail_for_drawer(&mut self, drawer_opened: bool) {
        if drawer_opened
            && self.config.tabs.tab_layout == TabLayout::Horizontal
            && !self.config.sidebar.horizontal_rail_open
        {
            self.config.sidebar.horizontal_rail_open = true;
            let _ = self.config.save();
            self.apply_tab_layout();
        }
    }

    pub fn set_sidebar_expand_on_hover(&mut self, enabled: bool) {
        self.config.sidebar.expand_on_hover = enabled;
        if enabled
            && self.config.tabs.tab_layout == TabLayout::Vertical
            && self.layout.mode == SidebarMode::Expanded
        {
            self.layout.mode = SidebarMode::Compact;
            self.config.general.sidebar_mode = SidebarMode::Compact;
        } else if !enabled {
            self.hover_pre_mode = None;
        }
        let _ = self.config.save();
        #[cfg(target_os = "linux")]
        {
            self.sidebar.apply_sidebar_config(&self.config.sidebar);
            self.apply_tab_layout();
            self.customize_drawer.update(&self.config);
            self.sync_sidebar_ui();
        }
    }

    pub fn set_sidebar_position_right(&mut self, right: bool) {
        self.config.sidebar.position_right = right;
        let _ = self.config.save();
        #[cfg(target_os = "linux")]
        {
            self.position_right_flag.set(right);
            self.sidebar.apply_sidebar_config(&self.config.sidebar);
            self.apply_sidebar_position();
            self.customize_drawer.update(&self.config);
            self.sync_sidebar_ui();
        }
    }

    #[cfg(target_os = "linux")]
    fn apply_sidebar_position(&self) {
        let right = self.config.sidebar.position_right;
        self.bookmarks_drawer.set_slide_right(!right);
        self.history_drawer.set_slide_right(!right);
        self.passwords_drawer.set_slide_right(!right);
        self.customize_drawer.set_slide_right(!right);

        if right {
            self.right_area.reorder_child(&self.viewport_paned, 0);
            self.right_area.reorder_child(&self.bookmarks_drawer.revealer, 1);
            self.right_area.reorder_child(&self.history_drawer.revealer, 2);
            self.right_area.reorder_child(&self.passwords_drawer.revealer, 3);
            self.right_area.reorder_child(&self.customize_drawer.revealer, 4);
        } else {
            self.right_area.reorder_child(&self.bookmarks_drawer.revealer, 0);
            self.right_area.reorder_child(&self.history_drawer.revealer, 1);
            self.right_area.reorder_child(&self.passwords_drawer.revealer, 2);
            self.right_area.reorder_child(&self.customize_drawer.revealer, 3);
            self.right_area.reorder_child(&self.viewport_paned, 4);
        }

        let sb = self.sidebar.root.clone();
        let ra = self.right_area.clone();
        self.paned_programmatic.set(true);
        if sb.parent().is_some() {
            self.body_paned.remove(&sb);
        }
        if ra.parent().is_some() {
            self.body_paned.remove(&ra);
        }
        if right {
            self.body_paned.pack1(&ra, true, false);
            self.body_paned.pack2(&sb, false, true);
        } else {
            self.body_paned.pack1(&sb, false, true);
            self.body_paned.pack2(&ra, true, false);
        }
        self.paned_programmatic.set(false);
        if self.config.tabs.tab_layout == TabLayout::Horizontal {
            let w = if self.config.sidebar.horizontal_rail_open {
                48
            } else {
                0
            };
            self.sidebar.set_tools_only_mode(true);
            self.sidebar
                .set_width_immediate(w, &self.body_paned, &self.paned_programmatic);
        } else {
            self.sidebar.set_tools_only_mode(false);
            self.sidebar
                .set_mode_immediate(self.layout.mode, &self.body_paned, &self.paned_programmatic);
        }
    }

    pub fn set_sidebar_tool_visible(&mut self, tool: &str, visible: bool) {
        match tool {
            "bookmarks" => self.config.sidebar.show_bookmarks = visible,
            "history" => self.config.sidebar.show_history = visible,
            "passwords" => self.config.sidebar.show_passwords = visible,
            "downloads" => self.config.sidebar.show_downloads = visible,
            _ => return,
        }
        let _ = self.config.save();
        #[cfg(target_os = "linux")]
        self.sidebar.apply_sidebar_config(&self.config.sidebar);
    }

    pub fn handle_sidebar_hover(&mut self, entered: bool) {
        #[cfg(target_os = "linux")]
        {
            if !self.config.sidebar.expand_on_hover
                || self.config.tabs.tab_layout != TabLayout::Vertical
            {
                return;
            }
            if entered {
                if self.layout.mode == SidebarMode::Compact {
                    self.hover_pre_mode = Some(SidebarMode::Compact);
                    self.layout.mode = SidebarMode::Expanded;
                    self.sidebar.animate_to_mode(
                        SidebarMode::Expanded,
                        &self.body_paned,
                        &self.paned_programmatic,
                    );
                    self.sync_sidebar_ui();
                }
            } else if self.hover_pre_mode == Some(SidebarMode::Compact)
                && !self.customize_drawer.revealer.reveals_child()
            {
                self.hover_pre_mode = None;
                self.layout.mode = SidebarMode::Compact;
                self.sidebar.animate_to_mode(
                    SidebarMode::Compact,
                    &self.body_paned,
                    &self.paned_programmatic,
                );
                self.sync_sidebar_ui();
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = entered;
    }

    pub fn create_bookmark_folder(&mut self, parent: String, name: String) {
        if let Some(created) = self.bookmarks.create_folder(&parent, &name) {
            #[cfg(target_os = "linux")]
            {
                self.bookmarks_view.update(&self.bookmarks.entries);
                let (title, url) = self
                    .tabs
                    .active_tab()
                    .map(|t| (t.title.clone(), t.url.clone()))
                    .unwrap_or_default();
                let existing = self.bookmarks.get(&url);
                let all_folders = self.bookmarks.all_folders();
                self.bookmark_popover.update(
                    &title,
                    &url,
                    existing,
                    &all_folders,
                    Some(&created),
                );
            }
            self.sync_site_controls();
        }
    }

    pub fn rename_bookmark_folder(&mut self, old_path: String, new_name: String) {
        if self.bookmarks.rename_folder(&old_path, &new_name).is_some() {
            #[cfg(target_os = "linux")]
            self.bookmarks_view.update(&self.bookmarks.entries);
            self.sync_site_controls();
        }
    }

    pub fn delete_bookmark_folder(&mut self, path: String) {
        self.bookmarks.delete_folder(&path);
        #[cfg(target_os = "linux")]
        self.bookmarks_view.update(&self.bookmarks.entries);
        self.sync_site_controls();
    }

    pub fn add_bookmark_separator(&mut self, folder: String) {
        self.bookmarks.add_separator(&folder);
        self.sync_site_controls();
    }

    pub fn open_bookmark_folder_in_tabs(&mut self, folder: String) {
        let urls = self.bookmarks.all_urls_in_folder_recursive(&folder);
        for url in urls {
            let _ = self.open_tab(&url);
        }
    }

    pub fn set_bookmarks_bar_mode(&mut self, mode: String) {
        let normalized = match mode.as_str() {
            "always" | "newtab" | "never" => mode,
            _ => "newtab".to_string(),
        };
        self.config.general.show_bookmarks_bar = normalized != "never";
        self.config.general.bookmarks_bar_mode = normalized;
        let _ = self.config.save();
        self.sync_site_controls();
        self.refresh_settings_if_open();
    }

    pub fn set_show_other_bookmarks(&mut self, show: bool) {
        self.config.general.show_other_bookmarks = show;
        let _ = self.config.save();
        self.sync_site_controls();
    }

    pub fn toggle_bookmark_current(&mut self) {
        let Some((title, url)) = self
            .tabs
            .active_tab()
            .map(|t| (t.title.clone(), t.url.clone()))
        else {
            return;
        };
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            let _ = self.open_bookmarks();
            return;
        }
        if !self.bookmarks.is_bookmarked(&url) {
            self.bookmarks.upsert(
                title.clone(),
                url.clone(),
                "Bookmarks Toolbar".to_string(),
                Vec::new(),
                current_time_hhmm(),
            );
            #[cfg(target_os = "linux")]
            self.bookmarks_view.update(&self.bookmarks.entries);
        }
        self.sync_site_controls();
        #[cfg(target_os = "linux")]
        self.bookmark_popover.open_popover();
    }

    pub fn save_bookmark(
        &mut self,
        title: String,
        url: String,
        folder: String,
        tags: Vec<String>,
    ) {
        self.bookmarks
            .upsert(title, url, folder, tags, current_time_hhmm());
        #[cfg(target_os = "linux")]
        self.bookmarks_view.update(&self.bookmarks.entries);
        self.sync_site_controls();
    }

    pub fn remove_bookmark(&mut self, url: &str) {
        self.bookmarks.remove(url);
        #[cfg(target_os = "linux")]
        self.bookmarks_view.update(&self.bookmarks.entries);
        self.sync_site_controls();
    }

    pub fn toggle_site_shield(&mut self, host: &str, enabled: bool) {
        self.site_prefs.set_shield_enabled(host, enabled);
        crate::filter::set_shield_enabled_for_host(host, enabled);
        self.sync_site_controls();
        let _ = self.reload_active();
    }

    pub fn clear_site_cookies(&self, url: &str) {
        crate::engine::clear_site_cookies(url);
        if let Some(wv) = self.active_webview() {
            wv.execute_js("try{localStorage.clear();sessionStorage.clear();}catch(e){}");
            wv.reload();
        }
    }

    pub fn set_site_permission(
        &mut self,
        host: &str,
        kind: SitePermissionKind,
        state: PermissionState,
    ) {
        self.site_prefs.set_permission(host, kind, state);
        self.sync_site_controls();
    }

    pub fn open_translate_popover(&self) {
        #[cfg(target_os = "linux")]
        self.translate_popover.open_popover();
    }

    pub fn translate_active_page(&self, lang: &str) {
        if let Some(wv) = self.active_webview() {
            wv.translate_page(lang);
        }
    }

    pub fn apply_translation(&self, tab_id: u64, offset: usize, items: &[String]) {
        if let Some(tab) = self.tabs.get_tab(tab_id) {
            if let Some(wv) = &tab.webview {
                wv.apply_translation(offset, items);
            }
        }
    }

    pub fn restore_original_page(&self) {
        if let Some(wv) = self.active_webview() {
            wv.restore_original_page();
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        #[cfg(target_os = "linux")]
        {
            self.history_view.update(&self.history.entries);
            self.history_drawer.update(&self.history.entries);
        }
    }

    pub fn clear_downloads(&mut self) {
        self.downloads.clear_completed();
        #[cfg(target_os = "linux")]
        {
            self.downloads_view.update(&self.downloads.entries);
            self.downloads_popover.update(&self.downloads.entries);
        }
    }

    pub fn remove_download_entry(&mut self, id: u64) {
        self.downloads.remove_entry(id);
        #[cfg(target_os = "linux")]
        {
            self.downloads_view.update(&self.downloads.entries);
            self.downloads_popover.update(&self.downloads.entries);
        }
    }

    pub fn toggle_mute_tab(&mut self, tab_id: u64) {
        if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
            tab.is_muted = !tab.is_muted;
            let muted = tab.is_muted;
            if let Some(ref wv) = tab.webview {
                wv.set_audio_muted(muted);
            }
        }
        self.sync_sidebar_ui();
    }

    pub fn cancel_download(&mut self, id: u64) {
        crate::engine::cancel_download(id);
        self.downloads.mark_canceled(id);
        #[cfg(target_os = "linux")]
        {
            self.downloads_view.update(&self.downloads.entries);
            self.downloads_popover.update(&self.downloads.entries);
        }
    }

    pub fn retry_download(&mut self, url: &str) {
        if url.trim().is_empty() {
            return;
        }
        if let Some(wv) = self.active_webview() {
            wv.start_download(url);
            return;
        }
        if let Some(wv) = self.tabs.tabs.iter().find_map(|t| t.webview.as_ref()) {
            wv.start_download(url);
            return;
        }
        let _ = self.proxy.send_event(AppEvent::OpenUrlInNewTab(url.to_string()));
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
        if self.active_webview().is_none() {
            return;
        }
        self.is_devtools_open = !self.is_devtools_open;
        #[cfg(target_os = "linux")]
        {
            if self.is_devtools_open {
                let active_url = self
                    .tabs
                    .active_tab()
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                self.devtools_pane.widget.set_visible(true);
                let total_h = self.viewport_paned.allocated_height().max(500);
                self.viewport_paned.set_position((total_h - 320).max(180));
                if let Some(wv) = self.active_webview() {
                    wv.show_dev_tools(&self.devtools_pane, &active_url);
                }
            } else {
                // Keep DevTools alive in memory so reopening on the same tab is instant without refreshing.
                self.devtools_pane.widget.set_visible(false);
            }
        }
    }

    pub fn on_devtools_closed(&mut self) {
        self.is_devtools_open = false;
        #[cfg(target_os = "linux")]
        {
            self.devtools_pane.close();
            self.devtools_pane.widget.set_visible(false);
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
            self.responsive_bar.set_size(width, height);
            self.apply_responsive_dimensions(width, height);
        }
    }

    #[cfg(target_os = "linux")]
    fn apply_responsive_layout(&self) {
        if self.is_responsive_mode {
            let (w, h) = self.responsive_bar.current_size();
            self.apply_responsive_dimensions(w, h);
        } else {
            self.rdm_right.set_visible(false);
            self.rdm_bottom.set_visible(false);
            self.rdm_corner.set_visible(false);
            self.rdm_grid.set_hexpand(true);
            self.rdm_grid.set_vexpand(true);
            self.rdm_grid.set_halign(gtk::Align::Fill);
            self.rdm_grid.set_valign(gtk::Align::Fill);
            self.content_box.set_hexpand(true);
            self.content_box.set_vexpand(true);
            self.content_box.set_halign(gtk::Align::Fill);
            self.content_box.set_valign(gtk::Align::Fill);
            self.content_box.set_size_request(-1, -1);
            self.content_box
                .style_context()
                .remove_class("shoclaw-rdm-active");
            self.content_stage.set_child_packing(
                &self.rdm_grid,
                true,
                true,
                0,
                gtk::PackType::Start,
            );
            if let Some(wv) = self.active_webview() {
                let widget = wv.host_widget();
                widget.set_hexpand(true);
                widget.set_vexpand(true);
                widget.set_size_request(-1, -1);
                self.left_pane.set_child_packing(
                    widget,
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
        self.rdm_right.set_visible(true);
        self.rdm_bottom.set_visible(true);
        self.rdm_corner.set_visible(true);
        self.rdm_grid.set_hexpand(false);
        self.rdm_grid.set_vexpand(false);
        self.rdm_grid.set_halign(gtk::Align::Center);
        self.rdm_grid.set_valign(gtk::Align::Center);
        self.content_box.set_hexpand(false);
        self.content_box.set_vexpand(false);
        self.content_box.set_halign(gtk::Align::Fill);
        self.content_box.set_valign(gtk::Align::Fill);
        self.content_box.set_size_request(w, h);
        self.content_box
            .style_context()
            .add_class("shoclaw-rdm-active");
        self.content_stage.set_child_packing(
            &self.rdm_grid,
            false,
            false,
            16,
            gtk::PackType::Start,
        );
        if let Some(wv) = self.active_webview() {
            let widget = wv.host_widget();
            widget.set_hexpand(false);
            widget.set_vexpand(false);
            widget.set_size_request(w, h);
            self.left_pane.set_child_packing(
                widget,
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
            if self.config.tabs.tab_layout == TabLayout::Horizontal {
                let target = if self.config.sidebar.horizontal_rail_open {
                    48
                } else {
                    0
                };
                self.sidebar.set_width_immediate(
                    target,
                    &self.body_paned,
                    &self.paned_programmatic,
                );
                return;
            }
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
        self.save_session();
        self.sync_sidebar_ui();
    }

    pub fn reorder_tab(&mut self, from_id: u64, to_id: u64, insert_after: bool) {
        if self.tabs.reorder_tab(from_id, to_id, insert_after) {
            self.save_session();
            self.sync_sidebar_ui();
        }
    }

    pub fn move_tab_to_slot(&mut self, tab_id: u64, is_pinned: bool, target_index: usize) {
        if self
            .tabs
            .move_tab_to_group_index(tab_id, is_pinned, target_index)
        {
            self.save_session();
            self.sync_sidebar_ui();
        }
    }

    pub fn save_session(&self) {
        if self.config.privacy.history_mode == "never" {
            return;
        }
        let active_id = self.tabs.active_tab_id;
        let mut active_index = 0;
        let tabs: Vec<SessionTab> = self
            .tabs
            .tabs
            .iter()
            .enumerate()
            .map(|(idx, t)| {
                if Some(t.id) == active_id {
                    active_index = idx;
                }
                SessionTab {
                    url: t.url.clone(),
                    title: t.title.clone(),
                    is_pinned: t.is_pinned,
                }
            })
            .collect();
        if !tabs.is_empty() {
            SessionState { tabs, active_index }.save();
        }
    }

    pub fn open_in_split_view(&mut self, tab_id: u64) {
        #[cfg(target_os = "linux")]
        {
            if Some(tab_id) == self.tabs.active_tab_id {
                return;
            }
            let active_is_web = self
                .tabs
                .active_tab()
                .map(|t| !is_internal_page(&t.url))
                .unwrap_or(false);
            if !active_is_web {
                return;
            }
            let Some((target_url, target_title, needs_wake)) = self
                .tabs
                .get_tab(tab_id)
                .map(|t| (t.url.clone(), t.title.clone(), t.webview.is_none()))
            else {
                return;
            };
            if is_internal_page(&target_url) {
                return;
            }

            if let Some(old_id) = self.split_tab_id.take() {
                if old_id != tab_id {
                    if let Some(old_tab) = self.tabs.get_tab(old_id) {
                        if let Some(wv) = &old_tab.webview {
                            wv.reparent_to(&self.left_pane);
                            if self.tabs.active_tab_id != Some(old_id) {
                                wv.set_visible(false);
                            }
                        }
                    }
                }
            }

            if needs_wake {
                if let Ok(wv) = CefTabHandle::create(
                    tab_id,
                    &target_url,
                    &self.right_pane,
                    self.proxy.clone(),
                ) {
                    wv.set_visible(true);
                    if let Some(t) = self.tabs.get_tab_mut(tab_id) {
                        t.attach_webview(wv);
                    }
                }
            } else if let Some(t) = self.tabs.get_tab(tab_id) {
                if let Some(wv) = &t.webview {
                    wv.reparent_to(&self.right_pane);
                    wv.set_visible(true);
                }
            }

            self.right_split_title.set_text(&target_title);
            self.right_split_wrap.set_visible(true);
            let half = (self.content_box.allocated_width() / 2).max(300);
            self.split_paned.set_position(half);
            self.split_tab_id = Some(tab_id);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = tab_id;
    }

    pub fn toggle_split_view(&mut self) {
        if self.split_tab_id.is_some() {
            self.close_split_view();
            return;
        }
        let active_id = self.tabs.active_tab_id;
        if let Some(other_id) = self
            .tabs
            .tabs
            .iter()
            .find(|t| Some(t.id) != active_id && !is_internal_page(&t.url))
            .map(|t| t.id)
        {
            self.open_in_split_view(other_id);
        }
    }

    pub fn swap_split_panes(&mut self) {
        #[cfg(target_os = "linux")]
        {
            let Some(sid) = self.split_tab_id else {
                return;
            };
            let Some(aid) = self.tabs.active_tab_id else {
                return;
            };
            if aid == sid {
                return;
            }
            if let Some(a_tab) = self.tabs.get_tab(aid) {
                if let Some(wv) = &a_tab.webview {
                    wv.reparent_to(&self.right_pane);
                    wv.set_visible(true);
                }
            }
            if let Some(s_tab) = self.tabs.get_tab(sid) {
                if let Some(wv) = &s_tab.webview {
                    wv.reparent_to(&self.left_pane);
                    wv.set_visible(true);
                }
            }
            let a_title = self
                .tabs
                .get_tab(aid)
                .map(|t| t.title.clone())
                .unwrap_or_else(|| "Split View".to_string());
            self.split_tab_id = Some(aid);
            self.right_split_title.set_text(&a_title);

            let (_ok, hibernated_ids) = self.tabs.switch_to_tab(sid);
            for hib_id in hibernated_ids {
                if Some(hib_id) != self.split_tab_id {
                    if let Some(tab) = self.tabs.get_tab_mut(hib_id) {
                        tab.detach_webview();
                    }
                }
            }
            self.sync_active_surface(false);
            if let Some(active) = self.tabs.active_tab() {
                self.window
                    .set_title(&format!("{} - Shoclaw", active.title));
            }
            self.sync_sidebar_ui();
        }
    }

    pub fn close_split_view(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(sid) = self.split_tab_id.take() {
            if let Some(tab) = self.tabs.get_tab(sid) {
                if let Some(wv) = &tab.webview {
                    wv.reparent_to(&self.left_pane);
                    if self.tabs.active_tab_id != Some(sid) {
                        wv.set_visible(false);
                    }
                }
            }
            self.right_split_wrap.set_visible(false);
        }
    }

    pub fn open_find_bar(&self) {
        #[cfg(target_os = "linux")]
        self.find_bar.open();
    }

    pub fn close_find_bar(&self) {
        #[cfg(target_os = "linux")]
        self.find_bar.close();
        if let Some(wv) = self.active_webview() {
            wv.stop_finding();
        }
    }

    pub fn find_in_page(&self, query: &str, forward: bool, find_next: bool) {
        if let Some(wv) = self.active_webview() {
            wv.find(query, forward, find_next);
        }
    }

    pub fn adjust_zoom(&mut self, delta: Option<f64>) {
        self.zoom_level = match delta {
            Some(d) => (self.zoom_level + d).clamp(-3.0, 5.0),
            None => 0.0,
        };
        if let Some(wv) = self.active_webview() {
            wv.set_zoom_level(self.zoom_level);
        }
        #[cfg(target_os = "linux")]
        self.sync_zoom_badge();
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
        if to_close.is_empty() {
            return Ok(());
        }
        #[cfg(target_os = "linux")]
        if self.config.tabs.confirm_close_multiple && to_close.len() > 1 {
            let dlg = gtk::MessageDialog::new(
                Some(self.window.gtk_window()),
                gtk::DialogFlags::MODAL,
                gtk::MessageType::Question,
                gtk::ButtonsType::YesNo,
                &format!("Close {} other tabs?", to_close.len()),
            );
            let resp = dlg.run();
            dlg.close();
            if resp != gtk::ResponseType::Yes {
                return Ok(());
            }
        }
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
        self.sync_search_engine_pickers();
    }

    pub fn update_homepage(&mut self, url: String) {
        self.homepage = url.clone();
        self.config.general.homepage = url;
        let _ = self.config.save();
    }

    pub fn set_restore_session(&mut self, enabled: bool) {
        self.config.general.restore_session = enabled;
        let _ = self.config.save();
    }

    pub fn set_show_bookmarks_bar(&mut self, enabled: bool) {
        self.config.general.show_bookmarks_bar = enabled;
        self.config.general.bookmarks_bar_mode = if enabled {
            "newtab".to_string()
        } else {
            "never".to_string()
        };
        let _ = self.config.save();
        self.sync_site_controls();
    }

    pub fn set_global_adblock(&mut self, enabled: bool) {
        self.config.privacy.adblock_enabled = enabled;
        crate::filter::set_global_shield_enabled(enabled);
        let _ = self.config.save();
        self.sync_site_controls();
    }

    pub fn clear_all_cookies(&self) {
        crate::engine::clear_all_cookies();
        if let Some(wv) = self.active_webview() {
            wv.execute_js("try{localStorage.clear();sessionStorage.clear();}catch(e){}");
        }
    }

    pub fn set_ask_save_passwords(&mut self, enabled: bool) {
        self.config.privacy.ask_save_passwords = enabled;
        let _ = self.config.save();
    }

    pub fn set_autofill_passwords(&mut self, enabled: bool) {
        self.config.privacy.autofill_passwords = enabled;
        let _ = self.config.save();
    }

    pub fn set_default_zoom(&mut self, zoom: f64) {
        let clamped = zoom.clamp(-3.0, 5.0);
        self.config.appearance.default_zoom = clamped;
        let _ = self.config.save();
        self.zoom_level = clamped;
        if let Some(wv) = self.active_webview() {
            wv.set_zoom_level(self.zoom_level);
        }
        #[cfg(target_os = "linux")]
        self.sync_zoom_badge();
    }

    pub fn set_keep_audio_awake(&mut self, enabled: bool) {
        self.config.performance.keep_audio_awake = enabled;
        let _ = self.config.save();
    }

    pub fn set_keep_pinned_awake(&mut self, enabled: bool) {
        self.config.performance.keep_pinned_awake = enabled;
        let _ = self.config.save();
    }

    pub fn offer_save_password(&self, origin: String, username: String, password: String) {
        if !self.config.privacy.ask_save_passwords || password.is_empty() {
            return;
        }
        let norm_org = crate::storage::normalize_origin(&origin)
            .unwrap_or_else(|| origin.to_lowercase());
        if self
            .config
            .privacy
            .never_save_origins
            .iter()
            .any(|o| o.eq_ignore_ascii_case(&norm_org))
        {
            return;
        }
        let existing = self.passwords.find_exact(&origin, &username);
        if let Some(entry) = existing {
            if entry.password == password {
                return;
            }
        }
        let is_update = existing.is_some();
        #[cfg(target_os = "linux")]
        self.password_prompt
            .show_save_prompt(&origin, &username, &password, is_update);
    }

    pub fn save_password(&mut self, origin: String, username: String, password: String) {
        if password.is_empty() {
            return;
        }
        self.passwords
            .upsert(origin, username, password, current_time_hhmm());
        self.sync_site_controls();
        self.refresh_settings_if_open();
    }

    pub fn update_password(
        &mut self,
        id: u64,
        origin: String,
        username: String,
        password: String,
    ) {
        self.passwords
            .update_by_id(id, origin, username, password, current_time_hhmm());
        self.sync_site_controls();
    }

    pub fn delete_password(&mut self, id: u64) {
        self.passwords.remove(id);
        self.sync_site_controls();
        self.refresh_settings_if_open();
    }

    pub fn autofill_active_page(&self, username: &str, password: &str) {
        if let Some(wv) = self.active_webview() {
            wv.autofill_credentials(username, password);
        }
    }

    pub fn on_page_loaded_for_autofill(&self, tab_id: u64, url: &str) {
        if let Some(tab) = self.tabs.get_tab(tab_id) {
            if let Some(wv) = &tab.webview {
                wv.apply_color_scheme(&self.config.appearance.website_color_scheme);
                if self.zoom_level.abs() > 0.01 {
                    wv.set_zoom_level(self.zoom_level);
                }
                #[cfg(target_os = "linux")]
                if let Some(thumb) = wv.capture_thumbnail(220, 124) {
                    self.thumbnails.borrow_mut().insert(tab_id, thumb);
                }
                if self.config.privacy.autofill_passwords {
                    let matches = self.passwords.for_origin(url);
                    if matches.len() == 1 {
                        wv.autofill_credentials(&matches[0].username, &matches[0].password);
                    }
                }
            }
        }
        if self.tabs.active_tab_id == Some(tab_id) {
            self.sync_site_controls();
        }
    }

    #[cfg(target_os = "linux")]
    pub fn apply_startpage_settings(&self) {
        self.startpage.apply_settings(
            &self.config.startpage,
            &self.config.shortcuts,
            &self.history.entries,
            &self.bookmarks.entries,
            &self.downloads.entries,
        );
    }

    #[cfg(not(target_os = "linux"))]
    pub fn apply_startpage_settings(&self) {}

    pub fn set_default_browser(&self) {
        #[cfg(target_os = "linux")]
        let _ = crate::ui::theme::set_as_default_browser();
    }

    pub fn update_new_tab_url(&mut self, url: String) {
        self.config.general.new_tab_url = url;
        let _ = self.config.save();
    }

    pub fn update_startpage_config(&mut self, cfg: StartpageConfig) {
        self.config.startpage = cfg;
        let _ = self.config.save();
        self.apply_startpage_settings();
    }

    pub fn add_search_engine(&mut self, name: String, keyword: String, url_template: String) {
        self.config.search.engines.push(SearchEngineEntry {
            name,
            keyword,
            url_template,
            enabled: true,
        });
        let _ = self.config.save();
        self.sync_search_engine_pickers();
        self.refresh_settings_if_open();
    }

    pub fn toggle_search_engine(&mut self, index: usize, enabled: bool) {
        if let Some(e) = self.config.search.engines.get_mut(index) {
            e.enabled = enabled;
            let _ = self.config.save();
            self.sync_search_engine_pickers();
        }
    }

    pub fn remove_search_engine(&mut self, index: usize) {
        if self.config.search.engines.len() > 1 && index < self.config.search.engines.len() {
            self.config.search.engines.remove(index);
            let _ = self.config.save();
            self.sync_search_engine_pickers();
            self.refresh_settings_if_open();
        }
    }

    pub fn update_search_suggestions(
        &mut self,
        history: bool,
        bookmarks: bool,
        open_tabs: bool,
        shortcuts: bool,
    ) {
        self.config.search.suggest_history = history;
        self.config.search.suggest_bookmarks = bookmarks;
        self.config.search.suggest_open_tabs = open_tabs;
        self.config.search.suggest_shortcuts = shortcuts;
        let _ = self.config.save();
    }

    fn active_search_engine_name(&self) -> String {
        let cur = self.config.general.search_engine.as_str();
        if let Some(eng) = self
            .config
            .search
            .engines
            .iter()
            .find(|e| e.url_template == cur)
        {
            return eng.name.clone();
        }
        let lower = cur.to_lowercase();
        if lower.contains("google") {
            "Google".to_string()
        } else if lower.contains("brave") {
            "Brave Search".to_string()
        } else if lower.contains("bing") {
            "Bing".to_string()
        } else if lower.contains("perplexity") {
            "Perplexity".to_string()
        } else {
            "DuckDuckGo".to_string()
        }
    }

    pub fn update_url_suggestions(&mut self, query: &str) {
        #[cfg(target_os = "linux")]
        {
            use std::sync::atomic::Ordering;

            self.url_suggest_query = query.to_string();
            let engine_name = self.active_search_engine_name();
            let tab_tuples: Vec<(u64, String, String)> = self
                .tabs
                .tabs
                .iter()
                .map(|t| (t.id, t.title.clone(), t.url.clone()))
                .collect();
            self.url_suggest.update_suggestions(
                query,
                &engine_name,
                &[],
                &self.config.search,
                &tab_tuples,
                &self.bookmarks.entries,
                &self.history.entries,
                &self.config.shortcuts,
            );

            let q_trimmed = query.trim().to_string();
            let q_low = q_trimmed.to_lowercase();
            let gen = self.url_suggest_gen.fetch_add(1, Ordering::SeqCst) + 1;
            if q_trimmed.is_empty()
                || q_low.starts_with("http://")
                || q_low.starts_with("https://")
                || q_low.starts_with("shoclaw://")
                || q_low.starts_with("view-source:")
                || q_low.starts_with('@')
            {
                return;
            }

            let gen_arc = self.url_suggest_gen.clone();
            let proxy = self.proxy.clone();
            let use_ddg = self
                .config
                .general
                .search_engine
                .to_lowercase()
                .contains("duckduckgo");
            let raw_query_owned = query.to_string();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(110));
                if gen_arc.load(Ordering::SeqCst) != gen {
                    return;
                }
                let items = fetch_web_search_suggestions(&q_trimmed, use_ddg);
                if gen_arc.load(Ordering::SeqCst) == gen && !items.is_empty() {
                    let _ = proxy.send_event(AppEvent::WebSearchSuggestions {
                        query: raw_query_owned,
                        items,
                    });
                }
            });
        }
        #[cfg(not(target_os = "linux"))]
        let _ = query;
    }

    pub fn apply_web_search_suggestions(&self, query: &str, items: &[String]) {
        #[cfg(target_os = "linux")]
        {
            if query != self.url_suggest_query || !self.url_entry.has_focus() {
                return;
            }
            let engine_name = self.active_search_engine_name();
            let tab_tuples: Vec<(u64, String, String)> = self
                .tabs
                .tabs
                .iter()
                .map(|t| (t.id, t.title.clone(), t.url.clone()))
                .collect();
            self.url_suggest.update_suggestions(
                query,
                &engine_name,
                items,
                &self.config.search,
                &tab_tuples,
                &self.bookmarks.entries,
                &self.history.entries,
                &self.config.shortcuts,
            );
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (query, items);
    }

    pub fn url_suggest_move(&self, delta: isize) {
        #[cfg(target_os = "linux")]
        {
            self.url_suggest.move_selection(delta);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = delta;
    }

    pub fn url_suggest_activate(&self) {
        #[cfg(target_os = "linux")]
        {
            if !self.url_suggest.activate_selected() {
                let text = self.url_entry.text().trim().to_string();
                if !text.is_empty() {
                    let _ = self.proxy.send_event(AppEvent::Navigate(text));
                }
            }
        }
    }

    pub fn open_external_url(&mut self, url: &str) {
        let trimmed = url.trim();
        if !trimmed.is_empty() && trimmed != "FOCUS" {
            let _ = self.open_tab(trimmed);
        }
        #[cfg(target_os = "linux")]
        {
            use tao::platform::unix::WindowExtUnix;
            self.window.gtk_window().present();
        }
    }

    pub fn confirm_external_protocol(&mut self, scheme: &str, url: &str, origin: &str) {
        #[cfg(target_os = "linux")]
        {
            use tao::platform::unix::WindowExtUnix;
            let key = (origin.to_string(), scheme.to_string());
            if self.allowed_protocols.contains(&key) {
                let _ = std::process::Command::new("xdg-open").arg(url).spawn();
                return;
            }

            let dialog = gtk::Dialog::with_buttons(
                Some("Open External Application"),
                Some(self.window.gtk_window()),
                gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
                &[
                    ("Cancel", gtk::ResponseType::Cancel),
                    ("Open Application", gtk::ResponseType::Accept),
                ],
            );
            dialog.style_context().add_class("shoclaw-popover");
            dialog.set_default_response(gtk::ResponseType::Accept);
            if let Some(ok_w) = dialog.widget_for_response(gtk::ResponseType::Accept) {
                ok_w.style_context().add_class("shoclaw-primary-btn");
            }

            let content = dialog.content_area();
            content.set_border_width(18);
            content.set_spacing(10);

            let title = gtk::Label::new(Some(&format!("Open {} link?", scheme)));
            title.style_context().add_class("shoclaw-settings-heading");
            title.set_xalign(0.0);

            let desc = gtk::Label::new(Some(&format!(
                "{} wants to launch an external application to open this {}:// link.",
                origin, scheme
            )));
            desc.set_xalign(0.0);
            desc.set_line_wrap(true);
            desc.set_max_width_chars(52);

            let preview: String = if url.chars().count() > 96 {
                format!("{}...", url.chars().take(96).collect::<String>())
            } else {
                url.to_string()
            };
            let url_lbl = gtk::Label::new(Some(&preview));
            url_lbl.style_context().add_class("shoclaw-muted");
            url_lbl.set_xalign(0.0);
            url_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            url_lbl.set_max_width_chars(56);

            let remember_cb = gtk::CheckButton::with_label(&format!(
                "Always allow {} to open {} links this session",
                origin, scheme
            ));

            content.pack_start(&title, false, false, 0);
            content.pack_start(&desc, false, false, 0);
            content.pack_start(&url_lbl, false, false, 2);
            content.pack_start(&remember_cb, false, false, 4);
            content.show_all();

            let resp = dialog.run();
            let remember = remember_cb.is_active();
            dialog.close();

            if resp == gtk::ResponseType::Accept {
                if remember {
                    self.allowed_protocols.insert(key);
                }
                let _ = std::process::Command::new("xdg-open").arg(url).spawn();
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (scheme, url, origin);
    }

    pub fn set_tracking_protection(&mut self, level: String) {
        self.config.privacy.adblock_enabled = level != "off";
        self.config.privacy.tracking_protection = level.clone();
        crate::filter::set_tracking_level(&level);
        let _ = self.config.save();
        self.sync_site_controls();
    }

    pub fn set_send_dnt_gpc(&mut self, enabled: bool) {
        self.config.privacy.send_dnt_gpc = enabled;
        crate::filter::set_send_dnt_gpc(enabled);
        let _ = self.config.save();
    }

    pub fn set_https_only(&mut self, enabled: bool) {
        self.config.privacy.https_only = enabled;
        let _ = self.config.save();
    }

    pub fn clear_browsing_data(
        &mut self,
        cookies: bool,
        cache: bool,
        history: bool,
        downloads: bool,
    ) {
        if cookies {
            self.clear_all_cookies();
        }
        if cache {
            crate::storage::clear_cef_cache_dir();
        }
        if history {
            self.clear_history();
        }
        if downloads {
            self.clear_downloads();
        }
        self.refresh_settings_if_open();
    }

    pub fn clear_specific_site_data(&mut self, domain: &str) {
        let host = domain
            .trim()
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or("")
            .to_lowercase();
        if host.is_empty() {
            return;
        }
        crate::engine::clear_site_cookies(&format!("https://{}", host));
        self.history.remove_for_host(&host);
        #[cfg(target_os = "linux")]
        self.history_drawer.update(&self.history.entries);
    }

    pub fn set_clear_cookies_on_close(&mut self, enabled: bool) {
        self.config.privacy.clear_cookies_on_close = enabled;
        let _ = self.config.save();
    }

    pub fn set_history_mode(&mut self, mode: String) {
        self.config.privacy.history_mode = mode;
        let _ = self.config.save();
    }

    pub fn set_doh_config(&mut self, mode: String, custom_url: String) {
        self.config.privacy.doh_mode = mode.clone();
        self.config.privacy.doh_custom_url = custom_url.clone();
        let _ = self.config.save();
        crate::engine::apply_doh_preference_live(&mode, &custom_url);
    }

    pub fn add_password_exception(&mut self, origin: String) {
        let norm = crate::storage::normalize_origin(&origin)
            .unwrap_or_else(|| origin.trim().to_lowercase());
        if norm.is_empty() {
            return;
        }
        if !self
            .config
            .privacy
            .never_save_origins
            .iter()
            .any(|o| o.eq_ignore_ascii_case(&norm))
        {
            self.config.privacy.never_save_origins.push(norm);
            let _ = self.config.save();
            self.refresh_settings_if_open();
        }
    }

    pub fn remove_password_exception(&mut self, origin: &str) {
        self.config
            .privacy
            .never_save_origins
            .retain(|o| !o.eq_ignore_ascii_case(origin));
        let _ = self.config.save();
        self.refresh_settings_if_open();
    }

    pub fn set_primary_password(&mut self, new_pass: String) {
        let hash = crate::storage::hash_primary_password(&new_pass);
        self.config.privacy.primary_password_hash = hash.clone();
        let _ = self.config.save();
        #[cfg(target_os = "linux")]
        self.passwords_drawer.set_primary_password_hash(&hash);
        self.refresh_settings_if_open();
    }

    pub fn export_passwords_csv(&self, path: &str) {
        let _ = self.passwords.export_csv(std::path::Path::new(path));
    }

    pub fn import_passwords_csv(&mut self, path: &str) {
        if self
            .passwords
            .import_csv(std::path::Path::new(path), current_time_hhmm())
            .is_ok()
        {
            self.sync_site_controls();
            self.refresh_settings_if_open();
        }
    }

    pub fn set_website_color_scheme(&mut self, scheme: String) {
        self.config.appearance.website_color_scheme = scheme.clone();
        let _ = self.config.save();
        #[cfg(target_os = "linux")]
        theme::install_global_css_themed(&self.config.appearance.accent_color, &scheme);
        for tab in &self.tabs.tabs {
            if let Some(wv) = &tab.webview {
                wv.apply_color_scheme(&scheme);
            }
        }
    }

    pub fn set_accent_color(&mut self, hex: String) {
        self.config.appearance.accent_color = hex.clone();
        let _ = self.config.save();
        #[cfg(target_os = "linux")]
        theme::install_global_css_themed(&hex, &self.config.appearance.website_color_scheme);
    }

    pub fn set_density(&mut self, density: String) {
        self.config.appearance.density = density.clone();
        let _ = self.config.save();
        #[cfg(target_os = "linux")]
        {
            let ctx = self.root_vbox.style_context();
            ctx.remove_class("shoclaw-density-compact");
            ctx.remove_class("shoclaw-density-touch");
            match density.as_str() {
                "compact" => ctx.add_class("shoclaw-density-compact"),
                "touch" => ctx.add_class("shoclaw-density-touch"),
                _ => {}
            }
        }
    }

    pub fn set_min_font_size(&mut self, size: i32) {
        let clamped = size.clamp(8, 24);
        self.config.appearance.min_font_size = clamped;
        crate::engine::set_min_font_size(clamped);
        let _ = self.config.save();
    }

    pub fn set_download_directory(&mut self, dir: String) {
        self.config.downloads.directory = dir.clone();
        crate::storage::set_custom_downloads_dir(&dir);
        let _ = self.config.save();
    }

    pub fn set_ask_where_to_save(&mut self, ask: bool) {
        self.config.downloads.ask_where_to_save = ask;
        crate::storage::set_ask_where_to_save(ask);
        let _ = self.config.save();
    }

    pub fn set_clear_downloads_on_exit(&mut self, clear: bool) {
        self.config.downloads.clear_on_exit = clear;
        let _ = self.config.save();
    }

    pub fn set_open_pdf_internally(&mut self, enabled: bool) {
        self.config.downloads.open_pdf_internally = enabled;
        let _ = self.config.save();
    }

    pub fn update_tabs_config(&mut self, cfg: TabsConfig) {
        let prev_layout = self.config.tabs.tab_layout;
        self.config.tabs = cfg.clone();
        let _ = self.config.save();
        #[cfg(target_os = "linux")]
        {
            self.sidebar.set_middle_click_close(cfg.middle_click_close);
            self.sidebar.set_hover_preview_enabled(cfg.show_tab_hover_preview);
            self.horizontal_tabbar.set_middle_click_close(cfg.middle_click_close);
            self.horizontal_tabbar.set_hover_preview_enabled(cfg.show_tab_hover_preview);
        }
        if cfg.tab_layout != prev_layout {
            self.apply_tab_layout();
        }
        self.sync_mute_states();
    }

    pub fn set_tab_layout(&mut self, layout: TabLayout) {
        self.config.tabs.tab_layout = layout;
        self.hover_pre_mode = None;
        let _ = self.config.save();
        self.apply_tab_layout();
        #[cfg(target_os = "linux")]
        self.customize_drawer.update(&self.config);
        self.sync_sidebar_ui();
        self.refresh_settings_if_open();
    }

    pub fn set_vertical_mode(&mut self, mode: SidebarMode) {
        self.config.tabs.tab_layout = TabLayout::Vertical;
        self.config.general.sidebar_mode = mode;
        self.layout.mode = mode;
        self.hover_pre_mode = None;
        let _ = self.config.save();
        self.apply_tab_layout();
        #[cfg(target_os = "linux")]
        self.customize_drawer.update(&self.config);
        self.sync_sidebar_ui();
        self.refresh_settings_if_open();
    }

    pub fn apply_tab_layout(&self) {
        #[cfg(target_os = "linux")]
        {
            let wc = self.win_controls.clone();
            if self.config.tabs.tab_layout == TabLayout::Horizontal {
                if let Some(parent) = wc.parent().and_then(|p| p.downcast::<gtk::Container>().ok()) {
                    if parent != self.horizontal_tabbar.root.clone().upcast::<gtk::Container>() {
                        parent.remove(&wc);
                        self.horizontal_tabbar.root.pack_end(&wc, false, false, 0);
                        wc.show_all();
                    }
                }
                self.horizontal_tabbar.root.set_visible(true);
                self.sidebar.set_tools_only_mode(true);
                let target_w = if self.config.sidebar.horizontal_rail_open {
                    48
                } else {
                    0
                };
                self.sidebar.animate_to_width(
                    target_w,
                    &self.body_paned,
                    &self.paned_programmatic,
                );
            } else {
                if let Some(parent) = wc.parent().and_then(|p| p.downcast::<gtk::Container>().ok()) {
                    if parent != self.topbar.clone().upcast::<gtk::Container>() {
                        parent.remove(&wc);
                        self.topbar.pack_end(&wc, false, false, 0);
                        let ab = self.actions_box.clone();
                        if ab.parent().is_some() {
                            self.topbar.remove(&ab);
                            self.topbar.pack_end(&ab, false, false, 4);
                        }
                        wc.show_all();
                    }
                }
                self.horizontal_tabbar.root.set_visible(false);
                self.sidebar.set_tools_only_mode(false);
                self.sidebar.animate_to_mode(
                    self.layout.mode,
                    &self.body_paned,
                    &self.paned_programmatic,
                );
            }
        }
    }

    pub fn set_hibernate_after_minutes(&mut self, minutes: u64) {
        self.config.performance.hibernate_after_minutes = minutes;
        let _ = self.config.save();
    }

    pub fn set_hardware_acceleration(&mut self, enabled: bool) {
        self.config.performance.hardware_acceleration = enabled;
        let _ = self.config.save();
    }

    pub fn set_smooth_scrolling(&mut self, enabled: bool) {
        self.config.performance.smooth_scrolling = enabled;
        let _ = self.config.save();
    }

    pub fn update_keybinding(&mut self, action: String, binding: String) {
        match action.as_str() {
            "command_palette" => self.config.keybindings.command_palette = binding,
            "new_tab" => self.config.keybindings.new_tab = binding,
            "close_tab" => self.config.keybindings.close_tab = binding,
            "toggle_sidebar" => self.config.keybindings.toggle_sidebar = binding,
            _ => return,
        }
        let _ = self.config.save();
    }

    pub fn tick_idle_hibernation(&mut self) {
        let mins = self.config.performance.hibernate_after_minutes;
        let hibernated = self.tabs.hibernate_idle_older_than(
            mins,
            self.split_tab_id,
            self.config.performance.keep_audio_awake,
            self.config.performance.keep_pinned_awake,
        );
        if !hibernated.is_empty() {
            self.dump_memory_summary();
            self.sync_sidebar_ui();
        }
    }

    fn sync_mute_states(&self) {
        let mute_bg = self.config.tabs.mute_inactive_tabs;
        let active_id = self.tabs.active_tab_id;
        for tab in &self.tabs.tabs {
            if let Some(wv) = &tab.webview {
                let is_fg = Some(tab.id) == active_id || Some(tab.id) == self.split_tab_id;
                wv.set_audio_muted(mute_bg && !is_fg);
            }
        }
    }

    pub fn request_quit(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        if self.config.tabs.confirm_quit && self.tabs.tab_count() > 1 {
            let dlg = gtk::MessageDialog::new(
                Some(self.window.gtk_window()),
                gtk::DialogFlags::MODAL,
                gtk::MessageType::Question,
                gtk::ButtonsType::YesNo,
                &format!("Quit Shoclaw and close {} open tabs?", self.tabs.tab_count()),
            );
            let resp = dlg.run();
            dlg.close();
            if resp != gtk::ResponseType::Yes {
                return false;
            }
        }
        self.on_exit_cleanup();
        true
    }

    pub fn on_exit_cleanup(&mut self) {
        if self.config.privacy.history_mode == "never" {
            self.history.clear();
        } else {
            self.save_session();
        }
        if self.config.privacy.clear_cookies_on_close {
            crate::engine::clear_all_cookies();
        }
        if self.config.downloads.clear_on_exit {
            self.downloads.entries.retain(|d| {
                !matches!(d.status, crate::storage::DownloadStatus::Completed)
            });
            self.downloads.save();
        }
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
        if self.split_tab_id == Some(target_id) {
            self.swap_split_panes();
            return Ok(true);
        }

        self.sync_audio_states();

        if let Some(curr_active) = self.tabs.active_tab() {
            if Some(curr_active.id) != self.split_tab_id {
                #[cfg(target_os = "linux")]
                if let Some(wv) = &curr_active.webview {
                    if let Some(thumb) = wv.capture_thumbnail(220, 124) {
                        self.thumbnails.borrow_mut().insert(curr_active.id, thumb);
                    }
                    wv.set_visible(false);
                }
                #[cfg(not(target_os = "linux"))]
                if let Some(wv) = &curr_active.webview {
                    wv.set_visible(false);
                }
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
            webview.set_visible(true);

            if let Some(tab) = self.tabs.get_tab_mut(target_id) {
                tab.attach_webview(webview);
            }
        } else if !internal {
            if let Some(tab) = self.tabs.get_tab(target_id) {
                if let Some(wv) = &tab.webview {
                    wv.set_visible(true);
                }
            }
        }

        let (success, hibernated_ids) = self.tabs.switch_to_tab(target_id);
        self.sync_active_surface(target_url == "shoclaw://start");

        for hib_id in hibernated_ids {
            if Some(hib_id) != self.split_tab_id {
                if let Some(tab) = self.tabs.get_tab_mut(hib_id) {
                    tab.detach_webview();
                }
            }
        }

        if let Some(active) = self.tabs.active_tab() {
            self.window
                .set_title(&format!("{} - Shoclaw", active.title));
        }

        self.dump_memory_summary();
        self.sync_sidebar_ui();
        self.sync_mute_states();
        Ok(success)
    }

    pub fn close_tab(&mut self, target_id: u64) -> Result<Option<u64>, Box<dyn std::error::Error>> {
        if self.split_tab_id == Some(target_id) {
            self.close_split_view();
        }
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
        #[cfg(target_os = "linux")]
        self.thumbnails.borrow_mut().remove(&target_id);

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
                webview.set_visible(true);

                if let Some(tab) = self.tabs.get_tab_mut(next_id) {
                    tab.attach_webview(webview);
                }
            } else if !internal {
                if let Some(tab) = self.tabs.get_tab(next_id) {
                    if let Some(wv) = &tab.webview {
                        wv.set_visible(true);
                    }
                }
            }

            self.sync_active_surface(next_url == "shoclaw://start");

            if let Some(active) = self.tabs.active_tab() {
                self.window
                    .set_title(&format!("{} - Shoclaw", active.title));
            }
        }

        self.save_session();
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
        let next_opt = if self.config.tabs.ctrl_tab_mru {
            self.tabs.cycle_tab_mru(true).map(|(id, _)| id)
        } else {
            self.tabs.next_tab_id()
        };
        if let Some(next_id) = next_opt {
            self.switch_tab(next_id)?;
        }
        Ok(())
    }

    pub fn prev_tab(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let prev_opt = if self.config.tabs.ctrl_tab_mru {
            self.tabs.cycle_tab_mru(false).map(|(id, _)| id)
        } else {
            self.tabs.prev_tab_id()
        };
        if let Some(prev_id) = prev_opt {
            self.switch_tab(prev_id)?;
        }
        Ok(())
    }

    pub fn active_webview(&self) -> Option<&CefTabHandle> {
        self.tabs.active_tab().and_then(|t| t.webview.as_ref())
    }

    pub fn navigate_active(&mut self, input: &str) -> Result<(), Box<dyn std::error::Error>> {
        let target_url = resolve_url_with_engines(
            input,
            &self.search_engine,
            &self.config.search.engines,
            self.config.privacy.https_only,
        );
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
                tab.is_loading = true;
                if let Some(wv) = &tab.webview {
                    execute_navigation(wv, &NavigationAction::LoadUrl(target_url))?;
                }
            }
            self.sync_active_surface(false);
        } else {
            let webview = self.spawn_content_webview(active_id, &target_url)?;
            webview.set_visible(true);

            if let Some(tab) = self.tabs.get_tab_mut(active_id) {
                tab.url = target_url.clone();
                tab.title = target_url;
                tab.is_loading = true;
                tab.attach_webview(webview);
            }
            self.sync_active_surface(false);
        }

        self.save_session();
        self.sync_sidebar_ui();
        Ok(())
    }

    pub fn reload_active(&self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(wv) = self.active_webview() {
            execute_navigation(wv, &NavigationAction::Reload)?;
        }
        Ok(())
    }

    pub fn stop_or_reload_active(&self) -> Result<(), Box<dyn std::error::Error>> {
        let is_loading = self
            .tabs
            .active_tab()
            .map(|t| t.is_loading)
            .unwrap_or(false);
        if let Some(wv) = self.active_webview() {
            if is_loading {
                execute_navigation(wv, &NavigationAction::Stop)?;
            } else {
                execute_navigation(wv, &NavigationAction::Reload)?;
            }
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
        if self.config.tabs.tab_layout == TabLayout::Horizontal {
            self.config.sidebar.horizontal_rail_open = !self.config.sidebar.horizontal_rail_open;
            if !self.config.sidebar.horizontal_rail_open {
                #[cfg(target_os = "linux")]
                {
                    self.bookmarks_drawer.close();
                    self.sidebar.set_bookmarks_active(false);
                    self.history_drawer.close();
                    self.sidebar.set_history_active(false);
                    self.passwords_drawer.close();
                    self.sidebar.set_passwords_active(false);
                    self.customize_drawer.close();
                    self.sidebar.set_customize_active(false);
                }
            }
            let _ = self.config.save();
            self.apply_tab_layout();
            return Ok(());
        }
        self.layout.toggle_mode();
        self.update_sidebar_mode()
    }

    pub fn toggle_sidebar_hidden(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.config.tabs.tab_layout == TabLayout::Horizontal {
            return self.toggle_sidebar();
        }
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
                self.open_new_tab()?;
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
        self.config.tabs.tab_layout = TabLayout::Vertical;
        self.config.general.sidebar_mode = self.layout.mode;
        let _ = self.config.save();
        self.apply_tab_layout();
        self.save_session();
        self.sync_sidebar_ui();
        self.refresh_settings_if_open();
        Ok(())
    }

    pub fn hibernate_all_background_tabs(&mut self) {
        let active_id = self.tabs.active_tab_id;
        let keep_audio = self.config.performance.keep_audio_awake;
        let keep_pinned = self.config.performance.keep_pinned_awake;
        for tab in self.tabs.tabs.iter_mut() {
            if Some(tab.id) != active_id
                && Some(tab.id) != self.split_tab_id
                && !(tab.is_audio_playing && keep_audio)
                && !(tab.is_pinned && keep_pinned)
            {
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
                    is_muted: t.is_muted,
                    is_loading: t.is_loading && !is_internal_page(&t.url),
                })
                .collect();

            if self.horizontal_tabbar.root.is_visible() {
                self.horizontal_tabbar
                    .update_tabs(&items, self.tabs.active_tab_id);
            } else {
                self.sidebar
                    .update_tabs(&items, self.tabs.active_tab_id, self.layout.mode);
            }
        }
    }

    pub fn set_tab_audio_state(&mut self, tab_id: u64, playing: bool) {
        if let Ok(mut states) = self.audio_states.lock() {
            states.insert(tab_id, playing);
        }
        let mut changed = false;
        if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
            changed = tab.is_audio_playing != playing;
            tab.is_audio_playing = playing;
        }
        if changed {
            self.sync_sidebar_ui();
        }
    }

    pub fn update_tab_title(&mut self, tab_id: u64, title: String) {
        let mut tab_url = None;
        if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
            if tab.title == title {
                return;
            }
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
            if tab.url == url {
                return;
            }
            tab.url = url.clone();
            title = tab.title.clone();
        }
        if self.config.privacy.history_mode != "never" {
            self.history
                .record(title, url.clone(), current_time_hhmm(), current_date_label());
            #[cfg(target_os = "linux")]
            if self.history_drawer.revealer.reveals_child() {
                self.history_drawer.update(&self.history.entries);
            }
        }
        if self.tabs.active_tab_id == Some(tab_id) {
            #[cfg(target_os = "linux")]
            {
                *self.current_full_url.borrow_mut() = url.clone();
                if !self.url_entry.has_focus() {
                    self.url_entry.set_text(&format_display_url(&url));
                }
            }
            self.sync_site_controls();
        }
        self.sync_sidebar_ui();
    }

    pub fn update_tab_nav_state(
        &mut self,
        tab_id: u64,
        is_loading: bool,
        can_go_back: bool,
        can_go_forward: bool,
    ) {
        let mut loading_changed = false;
        if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
            loading_changed = tab.is_loading != is_loading;
            tab.is_loading = is_loading;
            tab.can_go_back = can_go_back;
            tab.can_go_forward = can_go_forward;
        }
        if self.tabs.active_tab_id == Some(tab_id) {
            #[cfg(target_os = "linux")]
            self.sync_nav_buttons();
        }
        if loading_changed {
            self.sync_sidebar_ui();
        }
    }

    pub fn update_tab_favicon(&self, tab_id: u64, icon_url: String) {
        #[cfg(target_os = "linux")]
        if let Some(tab) = self.tabs.get_tab(tab_id) {
            if let Some(host) = crate::ui::favicon::extract_host(&tab.url) {
                crate::ui::favicon::cache_favicon_from_url(&host, &icon_url, self.proxy.clone());
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (tab_id, icon_url);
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

#[cfg(target_os = "linux")]
fn fetch_web_search_suggestions(query: &str, use_ddg: bool) -> Vec<String> {
    let endpoint = if use_ddg {
        "https://duckduckgo.com/ac/"
    } else {
        "https://suggestqueries.google.com/complete/search"
    };
    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-s", "--max-time", "2", "-G", endpoint]);
    if use_ddg {
        cmd.args(["--data-urlencode", "type=list"]);
    } else {
        cmd.args(["--data-urlencode", "client=firefox"]);
    }
    cmd.args(["--data-urlencode", &format!("q={}", query)]);
    let Ok(out) = cmd.output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return Vec::new();
    };
    val.get(1)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.as_str().map(|s| s.to_string()))
                .take(6)
                .collect()
        })
        .unwrap_or_default()
}

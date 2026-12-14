use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Instant;

use iced::widget::{
    button, column, container, horizontal_rule, image, mouse_area, pick_list, row, scrollable,
    stack, text, text_input, toggler, Space,
};
use iced::{
    clipboard, window, Alignment, Background, Border, Color, ContentFit, Element, Event, Length,
    Subscription, Task, Theme,
};

use crate::browser::navigation;
use crate::config::{Config, ShortcutConfig, SidebarMode, TabLayout};
use crate::engine::{CefTabHandle, EngineEvent};
use crate::storage::{
    clear_cef_cache_dir, generate_strong_password, hash_primary_password, set_ask_where_to_save,
    set_custom_downloads_dir, verify_primary_password, BookmarkStore, DownloadStore, HistoryStore,
    PasswordStore, PermissionState, SessionState, SessionTab, SitePermissionKind, SitePrefsStore,
};
use crate::tab::{TabManager, TabState};
use crate::ui::favicon_cache::FaviconCache;
use crate::ui::icons;
use crate::ui::layout::UiLayout;
use crate::ui::loading::{CometProgressBar, LoadingSpinner, PopoverArrow};
use crate::ui::viewport::{CefViewport, ViewportInput};

const LOGO_BYTES: &[u8] = include_bytes!("../../assets/logo.png");
const WALLPAPER_1_BYTES: &[u8] = include_bytes!("../../assets/shoclaw_bg1.png");
const WALLPAPER_2_BYTES: &[u8] = include_bytes!("../../assets/shoclaw_bg2.png");

pub(super) const BG_CHROME: Color = Color::from_rgb(0.043, 0.051, 0.071); // #0b0d12
pub(super) const BG_SURFACE: Color = Color::from_rgb(0.075, 0.086, 0.122); // #13161f
pub(super) const BG_CARD: Color = Color::from_rgb(0.094, 0.110, 0.157); // #181c28
pub(super) const BG_MENU: Color = Color::from_rgb(0.078, 0.090, 0.130); // #141721
pub(super) const ACCENT: Color = Color::from_rgb(0.976, 0.451, 0.086); // #f97316
pub(super) const ACCENT_SOFT: Color = Color::from_rgb(0.212, 0.133, 0.086);
pub(super) const TEXT_PRIMARY: Color = Color::from_rgb(0.957, 0.961, 0.969); // #f4f5f7
pub(super) const TEXT_MUTED: Color = Color::from_rgb(0.631, 0.631, 0.667); // #a1a1aa
pub(super) const BORDER_SUBTLE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.045);

const SIDEBAR_COMPACT_W: f32 = 54.0;
const DRAWER_OPEN_W: f32 = 285.0;
const SIDEBAR_ANIM_SECS: f32 = 0.18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsCategory {
    HomeStartup,
    Search,
    PrivacySecurity,
    PasswordsAutofill,
    Appearance,
    Downloads,
    TabsBrowsing,
    Shortcuts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ActiveDrawer {
    None,
    Bookmarks,
    History,
    Passwords,
    Customize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChromeContextMenu {
    UrlBar,
    Topbar,
    DownloadBtn,
    SidebarEmpty,
    NewTabBtn,
}

#[derive(Debug, Clone)]
pub(super) struct PendingPasswordOffer {
    pub(super) origin: String,
    pub(super) username: String,
    pub(super) password: String,
}

#[derive(Debug, Clone)]
pub(super) struct PendingExternalProtocol {
    pub(super) scheme: String,
    pub(super) url: String,
    pub(super) origin: String,
}

#[derive(Debug, Clone)]
pub(super) struct PendingSitePermission {
    pub(super) prompt_id: u64,
    pub(super) host: String,
    pub(super) kind: SitePermissionKind,
    pub(super) media_mask: u32,
    pub(super) remember: bool,
}

#[derive(Debug, Clone)]
pub(super) struct WebContextMenuState {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) link_url: String,
    pub(super) source_url: String,
    pub(super) page_url: String,
    pub(super) selection: String,
    pub(super) has_image: bool,
    pub(super) can_back: bool,
    pub(super) can_fwd: bool,
}

#[derive(Debug, Clone)]
enum SuggestAction {
    Navigate(String),
    SwitchTab(u64),
}

#[derive(Debug, Clone)]
struct SuggestItem {
    label: String,
    sub: String,
    badge: Option<String>,
    is_local: bool,
    url_for_icon: Option<String>,
    action: SuggestAction,
}

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    GlobalEvent(Event),
    UrlInputChanged(String),
    UrlBarFocused,
    UrlSubmitted,
    StartpageQueryChanged(String),
    StartpageSubmitted,
    OpenShortcut(String),
    OpenShortcutMenu(usize),
    EditShortcut(usize),
    ToggleAddShortcut,
    ShortcutNameChanged(String),
    ShortcutUrlChanged(String),
    ConfirmAddShortcut,
    RemoveShortcut(usize),
    ToggleEnginePicker,
    SelectSearchEngine(String),
    ToggleSiteShieldPopover,
    ToggleSiteShieldForActive,
    ToggleSitePermsPopover,
    SetSitePermission(SitePermissionKind, PermissionState),
    ClearActiveSiteCookies,
    ToggleTranslatePopover,
    TranslateActivePage(String),
    TranslateLangSelected(String),
    ConfirmTranslatePage,
    RestoreOriginalPage,
    ToggleAppMenu,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    OpenPrivacySettings,
    OpenFindBar,
    CloseFindBar,
    FindQueryChanged(String),
    FindNext(bool),
    ToggleBookmarkPopover,
    BookmarkTitleChanged(String),
    BookmarkFolderSelected(String),
    BookmarkTagsChanged(String),
    ToggleBookmarkFolderTree,
    ToggleBookmarkAddFolder,
    NewFolderNameChanged(String),
    CreateBookmarkFolder,
    SaveBookmark,
    RemoveBookmark(String),
    ToggleBookmarksDrawer,
    ToggleHistoryDrawer,
    TogglePasswordsDrawer,
    ToggleCustomizeDrawer,
    ToggleBookmarkTreeFolder(String),
    CloseDrawer,
    BookmarksSearchChanged(String),
    HistorySearchChanged(String),
    ClearHistory,
    OpenInternalPage(String),
    ToggleDownloadsPopover,
    OpenDownloadsFolder,
    ClearCompletedDownloads,
    CancelDownload(u64),
    RetryDownload(String),
    OpenDownloadFile(String),
    RevealDownload(String),
    OpenDownloadMenu(u64),
    DeleteDownloadFile(u64),
    RemoveDownloadEntry(u64),
    PwSearchChanged(String),
    ToggleRevealPassword(u64),
    DeletePassword(u64),
    ToggleAddPassword,
    PwAddOriginChanged(String),
    PwAddUserChanged(String),
    PwAddPassChanged(String),
    GeneratePassword,
    ConfirmAddPassword,
    ImportPasswordsCsv,
    ExportPasswordsCsv,
    VaultUnlockInputChanged(String),
    UnlockVault,
    AcceptPasswordOffer,
    DismissPasswordOffer,
    ConfirmExternalProtocol,
    DismissExternalProtocol,
    ToggleExternalProtoAlwaysAllow(bool),
    TogglePermissionRemember(bool),
    ResolveSitePermission(bool),
    SaveMediaAs(String),
    SelectAllActivePage,
    OpenChromeMenu(ChromeContextMenu),
    UrlBarCut,
    UrlBarCopy,
    UrlBarPaste,
    UrlBarPasteAndGo,
    UrlBarClipboardPaste(Option<String>),
    UrlBarClipboardPasteAndGo(Option<String>),
    UrlBarDelete,
    UrlBarSelectAll,
    ToggleBookmarksToolbar,
    ReopenClosedTab,
    NewTabInContainer(String),
    OpenAddContainerModal,
    OpenEditContainerModal(String),
    CloseContainerModal,
    ContainerNameChanged(String),
    ContainerColorSelected(String),
    ContainerIconSelected(String),
    ConfirmSaveContainer,
    DeleteContainer(String),
    OpenManageContainers,
    SettingSelectContainerOnNewTab(bool),
    SettingExcludeExternalContainers(bool),
    CopyText(String),
    SelectSettingsCategory(SettingsCategory),
    SettingsSearchChanged(String),
    SettingMakeDefaultBrowser,
    SettingRestoreSession(bool),
    SettingShowBookmarksBar(bool),
    SettingHomepageChanged(String),
    SettingSaveHomepage,
    SettingResetHomepage,
    SettingNewTabUrlMode(String),
    SettingShowLogo(bool),
    SettingShowSearch(bool),
    SettingShowShortcuts(bool),
    SettingShortcutRows(usize),
    SettingShowRecentActivity(bool),
    SettingRecentVisited(bool),
    SettingRecentBookmarks(bool),
    SettingRecentDownload(bool),
    SettingWallpaper(String),
    SettingPickWallpaper,
    SettingRemoveCustomWallpaper(String),
    SettingSearchTmplChanged(String),
    SettingApplySearchTmpl,
    SettingToggleSearchEngineEnabled(usize),
    SettingRemoveSearchEngine(usize),
    SettingNewEngNameChanged(String),
    SettingNewEngKwChanged(String),
    SettingNewEngUrlChanged(String),
    SettingAddSearchEngine,
    SettingSuggestHistory(bool),
    SettingSuggestBookmarks(bool),
    SettingSuggestTabs(bool),
    SettingSuggestShortcuts(bool),
    SettingAdblock(bool),
    SettingDntGpc(bool),
    SettingHttpsOnly(bool),
    SettingTracking(String),
    SettingDoh(String),
    SettingDohCustomChanged(String),
    SettingApplyDohCustom,
    SettingClearCookies,
    SettingClearCache,
    SettingClearDomainChanged(String),
    SettingClearSiteDataDomain,
    SettingClearCookiesOnClose(bool),
    SettingToggleShieldExceptions,
    SettingReenableShieldHost(String),
    SettingHistoryMode(String),
    SettingAskSavePasswords(bool),
    SettingAutofillPasswords(bool),
    SettingTogglePwExceptions,
    SettingPwExceptionInputChanged(String),
    SettingAddPwException,
    SettingRemovePwException(String),
    SettingTogglePwLock,
    SettingGenerateStrongPw,
    SettingPrimaryPwChanged(String),
    SettingSavePrimaryPw,
    SettingClearPrimaryPw,
    SettingTheme(String),
    SettingWebsiteAppearance(String),
    SettingAccentColor(String),
    SettingDensity(String),
    SettingDefaultZoom(f64),
    SettingSidebarLayout(TabLayout, SidebarMode),
    SettingSidebarHoverExpand(bool),
    SettingSidebarHide(bool),
    SettingSidebarRight(bool),
    SettingSidebarToolBookmarks(bool),
    SettingSidebarToolHistory(bool),
    SettingSidebarToolPasswords(bool),
    SettingSidebarToolDownloads(bool),
    SettingMinFontSize(i32),
    SettingPickDownloadsDir,
    SettingAskWhereToSave(bool),
    SettingClearDownloadsOnExit(bool),
    SettingOpenPdfInternally(bool),
    SettingMaxActiveTabs(usize),
    SettingHibernateAfterMinutes(u64),
    SettingKeepAudioAwake(bool),
    SettingKeepPinnedAwake(bool),
    SettingHardwareAcceleration(bool),
    SettingSmoothScrolling(bool),
    SettingHibernateInactiveNow,
    SettingSwitchToNewTab(bool),
    SettingOpenNextToActive(bool),
    SettingCtrlTabMru(bool),
    SettingMiddleClickClose(bool),
    SettingConfirmCloseMultiple(bool),
    SettingConfirmQuit(bool),
    SettingMuteInactiveTabs(bool),
    SettingTabHoverPreview(bool),
    SettingKbPaletteChanged(String),
    SettingKbNewTabChanged(String),
    SettingKbCloseTabChanged(String),
    SettingKbSidebarChanged(String),
    SettingSaveKeybindings,
    ConfirmQuitNow,
    DismissConfirmQuit,
    ConfirmCloseOthersNow(u64),
    DismissConfirmCloseOthers,
    ToggleDevTools,
    InspectElementAt(i32, i32),
    ToggleDevToolsDock,
    DevToolsViewport(ViewportInput),
    StartSidebarResize,
    StartDevToolsResize,
    ToggleResponsiveMode,
    SetResponsiveSize(i32, i32),
    RotateResponsive,
    OpenBookmarkFolderMenu(String),
    OpenBookmarkFolderInTabs(String),
    ActivateSuggestion(usize),
    NewTab,
    SwitchTab(u64),
    CloseTab(u64),
    CloseOtherTabs(u64),
    ReloadTab(u64),
    DuplicateTab(u64),
    TogglePinTab(u64),
    ToggleMuteTab(u64),
    SleepTab(u64),
    MoveTabUp(u64),
    MoveTabDown(u64),
    OpenTabMenu(u64),
    HoverTab(Option<u64>),
    CloseOverlays,
    ToggleSidebar,
    ToggleTabLayout,
    ToggleSidebarSide,
    OpenInSplitView(u64),
    ToggleSplitView,
    SwapSplitPanes,
    CloseSplitView,
    GoBack,
    GoForward,
    StopOrReload,
    Viewport(ViewportInput),
    SplitViewport(ViewportInput),
    DragWindow,
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseWindow,
    WindowIdLoaded(Option<window::Id>),
}

pub(super) struct CachedIcons {
    pub(super) sidebar: image::Handle,
    pub(super) back_on: image::Handle,
    pub(super) back_off: image::Handle,
    pub(super) fwd_on: image::Handle,
    pub(super) fwd_off: image::Handle,
    pub(super) reload: image::Handle,
    pub(super) close: image::Handle,
    pub(super) close_tab: image::Handle,
    pub(super) plus: image::Handle,
    pub(super) minimize: image::Handle,
    pub(super) maximize: image::Handle,
    pub(super) volume: image::Handle,
    pub(super) volume_muted: image::Handle,
    pub(super) moon: image::Handle,
    pub(super) globe: image::Handle,
    pub(super) search: image::Handle,
    pub(super) star: image::Handle,
    pub(super) star_filled: image::Handle,
    pub(super) folder: image::Handle,
    pub(super) chevron_down: image::Handle,
    pub(super) chevron_up: image::Handle,
    pub(super) plus_muted: image::Handle,
    pub(super) menu: image::Handle,
    pub(super) history: image::Handle,
    pub(super) history_muted: image::Handle,
    pub(super) star_muted: image::Handle,
    pub(super) folder_muted: image::Handle,
    pub(super) bolt_muted: image::Handle,
    pub(super) settings_muted: image::Handle,
    pub(super) check: image::Handle,
    pub(super) shield: image::Handle,
    pub(super) shield_off: image::Handle,
    pub(super) sliders: image::Handle,
    pub(super) translate: image::Handle,
    pub(super) key: image::Handle,
    pub(super) download: image::Handle,
    pub(super) settings: image::Handle,
    pub(super) eng_google: image::Handle,
    pub(super) eng_ddg: image::Handle,
    pub(super) eng_bing: image::Handle,
    pub(super) eng_brave: image::Handle,
    pub(super) eng_perplexity: image::Handle,
    pub(super) eng_wikipedia: image::Handle,
    pub(super) file_image: image::Handle,
    pub(super) file_video: image::Handle,
    pub(super) file_audio: image::Handle,
    pub(super) file_archive: image::Handle,
    pub(super) file_doc: image::Handle,
    pub(super) file_generic: image::Handle,
}

fn dim_hex_color(hex: &str) -> String {
    let c = icons::parse_hex_color(hex);
    let r = ((c.r * 0.45) * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = ((c.g * 0.45) * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = ((c.b * 0.45) * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", r, g, b)
}

impl CachedIcons {
    fn new(accent_hex: &str) -> Self {
        let dim = dim_hex_color(accent_hex);
        Self {
            sidebar: icons::icon_handle_colored(icons::ICON_SIDEBAR, accent_hex, 16),
            back_on: icons::icon_handle_colored(icons::ICON_BACK, accent_hex, 16),
            back_off: icons::icon_handle_colored(icons::ICON_BACK, &dim, 16),
            fwd_on: icons::icon_handle_colored(icons::ICON_FORWARD, accent_hex, 16),
            fwd_off: icons::icon_handle_colored(icons::ICON_FORWARD, &dim, 16),
            reload: icons::icon_handle_colored(icons::ICON_RELOAD, accent_hex, 16),
            close: icons::icon_handle_colored(icons::ICON_CLOSE, accent_hex, 14),
            close_tab: icons::icon_handle_colored(icons::ICON_CLOSE, "#a1a1aa", 12),
            plus: icons::icon_handle_colored(icons::ICON_PLUS, accent_hex, 16),
            minimize: icons::icon_handle_colored(icons::ICON_MINIMIZE, accent_hex, 14),
            maximize: icons::icon_handle_colored(icons::ICON_MAXIMIZE, accent_hex, 12),
            volume: icons::icon_handle_colored(icons::ICON_VOLUME, accent_hex, 14),
            volume_muted: icons::icon_handle_colored(icons::ICON_VOLUME_MUTED, "#a1a1aa", 14),
            moon: icons::icon_handle_colored(icons::ICON_MOON, "#71717a", 12),
            globe: icons::icon_handle_colored(icons::ICON_GLOBE, "#a1a1aa", 16),
            search: icons::icon_handle_colored(icons::ICON_SEARCH, "#a1a1aa", 16),
            star: icons::icon_handle_colored(icons::ICON_STAR, accent_hex, 16),
            star_filled: icons::icon_handle_colored(icons::ICON_STAR_FILLED, accent_hex, 16),
            folder: icons::icon_handle_colored(icons::ICON_FOLDER, accent_hex, 14),
            chevron_down: icons::icon_handle_colored(icons::ICON_CHEVRON_DOWN, accent_hex, 10),
            chevron_up: icons::icon_handle_colored(icons::ICON_CHEVRON_UP, accent_hex, 10),
            plus_muted: icons::icon_handle_colored(icons::ICON_PLUS, "#a1a1aa", 20),
            menu: icons::icon_handle_colored(icons::ICON_MENU, accent_hex, 16),
            history: icons::icon_handle_colored(icons::ICON_HISTORY, accent_hex, 16),
            history_muted: icons::icon_handle_colored(icons::ICON_HISTORY, "#a1a1aa", 14),
            star_muted: icons::icon_handle_colored(icons::ICON_STAR, "#a1a1aa", 14),
            folder_muted: icons::icon_handle_colored(icons::ICON_FOLDER, "#a1a1aa", 14),
            bolt_muted: icons::icon_handle_colored(icons::ICON_BOLT, "#a1a1aa", 14),
            settings_muted: icons::icon_handle_colored(icons::ICON_SETTINGS, "#a1a1aa", 14),
            check: icons::icon_handle_colored(icons::ICON_CHECK, "#a1a1aa", 14),
            shield: icons::icon_handle_colored(icons::ICON_SHIELD, accent_hex, 16),
            shield_off: icons::icon_handle_colored(icons::ICON_SHIELD_OFF, "#71717a", 16),
            sliders: icons::icon_handle_colored(icons::ICON_SLIDERS, accent_hex, 16),
            translate: icons::icon_handle_colored(icons::ICON_TRANSLATE, accent_hex, 16),
            key: icons::icon_handle_colored(icons::ICON_KEY, accent_hex, 16),
            download: icons::icon_handle_colored(icons::ICON_DOWNLOAD, accent_hex, 16),
            settings: icons::icon_handle_colored(icons::ICON_SETTINGS, accent_hex, 16),
            eng_google: icons::icon_handle(icons::ENGINE_GOOGLE, 20),
            eng_ddg: icons::icon_handle(icons::ENGINE_DUCKDUCKGO, 20),
            eng_bing: icons::icon_handle(icons::ENGINE_BING, 20),
            eng_brave: icons::icon_handle(icons::ENGINE_BRAVE, 20),
            eng_perplexity: icons::icon_handle_colored(icons::ENGINE_PERPLEXITY, "#20B2AA", 20),
            eng_wikipedia: icons::icon_handle_colored(icons::ENGINE_WIKIPEDIA, "#e4e4e7", 20),
            file_image: icons::icon_handle(icons::ICON_FILE_IMAGE, 24),
            file_video: icons::icon_handle(icons::ICON_FILE_VIDEO, 24),
            file_audio: icons::icon_handle(icons::ICON_FILE_AUDIO, 24),
            file_archive: icons::icon_handle(icons::ICON_FILE_ARCHIVE, 24),
            file_doc: icons::icon_handle(icons::ICON_FILE_DOC, 24),
            file_generic: icons::icon_handle(icons::ICON_FILE_GENERIC, 24),
        }
    }
}

pub struct ShoclawApp {
    pub(super) config: Config,
    pub(super) tabs: TabManager,
    pub(super) layout: UiLayout,
    pub(super) history: HistoryStore,
    pub(super) downloads: DownloadStore,
    pub(super) bookmarks: BookmarkStore,
    pub(super) passwords: PasswordStore,
    pub(super) site_prefs: SitePrefsStore,
    pub(super) favicons: FaviconCache,
    engine_tx: mpsc::Sender<EngineEvent>,
    engine_rx: mpsc::Receiver<EngineEvent>,
    ipc_rx: mpsc::Receiver<String>,
    devtools_tx: mpsc::Sender<Option<String>>,
    devtools_rx: mpsc::Receiver<Option<String>>,
    suggest_tx: mpsc::Sender<(String, Vec<String>)>,
    suggest_rx: mpsc::Receiver<(String, Vec<String>)>,
    suggest_gen: Arc<AtomicU64>,
    suggest_web: Vec<String>,
    suggest_open: bool,
    suggest_selected: usize,
    pub(super) url_input: String,
    url_focused: bool,
    startpage_query: String,
    url_input_id: text_input::Id,
    url_selected_all: bool,
    viewport_size: (i32, i32),
    split_viewport_size: (i32, i32),
    viewport_focused: bool,
    split_focused: bool,
    split_tab_id: Option<u64>,
    tab_menu_id: Option<u64>,
    engine_picker_open: bool,
    site_shield_open: bool,
    site_perms_open: bool,
    translate_open: bool,
    bookmark_popover_open: bool,
    bookmark_title_input: String,
    bookmark_folder_input: String,
    bookmark_tags_input: String,
    bookmark_folder_tree_open: bool,
    bookmark_adding_folder: bool,
    new_folder_input: String,
    pub(super) active_drawer: ActiveDrawer,
    pub(super) drawer_display: ActiveDrawer,
    pub(super) drawer_width: f32,
    drawer_anim: Option<(Instant, f32, f32)>,
    pub(super) bookmarks_search: String,
    pub(super) expanded_bm_folders: HashSet<String>,
    pub(super) history_search: String,
    pub(super) pw_search: String,
    pub(super) pw_revealed_ids: HashSet<u64>,
    pub(super) pw_adding: bool,
    pub(super) pw_add_origin: String,
    pub(super) pw_add_user: String,
    pub(super) pw_add_pass: String,
    pub(super) vault_unlocked: bool,
    pub(super) vault_unlock_input: String,
    pub(super) downloads_popover_open: bool,
    pub(super) download_menu_id: Option<u64>,
    pub(super) web_ctx_menu: Option<WebContextMenuState>,
    pub(super) pending_password_offer: Option<PendingPasswordOffer>,
    pub(super) pending_external_protocol: Option<PendingExternalProtocol>,
    pub(super) external_proto_always_allow: bool,
    pub(super) allowed_external_protocols: HashSet<(String, String)>,
    pub(super) pending_site_permission: Option<PendingSitePermission>,
    pub(super) app_menu_open: bool,
    pub(super) zoom_level: f64,
    translate_target_lang: String,
    translate_original_url: Option<String>,
    shield_pulse_at: Option<Instant>,
    pub(super) find_bar_open: bool,
    pub(super) find_query: String,
    pub(super) find_input_id: text_input::Id,
    pending_focus_window: bool,
    pub(super) settings_category: SettingsCategory,
    pub(super) settings_search: String,
    pub(super) settings_homepage_input: String,
    pub(super) settings_search_tmpl_input: String,
    pub(super) settings_new_eng_name: String,
    pub(super) settings_new_eng_kw: String,
    pub(super) settings_new_eng_url: String,
    pub(super) settings_clear_domain_input: String,
    pub(super) settings_doh_custom_input: String,
    pub(super) settings_shield_exceptions_open: bool,
    pub(super) settings_pw_exceptions_open: bool,
    pub(super) settings_pw_exception_input: String,
    pub(super) settings_pw_lock_open: bool,
    pub(super) settings_generated_pw: String,
    pub(super) settings_primary_pw_input: String,
    pub(super) settings_kb_palette: String,
    pub(super) settings_kb_new_tab: String,
    pub(super) settings_kb_close_tab: String,
    pub(super) settings_kb_sidebar: String,
    pub(super) settings_disk_usage_text: String,
    pub(super) settings_is_default_browser: bool,
    pub(super) settings_status_toast: Option<String>,
    pub(super) wp_preview_bg1: image::Handle,
    pub(super) wp_preview_bg2: image::Handle,
    pub(super) wp_custom_previews: HashMap<String, image::Handle>,
    pub(super) pending_confirm_quit: bool,
    pub(super) pending_confirm_close_others: Option<u64>,
    devtools_open: bool,
    devtools_bottom: bool,
    devtools_webview: Option<CefTabHandle>,
    devtools_target_tab: Option<u64>,
    devtools_size: (i32, i32),
    devtools_focused: bool,
    responsive_mode: bool,
    responsive_size: (i32, i32),
    open_folder_menu: Option<String>,
    pub(super) shortcut_menu_idx: Option<usize>,
    pub(super) editing_shortcut_idx: Option<usize>,
    pub(super) adding_shortcut: bool,
    pub(super) shortcut_name_input: String,
    pub(super) shortcut_url_input: String,
    logo_tab_handle: image::Handle,
    logo_start_handle: image::Handle,
    wallpaper_handle: Option<image::Handle>,
    hovered_tab: Option<u64>,
    hovered_tab_since: Option<Instant>,
    hovered_tab_thumb: Option<(u64, image::Handle)>,
    pub(super) icons: CachedIcons,
    modifiers: iced::keyboard::Modifiers,
    window_id: Option<window::Id>,
    pub(super) sidebar_width: f32,
    sidebar_anim: Option<(Instant, f32, f32)>,
    resizing_sidebar: bool,
    resizing_devtools: bool,
    popover_anim: Option<Instant>,
    pub(super) popover_anchor_x: f32,
    dragging_tab: Option<(u64, f32, f32)>,
    drag_active: bool,
    drag_thumb: Option<image::Handle>,
    drag_split_target: bool,
    cursor_pos: (f32, f32),
    pub(super) window_width: f32,
    window_height: f32,
    pending_resize: Option<(Instant, i32, i32)>,
    pending_split_resize: Option<(Instant, i32, i32)>,
    favicon_poll_tick: u32,
    dl_anim_started_at: Option<Instant>,
    dl_completed_at: Option<Instant>,
    pub(super) chrome_ctx_menu: Option<(ChromeContextMenu, f32, f32)>,
    closed_tabs: Vec<String>,
    pub(super) dl_pop_anim: Option<(Instant, bool)>,
    pub(super) dl_pop_progress: f32,
    pub(super) container_modal_open: bool,
    pub(super) container_edit_id: Option<String>,
    pub(super) container_name_input: String,
    pub(super) container_color_input: String,
    pub(super) container_icon_input: String,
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

static LAST_CURSOR_X: AtomicU32 = AtomicU32::new(0);
static LAST_CURSOR_Y: AtomicU32 = AtomicU32::new(0);
static TRACK_CURSOR_LIVE: AtomicBool = AtomicBool::new(false);

fn last_cursor_pos() -> (f32, f32) {
    (
        f32::from_bits(LAST_CURSOR_X.load(Ordering::Relaxed)),
        f32::from_bits(LAST_CURSOR_Y.load(Ordering::Relaxed)),
    )
}

fn is_internal_page(url: &str) -> bool {
    url.starts_with("shoclaw://")
}

fn target_sidebar_width(mode: SidebarMode, expanded_w: f32) -> f32 {
    match mode {
        SidebarMode::Expanded => expanded_w.clamp(160.0, 380.0),
        SidebarMode::Compact => SIDEBAR_COMPACT_W,
        SidebarMode::Hidden | SidebarMode::Autohide => 0.0,
    }
}

fn make_tab_thumbnail(fb_arc: &std::sync::Arc<std::sync::Mutex<crate::engine::FrameBuffer>>) -> Option<image::Handle> {
    let fb = fb_arc.lock().ok()?;
    if fb.width == 0 || fb.height == 0 || fb.bgra.is_empty() {
        return None;
    }
    let tw: u32 = 240;
    let th: u32 = 140;
    let sw = fb.width as usize;
    let sh = fb.height as usize;
    let mut rgba = vec![255u8; (tw * th * 4) as usize];
    for y in 0..th as usize {
        let sy = (y * sh) / th as usize;
        for x in 0..tw as usize {
            let sx = (x * sw) / tw as usize;
            let src_off = (sy * sw + sx) * 4;
            let dst_off = (y * tw as usize + x) * 4;
            if src_off + 3 < fb.bgra.len() {
                rgba[dst_off] = fb.bgra[src_off + 2];
                rgba[dst_off + 1] = fb.bgra[src_off + 1];
                rgba[dst_off + 2] = fb.bgra[src_off];
                rgba[dst_off + 3] = 255;
            }
        }
    }
    Some(image::Handle::from_rgba(tw, th, rgba))
}

fn load_crisp_logo_handles() -> (image::Handle, image::Handle) {
    if let Ok(dyn_img) = ::image::load_from_memory(LOGO_BYTES) {
        let tab_img = dyn_img
            .resize_exact(26, 26, ::image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        let start_img = dyn_img
            .resize_exact(64, 64, ::image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        return (
            image::Handle::from_rgba(26, 26, tab_img.into_raw()),
            image::Handle::from_rgba(64, 64, start_img.into_raw()),
        );
    }
    let fallback = image::Handle::from_bytes(LOGO_BYTES.to_vec());
    (fallback.clone(), fallback)
}

fn normalize_inspect_url(u: &str) -> String {
    u.split('#').next().unwrap_or(u).trim_end_matches('/').to_string()
}

fn fetch_local_devtools_url(target_url: &str) -> Option<String> {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let port = crate::engine::cdp_port();
    let addr = format!("127.0.0.1:{}", port);
    let mut stream = TcpStream::connect_timeout(
        &addr.parse().ok()?,
        Duration::from_millis(600),
    )
    .ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let req = format!(
        "GET /json HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        addr
    );
    stream.write_all(req.as_bytes()).ok()?;
    let mut raw = String::new();
    let _ = stream.read_to_string(&mut raw);
    let body = raw.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or(&raw);
    let val: serde_json::Value = serde_json::from_str(body).ok()?;
    let arr = val.as_array()?;

    let norm_target = normalize_inspect_url(target_url);
    let target_host = crate::ui::favicon_cache::extract_host(target_url);
    let pages: Vec<&serde_json::Value> = arr
        .iter()
        .filter(|item| {
            if item.get("type").and_then(|v| v.as_str()) != Some("page") {
                return false;
            }
            let u = item.get("url").and_then(|v| v.as_str()).unwrap_or("");
            !u.starts_with("devtools://")
                && !u.contains("chrome-devtools-frontend")
                && !u.contains(&addr)
        })
        .collect();

    let pick = pages
        .iter()
        .copied()
        .find(|item| {
            item.get("url")
                .and_then(|v| v.as_str())
                .map(|u| !norm_target.is_empty() && normalize_inspect_url(u) == norm_target)
                .unwrap_or(false)
        })
        .or_else(|| {
            let th = target_host.as_deref()?;
            pages.iter().copied().find(|item| {
                item.get("url")
                    .and_then(|v| v.as_str())
                    .and_then(crate::ui::favicon_cache::extract_host)
                    .as_deref()
                    == Some(th)
            })
        })
        .or_else(|| pages.first().copied())?;

    if let Some(ws) = pick.get("webSocketDebuggerUrl").and_then(|v| v.as_str()) {
        let ws_clean = ws
            .strip_prefix("ws://")
            .or_else(|| ws.strip_prefix("wss://"))
            .unwrap_or(ws);
        return Some(format!(
            "devtools://devtools/bundled/inspector.html?ws={}",
            ws_clean
        ));
    }
    let frontend = pick.get("devtoolsFrontendUrl").and_then(|v| v.as_str())?;
    if frontend.starts_with("http://") || frontend.starts_with("https://") {
        Some(frontend.to_string())
    } else {
        Some(format!("http://{}{}", addr, frontend))
    }
}

fn load_wallpaper_handle(cfg: &Config) -> Option<image::Handle> {
    match cfg.startpage.wallpaper.as_str() {
        "none" | "dark" | "obsidian" | "pure_black" => None,
        "bg1" | "wallpaper1" => Some(image::Handle::from_bytes(WALLPAPER_1_BYTES.to_vec())),
        "bg2" | "wallpaper2" | "default" | "" => {
            Some(image::Handle::from_bytes(WALLPAPER_2_BYTES.to_vec()))
        }
        custom => {
            let p = std::path::PathBuf::from(custom);
            if p.exists() {
                Some(image::Handle::from_path(p))
            } else {
                Some(image::Handle::from_bytes(WALLPAPER_2_BYTES.to_vec()))
            }
        }
    }
}

fn make_wallpaper_preview(bytes: &[u8]) -> image::Handle {
    if let Ok(dyn_img) = ::image::load_from_memory(bytes) {
        let thumb = dyn_img
            .resize_to_fill(160, 96, ::image::imageops::FilterType::Triangle)
            .to_rgba8();
        return image::Handle::from_rgba(160, 96, thumb.into_raw());
    }
    image::Handle::from_bytes(bytes.to_vec())
}

fn make_custom_wallpaper_preview_for(path_str: &str) -> Option<image::Handle> {
    let bytes = std::fs::read(path_str).ok()?;
    Some(make_wallpaper_preview(&bytes))
}

fn load_custom_wallpaper_previews(cfg: &mut Config) -> HashMap<String, image::Handle> {
    let cur = cfg.startpage.wallpaper.as_str();
    let is_custom = !matches!(
        cur,
        "" | "none" | "dark" | "obsidian" | "pure_black" | "bg1" | "wallpaper1" | "bg2"
            | "wallpaper2" | "default"
    );
    if is_custom && !cfg.startpage.custom_wallpapers.iter().any(|p| p == cur) {
        cfg.startpage.custom_wallpapers.push(cur.to_string());
    }
    let mut map = HashMap::new();
    for p in &cfg.startpage.custom_wallpapers {
        if let Some(h) = make_custom_wallpaper_preview_for(p) {
            map.insert(p.clone(), h);
        }
    }
    map
}

fn check_is_default_browser() -> bool {
    std::process::Command::new("xdg-settings")
        .args(["get", "default-web-browser"])
        .output()
        .ok()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .to_lowercase()
                .contains("shoclaw")
        })
        .unwrap_or(false)
}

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
                .take(5)
                .collect()
        })
        .unwrap_or_default()
}

impl ShoclawApp {
    pub fn boot(initial_cli_url: Option<String>) -> (Self, Task<Message>) {
        let mut config = Config::load();
        crate::filter::set_global_shield_enabled(config.privacy.adblock_enabled);
        crate::filter::set_tracking_level(&config.privacy.tracking_protection);
        crate::filter::set_send_dnt_gpc(config.privacy.send_dnt_gpc);
        crate::storage::set_custom_downloads_dir(&config.downloads.directory);
        crate::storage::set_ask_where_to_save(config.downloads.ask_where_to_save);
        crate::engine::set_min_font_size(config.appearance.min_font_size);

        let wp_custom_previews = load_custom_wallpaper_previews(&mut config);
        let init_icons = CachedIcons::new(&config.appearance.accent_color);

        let (engine_tx, engine_rx) = mpsc::channel();
        let (suggest_tx, suggest_rx) = mpsc::channel();
        let (devtools_tx, devtools_rx) = mpsc::channel();
        let mut tabs = TabManager::new(config.performance.max_active_tabs);
        let layout = UiLayout::new(config.general.sidebar_mode);
        let init_sb_w = if config.tabs.tab_layout == TabLayout::Horizontal {
            if layout.mode == SidebarMode::Hidden {
                0.0
            } else {
                SIDEBAR_COMPACT_W
            }
        } else {
            target_sidebar_width(layout.mode, config.sidebar.expanded_width)
        };
        let wallpaper_handle = load_wallpaper_handle(&config);
        let devtools_bottom_init = config.general.devtools_bottom;

        let had_cli_url = initial_cli_url
            .as_ref()
            .map(|u| !u.trim().is_empty())
            .unwrap_or(false);
        let mut restored_active_id: Option<u64> = None;

        if !had_cli_url && config.general.restore_session {
            if let Some(sess) = SessionState::load() {
                for (i, st) in sess.tabs.iter().enumerate() {
                    let (id, _) = tabs.create_tab(&st.url);
                    if let Some(t) = tabs.get_tab_mut(id) {
                        t.title = if st.title.is_empty() {
                            if st.url == "shoclaw://start" {
                                "New Tab".to_string()
                            } else {
                                st.url.clone()
                            }
                        } else {
                            st.title.clone()
                        };
                        t.is_pinned = st.is_pinned;
                    }
                    if i == sess.active_index {
                        restored_active_id = Some(id);
                    }
                }
                if let Some(act_id) = restored_active_id {
                    let _ = tabs.switch_to_tab(act_id);
                }
            }
        }

        let start_url = if tabs.tab_count() == 0 {
            let u = initial_cli_url
                .filter(|u| !u.trim().is_empty())
                .unwrap_or_else(|| config.general.homepage.clone());
            let (first_id, _) = tabs.create_tab(&u);
            if let Some(t) = tabs.get_tab_mut(first_id) {
                t.title = if u == "shoclaw://start" {
                    "New Tab".to_string()
                } else {
                    u.clone()
                };
            }
            restored_active_id = Some(first_id);
            u
        } else {
            tabs.active_tab()
                .map(|t| t.url.clone())
                .unwrap_or_else(|| "shoclaw://start".to_string())
        };

        let mut expanded_bm_folders = HashSet::new();
        expanded_bm_folders.insert("Bookmarks Toolbar".to_string());

        let mut favicons = FaviconCache::default();
        for sc in &config.shortcuts {
            let _ = favicons.get_or_fetch(&sc.url);
        }
        for eng in &config.search.engines {
            let _ = favicons.get_or_fetch(&eng.url_template);
        }
        let ipc_rx = crate::ipc::start_ipc_server();

        let (logo_tab_handle, logo_start_handle) = load_crisp_logo_handles();
        let wp_preview_bg1 = make_wallpaper_preview(WALLPAPER_1_BYTES);
        let wp_preview_bg2 = make_wallpaper_preview(WALLPAPER_2_BYTES);
        let settings_homepage_input = config.general.homepage.clone();
        let settings_search_tmpl_input = config.general.search_engine.clone();
        let settings_doh_custom_input = config.privacy.doh_custom_url.clone();
        let settings_kb_palette = config.keybindings.command_palette.clone();
        let settings_kb_new_tab = config.keybindings.new_tab.clone();
        let settings_kb_close_tab = config.keybindings.close_tab.clone();
        let settings_kb_sidebar = config.keybindings.toggle_sidebar.clone();
        let settings_disk_usage_text = crate::storage::format_bytes(crate::storage::profile_disk_usage_bytes());
        let settings_is_default_browser = check_is_default_browser();
        let init_zoom = config.appearance.default_zoom;
        let mut app = Self {
            config,
            tabs,
            layout,
            history: HistoryStore::load(),
            downloads: DownloadStore::load(),
            bookmarks: BookmarkStore::load(),
            passwords: PasswordStore::load(),
            site_prefs: SitePrefsStore::load(),
            favicons,
            engine_tx,
            engine_rx,
            ipc_rx,
            devtools_tx,
            devtools_rx,
            suggest_tx,
            suggest_rx,
            suggest_gen: Arc::new(AtomicU64::new(0)),
            suggest_web: Vec::new(),
            suggest_open: false,
            suggest_selected: 0,
            url_input: format_display_url(&start_url),
            url_focused: false,
            startpage_query: String::new(),
            url_input_id: text_input::Id::new("shoclaw-url-input"),
            url_selected_all: false,
            viewport_size: (1024, 720),
            split_viewport_size: (512, 720),
            viewport_focused: !is_internal_page(&start_url),
            split_focused: false,
            split_tab_id: None,
            tab_menu_id: None,
            engine_picker_open: false,
            site_shield_open: false,
            site_perms_open: false,
            translate_open: false,
            bookmark_popover_open: false,
            bookmark_title_input: String::new(),
            bookmark_folder_input: "Bookmarks Toolbar".to_string(),
            bookmark_tags_input: String::new(),
            bookmark_folder_tree_open: true,
            bookmark_adding_folder: false,
            new_folder_input: String::new(),
            active_drawer: ActiveDrawer::None,
            drawer_display: ActiveDrawer::None,
            drawer_width: 0.0,
            drawer_anim: None,
            bookmarks_search: String::new(),
            expanded_bm_folders,
            history_search: String::new(),
            pw_search: String::new(),
            pw_revealed_ids: HashSet::new(),
            pw_adding: false,
            pw_add_origin: String::new(),
            pw_add_user: String::new(),
            pw_add_pass: String::new(),
            vault_unlocked: false,
            vault_unlock_input: String::new(),
            downloads_popover_open: false,
            download_menu_id: None,
            web_ctx_menu: None,
            pending_password_offer: None,
            pending_external_protocol: None,
            external_proto_always_allow: false,
            allowed_external_protocols: HashSet::new(),
            pending_site_permission: None,
            app_menu_open: false,
            zoom_level: init_zoom,
            translate_target_lang: "Indonesian".to_string(),
            translate_original_url: None,
            shield_pulse_at: None,
            find_bar_open: false,
            find_query: String::new(),
            find_input_id: text_input::Id::new("shoclaw-find-input"),
            pending_focus_window: false,
            settings_category: SettingsCategory::HomeStartup,
            settings_search: String::new(),
            settings_homepage_input,
            settings_search_tmpl_input,
            settings_new_eng_name: String::new(),
            settings_new_eng_kw: String::new(),
            settings_new_eng_url: String::new(),
            settings_clear_domain_input: String::new(),
            settings_doh_custom_input,
            settings_shield_exceptions_open: false,
            settings_pw_exceptions_open: false,
            settings_pw_exception_input: String::new(),
            settings_pw_lock_open: false,
            settings_generated_pw: String::new(),
            settings_primary_pw_input: String::new(),
            settings_kb_palette,
            settings_kb_new_tab,
            settings_kb_close_tab,
            settings_kb_sidebar,
            settings_disk_usage_text,
            settings_is_default_browser,
            settings_status_toast: None,
            wp_preview_bg1,
            wp_preview_bg2,
            wp_custom_previews,
            pending_confirm_quit: false,
            pending_confirm_close_others: None,
            devtools_open: false,
            devtools_bottom: devtools_bottom_init,
            devtools_webview: None,
            devtools_target_tab: None,
            devtools_size: (440, 720),
            devtools_focused: false,
            responsive_mode: false,
            responsive_size: (393, 852),
            open_folder_menu: None,
            shortcut_menu_idx: None,
            editing_shortcut_idx: None,
            adding_shortcut: false,
            shortcut_name_input: String::new(),
            shortcut_url_input: String::new(),
            logo_tab_handle,
            logo_start_handle,
            wallpaper_handle,
            hovered_tab: None,
            hovered_tab_since: None,
            hovered_tab_thumb: None,
            icons: init_icons,
            modifiers: iced::keyboard::Modifiers::empty(),
            window_id: None,
            sidebar_width: init_sb_w,
            sidebar_anim: None,
            resizing_sidebar: false,
            resizing_devtools: false,
            popover_anim: None,
            popover_anchor_x: 0.0,
            dragging_tab: None,
            drag_active: false,
            drag_thumb: None,
            drag_split_target: false,
            cursor_pos: (0.0, 0.0),
            window_width: 1280.0,
            window_height: 820.0,
            pending_resize: None,
            pending_split_resize: None,
            favicon_poll_tick: 0,
            dl_anim_started_at: None,
            dl_completed_at: None,
            chrome_ctx_menu: None,
            closed_tabs: Vec::new(),
            dl_pop_anim: None,
            dl_pop_progress: 0.0,
            container_modal_open: false,
            container_edit_id: None,
            container_name_input: String::new(),
            container_color_input: "#3b82f6".to_string(),
            container_icon_input: "fingerprint".to_string(),
        };

        if !is_internal_page(&start_url) {
            if let Some(act_id) = restored_active_id {
                app.ensure_tab_webview(act_id, app.viewport_size);
            }
        }

        let task = window::get_oldest().map(Message::WindowIdLoaded);
        (app, task)
    }

    pub fn title(&self) -> String {
        if let Some(tab) = self.tabs.active_tab() {
            if !tab.title.is_empty() && tab.title != "New Tab" {
                return format!("{} — Shoclaw", tab.title);
            }
        }
        "Shoclaw Browser".to_string()
    }

    pub fn theme(&self) -> Theme {
        if self.config.appearance.theme == "light" {
            Theme::Light
        } else {
            Theme::Dark
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        TRACK_CURSOR_LIVE.store(
            self.dragging_tab.is_some() || self.resizing_sidebar || self.resizing_devtools,
            Ordering::Relaxed,
        );
        Subscription::batch([
            window::frames().map(|_| Message::Tick),
            iced::event::listen_with(|ev, status, _| match &ev {
                Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    LAST_CURSOR_X.store(position.x.to_bits(), Ordering::Relaxed);
                    LAST_CURSOR_Y.store(position.y.to_bits(), Ordering::Relaxed);
                    if TRACK_CURSOR_LIVE.load(Ordering::Relaxed) {
                        Some(Message::GlobalEvent(ev))
                    } else {
                        None
                    }
                }
                Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left))
                | Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))
                | Event::Window(window::Event::Resized(_))
                | Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    ..
                }) => Some(Message::GlobalEvent(ev)),
                Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab),
                    modifiers,
                    ..
                }) if modifiers.control() => Some(Message::GlobalEvent(ev)),
                _ if status == iced::event::Status::Ignored => Some(Message::GlobalEvent(ev)),
                _ => None,
            }),
        ])
    }

    pub(super) fn popover_top_y(&self) -> f32 {
        if self.config.tabs.tab_layout == TabLayout::Horizontal {
            72.0
        } else {
            38.0
        }
    }

    pub(super) fn popover_horizontal_placement(
        &self,
        card_w: f32,
        fallback_x: f32,
    ) -> (f32, f32) {
        let anchor_x = if self.popover_anchor_x > 8.0 {
            self.popover_anchor_x
        } else {
            fallback_x
        };
        let max_left = (self.window_width - card_w - 8.0).max(8.0);
        let card_left = (anchor_x - card_w * 0.5).clamp(8.0, max_left);
        let arrow_left = (anchor_x - card_left - 8.0).clamp(16.0, (card_w - 32.0).max(16.0));
        (card_left, arrow_left)
    }

    fn popover_slide_offset(&self) -> f32 {
        match self.popover_anim {
            Some(at) => {
                let t = (at.elapsed().as_secs_f32() / 0.14).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t).powi(3);
                (1.0 - ease) * 8.0
            }
            None => 0.0,
        }
    }

    fn vertical_tab_metrics(&self) -> (f32, f32, f32, f32) {
        let mut top_chrome = 40.0;
        if self.view_bookmarks_toolbar().is_some() {
            top_chrome += 30.0;
        }
        top_chrome += 8.0; // sidebar top padding

        let is_compact = self.sidebar_width < 110.0;
        let row_h = if is_compact { 40.0 } else { 34.0 };
        let row_stride = row_h + 4.0;
        let pinned_cnt = self.tabs.tabs.iter().filter(|t| t.is_pinned).count();
        let pin_start_y = top_chrome;
        let reg_start_y = if pinned_cnt == 0 {
            top_chrome
        } else if is_compact {
            top_chrome + (pinned_cnt as f32) * 38.0 + 18.0
        } else {
            top_chrome + 38.0 + 18.0
        };
        (reg_start_y, row_h, row_stride, pin_start_y)
    }

    fn horiz_regular_tab_width(&self) -> f32 {
        let pinned_cnt = self.tabs.tabs.iter().filter(|t| t.is_pinned).count();
        let reg_cnt = self.tabs.tabs.len().saturating_sub(pinned_cnt).max(1);
        let avail = (self.window_width - 172.0 - (pinned_cnt as f32) * 38.0).max(120.0);
        (avail / reg_cnt as f32).clamp(112.0, 188.0)
    }

    fn horiz_tab_metrics(&self) -> (f32, f32, f32, f32) {
        let pinned_cnt = self.tabs.tabs.iter().filter(|t| t.is_pinned).count();
        let pin_start_x = 10.0;
        let pin_stride = 38.0;
        let reg_start_x = pin_start_x + (pinned_cnt as f32) * pin_stride;
        let reg_stride = self.horiz_regular_tab_width() + 4.0;
        (pin_start_x, pin_stride, reg_start_x, reg_stride)
    }

    fn horiz_tab_center_x(&self, tid: u64) -> f32 {
        let (pin_x, pin_stride, reg_x, reg_stride) = self.horiz_tab_metrics();
        let reg_w = self.horiz_regular_tab_width();
        for (i, t) in self.tabs.tabs.iter().filter(|t| t.is_pinned).enumerate() {
            if t.id == tid {
                return pin_x + (i as f32) * pin_stride + 17.0;
            }
        }
        for (i, t) in self.tabs.tabs.iter().filter(|t| !t.is_pinned).enumerate() {
            if t.id == tid {
                return reg_x + (i as f32) * reg_stride + reg_w * 0.5;
            }
        }
        reg_x + reg_w * 0.5
    }

    fn tab_row_top(&self, tid: u64) -> f32 {
        let (reg_start_y, _, row_stride, pin_start_y) = self.vertical_tab_metrics();
        let is_compact = self.sidebar_width < 110.0;
        for (i, t) in self.tabs.tabs.iter().filter(|t| t.is_pinned).enumerate() {
            if t.id == tid {
                return if is_compact {
                    pin_start_y + (i as f32) * 38.0
                } else {
                    pin_start_y
                };
            }
        }
        for (i, t) in self.tabs.tabs.iter().filter(|t| !t.is_pinned).enumerate() {
            if t.id == tid {
                return reg_start_y + (i as f32) * row_stride;
            }
        }
        reg_start_y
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

    fn build_suggestions(&self) -> Vec<SuggestItem> {
        let raw = self.url_input.trim();
        let q = raw.to_lowercase();
        if !self.suggest_open
            || q.is_empty()
            || q.starts_with("http://")
            || q.starts_with("https://")
            || q.starts_with("shoclaw://")
            || q.starts_with("view-source:")
        {
            return Vec::new();
        }

        let mut out = Vec::new();
        out.push(SuggestItem {
            label: raw.to_string(),
            sub: format!("Search with {}", self.active_search_engine_name()),
            badge: None,
            is_local: false,
            url_for_icon: None,
            action: SuggestAction::Navigate(raw.to_string()),
        });

        for sug in self.suggest_web.iter().take(5) {
            if sug.trim().eq_ignore_ascii_case(raw) {
                continue;
            }
            out.push(SuggestItem {
                label: sug.clone(),
                sub: String::new(),
                badge: None,
                is_local: false,
                url_for_icon: None,
                action: SuggestAction::Navigate(sug.clone()),
            });
        }

        let mut seen = std::collections::HashSet::new();
        let mut local_count = 0usize;

        if self.config.search.suggest_open_tabs {
            for tab in &self.tabs.tabs {
                if local_count >= 5 {
                    break;
                }
                if (tab.title.to_lowercase().contains(&q) || tab.url.to_lowercase().contains(&q))
                    && seen.insert(tab.url.clone())
                {
                    out.push(SuggestItem {
                        label: tab.title.clone(),
                        sub: tab.url.clone(),
                        badge: Some("Switch to Tab".to_string()),
                        is_local: true,
                        url_for_icon: Some(tab.url.clone()),
                        action: SuggestAction::SwitchTab(tab.id),
                    });
                    local_count += 1;
                }
            }
        }

        if self.config.search.suggest_bookmarks {
            for bm in &self.bookmarks.entries {
                if local_count >= 5 {
                    break;
                }
                if !bm.is_separator()
                    && (bm.title.to_lowercase().contains(&q) || bm.url.to_lowercase().contains(&q))
                    && seen.insert(bm.url.clone())
                {
                    out.push(SuggestItem {
                        label: bm.title.clone(),
                        sub: bm.url.clone(),
                        badge: Some("Bookmark".to_string()),
                        is_local: true,
                        url_for_icon: Some(bm.url.clone()),
                        action: SuggestAction::Navigate(bm.url.clone()),
                    });
                    local_count += 1;
                }
            }
        }

        if self.config.search.suggest_shortcuts {
            for sc in &self.config.shortcuts {
                if local_count >= 5 {
                    break;
                }
                if (sc.name.to_lowercase().contains(&q) || sc.url.to_lowercase().contains(&q))
                    && seen.insert(sc.url.clone())
                {
                    out.push(SuggestItem {
                        label: sc.name.clone(),
                        sub: sc.url.clone(),
                        badge: Some("Shortcut".to_string()),
                        is_local: true,
                        url_for_icon: Some(sc.url.clone()),
                        action: SuggestAction::Navigate(sc.url.clone()),
                    });
                    local_count += 1;
                }
            }
        }

        if self.config.search.suggest_history {
            for h in &self.history.entries {
                if local_count >= 5 {
                    break;
                }
                let cdp_host = format!("127.0.0.1:{}", crate::engine::cdp_port());
                if h.url.contains("chrome-devtools-frontend") || h.url.contains(&cdp_host) {
                    continue;
                }
                if (h.title.to_lowercase().contains(&q) || h.url.to_lowercase().contains(&q))
                    && seen.insert(h.url.clone())
                {
                    out.push(SuggestItem {
                        label: h.title.clone(),
                        sub: h.url.clone(),
                        badge: None,
                        is_local: true,
                        url_for_icon: Some(h.url.clone()),
                        action: SuggestAction::Navigate(h.url.clone()),
                    });
                    local_count += 1;
                }
            }
        }

        out
    }

    fn trigger_web_suggest_fetch(&self, raw_query: &str) {
        let q = raw_query.trim().to_string();
        let low = q.to_lowercase();
        let gen = self.suggest_gen.fetch_add(1, Ordering::SeqCst) + 1;
        if q.is_empty()
            || low.starts_with("http://")
            || low.starts_with("https://")
            || low.starts_with("shoclaw://")
            || low.starts_with('@')
        {
            return;
        }
        let gen_arc = self.suggest_gen.clone();
        let tx = self.suggest_tx.clone();
        let use_ddg = self
            .config
            .general
            .search_engine
            .to_lowercase()
            .contains("duckduckgo");
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(110));
            if gen_arc.load(Ordering::SeqCst) != gen {
                return;
            }
            let items = fetch_web_search_suggestions(&q, use_ddg);
            if gen_arc.load(Ordering::SeqCst) == gen {
                let _ = tx.send((q, items));
            }
        });
    }

    fn cef_modifiers(&self) -> u32 {
        let mut m = 0u32;
        if self.modifiers.shift() {
            m |= 1 << 1;
        }
        if self.modifiers.control() {
            m |= 1 << 2;
        }
        if self.modifiers.alt() {
            m |= 1 << 3;
        }
        if self.modifiers.logo() {
            m |= 1 << 7;
        }
        m
    }

    fn save_session(&self) {
        if self.config.privacy.history_mode == "never" {
            return;
        }
        let active_idx = self
            .tabs
            .active_tab_id
            .and_then(|aid| self.tabs.tabs.iter().position(|t| t.id == aid))
            .unwrap_or(0);
        let state = SessionState {
            tabs: self
                .tabs
                .tabs
                .iter()
                .map(|t| SessionTab {
                    url: t.url.clone(),
                    title: t.title.clone(),
                    is_pinned: t.is_pinned,
                })
                .collect(),
            active_index: active_idx,
        };
        state.save();
    }

    fn ensure_tab_webview(&mut self, tab_id: u64, size: (i32, i32)) {
        let (url, needs_create) = match self.tabs.get_tab(tab_id) {
            Some(t) => (t.url.clone(), t.webview.is_none() && !is_internal_page(&t.url)),
            None => return,
        };
        if needs_create {
            if let Ok(wv) =
                CefTabHandle::create(tab_id, &url, size.0, size.1, self.engine_tx.clone())
            {
                if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                    tab.attach_webview(wv);
                }
                let _ = self.tabs.enforce_hibernation_limit();
            }
        }
    }

    fn ensure_active_webview(&mut self) {
        if let Some(id) = self.tabs.active_tab_id {
            let sz = self.viewport_size;
            self.ensure_tab_webview(id, sz);
        }
    }

    fn navigate_active(&mut self, raw_input: &str) {
        self.suggest_open = false;
        self.suggest_web.clear();
        self.engine_picker_open = false;
        self.bookmark_popover_open = false;
        self.open_folder_menu = None;
        let resolved = navigation::resolve_url_with_engines(
            raw_input,
            &self.config.general.search_engine,
            &self.config.search.engines,
            self.config.privacy.https_only,
        );
        let Some(active_id) = self.tabs.active_tab_id else {
            return;
        };

        if let Some(tab) = self.tabs.get_tab_mut(active_id) {
            tab.url = resolved.clone();
            if is_internal_page(&resolved) {
                tab.title = "New Tab".to_string();
                tab.is_loading = false;
                tab.webview = None;
            } else {
                tab.title = resolved.clone();
                if let Some(ref wv) = tab.webview {
                    wv.load_url(&resolved);
                }
            }
        }
        self.url_input = format_display_url(&resolved);
        self.viewport_focused = !is_internal_page(&resolved);
        self.split_focused = false;
        self.favicons.get_or_fetch(&resolved);
        self.ensure_active_webview();
        self.save_session();
    }

    fn open_tab_with_url(&mut self, url: &str) {
        let prev_active = self.tabs.active_tab_id;
        let (id, _) = self.tabs.create_tab(url);
        if self.config.tabs.open_next_to_active {
            if let Some(prev) = prev_active {
                self.tabs.reorder_tab(id, prev, true);
            }
        }
        if let Some(t) = self.tabs.get_tab_mut(id) {
            t.title = if url == "shoclaw://start" {
                "New Tab".to_string()
            } else {
                url.to_string()
            };
        }
        let _ = self.tabs.switch_to_tab(id);
        self.url_input = format_display_url(url);
        self.suggest_open = false;
        self.viewport_focused = !is_internal_page(url);
        self.split_focused = false;
        self.favicons.get_or_fetch(url);
        self.ensure_active_webview();
        self.save_session();
    }

    fn devtools_pane_dims(&self) -> (f32, f32) {
        let dt_w = self
            .config
            .general
            .devtools_width
            .clamp(260.0, (self.window_width - 280.0).max(300.0));
        let dt_h = self
            .config
            .general
            .devtools_height
            .clamp(180.0, (self.window_height - 180.0).max(200.0));
        (dt_w, dt_h)
    }

    fn open_devtools_for_active_tab(&mut self, _inspect_at: Option<(i32, i32)>) {
        let Some(active_id) = self.tabs.active_tab_id else {
            return;
        };
        let (pane_w, pane_h) = self.devtools_pane_dims();
        let (dt_w, dt_h) = if self.devtools_bottom {
            (
                (self.window_width - self.sidebar_width).max(320.0) as i32,
                (pane_h - 28.0).max(150.0) as i32,
            )
        } else {
            (
                pane_w as i32,
                (self.window_height - 76.0).max(240.0) as i32,
            )
        };

        if self.devtools_webview.is_some() && self.devtools_target_tab == Some(active_id) {
            self.devtools_open = true;
            if let Some(ref wv) = self.devtools_webview {
                wv.resize(dt_w, dt_h);
            }
            self.devtools_size = (dt_w, dt_h);
            self.sync_viewport_after_layout_change();
            return;
        }

        self.devtools_open = true;
        self.devtools_size = (dt_w, dt_h);

        let target_url = self
            .tabs
            .active_tab()
            .and_then(|t| {
                t.webview
                    .as_ref()
                    .map(|wv| wv.current_url().unwrap_or_else(|| t.url.clone()))
            });

        if let Some(url) = target_url {
            self.devtools_target_tab = Some(active_id);
            let tx = self.devtools_tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(fetch_local_devtools_url(&url));
            });
        } else {
            self.devtools_target_tab = None;
        }
        self.sync_viewport_after_layout_change();
    }

    fn start_sidebar_anim(&mut self) {
        let to = if self.config.tabs.tab_layout == TabLayout::Horizontal {
            if self.layout.mode == SidebarMode::Hidden {
                0.0
            } else {
                SIDEBAR_COMPACT_W
            }
        } else {
            target_sidebar_width(self.layout.mode, self.config.sidebar.expanded_width)
        };
        self.sidebar_anim = Some((Instant::now(), self.sidebar_width, to));
    }

    fn set_drawer(&mut self, next: ActiveDrawer) {
        let target_drawer = if self.active_drawer == next {
            ActiveDrawer::None
        } else {
            next
        };
        self.active_drawer = target_drawer;
        if target_drawer != ActiveDrawer::None {
            self.drawer_display = target_drawer;
        }
        let to = if target_drawer == ActiveDrawer::None {
            0.0
        } else {
            DRAWER_OPEN_W
        };
        self.drawer_anim = Some((Instant::now(), self.drawer_width, to));
    }

    fn sync_viewport_after_layout_change(&mut self) {
        let is_vert = self.config.tabs.tab_layout == TabLayout::Vertical;
        let sb_w = if self.layout.mode != SidebarMode::Hidden {
            self.sidebar_width
                + if is_vert && self.sidebar_width >= 1.0 {
                    4.0
                } else {
                    0.0
                }
        } else {
            0.0
        };
        let dr_w = if self.active_drawer != ActiveDrawer::None || self.drawer_width > 1.0 {
            self.drawer_width
        } else {
            0.0
        };
        let (pane_w, pane_h) = self.devtools_pane_dims();
        let dt_w = if self.devtools_open && !self.devtools_bottom {
            pane_w + 4.0
        } else {
            0.0
        };
        let dt_h = if self.devtools_open && self.devtools_bottom {
            pane_h + 4.0
        } else {
            0.0
        };
        let mut top_h = 40.0_f32;
        if !is_vert {
            top_h += 32.0;
        }
        let active_url = self
            .tabs
            .active_tab()
            .map(|t| t.url.as_str())
            .unwrap_or("shoclaw://start");
        let show_bm = self.config.general.show_bookmarks_bar
            && is_internal_page(active_url)
            && !(self.bookmarks.child_folders("Bookmarks Toolbar").is_empty()
                && self
                    .bookmarks
                    .entries
                    .iter()
                    .filter(|b| b.folder == "Bookmarks Toolbar" && !b.is_separator())
                    .count()
                    == 0);
        if show_bm {
            top_h += 30.0;
        }
        if self.responsive_mode {
            let (rw, rh) = self.responsive_size;
            self.viewport_size = (rw, rh);
            if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                wv.resize(rw, rh);
            }
            return;
        }
        let total_w = (self.window_width - sb_w - dr_w - dt_w).round().max(200.0) as i32;
        let total_h = (self.window_height - top_h - dt_h).round().max(160.0) as i32;
        if let Some(sid) = self.split_tab_id {
            let half_w = ((total_w - 2) / 2).max(160);
            self.viewport_size = (half_w, total_h);
            self.split_viewport_size = (half_w, total_h);
            if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                wv.resize(half_w, total_h);
            }
            if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                wv.resize(half_w, total_h);
            }
        } else {
            self.viewport_size = (total_w, total_h);
            if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                wv.resize(total_w, total_h);
            }
        }
    }

    fn tick_sidebar_anim(&mut self) {
        if let Some((start, from, to)) = self.sidebar_anim {
            let t = (start.elapsed().as_secs_f32() / SIDEBAR_ANIM_SECS).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(4);
            self.sidebar_width = from + (to - from) * ease;
            if t >= 1.0 {
                self.sidebar_width = to;
                self.sidebar_anim = None;
                self.pending_resize = None;
                self.pending_split_resize = None;
                self.sync_viewport_after_layout_change();
            }
        }
        if let Some((start, from, to)) = self.drawer_anim {
            let t = (start.elapsed().as_secs_f32() / SIDEBAR_ANIM_SECS).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(4);
            self.drawer_width = from + (to - from) * ease;
            if t >= 1.0 {
                self.drawer_width = to;
                self.drawer_anim = None;
                if self.active_drawer == ActiveDrawer::None {
                    self.drawer_display = ActiveDrawer::None;
                }
                self.pending_resize = None;
                self.pending_split_resize = None;
                self.sync_viewport_after_layout_change();
            }
        }
        if let Some((start, opening)) = self.dl_pop_anim {
            let t = (start.elapsed().as_secs_f32() / 0.14).clamp(0.0, 1.0);
            if opening {
                self.dl_pop_progress = 1.0 - (1.0 - t).powi(3);
                if t >= 1.0 {
                    self.dl_pop_progress = 1.0;
                    self.dl_pop_anim = None;
                }
            } else {
                self.dl_pop_progress = (1.0 - t.powi(2)).max(0.0);
                if t >= 1.0 {
                    self.dl_pop_progress = 0.0;
                    self.dl_pop_anim = None;
                    self.downloads_popover_open = false;
                }
            }
        }
    }

    fn drain_engine_events(&mut self) {
        while let Ok(ext_url) = self.ipc_rx.try_recv() {
            self.open_tab_with_url(&ext_url);
            self.pending_focus_window = true;
        }
        while let Ok(maybe_dt) = self.devtools_rx.try_recv() {
            if self.devtools_open {
                if let Some(dt_url) = maybe_dt {
                    if let Some(ref wv) = self.devtools_webview {
                        wv.load_url(&dt_url);
                        wv.resize(self.devtools_size.0, self.devtools_size.1);
                    } else if let Ok(wv) = CefTabHandle::create(
                        u64::MAX - 1,
                        &dt_url,
                        self.devtools_size.0,
                        self.devtools_size.1,
                        self.engine_tx.clone(),
                    ) {
                        self.devtools_webview = Some(wv);
                    }
                }
            }
        }
        while let Ok((q, items)) = self.suggest_rx.try_recv() {
            if q == self.url_input.trim() && self.suggest_open {
                self.suggest_web = items;
            }
        }
        while let Ok(ev) = self.engine_rx.try_recv() {
            match ev {
                EngineEvent::TitleChanged { tab_id, title } => {
                    if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                        if tab.title != title {
                            tab.title = title.clone();
                            let u = tab.url.clone();
                            self.history.update_title_for_url(&u, &title);
                        }
                    }
                }
                EngineEvent::UrlChanged { tab_id, url } => {
                    let mut title = url.clone();
                    if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                        if tab.url != url {
                            tab.url = url.clone();
                            title = tab.title.clone();
                        }
                    }
                    self.favicons.get_or_fetch(&url);
                    if self.config.privacy.history_mode != "never" {
                        let hhmm = chrono::Local::now().format("%H:%M").to_string();
                        let date = chrono::Local::now()
                            .format("Today - %A, %B %e, %Y")
                            .to_string();
                        self.history.record(title, url.clone(), hhmm, date);
                    }
                    if self.tabs.active_tab_id == Some(tab_id) && !self.suggest_open {
                        self.url_input = format_display_url(&url);
                    }
                }
                EngineEvent::NavStateChanged {
                    tab_id,
                    is_loading,
                    can_go_back,
                    can_go_forward,
                } => {
                    if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                        tab.is_loading = is_loading;
                        tab.can_go_back = can_go_back;
                        tab.can_go_forward = can_go_forward;
                    }
                }
                EngineEvent::FaviconChanged { tab_id, icon_url } => {
                    if let Some(u) = self.tabs.get_tab(tab_id).map(|t| t.url.clone()) {
                        self.favicons.cache_from_url(&u, &icon_url);
                    }
                }
                EngineEvent::AudioState { tab_id, playing } => {
                    if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                        tab.is_audio_playing = playing;
                    }
                }
                EngineEvent::OpenUrlInNewTab(url) => {
                    if self.config.tabs.switch_to_new_tab {
                        self.open_tab_with_url(&url);
                    } else {
                        let prev_active = self.tabs.active_tab_id;
                        let (id, _) = self.tabs.create_tab(&url);
                        if self.config.tabs.open_next_to_active {
                            if let Some(prev) = prev_active {
                                self.tabs.reorder_tab(id, prev, true);
                            }
                        }
                        self.favicons.get_or_fetch(&url);
                        let sz = self.viewport_size;
                        self.ensure_tab_webview(id, sz);
                        self.save_session();
                    }
                }
                EngineEvent::DownloadUpdated(entry) => {
                    let prev_status = self
                        .downloads
                        .entries
                        .iter()
                        .find(|d| d.id == entry.id)
                        .map(|d| d.status.clone());
                    if prev_status.is_none() && entry.status == crate::storage::DownloadStatus::InProgress {
                        self.dl_anim_started_at = Some(Instant::now());
                    }
                    if prev_status != Some(crate::storage::DownloadStatus::Completed)
                        && entry.status == crate::storage::DownloadStatus::Completed
                    {
                        self.dl_completed_at = Some(Instant::now());
                    }
                    self.downloads.upsert(entry);
                }
                EngineEvent::ConfirmExternalProtocol {
                    scheme,
                    url,
                    origin,
                } => {
                    if self
                        .allowed_external_protocols
                        .contains(&(origin.clone(), scheme.clone()))
                    {
                        crate::ipc::open_path_in_os(&url);
                    } else {
                        self.external_proto_always_allow = false;
                        self.pending_external_protocol = Some(PendingExternalProtocol {
                            scheme,
                            url,
                            origin,
                        });
                    }
                }
                EngineEvent::RequestSitePermission {
                    prompt_id,
                    host,
                    kind,
                    media_mask,
                } => {
                    self.pending_site_permission = Some(PendingSitePermission {
                        prompt_id,
                        host,
                        kind,
                        media_mask,
                        remember: true,
                    });
                }
                EngineEvent::AdBlocked { tab_id, .. } => {
                    if self.tabs.active_tab_id == Some(tab_id) {
                        self.shield_pulse_at = Some(Instant::now());
                    }
                }
                EngineEvent::OfferSavePassword {
                    origin,
                    username,
                    password,
                } => {
                    let host = crate::ui::favicon_cache::extract_host(&origin)
                        .unwrap_or_else(|| origin.clone());
                    let is_never = self.config.privacy.never_save_origins.iter().any(|o| {
                        let o_l = o.to_lowercase();
                        o_l == host.to_lowercase() || o_l == origin.to_lowercase()
                    });
                    if self.config.privacy.ask_save_passwords && !is_never {
                        self.pending_password_offer = Some(PendingPasswordOffer {
                            origin,
                            username,
                            password,
                        });
                    }
                }
                EngineEvent::ContextMenu {
                    x,
                    y,
                    link_url,
                    source_url,
                    page_url,
                    selection,
                    has_image,
                    can_back,
                    can_fwd,
                    ..
                } => {
                    self.web_ctx_menu = Some(WebContextMenuState {
                        x,
                        y,
                        link_url,
                        source_url,
                        page_url,
                        selection,
                        has_image,
                        can_back,
                        can_fwd,
                    });
                }
            }
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowIdLoaded(id) => {
                self.window_id = id;
                Task::none()
            }
            Message::Tick => {
                crate::engine::pump_cef_burst();
                self.drain_engine_events();
                self.tick_sidebar_anim();

                self.favicon_poll_tick = self.favicon_poll_tick.wrapping_add(1);
                if self.favicon_poll_tick % 90 == 0 {
                    let urls: Vec<String> = self.tabs.tabs.iter().map(|t| t.url.clone()).collect();
                    for u in urls {
                        self.favicons.reload_if_cached(&u);
                    }
                    let extra: Vec<String> = self
                        .config
                        .shortcuts
                        .iter()
                        .map(|s| s.url.clone())
                        .chain(
                            self.config
                                .search
                                .engines
                                .iter()
                                .map(|e| e.url_template.clone()),
                        )
                        .filter(|u| !self.favicons.has_handle(u))
                        .collect();
                    for u in extra {
                        self.favicons.reload_if_cached(&u);
                    }
                }
                if self.favicon_poll_tick % 300 == 0 && self.config.performance.hibernate_after_minutes > 0 {
                    let _ = self.tabs.hibernate_idle_older_than(
                        self.config.performance.hibernate_after_minutes,
                        self.split_tab_id,
                        self.config.performance.keep_audio_awake,
                        self.config.performance.keep_pinned_awake,
                    );
                }

                if self.pending_focus_window {
                    if let Some(wid) = self.window_id {
                        self.pending_focus_window = false;
                        return window::gain_focus(wid);
                    }
                }

                let animating_chrome =
                    self.sidebar_anim.is_some() || self.drawer_anim.is_some();
                if !animating_chrome {
                    if let Some((at, w, h)) = self.pending_resize {
                        if at.elapsed().as_millis() >= 24 {
                            self.pending_resize = None;
                            if let Some(wv) =
                                self.tabs.active_tab().and_then(|t| t.webview.as_ref())
                            {
                                wv.resize(w, h);
                            }
                        }
                    }
                    if let Some((at, w, h)) = self.pending_split_resize {
                        if at.elapsed().as_millis() >= 24 {
                            self.pending_split_resize = None;
                            if let Some(sid) = self.split_tab_id {
                                if let Some(wv) =
                                    self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref())
                                {
                                    wv.resize(w, h);
                                }
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::GlobalEvent(ev) => {
                if let Event::Window(window::Event::Resized(sz)) = ev {
                    self.window_width = sz.width;
                    self.window_height = sz.height;
                    if self.sidebar_anim.is_none() && self.drawer_anim.is_none() {
                        self.sync_viewport_after_layout_change();
                    }
                    return Task::none();
                } else if let Event::Mouse(iced::mouse::Event::CursorMoved { position }) = ev {
                    self.cursor_pos = (position.x, position.y);
                    if self.resizing_devtools {
                        if self.devtools_bottom {
                            let h = (self.window_height - position.y)
                                .clamp(180.0, (self.window_height - 180.0).max(200.0));
                            self.config.general.devtools_height = h;
                            let vw = (self.window_width - self.sidebar_width).max(240.0) as i32;
                            let vh = (h - 28.0).max(150.0) as i32;
                            self.devtools_size = (vw, vh);
                            if let Some(ref wv) = self.devtools_webview {
                                wv.resize(vw, vh);
                            }
                        } else {
                            let w = (self.window_width - position.x)
                                .clamp(260.0, (self.window_width - 280.0).max(300.0));
                            self.config.general.devtools_width = w;
                            let vw = w as i32;
                            let vh = (self.window_height - 76.0).max(180.0) as i32;
                            self.devtools_size = (vw, vh);
                            if let Some(ref wv) = self.devtools_webview {
                                wv.resize(vw, vh);
                            }
                        }
                        self.sync_viewport_after_layout_change();
                        return Task::none();
                    }
                    if self.resizing_sidebar {
                        let raw_w = if self.config.sidebar.position_right {
                            self.window_width - position.x
                        } else {
                            position.x
                        };
                        if raw_w < 105.0 {
                            self.layout.mode = SidebarMode::Compact;
                            self.sidebar_width = SIDEBAR_COMPACT_W;
                        } else {
                            self.layout.mode = SidebarMode::Expanded;
                            let clamped = raw_w.clamp(160.0, 380.0);
                            self.sidebar_width = clamped;
                            self.config.sidebar.expanded_width = clamped;
                        }
                        self.sync_viewport_after_layout_change();
                        return Task::none();
                    }
                    if let Some((drag_tid, sx, sy)) = self.dragging_tab {
                        if !self.drag_active {
                            let dist = ((position.x - sx).powi(2) + (position.y - sy).powi(2)).sqrt();
                            if dist > 5.0 {
                                self.drag_active = true;
                                self.hovered_tab = None;
                                self.hovered_tab_since = None;
                                self.hovered_tab_thumb = None;
                                self.drag_thumb = self
                                    .tabs
                                    .get_tab(drag_tid)
                                    .and_then(|t| t.webview.as_ref())
                                    .and_then(|wv| make_tab_thumbnail(&wv.frame_buffer()));
                            }
                        }
                        if self.drag_active {
                            let is_horizontal = self.config.tabs.tab_layout == TabLayout::Horizontal;
                            let drag_is_pinned = self
                                .tabs
                                .get_tab(drag_tid)
                                .map(|t| t.is_pinned)
                                .unwrap_or(false);
                            let sb_w = self.sidebar_width;

                            let vp_left = if sb_w >= 1.0 && !self.config.sidebar.position_right {
                                sb_w
                            } else {
                                0.0
                            };
                            let vp_w = (self.window_width - sb_w).max(200.0);
                            let top_min = if is_horizontal { 72.0 } else { 40.0 };
                            let in_right_split =
                                position.y > top_min && position.x >= vp_left + vp_w * 0.50;
                            self.drag_split_target =
                                in_right_split && Some(drag_tid) != self.tabs.active_tab_id;

                            if !self.drag_split_target {
                                if is_horizontal {
                                    let (pin_x, pin_stride, reg_x, reg_stride) =
                                        self.horiz_tab_metrics();
                                    let group_len = self
                                        .tabs
                                        .tabs
                                        .iter()
                                        .filter(|t| t.is_pinned == drag_is_pinned)
                                        .count();
                                    if group_len >= 2 {
                                        let (start_x, stride) = if drag_is_pinned {
                                            (pin_x, pin_stride)
                                        } else {
                                            (reg_x, reg_stride)
                                        };
                                        let raw = ((position.x - start_x) / stride).floor() as isize;
                                        let target_idx = raw
                                            .clamp(0, group_len.saturating_sub(1) as isize)
                                            as usize;
                                        if self.tabs.move_tab_to_group_index(
                                            drag_tid,
                                            drag_is_pinned,
                                            target_idx,
                                        ) {
                                            self.save_session();
                                        }
                                    }
                                } else if sb_w >= 1.0 {
                                    let (reg_y, _, row_stride, pin_y) = self.vertical_tab_metrics();
                                    let is_compact = sb_w < 110.0;
                                    let group_len = self
                                        .tabs
                                        .tabs
                                        .iter()
                                        .filter(|t| t.is_pinned == drag_is_pinned)
                                        .count();
                                    if group_len >= 2 {
                                        let target_idx = if !drag_is_pinned {
                                            let raw =
                                                ((position.y - reg_y) / row_stride).floor() as isize;
                                            raw.clamp(0, group_len.saturating_sub(1) as isize)
                                                as usize
                                        } else if is_compact {
                                            let raw =
                                                ((position.y - pin_y) / 38.0).floor() as isize;
                                            raw.clamp(0, group_len.saturating_sub(1) as isize)
                                                as usize
                                        } else {
                                            let pin_start_x = if self.config.sidebar.position_right
                                            {
                                                self.window_width - sb_w + 8.0
                                            } else {
                                                8.0
                                            };
                                            let pin_slot_w = ((sb_w - 16.0
                                                - 6.0 * (group_len.saturating_sub(1) as f32))
                                                / (group_len as f32))
                                                .max(24.0)
                                                + 6.0;
                                            let raw = ((position.x - pin_start_x) / pin_slot_w)
                                                .floor()
                                                as isize;
                                            raw.clamp(0, group_len.saturating_sub(1) as isize)
                                                as usize
                                        };
                                        if self.tabs.move_tab_to_group_index(
                                            drag_tid,
                                            drag_is_pinned,
                                            target_idx,
                                        ) {
                                            self.save_session();
                                        }
                                    }
                                }
                            }
                        }
                    }
                    return Task::none();
                } else if let Event::Mouse(iced::mouse::Event::ButtonReleased(
                    iced::mouse::Button::Left,
                )) = ev
                {
                    if self.resizing_devtools {
                        self.resizing_devtools = false;
                        let _ = self.config.save();
                        self.sync_viewport_after_layout_change();
                        return Task::none();
                    }
                    if self.resizing_sidebar {
                        self.resizing_sidebar = false;
                        self.config.general.sidebar_mode = self.layout.mode;
                        let _ = self.config.save();
                        self.sync_viewport_after_layout_change();
                        return Task::none();
                    }
                    if self.drag_active && self.drag_split_target {
                        if let Some((drag_tid, _, _)) = self.dragging_tab {
                            if Some(drag_tid) != self.tabs.active_tab_id {
                                self.split_tab_id = Some(drag_tid);
                                self.sync_viewport_after_layout_change();
                                let sz = self.split_viewport_size;
                                self.ensure_tab_webview(drag_tid, sz);
                            }
                        }
                    }
                    self.dragging_tab = None;
                    self.drag_active = false;
                    self.drag_thumb = None;
                    self.drag_split_target = false;
                    return Task::none();
                } else if let Event::Mouse(iced::mouse::Event::ButtonPressed(
                    iced::mouse::Button::Left,
                )) = ev
                {
                    self.cursor_pos = last_cursor_pos();
                    let (cx, cy) = self.cursor_pos;
                    let is_horizontal = self.config.tabs.tab_layout == TabLayout::Horizontal;
                    let top_min = if is_horizontal { 34.0 } else { 0.0 };
                    let sb_w = self.sidebar_width;
                    let in_tab_strip = if is_horizontal {
                        cy <= 38.0
                    } else if sb_w >= 1.0 && cy > 40.0 {
                        if self.config.sidebar.position_right {
                            cx >= self.window_width - sb_w
                        } else {
                            cx <= sb_w
                        }
                    } else {
                        false
                    };
                    if in_tab_strip
                        && self.tab_menu_id.is_none()
                        && self.chrome_ctx_menu.is_none()
                        && self.web_ctx_menu.is_none()
                        && self.active_drawer == ActiveDrawer::None
                    {
                        if let Some(tid) = self.hovered_tab {
                            self.dragging_tab = Some((tid, cx, cy));
                            self.drag_active = false;
                            self.drag_split_target = false;
                            self.drag_thumb = None;
                        }
                    }
                    let in_url_y = cy >= top_min && cy <= top_min + 42.0;
                    let is_start = self
                        .tabs
                        .active_tab()
                        .map(|t| is_internal_page(&t.url))
                        .unwrap_or(true);
                    let left_fixed = 156.0_f32;
                    let right_fixed = if is_horizontal { 84.0_f32 } else { 184.0_f32 };
                    let mid = (self.window_width - left_fixed - right_fixed).max(200.0);
                    let pill_left = left_fixed + mid * 0.20;
                    let pill_right = pill_left + mid * 0.60;
                    let left_ctrl_w = if is_start { 68.0 } else { 72.0 };
                    let right_ctrl_w = if is_start { 8.0 } else { 72.0 };
                    let on_engine_btn = is_start
                        && in_url_y
                        && cx >= pill_left
                        && cx < pill_left + left_ctrl_w;
                    let in_url_x = cx >= pill_left + left_ctrl_w
                        && cx <= (pill_right - right_ctrl_w).max(pill_left + left_ctrl_w + 24.0);
                    if in_url_y && in_url_x {
                        let was_focused = self.url_focused;
                        self.url_focused = true;
                        self.viewport_focused = false;
                        self.split_focused = false;
                        self.chrome_ctx_menu = None;
                        if !was_focused {
                            self.url_selected_all = true;
                            return Task::batch([
                                text_input::focus(self.url_input_id.clone()),
                                text_input::select_all(self.url_input_id.clone()),
                            ]);
                        }
                        self.url_selected_all = false;
                    } else if !on_engine_btn && (cy > top_min + 44.0 || !in_url_x) {
                        self.url_focused = false;
                        self.url_selected_all = false;
                    }
                    return Task::none();
                } else if let Event::Keyboard(iced::keyboard::Event::ModifiersChanged(m)) = ev {
                    self.modifiers = m;
                } else if let Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key,
                    physical_key,
                    modifiers,
                    ..
                }) = ev
                {
                    // URL suggestion keyboard arrow navigation
                    if self.suggest_open {
                        let items = self.build_suggestions();
                        if !items.is_empty() {
                            match key {
                                iced::keyboard::Key::Named(
                                    iced::keyboard::key::Named::ArrowDown,
                                ) => {
                                    self.suggest_selected =
                                        (self.suggest_selected + 1) % items.len();
                                    return Task::none();
                                }
                                iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowUp) => {
                                    self.suggest_selected =
                                        (self.suggest_selected + items.len() - 1) % items.len();
                                    return Task::none();
                                }
                                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => {
                                    self.suggest_open = false;
                                    return Task::none();
                                }
                                _ => {}
                            }
                        }
                    }

                    if matches!(
                        key,
                        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape)
                    ) {
                        if self.find_bar_open {
                            return self.update(Message::CloseFindBar);
                        }
                        if self.container_modal_open {
                            self.container_modal_open = false;
                            return Task::none();
                        }
                        if self.url_focused {
                            if self.url_selected_all {
                                self.url_selected_all = false;
                                return text_input::move_cursor_to_end(self.url_input_id.clone());
                            } else {
                                self.url_focused = false;
                                self.url_selected_all = false;
                                self.suggest_open = false;
                                let active_url = self
                                    .tabs
                                    .active_tab()
                                    .map(|t| t.url.clone())
                                    .unwrap_or_default();
                                self.url_input = format_display_url(&active_url);
                                return text_input::focus(text_input::Id::new("__shoclaw_unfocus__"));
                            }
                        }
                        self.tab_menu_id = None;
                        self.engine_picker_open = false;
                        self.bookmark_popover_open = false;
                        if self.downloads_popover_open {
                            self.dl_pop_anim = Some((Instant::now(), false));
                        }
                        self.download_menu_id = None;
                        self.web_ctx_menu = None;
                        self.chrome_ctx_menu = None;
                        self.shortcut_menu_idx = None;
                        self.open_folder_menu = None;
                        self.app_menu_open = false;
                        self.adding_shortcut = false;
                        self.editing_shortcut_idx = None;
                        self.pending_external_protocol = None;
                        self.pending_confirm_quit = false;
                        self.pending_confirm_close_others = None;
                        return Task::none();
                    }

                    if modifiers.control()
                        && matches!(
                            key,
                            iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab)
                        )
                    {
                        let forward = !modifiers.shift();
                        let switched = if self.config.tabs.ctrl_tab_mru {
                            self.tabs.cycle_tab_mru(forward).map(|(id, _)| id)
                        } else {
                            let target = if forward {
                                self.tabs.next_tab_id()
                            } else {
                                self.tabs.prev_tab_id()
                            };
                            if let Some(tid) = target {
                                let _ = self.tabs.switch_to_tab(tid);
                            }
                            target
                        };
                        if let Some(tid) = switched {
                            return self.update(Message::SwitchTab(tid));
                        }
                        return Task::none();
                    }

                    if modifiers.control() && modifiers.shift() {
                        use iced::keyboard::key::{Code, Physical};
                        match physical_key {
                            Physical::Code(Code::KeyB) => return self.update(Message::ToggleTabLayout),
                            Physical::Code(Code::KeyS) => return self.update(Message::ToggleSplitView),
                            Physical::Code(Code::KeyO) => {
                                return self.update(Message::ToggleBookmarksDrawer)
                            }
                            Physical::Code(Code::KeyH) => {
                                return self.update(Message::OpenInternalPage(
                                    "shoclaw://history".to_string(),
                                ))
                            }
                            Physical::Code(Code::KeyI) => return self.update(Message::ToggleDevTools),
                            Physical::Code(Code::KeyM) => {
                                return self.update(Message::ToggleResponsiveMode)
                            }
                            _ => {}
                        }
                    } else if matches!(
                        key,
                        iced::keyboard::Key::Named(iced::keyboard::key::Named::F12)
                    ) || matches!(
                        physical_key,
                        iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::F12)
                    ) {
                        return self.update(Message::ToggleDevTools);
                    } else if modifiers.control() && modifiers.alt() {
                        if let iced::keyboard::Key::Character(ref c) = key {
                            if c == "s" || c == "S" {
                                return self.update(Message::ToggleSidebarSide);
                            }
                        }
                    } else if modifiers.control() {
                        if let iced::keyboard::Key::Character(ref c) = key {
                            match c.as_str() {
                                "t" | "T" => {
                                    return self.update(Message::NewTab);
                                }
                                "w" | "W" => {
                                    if let Some(id) = self.tabs.active_tab_id {
                                        return self.update(Message::CloseTab(id));
                                    }
                                }
                                "l" | "L" => {
                                    self.viewport_focused = false;
                                    self.split_focused = false;
                                    self.url_focused = true;
                                    return text_input::focus(self.url_input_id.clone());
                                }
                                "d" | "D" => {
                                    self.popover_anchor_x = 0.0;
                                    return self.update(Message::ToggleBookmarkPopover);
                                }
                                "h" | "H" => {
                                    return self.update(Message::ToggleHistoryDrawer);
                                }
                                "j" | "J" => {
                                    return self.update(Message::OpenInternalPage(
                                        "shoclaw://downloads".to_string(),
                                    ));
                                }
                                "b" | "B" => {
                                    return self.update(Message::ToggleSidebar);
                                }
                                "r" | "R" => {
                                    if let Some(wv) =
                                        self.tabs.active_tab().and_then(|t| t.webview.as_ref())
                                    {
                                        wv.reload();
                                    }
                                }
                                "f" | "F" => {
                                    return self.update(Message::OpenFindBar);
                                }
                                "=" | "+" => {
                                    return self.update(Message::ZoomIn);
                                }
                                "-" | "_" => {
                                    return self.update(Message::ZoomOut);
                                }
                                "0" => {
                                    return self.update(Message::ZoomReset);
                                }
                                "," => {
                                    return self.update(Message::OpenInternalPage(
                                        "shoclaw://settings".to_string(),
                                    ));
                                }
                                "q" | "Q" => {
                                    return self.update(Message::CloseWindow);
                                }
                                _ => {}
                            }
                        }
                    } else if modifiers.alt() {
                        match key {
                            iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowLeft) => {
                                if let Some(wv) =
                                    self.tabs.active_tab().and_then(|t| t.webview.as_ref())
                                {
                                    wv.go_back();
                                }
                            }
                            iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowRight) => {
                                if let Some(wv) =
                                    self.tabs.active_tab().and_then(|t| t.webview.as_ref())
                                {
                                    wv.go_forward();
                                }
                            }
                            _ => {}
                        }
                    } else if matches!(
                        key,
                        iced::keyboard::Key::Named(iced::keyboard::key::Named::F5)
                    ) {
                        if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                            wv.reload();
                        }
                    }
                }
                Task::none()
            }
            Message::UrlInputChanged(val) => {
                self.url_input = val.clone();
                self.url_focused = true;
                self.url_selected_all = false;
                self.viewport_focused = false;
                self.split_focused = false;
                self.suggest_selected = 0;
                self.suggest_open = !val.trim().is_empty();
                if self.suggest_open {
                    self.trigger_web_suggest_fetch(&val);
                } else {
                    self.suggest_web.clear();
                }
                Task::none()
            }
            Message::UrlBarFocused => {
                let was_focused = self.url_focused;
                self.url_focused = true;
                self.viewport_focused = false;
                self.split_focused = false;
                self.chrome_ctx_menu = None;
                if !was_focused {
                    self.url_selected_all = true;
                    Task::batch([
                        text_input::focus(self.url_input_id.clone()),
                        text_input::select_all(self.url_input_id.clone()),
                    ])
                } else {
                    self.url_selected_all = false;
                    text_input::focus(self.url_input_id.clone())
                }
            }
            Message::UrlSubmitted => {
                self.url_focused = false;
                self.url_selected_all = false;
                let items = self.build_suggestions();
                if self.suggest_open && !items.is_empty() {
                    let idx = self.suggest_selected.min(items.len() - 1);
                    return self.update(Message::ActivateSuggestion(idx));
                }
                let q = self.url_input.clone();
                if !q.trim().is_empty() {
                    self.navigate_active(&q);
                }
                Task::none()
            }
            Message::ActivateSuggestion(idx) => {
                let items = self.build_suggestions();
                if let Some(item) = items.get(idx) {
                    self.suggest_open = false;
                    match &item.action {
                        SuggestAction::Navigate(target) => {
                            let t = target.clone();
                            self.navigate_active(&t);
                        }
                        SuggestAction::SwitchTab(tid) => {
                            return self.update(Message::SwitchTab(*tid));
                        }
                    }
                }
                Task::none()
            }
            Message::StartpageQueryChanged(val) => {
                self.startpage_query = val;
                self.url_focused = false;
                self.viewport_focused = false;
                self.split_focused = false;
                Task::none()
            }
            Message::StartpageSubmitted => {
                let q = self.startpage_query.clone();
                self.startpage_query.clear();
                if !q.trim().is_empty() {
                    self.navigate_active(&q);
                }
                Task::none()
            }
            Message::OpenShortcut(url) => {
                self.shortcut_menu_idx = None;
                self.web_ctx_menu = None;
                self.downloads_popover_open = false;
                self.download_menu_id = None;
                self.open_tab_with_url(&url);
                Task::none()
            }
            Message::OpenShortcutMenu(idx) => {
                self.shortcut_menu_idx = Some(idx);
                Task::none()
            }
            Message::EditShortcut(idx) => {
                self.shortcut_menu_idx = None;
                if let Some(sc) = self.config.shortcuts.get(idx) {
                    self.editing_shortcut_idx = Some(idx);
                    self.shortcut_name_input = sc.name.clone();
                    self.shortcut_url_input = sc.url.clone();
                    self.adding_shortcut = true;
                }
                Task::none()
            }
            Message::ToggleAddShortcut => {
                self.shortcut_menu_idx = None;
                self.editing_shortcut_idx = None;
                self.adding_shortcut = !self.adding_shortcut;
                if self.adding_shortcut {
                    self.popover_anim = Some(Instant::now());
                }
                self.shortcut_name_input.clear();
                self.shortcut_url_input.clear();
                Task::none()
            }
            Message::ShortcutNameChanged(v) => {
                self.shortcut_name_input = v;
                Task::none()
            }
            Message::ShortcutUrlChanged(v) => {
                self.shortcut_url_input = v;
                Task::none()
            }
            Message::ConfirmAddShortcut => {
                let name = self.shortcut_name_input.trim().to_string();
                let mut url = self.shortcut_url_input.trim().to_string();
                if !name.is_empty() && !url.is_empty() {
                    if !url.starts_with("http://") && !url.starts_with("https://") {
                        url = format!("https://{}", url);
                    }
                    self.favicons.get_or_fetch(&url);
                    if let Some(idx) = self.editing_shortcut_idx {
                        if let Some(sc) = self.config.shortcuts.get_mut(idx) {
                            sc.name = name;
                            sc.url = url;
                        }
                    } else {
                        self.config.shortcuts.push(ShortcutConfig { name, url });
                    }
                    let _ = self.config.save();
                }
                self.adding_shortcut = false;
                self.editing_shortcut_idx = None;
                Task::none()
            }
            Message::RemoveShortcut(idx) => {
                self.shortcut_menu_idx = None;
                if idx < self.config.shortcuts.len() {
                    self.config.shortcuts.remove(idx);
                    let _ = self.config.save();
                }
                Task::none()
            }
            Message::ToggleEnginePicker => {
                self.engine_picker_open = !self.engine_picker_open;
                self.bookmark_popover_open = false;
                self.tab_menu_id = None;
                self.chrome_ctx_menu = None;
                if self.engine_picker_open {
                    self.popover_anim = Some(Instant::now());
                    self.url_focused = false;
                    self.url_selected_all = false;
                    self.suggest_open = false;
                    text_input::focus(text_input::Id::new("__shoclaw_unfocus__"))
                } else {
                    self.url_focused = true;
                    self.viewport_focused = false;
                    self.split_focused = false;
                    text_input::focus(self.url_input_id.clone())
                }
            }
            Message::SelectSearchEngine(tmpl) => {
                self.config.general.search_engine = tmpl.clone();
                self.settings_search_tmpl_input = tmpl;
                let _ = self.config.save();
                self.engine_picker_open = false;
                let on_settings = self
                    .tabs
                    .active_tab()
                    .map(|t| t.url == "shoclaw://settings")
                    .unwrap_or(false);
                if on_settings {
                    Task::none()
                } else {
                    self.url_focused = true;
                    self.viewport_focused = false;
                    self.split_focused = false;
                    text_input::focus(self.url_input_id.clone())
                }
            }
            Message::ToggleSiteShieldPopover => {
                self.site_shield_open = !self.site_shield_open;
                self.site_perms_open = false;
                self.translate_open = false;
                self.bookmark_popover_open = false;
                self.engine_picker_open = false;
                self.app_menu_open = false;
                if self.site_shield_open {
                    self.cursor_pos = last_cursor_pos();
                    self.popover_anchor_x = self.cursor_pos.0;
                    self.popover_anim = Some(Instant::now());
                }
                Task::none()
            }
            Message::ToggleSiteShieldForActive => {
                if let Some(host) = self
                    .tabs
                    .active_tab()
                    .and_then(|t| crate::ui::favicon_cache::extract_host(&t.url))
                {
                    let next = !self.site_prefs.shield_enabled(&host);
                    self.site_prefs.set_shield_enabled(&host, next);
                    crate::filter::set_shield_enabled_for_host(&host, next);
                    if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                        wv.reload();
                    }
                }
                Task::none()
            }
            Message::ToggleSitePermsPopover => {
                self.site_perms_open = !self.site_perms_open;
                self.site_shield_open = false;
                self.translate_open = false;
                self.bookmark_popover_open = false;
                self.engine_picker_open = false;
                self.app_menu_open = false;
                if self.site_perms_open {
                    self.cursor_pos = last_cursor_pos();
                    self.popover_anchor_x = self.cursor_pos.0;
                    self.popover_anim = Some(Instant::now());
                }
                Task::none()
            }
            Message::SetSitePermission(kind, state) => {
                if let Some(host) = self
                    .tabs
                    .active_tab()
                    .and_then(|t| crate::ui::favicon_cache::extract_host(&t.url))
                {
                    self.site_prefs.set_permission(&host, kind, state);
                }
                Task::none()
            }
            Message::ClearActiveSiteCookies => {
                if let Some(url) = self.tabs.active_tab().map(|t| t.url.clone()) {
                    crate::engine::clear_site_cookies(&url);
                    if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                        wv.reload();
                    }
                }
                self.site_perms_open = false;
                self.site_shield_open = false;
                Task::none()
            }
            Message::ToggleTranslatePopover => {
                let opened_from_menu = self.app_menu_open;
                self.translate_open = !self.translate_open;
                self.site_shield_open = false;
                self.site_perms_open = false;
                self.bookmark_popover_open = false;
                self.engine_picker_open = false;
                self.app_menu_open = false;
                if self.translate_open {
                    if !opened_from_menu {
                        self.cursor_pos = last_cursor_pos();
                        self.popover_anchor_x = self.cursor_pos.0;
                    } else {
                        self.popover_anchor_x = 0.0;
                    }
                    self.popover_anim = Some(Instant::now());
                }
                Task::none()
            }
            Message::TranslateActivePage(lang) => {
                self.translate_open = false;
                if let Some(tab) = self.tabs.active_tab() {
                    if !is_internal_page(&tab.url) {
                        if let Some(ref wv) = tab.webview {
                            let lang_js = serde_json::to_string(&lang)
                                .unwrap_or_else(|_| "\"id\"".to_string());
                            let js = format!(
                                r#"(async function() {{
  try {{
    const targetLang = {lang_js};
    if (!window.__shoclawOrigTexts) window.__shoclawOrigTexts = new Map();
    const skip = new Set(['SCRIPT','STYLE','NOSCRIPT','CODE','PRE','TEXTAREA','INPUT','SVG']);
    const walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT, {{
      acceptNode(n) {{
        let p = n.parentElement;
        while (p) {{
          if (skip.has(p.tagName)) return NodeFilter.FILTER_REJECT;
          p = p.parentElement;
        }}
        const orig = window.__shoclawOrigTexts.has(n) ? window.__shoclawOrigTexts.get(n) : n.nodeValue;
        if (!orig || orig.trim().length < 2) return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      }}
    }});
    const nodes = [];
    let cur;
    while ((cur = walker.nextNode())) {{
      if (!window.__shoclawOrigTexts.has(cur)) {{
        window.__shoclawOrigTexts.set(cur, cur.nodeValue);
      }}
      nodes.push(cur);
    }}
    const batches = [];
    let batch = [];
    let charCount = 0;
    for (let i = 0; i < nodes.length; i++) {{
      const orig = window.__shoclawOrigTexts.get(nodes[i]) || '';
      const trimmed = orig.trim();
      const marker = '[[' + i + ']] ' + trimmed;
      if (charCount + marker.length > 1400 && batch.length > 0) {{
        batches.push(batch);
        batch = [];
        charCount = 0;
      }}
      batch.push({{ idx: i, orig, trimmed, marker }});
      charCount += marker.length + 1;
    }}
    if (batch.length > 0) batches.push(batch);
    const workers = [];
    for (const b of batches) {{
      const q = b.map(x => x.marker).join('\n');
      workers.push(
        fetch('https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl=' + encodeURIComponent(targetLang) + '&dt=t&q=' + encodeURIComponent(q))
          .then(r => r.json())
          .then(data => {{
            if (!Array.isArray(data) || !Array.isArray(data[0])) return;
            const joined = data[0].map(s => (s && s[0]) ? s[0] : '').join('');
            const parts = joined.split(/\[\[\s*(\d+)\s*\]\]\s*/);
            for (let j = 1; j < parts.length; j += 2) {{
              const idx = parseInt(parts[j], 10);
              const val = (parts[j + 1] || '').replace(/\n+$/, '');
              const node = nodes[idx];
              if (node && val) {{
                const orig = window.__shoclawOrigTexts.get(node) || '';
                const lead = (orig.match(/^\s*/) || [''])[0];
                const trail = (orig.match(/\s*$/) || [''])[0];
                node.nodeValue = lead + val + trail;
              }}
            }}
          }})
          .catch(() => {{}})
      );
    }}
    await Promise.all(workers);
  }} catch (e) {{}}
}})();"#,
                                lang_js = lang_js
                            );
                            wv.execute_js(&js);
                        }
                    }
                }
                Task::none()
            }
            Message::TranslateLangSelected(lang_label) => {
                self.translate_target_lang = lang_label;
                Task::none()
            }
            Message::ConfirmTranslatePage => {
                let code = match self.translate_target_lang.as_str() {
                    "Indonesian" => "id",
                    "English" => "en",
                    "Japanese" => "ja",
                    "Korean" => "ko",
                    "Spanish" => "es",
                    "French" => "fr",
                    "German" => "de",
                    "Chinese (Simplified)" => "zh-CN",
                    "Arabic" => "ar",
                    "Russian" => "ru",
                    _ => "id",
                };
                self.update(Message::TranslateActivePage(code.to_string()))
            }
            Message::RestoreOriginalPage => {
                self.translate_open = false;
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.execute_js(
                        r#"(function() {
  if (window.__shoclawOrigTexts) {
    for (const [node, orig] of window.__shoclawOrigTexts.entries()) {
      try { node.nodeValue = orig; } catch (e) {}
    }
    window.__shoclawOrigTexts.clear();
  }
})();"#,
                    );
                }
                if let Some(orig) = self.translate_original_url.take() {
                    self.navigate_active(&orig);
                }
                Task::none()
            }
            Message::ToggleAppMenu => {
                self.app_menu_open = !self.app_menu_open;
                self.chrome_ctx_menu = None;
                self.engine_picker_open = false;
                self.bookmark_popover_open = false;
                self.site_shield_open = false;
                self.site_perms_open = false;
                self.translate_open = false;
                self.downloads_popover_open = false;
                self.tab_menu_id = None;
                if self.app_menu_open {
                    self.cursor_pos = last_cursor_pos();
                    self.popover_anchor_x = self.cursor_pos.0;
                }
                Task::none()
            }
            Message::ZoomIn => {
                self.zoom_level = (self.zoom_level + 0.5).min(5.0);
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.set_zoom_level(self.zoom_level);
                }
                Task::none()
            }
            Message::ZoomOut => {
                self.zoom_level = (self.zoom_level - 0.5).max(-3.0);
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.set_zoom_level(self.zoom_level);
                }
                Task::none()
            }
            Message::ZoomReset => {
                self.zoom_level = 0.0;
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.set_zoom_level(0.0);
                }
                Task::none()
            }
            Message::OpenPrivacySettings => {
                self.site_shield_open = false;
                self.app_menu_open = false;
                self.settings_category = SettingsCategory::PrivacySecurity;
                self.open_tab_with_url("shoclaw://settings");
                Task::none()
            }
            Message::OpenFindBar => {
                self.app_menu_open = false;
                self.find_bar_open = true;
                text_input::focus(self.find_input_id.clone())
            }
            Message::CloseFindBar => {
                self.find_bar_open = false;
                self.find_query.clear();
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.stop_finding();
                }
                Task::none()
            }
            Message::FindQueryChanged(q) => {
                self.find_query = q.clone();
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.find_in_page(&q, true, false);
                }
                Task::none()
            }
            Message::FindNext(fwd) => {
                let q = self.find_query.clone();
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    if !q.is_empty() {
                        wv.find_in_page(&q, fwd, true);
                    }
                }
                Task::none()
            }
            Message::ToggleBookmarkPopover => {
                let active_url = self
                    .tabs
                    .active_tab()
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                if is_internal_page(&active_url) || active_url.is_empty() {
                    return Task::none();
                }
                self.bookmark_popover_open = !self.bookmark_popover_open;
                self.engine_picker_open = false;
                self.app_menu_open = false;
                self.site_shield_open = false;
                self.site_perms_open = false;
                self.translate_open = false;
                self.tab_menu_id = None;
                if self.bookmark_popover_open {
                    self.cursor_pos = last_cursor_pos();
                    if self.cursor_pos.1 <= 76.0 {
                        self.popover_anchor_x = self.cursor_pos.0;
                    }
                    if let Some(bm) = self.bookmarks.entries.iter().find(|b| b.url == active_url) {
                        self.bookmark_title_input = bm.title.clone();
                        self.bookmark_folder_input = bm.folder.clone();
                        self.bookmark_tags_input = bm.tags.join(", ");
                    } else {
                        self.bookmark_title_input = self
                            .tabs
                            .active_tab()
                            .map(|t| t.title.clone())
                            .unwrap_or_else(|| active_url.clone());
                        self.bookmark_folder_input = "Bookmarks Toolbar".to_string();
                        self.bookmark_tags_input.clear();
                    }
                    self.new_folder_input.clear();
                    self.bookmark_adding_folder = false;
                }
                Task::none()
            }
            Message::BookmarkTitleChanged(v) => {
                self.bookmark_title_input = v;
                Task::none()
            }
            Message::BookmarkFolderSelected(f) => {
                self.bookmark_folder_input = f;
                Task::none()
            }
            Message::BookmarkTagsChanged(v) => {
                self.bookmark_tags_input = v;
                Task::none()
            }
            Message::ToggleBookmarkFolderTree => {
                self.bookmark_folder_tree_open = !self.bookmark_folder_tree_open;
                Task::none()
            }
            Message::ToggleBookmarkAddFolder => {
                self.bookmark_adding_folder = !self.bookmark_adding_folder;
                self.new_folder_input.clear();
                Task::none()
            }
            Message::NewFolderNameChanged(v) => {
                self.new_folder_input = v;
                Task::none()
            }
            Message::CreateBookmarkFolder => {
                let name = self.new_folder_input.trim().to_string();
                if !name.is_empty() {
                    if let Some(created) = self
                        .bookmarks
                        .create_folder(&self.bookmark_folder_input, &name)
                    {
                        self.bookmark_folder_input = created;
                    }
                    self.new_folder_input.clear();
                    self.bookmark_adding_folder = false;
                }
                Task::none()
            }
            Message::SaveBookmark => {
                if let Some(tab) = self.tabs.active_tab() {
                    let url = tab.url.clone();
                    let title = if self.bookmark_title_input.trim().is_empty() {
                        tab.title.clone()
                    } else {
                        self.bookmark_title_input.trim().to_string()
                    };
                    let tags: Vec<String> = self
                        .bookmark_tags_input
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let now = chrono::Local::now().format("%Y-%m-%d").to_string();
                    self.bookmarks.upsert(
                        title,
                        url,
                        self.bookmark_folder_input.clone(),
                        tags,
                        now,
                    );
                }
                self.bookmark_popover_open = false;
                Task::none()
            }
            Message::RemoveBookmark(url) => {
                self.bookmarks.remove(&url);
                self.bookmark_popover_open = false;
                Task::none()
            }
            Message::ToggleBookmarksDrawer => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                let urls: Vec<String> = self
                    .bookmarks
                    .entries
                    .iter()
                    .take(40)
                    .filter(|b| !b.is_separator())
                    .map(|b| b.url.clone())
                    .collect();
                for u in urls {
                    if !self.favicons.has_handle(&u) {
                        self.favicons.reload_if_cached(&u);
                    }
                }
                self.set_drawer(ActiveDrawer::Bookmarks);
                Task::none()
            }
            Message::ToggleHistoryDrawer => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                let urls: Vec<String> = self
                    .history
                    .entries
                    .iter()
                    .take(40)
                    .map(|h| h.url.clone())
                    .collect();
                for u in urls {
                    if !self.favicons.has_handle(&u) {
                        self.favicons.reload_if_cached(&u);
                    }
                }
                self.set_drawer(ActiveDrawer::History);
                Task::none()
            }
            Message::TogglePasswordsDrawer => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.set_drawer(ActiveDrawer::Passwords);
                Task::none()
            }
            Message::ToggleCustomizeDrawer => {
                self.chrome_ctx_menu = None;
                self.set_drawer(ActiveDrawer::Customize);
                Task::none()
            }
            Message::ToggleBookmarkTreeFolder(folder) => {
                if !self.expanded_bm_folders.remove(&folder) {
                    self.expanded_bm_folders.insert(folder);
                }
                Task::none()
            }
            Message::CloseDrawer => {
                if self.active_drawer != ActiveDrawer::None {
                    self.set_drawer(ActiveDrawer::None);
                }
                Task::none()
            }
            Message::BookmarksSearchChanged(v) => {
                self.bookmarks_search = v;
                Task::none()
            }
            Message::HistorySearchChanged(v) => {
                self.history_search = v;
                Task::none()
            }
            Message::ClearHistory => {
                self.history.clear();
                Task::none()
            }
            Message::OpenInternalPage(url) => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.downloads_popover_open = false;
                self.download_menu_id = None;
                self.open_tab_with_url(&url);
                Task::none()
            }
            Message::ToggleDownloadsPopover => {
                self.chrome_ctx_menu = None;
                self.download_menu_id = None;
                self.engine_picker_open = false;
                self.bookmark_popover_open = false;
                self.tab_menu_id = None;
                let opening = !self.downloads_popover_open
                    || matches!(self.dl_pop_anim, Some((_, false)));
                if opening {
                    self.cursor_pos = last_cursor_pos();
                    self.popover_anchor_x = self.cursor_pos.0;
                    self.downloads_popover_open = true;
                    self.dl_pop_anim = Some((Instant::now(), true));
                } else {
                    self.dl_pop_anim = Some((Instant::now(), false));
                }
                Task::none()
            }
            Message::OpenDownloadsFolder => {
                self.chrome_ctx_menu = None;
                self.downloads_popover_open = false;
                let dir = crate::storage::effective_downloads_dir()
                    .to_string_lossy()
                    .to_string();
                crate::ipc::open_path_in_os(&dir);
                Task::none()
            }
            Message::ClearCompletedDownloads => {
                self.chrome_ctx_menu = None;
                self.download_menu_id = None;
                self.downloads.clear_completed();
                Task::none()
            }
            Message::CancelDownload(id) => {
                crate::engine::cancel_download(id);
                self.downloads.mark_canceled(id);
                Task::none()
            }
            Message::RetryDownload(url) => {
                self.downloads_popover_open = false;
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.start_download(&url);
                } else {
                    self.open_tab_with_url(&url);
                }
                Task::none()
            }
            Message::OpenDownloadFile(path) => {
                if !path.is_empty() && std::path::Path::new(&path).exists() {
                    crate::ipc::open_path_in_os(&path);
                }
                Task::none()
            }
            Message::RevealDownload(path) => {
                self.download_menu_id = None;
                if !path.is_empty() {
                    crate::ipc::reveal_file_in_folder(&path);
                }
                Task::none()
            }
            Message::OpenDownloadMenu(id) => {
                self.download_menu_id = Some(id);
                Task::none()
            }
            Message::DeleteDownloadFile(id) => {
                self.download_menu_id = None;
                if let Some(dl) = self.downloads.entries.iter().find(|d| d.id == id) {
                    if !dl.destination.is_empty() {
                        let _ = std::fs::remove_file(&dl.destination);
                    }
                }
                self.downloads.remove_entry(id);
                Task::none()
            }
            Message::RemoveDownloadEntry(id) => {
                self.download_menu_id = None;
                self.downloads.remove_entry(id);
                Task::none()
            }
            Message::PwSearchChanged(v) => {
                self.pw_search = v;
                Task::none()
            }
            Message::ToggleRevealPassword(id) => {
                if !self.pw_revealed_ids.remove(&id) {
                    self.pw_revealed_ids.insert(id);
                }
                Task::none()
            }
            Message::DeletePassword(id) => {
                self.passwords.remove(id);
                self.pw_revealed_ids.remove(&id);
                Task::none()
            }
            Message::ToggleAddPassword => {
                self.pw_adding = !self.pw_adding;
                self.pw_add_origin.clear();
                self.pw_add_user.clear();
                self.pw_add_pass.clear();
                Task::none()
            }
            Message::PwAddOriginChanged(v) => {
                self.pw_add_origin = v;
                Task::none()
            }
            Message::PwAddUserChanged(v) => {
                self.pw_add_user = v;
                Task::none()
            }
            Message::PwAddPassChanged(v) => {
                self.pw_add_pass = v;
                Task::none()
            }
            Message::GeneratePassword => {
                self.pw_add_pass = generate_strong_password(16);
                Task::none()
            }
            Message::ConfirmAddPassword => {
                let o = self.pw_add_origin.trim().to_string();
                let u = self.pw_add_user.trim().to_string();
                let p = self.pw_add_pass.clone();
                if !o.is_empty() && !u.is_empty() && !p.is_empty() {
                    let now = chrono::Local::now().format("%Y-%m-%d").to_string();
                    self.passwords.upsert(o, u, p, now);
                }
                self.pw_adding = false;
                Task::none()
            }
            Message::ImportPasswordsCsv => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .pick_file()
                {
                    let now = chrono::Local::now().format("%Y-%m-%d").to_string();
                    let _ = self.passwords.import_csv(&path, now);
                }
                Task::none()
            }
            Message::ExportPasswordsCsv => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("shoclaw_passwords.csv")
                    .add_filter("CSV", &["csv"])
                    .save_file()
                {
                    let _ = self.passwords.export_csv(&path);
                }
                Task::none()
            }
            Message::VaultUnlockInputChanged(v) => {
                self.vault_unlock_input = v;
                Task::none()
            }
            Message::UnlockVault => {
                if verify_primary_password(
                    &self.vault_unlock_input,
                    &self.config.privacy.primary_password_hash,
                ) {
                    self.vault_unlocked = true;
                    self.vault_unlock_input.clear();
                }
                Task::none()
            }
            Message::AcceptPasswordOffer => {
                if let Some(offer) = self.pending_password_offer.take() {
                    let now = chrono::Local::now().format("%Y-%m-%d").to_string();
                    self.passwords
                        .upsert(offer.origin, offer.username, offer.password, now);
                }
                Task::none()
            }
            Message::DismissPasswordOffer => {
                self.pending_password_offer = None;
                Task::none()
            }
            Message::ConfirmExternalProtocol => {
                if let Some(req) = self.pending_external_protocol.take() {
                    if self.external_proto_always_allow {
                        self.allowed_external_protocols
                            .insert((req.origin.clone(), req.scheme.clone()));
                    }
                    crate::ipc::open_path_in_os(&req.url);
                }
                self.external_proto_always_allow = false;
                Task::none()
            }
            Message::DismissExternalProtocol => {
                self.pending_external_protocol = None;
                self.external_proto_always_allow = false;
                Task::none()
            }
            Message::ToggleExternalProtoAlwaysAllow(v) => {
                self.external_proto_always_allow = v;
                Task::none()
            }
            Message::TogglePermissionRemember(v) => {
                if let Some(ref mut p) = self.pending_site_permission {
                    p.remember = v;
                }
                Task::none()
            }
            Message::ResolveSitePermission(allow) => {
                if let Some(req) = self.pending_site_permission.take() {
                    if req.remember {
                        let st = if allow {
                            PermissionState::Allow
                        } else {
                            PermissionState::Block
                        };
                        if req.media_mask != 0 {
                            if req.media_mask & 1 != 0 {
                                self.site_prefs
                                    .set_permission(&req.host, SitePermissionKind::Microphone, st);
                            }
                            if req.media_mask & 2 != 0 {
                                self.site_prefs
                                    .set_permission(&req.host, SitePermissionKind::Camera, st);
                            }
                        } else {
                            self.site_prefs.set_permission(&req.host, req.kind, st);
                        }
                    }
                    crate::engine::respond_site_permission(req.prompt_id, allow);
                }
                Task::none()
            }
            Message::SaveMediaAs(url) => {
                self.web_ctx_menu = None;
                crate::engine::request_save_dialog_next();
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.start_download(&url);
                }
                Task::none()
            }
            Message::SelectAllActivePage => {
                self.web_ctx_menu = None;
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.execute_js("document.execCommand('selectAll');");
                }
                Task::none()
            }
            Message::OpenChromeMenu(kind) => {
                self.tab_menu_id = None;
                self.web_ctx_menu = None;
                self.download_menu_id = None;
                self.downloads_popover_open = false;
                self.engine_picker_open = false;
                self.suggest_open = false;
                self.cursor_pos = last_cursor_pos();
                let (cx, cy) = self.cursor_pos;
                self.chrome_ctx_menu = Some((kind, cx, cy));
                if kind == ChromeContextMenu::UrlBar {
                    self.url_focused = true;
                    self.url_selected_all = true;
                    self.viewport_focused = false;
                    self.split_focused = false;
                    return Task::batch([
                        text_input::focus(self.url_input_id.clone()),
                        text_input::select_all(self.url_input_id.clone()),
                    ]);
                }
                Task::none()
            }
            Message::UrlBarCut => {
                self.chrome_ctx_menu = None;
                let val = self.url_input.clone();
                self.url_input.clear();
                clipboard::write(val)
            }
            Message::UrlBarCopy => {
                self.chrome_ctx_menu = None;
                clipboard::write(self.url_input.clone())
            }
            Message::UrlBarPaste => {
                self.chrome_ctx_menu = None;
                clipboard::read().map(Message::UrlBarClipboardPaste)
            }
            Message::UrlBarPasteAndGo => {
                self.chrome_ctx_menu = None;
                clipboard::read().map(Message::UrlBarClipboardPasteAndGo)
            }
            Message::UrlBarClipboardPaste(Some(txt)) => {
                self.url_input = txt.trim().to_string();
                self.url_focused = true;
                text_input::focus(self.url_input_id.clone())
            }
            Message::UrlBarClipboardPaste(None) => Task::none(),
            Message::UrlBarClipboardPasteAndGo(Some(txt)) => {
                let q = txt.trim().to_string();
                if !q.is_empty() {
                    self.url_input = q.clone();
                    self.url_focused = false;
                    self.navigate_active(&q);
                }
                Task::none()
            }
            Message::UrlBarClipboardPasteAndGo(None) => Task::none(),
            Message::UrlBarDelete => {
                self.chrome_ctx_menu = None;
                self.url_input.clear();
                text_input::focus(self.url_input_id.clone())
            }
            Message::UrlBarSelectAll => {
                self.chrome_ctx_menu = None;
                self.url_focused = true;
                self.url_selected_all = true;
                Task::batch([
                    text_input::focus(self.url_input_id.clone()),
                    text_input::select_all(self.url_input_id.clone()),
                ])
            }
            Message::ToggleBookmarksToolbar => {
                self.chrome_ctx_menu = None;
                self.config.general.show_bookmarks_bar = !self.config.general.show_bookmarks_bar;
                let _ = self.config.save();
                self.sync_viewport_after_layout_change();
                Task::none()
            }
            Message::ReopenClosedTab => {
                self.chrome_ctx_menu = None;
                if let Some(u) = self.closed_tabs.pop() {
                    self.open_tab_with_url(&u);
                }
                Task::none()
            }
            Message::NewTabInContainer(cid) => {
                self.chrome_ctx_menu = None;
                let (id, _) = self.tabs.create_tab("shoclaw://start");
                if let Some(t) = self.tabs.get_tab_mut(id) {
                    t.title = "New Tab".to_string();
                    t.container_id = Some(cid);
                }
                let _ = self.tabs.switch_to_tab(id);
                self.url_input = format_display_url("shoclaw://start");
                self.suggest_open = false;
                self.viewport_focused = false;
                self.split_focused = false;
                self.save_session();
                self.url_focused = true;
                self.url_selected_all = false;
                text_input::focus(self.url_input_id.clone())
            }
            Message::OpenAddContainerModal => {
                self.chrome_ctx_menu = None;
                self.container_edit_id = None;
                self.container_name_input.clear();
                self.container_color_input = "#3b82f6".to_string();
                self.container_icon_input = "fingerprint".to_string();
                self.container_modal_open = true;
                Task::none()
            }
            Message::OpenEditContainerModal(cid) => {
                self.chrome_ctx_menu = None;
                if let Some(c) = self.config.tabs.containers.iter().find(|c| c.id == cid) {
                    self.container_edit_id = Some(cid);
                    self.container_name_input = c.name.clone();
                    self.container_color_input = c.color_hex.clone();
                    self.container_icon_input = c.icon.clone();
                    self.container_modal_open = true;
                }
                Task::none()
            }
            Message::CloseContainerModal => {
                self.container_modal_open = false;
                Task::none()
            }
            Message::ContainerNameChanged(v) => {
                self.container_name_input = v;
                Task::none()
            }
            Message::ContainerColorSelected(hex) => {
                self.container_color_input = hex;
                Task::none()
            }
            Message::ContainerIconSelected(ico) => {
                self.container_icon_input = ico;
                Task::none()
            }
            Message::ConfirmSaveContainer => {
                let name = self.container_name_input.trim().to_string();
                if !name.is_empty() {
                    if let Some(ref edit_id) = self.container_edit_id {
                        if let Some(c) = self
                            .config
                            .tabs
                            .containers
                            .iter_mut()
                            .find(|c| &c.id == edit_id)
                        {
                            c.name = name;
                            c.color_hex = self.container_color_input.clone();
                            c.icon = self.container_icon_input.clone();
                        }
                    } else {
                        let slug_base: String = name
                            .to_lowercase()
                            .chars()
                            .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
                            .collect();
                        let id = format!(
                            "{}-{}",
                            slug_base.trim_matches('-'),
                            self.config.tabs.containers.len() + 1
                        );
                        self.config.tabs.containers.push(crate::config::ContainerProfile {
                            id,
                            name,
                            color_hex: self.container_color_input.clone(),
                            icon: self.container_icon_input.clone(),
                        });
                    }
                    let _ = self.config.save();
                }
                self.container_modal_open = false;
                Task::none()
            }
            Message::DeleteContainer(cid) => {
                self.config.tabs.containers.retain(|c| c.id != cid);
                for t in &mut self.tabs.tabs {
                    if t.container_id.as_deref() == Some(cid.as_str()) {
                        t.container_id = None;
                    }
                }
                let _ = self.config.save();
                Task::none()
            }
            Message::OpenManageContainers => {
                self.chrome_ctx_menu = None;
                self.settings_category = SettingsCategory::TabsBrowsing;
                self.open_tab_with_url("shoclaw://settings");
                Task::none()
            }
            Message::SettingSelectContainerOnNewTab(v) => {
                self.config.tabs.select_container_on_new_tab = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingExcludeExternalContainers(v) => {
                self.config.tabs.exclude_external_links_from_containers = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::CopyText(s) => {
                self.web_ctx_menu = None;
                self.download_menu_id = None;
                clipboard::write(s)
            }
            Message::SelectSettingsCategory(cat) => {
                self.settings_category = cat;
                self.settings_status_toast = None;
                if cat == SettingsCategory::PrivacySecurity {
                    self.settings_disk_usage_text =
                        crate::storage::format_bytes(crate::storage::profile_disk_usage_bytes());
                } else if cat == SettingsCategory::HomeStartup {
                    self.settings_is_default_browser = check_is_default_browser();
                }
                Task::none()
            }
            Message::SettingsSearchChanged(q) => {
                self.settings_search = q;
                Task::none()
            }
            Message::SettingMakeDefaultBrowser => {
                let status = std::process::Command::new("xdg-settings")
                    .args(["set", "default-web-browser", "shoclaw.desktop"])
                    .status();
                self.settings_is_default_browser = check_is_default_browser()
                    || status.map(|s| s.success()).unwrap_or(false);
                self.settings_status_toast = Some(if self.settings_is_default_browser {
                    "Shoclaw is set as your default browser.".to_string()
                } else {
                    "Could not register shoclaw.desktop via xdg-settings.".to_string()
                });
                Task::none()
            }
            Message::SettingRestoreSession(v) => {
                self.config.general.restore_session = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingShowBookmarksBar(v) => {
                self.config.general.show_bookmarks_bar = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingHomepageChanged(v) => {
                self.settings_homepage_input = v;
                Task::none()
            }
            Message::SettingSaveHomepage => {
                let raw = self.settings_homepage_input.trim();
                let next = if raw.is_empty() {
                    "shoclaw://start".to_string()
                } else if raw.starts_with("http://")
                    || raw.starts_with("https://")
                    || raw.starts_with("shoclaw://")
                    || raw.starts_with("about:")
                {
                    raw.to_string()
                } else {
                    format!("https://{}", raw)
                };
                self.settings_homepage_input = next.clone();
                self.config.general.homepage = next;
                let _ = self.config.save();
                self.settings_status_toast = Some("Homepage URL saved.".to_string());
                Task::none()
            }
            Message::SettingResetHomepage => {
                self.config.general.homepage = "shoclaw://start".to_string();
                self.settings_homepage_input = "shoclaw://start".to_string();
                let _ = self.config.save();
                self.settings_status_toast = Some("Homepage restored to Shoclaw Home.".to_string());
                Task::none()
            }
            Message::SettingNewTabUrlMode(mode) => {
                let url = match mode.as_str() {
                    "blank" => "about:blank".to_string(),
                    "homepage" => self.config.general.homepage.clone(),
                    _ => "shoclaw://start".to_string(),
                };
                self.config.general.new_tab_url = url;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingShowLogo(v) => {
                self.config.startpage.show_logo = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingShowSearch(v) => {
                self.config.startpage.show_search = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingShowShortcuts(v) => {
                self.config.startpage.show_shortcuts = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingShortcutRows(rows) => {
                self.config.startpage.shortcut_rows = rows;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingShowRecentActivity(v) => {
                self.config.startpage.show_recent_activity = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingRecentVisited(v) => {
                self.config.startpage.recent_visited = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingRecentBookmarks(v) => {
                self.config.startpage.recent_bookmarks = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingRecentDownload(v) => {
                self.config.startpage.recent_download = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingWallpaper(wp) => {
                self.config.startpage.wallpaper = wp;
                let _ = self.config.save();
                self.wallpaper_handle = load_wallpaper_handle(&self.config);
                Task::none()
            }
            Message::SettingPickWallpaper => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
                {
                    let p_str = path.to_string_lossy().to_string();
                    if !self
                        .config
                        .startpage
                        .custom_wallpapers
                        .iter()
                        .any(|p| p == &p_str)
                    {
                        self.config.startpage.custom_wallpapers.push(p_str.clone());
                    }
                    if let Some(prev) = make_custom_wallpaper_preview_for(&p_str) {
                        self.wp_custom_previews.insert(p_str.clone(), prev);
                    }
                    self.config.startpage.wallpaper = p_str;
                    let _ = self.config.save();
                    self.wallpaper_handle = load_wallpaper_handle(&self.config);
                    self.settings_status_toast = Some("Custom wallpaper added & applied.".to_string());
                }
                Task::none()
            }
            Message::SettingRemoveCustomWallpaper(path) => {
                self.config
                    .startpage
                    .custom_wallpapers
                    .retain(|p| p != &path);
                self.wp_custom_previews.remove(&path);
                if self.config.startpage.wallpaper == path {
                    self.config.startpage.wallpaper = "bg2".to_string();
                    self.wallpaper_handle = load_wallpaper_handle(&self.config);
                }
                let _ = self.config.save();
                self.settings_status_toast = Some("Custom wallpaper removed.".to_string());
                Task::none()
            }
            Message::SettingSearchTmplChanged(v) => {
                self.settings_search_tmpl_input = v;
                Task::none()
            }
            Message::SettingApplySearchTmpl => {
                let tmpl = self.settings_search_tmpl_input.trim().to_string();
                if !tmpl.is_empty() {
                    self.config.general.search_engine = tmpl;
                    let _ = self.config.save();
                    self.settings_status_toast = Some("Search engine URL template applied.".to_string());
                }
                Task::none()
            }
            Message::SettingToggleSearchEngineEnabled(idx) => {
                if let Some(eng) = self.config.search.engines.get_mut(idx) {
                    eng.enabled = !eng.enabled;
                    let _ = self.config.save();
                }
                Task::none()
            }
            Message::SettingRemoveSearchEngine(idx) => {
                if idx < self.config.search.engines.len() && self.config.search.engines.len() > 1 {
                    let removed = self.config.search.engines.remove(idx);
                    if self.config.general.search_engine == removed.url_template {
                        self.config.general.search_engine =
                            self.config.search.engines[0].url_template.clone();
                        self.settings_search_tmpl_input =
                            self.config.general.search_engine.clone();
                    }
                    let _ = self.config.save();
                }
                Task::none()
            }
            Message::SettingNewEngNameChanged(v) => {
                self.settings_new_eng_name = v;
                Task::none()
            }
            Message::SettingNewEngKwChanged(v) => {
                self.settings_new_eng_kw = v;
                Task::none()
            }
            Message::SettingNewEngUrlChanged(v) => {
                self.settings_new_eng_url = v;
                Task::none()
            }
            Message::SettingAddSearchEngine => {
                let name = self.settings_new_eng_name.trim().to_string();
                let mut kw = self.settings_new_eng_kw.trim().to_string();
                let url = self.settings_new_eng_url.trim().to_string();
                if !name.is_empty() && !url.is_empty() {
                    if !kw.starts_with('@') && !kw.is_empty() {
                        kw = format!("@{}", kw);
                    } else if kw.is_empty() {
                        kw = format!("@{}", name.to_lowercase().replace(' ', ""));
                    }
                    self.favicons.get_or_fetch(&url);
                    self.config.search.engines.push(crate::config::SearchEngineEntry {
                        name,
                        keyword: kw,
                        url_template: url,
                        enabled: true,
                    });
                    self.settings_new_eng_name.clear();
                    self.settings_new_eng_kw.clear();
                    self.settings_new_eng_url.clear();
                    let _ = self.config.save();
                }
                Task::none()
            }
            Message::SettingSuggestHistory(v) => {
                self.config.search.suggest_history = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSuggestBookmarks(v) => {
                self.config.search.suggest_bookmarks = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSuggestTabs(v) => {
                self.config.search.suggest_open_tabs = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSuggestShortcuts(v) => {
                self.config.search.suggest_shortcuts = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAdblock(v) => {
                self.config.privacy.adblock_enabled = v;
                crate::filter::set_global_shield_enabled(v);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingDntGpc(v) => {
                self.config.privacy.send_dnt_gpc = v;
                crate::filter::set_send_dnt_gpc(v);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingHttpsOnly(v) => {
                self.config.privacy.https_only = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingTracking(lvl) => {
                self.config.privacy.tracking_protection = lvl.clone();
                let enabled = lvl != "off";
                self.config.privacy.adblock_enabled = enabled;
                crate::filter::set_global_shield_enabled(enabled);
                crate::filter::set_tracking_level(&lvl);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingDoh(mode) => {
                self.config.privacy.doh_mode = mode.clone();
                crate::engine::apply_doh_preference_live(&mode, &self.config.privacy.doh_custom_url);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingDohCustomChanged(v) => {
                self.settings_doh_custom_input = v;
                Task::none()
            }
            Message::SettingApplyDohCustom => {
                let url = self.settings_doh_custom_input.trim().to_string();
                self.config.privacy.doh_mode = "custom".to_string();
                self.config.privacy.doh_custom_url = url.clone();
                crate::engine::apply_doh_preference_live("custom", &url);
                let _ = self.config.save();
                self.settings_status_toast = Some("Custom DoH resolver applied.".to_string());
                Task::none()
            }
            Message::SettingClearCookies => {
                crate::engine::clear_all_cookies();
                self.settings_disk_usage_text =
                    crate::storage::format_bytes(crate::storage::profile_disk_usage_bytes());
                self.settings_status_toast = Some("All cookies cleared.".to_string());
                Task::none()
            }
            Message::SettingClearCache => {
                clear_cef_cache_dir();
                crate::engine::clear_all_cookies();
                self.settings_disk_usage_text =
                    crate::storage::format_bytes(crate::storage::profile_disk_usage_bytes());
                self.settings_status_toast = Some("Site data & cache cleared.".to_string());
                Task::none()
            }
            Message::SettingClearDomainChanged(v) => {
                self.settings_clear_domain_input = v;
                Task::none()
            }
            Message::SettingClearSiteDataDomain => {
                let d = self.settings_clear_domain_input.trim().to_string();
                if !d.is_empty() {
                    let url = if d.starts_with("http://") || d.starts_with("https://") {
                        d.clone()
                    } else {
                        format!("https://{}", d)
                    };
                    crate::engine::clear_site_cookies(&url);
                    self.settings_clear_domain_input.clear();
                    self.settings_status_toast = Some(format!("Cleared site data for {}.", d));
                }
                Task::none()
            }
            Message::SettingClearCookiesOnClose(v) => {
                self.config.privacy.clear_cookies_on_close = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingToggleShieldExceptions => {
                self.settings_shield_exceptions_open = !self.settings_shield_exceptions_open;
                Task::none()
            }
            Message::SettingReenableShieldHost(host) => {
                self.site_prefs.set_shield_enabled(&host, true);
                crate::filter::set_shield_enabled_for_host(&host, true);
                Task::none()
            }
            Message::SettingHistoryMode(mode) => {
                self.config.privacy.history_mode = mode;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAskSavePasswords(v) => {
                self.config.privacy.ask_save_passwords = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAutofillPasswords(v) => {
                self.config.privacy.autofill_passwords = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingTogglePwExceptions => {
                self.settings_pw_exceptions_open = !self.settings_pw_exceptions_open;
                Task::none()
            }
            Message::SettingPwExceptionInputChanged(v) => {
                self.settings_pw_exception_input = v;
                Task::none()
            }
            Message::SettingAddPwException => {
                let raw = self.settings_pw_exception_input.trim().to_string();
                if !raw.is_empty() {
                    let host = crate::ui::favicon_cache::extract_host(&raw).unwrap_or(raw);
                    if !self
                        .config
                        .privacy
                        .never_save_origins
                        .iter()
                        .any(|o| o.eq_ignore_ascii_case(&host))
                    {
                        self.config.privacy.never_save_origins.push(host);
                        let _ = self.config.save();
                    }
                    self.settings_pw_exception_input.clear();
                }
                Task::none()
            }
            Message::SettingRemovePwException(origin) => {
                self.config
                    .privacy
                    .never_save_origins
                    .retain(|o| o != &origin);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingTogglePwLock => {
                self.settings_pw_lock_open = !self.settings_pw_lock_open;
                Task::none()
            }
            Message::SettingGenerateStrongPw => {
                let pw = generate_strong_password(16);
                self.settings_generated_pw = pw.clone();
                self.settings_status_toast = Some("Strong 16-char password copied to clipboard.".to_string());
                clipboard::write(pw)
            }
            Message::SettingPrimaryPwChanged(v) => {
                self.settings_primary_pw_input = v;
                Task::none()
            }
            Message::SettingSavePrimaryPw => {
                let pw = self.settings_primary_pw_input.trim();
                if !pw.is_empty() {
                    self.config.privacy.primary_password_hash = hash_primary_password(pw);
                    let _ = self.config.save();
                    self.settings_primary_pw_input.clear();
                    self.settings_pw_lock_open = false;
                    self.vault_unlocked = true;
                    self.settings_status_toast = Some("Primary Vault Password saved.".to_string());
                }
                Task::none()
            }
            Message::SettingClearPrimaryPw => {
                self.config.privacy.primary_password_hash.clear();
                let _ = self.config.save();
                self.vault_unlocked = true;
                self.settings_status_toast = Some("Primary Vault Password removed.".to_string());
                Task::none()
            }
            Message::SettingTheme(t) => {
                self.config.appearance.theme = t;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingWebsiteAppearance(mode) => {
                self.config.appearance.website_color_scheme = mode.clone();
                if mode == "light" {
                    self.config.appearance.theme = "light".to_string();
                } else if mode == "dark" {
                    self.config.appearance.theme = "dark".to_string();
                } else {
                    self.config.appearance.theme = "system".to_string();
                }
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAccentColor(hex) => {
                self.config.appearance.accent_color = hex.clone();
                self.icons = CachedIcons::new(&hex);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingDensity(d) => {
                self.config.appearance.density = d;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingDefaultZoom(z) => {
                self.config.appearance.default_zoom = z;
                self.zoom_level = z;
                for tab in &self.tabs.tabs {
                    if let Some(ref wv) = tab.webview {
                        wv.set_zoom_level(z);
                    }
                }
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSidebarLayout(tab_layout, mode) => {
                self.config.tabs.tab_layout = tab_layout;
                self.layout.mode = mode;
                self.config.general.sidebar_mode = mode;
                let _ = self.config.save();
                self.start_sidebar_anim();
                Task::none()
            }
            Message::SettingSidebarHoverExpand(v) => {
                self.config.sidebar.expand_on_hover = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSidebarHide(v) => {
                let next_mode = if v {
                    SidebarMode::Hidden
                } else {
                    SidebarMode::Compact
                };
                self.layout.mode = next_mode;
                self.config.general.sidebar_mode = next_mode;
                let _ = self.config.save();
                self.start_sidebar_anim();
                Task::none()
            }
            Message::SettingSidebarRight(v) => {
                self.config.sidebar.position_right = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSidebarToolBookmarks(v) => {
                self.config.sidebar.show_bookmarks = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSidebarToolHistory(v) => {
                self.config.sidebar.show_history = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSidebarToolPasswords(v) => {
                self.config.sidebar.show_passwords = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSidebarToolDownloads(v) => {
                self.config.sidebar.show_downloads = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingMinFontSize(sz) => {
                let clamped = sz.clamp(8, 28);
                self.config.appearance.min_font_size = clamped;
                crate::engine::set_min_font_size(clamped);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingPickDownloadsDir => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    let s = dir.to_string_lossy().to_string();
                    self.config.downloads.directory = s.clone();
                    set_custom_downloads_dir(&s);
                    let _ = self.config.save();
                }
                Task::none()
            }
            Message::SettingAskWhereToSave(v) => {
                self.config.downloads.ask_where_to_save = v;
                set_ask_where_to_save(v);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingClearDownloadsOnExit(v) => {
                self.config.downloads.clear_on_exit = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingOpenPdfInternally(v) => {
                self.config.downloads.open_pdf_internally = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingMaxActiveTabs(n) => {
                let clamped = n.clamp(1, 32);
                self.config.performance.max_active_tabs = clamped;
                self.tabs.max_active_tabs = clamped;
                let _ = self.tabs.enforce_hibernation_limit();
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingHibernateAfterMinutes(m) => {
                self.config.performance.hibernate_after_minutes = m.min(240);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingKeepAudioAwake(v) => {
                self.config.performance.keep_audio_awake = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingKeepPinnedAwake(v) => {
                self.config.performance.keep_pinned_awake = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingHardwareAcceleration(v) => {
                self.config.performance.hardware_acceleration = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSmoothScrolling(v) => {
                self.config.performance.smooth_scrolling = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingHibernateInactiveNow => {
                let active_id = self.tabs.active_tab_id;
                let split_id = self.split_tab_id;
                let keep_audio = self.config.performance.keep_audio_awake;
                let keep_pinned = self.config.performance.keep_pinned_awake;
                let mut count = 0usize;
                for tab in self.tabs.tabs.iter_mut() {
                    if !tab.is_sleeping()
                        && Some(tab.id) != active_id
                        && Some(tab.id) != split_id
                        && !(tab.is_audio_playing && keep_audio)
                        && !(tab.is_pinned && keep_pinned)
                    {
                        tab.detach_webview();
                        count += 1;
                    }
                }
                self.settings_status_toast = Some(if count == 0 {
                    "No eligible background tabs to hibernate.".to_string()
                } else {
                    format!("Hibernated {} inactive tab(s) to 0 MB RAM.", count)
                });
                Task::none()
            }
            Message::SettingSwitchToNewTab(v) => {
                self.config.tabs.switch_to_new_tab = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingOpenNextToActive(v) => {
                self.config.tabs.open_next_to_active = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingCtrlTabMru(v) => {
                self.config.tabs.ctrl_tab_mru = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingMiddleClickClose(v) => {
                self.config.tabs.middle_click_close = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingConfirmCloseMultiple(v) => {
                self.config.tabs.confirm_close_multiple = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingConfirmQuit(v) => {
                self.config.tabs.confirm_quit = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingMuteInactiveTabs(v) => {
                self.config.tabs.mute_inactive_tabs = v;
                let active_id = self.tabs.active_tab_id;
                for t in &mut self.tabs.tabs {
                    if v {
                        let mute = Some(t.id) != active_id;
                        t.is_muted = mute;
                        if let Some(ref wv) = t.webview {
                            wv.set_audio_muted(mute);
                        }
                    } else if t.is_muted {
                        t.is_muted = false;
                        if let Some(ref wv) = t.webview {
                            wv.set_audio_muted(false);
                        }
                    }
                }
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingTabHoverPreview(v) => {
                self.config.tabs.show_tab_hover_preview = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingKbPaletteChanged(v) => {
                self.settings_kb_palette = v;
                Task::none()
            }
            Message::SettingKbNewTabChanged(v) => {
                self.settings_kb_new_tab = v;
                Task::none()
            }
            Message::SettingKbCloseTabChanged(v) => {
                self.settings_kb_close_tab = v;
                Task::none()
            }
            Message::SettingKbSidebarChanged(v) => {
                self.settings_kb_sidebar = v;
                Task::none()
            }
            Message::SettingSaveKeybindings => {
                self.config.keybindings.command_palette = self.settings_kb_palette.trim().to_string();
                self.config.keybindings.new_tab = self.settings_kb_new_tab.trim().to_string();
                self.config.keybindings.close_tab = self.settings_kb_close_tab.trim().to_string();
                self.config.keybindings.toggle_sidebar = self.settings_kb_sidebar.trim().to_string();
                let _ = self.config.save();
                self.settings_status_toast = Some("Custom keybindings saved.".to_string());
                Task::none()
            }
            Message::ConfirmQuitNow => {
                self.pending_confirm_quit = false;
                if self.config.privacy.clear_cookies_on_close {
                    crate::engine::clear_all_cookies();
                }
                if self.config.downloads.clear_on_exit {
                    self.downloads.clear_completed();
                }
                self.save_session();
                if let Some(wid) = self.window_id {
                    return window::close(wid);
                }
                iced::exit()
            }
            Message::DismissConfirmQuit => {
                self.pending_confirm_quit = false;
                Task::none()
            }
            Message::ConfirmCloseOthersNow(keep_id) => {
                self.pending_confirm_close_others = None;
                let to_close: Vec<u64> = self
                    .tabs
                    .tabs
                    .iter()
                    .filter(|t| t.id != keep_id && !t.is_pinned)
                    .map(|t| t.id)
                    .collect();
                for tid in to_close {
                    if self.split_tab_id == Some(tid) {
                        self.split_tab_id = None;
                    }
                    let _ = self.tabs.close_tab(tid);
                }
                let _ = self.tabs.switch_to_tab(keep_id);
                self.ensure_active_webview();
                self.save_session();
                Task::none()
            }
            Message::DismissConfirmCloseOthers => {
                self.pending_confirm_close_others = None;
                Task::none()
            }
            Message::ToggleDevTools => {
                self.web_ctx_menu = None;
                self.app_menu_open = false;
                if self.devtools_open {
                    self.devtools_open = false;
                    self.devtools_focused = false;
                    self.sync_viewport_after_layout_change();
                } else {
                    self.open_devtools_for_active_tab(None);
                }
                Task::none()
            }
            Message::InspectElementAt(x, y) => {
                self.web_ctx_menu = None;
                self.app_menu_open = false;
                self.open_devtools_for_active_tab(Some((x, y)));
                Task::none()
            }
            Message::ToggleDevToolsDock => {
                self.devtools_bottom = !self.devtools_bottom;
                self.config.general.devtools_bottom = self.devtools_bottom;
                let _ = self.config.save();
                let (pane_w, pane_h) = self.devtools_pane_dims();
                let (dt_w, dt_h) = if self.devtools_bottom {
                    (
                        (self.window_width - self.sidebar_width).max(320.0) as i32,
                        (pane_h - 28.0).max(150.0) as i32,
                    )
                } else {
                    (
                        pane_w as i32,
                        (self.window_height - 76.0).max(240.0) as i32,
                    )
                };
                self.devtools_size = (dt_w, dt_h);
                if let Some(ref wv) = self.devtools_webview {
                    wv.resize(dt_w, dt_h);
                }
                self.sync_viewport_after_layout_change();
                Task::none()
            }
            Message::StartSidebarResize => {
                self.resizing_sidebar = true;
                self.sidebar_anim = None;
                Task::none()
            }
            Message::StartDevToolsResize => {
                self.resizing_devtools = true;
                Task::none()
            }
            Message::DevToolsViewport(inp) => {
                let mods = self.cef_modifiers();
                match inp {
                    ViewportInput::Resize(w, h) => {
                        if self.devtools_size != (w, h) {
                            self.devtools_size = (w, h);
                            if let Some(ref wv) = self.devtools_webview {
                                wv.resize(w, h);
                            }
                        }
                    }
                    ViewportInput::MouseMove { x, y, leave } => {
                        if let Some(ref wv) = self.devtools_webview {
                            wv.send_mouse_move(x, y, mods, leave);
                        }
                    }
                    ViewportInput::MouseButton {
                        x,
                        y,
                        button,
                        pressed,
                    } => {
                        if pressed {
                            self.devtools_focused = true;
                            self.viewport_focused = false;
                            self.split_focused = false;
                        }
                        if let Some(ref wv) = self.devtools_webview {
                            wv.send_mouse_click(x, y, button, !pressed, 1, mods);
                            crate::engine::pump_cef_once();
                        }
                    }
                    ViewportInput::MouseWheel { x, y, dx, dy } => {
                        if let Some(ref wv) = self.devtools_webview {
                            wv.send_mouse_wheel(x, y, dx, dy, mods);
                            crate::engine::pump_cef_once();
                        }
                    }
                    ViewportInput::KeyEvent { kind, vk, ch } => {
                        if let Some(ref wv) = self.devtools_webview {
                            wv.send_key_event(kind, vk, ch, mods);
                        }
                    }
                    ViewportInput::NavigateBack | ViewportInput::NavigateForward => {}
                }
                Task::none()
            }
            Message::ToggleResponsiveMode => {
                self.app_menu_open = false;
                self.responsive_mode = !self.responsive_mode;
                if self.responsive_mode {
                    let (rw, rh) = self.responsive_size;
                    if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                        wv.resize(rw, rh);
                    }
                } else {
                    let (w, h) = self.viewport_size;
                    if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                        wv.resize(w, h);
                    }
                }
                Task::none()
            }
            Message::SetResponsiveSize(w, h) => {
                self.responsive_size = (w.clamp(240, 2560), h.clamp(320, 2560));
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.resize(self.responsive_size.0, self.responsive_size.1);
                }
                Task::none()
            }
            Message::RotateResponsive => {
                let (w, h) = self.responsive_size;
                self.responsive_size = (h, w);
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.resize(self.responsive_size.0, self.responsive_size.1);
                }
                Task::none()
            }
            Message::OpenBookmarkFolderMenu(folder) => {
                self.open_folder_menu = if self.open_folder_menu.as_deref() == Some(&folder) {
                    None
                } else {
                    Some(folder)
                };
                Task::none()
            }
            Message::OpenBookmarkFolderInTabs(folder) => {
                self.open_folder_menu = None;
                let urls = self.bookmarks.all_urls_in_folder_recursive(&folder);
                for u in urls {
                    self.open_tab_with_url(&u);
                }
                Task::none()
            }
            Message::NewTab => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.tab_menu_id = None;
                let target = if self.config.general.new_tab_url.trim().is_empty() {
                    "shoclaw://start".to_string()
                } else {
                    self.config.general.new_tab_url.clone()
                };
                self.open_tab_with_url(&target);
                self.url_focused = true;
                text_input::focus(self.url_input_id.clone())
            }
            Message::SwitchTab(id) => {
                self.tab_menu_id = None;
                self.app_menu_open = false;
                self.suggest_open = false;
                self.engine_picker_open = false;
                self.bookmark_popover_open = false;
                if self.split_tab_id == Some(id) {
                    self.split_tab_id = None;
                }
                let (switched, _) = self.tabs.switch_to_tab(id);
                if switched {
                    if self.config.tabs.mute_inactive_tabs {
                        for t in &mut self.tabs.tabs {
                            let mute = t.id != id;
                            t.is_muted = mute;
                            if let Some(ref wv) = t.webview {
                                wv.set_audio_muted(mute);
                            }
                        }
                    }
                    let url = self
                        .tabs
                        .active_tab()
                        .map(|t| t.url.clone())
                        .unwrap_or_default();
                    self.url_input = format_display_url(&url);
                    self.viewport_focused = !is_internal_page(&url);
                    self.split_focused = false;
                    self.ensure_active_webview();
                    if self.devtools_open {
                        self.open_devtools_for_active_tab(None);
                    }
                }
                Task::none()
            }
            Message::CloseTab(id) => {
                if let Some(t) = self.tabs.get_tab(id) {
                    if !is_internal_page(&t.url) && !t.url.is_empty() {
                        self.closed_tabs.push(t.url.clone());
                        if self.closed_tabs.len() > 25 {
                            self.closed_tabs.remove(0);
                        }
                    }
                }
                self.tab_menu_id = None;
                if self.split_tab_id == Some(id) {
                    self.split_tab_id = None;
                }
                if self.devtools_target_tab == Some(id) {
                    if let Some(dt) = self.devtools_webview.take() {
                        dt.close_now();
                    }
                    self.devtools_target_tab = None;
                }
                let _ = self.tabs.close_tab(id);
                if self.tabs.tab_count() == 0 {
                    self.save_session();
                    if let Some(wid) = self.window_id {
                        return window::close(wid);
                    }
                    return iced::exit();
                }
                if let Some(t) = self.tabs.active_tab() {
                    self.url_input = format_display_url(&t.url);
                    self.viewport_focused = !is_internal_page(&t.url);
                }
                self.ensure_active_webview();
                self.save_session();
                Task::none()
            }
            Message::CloseOtherTabs(keep_id) => {
                self.tab_menu_id = None;
                let to_close: Vec<u64> = self
                    .tabs
                    .tabs
                    .iter()
                    .filter(|t| t.id != keep_id && !t.is_pinned)
                    .map(|t| t.id)
                    .collect();
                if self.config.tabs.confirm_close_multiple && to_close.len() > 1 {
                    self.pending_confirm_close_others = Some(keep_id);
                    return Task::none();
                }
                for tid in to_close {
                    if self.split_tab_id == Some(tid) {
                        self.split_tab_id = None;
                    }
                    let _ = self.tabs.close_tab(tid);
                }
                let _ = self.tabs.switch_to_tab(keep_id);
                self.ensure_active_webview();
                self.save_session();
                Task::none()
            }
            Message::ReloadTab(id) => {
                self.tab_menu_id = None;
                if let Some(wv) = self.tabs.get_tab(id).and_then(|t| t.webview.as_ref()) {
                    wv.reload();
                }
                Task::none()
            }
            Message::DuplicateTab(id) => {
                self.tab_menu_id = None;
                if let Some(url) = self.tabs.get_tab(id).map(|t| t.url.clone()) {
                    self.open_tab_with_url(&url);
                }
                Task::none()
            }
            Message::TogglePinTab(id) => {
                self.tab_menu_id = None;
                if let Some(tab) = self.tabs.get_tab_mut(id) {
                    tab.is_pinned = !tab.is_pinned;
                }
                self.save_session();
                Task::none()
            }
            Message::ToggleMuteTab(id) => {
                self.tab_menu_id = None;
                if let Some(tab) = self.tabs.get_tab_mut(id) {
                    tab.is_muted = !tab.is_muted;
                    let muted = tab.is_muted;
                    if let Some(ref wv) = tab.webview {
                        wv.set_audio_muted(muted);
                    }
                }
                Task::none()
            }
            Message::SleepTab(id) => {
                self.tab_menu_id = None;
                if self.tabs.active_tab_id != Some(id) && self.split_tab_id != Some(id) {
                    if let Some(tab) = self.tabs.get_tab_mut(id) {
                        tab.detach_webview();
                    }
                }
                Task::none()
            }
            Message::MoveTabUp(id) => {
                self.tab_menu_id = None;
                if let Some(idx) = self.tabs.tabs.iter().position(|t| t.id == id) {
                    if idx > 0 {
                        let target_id = self.tabs.tabs[idx - 1].id;
                        self.tabs.reorder_tab(id, target_id, false);
                    }
                }
                Task::none()
            }
            Message::MoveTabDown(id) => {
                self.tab_menu_id = None;
                if let Some(idx) = self.tabs.tabs.iter().position(|t| t.id == id) {
                    if idx + 1 < self.tabs.tabs.len() {
                        let target_id = self.tabs.tabs[idx + 1].id;
                        self.tabs.reorder_tab(id, target_id, true);
                    }
                }
                Task::none()
            }
            Message::OpenTabMenu(id) => {
                self.tab_menu_id = if self.tab_menu_id == Some(id) {
                    None
                } else {
                    self.popover_anim = Some(Instant::now());
                    Some(id)
                };
                Task::none()
            }
            Message::HoverTab(id) => {
                if id != self.hovered_tab {
                    self.hovered_tab_since = id.map(|_| Instant::now());
                }
                self.hovered_tab = id;
                if let Some(tid) = id {
                    if self.config.tabs.show_tab_hover_preview {
                        let same = self
                            .hovered_tab_thumb
                            .as_ref()
                            .map(|(old, _)| *old == tid)
                            .unwrap_or(false);
                        if !same {
                            self.hovered_tab_thumb = self
                                .tabs
                                .get_tab(tid)
                                .and_then(|t| t.webview.as_ref())
                                .and_then(|wv| make_tab_thumbnail(&wv.frame_buffer()))
                                .map(|h| (tid, h));
                        }
                    }
                } else {
                    self.hovered_tab_thumb = None;
                }
                Task::none()
            }
            Message::CloseOverlays => {
                self.url_focused = false;
                self.url_selected_all = false;
                self.tab_menu_id = None;
                self.engine_picker_open = false;
                self.site_shield_open = false;
                self.site_perms_open = false;
                self.translate_open = false;
                self.bookmark_popover_open = false;
                if self.downloads_popover_open {
                    self.dl_pop_anim = Some((Instant::now(), false));
                }
                self.download_menu_id = None;
                self.web_ctx_menu = None;
                self.chrome_ctx_menu = None;
                self.shortcut_menu_idx = None;
                self.adding_shortcut = false;
                self.editing_shortcut_idx = None;
                self.open_folder_menu = None;
                self.app_menu_open = false;
                self.suggest_open = false;
                Task::none()
            }
            Message::ToggleSidebar => {
                self.tab_menu_id = None;
                if self.config.tabs.tab_layout == TabLayout::Horizontal {
                    self.layout.mode = match self.layout.mode {
                        SidebarMode::Hidden => SidebarMode::Compact,
                        _ => SidebarMode::Hidden,
                    };
                } else {
                    self.layout.toggle_mode();
                }
                self.config.general.sidebar_mode = self.layout.mode;
                let _ = self.config.save();
                self.start_sidebar_anim();
                Task::none()
            }
            Message::ToggleTabLayout => {
                self.chrome_ctx_menu = None;
                self.tab_menu_id = None;
                self.config.tabs.tab_layout = match self.config.tabs.tab_layout {
                    TabLayout::Vertical => TabLayout::Horizontal,
                    TabLayout::Horizontal => TabLayout::Vertical,
                };
                let _ = self.config.save();
                self.start_sidebar_anim();
                Task::none()
            }
            Message::ToggleSidebarSide => {
                self.config.sidebar.position_right = !self.config.sidebar.position_right;
                let _ = self.config.save();
                Task::none()
            }
            Message::OpenInSplitView(id) => {
                self.tab_menu_id = None;
                if self.tabs.active_tab_id != Some(id) {
                    self.split_tab_id = Some(id);
                    let sz = self.split_viewport_size;
                    self.ensure_tab_webview(id, sz);
                }
                Task::none()
            }
            Message::ToggleSplitView => {
                self.app_menu_open = false;
                if self.split_tab_id.is_some() {
                    self.split_tab_id = None;
                } else if let Some(other) = self
                    .tabs
                    .tabs
                    .iter()
                    .find(|t| Some(t.id) != self.tabs.active_tab_id)
                    .map(|t| t.id)
                {
                    self.split_tab_id = Some(other);
                    let sz = self.split_viewport_size;
                    self.ensure_tab_webview(other, sz);
                }
                Task::none()
            }
            Message::SwapSplitPanes => {
                if let (Some(active), Some(split)) = (self.tabs.active_tab_id, self.split_tab_id) {
                    self.split_tab_id = Some(active);
                    let _ = self.tabs.switch_to_tab(split);
                    if let Some(t) = self.tabs.active_tab() {
                        self.url_input = format_display_url(&t.url);
                    }
                }
                Task::none()
            }
            Message::CloseSplitView => {
                self.split_tab_id = None;
                self.split_focused = false;
                Task::none()
            }
            Message::GoBack => {
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.go_back();
                }
                Task::none()
            }
            Message::GoForward => {
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.go_forward();
                }
                Task::none()
            }
            Message::StopOrReload => {
                self.chrome_ctx_menu = None;
                if let Some(tab) = self.tabs.active_tab() {
                    if let Some(ref wv) = tab.webview {
                        if tab.is_loading {
                            wv.stop_load();
                        } else {
                            wv.reload();
                        }
                    }
                }
                Task::none()
            }
            Message::Viewport(inp) => {
                let mods = self.cef_modifiers();
                match inp {
                    ViewportInput::Resize(w, h) => {
                        if self.viewport_size != (w, h) {
                            self.viewport_size = (w, h);
                            if self.sidebar_anim.is_none() && self.drawer_anim.is_none() {
                                self.pending_resize = Some((Instant::now(), w, h));
                            }
                        }
                    }
                    ViewportInput::MouseMove { x, y, leave } => {
                        if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                            wv.send_mouse_move(x, y, mods, leave);
                        }
                    }
                    ViewportInput::MouseButton {
                        x,
                        y,
                        button,
                        pressed,
                    } => {
                        if pressed {
                            self.url_focused = false;
                            self.tab_menu_id = None;
                            self.suggest_open = false;
                            self.engine_picker_open = false;
                            self.bookmark_popover_open = false;
                            self.chrome_ctx_menu = None;
                            self.viewport_focused = true;
                            self.split_focused = false;
                        }
                        if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                            wv.send_mouse_click(x, y, button, !pressed, 1, mods);
                        }
                    }
                    ViewportInput::MouseWheel { x, y, dx, dy } => {
                        if self.modifiers.control() {
                            if dy > 0 {
                                return self.update(Message::ZoomIn);
                            } else if dy < 0 {
                                return self.update(Message::ZoomOut);
                            }
                        } else if let Some(wv) =
                            self.tabs.active_tab().and_then(|t| t.webview.as_ref())
                        {
                            wv.send_mouse_wheel(x, y, dx, dy, mods);
                            crate::engine::pump_cef_once();
                        }
                    }
                    ViewportInput::NavigateBack => {
                        if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                            wv.go_back();
                        }
                    }
                    ViewportInput::NavigateForward => {
                        if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                            wv.go_forward();
                        }
                    }
                    ViewportInput::KeyEvent { kind, vk, ch } => {
                        if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                            wv.send_key_event(kind, vk, ch, mods);
                        }
                    }
                }
                Task::none()
            }
            Message::SplitViewport(inp) => {
                let mods = self.cef_modifiers();
                let Some(sid) = self.split_tab_id else {
                    return Task::none();
                };
                match inp {
                    ViewportInput::Resize(w, h) => {
                        if self.split_viewport_size != (w, h) {
                            self.split_viewport_size = (w, h);
                            self.pending_split_resize = Some((Instant::now(), w, h));
                        }
                    }
                    ViewportInput::MouseMove { x, y, leave } => {
                        if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                            wv.send_mouse_move(x, y, mods, leave);
                        }
                    }
                    ViewportInput::MouseButton {
                        x,
                        y,
                        button,
                        pressed,
                    } => {
                        if pressed {
                            self.url_focused = false;
                            self.tab_menu_id = None;
                            self.split_focused = true;
                            self.viewport_focused = false;
                        }
                        if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                            wv.send_mouse_click(x, y, button, !pressed, 1, mods);
                        }
                    }
                    ViewportInput::MouseWheel { x, y, dx, dy } => {
                        if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                            wv.send_mouse_wheel(x, y, dx, dy, mods);
                            crate::engine::pump_cef_once();
                        }
                    }
                    ViewportInput::NavigateBack => {
                        if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                            wv.go_back();
                        }
                    }
                    ViewportInput::NavigateForward => {
                        if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                            wv.go_forward();
                        }
                    }
                    ViewportInput::KeyEvent { kind, vk, ch } => {
                        if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                            wv.send_key_event(kind, vk, ch, mods);
                        }
                    }
                }
                Task::none()
            }
            Message::DragWindow => {
                if let Some(wid) = self.window_id {
                    return window::drag(wid);
                }
                Task::none()
            }
            Message::MinimizeWindow => {
                if let Some(wid) = self.window_id {
                    return window::minimize(wid, true);
                }
                Task::none()
            }
            Message::ToggleMaximizeWindow => {
                if let Some(wid) = self.window_id {
                    return window::toggle_maximize(wid);
                }
                Task::none()
            }
            Message::CloseWindow => {
                self.app_menu_open = false;
                if self.config.tabs.confirm_quit && self.tabs.tab_count() > 1 {
                    self.pending_confirm_quit = true;
                    return Task::none();
                }
                if self.config.privacy.clear_cookies_on_close {
                    crate::engine::clear_all_cookies();
                }
                if self.config.downloads.clear_on_exit {
                    self.downloads.clear_completed();
                }
                self.save_session();
                if let Some(wid) = self.window_id {
                    return window::close(wid);
                }
                iced::exit()
            }
        }
    }

    pub(super) fn ui_accent(&self) -> Color {
        icons::parse_hex_color(&self.config.appearance.accent_color)
    }

    pub(super) fn ui_accent_soft(&self) -> Color {
        let c = self.ui_accent();
        Color::from_rgba(c.r, c.g, c.b, 0.16)
    }

    pub(super) fn themed_toggler_style(
        accent: Color,
    ) -> impl Fn(&iced::Theme, iced::widget::toggler::Status) -> iced::widget::toggler::Style {
        move |_, status| match status {
            iced::widget::toggler::Status::Active { is_toggled }
            | iced::widget::toggler::Status::Hovered { is_toggled } => {
                let hovered = matches!(status, iced::widget::toggler::Status::Hovered { .. });
                let on_bg = if hovered {
                    Color::from_rgb(
                        (accent.r + 0.08).min(1.0),
                        (accent.g + 0.08).min(1.0),
                        (accent.b + 0.08).min(1.0),
                    )
                } else {
                    accent
                };
                iced::widget::toggler::Style {
                    background: if is_toggled {
                        on_bg
                    } else if hovered {
                        Color::from_rgb8(0x2a, 0x2f, 0x3d)
                    } else {
                        Color::from_rgb8(0x1f, 0x23, 0x2f)
                    },
                    background_border_width: 1.0,
                    background_border_color: if is_toggled {
                        on_bg
                    } else {
                        Color::from_rgb8(0x36, 0x3c, 0x4e)
                    },
                    foreground: if is_toggled {
                        Color::WHITE
                    } else {
                        Color::from_rgb8(0x8c, 0x92, 0xa4)
                    },
                    foreground_border_width: 0.0,
                    foreground_border_color: Color::TRANSPARENT,
                }
            }
            iced::widget::toggler::Status::Disabled => iced::widget::toggler::Style {
                background: Color::from_rgb8(0x18, 0x1b, 0x24),
                background_border_width: 1.0,
                background_border_color: Color::from_rgb8(0x24, 0x28, 0x34),
                foreground: Color::from_rgb8(0x52, 0x56, 0x66),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
            },
        }
    }

    pub(super) fn themed_checkbox_style(
        accent: Color,
    ) -> impl Fn(&iced::Theme, iced::widget::checkbox::Status) -> iced::widget::checkbox::Style {
        move |_, status| match status {
            iced::widget::checkbox::Status::Active { is_checked }
            | iced::widget::checkbox::Status::Hovered { is_checked } => {
                let hovered = matches!(status, iced::widget::checkbox::Status::Hovered { .. });
                iced::widget::checkbox::Style {
                    background: Background::Color(if is_checked {
                        accent
                    } else if hovered {
                        Color::from_rgb8(0x1d, 0x21, 0x2c)
                    } else {
                        Color::from_rgb8(0x13, 0x16, 0x1f)
                    }),
                    icon_color: Color::BLACK,
                    border: Border {
                        color: if is_checked {
                            accent
                        } else if hovered {
                            accent
                        } else {
                            Color::from_rgb8(0x38, 0x3f, 0x52)
                        },
                        width: 1.4,
                        radius: 4.5.into(),
                    },
                    text_color: Some(TEXT_PRIMARY),
                }
            }
            iced::widget::checkbox::Status::Disabled { is_checked } => {
                iced::widget::checkbox::Style {
                    background: Background::Color(if is_checked {
                        Color::from_rgb8(0x45, 0x49, 0x58)
                    } else {
                        Color::from_rgb8(0x14, 0x17, 0x20)
                    }),
                    icon_color: TEXT_MUTED,
                    border: Border {
                        color: Color::from_rgb8(0x28, 0x2c, 0x38),
                        width: 1.2,
                        radius: 4.5.into(),
                    },
                    text_color: Some(TEXT_MUTED),
                }
            }
        }
    }

    pub(super) fn themed_radio_style(
        accent: Color,
    ) -> impl Fn(&iced::Theme, iced::widget::radio::Status) -> iced::widget::radio::Style {
        move |_, status| match status {
            iced::widget::radio::Status::Active { is_selected }
            | iced::widget::radio::Status::Hovered { is_selected } => {
                let hovered = matches!(status, iced::widget::radio::Status::Hovered { .. });
                iced::widget::radio::Style {
                    background: Background::Color(if hovered {
                        Color::from_rgb8(0x1b, 0x1f, 0x2b)
                    } else {
                        Color::from_rgb8(0x13, 0x16, 0x1f)
                    }),
                    dot_color: accent,
                    border_width: if is_selected { 1.6 } else { 1.4 },
                    border_color: if is_selected || hovered {
                        accent
                    } else {
                        Color::from_rgb8(0x38, 0x3f, 0x52)
                    },
                    text_color: Some(TEXT_PRIMARY),
                }
            }
        }
    }

    pub(super) fn themed_accent_btn_style(
        base: Color,
        status: button::Status,
        radius: f32,
    ) -> button::Style {
        let hover = Color::from_rgb(
            (base.r + 0.10).min(1.0),
            (base.g + 0.10).min(1.0),
            (base.b + 0.08).min(1.0),
        );
        let pressed = Color::from_rgb(
            (base.r * 0.85).max(0.0),
            (base.g * 0.85).max(0.0),
            (base.b * 0.85).max(0.0),
        );
        let (bg, border_color, border_w) = match status {
            button::Status::Hovered => (hover, Color::from_rgba(1.0, 1.0, 1.0, 0.45), 1.0),
            button::Status::Pressed => (pressed, Color::from_rgba(0.0, 0.0, 0.0, 0.35), 1.0),
            _ => (base, Color::TRANSPARENT, 0.0),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border_color,
                width: border_w,
                radius: radius.into(),
            },
            ..button::Style::default()
        }
    }

    pub(super) fn accent_btn_style(status: button::Status, radius: f32) -> button::Style {
        let (bg, border_color, border_w) = match status {
            button::Status::Hovered => (
                Color::from_rgb8(0xff, 0x8c, 0x2b),
                Color::from_rgb8(0xfd, 0xba, 0x74),
                1.0,
            ),
            button::Status::Pressed => (
                Color::from_rgb8(0xea, 0x58, 0x0c),
                Color::from_rgb8(0xc2, 0x41, 0x0c),
                1.0,
            ),
            _ => (ACCENT, Color::TRANSPARENT, 0.0),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border_color,
                width: border_w,
                radius: radius.into(),
            },
            ..button::Style::default()
        }
    }

    pub(super) fn svg_btn<'a>(
        handle: image::Handle,
        size: f32,
        msg: Message,
        enabled: bool,
    ) -> Element<'a, Message> {
        let icon_sz = (size / 2.0).round() * 2.0; // Always even integer for exact pixel alignment
        let icon = image(handle)
            .width(Length::Fixed(icon_sz))
            .height(Length::Fixed(icon_sz));
        let mut b = button(
            container(icon)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .padding(0)
        .width(Length::Fixed(30.0))
        .height(Length::Fixed(28.0))
        .style(move |_theme, status| {
            let bg = match status {
                button::Status::Hovered if enabled => Some(Background::Color(ACCENT_SOFT)),
                _ => None,
            };
            button::Style {
                background: bg,
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        });
        if enabled {
            b = b.on_press(msg);
        }
        b.into()
    }

    pub(super) fn tab_visual<'a>(&self, url: &str, is_loading: bool, size: f32) -> Element<'a, Message> {
        if is_loading && !is_internal_page(url) {
            return LoadingSpinner::view(size);
        }
        if is_internal_page(url) {
            let icon_opt = match url {
                "shoclaw://downloads" => Some(self.icons.download.clone()),
                "shoclaw://settings" => Some(self.icons.settings.clone()),
                "shoclaw://history" => Some(self.icons.history.clone()),
                "shoclaw://bookmarks" => Some(self.icons.star.clone()),
                "shoclaw://passwords" => Some(self.icons.key.clone()),
                _ => None,
            };
            if let Some(h) = icon_opt {
                return image(h).width(size).height(size).into();
            }
            return image(self.logo_tab_handle.clone())
                .width(size)
                .height(size)
                .into();
        }
        if let Some(handle) = self.favicons.get_cached_handle(url) {
            return image(handle)
                .width(size)
                .height(size)
                .into();
        }
        image(self.icons.globe.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into()
    }

    pub(super) fn engine_visual<'a>(&self, template: &str, size: f32) -> Element<'a, Message> {
        let lower = template.to_lowercase();
        let cached = if lower.contains("google.") {
            Some(self.icons.eng_google.clone())
        } else if lower.contains("duckduckgo.") {
            Some(self.icons.eng_ddg.clone())
        } else if lower.contains("bing.") {
            Some(self.icons.eng_bing.clone())
        } else if lower.contains("brave.") {
            Some(self.icons.eng_brave.clone())
        } else if lower.contains("perplexity.") {
            Some(self.icons.eng_perplexity.clone())
        } else if lower.contains("wikipedia.") {
            Some(self.icons.eng_wikipedia.clone())
        } else {
            None
        };
        if let Some(h) = cached {
            return image(h)
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .into();
        }
        if let Some(h) = self.favicons.get_cached_handle(template) {
            return image(h).width(size).height(size).into();
        }
        image(self.icons.search.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into()
    }

    fn view_horizontal_tabbar(&self) -> Element<'_, Message> {
        let active_id = self.tabs.active_tab_id;
        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let dragged_tid = if self.drag_active {
            self.dragging_tab.map(|(id, _, _)| id)
        } else {
            None
        };
        let reg_w = self.horiz_regular_tab_width();
        let mut tabs_row = row![].spacing(4).align_y(Alignment::Center);

        for tab in self.tabs.tabs.iter().filter(|t| t.is_pinned) {
            let is_active = active_id == Some(tab.id);
            let tid = tab.id;
            let pill: Element<'_, Message> = if dragged_tid == Some(tid) {
                container(Space::new(Length::Fixed(34.0), Length::Fixed(30.0)))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.07,
                        ))),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    })
                    .into()
            } else {
                mouse_area(
                    button(
                        container(self.tab_visual(&tab.url, tab.is_loading, 16.0))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .center_x(Length::Fill)
                            .center_y(Length::Fill),
                    )
                    .on_press(Message::SwitchTab(tid))
                    .padding(0)
                    .width(Length::Fixed(34.0))
                    .height(Length::Fixed(30.0))
                    .style(move |_theme, status| button::Style {
                        background: if is_active {
                            Some(Background::Color(Color::from_rgb8(0x17, 0x1c, 0x28)))
                        } else if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(accent_soft))
                        } else {
                            None
                        },
                        border: Border {
                            color: if is_active { accent } else { Color::TRANSPARENT },
                            width: if is_active { 1.2 } else { 0.0 },
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }),
                )
                .on_enter(Message::HoverTab(Some(tid)))
                .on_exit(Message::HoverTab(None))
                .on_right_press(Message::OpenTabMenu(tid))
                .into()
            };
            tabs_row = tabs_row.push(pill);
        }

        for tab in self.tabs.tabs.iter().filter(|t| !t.is_pinned) {
            let is_active = active_id == Some(tab.id);
            let is_hovered = self.hovered_tab == Some(tab.id);
            let tid = tab.id;
            if dragged_tid == Some(tid) {
                let slot = container(Space::new(Length::Fixed(reg_w), Length::Fixed(30.0)))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.07,
                        ))),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    });
                tabs_row = tabs_row.push(slot);
                continue;
            }
            let max_chars = ((reg_w - 58.0) / 6.8).floor().clamp(6.0, 20.0) as usize;
            let short = if tab.title.chars().count() > max_chars {
                format!(
                    "{}…",
                    tab.title
                        .chars()
                        .take(max_chars.saturating_sub(1))
                        .collect::<String>()
                )
            } else {
                tab.title.clone()
            };

            let mut inner = row![
                self.tab_visual(&tab.url, tab.is_loading, 15.0),
                text(short)
                    .size(12)
                    .color(if tab.state == TabState::Sleeping {
                        TEXT_MUTED
                    } else {
                        TEXT_PRIMARY
                    })
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            if tab.is_audio_playing || tab.is_muted {
                inner = inner.push(Self::svg_btn(
                    if tab.is_muted {
                        self.icons.volume_muted.clone()
                    } else {
                        self.icons.volume.clone()
                    },
                    12.0,
                    Message::ToggleMuteTab(tid),
                    true,
                ));
            }

            let tab_click = button(inner)
                .on_press(Message::SwitchTab(tid))
                .padding([5, 6])
                .width(Length::Fill)
                .style(|_, _| button::Style {
                    background: None,
                    ..button::Style::default()
                });

            let mut pill_content = row![tab_click].spacing(2).align_y(Alignment::Center);
            if is_active || is_hovered {
                pill_content = pill_content.push(
                    button(
                        image(self.icons.close_tab.clone())
                            .width(Length::Fixed(11.0))
                            .height(Length::Fixed(11.0)),
                    )
                    .on_press(Message::CloseTab(tid))
                    .padding([4, 5])
                    .style(move |_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(accent_soft))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 6.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                );
            }

            let mut pill_ma = mouse_area(
                container(pill_content)
                    .width(Length::Fixed(reg_w))
                    .height(Length::Fixed(30.0))
                    .padding([1, 4])
                    .center_y(Length::Fixed(30.0))
                    .style(move |_| container::Style {
                        background: if is_active {
                            Some(Background::Color(Color::from_rgb8(0x17, 0x1c, 0x28)))
                        } else if is_hovered {
                            Some(Background::Color(accent_soft))
                        } else {
                            None
                        },
                        border: Border {
                            color: if is_active { accent } else { Color::TRANSPARENT },
                            width: if is_active { 1.2 } else { 0.0 },
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    }),
            )
            .on_enter(Message::HoverTab(Some(tid)))
            .on_exit(Message::HoverTab(None))
            .on_right_press(Message::OpenTabMenu(tid));
            if self.config.tabs.middle_click_close {
                pill_ma = pill_ma.on_middle_press(Message::CloseTab(tid));
            }
            let pill = pill_ma;

            tabs_row = tabs_row.push(pill);
        }

        tabs_row = tabs_row.push(
            mouse_area(Self::svg_btn(
                self.icons.plus.clone(),
                14.0,
                Message::NewTab,
                true,
            ))
            .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::NewTabBtn)),
        );

        let drag_gap = mouse_area(Space::new(Length::Fill, Length::Fixed(30.0)))
            .on_press(Message::DragWindow)
            .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::SidebarEmpty));

        let full_row = row![
            tabs_row,
            drag_gap,
            Self::svg_btn(self.icons.minimize.clone(), 13.0, Message::MinimizeWindow, true),
            Self::svg_btn(
                self.icons.maximize.clone(),
                12.0,
                Message::ToggleMaximizeWindow,
                true
            ),
            Self::svg_btn(self.icons.close.clone(), 13.0, Message::CloseWindow, true),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .padding([4, 10]);

        mouse_area(
            container(full_row)
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(BG_CHROME)),
                    ..container::Style::default()
                }),
        )
        .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::SidebarEmpty))
        .into()
    }

    fn view_topbar(&self) -> Element<'_, Message> {
        let active = self.tabs.active_tab();
        let active_url = active.map(|t| t.url.as_str()).unwrap_or("shoclaw://start");
        let is_start = is_internal_page(active_url);
        let can_back = active.map(|t| t.can_go_back).unwrap_or(false);
        let can_fwd = active.map(|t| t.can_go_forward).unwrap_or(false);
        let is_loading = active.map(|t| t.is_loading).unwrap_or(false);
        let is_bookmarked = !is_start && self.bookmarks.is_bookmarked(active_url);
        let is_horizontal = self.config.tabs.tab_layout == TabLayout::Horizontal;

        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let url_placeholder = format!(
            "Search with {} or enter address",
            self.active_search_engine_name()
        );
        let url_light_tint = Color::from_rgb(
            (accent.r + 0.35).min(1.0),
            (accent.g + 0.35).min(1.0),
            (accent.b + 0.35).min(1.0),
        );
        let url_text_color = if is_start || self.url_focused {
            TEXT_PRIMARY
        } else {
            url_light_tint
        };
        let url_input = text_input(&url_placeholder, &self.url_input)
            .id(self.url_input_id.clone())
            .on_input(Message::UrlInputChanged)
            .on_submit(Message::UrlSubmitted)
            .padding([5, 8])
            .size(13)
            .width(Length::Fill)
            .style(move |_theme, _status| text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: TEXT_MUTED,
                placeholder: TEXT_MUTED,
                value: url_text_color,
                selection: Color::from_rgb8(0x7c, 0x3a, 0x16),
            });

        let mut url_pill_row = row![].spacing(4).align_y(Alignment::Center);
        if is_start {
            let eng_btn = button(
                row![
                    self.engine_visual(&self.config.general.search_engine, 16.0),
                    image(if self.engine_picker_open {
                        self.icons.chevron_up.clone()
                    } else {
                        self.icons.chevron_down.clone()
                    })
                    .width(Length::Fixed(10.0))
                    .height(Length::Fixed(10.0)),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::ToggleEnginePicker)
            .padding([5, 10])
            .style(|_, status| button::Style {
                background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                    Color::from_rgb8(0x27, 0x20, 0x1c)
                } else {
                    Color::from_rgb8(0x1a, 0x1e, 0x27)
                })),
                border: Border {
                    radius: 999.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });
            url_pill_row = url_pill_row.push(eng_btn);
        } else {
            let host = crate::ui::favicon_cache::extract_host(active_url).unwrap_or_default();
            let shield_on =
                self.config.privacy.adblock_enabled && self.site_prefs.shield_enabled(&host);
            let blocked_n = active
                .map(|t| crate::filter::tab_blocked_count(t.id))
                .unwrap_or(0);
            let pulse_active = self
                .shield_pulse_at
                .map(|t| t.elapsed().as_secs_f32() < 0.65)
                .unwrap_or(false);
            let shield_btn: Element<'_, Message> = if shield_on && blocked_n > 0 {
                let badge_num = if blocked_n > 99 {
                    "99+".to_string()
                } else {
                    blocked_n.to_string()
                };
                button(
                    row![
                        image(self.icons.shield.clone())
                            .width(Length::Fixed(15.0))
                            .height(Length::Fixed(15.0)),
                        text(badge_num).size(10).color(accent),
                    ]
                    .spacing(3)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::ToggleSiteShieldPopover)
                .padding([3, 7])
                .style(move |_, status| button::Style {
                    background: if pulse_active || matches!(status, button::Status::Hovered) {
                        Some(Background::Color(accent_soft))
                    } else {
                        None
                    },
                    border: Border {
                        color: if pulse_active { accent } else { Color::TRANSPARENT },
                        width: if pulse_active { 1.1 } else { 0.0 },
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                })
                .into()
            } else {
                Self::svg_btn(
                    if shield_on {
                        self.icons.shield.clone()
                    } else {
                        self.icons.shield_off.clone()
                    },
                    16.0,
                    Message::ToggleSiteShieldPopover,
                    true,
                )
            };
            url_pill_row = url_pill_row
                .push(shield_btn)
                .push(Self::svg_btn(
                    self.icons.sliders.clone(),
                    16.0,
                    Message::ToggleSitePermsPopover,
                    true,
                ));
        }
        url_pill_row = url_pill_row.push(url_input);
        if !is_start {
            if self.zoom_level.abs() > 0.01 {
                let pct = (1.2_f64.powf(self.zoom_level) * 100.0).round() as i32;
                let zoom_capsule = button(text(format!("{}%", pct)).size(11.5).color(accent))
                    .on_press(Message::ZoomReset)
                    .padding([2, 8])
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(
                            status,
                            button::Status::Hovered
                        ) {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.28)
                        } else {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
                        })),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.55),
                            width: 1.2,
                            radius: 999.0.into(),
                        },
                        ..button::Style::default()
                    });
                url_pill_row = url_pill_row.push(zoom_capsule);
            }
            url_pill_row = url_pill_row
                .push(Self::svg_btn(
                    self.icons.translate.clone(),
                    16.0,
                    Message::ToggleTranslatePopover,
                    true,
                ))
                .push(Self::svg_btn(
                    if is_bookmarked {
                        self.icons.star_filled.clone()
                    } else {
                        self.icons.star.clone()
                    },
                    16.0,
                    Message::ToggleBookmarkPopover,
                    true,
                ));
        }

        if let Some(cp) = active
            .and_then(|t| t.container_id.as_deref())
            .and_then(|cid| self.config.tabs.containers.iter().find(|c| c.id == cid))
        {
            let col = icons::parse_hex_color(&cp.color_hex);
            let badge = container(
                row![
                    image(icons::icon_handle_colored(
                        icons::container_icon_svg(&cp.icon),
                        &cp.color_hex,
                        13,
                    ))
                    .width(Length::Fixed(13.0))
                    .height(Length::Fixed(13.0)),
                    text(cp.name.clone()).size(11.5).color(col),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([3, 8])
            .style(move |_| container::Style {
                border: Border {
                    color: col,
                    width: 1.0,
                    radius: 99.0.into(),
                },
                ..container::Style::default()
            });
            url_pill_row = url_pill_row.push(badge);
        }

        let url_focused = self.url_focused;
        let url_pill = mouse_area(
            container(url_pill_row)
                .padding([1, 8])
                .width(Length::FillPortion(3))
                .style(move |_| container::Style {
                    background: if url_focused {
                        Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.08,
                        )))
                    } else if is_horizontal {
                        Some(Background::Color(Color::from_rgb8(0x0c, 0x0f, 0x17)))
                    } else {
                        None
                    },
                    border: Border {
                        color: if url_focused {
                            accent
                        } else {
                            Color::TRANSPARENT
                        },
                        width: if url_focused { 1.4 } else { 0.0 },
                        radius: 999.0.into(),
                    },
                    ..container::Style::default()
                }),
        )
        .on_press(Message::UrlBarFocused)
        .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::UrlBar));

        let drag_spacer_l = mouse_area(Space::new(Length::FillPortion(1), Length::Fixed(30.0)))
            .on_press(Message::DragWindow)
            .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::Topbar));
        let drag_spacer_r = mouse_area(Space::new(Length::FillPortion(1), Length::Fixed(30.0)))
            .on_press(Message::DragWindow)
            .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::Topbar));

        let dl_active_entries: Vec<_> = self
            .downloads
            .entries
            .iter()
            .filter(|d| d.status == crate::storage::DownloadStatus::InProgress)
            .collect();
        let dl_anim_state = if let Some(started) = self.dl_anim_started_at {
            let elapsed = started.elapsed().as_secs_f32();
            if elapsed < 0.45 {
                Some(crate::ui::loading::DownloadIconAnim::DropIn(elapsed / 0.45))
            } else if !dl_active_entries.is_empty() {
                let total: u64 = dl_active_entries.iter().map(|d| d.total_bytes).sum();
                let recv: u64 = dl_active_entries.iter().map(|d| d.received_bytes).sum();
                let frac = if total > 0 {
                    Some((recv as f32 / total as f32).clamp(0.0, 1.0))
                } else {
                    None
                };
                Some(crate::ui::loading::DownloadIconAnim::InProgress(frac))
            } else {
                None
            }
        } else if !dl_active_entries.is_empty() {
            let total: u64 = dl_active_entries.iter().map(|d| d.total_bytes).sum();
            let recv: u64 = dl_active_entries.iter().map(|d| d.received_bytes).sum();
            let frac = if total > 0 {
                Some((recv as f32 / total as f32).clamp(0.0, 1.0))
            } else {
                None
            };
            Some(crate::ui::loading::DownloadIconAnim::InProgress(frac))
        } else {
            None
        }
        .or_else(|| {
            let done_at = self.dl_completed_at?;
            let age = done_at.elapsed().as_secs_f32();
            if age < 3.2 {
                Some(crate::ui::loading::DownloadIconAnim::Completed(age))
            } else {
                None
            }
        });

        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let dl_pop_open = self.downloads_popover_open;
        let dl_btn: Element<'_, Message> = if let Some(anim) = dl_anim_state {
            button(
                container(crate::ui::loading::DownloadRingCanvas::view(anim))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .on_press(Message::ToggleDownloadsPopover)
            .padding(0)
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(30.0))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if dl_pop_open {
                    accent_soft
                } else if matches!(status, button::Status::Hovered) {
                    accent_soft
                } else {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.08)
                })),
                border: Border {
                    color: if dl_pop_open {
                        accent
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if dl_pop_open { 1.2 } else { 0.0 },
                    radius: 8.0.into(),
                },
                ..button::Style::default()
            })
            .into()
        } else {
            Self::svg_btn(
                self.icons.download.clone(),
                15.0,
                Message::ToggleDownloadsPopover,
                true,
            )
        };

        let dl_btn: Element<'_, Message> = mouse_area(dl_btn)
            .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::DownloadBtn))
            .into();

        let mut bar = row![
            Self::svg_btn(self.icons.sidebar.clone(), 16.0, Message::ToggleSidebar, true),
            Self::svg_btn(
                if can_back {
                    self.icons.back_on.clone()
                } else {
                    self.icons.back_off.clone()
                },
                16.0,
                Message::GoBack,
                can_back,
            ),
            Self::svg_btn(
                if can_fwd {
                    self.icons.fwd_on.clone()
                } else {
                    self.icons.fwd_off.clone()
                },
                16.0,
                Message::GoForward,
                can_fwd,
            ),
            Self::svg_btn(
                if is_loading {
                    self.icons.close.clone()
                } else {
                    self.icons.reload.clone()
                },
                15.0,
                Message::StopOrReload,
                true,
            ),
            drag_spacer_l,
            url_pill,
            drag_spacer_r,
            dl_btn,
            Self::svg_btn(
                self.icons.menu.clone(),
                15.0,
                Message::ToggleAppMenu,
                true,
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .padding(if is_horizontal {
            iced::Padding {
                top: 3.0,
                right: 8.0,
                bottom: 3.0,
                left: 10.0,
            }
        } else {
            iced::Padding {
                top: 3.0,
                right: 8.0,
                bottom: 3.0,
                left: 8.0,
            }
        });

        if !is_horizontal {
            bar = bar
                .push(Self::svg_btn(
                    self.icons.minimize.clone(),
                    13.0,
                    Message::MinimizeWindow,
                    true,
                ))
                .push(Self::svg_btn(
                    self.icons.maximize.clone(),
                    12.0,
                    Message::ToggleMaximizeWindow,
                    true,
                ))
                .push(Self::svg_btn(
                    self.icons.close.clone(),
                    13.0,
                    Message::CloseWindow,
                    true,
                ));
        }

        let topbar_bg = if is_horizontal {
            Color::from_rgb8(0x13, 0x17, 0x22)
        } else {
            BG_CHROME
        };

        mouse_area(
            container(bar)
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(topbar_bg)),
                    ..container::Style::default()
                }),
        )
        .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::Topbar))
        .into()
    }

    fn view_bookmarks_toolbar(&self) -> Option<Element<'_, Message>> {
        let is_start = self
            .tabs
            .active_tab()
            .map(|t| is_internal_page(&t.url))
            .unwrap_or(true);
        if !is_start || !self.config.general.show_bookmarks_bar {
            return None;
        }
        let folders = self.bookmarks.child_folders("Bookmarks Toolbar");
        let items: Vec<_> = self
            .bookmarks
            .entries
            .iter()
            .filter(|b| b.folder == "Bookmarks Toolbar" && !b.is_separator())
            .collect();
        if folders.is_empty() && items.is_empty() {
            return None;
        }

        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let bm_tint = Color::from_rgb(
            (accent.r + 0.35).min(1.0),
            (accent.g + 0.35).min(1.0),
            (accent.b + 0.35).min(1.0),
        );
        let mut bar = row![].spacing(6).align_y(Alignment::Center).padding([4, 12]);
        for folder in folders {
            let label = BookmarkStore::folder_display_name(&folder).to_string();
            let f_open = folder.clone();
            let btn = button(
                row![
                    image(self.icons.folder.clone())
                        .width(Length::Fixed(14.0))
                        .height(Length::Fixed(14.0)),
                    text(label).size(12).color(bm_tint),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OpenBookmarkFolderMenu(f_open))
            .padding([4, 8])
            .style(move |_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(accent_soft))
                } else {
                    None
                },
                border: Border {
                    radius: 6.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });
            bar = bar.push(btn);
        }

        for bm in items {
            let u = bm.url.clone();
            let title = if bm.title.chars().count() > 22 {
                format!("{}…", bm.title.chars().take(21).collect::<String>())
            } else {
                bm.title.clone()
            };
            let btn = button(
                row![
                    self.tab_visual(&bm.url, false, 14.0),
                    text(title).size(12).color(bm_tint),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OpenShortcut(u))
            .padding([4, 8])
            .style(move |_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(accent_soft))
                } else {
                    None
                },
                border: Border {
                    radius: 6.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });
            bar = bar.push(btn);
        }

        Some(
            container(bar)
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x0e, 0x10, 0x17))),
                    ..container::Style::default()
                })
                .into(),
        )
    }

    fn view_sidebar(&self) -> Option<Element<'_, Message>> {
        if self.sidebar_width < 1.0 && self.sidebar_anim.is_none() {
            return None;
        }
        let width = self.sidebar_width.max(1.0);
        let active_id = self.tabs.active_tab_id;
        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();

        if self.config.tabs.tab_layout == TabLayout::Horizontal {
            let tool_btn =
                |handle: image::Handle, active: bool, msg: Message| -> Element<'_, Message> {
                    button(
                        container(
                            image(handle)
                                .width(Length::Fixed(16.0))
                                .height(Length::Fixed(16.0)),
                        )
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                    )
                    .on_press(msg)
                    .padding(0)
                    .width(Length::Fixed(34.0))
                    .height(Length::Fixed(34.0))
                    .style(move |_, status| button::Style {
                        background: if active {
                            Some(Background::Color(Color::from_rgba(
                                accent.r, accent.g, accent.b, 0.14,
                            )))
                        } else if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(accent_soft))
                        } else {
                            None
                        },
                        border: Border {
                            color: if active { accent } else { Color::TRANSPARENT },
                            width: if active { 1.4 } else { 0.0 },
                            radius: 99.0.into(),
                        },
                        ..button::Style::default()
                    })
                    .into()
                };

            let mut top_tools = column![]
                .spacing(6)
                .align_x(Alignment::Center)
                .width(Length::Fill);
            if self.config.sidebar.show_bookmarks {
                top_tools = top_tools.push(tool_btn(
                    if self.active_drawer == ActiveDrawer::Bookmarks {
                        self.icons.star_filled.clone()
                    } else {
                        self.icons.star.clone()
                    },
                    self.active_drawer == ActiveDrawer::Bookmarks,
                    Message::ToggleBookmarksDrawer,
                ));
            }
            if self.config.sidebar.show_history {
                top_tools = top_tools.push(tool_btn(
                    self.icons.history.clone(),
                    self.active_drawer == ActiveDrawer::History,
                    Message::ToggleHistoryDrawer,
                ));
            }
            if self.config.sidebar.show_passwords {
                top_tools = top_tools.push(tool_btn(
                    self.icons.key.clone(),
                    self.active_drawer == ActiveDrawer::Passwords,
                    Message::TogglePasswordsDrawer,
                ));
            }
            if self.config.sidebar.show_downloads {
                top_tools = top_tools.push(tool_btn(
                    self.icons.download.clone(),
                    false,
                    Message::OpenInternalPage("shoclaw://downloads".to_string()),
                ));
            }

            let gear_btn = tool_btn(
                self.icons.settings.clone(),
                self.active_drawer == ActiveDrawer::Customize,
                Message::ToggleCustomizeDrawer,
            );

            let rail = column![
                top_tools,
                mouse_area(Space::new(Length::Fill, Length::Fill))
                    .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::SidebarEmpty)),
                gear_btn,
            ]
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::Fill)
            .padding([8, 0]);

            return Some(
                container(rail)
                    .width(Length::Fixed(width))
                    .height(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgb8(0x13, 0x17, 0x22))),
                        ..container::Style::default()
                    })
                    .into(),
            );
        }

        let is_compact = self.sidebar_width < 110.0;
        let dragged_tid = if self.drag_active {
            self.dragging_tab.map(|(id, _, _)| id)
        } else {
            None
        };

        let pinned: Vec<_> = self.tabs.tabs.iter().filter(|t| t.is_pinned).collect();
        let regular: Vec<_> = self.tabs.tabs.iter().filter(|t| !t.is_pinned).collect();

        let mut list = column![].spacing(4);

        if !pinned.is_empty() {
            if is_compact {
                for tab in &pinned {
                    let is_active = active_id == Some(tab.id);
                    let tid = tab.id;
                    if dragged_tid == Some(tid) {
                        let slot = container(Space::new(Length::Fill, Length::Fixed(34.0)))
                            .width(Length::Fill)
                            .height(Length::Fixed(34.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(Color::from_rgba(
                                    accent.r, accent.g, accent.b, 0.07,
                                ))),
                                border: Border {
                                    color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                                    width: 1.0,
                                    radius: 10.0.into(),
                                },
                                ..container::Style::default()
                            });
                        list = list.push(slot);
                        continue;
                    }
                    let is_logo_tab =
                        tab.url.is_empty() || tab.url == "about:blank" || tab.url == "shoclaw://start";
                    let pin_sz = if is_logo_tab { 22.0 } else { 16.0 };
                    let btn = mouse_area(
                        button(
                            container(self.tab_visual(&tab.url, tab.is_loading, pin_sz))
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .center_x(Length::Fill)
                                .center_y(Length::Fill),
                        )
                        .on_press(Message::SwitchTab(tid))
                        .padding(0)
                        .width(Length::Fill)
                        .height(Length::Fixed(34.0))
                        .style(move |_theme, status| button::Style {
                            background: if is_active {
                                Some(Background::Color(BG_CARD))
                            } else if matches!(status, button::Status::Hovered) {
                                Some(Background::Color(accent_soft))
                            } else {
                                None
                            },
                            border: Border {
                                color: if is_active { accent } else { Color::TRANSPARENT },
                                width: if is_active { 1.4 } else { 0.0 },
                                radius: 10.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    )
                    .on_enter(Message::HoverTab(Some(tid)))
                    .on_exit(Message::HoverTab(None))
                    .on_right_press(Message::OpenTabMenu(tid));
                    list = list.push(btn);
                }
            } else {
                let mut pin_row = row![].spacing(6);
                for tab in &pinned {
                    let is_active = active_id == Some(tab.id);
                    let tid = tab.id;
                    if dragged_tid == Some(tid) {
                        let slot = container(Space::new(Length::Fill, Length::Fixed(34.0)))
                            .width(Length::Fill)
                            .height(Length::Fixed(34.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(Color::from_rgba(
                                    accent.r, accent.g, accent.b, 0.07,
                                ))),
                                border: Border {
                                    color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                                    width: 1.0,
                                    radius: 10.0.into(),
                                },
                                ..container::Style::default()
                            });
                        pin_row = pin_row.push(slot);
                        continue;
                    }
                    let is_logo_tab =
                        tab.url.is_empty() || tab.url == "about:blank" || tab.url == "shoclaw://start";
                    let pin_sz = if is_logo_tab { 22.0 } else { 16.0 };
                    let btn = mouse_area(
                        button(
                            container(self.tab_visual(&tab.url, tab.is_loading, pin_sz))
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .center_x(Length::Fill)
                                .center_y(Length::Fill),
                        )
                        .on_press(Message::SwitchTab(tid))
                        .padding(0)
                        .width(Length::Fill)
                        .height(Length::Fixed(34.0))
                        .style(move |_theme, status| button::Style {
                            background: Some(Background::Color(if is_active {
                                BG_CARD
                            } else if matches!(status, button::Status::Hovered) {
                                accent_soft
                            } else {
                                BG_SURFACE
                            })),
                            border: Border {
                                color: if is_active { accent } else { BORDER_SUBTLE },
                                width: if is_active { 1.4 } else { 1.0 },
                                radius: 10.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    )
                    .on_enter(Message::HoverTab(Some(tid)))
                    .on_exit(Message::HoverTab(None))
                    .on_right_press(Message::OpenTabMenu(tid));
                    pin_row = pin_row.push(btn);
                }
                list = list.push(pin_row);
            }

            // Sleek 2px thin Accent divider
            let divider_line = container(Space::new(Length::Fill, Length::Fixed(2.0))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        accent.r, accent.g, accent.b, 0.72,
                    ))),
                    border: Border {
                        radius: 2.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }
            });
            list = list.push(container(divider_line).padding([6, 4]));
        }

        for tab in regular {
            let is_active = active_id == Some(tab.id);
            let is_split = self.split_tab_id == Some(tab.id);
            let is_hovered = self.hovered_tab == Some(tab.id);
            let tid = tab.id;
            let container_profile = tab.container_id.as_deref().and_then(|cid| {
                self.config.tabs.containers.iter().find(|c| c.id == cid)
            });
            let base_chars = ((self.sidebar_width - 96.0) / 7.2).floor().clamp(8.0, 44.0) as usize;
            let max_title_chars = if tab.is_audio_playing || tab.is_muted {
                base_chars.saturating_sub(4).max(6)
            } else {
                base_chars
            };
            let short_title = if tab.title.chars().count() > max_title_chars {
                format!(
                    "{}…",
                    tab.title
                        .chars()
                        .take(max_title_chars.saturating_sub(1))
                        .collect::<String>()
                )
            } else {
                tab.title.clone()
            };

            let is_logo_tab =
                tab.url.is_empty() || tab.url == "about:blank" || tab.url == "shoclaw://start";
            let tab_icon = if is_logo_tab {
                self.tab_visual(&tab.url, tab.is_loading, if is_compact { 26.0 } else { 20.0 })
            } else {
                self.tab_visual(&tab.url, tab.is_loading, 16.0)
            };

            if is_compact {
                if dragged_tid == Some(tid) {
                    let slot = container(Space::new(Length::Fill, Length::Fixed(40.0)))
                        .width(Length::Fill)
                        .height(Length::Fixed(40.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                accent.r, accent.g, accent.b, 0.07,
                            ))),
                            border: Border {
                                color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                                width: 1.0,
                                radius: 11.0.into(),
                            },
                            ..container::Style::default()
                        });
                    list = list.push(slot);
                    continue;
                }
                let base_btn = button(
                    container(tab_icon)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                )
                .on_press(Message::SwitchTab(tid))
                .padding([8, 0])
                .width(Length::Fill)
                .height(Length::Fixed(40.0))
                .style(move |_theme, status| {
                    let bg = if is_active || is_split {
                        Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.10,
                        )))
                    } else if is_hovered || matches!(status, button::Status::Hovered) {
                        Some(Background::Color(accent_soft))
                    } else {
                        None
                    };
                    button::Style {
                        background: bg,
                        text_color: if tab.state == TabState::Sleeping {
                            TEXT_MUTED
                        } else {
                            TEXT_PRIMARY
                        },
                        border: Border {
                            color: if is_active {
                                accent
                            } else if is_split {
                                Color::from_rgba(accent.r, accent.g, accent.b, 0.55)
                            } else {
                                Color::TRANSPARENT
                            },
                            width: if is_active || is_split { 1.5 } else { 0.0 },
                            radius: 11.0.into(),
                        },
                        ..button::Style::default()
                    }
                });

                let mut compact_layers = stack![base_btn];
                if let Some(cp) = container_profile {
                    let c_col = icons::parse_hex_color(&cp.color_hex);
                    let dot = container(
                        container(Space::new(Length::Fixed(6.0), Length::Fixed(6.0))).style(
                            move |_| container::Style {
                                background: Some(Background::Color(c_col)),
                                border: Border {
                                    radius: 99.0.into(),
                                    ..Border::default()
                                },
                                ..container::Style::default()
                            },
                        ),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right)
                    .align_y(iced::alignment::Vertical::Top)
                    .padding([3, 3]);
                    compact_layers = compact_layers.push(dot);
                }
                if tab.is_audio_playing || tab.is_muted {
                    let audio_icon = if tab.is_muted {
                        self.icons.volume_muted.clone()
                    } else {
                        self.icons.volume.clone()
                    };
                    let is_muted = tab.is_muted;
                    let audio_badge = container(
                        button(
                            image(audio_icon)
                                .width(Length::Fixed(10.0))
                                .height(Length::Fixed(10.0)),
                        )
                        .on_press(Message::ToggleMuteTab(tid))
                        .padding(3)
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                ACCENT_SOFT
                            } else {
                                Color::from_rgb8(0x14, 0x17, 0x21)
                            })),
                            border: Border {
                                color: if is_muted {
                                    Color::from_rgb8(0x52, 0x56, 0x66)
                                } else {
                                    ACCENT
                                },
                                width: 1.2,
                                radius: 99.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right)
                    .align_y(iced::alignment::Vertical::Bottom)
                    .padding([1, 1]);
                    compact_layers = compact_layers.push(audio_badge);
                }
                if is_hovered {
                    let close_badge = container(
                        button(
                            image(self.icons.close.clone())
                                .width(Length::Fixed(8.0))
                                .height(Length::Fixed(8.0)),
                        )
                        .on_press(Message::CloseTab(tid))
                        .padding(3)
                        .style(|_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                ACCENT
                            } else {
                                Color::from_rgb8(0x14, 0x17, 0x21)
                            })),
                            border: Border {
                                color: ACCENT,
                                width: 1.3,
                                radius: 99.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    )
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Left)
                    .padding([1, 1]);
                    compact_layers = compact_layers.push(close_badge);
                }
                let compact_el: Element<'_, Message> = compact_layers.into();

                let mut compact_ma = mouse_area(compact_el)
                    .on_enter(Message::HoverTab(Some(tid)))
                    .on_exit(Message::HoverTab(None))
                    .on_right_press(Message::OpenTabMenu(tid));
                if self.config.tabs.middle_click_close {
                    compact_ma = compact_ma.on_middle_press(Message::CloseTab(tid));
                }
                list = list.push(compact_ma);
            } else {
                if dragged_tid == Some(tid) {
                    let slot = container(Space::new(Length::Fill, Length::Fixed(34.0)))
                        .width(Length::Fill)
                        .height(Length::Fixed(34.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                accent.r, accent.g, accent.b, 0.07,
                            ))),
                            border: Border {
                                color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..container::Style::default()
                        });
                    list = list.push(slot);
                    continue;
                }
                // Expanded mode: close 'x' & audio badge sit INSIDE the tab pill!
                let mut title_row = row![tab_icon];
                if let Some(cp) = container_profile {
                    let c_col = icons::parse_hex_color(&cp.color_hex);
                    title_row = title_row.push(
                        container(Space::new(Length::Fixed(3.0), Length::Fixed(14.0))).style(
                            move |_| container::Style {
                                background: Some(Background::Color(c_col)),
                                border: Border {
                                    radius: 2.0.into(),
                                    ..Border::default()
                                },
                                ..container::Style::default()
                            },
                        ),
                    );
                }
                title_row = title_row.push(
                    text(short_title)
                        .size(12.5)
                        .wrapping(text::Wrapping::None),
                );
                let mut inner = row![
                    button(title_row.spacing(8).align_y(Alignment::Center))
                    .on_press(Message::SwitchTab(tid))
                    .padding([6, 8])
                    .width(Length::Fill)
                    .height(Length::Fixed(34.0))
                    .style(move |_, _| button::Style {
                        background: None,
                        text_color: if tab.state == TabState::Sleeping {
                            TEXT_MUTED
                        } else {
                            TEXT_PRIMARY
                        },
                        ..button::Style::default()
                    }),
                ]
                .spacing(2)
                .align_y(Alignment::Center);

                if tab.state == TabState::Sleeping {
                    inner = inner.push(
                        container(
                            image(self.icons.moon.clone())
                                .width(Length::Fixed(12.0))
                                .height(Length::Fixed(12.0)),
                        )
                        .padding([0, 4]),
                    );
                }

                if tab.is_audio_playing || tab.is_muted {
                    inner = inner.push(Self::svg_btn(
                        if tab.is_muted {
                            self.icons.volume_muted.clone()
                        } else {
                            self.icons.volume.clone()
                        },
                        13.0,
                        Message::ToggleMuteTab(tid),
                        true,
                    ));
                }

                if is_active || is_hovered {
                    inner = inner.push(
                        button(
                            image(self.icons.close_tab.clone())
                                .width(Length::Fixed(12.0))
                                .height(Length::Fixed(12.0)),
                        )
                        .on_press(Message::CloseTab(tid))
                        .padding([5, 6])
                        .style(move |_, status| button::Style {
                            background: if matches!(status, button::Status::Hovered) {
                                Some(Background::Color(accent_soft))
                            } else {
                                None
                            },
                            border: Border {
                                radius: 6.0.into(),
                                ..Border::default()
                            },
                            ..button::Style::default()
                        }),
                    );
                }

                let pill = container(inner)
                    .width(Length::Fill)
                    .padding([0, 2])
                    .style(move |_| container::Style {
                        background: if is_active || is_split {
                            Some(Background::Color(BG_CARD))
                        } else if is_hovered {
                            Some(Background::Color(accent_soft))
                        } else {
                            None
                        },
                        border: Border {
                            color: if is_active {
                                accent
                            } else if is_split {
                                Color::from_rgba(accent.r, accent.g, accent.b, 0.55)
                            } else {
                                Color::TRANSPARENT
                            },
                            width: if is_active || is_split { 1.4 } else { 0.0 },
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    });

                let mut pill_ma = mouse_area(pill)
                    .on_enter(Message::HoverTab(Some(tid)))
                    .on_exit(Message::HoverTab(None))
                    .on_right_press(Message::OpenTabMenu(tid));
                if self.config.tabs.middle_click_close {
                    pill_ma = pill_ma.on_middle_press(Message::CloseTab(tid));
                }
                list = list.push(pill_ma);
            }
        }

        let new_tab_content: Element<'_, Message> = if is_compact {
            container(
                image(self.icons.plus.clone())
                    .width(Length::Fixed(16.0))
                    .height(Length::Fixed(16.0)),
            )
            .center_x(Length::Fill)
            .into()
        } else {
            row![
                image(self.icons.plus.clone())
                    .width(Length::Fixed(14.0))
                    .height(Length::Fixed(14.0)),
                text("New Tab").size(13)
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        };

        let new_tab_btn = button(new_tab_content)
            .on_press(Message::NewTab)
            .padding([8, 8])
            .width(Length::Fill)
            .style(move |_theme, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(accent_soft))
                } else {
                    None
                },
                text_color: accent,
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });

        list = list.push(
            mouse_area(new_tab_btn)
                .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::NewTabBtn)),
        );

        let footer_btn = |handle: image::Handle, active: bool, msg: Message| -> Element<'_, Message> {
            let icon = image(handle)
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(16.0));
            button(
                container(icon)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .on_press(msg)
            .padding(0)
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(34.0))
            .style(move |_, status| button::Style {
                background: if active {
                    Some(Background::Color(Color::from_rgba(
                        accent.r, accent.g, accent.b, 0.12,
                    )))
                } else if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(accent_soft))
                } else {
                    None
                },
                border: Border {
                    color: if active { accent } else { Color::TRANSPARENT },
                    width: if active { 1.4 } else { 0.0 },
                    radius: 99.0.into(),
                },
                ..button::Style::default()
            })
            .into()
        };

        let mut footer_btns: Vec<Element<'_, Message>> = Vec::new();
        if self.config.sidebar.show_bookmarks {
            footer_btns.push(footer_btn(
                if self.active_drawer == ActiveDrawer::Bookmarks {
                    self.icons.star_filled.clone()
                } else {
                    self.icons.star.clone()
                },
                self.active_drawer == ActiveDrawer::Bookmarks,
                Message::ToggleBookmarksDrawer,
            ));
        }
        if self.config.sidebar.show_history {
            footer_btns.push(footer_btn(
                self.icons.history.clone(),
                self.active_drawer == ActiveDrawer::History,
                Message::ToggleHistoryDrawer,
            ));
        }
        if self.config.sidebar.show_passwords {
            footer_btns.push(footer_btn(
                self.icons.key.clone(),
                self.active_drawer == ActiveDrawer::Passwords,
                Message::TogglePasswordsDrawer,
            ));
        }
        if self.config.sidebar.show_downloads {
            footer_btns.push(footer_btn(
                self.icons.download.clone(),
                false,
                Message::OpenInternalPage("shoclaw://downloads".to_string()),
            ));
        }
        footer_btns.push(footer_btn(
            self.icons.settings.clone(),
            self.active_drawer == ActiveDrawer::Customize,
            Message::ToggleCustomizeDrawer,
        ));

        let footer_tools: Element<'_, Message> = if is_compact {
            column(footer_btns)
                .spacing(4)
                .align_x(Alignment::Center)
                .into()
        } else {
            row(footer_btns)
                .spacing(4)
                .align_y(Alignment::Center)
                .into()
        };

        let body = column![
            mouse_area(scrollable(list).height(Length::Fill))
                .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::SidebarEmpty)),
            container(footer_tools).center_x(Length::Fill),
        ]
        .spacing(8)
        .padding(8);

        Some(
            container(body)
                .width(Length::Fixed(width))
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(BG_CHROME)),
                    ..container::Style::default()
                })
                .into(),
        )
    }

    pub(super) fn view_bookmarks_drawer_inner(&self) -> Element<'_, Message> {
        let q = self.bookmarks_search.trim().to_lowercase();
        let search = text_input("Search bookmarks", &self.bookmarks_search)
            .on_input(Message::BookmarksSearchChanged)
            .padding([8, 12])
            .size(12.5)
            .style(|_, status| text_input::Style {
                background: Background::Color(Color::from_rgb8(0x13, 0x16, 0x1f)),
                border: Border {
                    color: if matches!(status, text_input::Status::Focused) {
                        Color::from_rgb8(0xd9, 0x66, 0x1a)
                    } else {
                        Color::from_rgb8(0x26, 0x2a, 0x36)
                    },
                    width: 1.2,
                    radius: 999.0.into(),
                },
                icon: TEXT_MUTED,
                placeholder: TEXT_MUTED,
                value: TEXT_PRIMARY,
                selection: ACCENT_SOFT,
            });

        let mut list = column![].spacing(2);
        if q.is_empty() {
            for folder in self.bookmarks.all_folders() {
                let is_open = self.expanded_bm_folders.contains(&folder);
                let depth = folder.matches('/').count();
                let left_pad = (depth as f32) * 14.0;
                let label = BookmarkStore::folder_display_name(&folder).to_string();
                let f_toggle = folder.clone();
                let folder_btn = button(
                    row![
                        text(if is_open { "v" } else { ">" })
                            .size(11)
                            .color(TEXT_MUTED),
                        text(label)
                            .size(13)
                            .color(TEXT_PRIMARY)
                            .wrapping(text::Wrapping::None),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::ToggleBookmarkTreeFolder(f_toggle))
                .padding([6, 8])
                .width(Length::Fill)
                .style(|_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x1c, 0x20, 0x2b)))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 7.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                });
                list = list.push(
                    container(folder_btn).padding(iced::Padding {
                        top: 0.0,
                        left: left_pad,
                        right: 0.0,
                        bottom: 0.0,
                    }),
                );

                if is_open {
                    for bm in self
                        .bookmarks
                        .entries
                        .iter()
                        .filter(|b| b.folder == folder && !b.is_separator())
                    {
                        let u = bm.url.clone();
                        let u_del = bm.url.clone();
                        let title = if bm.title.chars().count() > 24 {
                            format!("{}…", bm.title.chars().take(23).collect::<String>())
                        } else {
                            bm.title.clone()
                        };
                        let item_row = row![
                            button(
                                row![
                                    self.tab_visual(&bm.url, false, 15.0),
                                    text(title)
                                        .size(12.5)
                                        .color(TEXT_PRIMARY)
                                        .wrapping(text::Wrapping::None),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                            )
                            .on_press(Message::OpenShortcut(u))
                            .padding([6, 8])
                            .width(Length::Fill)
                            .style(|_, status| button::Style {
                                background: if matches!(status, button::Status::Hovered) {
                                    Some(Background::Color(Color::from_rgb8(0x1c, 0x20, 0x2b)))
                                } else {
                                    None
                                },
                                border: Border {
                                    radius: 7.0.into(),
                                    ..Border::default()
                                },
                                ..button::Style::default()
                            }),
                            Self::svg_btn(
                                self.icons.close_tab.clone(),
                                11.0,
                                Message::RemoveBookmark(u_del),
                                true,
                            ),
                        ]
                        .spacing(2)
                        .align_y(Alignment::Center);
                        list = list.push(
                            container(item_row).padding(iced::Padding {
                                top: 0.0,
                                left: left_pad + 16.0,
                                right: 0.0,
                                bottom: 0.0,
                            }),
                        );
                    }
                }
            }
        } else {
            for bm in &self.bookmarks.entries {
                if bm.is_separator() {
                    continue;
                }
                if !bm.title.to_lowercase().contains(&q) && !bm.url.to_lowercase().contains(&q) {
                    continue;
                }
                let u = bm.url.clone();
                let u_del = bm.url.clone();
                let title = if bm.title.chars().count() > 26 {
                    format!("{}…", bm.title.chars().take(25).collect::<String>())
                } else {
                    bm.title.clone()
                };
                let item_row = row![
                    button(
                        row![
                            self.tab_visual(&bm.url, false, 15.0),
                            text(title)
                                .size(12.5)
                                .color(TEXT_PRIMARY)
                                .wrapping(text::Wrapping::None),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::OpenShortcut(u))
                    .padding([6, 8])
                    .width(Length::Fill)
                    .style(|_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(Color::from_rgb8(0x1c, 0x20, 0x2b)))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 7.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                    Self::svg_btn(
                        self.icons.close_tab.clone(),
                        11.0,
                        Message::RemoveBookmark(u_del),
                        true,
                    ),
                ]
                .spacing(2)
                .align_y(Alignment::Center);
                list = list.push(item_row);
            }
        }

        column![
            row![
                text("Bookmarks").size(14.5).color(TEXT_PRIMARY),
                Space::with_width(Length::Fill),
                Self::svg_btn(self.icons.close.clone(), 12.0, Message::CloseDrawer, true),
            ]
            .align_y(Alignment::Center),
            search,
            scrollable(list).height(Length::Fill),
        ]
        .spacing(10)
        .padding(14)
        .into()
    }

    fn view_suggest_dropdown(&self) -> Option<Element<'_, Message>> {
        let items = self.build_suggestions();
        if items.is_empty() {
            return None;
        }
        let mut col = column![].spacing(2).padding(8);
        let mut local_header_shown = false;

        for (idx, item) in items.iter().enumerate() {
            if item.is_local && !local_header_shown {
                local_header_shown = true;
                col = col.push(
                    container(text("Shoclaw Suggest").size(11).color(TEXT_MUTED)).padding([6, 8]),
                );
            }
            let is_sel = idx == self.suggest_selected;
            let icon: Element<'_, Message> = if let Some(ref u) = item.url_for_icon {
                self.tab_visual(u, false, 14.0)
            } else {
                image(self.icons.search.clone())
                    .width(Length::Fixed(14.0))
                    .height(Length::Fixed(14.0))
                    .into()
            };

            let lbl = if item.label.chars().count() > 42 {
                format!("{}…", item.label.chars().take(41).collect::<String>())
            } else {
                item.label.clone()
            };
            let sub_txt = if item.sub.chars().count() > 34 {
                format!("{}…", item.sub.chars().take(33).collect::<String>())
            } else {
                item.sub.clone()
            };

            let mut r = row![
                icon,
                text(lbl)
                    .size(13)
                    .color(TEXT_PRIMARY)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            if let Some(ref b) = item.badge {
                r = r.push(
                    container(
                        text(b.clone())
                            .size(10.5)
                            .color(ACCENT)
                            .wrapping(text::Wrapping::None),
                    )
                    .padding([2, 7])
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgb8(0x2a, 0x1b, 0x13))),
                        border: Border {
                            radius: 6.0.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    }),
                );
            }
            if !sub_txt.is_empty() {
                r = r.push(Space::with_width(Length::Fill)).push(
                    text(sub_txt)
                        .size(11.5)
                        .color(TEXT_MUTED)
                        .wrapping(text::Wrapping::None),
                );
            }

            let btn = button(r)
                .on_press(Message::ActivateSuggestion(idx))
                .padding([8, 12])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: if is_sel {
                        Some(Background::Color(Color::from_rgb8(0x26, 0x1a, 0x13)))
                    } else if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x1f, 0x23, 0x30)))
                    } else {
                        None
                    },
                    border: Border {
                        color: if is_sel {
                            Color::from_rgb8(0xd9, 0x66, 0x1a)
                        } else {
                            Color::TRANSPARENT
                        },
                        width: if is_sel { 1.0 } else { 0.0 },
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                });
            col = col.push(btn);
        }

        let card = container(col)
            .width(Length::Fixed(560.0))
            .style(|_| container::Style {
                background: Some(Background::Color(BG_MENU)),
                border: Border {
                    color: BORDER_SUBTLE,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

        Some(
            container(card)
                .padding([46, 0])
                .center_x(Length::Fill)
                .into(),
        )
    }

    fn view_engine_picker_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.engine_picker_open {
            return None;
        }
        let sep = || -> Element<'_, Message> {
            container(
                container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| {
                    container::Style {
                        background: Some(Background::Color(Color::from_rgb8(0x23, 0x27, 0x33))),
                        ..container::Style::default()
                    }
                }),
            )
            .padding([4, 6])
            .into()
        };

        let mut col = column![container(text("Search with:").size(12).color(TEXT_MUTED)).padding([2, 6])]
            .spacing(2)
            .padding(8);

        for eng in self.config.search.engines.iter().filter(|e| e.enabled) {
            let active = eng.url_template == self.config.general.search_engine;
            let tmpl = eng.url_template.clone();
            let ico = self.engine_visual(&eng.url_template, 16.0);
            let mut r = row![ico, text(eng.name.clone()).size(13).color(TEXT_PRIMARY)]
                .spacing(10)
                .align_y(Alignment::Center);
            if active {
                r = r.push(Space::with_width(Length::Fill)).push(
                    image(self.icons.check.clone())
                        .width(Length::Fixed(14.0))
                        .height(Length::Fixed(14.0)),
                );
            }
            let btn = button(r)
                .on_press(Message::SelectSearchEngine(tmpl))
                .padding([0, 10])
                .width(Length::Fill)
                .height(Length::Fixed(32.0))
                .style(|_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x22, 0x26, 0x33)))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                });
            col = col.push(btn);
        }

        let quick_row = |ico: image::Handle,
                         label: &'static str,
                         hint: Option<&'static str>,
                         msg: Message|
         -> Element<'_, Message> {
            let mut r = row![
                image(ico).width(Length::Fixed(14.0)).height(Length::Fixed(14.0)),
                text(label).size(13).color(TEXT_PRIMARY),
            ]
            .spacing(10)
            .align_y(Alignment::Center);
            if let Some(h) = hint {
                r = r
                    .push(Space::with_width(Length::Fill))
                    .push(text(h).size(11).color(TEXT_MUTED));
            }
            button(r)
                .on_press(msg)
                .padding([0, 10])
                .width(Length::Fill)
                .height(Length::Fixed(32.0))
                .style(|_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x22, 0x26, 0x33)))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                })
                .into()
        };

        col = col
            .push(sep())
            .push(quick_row(
                self.icons.star_muted.clone(),
                "Bookmarks",
                None,
                Message::ToggleBookmarksDrawer,
            ))
            .push(quick_row(
                self.icons.folder_muted.clone(),
                "Tabs",
                Some("Ctrl+Shift+A"),
                Message::ToggleSidebar,
            ))
            .push(quick_row(
                self.icons.history_muted.clone(),
                "History",
                None,
                Message::ToggleHistoryDrawer,
            ))
            .push(quick_row(
                self.icons.bolt_muted.clone(),
                "Actions",
                None,
                Message::CloseOverlays,
            ))
            .push(sep())
            .push(quick_row(
                self.icons.settings_muted.clone(),
                "Settings",
                None,
                Message::OpenInternalPage("shoclaw://settings".to_string()),
            ));

        let card = container(col)
            .width(Length::Fixed(248.0))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x16, 0x19, 0x22))),
                border: Border {
                    color: Color::from_rgb8(0x28, 0x2c, 0x38),
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

        let arrow = container(PopoverArrow::up(
            Color::from_rgb8(0x16, 0x19, 0x22),
            Color::from_rgb8(0x28, 0x2c, 0x38),
        ))
        .padding(iced::Padding {
            top: 0.0,
            left: 20.0,
            right: 0.0,
            bottom: 0.0,
        });

        let pop = column![arrow, card].spacing(0);
        let slide = self.popover_slide_offset();

        let aligned = row![
            Space::with_width(Length::Fixed(148.0)),
            Space::with_width(Length::FillPortion(1)),
            container(pop).width(Length::FillPortion(3)),
            Space::with_width(Length::FillPortion(1)),
            Space::with_width(Length::Fixed(132.0)),
        ]
        .width(Length::Fill);

        Some(
            mouse_area(
                container(aligned)
                    .padding(iced::Padding {
                        top: 38.0 + slide,
                        left: 0.0,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    fn view_bookmark_popover_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.bookmark_popover_open {
            return None;
        }
        let active_url = self
            .tabs
            .active_tab()
            .map(|t| t.url.clone())
            .unwrap_or_default();
        let exists = self.bookmarks.is_bookmarked(&active_url);

        let pop_bg = Color::from_rgb8(0x18, 0x1a, 0x22);
        let pop_border = Color::from_rgb8(0x2c, 0x30, 0x3e);
        let selected_label = BookmarkStore::folder_display_name(&self.bookmark_folder_input);

        let mut header_col = column![
            container(
                text(if exists { "Edit bookmark" } else { "Add bookmark" })
                    .size(13.5)
                    .color(TEXT_PRIMARY),
            )
            .center_x(Length::Fill),
            container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x26, 0x2a, 0x36))),
                ..container::Style::default()
            }),
            text("Name").size(12).color(TEXT_PRIMARY),
            text_input("Bookmark name", &self.bookmark_title_input)
                .on_input(Message::BookmarkTitleChanged)
                .padding([7, 10])
                .size(12.5)
                .style(|_, status| text_input::Style {
                    background: Background::Color(Color::from_rgb8(0x13, 0x16, 0x1f)),
                    border: Border {
                        color: if matches!(status, text_input::Status::Focused) {
                            ACCENT
                        } else {
                            Color::from_rgb8(0xc2, 0x5c, 0x17)
                        },
                        width: 1.3,
                        radius: 8.0.into(),
                    },
                    icon: TEXT_MUTED,
                    placeholder: TEXT_MUTED,
                    value: TEXT_PRIMARY,
                    selection: Color::from_rgb8(0x7c, 0x3a, 0x16),
                }),
            text("Location").size(12).color(TEXT_PRIMARY),
            row![
                button(
                    row![
                        image(self.icons.folder.clone())
                            .width(Length::Fixed(14.0))
                            .height(Length::Fixed(14.0)),
                        text(selected_label).size(12.5).color(TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        image(self.icons.chevron_down.clone())
                            .width(Length::Fixed(10.0))
                            .height(Length::Fixed(10.0)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::ToggleBookmarkFolderTree)
                .padding([7, 10])
                .width(Length::Fill)
                .style(|_, _| button::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x13, 0x16, 0x1f))),
                    border: Border {
                        color: Color::from_rgb8(0x2a, 0x2e, 0x3b),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }),
                button(
                    container(
                        image(if self.bookmark_folder_tree_open {
                            self.icons.chevron_up.clone()
                        } else {
                            self.icons.chevron_down.clone()
                        })
                        .width(Length::Fixed(10.0))
                        .height(Length::Fixed(10.0)),
                    )
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
                )
                .on_press(Message::ToggleBookmarkFolderTree)
                .width(Length::Fixed(34.0))
                .height(Length::Fixed(32.0))
                .style(|_, status| button::Style {
                    background: Some(Background::Color(if matches!(
                        status,
                        button::Status::Hovered
                    ) {
                        Color::from_rgb8(0x24, 0x28, 0x34)
                    } else {
                        Color::from_rgb8(0x1f, 0x23, 0x2e)
                    })),
                    border: Border {
                        color: Color::from_rgb8(0x2a, 0x2e, 0x3b),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        if self.bookmark_folder_tree_open {
            let mut folders_col = column![].spacing(3);
            for f in self.bookmarks.all_folders() {
                let selected = f == self.bookmark_folder_input;
                let f_clone = f.clone();
                let label = BookmarkStore::folder_display_name(&f).to_string();
                let ico = if f == "Bookmarks Toolbar" {
                    self.icons.star.clone()
                } else if f == "Bookmarks Menu" {
                    self.icons.menu.clone()
                } else {
                    self.icons.folder.clone()
                };
                let btn = button(
                    row![
                        image(ico).width(Length::Fixed(14.0)).height(Length::Fixed(14.0)),
                        text(label).size(12.5).color(TEXT_PRIMARY),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::BookmarkFolderSelected(f_clone))
                .padding([7, 10])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if selected {
                        Color::from_rgb8(0x36, 0x1f, 0x12)
                    } else if matches!(status, button::Status::Hovered) {
                        Color::from_rgb8(0x22, 0x26, 0x33)
                    } else {
                        Color::from_rgb8(0x16, 0x19, 0x22)
                    })),
                    border: Border {
                        color: if selected {
                            ACCENT
                        } else {
                            Color::from_rgb8(0x26, 0x2a, 0x36)
                        },
                        width: 1.0,
                        radius: 7.0.into(),
                    },
                    ..button::Style::default()
                });
                folders_col = folders_col.push(btn);
            }
            header_col = header_col.push(
                container(scrollable(folders_col).height(Length::Fixed(118.0)))
                    .padding(6)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgb8(0x13, 0x16, 0x1f))),
                        border: Border {
                            color: Color::from_rgb8(0x26, 0x2a, 0x36),
                            width: 1.0,
                            radius: 9.0.into(),
                        },
                        ..container::Style::default()
                    }),
            );
        }

        header_col = header_col.push(
            button(
                row![
                    image(self.icons.folder.clone())
                        .width(Length::Fixed(14.0))
                        .height(Length::Fixed(14.0)),
                    text("New Folder").size(12).color(TEXT_PRIMARY),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::ToggleBookmarkAddFolder)
            .padding([6, 12])
            .style(|_, status| button::Style {
                background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                    Color::from_rgb8(0x28, 0x2c, 0x3a)
                } else {
                    Color::from_rgb8(0x22, 0x26, 0x33)
                })),
                border: Border {
                    color: Color::from_rgb8(0x2c, 0x30, 0x3e),
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..button::Style::default()
            }),
        );

        if self.bookmark_adding_folder {
            header_col = header_col.push(
                row![
                    text_input("Folder name...", &self.new_folder_input)
                        .on_input(Message::NewFolderNameChanged)
                        .on_submit(Message::CreateBookmarkFolder)
                        .padding([6, 8])
                        .size(12)
                        .width(Length::Fill),
                    button(text("Create").size(11.5).color(TEXT_PRIMARY))
                        .on_press(Message::CreateBookmarkFolder)
                        .padding([6, 12])
                        .style(|_, status| Self::accent_btn_style(status, 7.0)),
                ]
                .spacing(6),
            );
        }

        header_col = header_col
            .push(text("Tags").size(12).color(TEXT_PRIMARY))
            .push(
                text_input("Separate tags with commas", &self.bookmark_tags_input)
                    .on_input(Message::BookmarkTagsChanged)
                    .padding([7, 10])
                    .size(12.5)
                    .style(|_, status| text_input::Style {
                        background: Background::Color(Color::from_rgb8(0x13, 0x16, 0x1f)),
                        border: Border {
                            color: if matches!(status, text_input::Status::Focused) {
                                ACCENT
                            } else {
                                Color::from_rgb8(0x26, 0x2a, 0x36)
                            },
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        icon: TEXT_MUTED,
                        placeholder: TEXT_MUTED,
                        value: TEXT_PRIMARY,
                        selection: ACCENT_SOFT,
                    }),
            );

        let mut actions = row![].spacing(8).align_y(Alignment::Center);
        if exists {
            actions = actions.push(
                button(text("Remove").size(12).color(TEXT_PRIMARY))
                    .on_press(Message::RemoveBookmark(active_url))
                    .padding([6, 14])
                    .style(|_, status| button::Style {
                        background: Some(Background::Color(if matches!(
                            status,
                            button::Status::Hovered
                        ) {
                            Color::from_rgb8(0x2e, 0x32, 0x40)
                        } else {
                            Color::from_rgb8(0x22, 0x26, 0x33)
                        })),
                        border: Border {
                            color: Color::from_rgb8(0x2c, 0x30, 0x3e),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }),
            );
        }
        actions = actions
            .push(Space::with_width(Length::Fill))
            .push(
                button(text("Cancel").size(12).color(TEXT_PRIMARY))
                    .on_press(Message::CloseOverlays)
                    .padding([6, 14])
                    .style(|_, status| button::Style {
                        background: Some(Background::Color(if matches!(
                            status,
                            button::Status::Hovered
                        ) {
                            Color::from_rgb8(0x2e, 0x32, 0x40)
                        } else {
                            Color::from_rgb8(0x22, 0x26, 0x33)
                        })),
                        border: Border {
                            color: Color::from_rgb8(0x2c, 0x30, 0x3e),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }),
            )
            .push(
                button(text("Save").size(12).color(Color::BLACK))
                    .on_press(Message::SaveBookmark)
                    .padding([6, 16])
                    .style(|_, status| Self::accent_btn_style(status, 8.0)),
            );

        header_col = header_col.push(Space::with_height(2)).push(actions);

        let card = container(header_col.padding(14).width(Length::Fixed(310.0))).style(move |_| {
            container::Style {
                background: Some(Background::Color(pop_bg)),
                border: Border {
                    color: pop_border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            }
        });

        let (card_left, arrow_left) =
            self.popover_horizontal_placement(310.0, (self.window_width - 235.0).max(200.0));
        let top_y = self.popover_top_y();
        let pop_with_arrow = column![
            container(PopoverArrow::up(pop_bg, pop_border))
                .width(Length::Fixed(310.0))
                .padding(iced::Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: arrow_left,
                }),
            card,
        ]
        .spacing(0);

        Some(
            mouse_area(
                container(pop_with_arrow)
                    .padding(iced::Padding {
                        top: top_y,
                        right: 0.0,
                        bottom: 0.0,
                        left: card_left,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    fn view_folder_dropdown_overlay(&self) -> Option<Element<'_, Message>> {
        let folder = self.open_folder_menu.as_ref()?;
        let mut col = column![].spacing(3).padding(8);
        for bm in self
            .bookmarks
            .entries
            .iter()
            .filter(|b| &b.folder == folder && !b.is_separator())
        {
            let u = bm.url.clone();
            let btn = button(
                row![
                    self.tab_visual(&bm.url, false, 14.0),
                    text(bm.title.clone()).size(12.5).color(TEXT_PRIMARY),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OpenShortcut(u))
            .padding([6, 10])
            .width(Length::Fill)
            .style(|_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(ACCENT_SOFT))
                } else {
                    None
                },
                border: Border {
                    radius: 6.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });
            col = col.push(btn);
        }
        col = col.push(horizontal_rule(1)).push(
            button(text("Open All in Tabs").size(12).color(ACCENT))
                .on_press(Message::OpenBookmarkFolderInTabs(folder.clone()))
                .padding([6, 10])
                .width(Length::Fill)
                .style(|_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(ACCENT_SOFT))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 6.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }),
        );

        let card = container(col)
            .width(Length::Fixed(240.0))
            .style(|_| container::Style {
                background: Some(Background::Color(BG_MENU)),
                border: Border {
                    color: BORDER_SUBTLE,
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..container::Style::default()
            });

        Some(
            mouse_area(
                container(card)
                    .padding([76, 20])
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    fn view_site_controls_overlays(&self) -> Option<Element<'_, Message>> {
        let active_url = self
            .tabs
            .active_tab()
            .map(|t| t.url.as_str())
            .unwrap_or("");
        let host = crate::ui::favicon_cache::extract_host(active_url).unwrap_or_default();
        if host.is_empty() {
            return None;
        }
        let slide = self.popover_slide_offset();

        let pop_bg = Color::from_rgb8(0x18, 0x1a, 0x22);
        let pop_border = Color::from_rgb8(0x2c, 0x30, 0x3e);

        if self.site_shield_open {
            let on = self.config.privacy.adblock_enabled && self.site_prefs.shield_enabled(&host);
            let blocked_n = self
                .tabs
                .active_tab()
                .map(|t| crate::filter::tab_blocked_count(t.id))
                .unwrap_or(0);
            let is_https = active_url.starts_with("https://");
            let conn_label = if is_https {
                "Connection secure"
            } else {
                "Connection not secure"
            };
            let status_box = container(
                column![
                    text(if on {
                        "Shoclaw Shield is on"
                    } else {
                        "Shoclaw Shield is off"
                    })
                    .size(13)
                    .color(TEXT_PRIMARY),
                    text(format!("{} ads & trackers blocked on this tab", blocked_n))
                        .size(11.5)
                        .color(TEXT_MUTED),
                ]
                .spacing(4),
            )
            .padding([10, 12])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(if on {
                    Color::from_rgb8(0x2a, 0x1b, 0x13)
                } else {
                    Color::from_rgb8(0x1d, 0x20, 0x2a)
                })),
                border: Border {
                    color: if on {
                        Color::from_rgb8(0x8c, 0x47, 0x1b)
                    } else {
                        Color::from_rgb8(0x2c, 0x30, 0x3e)
                    },
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..container::Style::default()
            });

            let card = container(
                column![
                    row![
                        text(host.clone()).size(12.5).color(TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        text(conn_label).size(11.5).color(TEXT_MUTED),
                    ]
                    .align_y(Alignment::Center),
                    status_box,
                    row![
                        text("Ad & Tracker Blocking").size(12.5).color(TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        toggler(on)
                            .on_toggle(|_| Message::ToggleSiteShieldForActive)
                            .style(Self::themed_toggler_style(self.ui_accent())),
                    ]
                    .align_y(Alignment::Center),
                    container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x26, 0x2a, 0x36))),
                            ..container::Style::default()
                        }
                    }),
                    button(
                        container(text("Clear cookies & site data").size(12).color(TEXT_PRIMARY))
                            .center_x(Length::Fill),
                    )
                    .on_press(Message::ClearActiveSiteCookies)
                    .padding([6, 10])
                    .width(Length::Fill)
                    .style(|_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 7.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                    button(
                        container(text("Privacy Settings").size(12).color(TEXT_PRIMARY))
                            .center_x(Length::Fill),
                    )
                    .on_press(Message::OpenPrivacySettings)
                    .padding([6, 10])
                    .width(Length::Fill)
                    .style(|_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 7.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                ]
                .spacing(10)
                .padding(14),
            )
            .width(Length::Fixed(310.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(pop_bg)),
                border: Border {
                    color: pop_border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

            let (card_left, arrow_left) =
                self.popover_horizontal_placement(310.0, (self.window_width * 0.34).max(160.0));
            let top_y = self.popover_top_y() + slide;
            let pop = column![
                container(PopoverArrow::up(pop_bg, pop_border))
                    .width(Length::Fixed(310.0))
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: arrow_left,
                    }),
                card,
            ]
            .spacing(0);

            return Some(
                mouse_area(
                    container(pop)
                        .padding(iced::Padding {
                            top: top_y,
                            left: card_left,
                            right: 0.0,
                            bottom: 0.0,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .on_press(Message::CloseOverlays)
                .into(),
            );
        }

        if self.site_perms_open {
            let perm_row = |label: &'static str, kind: SitePermissionKind| -> Element<'_, Message> {
                let cur = self.site_prefs.permission(&host, kind);
                let next = match cur {
                    PermissionState::Ask => PermissionState::Allow,
                    PermissionState::Allow => PermissionState::Block,
                    PermissionState::Block => PermissionState::Ask,
                };
                let pill_txt = match cur {
                    PermissionState::Ask => "Ask",
                    PermissionState::Allow => "Allow",
                    PermissionState::Block => "Block",
                };
                let pill_color = match cur {
                    PermissionState::Allow => ACCENT,
                    PermissionState::Block => Color::from_rgb8(0xf8, 0x71, 0x71),
                    PermissionState::Ask => TEXT_PRIMARY,
                };
                row![
                    text(label).size(12.5).color(TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    button(text(pill_txt).size(11.5).color(pill_color))
                        .on_press(Message::SetSitePermission(kind, next))
                        .padding([4, 12])
                        .style(|_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                Color::from_rgb8(0x28, 0x2c, 0x3a)
                            } else {
                                Color::from_rgb8(0x20, 0x23, 0x2e)
                            })),
                            border: Border {
                                color: Color::from_rgb8(0x3a, 0x3f, 0x4e),
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            ..button::Style::default()
                        }),
                ]
                .align_y(Alignment::Center)
                .into()
            };

            let card = container(
                column![
                    text(format!("Permissions for {}", host))
                        .size(12.5)
                        .color(TEXT_MUTED),
                    container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x26, 0x2a, 0x36))),
                            ..container::Style::default()
                        }
                    }),
                    perm_row("Send notifications", SitePermissionKind::Notifications),
                    perm_row("Use the camera", SitePermissionKind::Camera),
                    perm_row("Use the microphone", SitePermissionKind::Microphone),
                    perm_row("Access your location", SitePermissionKind::Location),
                    perm_row("Read & write clipboard", SitePermissionKind::Clipboard),
                ]
                .spacing(9)
                .padding(14),
            )
            .width(Length::Fixed(310.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(pop_bg)),
                border: Border {
                    color: pop_border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

            let (card_left, arrow_left) =
                self.popover_horizontal_placement(310.0, (self.window_width * 0.37).max(180.0));
            let top_y = self.popover_top_y() + slide;
            let pop = column![
                container(PopoverArrow::up(pop_bg, pop_border))
                    .width(Length::Fixed(310.0))
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: arrow_left,
                    }),
                card,
            ]
            .spacing(0);

            return Some(
                mouse_area(
                    container(pop)
                        .padding(iced::Padding {
                            top: top_y,
                            left: card_left,
                            right: 0.0,
                            bottom: 0.0,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .on_press(Message::CloseOverlays)
                .into(),
            );
        }

        if self.translate_open {
            const LANGS: &[&str] = &[
                "Indonesian",
                "English",
                "Japanese",
                "Korean",
                "Spanish",
                "French",
                "German",
                "Chinese (Simplified)",
                "Arabic",
                "Russian",
            ];
            let picker = pick_list(LANGS, Some(self.translate_target_lang.as_str()), |s| {
                Message::TranslateLangSelected(s.to_string())
            })
            .width(Length::Fill)
            .padding([7, 10])
            .text_size(12.5);

            let card = container(
                column![
                    text("Translate Page").size(13).color(TEXT_MUTED),
                    picker,
                    row![
                        button(
                            container(text("Translate").size(12.5).color(Color::BLACK))
                                .center_x(Length::Fill),
                        )
                        .on_press(Message::ConfirmTranslatePage)
                        .padding([8, 12])
                        .width(Length::Fill)
                        .style(|_, status| Self::accent_btn_style(status, 8.0)),
                        button(
                            container(text("Original").size(12.5).color(TEXT_PRIMARY))
                                .center_x(Length::Fill),
                        )
                        .on_press(Message::RestoreOriginalPage)
                        .padding([8, 12])
                        .width(Length::Fill)
                        .style(|_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                Color::from_rgb8(0x28, 0x2c, 0x3a)
                            } else {
                                Color::from_rgb8(0x20, 0x23, 0x2e)
                            })),
                            border: Border {
                                color: Color::from_rgb8(0x3a, 0x3f, 0x4e),
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    ]
                    .spacing(8),
                ]
                .spacing(10)
                .padding(14),
            )
            .width(Length::Fixed(260.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(pop_bg)),
                border: Border {
                    color: pop_border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

            let (card_left, arrow_left) =
                self.popover_horizontal_placement(260.0, (self.window_width - 280.0).max(180.0));
            let top_y = self.popover_top_y() + slide;
            let pop = column![
                container(PopoverArrow::up(pop_bg, pop_border))
                    .width(Length::Fixed(260.0))
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: arrow_left,
                    }),
                card,
            ]
            .spacing(0);

            return Some(
                mouse_area(
                    container(pop)
                        .padding(iced::Padding {
                            top: top_y,
                            left: card_left,
                            right: 0.0,
                            bottom: 0.0,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .on_press(Message::CloseOverlays)
                .into(),
            );
        }

        None
    }

    fn view_tab_hover_preview(&self) -> Option<Element<'_, Message>> {
        if !self.config.tabs.show_tab_hover_preview || self.tab_menu_id.is_some() || self.drag_active {
            return None;
        }
        let since = self.hovered_tab_since?;
        let elapsed_ms = since.elapsed().as_millis();
        if elapsed_ms < 380 {
            return None;
        }
        let tid = self.hovered_tab?;
        let tab = self.tabs.get_tab(tid)?;
        let title = if tab.title.chars().count() > 30 {
            format!("{}…", tab.title.chars().take(29).collect::<String>())
        } else {
            tab.title.clone()
        };
        let host = crate::ui::favicon_cache::extract_host(&tab.url)
            .unwrap_or_else(|| tab.url.clone());

        let mut col = column![
            text(title).size(12.5).color(TEXT_PRIMARY),
            text(host).size(11).color(TEXT_MUTED),
        ]
        .spacing(2);

        if let Some((thumb_id, ref handle)) = self.hovered_tab_thumb {
            if thumb_id == tid {
                col = col.push(Space::with_height(6)).push(
                    container(
                        image(handle.clone())
                            .width(Length::Fixed(240.0))
                            .height(Length::Fixed(140.0))
                            .content_fit(ContentFit::Cover),
                    )
                    .clip(true)
                    .style(|_| container::Style {
                        border: Border {
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    }),
                );
            }
        }

        let card = container(col.padding(10))
            .width(Length::Fixed(262.0))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x16, 0x19, 0x22))),
                border: Border {
                    color: Color::from_rgb8(0x25, 0x29, 0x35),
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

        let t = (((elapsed_ms - 380) as f32) / 140.0).clamp(0.0, 1.0);
        let slide = (1.0 - (1.0 - t).powi(3)) * 0.0 + (1.0 - t).powi(3) * 8.0;

        if self.config.tabs.tab_layout == TabLayout::Horizontal {
            let tab_cx = self.horiz_tab_center_x(tid);
            let card_left = (tab_cx - 131.0).clamp(8.0, (self.window_width - 270.0).max(8.0));
            let arrow_left = (tab_cx - card_left - 8.0).clamp(16.0, 230.0);
            let pop = column![
                container(PopoverArrow::up(
                    Color::from_rgb8(0x16, 0x19, 0x22),
                    Color::from_rgb8(0x25, 0x29, 0x35),
                ))
                .width(Length::Fixed(262.0))
                .padding(iced::Padding {
                    top: 0.0,
                    left: arrow_left,
                    right: 0.0,
                    bottom: 0.0,
                }),
                card,
            ]
            .spacing(0);
            return Some(
                container(pop)
                    .padding(iced::Padding {
                        top: 34.0 + slide,
                        left: card_left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .into(),
            );
        }

        let arrow = container(PopoverArrow::left(
            Color::from_rgb8(0x16, 0x19, 0x22),
            Color::from_rgb8(0x25, 0x29, 0x35),
        ))
        .padding(iced::Padding {
            top: 16.0,
            left: 0.0,
            right: 0.0,
            bottom: 0.0,
        });

        let pop = row![arrow, card].spacing(0).align_y(Alignment::Start);
        let top = (self.tab_row_top(tid) - 4.0).max(42.0);

        Some(
            container(pop)
                .padding(iced::Padding {
                    top,
                    left: self.sidebar_width + 2.0 + slide,
                    right: 0.0,
                    bottom: 0.0,
                })
                .into(),
        )
    }

    fn view_tab_menu(&self, tid: u64) -> Option<Element<'_, Message>> {
        let tab = self.tabs.get_tab(tid)?;
        let sep = || -> Element<'_, Message> {
            container(
                container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| {
                    container::Style {
                        background: Some(Background::Color(Color::from_rgb8(0x23, 0x27, 0x33))),
                        ..container::Style::default()
                    }
                }),
            )
            .padding([4, 8])
            .into()
        };
        let menu_item = |label: &'static str, danger: bool, msg: Message| -> Element<'_, Message> {
            let txt_col = if danger {
                Color::from_rgb8(0xf8, 0x71, 0x71)
            } else {
                TEXT_PRIMARY
            };
            button(text(label).size(13).color(txt_col))
                .on_press(msg)
                .padding([8, 12])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x22, 0x26, 0x33)))
                    } else {
                        None
                    },
                    text_color: txt_col,
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                })
                .into()
        };

        let items = column![
            menu_item("New Tab", false, Message::NewTab),
            sep(),
            menu_item("Reload Tab", false, Message::ReloadTab(tid)),
            menu_item(
                if tab.is_pinned { "Unpin Tab" } else { "Pin Tab" },
                false,
                Message::TogglePinTab(tid),
            ),
            menu_item(
                if tab.is_muted { "Unmute Tab" } else { "Mute Tab" },
                false,
                Message::ToggleMuteTab(tid),
            ),
            menu_item(
                "Split View with This Tab",
                false,
                Message::OpenInSplitView(tid),
            ),
            menu_item("Unload Tab (Sleep)", false, Message::SleepTab(tid)),
            menu_item("Duplicate Tab", false, Message::DuplicateTab(tid)),
            sep(),
            menu_item("Close Tab", true, Message::CloseTab(tid)),
            menu_item("Close Other Tabs", false, Message::CloseOtherTabs(tid)),
        ]
        .spacing(2)
        .padding(8)
        .width(Length::Fixed(224.0));

        let card = container(items).style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x16, 0x19, 0x22))),
            border: Border {
                color: Color::from_rgb8(0x28, 0x2c, 0x38),
                width: 1.0,
                radius: 12.0.into(),
            },
            ..container::Style::default()
        });

        let arrow = container(PopoverArrow::left(
            Color::from_rgb8(0x16, 0x19, 0x22),
            Color::from_rgb8(0x28, 0x2c, 0x38),
        ))
        .padding(iced::Padding {
            top: 16.0,
            left: 0.0,
            right: 0.0,
            bottom: 0.0,
        });
        let pop = row![arrow, card].spacing(0).align_y(Alignment::Start);
        let top = (self.tab_row_top(tid) - 4.0).max(42.0);
        let slide = self.popover_slide_offset();

        let backdrop = mouse_area(
            container(pop)
                .padding(iced::Padding {
                    top,
                    left: self.sidebar_width + 2.0 + slide,
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(Message::CloseOverlays);

        Some(backdrop.into())
    }

    fn view_startpage(&self) -> Element<'_, Message> {
        let brand = row![
            image(self.logo_start_handle.clone()).width(64).height(64),
            text("Shoclaw")
                .size(32)
                .font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..iced::Font::DEFAULT
                })
                .color(TEXT_PRIMARY),
        ]
        .spacing(14)
        .align_y(Alignment::Center);

        let search_input = text_input(
            &format!(
                "Search with {} or enter address",
                self.active_search_engine_name()
            ),
            &self.startpage_query,
        )
        .on_input(Message::StartpageQueryChanged)
        .on_submit(Message::StartpageSubmitted)
        .padding([13, 10])
        .size(14.5)
        .width(Length::Fill)
        .style(|_, _| text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            icon: TEXT_MUTED,
            placeholder: TEXT_MUTED,
            value: TEXT_PRIMARY,
            selection: ACCENT_SOFT,
        });

        let omnibar = container(
            row![
                self.engine_visual(&self.config.general.search_engine, 20.0),
                search_input,
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .padding([0, 20]),
        )
        .width(Length::Fixed(740.0))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x18, 0x1c, 0x25))),
            border: Border {
                color: Color::from_rgb8(0x28, 0x2d, 0x3a),
                width: 1.0,
                radius: 999.0.into(),
            },
            ..container::Style::default()
        });

        let limit = match self.config.startpage.shortcut_rows {
            1 => 7,
            2 => 14,
            _ => self.config.shortcuts.len(),
        };
        let mut sc_grid = column![].spacing(10).align_x(Alignment::Center);
        let mut current_row = row![].spacing(12).align_y(Alignment::Center);
        let mut row_len = 0usize;
        for (idx, sc) in self.config.shortcuts.iter().take(limit).enumerate() {
            let u = sc.url.clone();
            let initial = sc
                .name
                .chars()
                .next()
                .unwrap_or('S')
                .to_uppercase()
                .to_string();
            let accent = self.ui_accent();
            let accent_soft = self.ui_accent_soft();
            let sc_icon: Element<'_, Message> = if let Some(h) = self.favicons.get_cached_handle(&sc.url) {
                image(h).width(26).height(26).into()
            } else {
                container(text(initial).size(14).color(accent))
                    .width(Length::Fixed(28.0))
                    .height(Length::Fixed(28.0))
                    .center_x(Length::Fixed(28.0))
                    .center_y(Length::Fixed(28.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(accent_soft)),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.4),
                            width: 1.0,
                            radius: 99.0.into(),
                        },
                        ..container::Style::default()
                    })
                    .into()
            };
            let card = mouse_area(
                button(
                    column![
                        sc_icon,
                        text(sc.name.clone()).size(12).color(TEXT_PRIMARY),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center)
                    .width(Length::Fill),
                )
                .on_press(Message::OpenShortcut(u))
                .padding([14, 10])
                .width(Length::Fixed(92.0))
                .height(Length::Fixed(86.0))
                .style(move |_theme, status| button::Style {
                    background: Some(Background::Color(if matches!(
                        status,
                        button::Status::Hovered
                    ) {
                        Color::from_rgba(0.14, 0.16, 0.22, 0.92)
                    } else {
                        Color::from_rgba(0.08, 0.09, 0.13, 0.82)
                    })),
                    text_color: TEXT_PRIMARY,
                    border: Border {
                        color: if matches!(status, button::Status::Hovered) {
                            accent
                        } else {
                            BORDER_SUBTLE
                        },
                        width: 1.0,
                        radius: 14.0.into(),
                    },
                    ..button::Style::default()
                }),
            )
            .on_right_press(Message::OpenShortcutMenu(idx));
            current_row = current_row.push(card);
            row_len += 1;
            if row_len == 7 {
                sc_grid = sc_grid.push(current_row);
                current_row = row![].spacing(12).align_y(Alignment::Center);
                row_len = 0;
            }
        }

        let accent = self.ui_accent();
        let add_card = button(
            container(
                image(self.icons.plus_muted.clone())
                    .width(Length::Fixed(20.0))
                    .height(Length::Fixed(20.0)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
        )
        .on_press(Message::ToggleAddShortcut)
        .width(Length::Fixed(68.0))
        .height(Length::Fixed(68.0))
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                Color::from_rgba(0.14, 0.16, 0.22, 0.96)
            } else {
                Color::from_rgba(0.095, 0.11, 0.15, 0.92)
            })),
            border: Border {
                color: if matches!(status, button::Status::Hovered) {
                    accent
                } else {
                    Color::TRANSPARENT
                },
                width: if matches!(status, button::Status::Hovered) {
                    1.0
                } else {
                    0.0
                },
                radius: 16.0.into(),
            },
            ..button::Style::default()
        });
        current_row = current_row.push(add_card);
        sc_grid = sc_grid.push(current_row);

        let slide = self.popover_slide_offset();
        let popover_slot: Element<'_, Message> = if self.adding_shortcut {
            container(self.view_shortcut_popover_card())
                .padding(iced::Padding {
                    top: slide,
                    left: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                })
                .height(Length::Fixed(225.0))
                .align_y(iced::alignment::Vertical::Top)
                .into()
        } else {
            Space::with_height(Length::Fixed(225.0)).into()
        };

        let mut center_col = column![Space::with_height(Length::FillPortion(3))]
            .spacing(4)
            .align_x(Alignment::Center)
            .width(Length::Fill);

        if self.config.startpage.show_logo {
            center_col = center_col.push(brand).push(Space::with_height(22));
        }
        if self.config.startpage.show_search {
            center_col = center_col.push(omnibar).push(Space::with_height(24));
        }
        if self.config.startpage.show_shortcuts {
            center_col = center_col.push(sc_grid);
        }
        if self.config.startpage.show_recent_activity {
            let mut recent_row = row![].spacing(12).align_y(Alignment::Center);
            let mut any_card = false;
            if self.config.startpage.recent_visited {
                if let Some(h) = self.history.entries.first() {
                    any_card = true;
                    let u = h.url.clone();
                    let t = if h.title.chars().count() > 24 {
                        format!("{}…", h.title.chars().take(23).collect::<String>())
                    } else {
                        h.title.clone()
                    };
                    recent_row = recent_row.push(
                        button(
                            column![
                                text("Recent Visit").size(10.5).color(ACCENT),
                                text(t).size(12.5).color(TEXT_PRIMARY),
                            ]
                            .spacing(4),
                        )
                        .on_press(Message::OpenShortcut(u))
                        .padding([10, 14])
                        .width(Length::Fixed(210.0))
                        .style(|_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                Color::from_rgba(0.14, 0.16, 0.22, 0.92)
                            } else {
                                Color::from_rgba(0.08, 0.09, 0.13, 0.82)
                            })),
                            border: Border {
                                color: BORDER_SUBTLE,
                                width: 1.0,
                                radius: 12.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    );
                }
            }
            if self.config.startpage.recent_bookmarks {
                if let Some(bm) = self.bookmarks.entries.iter().rev().find(|b| !b.is_separator()) {
                    any_card = true;
                    let u = bm.url.clone();
                    let t = if bm.title.chars().count() > 24 {
                        format!("{}…", bm.title.chars().take(23).collect::<String>())
                    } else {
                        bm.title.clone()
                    };
                    recent_row = recent_row.push(
                        button(
                            column![
                                text("Recent Bookmark").size(10.5).color(ACCENT),
                                text(t).size(12.5).color(TEXT_PRIMARY),
                            ]
                            .spacing(4),
                        )
                        .on_press(Message::OpenShortcut(u))
                        .padding([10, 14])
                        .width(Length::Fixed(210.0))
                        .style(|_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                Color::from_rgba(0.14, 0.16, 0.22, 0.92)
                            } else {
                                Color::from_rgba(0.08, 0.09, 0.13, 0.82)
                            })),
                            border: Border {
                                color: BORDER_SUBTLE,
                                width: 1.0,
                                radius: 12.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    );
                }
            }
            if self.config.startpage.recent_download {
                if let Some(dl) = self.downloads.entries.first() {
                    any_card = true;
                    let f = if dl.filename.chars().count() > 24 {
                        format!("{}…", dl.filename.chars().take(23).collect::<String>())
                    } else {
                        dl.filename.clone()
                    };
                    recent_row = recent_row.push(
                        button(
                            column![
                                text("Recent Download").size(10.5).color(ACCENT),
                                text(f).size(12.5).color(TEXT_PRIMARY),
                            ]
                            .spacing(4),
                        )
                        .on_press(Message::OpenInternalPage("shoclaw://downloads".to_string()))
                        .padding([10, 14])
                        .width(Length::Fixed(210.0))
                        .style(|_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                Color::from_rgba(0.14, 0.16, 0.22, 0.92)
                            } else {
                                Color::from_rgba(0.08, 0.09, 0.13, 0.82)
                            })),
                            border: Border {
                                color: BORDER_SUBTLE,
                                width: 1.0,
                                radius: 12.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    );
                }
            }
            if any_card {
                center_col = center_col.push(Space::with_height(18)).push(recent_row);
            }
        }
        center_col = center_col
            .push(Space::with_height(10))
            .push(popover_slot)
            .push(Space::with_height(Length::FillPortion(1)));

        let fg = mouse_area(
            container(center_col)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.04, 0.047, 0.07, 0.22))),
                    ..container::Style::default()
                }),
        )
        .on_press(Message::CloseOverlays);

        if let Some(ref wp) = self.wallpaper_handle {
            let bg_img = image(wp.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover);
            stack![bg_img, fg].width(Length::Fill).height(Length::Fill).into()
        } else {
            let solid_bg = if self.config.startpage.wallpaper == "pure_black" {
                Color::BLACK
            } else {
                Color::from_rgb8(0x0e, 0x11, 0x17)
            };
            container(fg)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(solid_bg)),
                    ..container::Style::default()
                })
                .into()
        }
    }

    fn view_devtools_pane(&self) -> Option<Element<'_, Message>> {
        if !self.devtools_open {
            return None;
        }
        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let header = container(
            row![
                text("DevTools").size(12.5).color(TEXT_PRIMARY),
                Space::with_width(Length::Fill),
                button(
                    text(if self.devtools_bottom {
                        "Dock Right"
                    } else {
                        "Dock Bottom"
                    })
                    .size(11)
                    .color(accent)
                )
                .on_press(Message::ToggleDevToolsDock)
                .padding([3, 8])
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(accent_soft))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 6.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }),
                Self::svg_btn(
                    self.icons.close.clone(),
                    11.0,
                    Message::ToggleDevTools,
                    true,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .padding([4, 10]),
        )
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(BG_CHROME)),
            ..container::Style::default()
        });

        let vp: Element<'_, Message> = if let Some(ref wv) = self.devtools_webview {
            CefViewport::view(
                u64::MAX - 1,
                Some(wv.frame_buffer()),
                self.devtools_focused,
                Message::DevToolsViewport,
            )
        } else {
            container(
                text("Open a website first, then press F12 to inspect.")
                    .size(12.5)
                    .color(TEXT_MUTED),
            )
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(BG_SURFACE)),
                ..container::Style::default()
            })
            .into()
        };

        let mut panel = container(column![header, vp]).style(|_| container::Style {
            background: Some(Background::Color(BG_SURFACE)),
            ..container::Style::default()
        });
        let (pane_w, pane_h) = self.devtools_pane_dims();
        panel = if self.devtools_bottom {
            panel.width(Length::Fill).height(Length::Fixed(pane_h))
        } else {
            panel.width(Length::Fixed(pane_w)).height(Length::Fill)
        };
        Some(panel.into())
    }

    fn view_primary_pane(&self) -> Element<'_, Message> {
        let active = self.tabs.active_tab();
        let active_url = active.map(|t| t.url.as_str()).unwrap_or("shoclaw://start");
        let is_loading = active
            .map(|t| t.is_loading && !is_internal_page(&t.url))
            .unwrap_or(false);

        let pane: Element<'_, Message> = if active_url == "shoclaw://downloads" {
            self.view_downloads_page()
        } else if active_url == "shoclaw://history" {
            self.view_history_page()
        } else if active_url == "shoclaw://settings" {
            self.view_settings_page()
        } else if is_internal_page(active_url) {
            self.view_startpage()
        } else {
            let tab_id = active.map(|t| t.id).unwrap_or(0);
            let frame = active.and_then(|t| t.webview.as_ref().map(|w| w.frame_buffer()));
            let vp = CefViewport::view(tab_id, frame, self.viewport_focused, Message::Viewport);
            if self.responsive_mode {
                let (rw, rh) = self.responsive_size;
                let preset_btn = |lbl: &'static str, pw: i32, ph: i32| {
                    let act = rw == pw && rh == ph;
                    button(text(lbl).size(11.5).color(if act { TEXT_PRIMARY } else { TEXT_MUTED }))
                        .on_press(Message::SetResponsiveSize(pw, ph))
                        .padding([4, 10])
                        .style(move |_, _| button::Style {
                            background: Some(Background::Color(if act {
                                ACCENT_SOFT
                            } else {
                                BG_SURFACE
                            })),
                            border: Border {
                                color: if act { ACCENT } else { BORDER_SUBTLE },
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..button::Style::default()
                        })
                };
                let bar = container(
                    row![
                        preset_btn("iPhone 15", 393, 852),
                        preset_btn("Pixel 8", 412, 915),
                        preset_btn("iPad", 768, 1024),
                        preset_btn("Laptop", 1280, 720),
                        Space::with_width(8),
                        text(format!("{} × {}", rw, rh)).size(12).color(ACCENT),
                        button(text("Rotate").size(11.5).color(TEXT_PRIMARY))
                            .on_press(Message::RotateResponsive)
                            .padding([4, 10])
                            .style(|_, _| button::Style {
                                background: Some(Background::Color(BG_SURFACE)),
                                border: Border {
                                    radius: 7.0.into(),
                                    ..Border::default()
                                },
                                ..button::Style::default()
                            }),
                        Space::with_width(Length::Fill),
                        Self::svg_btn(
                            self.icons.close.clone(),
                            12.0,
                            Message::ToggleResponsiveMode,
                            true,
                        ),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .padding([6, 12]),
                )
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(BG_CHROME)),
                    ..container::Style::default()
                });

                let framed = container(
                    container(vp)
                        .width(Length::Fixed(rw as f32))
                        .height(Length::Fixed(rh as f32))
                        .style(|_| container::Style {
                            border: Border {
                                color: ACCENT,
                                width: 1.2,
                                radius: 10.0.into(),
                            },
                            ..container::Style::default()
                        }),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x09, 0x0b, 0x10))),
                    ..container::Style::default()
                });

                column![bar, framed]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            } else {
                vp
            }
        };

        if is_loading {
            column![CometProgressBar::view(), pane]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            pane
        }
    }

    fn view_split_pane(&self, sid: u64) -> Option<Element<'_, Message>> {
        let tab = self.tabs.get_tab(sid)?;
        let title_str = if tab.title.chars().count() > 36 {
            format!("{}…", tab.title.chars().take(35).collect::<String>())
        } else {
            tab.title.clone()
        };
        let header = container(
            row![
                text(title_str).size(12).color(TEXT_MUTED),
                Space::with_width(Length::Fill),
                button(text("Swap").size(11).color(ACCENT))
                    .on_press(Message::SwapSplitPanes)
                    .padding([3, 8])
                    .style(|_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(ACCENT_SOFT))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 6.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                Self::svg_btn(
                    self.icons.close.clone(),
                    11.0,
                    Message::CloseSplitView,
                    true
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .padding([3, 8]),
        )
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(BG_SURFACE)),
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                ..Border::default()
            },
            ..container::Style::default()
        });

        let vp = if is_internal_page(&tab.url) {
            self.view_startpage()
        } else {
            let frame = tab.webview.as_ref().map(|w| w.frame_buffer());
            CefViewport::view(sid, frame, self.split_focused, Message::SplitViewport)
        };

        Some(
            container(column![header, vp])
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    border: Border {
                        color: BORDER_SUBTLE,
                        width: 1.0,
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into(),
        )
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mut content_row = row![self.view_primary_pane()]
            .width(Length::Fill)
            .height(Length::Fill);

        if let Some(sid) = self.split_tab_id {
            if let Some(split_el) = self.view_split_pane(sid) {
                content_row = content_row.push(split_el);
            }
        }

        let accent = self.ui_accent();
        let resizing_dt = self.resizing_devtools;
        let content_area: Element<'_, Message> = if let Some(dt) = self.view_devtools_pane() {
            if self.devtools_bottom {
                let dt_sash = mouse_area(
                    container(Space::new(Length::Fill, Length::Fixed(4.0)))
                        .width(Length::Fill)
                        .height(Length::Fixed(4.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(if resizing_dt {
                                accent
                            } else {
                                Color::from_rgb8(0x16, 0x1a, 0x24)
                            })),
                            ..container::Style::default()
                        }),
                )
                .on_press(Message::StartDevToolsResize)
                .interaction(iced::mouse::Interaction::ResizingVertically);
                column![content_row, dt_sash, dt]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            } else {
                let dt_sash = mouse_area(
                    container(Space::new(Length::Fixed(4.0), Length::Fill))
                        .width(Length::Fixed(4.0))
                        .height(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(if resizing_dt {
                                accent
                            } else {
                                Color::from_rgb8(0x16, 0x1a, 0x24)
                            })),
                            ..container::Style::default()
                        }),
                )
                .on_press(Message::StartDevToolsResize)
                .interaction(iced::mouse::Interaction::ResizingHorizontally);
                row![content_row, dt_sash, dt]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            }
        } else {
            content_row.into()
        };

        let resizing_sb = self.resizing_sidebar;
        let sb_sash: Option<Element<'_, Message>> = if self.config.tabs.tab_layout
            != TabLayout::Horizontal
            && self.sidebar_width >= 1.0
        {
            Some(
                mouse_area(
                    container(Space::new(Length::Fixed(4.0), Length::Fill))
                        .width(Length::Fixed(4.0))
                        .height(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(if resizing_sb {
                                accent
                            } else {
                                Color::from_rgb8(0x16, 0x1a, 0x24)
                            })),
                            ..container::Style::default()
                        }),
                )
                .on_press(Message::StartSidebarResize)
                .interaction(iced::mouse::Interaction::ResizingHorizontally)
                .into(),
            )
        } else {
            None
        };

        let mut body = row![].width(Length::Fill).height(Length::Fill);
        if self.config.sidebar.position_right {
            body = body.push(content_area);
            if let Some(drawer) = self.view_sliding_drawer() {
                body = body.push(drawer);
            }
            if let Some(sash) = sb_sash {
                body = body.push(sash);
            }
            if let Some(sb) = self.view_sidebar() {
                body = body.push(sb);
            }
        } else {
            if let Some(sb) = self.view_sidebar() {
                body = body.push(sb);
            }
            if let Some(sash) = sb_sash {
                body = body.push(sash);
            }
            if let Some(drawer) = self.view_sliding_drawer() {
                body = body.push(drawer);
            }
            body = body.push(content_area);
        }

        let mut chrome = column![].width(Length::Fill).height(Length::Fill);
        if self.config.tabs.tab_layout == TabLayout::Horizontal {
            chrome = chrome.push(self.view_horizontal_tabbar());
        }
        chrome = chrome.push(self.view_topbar());
        if let Some(bm_bar) = self.view_bookmarks_toolbar() {
            chrome = chrome.push(bm_bar);
        }
        chrome = chrome.push(body);

        let mut layers = stack![chrome];
        if let Some(preview) = self.view_tab_hover_preview() {
            layers = layers.push(preview);
        }
        if let Some(suggest) = self.view_suggest_dropdown() {
            layers = layers.push(suggest);
        }
        if let Some(picker) = self.view_engine_picker_overlay() {
            layers = layers.push(picker);
        }
        if let Some(site_ctrl) = self.view_site_controls_overlays() {
            layers = layers.push(site_ctrl);
        }
        if let Some(bm_pop) = self.view_bookmark_popover_overlay() {
            layers = layers.push(bm_pop);
        }
        if let Some(dl_pop) = self.view_downloads_popover_overlay() {
            layers = layers.push(dl_pop);
        }
        if let Some(folder_pop) = self.view_folder_dropdown_overlay() {
            layers = layers.push(folder_pop);
        }
        if let Some(tid) = self.tab_menu_id {
            if let Some(menu) = self.view_tab_menu(tid) {
                layers = layers.push(menu);
            }
        }
        if let Some(dl_menu) = self.view_download_menu_overlay() {
            layers = layers.push(dl_menu);
        }
        if let Some(web_menu) = self.view_web_context_menu_overlay() {
            layers = layers.push(web_menu);
        }
        if let Some(chrome_menu) = self.view_chrome_context_menu_overlay() {
            layers = layers.push(chrome_menu);
        }
        if let Some(sc_menu) = self.view_shortcut_menu_overlay() {
            layers = layers.push(sc_menu);
        }
        if let Some(pw_offer) = self.view_password_offer_overlay() {
            layers = layers.push(pw_offer);
        }
        if let Some(app_menu) = self.view_app_menu_overlay() {
            layers = layers.push(app_menu);
        }
        if let Some(find_bar) = self.view_find_bar_overlay() {
            layers = layers.push(find_bar);
        }
        if let Some(ext_modal) = self.view_external_protocol_modal() {
            layers = layers.push(ext_modal);
        }
        if let Some(perm_modal) = self.view_site_permission_modal() {
            layers = layers.push(perm_modal);
        }
        if let Some(cont_modal) = self.view_container_modal_overlay() {
            layers = layers.push(cont_modal);
        }
        if let Some(confirm_modal) = self.view_confirm_dialog_overlay() {
            layers = layers.push(confirm_modal);
        }
        if let Some(split_zone) = self.view_drag_split_zone_overlay() {
            layers = layers.push(split_zone);
        }
        if let Some(lifted) = self.view_drag_lifted_tab_overlay() {
            layers = layers.push(lifted);
        }
        if let Some(drag_ghost) = self.view_drag_preview_overlay() {
            layers = layers.push(drag_ghost);
        }

        layers.into()
    }

    fn view_confirm_dialog_overlay(&self) -> Option<Element<'_, Message>> {
        let (title, body, cancel_msg, ok_label, ok_msg) = if self.pending_confirm_quit {
            (
                format!("Quit Shoclaw Browser?"),
                format!(
                    "You have {} open tabs. Are you sure you want to quit?",
                    self.tabs.tab_count()
                ),
                Message::DismissConfirmQuit,
                "Quit",
                Message::ConfirmQuitNow,
            )
        } else if let Some(keep_id) = self.pending_confirm_close_others {
            let count = self
                .tabs
                .tabs
                .iter()
                .filter(|t| t.id != keep_id && !t.is_pinned)
                .count();
            (
                "Close multiple tabs?".to_string(),
                format!("Close {} other unpinned tabs?", count),
                Message::DismissConfirmCloseOthers,
                "Close Tabs",
                Message::ConfirmCloseOthersNow(keep_id),
            )
        } else {
            return None;
        };

        let card = container(
            column![
                text(title).size(15).color(TEXT_PRIMARY),
                text(body).size(12.5).color(TEXT_MUTED),
                row![
                    Space::with_width(Length::Fill),
                    button(text("Cancel").size(12.5).color(TEXT_PRIMARY))
                        .on_press(cancel_msg.clone())
                        .padding([7, 16])
                        .style(|_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                Color::from_rgb8(0x28, 0x2c, 0x3a)
                            } else {
                                Color::from_rgb8(0x20, 0x23, 0x2e)
                            })),
                            border: Border {
                                color: Color::from_rgb8(0x3a, 0x3f, 0x4e),
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    button(text(ok_label).size(12.5).color(Color::BLACK))
                        .on_press(ok_msg)
                        .padding([7, 18])
                        .style(|_, status| Self::accent_btn_style(status, 999.0)),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .padding(20),
        )
        .width(Length::Fixed(380.0))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x18, 0x1a, 0x22))),
            border: Border {
                color: Color::from_rgb8(0x2c, 0x30, 0x3e),
                width: 1.0,
                radius: 14.0.into(),
            },
            ..container::Style::default()
        });

        Some(
            mouse_area(
                container(card)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.55))),
                        ..container::Style::default()
                    }),
            )
            .on_press(cancel_msg)
            .into(),
        )
    }

    fn view_drag_split_zone_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.drag_active || !self.drag_split_target {
            return None;
        }
        let sb_w = self.sidebar_width;
        let top_min = self.popover_top_y() + 2.0;
        let vp_left = if sb_w >= 1.0
            && self.config.tabs.tab_layout != TabLayout::Horizontal
            && !self.config.sidebar.position_right
        {
            sb_w
        } else {
            0.0
        };
        let vp_w = (self.window_width - sb_w).max(200.0);
        let zone_left = vp_left + vp_w * 0.50;
        let zone_w = (vp_w * 0.50 - 10.0).max(120.0);

        let zone = container(
            container(
                text("Drop here for Split View")
                    .size(15)
                    .color(ACCENT),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.976, 0.451, 0.086, 0.14))),
                border: Border {
                    color: ACCENT,
                    width: 2.0,
                    radius: 14.0.into(),
                },
                ..container::Style::default()
            }),
        )
        .width(Length::Fixed(zone_w))
        .height(Length::Fill);

        Some(
            container(zone)
                .padding(iced::Padding {
                    top: top_min,
                    left: zone_left,
                    right: 8.0,
                    bottom: 8.0,
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        )
    }

    fn view_drag_lifted_tab_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.drag_active {
            return None;
        }
        let (drag_tid, _, _) = self.dragging_tab?;
        let tab = self.tabs.get_tab(drag_tid)?;
        let accent = self.ui_accent();
        let is_horizontal = self.config.tabs.tab_layout == TabLayout::Horizontal;
        let (cx, cy) = self.cursor_pos;

        if is_horizontal {
            let (pin_x, pin_stride, reg_x, reg_stride) = self.horiz_tab_metrics();
            let reg_w = self.horiz_regular_tab_width();
            let pill_w = if tab.is_pinned { 34.0 } else { reg_w };

            let group_len = self
                .tabs
                .tabs
                .iter()
                .filter(|t| t.is_pinned == tab.is_pinned)
                .count();
            let (min_x, max_x) = if tab.is_pinned {
                let end = pin_x + (group_len.saturating_sub(1) as f32) * pin_stride;
                (pin_x, end.max(pin_x))
            } else {
                let end = reg_x + (group_len.saturating_sub(1) as f32) * reg_stride;
                (reg_x, end.max(reg_x))
            };
            let left = (cx - pill_w * 0.5).clamp(min_x, max_x);

            let content: Element<'_, Message> = if tab.is_pinned {
                container(self.tab_visual(&tab.url, tab.is_loading, 16.0))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .into()
            } else {
                let max_chars = ((reg_w - 40.0) / 6.8).floor().clamp(6.0, 20.0) as usize;
                let short = if tab.title.chars().count() > max_chars {
                    format!(
                        "{}…",
                        tab.title
                            .chars()
                            .take(max_chars.saturating_sub(1))
                            .collect::<String>()
                    )
                } else {
                    tab.title.clone()
                };
                row![
                    self.tab_visual(&tab.url, tab.is_loading, 15.0),
                    text(short)
                        .size(12)
                        .color(TEXT_PRIMARY)
                        .wrapping(text::Wrapping::None),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .padding([0, 8])
                .into()
            };

            let lifted = container(content)
                .width(Length::Fixed(pill_w))
                .height(Length::Fixed(30.0))
                .center_y(Length::Fixed(30.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x1b, 0x21, 0x30))),
                    border: Border {
                        color: accent,
                        width: 1.5,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                });

            return Some(
                container(lifted)
                    .padding(iced::Padding {
                        top: 4.0,
                        left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
            );
        }

        let sb_w = self.sidebar_width;
        if sb_w < 1.0 {
            return None;
        }
        let is_compact = sb_w < 110.0;
        let (reg_y, row_h, row_stride, pin_y) = self.vertical_tab_metrics();
        let group_len = self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.is_pinned == tab.is_pinned)
            .count();

        let (pill_w, pill_h, left, top) = if tab.is_pinned && !is_compact {
            let pin_start_x = if self.config.sidebar.position_right {
                self.window_width - sb_w + 8.0
            } else {
                8.0
            };
            let w = ((sb_w - 16.0 - 6.0 * (group_len.saturating_sub(1) as f32))
                / (group_len.max(1) as f32))
                .max(24.0);
            let max_x = pin_start_x + (group_len.saturating_sub(1) as f32) * (w + 6.0);
            (
                w,
                34.0,
                (cx - w * 0.5).clamp(pin_start_x, max_x.max(pin_start_x)),
                pin_y,
            )
        } else {
            let w = (sb_w - 16.0).max(34.0);
            let x = if self.config.sidebar.position_right {
                self.window_width - sb_w + 8.0
            } else {
                8.0
            };
            let (min_y, max_y, h) = if tab.is_pinned {
                let end = pin_y + (group_len.saturating_sub(1) as f32) * 38.0;
                (pin_y, end.max(pin_y), 34.0)
            } else {
                let end = reg_y + (group_len.saturating_sub(1) as f32) * row_stride;
                (reg_y, end.max(reg_y), row_h)
            };
            (w, h, x, (cy - h * 0.5).clamp(min_y, max_y))
        };

        let is_logo_tab =
            tab.url.is_empty() || tab.url == "about:blank" || tab.url == "shoclaw://start";
        let ico = if tab.is_pinned {
            self.tab_visual(&tab.url, tab.is_loading, if is_logo_tab { 22.0 } else { 16.0 })
        } else if is_logo_tab {
            self.tab_visual(&tab.url, tab.is_loading, if is_compact { 26.0 } else { 20.0 })
        } else {
            self.tab_visual(&tab.url, tab.is_loading, 16.0)
        };

        let content: Element<'_, Message> = if is_compact || tab.is_pinned {
            container(ico)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
        } else {
            let short = if tab.title.chars().count() > 17 {
                format!("{}…", tab.title.chars().take(16).collect::<String>())
            } else {
                tab.title.clone()
            };
            row![
                ico,
                text(short)
                    .size(12.5)
                    .color(TEXT_PRIMARY)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .padding([0, 10])
            .into()
        };

        let lifted = container(content)
            .width(Length::Fixed(pill_w))
            .height(Length::Fixed(pill_h))
            .center_y(Length::Fixed(pill_h))
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x1b, 0x21, 0x30))),
                border: Border {
                    color: accent,
                    width: 1.5,
                    radius: if is_compact || tab.is_pinned {
                        10.0.into()
                    } else {
                        8.0.into()
                    },
                },
                ..container::Style::default()
            });

        Some(
            container(lifted)
                .padding(iced::Padding {
                    top,
                    left,
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        )
    }

    fn view_drag_preview_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.drag_active {
            return None;
        }
        let (cx, cy) = self.cursor_pos;
        let is_horizontal = self.config.tabs.tab_layout == TabLayout::Horizontal;
        let sb_w = self.sidebar_width;
        let in_bar = if is_horizontal {
            cy <= 54.0
        } else if sb_w >= 1.0 {
            if self.config.sidebar.position_right {
                cx >= self.window_width - sb_w - 18.0
            } else {
                cx <= sb_w + 18.0
            }
        } else {
            false
        };
        if in_bar {
            return None;
        }
        let accent = self.ui_accent();
        let (drag_tid, _, _) = self.dragging_tab?;
        let tab = self.tabs.get_tab(drag_tid)?;
        let title = if tab.title.chars().count() > 24 {
            format!("{}…", tab.title.chars().take(23).collect::<String>())
        } else {
            tab.title.clone()
        };

        let mut col = column![
            row![
                self.tab_visual(&tab.url, false, 14.0),
                text(title).size(12).color(TEXT_PRIMARY),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(6);

        if let Some(ref handle) = self.drag_thumb {
            col = col.push(
                container(
                    image(handle.clone())
                        .width(Length::Fixed(186.0))
                        .height(Length::Fixed(104.0))
                        .content_fit(ContentFit::Cover),
                )
                .clip(true)
                .style(|_| container::Style {
                    border: Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..container::Style::default()
                }),
            );
        }

        let card = container(col.padding(8))
            .width(Length::Fixed(204.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.086, 0.098, 0.133, 0.96))),
                border: Border {
                    color: accent,
                    width: 1.5,
                    radius: 10.0.into(),
                },
                ..container::Style::default()
            });

        let left = (cx + 18.0).clamp(8.0, (self.window_width - 216.0).max(8.0));
        let top = (cy - 16.0).clamp(40.0, (self.window_height - 148.0).max(40.0));

        Some(
            container(card)
                .padding(iced::Padding {
                    top,
                    left,
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        )
    }
}

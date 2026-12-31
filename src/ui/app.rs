use crate::ipc::{CurlDoh, NoConsole};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Instant;

use iced::widget::{column, container, image, mouse_area, row, stack, Space};
use iced::{window, Background, Color, Element, Event, Length, Task, Theme};

use crate::browser::navigation;
use crate::config::{Config, SidebarMode, TabLayout};
use crate::engine::{CefTabHandle, EngineEvent};
use crate::storage::{
    BookmarkStore, DownloadStore, HistoryStore, PasswordStore, PermissionState, SessionState,
    SessionTab, SitePermissionKind, SitePrefsStore,
};
use crate::tab::TabManager;
use crate::ui::favicon_cache::FaviconCache;
use crate::ui::icons;
use crate::ui::layout::UiLayout;
use crate::ui::viewport::ViewportInput;

const LOGO_BYTES: &[u8] = include_bytes!("../../assets/logo.png");
const WALLPAPER_1_BYTES: &[u8] = include_bytes!("../../assets/ixo_bg1.jpg");
const WALLPAPER_2_BYTES: &[u8] = include_bytes!("../../assets/ixo_bg2.jpg");
const WALLPAPER_PRIVATE_BYTES: &[u8] = include_bytes!("../../assets/ixo_bg_private.jpg");

pub(super) const ACCENT: Color = Color::from_rgb(0.976, 0.451, 0.086); // #f97316
pub(super) const ACCENT_SOFT: Color = Color::from_rgb(0.212, 0.133, 0.086);

pub(super) const SIDEBAR_COMPACT_W: f32 = 54.0;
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
    AiAssistant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ActiveDrawer {
    None,
    Bookmarks,
    History,
    Passwords,
    Customize,
    Scratchpad,
    Ai,
    Reminders,
    WebPanel(usize),
    AddWebPanel,
}

pub(super) struct LiveWebPanel {
    pub(super) tab_id: u64,
    pub(super) webview: CefTabHandle,
    pub(super) size: (i32, i32),
    pub(super) hidden_since: Option<Instant>,
    pub(super) is_frozen: bool,
    pub(super) is_audio_playing: bool,
}

pub(crate) const TAB_FREEZE_AFTER_SECS: u64 = 75;
pub(crate) const WEB_PANEL_FREEZE_AFTER_SECS: u64 = 120;
pub(crate) const DEVTOOLS_GRACE_SECS: u64 = 60;
pub(crate) const SESSION_SAVE_COALESCE_MS: u64 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChromeContextMenu {
    UrlBar,
    Topbar,
    DownloadBtn,
    SidebarEmpty,
    NewTabBtn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskMgrSort {
    Memory,
    Cpu,
    Name,
    Pid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskMgrRowId {
    BrowserGroup,
    Tab(u64),
    WebPanel(usize),
    OsProc(u32),
    CdpTarget(String),
}

#[derive(Debug, Clone)]
pub enum TaskMgrContextTarget {
    Tab {
        tab_id: u64,
        title: String,
        url: String,
        is_sleeping: bool,
        is_active: bool,
    },
    WebPanel {
        idx: usize,
        title: String,
        url: String,
        is_live: bool,
    },
    OsProcess {
        pid: u32,
        name: String,
        can_kill: bool,
    },
    CdpTarget {
        target_id: String,
        kind: String,
        title: String,
        url: String,
        parent_tab_id: Option<u64>,
    },
}

#[derive(Debug, Clone)]
pub(super) struct PendingPasswordOffer {
    pub(super) origin: String,
    pub(super) username: String,
    pub(super) password: String,
}

#[derive(Debug, Clone)]
pub(super) struct PasswordAutofillPopup {
    pub(super) tab_id: u64,
    pub(super) origin: String,
    pub(super) is_password: bool,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) query: String,
}

#[derive(Debug, Clone)]
pub(super) struct PendingDangerousSite {
    pub(super) tab_id: u64,
    pub(super) url: String,
    pub(super) host: String,
    pub(super) kind: &'static str,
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

pub(super) struct GlanceState {
    pub(super) tab_id: u64,
    pub(super) url: String,
    pub(super) title: String,
    pub(super) can_go_back: bool,
    pub(super) can_go_forward: bool,
    pub(super) is_loading: bool,
    pub(super) webview: Option<CefTabHandle>,
    pub(super) size: (i32, i32),
    pub(super) copied_feedback_at: Option<Instant>,
    pub(super) opened_at: Instant,
    pub(super) closing_at: Option<Instant>,
    pub(super) is_popup: bool,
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
pub(super) enum SuggestAction {
    Navigate(String),
    SwitchTab(u64),
    SwitchWorkspace(String),
}

#[derive(Debug, Clone)]
pub(super) struct SuggestItem {
    pub(super) label: String,
    pub(super) sub: String,
    pub(super) badge: Option<String>,
    pub(super) is_local: bool,
    pub(super) url_for_icon: Option<String>,
    pub(super) action: SuggestAction,
}

/// What a native file dialog was opened for; its result comes back as
/// `Message::FileDialogPicked`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileDialogPurpose {
    Userscript,
    UnpackedExtension,
    Wallpaper,
    DownloadsDir,
    ImportBookmarks,
    ImportPasswords,
    ExportPasswords,
}

static FILE_DIALOG_OPEN: AtomicBool = AtomicBool::new(false);

/// Opens a native file dialog without blocking the UI thread.
///
/// A dialog run inside the UI update froze Ixo: on Windows the shell dialog can hang when the
/// UI thread's COM apartment is not the one it needs, and on every OS the window stops
/// painting while a modal dialog runs there. The dialog now runs on its own thread (the same
/// way page upload dialogs already do) and its result comes back as a message. Only one
/// dialog is open at a time, so repeated clicks don't stack dialogs.
pub(crate) fn open_file_dialog(
    purpose: FileDialogPurpose,
    pick: impl FnOnce() -> Option<std::path::PathBuf> + Send + 'static,
) -> Task<Message> {
    if FILE_DIALOG_OPEN.swap(true, Ordering::AcqRel) {
        return Task::none();
    }
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("ixo-file-dialog".to_string())
        .spawn(move || {
            let picked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(pick))
                .ok()
                .flatten();
            let _ = tx.send(picked);
        });
    if spawned.is_err() {
        FILE_DIALOG_OPEN.store(false, Ordering::Release);
        return Task::none();
    }
    Task::perform(async move { rx.await.ok().flatten() }, move |picked| {
        FILE_DIALOG_OPEN.store(false, Ordering::Release);
        Message::FileDialogPicked(purpose, picked)
    })
}

/// Window-level lifecycle requests emitted by an individual [`IxoApp`] window and handled by
/// [`crate::ui::IxoDaemon`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowRequest {
    OpenNewWindow {
        url: String,
        title: Option<String>,
    },
    OpenAppWindow(crate::browser::pwa::PwaWindowConfig),
    SyncPwaStore,
    SyncSitePrefs {
        reset_pwa_session: bool,
    },
    SyncFreezeOnlyMode(bool),
    SyncShieldState {
        global_enabled: Option<bool>,
        host_override: Option<(String, bool)>,
    },
    CloseThisWindow,
    QuitApplication,
}

/// Distinguishes how an [`IxoApp`] window is initialized by [`crate::ui::IxoDaemon`].
#[derive(Debug, Clone)]
pub enum WindowBootMode {
    Primary {
        cli_url: Option<String>,
    },
    Secondary {
        url: String,
        title: Option<String>,
    },
    AppWindow {
        pwa: crate::browser::pwa::PwaWindowConfig,
    },
}

#[derive(Debug, Clone)]
pub enum Message {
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
    TogglePwaPopover,
    PwaNameChanged(String),
    PwaToggleDesktopShortcut(bool),
    ConfirmInstallPwa,
    AcceptPwaAutoPrompt,
    DismissPwaAutoPrompt,
    PwaInstallFinished(Result<crate::browser::pwa::InstalledPwa, String>),
    LaunchInstalledPwa(String),
    UninstallInstalledPwa(String),
    OpenPwaInBrowser,
    BookmarkTitleChanged(String),
    BookmarkFolderSelected(String),
    BookmarkTagsChanged(String),
    ImportBookmarksHtml,
    ImportBookmarksFromBrowser(usize),
    RefreshDetectedBrowsers,
    ToggleBookmarkFolderTree,
    ToggleBookmarkAddFolder,
    NewFolderNameChanged(String),
    CreateBookmarkFolder,
    SaveBookmark,
    RemoveBookmark(String),
    ToggleBookmarksDrawer,
    ToggleHistoryDrawer,
    TogglePasswordsDrawer,
    ToggleScratchpadDrawer,
    ToggleAiDrawer,
    ToggleRemindersDrawer,
    OpenRemindersDrawer,
    AiInputChanged(String),
    AiSendPrompt,
    AiRunSkill(String),
    AiClearChat,
    AiToggleIncludePage(bool),
    AiToggleExtraTab(u64),
    AiOpenSettings,
    AiOpenSetupUrl(String),
    AiQuickEnableOllama,
    ReminderTitleChanged(String),
    ReminderWhenChanged(String),
    ReminderRepeatChanged(String),
    ReminderToggleAttachTab(bool),
    ReminderAdd,
    ReminderToggleDone(i64),
    ReminderDelete(i64),
    ReminderExportIcs(i64),
    ReminderOpenGcal(i64),
    ReminderOpenUrl(String),
    ReminderDismissMissed,
    SettingGcalClientIdChanged(String),
    SettingGcalClientSecretChanged(String),
    SettingGcalConnect,
    SettingGcalDisconnect,
    SettingAiEnabled(bool),
    SettingAiProvider(String),
    SettingAiApiKeyChanged(String),
    SettingAiSaveApiKey,
    SettingAiClearApiKey,
    SettingAiModelChanged(String),
    SettingAiEndpointChanged(String),
    SettingAiIncludePage(bool),
    SettingAiNtfyTopicChanged(String),
    ToggleReaderMode,
    ToggleEcoPopover,
    ToggleToolsPopover,
    ToggleVideoDownloadPopover,
    StartVideoDownload(crate::browser::video_download::VideoQuality),
    InstallYtDlp,
    YtDlpInstallFinished(Result<(), String>),
    CopyVideoInstallHint,
    FreeRamNow,
    OpenTaskManager,
    CloseTaskManager,
    RefreshTaskManager,
    TaskMgrToggleExpand(String),
    TaskMgrSelect(TaskMgrRowId),
    TaskMgrSetSort(TaskMgrSort),
    TaskMgrOpenCtxMenu(TaskMgrContextTarget),
    TaskMgrCloseCtxMenu,
    TaskMgrEndSelected,
    TaskMgrEndProcess(u32),
    TaskMgrCloseCdpTarget(String),
    TaskMgrFocusTab(u64),
    TaskMgrSleepTab(u64),
    TaskMgrWakeTab(u64),
    TaskMgrReloadTab(u64),
    TaskMgrCloseTab(u64),
    TaskMgrOpenPanel(usize),
    TaskMgrSleepPanel(usize),
    OpenCommandPalette,
    CloseCommandPalette,
    CommandPaletteQueryChanged(String),
    CommandPaletteSubmit,
    CommandPaletteExecute(usize),
    CommandPaletteMove(i32),
    ScratchpadAction(iced::widget::text_editor::Action),
    ScratchpadClipCurrentPage,
    ScratchpadClipSelection(String),
    ScratchpadCopyAll,
    ScratchpadClear,
    ToggleCustomizeDrawer,
    ToggleWebPanel(usize),
    ToggleAddWebPanel,
    WebPanelUrlInputChanged(String),
    AddWebPanelSubmit,
    PinCurrentPageAsWebPanel,
    RemoveWebPanel(usize),
    SleepWebPanel(usize),
    ReloadWebPanel(usize),
    OpenWebPanelInTab(usize),
    OpenWebPanelMenu(usize),
    StartWebPanelResize,
    WebPanelViewport(ViewportInput),
    InstallUserscriptFile,
    FileDialogPicked(FileDialogPurpose, Option<std::path::PathBuf>),
    InstallUnpackedExtension,
    ExtensionUrlInputChanged(String),
    InstallExtensionFromUrl,
    InstallCuratedExtension(String),
    ExtensionSearchChanged(String),
    SearchWebStore,
    InstallStorePick(String),
    AddCurrentStorePageExtension,
    OpenExtensionPage(String),
    ToggleExtension(String, bool),
    RemoveExtension(String),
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
    PauseDownload(u64),
    ResumeDownload(u64),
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
    PasswordOfferUsernameChanged(String),
    PasswordOfferPasswordChanged(String),
    PasswordOfferToggleReveal,
    FillSavedPassword(u64),
    DismissPasswordAutofill,
    ConfirmExternalProtocol,
    DangerousSiteGoBack,
    DangerousSiteVisitAnyway,
    DangerousDownloadDelete,
    DangerousDownloadKeep,
    OpenDownloadScanReport(u64),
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
    OpenInExternalBrowser,
    ToggleBookmarksToolbar,
    ReopenClosedTab,
    NewWindow,
    OpenLinkInNewWindow(String),
    MoveTabToNewWindow(u64),
    NewPrivateWindow,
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
    SettingAutoCheckUpdates(bool),
    SettingAutoDownloadUpdates(bool),
    UpdaterCheckNow,
    UpdaterDownloadNow,
    UpdaterApplyNow,
    UpdaterOpenReleaseNotes,
    UpdaterDismissWhatsNew,
    UpdaterPromptUpdateNow,
    UpdaterPromptLater,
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
    SettingThreatProtection(bool),
    SettingScanDownloads(bool),
    SettingVtKeyChanged(String),
    SettingSaveVtKey,
    SettingHttpsOnly(bool),
    SettingTracking(String),
    SettingDoh(String),
    SettingDohCustomChanged(String),
    SettingApplyDohCustom,
    SettingEnableDrm(bool),
    SettingInstallWidevine(bool),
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
    SettingSidebarToolWebPanels(bool),
    SettingSidebarToolScratchpad(bool),
    SettingShowAi(bool),
    SettingShowReminders(bool),
    SettingSidebarCompactTools(bool),
    SettingSidebarUtilitiesInTopbar(bool),
    SettingMinFontSize(i32),
    SettingPickDownloadsDir,
    SettingAskWhereToSave(bool),
    SettingClearDownloadsOnExit(bool),
    SettingOpenPdfInternally(bool),
    SettingTurboDownload(bool),
    SettingTurboSegments(u8),
    SettingMaxActiveTabs(usize),
    SettingHibernateAfterMinutes(u64),
    SettingKeepAudioAwake(bool),
    SettingKeepPinnedAwake(bool),
    SettingHardwareAcceleration(bool),
    SettingZeroCopyGpu(bool),
    SettingSmoothScrolling(bool),
    SettingScrollSpeed(f32),
    SettingEcoMode(bool),
    SettingAutoEcoOnBattery(bool),
    SettingFreezeOnlyMode(bool),
    RequestEnableFreezeOnlyMode,
    ConfirmEnableFreezeOnlyMode,
    DismissConfirmFreezeOnlyMode,
    SettingNeverHibernateInputChanged(String),
    SettingAddNeverHibernateHost,
    SettingRemoveNeverHibernateHost(String),
    OnboardingNext,
    OnboardingBack,
    OnboardingSkip,
    OnboardingFinish,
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
    TabToggleKeepAwake(u64),
    TabNeverHibernateHost(u64),
    MoveTabUp(u64),
    MoveTabDown(u64),
    MoveTabToWorkspace(u64, String),
    SwitchWorkspace(String),
    SwitchWorkspaceByIndex(usize),
    OpenWorkspaceModal(Option<String>),
    CloseWorkspaceModal,
    WorkspaceModalNameChanged(String),
    WorkspaceModalColorSelected(String),
    WorkspaceModalIconSelected(String),
    WorkspaceModalThemeSelected(Option<String>),
    WorkspaceModalWallpaperSelected(Option<String>),
    ToggleWorkspacePopover,
    ToggleWorkspaceMenu,
    OpenAllWorkspacesModal,
    CloseAllWorkspacesModal,
    SleepInactiveWorkspaces,
    SaveWorkspaceModal,
    DeleteWorkspace(String),
    OpenTabMenu(u64),
    HoverTab(Option<u64>),
    HoverTabExit(u64),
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
    OpenInGlance(String),
    CloseGlance,
    ExpandGlanceToTab,
    GlanceBack,
    GlanceForward,
    GlanceReload,
    GlanceCopyUrl,
    GlanceViewport(ViewportInput),
    GlanceNoop,
    DragWindow,
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseWindow,
    WindowIdLoaded(Option<window::Id>),
    WindowMinimized(Option<bool>),
    WindowMaximized(bool),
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
    pub(super) bolt: image::Handle,
    pub(super) settings_muted: image::Handle,
    pub(super) check: image::Handle,
    pub(super) check_accent: image::Handle,
    pub(super) back_muted: image::Handle,
    pub(super) fwd_dark: image::Handle,
    pub(super) shield: image::Handle,
    pub(super) shield_off: image::Handle,
    pub(super) sliders: image::Handle,
    pub(super) translate: image::Handle,
    pub(super) key: image::Handle,
    pub(super) download: image::Handle,
    pub(super) settings: image::Handle,
    pub(super) web_panels: image::Handle,
    pub(super) reader: image::Handle,
    pub(super) scratchpad: image::Handle,
    pub(super) ai: image::Handle,
    pub(super) reminders: image::Handle,
    pub(super) video_download: image::Handle,
    pub(super) install_app: image::Handle,
    pub(super) eng_google: image::Handle,
    pub(super) eng_ddg: image::Handle,
    pub(super) eng_bing: image::Handle,
    pub(super) eng_brave: image::Handle,
    pub(super) eng_perplexity: image::Handle,
    pub(super) eng_wikipedia: image::Handle,
}

fn dim_hex_color(hex: &str) -> String {
    let c = icons::parse_hex_color(hex);
    let r = ((c.r * 0.45) * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = ((c.g * 0.45) * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = ((c.b * 0.45) * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", r, g, b)
}

impl CachedIcons {
    pub(super) fn new(accent_hex: &str, is_light: bool) -> Self {
        let dim = dim_hex_color(accent_hex);
        let muted = if is_light { "#475569" } else { "#a1a1aa" };
        let subtle = if is_light { "#64748b" } else { "#71717a" };
        let wiki = if is_light { "#1e293b" } else { "#e4e4e7" };
        Self {
            sidebar: icons::icon_handle_colored(icons::ICON_SIDEBAR, accent_hex, 16),
            back_on: icons::icon_handle_colored(icons::ICON_BACK, accent_hex, 16),
            back_off: icons::icon_handle_colored(icons::ICON_BACK, &dim, 16),
            fwd_on: icons::icon_handle_colored(icons::ICON_FORWARD, accent_hex, 16),
            fwd_off: icons::icon_handle_colored(icons::ICON_FORWARD, &dim, 16),
            reload: icons::icon_handle_colored(icons::ICON_RELOAD, accent_hex, 16),
            close: icons::icon_handle_colored(icons::ICON_CLOSE, accent_hex, 14),
            close_tab: icons::icon_handle_colored(icons::ICON_CLOSE, muted, 12),
            plus: icons::icon_handle_colored(icons::ICON_PLUS, accent_hex, 16),
            minimize: icons::icon_handle_colored(icons::ICON_MINIMIZE, accent_hex, 14),
            maximize: icons::icon_handle_colored(icons::ICON_MAXIMIZE, accent_hex, 12),
            volume: icons::icon_handle_colored(icons::ICON_VOLUME, accent_hex, 14),
            volume_muted: icons::icon_handle_colored(icons::ICON_VOLUME_MUTED, muted, 14),
            moon: icons::icon_handle_colored(icons::ICON_MOON, subtle, 12),
            globe: icons::icon_handle_colored(icons::ICON_GLOBE, muted, 16),
            search: icons::icon_handle_colored(icons::ICON_SEARCH, muted, 16),
            star: icons::icon_handle_colored(icons::ICON_STAR, accent_hex, 16),
            star_filled: icons::icon_handle_colored(icons::ICON_STAR_FILLED, accent_hex, 16),
            folder: icons::icon_handle_colored(icons::ICON_FOLDER, accent_hex, 14),
            chevron_down: icons::icon_handle_colored(icons::ICON_CHEVRON_DOWN, accent_hex, 10),
            chevron_up: icons::icon_handle_colored(icons::ICON_CHEVRON_UP, accent_hex, 10),
            plus_muted: icons::icon_handle_colored(icons::ICON_PLUS, muted, 20),
            menu: icons::icon_handle_colored(icons::ICON_MENU, accent_hex, 16),
            history: icons::icon_handle_colored(icons::ICON_HISTORY, accent_hex, 16),
            history_muted: icons::icon_handle_colored(icons::ICON_HISTORY, muted, 14),
            star_muted: icons::icon_handle_colored(icons::ICON_STAR, muted, 14),
            folder_muted: icons::icon_handle_colored(icons::ICON_FOLDER, muted, 14),
            bolt_muted: icons::icon_handle_colored(icons::ICON_BOLT, muted, 14),
            bolt: icons::icon_handle_colored(icons::ICON_BOLT, accent_hex, 15),
            settings_muted: icons::icon_handle_colored(icons::ICON_SETTINGS, muted, 14),
            check: icons::icon_handle_colored(icons::ICON_CHECK, muted, 14),
            check_accent: icons::icon_handle_colored(icons::ICON_CHECK, accent_hex, 14),
            back_muted: icons::icon_handle_colored(icons::ICON_BACK, muted, 14),
            fwd_dark: icons::icon_handle_colored(icons::ICON_FORWARD, "#09090b", 14),
            shield: icons::icon_handle_colored(icons::ICON_SHIELD, accent_hex, 16),
            shield_off: icons::icon_handle_colored(icons::ICON_SHIELD_OFF, subtle, 16),
            sliders: icons::icon_handle_colored(icons::ICON_SLIDERS, accent_hex, 16),
            translate: icons::icon_handle_colored(icons::ICON_TRANSLATE, accent_hex, 16),
            key: icons::icon_handle_colored(icons::ICON_KEY, accent_hex, 16),
            download: icons::icon_handle_colored(icons::ICON_DOWNLOAD, accent_hex, 16),
            settings: icons::icon_handle_colored(icons::ICON_SETTINGS, accent_hex, 16),
            web_panels: icons::icon_handle_colored(icons::ICON_WEB_PANELS, accent_hex, 16),
            reader: icons::icon_handle_colored(icons::ICON_READER, accent_hex, 16),
            scratchpad: icons::icon_handle_colored(icons::ICON_SCRATCHPAD, accent_hex, 16),
            ai: icons::icon_handle_colored(icons::ICON_SPARKLES, accent_hex, 16),
            reminders: icons::icon_handle_colored(icons::ICON_BELL, accent_hex, 16),
            video_download: icons::icon_handle_colored(icons::ICON_VIDEO_DOWNLOAD, accent_hex, 16),
            install_app: icons::icon_handle_colored(icons::ICON_INSTALL_APP, accent_hex, 16),
            eng_google: icons::icon_handle(icons::ENGINE_GOOGLE, 20),
            eng_ddg: icons::icon_handle(icons::ENGINE_DUCKDUCKGO, 20),
            eng_bing: icons::icon_handle(icons::ENGINE_BING, 20),
            eng_brave: icons::icon_handle(icons::ENGINE_BRAVE, 20),
            eng_perplexity: icons::icon_handle_colored(icons::ENGINE_PERPLEXITY, "#20B2AA", 20),
            eng_wikipedia: icons::icon_handle_colored(icons::ENGINE_WIKIPEDIA, wiki, 20),
        }
    }
}

pub(super) struct WebDragPreviewState {
    pub(super) handle: Option<image::Handle>,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) hotspot_x: f32,
    pub(super) hotspot_y: f32,
    pub(super) label: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct PwaAutoPrompt {
    pub(super) tab_id: u64,
    pub(super) candidate: crate::browser::pwa::PwaCandidate,
}

pub struct IxoApp {
    pub(super) config: Config,
    pub(super) tabs: TabManager,
    pub(super) layout: UiLayout,
    pub(super) history: HistoryStore,
    pub(super) downloads: DownloadStore,
    pub(super) bookmarks: BookmarkStore,
    pub(super) pwa_store: crate::browser::pwa::PwaStore,
    pub(super) pwa_app: Option<crate::browser::pwa::PwaWindowConfig>,
    pub(super) pwa_icon_handle: Option<image::Handle>,
    pub(super) tab_pwa_candidates: HashMap<u64, crate::browser::pwa::PwaCandidate>,
    pub(super) pwa_popover_open: bool,
    pub(super) pwa_auto_prompt: Option<PwaAutoPrompt>,
    pub(super) pwa_auto_prompted_hosts: HashSet<String>,
    pub(super) private_pwa_dismissed_hosts: HashSet<String>,
    pub(super) pwa_name_input: String,
    pub(super) pwa_add_desktop_shortcut: bool,
    pub(super) pwa_installing: bool,
    pub(super) pwa_status_msg: Option<String>,
    pub(super) passwords: PasswordStore,
    pub(super) site_prefs: SitePrefsStore,
    pub(super) favicons: FaviconCache,
    pub(super) engine_tx: mpsc::Sender<EngineEvent>,
    pub(super) engine_rx: mpsc::Receiver<EngineEvent>,
    pub(super) devtools_tx: mpsc::Sender<Option<String>>,
    pub(super) devtools_rx: mpsc::Receiver<Option<String>>,
    pub(super) suggest_tx: mpsc::Sender<(String, Vec<String>)>,
    pub(super) suggest_rx: mpsc::Receiver<(String, Vec<String>)>,
    pub(super) updater_tx: mpsc::Sender<crate::browser::updater::UpdaterEvent>,
    pub(super) updater_rx: mpsc::Receiver<crate::browser::updater::UpdaterEvent>,
    pub(super) ai_tx: mpsc::Sender<Result<String, String>>,
    pub(super) ai_rx: mpsc::Receiver<Result<String, String>>,
    pub(super) ai_messages: Vec<crate::browser::ai::ChatMessage>,
    pub(super) ai_input: String,
    pub(super) ai_loading: bool,
    pub(super) ai_error: Option<String>,
    pub(super) ai_extra_tab_ids: HashSet<u64>,
    pub(super) ai_collected_contexts: Vec<crate::browser::ai::PageContext>,
    pub(super) ai_expected_contexts: usize,
    pub(super) ai_context_deadline: Option<Instant>,
    pub(super) ai_api_key_input: String,
    pub(super) ai_key_saved: bool,
    pub(super) ai_endpoint_input: String,
    pub(super) ai_model_input: String,
    pub(super) ai_ntfy_input: String,
    pub(super) reminders: crate::storage::ReminderStore,
    pub(super) missed_reminders: Vec<crate::storage::ReminderEntry>,
    pub(super) reminder_title_input: String,
    pub(super) reminder_when_input: String,
    pub(super) reminder_repeat: String,
    pub(super) reminder_attach_tab: bool,
    pub(super) reminder_status: Option<String>,
    pub(super) last_reminder_check: Instant,
    pub(super) gcal_tx: mpsc::Sender<crate::browser::gcal::GcalEvent>,
    pub(super) gcal_rx: mpsc::Receiver<crate::browser::gcal::GcalEvent>,
    pub(super) gcal_client_id_input: String,
    pub(super) gcal_client_secret_input: String,
    pub(super) gcal_connected: bool,
    pub(super) gcal_status: Option<String>,
    pub(super) update_status: crate::browser::updater::UpdateStatus,
    pub(super) suggest_gen: Arc<AtomicU64>,
    pub(super) suggest_web: Vec<String>,
    pub(super) suggest_open: bool,
    pub(super) suggest_selected: usize,
    pub(super) url_input: String,
    pub(super) url_focused: bool,
    pub(super) startpage_query: String,
    pub(super) url_input_id: iced::widget::Id,
    pub(super) url_selected_all: bool,
    pub(super) viewport_size: (i32, i32),
    pub(super) split_viewport_size: (i32, i32),
    pub(super) viewport_focused: bool,
    pub(super) split_focused: bool,
    pub(super) split_tab_id: Option<u64>,
    pub(super) tab_menu_id: Option<u64>,
    pub(super) engine_picker_open: bool,
    pub(super) site_shield_open: bool,
    pub(super) site_perms_open: bool,
    pub(super) translate_open: bool,
    pub(super) bookmark_popover_open: bool,
    pub(super) bookmark_title_input: String,
    pub(super) bookmark_folder_input: String,
    pub(super) bookmark_tags_input: String,
    pub(super) bookmark_folder_tree_open: bool,
    pub(super) bookmark_adding_folder: bool,
    pub(super) new_folder_input: String,
    pub(super) active_drawer: ActiveDrawer,
    pub(super) drawer_display: ActiveDrawer,
    pub(super) drawer_width: f32,
    pub(super) drawer_anim: Option<(Instant, f32, f32)>,
    pub(super) web_panel_views: HashMap<usize, LiveWebPanel>,
    pub(super) web_panel_focused: bool,
    pub(super) web_panel_url_input: String,
    pub(super) web_panel_menu: Option<(usize, f32, f32)>,
    pub(super) resizing_web_panel: bool,
    pub(super) extensions_list: Vec<crate::browser::extensions::ExtensionRecord>,
    pub(super) extensions_status_msg: Option<String>,
    pub(super) extensions_url_input: String,
    pub(super) extensions_search: String,
    /// Web Store ID being downloaded, so its buttons show progress and can't be pressed twice.
    pub(super) extensions_installing: Option<String>,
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
    pub(super) password_offer_reveal: bool,
    pub(super) pw_autofill_popup: Option<PasswordAutofillPopup>,
    pub(super) hover_status_url: String,
    pub(super) hover_viewport_pos: (f32, f32),
    pub(super) pending_external_protocol: Option<PendingExternalProtocol>,
    pub(super) pending_dangerous_site: Option<PendingDangerousSite>,
    pub(super) download_scans: HashMap<u64, crate::browser::download_scan::ScanResult>,
    pub(super) pending_dangerous_download: Option<u64>,
    pub(super) scan_tx: mpsc::Sender<crate::browser::download_scan::ScanResult>,
    pub(super) scan_rx: mpsc::Receiver<crate::browser::download_scan::ScanResult>,
    pub(super) settings_vt_key_input: String,
    pub(super) external_proto_always_allow: bool,
    pub(super) allowed_external_protocols: HashSet<(String, String)>,
    pub(super) pending_site_permission: Option<PendingSitePermission>,
    pub(super) pending_site_permission_queue: std::collections::VecDeque<PendingSitePermission>,
    pub(super) app_menu_open: bool,
    pub(super) zoom_level: f64,
    pub(super) translate_target_lang: String,
    pub(super) translate_original_url: Option<String>,
    pub(super) shield_pulse_at: Option<Instant>,
    pub(super) find_bar_open: bool,
    pub(super) find_query: String,
    pub(super) find_input_id: iced::widget::Id,
    pub(super) pending_focus_window: bool,
    pub(super) web_fullscreen: bool,
    /// Tab whose page requested HTML5 fullscreen; the UI chrome is hidden only while this
    /// tab is the active one.
    pub(super) web_fullscreen_tab: Option<u64>,
    pub(super) pending_fullscreen_mode: Option<bool>,
    pub(super) settings_category: SettingsCategory,
    pub(super) settings_search: String,
    pub(super) settings_homepage_input: String,
    pub(super) settings_search_tmpl_input: String,
    pub(super) settings_new_eng_name: String,
    pub(super) settings_new_eng_kw: String,
    pub(super) settings_new_eng_url: String,
    pub(super) settings_clear_domain_input: String,
    pub(super) settings_doh_custom_input: String,
    pub(super) settings_never_hibernate_input: String,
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
    pub(super) detected_browsers: Vec<crate::browser::import::DetectedBrowser>,
    pub(super) import_result_banner: Option<(bool, String)>,
    pub(super) settings_status_toast: Option<String>,
    pub(super) settings_widevine_status: crate::engine::widevine::WidevineStatus,
    pub(super) settings_widevine_busy: bool,
    pub(super) zero_copy_watchdog_since: Option<Instant>,
    pub(super) zero_copy_watchdog_loaded_since: Option<Instant>,
    pub(super) wp_preview_bg1: Option<image::Handle>,
    pub(super) wp_preview_bg2: Option<image::Handle>,
    pub(super) wp_custom_previews: HashMap<String, image::Handle>,
    pub(super) pending_confirm_quit: bool,
    pub(super) pending_confirm_close_others: Option<u64>,
    pub(super) pending_confirm_freeze_only: bool,
    pub(super) devtools_open: bool,
    pub(super) devtools_bottom: bool,
    pub(super) devtools_tab_id: u64,
    pub(super) devtools_webview: Option<CefTabHandle>,
    pub(super) devtools_target_tab: Option<u64>,
    pub(super) devtools_hidden_since: Option<Instant>,
    pub(super) devtools_size: (i32, i32),
    pub(super) devtools_focused: bool,
    pub(super) responsive_mode: bool,
    pub(super) responsive_size: (i32, i32),
    pub(super) open_folder_menu: Option<String>,
    pub(super) shortcut_menu_idx: Option<usize>,
    pub(super) editing_shortcut_idx: Option<usize>,
    pub(super) adding_shortcut: bool,
    pub(super) shortcut_name_input: String,
    pub(super) shortcut_url_input: String,
    pub(super) logo_tab_handle: image::Handle,
    pub(super) logo_start_handle: image::Handle,
    pub(super) wallpaper_handle: Option<image::Handle>,
    pub(super) hovered_tab: Option<u64>,
    pub(super) hovered_tab_since: Option<Instant>,
    pub(super) hovered_tab_anchor: Option<(f32, f32)>,
    pub(super) hovered_tab_thumb: Option<(u64, image::Handle)>,
    pub(super) hover_thumbs: HashMap<u64, image::Handle>,
    pub(super) icons: CachedIcons,
    pub(super) last_icon_theme_key: (String, bool),
    pub(super) modifiers: iced::keyboard::Modifiers,
    pub(super) mouse_buttons_mask: u32,
    pub(super) last_mouse_click: Option<(Instant, i32, i32, u8, i32)>,
    pub(super) window_id: Option<window::Id>,
    pub(super) is_session_owner: bool,
    pub(super) pending_window_requests: Vec<WindowRequest>,
    pub(super) sidebar_width: f32,
    pub(super) sidebar_anim: Option<(Instant, f32, f32)>,
    pub(super) resizing_sidebar: bool,
    pub(super) resizing_devtools: bool,
    pub(super) popover_anim: Option<Instant>,
    pub(super) popover_anchor_x: f32,
    pub(super) dragging_tab: Option<(u64, f32, f32)>,
    pub(super) drag_active: bool,
    pub(super) drag_thumb: Option<image::Handle>,
    pub(super) drag_split_target: bool,
    pub(super) web_drag_preview: Option<WebDragPreviewState>,
    pub(super) cursor_pos: (f32, f32),
    pub(super) window_width: f32,
    pub(super) window_height: f32,
    pub(super) window_minimized: bool,
    pub(super) minimized_since: Option<Instant>,
    pub(super) minimized_reclaim_triggered: bool,
    pub(super) window_maximized: bool,
    pub(super) unfocused_since: Option<Instant>,
    pub(super) session_dirty_since: Option<Instant>,
    pub(super) frozen_tabs: HashMap<u64, String>,
    pub(super) pending_resize: Option<(Instant, i32, i32)>,
    pub(super) pending_split_resize: Option<(Instant, i32, i32)>,
    pub(super) dl_anim_started_at: Option<Instant>,
    /// A download that just started: when, and its file type label, for the icon that
    /// flies from the page to the download button.
    pub(super) dl_flight: Option<(Instant, String, u64)>,
    pub(super) dl_completed_at: Option<Instant>,
    pub(super) chrome_ctx_menu: Option<(ChromeContextMenu, f32, f32)>,
    pub(super) closed_tabs: Vec<String>,
    pub(super) glance: Option<GlanceState>,
    pub(super) dl_pop_anim: Option<(Instant, bool)>,
    pub(super) dl_pop_progress: f32,
    pub(super) container_modal_open: bool,
    pub(super) container_edit_id: Option<String>,
    pub(super) container_name_input: String,
    pub(super) container_color_input: String,
    pub(super) container_icon_input: String,
    pub(super) workspace_modal_open: bool,
    pub(super) workspace_popover_open: bool,
    pub(super) workspace_menu_open: bool,
    pub(super) workspace_all_modal_open: bool,
    pub(super) workspace_modal_edit_id: Option<String>,
    pub(super) workspace_modal_name: String,
    pub(super) workspace_modal_color: String,
    pub(super) workspace_modal_icon: String,
    pub(super) workspace_modal_theme: Option<String>,
    pub(super) workspace_modal_wallpaper: Option<String>,
    pub(super) workspace_slide_anim: Option<(Instant, i8)>,
    pub(super) whats_new_anim: Option<Instant>,
    pub(super) scratchpad_content: iced::widget::text_editor::Content,
    pub(super) scratchpad_saved_at: Option<Instant>,
    pub(super) eco_popover_open: bool,
    pub(super) tools_popover_open: bool,
    pub(super) video_dl_popover_open: bool,
    pub(super) video_dl_has_ytdlp: Option<bool>,
    pub(super) video_dl_installing: bool,
    pub(super) video_dl_status: Option<(bool, String)>,
    pub(super) cached_process_ram_bytes: u64,
    pub(super) free_ram_toast: Option<(Instant, String)>,
    pub(super) task_mgr_open: bool,
    pub(super) task_mgr_snapshot: Option<crate::engine::TaskManagerSnapshot>,
    pub(super) task_mgr_tx: mpsc::Sender<crate::engine::TaskManagerSnapshot>,
    pub(super) task_mgr_rx: mpsc::Receiver<crate::engine::TaskManagerSnapshot>,
    pub(super) task_mgr_in_flight: Arc<AtomicBool>,
    pub(super) task_mgr_last_poll: Instant,
    pub(super) task_mgr_poll_count: u32,
    pub(super) task_mgr_expanded: HashSet<String>,
    pub(super) task_mgr_selected: Option<TaskMgrRowId>,
    pub(super) task_mgr_sort: TaskMgrSort,
    pub(super) task_mgr_sort_desc: bool,
    pub(super) task_mgr_ctx_menu: Option<(TaskMgrContextTarget, f32, f32)>,
    pub(super) task_mgr_status: Option<(Instant, String)>,
    pub(super) cmd_palette_open: bool,
    pub(super) cmd_palette_query: String,
    pub(super) cmd_palette_selected: usize,
    pub(super) cmd_palette_input_id: iced::widget::Id,
    pub(super) onboarding_step: u8,
    pub(super) onboarding_started_at: Instant,
    pub(super) onboarding_anim_at: Instant,
    pub(super) onboarding_launch_anim: Option<Instant>,
    pub(super) last_activity_at: Instant,
    pub(super) last_battery_check: Instant,
    pub(super) last_idle_hibernate_check: Instant,
    pub(super) last_favicon_poll: Instant,
    pub(super) last_mem_poll: Instant,
    pub(super) last_minimized_poll: Instant,
    pub(super) last_update_check: Instant,
    /// Background update checks that failed in a row; drives the quick retry schedule.
    pub(super) update_check_failures: u32,
    /// "Later" was pressed on the update prompt; it stays hidden until the next start.
    pub(super) update_prompt_dismissed: bool,
    /// "Update now" was pressed before the download finished; install as soon as it is ready.
    pub(super) update_apply_when_ready: bool,
    pub(super) last_auto_reclaim: Instant,
    pub(super) last_renderer_heap_trim: Instant,
    pub(super) started_at: Instant,
    pub(super) startup_trim_done: bool,
    pub(super) mem_reclaim_in_flight: Arc<AtomicBool>,
    pub(super) freeze_res_tx: mpsc::Sender<FreezeResult>,
    pub(super) freeze_res_rx: mpsc::Receiver<FreezeResult>,
    pub(super) reclaim_done_tx: mpsc::Sender<(usize, u64, u64)>,
    pub(super) reclaim_done_rx: mpsc::Receiver<(usize, u64, u64)>,
    pub(super) on_battery: bool,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum FreezeResult {
    Tab { tab_id: u64, ok: bool },
    WebPanel { idx: usize, ok: bool },
}

const HIDDEN_TAB_FPS: i32 = 10;
const RECLAIM_MODERATE_QUIET_BYTES: u64 = 400 * 1024 * 1024;
const RECLAIM_MODERATE_ACTIVE_BYTES: u64 = 550 * 1024 * 1024;
const RECLAIM_CRITICAL_ECO_BYTES: u64 = 750 * 1024 * 1024;
const RECLAIM_CRITICAL_ACTIVE_BYTES: u64 = 1100 * 1024 * 1024;
const RECLAIM_EMERGENCY_PASSIVE_BYTES: u64 = 1400 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AutoReclaimAction {
    None,
    Moderate { include_foreground_gc: bool },
    Critical { include_foreground_gc: bool },
}

/// Two-tier adaptive auto-reclaim policy:
/// * Tier 1 (`Moderate`): routine background GC + `moderate` pressure during idle windows.
/// * Tier 2 (`Critical`): runaway guard above 1.1 GB (750 MB in Eco Mode) that escalates to
///   Chromium's `critical` memory pressure and compacts foreground pages & workers too.
pub(crate) fn decide_auto_reclaim(
    ram_bytes: u64,
    elapsed_since_last_secs: u64,
    idle_secs: u64,
    window_minimized: bool,
    unfocused: bool,
    eco_mode: bool,
    allow_fg_reclaim: bool,
) -> AutoReclaimAction {
    let critical_threshold = if eco_mode {
        RECLAIM_CRITICAL_ECO_BYTES
    } else {
        RECLAIM_CRITICAL_ACTIVE_BYTES
    };
    if ram_bytes >= critical_threshold {
        if elapsed_since_last_secs >= 60 && (window_minimized || idle_secs >= 10) {
            return AutoReclaimAction::Critical {
                include_foreground_gc: true,
            };
        }
        if ram_bytes >= RECLAIM_EMERGENCY_PASSIVE_BYTES
            && elapsed_since_last_secs >= 90
            && idle_secs >= 3
        {
            return AutoReclaimAction::Critical {
                include_foreground_gc: true,
            };
        }
    }

    let is_quiet = window_minimized || unfocused || eco_mode;
    let mod_interval = if is_quiet { 60 } else { 90 };
    let mod_threshold = if is_quiet {
        RECLAIM_MODERATE_QUIET_BYTES
    } else {
        RECLAIM_MODERATE_ACTIVE_BYTES
    };
    if ram_bytes >= mod_threshold
        && elapsed_since_last_secs >= mod_interval
        && (window_minimized || idle_secs >= 10)
    {
        return AutoReclaimAction::Moderate {
            include_foreground_gc: allow_fg_reclaim,
        };
    }
    AutoReclaimAction::None
}

pub(super) fn format_display_url(url: &str) -> String {
    if url == "ixo://start" || url.is_empty() {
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

pub(crate) fn trim_process_heap() {
    static LAST_TRIM_EPOCH_SECS: AtomicU64 = AtomicU64::new(0);
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let prev = LAST_TRIM_EPOCH_SECS.load(Ordering::Relaxed);
    if now_secs.saturating_sub(prev) < 5 {
        return;
    }
    LAST_TRIM_EPOCH_SECS.store(now_secs, Ordering::Relaxed);
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> std::os::raw::c_int;
        }
        unsafe {
            let _ = malloc_trim(0);
        }
    }
}

pub(super) fn spawn_cdp_set_tab_frozen(url: String, frozen: bool) {
    spawn_cdp_set_tab_frozen_with_ack(url, frozen, None);
}

fn spawn_cdp_set_tab_frozen_with_ack(
    url: String,
    frozen: bool,
    ack: Option<(mpsc::Sender<FreezeResult>, bool, u64)>,
) {
    if url.is_empty() || is_internal_page(&url) || url == "about:blank" {
        return;
    }
    let port = crate::engine::cdp_port();
    let _ = std::thread::Builder::new()
        .name(if frozen { "ixo-tab-freeze" } else { "ixo-tab-unfreeze" }.to_string())
        .spawn(move || {
            let ok = crate::engine::set_tab_frozen_by_url(port, &url, frozen);
            if let Some((tx, is_web_panel, id)) = ack {
                let res = if is_web_panel {
                    FreezeResult::WebPanel {
                        idx: id as usize,
                        ok,
                    }
                } else {
                    FreezeResult::Tab { tab_id: id, ok }
                };
                let _ = tx.send(res);
                crate::engine::wake_ui_event_loop();
            }
        });
}

/// Real-time messaging/chat domains whose web apps deliver live notifications via an
/// in-page WebSocket (unlike content sites such as YouTube whose Web Push runs via a
/// ServiceWorker or does not require an unfrozen background tab).
const REALTIME_NOTIFICATION_HOSTS: &[&str] = &[
    "whatsapp.com",
    "discord.com",
    "telegram.org",
    "slack.com",
    "teams.microsoft.com",
    "teams.live.com",
    "element.io",
    "messenger.com",
    "chat.google.com",
    "signal.org",
    "line.me",
    "wechat.com",
    "web.skype.com",
    "zulipchat.com",
    "mattermost.com",
    "guilded.gg",
    "revolt.chat",
];

pub(super) fn is_realtime_notification_host(url: &str) -> bool {
    let Some(host) = crate::storage::site_prefs::host_from_url(url)
        .or_else(|| crate::filter::extract_host_lower(url))
    else {
        return false;
    };
    REALTIME_NOTIFICATION_HOSTS.iter().any(|rule| {
        host == *rule
            || (host.len() > rule.len()
                && host.ends_with(rule)
                && host.as_bytes()[host.len() - rule.len() - 1] == b'.')
    })
}

pub(super) fn host_matches_never_hibernate(url: &str, never_hibernate_hosts: &[String]) -> bool {
    if never_hibernate_hosts.is_empty() {
        return false;
    }
    let Some(host) = crate::storage::site_prefs::host_from_url(url)
        .or_else(|| crate::filter::extract_host_lower(url))
    else {
        return false;
    };
    never_hibernate_hosts.iter().any(|rule| {
        let r = rule.trim().to_ascii_lowercase();
        !r.is_empty()
            && (host == r
                || (host.len() > r.len()
                    && host.ends_with(&r)
                    && host.as_bytes()[host.len() - r.len() - 1] == b'.'))
    })
}

pub(super) fn has_granted_notifications(url: &str, site_prefs: &SitePrefsStore) -> bool {
    let Some(host) = crate::storage::site_prefs::host_from_url(url)
        .or_else(|| crate::filter::extract_host_lower(url))
    else {
        return false;
    };
    site_prefs.permission(&host, SitePermissionKind::Notifications) == PermissionState::Allow
}

pub(super) fn should_exempt_notifications_from_freeze(
    url: &str,
    site_prefs: &SitePrefsStore,
) -> bool {
    has_granted_notifications(url, site_prefs) && is_realtime_notification_host(url)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn can_freeze_tab_at(
    tab: &crate::tab::Tab,
    active_tab_id: Option<u64>,
    split_tab_id: Option<u64>,
    keep_pinned_awake: bool,
    never_hibernate_hosts: &[String],
    site_prefs: &SitePrefsStore,
    is_capturing: bool,
    now: Instant,
    require_webview: bool,
) -> bool {
    if tab.is_sleeping() || tab.is_frozen {
        return false;
    }
    if require_webview && tab.webview.is_none() {
        return false;
    }
    if Some(tab.id) == active_tab_id
        || Some(tab.id) == split_tab_id
        || tab.state == crate::tab::TabState::Active
    {
        return false;
    }
    if tab.url.is_empty() || is_internal_page(&tab.url) || tab.url == "about:blank" {
        return false;
    }
    let hidden_ok = tab
        .hidden_since
        .is_some_and(|t| now.saturating_duration_since(t).as_secs() >= TAB_FREEZE_AFTER_SECS);
    if !hidden_ok {
        return false;
    }
    // Strict real-time / user-protection exemptions:
    if tab.is_audio_playing
        || tab.keep_awake_session
        || (tab.is_pinned && keep_pinned_awake)
        || host_matches_never_hibernate(&tab.url, never_hibernate_hosts)
        || should_exempt_notifications_from_freeze(&tab.url, site_prefs)
        || is_capturing
    {
        return false;
    }
    true
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn can_freeze_web_panel_at(
    url: &str,
    fallback_url: Option<&str>,
    is_visible: bool,
    is_frozen: bool,
    is_audio_playing: bool,
    hidden_since: Option<Instant>,
    never_hibernate_hosts: &[String],
    site_prefs: &SitePrefsStore,
    is_capturing: bool,
    now: Instant,
) -> bool {
    if is_visible || is_frozen || is_audio_playing || is_capturing {
        return false;
    }
    if url.is_empty() || is_internal_page(url) || url == "about:blank" {
        return false;
    }
    let hidden_ok = hidden_since
        .is_some_and(|t| now.saturating_duration_since(t).as_secs() >= WEB_PANEL_FREEZE_AFTER_SECS);
    if !hidden_ok {
        return false;
    }
    if host_matches_never_hibernate(url, never_hibernate_hosts)
        || should_exempt_notifications_from_freeze(url, site_prefs)
    {
        return false;
    }
    if let Some(fb) = fallback_url {
        if host_matches_never_hibernate(fb, never_hibernate_hosts)
            || should_exempt_notifications_from_freeze(fb, site_prefs)
        {
            return false;
        }
    }
    true
}

pub(crate) struct WebPanelFreezeCandidate<'a> {
    pub(crate) idx: usize,
    pub(crate) url: &'a str,
    pub(crate) fallback_url: Option<&'a str>,
    pub(crate) is_visible: bool,
    pub(crate) is_frozen: bool,
    pub(crate) is_audio_playing: bool,
    pub(crate) hidden_since: Option<Instant>,
}

/// Collects normalized URLs of every live (non-sleeping, non-frozen) tab, Web Panel, and
/// Glance overlay that must NOT be frozen because it is visible, exempt from freezing, or
/// not yet eligible to freeze. Because CDP `set_tab_frozen_by_url` matches Chromium page
/// targets by `normalize_target_url(url)`, skipping any candidate whose URL is in this set
/// guarantees a duplicate-URL peer can never accidentally freeze a visible/exempt/untracked page.
#[allow(clippy::too_many_arguments)]
pub(crate) fn collect_protected_freeze_urls(
    tabs: &[crate::tab::Tab],
    active_tab_id: Option<u64>,
    split_tab_id: Option<u64>,
    keep_pinned_awake: bool,
    never_hibernate_hosts: &[String],
    site_prefs: &SitePrefsStore,
    is_capturing: bool,
    now: Instant,
    require_webview: bool,
    web_panels: &[WebPanelFreezeCandidate<'_>],
    glance_url: Option<&str>,
) -> HashSet<String> {
    let mut protected = HashSet::new();
    for tab in tabs {
        if tab.is_sleeping() || tab.is_frozen {
            continue;
        }
        if require_webview && tab.webview.is_none() {
            continue;
        }
        let eligible = can_freeze_tab_at(
            tab,
            active_tab_id,
            split_tab_id,
            keep_pinned_awake,
            never_hibernate_hosts,
            site_prefs,
            is_capturing,
            now,
            require_webview,
        );
        if !eligible {
            let norm = crate::engine::normalize_target_url(&tab.url);
            if !norm.is_empty() {
                protected.insert(norm);
            }
            if let Some(cur) = tab.webview.as_ref().and_then(|wv| wv.current_url()) {
                let norm_cur = crate::engine::normalize_target_url(&cur);
                if !norm_cur.is_empty() {
                    protected.insert(norm_cur);
                }
            }
        }
    }
    for wp in web_panels {
        if wp.is_frozen {
            continue;
        }
        let eligible = can_freeze_web_panel_at(
            wp.url,
            wp.fallback_url,
            wp.is_visible,
            wp.is_frozen,
            wp.is_audio_playing,
            wp.hidden_since,
            never_hibernate_hosts,
            site_prefs,
            is_capturing,
            now,
        );
        if !eligible {
            let norm = crate::engine::normalize_target_url(wp.url);
            if !norm.is_empty() {
                protected.insert(norm);
            }
        }
    }
    if let Some(g_url) = glance_url {
        let norm = crate::engine::normalize_target_url(g_url);
        if !norm.is_empty() {
            protected.insert(norm);
        }
    }
    protected
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn select_tabs_to_freeze(
    tabs: &[crate::tab::Tab],
    active_tab_id: Option<u64>,
    split_tab_id: Option<u64>,
    keep_pinned_awake: bool,
    never_hibernate_hosts: &[String],
    site_prefs: &SitePrefsStore,
    is_capturing: bool,
    now: Instant,
    require_webview: bool,
    web_panels: &[WebPanelFreezeCandidate<'_>],
    glance_url: Option<&str>,
) -> Vec<(u64, String)> {
    let protected = collect_protected_freeze_urls(
        tabs,
        active_tab_id,
        split_tab_id,
        keep_pinned_awake,
        never_hibernate_hosts,
        site_prefs,
        is_capturing,
        now,
        require_webview,
        web_panels,
        glance_url,
    );
    tabs.iter()
        .filter(|tab| {
            can_freeze_tab_at(
                tab,
                active_tab_id,
                split_tab_id,
                keep_pinned_awake,
                never_hibernate_hosts,
                site_prefs,
                is_capturing,
                now,
                require_webview,
            ) && !protected.contains(&crate::engine::normalize_target_url(&tab.url))
        })
        .map(|tab| (tab.id, tab.url.clone()))
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn select_web_panels_to_freeze(
    tabs: &[crate::tab::Tab],
    active_tab_id: Option<u64>,
    split_tab_id: Option<u64>,
    keep_pinned_awake: bool,
    never_hibernate_hosts: &[String],
    site_prefs: &SitePrefsStore,
    is_capturing: bool,
    now: Instant,
    require_webview: bool,
    web_panels: &[WebPanelFreezeCandidate<'_>],
    glance_url: Option<&str>,
) -> Vec<(usize, String)> {
    let protected = collect_protected_freeze_urls(
        tabs,
        active_tab_id,
        split_tab_id,
        keep_pinned_awake,
        never_hibernate_hosts,
        site_prefs,
        is_capturing,
        now,
        require_webview,
        web_panels,
        glance_url,
    );
    web_panels
        .iter()
        .filter(|wp| {
            can_freeze_web_panel_at(
                wp.url,
                wp.fallback_url,
                wp.is_visible,
                wp.is_frozen,
                wp.is_audio_playing,
                wp.hidden_since,
                never_hibernate_hosts,
                site_prefs,
                is_capturing,
                now,
            ) && !protected.contains(&crate::engine::normalize_target_url(wp.url))
        })
        .map(|wp| (wp.idx, wp.url.to_string()))
        .collect()
}

pub(crate) fn should_auto_close_devtools(
    devtools_open: bool,
    hidden_since: Option<Instant>,
    now: Instant,
) -> bool {
    !devtools_open
        && hidden_since
            .is_some_and(|t| now.saturating_duration_since(t).as_secs() >= DEVTOOLS_GRACE_SECS)
}

pub(super) fn last_cursor_pos() -> (f32, f32) {
    (
        f32::from_bits(LAST_CURSOR_X.load(Ordering::Relaxed)),
        f32::from_bits(LAST_CURSOR_Y.load(Ordering::Relaxed)),
    )
}

pub(super) fn store_last_cursor_pos(x: f32, y: f32) {
    LAST_CURSOR_X.store(x.to_bits(), Ordering::Relaxed);
    LAST_CURSOR_Y.store(y.to_bits(), Ordering::Relaxed);
}

pub(super) fn set_track_cursor_live(track: bool) {
    TRACK_CURSOR_LIVE.store(track, Ordering::Relaxed);
}

pub(super) fn track_cursor_live() -> bool {
    TRACK_CURSOR_LIVE.load(Ordering::Relaxed)
}

pub(super) fn is_internal_page(url: &str) -> bool {
    url.starts_with("ixo://")
}

pub(super) fn target_sidebar_width(mode: SidebarMode, expanded_w: f32) -> f32 {
    match mode {
        SidebarMode::Expanded => expanded_w.clamp(160.0, 380.0),
        SidebarMode::Compact => SIDEBAR_COMPACT_W,
        SidebarMode::Hidden | SidebarMode::Autohide => 0.0,
    }
}

pub(super) fn make_tab_thumbnail(fb_arc: &std::sync::Arc<std::sync::Mutex<crate::engine::FrameBuffer>>) -> Option<image::Handle> {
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
    let fallback = image::Handle::from_bytes(LOGO_BYTES);
    (fallback.clone(), fallback)
}

fn normalize_inspect_url(u: &str) -> String {
    u.split('#').next().unwrap_or(u).trim_end_matches('/').to_string()
}

fn fetch_local_devtools_url(target_url: &str) -> Option<String> {
    let targets = crate::engine::list_cdp_targets(std::time::Duration::from_millis(800));
    let devtools_host = crate::engine::devtools_host();

    let norm_target = normalize_inspect_url(target_url);
    let target_host = crate::ui::favicon_cache::extract_host(target_url);
    let pages: Vec<&serde_json::Value> = targets
        .iter()
        .filter(|item| {
            if item.get("type").and_then(|v| v.as_str()) != Some("page") {
                return false;
            }
            let u = item.get("url").and_then(|v| v.as_str()).unwrap_or("");
            !u.starts_with("devtools://")
                && !u.contains("chrome-devtools-frontend")
                && !u.contains(&devtools_host)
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

    crate::engine::devtools_url_for_target(pick)
}

pub(super) fn load_wallpaper_handle_for(key: &str) -> Option<image::Handle> {
    if crate::storage::is_private_mode() {
        return Some(image::Handle::from_bytes(WALLPAPER_PRIVATE_BYTES));
    }
    match key {
        "none" | "dark" | "obsidian" | "pure_black" => None,
        "bg1" | "wallpaper1" => Some(image::Handle::from_bytes(WALLPAPER_1_BYTES)),
        "bg2" | "wallpaper2" | "default" | "" => Some(image::Handle::from_bytes(WALLPAPER_2_BYTES)),
        custom => {
            let p = std::path::PathBuf::from(custom);
            if p.exists() {
                Some(image::Handle::from_path(p))
            } else {
                Some(image::Handle::from_bytes(WALLPAPER_2_BYTES))
            }
        }
    }
}

pub(super) fn load_wallpaper_handle(cfg: &Config) -> Option<image::Handle> {
    load_wallpaper_handle_for(cfg.startpage.wallpaper.as_str())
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

pub(super) fn make_custom_wallpaper_preview_for(path_str: &str) -> Option<image::Handle> {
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

pub(super) fn check_is_default_browser() -> bool {
    #[cfg(target_os = "windows")]
    {
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
                "/v",
                "ProgId",
            ])
            .no_console()
            .output()
            .ok();
        out.map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .to_ascii_lowercase()
                .contains("ixourl")
        })
        .unwrap_or(false)
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("defaults")
            .args([
                "read",
                "com.apple.LaunchServices/com.apple.launchservices.secure",
                "LSHandlers",
            ])
            .output()
            .ok()
            .map(|o| {
                let s = String::from_utf8_lossy(&o.stdout).to_ascii_lowercase();
                s.contains("https") && s.contains("ixo")
            })
            .unwrap_or(false)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::process::Command::new("xdg-settings")
            .args(["get", "default-web-browser"])
            .output()
            .ok()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .to_lowercase()
                    .contains("ixo")
            })
            .unwrap_or(false)
    }
}

#[cfg(target_os = "windows")]
fn ensure_windows_browser_registration() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe_str = exe.to_string_lossy().to_string();
    let icon_str = exe
        .parent()
        .map(|p| p.join("ixo.ico"))
        .filter(|p| p.exists())
        .map(|p| format!("{},0", p.to_string_lossy()))
        .unwrap_or_else(|| format!("{exe_str},0"));
    let open_cmd = format!("\"{exe_str}\" \"%1\"");

    let entries: &[(&str, Option<&str>, &str)] = &[
        (r"HKCU\Software\Clients\StartMenuInternet\Ixo", None, "Ixo Browser"),
        (
            r"HKCU\Software\Clients\StartMenuInternet\Ixo\Capabilities",
            Some("ApplicationName"),
            "Ixo Browser",
        ),
        (
            r"HKCU\Software\Clients\StartMenuInternet\Ixo\Capabilities",
            Some("ApplicationDescription"),
            "Ultra-lightweight, private, native Rust web browser",
        ),
        (
            r"HKCU\Software\Clients\StartMenuInternet\Ixo\Capabilities",
            Some("ApplicationIcon"),
            &icon_str,
        ),
        (
            r"HKCU\Software\Clients\StartMenuInternet\Ixo\Capabilities\URLAssociations",
            Some("http"),
            "IxoURL",
        ),
        (
            r"HKCU\Software\Clients\StartMenuInternet\Ixo\Capabilities\URLAssociations",
            Some("https"),
            "IxoURL",
        ),
        (
            r"HKCU\Software\Clients\StartMenuInternet\Ixo\Capabilities\FileAssociations",
            Some(".htm"),
            "IxoHTML",
        ),
        (
            r"HKCU\Software\Clients\StartMenuInternet\Ixo\Capabilities\FileAssociations",
            Some(".html"),
            "IxoHTML",
        ),
        (
            r"HKCU\Software\Clients\StartMenuInternet\Ixo\DefaultIcon",
            None,
            &icon_str,
        ),
        (
            r"HKCU\Software\Clients\StartMenuInternet\Ixo\shell\open\command",
            None,
            &open_cmd,
        ),
        (
            r"HKCU\Software\RegisteredApplications",
            Some("Ixo"),
            r"Software\Clients\StartMenuInternet\Ixo\Capabilities",
        ),
        (r"HKCU\Software\Classes\IxoURL", None, "Ixo URL"),
        (r"HKCU\Software\Classes\IxoURL", Some("URL Protocol"), ""),
        (r"HKCU\Software\Classes\IxoURL\DefaultIcon", None, &icon_str),
        (
            r"HKCU\Software\Classes\IxoURL\shell\open\command",
            None,
            &open_cmd,
        ),
        (r"HKCU\Software\Classes\IxoHTML", None, "Ixo HTML Document"),
        (r"HKCU\Software\Classes\IxoHTML\DefaultIcon", None, &icon_str),
        (
            r"HKCU\Software\Classes\IxoHTML\shell\open\command",
            None,
            &open_cmd,
        ),
    ];

    for (key, name, val) in entries {
        let mut cmd = std::process::Command::new("reg");
        cmd.args(["add", key]);
        if let Some(vname) = name {
            cmd.args(["/v", vname]);
        } else {
            cmd.arg("/ve");
        }
        cmd.args(["/t", "REG_SZ", "/d", val, "/f"]);
        let _ = cmd.no_console().output();
    }
}

pub(super) fn make_default_browser() -> (bool, String) {
    #[cfg(target_os = "windows")]
    {
        ensure_windows_browser_registration();
        if check_is_default_browser() {
            return (true, "Ixo is already set as your default browser.".to_string());
        }
        let launched = std::process::Command::new("cmd")
            .args([
                "/C",
                "start",
                "",
                "ms-settings:defaultapps?registeredAppUser=Ixo",
            ])
            .no_console()
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !launched {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", "ms-settings:defaultapps"])
                .no_console()
                .status();
        }
        (
            check_is_default_browser(),
            "Opened Windows Default Apps — select Ixo Browser and click 'Set default'.".to_string(),
        )
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.Desktop-Settings.extension")
            .status();
        (
            check_is_default_browser(),
            "Opened macOS Settings — select Ixo under Default web browser.".to_string(),
        )
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let status = std::process::Command::new("xdg-settings")
            .args(["set", "default-web-browser", "ixo.desktop"])
            .status();
        let is_default = check_is_default_browser()
            || status.map(|s| s.success()).unwrap_or(false);
        let msg = if is_default {
            "Ixo is set as your default browser.".to_string()
        } else {
            "Could not register ixo.desktop via xdg-settings.".to_string()
        };
        (is_default, msg)
    }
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
    let Ok(out) = cmd.with_doh().no_console().output() else {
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

impl IxoApp {
    pub fn boot_primary(
        window_id: window::Id,
        initial_cli_url: Option<String>,
        init_size: (f32, f32),
    ) -> (Self, Task<Message>) {
        Self::boot_window(
            window_id,
            WindowBootMode::Primary {
                cli_url: initial_cli_url,
            },
            init_size,
        )
    }

    pub fn boot_secondary(
        window_id: window::Id,
        url: String,
        title: Option<String>,
        init_size: (f32, f32),
    ) -> (Self, Task<Message>) {
        Self::boot_window(window_id, WindowBootMode::Secondary { url, title }, init_size)
    }

    pub fn boot_app_window(
        window_id: window::Id,
        pwa: crate::browser::pwa::PwaWindowConfig,
        init_size: (f32, f32),
    ) -> (Self, Task<Message>) {
        Self::boot_window(window_id, WindowBootMode::AppWindow { pwa }, init_size)
    }

    pub fn boot_window(
        window_id: window::Id,
        mode: WindowBootMode,
        init_size: (f32, f32),
    ) -> (Self, Task<Message>) {
        let is_primary = matches!(mode, WindowBootMode::Primary { .. });
        let pwa_app_boot = match &mode {
            WindowBootMode::AppWindow { pwa } => Some(pwa.clone()),
            _ => None,
        };
        let pwa_icon_handle = pwa_app_boot
            .as_ref()
            .and_then(|p| p.icon_path.as_deref())
            .and_then(|path| std::fs::read(path).ok())
            .map(image::Handle::from_bytes);
        if is_primary {
            crate::diag::note("Window created; restoring tabs");
        } else if pwa_app_boot.is_some() {
            crate::diag::note("Standalone PWA window created");
        } else {
            crate::diag::note("Secondary window created");
        }
        let mut config = Config::load();
        if is_primary {
            crate::filter::set_global_shield_enabled(config.privacy.adblock_enabled);
            crate::filter::set_tracking_level(&config.privacy.tracking_protection);
            crate::filter::set_send_dnt_gpc(config.privacy.send_dnt_gpc);
            crate::filter::threats::set_enabled(config.privacy.threat_protection);
            crate::filter::threats::warm_up();
            crate::storage::set_custom_downloads_dir(&config.downloads.directory);
            crate::storage::set_ask_where_to_save(config.downloads.ask_where_to_save);
            crate::browser::turbo_download::set_turbo_config(
                config.downloads.turbo_download,
                config.downloads.turbo_segments,
            );
            crate::engine::set_min_font_size(config.appearance.min_font_size);
            crate::engine::set_website_color_scheme(&config.appearance.website_color_scheme);
            crate::ui::viewport::set_smooth_scroll_enabled(config.performance.smooth_scrolling);
            crate::ui::viewport::set_scroll_speed(config.performance.scroll_speed);
        }

        let wp_custom_previews = HashMap::new();
        let init_icon_theme_key = (
            config.appearance.accent_color.clone(),
            config.appearance.theme.eq_ignore_ascii_case("light"),
        );
        let init_icons = CachedIcons::new(&init_icon_theme_key.0, init_icon_theme_key.1);

        let (engine_tx, engine_rx) = mpsc::channel();
        let (suggest_tx, suggest_rx) = mpsc::channel();
        let (devtools_tx, devtools_rx) = mpsc::channel();
        let (scan_tx, scan_rx) = mpsc::channel();
        let is_private = crate::storage::is_private_mode();
        let saved_raw = SessionState::load_raw();
        let init_closed_tabs = if !is_primary || is_private {
            Vec::new()
        } else {
            saved_raw
                .as_ref()
                .map(|s| s.closed_tabs.clone())
                .unwrap_or_default()
        };
        let init_maximized = if is_primary {
            saved_raw
                .as_ref()
                .map(|s| s.window_maximized)
                .unwrap_or(false)
        } else {
            false
        };
        let init_win_w = init_size.0.clamp(640.0, 7680.0);
        let init_win_h = init_size.1.clamp(420.0, 4320.0);

        let mut tabs = TabManager::new(config.performance.max_active_tabs);
        tabs.keep_audio_awake = config.performance.keep_audio_awake;
        tabs.keep_pinned_awake = config.performance.keep_pinned_awake;
        tabs.freeze_only_mode = config.performance.freeze_only_mode;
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
        let devtools_bottom_init = config.general.devtools_bottom;

        // Always restore saved Workspace definitions (names/colors/icons) so every window
        // shares the user's configured Spaces.
        let saved_active_ws = saved_raw
            .as_ref()
            .map(|s| s.active_workspace_id.clone())
            .filter(|id| !id.is_empty());
        if let Some(ref raw) = saved_raw {
            if !raw.workspaces.is_empty() || saved_active_ws.is_some() {
                tabs.set_workspaces(
                    raw.workspaces.clone(),
                    saved_active_ws
                        .clone()
                        .unwrap_or_else(crate::tab::default_workspace_id),
                );
            }
        }

        let mut restored_active_id: Option<u64> = None;
        let start_url = match mode {
            WindowBootMode::Primary {
                cli_url: initial_cli_url,
            } => {
                let had_cli_url = initial_cli_url
                    .as_ref()
                    .map(|u| !u.trim().is_empty())
                    .unwrap_or(false);

                // Firefox-style What's New tab: ONLY appears once on startup AFTER restarting into
                // a newer Ixo version (never pops up mid-session while browsing, and never interrupts
                // first-run Onboarding on fresh installs).
                let should_show_whats_new = !is_private
                    && crate::browser::updater::should_show_whats_new_on_startup(
                        &config.general.last_seen_version,
                        crate::browser::updater::CURRENT_VERSION,
                        config.general.onboarding_completed,
                    );
                if !is_private
                    && config.general.last_seen_version != crate::browser::updater::CURRENT_VERSION
                {
                    config.general.last_seen_version =
                        crate::browser::updater::CURRENT_VERSION.to_string();
                    let _ = config.save();
                }

                if !is_private && config.general.restore_session {
                    if let Some(sess) = SessionState::load() {
                        restored_active_id = restore_session_tabs_sleeping(
                            &mut tabs,
                            &sess,
                            saved_active_ws.as_deref(),
                        );
                    }
                }

                if let Some(u) = initial_cli_url.filter(|u| !u.trim().is_empty()) {
                    // Launching Ixo by clicking an external link keeps every restored session
                    // tab in `Sleeping` (0 MB) and opens only the clicked URL.
                    let (cli_id, _) = tabs.create_tab(&u);
                    if let Some(t) = tabs.get_tab_mut(cli_id) {
                        t.title = if u == "ixo://start" {
                            "New Tab".to_string()
                        } else {
                            u.clone()
                        };
                    }
                    let _ = tabs.switch_to_tab(cli_id);
                    restored_active_id = Some(cli_id);
                    u
                } else if should_show_whats_new && !had_cli_url {
                    // Keep every restored session tab in `Sleeping` (0 MB) while showing What's New.
                    let (wn_id, _) = tabs.create_tab("ixo://whats-new");
                    if let Some(t) = tabs.get_tab_mut(wn_id) {
                        t.title = format!(
                            "What's New in Ixo v{}",
                            crate::browser::updater::CURRENT_VERSION
                        );
                    }
                    let _ = tabs.switch_to_tab(wn_id);
                    restored_active_id = Some(wn_id);
                    "ixo://whats-new".to_string()
                } else if let Some(act_id) = restored_active_id {
                    let _ = tabs.switch_to_tab(act_id);
                    tabs.active_tab()
                        .map(|t| t.url.clone())
                        .unwrap_or_else(|| "ixo://start".to_string())
                } else {
                    let u = config.general.homepage.clone();
                    let (first_id, _) = tabs.create_tab(&u);
                    if let Some(t) = tabs.get_tab_mut(first_id) {
                        t.title = if u == "ixo://start" {
                            "New Tab".to_string()
                        } else {
                            u.clone()
                        };
                    }
                    restored_active_id = Some(first_id);
                    u
                }
            }
            WindowBootMode::Secondary { url, title } => {
                // Secondary windows start cleanly with a single tab at `url` (or `ixo://start`)
                // and NEVER duplicate the primary window's restored session tabs.
                let target_url = if url.trim().is_empty() {
                    "ixo://start".to_string()
                } else {
                    url
                };
                let (first_id, _) = tabs.create_tab(&target_url);
                if let Some(t) = tabs.get_tab_mut(first_id) {
                    t.title = title
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| match target_url.as_str() {
                            "ixo://start" => "New Tab".to_string(),
                            "ixo://whats-new" => format!(
                                "What's New in Ixo v{}",
                                crate::browser::updater::CURRENT_VERSION
                            ),
                            "ixo://settings" => "Settings".to_string(),
                            "ixo://downloads" => "Downloads".to_string(),
                            "ixo://extensions" => "Extensions".to_string(),
                            "ixo://history" => "History".to_string(),
                            _ => target_url.clone(),
                        });
                }
                let _ = tabs.switch_to_tab(first_id);
                restored_active_id = Some(first_id);
                target_url
            }
            WindowBootMode::AppWindow { pwa } => {
                let target_url = pwa.start_url.clone();
                let (first_id, _) = tabs.create_tab(&target_url);
                if let Some(t) = tabs.get_tab_mut(first_id) {
                    t.title = pwa.name.clone();
                }
                let _ = tabs.switch_to_tab(first_id);
                restored_active_id = Some(first_id);
                target_url
            }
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
        for wp in &config.web_panels {
            let _ = favicons.get_or_fetch(&wp.url);
        }
        if !is_internal_page(&start_url) {
            let _ = favicons.get_or_fetch(&start_url);
        }

        let (logo_tab_handle, logo_start_handle) = load_crisp_logo_handles();
        let wallpaper_handle = if start_url == "ixo://start" {
            load_wallpaper_handle(&config)
        } else {
            None
        };
        let wp_preview_bg1 = None;
        let wp_preview_bg2 = None;
        let settings_homepage_input = config.general.homepage.clone();
        let settings_search_tmpl_input = config.general.search_engine.clone();
        let settings_doh_custom_input = config.privacy.doh_custom_url.clone();
        let settings_vt_key_input = config.privacy.virustotal_api_key.clone();
        let settings_kb_palette = config.keybindings.command_palette.clone();
        let settings_kb_new_tab = config.keybindings.new_tab.clone();
        let settings_kb_close_tab = config.keybindings.close_tab.clone();
        let settings_kb_sidebar = config.keybindings.toggle_sidebar.clone();
        // Defer recursive profile disk walk and OS default-browser subprocess checks until
        // ixo://settings is opened so cold startup stays instant (especially on Windows NTFS).
        let settings_disk_usage_text = "—".to_string();
        let settings_is_default_browser = false;
        let settings_widevine_status = crate::engine::widevine::inspect_status(
            &crate::engine::widevine::default_profile_dir(),
            config.privacy.enable_drm,
        );
        let (updater_tx, updater_rx) = mpsc::channel();
        let (ai_tx, ai_rx) = mpsc::channel();
        let (gcal_tx, gcal_rx) = mpsc::channel();
        let gcal_connected = crate::browser::gcal::GcalAuthState::is_connected();
        let ai_key_saved = crate::storage::vault::has_ai_api_key();
        let ai_endpoint_input = config.ai.endpoint.clone();
        let ai_model_input = config.ai.model.clone();
        let ai_ntfy_input = config.ai.ntfy_topic.clone();
        let mut reminders = crate::storage::ReminderStore::load();
        let missed_reminders = if is_primary {
            let missed = reminders.take_due_reminders(chrono::Utc::now().timestamp());
            if !missed.is_empty() {
                let summary = if missed.len() == 1 {
                    missed[0].title.clone()
                } else {
                    format!("{} (+{} more)", missed[0].title, missed.len() - 1)
                };
                crate::engine::send_os_notification(
                    &format!("Missed {} reminder(s)", missed.len()),
                    &summary,
                );
            }
            missed
        } else {
            Vec::new()
        };
        let (task_mgr_tx, task_mgr_rx) = mpsc::channel();
        let (freeze_res_tx, freeze_res_rx) = mpsc::channel();
        let (reclaim_done_tx, reclaim_done_rx) = mpsc::channel();
        let mut task_mgr_expanded = HashSet::new();
        task_mgr_expanded.insert("group:os".to_string());
        let initial_update_status = if let Some(ready) =
            crate::browser::updater::load_cached_ready_update()
        {
            crate::browser::updater::UpdateStatus::Ready(ready)
        } else {
            crate::browser::updater::UpdateStatus::Idle
        };
        // Always check for newer releases on startup when enabled (primary window only so
        // opening secondary windows doesn't spawn redundant update checks).
        if is_primary && config.general.auto_check_updates {
            crate::browser::updater::spawn_check_thread(
                config.general.auto_download_updates,
                std::time::Duration::from_secs(4),
                updater_tx.clone(),
            );
        }
        let init_zoom = config.appearance.default_zoom;
        let devtools_tab_id = crate::tab::allocate_global_devtools_tab_id();
        let mut app = Self {
            config,
            tabs,
            layout,
            history: HistoryStore::load(),
            downloads: DownloadStore::load(),
            bookmarks: BookmarkStore::load(),
            pwa_store: crate::browser::pwa::PwaStore::load(),
            pwa_app: pwa_app_boot,
            pwa_icon_handle,
            tab_pwa_candidates: HashMap::new(),
            pwa_popover_open: false,
            pwa_auto_prompt: None,
            pwa_auto_prompted_hosts: HashSet::new(),
            private_pwa_dismissed_hosts: HashSet::new(),
            pwa_name_input: String::new(),
            pwa_add_desktop_shortcut: crate::browser::pwa::default_add_desktop_shortcut(),
            pwa_installing: false,
            pwa_status_msg: None,
            passwords: PasswordStore::load(),
            site_prefs: SitePrefsStore::load(),
            favicons,
            engine_tx,
            engine_rx,
            devtools_tx,
            devtools_rx,
            suggest_tx,
            suggest_rx,
            updater_tx,
            updater_rx,
            ai_tx,
            ai_rx,
            ai_messages: Vec::new(),
            ai_input: String::new(),
            ai_loading: false,
            ai_error: None,
            ai_extra_tab_ids: HashSet::new(),
            ai_collected_contexts: Vec::new(),
            ai_expected_contexts: 0,
            ai_context_deadline: None,
            ai_api_key_input: String::new(),
            ai_key_saved,
            ai_endpoint_input,
            ai_model_input,
            ai_ntfy_input,
            reminders,
            missed_reminders,
            reminder_title_input: String::new(),
            reminder_when_input: "30m".to_string(),
            reminder_repeat: "none".to_string(),
            reminder_attach_tab: false,
            reminder_status: None,
            last_reminder_check: Instant::now(),
            gcal_tx,
            gcal_rx,
            gcal_client_id_input: String::new(),
            gcal_client_secret_input: String::new(),
            gcal_connected,
            gcal_status: None,
            update_status: initial_update_status,
            suggest_gen: Arc::new(AtomicU64::new(0)),
            suggest_web: Vec::new(),
            suggest_open: false,
            suggest_selected: 0,
            url_input: format_display_url(&start_url),
            url_focused: false,
            startpage_query: String::new(),
            url_input_id: iced::widget::Id::unique(),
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
            web_panel_views: HashMap::new(),
            web_panel_focused: false,
            web_panel_url_input: String::new(),
            web_panel_menu: None,
            resizing_web_panel: false,
            extensions_list: crate::browser::extensions::ExtensionStore::snapshot(),
            extensions_status_msg: None,
            extensions_url_input: String::new(),
            extensions_search: String::new(),
            extensions_installing: None,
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
            password_offer_reveal: false,
            pw_autofill_popup: None,
            hover_status_url: String::new(),
            hover_viewport_pos: (0.0, 0.0),
            pending_external_protocol: None,
            pending_dangerous_site: None,
            download_scans: HashMap::new(),
            pending_dangerous_download: None,
            scan_tx,
            scan_rx,
            settings_vt_key_input,
            external_proto_always_allow: false,
            allowed_external_protocols: HashSet::new(),
            pending_site_permission: None,
            pending_site_permission_queue: std::collections::VecDeque::new(),
            app_menu_open: false,
            zoom_level: init_zoom,
            translate_target_lang: "Indonesian".to_string(),
            translate_original_url: None,
            shield_pulse_at: None,
            find_bar_open: false,
            find_query: String::new(),
            find_input_id: iced::widget::Id::unique(),
            pending_focus_window: false,
            web_fullscreen: false,
            web_fullscreen_tab: None,
            pending_fullscreen_mode: None,
            settings_category: SettingsCategory::HomeStartup,
            settings_search: String::new(),
            settings_homepage_input,
            settings_search_tmpl_input,
            settings_new_eng_name: String::new(),
            settings_new_eng_kw: String::new(),
            settings_new_eng_url: String::new(),
            settings_clear_domain_input: String::new(),
            settings_doh_custom_input,
            settings_never_hibernate_input: String::new(),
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
            detected_browsers: Vec::new(),
            import_result_banner: None,
            settings_status_toast: None,
            settings_widevine_status,
            settings_widevine_busy: false,
            zero_copy_watchdog_since: None,
            zero_copy_watchdog_loaded_since: None,
            wp_preview_bg1,
            wp_preview_bg2,
            wp_custom_previews,
            pending_confirm_quit: false,
            pending_confirm_close_others: None,
            pending_confirm_freeze_only: false,
            devtools_open: false,
            devtools_bottom: devtools_bottom_init,
            devtools_tab_id,
            devtools_webview: None,
            devtools_target_tab: None,
            devtools_hidden_since: None,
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
            hovered_tab_anchor: None,
            hovered_tab_thumb: None,
            hover_thumbs: HashMap::new(),
            icons: init_icons,
            last_icon_theme_key: init_icon_theme_key,
            modifiers: iced::keyboard::Modifiers::empty(),
            mouse_buttons_mask: 0,
            last_mouse_click: None,
            window_id: Some(window_id),
            is_session_owner: is_primary,
            pending_window_requests: Vec::new(),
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
            web_drag_preview: None,
            cursor_pos: (0.0, 0.0),
            window_width: init_win_w,
            window_height: init_win_h,
            window_minimized: false,
            minimized_since: None,
            minimized_reclaim_triggered: false,
            window_maximized: init_maximized,
            unfocused_since: None,
            session_dirty_since: None,
            frozen_tabs: HashMap::new(),
            pending_resize: None,
            pending_split_resize: None,
            dl_anim_started_at: None,
            dl_flight: None,
            dl_completed_at: None,
            chrome_ctx_menu: None,
            closed_tabs: init_closed_tabs,
            glance: None,
            dl_pop_anim: None,
            dl_pop_progress: 0.0,
            container_modal_open: false,
            container_edit_id: None,
            container_name_input: String::new(),
            container_color_input: "#3b82f6".to_string(),
            container_icon_input: "fingerprint".to_string(),
            workspace_modal_open: false,
            workspace_popover_open: false,
            workspace_menu_open: false,
            workspace_all_modal_open: false,
            workspace_modal_edit_id: None,
            workspace_modal_name: String::new(),
            workspace_modal_color: "#f97316".to_string(),
            workspace_modal_icon: "compass".to_string(),
            workspace_modal_theme: None,
            workspace_modal_wallpaper: None,
            workspace_slide_anim: None,
            whats_new_anim: if start_url == "ixo://whats-new" {
                Some(Instant::now())
            } else {
                None
            },
            scratchpad_content: iced::widget::text_editor::Content::with_text(
                &crate::browser::reader::load_scratchpad(),
            ),
            scratchpad_saved_at: None,
            eco_popover_open: false,
            tools_popover_open: false,
            video_dl_popover_open: false,
            video_dl_has_ytdlp: None,
            video_dl_installing: false,
            video_dl_status: None,
            cached_process_ram_bytes: crate::engine::process_tree_memory_bytes(),
            free_ram_toast: None,
            task_mgr_open: false,
            task_mgr_snapshot: None,
            task_mgr_tx,
            task_mgr_rx,
            task_mgr_in_flight: Arc::new(AtomicBool::new(false)),
            task_mgr_last_poll: Instant::now(),
            task_mgr_poll_count: 0,
            task_mgr_expanded,
            task_mgr_selected: None,
            task_mgr_sort: TaskMgrSort::Memory,
            task_mgr_sort_desc: true,
            task_mgr_ctx_menu: None,
            task_mgr_status: None,
            cmd_palette_open: false,
            cmd_palette_query: String::new(),
            cmd_palette_selected: 0,
            cmd_palette_input_id: iced::widget::Id::unique(),
            onboarding_step: 0,
            onboarding_started_at: Instant::now(),
            onboarding_anim_at: Instant::now(),
            onboarding_launch_anim: None,
            last_activity_at: Instant::now(),
            last_battery_check: Instant::now(),
            last_idle_hibernate_check: Instant::now(),
            last_favicon_poll: Instant::now(),
            last_mem_poll: Instant::now(),
            last_minimized_poll: Instant::now(),
            last_update_check: Instant::now(),
            update_check_failures: 0,
            update_prompt_dismissed: false,
            update_apply_when_ready: false,
            last_auto_reclaim: Instant::now(),
            last_renderer_heap_trim: Instant::now(),
            started_at: Instant::now(),
            startup_trim_done: !is_primary,
            mem_reclaim_in_flight: Arc::new(AtomicBool::new(false)),
            freeze_res_tx,
            freeze_res_rx,
            reclaim_done_tx,
            reclaim_done_rx,
            on_battery: crate::engine::is_on_battery_power(),
        };

        app.apply_performance_mode();
        app.refresh_workspace_icons();
        app.sync_internal_assets_memory();
        app.zoom_level = app.zoom_for_url(&start_url);
        if is_primary {
            crate::filter::start_filter_list_sync();
        }

        if app.config.general.onboarding_completed && !is_internal_page(&start_url) {
            if let Some(act_id) = restored_active_id {
                app.ensure_tab_webview(act_id, app.viewport_size);
            }
        }

        (app, Task::none())
    }

    pub fn title(&self) -> String {
        if let Some(ref pwa) = self.pwa_app {
            if let Some(tab) = self.tabs.active_tab() {
                if !tab.title.is_empty()
                    && tab.title != "New Tab"
                    && !tab.title.eq_ignore_ascii_case(&pwa.name)
                {
                    return format!("{} — {}", tab.title, pwa.name);
                }
            }
            return pwa.name.clone();
        }
        let suffix = if crate::storage::is_private_mode() {
            "Ixo — Private"
        } else {
            "Ixo"
        };
        if let Some(tab) = self.tabs.active_tab() {
            if !tab.title.is_empty() && tab.title != "New Tab" {
                return format!("{} — {}", tab.title, suffix);
            }
        }
        suffix.to_string()
    }

    pub fn theme(&self) -> Theme {
        if self.is_light_theme() {
            Theme::Light
        } else {
            Theme::Dark
        }
    }

    pub(super) fn effective_wallpaper_key(&self) -> &str {
        self.tabs
            .active_workspace()
            .and_then(|w| w.wallpaper_override.as_deref())
            .filter(|s| !s.is_empty())
            .unwrap_or(self.config.startpage.wallpaper.as_str())
    }

    pub(super) fn refresh_workspace_wallpaper(&mut self) {
        let on_startpage = self
            .tabs
            .active_tab()
            .map(|t| is_internal_page(&t.url) && t.url == "ixo://start")
            .unwrap_or(false);
        if on_startpage {
            let key = self.effective_wallpaper_key().to_string();
            self.wallpaper_handle = load_wallpaper_handle_for(&key);
        } else {
            self.wallpaper_handle = None;
        }
    }

    pub(super) fn refresh_workspace_icons(&mut self) {
        let hex = self
            .tabs
            .active_workspace()
            .map(|w| w.color_hex.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| self.config.appearance.accent_color.clone());
        let is_light = self.is_light_theme();
        let next_key = (hex.clone(), is_light);
        if self.last_icon_theme_key != next_key {
            icons::clear_icon_cache();
            self.last_icon_theme_key = next_key;
        }
        self.icons = CachedIcons::new(&hex, is_light);
    }

    pub(super) fn is_task_manager_active(&self) -> bool {
        self.task_mgr_open
            || self
                .tabs
                .active_tab()
                .is_some_and(|t| t.url == "ixo://task-manager")
            || self
                .split_tab_id
                .and_then(|id| self.tabs.get_tab(id))
                .is_some_and(|t| t.url == "ixo://task-manager")
    }

    pub(super) fn set_task_mgr_open(&mut self, open: bool) {
        self.task_mgr_open = open;
    }

    pub(super) fn set_session_owner(&mut self, owner: bool) {
        self.is_session_owner = owner;
        if !owner {
            self.session_dirty_since = None;
        }
    }

    pub(super) fn is_session_owner(&self) -> bool {
        self.is_session_owner
    }

    pub(super) fn take_window_requests(&mut self) -> Vec<WindowRequest> {
        std::mem::take(&mut self.pending_window_requests)
    }

    /// Collects all visible foreground URLs in this window (active tab, split pane, open Glance,
    /// and currently visible Web Panel). Returns empty when this window is minimized.
    pub(super) fn visible_foreground_urls(&self) -> Vec<String> {
        if self.window_minimized {
            return Vec::new();
        }
        let mut urls = Vec::new();
        for tid in [self.tabs.active_tab_id, self.split_tab_id]
            .into_iter()
            .flatten()
        {
            if let Some(tab) = self.tabs.get_tab(tid) {
                if !tab.url.is_empty() && !is_internal_page(&tab.url) {
                    urls.push(tab.url.clone());
                }
            }
        }
        if let Some(g_url) = self.live_glance_url() {
            if !g_url.is_empty() && !is_internal_page(&g_url) {
                urls.push(g_url);
            }
        }
        if let ActiveDrawer::WebPanel(idx) = self.active_drawer {
            if let Some(live) = self.web_panel_views.get(&idx) {
                let url = live
                    .webview
                    .current_url()
                    .or_else(|| self.config.web_panels.get(idx).map(|c| c.url.clone()))
                    .unwrap_or_default();
                if !url.is_empty() && !is_internal_page(&url) {
                    urls.push(url);
                }
            }
        }
        urls
    }

    pub(super) fn wants_efficiency_mode(&self) -> bool {
        let idle = self
            .unfocused_since
            .is_some_and(|t| t.elapsed() >= std::time::Duration::from_secs(30));
        self.window_minimized || idle
    }

    pub(super) fn has_audible_tab(&self) -> bool {
        self.tabs.tabs.iter().any(|t| t.is_audio_playing)
            || self.web_panel_views.values().any(|wp| wp.is_audio_playing)
    }

    pub(super) fn has_live_webview(&self) -> bool {
        self.tabs.tabs.iter().any(|t| t.webview.is_some())
            || !self.web_panel_views.is_empty()
            || self.glance.is_some()
            || self.devtools_webview.is_some()
    }

    pub(super) fn wants_live_cursor_tracking(&self) -> bool {
        self.dragging_tab.is_some()
            || self.web_drag_preview.is_some()
            || self.resizing_sidebar
            || self.resizing_devtools
            || self.resizing_web_panel
    }

    pub(super) fn wants_medium_tick_rate(&self) -> bool {
        self.is_medium_rate_needed()
            || (cfg!(target_os = "macos") && self.has_live_webview())
    }

    pub(super) fn apply_direct_typed_chars(&mut self, typed: u32) {
        if typed > 0
            && (self.viewport_focused || self.split_focused)
            && !self.web_panel_focused
            && self.glance.is_none()
        {
            let target_tid = if self.split_focused {
                self.split_tab_id
            } else {
                self.tabs.active_tab_id
            };
            if let Some(tid) = target_tid {
                let is_web_tab = self
                    .tabs
                    .get_tab(tid)
                    .is_some_and(|t| !is_internal_page(&t.url));
                if is_web_tab {
                    for _ in 0..typed.min(8) {
                        self.tabs.note_tab_typed_char(tid);
                    }
                }
            }
        }
    }

    /// Cleanly closes every CEF webview owned by this window (`tabs`, `glance`, `devtools`,
    /// `web_panel_views`), evicts all of their GPU textures, clears per-tab adblock & capture
    /// state, and trims the process heap.
    pub(super) fn shutdown_all_webviews(&mut self) {
        for tab in &mut self.tabs.tabs {
            if let Some(wv) = tab.webview.take() {
                wv.close_now();
            }
            crate::ui::viewport::evict_gpu_tab(tab.id);
            crate::filter::clear_tab_blocked_count(tab.id);
            crate::engine::capture_idle::set_tab_capturing(tab.id, false);
        }
        if let Some(mut g) = self.glance.take() {
            if let Some(wv) = g.webview.take() {
                wv.close_now();
            }
            crate::ui::viewport::evict_gpu_tab(g.tab_id);
            crate::filter::clear_tab_blocked_count(g.tab_id);
            crate::engine::capture_idle::set_tab_capturing(g.tab_id, false);
        }
        if let Some(dt) = self.devtools_webview.take() {
            dt.close_now();
        }
        crate::ui::viewport::evict_gpu_tab(self.devtools_tab_id);
        crate::filter::clear_tab_blocked_count(self.devtools_tab_id);
        self.devtools_open = false;
        self.devtools_target_tab = None;
        self.devtools_hidden_since = None;

        for (_, live) in self.web_panel_views.drain() {
            crate::ui::viewport::evict_gpu_tab(live.tab_id);
            crate::filter::clear_tab_blocked_count(live.tab_id);
            crate::engine::capture_idle::set_tab_capturing(live.tab_id, false);
            live.webview.close_now();
        }
        self.hover_thumbs.clear();
        self.frozen_tabs.clear();
        if let Some(req) = self.pending_site_permission.take() {
            crate::engine::respond_site_permission(req.prompt_id, false);
        }
        while let Some(req) = self.pending_site_permission_queue.pop_front() {
            crate::engine::respond_site_permission(req.prompt_id, false);
        }
        self.download_scans.clear();
        self.download_scans.shrink_to_fit();
        self.wallpaper_handle = None;
        self.wp_preview_bg1 = None;
        self.wp_preview_bg2 = None;
        self.wp_custom_previews.clear();
        trim_process_heap();
    }

    pub(super) fn prune_download_scans(&mut self) {
        let live_ids: HashSet<u64> = self.downloads.entries.iter().map(|e| e.id).collect();
        self.download_scans.retain(|id, _| live_ids.contains(id));
        if self.download_scans.capacity() > 64
            && self.download_scans.len().saturating_mul(4) < self.download_scans.capacity()
        {
            self.download_scans.shrink_to_fit();
        }
    }

    /// Asks every live CEF renderer in this window to release fragmented freed glibc arena
    /// pages back to the OS via `malloc_trim(0)` (no-op on non-glibc platforms).
    pub(super) fn trim_all_renderer_heaps(&self, force: bool) {
        for tab in &self.tabs.tabs {
            if let Some(ref wv) = tab.webview {
                wv.trim_renderer_heap(force);
            }
        }
        if let Some(ref g) = self.glance {
            if let Some(ref wv) = g.webview {
                wv.trim_renderer_heap(force);
            }
        }
        for live in self.web_panel_views.values() {
            live.webview.trim_renderer_heap(force);
        }
    }

    pub(super) fn handle_hibernated_tabs(&mut self, hibernated: &[u64]) {
        if hibernated.is_empty() {
            return;
        }
        for hid in hibernated {
            self.hover_thumbs.remove(hid);
            self.frozen_tabs.remove(hid);
        }
        trim_process_heap();
        self.spawn_sleeping_worker_cleanup(600);
    }

    pub(super) fn collect_local_protected_worker_hosts(&self) -> HashSet<String> {
        let mut hosts = HashSet::new();
        for tab in &self.tabs.tabs {
            if !tab.is_sleeping() && !is_internal_page(&tab.url) && !tab.url.is_empty() {
                if let Some(h) = crate::filter::extract_host_lower(&tab.url) {
                    hosts.insert(h);
                }
            }
        }
        for &wp_idx in self.web_panel_views.keys() {
            if let Some(cfg) = self.config.web_panels.get(wp_idx) {
                if let Some(h) = crate::filter::extract_host_lower(&cfg.url) {
                    hosts.insert(h);
                }
            }
        }
        if let Some(ref g) = self.glance {
            if g.closing_at.is_none() {
                if let Some(h) = crate::filter::extract_host_lower(&g.url) {
                    hosts.insert(h);
                }
            }
        }
        for rule in &self.config.performance.never_hibernate_hosts {
            let r = rule.trim().to_ascii_lowercase();
            if !r.is_empty() {
                hosts.insert(r);
            }
        }
        hosts
    }

    pub(super) fn spawn_sleeping_worker_cleanup(&self, delay_ms: u64) {
        static CLEANUP_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
        if CLEANUP_IN_FLIGHT
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let port = crate::engine::cdp_port();
        let fallback_hosts = self.collect_local_protected_worker_hosts();
        let spawned = std::thread::Builder::new()
            .name("ixo-sw-cleanup".to_string())
            .spawn(move || {
                if delay_ms > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                }
                let keep_hosts = build_effective_protected_worker_hosts(fallback_hosts);
                let _ = crate::engine::stop_sleeping_tab_workers(port, &keep_hosts);
                CLEANUP_IN_FLIGHT.store(false, Ordering::Release);
            });
        if spawned.is_err() {
            CLEANUP_IN_FLIGHT.store(false, Ordering::Release);
        }
    }

    pub(super) fn enforce_tab_hibernation_limit(&mut self) {
        let hibernated = self.tabs.enforce_hibernation_limit();
        self.handle_hibernated_tabs(&hibernated);
    }

    pub(super) fn prune_favicon_handles(&mut self) {
        let mut keep_hosts: HashSet<String> = HashSet::new();
        for tab in &self.tabs.tabs {
            if let Some(h) = crate::ui::favicon_cache::extract_host(&tab.url) {
                keep_hosts.insert(h);
            }
        }
        for bm in &self.bookmarks.entries {
            if bm.folder == "Bookmarks Toolbar" && !bm.is_separator() {
                if let Some(h) = crate::ui::favicon_cache::extract_host(&bm.url) {
                    keep_hosts.insert(h);
                }
            }
        }
        for sc in &self.config.shortcuts {
            if let Some(h) = crate::ui::favicon_cache::extract_host(&sc.url) {
                keep_hosts.insert(h);
            }
        }
        for eng in &self.config.search.engines {
            if let Some(h) = crate::ui::favicon_cache::extract_host(&eng.url_template) {
                keep_hosts.insert(h);
            }
        }
        for wp in &self.config.web_panels {
            if let Some(h) = crate::ui::favicon_cache::extract_host(&wp.url) {
                keep_hosts.insert(h);
            }
        }
        self.favicons.prune_handles(&keep_hosts);
    }

    fn snapshot_web_panel_freeze_inputs(
        &self,
    ) -> Vec<(usize, String, Option<String>, bool, bool, bool, Option<Instant>)> {
        let active_wp = match self.active_drawer {
            ActiveDrawer::WebPanel(i) => Some(i),
            _ => None,
        };
        self.web_panel_views
            .iter()
            .map(|(&idx, live)| {
                let is_visible = Some(idx) == active_wp && !self.window_minimized;
                let cfg_url = self.config.web_panels.get(idx).map(|c| c.url.clone());
                let current = live.webview.current_url();
                let effective_url = current.or_else(|| cfg_url.clone()).unwrap_or_default();
                (
                    idx,
                    effective_url,
                    cfg_url,
                    is_visible,
                    live.is_frozen,
                    live.is_audio_playing,
                    live.hidden_since,
                )
            })
            .collect()
    }

    fn live_glance_url(&self) -> Option<String> {
        let g = self.glance.as_ref()?;
        let wv = g.webview.as_ref()?;
        Some(wv.current_url().unwrap_or_else(|| g.url.clone()))
    }

    pub(super) fn freeze_eligible_background_tabs(&mut self) {
        // Conservatively skip freezing whenever any tab captures camera/mic/screen.
        let is_capturing = crate::engine::capture_idle::any_tab_capturing();
        let now = Instant::now();
        let wp_owned = self.snapshot_web_panel_freeze_inputs();
        let wp_candidates: Vec<WebPanelFreezeCandidate<'_>> = wp_owned
            .iter()
            .map(|(idx, url, cfg_url, vis, frz, aud, hid)| WebPanelFreezeCandidate {
                idx: *idx,
                url: url.as_str(),
                fallback_url: cfg_url.as_deref(),
                is_visible: *vis,
                is_frozen: *frz,
                is_audio_playing: *aud,
                hidden_since: *hid,
            })
            .collect();
        let glance_url = self.live_glance_url();
        let to_freeze = select_tabs_to_freeze(
            &self.tabs.tabs,
            self.tabs.active_tab_id,
            self.split_tab_id,
            self.config.performance.keep_pinned_awake,
            &self.config.performance.never_hibernate_hosts,
            &self.site_prefs,
            is_capturing,
            now,
            true,
            &wp_candidates,
            glance_url.as_deref(),
        );
        let global_fg: HashSet<String> = crate::engine::foreground_urls_snapshot()
            .into_iter()
            .collect();
        for (id, url) in to_freeze {
            if global_fg.contains(&crate::engine::normalize_target_url(&url)) {
                continue;
            }
            if let Some(tab) = self.tabs.get_tab_mut(id) {
                tab.is_frozen = true;
            }
            self.frozen_tabs.insert(id, url.clone());
            spawn_cdp_set_tab_frozen_with_ack(
                url,
                true,
                Some((self.freeze_res_tx.clone(), false, id)),
            );
        }
    }

    pub(super) fn unfreeze_tab_if_needed(&mut self, tab_id: u64) {
        let was_tracked = self.frozen_tabs.remove(&tab_id);
        let url_to_resume = if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
            let was_frozen = tab.is_frozen || was_tracked.is_some();
            tab.is_frozen = false;
            if was_frozen {
                Some(if !tab.url.is_empty() {
                    tab.url.clone()
                } else {
                    was_tracked.unwrap_or_default()
                })
            } else {
                None
            }
        } else {
            None
        };
        if let Some(url) = url_to_resume {
            spawn_cdp_set_tab_frozen(url, false);
        }
    }

    pub(super) fn freeze_eligible_web_panels(&mut self) {
        let is_capturing = crate::engine::capture_idle::any_tab_capturing();
        let now = Instant::now();
        let wp_owned = self.snapshot_web_panel_freeze_inputs();
        let wp_candidates: Vec<WebPanelFreezeCandidate<'_>> = wp_owned
            .iter()
            .map(|(idx, url, cfg_url, vis, frz, aud, hid)| WebPanelFreezeCandidate {
                idx: *idx,
                url: url.as_str(),
                fallback_url: cfg_url.as_deref(),
                is_visible: *vis,
                is_frozen: *frz,
                is_audio_playing: *aud,
                hidden_since: *hid,
            })
            .collect();
        let glance_url = self.live_glance_url();
        let to_freeze = select_web_panels_to_freeze(
            &self.tabs.tabs,
            self.tabs.active_tab_id,
            self.split_tab_id,
            self.config.performance.keep_pinned_awake,
            &self.config.performance.never_hibernate_hosts,
            &self.site_prefs,
            is_capturing,
            now,
            true,
            &wp_candidates,
            glance_url.as_deref(),
        );
        let global_fg: HashSet<String> = crate::engine::foreground_urls_snapshot()
            .into_iter()
            .collect();
        for (idx, url) in to_freeze {
            if global_fg.contains(&crate::engine::normalize_target_url(&url)) {
                continue;
            }
            if let Some(live) = self.web_panel_views.get_mut(&idx) {
                live.is_frozen = true;
            }
            spawn_cdp_set_tab_frozen_with_ack(
                url,
                true,
                Some((self.freeze_res_tx.clone(), true, idx as u64)),
            );
        }
    }

    pub(super) fn maybe_auto_close_hidden_devtools(&mut self, now: Instant) -> bool {
        if !should_auto_close_devtools(self.devtools_open, self.devtools_hidden_since, now) {
            return false;
        }
        if let Some(wv) = self.devtools_webview.take() {
            wv.close_now();
        }
        crate::ui::viewport::evict_gpu_tab(self.devtools_tab_id);
        self.devtools_target_tab = None;
        self.devtools_hidden_since = None;
        trim_process_heap();
        true
    }

    pub(super) fn tick_workspace_slide(&mut self) {
        if let Some((started, dir)) = self.workspace_slide_anim {
            let t = (started.elapsed().as_secs_f32() / 0.18).clamp(0.0, 1.0);
            if t >= 1.0 {
                self.workspace_slide_anim = None;
                crate::ui::viewport::set_workspace_slide_offset_px(0.0);
            } else {
                let ease_out = 1.0 - (1.0 - t).powi(3);
                let offset = (1.0 - ease_out) * 140.0 * (dir as f32);
                crate::ui::viewport::set_workspace_slide_offset_px(offset);
            }
        }
    }

    pub(super) fn workspace_tab_slide_pad(&self) -> f32 {
        if let Some((started, _)) = self.workspace_slide_anim {
            let t = (started.elapsed().as_secs_f32() / 0.18).clamp(0.0, 1.0);
            let ease_out = 1.0 - (1.0 - t).powi(3);
            (1.0 - ease_out) * 16.0
        } else {
            0.0
        }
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

    pub(super) fn popover_slide_offset(&self) -> f32 {
        match self.popover_anim {
            Some(at) => {
                let t = (at.elapsed().as_secs_f32() / 0.14).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t).powi(3);
                (1.0 - ease) * 8.0
            }
            None => 0.0,
        }
    }

    pub(super) fn vertical_tab_metrics(&self) -> (f32, f32, f32, f32) {
        let mut top_chrome = 40.0;
        if self.view_bookmarks_toolbar().is_some() {
            top_chrome += 30.0;
        }
        top_chrome += 8.0; // sidebar top padding

        let is_compact = self.sidebar_width < 110.0;
        let row_h = if is_compact { 40.0 } else { 34.0 };
        let row_stride = row_h + 4.0;
        let ws = &self.tabs.active_workspace_id;
        let pinned_cnt = self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == *ws && t.is_pinned)
            .count();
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

    pub(super) fn horiz_regular_tab_width(&self) -> f32 {
        let ws = &self.tabs.active_workspace_id;
        let pinned_cnt = self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == *ws && t.is_pinned)
            .count();
        let total_ws = self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == *ws)
            .count();
        let reg_cnt = total_ws.saturating_sub(pinned_cnt).max(1);
        let ws_pill_w = if self.tabs.workspaces.len() > 1 { 104.0 } else { 0.0 };
        let pin_div_w = if pinned_cnt > 0 { 12.0 } else { 0.0 };
        let avail = (self.window_width - 176.0 - ws_pill_w - pin_div_w - (pinned_cnt as f32) * 38.0).max(120.0);
        let per = (avail - (reg_cnt as f32) * 4.0) / (reg_cnt as f32);
        per.clamp(36.0, 200.0)
    }

    pub(super) fn horiz_tab_metrics(&self) -> (f32, f32, f32, f32) {
        let ws = &self.tabs.active_workspace_id;
        let pinned_cnt = self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == *ws && t.is_pinned)
            .count();
        let pin_start_x = if self.tabs.workspaces.len() > 1 { 114.0 } else { 10.0 };
        let pin_stride = 38.0;
        let pin_div_w = if pinned_cnt > 0 { 12.0 } else { 0.0 };
        let reg_start_x = pin_start_x + (pinned_cnt as f32) * pin_stride + pin_div_w;
        let reg_stride = self.horiz_regular_tab_width() + 4.0;
        (pin_start_x, pin_stride, reg_start_x, reg_stride)
    }

    pub(super) fn horiz_tab_center_x(&self, tid: u64) -> f32 {
        let ws = &self.tabs.active_workspace_id;
        let (pin_x, pin_stride, reg_x, reg_stride) = self.horiz_tab_metrics();
        let reg_w = self.horiz_regular_tab_width();
        for (i, t) in self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == *ws && t.is_pinned)
            .enumerate()
        {
            if t.id == tid {
                return pin_x + (i as f32) * pin_stride + 17.0;
            }
        }
        for (i, t) in self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == *ws && !t.is_pinned)
            .enumerate()
        {
            if t.id == tid {
                return reg_x + (i as f32) * reg_stride + reg_w * 0.5;
            }
        }
        reg_x + reg_w * 0.5
    }

    pub(super) fn tab_row_top(&self, tid: u64) -> f32 {
        let ws = &self.tabs.active_workspace_id;
        let (reg_start_y, _, row_stride, pin_start_y) = self.vertical_tab_metrics();
        let is_compact = self.sidebar_width < 110.0;
        for (i, t) in self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == *ws && t.is_pinned)
            .enumerate()
        {
            if t.id == tid {
                return if is_compact {
                    pin_start_y + (i as f32) * 38.0
                } else {
                    pin_start_y
                };
            }
        }
        for (i, t) in self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == *ws && !t.is_pinned)
            .enumerate()
        {
            if t.id == tid {
                return reg_start_y + (i as f32) * row_stride;
            }
        }
        reg_start_y
    }

    pub(super) fn active_search_engine_name(&self) -> String {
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

    pub(super) fn build_suggestions(&self) -> Vec<SuggestItem> {
        let raw = self.url_input.trim();
        let q = raw.to_lowercase();
        if !self.suggest_open
            || q.is_empty()
            || q.starts_with("http://")
            || q.starts_with("https://")
            || q.starts_with("ixo://")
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

        for (widx, ws) in self.tabs.workspaces.iter().enumerate() {
            if local_count >= 3 {
                break;
            }
            if ws.name.to_lowercase().contains(&q) || "space".contains(&q) || "workspace".contains(&q)
            {
                let cnt = self.tabs.workspace_tab_count(&ws.id);
                out.push(SuggestItem {
                    label: format!("Space: {}", ws.name),
                    sub: format!("{} tabs · Ctrl+{}", cnt, widx + 1),
                    badge: Some(if ws.id == self.tabs.active_workspace_id {
                        "Active Space".to_string()
                    } else {
                        "Switch Space".to_string()
                    }),
                    is_local: true,
                    url_for_icon: None,
                    action: SuggestAction::SwitchWorkspace(ws.id.clone()),
                });
                local_count += 1;
            }
        }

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
                let cdp_host = crate::engine::devtools_host();
                if h.url.contains("chrome-devtools-frontend")
                    || h.url.starts_with("devtools://")
                    || h.url.contains(&cdp_host)
                {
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

    pub(super) fn trigger_web_suggest_fetch(&self, raw_query: &str) {
        let q = raw_query.trim().to_string();
        let low = q.to_lowercase();
        let gen = self.suggest_gen.fetch_add(1, Ordering::SeqCst) + 1;
        if q.is_empty()
            || low.starts_with("http://")
            || low.starts_with("https://")
            || low.starts_with("ixo://")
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

    pub(super) fn cef_modifiers(&self) -> u32 {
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
        m |= self.mouse_buttons_mask;
        m
    }

    pub(super) fn open_glance(&mut self, url: &str) {
        let trimmed = url.trim();
        if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
            return;
        }
        // Destroy any existing Glance preview first so 0 MB lingers.
        self.finalize_close_glance();
        self.web_ctx_menu = None;
        self.chrome_ctx_menu = None;
        self.tab_menu_id = None;
        self.app_menu_open = false;

        let tab_id = self.tabs.reserve_tab_id();
        let gw = ((self.window_width * 0.80).clamp(500.0, 1360.0).round()) as i32;
        let gh = ((self.window_height * 0.85).clamp(360.0, 980.0).round()) as i32;
        let webview = CefTabHandle::create(tab_id, trimmed, gw, gh, self.engine_tx.clone()).ok();
        self.favicons.get_or_fetch(trimmed);
        let initial_title = trimmed
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or(trimmed)
            .to_string();
        self.viewport_focused = false;
        self.split_focused = false;
        self.url_focused = false;
        self.glance = Some(GlanceState {
            tab_id,
            url: trimmed.to_string(),
            title: initial_title,
            can_go_back: false,
            can_go_forward: false,
            is_loading: true,
            webview,
            size: (gw, gh),
            copied_feedback_at: None,
            opened_at: Instant::now(),
            closing_at: None,
            is_popup: false,
        });
    }

    pub(super) fn open_popup_modal(
        &mut self,
        tab_id: u64,
        opener_tab_id: u64,
        url: &str,
        handle: CefTabHandle,
    ) {
        self.finalize_close_glance();
        self.web_ctx_menu = None;
        self.chrome_ctx_menu = None;
        self.tab_menu_id = None;
        self.app_menu_open = false;

        if self.tabs.active_tab_id != Some(opener_tab_id)
            && self.tabs.get_tab(opener_tab_id).is_some()
        {
            self.tabs.active_tab_id = Some(opener_tab_id);
        }
        // Keep the opener tab visible & awake behind the popup so window.opener stays live.
        self.sync_tab_visibility();

        let pw = ((self.window_width * 0.44).clamp(440.0, 620.0).round()) as i32;
        let ph = ((self.window_height * 0.78).clamp(460.0, 740.0).round()) as i32;
        handle.resize(pw.max(320), ph.max(240));
        handle.set_hidden(false);
        self.favicons.get_or_fetch(url);
        let initial_title = url
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or(url)
            .to_string();
        self.viewport_focused = false;
        self.split_focused = false;
        self.url_focused = false;
        self.glance = Some(GlanceState {
            tab_id,
            url: url.to_string(),
            title: initial_title,
            can_go_back: false,
            can_go_forward: false,
            is_loading: true,
            webview: Some(handle),
            size: (pw, ph),
            copied_feedback_at: None,
            opened_at: Instant::now(),
            closing_at: None,
            is_popup: true,
        });
    }

    pub(super) fn live_cursor_pos(&self) -> (f32, f32) {
        let lx = f32::from_bits(LAST_CURSOR_X.load(Ordering::Relaxed));
        let ly = f32::from_bits(LAST_CURSOR_Y.load(Ordering::Relaxed));
        if lx != 0.0 || ly != 0.0 {
            (lx, ly)
        } else {
            self.cursor_pos
        }
    }

    pub(super) fn clear_tab_hover(&mut self) {
        self.hovered_tab = None;
        self.hovered_tab_since = None;
        self.hovered_tab_anchor = None;
        self.hovered_tab_thumb = None;
    }

    pub(super) fn is_pos_in_tab_strip(&self, x: f32, y: f32) -> bool {
        if self.config.tabs.tab_layout == TabLayout::Horizontal {
            return y >= 0.0 && y <= 40.0;
        }
        if self.sidebar_width < 1.0 {
            return false;
        }
        let in_x = if self.config.sidebar.position_right {
            x >= (self.window_width - self.sidebar_width - 4.0) && x <= self.window_width
        } else {
            x >= 0.0 && x <= (self.sidebar_width + 4.0)
        };
        let top_y = 36.0;
        let bottom_y = (self.window_height - 150.0).max(top_y + 44.0);
        in_x && y >= top_y && y <= bottom_y
    }

    pub(super) fn start_ai_request(&mut self, raw_prompt: String) {
        if self.ai_loading {
            return;
        }
        let expanded = crate::browser::ai::expand_skill_prompt(&raw_prompt, &self.config.ai.custom_skills);
        if expanded.is_empty() {
            return;
        }
        self.ai_error = None;
        self.ai_messages.push(crate::browser::ai::ChatMessage {
            role: "user".to_string(),
            content: expanded,
        });
        if self.ai_messages.len() > 32 {
            let drain = self.ai_messages.len() - 32;
            self.ai_messages.drain(0..drain);
        }
        self.ai_loading = true;
        self.ai_collected_contexts.clear();
        self.ai_expected_contexts = 0;
        self.ai_context_deadline = None;

        if self.config.ai.include_page_context {
            let mut target_ids: Vec<u64> = Vec::new();
            if let Some(active) = self.tabs.active_tab() {
                if active.webview.is_some() && !is_internal_page(&active.url) {
                    target_ids.push(active.id);
                }
            }
            for &extra_id in &self.ai_extra_tab_ids {
                if !target_ids.contains(&extra_id) && target_ids.len() < 3 {
                    if let Some(t) = self.tabs.get_tab(extra_id) {
                        if t.webview.is_some() && !is_internal_page(&t.url) {
                            target_ids.push(extra_id);
                        }
                    }
                }
            }
            for tid in &target_ids {
                if let Some(wv) = self.tabs.get_tab(*tid).and_then(|t| t.webview.as_ref()) {
                    wv.extract_ai_page_context();
                    self.ai_expected_contexts += 1;
                }
            }
            if self.ai_expected_contexts > 0 {
                self.ai_context_deadline = Some(Instant::now() + std::time::Duration::from_millis(650));
                return;
            }
        }
        self.dispatch_ai_completion();
    }

    pub(super) fn dispatch_ai_completion(&mut self) {
        self.ai_expected_contexts = 0;
        self.ai_context_deadline = None;
        let cfg = self.config.ai.clone();
        let history = self.ai_messages.clone();
        let contexts = std::mem::take(&mut self.ai_collected_contexts);
        let tx = self.ai_tx.clone();
        std::thread::Builder::new()
            .name("ixo-ai-req".into())
            .spawn(move || {
                let key = crate::storage::vault::load_ai_api_key();
                let res = crate::browser::ai::send_chat_completion(
                    &cfg,
                    key.as_deref().map(|s| s.as_str()),
                    &history,
                    &contexts,
                );
                let _ = tx.send(res);
            })
            .ok();
    }

    pub(super) fn close_glance(&mut self) {
        if let Some(ref mut g) = self.glance {
            if g.closing_at.is_none() {
                g.closing_at = Some(Instant::now());
            }
        }
    }

    pub(super) fn finalize_close_glance(&mut self) {
        if let Some(mut g) = self.glance.take() {
            if let Some(wv) = g.webview.take() {
                wv.close_now();
            }
            crate::ui::viewport::evict_gpu_tab(g.tab_id);
            crate::filter::clear_tab_blocked_count(g.tab_id);
            trim_process_heap();
            self.viewport_focused = true;
        }
    }

    pub(super) fn expand_glance_to_tab(&mut self) {
        let Some(mut g) = self.glance.take() else {
            return;
        };
        let wv = g.webview.take();
        if let Some(ref handle) = wv {
            let (vw, vh) = self.viewport_size;
            handle.resize(vw.max(320), vh.max(240));
            handle.set_hidden(false);
        }
        let (new_id, _) = self.tabs.promote_live_tab(
            g.tab_id,
            g.url.clone(),
            g.title,
            wv,
            g.can_go_back,
            g.can_go_forward,
            g.is_loading,
        );
        self.url_input = format_display_url(&g.url);
        self.viewport_focused = true;
        self.split_focused = false;
        self.url_focused = false;
        let _ = new_id;
        self.sync_tab_visibility();
        self.save_session();
    }

    fn build_session_state(&self) -> SessionState {
        let active_idx = self
            .tabs
            .active_tab_id
            .and_then(|aid| self.tabs.tabs.iter().position(|t| t.id == aid))
            .unwrap_or(0);
        let (window_width, window_height) = if self.window_maximized {
            let prev = SessionState::load_raw();
            (
                prev.as_ref().and_then(|s| s.window_width),
                prev.as_ref().and_then(|s| s.window_height),
            )
        } else {
            (Some(self.window_width), Some(self.window_height))
        };
        SessionState {
            tabs: self
                .tabs
                .tabs
                .iter()
                .map(|t| SessionTab {
                    url: t.url.clone(),
                    title: t.title.clone(),
                    is_pinned: t.is_pinned,
                    workspace_id: t.workspace_id.clone(),
                })
                .collect(),
            active_index: active_idx,
            closed_tabs: self.closed_tabs.clone(),
            workspaces: self.tabs.workspaces.clone(),
            active_workspace_id: self.tabs.active_workspace_id.clone(),
            window_width,
            window_height,
            window_maximized: self.window_maximized,
        }
    }

    /// Marks the session dirty for a debounced off-thread disk write (coalesced briefly on the
    /// UI thread before being scheduled on `storage::session::schedule_debounced_save`, or
    /// flushed immediately on quit via `flush_session_save()`).
    ///
    /// Secondary windows (`!self.is_session_owner`) never overwrite the main saved `SessionState`.
    pub(super) fn save_session(&mut self) {
        if !self.is_session_owner || self.pwa_app.is_some() {
            return;
        }
        if !crate::storage::should_persist_session(
            crate::storage::is_private_mode(),
            &self.config.privacy.history_mode,
        ) {
            return;
        }
        self.session_dirty_since = Some(Instant::now());
    }

    pub(super) fn maybe_schedule_debounced_session_save(&mut self) {
        if !self.is_session_owner {
            self.session_dirty_since = None;
            return;
        }
        let ready = self
            .session_dirty_since
            .is_some_and(|t| t.elapsed().as_millis() >= SESSION_SAVE_COALESCE_MS as u128);
        if !ready {
            return;
        }
        self.session_dirty_since = None;
        if !crate::storage::should_persist_session(
            crate::storage::is_private_mode(),
            &self.config.privacy.history_mode,
        ) {
            return;
        }
        let state = self.build_session_state();
        crate::storage::session::schedule_debounced_save(state);
    }

    pub(super) fn flush_session_save(&mut self) {
        self.session_dirty_since = None;
        if !self.is_session_owner || self.pwa_app.is_some() {
            return;
        }
        if !crate::storage::should_persist_session(
            crate::storage::is_private_mode(),
            &self.config.privacy.history_mode,
        ) {
            crate::storage::session::flush_debounced_save();
            return;
        }
        let state = self.build_session_state();
        crate::storage::session::schedule_debounced_save(state);
        crate::storage::session::flush_debounced_save();
    }

    #[cfg(test)]
    pub(super) fn session_state_if_owner(&self) -> Option<SessionState> {
        self.is_session_owner.then(|| self.build_session_state())
    }

    pub(super) fn zoom_for_url(&self, url: &str) -> f64 {
        if let Some(host) = crate::storage::site_prefs::host_from_url(url) {
            self.site_prefs
                .zoom_level_override(&host)
                .unwrap_or(self.config.appearance.default_zoom)
        } else {
            self.config.appearance.default_zoom
        }
    }

    pub(super) fn apply_tab_zoom(&mut self, tab_id: u64) {
        let Some(url) = self.tabs.get_tab(tab_id).map(|t| t.url.clone()) else {
            return;
        };
        let zoom = self.zoom_for_url(&url);
        if let Some(wv) = self.tabs.get_tab(tab_id).and_then(|t| t.webview.as_ref()) {
            wv.set_zoom_level(zoom);
        }
        if self.tabs.active_tab_id == Some(tab_id) {
            self.zoom_level = zoom;
        }
    }

    pub(super) fn sync_active_tab_zoom(&mut self) {
        if let Some(id) = self.tabs.active_tab_id {
            self.apply_tab_zoom(id);
        } else {
            self.zoom_level = self.config.appearance.default_zoom;
        }
    }

    pub(super) fn set_active_tab_zoom(&mut self, zoom: f64) {
        let zoom = if zoom.abs() < 1e-6 { 0.0 } else { zoom };
        self.zoom_level = zoom;
        if let Some(tab) = self.tabs.active_tab() {
            let url = tab.url.clone();
            if let Some(ref wv) = tab.webview {
                wv.set_zoom_level(zoom);
            }
            if let Some(host) = crate::storage::site_prefs::host_from_url(&url) {
                self.site_prefs.set_zoom_level(&host, zoom);
            }
        }
    }

    pub(super) fn ensure_tab_webview(&mut self, tab_id: u64, size: (i32, i32)) {
        let (url, needs_create) = match self.tabs.get_tab(tab_id) {
            Some(t) => (t.url.clone(), t.webview.is_none() && !is_internal_page(&t.url)),
            None => return,
        };
        if needs_create {
            if let Ok(wv) =
                CefTabHandle::create(tab_id, &url, size.0, size.1, self.engine_tx.clone())
            {
                let is_active_tab = self.tabs.active_tab_id == Some(tab_id);
                if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                    tab.attach_webview(wv);
                    if !is_active_tab {
                        tab.mark_idle();
                    }
                }
                self.apply_tab_zoom(tab_id);
                self.enforce_tab_hibernation_limit();
            }
        }
    }

    pub(super) fn next_click_count(&mut self, x: i32, y: i32, button: u8, pressed: bool) -> i32 {
        if !pressed {
            return self
                .last_mouse_click
                .map(|(_, _, _, b, cnt)| if b == button { cnt } else { 1 })
                .unwrap_or(1);
        }
        let now = Instant::now();
        let count = match self.last_mouse_click {
            Some((t, lx, ly, lb, prev))
                if lb == button
                    && now.duration_since(t).as_millis() <= 450
                    && (x - lx).abs() <= 6
                    && (y - ly).abs() <= 6 =>
            {
                (prev % 3) + 1
            }
            _ => 1,
        };
        self.last_mouse_click = Some((now, x, y, button, count));
        count
    }

    pub(super) fn effective_eco_mode(&self) -> bool {
        self.config.performance.eco_mode
            || (self.config.performance.auto_eco_on_battery && self.on_battery)
    }

    pub(super) fn effective_hibernate_after_minutes(&self) -> u64 {
        if self.config.performance.freeze_only_mode {
            60
        } else if self.effective_eco_mode() {
            if self.config.performance.hibernate_after_minutes == 0 {
                2
            } else {
                self.config.performance.hibernate_after_minutes.min(2)
            }
        } else {
            self.config.performance.hibernate_after_minutes
        }
    }

    pub(super) fn apply_performance_mode(&mut self) {
        let eco = self.effective_eco_mode();
        let base_fps = if eco {
            60
        } else {
            crate::engine::detect_display_refresh_rate()
        };
        let unfocused = self.unfocused_since.is_some();
        crate::engine::set_target_frame_rate(base_fps);
        let active_id = self.tabs.active_tab_id;
        let split_id = self.split_tab_id;
        let active_wp = match self.active_drawer {
            ActiveDrawer::WebPanel(i) => Some(i),
            _ => None,
        };
        for t in &self.tabs.tabs {
            if let Some(ref wv) = t.webview {
                let is_visible =
                    !self.window_minimized && (Some(t.id) == active_id || Some(t.id) == split_id);
                let tab_fps = if !is_visible {
                    HIDDEN_TAB_FPS
                } else if unfocused && !t.is_audio_playing {
                    20
                } else {
                    base_fps
                };
                wv.set_windowless_frame_rate(tab_fps);
            }
        }
        if let Some(ref g) = self.glance {
            if let Some(ref wv) = g.webview {
                wv.set_windowless_frame_rate(if self.window_minimized {
                    HIDDEN_TAB_FPS
                } else if unfocused {
                    20
                } else {
                    base_fps
                });
            }
        }
        if let Some(ref dt) = self.devtools_webview {
            dt.set_windowless_frame_rate(if !self.devtools_open || self.window_minimized {
                HIDDEN_TAB_FPS
            } else if unfocused {
                20
            } else {
                base_fps
            });
        }
        for (&idx, live) in &self.web_panel_views {
            let wp_visible = Some(idx) == active_wp && !self.window_minimized;
            live.webview.set_windowless_frame_rate(if !wp_visible {
                HIDDEN_TAB_FPS
            } else if unfocused {
                20
            } else {
                base_fps
            });
        }
        self.tabs.max_active_tabs = if eco {
            self.config.performance.max_active_tabs.min(2).max(1)
        } else {
            self.config.performance.max_active_tabs.max(1)
        };
        self.tabs.never_hibernate_hosts = self.config.performance.never_hibernate_hosts.clone();
        self.tabs.keep_audio_awake = self.config.performance.keep_audio_awake;
        self.tabs.keep_pinned_awake = self.config.performance.keep_pinned_awake;
        self.tabs.freeze_only_mode = self.config.performance.freeze_only_mode;
        self.tabs.split_tab_id = self.split_tab_id;
        // Apply a lower limit right away instead of at the next tab switch.
        self.enforce_tab_hibernation_limit();
        if eco {
            self.hover_thumbs.clear();
        }
    }

    pub(super) fn is_high_rate_needed(&self) -> bool {
        !self.config.general.onboarding_completed
            || self.onboarding_launch_anim.is_some()
            || self.sidebar_anim.is_some()
            || self.drawer_anim.is_some()
            || self
                .popover_anim
                .is_some_and(|t| t.elapsed().as_millis() < 160)
            || self.dl_pop_anim.is_some()
            || self.dl_flight.is_some()
            || self
                .dl_anim_started_at
                .is_some_and(|t| t.elapsed().as_secs_f32() < 0.5)
            || self.workspace_slide_anim.is_some()
            || self.whats_new_anim.is_some()
            || self.dragging_tab.is_some()
            || self.web_drag_preview.is_some()
            || self.resizing_sidebar
            || self.resizing_devtools
            || self.resizing_web_panel
            || self.pending_resize.is_some()
            || self.pending_split_resize.is_some()
            || self
                .tabs
                .tabs
                .iter()
                .any(|t| t.is_loading && t.workspace_id == self.tabs.active_workspace_id)
            || self
                .split_tab_id
                .and_then(|id| self.tabs.get_tab(id))
                .map(|t| t.is_loading)
                .unwrap_or(false)
            || self
                .glance
                .as_ref()
                .map(|g| {
                    g.is_loading
                        || g.opened_at.elapsed().as_millis() < 260
                        || g.closing_at.is_some()
                })
                .unwrap_or(false)
            || (cfg!(target_os = "macos") && self.last_activity_at.elapsed().as_millis() < 1200)
    }

    /// Short non-60fps UI countdowns (hover preview delay, download progress ring, shield pulse,
    /// initial Task Manager sample, pending focus/fullscreen) keep a 100ms tick while active and
    /// drop straight back to the 1000ms idle timer once finished.
    pub(super) fn is_medium_rate_needed(&self) -> bool {
        (self.config.tabs.show_tab_hover_preview
            && self
                .hovered_tab_since
                .is_some_and(|t| t.elapsed().as_millis() < 450))
            || self.ai_context_deadline.is_some()
            || self
                .shield_pulse_at
                .is_some_and(|t| t.elapsed().as_millis() < 700)
            || self
                .dl_completed_at
                .is_some_and(|t| t.elapsed().as_secs_f32() < 3.4)
            || self
                .downloads
                .entries
                .iter()
                .any(|d| d.status == crate::storage::DownloadStatus::InProgress)
            || (self.task_mgr_open && self.task_mgr_poll_count <= 1)
            || self.pending_focus_window
            || self.pending_fullscreen_mode.is_some()
    }

    pub(super) fn query_window_minimized(&self) -> Task<Message> {
        match self.window_id {
            Some(wid) => window::is_minimized(wid).map(Message::WindowMinimized),
            None => Task::none(),
        }
    }

    pub(super) fn set_window_minimized(&mut self, minimized: bool) {
        if minimized == self.window_minimized {
            return;
        }
        self.window_minimized = minimized;
        self.minimized_reclaim_triggered = false;
        self.minimized_since = if minimized {
            Some(Instant::now())
        } else {
            None
        };

        let visible_ids: [Option<u64>; 2] = [self.tabs.active_tab_id, self.split_tab_id];
        if minimized {
            for tid in visible_ids.into_iter().flatten() {
                if let Some(wv) = self.tabs.get_tab(tid).and_then(|t| t.webview.as_ref()) {
                    wv.set_window_focus(false);
                    wv.set_hidden(true);
                    wv.release_frame_buffer();
                }
                crate::ui::viewport::evict_gpu_tab(tid);
            }
            if let Some(ref g) = self.glance {
                if let Some(ref wv) = g.webview {
                    wv.set_window_focus(false);
                    wv.set_hidden(true);
                    wv.release_frame_buffer();
                }
                crate::ui::viewport::evict_gpu_tab(g.tab_id);
            }
            if self.devtools_open {
                if let Some(ref wv) = self.devtools_webview {
                    wv.set_window_focus(false);
                    wv.set_hidden(true);
                    wv.release_frame_buffer();
                }
                crate::ui::viewport::evict_gpu_tab(self.devtools_tab_id);
            }
            self.sync_web_panel_visibility();
            self.trim_all_renderer_heaps(true);
            trim_process_heap();
        } else {
            let mut urls_to_unfreeze = Vec::new();
            for tid in visible_ids.into_iter().flatten() {
                let was_tracked = self.frozen_tabs.remove(&tid).is_some();
                if let Some(tab) = self.tabs.get_tab_mut(tid) {
                    tab.hidden_since = None;
                    if tab.is_frozen || was_tracked {
                        tab.is_frozen = false;
                        urls_to_unfreeze.push(tab.url.clone());
                    }
                    if let Some(ref wv) = tab.webview {
                        wv.set_hidden(false);
                        wv.invalidate_view();
                    }
                }
            }
            for url in urls_to_unfreeze {
                spawn_cdp_set_tab_frozen(url, false);
            }
            if let Some(ref g) = self.glance {
                if let Some(ref wv) = g.webview {
                    wv.set_hidden(false);
                    wv.invalidate_view();
                }
            }
            if self.devtools_open {
                if let Some(ref wv) = self.devtools_webview {
                    wv.set_hidden(false);
                    wv.invalidate_view();
                }
            }
            self.sync_web_panel_visibility();
            if let ActiveDrawer::WebPanel(idx) = self.active_drawer {
                if let Some(live) = self.web_panel_views.get(&idx) {
                    live.webview.invalidate_view();
                }
            }
        }
    }

    /// Downloads and installs a Chrome Web Store extension off the UI thread. `pick` limits it
    /// to the built-in list, whose names are checked against the package.
    pub(super) fn start_store_install(&mut self, store_id: String, pick: bool) {
        if self.extensions_installing.is_some() {
            return;
        }
        self.extensions_installing = Some(store_id.clone());
        self.extensions_status_msg =
            Some("Downloading Chrome extension from the Web Store…".to_string());
        let tx_c = self.engine_tx.clone();
        let spawned = std::thread::Builder::new()
            .name("ixo-ext-store-install".to_string())
            .spawn(move || {
                let res = if pick {
                    crate::browser::extensions::ExtensionStore::install_store_pick(&store_id)
                } else {
                    crate::browser::extensions::ExtensionStore::install_chrome_store(&store_id)
                }
                .map(|r| r.name);
                let _ = tx_c.send(EngineEvent::ChromeExtensionInstalled(res));
            });
        if spawned.is_err() {
            self.extensions_installing = None;
        }
    }

    pub(super) fn is_chrome_extension(&self, id: &str) -> bool {
        self.extensions_list
            .iter()
            .any(|e| e.id == id && e.kind == crate::browser::extensions::ExtensionKind::Chrome)
    }

    /// Drops HTML5 fullscreen: asks the page that owns it to exit (so the video player does
    /// not stay in its fullscreen layout), restores the window mode and the browser chrome.
    pub(super) fn leave_web_fullscreen(&mut self) {
        if let Some(fs_id) = self.web_fullscreen_tab.take() {
            if let Some(wv) = self.tabs.get_tab(fs_id).and_then(|t| t.webview.as_ref()) {
                wv.send_mouse_move(0, 0, 0, true);
                wv.exit_fullscreen();
            }
        }
        if self.web_fullscreen {
            self.web_fullscreen = false;
            self.pending_fullscreen_mode = Some(false);
            crate::ui::viewport::suppress_hover_briefly(200);
            self.sync_viewport_after_layout_change();
        }
    }

    pub(super) fn sync_tab_visibility(&mut self) {
        // Leaving the fullscreen tab (Alt+1..9, Ctrl+Tab, closing it, switching Space…) must
        // restore the topbar/sidebar. Previously only internal pages reset the flag, so
        // switching to another web tab kept the chrome hidden while the old tab stayed
        // fullscreen in Chromium and its later "exit" event was ignored as non-active.
        if self.web_fullscreen {
            let active_id = self.tabs.active_tab_id;
            let left_fullscreen_tab = match self.web_fullscreen_tab {
                Some(fs_id) => active_id != Some(fs_id),
                None => false,
            };
            let active_is_internal = self
                .tabs
                .active_tab()
                .map(|t| is_internal_page(&t.url))
                .unwrap_or(true);
            if left_fullscreen_tab || active_is_internal {
                self.leave_web_fullscreen();
            }
        }
        let active_id = self.tabs.active_tab_id;
        let split_id = self.split_tab_id;
        let eco = self.effective_eco_mode();
        let want_thumbs = self.config.tabs.show_tab_hover_preview && !eco;
        let live_ids: HashSet<u64> = self.tabs.tabs.iter().map(|t| t.id).collect();
        self.hover_thumbs.retain(|id, _| live_ids.contains(id));

        let base_fps = if eco {
            60
        } else {
            crate::engine::detect_display_refresh_rate()
        };
        let unfocused = self.unfocused_since.is_some();
        let mut released_any = false;
        let mut urls_to_unfreeze: Vec<String> = Vec::new();
        for tab in &mut self.tabs.tabs {
            let is_visible = Some(tab.id) == active_id || Some(tab.id) == split_id;
            if !is_visible && is_internal_page(&tab.url) {
                if tab.webview.is_some() {
                    tab.mark_sleeping();
                    self.frozen_tabs.remove(&tab.id);
                    released_any = true;
                }
                continue;
            }
            if let Some(ref wv) = tab.webview {
                if is_visible {
                    let (vw, vh) = if Some(tab.id) == split_id {
                        self.split_viewport_size
                    } else {
                        self.viewport_size
                    };
                    wv.resize(vw, vh);
                    wv.set_hidden(self.window_minimized);
                    let tab_fps = if self.window_minimized {
                        HIDDEN_TAB_FPS
                    } else if unfocused && !tab.is_audio_playing {
                        20
                    } else {
                        base_fps
                    };
                    wv.set_windowless_frame_rate(tab_fps);
                    tab.hidden_since = None;
                    if !self.window_minimized {
                        let was_frozen = tab.is_frozen || self.frozen_tabs.remove(&tab.id).is_some();
                        tab.is_frozen = false;
                        if was_frozen {
                            urls_to_unfreeze.push(tab.url.clone());
                        }
                    }
                } else {
                    if want_thumbs && !self.hover_thumbs.contains_key(&tab.id) {
                        if let Some(thumb) = make_tab_thumbnail(&wv.frame_buffer()) {
                            self.hover_thumbs.insert(tab.id, thumb);
                        }
                    }
                    wv.set_window_focus(false);
                    wv.set_hidden(true);
                    wv.set_windowless_frame_rate(HIDDEN_TAB_FPS);
                    wv.release_frame_buffer();
                    wv.trim_renderer_heap(false);
                    crate::ui::viewport::evict_gpu_tab(tab.id);
                    if tab.hidden_since.is_none() {
                        tab.hidden_since = Some(Instant::now());
                    }
                    released_any = true;
                }
            }
        }
        self.frozen_tabs.retain(|id, _| {
            self.tabs
                .tabs
                .iter()
                .any(|t| t.id == *id && !t.is_sleeping())
        });
        for url in urls_to_unfreeze {
            spawn_cdp_set_tab_frozen(url, false);
        }
        while self.hover_thumbs.len() > 8 {
            if let Some(&evict_id) = self
                .hover_thumbs
                .keys()
                .find(|&&id| Some(id) != active_id && Some(id) != split_id)
            {
                self.hover_thumbs.remove(&evict_id);
            } else {
                break;
            }
        }
        if released_any {
            trim_process_heap();
        }
        self.sync_internal_assets_memory();
    }

    pub(super) fn sync_internal_assets_memory(&mut self) {
        let active_url = self
            .tabs
            .active_tab()
            .map(|t| t.url.as_str())
            .unwrap_or("");
        let split_url = self
            .split_tab_id
            .and_then(|id| self.tabs.get_tab(id))
            .map(|t| t.url.as_str())
            .unwrap_or("");
        let on_start = active_url == "ixo://start" || split_url == "ixo://start";
        let on_settings = active_url == "ixo://settings" || split_url == "ixo://settings";

        let mut freed = false;
        if on_start {
            if self.wallpaper_handle.is_none() {
                let key = self.effective_wallpaper_key().to_string();
                self.wallpaper_handle = load_wallpaper_handle_for(&key);
            }
        } else if self.wallpaper_handle.is_some() {
            self.wallpaper_handle = None;
            freed = true;
        }

        if on_settings {
            if self.wp_preview_bg1.is_none() {
                self.wp_preview_bg1 = Some(make_wallpaper_preview(WALLPAPER_1_BYTES));
            }
            if self.wp_preview_bg2.is_none() {
                self.wp_preview_bg2 = Some(make_wallpaper_preview(WALLPAPER_2_BYTES));
            }
            if self.wp_custom_previews.is_empty()
                && !self.config.startpage.custom_wallpapers.is_empty()
            {
                self.wp_custom_previews = load_custom_wallpaper_previews(&mut self.config);
            }
        } else if self.wp_preview_bg1.is_some()
            || self.wp_preview_bg2.is_some()
            || !self.wp_custom_previews.is_empty()
        {
            self.wp_preview_bg1 = None;
            self.wp_preview_bg2 = None;
            self.wp_custom_previews.clear();
            self.wp_custom_previews.shrink_to_fit();
            freed = true;
        }

        if freed {
            trim_process_heap();
        }
    }

    pub(super) fn is_pwa_prompt_dismissed(&self, host: &str) -> bool {
        let key = host.trim().to_ascii_lowercase();
        if key.is_empty() {
            return true;
        }
        if crate::storage::is_private_mode() && self.private_pwa_dismissed_hosts.contains(&key) {
            return true;
        }
        self.site_prefs.is_pwa_prompt_dismissed(&key)
    }

    pub(super) fn should_auto_prompt_pwa(
        &self,
        tab_id: u64,
        candidate: &crate::browser::pwa::PwaCandidate,
    ) -> bool {
        if !candidate.auto_prompt_eligible || self.pwa_app.is_some() {
            return false;
        }
        if self.tabs.active_tab_id != Some(tab_id) {
            return false;
        }
        if self.pwa_store.find_for_url(&candidate.start_url).is_some() {
            return false;
        }
        let host = candidate.host.trim().to_ascii_lowercase();
        if host.is_empty()
            || self.is_pwa_prompt_dismissed(&host)
            || self.pwa_auto_prompted_hosts.contains(&host)
        {
            return false;
        }
        // Never interrupt when another popover, menu, or modal is already open.
        if self.pwa_popover_open
            || self.pwa_auto_prompt.is_some()
            || self.app_menu_open
            || self.bookmark_popover_open
            || self.cmd_palette_open
            || self.pending_password_offer.is_some()
            || self.pending_site_permission.is_some()
        {
            return false;
        }
        true
    }

    pub(super) fn dismiss_pwa_prompt_for_host(&mut self, host: &str) {
        let key = host.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        self.pwa_auto_prompted_hosts.insert(key.clone());
        if crate::storage::is_private_mode() {
            self.private_pwa_dismissed_hosts.insert(key);
        } else {
            self.site_prefs.dismiss_pwa_prompt(&key);
            self.pending_window_requests.push(WindowRequest::SyncSitePrefs {
                reset_pwa_session: false,
            });
        }
    }

    pub(super) fn clear_pwa_prompt_dismissal_for_host(&mut self, host: &str) {
        let key = host.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        self.pwa_auto_prompted_hosts.remove(&key);
        self.private_pwa_dismissed_hosts.remove(&key);
        if !crate::storage::is_private_mode() {
            self.site_prefs.clear_pwa_prompt_dismissal(&key);
            self.pending_window_requests.push(WindowRequest::SyncSitePrefs {
                reset_pwa_session: true,
            });
        }
    }

    pub(super) fn clear_all_pwa_prompt_dismissals(&mut self) {
        self.pwa_auto_prompted_hosts.clear();
        self.private_pwa_dismissed_hosts.clear();
        if !crate::storage::is_private_mode() {
            self.site_prefs.clear_all_pwa_prompt_dismissals();
            self.pending_window_requests.push(WindowRequest::SyncSitePrefs {
                reset_pwa_session: true,
            });
        }
    }

    pub(super) fn broadcast_shield_state_to_webviews(
        &self,
        global_enabled: Option<bool>,
        host_override: Option<(&str, bool)>,
        reload_tab_id: Option<u64>,
    ) {
        let owned_host = host_override.map(|(h, en)| (h.to_string(), en));
        for tab in &self.tabs.tabs {
            if let Some(ref wv) = tab.webview {
                wv.notify_shield_state(
                    global_enabled,
                    owned_host.clone(),
                    reload_tab_id == Some(tab.id),
                );
            }
        }
        if let Some(ref g) = self.glance {
            if let Some(ref wv) = g.webview {
                wv.notify_shield_state(global_enabled, owned_host.clone(), false);
            }
        }
        for live in self.web_panel_views.values() {
            live.webview
                .notify_shield_state(global_enabled, owned_host.clone(), false);
        }
    }

    pub(super) fn ensure_active_webview(&mut self) {
        if let Some(id) = self.tabs.active_tab_id {
            let sz = self.viewport_size;
            self.ensure_tab_webview(id, sz);
        }
        self.sync_active_tab_zoom();
        self.sync_tab_visibility();
    }

    pub(super) fn navigate_active(&mut self, raw_input: &str) {
        self.suggest_open = false;
        self.suggest_web.clear();
        self.engine_picker_open = false;
        self.bookmark_popover_open = false;
        self.pwa_popover_open = false;
        self.pwa_auto_prompt = None;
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
            let prev_base = tab.url.split('#').next().unwrap_or("");
            let next_base = resolved.split('#').next().unwrap_or("");
            if prev_base != next_base || is_internal_page(&resolved) {
                tab.clear_active_work();
                tab.is_audio_playing = false;
            }
            tab.load_error = None;
            tab.url = resolved.clone();
            if is_internal_page(&resolved) {
                tab.title = match resolved.as_str() {
                    "ixo://whats-new" => format!(
                        "What's New in Ixo v{}",
                        crate::browser::updater::CURRENT_VERSION
                    ),
                    "ixo://settings" => "Settings".to_string(),
                    "ixo://downloads" => "Downloads".to_string(),
                    "ixo://extensions" => "Extensions".to_string(),
                    "ixo://history" => "History".to_string(),
                    _ => "New Tab".to_string(),
                };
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
        if resolved == "ixo://whats-new" {
            self.whats_new_anim = Some(Instant::now());
        }
        self.split_focused = false;
        self.favicons.get_or_fetch(&resolved);
        self.ensure_active_webview();
        self.save_session();
    }

    pub(super) fn open_tab_with_url(&mut self, url: &str) {
        let prev_active = self.tabs.active_tab_id;
        let (id, hibernated) = self.tabs.create_tab(url);
        self.handle_hibernated_tabs(&hibernated);
        if self.config.tabs.open_next_to_active {
            if let Some(prev) = prev_active {
                self.tabs.reorder_tab(id, prev, true);
            }
        }
        if let Some(t) = self.tabs.get_tab_mut(id) {
            t.title = match url {
                "ixo://start" => "New Tab".to_string(),
                "ixo://whats-new" => format!(
                    "What's New in Ixo v{}",
                    crate::browser::updater::CURRENT_VERSION
                ),
                "ixo://settings" => "Settings".to_string(),
                "ixo://downloads" => "Downloads".to_string(),
                "ixo://extensions" => "Extensions".to_string(),
                "ixo://history" => "History".to_string(),
                _ => url.to_string(),
            };
        }
        let _ = self.tabs.switch_to_tab(id);
        self.url_input = format_display_url(url);
        self.suggest_open = false;
        self.viewport_focused = !is_internal_page(url);
        if url == "ixo://whats-new" {
            self.whats_new_anim = Some(Instant::now());
        }
        self.split_focused = false;
        self.favicons.get_or_fetch(url);
        self.ensure_active_webview();
        self.save_session();
    }

    pub(super) fn devtools_pane_dims(&self) -> (f32, f32) {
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

    pub(super) fn open_devtools_for_active_tab(&mut self, _inspect_at: Option<(i32, i32)>) {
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
            self.devtools_hidden_since = None;
            if let Some(ref wv) = self.devtools_webview {
                wv.set_hidden(false);
                wv.resize(dt_w, dt_h);
            }
            self.devtools_size = (dt_w, dt_h);
            self.sync_viewport_after_layout_change();
            return;
        }

        self.devtools_open = true;
        self.devtools_hidden_since = None;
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

    pub(super) fn start_sidebar_anim(&mut self) {
        let to = if self.config.tabs.tab_layout == TabLayout::Horizontal {
            if self.layout.mode == SidebarMode::Hidden {
                0.0
            } else {
                SIDEBAR_COMPACT_W
            }
        } else {
            target_sidebar_width(self.layout.mode, self.config.sidebar.expanded_width)
        };
        if self.effective_eco_mode() {
            self.sidebar_width = to;
            self.sidebar_anim = None;
            self.sync_viewport_after_layout_change();
        } else {
            self.sidebar_anim = Some((Instant::now(), self.sidebar_width, to));
        }
    }

    pub(super) fn web_panel_dims(&self) -> (i32, i32) {
        let max_w = (self.window_width * 0.75).max(460.0);
        let w = (self.config.web_panel_width.clamp(320.0, max_w) - 2.0).max(280.0) as i32;
        let top_h = if self.config.tabs.tab_layout == TabLayout::Horizontal {
            72.0
        } else {
            40.0
        };
        let h = (self.window_height - top_h - 40.0).max(200.0) as i32;
        (w, h)
    }

    pub(super) fn ensure_web_panel_live(&mut self, idx: usize) {
        if self.web_panel_views.contains_key(&idx) {
            return;
        }
        let Some(cfg) = self.config.web_panels.get(idx).cloned() else {
            return;
        };
        let (pw, ph) = self.web_panel_dims();
        let tab_id = self.tabs.reserve_tab_id();
        if let Ok(wv) = CefTabHandle::create(tab_id, &cfg.url, pw, ph, self.engine_tx.clone()) {
            self.web_panel_views.insert(
                idx,
                LiveWebPanel {
                    tab_id,
                    webview: wv,
                    size: (pw, ph),
                    hidden_since: None,
                    is_frozen: false,
                    is_audio_playing: false,
                },
            );
        }
    }

    pub(super) fn sync_web_panel_visibility(&mut self) {
        let active_wp = match self.active_drawer {
            ActiveDrawer::WebPanel(i) => Some(i),
            _ => None,
        };
        let (pw, ph) = self.web_panel_dims();
        let base_fps = if self.effective_eco_mode() {
            60
        } else {
            crate::engine::detect_display_refresh_rate()
        };
        let unfocused = self.unfocused_since.is_some();
        let mut released_any = false;
        let mut urls_to_unfreeze: Vec<String> = Vec::new();
        for (&idx, live) in &mut self.web_panel_views {
            if Some(idx) == active_wp && !self.window_minimized {
                if live.size != (pw, ph) {
                    live.size = (pw, ph);
                    live.webview.resize(pw, ph);
                }
                live.webview.set_hidden(false);
                live.webview
                    .set_windowless_frame_rate(if unfocused { 20 } else { base_fps });
                live.hidden_since = None;
                if live.is_frozen {
                    live.is_frozen = false;
                    let url = live
                        .webview
                        .current_url()
                        .or_else(|| self.config.web_panels.get(idx).map(|c| c.url.clone()))
                        .unwrap_or_default();
                    if !url.is_empty() {
                        urls_to_unfreeze.push(url);
                    }
                }
            } else {
                live.webview.set_window_focus(false);
                live.webview.set_hidden(true);
                live.webview.set_windowless_frame_rate(HIDDEN_TAB_FPS);
                live.webview.release_frame_buffer();
                crate::ui::viewport::evict_gpu_tab(live.tab_id);
                if live.hidden_since.is_none() {
                    live.hidden_since = Some(Instant::now());
                }
                released_any = true;
            }
        }
        if active_wp.is_none() {
            self.web_panel_focused = false;
        }
        for url in urls_to_unfreeze {
            spawn_cdp_set_tab_frozen(url, false);
        }
        if released_any {
            trim_process_heap();
        }
    }

    pub(super) fn sleep_web_panel(&mut self, idx: usize) {
        if let Some(live) = self.web_panel_views.remove(&idx) {
            crate::ui::viewport::evict_gpu_tab(live.tab_id);
            crate::filter::clear_tab_blocked_count(live.tab_id);
            live.webview.close_now();
        }
        if self.active_drawer == ActiveDrawer::WebPanel(idx) {
            self.set_drawer(ActiveDrawer::None);
        }
        trim_process_heap();
    }

    /// Runs non-destructive Chromium memory pressure (`moderate` or `critical`) + V8 heap
    /// compaction on pages, iframes, DedicatedWorkers, and ServiceWorkers + OS working-set
    /// trimming on a detached one-shot thread. Never freezes tabs, never drops WebSockets,
    /// and never interrupts notifications or active playback.
    pub(super) fn spawn_background_memory_reclaim(
        &mut self,
        include_foreground_gc: bool,
        critical_pressure: bool,
        swap_in_background: bool,
    ) {
        self.spawn_memory_reclaim_inner(
            include_foreground_gc,
            critical_pressure,
            swap_in_background,
            None,
        );
    }

    pub(super) fn spawn_manual_memory_reclaim(&mut self, slept_tabs: usize, before_bytes: u64) {
        self.spawn_memory_reclaim_inner(
            true,
            true,
            true,
            Some((slept_tabs, before_bytes, self.reclaim_done_tx.clone())),
        );
    }

    fn spawn_memory_reclaim_inner(
        &mut self,
        include_foreground_gc: bool,
        critical_pressure: bool,
        swap_in_background: bool,
        manual_report: Option<(usize, u64, mpsc::Sender<(usize, u64, u64)>)>,
    ) {
        if self
            .mem_reclaim_in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            if let Some((slept_tabs, before_bytes, tx)) = manual_report {
                let after = crate::engine::process_tree_memory_bytes();
                let _ = tx.send((slept_tabs, before_bytes, after));
            }
            return;
        }
        self.last_auto_reclaim = Instant::now();
        self.last_renderer_heap_trim = Instant::now();
        self.trim_all_renderer_heaps(true);
        let mut exclude_urls = crate::engine::foreground_urls_snapshot();
        if let Some(tab) = self.tabs.active_tab() {
            if !tab.url.is_empty() {
                exclude_urls.push(tab.url.clone());
            }
        }
        if let Some(sid) = self.split_tab_id {
            if let Some(tab) = self.tabs.get_tab(sid) {
                if !tab.url.is_empty() {
                    exclude_urls.push(tab.url.clone());
                }
            }
        }
        let port = crate::engine::cdp_port();
        let flag = self.mem_reclaim_in_flight.clone();
        let fallback_worker_hosts = self.collect_local_protected_worker_hosts();
        let spawned = std::thread::Builder::new()
            .name("ixo-mem-reclaim".to_string())
            .spawn(move || {
                crate::engine::reclaim_browser_memory(
                    port,
                    &exclude_urls,
                    include_foreground_gc,
                    critical_pressure,
                );
                let keep_hosts = build_effective_protected_worker_hosts(fallback_worker_hosts);
                let _ = crate::engine::stop_sleeping_tab_workers(port, &keep_hosts);
                // Swap pages out only while Ixo is in the background (minimized or unfocused
                // for a while) or when the user explicitly clicks "Free RAM Now".
                if swap_in_background {
                    crate::engine::trim_os_working_sets_in_background();
                } else {
                    crate::engine::trim_os_working_sets();
                }
                if let Some((slept_tabs, before_bytes, tx)) = manual_report {
                    // Brief settle so any sleeping renderer processes finish exiting before measuring.
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    let after = crate::engine::process_tree_memory_bytes();
                    let _ = tx.send((slept_tabs, before_bytes, after));
                    crate::engine::wake_ui_event_loop();
                }
                flag.store(false, Ordering::Release);
            });
        if spawned.is_err() {
            self.mem_reclaim_in_flight.store(false, Ordering::Release);
        }
    }

    pub(super) fn set_drawer(&mut self, next: ActiveDrawer) {
        self.tools_popover_open = false;
        let target_drawer = if self.active_drawer == next {
            ActiveDrawer::None
        } else {
            next
        };
        self.active_drawer = target_drawer;
        if target_drawer != ActiveDrawer::None {
            self.drawer_display = target_drawer;
        }
        if let ActiveDrawer::WebPanel(idx) = target_drawer {
            self.ensure_web_panel_live(idx);
        }
        self.sync_web_panel_visibility();
        let max_wp_w = (self.window_width * 0.75).max(460.0);
        let to = match target_drawer {
            ActiveDrawer::None => 0.0,
            ActiveDrawer::WebPanel(_) => self.config.web_panel_width.clamp(320.0, max_wp_w),
            _ => DRAWER_OPEN_W,
        };
        if self.effective_eco_mode() {
            self.drawer_width = to;
            self.drawer_anim = None;
            self.sync_viewport_after_layout_change();
        } else {
            self.drawer_anim = Some((Instant::now(), self.drawer_width, to));
        }
    }

    pub(super) fn sync_viewport_after_layout_change(&mut self) {
        if self.web_fullscreen {
            let total_w = self.window_width.round().max(200.0) as i32;
            let total_h = self.window_height.round().max(160.0) as i32;
            self.viewport_size = (total_w, total_h);
            self.pending_resize = None;
            if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                wv.resize(total_w, total_h);
            }
            return;
        }
        let is_pwa = self.pwa_app.is_some();
        let is_vert = self.config.tabs.tab_layout == TabLayout::Vertical;
        let sb_w = if is_pwa {
            0.0
        } else if self.layout.mode != SidebarMode::Hidden {
            self.sidebar_width
                + if is_vert && self.sidebar_width >= 1.0 {
                    4.0
                } else {
                    0.0
                }
        } else {
            0.0
        };
        let dr_w = if is_pwa {
            0.0
        } else if self.active_drawer != ActiveDrawer::None || self.drawer_width > 1.0 {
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
        let mut top_h = if is_pwa { 34.0_f32 } else { 40.0_f32 };
        if !is_pwa && !is_vert {
            top_h += 32.0;
        }
        let active_url = self
            .tabs
            .active_tab()
            .map(|t| t.url.as_str())
            .unwrap_or("ixo://start");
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
            self.pending_resize = None;
            if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                wv.resize(total_w, total_h);
            }
        }
        if matches!(self.active_drawer, ActiveDrawer::WebPanel(_)) && self.drawer_anim.is_none() {
            self.sync_web_panel_visibility();
        }
    }

    pub(super) fn tick_sidebar_anim(&mut self) {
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
        if let Some((start, _, _)) = self.dl_flight {
            if start.elapsed().as_secs_f32() >= crate::ui::loading::DL_FLIGHT_TOTAL {
                self.dl_flight = None;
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
        if let Some(start) = self.onboarding_launch_anim {
            if start.elapsed().as_secs_f32() >= 0.48 {
                self.onboarding_launch_anim = None;
            }
        }
        if self
            .popover_anim
            .is_some_and(|t| t.elapsed().as_millis() >= 160)
        {
            self.popover_anim = None;
        }
        if self
            .shield_pulse_at
            .is_some_and(|t| t.elapsed().as_millis() >= 700)
        {
            self.shield_pulse_at = None;
        }
        if let Some(done) = self.dl_completed_at {
            let now = Instant::now();
            let landing = self.dl_anim_started_at.unwrap_or(now);
            if landing <= now && done.max(landing).elapsed().as_secs_f32() >= 3.4 {
                self.dl_completed_at = None;
            }
        }
    }

    pub(super) fn apply_zero_copy_fallback(&mut self, needs_recreate: bool) {
        if std::env::var_os("IXO_ZERO_COPY").is_none() && self.config.performance.zero_copy_gpu {
            self.config.performance.zero_copy_gpu = false;
            let _ = self.config.save();
        }
        self.settings_status_toast = Some(
            "Switched to Compatibility Render Mode (Zero-Copy GPU unsupported by this driver)"
                .to_string(),
        );
        self.zero_copy_watchdog_since = None;
        self.zero_copy_watchdog_loaded_since = None;

        if !needs_recreate {
            return;
        }

        let active_id = self.tabs.active_tab_id;
        let split_id = self.split_tab_id;

        for tab in &mut self.tabs.tabs {
            if let Some(wv) = tab.webview.take() {
                wv.close_now();
                if Some(tab.id) != active_id && Some(tab.id) != split_id {
                    tab.mark_sleeping();
                }
            }
        }

        let vp = self.viewport_size;
        if let Some(aid) = active_id {
            self.ensure_tab_webview(aid, vp);
        }
        if let Some(sid) = split_id {
            if Some(sid) != active_id {
                self.ensure_tab_webview(sid, vp);
            }
        }

        if let Some(ref mut g) = self.glance {
            if let Some(wv) = g.webview.take() {
                wv.close_now();
            }
            let (gw, gh) = g.size;
            g.webview =
                CefTabHandle::create(g.tab_id, &g.url, gw, gh, self.engine_tx.clone()).ok();
        }

        if !self.web_panel_views.is_empty() {
            for (_, live) in self.web_panel_views.drain() {
                crate::ui::viewport::evict_gpu_tab(live.tab_id);
                crate::filter::clear_tab_blocked_count(live.tab_id);
                live.webview.close_now();
            }
            if let ActiveDrawer::WebPanel(idx) = self.active_drawer {
                self.ensure_web_panel_live(idx);
                self.sync_web_panel_visibility();
            }
        }

        if let Some(wv) = self.devtools_webview.take() {
            wv.close_now();
            crate::ui::viewport::evict_gpu_tab(self.devtools_tab_id);
            self.devtools_open = false;
            self.devtools_target_tab = None;
            self.devtools_hidden_since = None;
        }

        self.sync_viewport_after_layout_change();
    }

    pub(super) fn drain_engine_events(&mut self) {
        if crate::engine::is_zero_copy_gpu_enabled()
            && crate::engine::cef_frame_generation() == 0
            && !self.window_minimized
        {
            let active_web_state = self
                .tabs
                .active_tab()
                .filter(|t| t.webview.is_some() && !is_internal_page(&t.url))
                .map(|t| !t.is_loading);
            match active_web_state {
                Some(finished_loading) => {
                    let now = Instant::now();
                    let since = *self.zero_copy_watchdog_since.get_or_insert(now);
                    let loaded_elapsed = if finished_loading {
                        let ls = *self.zero_copy_watchdog_loaded_since.get_or_insert(now);
                        now.duration_since(ls) >= std::time::Duration::from_secs(2)
                    } else {
                        self.zero_copy_watchdog_loaded_since = None;
                        false
                    };
                    if loaded_elapsed
                        || now.duration_since(since) >= std::time::Duration::from_secs(6)
                    {
                        crate::engine::trigger_zero_copy_fallback(
                            "Zero-Copy GPU produced 0 frames after page load",
                            true,
                        );
                        self.zero_copy_watchdog_since = None;
                        self.zero_copy_watchdog_loaded_since = None;
                    }
                }
                None => {
                    self.zero_copy_watchdog_since = None;
                    self.zero_copy_watchdog_loaded_since = None;
                }
            }
        } else {
            self.zero_copy_watchdog_since = None;
            self.zero_copy_watchdog_loaded_since = None;
        }

        if self.hovered_tab.is_some() {
            let (cx, cy) = self.live_cursor_pos();
            let in_strip = self.is_pos_in_tab_strip(cx, cy);
            let moved_off_tab = self.hovered_tab_anchor.is_some_and(|(ax, ay)| {
                if self.config.tabs.tab_layout == TabLayout::Horizontal {
                    (cx - ax).abs() > 260.0
                } else {
                    (cy - ay).abs() > 46.0
                }
            });
            if !in_strip || moved_off_tab {
                self.clear_tab_hover();
            }
        }
        while let Ok(scan) = self.scan_rx.try_recv() {
            if matches!(
                scan.state,
                crate::browser::download_scan::ScanState::Dangerous { .. }
            ) {
                self.pending_dangerous_download = Some(scan.id);
            }
            self.download_scans.insert(scan.id, scan);
            if self.download_scans.len() > 200 {
                self.prune_download_scans();
            }
        }
        while let Ok(maybe_dt) = self.devtools_rx.try_recv() {
            if self.devtools_open {
                if let Some(dt_url) = maybe_dt {
                    if let Some(ref wv) = self.devtools_webview {
                        wv.set_hidden(false);
                        wv.load_url(&dt_url);
                        wv.resize(self.devtools_size.0, self.devtools_size.1);
                    } else if let Ok(wv) = CefTabHandle::create(
                        self.devtools_tab_id,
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
        if self.is_session_owner
            && self.last_reminder_check.elapsed() >= std::time::Duration::from_secs(30)
        {
            self.last_reminder_check = Instant::now();
            let due = self.reminders.take_due_reminders(chrono::Utc::now().timestamp());
            for r in due {
                crate::engine::send_os_notification("Ixo Reminder", &r.title);
            }
        }
        if let Some(deadline) = self.ai_context_deadline {
            if Instant::now() >= deadline {
                self.dispatch_ai_completion();
            }
        }
        while let Ok(ev) = self.gcal_rx.try_recv() {
            match ev {
                crate::browser::gcal::GcalEvent::Connected => {
                    self.gcal_connected = true;
                    self.gcal_status = Some("Connected to Google Calendar.".to_string());
                    self.gcal_client_secret_input.clear();
                }
                crate::browser::gcal::GcalEvent::Synced(title) => {
                    self.reminder_status = Some(format!("Synced \"{title}\" to Google Calendar."));
                }
                crate::browser::gcal::GcalEvent::Error(err) => {
                    self.gcal_status = Some(err.clone());
                    self.reminder_status = Some(err);
                }
            }
        }
        while let Ok(res) = self.ai_rx.try_recv() {
            self.ai_loading = false;
            match res {
                Ok(reply) => {
                    self.ai_error = None;
                    self.ai_messages.push(crate::browser::ai::ChatMessage {
                        role: "assistant".to_string(),
                        content: reply,
                    });
                    if self.ai_messages.len() > 32 {
                        let drain = self.ai_messages.len() - 32;
                        self.ai_messages.drain(0..drain);
                    }
                }
                Err(err) => {
                    self.ai_error = Some(err);
                }
            }
        }
        while let Ok(ev) = self.updater_rx.try_recv() {
            use crate::browser::updater::{UpdateStatus, UpdaterEvent};
            match ev {
                UpdaterEvent::UpToDate { checked_at } => {
                    self.update_check_failures = 0;
                    self.update_status = UpdateStatus::UpToDate { checked_at };
                    self.settings_status_toast = None;
                }
                UpdaterEvent::Available(info) => {
                    self.update_check_failures = 0;
                    self.update_status = UpdateStatus::Available(info);
                    self.settings_status_toast = None;
                }
                UpdaterEvent::Progress {
                    info,
                    downloaded,
                    total,
                } => {
                    self.update_status = UpdateStatus::Downloading {
                        info,
                        downloaded,
                        total,
                    };
                    self.settings_status_toast = None;
                }
                UpdaterEvent::Verifying { version } => {
                    self.update_status = UpdateStatus::Verifying { version };
                    self.settings_status_toast = None;
                }
                UpdaterEvent::Ready(pending) => {
                    let ver = pending.version.clone();
                    self.update_status = UpdateStatus::Ready(pending);
                    self.settings_status_toast = Some(format!(
                        "Ixo v{ver} is ready (SHA-256 verified) — click Restart to Update."
                    ));
                }
                UpdaterEvent::Error(err) => {
                    // Retry soon (30 s, 2 min, 5 min) instead of waiting 15 minutes, e.g. when
                    // the startup check ran before Wi-Fi was connected.
                    self.update_check_failures = self.update_check_failures.saturating_add(1);
                    self.last_update_check = Instant::now();
                    let was_manual_check = matches!(
                        self.update_status,
                        UpdateStatus::Checking
                            | UpdateStatus::Downloading { .. }
                            | UpdateStatus::Verifying { .. }
                    );
                    if was_manual_check {
                        self.settings_status_toast = Some(format!("Update error: {err}"));
                        self.update_status = UpdateStatus::Error(err);
                    } else if !matches!(self.update_status, UpdateStatus::UpToDate { .. }) {
                        // Silent background startup/periodic check failure stays unobtrusive.
                        self.update_status = UpdateStatus::Idle;
                    }
                }
            }
        }
        while let Ok(res) = self.freeze_res_rx.try_recv() {
            match res {
                FreezeResult::Tab { tab_id, ok } if !ok => {
                    self.frozen_tabs.remove(&tab_id);
                    if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                        tab.is_frozen = false;
                    }
                }
                FreezeResult::WebPanel { idx, ok } if !ok => {
                    if let Some(live) = self.web_panel_views.get_mut(&idx) {
                        live.is_frozen = false;
                    }
                }
                _ => {}
            }
        }
        while let Ok((slept_tabs, before, after)) = self.reclaim_done_rx.try_recv() {
            self.cached_process_ram_bytes = after;
            let reclaimed_mb = before.saturating_sub(after) / (1024 * 1024);
            let msg = if slept_tabs > 0 && reclaimed_mb > 0 {
                format!("Slept {slept_tabs} tab(s) · Reclaimed ~{reclaimed_mb} MB")
            } else if slept_tabs > 0 {
                format!("Slept {slept_tabs} idle tab(s) · Heap trimmed")
            } else if reclaimed_mb > 0 {
                format!("Memory compacted · Reclaimed ~{reclaimed_mb} MB")
            } else {
                "Already optimal · All idle tabs sleeping".to_string()
            };
            let msg_clone = msg.clone();
            self.free_ram_toast = Some((Instant::now(), msg));
            if self.task_mgr_open {
                self.task_mgr_status = Some((Instant::now(), msg_clone));
                self.spawn_task_manager_refresh();
            }
        }
        while let Ok(snap) = self.task_mgr_rx.try_recv() {
            self.cached_process_ram_bytes = snap.total_mem_bytes;
            for tab in self.tabs.tabs.iter_mut() {
                if tab.is_sleeping() {
                    tab.mem_bytes = 0;
                } else {
                    tab.mem_bytes = crate::engine::tab_js_heap(&tab.url);
                }
            }
            self.task_mgr_poll_count = self.task_mgr_poll_count.saturating_add(1);
            self.task_mgr_snapshot = Some(snap);
        }
        if self.task_mgr_open {
            let interval_ms = if self.task_mgr_poll_count <= 1 { 650 } else { 1500 };
            if self.task_mgr_last_poll.elapsed().as_millis() >= interval_ms {
                self.spawn_task_manager_refresh();
            }
        }
        while let Ok(ev) = self.engine_rx.try_recv() {
            match ev {
                EngineEvent::TitleChanged { tab_id, title } => {
                    if let Some(ref mut g) = self.glance {
                        if g.tab_id == tab_id && !title.is_empty() {
                            g.title = title.clone();
                            continue;
                        }
                    }
                    if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                        if tab.title != title {
                            tab.title = title.clone();
                            let u = tab.url.clone();
                            if crate::storage::should_record_history(
                                crate::storage::is_private_mode(),
                                &self.config.privacy.history_mode,
                            ) {
                                self.history.update_title_for_url(&u, &title);
                            }
                        }
                    }
                }
                EngineEvent::UrlChanged { tab_id, url } => {
                    if self.tabs.active_tab_id == Some(tab_id) {
                        self.hover_status_url.clear();
                    }
                    if self.pw_autofill_popup.as_ref().is_some_and(|p| p.tab_id == tab_id) {
                        self.pw_autofill_popup = None;
                    }
                    if let Some(ref mut g) = self.glance {
                        if g.tab_id == tab_id {
                            g.url = url.clone();
                            self.favicons.get_or_fetch(&url);
                            continue;
                        }
                    }
                    let mut title = url.clone();
                    let mut url_changed = false;
                    let mut nav_changed = false;
                    if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                        if tab.url != url {
                            let prev_base = tab.url.split('#').next().unwrap_or("");
                            let next_base = url.split('#').next().unwrap_or("");
                            nav_changed = prev_base != next_base;
                            tab.url = url.clone();
                            title = tab.title.clone();
                            url_changed = true;
                            if nav_changed {
                                if let Some(ref wv) = tab.webview {
                                    wv.trim_renderer_heap(false);
                                }
                            }
                        }
                    }
                    if nav_changed {
                        self.tabs.clear_tab_active_work(tab_id);
                        let new_host = crate::filter::extract_host_lower(&url);
                        if self
                            .tab_pwa_candidates
                            .get(&tab_id)
                            .is_some_and(|c| Some(c.host.as_str()) != new_host.as_deref())
                        {
                            self.tab_pwa_candidates.remove(&tab_id);
                        }
                        if self
                            .pwa_auto_prompt
                            .as_ref()
                            .is_some_and(|p| {
                                p.tab_id == tab_id
                                    && Some(p.candidate.host.as_str()) != new_host.as_deref()
                            })
                        {
                            self.pwa_auto_prompt = None;
                        }
                    }
                    self.favicons.get_or_fetch(&url);
                    if url_changed {
                        self.save_session();
                    }
                    if crate::storage::should_record_history(
                        crate::storage::is_private_mode(),
                        &self.config.privacy.history_mode,
                    ) {
                        let hhmm = chrono::Local::now().format("%H:%M").to_string();
                        let date = chrono::Local::now()
                            .format("Today - %A, %B %e, %Y")
                            .to_string();
                        self.history.record(title, url.clone(), hhmm, date);
                    }
                    if self.tabs.active_tab_id == Some(tab_id) && !self.suggest_open {
                        self.url_input = format_display_url(&url);
                    }
                    self.apply_tab_zoom(tab_id);
                }
                EngineEvent::NavStateChanged {
                    tab_id,
                    is_loading,
                    can_go_back,
                    can_go_forward,
                } => {
                    if let Some(ref mut g) = self.glance {
                        if g.tab_id == tab_id {
                            g.is_loading = is_loading;
                            g.can_go_back = can_go_back;
                            g.can_go_forward = can_go_forward;
                            continue;
                        }
                    }
                    if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                        tab.is_loading = is_loading;
                        tab.can_go_back = can_go_back;
                        tab.can_go_forward = can_go_forward;
                    }
                    if !is_loading {
                        self.apply_tab_zoom(tab_id);
                    }
                }
                EngineEvent::FaviconChanged { tab_id, icon_url } => {
                    if let Some(ref g) = self.glance {
                        if g.tab_id == tab_id {
                            self.favicons.cache_from_url(&g.url, &icon_url);
                            continue;
                        }
                    }
                    if let Some(u) = self.tabs.get_tab(tab_id).map(|t| t.url.clone()) {
                        self.favicons.cache_from_url(&u, &icon_url);
                    }
                }
                EngineEvent::AudioState { tab_id, playing } => {
                    for live in self.web_panel_views.values_mut() {
                        if live.tab_id == tab_id {
                            live.is_audio_playing = playing;
                        }
                    }
                    let hibernated = self.tabs.set_tab_audio_playing(tab_id, playing);
                    self.handle_hibernated_tabs(&hibernated);
                }
                EngineEvent::FullscreenModeChanged { tab_id, fullscreen } => {
                    if fullscreen {
                        if self.tabs.active_tab_id == Some(tab_id) {
                            self.web_fullscreen_tab = Some(tab_id);
                            if !self.web_fullscreen {
                                if let Some(wv) = self
                                    .tabs
                                    .get_tab(tab_id)
                                    .and_then(|t| t.webview.as_ref())
                                {
                                    // Clear stale pre-fullscreen hover (e.g. YouTube seek preview)
                                    // before hiding chrome and resizing into fullscreen.
                                    wv.send_mouse_move(0, 0, 0, true);
                                }
                                crate::ui::viewport::suppress_hover_briefly(200);
                                self.web_fullscreen = true;
                                self.pending_fullscreen_mode = Some(true);
                                self.sync_viewport_after_layout_change();
                            }
                        } else if self.split_tab_id != Some(tab_id) {
                            // A hidden background tab cannot own the window's fullscreen
                            // (split-view panes keep their in-pane fullscreen as before).
                            if let Some(wv) =
                                self.tabs.get_tab(tab_id).and_then(|t| t.webview.as_ref())
                            {
                                wv.exit_fullscreen();
                            }
                        }
                    } else if self.web_fullscreen_tab == Some(tab_id)
                        || (self.web_fullscreen_tab.is_none()
                            && self.tabs.active_tab_id == Some(tab_id))
                    {
                        self.web_fullscreen_tab = None;
                        if self.web_fullscreen {
                            if let Some(wv) = self
                                .tabs
                                .get_tab(tab_id)
                                .and_then(|t| t.webview.as_ref())
                            {
                                wv.send_mouse_move(0, 0, 0, true);
                            }
                            crate::ui::viewport::suppress_hover_briefly(200);
                            self.web_fullscreen = false;
                            self.pending_fullscreen_mode = Some(false);
                            self.sync_viewport_after_layout_change();
                        }
                    }
                }
                EngineEvent::OpenInGlance(url) => {
                    self.open_glance(&url);
                }
                EngineEvent::WebStoreInstall(store_id) => {
                    // Same path as the "Add to Ixo" toolbar button.
                    if !self.extensions_list.iter().any(|e| e.id == store_id) {
                        self.start_store_install(store_id, false);
                    }
                    self.open_tab_with_url("ixo://extensions");
                }
                EngineEvent::PwaManifestDetected { tab_id, candidate } => {
                    if self.tabs.get_tab(tab_id).is_some() {
                        let should_prompt = self.should_auto_prompt_pwa(tab_id, &candidate);
                        self.tab_pwa_candidates.insert(tab_id, candidate.clone());
                        if should_prompt {
                            self.pwa_auto_prompted_hosts
                                .insert(candidate.host.to_ascii_lowercase());
                            self.pwa_status_msg = None;
                            self.pwa_auto_prompt = Some(PwaAutoPrompt { tab_id, candidate });
                        }
                    }
                }
                EngineEvent::AiPageContextExtracted {
                    tab_id: _,
                    title,
                    url,
                    text,
                    selection,
                } => {
                    if self.ai_loading && self.ai_expected_contexts > 0 {
                        self.ai_collected_contexts.push(crate::browser::ai::PageContext {
                            title,
                            url,
                            text,
                            selection: if selection.is_empty() {
                                None
                            } else {
                                Some(selection)
                            },
                        });
                        if self.ai_collected_contexts.len() >= self.ai_expected_contexts {
                            self.dispatch_ai_completion();
                        }
                    }
                }
                EngineEvent::UserscriptInstalled(res) => {
                    self.extensions_list = crate::browser::extensions::ExtensionStore::snapshot();
                    self.extensions_status_msg = Some(match res {
                        Ok(name) => format!("Auto-installed '{name}' — reload matching tabs to apply."),
                        Err(e) => format!("Userscript install failed: {e}"),
                    });
                    self.open_tab_with_url("ixo://extensions");
                }
                EngineEvent::ChromeExtensionInstalled(res) => {
                    self.extensions_installing = None;
                    self.extensions_list = crate::browser::extensions::ExtensionStore::snapshot();
                    self.extensions_status_msg = Some(match res {
                        Ok(name) => format!("Installed '{name}' — restart Ixo to activate it."),
                        Err(e) => format!("Chrome extension install failed: {e}"),
                    });
                }
                EngineEvent::WidevineInstalled(res) => {
                    self.settings_widevine_busy = false;
                    match res {
                        Ok(status) => {
                            let toast = status.summary_text();
                            self.settings_widevine_status = status;
                            self.settings_status_toast = Some(toast);
                        }
                        Err(e) => {
                            self.settings_status_toast =
                                Some(format!("Widevine CDM setup failed: {e}"));
                        }
                    }
                }
                EngineEvent::PopupOpened { tab_id, opener_tab_id, url } => {
                    // Render native sign-in / OAuth popups as a centered floating modal on top of
                    // the opener tab so `window.opener` stays alive and the tab bar stays clean.
                    if let Some(handle) = crate::engine::take_popup_handle(tab_id) {
                        self.open_popup_modal(tab_id, opener_tab_id, &url, handle);
                    }
                }
                EngineEvent::PageClosedTab { tab_id } => {
                    crate::diag::note(&format!("A page closed its own popup tab {tab_id}"));
                    if self.glance.as_ref().is_some_and(|g| g.tab_id == tab_id) {
                        self.close_glance();
                    } else if self.tabs.get_tab(tab_id).is_some() {
                        let _ = self.update(Message::CloseTab(tab_id));
                    }
                }
                EngineEvent::OpenUrlInNewTab(url) => {
                    if self.config.tabs.switch_to_new_tab {
                        self.open_tab_with_url(&url);
                    } else {
                        let (id, hibernated) = self.tabs.create_tab_with_options(
                            &url,
                            self.config.tabs.open_next_to_active,
                            false,
                        );
                        self.handle_hibernated_tabs(&hibernated);
                        self.favicons.get_or_fetch(&url);
                        if self.tabs.get_tab(id).is_some_and(|t| !t.is_sleeping()) {
                            let sz = self.viewport_size;
                            self.ensure_tab_webview(id, sz);
                            self.sync_tab_visibility();
                        }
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
                    // The real file name often arrives a moment after the download starts.
                    if let Some((_, label, id)) = self.dl_flight.as_mut() {
                        if *id == entry.id {
                            let fresh = crate::ui::loading::file_kind_label(&entry.filename);
                            if !fresh.is_empty() {
                                *label = fresh;
                            }
                        }
                    }
                    if prev_status.is_none() && entry.status == crate::storage::DownloadStatus::InProgress {
                        let now = Instant::now();
                        if self.window_minimized {
                            self.dl_anim_started_at = Some(now);
                        } else {
                            // The ring on the button starts when the flying icon lands there.
                            self.dl_flight = Some((
                                now,
                                crate::ui::loading::file_kind_label(&entry.filename),
                                entry.id,
                            ));
                            self.dl_anim_started_at = Some(
                                now + std::time::Duration::from_secs_f32(
                                    crate::ui::loading::DL_FLIGHT_LAND,
                                ),
                            );
                        }
                    }
                    if prev_status != Some(crate::storage::DownloadStatus::Completed)
                        && entry.status == crate::storage::DownloadStatus::Completed
                    {
                        self.dl_completed_at = Some(Instant::now());
                        if self.config.privacy.scan_downloads && !entry.destination.is_empty() {
                            self.download_scans.insert(
                                entry.id,
                                crate::browser::download_scan::ScanResult {
                                    id: entry.id,
                                    sha256: String::new(),
                                    state: crate::browser::download_scan::ScanState::Scanning,
                                },
                            );
                            if self.download_scans.len() > 200 {
                                self.prune_download_scans();
                            }
                            let key = self.config.privacy.virustotal_api_key.trim().to_string();
                            crate::browser::download_scan::spawn_scan(
                                entry.id,
                                entry.destination.clone(),
                                entry.url.clone(),
                                (!key.is_empty()).then_some(key),
                                self.scan_tx.clone(),
                            );
                        }
                    }
                    self.downloads.upsert(entry);
                }
                EngineEvent::DangerousSiteBlocked {
                    tab_id,
                    url,
                    host,
                    kind,
                } => {
                    self.pending_dangerous_site = Some(PendingDangerousSite {
                        tab_id,
                        url,
                        host,
                        kind,
                    });
                }
                EngineEvent::LoadError {
                    tab_id,
                    url,
                    code,
                    detail,
                    is_crash,
                } => {
                    if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                        tab.is_loading = false;
                        tab.load_error = Some(crate::tab::TabLoadError {
                            url: if url.is_empty() { tab.url.clone() } else { url },
                            code,
                            detail,
                            is_crash,
                        });
                    }
                }
                EngineEvent::LoadCleared { tab_id } => {
                    if let Some(tab) = self.tabs.get_tab_mut(tab_id) {
                        tab.load_error = None;
                    }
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
                    if kind != SitePermissionKind::ScreenShare && media_mask == 0 {
                        match self.site_prefs.permission(&host, kind) {
                            PermissionState::Allow => {
                                crate::engine::respond_site_permission(prompt_id, true);
                                continue;
                            }
                            PermissionState::Block => {
                                crate::engine::respond_site_permission(prompt_id, false);
                                continue;
                            }
                            PermissionState::Ask => {}
                        }
                    }
                    let req = PendingSitePermission {
                        prompt_id,
                        host,
                        kind,
                        media_mask,
                        remember: kind != SitePermissionKind::ScreenShare,
                    };
                    if self.pending_site_permission.is_none() {
                        self.pending_site_permission = Some(req);
                    } else {
                        self.pending_site_permission_queue.push_back(req);
                    }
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
                    let already_saved = self.passwords.entries.iter().any(|e| {
                        e.origin.eq_ignore_ascii_case(&origin)
                            && e.username == username
                            && e.password == password
                    });
                    if !already_saved
                        && crate::storage::should_offer_save_password(
                            crate::storage::is_private_mode(),
                            self.config.privacy.ask_save_passwords,
                            is_never,
                        )
                    {
                        self.password_offer_reveal = false;
                        self.pending_password_offer = Some(PendingPasswordOffer {
                            origin,
                            username,
                            password,
                        });
                    }
                }
                EngineEvent::PasswordFieldFocused {
                    tab_id,
                    origin,
                    is_password,
                    x,
                    y,
                    width,
                    height,
                    query,
                } => {
                    let vault_locked = !self.config.privacy.primary_password_hash.is_empty()
                        && !self.vault_unlocked;
                    if self.tabs.active_tab_id == Some(tab_id)
                        && self.config.privacy.autofill_passwords
                        && !crate::storage::is_private_mode()
                        && !vault_locked
                        && !self.passwords.matching_for_url(&origin).is_empty()
                    {
                        self.pw_autofill_popup = Some(PasswordAutofillPopup {
                            tab_id,
                            origin,
                            is_password,
                            x,
                            y,
                            width,
                            height,
                            query,
                        });
                    } else if self
                        .pw_autofill_popup
                        .as_ref()
                        .is_some_and(|p| p.tab_id == tab_id)
                    {
                        self.pw_autofill_popup = None;
                    }
                }
                EngineEvent::PasswordFieldBlurred { tab_id } => {
                    if self
                        .pw_autofill_popup
                        .as_ref()
                        .is_some_and(|p| p.tab_id == tab_id)
                    {
                        self.pw_autofill_popup = None;
                    }
                }
                EngineEvent::StatusMessage { tab_id, text } => {
                    if self.tabs.active_tab_id == Some(tab_id) {
                        self.hover_status_url = text;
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
                EngineEvent::WebDragStarted(preview) => {
                    self.cursor_pos = last_cursor_pos();
                    let handle = preview
                        .rgba
                        .filter(|bytes| !bytes.is_empty() && preview.width > 0 && preview.height > 0)
                        .map(|bytes| image::Handle::from_rgba(preview.width, preview.height, bytes));
                    self.web_drag_preview = Some(WebDragPreviewState {
                        handle,
                        width: preview.width as f32,
                        height: preview.height as f32,
                        hotspot_x: preview.hotspot_x,
                        hotspot_y: preview.hotspot_y,
                        label: preview.label,
                    });
                }
                EngineEvent::WebDragEnded => {
                    self.web_drag_preview = None;
                }
            }
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        // The tab limit must never put the split-view pane to sleep.
        self.tabs.split_tab_id = self.split_tab_id;
        let enforce_limit_after_settings = matches!(
            &message,
            Message::SettingKeepAudioAwake(false)
                | Message::SettingKeepPinnedAwake(false)
                | Message::SettingRemoveNeverHibernateHost(_)
        );
        let clear_icons_after_settings = matches!(
            &message,
            Message::SettingTheme(_)
                | Message::SettingWebsiteAppearance(_)
                | Message::SettingAccentColor(_)
        );
        let flush_session_after_settings = matches!(&message, Message::UpdaterApplyNow);
        let message = match self.try_update_settings(message) {
            Ok(task) => {
                if enforce_limit_after_settings {
                    self.enforce_tab_hibernation_limit();
                }
                if clear_icons_after_settings {
                    icons::clear_icon_cache();
                    self.refresh_workspace_icons();
                }
                if flush_session_after_settings {
                    if self.session_dirty_since.is_some() {
                        self.flush_session_save();
                    } else {
                        crate::storage::session::flush_debounced_save();
                    }
                }
                return task;
            }
            Err(other) => other,
        };
        let message = match self.try_update_events(message) {
            Ok(task) => return task,
            Err(other) => other,
        };
        let message = match self.try_update_overlays(message) {
            Ok(task) => return task,
            Err(other) => other,
        };
        let message = match self.try_update_tabs(message) {
            Ok(task) => return task,
            Err(other) => other,
        };
        match message {
            Message::WindowIdLoaded(id) => {
                self.window_id = id;
                if let Some(wid) = id {
                    if self.window_maximized {
                        // Restore the saved maximized state now that the window exists. Asking
                        // for windowed mode first also makes sure the window is visible.
                        return Task::batch([
                            window::set_mode(wid, window::Mode::Windowed),
                            window::maximize(wid, true),
                        ]);
                    }
                    return window::is_maximized(wid).map(Message::WindowMaximized);
                }
                Task::none()
            }
            Message::WindowMinimized(Some(minimized)) => {
                self.set_window_minimized(minimized);
                Task::none()
            }
            Message::WindowMaximized(maximized) => {
                if self.window_maximized != maximized {
                    self.window_maximized = maximized;
                    self.save_session();
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        struct ViewTimer(Option<Instant>);
        impl Drop for ViewTimer {
            fn drop(&mut self) {
                if let Some(t0) = self.0 {
                    crate::ui::viewport::record_view_sample(t0.elapsed().as_micros() as u64);
                }
            }
        }
        let _view_timer = ViewTimer(if crate::ui::viewport::perf_log_enabled() {
            Some(Instant::now())
        } else {
            None
        });
        if !self.config.general.onboarding_completed {
            return self.view_onboarding();
        }
        if self.web_fullscreen {
            return container(self.view_primary_pane())
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
        }
        let mut content_row = row![self.view_primary_pane()]
            .width(Length::Fill)
            .height(Length::Fill);

        if let Some(sid) = self.split_tab_id {
            if let Some(split_el) = self.view_split_pane(sid) {
                content_row = content_row.push(split_el);
            }
        }

        let accent = self.ui_accent();
        let p = self.palette();
        let resizing_dt = self.resizing_devtools;
        let content_area: Element<'_, Message> = if let Some(dt) = self.view_devtools_pane() {
            if self.devtools_bottom {
                let dt_sash = mouse_area(
                    container(Space::new().width(Length::Fill).height(Length::Fixed(4.0)))
                        .width(Length::Fill)
                        .height(Length::Fixed(4.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(if resizing_dt {
                                accent
                            } else {
                                p.divider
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
                    container(Space::new().width(Length::Fixed(4.0)).height(Length::Fill))
                        .width(Length::Fixed(4.0))
                        .height(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(if resizing_dt {
                                accent
                            } else {
                                p.divider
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

        if self.pwa_app.is_some() {
            let pwa_chrome = column![self.view_pwa_topbar(), content_area]
                .width(Length::Fill)
                .height(Length::Fill);
            let mut layers = stack![pwa_chrome];
            if let Some(find_bar) = self.view_find_bar_overlay() {
                layers = layers.push(find_bar);
            }
            if let Some(perm_modal) = self.view_site_permission_modal() {
                layers = layers.push(perm_modal);
            }
            if let Some(ext_modal) = self.view_external_protocol_modal() {
                layers = layers.push(ext_modal);
            }
            if let Some(web_menu) = self.view_web_context_menu_overlay() {
                layers = layers.push(web_menu);
            }
            return layers.width(Length::Fill).height(Length::Fill).into();
        }

        let resizing_sb = self.resizing_sidebar;
        let sb_sash: Option<Element<'_, Message>> = if self.config.tabs.tab_layout
            != TabLayout::Horizontal
            && self.sidebar_width >= 1.0
        {
            Some(
                mouse_area(
                    container(Space::new().width(Length::Fixed(4.0)).height(Length::Fill))
                        .width(Length::Fixed(4.0))
                        .height(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(if resizing_sb {
                                accent
                            } else {
                                p.divider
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

        let resizing_wp = self.resizing_web_panel;
        let wp_sash: Option<Element<'_, Message>> =
            if matches!(self.drawer_display, ActiveDrawer::WebPanel(_)) && self.drawer_width > 2.0 {
                Some(
                    mouse_area(
                        container(Space::new().width(Length::Fixed(6.0)).height(Length::Fill))
                            .width(Length::Fixed(6.0))
                            .height(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(if resizing_wp {
                                    accent
                                } else {
                                    p.divider
                                })),
                                ..container::Style::default()
                            }),
                    )
                    .on_press(Message::StartWebPanelResize)
                    .interaction(iced::mouse::Interaction::ResizingHorizontally)
                    .into(),
                )
            } else {
                None
            };

        let mut body = row![].width(Length::Fill).height(Length::Fill);
        if self.config.sidebar.position_right {
            body = body.push(content_area);
            if let Some(sash) = wp_sash {
                body = body.push(sash);
            }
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
            if let Some(sash) = wp_sash {
                body = body.push(sash);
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
        if let Some((started, label, _)) = &self.dl_flight {
            let p = self.palette();
            let side = if self.config.tabs.tab_layout == TabLayout::Horizontal {
                0.0
            } else {
                self.sidebar_width * 0.5
            };
            layers = layers.push(
                crate::ui::loading::DownloadFlightCanvas {
                    t: started.elapsed().as_secs_f32(),
                    label: label.clone(),
                    origin_dx: if self.config.sidebar.position_right { -side } else { side },
                    accent: self.ui_accent(),
                    surface: p.surface,
                }
                .view(),
            );
        }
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
        if let Some(pwa_pop) = self.view_pwa_install_popover_overlay() {
            layers = layers.push(pwa_pop);
        }
        if let Some(pwa_prompt) = self.view_pwa_auto_prompt_overlay() {
            layers = layers.push(pwa_prompt);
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
        if let Some((wp_idx, mx, my)) = self.web_panel_menu {
            if let Some(menu) = self.view_web_panel_menu(wp_idx, mx, my) {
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
        if let Some(glance_modal) = self.view_glance_overlay() {
            layers = layers.push(glance_modal);
        }
        if let Some(danger_modal) = self.view_dangerous_site_modal() {
            layers = layers.push(danger_modal);
        }
        if let Some(upd_modal) = self.view_update_prompt() {
            layers = layers.push(upd_modal);
        }
        if let Some(dl_modal) = self.view_dangerous_download_modal() {
            layers = layers.push(dl_modal);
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
        if let Some(ws_pop) = self.view_workspace_popover_overlay() {
            layers = layers.push(ws_pop);
        }
        if let Some(ws_menu) = self.view_workspace_menu_overlay() {
            layers = layers.push(ws_menu);
        }
        if let Some(ws_all) = self.view_all_workspaces_modal_overlay() {
            layers = layers.push(ws_all);
        }
        if let Some(ws_modal) = self.view_workspace_modal_overlay() {
            layers = layers.push(ws_modal);
        }
        if let Some(eco_pop) = self.view_eco_dashboard_overlay() {
            layers = layers.push(eco_pop);
        }
        if let Some(tools_pop) = self.view_tools_popover_overlay() {
            layers = layers.push(tools_pop);
        }
        if let Some(video_pop) = self.view_video_download_popover_overlay() {
            layers = layers.push(video_pop);
        }
        if let Some(task_mgr) = self.view_task_manager_overlay() {
            layers = layers.push(task_mgr);
        }
        if let Some(cmd_pal) = self.view_command_palette_overlay() {
            layers = layers.push(cmd_pal);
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
        if let Some(web_drag_ghost) = self.view_web_drag_preview_overlay() {
            layers = layers.push(web_drag_ghost);
        }
        if let Some(launch_fx) = self.view_onboarding_launch_overlay() {
            layers = layers.push(launch_fx);
        }

        layers.into()
    }
}

#[cfg(test)]
mod private_wallpaper_tests {
    use super::{WALLPAPER_1_BYTES, WALLPAPER_2_BYTES, WALLPAPER_PRIVATE_BYTES};

    #[test]
    fn private_wallpaper_jpeg_decodes_cleanly() {
        let img = ::image::load_from_memory(WALLPAPER_PRIVATE_BYTES)
            .expect("assets/ixo_bg_private.jpg must decode cleanly as JPEG");
        assert!(img.width() > 0 && img.height() > 0);
    }

    #[test]
    fn bundled_startpage_wallpapers_decode_cleanly_as_jpeg() {
        for (name, bytes) in [
            ("assets/ixo_bg1.jpg", WALLPAPER_1_BYTES),
            ("assets/ixo_bg2.jpg", WALLPAPER_2_BYTES),
        ] {
            assert_eq!(
                &bytes[..2],
                &[0xFF, 0xD8],
                "{name} must be a JPEG image"
            );
            let img = ::image::load_from_memory(bytes)
                .unwrap_or_else(|e| panic!("{name} must decode cleanly as JPEG: {e}"));
            assert_eq!((img.width(), img.height()), (1920, 1080), "{name} dimensions");
        }
    }
}

/// Adds all saved session tabs directly in `TabState::Sleeping` (0 MB RAM, zero phantom
/// `Idle` tabs without webviews) and returns the tab ID that should be woken if no CLI URL or
/// `ixo://whats-new` page takes precedence.
pub(crate) fn restore_session_tabs_sleeping(
    tabs: &mut TabManager,
    sess: &SessionState,
    saved_active_ws: Option<&str>,
) -> Option<u64> {
    let mut restored_active_id: Option<u64> = None;
    for (i, st) in sess.tabs.iter().enumerate() {
        let title = if st.title.is_empty() {
            if st.url == "ixo://start" {
                "New Tab".to_string()
            } else {
                st.url.clone()
            }
        } else {
            st.title.clone()
        };
        let id = tabs.add_sleeping_tab(&st.url, &title, st.is_pinned);
        let valid_ws = tabs.workspaces.iter().any(|w| w.id == st.workspace_id);
        if valid_ws {
            if let Some(t) = tabs.get_tab_mut(id) {
                t.workspace_id = st.workspace_id.clone();
            }
        }
        if i == sess.active_index {
            restored_active_id = Some(id);
        }
    }
    if let Some(target_ws) = saved_active_ws {
        if tabs.workspaces.iter().any(|w| w.id == target_ws) {
            let active_in_target_ws = restored_active_id
                .and_then(|id| tabs.get_tab(id))
                .map(|t| t.workspace_id == target_ws)
                .unwrap_or(false);
            if !active_in_target_ws {
                if let Some(ws_tab) = tabs.tabs.iter().find(|t| t.workspace_id == target_ws) {
                    restored_active_id = Some(ws_tab.id);
                }
            }
        }
    }
    restored_active_id.or_else(|| tabs.tabs.first().map(|t| t.id))
}

fn build_effective_protected_worker_hosts(fallback_hosts: HashSet<String>) -> HashSet<String> {
    let global = crate::engine::global_window_stats_snapshot();
    let mut keep = if global.window_count > 0 {
        global.protected_worker_hosts
    } else {
        fallback_hosts
    };
    let prefs = SitePrefsStore::load();
    for (host, pref) in &prefs.sites {
        if pref.permissions.get(&SitePermissionKind::Notifications)
            == Some(&PermissionState::Allow)
            && is_realtime_notification_host(&format!("https://{host}"))
        {
            keep.insert(host.to_ascii_lowercase());
        }
    }
    keep
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    use crate::tab::{Tab, TabState};
    use std::time::Duration;

    fn make_hidden_tab(id: u64, url: &str, hidden_at: Instant) -> Tab {
        let mut t = Tab::new(id, url);
        t.state = TabState::Idle;
        t.hidden_since = Some(hidden_at);
        t
    }

    #[test]
    fn can_freeze_tab_eligibility_and_strict_exemptions() {
        let base = Instant::now();
        let after_75s = base + Duration::from_secs(TAB_FREEZE_AFTER_SECS);
        let before_75s = base + Duration::from_secs(TAB_FREEZE_AFTER_SECS - 1);

        let mut prefs = SitePrefsStore::default();
        prefs.sites.entry("web.whatsapp.com".to_string()).or_default().permissions.insert(
            SitePermissionKind::Notifications,
            PermissionState::Allow,
        );
        prefs.sites.entry("discord.com".to_string()).or_default().permissions.insert(
            SitePermissionKind::Notifications,
            PermissionState::Allow,
        );
        prefs.sites.entry("blocked-notif.example".to_string()).or_default().permissions.insert(
            SitePermissionKind::Notifications,
            PermissionState::Block,
        );
        let never_hosts = vec!["mail.google.com".to_string(), "slack.com".to_string()];

        // 1. Ordinary reading tab: false before 75s, true at >= 75s.
        let reading = make_hidden_tab(10, "https://docs.rs/iced", base);
        assert!(!can_freeze_tab_at(&reading, Some(1), None, true, &never_hosts, &prefs, false, before_75s, false));
        assert!(can_freeze_tab_at(&reading, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));

        // 2. Smart Hibernation form/typing tab IS eligible for Stage-1 Freeze (zero reload!).
        let mut form_tab = make_hidden_tab(11, "https://forms.example/draft", base);
        for _ in 0..8 {
            form_tab.note_typed_char();
        }
        assert!(form_tab.active_work_at.is_some());
        assert!(can_freeze_tab_at(&form_tab, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));

        // 3. Paused video tab (!is_audio_playing) IS eligible for Stage-1 Freeze.
        let paused_video = make_hidden_tab(12, "https://www.youtube.com/watch?v=abc", base);
        assert!(!paused_video.is_audio_playing);
        assert!(can_freeze_tab_at(&paused_video, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));

        // 4. Playing audio tab is NEVER frozen.
        let mut audio_tab = make_hidden_tab(13, "https://www.youtube.com/watch?v=xyz", base);
        audio_tab.is_audio_playing = true;
        assert!(!can_freeze_tab_at(&audio_tab, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));

        // 5. Notification-granted hosts (WhatsApp Web, Discord) are NEVER frozen.
        let wa_tab = make_hidden_tab(14, "https://web.whatsapp.com/", base);
        assert!(!can_freeze_tab_at(&wa_tab, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));
        let discord_tab = make_hidden_tab(15, "https://discord.com/channels/@me", base);
        assert!(!can_freeze_tab_at(&discord_tab, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));
        // Blocked notification permission does NOT exempt from freeze.
        let blocked_notif = make_hidden_tab(16, "https://blocked-notif.example/news", base);
        assert!(can_freeze_tab_at(&blocked_notif, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));

        // 6. Never-hibernate hosts (exact & subdomain) are NEVER frozen.
        let gmail = make_hidden_tab(17, "https://mail.google.com/mail/u/0/", base);
        assert!(!can_freeze_tab_at(&gmail, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));
        let slack_sub = make_hidden_tab(18, "https://app.slack.com/client", base);
        assert!(!can_freeze_tab_at(&slack_sub, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));

        // 7. keep_awake_session tab is NEVER frozen.
        let mut keep_tab = make_hidden_tab(19, "https://dashboard.example/", base);
        keep_tab.keep_awake_session = true;
        assert!(!can_freeze_tab_at(&keep_tab, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));

        // 8. Pinned tab respects keep_pinned_awake setting.
        let mut pinned = make_hidden_tab(20, "https://pinned.example/", base);
        pinned.is_pinned = true;
        assert!(!can_freeze_tab_at(&pinned, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));
        assert!(can_freeze_tab_at(&pinned, Some(1), None, false, &never_hosts, &prefs, false, after_75s, false));

        // 9. Active capture / screen share is NEVER frozen.
        assert!(!can_freeze_tab_at(&reading, Some(1), None, true, &never_hosts, &prefs, true, after_75s, false));

        // 10. Visible active / split / internal / already-frozen / sleeping tabs are never frozen.
        assert!(!can_freeze_tab_at(&reading, Some(10), None, true, &never_hosts, &prefs, false, after_75s, false));
        assert!(!can_freeze_tab_at(&reading, Some(1), Some(10), true, &never_hosts, &prefs, false, after_75s, false));
        let internal = make_hidden_tab(21, "ixo://settings", base);
        assert!(!can_freeze_tab_at(&internal, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));
        let mut already_frozen = make_hidden_tab(22, "https://docs.rs/", base);
        already_frozen.is_frozen = true;
        assert!(!can_freeze_tab_at(&already_frozen, Some(1), None, true, &never_hosts, &prefs, false, after_75s, false));
    }

    #[test]
    fn can_freeze_web_panel_respects_120s_and_exemptions() {
        let base = Instant::now();
        let before = base + Duration::from_secs(WEB_PANEL_FREEZE_AFTER_SECS - 1);
        let after = base + Duration::from_secs(WEB_PANEL_FREEZE_AFTER_SECS);
        let mut prefs = SitePrefsStore::default();
        prefs.sites.entry("web.whatsapp.com".to_string()).or_default().permissions.insert(
            SitePermissionKind::Notifications,
            PermissionState::Allow,
        );
        let never_hosts = vec!["discord.com".to_string()];

        assert!(!can_freeze_web_panel_at("https://notes.example/", None, false, false, false, Some(base), &never_hosts, &prefs, false, before));
        assert!(can_freeze_web_panel_at("https://notes.example/", None, false, false, false, Some(base), &never_hosts, &prefs, false, after));
        // Visible panel, audio panel, Notification-granted panel, and never-hibernate panel are skipped.
        assert!(!can_freeze_web_panel_at("https://notes.example/", None, true, false, false, Some(base), &never_hosts, &prefs, false, after));
        assert!(!can_freeze_web_panel_at("https://music.example/", None, false, false, true, Some(base), &never_hosts, &prefs, false, after));
        assert!(!can_freeze_web_panel_at("https://web.whatsapp.com/", None, false, false, false, Some(base), &never_hosts, &prefs, false, after));
        assert!(!can_freeze_web_panel_at("https://discord.com/app", None, false, false, false, Some(base), &never_hosts, &prefs, false, after));
    }

    #[test]
    fn devtools_grace_auto_close_respects_60s_window() {
        assert_eq!(DEVTOOLS_GRACE_SECS, 60);
        let base = Instant::now();
        assert!(!should_auto_close_devtools(true, Some(base), base + Duration::from_secs(300)));
        assert!(!should_auto_close_devtools(false, None, base + Duration::from_secs(300)));
        assert!(!should_auto_close_devtools(false, Some(base), base + Duration::from_secs(DEVTOOLS_GRACE_SECS - 1)));
        assert!(should_auto_close_devtools(false, Some(base), base + Duration::from_secs(DEVTOOLS_GRACE_SECS)));
    }

    #[test]
    fn session_restore_keeps_non_active_tabs_sleeping_without_phantom_idle() {
        let mut manager = TabManager::new(3);
        let sess = SessionState {
            tabs: vec![
                crate::storage::SessionTab {
                    url: "https://web.whatsapp.com/".into(),
                    title: "WhatsApp".into(),
                    is_pinned: true,
                    workspace_id: crate::tab::default_workspace_id(),
                },
                crate::storage::SessionTab {
                    url: "https://github.com/".into(),
                    title: "GitHub".into(),
                    is_pinned: false,
                    workspace_id: crate::tab::default_workspace_id(),
                },
                crate::storage::SessionTab {
                    url: "https://www.youtube.com/".into(),
                    title: "YouTube".into(),
                    is_pinned: false,
                    workspace_id: crate::tab::default_workspace_id(),
                },
            ],
            active_index: 1,
            closed_tabs: Vec::new(),
            workspaces: Vec::new(),
            active_workspace_id: crate::tab::default_workspace_id(),
            window_width: None,
            window_height: None,
            window_maximized: false,
        };
        let active = restore_session_tabs_sleeping(&mut manager, &sess, None).expect("active tab");
        assert_eq!(manager.tabs.len(), 3);
        assert!(manager.tabs.iter().all(|t| t.is_sleeping()));
        let _ = manager.switch_to_tab(active);
        let awake: Vec<&str> = manager
            .tabs
            .iter()
            .filter(|t| !t.is_sleeping())
            .map(|t| t.url.as_str())
            .collect();
        assert_eq!(awake, vec!["https://github.com/"]);
        assert_eq!(manager.tabs.iter().filter(|t| t.is_sleeping()).count(), 2);
    }

    #[test]
    fn duplicate_url_guard_blocks_freezing_colliding_visible_or_exempt_tabs_and_web_panels() {
        let base = Instant::now();
        let after_tabs = base + Duration::from_secs(TAB_FREEZE_AFTER_SECS + 10);
        let after_all = base + Duration::from_secs(WEB_PANEL_FREEZE_AFTER_SECS + 10);
        let prefs = SitePrefsStore::default();
        let never_hosts: Vec<String> = Vec::new();

        // Active tab at https://docs.rs/iced#top collides with hidden tab at https://docs.rs/iced/
        let mut active_tab = Tab::new(1, "https://docs.rs/iced#top");
        active_tab.state = TabState::Active;
        let dup_of_active = make_hidden_tab(2, "https://docs.rs/iced/", base);

        // Split tab at https://rust-lang.org/ collides with hidden tab at https://rust-lang.org#learn
        let mut split_tab = Tab::new(3, "https://rust-lang.org/");
        split_tab.state = TabState::Idle;
        let dup_of_split = make_hidden_tab(4, "https://rust-lang.org#learn", base);

        // Audio-playing hidden tab collides with paused hidden tab on the same URL
        let mut audio_tab = make_hidden_tab(5, "https://video.example/watch?v=1", base);
        audio_tab.is_audio_playing = true;
        let dup_of_audio = make_hidden_tab(6, "https://video.example/watch?v=1#t=42", base);

        // Pinned exempt tab & keep_awake_session tab collide with ordinary hidden duplicates
        let mut pinned_tab = make_hidden_tab(7, "https://pinned.example/board", base);
        pinned_tab.is_pinned = true;
        let dup_of_pinned = make_hidden_tab(8, "https://pinned.example/board/", base);

        let mut keep_awake_tab = make_hidden_tab(9, "https://dash.example/live", base);
        keep_awake_tab.keep_awake_session = true;
        let dup_of_keep_awake = make_hidden_tab(10, "https://dash.example/live", base);

        // Hidden tab colliding with a VISIBLE Web Panel and an AUDIO Web Panel
        let dup_of_vis_wp = make_hidden_tab(11, "https://notes.example/pad/", base);
        let dup_of_aud_wp = make_hidden_tab(12, "https://radio.example/stream", base);

        // Hidden tab colliding with an open Glance overlay
        let dup_of_glance = make_hidden_tab(13, "https://glance.example/article#sec", base);

        // Sleeping tab sharing a URL has NO live CDP target, so it must NOT block freezing a live tab
        let mut sleeping_dup = Tab::new(14, "https://sleeping-dup.example/page");
        sleeping_dup.state = TabState::Sleeping;
        let live_with_sleeping_dup = make_hidden_tab(15, "https://sleeping-dup.example/page/", base);

        // Ordinary non-colliding hidden tab MUST freeze
        let safe_tab = make_hidden_tab(16, "https://safe-to-freeze.example/post", base);

        let tabs = vec![
            active_tab,
            dup_of_active,
            split_tab,
            dup_of_split,
            audio_tab,
            dup_of_audio,
            pinned_tab,
            dup_of_pinned,
            keep_awake_tab,
            dup_of_keep_awake,
            dup_of_vis_wp,
            dup_of_aud_wp,
            dup_of_glance,
            sleeping_dup,
            live_with_sleeping_dup,
            safe_tab,
        ];

        let web_panels = vec![
            // Visible Web Panel -> blocks tab 11
            WebPanelFreezeCandidate {
                idx: 0,
                url: "https://notes.example/pad",
                fallback_url: None,
                is_visible: true,
                is_frozen: false,
                is_audio_playing: false,
                hidden_since: None,
            },
            // Audio-playing hidden Web Panel -> blocks tab 12
            WebPanelFreezeCandidate {
                idx: 1,
                url: "https://radio.example/stream#live",
                fallback_url: None,
                is_visible: false,
                is_frozen: false,
                is_audio_playing: true,
                hidden_since: Some(base),
            },
            // Hidden Web Panel (>120s) colliding with ACTIVE tab 1 -> MUST NOT freeze
            WebPanelFreezeCandidate {
                idx: 2,
                url: "https://docs.rs/iced",
                fallback_url: None,
                is_visible: false,
                is_frozen: false,
                is_audio_playing: false,
                hidden_since: Some(base),
            },
            // Hidden Web Panel (>120s) colliding with AUDIO tab 5 -> MUST NOT freeze
            WebPanelFreezeCandidate {
                idx: 3,
                url: "https://video.example/watch?v=1/",
                fallback_url: None,
                is_visible: false,
                is_frozen: false,
                is_audio_playing: false,
                hidden_since: Some(base),
            },
            // Hidden Web Panel (>120s) colliding with Glance -> MUST NOT freeze
            WebPanelFreezeCandidate {
                idx: 4,
                url: "https://glance.example/article",
                fallback_url: None,
                is_visible: false,
                is_frozen: false,
                is_audio_playing: false,
                hidden_since: Some(base),
            },
            // Unrelated hidden Web Panel (>120s) -> MUST freeze
            WebPanelFreezeCandidate {
                idx: 5,
                url: "https://safe-panel.example/app",
                fallback_url: None,
                is_visible: false,
                is_frozen: false,
                is_audio_playing: false,
                hidden_since: Some(base),
            },
        ];

        let glance_url = Some("https://glance.example/article/");

        let frozen_tab_ids: Vec<u64> = select_tabs_to_freeze(
            &tabs,
            Some(1),
            Some(3),
            true,
            &never_hosts,
            &prefs,
            false,
            after_tabs,
            false,
            &web_panels,
            glance_url,
        )
        .into_iter()
        .map(|(id, _)| id)
        .collect();
        assert_eq!(
            frozen_tab_ids,
            vec![15, 16],
            "only the tab sharing a sleeping-tab URL and the unrelated tab should freeze"
        );

        let frozen_wp_idxs: Vec<usize> = select_web_panels_to_freeze(
            &tabs,
            Some(1),
            Some(3),
            true,
            &never_hosts,
            &prefs,
            false,
            after_all,
            false,
            &web_panels,
            glance_url,
        )
        .into_iter()
        .map(|(idx, _)| idx)
        .collect();
        assert_eq!(
            frozen_wp_idxs,
            vec![5],
            "only the non-colliding hidden Web Panel should freeze"
        );
    }

    #[test]
    fn stage1_freeze_policy_protects_chat_and_allows_non_chat_notification_hosts() {
        let base = Instant::now();
        let after_75s = base + Duration::from_secs(TAB_FREEZE_AFTER_SECS);
        let mut prefs = SitePrefsStore::default();
        for host in ["www.youtube.com", "web.whatsapp.com", "app.slack.com", "web.telegram.org"] {
            prefs
                .sites
                .entry(host.to_string())
                .or_default()
                .permissions
                .insert(SitePermissionKind::Notifications, PermissionState::Allow);
        }
        let never_hosts: Vec<String> = Vec::new();

        // Paused YouTube with Notifications:Allow IS allowed to Stage-1 Freeze (Web Push SW stays intact).
        let yt = make_hidden_tab(30, "https://www.youtube.com/watch?v=dQw4w9WgXcQ", base);
        assert!(can_freeze_tab_at(&yt, Some(1), None, false, &never_hosts, &prefs, false, after_75s, false));

        // Realtime chat apps with Notifications:Allow remain strictly exempt from freezing.
        for (id, url) in [
            (31, "https://web.whatsapp.com/"),
            (32, "https://app.slack.com/client/T1/C1"),
            (33, "https://web.telegram.org/k/"),
        ] {
            let tab = make_hidden_tab(id, url, base);
            assert!(
                !can_freeze_tab_at(&tab, Some(1), None, false, &never_hosts, &prefs, false, after_75s, false),
                "chat app {url} with Notifications:Allow must not freeze"
            );
        }

        // User-added never_hibernate_hosts overrides freeze even for non-chat domains.
        let custom_never = vec!["youtube.com".to_string()];
        assert!(!can_freeze_tab_at(&yt, Some(1), None, false, &custom_never, &prefs, false, after_75s, false));
    }

    #[test]
    fn two_tier_auto_reclaim_escalates_to_critical_above_high_water_mark() {
        const MB: u64 = 1024 * 1024;
        // Below Tier-1 threshold -> None.
        assert_eq!(
            decide_auto_reclaim(350 * MB, 120, 30, false, false, false, false),
            AutoReclaimAction::None
        );
        // Active focused window at 650 MB after 90s & 10s idle -> Tier-1 Moderate (bg only).
        assert_eq!(
            decide_auto_reclaim(650 * MB, 90, 10, false, false, false, false),
            AutoReclaimAction::Moderate {
                include_foreground_gc: false
            }
        );
        // Active focused window at 1.2 GB after 60s & 10s idle -> Tier-2 Critical (includes fg GC!).
        assert_eq!(
            decide_auto_reclaim(1200 * MB, 60, 10, false, false, false, false),
            AutoReclaimAction::Critical {
                include_foreground_gc: true
            }
        );
        // Emergency passive playback (>1.4 GB after 90s with just 3s idle) -> Tier-2 Critical.
        assert_eq!(
            decide_auto_reclaim(1500 * MB, 90, 3, false, false, false, false),
            AutoReclaimAction::Critical {
                include_foreground_gc: true
            }
        );
        // Active typing/scrolling (idle < 3s) does NOT interrupt even at 1.5 GB.
        assert_eq!(
            decide_auto_reclaim(1500 * MB, 90, 1, false, false, false, false),
            AutoReclaimAction::None
        );
        // Eco mode escalates to Critical earlier (750 MB).
        assert_eq!(
            decide_auto_reclaim(800 * MB, 60, 10, false, false, true, false),
            AutoReclaimAction::Critical {
                include_foreground_gc: true
            }
        );
    }
}

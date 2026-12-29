use std::collections::{HashMap, HashSet};
use std::sync::{mpsc, OnceLock};
use std::time::{Duration, Instant};

use iced::widget::Space;
use iced::{window, Element, Event, Size, Subscription, Task, Theme};

use crate::ui::app::{
    set_track_cursor_live, store_last_cursor_pos, track_cursor_live, IxoApp, Message,
    WindowRequest,
};

const WINDOW_ICON_BYTES: &[u8] = include_bytes!("../../assets/icon.png");

fn cached_window_icon_rgba() -> Option<&'static Vec<u8>> {
    static RGBA: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    RGBA.get_or_init(|| {
        let dyn_img = ::image::load_from_memory(WINDOW_ICON_BYTES).ok()?;
        let resized = dyn_img
            .resize_exact(128, 128, ::image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        Some(resized.into_raw())
    })
    .as_ref()
}

pub fn load_window_icon() -> Option<window::Icon> {
    let rgba = cached_window_icon_rgba()?;
    window::icon::from_rgba(rgba.clone(), 128, 128).ok()
}

pub fn build_window_settings(size: Size) -> window::Settings {
    window::Settings {
        size,
        min_size: Some(Size::new(640.0, 420.0)),
        // Never open maximized: on Windows a window created maximized while still hidden
        // could stay invisible for good (Ixo kept running with no window). The saved
        // maximized state is applied once the window is on screen.
        maximized: false,
        decorations: false,
        exit_on_close_request: false,
        icon: load_window_icon(),
        #[cfg(target_os = "linux")]
        platform_specific: window::settings::PlatformSpecific {
            application_id: "ixo".to_string(),
            ..Default::default()
        },
        ..window::Settings::default()
    }
}

pub fn build_window_settings_for_pwa(
    size: Size,
    pwa: &crate::browser::pwa::PwaWindowConfig,
) -> window::Settings {
    let icon = crate::browser::pwa::load_pwa_window_icon(pwa.icon_path.as_deref())
        .or_else(load_window_icon);
    window::Settings {
        size,
        min_size: Some(Size::new(420.0, 360.0)),
        maximized: false,
        decorations: false,
        exit_on_close_request: false,
        icon,
        #[cfg(target_os = "linux")]
        platform_specific: window::settings::PlatformSpecific {
            application_id: pwa.wm_class(),
            ..Default::default()
        },
        ..window::Settings::default()
    }
}

/// Selects the target window for single-instance IPC forwarded URLs and focus signals:
/// prefers the currently focused open window, then the most recently focused open window,
/// then falls back to the first open window in creation order.
pub fn select_ipc_target_window(
    focused: Option<window::Id>,
    last_focused: Option<window::Id>,
    window_order: &[window::Id],
    is_open: impl Fn(window::Id) -> bool,
) -> Option<window::Id> {
    if let Some(id) = focused {
        if is_open(id) {
            return Some(id);
        }
    }
    if let Some(id) = last_focused {
        if is_open(id) {
            return Some(id);
        }
    }
    window_order.iter().copied().find(|&id| is_open(id))
}

/// Aggregates visible foreground URLs across all open (non-minimized) windows, deduplicating
/// by normalized target URL so background tab freezing and memory reclaim in one window never
/// interfere with visible tabs, split panes, Glance overlays, or Web Panels in another window.
pub fn aggregate_foreground_urls<'a>(
    windows: impl IntoIterator<Item = &'a IxoApp>,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for app in windows {
        for url in app.visible_foreground_urls() {
            let norm = crate::engine::normalize_target_url(&url);
            if !norm.is_empty() && seen.insert(norm) {
                out.push(url);
            }
        }
    }
    out
}

/// Returns `true` if any open window currently has the Task Manager overlay or tab open.
pub fn any_window_has_task_manager_open<'a>(
    windows: impl IntoIterator<Item = &'a IxoApp>,
) -> bool {
    windows.into_iter().any(|app| app.is_task_manager_active())
}

#[derive(Debug, Clone)]
pub enum DaemonMessage {
    Tick,
    WindowOpened(window::Id),
    WindowEvent(window::Id, Event),
    Window(window::Id, Message),
}

/// Single-process multi-window orchestrator running on `iced::daemon`.
///
/// Each open OS window owns an isolated [`IxoApp`] instance keyed by `window::Id`, while all
/// windows share one Chromium (CEF) runtime, GPU/Network/Cookie/Adblock/ThreatDb services,
/// globally unique tab/GPU IDs, and one single-instance IPC listener.
pub struct IxoDaemon {
    windows: HashMap<window::Id, IxoApp>,
    window_order: Vec<window::Id>,
    primary_window_id: Option<window::Id>,
    focused_window_id: Option<window::Id>,
    last_focused_window_id: Option<window::Id>,
    ipc_rx: Option<mpsc::Receiver<crate::ipc::Forwarded>>,
    debug_rx: Option<mpsc::Receiver<crate::ui::debug_ipc::DebugRequest>>,
    last_synced_foreground_urls: Vec<String>,
    last_synced_task_mgr_open: bool,
    last_synced_efficiency: bool,
    last_capture_check: Instant,
    last_failed_hosts_prune: Instant,
}

impl IxoDaemon {
    pub fn boot(initial_cli_url: Option<String>) -> (Self, Task<DaemonMessage>) {
        Self::boot_with_app(initial_cli_url, None)
    }

    pub fn boot_with_app(
        initial_cli_url: Option<String>,
        initial_app: Option<crate::browser::pwa::PwaWindowConfig>,
    ) -> (Self, Task<DaemonMessage>) {
        let is_private = crate::storage::is_private_mode();
        let ipc_rx = if crate::ipc::should_use_single_instance_ipc(is_private) {
            Some(crate::ipc::start_ipc_server())
        } else {
            None
        };
        let debug_rx = crate::ui::debug_ipc::start_if_enabled();

        let saved_session = crate::storage::SessionState::load_raw();
        let init_w = saved_session
            .as_ref()
            .and_then(|s| s.window_width)
            .filter(|&w| w >= 640.0 && w <= 7680.0)
            .unwrap_or(1280.0);
        let init_h = saved_session
            .as_ref()
            .and_then(|s| s.window_height)
            .filter(|&h| h >= 420.0 && h <= 4320.0)
            .unwrap_or(820.0);

        let (first_id, open_task, first_app, boot_task, primary_window_id) =
            if let Some(pwa) = initial_app {
                let app_size = Size::new(1120.0, 760.0);
                let (id, open_t) = window::open(build_window_settings_for_pwa(app_size, &pwa));
                let (app, boot_t) =
                    IxoApp::boot_app_window(id, pwa, (app_size.width, app_size.height));
                (id, open_t, app, boot_t, None)
            } else {
                let (id, open_t) =
                    window::open(build_window_settings(Size::new(init_w, init_h)));
                let (app, boot_t) =
                    IxoApp::boot_primary(id, initial_cli_url, (init_w, init_h));
                (id, open_t, app, boot_t, Some(id))
            };

        let mut windows = HashMap::new();
        windows.insert(first_id, first_app);

        let mut daemon = Self {
            windows,
            window_order: vec![first_id],
            primary_window_id,
            focused_window_id: Some(first_id),
            last_focused_window_id: Some(first_id),
            ipc_rx,
            debug_rx,
            last_synced_foreground_urls: Vec::new(),
            last_synced_task_mgr_open: false,
            last_synced_efficiency: false,
            last_capture_check: Instant::now(),
            last_failed_hosts_prune: Instant::now(),
        };
        daemon.sync_global_aggregates();

        let task = Task::batch([
            open_task.map(DaemonMessage::WindowOpened),
            boot_task.map(move |m| DaemonMessage::Window(first_id, m)),
        ]);
        (daemon, task)
    }

    pub fn title(&self, id: window::Id) -> String {
        self.windows
            .get(&id)
            .map(IxoApp::title)
            .unwrap_or_else(|| "Ixo".to_string())
    }

    pub fn theme(&self, id: window::Id) -> Theme {
        self.windows
            .get(&id)
            .map(IxoApp::theme)
            .unwrap_or(Theme::Dark)
    }

    pub fn view(&self, id: window::Id) -> Element<'_, DaemonMessage> {
        if let Some(app) = self.windows.get(&id) {
            app.view().map(move |m| DaemonMessage::Window(id, m))
        } else {
            Space::new().into()
        }
    }

    pub fn subscription(&self) -> Subscription<DaemonMessage> {
        set_track_cursor_live(self.windows.values().any(IxoApp::wants_live_cursor_tracking));

        let high_rate = self.windows.values().any(IxoApp::is_high_rate_needed);
        let tick_sub = if high_rate {
            // Keep the 100ms fallback timer alongside window::frames() so IPC URL forwarding
            // (e.g. clicking links in Discord while Ixo is minimized or behind a fullscreen game
            // on Windows) still drains and ACKs within 100ms even when VSync frames pause.
            Subscription::batch([
                window::frames().map(|_| DaemonMessage::Tick),
                iced::time::every(Duration::from_millis(100)).map(|_| DaemonMessage::Tick),
            ])
        } else {
            let idle_ms = if self.windows.values().any(IxoApp::wants_medium_tick_rate) {
                100
            } else {
                1000
            };
            Subscription::batch([
                iced::time::every(Duration::from_millis(idle_ms)).map(|_| DaemonMessage::Tick),
                Subscription::run(|| {
                    iced::futures::StreamExt::map(crate::engine::frame_ready_stream(), |_| {
                        DaemonMessage::Tick
                    })
                }),
            ])
        };

        Subscription::batch([
            tick_sub,
            iced::event::listen_with(|ev, status, wid| match &ev {
                Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    store_last_cursor_pos(position.x, position.y);
                    if track_cursor_live() {
                        Some(DaemonMessage::WindowEvent(wid, ev))
                    } else {
                        None
                    }
                }
                Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left))
                | Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))
                | Event::Window(window::Event::Resized(_))
                | Event::Window(window::Event::Focused)
                | Event::Window(window::Event::Unfocused)
                | Event::Window(window::Event::CloseRequested)
                | Event::Window(window::Event::Closed)
                | Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key:
                        iced::keyboard::Key::Named(
                            iced::keyboard::key::Named::Escape
                                | iced::keyboard::key::Named::ArrowUp
                                | iced::keyboard::key::Named::ArrowDown,
                        ),
                    ..
                }) => Some(DaemonMessage::WindowEvent(wid, ev)),
                Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab),
                    modifiers,
                    ..
                }) if modifiers.control() => Some(DaemonMessage::WindowEvent(wid, ev)),
                _ if status == iced::event::Status::Ignored => {
                    Some(DaemonMessage::WindowEvent(wid, ev))
                }
                _ => None,
            }),
        ])
    }

    pub fn update(&mut self, message: DaemonMessage) -> Task<DaemonMessage> {
        match message {
            DaemonMessage::Tick => self.handle_tick(),
            DaemonMessage::WindowOpened(id) => {
                let Some(app) = self.windows.get_mut(&id) else {
                    return Task::none();
                };
                let is_secondary = !app.is_session_owner();
                let is_secondary_start = is_secondary
                    && app
                        .tabs
                        .active_tab()
                        .is_some_and(|t| t.url == "ixo://start");
                let url_input_id = app.url_input_id.clone();
                let loaded_task = app
                    .update(Message::WindowIdLoaded(Some(id)))
                    .map(move |m| DaemonMessage::Window(id, m));
                let mut tasks = vec![loaded_task];
                if is_secondary {
                    tasks.push(window::gain_focus(id));
                }
                if is_secondary_start {
                    app.url_focused = true;
                    tasks.push(iced::widget::operation::focus(url_input_id));
                }
                self.sync_global_aggregates();
                Task::batch(tasks)
            }
            DaemonMessage::WindowEvent(id, ev) => {
                match &ev {
                    Event::Window(window::Event::Focused) => {
                        self.focused_window_id = Some(id);
                        self.last_focused_window_id = Some(id);
                    }
                    Event::Window(window::Event::Unfocused) => {
                        if self.focused_window_id == Some(id) {
                            self.focused_window_id = None;
                        }
                    }
                    Event::Window(window::Event::CloseRequested | window::Event::Closed) => {
                        return self.close_window(id);
                    }
                    _ => {}
                }
                let Some(app) = self.windows.get_mut(&id) else {
                    return Task::none();
                };
                let win_task = app
                    .update(Message::GlobalEvent(ev))
                    .map(move |m| DaemonMessage::Window(id, m));
                let reqs = app.take_window_requests();
                let req_task = self.process_window_requests(id, reqs);
                self.sync_global_aggregates();
                Task::batch([win_task, req_task])
            }
            DaemonMessage::Window(id, msg) => {
                let Some(app) = self.windows.get_mut(&id) else {
                    return Task::none();
                };
                let win_task = app
                    .update(msg)
                    .map(move |m| DaemonMessage::Window(id, m));
                let reqs = app.take_window_requests();
                let req_task = self.process_window_requests(id, reqs);
                self.sync_global_aggregates();
                Task::batch([win_task, req_task])
            }
        }
    }

    fn handle_tick(&mut self) -> Task<DaemonMessage> {
        let mut tasks = Vec::new();

        // Process-wide housekeeping runs once per daemon tick across all windows.
        let direct_input_seen = crate::engine::take_direct_input_seen();
        let direct_typed = crate::engine::take_direct_typed_chars();
        let zc_fallback = crate::engine::take_zero_copy_fallback_pending();

        if self.last_capture_check.elapsed() >= Duration::from_secs(20) {
            self.last_capture_check = Instant::now();
            crate::engine::capture_idle::check_in_background();
        }
        if self.last_failed_hosts_prune.elapsed() >= Duration::from_secs(30) {
            self.last_failed_hosts_prune = Instant::now();
            crate::ui::favicon_cache::prune_failed_hosts();
        }

        crate::engine::pump_cef_burst();

        // Drain single-instance IPC once on the daemon and route to the focused (or first open)
        // window, unminimizing and focusing it immediately.
        let mut forwarded_items = Vec::new();
        if let Some(ref rx) = self.ipc_rx {
            while let Ok(fwd) = rx.try_recv() {
                forwarded_items.push(fwd);
            }
        }
        for fwd in forwarded_items {
            if let Some((app_url, app_id)) = crate::ipc::decode_app_launch_target(&fwd.target) {
                let store = crate::browser::pwa::PwaStore::load();
                let pwa = app_id
                    .as_deref()
                    .and_then(|id| store.find_by_id(id))
                    .or_else(|| store.find_for_url(&app_url))
                    .map(|installed| {
                        let mut cfg = crate::browser::pwa::PwaWindowConfig::from_installed(installed);
                        cfg.start_url = app_url.clone();
                        cfg
                    })
                    .unwrap_or_else(|| {
                        crate::browser::pwa::PwaWindowConfig::from_ad_hoc(
                            &app_url,
                            app_id.as_deref(),
                        )
                    });
                tasks.push(self.open_pwa_window(pwa));
                fwd.done();
                continue;
            }
            if let Some(target_wid) = self.ipc_browser_target_window() {
                if let Some(app) = self.windows.get_mut(&target_wid) {
                    if fwd.target != crate::ipc::FOCUS_WINDOW_SIGNAL {
                        app.open_tab_with_url(&fwd.target);
                    }
                    app.pending_focus_window = false;
                    tasks.push(window::minimize(target_wid, false));
                    tasks.push(window::gain_focus(target_wid));
                    fwd.done();
                }
            } else {
                // Only standalone PWA windows are currently open; open a normal browser window
                // for external links or focus launches so PWA windows stay clean single-app views.
                let url = if fwd.target == crate::ipc::FOCUS_WINDOW_SIGNAL {
                    "ixo://start".to_string()
                } else {
                    fwd.target.clone()
                };
                tasks.push(self.open_secondary_window(None, url, None));
                fwd.done();
            }
        }

        tasks.extend(self.drain_debug_requests());

        // Sync global foreground URLs before ticking so per-window background freezing always
        // sees every other window's visible tabs.
        self.sync_global_aggregates();

        let all_minimized =
            !self.windows.is_empty() && self.windows.values().all(|w| w.window_minimized);
        let all_unfocused_20s = !self.windows.is_empty()
            && self.windows.values().all(|w| {
                w.window_minimized
                    || w.unfocused_since
                        .is_some_and(|t| t.elapsed().as_secs() >= 20)
            });
        let allow_fg_reclaim = all_minimized || all_unfocused_20s;
        let any_live_web_across_windows = self.windows.values().any(IxoApp::has_live_webview);
        let focused_wid = self
            .focused_window_id
            .filter(|id| self.windows.contains_key(id))
            .or_else(|| {
                self.window_order
                    .iter()
                    .copied()
                    .find(|id| self.windows.get(id).is_some_and(|w| w.unfocused_since.is_none()))
            });

        let order = self.window_order.clone();
        let mut pending_reqs: Vec<(window::Id, Vec<WindowRequest>)> = Vec::new();
        for wid in order {
            if let Some(app) = self.windows.get_mut(&wid) {
                if direct_input_seen && (Some(wid) == focused_wid || focused_wid.is_none()) {
                    app.last_activity_at = Instant::now();
                }
                if direct_typed > 0 && Some(wid) == focused_wid {
                    app.apply_direct_typed_chars(direct_typed);
                }
                if let Some((_, needs_recreate)) = zc_fallback {
                    app.apply_zero_copy_fallback(needs_recreate);
                }
                let win_task =
                    app.handle_window_tick(allow_fg_reclaim, any_live_web_across_windows);
                tasks.push(win_task.map(move |m| DaemonMessage::Window(wid, m)));
                let reqs = app.take_window_requests();
                if !reqs.is_empty() {
                    pending_reqs.push((wid, reqs));
                }
            }
        }

        for (wid, reqs) in pending_reqs {
            tasks.push(self.process_window_requests(wid, reqs));
        }

        self.sync_global_aggregates();
        Task::batch(tasks)
    }

    fn drain_debug_requests(&mut self) -> Vec<Task<DaemonMessage>> {
        let mut reqs = Vec::new();
        if let Some(ref rx) = self.debug_rx {
            while let Ok(req) = rx.try_recv() {
                reqs.push(req);
            }
        }
        if reqs.is_empty() {
            return Vec::new();
        }
        let mut tasks = Vec::new();
        for req in reqs {
            if let Some(target_wid) = self.ipc_target_window() {
                if let Some(app) = self.windows.get_mut(&target_wid) {
                    tasks.push(crate::ui::debug_ipc::handlers::handle_request(
                        target_wid, app, req,
                    ));
                    let win_reqs = app.take_window_requests();
                    if !win_reqs.is_empty() {
                        tasks.push(self.process_window_requests(target_wid, win_reqs));
                    }
                } else {
                    req.reply(crate::ui::debug_ipc::DebugReply::err("no active window"));
                }
            } else {
                req.reply(crate::ui::debug_ipc::DebugReply::err("no open window"));
            }
        }
        tasks
    }

    fn ipc_target_window(&self) -> Option<window::Id> {
        select_ipc_target_window(
            self.focused_window_id,
            self.last_focused_window_id,
            &self.window_order,
            |id| self.windows.contains_key(&id),
        )
    }

    fn ipc_browser_target_window(&self) -> Option<window::Id> {
        select_ipc_target_window(
            self.focused_window_id,
            self.last_focused_window_id,
            &self.window_order,
            |id| self.windows.get(&id).is_some_and(|w| w.pwa_app.is_none()),
        )
    }

    fn open_pwa_window(
        &mut self,
        pwa: crate::browser::pwa::PwaWindowConfig,
    ) -> Task<DaemonMessage> {
        // If this PWA already has an open standalone App Window, focus and unminimize it.
        if let Some((&existing_id, _)) = self
            .windows
            .iter()
            .find(|(_, w)| w.pwa_app.as_ref().is_some_and(|p| p.app_id == pwa.app_id))
        {
            self.focused_window_id = Some(existing_id);
            self.last_focused_window_id = Some(existing_id);
            return Task::batch([
                window::minimize(existing_id, false),
                window::gain_focus(existing_id),
            ]);
        }

        let app_size = Size::new(1120.0, 760.0);
        let (new_id, open_task) = window::open(build_window_settings_for_pwa(app_size, &pwa));
        let (new_app, boot_task) =
            IxoApp::boot_app_window(new_id, pwa, (app_size.width, app_size.height));

        self.windows.insert(new_id, new_app);
        self.window_order.push(new_id);
        self.focused_window_id = Some(new_id);
        self.last_focused_window_id = Some(new_id);
        self.sync_global_aggregates();

        Task::batch([
            open_task.map(DaemonMessage::WindowOpened),
            boot_task.map(move |m| DaemonMessage::Window(new_id, m)),
        ])
    }

    fn open_secondary_window(
        &mut self,
        source_wid: Option<window::Id>,
        url: String,
        title: Option<String>,
    ) -> Task<DaemonMessage> {
        let (init_w, init_h) = source_wid
            .and_then(|wid| self.windows.get(&wid))
            .filter(|w| !w.window_maximized)
            .map(|w| {
                (
                    w.window_width.clamp(640.0, 7680.0),
                    w.window_height.clamp(420.0, 4320.0),
                )
            })
            .unwrap_or((1280.0, 820.0));

        let (new_id, open_task) =
            window::open(build_window_settings(Size::new(init_w, init_h)));
        let (new_app, boot_task) = IxoApp::boot_secondary(new_id, url, title, (init_w, init_h));

        self.windows.insert(new_id, new_app);
        self.window_order.push(new_id);
        self.focused_window_id = Some(new_id);
        self.last_focused_window_id = Some(new_id);
        self.sync_global_aggregates();

        Task::batch([
            open_task.map(DaemonMessage::WindowOpened),
            boot_task.map(move |m| DaemonMessage::Window(new_id, m)),
        ])
    }

    fn close_window(&mut self, id: window::Id) -> Task<DaemonMessage> {
        let Some(mut app) = self.windows.remove(&id) else {
            return Task::none();
        };
        self.window_order.retain(|&w| w != id);
        if self.focused_window_id == Some(id) {
            self.focused_window_id = None;
        }
        if self.last_focused_window_id == Some(id) {
            self.last_focused_window_id = self.window_order.last().copied();
        }

        let is_last_window = self.windows.is_empty();
        if is_last_window {
            crate::diag::note("Exit: last window closed");
            if app.config.privacy.clear_cookies_on_close {
                crate::engine::clear_all_cookies();
                app.site_prefs.clear_all_pwa_prompt_dismissals();
            }
            if app.config.downloads.clear_on_exit {
                app.downloads.clear_completed();
            } else {
                app.downloads.save();
            }
            if app.pwa_app.is_none() {
                app.set_session_owner(true);
                app.flush_session_save();
            }
            app.shutdown_all_webviews();
            self.primary_window_id = None;
            self.sync_global_aggregates();
            return iced::exit();
        }

        crate::diag::note("Window closed; remaining windows stay open");
        if app.is_session_owner() && app.pwa_app.is_none() {
            app.flush_session_save();
        }
        app.shutdown_all_webviews();

        if self.primary_window_id == Some(id) {
            let next_primary = self
                .window_order
                .iter()
                .copied()
                .find(|wid| self.windows.get(wid).is_some_and(|w| w.pwa_app.is_none()));
            self.primary_window_id = next_primary;
            if let Some(next_id) = next_primary {
                if let Some(next_app) = self.windows.get_mut(&next_id) {
                    next_app.set_session_owner(true);
                }
            }
        }

        self.sync_global_aggregates();
        window::close(id)
    }

    fn quit_application(&mut self) -> Task<DaemonMessage> {
        crate::diag::note("Exit: application quit requested");
        let primary_id = self
            .primary_window_id
            .filter(|id| self.windows.contains_key(id))
            .or_else(|| self.window_order.first().copied());

        if let Some(pid) = primary_id {
            if let Some(primary) = self.windows.get_mut(&pid) {
                if primary.config.privacy.clear_cookies_on_close {
                    crate::engine::clear_all_cookies();
                    primary.site_prefs.clear_all_pwa_prompt_dismissals();
                }
                if primary.config.downloads.clear_on_exit {
                    primary.downloads.clear_completed();
                } else {
                    primary.downloads.save();
                }
                if primary.pwa_app.is_none() {
                    primary.set_session_owner(true);
                    primary.flush_session_save();
                }
            }
        }

        for (_, mut app) in self.windows.drain() {
            app.shutdown_all_webviews();
        }
        self.window_order.clear();
        self.primary_window_id = None;
        self.focused_window_id = None;
        self.last_focused_window_id = None;
        self.sync_global_aggregates();
        iced::exit()
    }

    fn process_window_requests(
        &mut self,
        source_wid: window::Id,
        reqs: Vec<WindowRequest>,
    ) -> Task<DaemonMessage> {
        if reqs.is_empty() {
            return Task::none();
        }
        let mut tasks = Vec::new();
        for req in reqs {
            match req {
                WindowRequest::OpenNewWindow { url, title } => {
                    tasks.push(self.open_secondary_window(Some(source_wid), url, title));
                }
                WindowRequest::OpenAppWindow(pwa) => {
                    tasks.push(self.open_pwa_window(pwa));
                }
                WindowRequest::SyncPwaStore => {
                    let fresh = crate::browser::pwa::PwaStore::load();
                    for (&wid, app) in &mut self.windows {
                        if wid != source_wid {
                            app.pwa_store = fresh.clone();
                        }
                    }
                }
                WindowRequest::SyncSitePrefs { reset_pwa_session } => {
                    let fresh = crate::storage::SitePrefsStore::load();
                    for (&wid, app) in &mut self.windows {
                        if wid != source_wid {
                            app.site_prefs = fresh.clone();
                            if reset_pwa_session {
                                app.pwa_auto_prompted_hosts.clear();
                            }
                        }
                    }
                }
                WindowRequest::SyncFreezeOnlyMode(enabled) => {
                    for (&wid, app) in &mut self.windows {
                        if wid != source_wid {
                            app.config.performance.freeze_only_mode = enabled;
                            app.pending_confirm_freeze_only = false;
                            app.apply_performance_mode();
                        }
                    }
                }
                WindowRequest::SyncShieldState {
                    global_enabled,
                    host_override,
                } => {
                    for (&wid, app) in &mut self.windows {
                        if wid != source_wid {
                            if let Some(enabled) = global_enabled {
                                app.config.privacy.adblock_enabled = enabled;
                            }
                            let host_ref = host_override
                                .as_ref()
                                .map(|(h, en)| (h.as_str(), *en));
                            app.broadcast_shield_state_to_webviews(global_enabled, host_ref, None);
                        }
                    }
                }
                WindowRequest::CloseThisWindow => {
                    tasks.push(self.close_window(source_wid));
                    break;
                }
                WindowRequest::QuitApplication => {
                    return self.quit_application();
                }
            }
        }
        Task::batch(tasks)
    }

    fn sync_global_aggregates(&mut self) {
        crate::ui::viewport::set_open_window_count(self.windows.len());

        let mut awake_tabs = 0usize;
        let mut sleeping_tabs = 0usize;
        let mut live_panels = 0usize;
        let mut protected_worker_hosts: HashSet<String> = HashSet::new();
        for app in self.windows.values() {
            for tab in &app.tabs.tabs {
                if tab.is_sleeping() {
                    sleeping_tabs += 1;
                } else if !crate::ui::app::is_internal_page(&tab.url) && !tab.url.is_empty() {
                    awake_tabs += 1;
                    if let Some(host) = crate::filter::extract_host_lower(&tab.url) {
                        protected_worker_hosts.insert(host);
                    }
                }
            }
            live_panels += app.web_panel_views.len();
            for &wp_idx in app.web_panel_views.keys() {
                if let Some(cfg) = app.config.web_panels.get(wp_idx) {
                    if let Some(host) = crate::filter::extract_host_lower(&cfg.url) {
                        protected_worker_hosts.insert(host);
                    }
                }
            }
            if let Some(ref g) = app.glance {
                if g.closing_at.is_none() {
                    if let Some(host) = crate::filter::extract_host_lower(&g.url) {
                        protected_worker_hosts.insert(host);
                    }
                }
            }
            for rule in &app.config.performance.never_hibernate_hosts {
                let r = rule.trim().to_ascii_lowercase();
                if !r.is_empty() {
                    protected_worker_hosts.insert(r);
                }
            }
        }
        crate::engine::set_global_window_stats(crate::engine::GlobalWindowStats {
            window_count: self.windows.len(),
            awake_tabs,
            sleeping_tabs,
            live_panels,
            protected_worker_hosts,
        });

        let any_task_mgr = any_window_has_task_manager_open(self.windows.values());
        if any_task_mgr != self.last_synced_task_mgr_open {
            self.last_synced_task_mgr_open = any_task_mgr;
            crate::engine::set_task_manager_open(any_task_mgr);
        }

        let foreground = aggregate_foreground_urls(self.windows.values());
        if foreground != self.last_synced_foreground_urls {
            self.last_synced_foreground_urls = foreground.clone();
            crate::engine::set_foreground_urls(&foreground);
        }

        let want_efficiency = !self.windows.is_empty()
            && self.windows.values().all(IxoApp::wants_efficiency_mode)
            && !self.windows.values().any(IxoApp::has_audible_tab);
        if want_efficiency != self.last_synced_efficiency {
            self.last_synced_efficiency = want_efficiency;
            crate::engine::set_efficiency_mode(want_efficiency);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_window(id: window::Id, primary: bool, url: &str) -> IxoApp {
        // Boot with internal page so unit tests never touch uninitialized CEF.
        let (mut app, _) =
            IxoApp::boot_secondary(id, "ixo://start".to_string(), None, (1280.0, 820.0));
        app.set_session_owner(primary);
        app.config.general.onboarding_completed = true;
        app.config.privacy.history_mode = "never".to_string();
        if let Some(first) = app.tabs.tabs.first_mut() {
            first.url = url.to_string();
            first.title = if url == "ixo://start" {
                "New Tab".to_string()
            } else {
                url.to_string()
            };
        }
        app
    }

    #[test]
    fn ipc_target_window_prefers_focused_then_last_focused_then_first_open() {
        let w1 = window::Id::unique();
        let w2 = window::Id::unique();
        let w3 = window::Id::unique();
        let closed = window::Id::unique();
        let open: HashSet<window::Id> = [w1, w2, w3].into_iter().collect();
        let order = vec![w1, w2, w3];

        // Currently focused window wins.
        assert_eq!(
            select_ipc_target_window(Some(w2), Some(w1), &order, |id| open.contains(&id)),
            Some(w2)
        );

        // When unfocused (e.g. user switched to Discord), last focused open window wins.
        assert_eq!(
            select_ipc_target_window(None, Some(w3), &order, |id| open.contains(&id)),
            Some(w3)
        );

        // When neither focused nor last_focused is open, falls back to first open window.
        assert_eq!(
            select_ipc_target_window(Some(closed), Some(closed), &order, |id| open.contains(&id)),
            Some(w1)
        );
        assert_eq!(
            select_ipc_target_window(None, None, &order, |id| open.contains(&id)),
            Some(w1)
        );

        // Empty open set returns None.
        assert_eq!(select_ipc_target_window(Some(w1), Some(w2), &order, |_| false), None);
    }

    #[test]
    fn aggregate_foreground_urls_unions_visible_active_and_split_tabs_across_windows() {
        let w1_id = window::Id::unique();
        let w2_id = window::Id::unique();
        let w3_id = window::Id::unique();

        let mut w1 = make_test_window(w1_id, true, "https://win1-active.example/");
        let (w1_split, _) = w1.tabs.create_tab("https://win1-split.example/");
        let _ = w1.tabs.switch_to_tab(w1.tabs.tabs[0].id);
        w1.split_tab_id = Some(w1_split);

        let mut w2 = make_test_window(w2_id, false, "https://win2-active.example/");
        // Duplicate URL with hash fragment must deduplicate against win1's active URL.
        let (w2_dup, _) = w2.tabs.create_tab("https://win1-active.example/#section");
        let _ = w2.tabs.switch_to_tab(w2.tabs.tabs[0].id);
        w2.split_tab_id = Some(w2_dup);

        // Minimized window must not report foreground URLs.
        let mut w3 = make_test_window(w3_id, false, "https://minimized-win.example/");
        w3.window_minimized = true;

        let urls = aggregate_foreground_urls([&w1, &w2, &w3]);
        assert_eq!(
            urls,
            vec![
                "https://win1-active.example/".to_string(),
                "https://win1-split.example/".to_string(),
                "https://win2-active.example/".to_string(),
            ]
        );
    }

    #[test]
    fn task_manager_open_aggregates_across_windows() {
        let w1_id = window::Id::unique();
        let w2_id = window::Id::unique();
        let w1 = make_test_window(w1_id, true, "https://a.example/");
        let mut w2 = make_test_window(w2_id, false, "https://b.example/");

        assert!(!any_window_has_task_manager_open([&w1, &w2]));
        w2.set_task_mgr_open(true);
        assert!(any_window_has_task_manager_open([&w1, &w2]));
        w2.set_task_mgr_open(false);
        assert!(!any_window_has_task_manager_open([&w1, &w2]));
    }

    #[test]
    fn secondary_window_never_overwrites_primary_session_state() {
        let primary_id = window::Id::unique();
        let secondary_id = window::Id::unique();

        let mut primary = make_test_window(primary_id, true, "https://primary-1.example/");
        let _ = primary.tabs.create_tab("https://primary-2.example/");
        let mut secondary = make_test_window(secondary_id, false, "https://secondary-only.example/");

        // Primary owns session persistence; secondary does not.
        assert!(primary.is_session_owner());
        assert!(!secondary.is_session_owner());
        assert!(primary.session_state_if_owner().is_some());
        assert!(secondary.session_state_if_owner().is_none());

        // Mutating and attempting to save on secondary must NOT dirty its session.
        secondary.save_session();
        assert!(secondary.session_dirty_since.is_none());

        // Each window gets distinct globally unique tab & DevTools IDs.
        assert_ne!(primary.devtools_tab_id, secondary.devtools_tab_id);
        assert!(crate::tab::is_devtools_tab_id(primary.devtools_tab_id));
        assert!(crate::tab::is_devtools_tab_id(secondary.devtools_tab_id));
        let p_ids: HashSet<u64> = primary.tabs.tabs.iter().map(|t| t.id).collect();
        let s_ids: HashSet<u64> = secondary.tabs.tabs.iter().map(|t| t.id).collect();
        assert!(p_ids.is_disjoint(&s_ids));

        // Build a daemon with primary + secondary and close the secondary window:
        // primary must remain session owner with its 2 tabs intact.
        let mut windows = HashMap::new();
        windows.insert(primary_id, primary);
        windows.insert(secondary_id, secondary);
        let mut daemon = IxoDaemon {
            windows,
            window_order: vec![primary_id, secondary_id],
            primary_window_id: Some(primary_id),
            focused_window_id: Some(secondary_id),
            last_focused_window_id: Some(secondary_id),
            ipc_rx: None,
            debug_rx: None,
            last_synced_foreground_urls: Vec::new(),
            last_synced_task_mgr_open: false,
            last_synced_efficiency: false,
            last_capture_check: Instant::now(),
            last_failed_hosts_prune: Instant::now(),
        };

        let _ = daemon.close_window(secondary_id);
        assert_eq!(daemon.windows.len(), 1);
        assert_eq!(daemon.primary_window_id, Some(primary_id));
        let rem = daemon.windows.get(&primary_id).unwrap();
        assert!(rem.is_session_owner());
        assert_eq!(rem.tabs.tab_count(), 2);
        assert_eq!(
            rem.session_state_if_owner().unwrap().tabs.len(),
            2,
            "closing secondary window must preserve primary window session"
        );
    }

    #[test]
    fn closing_primary_promotes_remaining_window_to_session_owner() {
        let primary_id = window::Id::unique();
        let secondary_id = window::Id::unique();

        let primary = make_test_window(primary_id, true, "https://primary.example/");
        let secondary = make_test_window(secondary_id, false, "https://secondary.example/");

        let mut windows = HashMap::new();
        windows.insert(primary_id, primary);
        windows.insert(secondary_id, secondary);
        let mut daemon = IxoDaemon {
            windows,
            window_order: vec![primary_id, secondary_id],
            primary_window_id: Some(primary_id),
            focused_window_id: Some(primary_id),
            last_focused_window_id: Some(primary_id),
            ipc_rx: None,
            debug_rx: None,
            last_synced_foreground_urls: Vec::new(),
            last_synced_task_mgr_open: false,
            last_synced_efficiency: false,
            last_capture_check: Instant::now(),
            last_failed_hosts_prune: Instant::now(),
        };

        // Mark primary as non-private off-disk test safe? We avoid mutating user's disk by
        // checking ownership transfer directly with private mode disabled/enabled — set history_mode
        // to "never" so flush_session_save doesn't touch ~/.config/ixo during unit tests.
        daemon
            .windows
            .get_mut(&primary_id)
            .unwrap()
            .config
            .privacy
            .history_mode = "never".to_string();

        let _ = daemon.close_window(primary_id);
        assert_eq!(daemon.windows.len(), 1);
        assert_eq!(daemon.primary_window_id, Some(secondary_id));
        assert!(daemon.windows.get(&secondary_id).unwrap().is_session_owner());
    }

    #[test]
    fn move_tab_to_new_window_and_open_link_emit_expected_window_requests() {
        let wid = window::Id::unique();
        let mut app = make_test_window(wid, true, "ixo://start");
        app.config.privacy.history_mode = "never".to_string();

        // Single-tab window: MoveTabToNewWindow opens new window AND keeps the sole tab open.
        let sole_id = app.tabs.tabs[0].id;
        let _ = app.update(Message::MoveTabToNewWindow(sole_id));
        assert_eq!(app.tabs.tab_count(), 1);
        assert_eq!(
            app.take_window_requests(),
            vec![WindowRequest::OpenNewWindow {
                url: "ixo://start".to_string(),
                title: Some("New Tab".to_string()),
            }]
        );

        // Multi-tab window: MoveTabToNewWindow opens new window AND removes the tab from source.
        let (second_id, _) = app.tabs.create_tab("ixo://settings");
        if let Some(t) = app.tabs.get_tab_mut(second_id) {
            t.title = "Settings".to_string();
        }
        assert_eq!(app.tabs.tab_count(), 2);
        let _ = app.update(Message::MoveTabToNewWindow(second_id));
        assert_eq!(app.tabs.tab_count(), 1);
        assert!(app.tabs.get_tab(second_id).is_none());
        assert_eq!(
            app.take_window_requests(),
            vec![WindowRequest::OpenNewWindow {
                url: "ixo://settings".to_string(),
                title: Some("Settings".to_string()),
            }]
        );

        // OpenLinkInNewWindow and NewWindow emit OpenNewWindow requests cleanly.
        let _ = app.update(Message::OpenLinkInNewWindow("https://rust-lang.org".to_string()));
        let _ = app.update(Message::NewWindow);
        assert_eq!(
            app.take_window_requests(),
            vec![
                WindowRequest::OpenNewWindow {
                    url: "https://rust-lang.org".to_string(),
                    title: None,
                },
                WindowRequest::OpenNewWindow {
                    url: "ixo://start".to_string(),
                    title: None,
                },
            ]
        );
    }

    #[test]
    fn eco_popover_freeze_only_requires_confirmation_and_settings_applies_directly() {
        let w1_id = window::Id::unique();
        let w2_id = window::Id::unique();
        let mut app = make_test_window(w1_id, true, "ixo://start");
        let mut other = make_test_window(w2_id, false, "ixo://start");
        app.config.performance.freeze_only_mode = false;
        app.config.performance.hibernate_after_minutes = 5;
        app.apply_performance_mode();
        other.config.performance.freeze_only_mode = false;
        other.config.performance.hibernate_after_minutes = 5;
        other.apply_performance_mode();
        assert_eq!(app.effective_hibernate_after_minutes(), 5);
        assert!(!app.tabs.freeze_only_mode);

        // Eco popover click ON -> opens warning modal, does NOT enable yet.
        app.eco_popover_open = true;
        let _ = app.update(Message::RequestEnableFreezeOnlyMode);
        assert!(!app.eco_popover_open);
        assert!(app.pending_confirm_freeze_only);
        assert!(!app.config.performance.freeze_only_mode);

        // Cancel keeps OFF.
        let _ = app.update(Message::DismissConfirmFreezeOnlyMode);
        assert!(!app.pending_confirm_freeze_only);
        assert!(!app.config.performance.freeze_only_mode);

        // Confirm enables immediately (60m auto-sleep, skips max_active_tabs) & syncs across windows.
        let _ = app.update(Message::RequestEnableFreezeOnlyMode);
        let _ = app.update(Message::ConfirmEnableFreezeOnlyMode);
        assert!(!app.pending_confirm_freeze_only);
        assert!(app.config.performance.freeze_only_mode);
        assert!(app.tabs.freeze_only_mode);
        assert_eq!(app.effective_hibernate_after_minutes(), 60);
        let enable_reqs = app.take_window_requests();
        assert_eq!(enable_reqs, vec![WindowRequest::SyncFreezeOnlyMode(true)]);

        // Daemon propagates SyncFreezeOnlyMode(true) to all other open windows.
        let mut windows = HashMap::new();
        windows.insert(w1_id, app);
        windows.insert(w2_id, other);
        let mut daemon = IxoDaemon {
            windows,
            window_order: vec![w1_id, w2_id],
            primary_window_id: Some(w1_id),
            focused_window_id: Some(w1_id),
            last_focused_window_id: Some(w1_id),
            ipc_rx: None,
            debug_rx: None,
            last_synced_foreground_urls: Vec::new(),
            last_synced_task_mgr_open: false,
            last_synced_efficiency: false,
            last_capture_check: Instant::now(),
            last_failed_hosts_prune: Instant::now(),
        };
        let _ = daemon.process_window_requests(w1_id, enable_reqs);
        let synced = daemon.windows.get(&w2_id).unwrap();
        assert!(synced.config.performance.freeze_only_mode);
        assert!(synced.tabs.freeze_only_mode);
        assert_eq!(synced.effective_hibernate_after_minutes(), 60);

        // Turning OFF applies immediately without confirmation modal & syncs OFF to other windows.
        let _ = daemon
            .windows
            .get_mut(&w1_id)
            .unwrap()
            .update(Message::SettingFreezeOnlyMode(false));
        let disable_reqs = daemon.windows.get_mut(&w1_id).unwrap().take_window_requests();
        assert_eq!(disable_reqs, vec![WindowRequest::SyncFreezeOnlyMode(false)]);
        let _ = daemon.process_window_requests(w1_id, disable_reqs);
        for wid in [w1_id, w2_id] {
            let win = daemon.windows.get(&wid).unwrap();
            assert!(!win.config.performance.freeze_only_mode);
            assert!(!win.tabs.freeze_only_mode);
            assert_eq!(win.effective_hibernate_after_minutes(), 5);
        }
    }
}

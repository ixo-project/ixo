use std::time::Instant;

use iced::{window, Event, Task};

use crate::config::{SidebarMode, TabLayout};
use crate::ui::app::{
    format_display_url, is_internal_page, last_cursor_pos, make_tab_thumbnail, ActiveDrawer,
    Message, IxoApp, SIDEBAR_COMPACT_W,
};

impl IxoApp {
    pub(super) fn try_update_events(&mut self, message: Message) -> Result<Task<Message>, Message> {
        match message {
            Message::Tick => Ok(self.handle_tick()),
            Message::GlobalEvent(ev) => Ok(self.handle_global_event(ev)),
            other => Err(other),
        }
    }

    fn handle_tick(&mut self) -> Task<Message> {
                if crate::engine::take_direct_input_seen() {
                    self.last_activity_at = Instant::now();
                }
                {
                    // Every 20 s, close Chromium's camera/screen capture service if no tab uses it.
                    static NEXT_CAPTURE_CHECK: std::sync::Mutex<Option<Instant>> =
                        std::sync::Mutex::new(None);
                    if let Ok(mut next) = NEXT_CAPTURE_CHECK.lock() {
                        let now = Instant::now();
                        if next.is_none_or(|t| now >= t) {
                            *next = Some(now + std::time::Duration::from_secs(20));
                            crate::engine::capture_idle::check_in_background();
                        }
                    }
                }
                {
                    // First ticks of the window's event loop, so the run log shows it ran.
                    static TICKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                    let n = TICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if n == 0 || n == 50 {
                        crate::diag::note(&format!(
                            "Window running (tick {n}, {} tabs)",
                            self.tabs.tab_count()
                        ));
                    }
                }
                crate::engine::pump_cef_burst();
                if let Some(ref g) = self.glance {
                    if let Some(closed_at) = g.closing_at {
                        if closed_at.elapsed().as_millis() >= 160 {
                            self.finalize_close_glance();
                        }
                    }
                }
                self.drain_engine_events();
                if self.update_apply_when_ready
                    && matches!(
                        self.update_status,
                        crate::browser::updater::UpdateStatus::Ready(_)
                    )
                {
                    self.update_apply_when_ready = false;
                    return Task::done(Message::UpdaterApplyNow);
                }
                self.tick_sidebar_anim();
                self.tick_workspace_slide();

                // Debounced session persistence: flush 3s after the last session mutation.
                if self
                    .session_dirty_since
                    .is_some_and(|t| t.elapsed().as_secs() >= crate::ui::app::SESSION_SAVE_DEBOUNCE_SECS)
                {
                    self.flush_session_save();
                }

                // Auto-close hidden DevTools after the 180s grace window to free renderer RAM.
                self.maybe_auto_close_hidden_devtools(Instant::now());

                // Pick up the newest completed off-thread process-tree memory sample.
                let sampled = crate::engine::latest_process_tree_memory_bytes();
                if sampled > 0 {
                    self.cached_process_ram_bytes = sampled;
                }

                // Poll /proc memory every 4s ONLY while Eco popover or Task Manager is open;
                // back off to every 30s when closed (still fresh for the 60-90s auto-reclaim check).
                let mem_monitor_open = self.eco_popover_open
                    || self.task_mgr_open
                    || self
                        .tabs
                        .active_tab()
                        .is_some_and(|t| t.url == "ixo://task-manager");
                let mem_poll_secs: u64 = if mem_monitor_open { 4 } else { 30 };
                if self.last_mem_poll.elapsed().as_secs() >= mem_poll_secs
                    && self.last_activity_at.elapsed().as_millis() >= 600
                {
                    self.last_mem_poll = Instant::now();
                    crate::engine::request_process_tree_memory_refresh();
                    for tab in self.tabs.tabs.iter_mut() {
                        tab.mem_bytes = crate::engine::tab_js_heap(&tab.url);
                    }
                }

                // Run favicon housekeeping every 4s (never during active scroll/input bursts),
                // touching disk ONLY for tabs/shortcuts/bookmarks missing an in-memory handle.
                if self.last_favicon_poll.elapsed().as_secs() >= 4
                    && self.last_activity_at.elapsed().as_millis() >= 600
                {
                    self.last_favicon_poll = Instant::now();
                    let missing: Vec<String> = self
                        .tabs
                        .tabs
                        .iter()
                        .map(|t| t.url.as_str())
                        .chain(self.config.shortcuts.iter().map(|s| s.url.as_str()))
                        .chain(
                            self.config
                                .search
                                .engines
                                .iter()
                                .map(|e| e.url_template.as_str()),
                        )
                        .chain(self.config.web_panels.iter().map(|w| w.url.as_str()))
                        .chain(
                            self.bookmarks
                                .entries
                                .iter()
                                .filter(|b| b.folder == "Bookmarks Toolbar" && !b.is_separator())
                                .map(|b| b.url.as_str()),
                        )
                        .filter(|u| !self.favicons.has_handle(u))
                        .map(str::to_string)
                        .collect();
                    for u in missing {
                        self.favicons.reload_if_cached(&u);
                    }
                    if self.favicons.len() > crate::ui::favicon_cache::MAX_FAVICON_HANDLES {
                        self.prune_favicon_handles();
                    }
                }
                if self.last_idle_hibernate_check.elapsed().as_secs() >= 15 {
                    self.last_idle_hibernate_check = Instant::now();
                    // Stage 1: Freeze eligible hidden tabs (>=75s) & Web Panels (>=120s) with 0 reload.
                    self.freeze_eligible_background_tabs();
                    self.freeze_eligible_web_panels();
                    // Stage 2: Put long-idle tabs to sleep (0 MB RAM).
                    let eco = self.effective_eco_mode();
                    let mins = if eco {
                        if self.config.performance.hibernate_after_minutes == 0 {
                            2
                        } else {
                            self.config.performance.hibernate_after_minutes.min(2)
                        }
                    } else {
                        self.config.performance.hibernate_after_minutes
                    };
                    if mins > 0 {
                        let hibernated = self.tabs.hibernate_idle_older_than(
                            mins,
                            self.split_tab_id,
                            self.config.performance.keep_audio_awake,
                            self.config.performance.keep_pinned_awake,
                        );
                        self.handle_hibernated_tabs(&hibernated);
                    }
                }
                if let Some(started) = self.whats_new_anim {
                    if started.elapsed().as_millis() >= 440 {
                        self.whats_new_anim = None;
                    }
                }
                if self.last_battery_check.elapsed().as_secs() >= 30 {
                    self.last_battery_check = Instant::now();
                    crate::ui::favicon_cache::prune_failed_hosts();
                    let batt = crate::engine::is_on_battery_power();
                    if batt != self.on_battery {
                        self.on_battery = batt;
                        self.apply_performance_mode();
                    }
                }
                if self.config.general.auto_check_updates
                    && self.last_update_check.elapsed().as_secs()
                        >= crate::browser::updater::background_check_interval_secs(
                            self.update_check_failures,
                        )
                    && matches!(
                        self.update_status,
                        crate::browser::updater::UpdateStatus::Idle
                            | crate::browser::updater::UpdateStatus::UpToDate { .. }
                            | crate::browser::updater::UpdateStatus::Error(_)
                    )
                {
                    self.last_update_check = Instant::now();
                    crate::browser::updater::spawn_check_thread(
                        self.config.general.auto_download_updates,
                        std::time::Duration::ZERO,
                        self.updater_tx.clone(),
                    );
                }
                // One-shot startup working-set trim (~2 s after launch) strictly when Ixo opens
                // onto Startpage / internal UI with zero live webviews. If session restore opened
                // directly into a web page, skip so active page loading never page-faults.
                if !self.startup_trim_done
                    && self.started_at.elapsed() >= std::time::Duration::from_secs(2)
                {
                    self.startup_trim_done = true;
                    let has_live_web = self.tabs.tabs.iter().any(|t| t.webview.is_some())
                        || !self.web_panel_views.is_empty()
                        || self.glance.is_some();
                    if !has_live_web {
                        let _ = std::thread::Builder::new()
                            .name("ixo-startup-trim".to_string())
                            .spawn(|| {
                                crate::engine::trim_os_working_sets();
                            });
                    }
                }
                // Promptly reclaim RAM ~8s after minimizing (debounced to at most once every 30s)
                // so switching away to heavy apps or games frees memory quickly.
                if self.window_minimized
                    && !self.minimized_reclaim_triggered
                    && self
                        .minimized_since
                        .is_some_and(|t| t.elapsed().as_secs() >= 8)
                    && self.last_auto_reclaim.elapsed().as_secs() >= 30
                {
                    self.minimized_reclaim_triggered = true;
                    self.spawn_background_memory_reclaim(true);
                }

                // Automatic, notification-safe memory reclaim: gently flushes stale decoded
                // image/GPU caches & compacts background V8 heaps during idle moments so heavy
                // SPAs stay lean without manual "Free RAM Now" clicks and without disconnecting
                // WebSockets or missing notifications.
                let is_quiet = self.window_minimized
                    || self.unfocused_since.is_some()
                    || self.effective_eco_mode();
                let reclaim_interval_secs = if is_quiet { 60 } else { 90 };
                let reclaim_threshold_bytes = if is_quiet {
                    420 * 1024 * 1024
                } else {
                    600 * 1024 * 1024
                };
                if self.last_auto_reclaim.elapsed().as_secs() >= reclaim_interval_secs
                    && (self.window_minimized || self.last_activity_at.elapsed().as_secs() >= 12)
                    && self.cached_process_ram_bytes >= reclaim_threshold_bytes
                {
                    let include_fg = self.window_minimized
                        || self
                            .unfocused_since
                            .map(|t| t.elapsed().as_secs() >= 20)
                            .unwrap_or(false);
                    self.spawn_background_memory_reclaim(include_fg);
                }

                if let Some(fs) = self.pending_fullscreen_mode.take() {
                    if let Some(wid) = self.window_id {
                        return window::set_mode(
                            wid,
                            if fs {
                                window::Mode::Fullscreen
                            } else {
                                window::Mode::Windowed
                            },
                        );
                    }
                }

                if self.pending_focus_window {
                    if let Some(wid) = self.window_id {
                        self.pending_focus_window = false;
                        return Task::batch([window::minimize(wid, false), window::gain_focus(wid)]);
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
                // Poll minimized state on a 2s wall-clock interval (and skip when actively scrolling)
                // instead of every 10 ticks, which caused 14+ Wayland roundtrips/sec at 144Hz.
                if self.last_minimized_poll.elapsed().as_secs() >= 2
                    && self.last_activity_at.elapsed().as_millis() >= 800
                {
                    self.last_minimized_poll = Instant::now();
                    self.update_efficiency();
                    return self.query_window_minimized();
                }
                Task::none()
    }

    fn handle_global_event(&mut self, ev: Event) -> Task<Message> {
                self.last_activity_at = Instant::now();
                if let Event::Window(window::Event::Focused | window::Event::Unfocused) = ev {
                    let focused = matches!(ev, Event::Window(window::Event::Focused));
                    if focused
                        && !matches!(
                            self.update_status,
                            crate::browser::updater::UpdateStatus::Ready(_)
                                | crate::browser::updater::UpdateStatus::Applying { .. }
                        )
                    {
                        crate::browser::updater::spawn_pacman_disk_check(self.updater_tx.clone());
                    }
                    let active = self.tabs.active_tab().and_then(|t| t.webview.as_ref());
                    let split = self
                        .split_tab_id
                        .and_then(|sid| self.tabs.get_tab(sid))
                        .and_then(|t| t.webview.as_ref());
                    for wv in active.into_iter().chain(split) {
                        wv.set_window_focus(focused);
                    }
                    if !focused {
                        self.clear_tab_hover();
                        self.web_drag_preview = None;
                    }
                    self.unfocused_since = if focused { None } else { Some(Instant::now()) };
                    if focused && self.window_minimized {
                        self.set_window_minimized(false);
                        self.sync_viewport_after_layout_change();
                    }
                    self.update_efficiency();
                    self.apply_performance_mode();
                    if focused {
                        let active = self.tabs.active_tab().and_then(|t| t.webview.as_ref());
                        let split = self
                            .split_tab_id
                            .and_then(|sid| self.tabs.get_tab(sid))
                            .and_then(|t| t.webview.as_ref());
                        for wv in active.into_iter().chain(split) {
                            wv.invalidate_view();
                        }
                    }
                    return Task::none();
                }
                if let Event::Window(window::Event::CloseRequested) = ev {
                    crate::diag::note("Exit: the window was closed");
                    if self.config.privacy.clear_cookies_on_close {
                        crate::engine::clear_all_cookies();
                    }
                    if self.config.downloads.clear_on_exit {
                        self.downloads.clear_completed();
                    } else {
                        self.downloads.save();
                    }
                    self.flush_session_save();
                    return iced::exit();
                }
                if let Event::Window(window::Event::Resized(sz)) = ev {
                    if sz.width < 1.0 || sz.height < 1.0 {
                        // Windows reports a minimized window as 0x0. Keep the last real size:
                        // laying out for 0x0 squeezed every page to 200x160, and the page stayed
                        // squeezed into a corner after restoring until the 2 s minimized poll
                        // noticed the window was back. Treat it as minimized right away instead.
                        self.set_window_minimized(true);
                        return Task::none();
                    }
                    self.window_width = sz.width;
                    self.window_height = sz.height;
                    if self.window_minimized {
                        // A real size after minimizing means the window is back: show the tabs
                        // now instead of waiting for the minimized poll.
                        self.set_window_minimized(false);
                    }
                    if self.sidebar_anim.is_none() && self.drawer_anim.is_none() {
                        self.sync_viewport_after_layout_change();
                    }
                    self.save_session();
                    if let Some(wid) = self.window_id {
                        return window::is_maximized(wid).map(Message::WindowMaximized);
                    }
                    return Task::none();
                } else if let Event::Mouse(iced::mouse::Event::CursorLeft) = ev {
                    self.clear_tab_hover();
                    return Task::none();
                } else if let Event::Mouse(iced::mouse::Event::CursorMoved { position }) = ev {
                    self.cursor_pos = (position.x, position.y);
                    if self.hovered_tab.is_some() {
                        let in_strip = self.is_pos_in_tab_strip(position.x, position.y);
                        let moved_off_tab = self.hovered_tab_anchor.is_some_and(|(ax, ay)| {
                            if self.config.tabs.tab_layout == TabLayout::Horizontal {
                                (position.x - ax).abs() > 260.0
                            } else {
                                (position.y - ay).abs() > 46.0
                            }
                        });
                        if !in_strip || moved_off_tab {
                            self.clear_tab_hover();
                        }
                    }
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
                    if self.resizing_web_panel {
                        let raw_w = if self.config.sidebar.position_right {
                            self.window_width - self.sidebar_width - position.x
                        } else {
                            position.x - self.sidebar_width
                        };
                        let max_w = (self.window_width * 0.75).max(460.0);
                        let clamped = raw_w.clamp(320.0, max_w);
                        self.drawer_width = clamped;
                        self.config.web_panel_width = clamped;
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
                                self.clear_tab_hover();
                                self.drag_thumb = self
                                    .tabs
                                    .get_tab(drag_tid)
                                    .and_then(|t| t.webview.as_ref())
                                    .and_then(|wv| make_tab_thumbnail(&wv.frame_buffer()))
                                    .or_else(|| self.hover_thumbs.get(&drag_tid).cloned());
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
                                let active_ws = self.tabs.active_workspace_id.clone();
                                let ws_pinned_cnt = self
                                    .tabs
                                    .tabs
                                    .iter()
                                    .filter(|t| t.workspace_id == active_ws && t.is_pinned)
                                    .count();
                                let ws_reg_cnt = self
                                    .tabs
                                    .tabs
                                    .iter()
                                    .filter(|t| t.workspace_id == active_ws && !t.is_pinned)
                                    .count();

                                if is_horizontal {
                                    let (pin_x, pin_stride, reg_x, reg_stride) =
                                        self.horiz_tab_metrics();
                                    let div_x = reg_x - 6.0;
                                    let mut crossed = false;
                                    // Drag regular tab left across divider to pin (only when >= 1 pinned tab already exists)
                                    if !drag_is_pinned && ws_pinned_cnt >= 1 && position.x < div_x - 4.0 {
                                        let target_pin = (((position.x - pin_x) / pin_stride)
                                            .floor() as isize)
                                            .clamp(0, ws_pinned_cnt as isize)
                                            as usize;
                                        if self.tabs.set_tab_pinned_and_move(
                                            drag_tid,
                                            true,
                                            target_pin,
                                        ) {
                                            self.save_session();
                                            crossed = true;
                                        }
                                    } else if drag_is_pinned && position.x > div_x + 6.0 {
                                        // Drag pinned tab right across divider to unpin
                                        let target_reg = (((position.x - reg_x) / reg_stride)
                                            .floor() as isize)
                                            .clamp(0, ws_reg_cnt as isize)
                                            as usize;
                                        if self.tabs.set_tab_pinned_and_move(
                                            drag_tid,
                                            false,
                                            target_reg,
                                        ) {
                                            self.enforce_tab_hibernation_limit();
                                            self.save_session();
                                            crossed = true;
                                        }
                                    }
                                    if !crossed {
                                        let group_len = if drag_is_pinned {
                                            ws_pinned_cnt
                                        } else {
                                            ws_reg_cnt
                                        };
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
                                    }
                                } else if sb_w >= 1.0 {
                                    let (reg_y, _, row_stride, pin_y) = self.vertical_tab_metrics();
                                    let is_compact = sb_w < 110.0;
                                    let div_y = reg_y - 9.0;
                                    let mut crossed = false;
                                    // Drag regular tab up past the pinned divider line (only when >= 1 pinned tab already exists)
                                    if !drag_is_pinned && ws_pinned_cnt >= 1 && position.y < div_y - 2.0 {
                                        let target_pin = if is_compact {
                                            (((position.y - pin_y) / 38.0).floor() as isize)
                                                .clamp(0, ws_pinned_cnt as isize)
                                                as usize
                                        } else {
                                            let next_cnt = ws_pinned_cnt + 1;
                                            let pin_start_x = if self.config.sidebar.position_right {
                                                self.window_width - sb_w + 8.0
                                            } else {
                                                8.0
                                            };
                                            let pin_slot_w = ((sb_w - 16.0
                                                - 6.0 * (next_cnt.saturating_sub(1) as f32))
                                                / (next_cnt as f32))
                                                .max(24.0)
                                                + 6.0;
                                            (((position.x - pin_start_x) / pin_slot_w).floor()
                                                as isize)
                                                .clamp(0, ws_pinned_cnt as isize)
                                                as usize
                                        };
                                        if self.tabs.set_tab_pinned_and_move(
                                            drag_tid,
                                            true,
                                            target_pin,
                                        ) {
                                            self.save_session();
                                            crossed = true;
                                        }
                                    } else if drag_is_pinned && position.y > div_y + 6.0 {
                                        // Drag pinned tab down past the divider line to unpin
                                        let target_reg = (((position.y - reg_y) / row_stride)
                                            .floor() as isize)
                                            .clamp(0, ws_reg_cnt as isize)
                                            as usize;
                                        if self.tabs.set_tab_pinned_and_move(
                                            drag_tid,
                                            false,
                                            target_reg,
                                        ) {
                                            self.enforce_tab_hibernation_limit();
                                            self.save_session();
                                            crossed = true;
                                        }
                                    }
                                    if !crossed {
                                        let group_len = if drag_is_pinned {
                                            ws_pinned_cnt
                                        } else {
                                            ws_reg_cnt
                                        };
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
                    }
                    return Task::none();
                } else if let Event::Mouse(iced::mouse::Event::ButtonReleased(
                    iced::mouse::Button::Left,
                )) = ev
                {
                    self.mouse_buttons_mask &= !(1 << 4);
                    self.web_drag_preview = None;
                    if self.resizing_devtools {
                        self.resizing_devtools = false;
                        let _ = self.config.save();
                        self.sync_viewport_after_layout_change();
                        return Task::none();
                    }
                    if self.resizing_web_panel {
                        self.resizing_web_panel = false;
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
                                self.sync_tab_visibility();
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
                    if !in_tab_strip {
                        self.clear_tab_hover();
                    }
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
                                iced::widget::operation::focus(self.url_input_id.clone()),
                                iced::widget::operation::select_all(self.url_input_id.clone()),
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
                    text,
                    ..
                }) = ev
                {
                    if self.hovered_tab.is_some() {
                        self.clear_tab_hover();
                    }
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
                        if modifiers.shift() && !modifiers.control() && !modifiers.alt() {
                            if self.task_mgr_open {
                                return self.update(Message::CloseTaskManager);
                            } else {
                                return self.update(Message::OpenTaskManager);
                            }
                        }
                        if self.web_fullscreen {
                            if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                                wv.exit_fullscreen();
                            }
                            return Task::none();
                        }
                        if self.task_mgr_ctx_menu.is_some() {
                            self.task_mgr_ctx_menu = None;
                            return Task::none();
                        }
                        if self.task_mgr_open {
                            return self.update(Message::CloseTaskManager);
                        }
                        if self.find_bar_open {
                            return self.update(Message::CloseFindBar);
                        }
                        if self.container_modal_open {
                            self.container_modal_open = false;
                            return Task::none();
                        }
                        if self.glance.is_some() {
                            self.close_glance();
                            return Task::none();
                        }
                        if self.url_focused {
                            if self.url_selected_all {
                                self.url_selected_all = false;
                                return iced::widget::operation::move_cursor_to_end(self.url_input_id.clone());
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
                                return iced::widget::operation::focus(iced::widget::Id::new("__ixo_unfocus__"));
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
                        self.workspace_modal_open = false;
                        self.workspace_popover_open = false;
                        self.workspace_menu_open = false;
                        self.workspace_all_modal_open = false;
                        self.eco_popover_open = false;
                        self.cmd_palette_open = false;
                        return Task::none();
                    }

                    if self.cmd_palette_open {
                        match key {
                            iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowUp) => {
                                return self.update(Message::CommandPaletteMove(-1));
                            }
                            iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowDown) => {
                                return self.update(Message::CommandPaletteMove(1));
                            }
                            _ => {}
                        }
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

                    if modifiers.command() && modifiers.shift() && !modifiers.alt() {
                        use iced::keyboard::key::{Code, Physical};
                        match physical_key {
                            Physical::Code(Code::KeyB) => return self.update(Message::ToggleTabLayout),
                            Physical::Code(Code::KeyS) => return self.update(Message::ToggleSplitView),
                            Physical::Code(Code::KeyO) => {
                                return self.update(Message::ToggleBookmarksDrawer)
                            }
                            Physical::Code(Code::KeyH) => {
                                return self.update(Message::OpenInternalPage(
                                    "ixo://history".to_string(),
                                ))
                            }
                            Physical::Code(Code::KeyI) => return self.update(Message::ToggleDevTools),
                            Physical::Code(Code::KeyM) => {
                                return self.update(Message::ToggleResponsiveMode)
                            }
                            Physical::Code(Code::KeyN) => {
                                return self.update(Message::NewPrivateWindow)
                            }
                            Physical::Code(Code::KeyT) => {
                                return self.update(Message::ReopenClosedTab)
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
                    } else if modifiers.command() && modifiers.alt() {
                        if let iced::keyboard::Key::Character(ref c) = key {
                            if c == "s" || c == "S" {
                                return self.update(Message::ToggleSidebarSide);
                            }
                        }
                    } else if modifiers.command() && !modifiers.alt() {
                        if let iced::keyboard::Key::Character(ref c) = key {
                            match c.as_str() {
                                // macOS: Cmd+[ / Cmd+] for Back/Forward, since Option+Arrow
                                // is word navigation in text fields there.
                                "[" if cfg!(target_os = "macos") => {
                                    if let Some(tid) = self.tabs.active_tab_id {
                                        self.tabs.clear_tab_active_work(tid);
                                    }
                                    if let Some(wv) =
                                        self.tabs.active_tab().and_then(|t| t.webview.as_ref())
                                    {
                                        wv.go_back();
                                    }
                                    return Task::none();
                                }
                                "]" if cfg!(target_os = "macos") => {
                                    if let Some(tid) = self.tabs.active_tab_id {
                                        self.tabs.clear_tab_active_work(tid);
                                    }
                                    if let Some(wv) =
                                        self.tabs.active_tab().and_then(|t| t.webview.as_ref())
                                    {
                                        wv.go_forward();
                                    }
                                    return Task::none();
                                }
                                "t" | "T" => {
                                    return self.update(Message::NewTab);
                                }
                                "w" | "W" => {
                                    if let Some(id) = self.tabs.active_tab_id {
                                        let is_pinned = self
                                            .tabs
                                            .get_tab(id)
                                            .map(|t| t.is_pinned)
                                            .unwrap_or(false);
                                        if !is_pinned {
                                            return self.update(Message::CloseTab(id));
                                        }
                                    }
                                }
                                "l" | "L" => {
                                    self.viewport_focused = false;
                                    self.split_focused = false;
                                    self.url_focused = true;
                                    return iced::widget::operation::focus(self.url_input_id.clone());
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
                                        "ixo://downloads".to_string(),
                                    ));
                                }
                                "b" | "B" => {
                                    return self.update(Message::ToggleSidebar);
                                }
                                "r" | "R" => {
                                    if let Some(tid) = self.tabs.active_tab_id {
                                        self.tabs.clear_tab_active_work(tid);
                                    }
                                    if let Some(wv) =
                                        self.tabs.active_tab().and_then(|t| t.webview.as_ref())
                                    {
                                        wv.reload();
                                    }
                                }
                                "f" | "F" => {
                                    return self.update(Message::OpenFindBar);
                                }
                                "k" | "K" => {
                                    return self.update(Message::OpenCommandPalette);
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
                                        "ixo://settings".to_string(),
                                    ));
                                }
                                "q" | "Q" => {
                                    return self.update(Message::CloseWindow);
                                }
                                _ => {}
                            }
                        }
                        if let Some(idx) = digit_key_index(&key, &physical_key) {
                            return self.update(Message::SwitchWorkspaceByIndex(idx));
                        }
                    } else if modifiers.alt() && !modifiers.control() && !modifiers.logo() {
                        // AltGr arrives as Ctrl+Alt on Windows, so it never reaches this branch.
                        if let Some(idx) = digit_key_index(&key, &physical_key) {
                            let ws_ids = self.tabs.active_workspace_tab_ids();
                            let target = if idx == 8 {
                                ws_ids.last().copied()
                            } else {
                                ws_ids.get(idx).copied()
                            };
                            if let Some(tid) = target {
                                return self.update(Message::SwitchTab(tid));
                            }
                        }
                        match key {
                            iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowLeft)
                                if !cfg!(target_os = "macos") =>
                            {
                                if let Some(tid) = self.tabs.active_tab_id {
                                    self.tabs.clear_tab_active_work(tid);
                                }
                                if let Some(wv) =
                                    self.tabs.active_tab().and_then(|t| t.webview.as_ref())
                                {
                                    wv.go_back();
                                }
                            }
                            iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowRight)
                                if !cfg!(target_os = "macos") =>
                            {
                                if let Some(tid) = self.tabs.active_tab_id {
                                    self.tabs.clear_tab_active_work(tid);
                                }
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
                        if let Some(tid) = self.tabs.active_tab_id {
                            self.tabs.clear_tab_active_work(tid);
                        }
                        if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                            wv.reload();
                        }
                    } else if !modifiers.control()
                        && !modifiers.alt()
                        && !modifiers.logo()
                        && (self.viewport_focused || self.split_focused)
                        && !self.web_panel_focused
                        && self.glance.is_none()
                        && !self.url_focused
                        && !self.find_bar_open
                        && !self.cmd_palette_open
                    {
                        let is_typing = text
                            .as_ref()
                            .is_some_and(|t| t.chars().any(|c| !c.is_control()))
                            || matches!(
                                key,
                                iced::keyboard::Key::Named(
                                    iced::keyboard::key::Named::Backspace
                                        | iced::keyboard::key::Named::Enter
                                )
                            );
                        if is_typing {
                            let target_tid = if self.split_focused {
                                self.split_tab_id
                            } else {
                                self.tabs.active_tab_id
                            };
                            if let Some(tid) = target_tid {
                                if self
                                    .tabs
                                    .get_tab(tid)
                                    .is_some_and(|t| !is_internal_page(&t.url))
                                {
                                    self.tabs.note_tab_typed_char(tid);
                                }
                            }
                        }
                    }
                }
            Task::none()
    }
}

fn digit_key_index(
    key: &iced::keyboard::Key,
    physical: &iced::keyboard::key::Physical,
) -> Option<usize> {
    use iced::keyboard::key::{Code, Physical};
    if let Physical::Code(code) = physical {
        let idx = match code {
            Code::Digit1 => Some(0),
            Code::Digit2 => Some(1),
            Code::Digit3 => Some(2),
            Code::Digit4 => Some(3),
            Code::Digit5 => Some(4),
            Code::Digit6 => Some(5),
            Code::Digit7 => Some(6),
            Code::Digit8 => Some(7),
            Code::Digit9 => Some(8),
            _ => None,
        };
        if idx.is_some() {
            return idx;
        }
    }
    if let iced::keyboard::Key::Character(ref c) = key {
        match c.as_str() {
            "1" => Some(0),
            "2" => Some(1),
            "3" => Some(2),
            "4" => Some(3),
            "5" => Some(4),
            "6" => Some(5),
            "7" => Some(6),
            "8" => Some(7),
            "9" => Some(8),
            _ => None,
        }
    } else {
        None
    }
}

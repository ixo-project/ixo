use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::tab_item::{default_workspace_id, default_workspaces, Tab, TabState, Workspace};

static GLOBAL_NEXT_TAB_ID: AtomicU64 = AtomicU64::new(1);

/// High ID range reserved exclusively for built-in F12 DevTools frontend views (`devtools://`)
/// so CEF skips web-page document script injection while giving every open window a globally
/// unique, collision-free DevTools GPU / CEF tab ID.
pub const DEVTOOLS_TAB_ID_BASE: u64 = 1u64 << 62;
static GLOBAL_NEXT_DEVTOOLS_TAB_ID: AtomicU64 = AtomicU64::new(DEVTOOLS_TAB_ID_BASE);

/// Allocates a process-global unique tab ID (starting at 1) shared across all open windows,
/// Glance previews, and Web Panels so GPU textures, CEF registrations, and adblock counters
/// never collide across windows.
pub fn allocate_global_tab_id() -> u64 {
    GLOBAL_NEXT_TAB_ID.fetch_add(1, Ordering::Relaxed)
}

/// Allocates a process-global unique DevTools frontend tab ID for a window.
pub fn allocate_global_devtools_tab_id() -> u64 {
    GLOBAL_NEXT_DEVTOOLS_TAB_ID.fetch_add(1, Ordering::Relaxed)
}

/// Returns `true` if `tab_id` belongs to a built-in DevTools frontend view.
pub fn is_devtools_tab_id(tab_id: u64) -> bool {
    tab_id >= DEVTOOLS_TAB_ID_BASE
}

pub const ACTIVE_WORK_GRACE_SECS: u64 = 30 * 60;
pub const MAX_AUTO_ACTIVE_WORK_TABS: usize = 2;

#[derive(Debug, Clone, PartialEq)]
pub enum TabWakeStatus {
    Active,
    Sleeping,
    Permanent { label: &'static str },
    ActiveWork { remaining_secs: u64, brightness: f32 },
    NormalLive { remaining_secs: u64 },
}

#[derive(Debug)]
pub struct TabManager {
    pub tabs: Vec<Tab>,
    pub active_tab_id: Option<u64>,
    pub max_active_tabs: usize,
    pub never_hibernate_hosts: Vec<String>,
    /// Settings mirrored from the config: audio-playing and pinned tabs stay awake and do not
    /// count toward `max_active_tabs`, for the tab limit just as for the idle timer.
    pub keep_audio_awake: bool,
    pub keep_pinned_awake: bool,
    /// When true, skips `max_active_tabs` eviction (relying on Stage-1 Chrome Freeze + 1h idle sleep).
    pub freeze_only_mode: bool,
    /// The tab shown in the second split-view pane; the tab limit never puts it to sleep.
    pub split_tab_id: Option<u64>,
    pub workspaces: Vec<Workspace>,
    pub active_workspace_id: String,
    workspace_last_active_tab: HashMap<String, u64>,
}

impl TabManager {
    pub fn new(max_active_tabs: usize) -> Self {
        Self {
            tabs: Vec::new(),
            active_tab_id: None,
            max_active_tabs: max_active_tabs.max(1),
            never_hibernate_hosts: Vec::new(),
            keep_audio_awake: true,
            keep_pinned_awake: true,
            freeze_only_mode: false,
            split_tab_id: None,
            workspaces: default_workspaces(),
            active_workspace_id: default_workspace_id(),
            workspace_last_active_tab: HashMap::new(),
        }
    }

    pub fn active_workspace(&self) -> Option<&Workspace> {
        self.workspaces
            .iter()
            .find(|w| w.id == self.active_workspace_id)
            .or_else(|| self.workspaces.first())
    }

    pub fn workspace_tab_count(&self, ws_id: &str) -> usize {
        self.tabs.iter().filter(|t| t.workspace_id == ws_id).count()
    }

    pub fn active_workspace_tab_ids(&self) -> Vec<u64> {
        self.tabs
            .iter()
            .filter(|t| t.workspace_id == self.active_workspace_id)
            .map(|t| t.id)
            .collect()
    }

    pub fn set_workspaces(&mut self, mut workspaces: Vec<Workspace>, active_id: String) {
        if workspaces.is_empty() {
            workspaces = default_workspaces();
        } else {
            // Migrate legacy icon names & pad to 9 lazy Ctrl+1..9 workspaces
            for (i, ws) in workspaces.iter_mut().enumerate() {
                if ws.icon == "home" || ws.icon == "briefcase" || ws.icon == "globe" {
                    let defaults = default_workspaces();
                    if let Some(d) = defaults.get(i) {
                        ws.icon = d.icon.clone();
                    }
                }
            }
            let defaults = default_workspaces();
            for def in defaults {
                if workspaces.len() >= 9 {
                    break;
                }
                if !workspaces.iter().any(|w| w.id == def.id) {
                    workspaces.push(def);
                }
            }
            workspaces.truncate(9);
        }
        self.workspaces = workspaces;
        if self.workspaces.iter().any(|w| w.id == active_id) {
            self.active_workspace_id = active_id;
        } else if let Some(first) = self.workspaces.first() {
            self.active_workspace_id = first.id.clone();
        }
    }

    /// Switches to `ws_id`, auto-hibernating eligible tabs in inactive workspaces.
    /// Returns `(activated_tab_id, hibernated_tab_ids)`.
    pub fn switch_workspace(
        &mut self,
        ws_id: &str,
        keep_audio: bool,
        keep_pinned: bool,
    ) -> (Option<u64>, Vec<u64>) {
        if !self.workspaces.iter().any(|w| w.id == ws_id) {
            return (self.active_tab_id, Vec::new());
        }
        if self.active_workspace_id == ws_id {
            return (self.active_tab_id, Vec::new());
        }

        let prev_ws = self.active_workspace_id.clone();
        // If leaving a workspace that only had a single untouched Startpage tab, prune it
        // so peeking at empty Spaces never accumulates ghost sleeping tabs.
        let prev_ws_tabs: Vec<usize> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| t.workspace_id == prev_ws)
            .map(|(i, _)| i)
            .collect();
        if prev_ws_tabs.len() == 1 {
            let idx = prev_ws_tabs[0];
            let is_empty_start = !self.tabs[idx].is_pinned
                && (self.tabs[idx].url.is_empty()
                    || self.tabs[idx].url == "ixo://start"
                    || self.tabs[idx].url == "about:blank");
            if is_empty_start {
                let removed = self.tabs.remove(idx);
                crate::filter::clear_tab_blocked_count(removed.id);
                if self.active_tab_id == Some(removed.id) {
                    self.active_tab_id = None;
                }
                self.workspace_last_active_tab.remove(&prev_ws);
            }
        }
        if let Some(aid) = self.active_tab_id {
            if self
                .get_tab(aid)
                .map(|t| t.workspace_id == prev_ws)
                .unwrap_or(false)
            {
                self.workspace_last_active_tab.insert(prev_ws, aid);
            }
            if let Some(t) = self.get_tab_mut(aid) {
                t.mark_idle();
            }
        }

        self.active_workspace_id = ws_id.to_string();

        // Auto-hibernate non-audio, non-whitelisted (and optionally non-pinned) tabs in inactive workspaces
        let protected: Vec<bool> = self
            .tabs
            .iter()
            .map(|t| self.is_url_protected_from_hibernation(&t.url))
            .collect();
        let mut hibernated = Vec::new();
        for (tab, is_protected) in self.tabs.iter_mut().zip(protected) {
            if tab.workspace_id != ws_id
                && !tab.is_sleeping()
                && !is_protected
                && !tab.keep_awake_session
                && !(tab.is_audio_playing && keep_audio)
                && !(tab.is_pinned && keep_pinned)
            {
                tab.detach_webview();
                hibernated.push(tab.id);
            }
        }

        let remembered = self
            .workspace_last_active_tab
            .get(ws_id)
            .copied()
            .filter(|id| {
                self.tabs
                    .iter()
                    .any(|t| t.id == *id && t.workspace_id == ws_id)
            });
        let target = remembered.or_else(|| {
            self.tabs
                .iter()
                .find(|t| t.workspace_id == ws_id)
                .map(|t| t.id)
        });

        self.active_tab_id = target;
        if let Some(tid) = target {
            if let Some(t) = self.get_tab_mut(tid) {
                t.mark_active();
            }
        }
        let extra = self.enforce_hibernation_limit();
        for id in extra {
            if !hibernated.contains(&id) {
                hibernated.push(id);
            }
        }
        (target, hibernated)
    }

    pub fn create_workspace(&mut self, name: String, color_hex: String, icon: String) -> Option<String> {
        if self.workspaces.len() >= 9 {
            return None;
        }
        let clean_name = name.trim();
        let final_name = if clean_name.is_empty() {
            format!("Space {}", self.workspaces.len() + 1)
        } else {
            clean_name.to_string()
        };
        let mut n = self.workspaces.len() + 1;
        let id = loop {
            let cand = format!("ws-{n}");
            if !self.workspaces.iter().any(|w| w.id == cand) {
                break cand;
            }
            n += 1;
        };
        self.workspaces.push(Workspace {
            id: id.clone(),
            name: final_name,
            color_hex: if color_hex.trim().is_empty() {
                "#f97316".to_string()
            } else {
                color_hex
            },
            icon: if icon.trim().is_empty() {
                "compass".to_string()
            } else {
                icon
            },
            theme_override: None,
            wallpaper_override: None,
        });
        Some(id)
    }

    pub fn update_workspace_full(
        &mut self,
        ws_id: &str,
        name: String,
        color_hex: String,
        icon: String,
        theme_override: Option<String>,
        wallpaper_override: Option<String>,
    ) {
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == ws_id) {
            let clean = name.trim();
            if !clean.is_empty() {
                ws.name = clean.to_string();
            }
            if !color_hex.trim().is_empty() {
                ws.color_hex = color_hex;
            }
            if !icon.trim().is_empty() {
                ws.icon = icon;
            }
            ws.theme_override = theme_override;
            ws.wallpaper_override = wallpaper_override;
        }
    }

    pub fn update_workspace(&mut self, ws_id: &str, name: String, color_hex: String, icon: String) {
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == ws_id) {
            let clean = name.trim();
            if !clean.is_empty() {
                ws.name = clean.to_string();
            }
            if !color_hex.trim().is_empty() {
                ws.color_hex = color_hex;
            }
            if !icon.trim().is_empty() {
                ws.icon = icon;
            }
        }
    }

    pub fn delete_workspace(&mut self, ws_id: &str) -> Option<String> {
        if self.workspaces.len() <= 1 {
            return None;
        }
        let pos = self.workspaces.iter().position(|w| w.id == ws_id)?;
        self.workspaces.remove(pos);
        self.workspace_last_active_tab.remove(ws_id);
        let fallback_id = self
            .workspaces
            .get(pos.min(self.workspaces.len() - 1))
            .map(|w| w.id.clone())?;
        for t in &mut self.tabs {
            if t.workspace_id == ws_id {
                t.workspace_id = fallback_id.clone();
            }
        }
        if self.active_workspace_id == ws_id {
            self.active_workspace_id = fallback_id.clone();
            if self
                .active_tab_id
                .and_then(|aid| self.get_tab(aid))
                .map(|t| t.workspace_id != fallback_id)
                .unwrap_or(true)
            {
                self.active_tab_id = self
                    .tabs
                    .iter()
                    .find(|t| t.workspace_id == fallback_id)
                    .map(|t| t.id);
                if let Some(aid) = self.active_tab_id {
                    if let Some(t) = self.get_tab_mut(aid) {
                        t.mark_active();
                    }
                }
            }
        }
        Some(fallback_id)
    }

    pub fn move_tab_to_workspace(&mut self, tab_id: u64, ws_id: &str) -> Option<u64> {
        if !self.workspaces.iter().any(|w| w.id == ws_id) {
            return self.active_tab_id;
        }
        let old_ws = self.get_tab(tab_id)?.workspace_id.clone();
        if old_ws == ws_id {
            return self.active_tab_id;
        }
        if let Some(t) = self.get_tab_mut(tab_id) {
            t.workspace_id = ws_id.to_string();
            t.mark_idle();
        }
        self.workspace_last_active_tab
            .insert(ws_id.to_string(), tab_id);
        if self.active_tab_id == Some(tab_id) {
            let next = self
                .tabs
                .iter()
                .find(|t| t.workspace_id == self.active_workspace_id)
                .map(|t| t.id);
            self.active_tab_id = next;
            if let Some(nid) = next {
                if let Some(t) = self.get_tab_mut(nid) {
                    t.mark_active();
                }
            }
        }
        self.active_tab_id
    }

    pub fn is_url_protected_from_hibernation(&self, url: &str) -> bool {
        if self.never_hibernate_hosts.is_empty() {
            return false;
        }
        let Some(host) = crate::filter::extract_host_lower(url) else {
            return false;
        };
        self.never_hibernate_hosts.iter().any(|rule| {
            let r = rule.trim().to_ascii_lowercase();
            !r.is_empty()
                && (host == r
                    || (host.len() > r.len()
                        && host.ends_with(&r)
                        && host.as_bytes()[host.len() - r.len() - 1] == b'.'))
        })
    }

    /// Tabs that stay awake on their own (kept awake, on the never-hibernate list, playing
    /// audio or pinned, as the settings say). They are never put to sleep by the tab limit and
    /// do not use up its slots, so adding a site to the list does not shrink the limit.
    fn is_exempt_from_limit(&self, tab: &Tab) -> bool {
        tab.keep_awake_session
            || (self.keep_audio_awake && tab.is_audio_playing)
            || (self.keep_pinned_awake && tab.is_pinned)
            || self.is_url_protected_from_hibernation(&tab.url)
    }

    pub fn reserve_tab_id(&mut self) -> u64 {
        allocate_global_tab_id()
    }

    /// Promotes a live Glance preview directly into the tab list next to the active tab
    /// using its existing tab ID and live `CefTabHandle` (zero reload).
    pub fn promote_live_tab(
        &mut self,
        id: u64,
        url: String,
        title: String,
        webview: Option<crate::engine::CefTabHandle>,
        can_go_back: bool,
        can_go_forward: bool,
        is_loading: bool,
    ) -> (u64, Vec<u64>) {
        if let Some(active_id) = self.active_tab_id {
            if let Some(active_tab) = self.get_tab_mut(active_id) {
                active_tab.mark_idle();
            }
        }
        let mut tab = Tab::new(id, url);
        tab.workspace_id = self.active_workspace_id.clone();
        if !title.is_empty() {
            tab.title = title;
        }
        tab.webview = webview;
        tab.can_go_back = can_go_back;
        tab.can_go_forward = can_go_forward;
        tab.is_loading = is_loading;
        tab.mark_active();

        if let Some(pos) = self
            .active_tab_id
            .and_then(|aid| self.tabs.iter().position(|t| t.id == aid))
        {
            self.tabs.insert((pos + 1).min(self.tabs.len()), tab);
        } else {
            self.tabs.push(tab);
        }
        self.active_tab_id = Some(id);
        let hibernated = self.enforce_hibernation_limit();
        (id, hibernated)
    }

    /// Creates a new tab, marks it active, and hibernates any excess inactive tabs.
    /// Returns a tuple of (new_tab_id, Vec<hibernated_tab_ids>).
    pub fn create_tab(&mut self, url: impl Into<String>) -> (u64, Vec<u64>) {
        self.create_tab_with_options(url, false, true)
    }

    /// Creates a new tab with placement and activation preferences.
    pub fn create_tab_with_options(
        &mut self,
        url: impl Into<String>,
        open_next_to_active: bool,
        switch_immediately: bool,
    ) -> (u64, Vec<u64>) {
        let id = allocate_global_tab_id();

        let mut new_tab = Tab::new(id, url);
        new_tab.workspace_id = self.active_workspace_id.clone();
        if switch_immediately {
            if let Some(active_id) = self.active_tab_id {
                if let Some(active_tab) = self.get_tab_mut(active_id) {
                    active_tab.mark_idle();
                }
            }
        } else {
            new_tab.mark_idle();
        }

        if open_next_to_active {
            if let Some(pos) = self
                .active_tab_id
                .and_then(|aid| self.tabs.iter().position(|t| t.id == aid))
            {
                self.tabs.insert((pos + 1).min(self.tabs.len()), new_tab);
            } else {
                self.tabs.push(new_tab);
            }
        } else {
            self.tabs.push(new_tab);
        }

        if switch_immediately || self.active_tab_id.is_none() {
            if let Some(tab) = self.get_tab_mut(id) {
                tab.mark_active();
            }
            self.active_tab_id = Some(id);
        }

        let hibernated = self.enforce_hibernation_limit();
        (id, hibernated)
    }

    /// Switches active focus to target tab, waking it if needed, and hibernates excess tabs.
    /// Returns (success_bool, Vec<hibernated_tab_ids>).
    pub fn switch_to_tab(&mut self, id: u64) -> (bool, Vec<u64>) {
        if !self.tabs.iter().any(|t| t.id == id) {
            return (false, Vec::new());
        }

        let target_ws = self.get_tab(id).map(|t| t.workspace_id.clone());
        if let Some(curr_active) = self.active_tab_id {
            if curr_active != id {
                if let Some(tab) = self.get_tab_mut(curr_active) {
                    tab.mark_idle();
                }
            }
        }

        if let Some(ws) = target_ws {
            if self.active_workspace_id != ws && self.workspaces.iter().any(|w| w.id == ws) {
                if let Some(curr_active) = self.active_tab_id {
                    self.workspace_last_active_tab
                        .insert(self.active_workspace_id.clone(), curr_active);
                }
                self.active_workspace_id = ws;
            }
        }

        let mut activated_ws = None;
        if let Some(tab) = self.get_tab_mut(id) {
            tab.mark_active();
            activated_ws = Some(tab.workspace_id.clone());
        }
        if let Some(ws) = activated_ws {
            self.active_tab_id = Some(id);
            self.workspace_last_active_tab.insert(ws, id);
        }

        let hibernated = self.enforce_hibernation_limit();
        (true, hibernated)
    }

    /// Closes a tab by ID. If it was active, activates adjacent neighbor.
    /// Returns Option<new_active_tab_id>.
    pub fn close_tab(&mut self, id: u64) -> Option<u64> {
        let index = self.tabs.iter().position(|t| t.id == id)?;
        let mut tab = self.tabs.remove(index);
        tab.mark_sleeping();
        crate::filter::clear_tab_blocked_count(id);

        if self.tabs.is_empty() {
            self.active_tab_id = None;
            return None;
        }

        if self.active_tab_id == Some(id) {
            let ws_ids: Vec<u64> = self
                .tabs
                .iter()
                .filter(|t| t.workspace_id == self.active_workspace_id)
                .map(|t| t.id)
                .collect();
            if ws_ids.is_empty() {
                self.active_tab_id = None;
                return None;
            }
            // Pick closest remaining tab in the same workspace
            let next_id = self
                .tabs
                .iter()
                .skip(index)
                .find(|t| t.workspace_id == self.active_workspace_id)
                .map(|t| t.id)
                .or_else(|| {
                    self.tabs
                        .iter()
                        .take(index)
                        .rev()
                        .find(|t| t.workspace_id == self.active_workspace_id)
                        .map(|t| t.id)
                })
                .unwrap_or(ws_ids[0]);
            if let Some(t) = self.get_tab_mut(next_id) {
                t.mark_active();
            }
            self.active_tab_id = Some(next_id);
            self.enforce_hibernation_limit();
            Some(next_id)
        } else {
            self.active_tab_id
        }
    }

    pub fn toggle_keep_awake(&mut self, tab_id: u64) -> bool {
        if let Some(tab) = self.get_tab_mut(tab_id) {
            tab.keep_awake_session = !tab.keep_awake_session;
            tab.keep_awake_session
        } else {
            false
        }
    }

    /// Toggles `keep_awake_session` and immediately enforces `max_active_tabs` when turned off.
    pub fn toggle_keep_awake_with_limit(&mut self, tab_id: u64) -> (bool, Vec<u64>) {
        let kept = self.toggle_keep_awake(tab_id);
        let hibernated = if !kept {
            self.enforce_hibernation_limit()
        } else {
            Vec::new()
        };
        (kept, hibernated)
    }

    /// Updates a tab's audio state and immediately enforces `max_active_tabs` when audio stops.
    pub fn set_tab_audio_playing(&mut self, tab_id: u64, playing: bool) -> Vec<u64> {
        if let Some(tab) = self.get_tab_mut(tab_id) {
            tab.is_audio_playing = playing;
        }
        if !playing {
            self.enforce_hibernation_limit()
        } else {
            Vec::new()
        }
    }

    /// Toggles a tab's pinned status and immediately enforces `max_active_tabs` when unpinned.
    pub fn toggle_pin_tab(&mut self, tab_id: u64) -> (bool, Vec<u64>) {
        let pinned = if let Some(tab) = self.get_tab_mut(tab_id) {
            tab.is_pinned = !tab.is_pinned;
            tab.is_pinned
        } else {
            return (false, Vec::new());
        };
        let hibernated = if !pinned {
            self.enforce_hibernation_limit()
        } else {
            Vec::new()
        };
        (pinned, hibernated)
    }

    /// Updates `keep_audio_awake` and immediately enforces `max_active_tabs` when disabled.
    pub fn set_keep_audio_awake(&mut self, keep: bool) -> Vec<u64> {
        self.keep_audio_awake = keep;
        if !keep {
            self.enforce_hibernation_limit()
        } else {
            Vec::new()
        }
    }

    /// Updates `keep_pinned_awake` and immediately enforces `max_active_tabs` when disabled.
    pub fn set_keep_pinned_awake(&mut self, keep: bool) -> Vec<u64> {
        self.keep_pinned_awake = keep;
        if !keep {
            self.enforce_hibernation_limit()
        } else {
            Vec::new()
        }
    }

    pub fn note_tab_typed_char(&mut self, tab_id: u64) {
        let Some(tab) = self.get_tab_mut(tab_id) else {
            return;
        };
        tab.note_typed_char();
        if tab.active_work_at.is_none() {
            return;
        }

        let mut active_work_tabs: Vec<(u64, Instant)> = self
            .tabs
            .iter()
            .filter_map(|t| t.active_work_at.map(|at| (t.id, at)))
            .collect();

        if active_work_tabs.len() > MAX_AUTO_ACTIVE_WORK_TABS {
            active_work_tabs.sort_by_key(|&(id, at)| (at, id == tab_id, id));
            let excess = active_work_tabs.len() - MAX_AUTO_ACTIVE_WORK_TABS;
            for (old_id, _) in active_work_tabs.into_iter().take(excess) {
                if let Some(old_tab) = self.get_tab_mut(old_id) {
                    old_tab.clear_active_work();
                }
            }
        }
    }

    pub fn clear_tab_active_work(&mut self, tab_id: u64) {
        if let Some(tab) = self.get_tab_mut(tab_id) {
            tab.clear_active_work();
        }
    }

    pub fn tab_wake_status(
        &self,
        tab_id: u64,
        idle_timeout_mins: u64,
        keep_audio: bool,
        keep_pinned: bool,
    ) -> TabWakeStatus {
        self.tab_wake_status_at(tab_id, idle_timeout_mins, keep_audio, keep_pinned, Instant::now())
    }

    fn tab_wake_status_at(
        &self,
        tab_id: u64,
        idle_timeout_mins: u64,
        keep_audio: bool,
        keep_pinned: bool,
        now: Instant,
    ) -> TabWakeStatus {
        let Some(tab) = self.get_tab(tab_id) else {
            return TabWakeStatus::Sleeping;
        };
        if tab.state == TabState::Sleeping {
            return TabWakeStatus::Sleeping;
        }
        if Some(tab.id) == self.active_tab_id {
            return TabWakeStatus::Active;
        }
        if tab.keep_awake_session {
            return TabWakeStatus::Permanent {
                label: "Kept awake (until closed)",
            };
        }
        if self.is_url_protected_from_hibernation(&tab.url) {
            return TabWakeStatus::Permanent {
                label: "Never hibernate",
            };
        }
        if keep_audio && tab.is_audio_playing {
            return TabWakeStatus::Permanent {
                label: "Playing audio",
            };
        }
        if keep_pinned && tab.is_pinned {
            return TabWakeStatus::Permanent {
                label: "Pinned tab",
            };
        }

        if let Some(work_at) = tab.active_work_at {
            if tab.has_active_work_grace(now, ACTIVE_WORK_GRACE_SECS) {
                let anchor = work_at.max(tab.last_accessed);
                let elapsed = now.saturating_duration_since(anchor).as_secs();
                let remaining = ACTIVE_WORK_GRACE_SECS.saturating_sub(elapsed);
                if remaining > 0 {
                    let brightness =
                        (remaining as f32 / ACTIVE_WORK_GRACE_SECS as f32).clamp(0.15, 1.0);
                    return TabWakeStatus::ActiveWork {
                        remaining_secs: remaining,
                        brightness,
                    };
                }
            }
        }

        let timeout = idle_timeout_mins.saturating_mul(60);
        let elapsed = now.saturating_duration_since(tab.last_accessed).as_secs();
        let remaining = timeout.saturating_sub(elapsed);
        TabWakeStatus::NormalLive {
            remaining_secs: remaining,
        }
    }

    /// Keeps at most `max_active_tabs` ordinary tabs awake, putting the least recently used to
    /// sleep first. Tabs that stay awake on their own do not count; the active tab and the split
    /// pane are never put to sleep. In `freeze_only_mode`, skips the count cap so tabs stay
    /// frozen until the 1-hour idle timeout. Returns the IDs put to sleep.
    pub fn enforce_hibernation_limit(&mut self) -> Vec<u64> {
        if self.freeze_only_mode {
            return Vec::new();
        }
        let counted: Vec<&Tab> = self
            .tabs
            .iter()
            .filter(|t| !t.is_sleeping() && !self.is_exempt_from_limit(t))
            .collect();
        if counted.len() <= self.max_active_tabs {
            return Vec::new();
        }

        let excess = counted.len() - self.max_active_tabs;
        let now = Instant::now();

        // Evict static/reading tabs (false) BEFORE active-work tabs (true), breaking ties by
        // least recent use (LRU).
        let mut candidates: Vec<(u64, bool, Instant)> = counted
            .iter()
            .filter(|t| {
                t.state != TabState::Active
                    && Some(t.id) != self.active_tab_id
                    && Some(t.id) != self.split_tab_id
            })
            .map(|t| {
                (
                    t.id,
                    t.has_active_work_grace(now, ACTIVE_WORK_GRACE_SECS),
                    t.last_accessed,
                )
            })
            .collect();

        candidates.sort_by_key(|&(_, has_work, accessed)| (has_work, accessed));

        let to_hibernate: Vec<u64> = candidates
            .into_iter()
            .take(excess)
            .map(|(id, _, _)| id)
            .collect();

        for id in &to_hibernate {
            if let Some(tab) = self.get_tab_mut(*id) {
                tab.mark_sleeping();
            }
        }

        to_hibernate
    }

    /// Returns the ID of the next tab in the active workspace.
    pub fn next_tab_id(&self) -> Option<u64> {
        let ws_ids = self.active_workspace_tab_ids();
        if ws_ids.is_empty() {
            return None;
        }
        let current_id = self.active_tab_id?;
        let current_index = ws_ids.iter().position(|&id| id == current_id)?;
        let next_index = (current_index + 1) % ws_ids.len();
        Some(ws_ids[next_index])
    }

    /// Returns the ID of the previous tab in the active workspace.
    pub fn prev_tab_id(&self) -> Option<u64> {
        let ws_ids = self.active_workspace_tab_ids();
        if ws_ids.is_empty() {
            return None;
        }
        let current_id = self.active_tab_id?;
        let current_index = ws_ids.iter().position(|&id| id == current_id)?;
        let prev_index = if current_index == 0 {
            ws_ids.len() - 1
        } else {
            current_index - 1
        };
        Some(ws_ids[prev_index])
    }

    /// Returns the next or previous tab ID in the active workspace ordered by most recent access.
    pub fn cycle_tab_mru(&mut self, forward: bool) -> Option<(u64, Vec<u64>)> {
        let mut by_recent: Vec<(u64, std::time::Instant)> = self
            .tabs
            .iter()
            .filter(|t| t.workspace_id == self.active_workspace_id)
            .map(|t| (t.id, t.last_accessed))
            .collect();
        if by_recent.len() < 2 {
            return None;
        }
        by_recent.sort_by(|a, b| b.1.cmp(&a.1));
        let target_id = if forward {
            by_recent.get(1).map(|x| x.0)?
        } else {
            by_recent.last().map(|x| x.0)?
        };
        let (ok, hibernated) = self.switch_to_tab(target_id);
        if ok {
            Some((target_id, hibernated))
        } else {
            None
        }
    }

    /// Auto-hibernates idle background tabs older than `minutes` minutes.
    pub fn hibernate_idle_older_than(
        &mut self,
        minutes: u64,
        split_tab_id: Option<u64>,
        keep_audio: bool,
        keep_pinned: bool,
    ) -> Vec<u64> {
        self.hibernate_idle_older_than_at(minutes, split_tab_id, keep_audio, keep_pinned, Instant::now())
    }

    fn hibernate_idle_older_than_at(
        &mut self,
        minutes: u64,
        split_tab_id: Option<u64>,
        keep_audio: bool,
        keep_pinned: bool,
        now: Instant,
    ) -> Vec<u64> {
        if minutes == 0 {
            return Vec::new();
        }
        let normal_cutoff = Duration::from_secs(minutes.saturating_mul(60));
        let active_work_cutoff = Duration::from_secs(ACTIVE_WORK_GRACE_SECS);
        let active_id = self.active_tab_id;
        let protected: Vec<bool> = self
            .tabs
            .iter()
            .map(|t| self.is_url_protected_from_hibernation(&t.url))
            .collect();
        let mut hibernated = Vec::new();
        for (tab, is_protected) in self.tabs.iter_mut().zip(protected) {
            if tab.active_work_at.is_some()
                && !tab.has_active_work_grace(now, ACTIVE_WORK_GRACE_SECS)
            {
                tab.clear_active_work();
            }

            if tab.is_sleeping()
                || Some(tab.id) == active_id
                || Some(tab.id) == split_tab_id
                || tab.keep_awake_session
                || (tab.is_audio_playing && keep_audio)
                || (tab.is_pinned && keep_pinned)
                || is_protected
            {
                continue;
            }

            let elapsed = now.saturating_duration_since(tab.last_accessed);
            if let Some(work_at) = tab.active_work_at {
                if tab.has_active_work_grace(now, ACTIVE_WORK_GRACE_SECS) {
                    let work_elapsed =
                        now.saturating_duration_since(work_at.max(tab.last_accessed));
                    if work_elapsed < active_work_cutoff {
                        continue;
                    }
                    tab.clear_active_work();
                }
            }

            if elapsed >= normal_cutoff {
                tab.clear_active_work();
                tab.detach_webview();
                hibernated.push(tab.id);
            }
        }
        hibernated
    }

    pub fn get_tab(&self, id: u64) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn get_tab_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.active_tab_id.and_then(|id| self.get_tab(id))
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let active_id = self.active_tab_id?;
        self.get_tab_mut(active_id)
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn sleeping_tab_count(&self) -> usize {
        self.tabs.iter().filter(|t| t.is_sleeping()).count()
    }

    pub fn active_memory_count(&self) -> usize {
        self.tabs.iter().filter(|t| !t.is_sleeping()).count()
    }

    /// Reorders `from_id` before or after `to_id`, syncing pin state across sections.
    pub fn reorder_tab(&mut self, from_id: u64, to_id: u64, insert_after: bool) -> bool {
        if from_id == to_id {
            return false;
        }
        let Some(from_idx) = self.tabs.iter().position(|t| t.id == from_id) else {
            return false;
        };
        let Some(to_idx) = self.tabs.iter().position(|t| t.id == to_id) else {
            return false;
        };
        let target_pinned = self.tabs[to_idx].is_pinned;
        let mut tab = self.tabs.remove(from_idx);
        tab.is_pinned = target_pinned;
        let insert_idx = self
            .tabs
            .iter()
            .position(|t| t.id == to_id)
            .map(|idx| if insert_after { idx + 1 } else { idx })
            .unwrap_or(self.tabs.len());
        self.tabs.insert(insert_idx.min(self.tabs.len()), tab);
        true
    }

    /// Moves `tab_id` to `target_index` within either pinned or regular tabs of its workspace,
    /// preserving all other tabs.
    pub fn move_tab_to_group_index(
        &mut self,
        tab_id: u64,
        is_pinned: bool,
        target_index: usize,
    ) -> bool {
        let Some(ws_id) = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| t.workspace_id.clone())
        else {
            return false;
        };
        let slots: Vec<usize> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| t.workspace_id == ws_id && t.is_pinned == is_pinned)
            .map(|(i, _)| i)
            .collect();
        if slots.len() < 2 {
            return false;
        }
        let Some(from_slot) = slots.iter().position(|&idx| self.tabs[idx].id == tab_id) else {
            return false;
        };
        let clamped_target = target_index.min(slots.len() - 1);
        if from_slot == clamped_target {
            return false;
        }

        let mut placeholder: Vec<Option<Tab>> = self.tabs.drain(..).map(Some).collect();
        let mut group: Vec<Tab> = slots
            .iter()
            .filter_map(|&idx| placeholder[idx].take())
            .collect();
        let moved = group.remove(from_slot);
        group.insert(clamped_target, moved);

        for (slot_idx, tab) in slots.into_iter().zip(group.into_iter()) {
            placeholder[slot_idx] = Some(tab);
        }
        self.tabs = placeholder.into_iter().flatten().collect();
        true
    }

    /// Transitions `tab_id` across the pinned/regular boundary and places it at `target_index`
    /// within the destination group of its workspace.
    pub fn set_tab_pinned_and_move(
        &mut self,
        tab_id: u64,
        pinned: bool,
        target_index: usize,
    ) -> bool {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return false;
        };
        if self.tabs[pos].is_pinned == pinned {
            return false;
        }
        self.tabs[pos].is_pinned = pinned;
        let ws_id = self.tabs[pos].workspace_id.clone();
        let count = self
            .tabs
            .iter()
            .filter(|t| t.workspace_id == ws_id && t.is_pinned == pinned)
            .count();
        if count >= 2 {
            let _ = self.move_tab_to_group_index(tab_id, pinned, target_index);
        }
        true
    }

    /// Adds a restored tab directly in Sleeping state (0 MB RAM until clicked).
    pub fn add_sleeping_tab(&mut self, url: &str, title: &str, is_pinned: bool) -> u64 {
        let id = allocate_global_tab_id();
        let mut tab = Tab::new(id, url);
        tab.workspace_id = self.active_workspace_id.clone();
        if !title.is_empty() {
            tab.title = title.to_string();
        }
        tab.is_pinned = is_pinned;
        tab.mark_sleeping();
        self.tabs.push(tab);
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::tab_item::TabState;

    #[test]
    fn test_tab_creation_and_activation() {
        let mut manager = TabManager::new(3);
        let (tab1, _) = manager.create_tab("https://google.com");
        let (tab2, _) = manager.create_tab("https://github.com");

        assert_eq!(manager.tab_count(), 2);
        assert_eq!(manager.active_tab_id, Some(tab2));
        assert_eq!(manager.get_tab(tab1).unwrap().state, TabState::Idle);
        assert_eq!(manager.get_tab(tab2).unwrap().state, TabState::Active);
    }

    #[test]
    fn test_reorder_tab() {
        let mut manager = TabManager::new(5);
        let (t1, _) = manager.create_tab("https://a.com");
        let (t2, _) = manager.create_tab("https://b.com");
        let (t3, _) = manager.create_tab("https://c.com");
        assert!(manager.reorder_tab(t3, t1, false));
        let ids: Vec<u64> = manager.tabs.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![t3, t1, t2]);
        assert!(manager.reorder_tab(t3, t2, true));
        let ids2: Vec<u64> = manager.tabs.iter().map(|t| t.id).collect();
        assert_eq!(ids2, vec![t1, t2, t3]);
    }

    #[test]
    fn test_move_tab_to_group_index_and_create_options() {
        let mut manager = TabManager::new(6);
        let (t1, _) = manager.create_tab("https://a.com");
        let (t2, _) = manager.create_tab("https://b.com");
        manager.switch_to_tab(t1);
        let (t3, _) = manager.create_tab_with_options("https://next.com", true, false);
        assert_eq!(manager.active_tab_id, Some(t1));
        let ids: Vec<u64> = manager.tabs.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![t1, t3, t2]);

        assert!(manager.move_tab_to_group_index(t1, false, 2));
        let ids_after: Vec<u64> = manager.tabs.iter().map(|t| t.id).collect();
        assert_eq!(ids_after, vec![t3, t2, t1]);
    }

    #[test]
    fn test_lru_hibernation_limit() {
        // Limit to 2 active tabs
        let mut manager = TabManager::new(2);
        let (tab1, _) = manager.create_tab("https://tab1.com");
        let (tab2, _) = manager.create_tab("https://tab2.com");

        assert_eq!(manager.active_memory_count(), 2);
        assert_eq!(manager.sleeping_tab_count(), 0);

        // Open 3rd tab: tab1 should be put to sleep
        let (tab3, hibernated) = manager.create_tab("https://tab3.com");
        assert_eq!(hibernated, vec![tab1]);
        assert_eq!(manager.tab_count(), 3);
        assert_eq!(manager.active_memory_count(), 2);
        assert_eq!(manager.sleeping_tab_count(), 1);
        assert_eq!(manager.get_tab(tab1).unwrap().state, TabState::Sleeping);
        assert_eq!(manager.get_tab(tab2).unwrap().state, TabState::Idle);
        assert_eq!(manager.get_tab(tab3).unwrap().state, TabState::Active);

        // Switching back to sleeping tab1 should wake it up and hibernate tab2
        let (success, hibernated2) = manager.switch_to_tab(tab1);
        assert!(success);
        assert_eq!(hibernated2, vec![tab2]);
        assert_eq!(manager.get_tab(tab1).unwrap().state, TabState::Active);
        assert_eq!(manager.get_tab(tab2).unwrap().state, TabState::Sleeping);
        assert_eq!(manager.active_memory_count(), 2);
    }

    #[test]
    fn test_tab_just_left_is_not_slept_first() {
        // You read tab A for half an hour, then open a sleeping tab D. The limit must put the
        // background tab you have not looked at for longest (B) to sleep, not A.
        let mut manager = TabManager::new(3);
        let (a, _) = manager.create_tab("https://a.example/");
        let (b, _) = manager.create_tab_with_options("https://b.example/", false, false);
        let (c, _) = manager.create_tab_with_options("https://c.example/", false, false);
        let d = manager.add_sleeping_tab("https://d.example/", "D", false);
        let now = Instant::now();
        manager.get_tab_mut(a).unwrap().last_accessed = now - Duration::from_secs(1800);
        manager.get_tab_mut(b).unwrap().last_accessed = now - Duration::from_secs(600);
        manager.get_tab_mut(c).unwrap().last_accessed = now - Duration::from_secs(300);

        let (ok, hibernated) = manager.switch_to_tab(d);
        assert!(ok);
        assert_eq!(hibernated, vec![b]);
        assert!(!manager.get_tab(a).unwrap().is_sleeping());
        assert!(!manager.get_tab(c).unwrap().is_sleeping());
    }

    #[test]
    fn test_idle_timer_starts_when_tab_is_left() {
        // A tab you were reading for 30 minutes must not fall asleep right after you leave it
        // with a 10 minute timer.
        let mut manager = TabManager::new(10);
        let (a, _) = manager.create_tab("https://a.example/");
        manager.get_tab_mut(a).unwrap().last_accessed = Instant::now() - Duration::from_secs(1800);
        let (_b, _) = manager.create_tab("https://b.example/");
        let slept = manager.hibernate_idle_older_than_at(10, None, true, true, Instant::now());
        assert!(slept.is_empty());
        let later = Instant::now() + Duration::from_secs(601);
        let slept = manager.hibernate_idle_older_than_at(10, None, true, true, later);
        assert_eq!(slept, vec![a]);
    }

    #[test]
    fn test_never_hibernate_tabs_do_not_use_up_the_limit() {
        // With a limit of 2 and WhatsApp on the never-hibernate list, two ordinary tabs still
        // stay awake next to WhatsApp.
        let mut manager = TabManager::new(2);
        manager.never_hibernate_hosts = vec!["web.whatsapp.com".to_string()];
        let (wa, _) = manager.create_tab("https://web.whatsapp.com/");
        let (a, _) = manager.create_tab("https://a.example/");
        let (b, hibernated) = manager.create_tab("https://b.example/");
        assert!(hibernated.is_empty());
        for id in [wa, a, b] {
            assert!(!manager.get_tab(id).unwrap().is_sleeping());
        }
        let (_c, hibernated) = manager.create_tab("https://c.example/");
        assert_eq!(hibernated, vec![a]);
        assert!(!manager.get_tab(wa).unwrap().is_sleeping());
    }

    #[test]
    fn test_limit_follows_keep_pinned_setting() {
        let mut manager = TabManager::new(1);
        let (p, _) = manager.create_tab("https://pinned.example/");
        manager.get_tab_mut(p).unwrap().is_pinned = true;
        let (_a, hibernated) = manager.create_tab("https://a.example/");
        assert!(hibernated.is_empty(), "pinned tab is kept awake while the setting is on");

        manager.keep_pinned_awake = false;
        let (_b, hibernated) = manager.create_tab("https://b.example/");
        assert!(hibernated.contains(&p), "with the setting off the pinned tab counts and sleeps");
    }

    #[test]
    fn test_limit_never_sleeps_split_pane() {
        let mut manager = TabManager::new(2);
        let (left, _) = manager.create_tab("https://left.example/");
        let (right, _) = manager.create_tab("https://right.example/");
        manager.get_tab_mut(left).unwrap().last_accessed = Instant::now() - Duration::from_secs(900);
        manager.switch_to_tab(right);
        manager.split_tab_id = Some(left);
        let (_c, hibernated) = manager.create_tab("https://c.example/");
        assert!(!hibernated.contains(&left));
        assert!(!manager.get_tab(left).unwrap().is_sleeping());
    }

    #[test]
    fn test_audio_guard_prevents_hibernation() {
        let mut manager = TabManager::new(1);
        let (tab1, _) = manager.create_tab("https://youtube.com");

        // Mark tab1 as playing audio
        manager.get_tab_mut(tab1).unwrap().is_audio_playing = true;

        // Opening tab2 should NOT hibernate tab1 because of audio guard
        let (tab2, hibernated) = manager.create_tab("https://reddit.com");
        assert!(hibernated.is_empty());
        assert_eq!(manager.get_tab(tab1).unwrap().state, TabState::Idle);
        assert_eq!(manager.get_tab(tab2).unwrap().state, TabState::Active);
    }

    #[test]
    fn test_tab_closure_and_neighbor_activation() {
        let mut manager = TabManager::new(3);
        let (_tab1, _) = manager.create_tab("https://tab1.com");
        let (tab2, _) = manager.create_tab("https://tab2.com");
        let (tab3, _) = manager.create_tab("https://tab3.com");

        // Close active tab3, should activate tab2
        assert_eq!(manager.close_tab(tab3), Some(tab2));
        assert_eq!(manager.active_tab_id, Some(tab2));
        assert_eq!(manager.get_tab(tab2).unwrap().state, TabState::Active);
        assert_eq!(manager.tab_count(), 2);
    }

    #[test]
    fn test_cyclic_navigation() {
        let mut manager = TabManager::new(3);
        let (tab1, _) = manager.create_tab("https://tab1.com");
        let (tab2, _) = manager.create_tab("https://tab2.com");

        manager.switch_to_tab(tab1);
        assert_eq!(manager.next_tab_id(), Some(tab2));
        assert_eq!(manager.prev_tab_id(), Some(tab2));
    }

    #[test]
    fn test_scale_50_tabs_memory_ceiling() {
        // Strict ceiling: only 3 active tabs allowed in RAM
        let mut manager = TabManager::new(3);

        // Open 50 tabs sequentially
        let mut created_ids = Vec::with_capacity(50);
        for i in 1..=50 {
            let (id, _) = manager.create_tab(format!("https://benchmark-site-{}.com", i));
            created_ids.push(id);
        }

        assert_eq!(manager.tab_count(), 50);
        assert_eq!(manager.active_memory_count(), 3);
        assert_eq!(manager.sleeping_tab_count(), 47);

        // Verify that jumping to any older sleeping tab wakes it up while keeping total RAM count <= 3
        let target_tab = created_ids[14];
        let (success, hibernated) = manager.switch_to_tab(target_tab);
        assert!(success);
        assert_eq!(manager.active_memory_count(), 3);
        assert_eq!(manager.sleeping_tab_count(), 47);
        assert!(!hibernated.is_empty());
        assert_eq!(manager.get_tab(target_tab).unwrap().state, TabState::Active);
    }

    #[test]
    fn test_never_hibernate_whitelist_protects_matching_host() {
        let mut manager = TabManager::new(2);
        manager.never_hibernate_hosts = vec!["web.whatsapp.com".to_string(), "discord.com".to_string()];

        let (wa_id, _) = manager.create_tab("https://web.whatsapp.com/");
        let (other_id, _) = manager.create_tab("https://example.com/");
        let (_third_id, _) = manager.create_tab("https://github.com/");
        let (_fourth_id, _) = manager.create_tab("https://rust-lang.org/");

        // WhatsApp Web must stay awake even though it is the oldest tab
        assert!(!manager.get_tab(wa_id).unwrap().is_sleeping());
        // Non-whitelisted older tab should hibernate
        assert!(manager.get_tab(other_id).unwrap().is_sleeping());
        assert!(manager.is_url_protected_from_hibernation("https://canary.discord.com/channels/@me"));
        assert!(!manager.is_url_protected_from_hibernation("https://notdiscord.com/"));
    }

    #[test]
    fn test_glance_reserve_id_and_zero_reload_promotion() {
        let mut manager = TabManager::new(3);
        let (t1, _) = manager.create_tab("https://example.com/");
        let (t2, _) = manager.create_tab("https://example.org/");
        let _ = manager.switch_to_tab(t1);

        // Opening Glance reserves an ID without mutating the tab bar
        let glance_id = manager.reserve_tab_id();
        assert_eq!(manager.tab_count(), 2);
        assert_eq!(manager.active_tab_id, Some(t1));

        // Expanding Glance promotes the live tab directly next to the active tab with the same ID
        let (promoted_id, _) = manager.promote_live_tab(
            glance_id,
            "https://example.net/article".to_string(),
            "Preview Article".to_string(),
            None,
            true,
            false,
            false,
        );
        assert_eq!(promoted_id, glance_id);
        assert_eq!(manager.tab_count(), 3);
        assert_eq!(manager.active_tab_id, Some(glance_id));
        assert_eq!(manager.tabs[0].id, t1);
        assert_eq!(manager.tabs[1].id, glance_id);
        assert_eq!(manager.tabs[2].id, t2);
        let promoted = manager.get_tab(glance_id).unwrap();
        assert_eq!(promoted.title, "Preview Article");
        assert!(promoted.can_go_back);
        assert!(!promoted.can_go_forward);
        assert_eq!(promoted.state, TabState::Active);
    }

    #[test]
    fn test_glance_close_leaves_tab_manager_untouched() {
        let mut manager = TabManager::new(3);
        let (t1, _) = manager.create_tab("https://example.com/");
        let glance_id = manager.reserve_tab_id();

        // Dismissing Glance without promoting leaves tab list & active tab untouched
        assert!(manager.get_tab(glance_id).is_none());
        assert_eq!(manager.tab_count(), 1);
        assert_eq!(manager.active_tab_id, Some(t1));

        // Subsequent new tabs never collide with the reserved Glance ID
        let (t2, _) = manager.create_tab("https://example.org/");
        assert!(t2 > glance_id);
    }

    #[test]
    fn test_workspace_switch_auto_hibernates_inactive_tabs() {
        let mut manager = TabManager::new(10);
        manager.never_hibernate_hosts = vec!["keepalive.example".to_string()];

        let (t_normal, _) = manager.create_tab("https://normal.example/");
        let (t_audio, _) = manager.create_tab("https://music.example/");
        manager.get_tab_mut(t_audio).unwrap().is_audio_playing = true;
        let (t_wl, _) = manager.create_tab("https://keepalive.example/");

        // Switch from default ("Personal") to "work"
        let (target, hibernated) = manager.switch_workspace("work", true, false);
        assert_eq!(manager.active_workspace_id, "work");
        assert!(target.is_none()); // no tabs in work yet
        assert!(hibernated.contains(&t_normal));
        assert!(manager.get_tab(t_normal).unwrap().is_sleeping());
        // Audio-playing and whitelisted tabs stay awake across workspace switches
        assert!(!manager.get_tab(t_audio).unwrap().is_sleeping());
        assert!(!manager.get_tab(t_wl).unwrap().is_sleeping());

        // Create a tab in work, then switch back to default
        let (t_work, _) = manager.create_tab("https://work.example/");
        assert_eq!(manager.get_tab(t_work).unwrap().workspace_id, "work");

        let (back_target, back_hib) = manager.switch_workspace("default", true, false);
        assert_eq!(back_target, Some(t_wl)); // remembers last active tab in Personal
        assert!(back_hib.contains(&t_work));
        assert!(manager.get_tab(t_work).unwrap().is_sleeping());
    }

    #[test]
    fn test_workspace_create_move_and_delete() {
        let mut manager = TabManager::new(5);
        assert_eq!(manager.workspaces.len(), 9);
        let (t1, _) = manager.create_tab("https://a.example/");
        let ws3_id = manager.workspaces[2].id.clone();

        manager.update_workspace_full(
            &ws3_id,
            "Custom Study".into(),
            "#10b981".into(),
            "book".into(),
            Some("light".into()),
            Some("bg2".into()),
        );
        assert_eq!(manager.workspaces[2].name, "Custom Study");
        assert_eq!(manager.workspaces[2].theme_override.as_deref(), Some("light"));

        manager.move_tab_to_workspace(t1, &ws3_id);
        assert_eq!(manager.get_tab(t1).unwrap().workspace_id, ws3_id);

        // Deleting a workspace moves its tabs to the fallback workspace
        let fallback = manager.delete_workspace(&ws3_id).expect("should delete");
        assert_eq!(manager.get_tab(t1).unwrap().workspace_id, fallback);
        assert!(!manager.workspaces.iter().any(|w| w.id == ws3_id));
    }

    #[test]
    fn test_set_tab_pinned_and_move_reorders_within_workspace() {
        let mut manager = TabManager::new(5);
        let (t1, _) = manager.create_tab("https://one.example/");
        let (t2, _) = manager.create_tab("https://two.example/");
        let (t3, _) = manager.create_tab("https://three.example/");
        manager.get_tab_mut(t1).unwrap().is_pinned = true;

        // Drag regular tab t3 into pinned slot 0 -> becomes pinned before t1
        assert!(manager.set_tab_pinned_and_move(t3, true, 0));
        let pinned_ids: Vec<u64> = manager
            .tabs
            .iter()
            .filter(|t| t.is_pinned)
            .map(|t| t.id)
            .collect();
        assert_eq!(pinned_ids, vec![t3, t1]);

        // Drag pinned tab t3 back to regular slot 0 -> becomes unpinned before t2
        assert!(manager.set_tab_pinned_and_move(t3, false, 0));
        let reg_ids: Vec<u64> = manager
            .tabs
            .iter()
            .filter(|t| !t.is_pinned)
            .map(|t| t.id)
            .collect();
        assert_eq!(reg_ids, vec![t3, t2]);
    }

    #[test]
    fn test_keep_awake_session_immunity_and_toggle() {
        // Kept-awake tabs do not use up the limit, so a limit of 1 leaves room for one more.
        let mut manager = TabManager::new(1);
        let (t1, _) = manager.create_tab("https://docs.example/");

        // Toggle keep_awake_session on t1
        assert!(manager.toggle_keep_awake(t1));
        assert!(manager.get_tab(t1).unwrap().keep_awake_session);
        assert!(!manager.toggle_keep_awake(999));

        let (t2, hibernated) = manager.create_tab("https://news.example/");
        assert!(hibernated.is_empty());

        // Opening t3 must evict t2 instead of keep-awake t1
        let (t3, hibernated) = manager.create_tab("https://mail.example/");
        assert_eq!(hibernated, vec![t2]);
        assert!(!manager.get_tab(t1).unwrap().is_sleeping());
        assert!(manager.get_tab(t2).unwrap().is_sleeping());
        assert_eq!(manager.active_tab_id, Some(t3));

        // Idle timeout also skips keep_awake_session tabs even when long idle
        let two_hours_later = Instant::now() + Duration::from_secs(7200);
        let idle_hib = manager.hibernate_idle_older_than_at(5, None, true, true, two_hours_later);
        assert!(!idle_hib.contains(&t1));
        assert!(!manager.get_tab(t1).unwrap().is_sleeping());

        // Switching workspaces skips keep_awake_session tabs too
        let (_target, ws_hib) = manager.switch_workspace("work", true, true);
        assert!(!ws_hib.contains(&t1));
        assert!(!manager.get_tab(t1).unwrap().is_sleeping());

        // Toggling off restores normal hibernation eligibility
        assert!(!manager.toggle_keep_awake(t1));
        assert!(!manager.get_tab(t1).unwrap().keep_awake_session);
        let after_toggle_hib =
            manager.hibernate_idle_older_than_at(5, None, true, true, two_hours_later);
        assert!(after_toggle_hib.contains(&t1));
        assert!(manager.get_tab(t1).unwrap().is_sleeping());
    }

    #[test]
    fn test_active_work_typing_threshold_and_max_two_cap() {
        let mut manager = TabManager::new(5);
        let (t1, _) = manager.create_tab("https://form1.example/");
        let (t2, _) = manager.create_tab("https://form2.example/");
        let (t3, _) = manager.create_tab("https://form3.example/");

        // 4 chars is below threshold -> no active work grace yet
        for _ in 0..4 {
            manager.note_tab_typed_char(t1);
        }
        assert_eq!(manager.get_tab(t1).unwrap().typing_chars, 4);
        assert!(manager.get_tab(t1).unwrap().active_work_at.is_none());

        // 5th char triggers active work protection
        manager.note_tab_typed_char(t1);
        assert_eq!(manager.get_tab(t1).unwrap().typing_chars, 5);
        assert!(manager.get_tab(t1).unwrap().active_work_at.is_some());

        // Ensure strict ordering t1 < t2 < t3 without depending on large system uptime
        let now = Instant::now();
        if let Some(older) = now.checked_sub(Duration::from_millis(20)) {
            manager.get_tab_mut(t1).unwrap().active_work_at = Some(older);
        }
        for _ in 0..5 {
            manager.note_tab_typed_char(t2);
        }
        assert!(manager.get_tab(t1).unwrap().active_work_at.is_some());
        assert!(manager.get_tab(t2).unwrap().active_work_at.is_some());

        // Trigger active work on t3 -> cap of MAX_AUTO_ACTIVE_WORK_TABS (2) evicts oldest (t1)
        if let Some(mid) = now.checked_sub(Duration::from_millis(10)) {
            manager.get_tab_mut(t2).unwrap().active_work_at = Some(mid);
        }
        for _ in 0..5 {
            manager.note_tab_typed_char(t3);
        }
        assert!(manager.get_tab(t1).unwrap().active_work_at.is_none());
        assert_eq!(manager.get_tab(t1).unwrap().typing_chars, 0);
        assert!(manager.get_tab(t2).unwrap().active_work_at.is_some());
        assert!(manager.get_tab(t3).unwrap().active_work_at.is_some());

        // Manual clear resets both fields
        manager.clear_tab_active_work(t2);
        assert!(manager.get_tab(t2).unwrap().active_work_at.is_none());
        assert_eq!(manager.get_tab(t2).unwrap().typing_chars, 0);
    }

    #[test]
    fn test_lru_prefers_evicting_static_tabs_over_active_work_while_obeying_cap() {
        let mut manager = TabManager::new(2);
        let (t_work, _) = manager.create_tab("https://compose.example/");
        let (t_static, _) = manager.create_tab("https://article.example/");

        // Mark t_work as having active typed work, then set last_accessed so t_work is
        // strictly OLDER than t_static by last_accessed (proving static tabs evict first).
        for _ in 0..5 {
            manager.note_tab_typed_char(t_work);
        }
        let base = Instant::now();
        manager.get_tab_mut(t_work).unwrap().last_accessed = base;
        manager.get_tab_mut(t_static).unwrap().last_accessed = base + Duration::from_secs(1);

        // Opening t3 exceeds max_active_tabs (2): static tab MUST be evicted before active-work tab
        let (t3, hibernated) = manager.create_tab("https://search.example/");
        assert_eq!(hibernated, vec![t_static]);
        assert!(!manager.get_tab(t_work).unwrap().is_sleeping());
        assert!(manager.get_tab(t_static).unwrap().is_sleeping());
        assert_eq!(manager.active_memory_count(), 2);

        // Now mark t3 with active work too and open t4: max_active_tabs (2) MUST still be obeyed,
        // evicting the oldest active-work tab (t_work)
        for _ in 0..5 {
            manager.note_tab_typed_char(t3);
        }
        manager.get_tab_mut(t3).unwrap().last_accessed = base + Duration::from_secs(2);
        let (_t4, hibernated2) = manager.create_tab("https://fourth.example/");
        assert_eq!(hibernated2, vec![t_work]);
        assert!(manager.get_tab(t_work).unwrap().is_sleeping());
        assert!(manager.get_tab(t_work).unwrap().active_work_at.is_none());
        assert_eq!(manager.active_memory_count(), 2);
    }

    #[test]
    fn test_idle_hibernation_respects_active_work_grace_window() {
        let mut manager = TabManager::new(5);
        let (t_work, _) = manager.create_tab("https://editor.example/");
        let (t_static, _) = manager.create_tab("https://blog.example/");
        let (_t_active, _) = manager.create_tab("https://active.example/");

        for _ in 0..5 {
            manager.note_tab_typed_char(t_work);
        }
        let base = Instant::now();
        manager.get_tab_mut(t_work).unwrap().last_accessed = base;
        manager.get_tab_mut(t_work).unwrap().active_work_at = Some(base);
        manager.get_tab_mut(t_static).unwrap().last_accessed = base;

        // 15 minutes later (idle_timeout = 10 min, active-work grace = 30 min):
        // static tab hibernates, active-work tab stays alive
        let plus_15m = base + Duration::from_secs(15 * 60);
        let hib1 = manager.hibernate_idle_older_than_at(10, None, true, true, plus_15m);
        assert_eq!(hib1, vec![t_static]);
        assert!(!manager.get_tab(t_work).unwrap().is_sleeping());
        assert!(manager.get_tab(t_work).unwrap().active_work_at.is_some());

        // 31 minutes later (past ACTIVE_WORK_GRACE_SECS): t_work hibernates & clears active work
        let plus_31m = base + Duration::from_secs(ACTIVE_WORK_GRACE_SECS + 60);
        let hib2 = manager.hibernate_idle_older_than_at(10, None, true, true, plus_31m);
        assert_eq!(hib2, vec![t_work]);
        assert!(manager.get_tab(t_work).unwrap().is_sleeping());
        assert!(manager.get_tab(t_work).unwrap().active_work_at.is_none());
        assert_eq!(manager.get_tab(t_work).unwrap().typing_chars, 0);
    }

    #[test]
    fn test_active_work_protects_when_last_accessed_older_than_grace() {
        let mut manager = TabManager::new(5);
        let (t_work, _) = manager.create_tab("https://longform.example/");
        let (_t_active, _) = manager.create_tab("https://other.example/");

        // First verify note_typed_char refreshes last_accessed
        let before_type = Instant::now()
            .checked_sub(Duration::from_millis(50))
            .unwrap_or_else(Instant::now);
        manager.get_tab_mut(t_work).unwrap().last_accessed = before_type;
        for _ in 0..5 {
            manager.note_tab_typed_char(t_work);
        }
        assert!(manager.get_tab(t_work).unwrap().last_accessed >= before_type);

        // Simulate a tab whose last_accessed is >30m OLDER than active_work_at
        let base = Instant::now();
        let typed_at = base + Duration::from_secs(ACTIVE_WORK_GRACE_SECS + 600);
        manager.get_tab_mut(t_work).unwrap().last_accessed = base;
        manager.get_tab_mut(t_work).unwrap().active_work_at = Some(typed_at);

        // 5 minutes after typing (45 minutes after last_accessed):
        // must still be ActiveWork with 25m remaining and NOT hibernated!
        let five_min_after_typing = typed_at + Duration::from_secs(5 * 60);
        match manager.tab_wake_status_at(t_work, 10, true, true, five_min_after_typing) {
            TabWakeStatus::ActiveWork {
                remaining_secs,
                brightness,
            } => {
                assert_eq!(remaining_secs, 25 * 60);
                assert!((brightness - (25.0 / 30.0)).abs() < 0.01);
            }
            other => panic!("expected ActiveWork with 25m left, got {other:?}"),
        }
        let hib_early =
            manager.hibernate_idle_older_than_at(10, None, true, true, five_min_after_typing);
        assert!(hib_early.is_empty());
        assert!(!manager.get_tab(t_work).unwrap().is_sleeping());

        // 31 minutes after typing: grace expired -> NormalLive and hibernates cleanly
        let expired = typed_at + Duration::from_secs(ACTIVE_WORK_GRACE_SECS + 60);
        assert_eq!(
            manager.tab_wake_status_at(t_work, 10, true, true, expired),
            TabWakeStatus::NormalLive { remaining_secs: 0 }
        );
        let hib_late = manager.hibernate_idle_older_than_at(10, None, true, true, expired);
        assert_eq!(hib_late, vec![t_work]);
        assert!(manager.get_tab(t_work).unwrap().is_sleeping());
        assert!(manager.get_tab(t_work).unwrap().active_work_at.is_none());
    }

    #[test]
    fn test_tab_wake_status_priority_and_brightness_decay() {
        let mut manager = TabManager::new(10);
        manager.never_hibernate_hosts = vec!["mail.example".to_string()];

        let (t_work, _) = manager.create_tab("https://draft.example/");
        let (t_keep, _) = manager.create_tab("https://keep.example/");
        let (t_wl, _) = manager.create_tab("https://mail.example/");
        let (t_audio, _) = manager.create_tab("https://music.example/");
        let (t_pin, _) = manager.create_tab("https://pin.example/");
        let (t_normal, _) = manager.create_tab("https://read.example/");
        let t_sleep = manager.add_sleeping_tab("https://sleep.example/", "Sleep", false);
        let (t_active, _) = manager.create_tab("https://active.example/");

        manager.toggle_keep_awake(t_keep);
        manager.get_tab_mut(t_audio).unwrap().is_audio_playing = true;
        manager.get_tab_mut(t_pin).unwrap().is_pinned = true;

        assert_eq!(manager.tab_wake_status(999, 10, true, true), TabWakeStatus::Sleeping);
        assert_eq!(manager.tab_wake_status(t_sleep, 10, true, true), TabWakeStatus::Sleeping);
        assert_eq!(manager.tab_wake_status(t_active, 10, true, true), TabWakeStatus::Active);
        assert_eq!(
            manager.tab_wake_status(t_keep, 10, true, true),
            TabWakeStatus::Permanent {
                label: "Kept awake (until closed)"
            }
        );
        assert_eq!(
            manager.tab_wake_status(t_wl, 10, true, true),
            TabWakeStatus::Permanent {
                label: "Never hibernate"
            }
        );
        assert_eq!(
            manager.tab_wake_status(t_audio, 10, true, true),
            TabWakeStatus::Permanent {
                label: "Playing audio"
            }
        );
        assert_eq!(
            manager.tab_wake_status(t_pin, 10, true, true),
            TabWakeStatus::Permanent {
                label: "Pinned tab"
            }
        );

        let base = Instant::now();
        manager.get_tab_mut(t_normal).unwrap().last_accessed = base;
        assert_eq!(
            manager.tab_wake_status_at(t_normal, 10, true, true, base + Duration::from_secs(120)),
            TabWakeStatus::NormalLive {
                remaining_secs: 480
            }
        );

        // ActiveWork brightness decay: fresh -> 1.0, halfway -> 0.5, near-expiry -> clamped to 0.15
        for _ in 0..5 {
            manager.note_tab_typed_char(t_work);
        }
        manager.get_tab_mut(t_work).unwrap().last_accessed = base;
        manager.get_tab_mut(t_work).unwrap().active_work_at = Some(base);

        // Direct public API check on fresh active-work tab
        match manager.tab_wake_status(t_work, 10, true, true) {
            TabWakeStatus::ActiveWork {
                remaining_secs,
                brightness,
            } => {
                assert!(remaining_secs <= ACTIVE_WORK_GRACE_SECS);
                assert!(brightness >= 0.99 && brightness <= 1.0);
            }
            other => panic!("expected ActiveWork (live), got {other:?}"),
        }

        // Exact deterministic decay checks
        assert_eq!(
            manager.tab_wake_status_at(t_work, 10, true, true, base),
            TabWakeStatus::ActiveWork {
                remaining_secs: ACTIVE_WORK_GRACE_SECS,
                brightness: 1.0,
            }
        );
        assert_eq!(
            manager.tab_wake_status_at(
                t_work,
                10,
                true,
                true,
                base + Duration::from_secs(ACTIVE_WORK_GRACE_SECS / 2)
            ),
            TabWakeStatus::ActiveWork {
                remaining_secs: ACTIVE_WORK_GRACE_SECS / 2,
                brightness: 0.5,
            }
        );
        assert_eq!(
            manager.tab_wake_status_at(
                t_work,
                10,
                true,
                true,
                base + Duration::from_secs(ACTIVE_WORK_GRACE_SECS - 60)
            ),
            TabWakeStatus::ActiveWork {
                remaining_secs: 60,
                brightness: 0.15,
            }
        );
        assert_eq!(
            manager.tab_wake_status_at(
                t_work,
                10,
                true,
                true,
                base + Duration::from_secs(ACTIVE_WORK_GRACE_SECS + 10)
            ),
            TabWakeStatus::NormalLive { remaining_secs: 0 }
        );
    }

    #[test]
    fn test_c1_audio_stop_immediately_enforces_hibernation_limit() {
        let mut manager = TabManager::new(1);
        let (t_audio, _) = manager.create_tab("https://music.example/");
        assert!(manager.set_tab_audio_playing(t_audio, true).is_empty());

        // Opening t_active does not sleep t_audio while audio is playing.
        let (t_active, hibernated) = manager.create_tab("https://docs.example/");
        assert!(hibernated.is_empty());
        assert!(!manager.get_tab(t_audio).unwrap().is_sleeping());

        // Stopping audio clears the exemption and immediately hibernates t_audio.
        let slept = manager.set_tab_audio_playing(t_audio, false);
        assert_eq!(slept, vec![t_audio]);
        assert!(manager.get_tab(t_audio).unwrap().is_sleeping());
        assert!(!manager.get_tab(t_active).unwrap().is_sleeping());
    }

    #[test]
    fn test_c1_unpin_immediately_enforces_hibernation_limit() {
        let mut manager = TabManager::new(1);
        let (t_pin, _) = manager.create_tab("https://pinned.example/");
        let (pinned, hib1) = manager.toggle_pin_tab(t_pin);
        assert!(pinned);
        assert!(hib1.is_empty());

        let (t_active, hib2) = manager.create_tab("https://active.example/");
        assert!(hib2.is_empty());
        assert!(!manager.get_tab(t_pin).unwrap().is_sleeping());

        // Unpinning clears the exemption and immediately sleeps t_pin.
        let (pinned_after, slept) = manager.toggle_pin_tab(t_pin);
        assert!(!pinned_after);
        assert_eq!(slept, vec![t_pin]);
        assert!(manager.get_tab(t_pin).unwrap().is_sleeping());
        assert!(!manager.get_tab(t_active).unwrap().is_sleeping());
    }

    #[test]
    fn test_c1_clear_keep_awake_immediately_enforces_hibernation_limit() {
        let mut manager = TabManager::new(1);
        let (t_keep, _) = manager.create_tab("https://keep.example/");
        let (kept, hib1) = manager.toggle_keep_awake_with_limit(t_keep);
        assert!(kept);
        assert!(hib1.is_empty());

        let (t_active, hib2) = manager.create_tab("https://active.example/");
        assert!(hib2.is_empty());
        assert!(!manager.get_tab(t_keep).unwrap().is_sleeping());

        let (kept_after, slept) = manager.toggle_keep_awake_with_limit(t_keep);
        assert!(!kept_after);
        assert_eq!(slept, vec![t_keep]);
        assert!(manager.get_tab(t_keep).unwrap().is_sleeping());
        assert!(!manager.get_tab(t_active).unwrap().is_sleeping());
    }

    #[test]
    fn test_c1_disabling_keep_audio_or_pinned_settings_immediately_enforces_limit() {
        let mut manager = TabManager::new(1);
        let (t_audio, _) = manager.create_tab("https://radio.example/");
        manager.get_tab_mut(t_audio).unwrap().is_audio_playing = true;
        let (t_pin, _) = manager.create_tab("https://pin.example/");
        manager.get_tab_mut(t_pin).unwrap().is_pinned = true;
        let (t_active, hib) = manager.create_tab("https://active.example/");
        assert!(hib.is_empty());

        // Turning off keep_audio_awake sleeps t_audio immediately while t_pin stays awake.
        let slept_audio = manager.set_keep_audio_awake(false);
        assert_eq!(slept_audio, vec![t_audio]);
        assert!(manager.get_tab(t_audio).unwrap().is_sleeping());
        assert!(!manager.get_tab(t_pin).unwrap().is_sleeping());

        // Turning off keep_pinned_awake sleeps t_pin immediately while t_active stays awake.
        let slept_pin = manager.set_keep_pinned_awake(false);
        assert_eq!(slept_pin, vec![t_pin]);
        assert!(manager.get_tab(t_pin).unwrap().is_sleeping());
        assert!(!manager.get_tab(t_active).unwrap().is_sleeping());
    }

    #[test]
    fn test_c2_background_new_tab_stays_idle_and_records_hidden_since() {
        let mut manager = TabManager::new(3);
        let (t_active, _) = manager.create_tab("https://active.example/");
        assert_eq!(manager.active_tab_id, Some(t_active));
        assert!(manager.get_tab(t_active).unwrap().hidden_since.is_none());

        // Open background tab (switch_immediately == false): must NOT steal focus and must
        // start Idle with hidden_since recorded so visibility/freezing tracks it immediately.
        let (t_bg, _) = manager.create_tab_with_options("https://bg.example/", true, false);
        assert_eq!(manager.active_tab_id, Some(t_active));
        let bg = manager.get_tab(t_bg).unwrap();
        assert_eq!(bg.state, TabState::Idle);
        assert!(bg.hidden_since.is_some());
        assert!(!bg.is_frozen);

        // Switching to the background tab clears hidden_since & is_frozen.
        manager.get_tab_mut(t_bg).unwrap().is_frozen = true;
        let (ok, _) = manager.switch_to_tab(t_bg);
        assert!(ok);
        let bg_now = manager.get_tab(t_bg).unwrap();
        assert_eq!(bg_now.state, TabState::Active);
        assert!(!bg_now.is_frozen);
        assert!(bg_now.hidden_since.is_none());
        // Previously active tab is now idle with hidden_since set.
        assert!(manager.get_tab(t_active).unwrap().hidden_since.is_some());

        // Sleeping clears is_frozen and hidden_since.
        manager.get_tab_mut(t_active).unwrap().is_frozen = true;
        manager.get_tab_mut(t_active).unwrap().mark_sleeping();
        let slept = manager.get_tab(t_active).unwrap();
        assert!(!slept.is_frozen);
        assert!(slept.hidden_since.is_none());
    }

    #[test]
    fn test_global_unique_tab_panel_glance_and_devtools_ids_across_managers() {
        use std::collections::HashSet;

        let mut win1 = TabManager::new(5);
        let mut win2 = TabManager::new(5);

        let (w1_t1, _) = win1.create_tab("https://win1-a.example/");
        let (w2_t1, _) = win2.create_tab("https://win2-a.example/");
        let w1_glance = win1.reserve_tab_id();
        let w2_glance = win2.reserve_tab_id();
        let w1_panel = win1.reserve_tab_id();
        let w2_panel = win2.reserve_tab_id();
        let w1_sleep = win1.add_sleeping_tab("https://win1-sleep.example/", "Sleep", false);
        let w2_sleep = win2.add_sleeping_tab("https://win2-sleep.example/", "Sleep", false);
        let w1_dt = allocate_global_devtools_tab_id();
        let w2_dt = allocate_global_devtools_tab_id();

        let all = [
            w1_t1, w2_t1, w1_glance, w2_glance, w1_panel, w2_panel, w1_sleep, w2_sleep, w1_dt,
            w2_dt,
        ];
        let unique: HashSet<u64> = all.into_iter().collect();
        assert_eq!(
            unique.len(),
            all.len(),
            "all tab, glance, panel, and devtools IDs across windows must be globally unique"
        );

        for id in [w1_t1, w2_t1, w1_glance, w2_glance, w1_panel, w2_panel, w1_sleep, w2_sleep] {
            assert!(id >= 1, "global tab IDs must start at >= 1");
            assert!(
                !is_devtools_tab_id(id),
                "regular/glance/panel ID {id} must never overlap DevTools range"
            );
        }
        assert!(is_devtools_tab_id(w1_dt));
        assert!(is_devtools_tab_id(w2_dt));
        assert_ne!(w1_dt, w2_dt);
    }

    #[test]
    fn test_freeze_only_mode_skips_max_active_tabs_and_re_enforces_when_disabled() {
        let mut mgr = TabManager::new(2);
        mgr.freeze_only_mode = true;

        let (t1, h1) = mgr.create_tab("https://a.example/");
        let (t2, h2) = mgr.create_tab("https://b.example/");
        let (t3, h3) = mgr.create_tab("https://c.example/");
        let (t4, h4) = mgr.create_tab("https://d.example/");
        assert!(h1.is_empty() && h2.is_empty() && h3.is_empty() && h4.is_empty());
        assert!(!mgr.get_tab(t1).unwrap().is_sleeping());
        assert!(!mgr.get_tab(t2).unwrap().is_sleeping());
        assert!(!mgr.get_tab(t3).unwrap().is_sleeping());
        assert!(!mgr.get_tab(t4).unwrap().is_sleeping());

        // Turning Freeze Only off immediately enforces max_active_tabs = 2.
        mgr.freeze_only_mode = false;
        let hibernated = mgr.enforce_hibernation_limit();
        assert_eq!(hibernated.len(), 2);
        assert!(mgr.get_tab(t1).unwrap().is_sleeping());
        assert!(mgr.get_tab(t2).unwrap().is_sleeping());
        assert!(!mgr.get_tab(t4).unwrap().is_sleeping());
    }
}

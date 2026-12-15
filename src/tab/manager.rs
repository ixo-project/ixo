use super::tab_item::Tab;

#[derive(Debug)]
pub struct TabManager {
    pub tabs: Vec<Tab>,
    pub active_tab_id: Option<u64>,
    next_id: u64,
    pub max_active_tabs: usize,
    pub never_hibernate_hosts: Vec<String>,
}

impl TabManager {
    pub fn new(max_active_tabs: usize) -> Self {
        Self {
            tabs: Vec::new(),
            active_tab_id: None,
            next_id: 1,
            max_active_tabs: max_active_tabs.max(1),
            never_hibernate_hosts: Vec::new(),
        }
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

    pub fn reserve_tab_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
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
        if self.next_id <= id {
            self.next_id = id + 1;
        }
        if let Some(active_id) = self.active_tab_id {
            if let Some(active_tab) = self.get_tab_mut(active_id) {
                active_tab.mark_idle();
            }
        }
        let mut tab = Tab::new(id, url);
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
        let id = self.next_id;
        self.next_id += 1;

        let mut new_tab = Tab::new(id, url);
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

        if let Some(curr_active) = self.active_tab_id {
            if curr_active != id {
                if let Some(tab) = self.get_tab_mut(curr_active) {
                    tab.mark_idle();
                }
            }
        }

        if let Some(tab) = self.get_tab_mut(id) {
            tab.mark_active();
            self.active_tab_id = Some(id);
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

        if self.tabs.is_empty() {
            self.active_tab_id = None;
            return None;
        }

        if self.active_tab_id == Some(id) {
            let next_index = if index >= self.tabs.len() {
                self.tabs.len() - 1
            } else {
                index
            };
            let next_id = self.tabs[next_index].id;
            self.tabs[next_index].mark_active();
            self.active_tab_id = Some(next_id);
            self.enforce_hibernation_limit();
            Some(next_id)
        } else {
            self.active_tab_id
        }
    }

    /// Enforces max_active_tabs ceiling using LRU. Returns list of IDs put to sleep.
    pub fn enforce_hibernation_limit(&mut self) -> Vec<u64> {
        let loaded_count = self.tabs.iter().filter(|t| !t.is_sleeping()).count();
        if loaded_count <= self.max_active_tabs {
            return Vec::new();
        }

        let excess = loaded_count - self.max_active_tabs;

        // Candidate tabs ordered by least recent access (LRU)
        let mut candidates: Vec<(u64, std::time::Instant)> = self
            .tabs
            .iter()
            .filter(|t| {
                !t.is_sleeping()
                    && t.can_hibernate()
                    && !self.is_url_protected_from_hibernation(&t.url)
            })
            .map(|t| (t.id, t.last_accessed))
            .collect();

        candidates.sort_by_key(|&(_, accessed)| accessed);

        let to_hibernate: Vec<u64> = candidates.into_iter().take(excess).map(|(id, _)| id).collect();

        for id in &to_hibernate {
            if let Some(tab) = self.get_tab_mut(*id) {
                tab.mark_sleeping();
            }
        }

        to_hibernate
    }

    /// Returns the ID of the next tab in sequence.
    pub fn next_tab_id(&self) -> Option<u64> {
        if self.tabs.is_empty() {
            return None;
        }
        let current_id = self.active_tab_id?;
        let current_index = self.tabs.iter().position(|t| t.id == current_id)?;
        let next_index = (current_index + 1) % self.tabs.len();
        Some(self.tabs[next_index].id)
    }

    /// Returns the ID of the previous tab in sequence.
    pub fn prev_tab_id(&self) -> Option<u64> {
        if self.tabs.is_empty() {
            return None;
        }
        let current_id = self.active_tab_id?;
        let current_index = self.tabs.iter().position(|t| t.id == current_id)?;
        let prev_index = if current_index == 0 {
            self.tabs.len() - 1
        } else {
            current_index - 1
        };
        Some(self.tabs[prev_index].id)
    }

    /// Returns the next or previous tab ID ordered by most recent access.
    pub fn cycle_tab_mru(&mut self, forward: bool) -> Option<(u64, Vec<u64>)> {
        if self.tabs.len() < 2 {
            return None;
        }
        let mut by_recent: Vec<(u64, std::time::Instant)> =
            self.tabs.iter().map(|t| (t.id, t.last_accessed)).collect();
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
        if minutes == 0 {
            return Vec::new();
        }
        let cutoff = std::time::Duration::from_secs(minutes * 60);
        let active_id = self.active_tab_id;
        let protected: Vec<bool> = self
            .tabs
            .iter()
            .map(|t| self.is_url_protected_from_hibernation(&t.url))
            .collect();
        let mut hibernated = Vec::new();
        for (tab, is_protected) in self.tabs.iter_mut().zip(protected) {
            if !tab.is_sleeping()
                && Some(tab.id) != active_id
                && Some(tab.id) != split_tab_id
                && !(tab.is_audio_playing && keep_audio)
                && !(tab.is_pinned && keep_pinned)
                && !is_protected
                && tab.last_accessed.elapsed() >= cutoff
            {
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

    /// Moves `tab_id` to `target_index` within either pinned or regular tabs, preserving the other group.
    pub fn move_tab_to_group_index(
        &mut self,
        tab_id: u64,
        is_pinned: bool,
        target_index: usize,
    ) -> bool {
        let slots: Vec<usize> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| t.is_pinned == is_pinned)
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

    /// Adds a restored tab directly in Sleeping state (0 MB RAM until clicked).
    pub fn add_sleeping_tab(&mut self, url: &str, title: &str, is_pinned: bool) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let mut tab = Tab::new(id, url);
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
        for i in 1..=50 {
            manager.create_tab(format!("https://benchmark-site-{}.com", i));
        }

        assert_eq!(manager.tab_count(), 50);
        assert_eq!(manager.active_memory_count(), 3);
        assert_eq!(manager.sleeping_tab_count(), 47);

        // Verify that jumping to any older sleeping tab wakes it up while keeping total RAM count <= 3
        let target_tab = 15;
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
}

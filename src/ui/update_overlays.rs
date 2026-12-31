use std::time::Instant;

use iced::{clipboard, Task};

use crate::config::ShortcutConfig;
use crate::storage::{
    generate_strong_password, verify_primary_password, PermissionState, SitePermissionKind,
};
use crate::ui::app::{
    is_internal_page, last_cursor_pos, ActiveDrawer, ChromeContextMenu, IxoApp, Message,
    SettingsCategory, SuggestAction, TaskMgrContextTarget, TaskMgrRowId,
};

impl IxoApp {
    pub(super) fn try_update_overlays(&mut self, message: Message) -> Result<Task<Message>, Message> {
        let task: Task<Message> = match message {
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
                        iced::widget::operation::focus(self.url_input_id.clone()),
                        iced::widget::operation::select_all(self.url_input_id.clone()),
                    ])
                } else {
                    self.url_selected_all = false;
                    iced::widget::operation::focus(self.url_input_id.clone())
                }
            }
            Message::UrlSubmitted => {
                self.url_focused = false;
                self.url_selected_all = false;
                self.viewport_focused = true;
                let items = self.build_suggestions();
                if self.suggest_open && !items.is_empty() {
                    let idx = self.suggest_selected.min(items.len() - 1);
                    let _ = self.update(Message::ActivateSuggestion(idx));
                    return Ok(iced::widget::operation::focus(iced::widget::Id::new("__ixo_unfocus__")));
                }
                let q = self.url_input.clone();
                if !q.trim().is_empty() {
                    self.navigate_active(&q);
                }
                iced::widget::operation::focus(iced::widget::Id::new("__ixo_unfocus__"))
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
                            return Ok(self.update(Message::SwitchTab(*tid)));
                        }
                        SuggestAction::SwitchWorkspace(ws_id) => {
                            return Ok(self.update(Message::SwitchWorkspace(ws_id.clone())));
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
                    iced::widget::operation::focus(iced::widget::Id::new("__ixo_unfocus__"))
                } else {
                    self.url_focused = true;
                    self.viewport_focused = false;
                    self.split_focused = false;
                    iced::widget::operation::focus(self.url_input_id.clone())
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
                    .map(|t| t.url == "ixo://settings")
                    .unwrap_or(false);
                if on_settings || !self.config.general.onboarding_completed {
                    Task::none()
                } else {
                    self.url_focused = true;
                    self.viewport_focused = false;
                    self.split_focused = false;
                    iced::widget::operation::focus(self.url_input_id.clone())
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
                if let Some((active_id, host)) = self.tabs.active_tab().and_then(|t| {
                    crate::ui::favicon_cache::extract_host(&t.url).map(|h| (t.id, h))
                }) {
                    let next = !self.site_prefs.shield_enabled(&host);
                    self.site_prefs.set_shield_enabled(&host, next);
                    crate::filter::set_shield_enabled_for_host(&host, next);
                    self.broadcast_shield_state_to_webviews(
                        None,
                        Some((&host, next)),
                        Some(active_id),
                    );
                    self.pending_window_requests.push(super::app::WindowRequest::SyncSitePrefs {
                        reset_pwa_session: false,
                    });
                    self.pending_window_requests.push(super::app::WindowRequest::SyncShieldState {
                        global_enabled: None,
                        host_override: Some((host, next)),
                    });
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
                    .and_then(|t| crate::filter::extract_host_lower(&t.url))
                {
                    self.site_prefs.set_permission(&host, kind, state);
                    let allowed = state == PermissionState::Allow;
                    for tab in &self.tabs.tabs {
                        if let Some(ref wv) = tab.webview {
                            if crate::filter::extract_host_lower(&tab.url)
                                .map(|h| h == host)
                                .unwrap_or(false)
                            {
                                wv.sync_site_permission(&host, kind, state);
                                if kind == SitePermissionKind::Notifications {
                                    wv.resolve_notification_permission(allowed);
                                }
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::ClearActiveSiteCookies => {
                if let Some(url) = self.tabs.active_tab().map(|t| t.url.clone()) {
                    crate::engine::clear_site_cookies(&url);
                    if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                        wv.reload_ignore_cache();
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
    if (!window.__ixoOrigTexts) window.__ixoOrigTexts = new Map();
    const skip = new Set(['SCRIPT','STYLE','NOSCRIPT','CODE','PRE','TEXTAREA','INPUT','SVG']);
    const walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT, {{
      acceptNode(n) {{
        let p = n.parentElement;
        while (p) {{
          if (skip.has(p.tagName)) return NodeFilter.FILTER_REJECT;
          p = p.parentElement;
        }}
        const orig = window.__ixoOrigTexts.has(n) ? window.__ixoOrigTexts.get(n) : n.nodeValue;
        if (!orig || orig.trim().length < 2) return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      }}
    }});
    const nodes = [];
    let cur;
    while ((cur = walker.nextNode())) {{
      if (!window.__ixoOrigTexts.has(cur)) {{
        window.__ixoOrigTexts.set(cur, cur.nodeValue);
      }}
      nodes.push(cur);
    }}
    const batches = [];
    let batch = [];
    let charCount = 0;
    for (let i = 0; i < nodes.length; i++) {{
      const orig = window.__ixoOrigTexts.get(nodes[i]) || '';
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
                const orig = window.__ixoOrigTexts.get(node) || '';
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
  if (window.__ixoOrigTexts) {
    for (const [node, orig] of window.__ixoOrigTexts.entries()) {
      try { node.nodeValue = orig; } catch (e) {}
    }
    window.__ixoOrigTexts.clear();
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
                let next = (self.zoom_level + 0.5).min(5.0);
                self.set_active_tab_zoom(next);
                Task::none()
            }
            Message::ZoomOut => {
                let next = (self.zoom_level - 0.5).max(-3.0);
                self.set_active_tab_zoom(next);
                Task::none()
            }
            Message::ZoomReset => {
                self.set_active_tab_zoom(0.0);
                Task::none()
            }
            Message::OpenPrivacySettings => {
                self.site_shield_open = false;
                self.app_menu_open = false;
                self.settings_category = SettingsCategory::PrivacySecurity;
                self.open_tab_with_url("ixo://settings");
                Task::none()
            }
            Message::OpenFindBar => {
                self.app_menu_open = false;
                self.find_bar_open = true;
                iced::widget::operation::focus(self.find_input_id.clone())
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
                    return Ok(Task::none());
                }
                self.bookmark_popover_open = !self.bookmark_popover_open;
                self.pwa_popover_open = false;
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
            Message::TogglePwaPopover => {
                let Some(active) = self.tabs.active_tab() else {
                    return Ok(Task::none());
                };
                let active_url = active.url.clone();
                let active_id = active.id;
                let active_title = active.title.clone();
                if is_internal_page(&active_url) || active_url.is_empty() {
                    return Ok(Task::none());
                }
                let opened_from_menu = self.app_menu_open;
                self.pwa_popover_open = !self.pwa_popover_open;
                self.pwa_auto_prompt = None;
                self.bookmark_popover_open = false;
                self.engine_picker_open = false;
                self.app_menu_open = false;
                self.site_shield_open = false;
                self.site_perms_open = false;
                self.translate_open = false;
                self.tab_menu_id = None;
                self.pwa_status_msg = None;
                if self.pwa_popover_open {
                    if opened_from_menu {
                        self.popover_anchor_x = (self.window_width - 36.0).max(200.0);
                    } else {
                        self.cursor_pos = last_cursor_pos();
                        if self.cursor_pos.1 <= 76.0 {
                            self.popover_anchor_x = self.cursor_pos.0;
                        } else {
                            self.popover_anchor_x = (self.window_width - 36.0).max(200.0);
                        }
                    }
                    self.popover_anim = Some(Instant::now());
                    if let Some(installed) = self.pwa_store.find_for_url(&active_url) {
                        self.pwa_name_input = installed.name.clone();
                    } else if let Some(cand) = self.tab_pwa_candidates.get(&active_id) {
                        self.pwa_name_input = cand.name.clone();
                    } else if let Some(fb) =
                        crate::browser::pwa::PwaCandidate::from_page(&active_url, &active_title)
                    {
                        self.pwa_name_input = fb.name;
                    }
                }
                Task::none()
            }
            Message::PwaNameChanged(v) => {
                self.pwa_name_input = v;
                self.pwa_status_msg = None;
                Task::none()
            }
            Message::PwaToggleDesktopShortcut(v) => {
                self.pwa_add_desktop_shortcut = v;
                Task::none()
            }
            Message::ConfirmInstallPwa => {
                if self.pwa_installing {
                    return Ok(Task::none());
                }
                let Some(active) = self.tabs.active_tab() else {
                    return Ok(Task::none());
                };
                let candidate = self
                    .tab_pwa_candidates
                    .get(&active.id)
                    .cloned()
                    .or_else(|| {
                        crate::browser::pwa::PwaCandidate::from_page(&active.url, &active.title)
                    });
                let Some(cand) = candidate else {
                    self.pwa_status_msg = Some("This page cannot be installed as an app.".to_string());
                    return Ok(Task::none());
                };
                let custom_name = self.pwa_name_input.clone();
                let add_desktop_shortcut = self.pwa_add_desktop_shortcut;
                self.pwa_installing = true;
                self.pwa_status_msg = None;
                Task::perform(
                    async move {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let _ = std::thread::Builder::new()
                            .name("ixo-pwa-install".to_string())
                            .spawn(move || {
                                let _ = tx.send(crate::browser::pwa::install_pwa(
                                    &cand,
                                    &custom_name,
                                    add_desktop_shortcut,
                                ));
                            });
                        rx.recv()
                            .unwrap_or_else(|_| Err("Installer thread aborted".to_string()))
                    },
                    Message::PwaInstallFinished,
                )
            }
            Message::AcceptPwaAutoPrompt => {
                if self.pwa_installing {
                    return Ok(Task::none());
                }
                let Some(prompt) = self.pwa_auto_prompt.clone() else {
                    return Ok(Task::none());
                };
                let cand = prompt.candidate;
                let custom_name = cand.name.clone();
                let add_desktop_shortcut = self.pwa_add_desktop_shortcut;
                self.pwa_installing = true;
                self.pwa_status_msg = None;
                Task::perform(
                    async move {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let _ = std::thread::Builder::new()
                            .name("ixo-pwa-install".to_string())
                            .spawn(move || {
                                let _ = tx.send(crate::browser::pwa::install_pwa(
                                    &cand,
                                    &custom_name,
                                    add_desktop_shortcut,
                                ));
                            });
                        rx.recv()
                            .unwrap_or_else(|_| Err("Installer thread aborted".to_string()))
                    },
                    Message::PwaInstallFinished,
                )
            }
            Message::DismissPwaAutoPrompt => {
                if let Some(prompt) = self.pwa_auto_prompt.take() {
                    self.dismiss_pwa_prompt_for_host(&prompt.candidate.host);
                }
                self.pwa_status_msg = None;
                Task::none()
            }
            Message::PwaInstallFinished(res) => {
                self.pwa_installing = false;
                match res {
                    Ok(installed) => {
                        let win_cfg =
                            crate::browser::pwa::PwaWindowConfig::from_installed(&installed);
                        self.pwa_store.upsert(installed);
                        self.pwa_popover_open = false;
                        self.pwa_auto_prompt = None;
                        self.pwa_status_msg = None;
                        self.pending_window_requests
                            .push(super::app::WindowRequest::SyncPwaStore);
                        self.pending_window_requests
                            .push(super::app::WindowRequest::OpenAppWindow(win_cfg));
                    }
                    Err(err) => {
                        self.pwa_status_msg = Some(err);
                    }
                }
                Task::none()
            }
            Message::LaunchInstalledPwa(app_id) => {
                self.app_menu_open = false;
                self.pwa_popover_open = false;
                if let Some(app) = self.pwa_store.find_by_id(&app_id) {
                    let win_cfg = crate::browser::pwa::PwaWindowConfig::from_installed(app);
                    self.pending_window_requests
                        .push(super::app::WindowRequest::OpenAppWindow(win_cfg));
                }
                Task::none()
            }
            Message::UninstallInstalledPwa(app_id) => {
                self.pwa_popover_open = false;
                if let Some(removed) = self.pwa_store.remove_by_id(&app_id) {
                    crate::browser::pwa::uninstall_pwa_files(&removed);
                    self.pending_window_requests
                        .push(super::app::WindowRequest::SyncPwaStore);
                    if self
                        .pwa_app
                        .as_ref()
                        .is_some_and(|cur| cur.app_id == app_id)
                    {
                        self.pending_window_requests
                            .push(super::app::WindowRequest::CloseThisWindow);
                    }
                }
                Task::none()
            }
            Message::OpenPwaInBrowser => {
                let url = self
                    .tabs
                    .active_tab()
                    .map(|t| t.url.clone())
                    .or_else(|| self.pwa_app.as_ref().map(|p| p.start_url.clone()))
                    .unwrap_or_else(|| "ixo://start".to_string());
                let title = self.tabs.active_tab().map(|t| t.title.clone());
                self.pending_window_requests
                    .push(super::app::WindowRequest::OpenNewWindow { url, title });
                self.pending_window_requests
                    .push(super::app::WindowRequest::CloseThisWindow);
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
                if self.favicons.len() > crate::ui::favicon_cache::MAX_FAVICON_HANDLES {
                    self.prune_favicon_handles();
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
                if self.favicons.len() > crate::ui::favicon_cache::MAX_FAVICON_HANDLES {
                    self.prune_favicon_handles();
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
            Message::ToggleScratchpadDrawer => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.set_drawer(ActiveDrawer::Scratchpad);
                Task::none()
            }
            Message::ToggleAiDrawer => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.set_drawer(ActiveDrawer::Ai);
                Task::none()
            }
            Message::ToggleRemindersDrawer => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.set_drawer(ActiveDrawer::Reminders);
                Task::none()
            }
            Message::OpenRemindersDrawer => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.cmd_palette_open = false;
                if self.active_drawer != ActiveDrawer::Reminders {
                    self.set_drawer(ActiveDrawer::Reminders);
                }
                Task::none()
            }
            Message::ReminderTitleChanged(v) => {
                self.reminder_title_input = v;
                self.reminder_status = None;
                Task::none()
            }
            Message::ReminderWhenChanged(v) => {
                self.reminder_when_input = v;
                self.reminder_status = None;
                Task::none()
            }
            Message::ReminderRepeatChanged(v) => {
                self.reminder_repeat = v;
                Task::none()
            }
            Message::ReminderToggleAttachTab(v) => {
                self.reminder_attach_tab = v;
                Task::none()
            }
            Message::ReminderAdd => {
                let title = self.reminder_title_input.trim().to_string();
                let when_raw = self.reminder_when_input.trim().to_string();
                if title.is_empty() {
                    self.reminder_status = Some("Enter a reminder title.".to_string());
                    return Ok(Task::none());
                }
                match crate::storage::reminders::parse_due_input(&when_raw, chrono::Local::now()) {
                    Ok(due_at) => {
                        let tab_url = if self.reminder_attach_tab {
                            self.tabs
                                .active_tab()
                                .map(|t| t.url.clone())
                                .filter(|u| !is_internal_page(u))
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        match self.reminders.add(
                            title,
                            due_at,
                            self.reminder_repeat.clone(),
                            tab_url,
                        ) {
                            Ok(entry) => {
                                let ntfy_topic =
                                    crate::storage::reminders::sanitize_ntfy_topic(
                                        &self.config.ai.ntfy_topic,
                                    );
                                if !ntfy_topic.is_empty() {
                                    crate::storage::reminders::schedule_ntfy_push(
                                        &ntfy_topic,
                                        &entry,
                                    );
                                }
                                if self.gcal_connected {
                                    crate::browser::gcal::sync_reminder_async(
                                        entry.clone(),
                                        self.gcal_tx.clone(),
                                    );
                                }
                                self.reminder_status = Some(match (
                                    !ntfy_topic.is_empty(),
                                    self.gcal_connected,
                                ) {
                                    (true, true) => {
                                        "Saved + syncing to Google Calendar & ntfy.sh.".to_string()
                                    }
                                    (false, true) => {
                                        "Saved + syncing to Google Calendar…".to_string()
                                    }
                                    (true, false) => {
                                        "Reminder saved + scheduled to ntfy.sh.".to_string()
                                    }
                                    (false, false) => "Reminder saved.".to_string(),
                                });
                                self.reminder_title_input.clear();
                            }
                            Err(err) => {
                                self.reminder_status = Some(err);
                            }
                        }
                    }
                    Err(err) => {
                        self.reminder_status = Some(err);
                    }
                }
                Task::none()
            }
            Message::ReminderToggleDone(id) => {
                self.reminders.toggle_done(id);
                Task::none()
            }
            Message::ReminderDelete(id) => {
                self.reminders.delete(id);
                self.missed_reminders.retain(|r| r.id != id);
                Task::none()
            }
            Message::ReminderExportIcs(id) => {
                if let Some(entry) = self.reminders.entries.iter().find(|e| e.id == id).cloned() {
                    let ics = crate::storage::reminders::format_ics(&entry);
                    let default_name = format!("ixo-reminder-{}.ics", entry.id);
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&default_name)
                        .add_filter("Calendar (.ics)", &["ics"])
                        .save_file()
                    {
                        match std::fs::write(&path, ics) {
                            Ok(_) => {
                                self.reminder_status = Some("Exported .ics calendar file.".to_string());
                            }
                            Err(err) => {
                                self.reminder_status = Some(format!("Export failed: {err}"));
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::ReminderOpenGcal(id) => {
                if let Some(entry) = self.reminders.entries.iter().find(|e| e.id == id).cloned() {
                    let url = crate::browser::gcal::build_gcal_template_url(&entry);
                    self.open_tab_with_url(&url);
                }
                Task::none()
            }
            Message::ReminderOpenUrl(url) => {
                if !url.is_empty() {
                    self.open_tab_with_url(&url);
                }
                Task::none()
            }
            Message::ReminderDismissMissed => {
                self.missed_reminders.clear();
                Task::none()
            }
            Message::AiInputChanged(v) => {
                self.ai_input = v;
                Task::none()
            }
            Message::AiSendPrompt => {
                let prompt = std::mem::take(&mut self.ai_input);
                if !prompt.trim().is_empty() {
                    self.start_ai_request(prompt);
                }
                Task::none()
            }
            Message::AiRunSkill(cmd) => {
                self.web_ctx_menu = None;
                self.chrome_ctx_menu = None;
                self.cmd_palette_open = false;
                if self.active_drawer != ActiveDrawer::Ai {
                    self.set_drawer(ActiveDrawer::Ai);
                }
                self.start_ai_request(cmd);
                Task::none()
            }
            Message::AiClearChat => {
                self.ai_messages.clear();
                self.ai_error = None;
                self.ai_loading = false;
                self.ai_collected_contexts.clear();
                self.ai_expected_contexts = 0;
                self.ai_context_deadline = None;
                Task::none()
            }
            Message::AiToggleIncludePage(v) => {
                self.config.ai.include_page_context = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::AiToggleExtraTab(tid) => {
                if !self.ai_extra_tab_ids.remove(&tid) && self.ai_extra_tab_ids.len() < 2 {
                    self.ai_extra_tab_ids.insert(tid);
                }
                Task::none()
            }
            Message::AiOpenSettings => {
                self.settings_category = SettingsCategory::AiAssistant;
                self.open_tab_with_url("ixo://settings");
                Task::none()
            }
            Message::AiQuickEnableOllama => {
                self.config.ai.enabled = true;
                self.config.ai.provider = "ollama".to_string();
                self.config.ai.endpoint.clear();
                self.config.ai.model.clear();
                self.ai_endpoint_input.clear();
                self.ai_model_input.clear();
                self.ai_error = None;
                let _ = self.config.save();
                Task::none()
            }
            Message::ToggleReaderMode => {
                self.app_menu_open = false;
                self.chrome_ctx_menu = None;
                let default_dark = !self.is_light_theme();
                if let Some(tab) = self.tabs.active_tab() {
                    if crate::browser::reader::is_reader_eligible_url(&tab.url) {
                        if let Some(ref wv) = tab.webview {
                            let js = crate::browser::reader::build_reader_toggle_js(default_dark);
                            wv.execute_js(&js);
                        }
                    }
                }
                Task::none()
            }
            Message::ScratchpadAction(action) => {
                let is_edit = action.is_edit();
                self.scratchpad_content.perform(action);
                if is_edit {
                    let txt = self.scratchpad_content.text();
                    crate::browser::reader::save_scratchpad(&txt);
                    self.scratchpad_saved_at = Some(Instant::now());
                }
                Task::none()
            }
            Message::ScratchpadClipCurrentPage => {
                if let Some(tab) = self.tabs.active_tab() {
                    let line = crate::browser::reader::format_page_clip(&tab.title, &tab.url);
                    if !line.is_empty() {
                        let mut full = self.scratchpad_content.text();
                        if !full.is_empty() && !full.ends_with('\n') {
                            full.push('\n');
                        }
                        full.push_str(&line);
                        self.scratchpad_content =
                            iced::widget::text_editor::Content::with_text(&full);
                        crate::browser::reader::save_scratchpad(&full);
                        self.scratchpad_saved_at = Some(Instant::now());
                    }
                }
                Task::none()
            }
            Message::ScratchpadClipSelection(selected) => {
                self.web_ctx_menu = None;
                let (title, url) = self
                    .tabs
                    .active_tab()
                    .map(|t| (t.title.clone(), t.url.clone()))
                    .unwrap_or_default();
                let snippet = crate::browser::reader::format_selection_clip(&selected, &title, &url);
                if !snippet.is_empty() {
                    let mut full = self.scratchpad_content.text();
                    if !full.is_empty() && !full.ends_with('\n') {
                        full.push('\n');
                    }
                    full.push_str(&snippet);
                    self.scratchpad_content =
                        iced::widget::text_editor::Content::with_text(&full);
                    crate::browser::reader::save_scratchpad(&full);
                    self.scratchpad_saved_at = Some(Instant::now());
                }
                if self.active_drawer != ActiveDrawer::Scratchpad {
                    self.set_drawer(ActiveDrawer::Scratchpad);
                }
                Task::none()
            }
            Message::ScratchpadCopyAll => {
                let txt = self.scratchpad_content.text();
                return Ok(iced::clipboard::write(txt));
            }
            Message::ScratchpadClear => {
                self.scratchpad_content = iced::widget::text_editor::Content::new();
                crate::browser::reader::save_scratchpad("");
                self.scratchpad_saved_at = Some(Instant::now());
                Task::none()
            }
            Message::ToggleEcoPopover => {
                let next = !self.eco_popover_open;
                self.app_menu_open = false;
                self.workspace_popover_open = false;
                self.workspace_menu_open = false;
                self.cmd_palette_open = false;
                self.tools_popover_open = false;
                self.eco_popover_open = next;
                if next {
                    self.cached_process_ram_bytes = crate::engine::process_tree_memory_bytes();
                    self.last_mem_poll = Instant::now();
                }
                Task::none()
            }
            Message::ToggleToolsPopover => {
                let next = !self.tools_popover_open;
                self.app_menu_open = false;
                self.workspace_popover_open = false;
                self.workspace_menu_open = false;
                self.cmd_palette_open = false;
                self.eco_popover_open = false;
                self.video_dl_popover_open = false;
                self.tools_popover_open = next;
                Task::none()
            }
            Message::ToggleVideoDownloadPopover => {
                let next = !self.video_dl_popover_open;
                self.app_menu_open = false;
                self.workspace_popover_open = false;
                self.workspace_menu_open = false;
                self.cmd_palette_open = false;
                self.eco_popover_open = false;
                self.tools_popover_open = false;
                self.video_dl_status = None;
                self.video_dl_popover_open = next;
                if next {
                    self.video_dl_has_ytdlp = Some(
                        crate::browser::video_download::find_yt_dlp().is_some(),
                    );
                }
                Task::none()
            }
            Message::StartVideoDownload(quality) => {
                if let Some(tab) = self.tabs.active_tab() {
                    let url = tab.url.clone();
                    if let Some(site) = crate::browser::video_download::detect_video_site(&url) {
                        let dest_dir = crate::storage::effective_downloads_dir();
                        match crate::browser::video_download::start_video_download(
                            url,
                            site,
                            quality,
                            dest_dir,
                            self.engine_tx.clone(),
                        ) {
                            Ok(_) => {
                                self.video_dl_popover_open = false;
                                self.video_dl_status = None;
                                self.downloads_popover_open = true;
                                self.dl_pop_anim = Some((Instant::now(), true));
                            }
                            Err(err) => {
                                self.video_dl_has_ytdlp = Some(false);
                                self.video_dl_status = Some((true, err));
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::InstallYtDlp => {
                if self.video_dl_installing {
                    return Ok(Task::none());
                }
                self.video_dl_installing = true;
                self.video_dl_status =
                    Some((false, "Downloading official yt-dlp binary…".to_string()));
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(crate::browser::video_download::install_yt_dlp_managed());
                });
                Task::perform(
                    async move {
                        rx.await
                            .unwrap_or_else(|_| Err("Installer thread terminated.".to_string()))
                    },
                    Message::YtDlpInstallFinished,
                )
            }
            Message::YtDlpInstallFinished(res) => {
                self.video_dl_installing = false;
                match res {
                    Ok(()) => {
                        self.video_dl_has_ytdlp = Some(true);
                        self.video_dl_status = Some((false, "yt-dlp installed! Pick a quality above.".to_string()));
                    }
                    Err(err) => {
                        self.video_dl_has_ytdlp = Some(false);
                        self.video_dl_status = Some((true, err));
                    }
                }
                Task::none()
            }
            Message::CopyVideoInstallHint => {
                let hint = crate::browser::video_download::install_hint();
                self.video_dl_status = Some((false, "Copied install command to clipboard.".to_string()));
                iced::clipboard::write(hint.to_string())
            }
            Message::FreeRamNow => {
                let before = crate::engine::process_tree_memory_bytes();
                let active_id = self.tabs.active_tab_id;
                let split_id = self.split_tab_id;
                let keep_audio = self.config.performance.keep_audio_awake;
                let keep_pinned = self.config.performance.keep_pinned_awake;
                let protected: Vec<bool> = self
                    .tabs
                    .tabs
                    .iter()
                    .map(|t| self.tabs.is_url_protected_from_hibernation(&t.url))
                    .collect();
                let mut slept_tabs = 0usize;
                for (tab, is_prot) in self.tabs.tabs.iter_mut().zip(protected) {
                    if !tab.is_sleeping()
                        && Some(tab.id) != active_id
                        && Some(tab.id) != split_id
                        && !tab.keep_awake_session
                        && !(tab.is_audio_playing && keep_audio)
                        && !(tab.is_pinned && keep_pinned)
                        && !is_prot
                    {
                        tab.detach_webview();
                        self.hover_thumbs.remove(&tab.id);
                        slept_tabs += 1;
                    }
                }
                // Also sleep inactive Web Panels to reclaim their renderer RAM
                let active_wp = match self.active_drawer {
                    ActiveDrawer::WebPanel(i) => Some(i),
                    _ => None,
                };
                let stale_wps: Vec<usize> = self
                    .web_panel_views
                    .keys()
                    .copied()
                    .filter(|&i| Some(i) != active_wp)
                    .collect();
                for idx in stale_wps {
                    if let Some(live) = self.web_panel_views.remove(&idx) {
                        crate::ui::viewport::evict_gpu_tab(live.tab_id);
                        crate::filter::clear_tab_blocked_count(live.tab_id);
                        live.webview.close_now();
                    }
                }
                // Immediately release hidden DevTools webview (don't wait for the grace timer)
                // and finalize any closing Glance preview.
                if !self.devtools_open {
                    if let Some(dt) = self.devtools_webview.take() {
                        dt.close_now();
                        crate::ui::viewport::evict_gpu_tab(self.devtools_tab_id);
                        crate::filter::clear_tab_blocked_count(self.devtools_tab_id);
                        self.devtools_target_tab = None;
                        self.devtools_hidden_since = None;
                    }
                }
                if self.glance.as_ref().is_some_and(|g| g.closing_at.is_some()) {
                    self.finalize_close_glance();
                }
                crate::ui::app::trim_process_heap();
                self.spawn_manual_memory_reclaim(slept_tabs, before);
                let pending_msg = if slept_tabs > 0 {
                    format!("Slept {slept_tabs} tab(s) · Reclaiming memory…")
                } else {
                    "Reclaiming memory…".to_string()
                };
                let pending_clone = pending_msg.clone();
                self.free_ram_toast = Some((Instant::now(), pending_msg));
                if self.task_mgr_open {
                    self.task_mgr_status = Some((Instant::now(), pending_clone));
                }
                Task::none()
            }
            Message::OpenTaskManager => {
                self.eco_popover_open = false;
                self.app_menu_open = false;
                self.workspace_popover_open = false;
                self.workspace_menu_open = false;
                self.cmd_palette_open = false;
                self.tab_menu_id = None;
                self.web_ctx_menu = None;
                self.chrome_ctx_menu = None;
                self.task_mgr_ctx_menu = None;
                self.set_task_mgr_open(true);
                self.task_mgr_poll_count = 0;
                self.task_mgr_expanded.insert("group:os".to_string());
                if let Some(aid) = self.tabs.active_tab_id {
                    self.task_mgr_expanded.insert(format!("tab:{aid}"));
                    self.task_mgr_selected = Some(TaskMgrRowId::Tab(aid));
                }
                self.spawn_task_manager_refresh();
                Task::none()
            }
            Message::CloseTaskManager => {
                self.set_task_mgr_open(false);
                self.task_mgr_ctx_menu = None;
                Task::none()
            }
            Message::RefreshTaskManager => {
                self.task_mgr_ctx_menu = None;
                self.spawn_task_manager_refresh();
                Task::none()
            }
            Message::TaskMgrToggleExpand(key) => {
                self.task_mgr_ctx_menu = None;
                if !self.task_mgr_expanded.remove(&key) {
                    self.task_mgr_expanded.insert(key);
                }
                Task::none()
            }
            Message::TaskMgrSelect(row_id) => {
                self.task_mgr_ctx_menu = None;
                self.task_mgr_selected = Some(row_id);
                Task::none()
            }
            Message::TaskMgrSetSort(col) => {
                self.task_mgr_ctx_menu = None;
                if self.task_mgr_sort == col {
                    self.task_mgr_sort_desc = !self.task_mgr_sort_desc;
                } else {
                    self.task_mgr_sort = col;
                    self.task_mgr_sort_desc = matches!(
                        col,
                        crate::ui::app::TaskMgrSort::Memory | crate::ui::app::TaskMgrSort::Cpu
                    );
                }
                Task::none()
            }
            Message::TaskMgrOpenCtxMenu(target) => {
                self.cursor_pos = last_cursor_pos();
                let (cx, cy) = self.cursor_pos;
                self.task_mgr_selected = Some(match &target {
                    TaskMgrContextTarget::Tab { tab_id, .. } => TaskMgrRowId::Tab(*tab_id),
                    TaskMgrContextTarget::WebPanel { idx, .. } => TaskMgrRowId::WebPanel(*idx),
                    TaskMgrContextTarget::OsProcess { pid, .. } => TaskMgrRowId::OsProc(*pid),
                    TaskMgrContextTarget::CdpTarget { target_id, .. } => {
                        TaskMgrRowId::CdpTarget(target_id.clone())
                    }
                });
                self.task_mgr_ctx_menu = Some((target, cx, cy));
                Task::none()
            }
            Message::TaskMgrCloseCtxMenu => {
                self.task_mgr_ctx_menu = None;
                Task::none()
            }
            Message::TaskMgrEndSelected => {
                self.task_mgr_ctx_menu = None;
                match self.task_mgr_selected.clone() {
                    Some(TaskMgrRowId::OsProc(pid)) => {
                        return Ok(self.update(Message::TaskMgrEndProcess(pid)));
                    }
                    Some(TaskMgrRowId::Tab(tid)) => {
                        return Ok(self.update(Message::TaskMgrCloseTab(tid)));
                    }
                    Some(TaskMgrRowId::WebPanel(idx)) => {
                        return Ok(self.update(Message::TaskMgrSleepPanel(idx)));
                    }
                    Some(TaskMgrRowId::CdpTarget(target_id)) => {
                        return Ok(self.update(Message::TaskMgrCloseCdpTarget(target_id)));
                    }
                    _ => Task::none(),
                }
            }
            Message::TaskMgrEndProcess(pid) => {
                self.task_mgr_ctx_menu = None;
                let proc_name = self
                    .task_mgr_snapshot
                    .as_ref()
                    .and_then(|s| s.processes.iter().find(|p| p.pid == pid))
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "Process".to_string());
                match crate::engine::terminate_child_process(pid) {
                    Ok(()) => {
                        self.task_mgr_status = Some((
                            Instant::now(),
                            format!("Terminated {proc_name} (PID {pid})"),
                        ));
                        self.spawn_task_manager_refresh_delayed(220);
                    }
                    Err(e) => {
                        self.task_mgr_status = Some((Instant::now(), e));
                    }
                }
                Task::none()
            }
            Message::TaskMgrCloseCdpTarget(target_id) => {
                self.task_mgr_ctx_menu = None;
                let port = crate::engine::cdp_port();
                match crate::engine::close_cdp_target(port, &target_id) {
                    Ok(()) => {
                        self.task_mgr_status =
                            Some((Instant::now(), "Closed Chromium target".to_string()));
                        self.spawn_task_manager_refresh_delayed(220);
                    }
                    Err(e) => {
                        self.task_mgr_status = Some((Instant::now(), e));
                    }
                }
                Task::none()
            }
            Message::TaskMgrFocusTab(tid) => {
                self.task_mgr_ctx_menu = None;
                self.set_task_mgr_open(false);
                if let Some(ws_id) = self.tabs.get_tab(tid).map(|t| t.workspace_id.clone()) {
                    if ws_id != self.tabs.active_workspace_id {
                        let _ = self.update(Message::SwitchWorkspace(ws_id));
                    }
                }
                return Ok(self.update(Message::SwitchTab(tid)));
            }
            Message::TaskMgrSleepTab(tid) => {
                self.task_mgr_ctx_menu = None;
                if self.tabs.active_tab_id == Some(tid) || self.split_tab_id == Some(tid) {
                    self.task_mgr_status = Some((
                        Instant::now(),
                        "Cannot hibernate the active visible tab — close or switch tabs first."
                            .to_string(),
                    ));
                    return Ok(Task::none());
                }
                let title = self
                    .tabs
                    .get_tab(tid)
                    .map(|t| t.title.clone())
                    .unwrap_or_else(|| "Tab".to_string());
                let _ = self.update(Message::SleepTab(tid));
                self.hover_thumbs.remove(&tid);
                crate::ui::app::trim_process_heap();
                self.task_mgr_status = Some((
                    Instant::now(),
                    format!("Hibernated '{title}' · 0 MB"),
                ));
                self.spawn_task_manager_refresh_delayed(200);
                Task::none()
            }
            Message::TaskMgrWakeTab(tid) => {
                self.task_mgr_ctx_menu = None;
                if let Some(t) = self.tabs.get_tab(tid) {
                    if t.is_sleeping() {
                        let sz = self.viewport_size;
                        self.ensure_tab_webview(tid, sz);
                        self.sync_tab_visibility();
                        self.task_mgr_status =
                            Some((Instant::now(), "Woke tab into background".to_string()));
                        self.spawn_task_manager_refresh_delayed(350);
                    }
                }
                Task::none()
            }
            Message::TaskMgrReloadTab(tid) => {
                self.task_mgr_ctx_menu = None;
                let _ = self.update(Message::ReloadTab(tid));
                self.task_mgr_status = Some((Instant::now(), "Reloading tab…".to_string()));
                self.spawn_task_manager_refresh_delayed(350);
                Task::none()
            }
            Message::TaskMgrCloseTab(tid) => {
                self.task_mgr_ctx_menu = None;
                let title = self
                    .tabs
                    .get_tab(tid)
                    .map(|t| t.title.clone())
                    .unwrap_or_else(|| "Tab".to_string());
                let _ = self.update(Message::CloseTab(tid));
                if self.task_mgr_selected == Some(TaskMgrRowId::Tab(tid)) {
                    self.task_mgr_selected = self.tabs.active_tab_id.map(TaskMgrRowId::Tab);
                }
                self.task_mgr_status = Some((Instant::now(), format!("Closed tab '{title}'")));
                self.spawn_task_manager_refresh_delayed(220);
                Task::none()
            }
            Message::TaskMgrOpenPanel(idx) => {
                self.task_mgr_ctx_menu = None;
                self.set_task_mgr_open(false);
                return Ok(self.update(Message::ToggleWebPanel(idx)));
            }
            Message::TaskMgrSleepPanel(idx) => {
                self.task_mgr_ctx_menu = None;
                let title = self
                    .config
                    .web_panels
                    .get(idx)
                    .map(|p| p.title.clone())
                    .unwrap_or_else(|| "Side Panel".to_string());
                self.sleep_web_panel(idx);
                self.task_mgr_status = Some((
                    Instant::now(),
                    format!("Slept Side Panel '{title}' · 0 MB"),
                ));
                self.spawn_task_manager_refresh_delayed(200);
                Task::none()
            }
            Message::OpenCommandPalette => {
                self.app_menu_open = false;
                self.eco_popover_open = false;
                self.workspace_popover_open = false;
                self.workspace_menu_open = false;
                self.suggest_open = false;
                self.viewport_focused = false;
                self.split_focused = false;
                self.url_focused = false;
                self.cmd_palette_open = true;
                self.cmd_palette_query.clear();
                self.cmd_palette_selected = 0;
                return Ok(iced::widget::operation::focus(
                    self.cmd_palette_input_id.clone(),
                ));
            }
            Message::CloseCommandPalette => {
                self.cmd_palette_open = false;
                self.cmd_palette_query.clear();
                self.cmd_palette_selected = 0;
                Task::none()
            }
            Message::CommandPaletteQueryChanged(q) => {
                self.cmd_palette_query = q;
                self.cmd_palette_selected = 0;
                Task::none()
            }
            Message::CommandPaletteMove(delta) => {
                let len = self.build_command_palette_items().len();
                if len > 0 {
                    let cur = self.cmd_palette_selected as i32;
                    let next = (cur + delta).rem_euclid(len as i32) as usize;
                    self.cmd_palette_selected = next;
                }
                Task::none()
            }
            Message::CommandPaletteSubmit => {
                let idx = self.cmd_palette_selected;
                return Ok(self.update(Message::CommandPaletteExecute(idx)));
            }
            Message::CommandPaletteExecute(idx) => {
                let items = self.build_command_palette_items();
                self.cmd_palette_open = false;
                self.cmd_palette_query.clear();
                self.cmd_palette_selected = 0;
                if let Some(item) = items.into_iter().nth(idx) {
                    return Ok(self.update(item.action));
                }
                Task::none()
            }
            Message::ToggleCustomizeDrawer => {
                self.chrome_ctx_menu = None;
                self.set_drawer(ActiveDrawer::Customize);
                Task::none()
            }
            Message::ToggleWebPanel(idx) => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.web_panel_menu = None;
                if idx < self.config.web_panels.len() {
                    self.set_drawer(ActiveDrawer::WebPanel(idx));
                }
                Task::none()
            }
            Message::ToggleAddWebPanel => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.web_panel_menu = None;
                self.set_drawer(ActiveDrawer::AddWebPanel);
                Task::none()
            }
            Message::WebPanelUrlInputChanged(v) => {
                self.web_panel_url_input = v;
                Task::none()
            }
            Message::AddWebPanelSubmit => {
                let raw = self.web_panel_url_input.trim().to_string();
                if !raw.is_empty() && self.config.web_panels.len() < 6 {
                    let url = if raw.starts_with("http://") || raw.starts_with("https://") {
                        raw
                    } else {
                        format!("https://{raw}")
                    };
                    let title = crate::ui::favicon_cache::extract_host(&url)
                        .unwrap_or_else(|| url.clone());
                    let _ = self.favicons.get_or_fetch(&url);
                    self.config
                        .web_panels
                        .push(crate::config::WebPanelConfig { title, url });
                    let _ = self.config.save();
                    self.web_panel_url_input.clear();
                    let new_idx = self.config.web_panels.len() - 1;
                    self.set_drawer(ActiveDrawer::WebPanel(new_idx));
                }
                Task::none()
            }
            Message::PinCurrentPageAsWebPanel => {
                if self.config.web_panels.len() < 6 {
                    if let Some(tab) = self.tabs.active_tab() {
                        if tab.url.starts_with("http://") || tab.url.starts_with("https://") {
                            let url = tab.url.clone();
                            let title = if !tab.title.trim().is_empty() {
                                tab.title.clone()
                            } else {
                                crate::ui::favicon_cache::extract_host(&url)
                                    .unwrap_or_else(|| url.clone())
                            };
                            let _ = self.favicons.get_or_fetch(&url);
                            self.config
                                .web_panels
                                .push(crate::config::WebPanelConfig { title, url });
                            let _ = self.config.save();
                            let new_idx = self.config.web_panels.len() - 1;
                            self.set_drawer(ActiveDrawer::WebPanel(new_idx));
                        }
                    }
                }
                Task::none()
            }
            Message::RemoveWebPanel(idx) => {
                self.web_panel_menu = None;
                if idx < self.config.web_panels.len() {
                    if let Some(live) = self.web_panel_views.remove(&idx) {
                        crate::ui::viewport::evict_gpu_tab(live.tab_id);
                        crate::filter::clear_tab_blocked_count(live.tab_id);
                        live.webview.close_now();
                    }
                    // Shift indices > idx down by 1 in web_panel_views.
                    let shifted: Vec<(usize, super::app::LiveWebPanel)> = self
                        .web_panel_views
                        .drain()
                        .map(|(k, v)| (if k > idx { k - 1 } else { k }, v))
                        .collect();
                    for (k, v) in shifted {
                        self.web_panel_views.insert(k, v);
                    }
                    self.config.web_panels.remove(idx);
                    let _ = self.config.save();
                    if matches!(self.active_drawer, ActiveDrawer::WebPanel(i) if i >= self.config.web_panels.len() || i == idx)
                    {
                        self.set_drawer(ActiveDrawer::None);
                    }
                }
                Task::none()
            }
            Message::SleepWebPanel(idx) => {
                self.web_panel_menu = None;
                self.sleep_web_panel(idx);
                Task::none()
            }
            Message::ReloadWebPanel(idx) => {
                self.web_panel_menu = None;
                if let Some(live) = self.web_panel_views.get_mut(&idx) {
                    if live.is_frozen {
                        live.is_frozen = false;
                        if let Some(url) = live
                            .webview
                            .current_url()
                            .or_else(|| self.config.web_panels.get(idx).map(|c| c.url.clone()))
                        {
                            crate::ui::app::spawn_cdp_set_tab_frozen(url, false);
                        }
                    }
                    live.webview.reload();
                }
                Task::none()
            }
            Message::OpenWebPanelInTab(idx) => {
                self.web_panel_menu = None;
                let url = self
                    .web_panel_views
                    .get(&idx)
                    .and_then(|live| live.webview.current_url())
                    .or_else(|| self.config.web_panels.get(idx).map(|c| c.url.clone()));
                if let Some(u) = url {
                    self.set_drawer(ActiveDrawer::None);
                    self.open_tab_with_url(&u);
                }
                Task::none()
            }
            Message::OpenWebPanelMenu(idx) => {
                self.tab_menu_id = None;
                self.chrome_ctx_menu = None;
                self.web_ctx_menu = None;
                self.web_panel_menu = if self.web_panel_menu.map(|(i, _, _)| i) == Some(idx) {
                    None
                } else {
                    let (cx, cy) = super::app::last_cursor_pos();
                    Some((idx, cx, cy))
                };
                Task::none()
            }
            Message::StartWebPanelResize => {
                self.resizing_web_panel = true;
                self.drawer_anim = None;
                Task::none()
            }
            Message::InstallUserscriptFile => super::app::open_file_dialog(
                super::app::FileDialogPurpose::Userscript,
                || {
                    rfd::FileDialog::new()
                        .set_title("Install Userscript (.user.js)")
                        .add_filter("Userscript", &["js"])
                        .pick_file()
                },
            ),
            Message::FileDialogPicked(super::app::FileDialogPurpose::Userscript, picked) => {
                if let Some(path) = picked {
                    match crate::browser::extensions::ExtensionStore::install_userscript(&path) {
                        Ok(rec) => {
                            self.extensions_list =
                                crate::browser::extensions::ExtensionStore::snapshot();
                            self.extensions_status_msg = Some(format!(
                                "Installed '{}' — reload matching tabs to apply.",
                                rec.name
                            ));
                        }
                        Err(e) => {
                            self.extensions_status_msg = Some(e);
                        }
                    }
                }
                Task::none()
            }
            Message::InstallUnpackedExtension => super::app::open_file_dialog(
                super::app::FileDialogPurpose::UnpackedExtension,
                || {
                    rfd::FileDialog::new()
                        .set_title("Load Unpacked Extension (folder with manifest.json)")
                        .pick_folder()
                },
            ),
            Message::FileDialogPicked(super::app::FileDialogPurpose::UnpackedExtension, picked) => {
                if let Some(dir) = picked {
                    // Copying the folder can take a while (big extensions, slow disks), so it
                    // runs off the UI thread like Web Store installs.
                    self.extensions_status_msg = Some("Loading unpacked extension…".to_string());
                    let tx_c = self.engine_tx.clone();
                    let _ = std::thread::Builder::new()
                        .name("ixo-ext-unpacked-install".to_string())
                        .spawn(move || {
                            let res = crate::browser::extensions::ExtensionStore::install_chrome_unpacked(&dir)
                                .map(|r| r.name);
                            let _ = tx_c.send(crate::engine::EngineEvent::ChromeExtensionInstalled(res));
                        });
                }
                Task::none()
            }
            Message::ToggleExtension(id, enabled) => {
                crate::browser::extensions::ExtensionStore::toggle(&id, enabled);
                self.extensions_list = crate::browser::extensions::ExtensionStore::snapshot();
                let apply_hint = if self.is_chrome_extension(&id) {
                    "restart Ixo to apply"
                } else {
                    "reload matching tabs to apply"
                };
                self.extensions_status_msg = Some(if enabled {
                    format!("Extension enabled — {apply_hint}.")
                } else {
                    format!("Extension disabled — {apply_hint}.")
                });
                Task::none()
            }
            Message::RemoveExtension(id) => {
                let was_chrome = self.is_chrome_extension(&id);
                crate::browser::extensions::ExtensionStore::remove(&id);
                self.extensions_list = crate::browser::extensions::ExtensionStore::snapshot();
                self.extensions_status_msg = Some(if was_chrome {
                    "Extension removed — restart Ixo to unload it.".to_string()
                } else {
                    "Extension removed.".to_string()
                });
                Task::none()
            }
            Message::ExtensionUrlInputChanged(v) => {
                self.extensions_url_input = v;
                Task::none()
            }
            Message::InstallExtensionFromUrl => {
                let url = self.extensions_url_input.trim().to_string();
                if !url.is_empty() {
                    self.extensions_url_input.clear();
                    let tx_c = self.engine_tx.clone();
                    if crate::browser::extensions::parse_store_extension_id(&url).is_some() {
                        self.extensions_status_msg =
                            Some("Downloading Chrome extension from the Web Store…".to_string());
                        let _ = std::thread::Builder::new()
                            .name("ixo-ext-store-install".to_string())
                            .spawn(move || {
                                let res = crate::browser::extensions::ExtensionStore::install_chrome_store(&url)
                                    .map(|r| r.name);
                                let _ = tx_c.send(crate::engine::EngineEvent::ChromeExtensionInstalled(res));
                            });
                        return Ok(Task::none());
                    }
                    self.extensions_status_msg = Some("Downloading & installing userscript…".to_string());
                    let _ = std::thread::Builder::new()
                        .name("ixo-ext-url-install".to_string())
                        .spawn(move || {
                            let res =
                                crate::browser::extensions::ExtensionStore::install_userscript_url(
                                    &url,
                                )
                                .map(|r| r.name);
                            let _ = tx_c.send(crate::engine::EngineEvent::UserscriptInstalled(res));
                        });
                }
                Task::none()
            }
            Message::ExtensionSearchChanged(v) => {
                self.extensions_search = v;
                Task::none()
            }
            Message::SearchWebStore => {
                let url = crate::browser::extensions::web_store_search_url(&self.extensions_search);
                self.open_tab_with_url(&url);
                Task::none()
            }
            Message::InstallStorePick(store_id) => {
                self.start_store_install(store_id, true);
                Task::none()
            }
            Message::AddCurrentStorePageExtension => {
                if let Some(id) = self
                    .tabs
                    .active_tab()
                    .and_then(|t| crate::browser::extensions::web_store_detail_id(&t.url))
                {
                    self.start_store_install(id, false);
                    // The progress and the result show on the Extensions page.
                    return Ok(self.update(Message::OpenInternalPage("ixo://extensions".to_string())));
                }
                Task::none()
            }
            Message::OpenExtensionPage(id) => {
                let page = self
                    .extensions_list
                    .iter()
                    .find(|e| e.id == id)
                    .and_then(crate::browser::extensions::chrome_extension_page);
                match page {
                    Some(url) => self.open_tab_with_url(&url),
                    None => {
                        self.extensions_status_msg =
                            Some("This extension has no page Ixo can open.".to_string());
                    }
                }
                Task::none()
            }
            Message::InstallCuratedExtension(cid) => {
                match crate::browser::extensions::ExtensionStore::install_curated(&cid) {
                    Ok(rec) => {
                        self.extensions_list =
                            crate::browser::extensions::ExtensionStore::snapshot();
                        self.extensions_status_msg = Some(format!(
                            "Installed '{}' — reload open tabs to apply.",
                            rec.name
                        ));
                    }
                    Err(e) => {
                        self.extensions_status_msg = Some(e);
                    }
                }
                Task::none()
            }
            Message::WebPanelViewport(inp) => {
                self.last_activity_at = Instant::now();
                let mods = self.cef_modifiers();
                let active_idx = match self.active_drawer {
                    ActiveDrawer::WebPanel(i) => Some(i),
                    _ => None,
                };
                if let Some(idx) = active_idx {
                    match inp {
                        crate::ui::viewport::ViewportInput::Resize(w, h) => {
                            if self.drawer_anim.is_none() {
                                if let Some(live) = self.web_panel_views.get_mut(&idx) {
                                    if live.size != (w, h) {
                                        live.size = (w, h);
                                        live.webview.resize(w, h);
                                    }
                                }
                            }
                        }
                        crate::ui::viewport::ViewportInput::MouseMove { x, y, leave } => {
                            if let Some(live) = self.web_panel_views.get(&idx) {
                                live.webview.send_mouse_move(x, y, mods, leave);
                            }
                        }
                        crate::ui::viewport::ViewportInput::MouseButton {
                            x,
                            y,
                            button,
                            pressed,
                        } => {
                            if pressed {
                                self.web_panel_focused = true;
                                self.viewport_focused = false;
                                self.split_focused = false;
                                self.url_focused = false;
                                if let Some(wv) =
                                    self.tabs.active_tab().and_then(|t| t.webview.as_ref())
                                {
                                    wv.set_window_focus(false);
                                }
                            }
                            let bit = match button {
                                2 => 1 << 5,
                                3 => 1 << 6,
                                _ => 1 << 4,
                            };
                            if pressed {
                                self.mouse_buttons_mask |= bit;
                            } else {
                                self.mouse_buttons_mask &= !bit;
                            }
                            let clicks = self.next_click_count(x, y, button, pressed);
                            let mods = self.cef_modifiers();
                            if let Some(live) = self.web_panel_views.get(&idx) {
                                live.webview
                                    .send_mouse_click(x, y, button, !pressed, clicks, mods);
                                crate::engine::pump_cef_once();
                            }
                        }
                        crate::ui::viewport::ViewportInput::MouseWheel { x, y, dx, dy } => {
                            if let Some(live) = self.web_panel_views.get(&idx) {
                                live.webview.send_mouse_wheel(x, y, dx, dy, mods);
                                crate::engine::pump_cef_once();
                            }
                        }
                        crate::ui::viewport::ViewportInput::NavigateBack => {
                            if let Some(live) = self.web_panel_views.get(&idx) {
                                live.webview.go_back();
                            }
                        }
                        crate::ui::viewport::ViewportInput::NavigateForward => {
                            if let Some(live) = self.web_panel_views.get(&idx) {
                                live.webview.go_forward();
                            }
                        }
                        crate::ui::viewport::ViewportInput::KeyEvent {
                            kind,
                            vk,
                            ch,
                            native,
                        } => {
                            if let Some(live) = self.web_panel_views.get(&idx) {
                                live.webview.send_key_event(kind, vk, ch, native, mods);
                            }
                        }
                        crate::ui::viewport::ViewportInput::Batch(items) => {
                            let tasks: Vec<Task<Message>> = items
                                .into_iter()
                                .map(|item| self.update(Message::WebPanelViewport(item)))
                                .collect();
                            return Ok(Task::batch(tasks));
                        }
                    }
                }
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
                self.clear_all_pwa_prompt_dismissals();
                Task::none()
            }
            Message::OpenInternalPage(url) => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.downloads_popover_open = false;
                self.download_menu_id = None;
                if url == "ixo://settings" {
                    self.settings_is_default_browser = super::app::check_is_default_browser();
                    self.detected_browsers = crate::browser::import::detect_installed_browsers();
                } else if url == "ixo://extensions" {
                    self.extensions_list = crate::browser::extensions::ExtensionStore::snapshot();
                }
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
                self.prune_download_scans();
                Task::none()
            }
            Message::CancelDownload(id) => {
                crate::browser::video_download::cancel_video_download(id);
                crate::engine::cancel_download(id, Some(self.engine_tx.clone()));
                self.downloads.mark_canceled(id);
                Task::none()
            }
            Message::PauseDownload(id) => {
                crate::engine::pause_download(id);
                self.downloads.mark_paused(id);
                Task::none()
            }
            Message::ResumeDownload(id) => {
                crate::engine::resume_download(id, self.engine_tx.clone());
                self.downloads.mark_resumed(id);
                Task::none()
            }
            Message::RetryDownload(url) => {
                if url.starts_with("http://") || url.starts_with("https://") {
                    crate::browser::turbo_download::start_direct_download(
                        url,
                        self.engine_tx.clone(),
                    );
                } else if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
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
                self.download_scans.remove(&id);
                Task::none()
            }
            Message::RemoveDownloadEntry(id) => {
                self.download_menu_id = None;
                self.downloads.remove_entry(id);
                self.download_scans.remove(&id);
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
                if !crate::storage::is_private_mode() {
                    self.passwords.remove(id);
                    self.pw_revealed_ids.remove(&id);
                }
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
                if !crate::storage::is_private_mode() {
                    let o = self.pw_add_origin.trim().to_string();
                    let u = self.pw_add_user.trim().to_string();
                    let p = self.pw_add_pass.clone();
                    if !o.is_empty() && !u.is_empty() && !p.is_empty() {
                        let now = chrono::Local::now().format("%Y-%m-%d").to_string();
                        self.passwords.upsert(o, u, p, now);
                    }
                }
                self.pw_adding = false;
                Task::none()
            }
            Message::ImportBookmarksHtml => super::app::open_file_dialog(
                super::app::FileDialogPurpose::ImportBookmarks,
                || {
                    rfd::FileDialog::new()
                        .add_filter("HTML Bookmarks", &["html", "htm"])
                        .pick_file()
                },
            ),
            Message::FileDialogPicked(super::app::FileDialogPurpose::ImportBookmarks, picked) => {
                if let Some(path) = picked {
                    let now = chrono::Local::now().format("%Y-%m-%d").to_string();
                    match crate::browser::import::import_from_html_file(
                        &mut self.bookmarks,
                        &path,
                        &now,
                    ) {
                        Ok(report) => {
                            let msg = report.summary_message();
                            self.import_result_banner = Some((false, msg.clone()));
                            self.settings_status_toast = Some(msg);
                        }
                        Err(err) => {
                            self.import_result_banner = Some((true, err.clone()));
                            self.settings_status_toast = Some(err);
                        }
                    }
                }
                Task::none()
            }
            Message::ImportPasswordsCsv => super::app::open_file_dialog(
                super::app::FileDialogPurpose::ImportPasswords,
                || rfd::FileDialog::new().add_filter("CSV", &["csv"]).pick_file(),
            ),
            Message::FileDialogPicked(super::app::FileDialogPurpose::ImportPasswords, picked) => {
                if !crate::storage::is_private_mode() {
                    if let Some(path) = picked {
                        let now = chrono::Local::now().format("%Y-%m-%d").to_string();
                        match self.passwords.import_csv(&path, now) {
                            Ok(n) => {
                                self.settings_status_toast =
                                    Some(format!("Imported {} password(s) into encrypted vault.", n));
                            }
                            Err(_) => {
                                self.settings_status_toast =
                                    Some("Failed to read passwords CSV file.".to_string());
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::ExportPasswordsCsv => super::app::open_file_dialog(
                super::app::FileDialogPurpose::ExportPasswords,
                || {
                    rfd::FileDialog::new()
                        .set_file_name("ixo_passwords.csv")
                        .add_filter("CSV", &["csv"])
                        .save_file()
                },
            ),
            Message::FileDialogPicked(super::app::FileDialogPurpose::ExportPasswords, picked) => {
                if let Some(path) = picked {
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
                    if self
                        .config
                        .privacy
                        .primary_password_hash
                        .starts_with("ixo_v1:")
                    {
                        self.config.privacy.primary_password_hash =
                            crate::storage::hash_primary_password(&self.vault_unlock_input);
                        let _ = self.config.save();
                    }
                    self.vault_unlocked = true;
                    self.vault_unlock_input.clear();
                }
                Task::none()
            }
            Message::AcceptPasswordOffer => {
                self.password_offer_reveal = false;
                if let Some(offer) = self.pending_password_offer.take() {
                    if !crate::storage::is_private_mode() && !offer.password.is_empty() {
                        let now = chrono::Local::now().format("%Y-%m-%d").to_string();
                        self.passwords.upsert(
                            offer.origin,
                            offer.username.trim().to_string(),
                            offer.password,
                            now,
                        );
                    }
                }
                Task::none()
            }
            Message::DismissPasswordOffer => {
                self.password_offer_reveal = false;
                self.pending_password_offer = None;
                Task::none()
            }
            Message::PasswordOfferUsernameChanged(v) => {
                if let Some(ref mut offer) = self.pending_password_offer {
                    offer.username = v;
                }
                Task::none()
            }
            Message::PasswordOfferPasswordChanged(v) => {
                if let Some(ref mut offer) = self.pending_password_offer {
                    offer.password = v;
                }
                Task::none()
            }
            Message::PasswordOfferToggleReveal => {
                self.password_offer_reveal = !self.password_offer_reveal;
                Task::none()
            }
            Message::FillSavedPassword(entry_id) => {
                let popup = self.pw_autofill_popup.take();
                let vault_locked = !self.config.privacy.primary_password_hash.is_empty()
                    && !self.vault_unlocked;
                if !vault_locked && !crate::storage::is_private_mode() {
                    if let Some(tab) = self.tabs.active_tab() {
                        let tab_matches = popup
                            .as_ref()
                            .map(|p| p.tab_id == tab.id)
                            .unwrap_or(true);
                        if tab_matches {
                            let cur_url = tab
                                .webview
                                .as_ref()
                                .and_then(|w| w.current_url())
                                .unwrap_or_else(|| tab.url.clone());
                            if let Some(entry) = self
                                .passwords
                                .matching_for_url(&cur_url)
                                .into_iter()
                                .find(|e| e.id == entry_id)
                            {
                                let js = crate::engine::build_password_autofill_js(
                                    &entry.username,
                                    &entry.password,
                                );
                                if let Some(ref wv) = tab.webview {
                                    wv.execute_js(&js);
                                }
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::DismissPasswordAutofill => {
                self.pw_autofill_popup = None;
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
            Message::DangerousDownloadDelete => {
                if let Some(id) = self.pending_dangerous_download.take() {
                    if let Some(dl) = self.downloads.entries.iter().find(|d| d.id == id) {
                        if !dl.destination.is_empty() {
                            match std::fs::remove_file(&dl.destination) {
                                Ok(()) => {
                                    self.settings_status_toast =
                                        Some(format!("Deleted {}", dl.filename));
                                }
                                Err(e) => {
                                    self.settings_status_toast =
                                        Some(format!("Could not delete {}: {e}", dl.filename));
                                }
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::DangerousDownloadKeep => {
                self.pending_dangerous_download = None;
                Task::none()
            }
            Message::OpenDownloadScanReport(id) => {
                self.pending_dangerous_download = None;
                if let Some(url) = self.download_scans.get(&id).and_then(|s| s.report_url()) {
                    self.open_tab_with_url(&url);
                }
                Task::none()
            }
            Message::DangerousSiteGoBack => {
                self.pending_dangerous_site = None;
                Task::none()
            }
            Message::DangerousSiteVisitAnyway => {
                if let Some(req) = self.pending_dangerous_site.take() {
                    crate::filter::threats::allow_for_session(&req.host);
                    if let Some(wv) = self
                        .tabs
                        .get_tab(req.tab_id)
                        .and_then(|t| t.webview.as_ref())
                    {
                        wv.load_url(&req.url);
                    }
                }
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
                    let st = if allow {
                        PermissionState::Allow
                    } else {
                        PermissionState::Block
                    };
                    let mut synced_kinds: Vec<SitePermissionKind> = Vec::new();
                    if req.media_mask != 0 && req.kind != SitePermissionKind::ScreenShare {
                        if req.media_mask & 1 != 0 {
                            if req.remember {
                                self.site_prefs
                                    .set_permission(&req.host, SitePermissionKind::Microphone, st);
                            }
                            synced_kinds.push(SitePermissionKind::Microphone);
                        }
                        if req.media_mask & 2 != 0 {
                            if req.remember {
                                self.site_prefs
                                    .set_permission(&req.host, SitePermissionKind::Camera, st);
                            }
                            synced_kinds.push(SitePermissionKind::Camera);
                        }
                    } else {
                        if req.remember && req.kind != SitePermissionKind::ScreenShare {
                            self.site_prefs.set_permission(&req.host, req.kind, st);
                        }
                        if req.kind != SitePermissionKind::ScreenShare {
                            synced_kinds.push(req.kind);
                        }
                    }
                    crate::engine::respond_site_permission(req.prompt_id, allow);
                    for tab in &self.tabs.tabs {
                        if let Some(ref wv) = tab.webview {
                            if crate::filter::extract_host_lower(&tab.url)
                                .map(|h| h == req.host)
                                .unwrap_or(false)
                            {
                                for &k in &synced_kinds {
                                    wv.sync_site_permission(&req.host, k, st);
                                }
                                if req.kind == SitePermissionKind::Notifications {
                                    wv.resolve_notification_permission(allow);
                                }
                            }
                        }
                    }
                    while let Some(next) = self.pending_site_permission_queue.pop_front() {
                        if next.kind != SitePermissionKind::ScreenShare && next.media_mask == 0 {
                            match self.site_prefs.permission(&next.host, next.kind) {
                                PermissionState::Allow => {
                                    crate::engine::respond_site_permission(next.prompt_id, true);
                                    continue;
                                }
                                PermissionState::Block => {
                                    crate::engine::respond_site_permission(next.prompt_id, false);
                                    continue;
                                }
                                PermissionState::Ask => {}
                            }
                        }
                        self.pending_site_permission = Some(next);
                        break;
                    }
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
                    return Ok(Task::batch([
                        iced::widget::operation::focus(self.url_input_id.clone()),
                        iced::widget::operation::select_all(self.url_input_id.clone()),
                    ]));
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
                iced::widget::operation::focus(self.url_input_id.clone())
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
                iced::widget::operation::focus(self.url_input_id.clone())
            }
            Message::OpenInExternalBrowser => {
                self.chrome_ctx_menu = None;
                if let Some(url) = self.tabs.active_tab().map(|t| t.url.clone()) {
                    if let Err(e) = crate::browser::external_open::open_in_external_browser(&url) {
                        eprintln!("[ixo] open in external browser failed: {e}");
                    }
                }
                Task::none()
            }
            Message::UrlBarSelectAll => {
                self.chrome_ctx_menu = None;
                self.url_focused = true;
                self.url_selected_all = true;
                Task::batch([
                    iced::widget::operation::focus(self.url_input_id.clone()),
                    iced::widget::operation::select_all(self.url_input_id.clone()),
                ])
            }
            Message::ToggleBookmarksToolbar => {
                self.chrome_ctx_menu = None;
                self.config.general.show_bookmarks_bar = !self.config.general.show_bookmarks_bar;
                let _ = self.config.save();
                self.sync_viewport_after_layout_change();
                Task::none()
            }
            other => return Err(other),
        };
        Ok(task)
    }
}

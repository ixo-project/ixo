use std::time::Instant;

use iced::{clipboard, window, Task};

use crate::config::{SidebarMode, TabLayout};
use crate::ui::app::{
    format_display_url, is_internal_page, make_tab_thumbnail, IxoApp, Message, SettingsCategory,
    WindowRequest,
};
use crate::ui::viewport::ViewportInput;

impl IxoApp {
    pub(super) fn try_update_tabs(&mut self, message: Message) -> Result<Task<Message>, Message> {
        let task: Task<Message> = match message {
            Message::ReopenClosedTab => {
                self.chrome_ctx_menu = None;
                if let Some(u) = self.closed_tabs.pop() {
                    self.open_tab_with_url(&u);
                    self.save_session();
                }
                Task::none()
            }
            Message::OpenInGlance(url) => {
                self.open_glance(&url);
                Task::none()
            }
            Message::CloseGlance => {
                self.close_glance();
                Task::none()
            }
            Message::ExpandGlanceToTab => {
                self.expand_glance_to_tab();
                Task::none()
            }
            Message::GlanceBack => {
                if let Some(wv) = self.glance.as_ref().and_then(|g| g.webview.as_ref()) {
                    wv.go_back();
                }
                Task::none()
            }
            Message::GlanceForward => {
                if let Some(wv) = self.glance.as_ref().and_then(|g| g.webview.as_ref()) {
                    wv.go_forward();
                }
                Task::none()
            }
            Message::GlanceReload => {
                if let Some(ref g) = self.glance {
                    if let Some(ref wv) = g.webview {
                        if g.is_loading {
                            wv.stop();
                        } else {
                            wv.reload();
                        }
                    }
                }
                Task::none()
            }
            Message::GlanceCopyUrl => {
                if let Some(ref mut g) = self.glance {
                    let u = g.url.clone();
                    g.copied_feedback_at = Some(Instant::now());
                    crate::engine::write_os_clipboard_text(&u);
                    return Ok(iced::clipboard::write(u));
                }
                Task::none()
            }
            Message::GlanceNoop => Task::none(),
            Message::GlanceViewport(inp) => {
                self.last_activity_at = Instant::now();
                let mods = self.cef_modifiers();
                match inp {
                    ViewportInput::Resize(w, h) => {
                        if let Some(ref mut g) = self.glance {
                            // Suppress CEF resize during open/close animations so Chromium never
                            // re-layouts mid-transition (keeps animation silky at 0% extra load).
                            let animating =
                                g.closing_at.is_some() || g.opened_at.elapsed().as_millis() < 260;
                            if !animating && g.size != (w, h) {
                                g.size = (w, h);
                                if let Some(ref wv) = g.webview {
                                    wv.resize(w, h);
                                }
                            }
                        }
                    }
                    ViewportInput::MouseMove { x, y, leave } => {
                        if let Some(wv) = self.glance.as_ref().and_then(|g| g.webview.as_ref()) {
                            wv.send_mouse_move(x, y, mods, leave);
                        }
                    }
                    ViewportInput::MouseButton {
                        x,
                        y,
                        button,
                        pressed,
                    } => {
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
                        if let Some(wv) = self.glance.as_ref().and_then(|g| g.webview.as_ref()) {
                            wv.send_mouse_click(x, y, button, !pressed, clicks, mods);
                            crate::engine::pump_cef_once();
                        }
                    }
                    ViewportInput::MouseWheel { x, y, dx, dy } => {
                        if let Some(wv) = self.glance.as_ref().and_then(|g| g.webview.as_ref()) {
                            wv.send_mouse_wheel(x, y, dx, dy, mods);
                            crate::engine::pump_cef_once();
                        }
                    }
                    ViewportInput::NavigateBack => {
                        if let Some(wv) = self.glance.as_ref().and_then(|g| g.webview.as_ref()) {
                            wv.go_back();
                        }
                    }
                    ViewportInput::NavigateForward => {
                        if let Some(wv) = self.glance.as_ref().and_then(|g| g.webview.as_ref()) {
                            wv.go_forward();
                        }
                    }
                    ViewportInput::KeyEvent { kind, vk, ch, native } => {
                        if let Some(wv) = self.glance.as_ref().and_then(|g| g.webview.as_ref()) {
                            wv.send_key_event(kind, vk, ch, native, mods);
                        }
                    }
                    ViewportInput::Batch(items) => {
                        let tasks: Vec<Task<Message>> = items
                            .into_iter()
                            .map(|item| self.update(Message::GlanceViewport(item)))
                            .collect();
                        return Ok(Task::batch(tasks));
                    }
                }
                Task::none()
            }
            Message::NewTabInContainer(cid) => {
                self.chrome_ctx_menu = None;
                let (id, hibernated) = self.tabs.create_tab("ixo://start");
                self.handle_hibernated_tabs(&hibernated);
                if let Some(t) = self.tabs.get_tab_mut(id) {
                    t.title = "New Tab".to_string();
                    t.container_id = Some(cid);
                }
                let _ = self.tabs.switch_to_tab(id);
                self.url_input = format_display_url("ixo://start");
                self.suggest_open = false;
                self.viewport_focused = false;
                self.split_focused = false;
                self.sync_active_tab_zoom();
                self.save_session();
                self.url_focused = true;
                self.url_selected_all = false;
                iced::widget::operation::focus(self.url_input_id.clone())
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
                self.open_tab_with_url("ixo://settings");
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
                if self.task_mgr_ctx_menu.take().is_some() {
                    self.task_mgr_status =
                        Some((Instant::now(), "Copied to clipboard".to_string()));
                }
                crate::engine::write_os_clipboard_text(&s);
                clipboard::write(s)
            }
            Message::ConfirmQuitNow => {
                crate::diag::note("Window close confirmed");
                self.pending_confirm_quit = false;
                self.pending_window_requests.push(WindowRequest::CloseThisWindow);
                Task::none()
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
                    if !crate::storage::is_private_mode() {
                        if let Some(t) = self.tabs.get_tab(tid) {
                            if !is_internal_page(&t.url) && !t.url.is_empty() {
                                self.closed_tabs.push(t.url.clone());
                                if self.closed_tabs.len() > 25 {
                                    self.closed_tabs.remove(0);
                                }
                            }
                        }
                    }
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
                    self.devtools_hidden_since = Some(Instant::now());
                    if let Some(ref wv) = self.devtools_webview {
                        wv.set_hidden(true);
                        wv.release_frame_buffer();
                    }
                    crate::ui::viewport::evict_gpu_tab(self.devtools_tab_id);
                    crate::ui::app::trim_process_heap();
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
                self.last_activity_at = Instant::now();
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
                        let bit = match button {
                            2 => 1 << 5,
                            3 => 1 << 6,
                            _ => 1 << 4,
                        };
                        if pressed {
                            self.mouse_buttons_mask |= bit;
                            self.url_focused = false;
                            self.devtools_focused = true;
                            self.viewport_focused = false;
                            self.split_focused = false;
                            self.web_panel_focused = false;
                        } else {
                            self.mouse_buttons_mask &= !bit;
                        }
                        let clicks = self.next_click_count(x, y, button, pressed);
                        let mods = self.cef_modifiers();
                        if let Some(ref wv) = self.devtools_webview {
                            wv.send_mouse_click(x, y, button, !pressed, clicks, mods);
                            crate::engine::pump_cef_once();
                        }
                    }
                    ViewportInput::MouseWheel { x, y, dx, dy } => {
                        if let Some(ref wv) = self.devtools_webview {
                            wv.send_mouse_wheel(x, y, dx, dy, mods);
                            crate::engine::pump_cef_once();
                        }
                    }
                    ViewportInput::KeyEvent { kind, vk, ch, native } => {
                        if let Some(ref wv) = self.devtools_webview {
                            wv.send_key_event(kind, vk, ch, native, mods);
                        }
                    }
                    ViewportInput::Batch(items) => {
                        let tasks: Vec<Task<Message>> = items
                            .into_iter()
                            .map(|item| self.update(Message::DevToolsViewport(item)))
                            .collect();
                        return Ok(Task::batch(tasks));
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
                self.clear_tab_hover();
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                let target = if self.config.general.new_tab_url.trim().is_empty() {
                    "ixo://start".to_string()
                } else {
                    self.config.general.new_tab_url.clone()
                };
                self.open_tab_with_url(&target);
                self.url_focused = true;
                iced::widget::operation::focus(self.url_input_id.clone())
            }
            Message::NewWindow => {
                self.clear_tab_hover();
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.cmd_palette_open = false;
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                self.web_ctx_menu = None;
                self.pending_window_requests.push(WindowRequest::OpenNewWindow {
                    url: "ixo://start".to_string(),
                    title: None,
                });
                Task::none()
            }
            Message::OpenLinkInNewWindow(url) => {
                self.clear_tab_hover();
                self.web_ctx_menu = None;
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.cmd_palette_open = false;
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                let trimmed = url.trim().to_string();
                if !trimmed.is_empty() {
                    self.pending_window_requests.push(WindowRequest::OpenNewWindow {
                        url: trimmed,
                        title: None,
                    });
                }
                Task::none()
            }
            Message::MoveTabToNewWindow(id) => {
                self.clear_tab_hover();
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                self.app_menu_open = false;
                self.cmd_palette_open = false;
                if let Some((url, title)) = self
                    .tabs
                    .get_tab(id)
                    .map(|t| (t.url.clone(), t.title.clone()))
                {
                    self.pending_window_requests.push(WindowRequest::OpenNewWindow {
                        url,
                        title: Some(title),
                    });
                    if self.tabs.tab_count() > 1 {
                        crate::ui::viewport::evict_gpu_tab(id);
                        self.frozen_tabs.remove(&id);
                        self.hover_thumbs.remove(&id);
                        self.tab_pwa_candidates.remove(&id);
                        if self.pwa_auto_prompt.as_ref().is_some_and(|p| p.tab_id == id) {
                            self.pwa_auto_prompt = None;
                        }
                        if self.split_tab_id == Some(id) {
                            self.split_tab_id = None;
                        }
                        if self.devtools_target_tab == Some(id) {
                            if let Some(dt) = self.devtools_webview.take() {
                                dt.close_now();
                            }
                            crate::ui::viewport::evict_gpu_tab(self.devtools_tab_id);
                            self.devtools_target_tab = None;
                            self.devtools_hidden_since = None;
                        }
                        let _ = self.tabs.close_tab(id);
                        if self.tabs.active_tab_id.is_none() {
                            let url = self.config.general.new_tab_url.clone();
                            let (new_id, _) = self.tabs.create_tab(&url);
                            if let Some(t) = self.tabs.get_tab_mut(new_id) {
                                t.title = if url == "ixo://start" {
                                    "New Tab".to_string()
                                } else {
                                    url
                                };
                            }
                        }
                        if let Some(t) = self.tabs.active_tab() {
                            self.url_input = format_display_url(&t.url);
                            self.viewport_focused = !is_internal_page(&t.url);
                        }
                        self.ensure_active_webview();
                        self.save_session();
                    }
                }
                Task::none()
            }
            Message::NewPrivateWindow => {
                self.chrome_ctx_menu = None;
                self.app_menu_open = false;
                self.cmd_palette_open = false;
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                crate::ipc::spawn_private_window();
                Task::none()
            }
            Message::SwitchTab(id) => {
                self.clear_tab_hover();
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                self.app_menu_open = false;
                self.suggest_open = false;
                self.engine_picker_open = false;
                self.bookmark_popover_open = false;
                self.pwa_popover_open = false;
                self.pw_autofill_popup = None;
                self.hover_status_url.clear();
                if self.pwa_auto_prompt.as_ref().is_some_and(|p| p.tab_id != id) {
                    self.pwa_auto_prompt = None;
                }
                if self.split_tab_id == Some(id) {
                    self.split_tab_id = None;
                }
                let (switched, hibernated) = self.tabs.switch_to_tab(id);
                self.handle_hibernated_tabs(&hibernated);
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
                } else {
                    self.sync_active_tab_zoom();
                }
                Task::none()
            }
            Message::CloseTab(id) => {
                self.clear_tab_hover();
                crate::ui::viewport::evict_gpu_tab(id);
                if !crate::storage::is_private_mode() {
                    if let Some(t) = self.tabs.get_tab(id) {
                        if !is_internal_page(&t.url) && !t.url.is_empty() {
                            self.closed_tabs.push(t.url.clone());
                            if self.closed_tabs.len() > 25 {
                                self.closed_tabs.remove(0);
                            }
                        }
                    }
                }
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                self.frozen_tabs.remove(&id);
                self.hover_thumbs.remove(&id);
                self.tab_pwa_candidates.remove(&id);
                if self.pwa_auto_prompt.as_ref().is_some_and(|p| p.tab_id == id) {
                    self.pwa_auto_prompt = None;
                }
                if self.split_tab_id == Some(id) {
                    self.split_tab_id = None;
                }
                if self.devtools_target_tab == Some(id) {
                    if let Some(dt) = self.devtools_webview.take() {
                        dt.close_now();
                    }
                    crate::ui::viewport::evict_gpu_tab(self.devtools_tab_id);
                    self.devtools_target_tab = None;
                    self.devtools_hidden_since = None;
                }
                let _ = self.tabs.close_tab(id);
                if self.tabs.tab_count() == 0 {
                    crate::diag::note(&format!("Window close: the last tab ({id}) was closed"));
                    self.pending_window_requests.push(WindowRequest::CloseThisWindow);
                    return Ok(Task::none());
                }
                if self.tabs.active_tab_id.is_none() {
                    let url = self.config.general.new_tab_url.clone();
                    let (new_id, _) = self.tabs.create_tab(&url);
                    if let Some(t) = self.tabs.get_tab_mut(new_id) {
                        t.title = if url == "ixo://start" {
                            "New Tab".to_string()
                        } else {
                            url
                        };
                    }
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
                self.web_panel_menu = None;
                let to_close: Vec<u64> = self
                    .tabs
                    .tabs
                    .iter()
                    .filter(|t| t.id != keep_id && !t.is_pinned)
                    .map(|t| t.id)
                    .collect();
                if self.config.tabs.confirm_close_multiple && to_close.len() > 1 {
                    self.pending_confirm_close_others = Some(keep_id);
                    return Ok(Task::none());
                }
                for tid in to_close {
                    if !crate::storage::is_private_mode() {
                        if let Some(t) = self.tabs.get_tab(tid) {
                            if !is_internal_page(&t.url) && !t.url.is_empty() {
                                self.closed_tabs.push(t.url.clone());
                                if self.closed_tabs.len() > 25 {
                                    self.closed_tabs.remove(0);
                                }
                            }
                        }
                    }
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
                self.web_panel_menu = None;
                self.unfreeze_tab_if_needed(id);
                self.tabs.clear_tab_active_work(id);
                let retry_url = self
                    .tabs
                    .get_tab_mut(id)
                    .and_then(|t| t.load_error.take().map(|e| if e.url.is_empty() { t.url.clone() } else { e.url }));
                if let Some(wv) = self.tabs.get_tab(id).and_then(|t| t.webview.as_ref()) {
                    if let Some(u) = retry_url {
                        wv.load_url(&u);
                    } else {
                        wv.reload();
                    }
                }
                Task::none()
            }
            Message::DuplicateTab(id) => {
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                if let Some(url) = self.tabs.get_tab(id).map(|t| t.url.clone()) {
                    self.open_tab_with_url(&url);
                }
                Task::none()
            }
            Message::TogglePinTab(id) => {
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                let (pinned, hibernated) = self.tabs.toggle_pin_tab(id);
                if pinned && self.config.performance.keep_pinned_awake {
                    self.unfreeze_tab_if_needed(id);
                }
                self.handle_hibernated_tabs(&hibernated);
                self.save_session();
                Task::none()
            }
            Message::ToggleMuteTab(id) => {
                self.tab_menu_id = None;
                self.web_panel_menu = None;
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
                self.web_panel_menu = None;
                if self.tabs.active_tab_id != Some(id) && self.split_tab_id != Some(id) {
                    if let Some(tab) = self.tabs.get_tab_mut(id) {
                        tab.detach_webview();
                    }
                    self.frozen_tabs.remove(&id);
                }
                Task::none()
            }
            Message::TabToggleKeepAwake(id) => {
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                let (kept, hibernated) = self.tabs.toggle_keep_awake_with_limit(id);
                if kept {
                    self.unfreeze_tab_if_needed(id);
                }
                self.handle_hibernated_tabs(&hibernated);
                Task::none()
            }
            Message::TabNeverHibernateHost(id) => {
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                if let Some(host) = self
                    .tabs
                    .get_tab(id)
                    .filter(|t| !is_internal_page(&t.url))
                    .and_then(|t| crate::filter::extract_host_lower(&t.url))
                {
                    let existing_idx = self
                        .config
                        .performance
                        .never_hibernate_hosts
                        .iter()
                        .position(|h| h.trim().eq_ignore_ascii_case(&host));
                    let removed = existing_idx.is_some();
                    if let Some(idx) = existing_idx {
                        self.config.performance.never_hibernate_hosts.remove(idx);
                    } else {
                        self.config.performance.never_hibernate_hosts.push(host);
                    }
                    self.tabs.never_hibernate_hosts =
                        self.config.performance.never_hibernate_hosts.clone();
                    if removed {
                        self.enforce_tab_hibernation_limit();
                    } else {
                        self.unfreeze_tab_if_needed(id);
                    }
                    let _ = self.config.save();
                }
                Task::none()
            }
            Message::MoveTabUp(id) => {
                self.tab_menu_id = None;
                self.web_panel_menu = None;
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
                self.web_panel_menu = None;
                if let Some(idx) = self.tabs.tabs.iter().position(|t| t.id == id) {
                    if idx + 1 < self.tabs.tabs.len() {
                        let target_id = self.tabs.tabs[idx + 1].id;
                        self.tabs.reorder_tab(id, target_id, true);
                    }
                }
                Task::none()
            }
            Message::MoveTabToWorkspace(tab_id, ws_id) => {
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                if self.split_tab_id == Some(tab_id) {
                    self.split_tab_id = None;
                }
                self.tabs.move_tab_to_workspace(tab_id, &ws_id);
                if self.tabs.active_tab_id.is_none() {
                    let url = self.config.general.new_tab_url.clone();
                    let (new_id, _) = self.tabs.create_tab(&url);
                    if let Some(t) = self.tabs.get_tab_mut(new_id) {
                        t.title = if url == "ixo://start" {
                            "New Tab".to_string()
                        } else {
                            url
                        };
                    }
                }
                if let Some(t) = self.tabs.active_tab() {
                    self.url_input = format_display_url(&t.url);
                    self.viewport_focused = !is_internal_page(&t.url);
                }
                self.ensure_active_webview();
                self.sync_tab_visibility();
                self.save_session();
                Task::none()
            }
            Message::SwitchWorkspaceByIndex(idx) => {
                if let Some(ws_id) = self.tabs.workspaces.get(idx).map(|w| w.id.clone()) {
                    return Ok(self.update(Message::SwitchWorkspace(ws_id)));
                }
                Task::none()
            }
            Message::SwitchWorkspace(ws_id) => {
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                self.app_menu_open = false;
                self.suggest_open = false;
                self.workspace_modal_open = false;
                self.workspace_popover_open = false;
                self.workspace_menu_open = false;
                self.eco_popover_open = false;
                self.tools_popover_open = false;
                self.video_dl_popover_open = false;
                self.set_task_mgr_open(false);
                self.task_mgr_ctx_menu = None;
                self.cmd_palette_open = false;
                self.workspace_all_modal_open = false;
                if let Some(sid) = self.split_tab_id {
                    if self
                        .tabs
                        .get_tab(sid)
                        .map(|t| t.workspace_id != ws_id)
                        .unwrap_or(true)
                    {
                        self.split_tab_id = None;
                    }
                }
                let old_idx = self
                    .tabs
                    .workspaces
                    .iter()
                    .position(|w| w.id == self.tabs.active_workspace_id)
                    .unwrap_or(0);
                let new_idx = self
                    .tabs
                    .workspaces
                    .iter()
                    .position(|w| w.id == ws_id)
                    .unwrap_or(old_idx);
                if new_idx != old_idx {
                    let dir: i8 = if new_idx > old_idx { 1 } else { -1 };
                    self.workspace_slide_anim = Some((Instant::now(), dir));
                    self.tick_workspace_slide();
                }
                let (activated, hibernated) = self.tabs.switch_workspace(
                    &ws_id,
                    self.config.performance.keep_audio_awake,
                    self.config.performance.keep_pinned_awake,
                );
                if !hibernated.is_empty() {
                    for hid in &hibernated {
                        self.hover_thumbs.remove(hid);
                    }
                    crate::ui::app::trim_process_heap();
                }
                if activated.is_none() {
                    let url = self.config.general.new_tab_url.clone();
                    let (new_id, _) = self.tabs.create_tab(&url);
                    if let Some(t) = self.tabs.get_tab_mut(new_id) {
                        t.title = if url == "ixo://start" {
                            "New Tab".to_string()
                        } else {
                            url
                        };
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
                self.sync_tab_visibility();
                self.refresh_workspace_wallpaper();
                self.refresh_workspace_icons();
                if self.devtools_open {
                    self.open_devtools_for_active_tab(None);
                }
                self.save_session();
                Task::none()
            }
            Message::OpenWorkspaceModal(edit_id) => {
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                self.app_menu_open = false;
                self.workspace_popover_open = false;
                self.workspace_menu_open = false;
                self.eco_popover_open = false;
                self.tools_popover_open = false;
                self.video_dl_popover_open = false;
                self.set_task_mgr_open(false);
                self.task_mgr_ctx_menu = None;
                self.cmd_palette_open = false;
                let target_id = edit_id.unwrap_or_else(|| self.tabs.active_workspace_id.clone());
                if let Some(ws) = self.tabs.workspaces.iter().find(|w| w.id == target_id) {
                    self.workspace_modal_name = ws.name.clone();
                    self.workspace_modal_color = ws.color_hex.clone();
                    self.workspace_modal_icon = ws.icon.clone();
                    self.workspace_modal_theme = ws.theme_override.clone();
                    self.workspace_modal_wallpaper = ws.wallpaper_override.clone();
                }
                self.workspace_modal_edit_id = Some(target_id);
                self.workspace_modal_open = true;
                Task::none()
            }
            Message::ToggleWorkspacePopover => {
                let next = !self.workspace_popover_open;
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                self.app_menu_open = false;
                self.workspace_menu_open = false;
                self.workspace_popover_open = next;
                Task::none()
            }
            Message::ToggleWorkspaceMenu => {
                let next = !self.workspace_menu_open;
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                self.app_menu_open = false;
                self.workspace_popover_open = false;
                self.workspace_menu_open = next;
                Task::none()
            }
            Message::OpenAllWorkspacesModal => {
                self.workspace_popover_open = false;
                self.workspace_menu_open = false;
                self.eco_popover_open = false;
                self.tools_popover_open = false;
                self.video_dl_popover_open = false;
                self.set_task_mgr_open(false);
                self.task_mgr_ctx_menu = None;
                self.cmd_palette_open = false;
                self.workspace_modal_open = false;
                self.workspace_all_modal_open = true;
                Task::none()
            }
            Message::CloseAllWorkspacesModal => {
                self.workspace_all_modal_open = false;
                Task::none()
            }
            Message::SleepInactiveWorkspaces => {
                self.workspace_popover_open = false;
                self.workspace_menu_open = false;
                self.eco_popover_open = false;
                self.tools_popover_open = false;
                self.video_dl_popover_open = false;
                self.set_task_mgr_open(false);
                self.task_mgr_ctx_menu = None;
                self.cmd_palette_open = false;
                let active_ws = self.tabs.active_workspace_id.clone();
                let keep_audio = self.config.performance.keep_audio_awake;
                let keep_pinned = self.config.performance.keep_pinned_awake;
                let protected: Vec<bool> = self
                    .tabs
                    .tabs
                    .iter()
                    .map(|t| self.tabs.is_url_protected_from_hibernation(&t.url))
                    .collect();
                let mut slept = Vec::new();
                for (tab, is_prot) in self.tabs.tabs.iter_mut().zip(protected) {
                    if tab.workspace_id != active_ws
                        && !tab.is_sleeping()
                        && !is_prot
                        && !tab.keep_awake_session
                        && !(tab.is_audio_playing && keep_audio)
                        && !(tab.is_pinned && keep_pinned)
                    {
                        tab.detach_webview();
                        slept.push(tab.id);
                    }
                }
                if !slept.is_empty() {
                    for id in slept {
                        self.hover_thumbs.remove(&id);
                        self.tab_pwa_candidates.remove(&id);
                        if self.pwa_auto_prompt.as_ref().is_some_and(|p| p.tab_id == id) {
                            self.pwa_auto_prompt = None;
                        }
                    }
                    crate::ui::app::trim_process_heap();
                }
                Task::none()
            }
            Message::CloseWorkspaceModal => {
                self.workspace_modal_open = false;
                self.workspace_modal_edit_id = None;
                Task::none()
            }
            Message::WorkspaceModalNameChanged(val) => {
                self.workspace_modal_name = val;
                Task::none()
            }
            Message::WorkspaceModalColorSelected(hex) => {
                self.workspace_modal_color = hex;
                Task::none()
            }
            Message::WorkspaceModalIconSelected(icon) => {
                self.workspace_modal_icon = icon;
                Task::none()
            }
            Message::WorkspaceModalThemeSelected(theme) => {
                self.workspace_modal_theme = theme;
                Task::none()
            }
            Message::WorkspaceModalWallpaperSelected(wp) => {
                self.workspace_modal_wallpaper = wp;
                Task::none()
            }
            Message::SaveWorkspaceModal => {
                let name = self.workspace_modal_name.clone();
                let color = self.workspace_modal_color.clone();
                let icon = self.workspace_modal_icon.clone();
                let theme = self.workspace_modal_theme.clone();
                let wp = self.workspace_modal_wallpaper.clone();
                if let Some(edit_id) = self.workspace_modal_edit_id.take() {
                    self.tabs
                        .update_workspace_full(&edit_id, name, color, icon, theme, wp);
                }
                self.workspace_modal_open = false;
                self.refresh_workspace_wallpaper();
                self.refresh_workspace_icons();
                self.save_session();
                Task::none()
            }
            Message::DeleteWorkspace(ws_id) => {
                self.workspace_modal_open = false;
                self.workspace_modal_edit_id = None;
                if self.tabs.delete_workspace(&ws_id).is_some() {
                    if let Some(t) = self.tabs.active_tab() {
                        self.url_input = format_display_url(&t.url);
                        self.viewport_focused = !is_internal_page(&t.url);
                    }
                    self.ensure_active_webview();
                    self.sync_tab_visibility();
                    self.save_session();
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
                if let Some(tid) = id {
                    let pos = self.live_cursor_pos();
                    if !self.is_pos_in_tab_strip(pos.0, pos.1) {
                        self.clear_tab_hover();
                        return Ok(Task::none());
                    }
                    if id != self.hovered_tab {
                        self.hovered_tab_since = Some(Instant::now());
                    }
                    self.hovered_tab = Some(tid);
                    self.hovered_tab_anchor = Some(pos);
                    if self.config.tabs.show_tab_hover_preview && !self.effective_eco_mode() {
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
                                .or_else(|| self.hover_thumbs.get(&tid).cloned())
                                .map(|h| (tid, h));
                        }
                    }
                } else {
                    self.clear_tab_hover();
                }
                Task::none()
            }
            Message::HoverTabExit(tid) => {
                if self.hovered_tab == Some(tid) {
                    self.clear_tab_hover();
                }
                Task::none()
            }
            Message::CloseOverlays => {
                self.url_focused = false;
                self.url_selected_all = false;
                self.tab_menu_id = None;
                self.web_panel_menu = None;
                self.workspace_popover_open = false;
                self.workspace_menu_open = false;
                self.eco_popover_open = false;
                self.tools_popover_open = false;
                self.video_dl_popover_open = false;
                self.set_task_mgr_open(false);
                self.task_mgr_ctx_menu = None;
                self.cmd_palette_open = false;
                self.engine_picker_open = false;
                self.site_shield_open = false;
                self.site_perms_open = false;
                self.translate_open = false;
                self.bookmark_popover_open = false;
                self.pwa_popover_open = false;
                self.pw_autofill_popup = None;
                self.hover_status_url.clear();
                self.pwa_auto_prompt = None;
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
                self.web_panel_menu = None;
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
                self.web_panel_menu = None;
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
                self.web_panel_menu = None;
                if self.tabs.active_tab_id != Some(id) {
                    self.split_tab_id = Some(id);
                    let sz = self.split_viewport_size;
                    self.ensure_tab_webview(id, sz);
                    self.sync_tab_visibility();
                }
                Task::none()
            }
            Message::ToggleSplitView => {
                self.app_menu_open = false;
                if self.split_tab_id.is_some() {
                    self.split_tab_id = None;
                    self.sync_tab_visibility();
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
                    self.sync_tab_visibility();
                }
                Task::none()
            }
            Message::SwapSplitPanes => {
                if let (Some(active), Some(split)) = (self.tabs.active_tab_id, self.split_tab_id) {
                    self.split_tab_id = Some(active);
                    self.tabs.split_tab_id = Some(active);
                    let _ = self.tabs.switch_to_tab(split);
                    if let Some(t) = self.tabs.active_tab() {
                        self.url_input = format_display_url(&t.url);
                    }
                    self.sync_active_tab_zoom();
                    self.sync_tab_visibility();
                }
                Task::none()
            }
            Message::CloseSplitView => {
                self.split_tab_id = None;
                self.split_focused = false;
                self.sync_tab_visibility();
                Task::none()
            }
            Message::GoBack => {
                if let Some(tid) = self.tabs.active_tab_id {
                    self.tabs.clear_tab_active_work(tid);
                }
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.go_back();
                }
                Task::none()
            }
            Message::GoForward => {
                if let Some(tid) = self.tabs.active_tab_id {
                    self.tabs.clear_tab_active_work(tid);
                }
                if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                    wv.go_forward();
                }
                Task::none()
            }
            Message::StopOrReload => {
                self.chrome_ctx_menu = None;
                let reloading_tid = self
                    .tabs
                    .active_tab()
                    .filter(|t| !t.is_loading)
                    .map(|t| t.id);
                let retry_url = reloading_tid.and_then(|tid| {
                    self.tabs.clear_tab_active_work(tid);
                    self.tabs.get_tab_mut(tid).and_then(|t| {
                        t.load_error.take().map(|e| {
                            if e.url.is_empty() {
                                t.url.clone()
                            } else {
                                e.url
                            }
                        })
                    })
                });
                if let Some(tab) = self.tabs.active_tab() {
                    if let Some(ref wv) = tab.webview {
                        if tab.is_loading {
                            wv.stop_load();
                        } else if let Some(u) = retry_url {
                            wv.load_url(&u);
                        } else {
                            wv.reload();
                        }
                    }
                }
                Task::none()
            }
            Message::Viewport(inp) => {
                self.last_activity_at = Instant::now();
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
                        if leave {
                            self.hover_status_url.clear();
                        } else {
                            self.hover_viewport_pos = (x as f32, y as f32);
                        }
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
                        let bit = match button {
                            2 => 1 << 5,
                            3 => 1 << 6,
                            _ => 1 << 4,
                        };
                        if pressed {
                            self.mouse_buttons_mask |= bit;
                            self.url_focused = false;
                            self.tab_menu_id = None;
                self.web_panel_menu = None;
                            self.suggest_open = false;
                            self.engine_picker_open = false;
                            self.bookmark_popover_open = false;
                self.pwa_popover_open = false;
                self.pw_autofill_popup = None;
                self.hover_status_url.clear();
                            self.chrome_ctx_menu = None;
                            self.viewport_focused = true;
                            self.devtools_focused = false;
                            self.split_focused = false;
                            self.web_panel_focused = false;
                        } else {
                            self.mouse_buttons_mask &= !bit;
                        }
                        let clicks = self.next_click_count(x, y, button, pressed);
                        let mods = self.cef_modifiers();
                        if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                            wv.send_mouse_click(x, y, button, !pressed, clicks, mods);
                        }
                    }
                    ViewportInput::MouseWheel { x, y, dx, dy } => {
                        if self.modifiers.control() {
                            if dy > 0 {
                                return Ok(self.update(Message::ZoomIn));
                            } else if dy < 0 {
                                return Ok(self.update(Message::ZoomOut));
                            }
                        } else if let Some(wv) =
                            self.tabs.active_tab().and_then(|t| t.webview.as_ref())
                        {
                            wv.send_mouse_wheel(x, y, dx, dy, mods);
                            crate::engine::pump_cef_once();
                        }
                    }
                    ViewportInput::NavigateBack => {
                        if let Some(tid) = self.tabs.active_tab_id {
                            self.tabs.clear_tab_active_work(tid);
                        }
                        if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                            wv.go_back();
                        }
                    }
                    ViewportInput::NavigateForward => {
                        if let Some(tid) = self.tabs.active_tab_id {
                            self.tabs.clear_tab_active_work(tid);
                        }
                        if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                            wv.go_forward();
                        }
                    }
                    ViewportInput::KeyEvent { kind, vk, ch, native } => {
                        if !self.modifiers.control()
                            && !self.modifiers.alt()
                            && !self.modifiers.logo()
                            && ((kind == 2 && ch >= 0x20)
                                || (kind == 0 && (vk == 0x08 || vk == 0x0D)))
                        {
                            if let Some(tid) = self.tabs.active_tab_id {
                                if self
                                    .tabs
                                    .get_tab(tid)
                                    .is_some_and(|t| !is_internal_page(&t.url))
                                {
                                    self.tabs.note_tab_typed_char(tid);
                                }
                            }
                        }
                        if let Some(wv) = self.tabs.active_tab().and_then(|t| t.webview.as_ref()) {
                            if kind == 0
                                && self.modifiers.control()
                                && !self.modifiers.alt()
                                && !self.modifiers.shift()
                            {
                                if vk == 0x43 || vk == 0x58 {
                                    // Ctrl+C / Ctrl+X: also mirror selected text to Wayland/X11 clipboard
                                    wv.copy_selection_to_os_clipboard();
                                } else if vk == 0x56 {
                                    // Ctrl+V: prefer PNG screenshot, else Wayland/X11 text clipboard
                                    if let Some(png) = crate::engine::read_os_clipboard_image_png() {
                                        wv.paste_png_image(&png);
                                        return Ok(Task::none());
                                    }
                                    if let Some(txt) = crate::engine::read_os_clipboard_text() {
                                        wv.paste_text(&txt);
                                        return Ok(Task::none());
                                    }
                                }
                            }
                            wv.send_key_event(kind, vk, ch, native, mods);
                        }
                    }
                    ViewportInput::Batch(items) => {
                        let tasks: Vec<Task<Message>> = items
                            .into_iter()
                            .map(|item| self.update(Message::Viewport(item)))
                            .collect();
                        return Ok(Task::batch(tasks));
                    }
                }
                Task::none()
            }
            Message::SplitViewport(inp) => {
                self.last_activity_at = Instant::now();
                let mods = self.cef_modifiers();
                let Some(sid) = self.split_tab_id else {
                    return Ok(Task::none());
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
                        let bit = match button {
                            2 => 1 << 5,
                            3 => 1 << 6,
                            _ => 1 << 4,
                        };
                        if pressed {
                            self.mouse_buttons_mask |= bit;
                            self.url_focused = false;
                            self.tab_menu_id = None;
                self.web_panel_menu = None;
                            self.split_focused = true;
                            self.viewport_focused = false;
                        } else {
                            self.mouse_buttons_mask &= !bit;
                        }
                        let clicks = self.next_click_count(x, y, button, pressed);
                        let mods = self.cef_modifiers();
                        if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                            wv.send_mouse_click(x, y, button, !pressed, clicks, mods);
                        }
                    }
                    ViewportInput::MouseWheel { x, y, dx, dy } => {
                        if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                            wv.send_mouse_wheel(x, y, dx, dy, mods);
                            crate::engine::pump_cef_once();
                        }
                    }
                    ViewportInput::NavigateBack => {
                        self.tabs.clear_tab_active_work(sid);
                        if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                            wv.go_back();
                        }
                    }
                    ViewportInput::NavigateForward => {
                        self.tabs.clear_tab_active_work(sid);
                        if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                            wv.go_forward();
                        }
                    }
                    ViewportInput::KeyEvent { kind, vk, ch, native } => {
                        if !self.modifiers.control()
                            && !self.modifiers.alt()
                            && !self.modifiers.logo()
                            && ((kind == 2 && ch >= 0x20)
                                || (kind == 0 && (vk == 0x08 || vk == 0x0D)))
                        {
                            if self
                                .tabs
                                .get_tab(sid)
                                .is_some_and(|t| !is_internal_page(&t.url))
                            {
                                self.tabs.note_tab_typed_char(sid);
                            }
                        }
                        if let Some(wv) = self.tabs.get_tab(sid).and_then(|t| t.webview.as_ref()) {
                            if kind == 0
                                && self.modifiers.control()
                                && !self.modifiers.alt()
                                && !self.modifiers.shift()
                            {
                                if vk == 0x43 || vk == 0x58 {
                                    wv.copy_selection_to_os_clipboard();
                                } else if vk == 0x56 {
                                    if let Some(png) = crate::engine::read_os_clipboard_image_png() {
                                        wv.paste_png_image(&png);
                                        return Ok(Task::none());
                                    }
                                    if let Some(txt) = crate::engine::read_os_clipboard_text() {
                                        wv.paste_text(&txt);
                                        return Ok(Task::none());
                                    }
                                }
                            }
                            wv.send_key_event(kind, vk, ch, native, mods);
                        }
                    }
                    ViewportInput::Batch(items) => {
                        let tasks: Vec<Task<Message>> = items
                            .into_iter()
                            .map(|item| self.update(Message::SplitViewport(item)))
                            .collect();
                        return Ok(Task::batch(tasks));
                    }
                }
                Task::none()
            }
            Message::DragWindow => {
                if let Some(wid) = self.window_id {
                    return Ok(window::drag(wid));
                }
                Task::none()
            }
            Message::MinimizeWindow => {
                if let Some(wid) = self.window_id {
                    return Ok(window::minimize(wid, true));
                }
                Task::none()
            }
            Message::ToggleMaximizeWindow => {
                if let Some(wid) = self.window_id {
                    self.window_maximized = !self.window_maximized;
                    self.save_session();
                    return Ok(Task::batch([
                        window::toggle_maximize(wid),
                        window::is_maximized(wid).map(Message::WindowMaximized),
                    ]));
                }
                Task::none()
            }
            Message::CloseWindow => {
                crate::diag::note("Window close requested: close button or menu");
                self.app_menu_open = false;
                if self.config.tabs.confirm_quit && self.tabs.tab_count() > 1 {
                    self.pending_confirm_quit = true;
                    return Ok(Task::none());
                }
                self.pending_window_requests.push(WindowRequest::CloseThisWindow);
                Task::none()
            }
            other => return Err(other),
        };
        Ok(task)
    }
}

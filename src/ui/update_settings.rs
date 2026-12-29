use std::time::Instant;

use iced::{clipboard, Task};

use crate::config::SidebarMode;
use crate::storage::{
    clear_cef_cache_dir, generate_strong_password, hash_primary_password, set_ask_where_to_save,
    set_custom_downloads_dir,
};
use crate::ui::app::{
    check_is_default_browser, load_wallpaper_handle, make_custom_wallpaper_preview_for,
    make_default_browser, ActiveDrawer, CachedIcons, IxoApp, Message, SettingsCategory,
    WindowRequest,
};

impl IxoApp {
    pub(super) fn try_update_settings(&mut self, message: Message) -> Result<Task<Message>, Message> {
        let task: Task<Message> = match message {
            Message::SelectSettingsCategory(cat) => {
                self.settings_category = cat;
                self.settings_status_toast = None;
                if cat == SettingsCategory::PrivacySecurity {
                    self.settings_disk_usage_text =
                        crate::storage::format_bytes(crate::storage::profile_disk_usage_bytes());
                    self.settings_widevine_status = crate::engine::widevine::inspect_status(
                        &crate::engine::widevine::default_profile_dir(),
                        self.config.privacy.enable_drm,
                    );
                } else if cat == SettingsCategory::HomeStartup {
                    self.settings_is_default_browser = check_is_default_browser();
                    self.detected_browsers = crate::browser::import::detect_installed_browsers();
                }
                Task::none()
            }
            Message::SettingsSearchChanged(q) => {
                self.settings_search = q;
                Task::none()
            }
            Message::SettingMakeDefaultBrowser => {
                let (is_def, toast) = make_default_browser();
                self.settings_is_default_browser = is_def;
                self.settings_status_toast = Some(toast);
                Task::none()
            }
            Message::RefreshDetectedBrowsers => {
                self.detected_browsers = crate::browser::import::detect_installed_browsers();
                self.import_result_banner = None;
                Task::none()
            }
            Message::ImportBookmarksFromBrowser(idx) => {
                if let Some(browser) = self.detected_browsers.get(idx).cloned() {
                    let now = chrono::Local::now().format("%Y-%m-%d").to_string();
                    match crate::browser::import::import_from_detected_browser(
                        &mut self.bookmarks,
                        &browser,
                        &now,
                    ) {
                        Ok(report) => {
                            let summary = report.summary_message();
                            self.import_result_banner = Some((false, summary));
                        }
                        Err(err) => {
                            self.import_result_banner = Some((true, err));
                        }
                    }
                }
                Task::none()
            }
            Message::SettingRestoreSession(v) => {
                self.config.general.restore_session = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAutoCheckUpdates(v) => {
                self.config.general.auto_check_updates = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAutoDownloadUpdates(v) => {
                self.config.general.auto_download_updates = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::UpdaterCheckNow => {
                self.app_menu_open = false;
                let on_settings = self
                    .tabs
                    .active_tab()
                    .map(|t| t.url == "ixo://settings")
                    .unwrap_or(false);
                self.settings_category = SettingsCategory::HomeStartup;
                if !on_settings {
                    self.settings_is_default_browser = check_is_default_browser();
                    self.detected_browsers = crate::browser::import::detect_installed_browsers();
                    self.open_tab_with_url("ixo://settings");
                }
                if !self.update_status.is_busy() {
                    self.last_update_check = std::time::Instant::now();
                    self.update_status = crate::browser::updater::UpdateStatus::Checking;
                    self.settings_status_toast = None;
                    crate::browser::updater::spawn_check_thread(
                        self.config.general.auto_download_updates,
                        std::time::Duration::ZERO,
                        self.updater_tx.clone(),
                    );
                }
                Task::none()
            }
            Message::UpdaterDownloadNow => {
                self.app_menu_open = false;
                if let Some(info) = self.update_status.available_info().cloned() {
                    if let Some(hint) = info.install_kind.manual_update_hint() {
                        self.settings_status_toast = Some(format!("{hint}."));
                        return Ok(Task::none());
                    }
                    let total = info.delta.as_ref().map_or(info.asset.size, |d| d.pack.size);
                    self.update_status = crate::browser::updater::UpdateStatus::Downloading {
                        info: info.clone(),
                        downloaded: 0,
                        total,
                    };
                    crate::browser::updater::spawn_download_thread(info, self.updater_tx.clone());
                }
                Task::none()
            }
            Message::UpdaterApplyNow => {
                self.app_menu_open = false;
                if let Some(pending) = self.update_status.ready_update().cloned() {
                    let ver = pending.version.clone();
                    self.update_status = crate::browser::updater::UpdateStatus::Applying {
                        version: ver.clone(),
                    };
                    match crate::browser::updater::launch_ready_update(&pending) {
                        Ok(true) => {
                            crate::diag::note(&format!("Exit: installing update v{ver}"));
                            self.pending_window_requests.push(WindowRequest::QuitApplication);
                            return Ok(Task::none());
                        }
                        Ok(false) => {
                            self.update_status =
                                crate::browser::updater::UpdateStatus::Ready(pending);
                            self.settings_status_toast = Some(format!(
                                "Opened verified v{ver} update folder for manual installation."
                            ));
                        }
                        Err(err) => {
                            crate::browser::updater::clear_cached_ready_update();
                            self.update_status =
                                crate::browser::updater::UpdateStatus::Error(err.clone());
                            self.settings_status_toast = Some(format!("Update failed: {err}"));
                        }
                    }
                }
                Task::none()
            }
            Message::UpdaterPromptLater => {
                self.update_prompt_dismissed = true;
                Task::none()
            }
            Message::UpdaterPromptUpdateNow => {
                self.update_prompt_dismissed = true;
                match &self.update_status {
                    crate::browser::updater::UpdateStatus::Ready(_) => {
                        return Ok(Task::done(Message::UpdaterApplyNow));
                    }
                    crate::browser::updater::UpdateStatus::Available(_) => {
                        self.update_apply_when_ready = true;
                        return Ok(Task::done(Message::UpdaterDownloadNow));
                    }
                    _ => {
                        // Still downloading in the background: install once it is verified.
                        self.update_apply_when_ready = true;
                    }
                }
                Task::none()
            }
            Message::UpdaterOpenReleaseNotes => {
                self.app_menu_open = false;
                let url = match &self.update_status {
                    crate::browser::updater::UpdateStatus::Ready(p) => p.release_url.clone(),
                    crate::browser::updater::UpdateStatus::Available(i)
                    | crate::browser::updater::UpdateStatus::Downloading { info: i, .. } => {
                        i.release_url.clone()
                    }
                    _ => "https://github.com/ixo-project/ixo/releases/latest".to_string(),
                };
                self.open_tab_with_url(&url);
                Task::none()
            }
            Message::UpdaterDismissWhatsNew => {
                if self.tabs.tab_count() > 1 {
                    if let Some(aid) = self.tabs.active_tab_id {
                        let _ = self.tabs.close_tab(aid);
                        if let Some(t) = self.tabs.active_tab() {
                            self.url_input = super::app::format_display_url(&t.url);
                            self.viewport_focused = !super::app::is_internal_page(&t.url);
                        }
                        self.ensure_active_webview();
                        self.save_session();
                        return Ok(Task::none());
                    }
                }
                self.navigate_active("ixo://start");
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
                    "ixo://start".to_string()
                } else if raw.starts_with("http://")
                    || raw.starts_with("https://")
                    || raw.starts_with("ixo://")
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
                self.config.general.homepage = "ixo://start".to_string();
                self.settings_homepage_input = "ixo://start".to_string();
                let _ = self.config.save();
                self.settings_status_toast = Some("Homepage restored to Ixo Home.".to_string());
                Task::none()
            }
            Message::SettingNewTabUrlMode(mode) => {
                let url = match mode.as_str() {
                    "blank" => "about:blank".to_string(),
                    "homepage" => self.config.general.homepage.clone(),
                    _ => "ixo://start".to_string(),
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
            Message::SettingPickWallpaper => super::app::open_file_dialog(
                super::app::FileDialogPurpose::Wallpaper,
                || {
                    rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                        .pick_file()
                },
            ),
            Message::FileDialogPicked(super::app::FileDialogPurpose::Wallpaper, picked) => {
                if let Some(path) = picked {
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
            Message::SettingScanDownloads(v) => {
                self.config.privacy.scan_downloads = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingVtKeyChanged(v) => {
                self.settings_vt_key_input = v;
                Task::none()
            }
            Message::SettingSaveVtKey => {
                let key: String = self
                    .settings_vt_key_input
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .collect();
                self.config.privacy.virustotal_api_key = key.clone();
                self.settings_vt_key_input = key.clone();
                let _ = self.config.save();
                self.settings_status_toast = Some(if key.is_empty() {
                    "VirusTotal key removed. Downloads get local checks only.".to_string()
                } else {
                    "VirusTotal key saved. New downloads will be scanned.".to_string()
                });
                Task::none()
            }
            Message::SettingThreatProtection(v) => {
                self.config.privacy.threat_protection = v;
                crate::filter::threats::set_enabled(v);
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
                self.broadcast_shield_state_to_webviews(Some(enabled), None, None);
                self.pending_window_requests.push(WindowRequest::SyncShieldState {
                    global_enabled: Some(enabled),
                    host_override: None,
                });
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
            Message::SettingEnableDrm(v) => {
                self.config.privacy.enable_drm = v;
                let _ = self.config.save();
                let profile = crate::engine::widevine::default_profile_dir();
                let status = crate::engine::widevine::set_drm_enabled(&profile, v);
                let toast = status.summary_text();
                self.settings_widevine_status = status;
                self.settings_status_toast = Some(toast);
                Task::none()
            }
            Message::SettingInstallWidevine(force_download) => {
                if self.settings_widevine_busy {
                    return Ok(Task::none());
                }
                if !self.config.privacy.enable_drm {
                    self.config.privacy.enable_drm = true;
                    let _ = self.config.save();
                }
                self.settings_widevine_busy = true;
                self.settings_status_toast = Some(if force_download {
                    "Downloading official Widevine CDM…".to_string()
                } else {
                    "Detecting or downloading Widevine CDM…".to_string()
                });
                let tx = self.engine_tx.clone();
                let profile = crate::engine::widevine::default_profile_dir();
                std::thread::spawn(move || {
                    let res = crate::engine::widevine::install_or_detect(&profile, force_download);
                    let _ = tx.send(crate::engine::EngineEvent::WidevineInstalled(res));
                });
                Task::none()
            }
            Message::SettingClearCookies => {
                crate::engine::clear_all_cookies();
                self.clear_all_pwa_prompt_dismissals();
                self.settings_disk_usage_text =
                    crate::storage::format_bytes(crate::storage::profile_disk_usage_bytes());
                self.settings_status_toast = Some("All cookies cleared.".to_string());
                Task::none()
            }
            Message::SettingClearCache => {
                clear_cef_cache_dir();
                crate::engine::clear_all_cookies();
                self.clear_all_pwa_prompt_dismissals();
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
                    if let Some(host) = crate::storage::site_prefs::host_from_url(&url) {
                        self.clear_pwa_prompt_dismissal_for_host(&host);
                    }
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
                self.broadcast_shield_state_to_webviews(None, Some((&host, true)), None);
                self.pending_window_requests.push(WindowRequest::SyncSitePrefs {
                    reset_pwa_session: false,
                });
                self.pending_window_requests.push(WindowRequest::SyncShieldState {
                    global_enabled: None,
                    host_override: Some((host, true)),
                });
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
                self.icons = CachedIcons::new(
                    &self.config.appearance.accent_color,
                    self.is_light_theme(),
                );
                crate::engine::set_website_color_scheme(&mode);
                for tab in &self.tabs.tabs {
                    if let Some(ref wv) = tab.webview {
                        wv.apply_color_scheme(&mode);
                    }
                }
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAccentColor(hex) => {
                self.config.appearance.accent_color = hex.clone();
                let active_ws_id = self.tabs.active_workspace_id.clone();
                if let Some(ws) = self
                    .tabs
                    .workspaces
                    .iter_mut()
                    .find(|w| w.id == active_ws_id)
                {
                    ws.color_hex = hex.clone();
                }
                self.refresh_workspace_icons();
                let _ = self.config.save();
                self.save_session();
                Task::none()
            }
            Message::SettingDensity(d) => {
                self.config.appearance.density = d;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingDefaultZoom(z) => {
                self.config.appearance.default_zoom = z;
                for tab in &self.tabs.tabs {
                    if let Some(ref wv) = tab.webview {
                        let tab_zoom = self.zoom_for_url(&tab.url);
                        wv.set_zoom_level(tab_zoom);
                    }
                }
                self.sync_active_tab_zoom();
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
            Message::SettingSidebarToolWebPanels(v) => {
                self.config.sidebar.show_web_panels = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSidebarToolScratchpad(v) => {
                self.config.sidebar.show_scratchpad = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingShowAi(v) => {
                self.config.sidebar.show_ai = v;
                if !v && self.active_drawer == ActiveDrawer::Ai {
                    self.set_drawer(ActiveDrawer::None);
                }
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingShowReminders(v) => {
                self.config.sidebar.show_reminders = v;
                if !v && self.active_drawer == ActiveDrawer::Reminders {
                    self.set_drawer(ActiveDrawer::None);
                }
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSidebarCompactTools(v) => {
                self.config.sidebar.compact_tools_menu = v;
                if !v {
                    self.tools_popover_open = false;
                }
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingSidebarUtilitiesInTopbar(v) => {
                self.config.sidebar.utilities_in_topbar = v;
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
            Message::SettingPickDownloadsDir => super::app::open_file_dialog(
                super::app::FileDialogPurpose::DownloadsDir,
                || rfd::FileDialog::new().pick_folder(),
            ),
            Message::FileDialogPicked(super::app::FileDialogPurpose::DownloadsDir, picked) => {
                if let Some(dir) = picked {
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
            Message::SettingTurboDownload(v) => {
                self.config.downloads.turbo_download = v;
                crate::browser::turbo_download::set_turbo_config(
                    v,
                    self.config.downloads.turbo_segments,
                );
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingTurboSegments(n) => {
                self.config.downloads.turbo_segments = n;
                crate::browser::turbo_download::set_turbo_config(
                    self.config.downloads.turbo_download,
                    n,
                );
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingMaxActiveTabs(n) => {
                let clamped = n.clamp(1, 32);
                self.config.performance.max_active_tabs = clamped;
                self.apply_performance_mode();
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingEcoMode(enabled) => {
                self.config.performance.eco_mode = enabled;
                self.app_menu_open = false;
                self.apply_performance_mode();
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAutoEcoOnBattery(enabled) => {
                self.config.performance.auto_eco_on_battery = enabled;
                self.apply_performance_mode();
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingFreezeOnlyMode(enabled) => {
                self.pending_confirm_freeze_only = false;
                self.config.performance.freeze_only_mode = enabled;
                self.apply_performance_mode();
                let _ = self.config.save();
                self.pending_window_requests
                    .push(WindowRequest::SyncFreezeOnlyMode(enabled));
                Task::none()
            }
            Message::RequestEnableFreezeOnlyMode => {
                self.eco_popover_open = false;
                if !self.config.performance.freeze_only_mode {
                    self.pending_confirm_freeze_only = true;
                }
                Task::none()
            }
            Message::ConfirmEnableFreezeOnlyMode => {
                self.pending_confirm_freeze_only = false;
                self.config.performance.freeze_only_mode = true;
                self.apply_performance_mode();
                let _ = self.config.save();
                self.pending_window_requests
                    .push(WindowRequest::SyncFreezeOnlyMode(true));
                Task::none()
            }
            Message::DismissConfirmFreezeOnlyMode => {
                self.pending_confirm_freeze_only = false;
                Task::none()
            }
            Message::SettingNeverHibernateInputChanged(v) => {
                self.settings_never_hibernate_input = v;
                Task::none()
            }
            Message::SettingAddNeverHibernateHost => {
                let raw = self.settings_never_hibernate_input.trim().to_ascii_lowercase();
                let stripped = raw
                    .strip_prefix("https://")
                    .or_else(|| raw.strip_prefix("http://"))
                    .unwrap_or(&raw);
                let host = stripped
                    .split(['/', '?', '#', ':'])
                    .next()
                    .unwrap_or("")
                    .trim_matches('.')
                    .to_string();
                if !host.is_empty()
                    && !self
                        .config
                        .performance
                        .never_hibernate_hosts
                        .iter()
                        .any(|h| h.eq_ignore_ascii_case(&host))
                {
                    self.config.performance.never_hibernate_hosts.push(host);
                    self.tabs.never_hibernate_hosts =
                        self.config.performance.never_hibernate_hosts.clone();
                    let _ = self.config.save();
                }
                self.settings_never_hibernate_input.clear();
                Task::none()
            }
            Message::SettingRemoveNeverHibernateHost(host) => {
                self.config
                    .performance
                    .never_hibernate_hosts
                    .retain(|h| !h.eq_ignore_ascii_case(&host));
                self.tabs.never_hibernate_hosts =
                    self.config.performance.never_hibernate_hosts.clone();
                let _ = self.config.save();
                Task::none()
            }
            Message::OnboardingNext => {
                let next = (self.onboarding_step + 1).min(3);
                if next != self.onboarding_step {
                    self.onboarding_step = next;
                    self.onboarding_anim_at = Instant::now();
                }
                Task::none()
            }
            Message::OnboardingBack => {
                let prev = self.onboarding_step.saturating_sub(1);
                if prev != self.onboarding_step {
                    self.onboarding_step = prev;
                    self.onboarding_anim_at = Instant::now();
                }
                Task::none()
            }
            Message::OnboardingSkip | Message::OnboardingFinish => {
                self.config.general.onboarding_completed = true;
                self.settings_status_toast = None;
                self.onboarding_step = 0;
                self.onboarding_launch_anim = Some(Instant::now());
                let _ = self.config.save();
                self.ensure_active_webview();
                self.sync_viewport_after_layout_change();
                Task::none()
            }
            Message::SettingHibernateAfterMinutes(m) => {
                self.config.performance.hibernate_after_minutes = m.min(240);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingKeepAudioAwake(v) => {
                self.config.performance.keep_audio_awake = v;
                self.tabs.keep_audio_awake = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingKeepPinnedAwake(v) => {
                self.config.performance.keep_pinned_awake = v;
                self.tabs.keep_pinned_awake = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingHardwareAcceleration(v) => {
                self.config.performance.hardware_acceleration = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingZeroCopyGpu(v) => {
                self.config.performance.zero_copy_gpu = v;
                let _ = self.config.save();
                self.settings_status_toast = Some(
                    if v {
                        "Zero-Copy GPU enabled — restart Ixo to apply"
                    } else {
                        "Switched to Compatibility Rendering — restart Ixo to apply"
                    }
                    .to_string(),
                );
                Task::none()
            }
            Message::SettingSmoothScrolling(v) => {
                self.config.performance.smooth_scrolling = v;
                crate::ui::viewport::set_smooth_scroll_enabled(v);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingScrollSpeed(speed) => {
                let rounded = (speed * 10.0).round() / 10.0;
                let clamped = crate::config::clamp_scroll_speed(rounded);
                self.config.performance.scroll_speed = clamped;
                crate::ui::viewport::set_scroll_speed(clamped);
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingHibernateInactiveNow => {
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
                let mut count = 0usize;
                for (tab, is_protected) in self.tabs.tabs.iter_mut().zip(protected) {
                    if !tab.is_sleeping()
                        && Some(tab.id) != active_id
                        && Some(tab.id) != split_id
                        && !tab.keep_awake_session
                        && !(tab.is_audio_playing && keep_audio)
                        && !(tab.is_pinned && keep_pinned)
                        && !is_protected
                    {
                        tab.detach_webview();
                        count += 1;
                    }
                }
                if count > 0 {
                    crate::ui::app::trim_process_heap();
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
            Message::SettingAiEnabled(v) => {
                self.config.ai.enabled = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::AiOpenSetupUrl(url) => {
                let trimmed = url.trim();
                if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
                    self.open_tab_with_url(trimmed);
                }
                Task::none()
            }
            Message::SettingAiProvider(p) => {
                self.config.ai.provider = p;
                self.config.ai.endpoint.clear();
                self.config.ai.model.clear();
                self.ai_endpoint_input.clear();
                self.ai_model_input.clear();
                self.ai_error = None;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAiApiKeyChanged(v) => {
                self.ai_api_key_input = v;
                Task::none()
            }
            Message::SettingAiSaveApiKey => {
                let raw = std::mem::take(&mut self.ai_api_key_input);
                match crate::storage::vault::save_ai_api_key(&raw) {
                    Ok(()) => {
                        self.ai_key_saved = crate::storage::vault::has_ai_api_key();
                        self.config.ai.enabled = true;
                        let _ = self.config.save();
                        self.settings_status_toast = Some(if self.ai_key_saved {
                            "AI API key encrypted and saved in vault.".to_string()
                        } else {
                            "AI API key cleared.".to_string()
                        });
                    }
                    Err(e) => {
                        self.settings_status_toast = Some(format!("Failed to save AI key: {e}"));
                    }
                }
                Task::none()
            }
            Message::SettingAiClearApiKey => {
                crate::storage::vault::clear_ai_api_key();
                self.ai_key_saved = false;
                self.ai_api_key_input.clear();
                self.settings_status_toast = Some("AI API key removed from vault.".to_string());
                Task::none()
            }
            Message::SettingAiModelChanged(v) => {
                self.ai_model_input = v.clone();
                self.config.ai.model = v.trim().to_string();
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAiEndpointChanged(v) => {
                self.ai_endpoint_input = v.clone();
                self.config.ai.endpoint = v.trim().to_string();
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAiIncludePage(v) => {
                self.config.ai.include_page_context = v;
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingAiNtfyTopicChanged(v) => {
                self.ai_ntfy_input = v.clone();
                self.config.ai.ntfy_topic = v.trim().to_string();
                let _ = self.config.save();
                Task::none()
            }
            Message::SettingGcalClientIdChanged(v) => {
                self.gcal_client_id_input = v;
                self.gcal_status = None;
                Task::none()
            }
            Message::SettingGcalClientSecretChanged(v) => {
                self.gcal_client_secret_input = v;
                self.gcal_status = None;
                Task::none()
            }
            Message::SettingGcalConnect => {
                match crate::browser::gcal::start_oauth_flow(
                    self.gcal_client_id_input.clone(),
                    self.gcal_client_secret_input.clone(),
                    self.gcal_tx.clone(),
                ) {
                    Ok(auth_url) => {
                        self.gcal_status = Some(
                            "Opened Google sign-in tab — complete authorization to finish connecting."
                                .to_string(),
                        );
                        self.open_tab_with_url(&auth_url);
                    }
                    Err(err) => {
                        self.gcal_status = Some(err);
                    }
                }
                Task::none()
            }
            Message::SettingGcalDisconnect => {
                crate::browser::gcal::GcalAuthState::disconnect();
                self.gcal_connected = false;
                self.gcal_status = Some("Disconnected from Google Calendar.".to_string());
                Task::none()
            }
            other => return Err(other),
        };
        Ok(task)
    }
}

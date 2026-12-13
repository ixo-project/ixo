pub mod browser;
pub mod config;
pub mod engine;
pub mod filter;
pub mod storage;
pub mod tab;
pub mod ui;

use browser::{AppEvent, BrowserWindow};
use config::Config;
use tao::{
    event::{ElementState, Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    keyboard::{KeyCode, ModifiersState},
};

fn extract_cli_url() -> Option<String> {
    for arg in std::env::args().skip(1) {
        let a = arg.trim();
        if a.is_empty() || a.starts_with('-') {
            continue;
        }
        if a.starts_with("http://")
            || a.starts_with("https://")
            || a.starts_with("file://")
            || a.starts_with("shoclaw://")
            || a.starts_with("view-source:")
        {
            return Some(a.to_string());
        }
        let p = std::path::Path::new(a);
        if p.exists() {
            if let Ok(abs) = p.canonicalize() {
                return Some(format!("file://{}", abs.to_string_lossy()));
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn ipc_socket_path() -> std::path::PathBuf {
    storage::data_dir().join("ipc.sock")
}

#[cfg(target_os = "linux")]
fn try_forward_to_running_instance(url: Option<&str>) -> bool {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    let path = ipc_socket_path();
    if let Ok(mut stream) = UnixStream::connect(&path) {
        let payload = url.unwrap_or("FOCUS");
        let _ = stream.write_all(payload.as_bytes());
        let _ = stream.write_all(b"\n");
        return true;
    }
    false
}

#[cfg(target_os = "linux")]
fn start_single_instance_listener(proxy: tao::event_loop::EventLoopProxy<AppEvent>) {
    use std::io::Read;
    use std::os::unix::net::UnixListener;
    let path = ipc_socket_path();
    let _ = std::fs::remove_file(&path);
    if let Ok(listener) = UnixListener::bind(&path) {
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut s = stream;
                let mut buf = String::new();
                if s.read_to_string(&mut buf).is_ok() {
                    for line in buf.lines() {
                        let msg = line.trim();
                        if !msg.is_empty() {
                            let _ = proxy.send_event(AppEvent::OpenExternalUrl(msg.to_string()));
                        }
                    }
                }
            }
        });
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    engine::init_gdk_x11_backend();

    if let Some(code) = engine::execute_subprocess() {
        std::process::exit(code);
    }

    let cli_url = extract_cli_url();
    #[cfg(target_os = "linux")]
    if try_forward_to_running_instance(cli_url.as_deref()) {
        return Ok(());
    }

    println!("Shoclaw Initializing Chromium (CEF) Engine...");
    #[cfg(target_os = "linux")]
    ui::theme::ensure_wayland_app_identity();
    engine::initialize_cef()?;

    let config = Config::load();
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    #[cfg(target_os = "linux")]
    start_single_instance_listener(proxy.clone());

    let max_active_tabs = config.performance.max_active_tabs;
    let sidebar_mode = config.general.sidebar_mode;

    let mut browser_window = BrowserWindow::new(&event_loop, proxy, config)?;

    if let Some(url) = cli_url {
        browser_window.open_external_url(&url);
    }

    #[cfg(target_os = "linux")]
    engine::start_cef_message_pump();

    // Initial layout synchronization to match GTK container with starting window geometry
    let initial_size = browser_window.window.inner_size();
    let scale = browser_window.window.scale_factor();
    let logical_size = initial_size.to_logical::<f64>(scale);
    let _ = browser_window.handle_resize(logical_size);

    println!(
        "Shoclaw running with max_active_tabs = {}, sidebar_mode = {:?}",
        max_active_tabs, sidebar_mode
    );

    let mut modifiers = ModifiersState::empty();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::UserEvent(app_event) => match app_event {
                AppEvent::NewTab => {
                    let _ = browser_window.open_new_tab();
                }
                AppEvent::SwitchTab(id) => {
                    let _ = browser_window.switch_tab(id);
                }
                AppEvent::CloseTab(id) => {
                    if let Ok(Some(_)) = browser_window.close_tab(id) {
                        // Tab closed and neighbor activated
                    } else if browser_window.tabs.tab_count() == 0 {
                        *control_flow = ControlFlow::Exit;
                    }
                }
                AppEvent::ReloadTab(id) => {
                    let _ = browser_window.reload_tab(id);
                }
                AppEvent::TogglePinTab(id) => {
                    browser_window.toggle_pin_tab(id);
                }
                AppEvent::ReorderTab {
                    from_id,
                    to_id,
                    insert_after,
                } => {
                    browser_window.reorder_tab(from_id, to_id, insert_after);
                }
                AppEvent::MoveTabToSlot {
                    tab_id,
                    is_pinned,
                    target_index,
                } => {
                    browser_window.move_tab_to_slot(tab_id, is_pinned, target_index);
                }
                AppEvent::TickIdleHibernation => {
                    browser_window.tick_idle_hibernation();
                }
                AppEvent::UrlSuggestQuery(query) => {
                    browser_window.update_url_suggestions(&query);
                }
                AppEvent::OpenInSplitView(id) => {
                    browser_window.open_in_split_view(id);
                }
                AppEvent::ToggleSplitView => {
                    browser_window.toggle_split_view();
                }
                AppEvent::SwapSplitPanes => {
                    browser_window.swap_split_panes();
                }
                AppEvent::CloseSplitView => {
                    browser_window.close_split_view();
                }
                AppEvent::OpenFindBar => {
                    browser_window.open_find_bar();
                }
                AppEvent::CloseFindBar => {
                    browser_window.close_find_bar();
                }
                AppEvent::FindInPage {
                    query,
                    forward,
                    find_next,
                } => {
                    browser_window.find_in_page(&query, forward, find_next);
                }
                AppEvent::ZoomIn => {
                    browser_window.adjust_zoom(Some(0.5));
                }
                AppEvent::ZoomOut => {
                    browser_window.adjust_zoom(Some(-0.5));
                }
                AppEvent::ZoomReset => {
                    browser_window.adjust_zoom(None);
                }
                AppEvent::UnloadTab(id) => {
                    browser_window.unload_tab(id);
                }
                AppEvent::DuplicateTab(id) => {
                    let _ = browser_window.duplicate_tab(id);
                }
                AppEvent::CloseOtherTabs(id) => {
                    let _ = browser_window.close_other_tabs(id);
                }
                AppEvent::ReopenClosedTab => {
                    let _ = browser_window.reopen_closed_tab();
                }
                AppEvent::ToggleSidebar => {
                    let _ = browser_window.toggle_sidebar();
                }
                AppEvent::ToggleSidebarHidden => {
                    let _ = browser_window.toggle_sidebar_hidden();
                }
                AppEvent::ResizeSidebar(width) => {
                    browser_window.resize_sidebar(width);
                }
                AppEvent::SyncContentBounds(_sb_width) => {
                    let size = browser_window.window.inner_size();
                    let scale = browser_window.window.scale_factor();
                    let logical = size.to_logical::<f64>(scale);
                    let _ = browser_window.handle_resize(logical);
                }
                AppEvent::ToggleDevTools => {
                    browser_window.toggle_devtools();
                }
                AppEvent::DevToolsClosed => {
                    browser_window.on_devtools_closed();
                }
                AppEvent::ToggleResponsiveMode => {
                    browser_window.toggle_responsive_mode();
                }
                AppEvent::SetResponsiveSize { width, height } => {
                    browser_window.set_responsive_size(width, height);
                }
                AppEvent::TogglePalette => {
                    let _ = browser_window.toggle_palette();
                }
                AppEvent::ClosePalette => {
                    browser_window.hide_palette();
                }
                AppEvent::FocusUrlBar => {
                    browser_window.focus_url_bar();
                }
                AppEvent::OpenSettings => {
                    let _ = browser_window.open_settings();
                }
                AppEvent::OpenHistory => {
                    let _ = browser_window.open_history();
                }
                AppEvent::OpenHistoryPage => {
                    let _ = browser_window.open_history_page();
                }
                AppEvent::ClearHistory => {
                    browser_window.clear_history();
                }
                AppEvent::OpenDownloads => {
                    let _ = browser_window.open_downloads();
                }
                AppEvent::ClearDownloads => {
                    browser_window.clear_downloads();
                }
                AppEvent::RemoveDownloadEntry(id) => {
                    browser_window.remove_download_entry(id);
                }
                AppEvent::CancelDownload(id) => {
                    browser_window.cancel_download(id);
                }
                AppEvent::RetryDownload(url) => {
                    browser_window.retry_download(&url);
                }
                AppEvent::ToggleMuteTab(id) => {
                    browser_window.toggle_mute_tab(id);
                }
                AppEvent::WebSearchSuggestions { query, items } => {
                    browser_window.apply_web_search_suggestions(&query, &items);
                }
                AppEvent::UrlSuggestMove(delta) => {
                    browser_window.url_suggest_move(delta);
                }
                AppEvent::UrlSuggestActivate => {
                    browser_window.url_suggest_activate();
                }
                AppEvent::OpenExternalUrl(url) => {
                    browser_window.open_external_url(&url);
                }
                AppEvent::ConfirmExternalProtocol {
                    scheme,
                    url,
                    origin,
                } => {
                    browser_window.confirm_external_protocol(&scheme, &url, &origin);
                }
                AppEvent::OpenBookmarks => {
                    let _ = browser_window.open_bookmarks();
                }
                AppEvent::ToggleBookmarkCurrent => {
                    browser_window.toggle_bookmark_current();
                }
                AppEvent::SaveBookmark {
                    title,
                    url,
                    folder,
                    tags,
                } => {
                    browser_window.save_bookmark(title, url, folder, tags);
                }
                AppEvent::RemoveBookmark(url) => {
                    browser_window.remove_bookmark(&url);
                }
                AppEvent::ToggleSiteShield { host, enabled } => {
                    browser_window.toggle_site_shield(&host, enabled);
                }
                AppEvent::ClearSiteCookies(url) => {
                    browser_window.clear_site_cookies(&url);
                }
                AppEvent::SetSitePermission { host, kind, state } => {
                    browser_window.set_site_permission(&host, kind, state);
                }
                AppEvent::OpenTranslatePopover => {
                    browser_window.open_translate_popover();
                }
                AppEvent::TranslateActivePage(lang) => {
                    browser_window.translate_active_page(&lang);
                }
                AppEvent::ApplyTranslation {
                    tab_id,
                    offset,
                    items,
                } => {
                    browser_window.apply_translation(tab_id, offset, &items);
                }
                AppEvent::RestoreOriginalPage => {
                    browser_window.restore_original_page();
                }
                AppEvent::RefreshSiteControls => {
                    browser_window.sync_site_controls();
                }
                AppEvent::DownloadUpdated(entry) => {
                    browser_window.handle_download_updated(entry);
                }
                AppEvent::UpdateMaxActiveTabs(max_tabs) => {
                    browser_window.update_max_active_tabs(max_tabs);
                }
                AppEvent::UpdateSearchEngine(template) => {
                    browser_window.update_search_engine(template);
                }
                AppEvent::AddShortcut { name, url } => {
                    browser_window.add_shortcut(name, url);
                }
                AppEvent::EditShortcut { index, name, url } => {
                    browser_window.edit_shortcut(index, name, url);
                }
                AppEvent::RemoveShortcut(idx) => {
                    browser_window.remove_shortcut(idx);
                }
                AppEvent::OpenUrlInNewTab(url) => {
                    let _ = browser_window.open_tab(&url);
                }
                AppEvent::ExecuteCommand(cmd) => {
                    let _ = browser_window.execute_command(&cmd);
                }
                AppEvent::Quit => {
                    if browser_window.request_quit() {
                        println!("Shoclaw: Exiting cleanly per command.");
                        browser_window.tabs.tabs.clear();
                        engine::shutdown_cef();
                        *control_flow = ControlFlow::Exit;
                    }
                }
                AppEvent::Navigate(url) => {
                    let _ = browser_window.navigate_active(&url);
                }
                AppEvent::GoBack => {
                    let _ = browser_window.back_active();
                }
                AppEvent::GoForward => {
                    let _ = browser_window.forward_active();
                }
                AppEvent::Reload => {
                    let _ = browser_window.reload_active();
                }
                AppEvent::StopOrReload => {
                    let _ = browser_window.stop_or_reload_active();
                }
                AppEvent::AudioState { tab_id, playing } => {
                    browser_window.set_tab_audio_state(tab_id, playing);
                }
                AppEvent::TitleChanged { tab_id, title } => {
                    browser_window.update_tab_title(tab_id, title);
                }
                AppEvent::UrlChanged { tab_id, url } => {
                    browser_window.update_tab_url(tab_id, url);
                }
                AppEvent::NavStateChanged {
                    tab_id,
                    is_loading,
                    can_go_back,
                    can_go_forward,
                } => {
                    browser_window.update_tab_nav_state(
                        tab_id,
                        is_loading,
                        can_go_back,
                        can_go_forward,
                    );
                }
                AppEvent::FaviconChanged { tab_id, icon_url } => {
                    browser_window.update_tab_favicon(tab_id, icon_url);
                }
                AppEvent::FaviconCached => {
                    browser_window.sync_sidebar_ui();
                    browser_window.sync_search_engine_pickers();
                    browser_window.sync_site_controls();
                }
                AppEvent::OpenPasswords => {
                    let _ = browser_window.open_passwords();
                }
                AppEvent::OfferSavePassword {
                    origin,
                    username,
                    password,
                } => {
                    browser_window.offer_save_password(origin, username, password);
                }
                AppEvent::SavePassword {
                    origin,
                    username,
                    password,
                } => {
                    browser_window.save_password(origin, username, password);
                }
                AppEvent::UpdatePassword {
                    id,
                    origin,
                    username,
                    password,
                } => {
                    browser_window.update_password(id, origin, username, password);
                }
                AppEvent::DeletePassword(id) => {
                    browser_window.delete_password(id);
                }
                AppEvent::AutofillActivePage { username, password } => {
                    browser_window.autofill_active_page(&username, &password);
                }
                AppEvent::PageLoadedForAutofill { tab_id, url } => {
                    browser_window.on_page_loaded_for_autofill(tab_id, &url);
                }
                AppEvent::UpdateHomepage(url) => {
                    browser_window.update_homepage(url);
                }
                AppEvent::SetRestoreSession(enabled) => {
                    browser_window.set_restore_session(enabled);
                }
                AppEvent::SetShowBookmarksBar(enabled) => {
                    browser_window.set_show_bookmarks_bar(enabled);
                }
                AppEvent::SetGlobalAdblock(enabled) => {
                    browser_window.set_global_adblock(enabled);
                }
                AppEvent::ClearAllCookies => {
                    browser_window.clear_all_cookies();
                }
                AppEvent::SetAskSavePasswords(enabled) => {
                    browser_window.set_ask_save_passwords(enabled);
                }
                AppEvent::SetAutofillPasswords(enabled) => {
                    browser_window.set_autofill_passwords(enabled);
                }
                AppEvent::SetDefaultZoom(zoom) => {
                    browser_window.set_default_zoom(zoom);
                }
                AppEvent::SetKeepAudioAwake(enabled) => {
                    browser_window.set_keep_audio_awake(enabled);
                }
                AppEvent::SetKeepPinnedAwake(enabled) => {
                    browser_window.set_keep_pinned_awake(enabled);
                }
                AppEvent::SetDefaultBrowser => {
                    browser_window.set_default_browser();
                }
                AppEvent::UpdateNewTabUrl(url) => {
                    browser_window.update_new_tab_url(url);
                }
                AppEvent::UpdateStartpageConfig(cfg) => {
                    browser_window.update_startpage_config(cfg);
                }
                AppEvent::AddSearchEngine {
                    name,
                    keyword,
                    url_template,
                } => {
                    browser_window.add_search_engine(name, keyword, url_template);
                }
                AppEvent::ToggleSearchEngine { index, enabled } => {
                    browser_window.toggle_search_engine(index, enabled);
                }
                AppEvent::RemoveSearchEngine(idx) => {
                    browser_window.remove_search_engine(idx);
                }
                AppEvent::UpdateSearchSuggestions {
                    history,
                    bookmarks,
                    open_tabs,
                    shortcuts,
                } => {
                    browser_window.update_search_suggestions(history, bookmarks, open_tabs, shortcuts);
                }
                AppEvent::SetTrackingProtection(level) => {
                    browser_window.set_tracking_protection(level);
                }
                AppEvent::SetSendDntGpc(enabled) => {
                    browser_window.set_send_dnt_gpc(enabled);
                }
                AppEvent::SetHttpsOnly(enabled) => {
                    browser_window.set_https_only(enabled);
                }
                AppEvent::ClearBrowsingData {
                    cookies,
                    cache,
                    history,
                    downloads,
                } => {
                    browser_window.clear_browsing_data(cookies, cache, history, downloads);
                }
                AppEvent::ClearSpecificSiteData(domain) => {
                    browser_window.clear_specific_site_data(&domain);
                }
                AppEvent::SetClearCookiesOnClose(enabled) => {
                    browser_window.set_clear_cookies_on_close(enabled);
                }
                AppEvent::SetHistoryMode(mode) => {
                    browser_window.set_history_mode(mode);
                }
                AppEvent::SetDohConfig { mode, custom_url } => {
                    browser_window.set_doh_config(mode, custom_url);
                }
                AppEvent::AddPasswordException(origin) => {
                    browser_window.add_password_exception(origin);
                }
                AppEvent::RemovePasswordException(origin) => {
                    browser_window.remove_password_exception(&origin);
                }
                AppEvent::SetPrimaryPassword(pass) => {
                    browser_window.set_primary_password(pass);
                }
                AppEvent::ExportPasswordsCsv(path) => {
                    browser_window.export_passwords_csv(&path);
                }
                AppEvent::ImportPasswordsCsv(path) => {
                    browser_window.import_passwords_csv(&path);
                }
                AppEvent::SetWebsiteColorScheme(scheme) => {
                    browser_window.set_website_color_scheme(scheme);
                }
                AppEvent::SetAccentColor(hex) => {
                    browser_window.set_accent_color(hex);
                }
                AppEvent::SetDensity(density) => {
                    browser_window.set_density(density);
                }
                AppEvent::SetMinFontSize(sz) => {
                    browser_window.set_min_font_size(sz);
                }
                AppEvent::SetDownloadDirectory(dir) => {
                    browser_window.set_download_directory(dir);
                }
                AppEvent::SetAskWhereToSave(ask) => {
                    browser_window.set_ask_where_to_save(ask);
                }
                AppEvent::SetClearDownloadsOnExit(clear) => {
                    browser_window.set_clear_downloads_on_exit(clear);
                }
                AppEvent::SetOpenPdfInternally(enabled) => {
                    browser_window.set_open_pdf_internally(enabled);
                }
                AppEvent::UpdateTabsConfig(cfg) => {
                    browser_window.update_tabs_config(cfg);
                }
                AppEvent::SetHibernateAfterMinutes(mins) => {
                    browser_window.set_hibernate_after_minutes(mins);
                }
                AppEvent::SetHardwareAcceleration(enabled) => {
                    browser_window.set_hardware_acceleration(enabled);
                }
                AppEvent::SetSmoothScrolling(enabled) => {
                    browser_window.set_smooth_scrolling(enabled);
                }
                AppEvent::UpdateKeybinding { action, binding } => {
                    browser_window.update_keybinding(action, binding);
                }
                AppEvent::SetTabLayout(layout) => {
                    browser_window.set_tab_layout(layout);
                }
                AppEvent::SetVerticalMode(mode) => {
                    browser_window.set_vertical_mode(mode);
                }
                AppEvent::ToggleCustomizeSidebar => {
                    browser_window.toggle_customize_sidebar();
                }
                AppEvent::SetSidebarExpandOnHover(enabled) => {
                    browser_window.set_sidebar_expand_on_hover(enabled);
                }
                AppEvent::SetSidebarPositionRight(right) => {
                    browser_window.set_sidebar_position_right(right);
                }
                AppEvent::SetSidebarToolVisible { tool, visible } => {
                    browser_window.set_sidebar_tool_visible(&tool, visible);
                }
                AppEvent::SidebarHoverChanged(entered) => {
                    browser_window.handle_sidebar_hover(entered);
                }
                AppEvent::CreateBookmarkFolder { parent, name } => {
                    browser_window.create_bookmark_folder(parent, name);
                }
                AppEvent::RenameBookmarkFolder { old_path, new_name } => {
                    browser_window.rename_bookmark_folder(old_path, new_name);
                }
                AppEvent::DeleteBookmarkFolder(path) => {
                    browser_window.delete_bookmark_folder(path);
                }
                AppEvent::AddBookmarkSeparator(folder) => {
                    browser_window.add_bookmark_separator(folder);
                }
                AppEvent::OpenBookmarkFolderInTabs(folder) => {
                    browser_window.open_bookmark_folder_in_tabs(folder);
                }
                AppEvent::SetBookmarksBarMode(mode) => {
                    browser_window.set_bookmarks_bar_mode(mode);
                }
                AppEvent::SetShowOtherBookmarks(show) => {
                    browser_window.set_show_other_bookmarks(show);
                }
            },
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    if browser_window.request_quit() {
                        println!("Shoclaw: Close requested, exiting cleanly.");
                        browser_window.tabs.tabs.clear();
                        engine::shutdown_cef();
                        *control_flow = ControlFlow::Exit;
                    }
                }
                WindowEvent::Resized(physical_size) => {
                    let scale = browser_window.window.scale_factor();
                    let logical_size = physical_size.to_logical::<f64>(scale);
                    let _ = browser_window.handle_resize(logical_size);
                }
                WindowEvent::ScaleFactorChanged { new_inner_size, scale_factor } => {
                    let logical_size = new_inner_size.to_logical::<f64>(scale_factor);
                    let _ = browser_window.handle_resize(logical_size);
                }
                WindowEvent::ModifiersChanged(new_modifiers) => {
                    modifiers = new_modifiers;
                }
                WindowEvent::KeyboardInput {
                    event: key_event,
                    ..
                } => {
                    if key_event.state == ElementState::Pressed {
                        if key_event.physical_key == KeyCode::F12
                            || (modifiers.control_key()
                                && modifiers.shift_key()
                                && key_event.physical_key == KeyCode::KeyI)
                        {
                            browser_window.toggle_devtools();
                        } else if matches_binding(&browser_window.config.keybindings.command_palette, modifiers, key_event.physical_key) {
                            let _ = browser_window.toggle_palette();
                        } else if modifiers.control_key() && key_event.physical_key == KeyCode::KeyL {
                            browser_window.focus_url_bar();
                        } else if modifiers.control_key() && key_event.physical_key == KeyCode::Comma {
                            let _ = browser_window.open_settings();
                        } else if key_event.physical_key == KeyCode::Escape && browser_window.is_palette_open {
                            browser_window.hide_palette();
                        } else if modifiers.control_key() && modifiers.shift_key() && key_event.physical_key == KeyCode::KeyT {
                            let _ = browser_window.reopen_closed_tab();
                        } else if matches_binding(&browser_window.config.keybindings.new_tab, modifiers, key_event.physical_key) {
                            let _ = browser_window.open_new_tab();
                        } else if modifiers.control_key() && key_event.physical_key == KeyCode::KeyJ {
                            let _ = browser_window.open_downloads();
                        } else if matches_binding(&browser_window.config.keybindings.close_tab, modifiers, key_event.physical_key) {
                            if browser_window.close_active_tab().ok().flatten().is_none() {
                                println!("No tabs left, exiting application.");
                                *control_flow = ControlFlow::Exit;
                            }
                        } else if matches_binding(&browser_window.config.keybindings.toggle_sidebar, modifiers, key_event.physical_key) {
                            let _ = browser_window.toggle_sidebar();
                        } else if modifiers.control_key() && modifiers.shift_key() && key_event.physical_key == KeyCode::KeyB {
                            let _ = browser_window.toggle_sidebar_hidden();
                        } else if modifiers.control_key() && !modifiers.shift_key() && key_event.physical_key == KeyCode::Tab {
                            let _ = browser_window.next_tab();
                        } else if modifiers.control_key() && modifiers.shift_key() && key_event.physical_key == KeyCode::Tab {
                            let _ = browser_window.prev_tab();
                        } else if modifiers.control_key() && key_event.physical_key == KeyCode::KeyR {
                            let _ = browser_window.reload_active();
                        } else if modifiers.alt_key() && key_event.physical_key == KeyCode::ArrowLeft {
                            let _ = browser_window.back_active();
                        } else if modifiers.alt_key() && key_event.physical_key == KeyCode::ArrowRight {
                            let _ = browser_window.forward_active();
                        }
                    }
                }
                _ => {}
            },
            Event::MainEventsCleared => {}
            _ => {}
        }
    });
}

fn matches_binding(binding: &str, modifiers: ModifiersState, key: KeyCode) -> bool {
    let mut want_ctrl = false;
    let mut want_shift = false;
    let mut want_alt = false;
    let mut target_key: Option<KeyCode> = None;

    for raw in binding.split('+') {
        let part = raw.trim().to_lowercase();
        match part.as_str() {
            "ctrl" | "control" => want_ctrl = true,
            "shift" => want_shift = true,
            "alt" => want_alt = true,
            "tab" => target_key = Some(KeyCode::Tab),
            "space" => target_key = Some(KeyCode::Space),
            "comma" | "," => target_key = Some(KeyCode::Comma),
            "a" => target_key = Some(KeyCode::KeyA),
            "b" => target_key = Some(KeyCode::KeyB),
            "c" => target_key = Some(KeyCode::KeyC),
            "d" => target_key = Some(KeyCode::KeyD),
            "e" => target_key = Some(KeyCode::KeyE),
            "f" => target_key = Some(KeyCode::KeyF),
            "g" => target_key = Some(KeyCode::KeyG),
            "h" => target_key = Some(KeyCode::KeyH),
            "i" => target_key = Some(KeyCode::KeyI),
            "j" => target_key = Some(KeyCode::KeyJ),
            "k" => target_key = Some(KeyCode::KeyK),
            "l" => target_key = Some(KeyCode::KeyL),
            "m" => target_key = Some(KeyCode::KeyM),
            "n" => target_key = Some(KeyCode::KeyN),
            "o" => target_key = Some(KeyCode::KeyO),
            "p" => target_key = Some(KeyCode::KeyP),
            "q" => target_key = Some(KeyCode::KeyQ),
            "r" => target_key = Some(KeyCode::KeyR),
            "s" => target_key = Some(KeyCode::KeyS),
            "t" => target_key = Some(KeyCode::KeyT),
            "u" => target_key = Some(KeyCode::KeyU),
            "v" => target_key = Some(KeyCode::KeyV),
            "w" => target_key = Some(KeyCode::KeyW),
            "x" => target_key = Some(KeyCode::KeyX),
            "y" => target_key = Some(KeyCode::KeyY),
            "z" => target_key = Some(KeyCode::KeyZ),
            _ => {}
        }
    }

    target_key == Some(key)
        && modifiers.control_key() == want_ctrl
        && modifiers.shift_key() == want_shift
        && modifiers.alt_key() == want_alt
}

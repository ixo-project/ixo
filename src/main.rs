pub mod browser;
pub mod config;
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "linux")]
    {
        // Disable explicit sync on NVIDIA Wayland/EGL to prevent compositor protocol crashes.
        if std::env::var_os("__NV_DISABLE_EXPLICIT_SYNC").is_none() {
            std::env::set_var("__NV_DISABLE_EXPLICIT_SYNC", "1");
        }

        // Demote hardware VA-API decoders on NVIDIA / hybrid GPUs where Intel media driver causes assertion aborts.
        if std::env::var_os("GST_PLUGIN_FEATURE_RANK").is_none() {
            std::env::set_var(
                "GST_PLUGIN_FEATURE_RANK",
                "vah264dec:NONE,vah265dec:NONE,vavp8dec:NONE,vavp9dec:NONE,vaav1dec:NONE,vajpegdec:NONE,vampeg2dec:NONE,vacompositor:NONE,vadeinterlace:NONE,vapostproc:NONE,vaapisink:NONE,vaapidecodebin:NONE",
            );
        }

        // Software renderer fallback when explicitly requested.
        if std::env::var_os("SHOCLAW_SOFTWARE_RENDER").is_some() {
            println!("[Renderer] Software rendering forced via SHOCLAW_SOFTWARE_RENDER");
        }
    }

    println!("Shoclaw Initializing...");

    let config = Config::load();
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Global WebKitGTK TLS Policy & Persistent Cookies
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::{CookieManagerExt, WebContextExt, WebsiteDataManagerExt};
        if let Some(context) = webkit2gtk::WebContext::default() {
            #[allow(deprecated)]
            context.set_tls_errors_policy(webkit2gtk::TLSErrorsPolicy::Ignore);
            if let Some(dm) = context.website_data_manager() {
                dm.set_tls_errors_policy(webkit2gtk::TLSErrorsPolicy::Ignore);

                if let Some(cookie_mgr) = dm.cookie_manager() {
                    let data_dir = std::env::var_os("XDG_DATA_HOME")
                        .map(std::path::PathBuf::from)
                        .or_else(|| {
                            std::env::var_os("HOME")
                                .map(|h| std::path::PathBuf::from(h).join(".local/share"))
                        })
                        .unwrap_or_else(|| std::path::PathBuf::from("."));
                    let shoclaw_data = data_dir.join("shoclaw");
                    let _ = std::fs::create_dir_all(&shoclaw_data);
                    let cookie_path = shoclaw_data.join("cookies.sqlite");
                    if let Some(path_str) = cookie_path.to_str() {
                        cookie_mgr.set_persistent_storage(
                            path_str,
                            webkit2gtk::CookiePersistentStorage::Sqlite,
                        );
                    }
                    cookie_mgr.set_accept_policy(webkit2gtk::CookieAcceptPolicy::NoThirdParty);
                }
            }
        }
    }

    let homepage = config.general.homepage.clone();
    let max_active_tabs = config.performance.max_active_tabs;
    let sidebar_mode = config.general.sidebar_mode;

    let mut browser_window = BrowserWindow::new(&event_loop, proxy, config)?;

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
                    let _ = browser_window.open_tab(&homepage);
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
                AppEvent::ToggleElementPicker => {
                    browser_window.toggle_element_picker();
                }
                AppEvent::SelectDevToolsNode(idx) => {
                    browser_window.select_devtools_node(idx);
                }
                AppEvent::ApplyDevToolsStyle(css) => {
                    browser_window.apply_devtools_style(&css);
                }
                AppEvent::RefreshDevToolsTab(tab_name) => {
                    browser_window.refresh_devtools_tab(&tab_name);
                }
                AppEvent::EvalDevToolsJs(code) => {
                    browser_window.eval_devtools_js(&code);
                }
                AppEvent::DevToolsConsole { level, message } => {
                    #[cfg(target_os = "linux")]
                    browser_window.devtools.append_console(&level, &message);
                }
                AppEvent::DevToolsDomTree(items) => {
                    #[cfg(target_os = "linux")]
                    browser_window.devtools.set_dom_tree(&items);
                }
                AppEvent::DevToolsSelected(info) => {
                    #[cfg(target_os = "linux")]
                    browser_window.devtools.set_selected_element(&info);
                }
                AppEvent::DevToolsNetwork(text) => {
                    #[cfg(target_os = "linux")]
                    browser_window.devtools.set_network_text(&text);
                }
                AppEvent::DevToolsStorage(text) => {
                    #[cfg(target_os = "linux")]
                    browser_window.devtools.set_storage_text(&text);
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
                AppEvent::ClearHistory => {
                    browser_window.clear_history();
                }
                AppEvent::OpenDownloads => {
                    let _ = browser_window.open_downloads();
                }
                AppEvent::ClearDownloads => {
                    browser_window.clear_downloads();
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
                    println!("Shoclaw: Exiting cleanly per command.");
                    *control_flow = ControlFlow::Exit;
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
                AppEvent::AudioState { tab_id, playing } => {
                    browser_window.set_tab_audio_state(tab_id, playing);
                }
                AppEvent::TitleChanged { tab_id, title } => {
                    browser_window.update_tab_title(tab_id, title);
                }
                AppEvent::UrlChanged { tab_id, url } => {
                    browser_window.update_tab_url(tab_id, url);
                }
            },
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    println!("Shoclaw: Close requested, exiting cleanly.");
                    *control_flow = ControlFlow::Exit;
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
                        } else if modifiers.control_key()
                            && modifiers.shift_key()
                            && key_event.physical_key == KeyCode::KeyM
                        {
                            browser_window.toggle_responsive_mode();
                        } else if modifiers.control_key() && key_event.physical_key == KeyCode::KeyK {
                            let _ = browser_window.toggle_palette();
                        } else if modifiers.control_key() && key_event.physical_key == KeyCode::KeyL {
                            browser_window.focus_url_bar();
                        } else if modifiers.control_key() && key_event.physical_key == KeyCode::Comma {
                            let _ = browser_window.open_settings();
                        } else if key_event.physical_key == KeyCode::Escape && browser_window.is_palette_open {
                            browser_window.hide_palette();
                        } else if modifiers.control_key() && modifiers.shift_key() && key_event.physical_key == KeyCode::KeyT {
                            let _ = browser_window.reopen_closed_tab();
                        } else if modifiers.control_key() && key_event.physical_key == KeyCode::KeyT {
                            let _ = browser_window.open_tab(&homepage);
                        } else if modifiers.control_key() && key_event.physical_key == KeyCode::KeyJ {
                            let _ = browser_window.open_downloads();
                        } else if modifiers.control_key() && key_event.physical_key == KeyCode::KeyW {
                            if browser_window.close_active_tab().ok().flatten().is_none() {
                                println!("No tabs left, exiting application.");
                                *control_flow = ControlFlow::Exit;
                            }
                        } else if modifiers.control_key() && !modifiers.shift_key() && key_event.physical_key == KeyCode::KeyB {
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
                        } else if modifiers.control_key() && key_event.physical_key == KeyCode::KeyH {
                            let _ = browser_window.open_history();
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

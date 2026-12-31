use std::path::PathBuf;
use std::sync::mpsc;

use iced::{window, Size, Task};
use serde_json::{json, Value};

use crate::tab::TabState;
use crate::ui::app::{ActiveDrawer, IxoApp, Message, SettingsCategory};
use crate::ui::daemon::DaemonMessage;

use super::{DebugCommand, DebugReply, DebugRequest};

fn drawer_name(drawer: ActiveDrawer) -> &'static str {
    match drawer {
        ActiveDrawer::None => "none",
        ActiveDrawer::Bookmarks => "bookmarks",
        ActiveDrawer::History => "history",
        ActiveDrawer::Passwords => "passwords",
        ActiveDrawer::Customize => "customize",
        ActiveDrawer::Scratchpad => "scratchpad",
        ActiveDrawer::Ai => "ai",
        ActiveDrawer::Reminders => "reminders",
        ActiveDrawer::WebPanel(_) => "web_panel",
        ActiveDrawer::AddWebPanel => "add_web_panel",
    }
}

fn tab_state_name(state: TabState) -> &'static str {
    match state {
        TabState::Active => "active",
        TabState::Idle => "idle",
        TabState::Sleeping => "sleeping",
    }
}

fn parse_settings_category(name: &str) -> Option<SettingsCategory> {
    match name.trim().to_ascii_lowercase().as_str() {
        "homestartup" | "home" | "startup" | "general" => Some(SettingsCategory::HomeStartup),
        "search" => Some(SettingsCategory::Search),
        "privacysecurity" | "privacy" | "security" => Some(SettingsCategory::PrivacySecurity),
        "passwordsautofill" | "passwords" | "autofill" => Some(SettingsCategory::PasswordsAutofill),
        "appearance" | "theme" => Some(SettingsCategory::Appearance),
        "downloads" => Some(SettingsCategory::Downloads),
        "tabsbrowsing" | "tabs" | "browsing" | "performance" => Some(SettingsCategory::TabsBrowsing),
        "shortcuts" | "keybindings" => Some(SettingsCategory::Shortcuts),
        "aiassistant" | "ai" => Some(SettingsCategory::AiAssistant),
        _ => None,
    }
}

pub fn build_state_json(app: &IxoApp) -> Value {
    let active_id = app.tabs.active_tab_id;
    let tabs: Vec<Value> = app
        .tabs
        .tabs
        .iter()
        .enumerate()
        .map(|(index, tab)| {
            json!({
                "index": index,
                "id": tab.id,
                "title": tab.title,
                "url": tab.url,
                "active": Some(tab.id) == active_id,
                "loading": tab.is_loading,
                "pinned": tab.is_pinned,
                "state": tab_state_name(tab.state),
            })
        })
        .collect();

    let active_url = app
        .tabs
        .active_tab()
        .map(|t| t.url.as_str())
        .unwrap_or("");
    let split_url = app
        .split_tab_id
        .and_then(|sid| app.tabs.get_tab(sid))
        .map(|t| t.url.as_str())
        .unwrap_or("");
    let settings_open = active_url == "ixo://settings" || split_url == "ixo://settings";

    json!({
        "window": {
            "width": app.window_width,
            "height": app.window_height,
            "minimized": app.window_minimized,
            "maximized": app.window_maximized,
            "focused": app.unfocused_since.is_none(),
        },
        "cdp_port": crate::engine::cdp_port(),
        "theme": app.config.appearance.theme,
        "sidebar_mode": format!("{:?}", app.config.general.sidebar_mode),
        "tab_layout": format!("{:?}", app.config.tabs.tab_layout),
        "active_tab_id": active_id,
        "url_input": app.url_input,
        "settings_open": settings_open,
        "settings_category": format!("{:?}", app.settings_category),
        "active_drawer": drawer_name(app.active_drawer),
        "overlays": {
            "app_menu": app.app_menu_open,
            "command_palette": app.cmd_palette_open,
            "eco_popover": app.eco_popover_open,
            "task_manager": app.task_mgr_open,
            "find_bar": app.find_bar_open,
            "devtools": app.devtools_open,
            "glance": app.glance.is_some(),
            "split_tab_id": app.split_tab_id,
        },
        "tabs": tabs,
    })
}

/// Encodes an Iced RGBA screenshot to PNG on a background thread so PNG compression never
/// stalls the UI event loop.
fn save_screenshot_async(
    shot: window::Screenshot,
    path: PathBuf,
    reply_tx: mpsc::Sender<DebugReply>,
) {
    let bg_tx = reply_tx.clone();
    let spawned = std::thread::Builder::new()
        .name("ixo-debug-shot".to_string())
        .spawn(move || {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
            let w = shot.size.width;
            let h = shot.size.height;
            let res = ::image::save_buffer_with_format(
                &path,
                &shot.rgba,
                w,
                h,
                ::image::ColorType::Rgba8,
                ::image::ImageFormat::Png,
            );
            let reply = match res {
                Ok(()) => DebugReply::ok(json!({
                    "path": path.to_string_lossy(),
                    "width": w,
                    "height": h,
                    "scale_factor": shot.scale_factor,
                })),
                Err(e) => DebugReply::err(format!("failed to save PNG: {e}")),
            };
            let _ = bg_tx.send(reply);
        });

    if let Err(e) = spawned {
        let _ = reply_tx.send(DebugReply::err(format!(
            "failed to spawn screenshot writer thread: {e}"
        )));
    }
}

pub fn handle_request(
    wid: window::Id,
    app: &mut IxoApp,
    req: DebugRequest,
) -> Task<DaemonMessage> {
    let DebugRequest { command, reply_tx } = req;

    match command {
        DebugCommand::Ping => {
            let _ = reply_tx.send(DebugReply::ok(json!({
                "pong": true,
                "cdp_port": crate::engine::cdp_port(),
            })));
            Task::none()
        }
        DebugCommand::State => {
            let _ = reply_tx.send(DebugReply::ok(build_state_json(app)));
            Task::none()
        }
        DebugCommand::Screenshot { path } => {
            let out_path = PathBuf::from(path);
            let mut reply_slot = Some(reply_tx);
            window::screenshot(wid).then(move |shot| {
                if let Some(tx) = reply_slot.take() {
                    save_screenshot_async(shot, out_path.clone(), tx);
                }
                Task::none()
            })
        }
        DebugCommand::OpenUrl { url } => {
            app.open_tab_with_url(&url);
            let _ = reply_tx.send(DebugReply::ok(json!({
                "active_tab_id": app.tabs.active_tab_id,
                "url": url,
            })));
            Task::none()
        }
        DebugCommand::NewTab => {
            let task = app
                .update(Message::NewTab)
                .map(move |m| DaemonMessage::Window(wid, m));
            let _ = reply_tx.send(DebugReply::ok(json!({
                "active_tab_id": app.tabs.active_tab_id,
            })));
            task
        }
        DebugCommand::CloseTab { tab_id } => {
            let target = tab_id.or(app.tabs.active_tab_id);
            let Some(id) = target.filter(|&tid| app.tabs.get_tab(tid).is_some()) else {
                let _ = reply_tx.send(DebugReply::err("tab not found"));
                return Task::none();
            };
            let task = app
                .update(Message::CloseTab(id))
                .map(move |m| DaemonMessage::Window(wid, m));
            let _ = reply_tx.send(DebugReply::ok(json!({
                "closed_tab_id": id,
                "active_tab_id": app.tabs.active_tab_id,
            })));
            task
        }
        DebugCommand::SwitchTab { tab_id, index } => {
            let resolved = tab_id.or_else(|| index.and_then(|i| app.tabs.tabs.get(i).map(|t| t.id)));
            let Some(id) = resolved.filter(|&tid| app.tabs.get_tab(tid).is_some()) else {
                let _ = reply_tx.send(DebugReply::err("target tab not found"));
                return Task::none();
            };
            let task = app
                .update(Message::SwitchTab(id))
                .map(move |m| DaemonMessage::Window(wid, m));
            let _ = reply_tx.send(DebugReply::ok(json!({
                "active_tab_id": id,
            })));
            task
        }
        DebugCommand::OpenSettings { category } => {
            let parsed_cat = match category.as_deref() {
                Some(raw) => match parse_settings_category(raw) {
                    Some(cat) => Some(cat),
                    None => {
                        let _ = reply_tx.send(DebugReply::err(format!(
                            "unknown settings category: {raw}"
                        )));
                        return Task::none();
                    }
                },
                None => None,
            };

            let mut tasks = Vec::new();
            if let Some(existing_id) = app
                .tabs
                .tabs
                .iter()
                .find(|t| t.url == "ixo://settings")
                .map(|t| t.id)
            {
                tasks.push(
                    app.update(Message::SwitchTab(existing_id))
                        .map(move |m| DaemonMessage::Window(wid, m)),
                );
            } else {
                app.open_tab_with_url("ixo://settings");
            }

            if let Some(cat) = parsed_cat {
                tasks.push(
                    app.update(Message::SelectSettingsCategory(cat))
                        .map(move |m| DaemonMessage::Window(wid, m)),
                );
            }

            let _ = reply_tx.send(DebugReply::ok(json!({
                "settings_open": true,
                "settings_category": format!("{:?}", app.settings_category),
            })));
            Task::batch(tasks)
        }
        DebugCommand::CloseSettings => {
            let settings_ids: Vec<u64> = app
                .tabs
                .tabs
                .iter()
                .filter(|t| t.url == "ixo://settings")
                .map(|t| t.id)
                .collect();
            let mut tasks = Vec::new();
            for id in settings_ids {
                tasks.push(
                    app.update(Message::CloseTab(id))
                        .map(move |m| DaemonMessage::Window(wid, m)),
                );
            }
            let _ = reply_tx.send(DebugReply::ok(json!({ "settings_open": false })));
            Task::batch(tasks)
        }
        DebugCommand::ToggleDrawer { name } => {
            let msg = match name.trim().to_ascii_lowercase().as_str() {
                "none" | "close" => Message::CloseDrawer,
                "bookmarks" => Message::ToggleBookmarksDrawer,
                "history" => Message::ToggleHistoryDrawer,
                "passwords" => Message::TogglePasswordsDrawer,
                "customize" => Message::ToggleCustomizeDrawer,
                "scratchpad" => Message::ToggleScratchpadDrawer,
                "ai" => Message::ToggleAiDrawer,
                "reminders" => Message::ToggleRemindersDrawer,
                other => {
                    let _ = reply_tx.send(DebugReply::err(format!("unknown drawer: {other}")));
                    return Task::none();
                }
            };
            let task = app.update(msg).map(move |m| DaemonMessage::Window(wid, m));
            let _ = reply_tx.send(DebugReply::ok(json!({
                "active_drawer": drawer_name(app.active_drawer),
            })));
            task
        }
        DebugCommand::Resize { width, height } => {
            let w = width.clamp(640.0, 7680.0);
            let h = height.clamp(420.0, 4320.0);
            let _ = reply_tx.send(DebugReply::ok(json!({
                "width": w,
                "height": h,
            })));
            window::resize(wid, Size::new(w, h))
        }
        DebugCommand::Focus => {
            app.pending_focus_window = false;
            let _ = reply_tx.send(DebugReply::ok(json!({ "focused": true })));
            Task::batch([window::minimize(wid, false), window::gain_focus(wid)])
        }
        DebugCommand::CloseOverlays => {
            let task = app
                .update(Message::CloseOverlays)
                .map(move |m| DaemonMessage::Window(wid, m));
            let _ = reply_tx.send(DebugReply::ok(json!({ "overlays_closed": true })));
            task
        }
        DebugCommand::ToggleDevTools => {
            let task = app
                .update(Message::ToggleDevTools)
                .map(move |m| DaemonMessage::Window(wid, m));
            let _ = reply_tx.send(DebugReply::ok(json!({ "devtools": app.devtools_open })));
            task
        }
        DebugCommand::ClearActiveSiteCookies => {
            let task = app
                .update(Message::ClearActiveSiteCookies)
                .map(move |m| DaemonMessage::Window(wid, m));
            let _ = reply_tx.send(DebugReply::ok(json!({ "cleared": true })));
            task
        }
    }
}

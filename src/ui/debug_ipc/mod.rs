//! Opt-in developer & AI-agent debug control socket (`IXO_DEBUG_IPC=1`).
//!
//! When `IXO_DEBUG_IPC` is unset (normal user sessions), [`start_if_enabled`] returns `None`
//! immediately — no socket is bound, no thread is spawned, and zero memory is allocated.

pub mod handlers;
mod server;

use std::sync::mpsc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

const DEBUG_IPC_ENV: &str = "IXO_DEBUG_IPC";

#[derive(Debug, Clone, PartialEq)]
pub enum DebugCommand {
    Ping,
    State,
    Screenshot { path: String },
    OpenUrl { url: String },
    NewTab,
    CloseTab { tab_id: Option<u64> },
    SwitchTab { tab_id: Option<u64>, index: Option<usize> },
    OpenSettings { category: Option<String> },
    CloseSettings,
    ToggleDrawer { name: String },
    Resize { width: f32, height: f32 },
    Focus,
    CloseOverlays,
    ToggleDevTools,
    ClearActiveSiteCookies,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DebugReply {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl DebugReply {
    pub fn ok(data: Value) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(msg.into()),
        }
    }
}

pub struct DebugRequest {
    pub command: DebugCommand,
    pub reply_tx: mpsc::Sender<DebugReply>,
}

impl DebugRequest {
    pub fn reply(self, reply: DebugReply) {
        let _ = self.reply_tx.send(reply);
    }
}

fn is_enabled_value(val: Option<&str>) -> bool {
    match val.map(str::trim) {
        None | Some("") => false,
        Some(v) => !matches!(v.to_ascii_lowercase().as_str(), "0" | "false" | "no" | "off"),
    }
}

/// Returns `true` only when `IXO_DEBUG_IPC` is set to a truthy value (e.g. `1`).
pub fn is_enabled() -> bool {
    let val = std::env::var(DEBUG_IPC_ENV).ok();
    is_enabled_value(val.as_deref())
}

/// Starts the debug IPC socket listener if `IXO_DEBUG_IPC` is enabled; returns `None` otherwise.
pub fn start_if_enabled() -> Option<mpsc::Receiver<DebugRequest>> {
    if !is_enabled() {
        return None;
    }
    server::start_server()
}

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum RawCommand {
    Ping,
    State,
    Screenshot {
        path: String,
    },
    OpenUrl {
        url: String,
    },
    NewTab,
    CloseTab {
        #[serde(default)]
        tab_id: Option<u64>,
    },
    SwitchTab {
        #[serde(default)]
        tab_id: Option<u64>,
        #[serde(default)]
        index: Option<usize>,
    },
    OpenSettings {
        #[serde(default)]
        category: Option<String>,
    },
    CloseSettings,
    ToggleDrawer {
        name: String,
    },
    Resize {
        width: f32,
        height: f32,
    },
    Focus,
    CloseOverlays,
    ToggleDevTools,
    ClearActiveSiteCookies,
}

pub fn parse_command(line: &str) -> Result<DebugCommand, String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err("empty request".to_string());
    }
    let raw: RawCommand =
        serde_json::from_str(trimmed).map_err(|e| format!("invalid command JSON: {e}"))?;
    let cmd = match raw {
        RawCommand::Ping => DebugCommand::Ping,
        RawCommand::State => DebugCommand::State,
        RawCommand::Screenshot { path } => {
            if path.trim().is_empty() {
                return Err("screenshot path cannot be empty".to_string());
            }
            DebugCommand::Screenshot { path }
        }
        RawCommand::OpenUrl { url } => {
            if url.trim().is_empty() {
                return Err("url cannot be empty".to_string());
            }
            DebugCommand::OpenUrl { url }
        }
        RawCommand::NewTab => DebugCommand::NewTab,
        RawCommand::CloseTab { tab_id } => DebugCommand::CloseTab { tab_id },
        RawCommand::SwitchTab { tab_id, index } => {
            if tab_id.is_none() && index.is_none() {
                return Err("switch_tab requires either tab_id or index".to_string());
            }
            DebugCommand::SwitchTab { tab_id, index }
        }
        RawCommand::OpenSettings { category } => DebugCommand::OpenSettings { category },
        RawCommand::CloseSettings => DebugCommand::CloseSettings,
        RawCommand::ToggleDrawer { name } => DebugCommand::ToggleDrawer { name },
        RawCommand::Resize { width, height } => {
            if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
                return Err("resize width and height must be positive numbers".to_string());
            }
            DebugCommand::Resize { width, height }
        }
        RawCommand::Focus => DebugCommand::Focus,
        RawCommand::CloseOverlays => DebugCommand::CloseOverlays,
        RawCommand::ToggleDevTools => DebugCommand::ToggleDevTools,
        RawCommand::ClearActiveSiteCookies => DebugCommand::ClearActiveSiteCookies,
    };
    Ok(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_gating_defaults_off_and_rejects_falsy_values() {
        assert!(!is_enabled_value(None));
        assert!(!is_enabled_value(Some("")));
        assert!(!is_enabled_value(Some("0")));
        assert!(!is_enabled_value(Some("false")));
        assert!(!is_enabled_value(Some("OFF")));
        assert!(is_enabled_value(Some("1")));
        assert!(is_enabled_value(Some("true")));
    }

    #[test]
    fn parses_valid_debug_commands() {
        assert_eq!(parse_command(r#"{"cmd":"ping"}"#).unwrap(), DebugCommand::Ping);
        assert_eq!(parse_command(r#"{"cmd":"state"}"#).unwrap(), DebugCommand::State);
        assert_eq!(
            parse_command(r#"{"cmd":"screenshot","path":"/tmp/a.png"}"#).unwrap(),
            DebugCommand::Screenshot {
                path: "/tmp/a.png".to_string()
            }
        );
        assert_eq!(
            parse_command(r#"{"cmd":"open_url","url":"https://example.com"}"#).unwrap(),
            DebugCommand::OpenUrl {
                url: "https://example.com".to_string()
            }
        );
        assert_eq!(
            parse_command(r#"{"cmd":"switch_tab","index":1}"#).unwrap(),
            DebugCommand::SwitchTab {
                tab_id: None,
                index: Some(1)
            }
        );
        assert_eq!(
            parse_command(r#"{"cmd":"open_settings","category":"Appearance"}"#).unwrap(),
            DebugCommand::OpenSettings {
                category: Some("Appearance".to_string())
            }
        );
        assert_eq!(
            parse_command(r#"{"cmd":"toggle_drawer","name":"bookmarks"}"#).unwrap(),
            DebugCommand::ToggleDrawer {
                name: "bookmarks".to_string()
            }
        );
        assert_eq!(
            parse_command(r#"{"cmd":"resize","width":1280,"height":720}"#).unwrap(),
            DebugCommand::Resize {
                width: 1280.0,
                height: 720.0
            }
        );
    }

    #[test]
    fn rejects_malformed_or_invalid_commands() {
        assert!(parse_command("").is_err());
        assert!(parse_command("not json").is_err());
        assert!(parse_command(r#"{"cmd":"does_not_exist"}"#).is_err());
        assert!(parse_command(r#"{"cmd":"screenshot","path":"   "}"#).is_err());
        assert!(parse_command(r#"{"cmd":"switch_tab"}"#).is_err());
        assert!(parse_command(r#"{"cmd":"resize","width":-10,"height":500}"#).is_err());
    }
}

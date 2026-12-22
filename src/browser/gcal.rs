use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use ring::digest::{digest, SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::storage::reminders::ReminderEntry;

const GCAL_SCOPE: &str = "https://www.googleapis.com/auth/calendar.events";

/// Returns the bundled Google OAuth Desktop Client credentials embedded at compile time
/// (via GitHub Actions Secrets `IXO_GCAL_CLIENT_ID` / `IXO_GCAL_CLIENT_SECRET`) or via
/// runtime environment variables for local development testing.
pub fn bundled_client_credentials() -> Option<(String, String)> {
    let compile_id = option_env!("IXO_GCAL_CLIENT_ID")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    if let Some(id) = compile_id {
        let secret = option_env!("IXO_GCAL_CLIENT_SECRET")
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        return Some((id, secret));
    }
    let env_id = std::env::var("IXO_GCAL_CLIENT_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;
    let env_secret = std::env::var("IXO_GCAL_CLIENT_SECRET")
        .ok()
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    Some((env_id, env_secret))
}

pub fn has_bundled_client() -> bool {
    bundled_client_credentials().is_some()
}

#[derive(Debug, Clone)]
pub enum GcalEvent {
    Connected,
    Synced(String),
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GcalAuthState {
    pub client_id: String,
    #[serde(default)]
    pub client_secret: String,
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    pub expires_at_unix: i64,
}

impl GcalAuthState {
    pub fn load() -> Option<Self> {
        let raw = crate::storage::vault::load_gcal_auth_json()?;
        serde_json::from_str(raw.as_str()).ok()
    }

    pub fn save(&self) -> Result<(), String> {
        let json = serde_json::to_string(self)
            .map_err(|e| format!("Failed to serialize Google Calendar auth: {e}"))?;
        crate::storage::vault::save_gcal_auth_json(&json)
    }

    pub fn is_connected() -> bool {
        crate::storage::vault::has_gcal_auth()
    }

    pub fn disconnect() {
        crate::storage::vault::clear_gcal_auth();
    }
}

fn enc(s: &str) -> String {
    utf8_percent_encode(s, NON_ALPHANUMERIC).to_string()
}

/// Builds a 1-click "Add to Google Calendar" URL (zero setup, zero OAuth) with title,
/// UTC start/end timestamps, optional attached tab link, and optional daily/weekly recurrence.
pub fn build_gcal_template_url(entry: &ReminderEntry) -> String {
    let start_utc = DateTime::<Utc>::from_timestamp(entry.due_at, 0).unwrap_or_else(Utc::now);
    let end_utc = start_utc + ChronoDuration::minutes(15);
    let dates = format!(
        "{}/{}",
        start_utc.format("%Y%m%dT%H%M%SZ"),
        end_utc.format("%Y%m%dT%H%M%SZ")
    );
    let details = if entry.tab_url.is_empty() {
        "Created with Ixo Browser".to_string()
    } else {
        format!("Saved from Ixo Browser: {}", entry.tab_url)
    };

    let mut url = format!(
        "https://calendar.google.com/calendar/render?action=TEMPLATE&text={}&dates={}&details={}",
        enc(&entry.title),
        dates,
        enc(&details),
    );
    match entry.repeat.as_str() {
        "daily" => url.push_str(&format!("&recur={}", enc("RRULE:FREQ=DAILY"))),
        "weekly" => url.push_str(&format!("&recur={}", enc("RRULE:FREQ=WEEKLY"))),
        _ => {}
    }
    url
}

fn random_b64url(num_bytes: usize) -> Result<String, String> {
    let rng = SystemRandom::new();
    let mut buf = vec![0u8; num_bytes];
    rng.fill(&mut buf)
        .map_err(|_| "Failed to generate cryptographic random bytes".to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

fn pkce_s256_challenge(verifier: &str) -> String {
    let hash = digest(&SHA256, verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(hash.as_ref())
}

fn parse_oauth_callback_request(req: &str) -> (Option<String>, Option<String>, Option<String>) {
    let first_line = req.lines().next().unwrap_or("");
    let path = first_line.split_whitespace().nth(1).unwrap_or("");
    let query = path.split_once('?').map(|(_, q)| q).unwrap_or("");

    let mut code = None;
    let mut state = None;
    let mut error = None;

    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        let decoded = percent_encoding::percent_decode_str(&v.replace('+', " "))
            .decode_utf8_lossy()
            .into_owned();
        match k {
            "code" => code = Some(decoded),
            "state" => state = Some(decoded),
            "error" => error = Some(decoded),
            _ => {}
        }
    }
    (code, state, error)
}

/// Starts a loopback OAuth 2.0 + PKCE flow on `127.0.0.1:<ephemeral_port>` and returns
/// the Google authorization URL for Ixo to open in a tab.
pub fn start_oauth_flow(
    client_id: String,
    client_secret: String,
    tx: mpsc::Sender<GcalEvent>,
) -> Result<String, String> {
    let (clean_id, clean_secret) = if !client_id.trim().is_empty() {
        (client_id.trim().to_string(), client_secret.trim().to_string())
    } else if let Some((bundled_id, bundled_secret)) = bundled_client_credentials() {
        (bundled_id, bundled_secret)
    } else {
        return Err("Enter your Google OAuth Client ID first.".to_string());
    };

    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Failed to bind localhost OAuth callback: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Failed to read callback port: {e}"))?
        .port();
    let _ = listener.set_nonblocking(true);

    let verifier = random_b64url(32)?;
    let challenge = pkce_s256_challenge(&verifier);
    let expected_state = random_b64url(16)?;
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");

    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&code_challenge={}&code_challenge_method=S256&state={}",
        enc(&clean_id),
        enc(&redirect_uri),
        enc(GCAL_SCOPE),
        enc(&challenge),
        enc(&expected_state),
    );

    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(180);
        let mut accepted = None;
        while Instant::now() < deadline {
            match listener.accept() {
                Ok((stream, _)) => {
                    accepted = Some(stream);
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(80));
                }
                Err(e) => {
                    let _ = tx.send(GcalEvent::Error(format!("OAuth listener error: {e}")));
                    return;
                }
            }
        }

        let Some(mut stream) = accepted else {
            let _ = tx.send(GcalEvent::Error(
                "Google Calendar sign-in timed out (3 min).".to_string(),
            ));
            return;
        };

        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut buf = [0u8; 4096];
        let n = stream.read(&mut buf).unwrap_or(0);
        let req_str = String::from_utf8_lossy(&buf[..n]);
        let (code_opt, state_opt, err_opt) = parse_oauth_callback_request(&req_str);

        let send_html = |stream: &mut std::net::TcpStream, heading: &str, msg: &str| {
            let body = format!(
                "<!doctype html><html><body style=\"font-family:system-ui;background:#111;color:#eee;display:flex;align-items:center;justify-content:center;height:100vh;margin:0\"><div style=\"text-align:center\"><h2>{heading}</h2><p style=\"color:#aaa\">{msg}</p></div></body></html>"
            );
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        };

        if let Some(err) = err_opt {
            send_html(&mut stream, "Connection Cancelled", "You can close this tab.");
            let _ = tx.send(GcalEvent::Error(format!("Google OAuth denied: {err}")));
            return;
        }
        if state_opt.as_deref() != Some(expected_state.as_str()) {
            send_html(&mut stream, "Invalid OAuth State", "Please try connecting again.");
            let _ = tx.send(GcalEvent::Error("OAuth state mismatch.".to_string()));
            return;
        }
        let Some(code) = code_opt else {
            send_html(&mut stream, "Missing Authorization Code", "Please try again.");
            let _ = tx.send(GcalEvent::Error("Missing OAuth code from Google.".to_string()));
            return;
        };

        // Exchange code for access + refresh tokens
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(15))
            .build();
        let mut form: Vec<(&str, &str)> = vec![
            ("code", &code),
            ("client_id", &clean_id),
            ("redirect_uri", &redirect_uri),
            ("grant_type", "authorization_code"),
            ("code_verifier", &verifier),
        ];
        if !clean_secret.is_empty() {
            form.push(("client_secret", &clean_secret));
        }

        match agent.post("https://oauth2.googleapis.com/token").send_form(&form) {
            Ok(resp) => {
                let text = resp.into_string().unwrap_or_default();
                let parsed: serde_json::Value = match serde_json::from_str(&text) {
                    Ok(v) => v,
                    Err(e) => {
                        send_html(&mut stream, "Token Error", "Invalid response from Google.");
                        let _ = tx.send(GcalEvent::Error(format!("Invalid token JSON: {e}")));
                        return;
                    }
                };
                let access_token = parsed
                    .get("access_token")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let refresh_token = parsed
                    .get("refresh_token")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let expires_in = parsed
                    .get("expires_in")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(3600);

                if access_token.is_empty() {
                    send_html(&mut stream, "Token Error", "Google did not return an access token.");
                    let _ = tx.send(GcalEvent::Error("Missing access_token in response.".to_string()));
                    return;
                }

                let state = GcalAuthState {
                    client_id: clean_id,
                    client_secret: clean_secret,
                    access_token,
                    refresh_token,
                    expires_at_unix: Utc::now().timestamp() + expires_in,
                };
                if let Err(e) = state.save() {
                    send_html(&mut stream, "Vault Save Error", "Could not save token.");
                    let _ = tx.send(GcalEvent::Error(e));
                    return;
                }

                send_html(
                    &mut stream,
                    "Google Calendar Connected",
                    "New reminders in Ixo will now auto-sync to your Google Calendar. You can close this tab.",
                );
                let _ = tx.send(GcalEvent::Connected);
            }
            Err(ureq::Error::Status(code, resp)) => {
                let body = resp.into_string().unwrap_or_default();
                send_html(&mut stream, "Token Exchange Failed", "Check your Client ID / Secret and try again.");
                let _ = tx.send(GcalEvent::Error(format!("Google token HTTP {code}: {body}")));
            }
            Err(e) => {
                send_html(&mut stream, "Network Error", "Could not reach Google OAuth.");
                let _ = tx.send(GcalEvent::Error(format!("Token request failed: {e}")));
            }
        }
    });

    Ok(auth_url)
}

fn refresh_access_token(state: &mut GcalAuthState) -> Result<(), String> {
    if state.refresh_token.is_empty() {
        return Err("Google Calendar session expired — please reconnect in Settings.".to_string());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();
    let mut form: Vec<(&str, &str)> = vec![
        ("client_id", &state.client_id),
        ("refresh_token", &state.refresh_token),
        ("grant_type", "refresh_token"),
    ];
    if !state.client_secret.is_empty() {
        form.push(("client_secret", &state.client_secret));
    }

    let resp = agent
        .post("https://oauth2.googleapis.com/token")
        .send_form(&form)
        .map_err(|e| format!("Google token refresh failed: {e}"))?;
    let text = resp
        .into_string()
        .map_err(|e| format!("Failed to read refresh response: {e}"))?;
    let parsed: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("Invalid refresh JSON: {e}"))?;
    let new_token = parsed
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing access_token on refresh".to_string())?;
    let expires_in = parsed
        .get("expires_in")
        .and_then(|v| v.as_i64())
        .unwrap_or(3600);

    state.access_token = new_token.to_string();
    state.expires_at_unix = Utc::now().timestamp() + expires_in;
    let _ = state.save();
    Ok(())
}

/// Automatically pushes a newly created reminder to the user's primary Google Calendar
/// in a 1-shot background thread when Google Calendar OAuth is connected.
pub fn sync_reminder_async(entry: ReminderEntry, tx: mpsc::Sender<GcalEvent>) {
    if !GcalAuthState::is_connected() {
        return;
    }
    std::thread::spawn(move || {
        let Some(mut state) = GcalAuthState::load() else {
            return;
        };
        if Utc::now().timestamp() + 60 >= state.expires_at_unix {
            if let Err(err) = refresh_access_token(&mut state) {
                let _ = tx.send(GcalEvent::Error(err));
                return;
            }
        }

        let start_utc = DateTime::<Utc>::from_timestamp(entry.due_at, 0).unwrap_or_else(Utc::now);
        let end_utc = start_utc + ChronoDuration::minutes(15);
        let description = if entry.tab_url.is_empty() {
            "Created with Ixo Browser".to_string()
        } else {
            format!("Saved from Ixo Browser: {}", entry.tab_url)
        };

        let mut payload = serde_json::json!({
            "summary": entry.title,
            "description": description,
            "start": { "dateTime": start_utc.to_rfc3339() },
            "end": { "dateTime": end_utc.to_rfc3339() },
            "reminders": { "useDefault": true }
        });
        match entry.repeat.as_str() {
            "daily" => {
                payload["recurrence"] = serde_json::json!(["RRULE:FREQ=DAILY"]);
            }
            "weekly" => {
                payload["recurrence"] = serde_json::json!(["RRULE:FREQ=WEEKLY"]);
            }
            _ => {}
        }

        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(15))
            .build();
        let body = serde_json::to_string(&payload).unwrap_or_default();
        let res = agent
            .post("https://www.googleapis.com/calendar/v3/calendars/primary/events")
            .set("Authorization", &format!("Bearer {}", state.access_token))
            .set("Content-Type", "application/json")
            .send_string(&body);

        match res {
            Ok(_) => {
                let _ = tx.send(GcalEvent::Synced(entry.title));
            }
            Err(ureq::Error::Status(code, resp)) => {
                let err_body = resp.into_string().unwrap_or_default();
                let _ = tx.send(GcalEvent::Error(format!(
                    "Google Calendar sync HTTP {code}: {}",
                    err_body.chars().take(120).collect::<String>()
                )));
            }
            Err(err) => {
                let _ = tx.send(GcalEvent::Error(format!("Google Calendar sync failed: {err}")));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gcal_template_url_encoding_and_recurrence() {
        let entry = ReminderEntry {
            id: 7,
            title: "Team Sync & Demo".into(),
            due_at: 1_766_400_000,
            repeat: "daily".into(),
            done: false,
            notified: false,
            tab_url: "https://github.com/ixo-project/ixo".into(),
        };
        let url = build_gcal_template_url(&entry);
        assert!(url.starts_with("https://calendar.google.com/calendar/render?action=TEMPLATE"));
        assert!(url.contains("text=Team%20Sync%20%26%20Demo"));
        assert!(url.contains("recur=RRULE%3AFREQ%3DDAILY"));
        assert!(url.contains("github%2Ecom"));
    }

    #[test]
    fn test_pkce_s256_challenge_matches_rfc7636() {
        // RFC 7636 Appendix B test vector
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_s256_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn test_parse_oauth_callback_query() {
        let req = "GET /callback?state=abc123&code=4%2F0AQlEd8 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
        let (code, state, err) = parse_oauth_callback_request(req);
        assert_eq!(code.as_deref(), Some("4/0AQlEd8"));
        assert_eq!(state.as_deref(), Some("abc123"));
        assert!(err.is_none());
    }
}

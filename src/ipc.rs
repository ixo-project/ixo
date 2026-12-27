use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc;
use std::time::Duration;

pub trait NoConsole {
    fn no_console(&mut self) -> &mut Self;
}

impl NoConsole for std::process::Command {
    #[cfg(windows)]
    fn no_console(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(0x0800_0000)
    }

    #[cfg(not(windows))]
    fn no_console(&mut self) -> &mut Self {
        self
    }
}

/// DNS-over-HTTPS endpoint that Ixo's own background `curl` calls (favicons, search
/// suggestions, filter lists) should use, so they do not leak hostnames to the system resolver
/// while the browser itself resolves over DoH.
static CURL_DOH_URL: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Keeps `curl` in step with the browser's DoH setting (same mode names as the config).
pub fn set_curl_doh(doh_mode: &str, custom_url: &str) {
    let url = match doh_mode {
        "off" => None,
        "quad9" => Some("https://dns.quad9.net/dns-query".to_string()),
        "google" => Some("https://dns.google/dns-query".to_string()),
        "custom" => {
            let u = custom_url.trim().replace("{?dns}", "");
            (u.starts_with("https://") && !u.chars().any(|c| c.is_whitespace() || c == '{'))
                .then_some(u)
        }
        _ => Some("https://chrome.cloudflare-dns.com/dns-query".to_string()),
    };
    if let Ok(mut g) = CURL_DOH_URL.lock() {
        *g = url;
    }
}

/// `curl --doh-url` exists since curl 7.62 (Windows 10 1803 shipped 7.55).
fn curl_supports_doh() -> bool {
    static SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SUPPORTED.get_or_init(|| {
        let Ok(out) = std::process::Command::new("curl")
            .arg("--version")
            .no_console()
            .output()
        else {
            return false;
        };
        parse_curl_version(&String::from_utf8_lossy(&out.stdout))
            .map(|v| v >= (7, 62))
            .unwrap_or(false)
    })
}

fn parse_curl_version(text: &str) -> Option<(u32, u32)> {
    let ver = text.split_whitespace().nth(1)?;
    let mut parts = ver.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?;
    Some((major, minor))
}

pub trait CurlDoh {
    /// Adds `--doh-url` when the browser uses DNS-over-HTTPS and curl supports it.
    fn with_doh(&mut self) -> &mut Self;
}

impl CurlDoh for std::process::Command {
    fn with_doh(&mut self) -> &mut Self {
        let url = CURL_DOH_URL.lock().ok().and_then(|g| g.clone());
        if let Some(url) = url {
            if curl_supports_doh() {
                self.args(["--doh-url", url.as_str()]);
            }
        }
        self
    }
}

const MAX_IPC_LINE_BYTES: u64 = 4096;
const IPC_READ_TIMEOUT: Duration = Duration::from_secs(2);
const ACCEPTED_SCHEMES: [&str; 5] = ["http://", "https://", "file://", "ixo://", "view-source:"];
pub const FOCUS_WINDOW_SIGNAL: &str = "ixo://__focus__";
pub const APP_LAUNCH_PREFIX: &str = "ixo://__app__?";

/// Encodes a `--app=<url>` launch for single-instance IPC handoff to the running daemon.
pub fn encode_app_launch_target(url: &str, app_id: Option<&str>) -> String {
    use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
    let enc_url = utf8_percent_encode(url.trim(), NON_ALPHANUMERIC).to_string();
    match app_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => {
            let enc_id = utf8_percent_encode(id, NON_ALPHANUMERIC).to_string();
            format!("{APP_LAUNCH_PREFIX}id={enc_id}&url={enc_url}")
        }
        None => format!("{APP_LAUNCH_PREFIX}url={enc_url}"),
    }
}

/// Decodes an `ixo://__app__?...` IPC payload into `(url, optional_app_id)`.
pub fn decode_app_launch_target(target: &str) -> Option<(String, Option<String>)> {
    let query = target.strip_prefix(APP_LAUNCH_PREFIX)?;
    let mut url: Option<String> = None;
    let mut app_id: Option<String> = None;
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        let decoded = percent_encoding::percent_decode_str(v)
            .decode_utf8()
            .ok()?
            .into_owned();
        match k {
            "url" => url = Some(decoded),
            "id" if !decoded.is_empty() => app_id = Some(decoded),
            _ => {}
        }
    }
    let url = url?;
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return None;
    }
    Some((url, app_id))
}

fn read_forwarded_target<R: Read>(source: R) -> Option<String> {
    let mut line = String::new();
    BufReader::new(source.take(MAX_IPC_LINE_BYTES))
        .read_line(&mut line)
        .ok()?;
    let target = line.trim();
    let lower = target.to_ascii_lowercase();
    if target.chars().any(char::is_control)
        || !ACCEPTED_SCHEMES.iter().any(|scheme| lower.starts_with(scheme))
    {
        return None;
    }
    Some(target.to_string())
}

/// Reply the running window sends once it has taken a forwarded URL. A launch only exits when
/// it gets this, so a hung or half-closed Ixo, or another program that now holds a stale port,
/// can no longer swallow the launch.
const IPC_ACK: &[u8] = b"ixo-ok\n";
/// How long a running window has to answer (its UI wakes immediately via `wake_ui_event_loop`).
const IPC_ACK_TIMEOUT: Duration = Duration::from_millis(2500);

/// Reads the running instance's answer after a URL was sent.
fn wait_for_ack<S: Read>(mut stream: S) -> bool {
    let mut buf = [0u8; 16];
    let mut got = 0;
    loop {
        match stream.read(&mut buf[got..]) {
            // Closed without the answer: not a window that took the request. Ixo 1.4.1 and
            // older also close without answering, but so does almost any other program that
            // picked up a stale port, and treating that as Ixo made every launch vanish.
            Ok(0) => return false,
            Ok(n) => {
                got += n;
                if got >= IPC_ACK.len() {
                    return buf[..IPC_ACK.len()] == *IPC_ACK;
                }
                if buf[..got] != IPC_ACK[..got] {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
}

/// Attempt to forward a URL to an already-running Ixo instance.
/// Returns `true` if another instance received the URL (caller should exit).
#[cfg(unix)]
pub fn try_forward_url_to_running_instance(url: &str) -> bool {
    use std::os::unix::net::UnixStream;
    let sock_path = crate::storage::data_dir().join("ipc.sock");
    let Ok(mut stream) = UnixStream::connect(&sock_path) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(IPC_ACK_TIMEOUT));
    if writeln!(stream, "{}", url).and_then(|_| stream.flush()).is_err() {
        return false;
    }
    wait_for_ack(&stream)
}

#[cfg(windows)]
pub fn try_forward_url_to_running_instance(url: &str) -> bool {
    use std::net::TcpStream;
    let port_path = crate::storage::data_dir().join("ipc.port");
    let Ok(port_str) = std::fs::read_to_string(&port_path) else {
        return false;
    };
    let Ok(port) = port_str.trim().parse::<u16>() else {
        let _ = std::fs::remove_file(&port_path);
        return false;
    };
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(500)) else {
        let _ = std::fs::remove_file(&port_path);
        return false;
    };
    let _ = stream.set_read_timeout(Some(IPC_ACK_TIMEOUT));
    if writeln!(stream, "{}", url).and_then(|_| stream.flush()).is_err() {
        return false;
    }
    if wait_for_ack(&stream) {
        return true;
    }
    // Nothing that answers like Ixo listens there any more (crash, forced close, port reused).
    let _ = std::fs::remove_file(&port_path);
    false
}

/// Returns `false` in private mode so private windows always open as isolated instances
/// instead of forwarding to or hijacking the normal single-instance IPC socket.
pub fn should_use_single_instance_ipc(is_private: bool) -> bool {
    !is_private
}

/// Launches a new isolated Private / Incognito Ixo window (`ixo --private`).
pub fn spawn_private_window() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe)
            .arg("--private")
            .no_console()
            .spawn();
    }
}

/// Attempt to wake and focus an already-running Ixo instance when launched with no URL.
pub fn try_focus_running_instance() -> bool {
    try_forward_url_to_running_instance(FOCUS_WINDOW_SIGNAL)
}

/// A URL another launch forwarded. The window calls `done` once it has taken it, which is the
/// answer that tells the other launch it may exit.
pub struct Forwarded {
    pub target: String,
    ack: mpsc::Sender<()>,
}

impl Forwarded {
    pub fn done(&self) {
        let _ = self.ack.send(());
    }
}

/// Reads one forwarded URL, hands it to the window and answers only if the window took it.
fn serve_one<S: Read + Write>(mut stream: S, tx: &mpsc::Sender<Forwarded>) {
    let Some(target) = read_forwarded_target(&mut stream) else {
        return;
    };
    let (ack, taken) = mpsc::channel();
    if tx.send(Forwarded { target, ack }).is_err() {
        return;
    }
    crate::engine::wake_ui_event_loop();
    if taken.recv_timeout(IPC_ACK_TIMEOUT).is_ok() {
        let _ = stream.write_all(IPC_ACK);
        let _ = stream.flush();
    }
}

/// Start the cross-platform single-instance IPC listener on a background thread.
#[cfg(unix)]
pub fn start_ipc_server() -> mpsc::Receiver<Forwarded> {
    use std::os::unix::net::UnixListener;
    let (tx, rx) = mpsc::channel();
    let sock_path = crate::storage::data_dir().join("ipc.sock");
    let _ = std::fs::remove_file(&sock_path);
    if let Ok(listener) = UnixListener::bind(&sock_path) {
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(IPC_READ_TIMEOUT));
                serve_one(stream, &tx);
            }
        });
    }
    rx
}

#[cfg(windows)]
pub fn start_ipc_server() -> mpsc::Receiver<Forwarded> {
    use std::net::TcpListener;
    let (tx, rx) = mpsc::channel();
    if let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) {
        if let Ok(addr) = listener.local_addr() {
            let port_path = crate::storage::data_dir().join("ipc.port");
            let _ = std::fs::write(&port_path, addr.port().to_string());
        }
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(IPC_READ_TIMEOUT));
                serve_one(stream, &tx);
            }
        });
    }
    rx
}

/// Cross-platform OS helpers for opening files, revealing in folder, and launching external URLs.
pub fn open_path_in_os(path: &str) {
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", path])
        .no_console()
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
}

pub fn reveal_file_in_folder(path: &str) {
    #[cfg(target_os = "linux")]
    {
        let p = std::path::Path::new(path);
        let folder = p
            .parent()
            .map(|d| d.to_string_lossy().to_string())
            .unwrap_or_else(|| {
                crate::storage::effective_downloads_dir()
                    .to_string_lossy()
                    .to_string()
            });
        let _ = std::process::Command::new("xdg-open").arg(&folder).spawn();
    }
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer")
        .args(["/select,", path])
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open")
        .args(["-R", path])
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::read_forwarded_target;
    use super::{wait_for_ack, IPC_ACK};

    #[test]
    fn parses_curl_version_line() {
        assert_eq!(
            super::parse_curl_version("curl 8.5.0 (x86_64-pc-linux-gnu) libcurl/8.5.0"),
            Some((8, 5))
        );
        assert_eq!(super::parse_curl_version("curl 7.55.1 (Windows) libcurl/7.55.1"), Some((7, 55)));
        assert_eq!(super::parse_curl_version("garbage"), None);
    }
    use std::io::Cursor;

    #[test]
    fn accepts_a_single_web_url() {
        assert_eq!(
            read_forwarded_target(Cursor::new("https://example.com/a\n")).as_deref(),
            Some("https://example.com/a")
        );
        assert_eq!(
            read_forwarded_target(Cursor::new(format!("{}\n", super::FOCUS_WINDOW_SIGNAL))).as_deref(),
            Some(super::FOCUS_WINDOW_SIGNAL)
        );
    }

    #[test]
    fn rejects_http_request_lines_and_unknown_schemes() {
        assert!(read_forwarded_target(Cursor::new("POST / HTTP/1.1\r\nHost: x\r\n\r\nhttps://evil.test")).is_none());
        assert!(read_forwarded_target(Cursor::new("javascript:alert(1)\n")).is_none());
        assert!(read_forwarded_target(Cursor::new("")).is_none());
    }

    #[test]
    fn rejects_control_characters() {
        assert!(read_forwarded_target(Cursor::new("https://a.test/\u{1b}[0m\n")).is_none());
    }

    #[test]
    fn launch_exits_only_when_ixo_answers() {
        assert!(wait_for_ack(Cursor::new(IPC_ACK.to_vec())));
        // A program that just hangs up (as one on a reused port does) is not Ixo.
        assert!(!wait_for_ack(Cursor::new(Vec::new())));
        // Another program on a reused port, or a cut-off answer.
        assert!(!wait_for_ack(Cursor::new(b"HTTP/1.1 400 Bad Request\r\n".to_vec())));
        assert!(!wait_for_ack(Cursor::new(b"ixo".to_vec())));
    }

    #[test]
    fn private_mode_bypasses_single_instance_ipc() {
        assert!(!super::should_use_single_instance_ipc(true));
        assert!(super::should_use_single_instance_ipc(false));
    }

    #[cfg(unix)]
    #[test]
    fn running_window_answers_after_taking_the_url() {
        use std::io::Write;
        use std::os::unix::net::UnixStream;
        let (tx, rx) = std::sync::mpsc::channel();
        let (mut client, server) = UnixStream::pair().unwrap();
        let t = std::thread::spawn(move || super::serve_one(server, &tx));
        writeln!(client, "https://example.com/").unwrap();
        let fwd = rx.recv().unwrap();
        assert_eq!(fwd.target, "https://example.com/");
        fwd.done();
        t.join().unwrap();
        assert!(wait_for_ack(&client));

        // A window that never takes the URL sends no answer.
        let (tx, rx) = std::sync::mpsc::channel();
        let (mut client, server) = UnixStream::pair().unwrap();
        let t = std::thread::spawn(move || super::serve_one(server, &tx));
        writeln!(client, "ixo://__focus__").unwrap();
        let _ignored = rx.recv().unwrap();
        t.join().unwrap();
        drop(_ignored);
        let mut buf = Vec::new();
        use std::io::Read;
        client.read_to_end(&mut buf).unwrap();
        assert!(buf.is_empty());
    }
}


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

const MAX_IPC_LINE_BYTES: u64 = 4096;
const IPC_READ_TIMEOUT: Duration = Duration::from_secs(2);
const ACCEPTED_SCHEMES: [&str; 5] = ["http://", "https://", "file://", "ixo://", "view-source:"];
pub const FOCUS_WINDOW_SIGNAL: &str = "ixo://__focus__";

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

/// Attempt to forward a URL to an already-running Ixo instance.
/// Returns `true` if another instance received the URL (caller should exit).
#[cfg(unix)]
pub fn try_forward_url_to_running_instance(url: &str) -> bool {
    use std::os::unix::net::UnixStream;
    let sock_path = crate::storage::data_dir().join("ipc.sock");
    if let Ok(mut stream) = UnixStream::connect(&sock_path) {
        let _ = writeln!(stream, "{}", url);
        let _ = stream.flush();
        return true;
    }
    false
}

#[cfg(windows)]
pub fn try_forward_url_to_running_instance(url: &str) -> bool {
    use std::net::TcpStream;
    let port_path = crate::storage::data_dir().join("ipc.port");
    let Ok(port_str) = std::fs::read_to_string(&port_path) else {
        return false;
    };
    let Ok(port) = port_str.trim().parse::<u16>() else {
        return false;
    };
    if let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) {
        let _ = writeln!(stream, "{}", url);
        let _ = stream.flush();
        return true;
    }
    false
}

/// Attempt to wake and focus an already-running Ixo instance when launched with no URL.
pub fn try_focus_running_instance() -> bool {
    try_forward_url_to_running_instance(FOCUS_WINDOW_SIGNAL)
}

/// Start the cross-platform single-instance IPC listener on a background thread.
#[cfg(unix)]
pub fn start_ipc_server() -> mpsc::Receiver<String> {
    use std::os::unix::net::UnixListener;
    let (tx, rx) = mpsc::channel();
    let sock_path = crate::storage::data_dir().join("ipc.sock");
    let _ = std::fs::remove_file(&sock_path);
    if let Ok(listener) = UnixListener::bind(&sock_path) {
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(IPC_READ_TIMEOUT));
                if let Some(target) = read_forwarded_target(stream) {
                    let _ = tx.send(target);
                }
            }
        });
    }
    rx
}

#[cfg(windows)]
pub fn start_ipc_server() -> mpsc::Receiver<String> {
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
                if let Some(target) = read_forwarded_target(stream) {
                    let _ = tx.send(target);
                }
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
}

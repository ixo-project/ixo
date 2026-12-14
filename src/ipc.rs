use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc;

/// Attempt to forward a URL to an already-running Shoclaw instance.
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
                let reader = BufReader::new(stream);
                for line in reader.lines().flatten() {
                    let trimmed = line.trim().to_string();
                    if !trimmed.is_empty() {
                        let _ = tx.send(trimmed);
                    }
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
                let reader = BufReader::new(stream);
                for line in reader.lines().flatten() {
                    let trimmed = line.trim().to_string();
                    if !trimmed.is_empty() {
                        let _ = tx.send(trimmed);
                    }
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

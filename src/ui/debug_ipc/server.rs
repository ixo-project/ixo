use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use super::{parse_command, DebugReply, DebugRequest};

const MAX_DEBUG_LINE_BYTES: u64 = 64 * 1024;
const DEBUG_READ_TIMEOUT: Duration = Duration::from_secs(2);
const DEBUG_REPLY_TIMEOUT: Duration = Duration::from_secs(10);

pub fn socket_path() -> PathBuf {
    crate::storage::data_dir().join("debug.sock")
}

fn write_reply<W: Write>(writer: &mut W, reply: &DebugReply) {
    if let Ok(json) = serde_json::to_string(reply) {
        let _ = writer.write_all(json.as_bytes());
        let _ = writer.write_all(b"\n");
        let _ = writer.flush();
    }
}

fn serve_connection<S: Read + Write>(mut stream: S, tx: &mpsc::Sender<DebugRequest>) {
    let mut line = String::new();
    let read_res = BufReader::new((&mut stream).take(MAX_DEBUG_LINE_BYTES)).read_line(&mut line);
    if let Err(e) = read_res {
        write_reply(&mut stream, &DebugReply::err(format!("read error: {e}")));
        return;
    }

    let command = match parse_command(&line) {
        Ok(cmd) => cmd,
        Err(err) => {
            write_reply(&mut stream, &DebugReply::err(err));
            return;
        }
    };

    let (reply_tx, reply_rx) = mpsc::channel();
    if tx.send(DebugRequest { command, reply_tx }).is_err() {
        write_reply(
            &mut stream,
            &DebugReply::err("debug IPC receiver closed"),
        );
        return;
    }

    crate::engine::wake_ui_event_loop();

    let reply = match reply_rx.recv_timeout(DEBUG_REPLY_TIMEOUT) {
        Ok(reply) => reply,
        Err(mpsc::RecvTimeoutError::Timeout) => {
            DebugReply::err("timed out waiting for UI thread response")
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            DebugReply::err("UI thread dropped request before replying")
        }
    };
    write_reply(&mut stream, &reply);
}

#[cfg(unix)]
fn bind_unix_socket(path: &Path) -> std::io::Result<std::os::unix::net::UnixListener> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;

    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

#[cfg(unix)]
pub fn start_server() -> Option<mpsc::Receiver<DebugRequest>> {
    let path = socket_path();
    let listener = match bind_unix_socket(&path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[debug_ipc] failed to bind {}: {e}", path.display());
            return None;
        }
    };

    let (tx, rx) = mpsc::channel();
    let spawn_res = std::thread::Builder::new()
        .name("ixo-debug-ipc".to_string())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(DEBUG_READ_TIMEOUT));
                let _ = stream.set_write_timeout(Some(DEBUG_READ_TIMEOUT));
                serve_connection(stream, &tx);
            }
        });

    if let Err(e) = spawn_res {
        eprintln!("[debug_ipc] failed to spawn listener thread: {e}");
        let _ = std::fs::remove_file(&path);
        return None;
    }

    eprintln!("[debug_ipc] listening on {}", path.display());
    Some(rx)
}

#[cfg(not(unix))]
pub fn start_server() -> Option<mpsc::Receiver<DebugRequest>> {
    eprintln!("[debug_ipc] Unix debug socket is only supported on Unix platforms");
    None
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixStream;

    #[test]
    fn binds_socket_with_owner_only_0600_permissions() {
        let dir = std::env::temp_dir().join(format!(
            "ixo-debug-ipc-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let sock = dir.join("debug.sock");

        let listener = bind_unix_socket(&sock).expect("bind unix socket");
        let mode = std::fs::metadata(&sock).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "debug.sock must be owner-only (0600)");

        let (tx, rx) = mpsc::channel();
        let handle = std::thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                serve_connection(stream, &tx);
            }
        });

        let mut client = UnixStream::connect(&sock).expect("connect to debug socket");
        writeln!(client, r#"{{"cmd":"bad_unknown_cmd"}}"#).unwrap();
        client.flush().unwrap();

        let mut resp = String::new();
        BufReader::new(client).read_line(&mut resp).unwrap();
        let parsed: DebugReply = serde_json::from_str(&resp).expect("valid JSON error reply");
        assert!(!parsed.ok);
        assert!(parsed.error.is_some());
        assert!(rx.try_recv().is_err(), "invalid command must not reach UI thread");

        let _ = handle.join();
        let _ = std::fs::remove_file(&sock);
        let _ = std::fs::remove_dir(&dir);
    }
}

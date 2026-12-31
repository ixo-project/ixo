//! Private Chrome DevTools Protocol transport.
//!
//! Chromium normally exposes DevTools on a TCP port (`--remote-debugging-port`). Any program on
//! the machine, including other user accounts, can connect to that port and fully control the
//! browser (read cookies, run script in any tab). Ixo needs CDP internally (task manager, memory
//! reclaim, JS heap sampling, the built-in DevTools panel), so instead of a port it uses
//! `--remote-debugging-pipe`: two anonymous pipes that only this process holds.
//!
//! * POSIX: Chromium reads commands from fd 3 and writes replies to fd 4.
//! * Windows: the pipe handles are passed with `--remote-debugging-io-pipes=<read>,<write>`.
//!
//! Messages are JSON objects separated by a NUL byte. Sessions use flat mode
//! (`Target.attachToTarget { flatten: true }`), so page commands carry a `sessionId`.
//!
//! The built-in DevTools frontend still needs a WebSocket. [`devtools_frontend_url`] starts a
//! small loopback bridge that only accepts connections whose path carries a random 128-bit
//! token, and forwards one attached session per connection.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;

use serde_json::{json, Value};

/// Largest single message accepted from Chromium or the DevTools frontend (DOM snapshots and
/// heap chunks can be large, but anything beyond this is treated as a broken stream).
const MAX_MESSAGE_BYTES: usize = 256 << 20;
const PIPE_BUF_BASE_CAP: usize = 64 * 1024;
const PIPE_BUF_SHRINK_THRESHOLD: usize = 256 * 1024;

struct Pipe {
    writer: Mutex<File>,
    pending: Mutex<HashMap<u64, mpsc::Sender<Value>>>,
    sessions: Mutex<HashMap<String, mpsc::Sender<Value>>>,
    attaching_targets: Mutex<HashMap<String, usize>>,
    next_id: AtomicU64,
}

static PIPE: OnceLock<Pipe> = OnceLock::new();
static BROWSER_EVENT_TX: OnceLock<Mutex<Option<mpsc::Sender<Value>>>> = OnceLock::new();
static PREPARED: Mutex<Option<(File, File, Option<String>)>> = Mutex::new(None);
/// `--remote-debugging-io-pipes` value (Windows). Kept apart from PREPARED because the pipe ends
/// are taken by [`start`] before CEF builds its command line.
static IO_PIPES_SWITCH: Mutex<Option<String>> = Mutex::new(None);
static RESERVED: AtomicBool = AtomicBool::new(false);
static ALIVE: AtomicBool = AtomicBool::new(false);

/// Whether the private pipe transport should be used. `IXO_CDP_PORT=1` restores the legacy
/// loopback TCP port for people who attach external debugging tools on purpose.
pub fn wanted() -> bool {
    std::env::var_os("IXO_CDP_PORT").is_none()
}

/// True once the pipe was created and handed to Chromium.
pub fn is_active() -> bool {
    PIPE.get().is_some()
}

/// True while the reader thread still receives data (Chromium has not closed its end).
pub fn is_alive() -> bool {
    ALIVE.load(Ordering::Relaxed)
}

fn is_cef_subprocess() -> bool {
    std::env::args().any(|a| a.starts_with("--type="))
}

/// Creates the pipe pair. Must run in the browser process before CEF initializes and, on POSIX,
/// before anything else opens file descriptors 3 and 4. Returns false when the pipe could not
/// be created (the caller then falls back to the TCP port).
pub fn reserve() -> bool {
    if !wanted() || is_cef_subprocess() {
        return false;
    }
    match create_os_pipes() {
        Ok((our_reader, our_writer, switch_value)) => {
            if let Ok(mut sw) = IO_PIPES_SWITCH.lock() {
                *sw = switch_value.clone();
            }
            if let Ok(mut slot) = PREPARED.lock() {
                *slot = Some((our_reader, our_writer, switch_value));
                RESERVED.store(true, Ordering::Relaxed);
                return true;
            }
            false
        }
        Err(e) => {
            eprintln!("[CDP] Private DevTools pipe unavailable ({e}); using loopback port");
            false
        }
    }
}

/// Value for `--remote-debugging-io-pipes` (Windows only), if the pipe was reserved.
pub fn io_pipes_switch() -> Option<String> {
    IO_PIPES_SWITCH.lock().ok().and_then(|g| g.clone())
}

/// True when [`reserve`] succeeded and CEF should be started with `--remote-debugging-pipe`.
pub fn is_reserved() -> bool {
    RESERVED.load(Ordering::Relaxed)
}

/// If Chromium refused to start with the private pipe, start Ixo again with the loopback port
/// (`IXO_CDP_PORT=1`) so a platform quirk can never keep the browser from opening. Returns the
/// child's exit code, or `None` when no retry applies.
pub fn relaunch_with_port_after_failure() -> Option<i32> {
    if !is_reserved() || !wanted() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    eprintln!("[CDP] Chromium did not start with the private DevTools pipe; retrying with the loopback port");
    let status = std::process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .env("IXO_CDP_PORT", "1")
        .status()
        .ok()?;
    Some(status.code().unwrap_or(1))
}

/// Registers a sink for browser-level CDP events and unmatched flat session events
/// (used by the Service Worker notification interceptor).
pub fn set_browser_event_sink(tx: mpsc::Sender<Value>) {
    if let Ok(mut slot) = BROWSER_EVENT_TX.get_or_init(|| Mutex::new(None)).lock() {
        *slot = Some(tx);
    }
}

/// Clears the browser-level CDP event sink (e.g. on shutdown).
pub fn clear_browser_event_sink() {
    if let Some(slot) = BROWSER_EVENT_TX.get() {
        if let Ok(mut guard) = slot.lock() {
            *guard = None;
        }
    }
}

/// Sends a CDP command over the private pipe without waiting for a response.
/// Replies are ignored cleanly by [`dispatch`] because the command ID is not registered
/// in `pending`.
pub fn send_no_wait(method: &str, params: Value, session: Option<&str>) -> io::Result<()> {
    let pipe = PIPE
        .get()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "CDP pipe not active"))?;
    if !is_alive() {
        return Err(io::Error::new(io::ErrorKind::BrokenPipe, "CDP pipe closed"));
    }
    let id = next_id(pipe);
    let mut msg = json!({ "id": id, "method": method, "params": params });
    if let Some(s) = session {
        msg["sessionId"] = Value::String(s.to_string());
    }
    write_message(pipe, &msg)
}

/// Starts the reader thread. Call right after the pipe switches were handed to Chromium.
pub fn start() {
    let Some((reader, writer, _)) = PREPARED.lock().ok().and_then(|mut g| g.take()) else {
        return;
    };
    let pipe = Pipe {
        writer: Mutex::new(writer),
        pending: Mutex::new(HashMap::new()),
        sessions: Mutex::new(HashMap::new()),
        attaching_targets: Mutex::new(HashMap::new()),
        next_id: AtomicU64::new(1),
    };
    if PIPE.set(pipe).is_err() {
        return;
    }
    ALIVE.store(true, Ordering::Relaxed);
    let _ = std::thread::Builder::new()
        .name("ixo-cdp-pipe".to_string())
        .spawn(move || reader_loop(reader));
}

/// Parses NUL-delimited JSON messages directly from `buf` without cloning each message into
/// a second `Vec<u8>`, then shrinks oversized capacity once drained so heavy DevTools
/// payloads (DOM/heap/network dumps) never stay pinned in RAM for the rest of the session.
fn drain_nul_messages(buf: &mut Vec<u8>, mut on_msg: impl FnMut(Value)) {
    let mut start = 0;
    while let Some(rel) = buf[start..].iter().position(|&b| b == 0) {
        let end = start + rel;
        if let Ok(value) = serde_json::from_slice::<Value>(&buf[start..end]) {
            on_msg(value);
        }
        start = end + 1;
    }
    if start > 0 {
        buf.drain(..start);
    }
    if buf.len() > MAX_MESSAGE_BYTES {
        buf.clear();
    }
    if buf.is_empty() && buf.capacity() > PIPE_BUF_SHRINK_THRESHOLD {
        buf.shrink_to(PIPE_BUF_BASE_CAP);
    }
}

fn reader_loop(mut reader: File) {
    let mut buf: Vec<u8> = Vec::with_capacity(PIPE_BUF_BASE_CAP);
    let mut chunk = vec![0u8; PIPE_BUF_BASE_CAP];
    loop {
        let n = match reader.read(&mut chunk) {
            Ok(0) => {
                eprintln!("[CDP] DevTools pipe closed by Chromium");
                break;
            }
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => {
                eprintln!("[CDP] DevTools pipe read failed: {e}");
                break;
            }
        };
        buf.extend_from_slice(&chunk[..n]);
        drain_nul_messages(&mut buf, dispatch);
    }
    ALIVE.store(false, Ordering::Relaxed);
    if let Some(pipe) = PIPE.get() {
        if let Ok(mut p) = pipe.pending.lock() {
            p.clear();
        }
        if let Ok(mut s) = pipe.sessions.lock() {
            s.clear();
        }
    }
    clear_browser_event_sink();
}

/// Returns true when a browser-level `Target.attachedToTarget` event corresponds to an
/// in-flight `Target.attachToTarget` initiated by `cdp_pipe` (DevTools, `with_session`, etc.),
/// so it must not be forwarded to the Service Worker interceptor's browser event sink.
fn should_suppress_browser_attach(
    value: &Value,
    attaching: &HashMap<String, usize>,
) -> bool {
    if value.get("method").and_then(|v| v.as_str()) != Some("Target.attachedToTarget") {
        return false;
    }
    let Some(params) = value.get("params") else {
        return false;
    };
    if params
        .get("waitingForDebugger")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return false;
    }
    params
        .get("targetInfo")
        .and_then(|t| t.get("targetId"))
        .and_then(|v| v.as_str())
        .is_some_and(|tid| attaching.get(tid).copied().unwrap_or(0) > 0)
}

/// Synchronously registers any child flat-mode session announced by `Target.attachedToTarget`
/// into `sessions` before `reader_loop` advances to the next message, preventing early events
/// on the child session (e.g. DevTools Network/Runtime events after reload) from being dropped.
fn register_child_session_if_attached(
    value: &Value,
    parent_session: &str,
    tx: &mpsc::Sender<Value>,
    sessions: &mut HashMap<String, mpsc::Sender<Value>>,
) {
    if value.get("method").and_then(|v| v.as_str()) != Some("Target.attachedToTarget") {
        return;
    }
    if let Some(child_sid) = value
        .get("params")
        .and_then(|p| p.get("sessionId"))
        .and_then(|v| v.as_str())
    {
        if !child_sid.is_empty() && child_sid != parent_session {
            sessions.insert(child_sid.to_string(), tx.clone());
        }
    }
}

fn dispatch(value: Value) {
    let Some(pipe) = PIPE.get() else {
        return;
    };
    if let Some(id) = value.get("id").and_then(|v| v.as_u64()) {
        let tx = pipe.pending.lock().ok().and_then(|mut p| p.remove(&id));
        if let Some(tx) = tx {
            let _ = tx.send(value);
        }
        return;
    }
    if let Some(session) = value.get("sessionId").and_then(|v| v.as_str()) {
        let tx = if let Ok(mut s) = pipe.sessions.lock() {
            if let Some(tx) = s.get(session).cloned() {
                register_child_session_if_attached(&value, session, &tx, &mut s);
                Some(tx)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(tx) = tx {
            let _ = tx.send(value);
            return;
        }
    }
    if let Ok(attaching) = pipe.attaching_targets.lock() {
        if should_suppress_browser_attach(&value, &attaching) {
            return;
        }
    }
    if let Some(slot) = BROWSER_EVENT_TX.get() {
        let tx = slot.lock().ok().and_then(|g| g.clone());
        if let Some(tx) = tx {
            let _ = tx.send(value);
        }
    }
}

fn write_message(pipe: &Pipe, msg: &Value) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(msg)?;
    bytes.push(0);
    let mut w = pipe
        .writer
        .lock()
        .map_err(|_| io::Error::other("CDP pipe writer poisoned"))?;
    w.write_all(&bytes)?;
    w.flush()
}

fn next_id(pipe: &Pipe) -> u64 {
    pipe.next_id.fetch_add(1, Ordering::Relaxed)
}

/// Sends one command and waits for its reply. Returns the `result` object, or an error when
/// Chromium answered with an `error`, the pipe is closed, or no reply came in time.
pub fn call(
    method: &str,
    params: Value,
    session: Option<&str>,
    timeout: Duration,
) -> io::Result<Value> {
    let pipe = PIPE
        .get()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "CDP pipe not active"))?;
    if !is_alive() {
        return Err(io::Error::new(io::ErrorKind::BrokenPipe, "CDP pipe closed"));
    }
    let id = next_id(pipe);
    let (tx, rx) = mpsc::channel();
    if let Ok(mut p) = pipe.pending.lock() {
        p.insert(id, tx);
    }
    let mut msg = json!({ "id": id, "method": method, "params": params });
    if let Some(s) = session {
        msg["sessionId"] = Value::String(s.to_string());
    }
    if let Err(e) = write_message(pipe, &msg) {
        if let Ok(mut p) = pipe.pending.lock() {
            p.remove(&id);
        }
        return Err(e);
    }
    match rx.recv_timeout(timeout) {
        Ok(reply) => {
            if let Some(err) = reply.get("error") {
                return Err(io::Error::other(err.to_string()));
            }
            Ok(reply.get("result").cloned().unwrap_or(Value::Null))
        }
        Err(_) => {
            if let Ok(mut p) = pipe.pending.lock() {
                p.remove(&id);
            }
            Err(io::ErrorKind::TimedOut.into())
        }
    }
}

/// Explicit match-all `TargetFilter` for `Target.getTargets` so Chromium does NOT reuse an
/// active `Target.setDiscoverTargets` filter (such as the Service Worker notification
/// interceptor's `service_worker`-only filter) on the shared browser CDP pipe.
fn list_targets_params() -> Value {
    json!({ "filter": [{}] })
}

/// Lists targets in the same shape as the legacy `/json` endpoint (`id`, `type`, `title`,
/// `url`, `parentId`) so callers can share one code path.
pub fn list_targets(timeout: Duration) -> io::Result<Vec<Value>> {
    let result = match call("Target.getTargets", list_targets_params(), None, timeout) {
        Ok(v) => v,
        Err(_) => call("Target.getTargets", json!({}), None, timeout)?,
    };
    let infos = result
        .get("targetInfos")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(infos
        .into_iter()
        .map(|t| {
            let mut out = json!({
                "id": t.get("targetId").cloned().unwrap_or(Value::Null),
                "type": t.get("type").cloned().unwrap_or(Value::Null),
                "title": t.get("title").cloned().unwrap_or(Value::Null),
                "url": t.get("url").cloned().unwrap_or(Value::Null),
            });
            if let Some(p) = t.get("parentFrameId").or_else(|| t.get("openerId")) {
                out["parentId"] = p.clone();
            }
            out
        })
        .collect())
}

struct AttachGuard<'a> {
    pipe: &'a Pipe,
    target_id: String,
}

impl<'a> AttachGuard<'a> {
    fn new(pipe: &'a Pipe, target_id: &str) -> Self {
        if let Ok(mut m) = pipe.attaching_targets.lock() {
            *m.entry(target_id.to_string()).or_insert(0) += 1;
        }
        Self {
            pipe,
            target_id: target_id.to_string(),
        }
    }
}

impl Drop for AttachGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut m) = self.pipe.attaching_targets.lock() {
            if let Some(cnt) = m.get_mut(&self.target_id) {
                if *cnt <= 1 {
                    m.remove(&self.target_id);
                } else {
                    *cnt -= 1;
                }
            }
        }
    }
}

fn attach_target_session(target_id: &str, timeout: Duration) -> io::Result<String> {
    let pipe = PIPE
        .get()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "CDP pipe not active"))?;
    let _guard = AttachGuard::new(pipe, target_id);
    let attached = call(
        "Target.attachToTarget",
        json!({ "targetId": target_id, "flatten": true }),
        None,
        timeout,
    )?;
    attached
        .get("sessionId")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))
}

/// Attaches a flat session to a target, runs `f`, then detaches.
pub fn with_session<T>(
    target_id: &str,
    timeout: Duration,
    f: impl FnOnce(&str) -> io::Result<T>,
) -> io::Result<T> {
    let session = attach_target_session(target_id, timeout)?;
    let out = f(&session);
    let _ = call(
        "Target.detachFromTarget",
        json!({ "sessionId": session }),
        None,
        timeout,
    );
    out
}

/// Attaches a flat session to a target while routing asynchronous CDP events for that
/// session to `rx`, runs `f`, then unconditionally unregisters the event sink and detaches.
pub fn with_session_events<T>(
    target_id: &str,
    timeout: Duration,
    f: impl FnOnce(&str, &mpsc::Receiver<Value>) -> io::Result<T>,
) -> io::Result<T> {
    let pipe = PIPE
        .get()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "CDP pipe not active"))?;
    let session = attach_target_session(target_id, timeout)?;
    let (tx, rx) = mpsc::channel::<Value>();
    if let Ok(mut s) = pipe.sessions.lock() {
        s.insert(session.clone(), tx);
    }
    let out = f(&session, &rx);
    if let Ok(mut s) = pipe.sessions.lock() {
        s.remove(&session);
    }
    let _ = call(
        "Target.detachFromTarget",
        json!({ "sessionId": session }),
        None,
        timeout,
    );
    out
}

// ---------------------------------------------------------------------------------------------
// OS pipe creation
// ---------------------------------------------------------------------------------------------

#[cfg(unix)]
fn create_os_pipes() -> io::Result<(File, File, Option<String>)> {
    use std::os::fd::FromRawFd;

    unsafe fn cvt(r: libc::c_int) -> io::Result<libc::c_int> {
        if r < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(r)
        }
    }
    unsafe fn move_high(fd: libc::c_int) -> io::Result<libc::c_int> {
        let high = cvt(libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 10))?;
        libc::close(fd);
        Ok(high)
    }

    unsafe {
        // Never take over a descriptor something else already holds (macOS frameworks may
        // open low descriptors before main). Fall back to the port in that case.
        for fd in [3, 4] {
            if libc::fcntl(fd, libc::F_GETFD) != -1 {
                return Err(io::Error::other(format!("file descriptor {fd} is already in use")));
            }
        }
        let mut to_chrome = [0 as libc::c_int; 2];
        let mut from_chrome = [0 as libc::c_int; 2];
        cvt(libc::pipe(to_chrome.as_mut_ptr()))?;
        if let Err(e) = cvt(libc::pipe(from_chrome.as_mut_ptr())) {
            libc::close(to_chrome[0]);
            libc::close(to_chrome[1]);
            return Err(e);
        }
        // Move every end above fd 10 first, so that pipe() handing out 3 or 4 cannot collide
        // with the fixed numbers Chromium expects.
        let chrome_read = move_high(to_chrome[0])?;
        let our_write = move_high(to_chrome[1])?;
        let our_read = move_high(from_chrome[0])?;
        let chrome_write = move_high(from_chrome[1])?;

        // fd 3 = what Chromium reads, fd 4 = what Chromium writes. Anything already sitting on
        // 3 or 4 this early is a descriptor leaked by the launching program.
        cvt(libc::dup2(chrome_read, 3))?;
        cvt(libc::dup2(chrome_write, 4))?;
        libc::close(chrome_read);
        libc::close(chrome_write);
        // Keep them out of every child we spawn (curl, xdg-open, installers).
        libc::fcntl(3, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(4, libc::F_SETFD, libc::FD_CLOEXEC);

        Ok((
            File::from_raw_fd(our_read),
            File::from_raw_fd(our_write),
            None,
        ))
    }
}

#[cfg(windows)]
fn create_os_pipes() -> io::Result<(File, File, Option<String>)> {
    use std::os::windows::io::FromRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Pipes::CreatePipe;

    const PIPE_BUFFER: u32 = 1 << 20;
    unsafe {
        let mut chrome_read = HANDLE::default();
        let mut our_write = HANDLE::default();
        CreatePipe(&mut chrome_read, &mut our_write, None, PIPE_BUFFER)
            .map_err(|e| io::Error::other(e.to_string()))?;
        let mut our_read = HANDLE::default();
        let mut chrome_write = HANDLE::default();
        CreatePipe(&mut our_read, &mut chrome_write, None, PIPE_BUFFER)
            .map_err(|e| io::Error::other(e.to_string()))?;
        let switch = format!("{},{}", chrome_read.0 as usize, chrome_write.0 as usize);
        Ok((
            File::from_raw_handle(our_read.0 as _),
            File::from_raw_handle(our_write.0 as _),
            Some(switch),
        ))
    }
}

#[cfg(not(any(unix, windows)))]
fn create_os_pipes() -> io::Result<(File, File, Option<String>)> {
    Err(io::ErrorKind::Unsupported.into())
}

// ---------------------------------------------------------------------------------------------
// Token-gated WebSocket bridge for the built-in DevTools frontend
// ---------------------------------------------------------------------------------------------

static BRIDGE_PORT: AtomicU16 = AtomicU16::new(0);
static BRIDGE_TOKEN: OnceLock<String> = OnceLock::new();
static BRIDGE_LOCK: Mutex<()> = Mutex::new(());

/// `host:port` of the DevTools bridge once it runs (used to hide DevTools URLs from history).
pub fn bridge_host() -> Option<String> {
    match BRIDGE_PORT.load(Ordering::Relaxed) {
        0 => None,
        p => Some(format!("127.0.0.1:{p}")),
    }
}

fn random_token() -> String {
    let mut bytes = [0u8; 16];
    fill_random(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn fill_random(out: &mut [u8]) {
    #[cfg(unix)]
    {
        if let Ok(mut f) = File::open("/dev/urandom") {
            if f.read_exact(out).is_ok() {
                return;
            }
        }
    }
    // Fallback (and Windows): mix the std hasher's per-process random keys with time and
    // addresses. RandomState is seeded from the OS RNG.
    use std::hash::{BuildHasher, Hasher};
    for (i, chunk) in out.chunks_mut(8).enumerate() {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_usize(i);
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        let v = h.finish().to_le_bytes();
        chunk.copy_from_slice(&v[..chunk.len()]);
    }
}

fn is_valid_target_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Returns a `devtools://` URL that opens the bundled DevTools frontend for `target_id`
/// through the private bridge.
pub fn devtools_frontend_url(target_id: &str) -> Option<String> {
    if !is_active() || !is_valid_target_id(target_id) {
        return None;
    }
    let port = ensure_bridge()?;
    let token = BRIDGE_TOKEN.get()?;
    let url = format!(
        "devtools://devtools/bundled/inspector.html?ws=127.0.0.1:{port}/{token}/{target_id}"
    );
    if std::env::var_os("IXO_CDP_DEBUG").is_some() {
        eprintln!("[CDP debug] frontend: {url}");
    }
    Some(url)
}

fn ensure_bridge() -> Option<u16> {
    let _guard = BRIDGE_LOCK.lock().ok()?;
    let existing = BRIDGE_PORT.load(Ordering::Relaxed);
    if existing != 0 {
        return Some(existing);
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
    let port = listener.local_addr().ok()?.port();
    let token = BRIDGE_TOKEN.get_or_init(random_token).clone();
    BRIDGE_PORT.store(port, Ordering::Relaxed);
    let _ = std::thread::Builder::new()
        .name("ixo-devtools-bridge".to_string())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let token = token.clone();
                let _ = std::thread::Builder::new()
                    .name("ixo-devtools-conn".to_string())
                    .spawn(move || {
                        let _ = serve_connection(stream, &token);
                    });
            }
        });
    Some(port)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn read_http_head(stream: &mut std::net::TcpStream) -> io::Result<String> {
    let mut head = Vec::with_capacity(1024);
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 16 * 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        stream.read_exact(&mut byte)?;
        head.push(byte[0]);
    }
    String::from_utf8(head).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().skip(1).find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
    })
}

/// Pure helper for the path check, kept separate so it can be unit tested.
fn parse_bridge_path<'a>(path: &'a str, token: &str) -> Option<&'a str> {
    let rest = path.strip_prefix('/')?;
    let (given, target) = rest.split_once('/')?;
    if !constant_time_eq(given.as_bytes(), token.as_bytes()) || !is_valid_target_id(target) {
        return None;
    }
    Some(target)
}

fn websocket_accept_key(key: &str) -> String {
    use base64::Engine as _;
    let mut sha = sha1_smol::Sha1::new();
    sha.update(key.as_bytes());
    sha.update(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    base64::engine::general_purpose::STANDARD.encode(sha.digest().bytes())
}

fn serve_connection(mut stream: std::net::TcpStream, token: &str) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let head = read_http_head(&mut stream)?;
    let path = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap_or("");
    let origin_ok = match header(&head, "Origin") {
        None => true,
        Some(o) => o == "devtools://devtools",
    };
    let debug = std::env::var_os("IXO_CDP_DEBUG").is_some();
    let target = match (
        parse_bridge_path(path, token),
        header(&head, "Sec-WebSocket-Key"),
    ) {
        (Some(t), Some(_)) if origin_ok => t.to_string(),
        _ => {
            if debug {
                eprintln!(
                    "[CDP debug] bridge 403 path={path:?} origin={:?}",
                    header(&head, "Origin")
                );
            }
            let _ = stream.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n");
            return Ok(());
        }
    };
    let key = header(&head, "Sec-WebSocket-Key")
        .unwrap_or_default()
        .to_string();

    let session = match attach_target_session(&target, Duration::from_secs(3)) {
        Ok(sid) => sid,
        Err(e) => {
            if debug {
                eprintln!("[CDP debug] bridge 404 target={target} attach_err={e}");
            }
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            return Ok(());
        }
    };
    if debug {
        eprintln!("[CDP debug] bridge 101 target={target} session={session}");
    }

    write!(
        stream,
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        websocket_accept_key(&key)
    )?;
    stream.set_read_timeout(None)?;

    let pipe = PIPE.get().ok_or(io::ErrorKind::NotConnected)?;
    let (tx, rx) = mpsc::channel::<Value>();
    if let Ok(mut s) = pipe.sessions.lock() {
        s.insert(session.clone(), tx.clone());
    }
    // Maps pipe-level ids back to the ids the frontend used.
    let id_map: std::sync::Arc<Mutex<HashMap<u64, Value>>> = Default::default();
    let child_sessions: std::sync::Arc<Mutex<std::collections::HashSet<String>>> =
        Default::default();

    // Frontend -> Chromium.
    let mut ws_reader = stream.try_clone()?;
    let reader_session = session.clone();
    let reader_map = id_map.clone();
    let reader_tx = tx.clone();
    let reader = std::thread::Builder::new()
        .name("ixo-devtools-in".to_string())
        .spawn(move || {
            while let Ok(Some(text)) = ws_read_message(&mut ws_reader) {
                let Ok(mut msg) = serde_json::from_str::<Value>(&text) else {
                    continue;
                };
                let Some(pipe) = PIPE.get() else { break };
                let pipe_id = next_id(pipe);
                if let Some(orig) = msg.get("id").cloned() {
                    if let Ok(mut m) = reader_map.lock() {
                        m.insert(pipe_id, orig);
                    }
                    if let Ok(mut p) = pipe.pending.lock() {
                        p.insert(pipe_id, reader_tx.clone());
                    }
                }
                msg["id"] = json!(pipe_id);
                // Preserve child sessionIds (subframes/workers attached via Target.setAutoAttach)
                // so DevTools Network/Sources/Runtime.runIfWaitingForDebugger commands reach
                // child targets instead of being hijacked onto the root page session.
                let has_child_sid = msg
                    .get("sessionId")
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| !s.is_empty());
                if !has_child_sid {
                    msg["sessionId"] = Value::String(reader_session.clone());
                }
                if write_message(pipe, &msg).is_err() {
                    break;
                }
            }
            // Wake the writer so the connection is torn down.
            let _ = reader_tx.send(json!({ "__ixo_close": true }));
        })?;
    let child_tx = tx.clone();
    drop(tx);

    // Chromium -> frontend.
    while let Ok(mut msg) = rx.recv() {
        if msg.get("__ixo_close").is_some() {
            break;
        }
        if let Some(pipe_id) = msg.get("id").and_then(|v| v.as_u64()) {
            let orig = id_map.lock().ok().and_then(|mut m| m.remove(&pipe_id));
            match orig {
                Some(o) => msg["id"] = o,
                None => continue,
            }
        }
        // Track child sessions created by DevTools's Target.setAutoAttach so events for
        // subframes and workers are routed back to this DevTools WebSocket instead of dropped.
        match msg.get("method").and_then(|v| v.as_str()) {
            Some("Target.attachedToTarget") => {
                if let Some(child_sid) = msg
                    .get("params")
                    .and_then(|p| p.get("sessionId"))
                    .and_then(|v| v.as_str())
                {
                    if !child_sid.is_empty() && child_sid != session {
                        if let Ok(mut s) = pipe.sessions.lock() {
                            s.insert(child_sid.to_string(), child_tx.clone());
                        }
                        if let Ok(mut cs) = child_sessions.lock() {
                            cs.insert(child_sid.to_string());
                        }
                    }
                }
            }
            Some("Target.detachedFromTarget") => {
                if let Some(child_sid) = msg
                    .get("params")
                    .and_then(|p| p.get("sessionId"))
                    .and_then(|v| v.as_str())
                {
                    if child_sid != session {
                        if let Ok(mut s) = pipe.sessions.lock() {
                            s.remove(child_sid);
                        }
                        if let Ok(mut cs) = child_sessions.lock() {
                            cs.remove(child_sid);
                        }
                    }
                }
            }
            _ => {}
        }
        // Strip only the root page sessionId (the frontend expects root messages without
        // sessionId), while keeping child sessionIds intact for flat-mode sub-targets.
        let is_root_session = msg
            .get("sessionId")
            .and_then(|v| v.as_str())
            .is_some_and(|sid| sid == session);
        if is_root_session {
            if let Some(obj) = msg.as_object_mut() {
                obj.remove("sessionId");
            }
        }
        if debug {
            if let Some(err) = msg.get("error") {
                eprintln!("[CDP debug] bridge err id={:?} err={err}", msg.get("id"));
            }
        }
        if ws_write_text(&mut stream, &msg.to_string()).is_err() {
            break;
        }
    }

    if let Ok(mut s) = pipe.sessions.lock() {
        s.remove(&session);
        if let Ok(mut cs) = child_sessions.lock() {
            for child_sid in cs.drain() {
                s.remove(&child_sid);
            }
        }
    }
    let _ = call(
        "Target.detachFromTarget",
        json!({ "sessionId": session }),
        None,
        Duration::from_secs(2),
    );
    let _ = stream.shutdown(std::net::Shutdown::Both);
    let _ = reader.join();
    // Evict any in-flight command IDs that never received a reply before DevTools closed.
    if let (Ok(mut ids), Ok(mut pending)) = (id_map.lock(), pipe.pending.lock()) {
        for pipe_id in ids.drain().map(|(k, _)| k) {
            pending.remove(&pipe_id);
        }
    }
    Ok(())
}

/// Reads one complete (possibly fragmented) WebSocket message. Returns `Ok(None)` on close.
fn ws_read_message(stream: &mut impl Read) -> io::Result<Option<String>> {
    let mut message: Vec<u8> = Vec::new();
    loop {
        let mut h = [0u8; 2];
        stream.read_exact(&mut h)?;
        let fin = h[0] & 0x80 != 0;
        let opcode = h[0] & 0x0f;
        let masked = h[1] & 0x80 != 0;
        let mut len = u64::from(h[1] & 0x7f);
        if len == 126 {
            let mut b = [0u8; 2];
            stream.read_exact(&mut b)?;
            len = u64::from(u16::from_be_bytes(b));
        } else if len == 127 {
            let mut b = [0u8; 8];
            stream.read_exact(&mut b)?;
            len = u64::from_be_bytes(b);
        }
        if len as usize > MAX_MESSAGE_BYTES || message.len() + len as usize > MAX_MESSAGE_BYTES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut mask = [0u8; 4];
        if masked {
            stream.read_exact(&mut mask)?;
        }
        let mut payload = vec![0u8; len as usize];
        stream.read_exact(&mut payload)?;
        if masked {
            for (i, b) in payload.iter_mut().enumerate() {
                *b ^= mask[i % 4];
            }
        }
        match opcode {
            0x8 => return Ok(None),
            0x9 | 0xA => continue, // ping / pong: the frontend never relies on our pong
            0x0..=0x2 => {
                message.extend_from_slice(&payload);
                if fin {
                    return String::from_utf8(message)
                        .map(Some)
                        .map_err(|_| io::ErrorKind::InvalidData.into());
                }
            }
            _ => return Err(io::ErrorKind::InvalidData.into()),
        }
    }
}

fn ws_write_text(stream: &mut impl Write, text: &str) -> io::Result<()> {
    let payload = text.as_bytes();
    let mut frame = Vec::with_capacity(payload.len() + 10);
    frame.push(0x81);
    let len = payload.len();
    if len < 126 {
        frame.push(len as u8);
    } else if len <= u16::MAX as usize {
        frame.push(126);
        frame.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        frame.push(127);
        frame.extend_from_slice(&(len as u64).to_be_bytes());
    }
    frame.extend_from_slice(payload);
    stream.write_all(&frame)?;
    stream.flush()
}

/// `ixo --cdp-self-test`: starts CEF with the private pipe, asks Chromium for its version and
/// exits. Used by CI on every OS to prove the pipe works before a release ships.
pub fn run_self_test() -> i32 {
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    if !is_active() {
        println!("[CDP self-test] private pipe not in use; checking the loopback port instead");
    }
    loop {
        #[cfg(target_os = "macos")]
        {
            cef::do_message_loop_work();
        }
        let reply = if is_active() {
            call(
                "Browser.getVersion",
                json!({}),
                None,
                Duration::from_millis(500),
            )
        } else {
            super::cdp_mem::list_targets(super::cdp_port(), Duration::from_millis(500))
                .map(|_| json!({ "product": "loopback port" }))
        };
        match reply {
            Ok(v) => {
                println!(
                    "[CDP self-test] OK over {}: {}",
                    if is_active() { "private pipe" } else { "loopback port" },
                    v.get("product").and_then(|p| p.as_str()).unwrap_or("?")
                );
                return 0;
            }
            Err(e) if std::time::Instant::now() > deadline => {
                eprintln!("[CDP self-test] FAILED: {e}");
                print_chromium_log_tail();
                return 1;
            }
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// Prints the end of Chromium's own log, so CI failures show why CEF did not start.
pub fn print_chromium_log_tail() {
    let log = crate::storage::data_dir()
        .join("cef_profile")
        .join("chrome_debug.log");
    match std::fs::read_to_string(&log) {
        Ok(text) => {
            let lines: Vec<&str> = text.lines().collect();
            let start = lines.len().saturating_sub(40);
            eprintln!("[CDP self-test] last lines of {}:", log.display());
            for line in &lines[start..] {
                eprintln!("  {line}");
            }
        }
        Err(e) => eprintln!("[CDP self-test] no Chromium log at {}: {e}", log.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_path_requires_exact_token_and_clean_target() {
        let token = "0123456789abcdef0123456789abcdef";
        assert_eq!(
            parse_bridge_path(&format!("/{token}/ABCDEF123"), token),
            Some("ABCDEF123")
        );
        assert_eq!(parse_bridge_path("/devtools/page/ABCDEF123", token), None);
        assert_eq!(parse_bridge_path(&format!("/{token}x/ABC"), token), None);
        assert_eq!(parse_bridge_path(&format!("/{token}/../etc"), token), None);
        assert_eq!(parse_bridge_path(&format!("/{token}/"), token), None);
    }

    #[test]
    fn websocket_accept_matches_rfc6455_example() {
        assert_eq!(
            websocket_accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn websocket_frames_round_trip_with_masking_and_fragments() {
        let mut out = Vec::new();
        ws_write_text(&mut out, "hello").unwrap();
        assert_eq!(out, b"\x81\x05hello");

        // Masked frame split in two fragments, as a browser would send it.
        let mask = [1u8, 2, 3, 4];
        let mut frames = Vec::new();
        for (i, part) in ["{\"id\":", "1}"].iter().enumerate() {
            let fin_op = if i == 0 { 0x01 } else { 0x80 };
            frames.push(fin_op);
            frames.push(0x80 | part.len() as u8);
            frames.extend_from_slice(&mask);
            frames.extend(part.bytes().enumerate().map(|(j, b)| b ^ mask[j % 4]));
        }
        let mut cursor = std::io::Cursor::new(frames);
        assert_eq!(
            ws_read_message(&mut cursor).unwrap().as_deref(),
            Some("{\"id\":1}")
        );
    }

    #[test]
    fn list_targets_uses_explicit_match_all_filter() {
        let params = list_targets_params();
        let filter = params
            .get("filter")
            .and_then(|v| v.as_array())
            .expect("Target.getTargets must pass an explicit filter array");
        assert_eq!(filter.len(), 1);
        assert!(
            filter[0].as_object().is_some_and(|o| o.is_empty()),
            "match-all filter entry must be an empty object {{}} so page targets are never hidden by setDiscoverTargets"
        );
    }

    #[test]
    fn random_tokens_differ() {
        let a = random_token();
        let b = random_token();
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
    }

    #[test]
    fn drain_nul_messages_parses_in_place_preserves_tail_and_shrinks_large_buffers() {
        let mut buf = Vec::with_capacity(PIPE_BUF_BASE_CAP);
        buf.extend_from_slice(br#"{"id":1}"#);
        buf.push(0);
        buf.extend_from_slice(b"not-json");
        buf.push(0);
        buf.extend_from_slice(br#"{"id":2}"#);
        buf.push(0);
        buf.extend_from_slice(br#"{"id":3"#);

        let mut received = Vec::new();
        drain_nul_messages(&mut buf, |v| received.push(v));
        assert_eq!(received, vec![json!({ "id": 1 }), json!({ "id": 2 })]);
        assert_eq!(buf, br#"{"id":3"#);

        buf.extend_from_slice(b"}\0");
        drain_nul_messages(&mut buf, |v| received.push(v));
        assert_eq!(received.len(), 3);
        assert_eq!(received[2], json!({ "id": 3 }));
        assert!(buf.is_empty());

        // Large DevTools payload (>256 KiB) must parse zero-copy and shrink buffer capacity back.
        let big_str = "x".repeat(400 * 1024);
        let big_payload = format!("{{\"id\":99,\"blob\":\"{big_str}\"}}\0");
        buf.extend_from_slice(big_payload.as_bytes());
        assert!(buf.capacity() > PIPE_BUF_SHRINK_THRESHOLD);

        let mut big_seen = 0u64;
        drain_nul_messages(&mut buf, |v| {
            big_seen = v.get("id").and_then(|id| id.as_u64()).unwrap_or(0);
        });
        assert_eq!(big_seen, 99);
        assert!(buf.is_empty());
        assert!(
            buf.capacity() <= PIPE_BUF_SHRINK_THRESHOLD,
            "expected capacity to shrink back toward 64 KiB, got {}",
            buf.capacity()
        );
    }

    #[test]
    fn browser_attach_suppression_only_filters_in_flight_non_waiting_attaches() {
        let mut attaching = HashMap::new();
        attaching.insert("TARGET_A".to_string(), 1);

        let own_attach = json!({
            "method": "Target.attachedToTarget",
            "params": {
                "sessionId": "S_OWN",
                "waitingForDebugger": false,
                "targetInfo": { "targetId": "TARGET_A", "type": "service_worker" }
            }
        });
        assert!(should_suppress_browser_attach(&own_attach, &attaching));

        // Auto-attached paused service worker must NEVER be suppressed even if targetId matches.
        let waiting_sw = json!({
            "method": "Target.attachedToTarget",
            "params": {
                "sessionId": "S_WAIT",
                "waitingForDebugger": true,
                "targetInfo": { "targetId": "TARGET_A", "type": "service_worker" }
            }
        });
        assert!(!should_suppress_browser_attach(&waiting_sw, &attaching));

        let other_target = json!({
            "method": "Target.attachedToTarget",
            "params": {
                "sessionId": "S_OTHER",
                "waitingForDebugger": false,
                "targetInfo": { "targetId": "TARGET_B", "type": "service_worker" }
            }
        });
        assert!(!should_suppress_browser_attach(&other_target, &attaching));
    }

    #[test]
    fn register_child_session_synchronously_routes_subframe_events() {
        let (tx, _rx) = mpsc::channel();
        let mut sessions = HashMap::new();
        sessions.insert("S_ROOT".to_string(), tx.clone());

        let attached = json!({
            "sessionId": "S_ROOT",
            "method": "Target.attachedToTarget",
            "params": {
                "sessionId": "S_CHILD",
                "targetInfo": { "targetId": "SUBFRAME_1", "type": "iframe" }
            }
        });
        register_child_session_if_attached(&attached, "S_ROOT", &tx, &mut sessions);
        assert!(sessions.contains_key("S_CHILD"));
    }
}

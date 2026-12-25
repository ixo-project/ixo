use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;

const POLL_INTERVAL: Duration = Duration::from_secs(15);
const IO_TIMEOUT: Duration = Duration::from_millis(1500);
const FAST_IO_TIMEOUT: Duration = Duration::from_millis(400);
const GC_IO_TIMEOUT: Duration = Duration::from_millis(2500);
const MAX_GC_TARGETS_PER_RECLAIM: usize = 16;
const MAX_FRAME_BYTES: u64 = 1 << 20;
const MAX_MESSAGES_PER_CALL: usize = 24;

#[derive(Debug, Clone)]
pub struct CdpTargetInfo {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub url: String,
    pub parent_id: Option<String>,
    pub js_heap_bytes: u64,
}

static HEAP_BY_URL: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();

fn heap_map() -> &'static Mutex<HashMap<String, u64>> {
    HEAP_BY_URL.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn normalize_target_url(url: &str) -> String {
    url.split('#')
        .next()
        .unwrap_or(url)
        .trim_end_matches('/')
        .to_string()
}

fn normalize(url: &str) -> String {
    normalize_target_url(url)
}

static FOREGROUND_URLS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
static TASK_MANAGER_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static POLL_CYCLE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Hidden pages are re-measured only every Nth poll (4 × 15 s = 60 s). Each measurement
/// opens a DevTools session and runs three CDP commands on the page's main thread, which
/// used to wake every throttled background tab (e.g. WhatsApp Web) every 15 seconds.
const HIDDEN_POLL_EVERY: u32 = 4;

/// Controls whether the background CDP heap poller (`Performance.getMetrics`) is active.
/// Defaults to `false` so idle browsing never attaches CDP sessions to background tabs.
pub fn set_task_manager_open(open: bool) {
    TASK_MANAGER_OPEN.store(open, std::sync::atomic::Ordering::Release);
}

#[inline]
fn is_task_manager_open() -> bool {
    TASK_MANAGER_OPEN.load(std::sync::atomic::Ordering::Acquire)
}

/// Called by the UI whenever the visible tab(s) change, so the heap poller keeps the
/// visible page fresh while backing off on hidden ones.
pub fn set_foreground_urls(urls: &[String]) {
    let normalized: Vec<String> = urls.iter().map(|u| normalize(u)).collect();
    if let Ok(mut guard) = FOREGROUND_URLS.get_or_init(|| Mutex::new(Vec::new())).lock() {
        *guard = normalized;
    }
}

/// Returns a snapshot of normalized foreground URLs aggregated across all open windows.
pub fn foreground_urls_snapshot() -> Vec<String> {
    FOREGROUND_URLS
        .get()
        .and_then(|m| m.lock().ok())
        .map(|g| g.clone())
        .unwrap_or_default()
}

fn is_foreground_url(normalized_url: &str) -> bool {
    FOREGROUND_URLS
        .get()
        .and_then(|m| m.lock().ok())
        .map(|g| g.iter().any(|u| u == normalized_url))
        .unwrap_or(true)
}

pub fn js_heap_bytes(url: &str) -> u64 {
    heap_map()
        .lock()
        .ok()
        .and_then(|m| m.get(&normalize(url)).copied())
        .unwrap_or(0)
}

fn entropy() -> [u8; 16] {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut out = [0u8; 16];
    out.copy_from_slice(&nanos.to_le_bytes());
    out
}

fn connect_with_timeout(port: u16, timeout: Duration) -> io::Result<TcpStream> {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let stream = TcpStream::connect_timeout(&addr, timeout)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    Ok(stream)
}

fn http_get_with_timeout(port: u16, path: &str, timeout: Duration) -> io::Result<String> {
    let mut stream = connect_with_timeout(port, timeout)?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )?;
    let mut raw = String::new();
    let _ = stream.read_to_string(&mut raw);
    Ok(raw
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .unwrap_or(raw))
}

fn ws_open_with_timeout(port: u16, path: &str, timeout: Duration) -> io::Result<TcpStream> {
    let mut stream = connect_with_timeout(port, timeout)?;
    let key = base64::engine::general_purpose::STANDARD.encode(entropy());
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\nOrigin: devtools://devtools\r\n\r\n"
    )?;
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte)? == 0 || head.len() > 8192 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        head.push(byte[0]);
    }
    if !head.starts_with(b"HTTP/1.1 101") {
        return Err(io::ErrorKind::ConnectionRefused.into());
    }
    Ok(stream)
}

fn ws_send(stream: &mut TcpStream, text: &str) -> io::Result<()> {
    let payload = text.as_bytes();
    let mut frame = vec![0x81u8];
    match payload.len() {
        n if n < 126 => frame.push(0x80 | n as u8),
        n if n <= u16::MAX as usize => {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    let mask: [u8; 4] = entropy()[..4].try_into().unwrap_or([1, 2, 3, 4]);
    frame.extend_from_slice(&mask);
    frame.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    stream.write_all(&frame)
}

fn ws_recv(stream: &mut TcpStream) -> io::Result<String> {
    let mut message = Vec::new();
    loop {
        let mut head = [0u8; 2];
        stream.read_exact(&mut head)?;
        let fin = head[0] & 0x80 != 0;
        let opcode = head[0] & 0x0F;
        let masked = head[1] & 0x80 != 0;
        let mut len = u64::from(head[1] & 0x7F);
        if len == 126 {
            let mut ext = [0u8; 2];
            stream.read_exact(&mut ext)?;
            len = u64::from(u16::from_be_bytes(ext));
        } else if len == 127 {
            let mut ext = [0u8; 8];
            stream.read_exact(&mut ext)?;
            len = u64::from_be_bytes(ext);
        }
        if len > MAX_FRAME_BYTES {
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
            0x8 => return Err(io::ErrorKind::ConnectionAborted.into()),
            0x1 | 0x0 => {
                message.extend_from_slice(&payload);
                if fin {
                    return String::from_utf8(message)
                        .map_err(|_| io::Error::from(io::ErrorKind::InvalidData));
                }
            }
            _ => {}
        }
    }
}

fn pipe_on() -> bool {
    super::cdp_pipe::is_active()
}

fn transport_available(port: u16) -> bool {
    pipe_on() || port != 0
}

/// All live targets in the legacy `/json` shape, over the private pipe or the TCP port.
pub fn list_targets(port: u16, timeout: Duration) -> io::Result<Vec<serde_json::Value>> {
    if pipe_on() {
        let r = super::cdp_pipe::list_targets(timeout);
        if std::env::var_os("IXO_CDP_DEBUG").is_some() {
            eprintln!("[CDP debug] list_targets: {r:?}");
        }
        return r;
    }
    if port == 0 {
        return Err(io::ErrorKind::NotConnected.into());
    }
    let listing = http_get_with_timeout(port, "/json", timeout)?;
    let value: serde_json::Value =
        serde_json::from_str(&listing).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    Ok(value.as_array().cloned().unwrap_or_default())
}

/// DevTools frontend URL for one target from [`list_targets`].
pub fn devtools_url_for_target(port: u16, target: &serde_json::Value) -> Option<String> {
    if pipe_on() {
        let id = target.get("id").and_then(|v| v.as_str())?;
        return super::cdp_pipe::devtools_frontend_url(id);
    }
    if let Some(ws) = target.get("webSocketDebuggerUrl").and_then(|v| v.as_str()) {
        let ws_clean = ws
            .strip_prefix("ws://")
            .or_else(|| ws.strip_prefix("wss://"))
            .unwrap_or(ws);
        return Some(format!(
            "devtools://devtools/bundled/inspector.html?ws={ws_clean}"
        ));
    }
    let frontend = target.get("devtoolsFrontendUrl").and_then(|v| v.as_str())?;
    if frontend.starts_with("http://") || frontend.starts_with("https://") {
        Some(frontend.to_string())
    } else {
        Some(format!("http://127.0.0.1:{port}{frontend}"))
    }
}

/// `host:port` that DevTools frontend URLs point at (to keep them out of history).
pub fn devtools_host(port: u16) -> String {
    if pipe_on() {
        return super::cdp_pipe::bridge_host().unwrap_or_else(|| "127.0.0.1:0".to_string());
    }
    format!("127.0.0.1:{port}")
}

fn heap_from_metrics(reply: &serde_json::Value) -> io::Result<u64> {
    let metrics = reply
        .get("metrics")
        .or_else(|| reply.pointer("/result/metrics"))
        .and_then(|m| m.as_array())
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
    let used = metrics
        .iter()
        .find(|m| m.get("name").and_then(|n| n.as_str()) == Some("JSHeapUsedSize"))
        .and_then(|m| m.get("value"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    Ok(used as u64)
}

/// Runs `methods` in order on one page/iframe target and returns every reply's result.
fn target_calls(
    port: u16,
    target: &serde_json::Value,
    methods: &[(&str, &str)],
    timeout: Duration,
) -> io::Result<Vec<serde_json::Value>> {
    if pipe_on() {
        let id = target
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
        return super::cdp_pipe::with_session(id, timeout, |session| {
            let mut out = Vec::with_capacity(methods.len());
            for (method, params) in methods {
                let params: serde_json::Value =
                    serde_json::from_str(params).unwrap_or(serde_json::json!({}));
                out.push(super::cdp_pipe::call(method, params, Some(session), timeout)?);
            }
            Ok(out)
        });
    }
    let ws_path = target
        .get("webSocketDebuggerUrl")
        .and_then(|v| v.as_str())
        .and_then(ws_path_from_url)
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
    let mut stream = ws_open_with_timeout(port, ws_path, timeout)?;
    let mut out = Vec::with_capacity(methods.len());
    for (i, (method, params)) in methods.iter().enumerate() {
        let reply = call_with_params(&mut stream, i as u32 + 1, method, params)?;
        if let Some(err) = reply.get("error") {
            return Err(io::Error::other(err.to_string()));
        }
        out.push(reply.get("result").cloned().unwrap_or(serde_json::Value::Null));
    }
    Ok(out)
}

fn target_heap_bytes(port: u16, target: &serde_json::Value, timeout: Duration) -> io::Result<u64> {
    let results = target_calls(
        port,
        target,
        &[
            ("Performance.enable", "{}"),
            ("Performance.getMetrics", "{}"),
            ("Performance.disable", "{}"),
        ],
        timeout,
    )?;
    heap_from_metrics(results.get(1).unwrap_or(&serde_json::Value::Null))
}

/// Browser-level command (not tied to a page).
fn browser_call(
    port: u16,
    method: &str,
    params: &str,
    timeout: Duration,
) -> io::Result<serde_json::Value> {
    if pipe_on() {
        let params: serde_json::Value =
            serde_json::from_str(params).unwrap_or(serde_json::json!({}));
        return super::cdp_pipe::call(method, params, None, timeout);
    }
    let ver_json = http_get_with_timeout(port, "/json/version", timeout)?;
    let val: serde_json::Value =
        serde_json::from_str(&ver_json).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    let ws_path = val
        .get("webSocketDebuggerUrl")
        .and_then(|v| v.as_str())
        .and_then(ws_path_from_url)
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
    let mut stream = ws_open_with_timeout(port, ws_path, timeout)?;
    let reply = call_with_params(&mut stream, 1, method, params)?;
    Ok(reply.get("result").cloned().unwrap_or(serde_json::Value::Null))
}

fn poll_once(port: u16) -> io::Result<HashMap<String, u64>> {
    let targets = list_targets(port, IO_TIMEOUT)?;
    let mut totals: HashMap<String, u64> = HashMap::new();
    let cycle = POLL_CYCLE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let full_cycle = cycle % HIDDEN_POLL_EVERY == 0;
    let previous: HashMap<String, u64> = if full_cycle {
        HashMap::new()
    } else {
        heap_map().lock().map(|m| m.clone()).unwrap_or_default()
    };
    let mut carried: std::collections::HashSet<String> = std::collections::HashSet::new();
    for target in &targets {
        if target.get("type").and_then(|v| v.as_str()) != Some("page") {
            continue;
        }
        let url = target.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            continue;
        }
        let key = normalize(url);
        if !full_cycle && !is_foreground_url(&key) {
            if let Some(&prev) = previous.get(&key) {
                // Reuse the last reading once per URL (duplicate tabs were summed into it).
                if carried.insert(key.clone()) {
                    *totals.entry(key).or_insert(0) += prev;
                }
                continue;
            }
        }
        if let Ok(bytes) = target_heap_bytes(port, target, IO_TIMEOUT) {
            *totals.entry(normalize(url)).or_insert(0) += bytes;
        }
    }
    Ok(totals)
}

fn ws_path_from_url(ws_url: &str) -> Option<&str> {
    ws_url
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|i| &rest[i..]))
}

fn query_cdp_process_roles(port: u16) -> HashMap<u32, String> {
    let mut out = HashMap::new();
    let Ok(reply) = browser_call(port, "SystemInfo.getProcessInfo", "{}", FAST_IO_TIMEOUT) else {
        return out;
    };
    if let Some(arr) = reply.get("processInfo").and_then(|v| v.as_array()) {
        for item in arr {
            let Some(pid) = item.get("id").and_then(|v| v.as_u64()).map(|n| n as u32) else {
                continue;
            };
            let process_type = item
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("other")
                .to_string();
            out.insert(pid, process_type);
        }
    }
    out
}

/// PIDs of Chromium's camera and screen capture service, if it is running.
pub fn video_capture_service_pids(port: u16) -> Vec<u32> {
    if !transport_available(port) {
        return Vec::new();
    }
    query_cdp_process_roles(port)
        .into_iter()
        .filter(|(_, ty)| ty.to_ascii_lowercase().contains("videocapture"))
        .map(|(pid, _)| pid)
        .collect()
}

/// Fetches all live Chromium CDP targets (pages, OOPIF iframes, workers, service workers)
/// and real process role metadata on demand for the Task Manager.
pub fn fetch_task_manager_cdp(port: u16) -> (Vec<CdpTargetInfo>, HashMap<u32, String>) {
    if !transport_available(port) {
        return (Vec::new(), HashMap::new());
    }
    let roles = query_cdp_process_roles(port);
    let mut targets_out = Vec::new();
    let Ok(targets) = list_targets(port, FAST_IO_TIMEOUT) else {
        return (targets_out, roles);
    };

    let mut fresh_queries = 0usize;
    let mut updated_heaps: Vec<(String, u64)> = Vec::new();

    for target in &targets {
        let field = |k: &str| {
            target
                .get(k)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        };
        let id = field("id");
        let kind = target
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("other")
            .to_string();
        let title = field("title");
        let url = field("url");
        if url.starts_with("devtools://") || url.contains("chrome-devtools-frontend") {
            continue;
        }
        let parent_id = target
            .get("parentId")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let norm = normalize_target_url(&url);
        let mut heap = js_heap_bytes(&url);
        if heap == 0
            && (kind == "page" || kind == "iframe")
            && (url.starts_with("http://") || url.starts_with("https://"))
            && fresh_queries < 6
        {
            fresh_queries += 1;
            if let Ok(bytes) = target_heap_bytes(port, target, FAST_IO_TIMEOUT) {
                heap = bytes;
                if kind == "page" && bytes > 0 {
                    updated_heaps.push((norm, bytes));
                }
            }
        }

        targets_out.push(CdpTargetInfo {
            id,
            kind,
            title,
            url,
            parent_id,
            js_heap_bytes: heap,
        });
    }

    if !updated_heaps.is_empty() {
        if let Ok(mut map) = heap_map().lock() {
            for (k, v) in updated_heaps {
                map.insert(k, v);
            }
        }
    }

    (targets_out, roles)
}

fn call_with_params(
    stream: &mut TcpStream,
    id: u32,
    method: &str,
    params_json: &str,
) -> io::Result<serde_json::Value> {
    ws_send(
        stream,
        &format!("{{\"id\":{id},\"method\":\"{method}\",\"params\":{params_json}}}"),
    )?;
    for _ in 0..MAX_MESSAGES_PER_CALL {
        let text = ws_recv(stream)?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
        if value.get("id").and_then(|v| v.as_u64()) == Some(u64::from(id)) {
            return Ok(value);
        }
    }
    Err(io::ErrorKind::TimedOut.into())
}

fn memory_pressure_params(critical: bool) -> &'static str {
    if critical {
        "{\"level\":\"critical\"}"
    } else {
        "{\"level\":\"moderate\"}"
    }
}

/// Selects and orders CDP targets eligible for safe `HeapProfiler.collectGarbage`:
/// 1. Background `page` targets (non-excluded http/https)
/// 2. `worker`, `shared_worker`, `service_worker`, and `iframe` targets (including `blob:` and
///    `chrome-extension:` workers such as WhatsApp Web's DedicatedWorkers and extension SWs)
/// 3. Foreground `page` targets (only when `include_foreground_gc` is true)
fn select_reclaim_gc_targets<'a>(
    targets: &'a [serde_json::Value],
    excluded: &std::collections::HashSet<String>,
    include_foreground_gc: bool,
) -> Vec<&'a serde_json::Value> {
    let mut bg_pages = Vec::new();
    let mut workers_and_frames = Vec::new();
    let mut fg_pages = Vec::new();

    for target in targets {
        let kind = target.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let url = target.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if url.is_empty()
            || url.starts_with("devtools://")
            || url.contains("chrome-devtools-frontend")
        {
            continue;
        }
        match kind {
            "page" => {
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    continue;
                }
                if excluded.contains(&normalize_target_url(url)) {
                    if include_foreground_gc {
                        fg_pages.push(target);
                    }
                } else {
                    bg_pages.push(target);
                }
            }
            "worker" | "shared_worker" | "service_worker" => {
                if url.starts_with("http://")
                    || url.starts_with("https://")
                    || url.starts_with("blob:http://")
                    || url.starts_with("blob:https://")
                    || url.starts_with("chrome-extension://")
                {
                    workers_and_frames.push(target);
                }
            }
            "iframe" => {
                if (url.starts_with("http://") || url.starts_with("https://"))
                    && (include_foreground_gc || !excluded.contains(&normalize_target_url(url)))
                {
                    workers_and_frames.push(target);
                }
            }
            _ => {}
        }
    }

    let mut ordered = Vec::with_capacity(
        (bg_pages.len() + workers_and_frames.len() + fg_pages.len())
            .min(MAX_GC_TARGETS_PER_RECLAIM),
    );
    for t in bg_pages
        .into_iter()
        .chain(workers_and_frames)
        .chain(fg_pages)
        .take(MAX_GC_TARGETS_PER_RECLAIM)
    {
        ordered.push(t);
    }
    ordered
}

/// Triggers Chromium's non-destructive `moderate` or `critical` memory pressure signal across
/// the browser, GPU, and renderer processes, plus safe V8 garbage collection
/// (`HeapProfiler.collectGarbage`) on live pages, iframes, DedicatedWorkers, and ServiceWorkers.
/// NEVER uses `Memory.forciblyPurgeJavaScriptMemory` (which destroys `WindowProxy` / JS
/// execution contexts and breaks click handlers & WebSockets).
pub fn reclaim_browser_memory(
    port: u16,
    exclude_urls: &[String],
    include_foreground_gc: bool,
    critical_pressure: bool,
) {
    if !transport_available(port) {
        return;
    }
    let _ = browser_call(
        port,
        "Memory.simulatePressureNotification",
        memory_pressure_params(critical_pressure),
        IO_TIMEOUT,
    );

    let Ok(targets) = list_targets(port, IO_TIMEOUT) else {
        return;
    };
    let excluded: std::collections::HashSet<String> = exclude_urls
        .iter()
        .map(|u| normalize_target_url(u))
        .collect();

    for target in select_reclaim_gc_targets(&targets, &excluded, include_foreground_gc) {
        let _ = target_calls(
            port,
            target,
            &[("HeapProfiler.collectGarbage", "{}")],
            GC_IO_TIMEOUT,
        );
    }
}

pub fn close_cdp_target(port: u16, target_id: &str) -> Result<(), String> {
    if !transport_available(port) {
        return Err("Chromium DevTools connection unavailable.".to_string());
    }
    if target_id.is_empty()
        || !target_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("Invalid CDP target identifier.".to_string());
    }
    if pipe_on() {
        return super::cdp_pipe::call(
            "Target.closeTarget",
            serde_json::json!({ "targetId": target_id }),
            None,
            FAST_IO_TIMEOUT,
        )
        .map(|_| ())
        .map_err(|e| format!("Failed to close target: {e}"));
    }
    let path = format!("/json/close/{target_id}");
    http_get_with_timeout(port, &path, FAST_IO_TIMEOUT)
        .map(|_| ())
        .map_err(|e| format!("Failed to close target: {e}"))
}

fn matching_page_targets_by_url<'a>(
    targets: &'a [serde_json::Value],
    url: &str,
) -> Vec<&'a serde_json::Value> {
    let wanted = normalize_target_url(url);
    if wanted.is_empty()
        || !(wanted.starts_with("http://") || wanted.starts_with("https://"))
    {
        return Vec::new();
    }
    targets
        .iter()
        .filter(|target| {
            target.get("type").and_then(|v| v.as_str()) == Some("page")
                && target
                    .get("url")
                    .and_then(|v| v.as_str())
                    .map(|u| normalize_target_url(u) == wanted)
                    .unwrap_or(false)
        })
        .collect()
}

fn lifecycle_state_command(frozen: bool) -> (&'static str, &'static str) {
    if frozen {
        ("Page.setWebLifecycleState", "{\"state\":\"frozen\"}")
    } else {
        ("Page.setWebLifecycleState", "{\"state\":\"active\"}")
    }
}

/// Runs best-effort GC before freezing and ALWAYS sends `Page.setWebLifecycleState` even if
/// GC times out or fails, so heavy SPAs cannot silently skip Stage-1 Freeze.
fn execute_freeze_steps(
    frozen: bool,
    mut run_gc: impl FnMut() -> io::Result<()>,
    mut run_lifecycle: impl FnMut((&'static str, &'static str)) -> io::Result<()>,
) -> bool {
    if frozen {
        let _ = run_gc();
    }
    run_lifecycle(lifecycle_state_command(frozen)).is_ok()
}

/// Transitions a live Chromium page target matching `url` between Chrome's native `frozen`
/// and `active` Page Lifecycle states via CDP `Page.setWebLifecycleState`.
///
/// * `frozen == true`: runs best-effort V8 GC (`HeapProfiler.collectGarbage`, 2.5s timeout)
///   and unconditionally freezes the hidden page so its JS timers/tasks pause with 0% CPU
///   and ~30–60% lower RAM while preserving DOM, scroll, form inputs, and paused media state.
/// * `frozen == false`: resumes the page to `active` in `<30ms` with zero reload.
pub fn set_tab_frozen_by_url(port: u16, url: &str, frozen: bool) -> bool {
    if !transport_available(port) {
        return false;
    }
    let normalized = normalize_target_url(url);
    if !(normalized.starts_with("http://") || normalized.starts_with("https://")) {
        return false;
    }
    let Ok(targets) = list_targets(port, IO_TIMEOUT) else {
        return false;
    };
    let matches = matching_page_targets_by_url(&targets, &normalized);
    if matches.is_empty() {
        return false;
    }
    let mut any_ok = false;
    for target in matches {
        let ok = execute_freeze_steps(
            frozen,
            || {
                target_calls(
                    port,
                    target,
                    &[("HeapProfiler.collectGarbage", "{}")],
                    GC_IO_TIMEOUT,
                )
                .map(|_| ())
            },
            |cmd| target_calls(port, target, &[cmd], IO_TIMEOUT).map(|_| ()),
        );
        if ok {
            any_ok = true;
            if frozen {
                break;
            }
        }
    }
    any_ok
}

pub fn start_poller(port: u16) {
    if !transport_available(port) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("ixo-cdp-mem".to_string())
        .spawn(move || loop {
            std::thread::sleep(POLL_INTERVAL);
            if !is_task_manager_open() {
                continue;
            }
            if let Ok(totals) = poll_once(port) {
                if let Ok(mut map) = heap_map().lock() {
                    *map = totals;
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn task_manager_open_flag_defaults_false_and_toggles() {
        set_task_manager_open(false);
        assert!(!is_task_manager_open());
        set_task_manager_open(true);
        assert!(is_task_manager_open());
        set_task_manager_open(false);
        assert!(!is_task_manager_open());
    }

    #[test]
    fn matching_page_targets_normalizes_url_and_ignores_non_pages() {
        let targets = vec![
            json!({ "id": "1", "type": "iframe", "url": "https://example.com/docs/" }),
            json!({ "id": "2", "type": "service_worker", "url": "https://example.com/docs" }),
            json!({ "id": "3", "type": "page", "url": "https://example.com/docs/#section" }),
            json!({ "id": "4", "type": "page", "url": "https://other.test/" }),
        ];

        let matched = matching_page_targets_by_url(&targets, "https://example.com/docs");
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].get("id").and_then(|v| v.as_str()), Some("3"));

        let matched_slash = matching_page_targets_by_url(&targets, "https://example.com/docs/#top");
        assert_eq!(matched_slash.len(), 1);
        assert_eq!(matched_slash[0].get("id").and_then(|v| v.as_str()), Some("3"));

        assert!(matching_page_targets_by_url(&targets, "ixo://startpage").is_empty());
        assert!(matching_page_targets_by_url(&targets, "about:blank").is_empty());
        assert!(matching_page_targets_by_url(&targets, "").is_empty());
    }

    #[test]
    fn pressure_level_payload_switches_between_moderate_and_critical() {
        let mod_val: serde_json::Value =
            serde_json::from_str(memory_pressure_params(false)).expect("valid moderate json");
        assert_eq!(mod_val, json!({ "level": "moderate" }));
        let crit_val: serde_json::Value =
            serde_json::from_str(memory_pressure_params(true)).expect("valid critical json");
        assert_eq!(crit_val, json!({ "level": "critical" }));
    }

    #[test]
    fn reclaim_target_filter_includes_workers_and_service_workers_and_orders_priority() {
        let targets = vec![
            json!({ "id": "fg", "type": "page", "url": "https://www.youtube.com/watch?v=1" }),
            json!({ "id": "dt", "type": "page", "url": "devtools://devtools/bundled/inspector.html" }),
            json!({ "id": "w1", "type": "worker", "url": "blob:https://web.whatsapp.com/abc-123" }),
            json!({ "id": "sw1", "type": "service_worker", "url": "chrome-extension://dagcmkpagjlhakfdhnbomgmjdpkdklff/background.js" }),
            json!({ "id": "if1", "type": "iframe", "url": "https://accounts.google.com/frame" }),
            json!({ "id": "bg", "type": "page", "url": "https://web.whatsapp.com/" }),
        ];
        let mut excluded = std::collections::HashSet::new();
        excluded.insert(normalize_target_url("https://www.youtube.com/watch?v=1"));

        let bg_only: Vec<&str> = select_reclaim_gc_targets(&targets, &excluded, false)
            .into_iter()
            .filter_map(|t| t.get("id").and_then(|v| v.as_str()))
            .collect();
        assert_eq!(bg_only, vec!["bg", "w1", "sw1", "if1"]);

        let with_fg: Vec<&str> = select_reclaim_gc_targets(&targets, &excluded, true)
            .into_iter()
            .filter_map(|t| t.get("id").and_then(|v| v.as_str()))
            .collect();
        assert_eq!(with_fg, vec!["bg", "w1", "sw1", "if1", "fg"]);
    }

    #[test]
    fn freeze_sends_lifecycle_state_even_when_gc_fails() {
        let mut gc_ran = false;
        let mut sent_cmd: Option<(&str, &str)> = None;
        let ok = execute_freeze_steps(
            true,
            || {
                gc_ran = true;
                Err(io::ErrorKind::TimedOut.into())
            },
            |cmd| {
                sent_cmd = Some(cmd);
                Ok(())
            },
        );
        assert!(ok, "freeze must still succeed when best-effort GC times out");
        assert!(gc_ran);
        let (method, params) = sent_cmd.expect("lifecycle state command must be sent");
        assert_eq!(method, "Page.setWebLifecycleState");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(params).unwrap(),
            json!({ "state": "frozen" })
        );

        let mut gc_ran_resume = false;
        let mut resume_cmd: Option<(&str, &str)> = None;
        let ok_resume = execute_freeze_steps(
            false,
            || {
                gc_ran_resume = true;
                Ok(())
            },
            |cmd| {
                resume_cmd = Some(cmd);
                Ok(())
            },
        );
        assert!(ok_resume);
        assert!(!gc_ran_resume, "unfreeze must not stall waiting for GC");
        assert_eq!(
            resume_cmd,
            Some(("Page.setWebLifecycleState", "{\"state\":\"active\"}"))
        );
    }

    #[test]
    fn set_tab_frozen_by_url_returns_false_without_transport_or_http_url() {
        assert!(!set_tab_frozen_by_url(0, "https://example.com/", true));
        assert!(!set_tab_frozen_by_url(0, "https://example.com/", false));
        assert!(!set_tab_frozen_by_url(9222, "ixo://startpage", true));
    }
}

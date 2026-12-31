use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine as _;

const POLL_INTERVAL: Duration = Duration::from_secs(15);
const IO_TIMEOUT: Duration = Duration::from_millis(1500);
const FAST_IO_TIMEOUT: Duration = Duration::from_millis(400);
const GC_IO_TIMEOUT: Duration = Duration::from_millis(2500);
const MAX_GC_TARGETS_PER_RECLAIM: usize = 24;
const MAX_AUTO_ATTACH_WORKERS_PER_PAGE: usize = 12;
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
    if !open {
        if let Some(map) = HEAP_BY_URL.get() {
            if let Ok(mut guard) = map.lock() {
                guard.clear();
                guard.shrink_to_fit();
            }
        }
    }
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

/// Extracts a scheme+host(+port) origin string (e.g. `https://www.youtube.com`) from a URL.
pub(crate) fn origin_from_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        ("https", r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        ("http", r)
    } else {
        return None;
    };
    let authority = rest.split(['/', '?', '#']).next()?.trim();
    if authority.is_empty() {
        return None;
    }
    Some(format!("{scheme}://{authority}"))
}

pub(crate) fn pick_page_target_for_origin<'a>(
    targets: &'a [serde_json::Value],
    origin: &str,
) -> Option<&'a serde_json::Value> {
    targets
        .iter()
        .find(|t| {
            t.get("type").and_then(|v| v.as_str()) == Some("page")
                && t.get("url")
                    .and_then(|v| v.as_str())
                    .and_then(origin_from_url)
                    .as_deref()
                    == Some(origin)
        })
        .or_else(|| {
            targets
                .iter()
                .find(|t| t.get("type").and_then(|v| v.as_str()) == Some("page"))
        })
}

pub(crate) fn registrable_domain(host: &str) -> String {
    let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if h.is_empty() || h == "localhost" || h.parse::<std::net::IpAddr>().is_ok() {
        return h;
    }
    let parts: Vec<&str> = h.split('.').collect();
    if parts.len() <= 2 {
        return h;
    }
    let tail2 = format!("{}.{}", parts[parts.len() - 2], parts[parts.len() - 1]);
    let is_multi_part_tld = matches!(
        tail2.as_str(),
        "co.uk" | "co.id" | "ac.id" | "or.id" | "go.id" | "com.au" | "co.jp" | "com.br"
    );
    if is_multi_part_tld && parts.len() >= 3 {
        format!("{}.{}.{}", parts[parts.len() - 3], parts[parts.len() - 2], parts[parts.len() - 1])
    } else {
        tail2
    }
}

pub(crate) fn cookie_matches_base_domain(cookie_domain: &str, base_domain: &str) -> bool {
    let cd = cookie_domain.trim().trim_start_matches('.').to_ascii_lowercase();
    let bd = base_domain.trim().trim_start_matches('.').to_ascii_lowercase();
    if cd.is_empty() || bd.is_empty() {
        return false;
    }
    cd == bd || cd.ends_with(&format!(".{bd}"))
}

/// Clears all browser-stored site data (`cookies`, `local_storage`, `indexeddb`,
/// `cache_storage`, `service_workers`, `file_systems`, `storage_buckets`) for the origin
/// AND registrable domain of `url`, including **domain cookies** (`.youtube.com`) and
/// **CHIPS / partitioned cookies** (`top_frame_site_key`), which `Storage.clearDataForOrigin`
/// and `CookieManager::delete_cookies(url)` both miss on their own.
pub fn clear_origin_site_data(port: u16, url: &str) -> io::Result<usize> {
    let origin = origin_from_url(url)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid http/https url"))?;
    let host = crate::filter::extract_host_lower(&origin).unwrap_or_default();
    let base_domain = registrable_domain(&host);
    let scheme = origin.split_once("://").map(|(s, _)| s).unwrap_or("https");
    let mut origins = vec![origin.clone()];
    if !base_domain.is_empty() && base_domain != host {
        origins.push(format!("{scheme}://{base_domain}"));
    }

    let targets = list_targets(port, IO_TIMEOUT)?;
    let page = pick_page_target_for_origin(&targets, &origin)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no page target for clearDataForOrigin"))?;

    let mut commands: Vec<(String, String)> = Vec::new();
    for o in &origins {
        commands.push((
            "Storage.clearDataForOrigin".to_string(),
            serde_json::json!({
                "origin": o,
                "storageTypes": "cookies,local_storage,indexeddb,cache_storage,service_workers,file_systems,storage_buckets"
            })
            .to_string(),
        ));
    }
    commands.push(("Storage.getCookies".to_string(), "{}".to_string()));
    let refs: Vec<(&str, &str)> = commands
        .iter()
        .map(|(m, p)| (m.as_str(), p.as_str()))
        .collect();
    let results = target_calls(port, page, &refs, IO_TIMEOUT)?;

    let mut delete_cmds: Vec<(String, String)> = Vec::new();
    if let Some(cookies) = results
        .last()
        .and_then(|v| v.get("cookies"))
        .and_then(|v| v.as_array())
    {
        for c in cookies {
            let domain = c.get("domain").and_then(|v| v.as_str()).unwrap_or("");
            if !cookie_matches_base_domain(domain, &base_domain) {
                continue;
            }
            let Some(name) = c.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            let path = c.get("path").and_then(|v| v.as_str()).unwrap_or("/");
            let mut del = serde_json::json!({
                "name": name,
                "domain": domain,
                "path": path,
            });
            if let Some(pk) = c.get("partitionKey") {
                del["partitionKey"] = pk.clone();
            }
            delete_cmds.push(("Network.deleteCookies".to_string(), del.to_string()));
        }
    }
    let deleted_count = delete_cmds.len();
    if !delete_cmds.is_empty() {
        let del_refs: Vec<(&str, &str)> = delete_cmds
            .iter()
            .map(|(m, p)| (m.as_str(), p.as_str()))
            .collect();
        let _ = target_calls(port, page, &del_refs, IO_TIMEOUT);
    }
    Ok(deleted_count)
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

fn call_with_params_collecting(
    stream: &mut TcpStream,
    id: u32,
    method: &str,
    params_json: &str,
    session_id: Option<&str>,
    events: &mut Vec<serde_json::Value>,
) -> io::Result<serde_json::Value> {
    let payload = match session_id {
        Some(sid) => format!(
            "{{\"id\":{id},\"sessionId\":{},\"method\":\"{method}\",\"params\":{params_json}}}",
            serde_json::to_string(sid).unwrap_or_else(|_| "\"\"".to_string())
        ),
        None => format!("{{\"id\":{id},\"method\":\"{method}\",\"params\":{params_json}}}"),
    };
    ws_send(stream, &payload)?;
    for _ in 0..(MAX_MESSAGES_PER_CALL * 3) {
        let text = ws_recv(stream)?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
        if value.get("id").and_then(|v| v.as_u64()) == Some(u64::from(id)) {
            return Ok(value);
        }
        if value.get("method").is_some() {
            events.push(value);
        }
    }
    Err(io::ErrorKind::TimedOut.into())
}

fn drain_ws_events(
    stream: &mut TcpStream,
    events: &mut Vec<serde_json::Value>,
    total_window: Duration,
    quiet_gap: Duration,
) {
    let prev_timeout = stream.read_timeout().ok().flatten();
    let deadline = Instant::now() + total_window;
    let _ = stream.set_read_timeout(Some(quiet_gap));
    while Instant::now() < deadline {
        match ws_recv(stream) {
            Ok(text) => {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                    if val.get("method").is_some() {
                        events.push(val);
                    }
                }
            }
            Err(_) => break,
        }
    }
    let _ = stream.set_read_timeout(prev_timeout);
}

fn memory_pressure_params(critical: bool) -> &'static str {
    if critical {
        "{\"level\":\"critical\"}"
    } else {
        "{\"level\":\"moderate\"}"
    }
}

/// Syncs one persisted site permission into Chromium's profile-wide `HostContentSettingsMap`
/// over the browser-level CDP connection (zero per-tab `DevToolsAgentHost` session needed).
pub fn set_browser_permission(
    port: u16,
    site_host: &str,
    kind: crate::storage::SitePermissionKind,
    state: crate::storage::PermissionState,
) -> bool {
    use crate::storage::{PermissionState, SitePermissionKind};
    if !transport_available(port) || site_host.trim().is_empty() {
        return false;
    }
    let mut origins = vec![format!("https://{site_host}")];
    if site_host == "localhost" || site_host == "127.0.0.1" {
        origins.push(format!("http://{site_host}"));
    }
    let setting = match state {
        PermissionState::Allow => "granted",
        PermissionState::Block => "denied",
        PermissionState::Ask => "prompt",
    };
    let w3c_names: &[&str] = match kind {
        SitePermissionKind::Notifications => &["notifications"],
        SitePermissionKind::Microphone => &["microphone"],
        SitePermissionKind::Camera => &["camera"],
        SitePermissionKind::Location => &["geolocation"],
        SitePermissionKind::Clipboard => &["clipboard-read", "clipboard-write"],
        SitePermissionKind::ScreenShare => return false,
    };
    let mut any_ok = false;
    for origin in &origins {
        for name in w3c_names {
            let params = serde_json::json!({
                "origin": origin,
                "permission": { "name": name },
                "setting": setting,
            })
            .to_string();
            if browser_call(port, "Browser.setPermission", &params, FAST_IO_TIMEOUT).is_ok() {
                any_ok = true;
            }
        }
    }
    any_ok
}

/// One-shot startup sync of all non-default saved site permissions into Chromium's
/// `HostContentSettingsMap` via browser-level CDP. Runs off the UI thread with bounded
/// retries while Chromium finishes initializing its DevTools pipe/port.
pub fn sync_all_saved_permissions(port: u16) {
    use crate::storage::{PermissionState, SitePrefsStore};
    if !transport_available(port) {
        return;
    }
    let store = SitePrefsStore::load();
    let entries: Vec<(String, crate::storage::SitePermissionKind, PermissionState)> = store
        .sites
        .iter()
        .flat_map(|(host, pref)| {
            pref.permissions.iter().filter_map(move |(&kind, &state)| {
                (state != PermissionState::Ask).then(|| (host.clone(), kind, state))
            })
        })
        .collect();
    if entries.is_empty() {
        return;
    }
    // Wait briefly for CDP transport readiness right after CEF startup.
    let mut ready = false;
    for _ in 0..8 {
        if browser_call(port, "Browser.getVersion", "{}", FAST_IO_TIMEOUT).is_ok() {
            ready = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if !ready {
        return;
    }
    for (host, kind, state) in entries {
        set_browser_permission(port, &host, kind, state);
    }
}

/// Injected into `service_worker` targets (only for hosts with `Notifications == Allow`)
/// via Chromium's browser-level CDP `Target.setAutoAttach` so `self.registration.showNotification()`
/// routes straight into Ixo's native desktop notification presenter via `Runtime.addBinding`
/// instead of Chromium's `NotificationPlatformBridgeLinux`.
///
/// Idempotent across repeated evaluations (`Target.attachedToTarget` before resume, post-resume,
/// and `Runtime.executionContextCreated`) so both `ServiceWorkerRegistration.prototype` and
/// `self.registration` are patched even if `self.registration` appears after initial attach.
pub(crate) const SW_NOTIF_SHIM_JS: &str = r#"(function(){
if(typeof self.__ixoSwDeliver!=='function'){
self.__ixoSwDeliver=function(title,options){
try{
var opts=options||{};
var t=String(title||'');
var b=opts.body?String(opts.body):'';
if(!t&&!b)return Promise.resolve();
var payload=JSON.stringify({title:t,body:b});
if(typeof self.__ixoSwNotify==='function'){
self.__ixoSwNotify(payload);
return Promise.resolve();
}
if(self.clients&&typeof self.clients.matchAll==='function'){
return self.clients.matchAll({type:'window',includeUncontrolled:true}).then(function(list){
if(list&&list.length>0){list[0].postMessage({__ixoSwNotif:{title:t,body:b}});}
}).catch(function(){});
}
return Promise.resolve();
}catch(_){return Promise.resolve();}
};
}
var ixoDeliver=self.__ixoSwDeliver;
if(typeof ServiceWorkerRegistration!=='undefined'&&ServiceWorkerRegistration.prototype&&!ServiceWorkerRegistration.prototype.__ixoShowNotifPatched){
try{
Object.defineProperty(ServiceWorkerRegistration.prototype,'showNotification',{
value:function(title,options){return ixoDeliver(title,options);},
writable:true,
configurable:true
});
ServiceWorkerRegistration.prototype.__ixoShowNotifPatched=true;
}catch(_){
try{
ServiceWorkerRegistration.prototype.showNotification=function(title,options){return ixoDeliver(title,options);};
ServiceWorkerRegistration.prototype.__ixoShowNotifPatched=true;
}catch(__){}
}
}
if(self.registration&&!self.registration.__ixoShowNotifPatched){
try{
Object.defineProperty(self.registration,'showNotification',{
value:function(title,options){return ixoDeliver(title,options);},
writable:true,
configurable:true
});
self.registration.__ixoShowNotifPatched=true;
}catch(_){
try{
self.registration.showNotification=function(title,options){return ixoDeliver(title,options);};
self.registration.__ixoShowNotifPatched=true;
}catch(__){}
}
}
if(!self.__ixoSwNotifHooked){
self.__ixoSwNotifHooked=4;
self.addEventListener('message',function(ev){
if(ev&&ev.data&&ev.data.__ixoSwPing&&ev.ports&&ev.ports[0]){
try{ev.ports[0].postMessage({ok:true,v:4});}catch(_){}
}
});
}
})();"#;

static SW_INTERCEPTOR_STARTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static SW_INTERCEPTOR_CTRL_TX: OnceLock<Mutex<Option<std::sync::mpsc::Sender<serde_json::Value>>>> =
    OnceLock::new();

#[derive(Default)]
struct SwInterceptorState {
    /// Active attached `service_worker` CDP session ID -> lowercase host.
    sessions: HashMap<String, String>,
    /// Target ID -> active session ID (prevents duplicate attaches).
    target_to_session: HashMap<String, String>,
}

fn sw_host_notifications_allowed(host: &str) -> bool {
    use crate::storage::{PermissionState, SitePermissionKind, SitePrefsStore};
    !host.is_empty()
        && SitePrefsStore::load().permission(host, SitePermissionKind::Notifications)
            == PermissionState::Allow
}

fn sw_discover_targets_params() -> serde_json::Value {
    serde_json::json!({
        "discover": true,
        "filter": [
            { "type": "service_worker", "exclude": false },
            { "exclude": true }
        ]
    })
}

fn sw_auto_attach_params() -> serde_json::Value {
    serde_json::json!({
        "autoAttach": true,
        "waitForDebuggerOnStart": true,
        "flatten": true,
        "filter": [
            { "type": "service_worker", "exclude": false },
            { "exclude": true }
        ]
    })
}

impl SwInterceptorState {
    fn handle_event<F>(
        &mut self,
        ev: &serde_json::Value,
        send_cmd: F,
        on_notif: fn(&str, &str, &str),
    ) where
        F: FnMut(&str, serde_json::Value, Option<&str>),
    {
        self.handle_event_with_allow(ev, send_cmd, on_notif, sw_host_notifications_allowed);
    }

    fn handle_event_with_allow<F, A>(
        &mut self,
        ev: &serde_json::Value,
        mut send_cmd: F,
        on_notif: fn(&str, &str, &str),
        allow_host: A,
    ) where
        F: FnMut(&str, serde_json::Value, Option<&str>),
        A: Fn(&str) -> bool,
    {
        if let Some(perm_ev) = ev.get("__ixo_perm_changed") {
            let host = perm_ev
                .get("host")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let allowed = perm_ev
                .get("allowed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if !allowed && !host.is_empty() {
                let drop_sids: Vec<String> = self
                    .sessions
                    .iter()
                    .filter(|(_, h)| *h == &host)
                    .map(|(sid, _)| sid.clone())
                    .collect();
                for sid in drop_sids {
                    self.sessions.remove(&sid);
                    self.target_to_session.retain(|_, v| v != &sid);
                    send_cmd(
                        "Target.detachFromTarget",
                        serde_json::json!({ "sessionId": sid }),
                        None,
                    );
                }
            }
            return;
        }

        let Some(method) = ev.get("method").and_then(|v| v.as_str()) else {
            return;
        };
        if std::env::var_os("IXO_CDP_DEBUG").is_some()
            && (method.starts_with("Target.")
                || method == "Runtime.bindingCalled"
                || method == "Runtime.executionContextCreated")
        {
            eprintln!("[CDP debug] sw_event method={method} ev={ev}");
        }
        let params = ev.get("params");
        match method {
            "Target.targetCreated" | "Target.targetInfoChanged" => {
                let Some(info) = params.and_then(|p| p.get("targetInfo")) else {
                    return;
                };
                if info.get("type").and_then(|v| v.as_str()) != Some("service_worker") {
                    return;
                }
                let Some(tid) = info.get("targetId").and_then(|v| v.as_str()) else {
                    return;
                };
                if tid.is_empty() || self.target_to_session.contains_key(tid) {
                    return;
                }
                let url = info.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let host = crate::filter::extract_host_lower(url).unwrap_or_default();
                if allow_host(&host) {
                    send_cmd(
                        "Target.attachToTarget",
                        serde_json::json!({ "targetId": tid, "flatten": true }),
                        None,
                    );
                }
            }
            "Target.targetDestroyed" => {
                if let Some(tid) = params
                    .and_then(|p| p.get("targetId"))
                    .and_then(|v| v.as_str())
                {
                    if let Some(sid) = self.target_to_session.remove(tid) {
                        self.sessions.remove(&sid);
                    }
                }
            }
            "Target.attachedToTarget" => {
                let Some(p) = params else { return; };
                let Some(sid) = p.get("sessionId").and_then(|v| v.as_str()) else {
                    return;
                };
                let waiting = p
                    .get("waitingForDebugger")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let info = p.get("targetInfo");
                let kind = info
                    .and_then(|t| t.get("type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let tid = info
                    .and_then(|t| t.get("targetId"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let url = info
                    .and_then(|t| t.get("url"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let host = crate::filter::extract_host_lower(url).unwrap_or_default();

                // Shared browser CDP pipe: built-in DevTools, site-data clearing, tab freeze,
                // and memory GC attach `page`/`iframe`/`worker` sessions on the exact same
                // connection. `sw_auto_attach_params()` restricts auto-attach to `service_worker`
                // only, so any non-`service_worker` attach belongs to another subsystem and MUST
                // NEVER be detached here.
                if kind != "service_worker" {
                    return;
                }

                if allow_host(&host) {
                    if !tid.is_empty() && self.target_to_session.contains_key(tid) {
                        if waiting {
                            send_cmd(
                                "Runtime.runIfWaitingForDebugger",
                                serde_json::json!({}),
                                Some(sid),
                            );
                        }
                        send_cmd(
                            "Target.detachFromTarget",
                            serde_json::json!({ "sessionId": sid }),
                            None,
                        );
                        return;
                    }
                    self.sessions.insert(sid.to_string(), host);
                    if !tid.is_empty() {
                        self.target_to_session
                            .insert(tid.to_string(), sid.to_string());
                    }
                    send_cmd("Runtime.enable", serde_json::json!({}), Some(sid));
                    send_cmd(
                        "Runtime.addBinding",
                        serde_json::json!({ "name": "__ixoSwNotify" }),
                        Some(sid),
                    );
                    send_cmd(
                        "Runtime.evaluate",
                        serde_json::json!({ "expression": SW_NOTIF_SHIM_JS }),
                        Some(sid),
                    );
                    if waiting {
                        send_cmd(
                            "Runtime.runIfWaitingForDebugger",
                            serde_json::json!({}),
                            Some(sid),
                        );
                        send_cmd(
                            "Runtime.evaluate",
                            serde_json::json!({ "expression": SW_NOTIF_SHIM_JS }),
                            Some(sid),
                        );
                    }
                } else {
                    if waiting {
                        send_cmd(
                            "Runtime.runIfWaitingForDebugger",
                            serde_json::json!({}),
                            Some(sid),
                        );
                    }
                    send_cmd(
                        "Target.detachFromTarget",
                        serde_json::json!({ "sessionId": sid }),
                        None,
                    );
                }
            }
            "Runtime.executionContextCreated" => {
                let Some(sid) = ev.get("sessionId").and_then(|v| v.as_str()) else {
                    return;
                };
                if !self.sessions.contains_key(sid) {
                    return;
                }
                let mut eval_params = serde_json::json!({ "expression": SW_NOTIF_SHIM_JS });
                if let Some(cid) = params
                    .and_then(|p| p.get("context"))
                    .and_then(|c| c.get("id"))
                    .and_then(|v| v.as_i64())
                {
                    eval_params["contextId"] = serde_json::json!(cid);
                }
                send_cmd("Runtime.evaluate", eval_params, Some(sid));
            }
            "Target.detachedFromTarget" => {
                if let Some(sid) = params
                    .and_then(|p| p.get("sessionId"))
                    .and_then(|v| v.as_str())
                {
                    self.sessions.remove(sid);
                    self.target_to_session.retain(|_, v| v != sid);
                }
            }
            "Runtime.bindingCalled" => {
                let Some(sid) = ev.get("sessionId").and_then(|v| v.as_str()) else {
                    return;
                };
                let Some(p) = params else { return; };
                if p.get("name").and_then(|v| v.as_str()) != Some("__ixoSwNotify") {
                    return;
                }
                let Some(host) = self.sessions.get(sid).cloned() else {
                    return;
                };
                if !allow_host(&host) {
                    return;
                }
                let Some(payload) = p.get("payload").and_then(|v| v.as_str()) else {
                    return;
                };
                #[derive(serde::Deserialize)]
                struct SwNotifPayload {
                    #[serde(default)]
                    title: String,
                    #[serde(default)]
                    body: String,
                }
                if let Ok(n) = serde_json::from_str::<SwNotifPayload>(payload) {
                    if !n.title.trim().is_empty() || !n.body.trim().is_empty() {
                        on_notif(&n.title, &n.body, &host);
                    }
                }
            }
            _ => {}
        }
    }

    fn attach_existing_allowed_sws<F>(&self, port: u16, filter_host: Option<&str>, mut send_cmd: F)
    where
        F: FnMut(&str, serde_json::Value, Option<&str>),
    {
        let Ok(targets) = list_targets(port, FAST_IO_TIMEOUT) else {
            return;
        };
        for target in &targets {
            if target.get("type").and_then(|v| v.as_str()) != Some("service_worker") {
                continue;
            }
            let Some(tid) = target.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            if self.target_to_session.contains_key(tid) {
                continue;
            }
            let url = target.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let Some(host) = crate::filter::extract_host_lower(url) else {
                continue;
            };
            if let Some(only) = filter_host {
                if !host.eq_ignore_ascii_case(only) {
                    continue;
                }
            }
            if sw_host_notifications_allowed(&host) {
                send_cmd(
                    "Target.attachToTarget",
                    serde_json::json!({ "targetId": tid, "flatten": true }),
                    None,
                );
            }
        }
    }
}

/// Notifies the running Service Worker notification interceptor when a site's
/// `Notifications` permission changes so already-running SWs are patched or detached live.
pub fn notify_sw_permission_changed(host: &str, allowed: bool) {
    let host_clean = host.trim().to_ascii_lowercase();
    if host_clean.is_empty() {
        return;
    }
    if let Some(slot) = SW_INTERCEPTOR_CTRL_TX.get() {
        if let Ok(guard) = slot.lock() {
            if let Some(ref tx) = *guard {
                let _ = tx.send(serde_json::json!({
                    "__ixo_perm_changed": {
                        "host": host_clean,
                        "allowed": allowed
                    }
                }));
            }
        }
    }
}

/// Starts the lightweight, `service_worker`-only CDP notification interceptor once per
/// browser process (supporting both the default `--remote-debugging-pipe` and the
/// `IXO_CDP_PORT=1` loopback WebSocket fallback).
pub fn start_sw_notification_interceptor(port: u16, on_notif: fn(&str, &str, &str)) {
    if !transport_available(port) {
        return;
    }
    if SW_INTERCEPTOR_STARTED.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("ixo-sw-notif".to_string())
        .spawn(move || {
            // Wait briefly for CDP readiness right after CEF startup.
            let mut ready = false;
            for _ in 0..40 {
                if browser_call(port, "Browser.getVersion", "{}", FAST_IO_TIMEOUT).is_ok() {
                    ready = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            if !ready {
                SW_INTERCEPTOR_STARTED.store(false, std::sync::atomic::Ordering::Release);
                return;
            }

            if pipe_on() {
                run_sw_interceptor_pipe(port, on_notif);
            } else if port != 0 {
                run_sw_interceptor_tcp(port, on_notif);
            }
            SW_INTERCEPTOR_STARTED.store(false, std::sync::atomic::Ordering::Release);
        });
}

fn run_sw_interceptor_pipe(port: u16, on_notif: fn(&str, &str, &str)) {
    let (tx, rx) = std::sync::mpsc::channel::<serde_json::Value>();
    if let Ok(mut slot) = SW_INTERCEPTOR_CTRL_TX.get_or_init(|| Mutex::new(None)).lock() {
        *slot = Some(tx.clone());
    }
    super::cdp_pipe::set_browser_event_sink(tx);

    let send_pipe = |method: &str, params: serde_json::Value, session: Option<&str>| {
        let _ = super::cdp_pipe::send_no_wait(method, params, session);
    };
    let r1 = super::cdp_pipe::call(
        "Target.setDiscoverTargets",
        sw_discover_targets_params(),
        None,
        IO_TIMEOUT,
    );
    if let Err(ref e) = r1 {
        eprintln!("[ixo][sw-notif] filtered Target.setDiscoverTargets failed ({e}); retrying unfiltered");
        let _ = super::cdp_pipe::call(
            "Target.setDiscoverTargets",
            serde_json::json!({ "discover": true }),
            None,
            IO_TIMEOUT,
        );
    }
    let r2 = super::cdp_pipe::call("Target.setAutoAttach", sw_auto_attach_params(), None, IO_TIMEOUT);
    if let Err(ref e) = r2 {
        eprintln!("[ixo][sw-notif] Target.setAutoAttach failed ({e})");
    }
    if std::env::var_os("IXO_CDP_DEBUG").is_some() {
        eprintln!("[CDP debug] sw_interceptor_pipe discover={r1:?} autoAttach={r2:?}");
    }

    let mut state = SwInterceptorState::default();
    state.attach_existing_allowed_sws(port, None, send_pipe);

    while let Ok(ev) = rx.recv() {
        let attach_host = ev
            .get("__ixo_perm_changed")
            .and_then(|p| {
                if p.get("allowed").and_then(|v| v.as_bool()) == Some(true) {
                    p.get("host").and_then(|v| v.as_str()).map(|s| s.to_string())
                } else {
                    None
                }
            });
        state.handle_event(&ev, send_pipe, on_notif);
        if let Some(host) = attach_host {
            state.attach_existing_allowed_sws(port, Some(&host), send_pipe);
        }
    }
    if let Some(slot) = SW_INTERCEPTOR_CTRL_TX.get() {
        if let Ok(mut guard) = slot.lock() {
            *guard = None;
        }
    }
}

fn run_sw_interceptor_tcp(port: u16, on_notif: fn(&str, &str, &str)) {
    let Ok(ver_json) = http_get_with_timeout(port, "/json/version", IO_TIMEOUT) else {
        return;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&ver_json) else {
        return;
    };
    let Some(ws_path) = val
        .get("webSocketDebuggerUrl")
        .and_then(|v| v.as_str())
        .and_then(ws_path_from_url)
    else {
        return;
    };
    let Ok(mut stream) = ws_open_with_timeout(port, ws_path, IO_TIMEOUT) else {
        return;
    };
    let (ctrl_tx, ctrl_rx) = std::sync::mpsc::channel::<serde_json::Value>();
    if let Ok(mut slot) = SW_INTERCEPTOR_CTRL_TX.get_or_init(|| Mutex::new(None)).lock() {
        *slot = Some(ctrl_tx);
    }

    let mut next_id: u64 = 1;
    let send_ws = |stream: &mut TcpStream,
                   next_id: &mut u64,
                   method: &str,
                   params: serde_json::Value,
                   session: Option<&str>| {
        let id = *next_id;
        *next_id += 1;
        let mut msg = serde_json::json!({ "id": id, "method": method, "params": params });
        if let Some(s) = session {
            msg["sessionId"] = serde_json::Value::String(s.to_string());
        }
        let _ = ws_send(stream, &msg.to_string());
    };

    send_ws(
        &mut stream,
        &mut next_id,
        "Target.setDiscoverTargets",
        sw_discover_targets_params(),
        None,
    );
    send_ws(&mut stream, &mut next_id, "Target.setAutoAttach", sw_auto_attach_params(), None);

    let mut state = SwInterceptorState::default();
    state.attach_existing_allowed_sws(port, None, |m, p, s| {
        send_ws(&mut stream, &mut next_id, m, p, s)
    });

    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    loop {
        while let Ok(ctrl) = ctrl_rx.try_recv() {
            let attach_host = ctrl.get("__ixo_perm_changed").and_then(|p| {
                if p.get("allowed").and_then(|v| v.as_bool()) == Some(true) {
                    p.get("host").and_then(|v| v.as_str()).map(|s| s.to_string())
                } else {
                    None
                }
            });
            state.handle_event(
                &ctrl,
                |m, p, s| send_ws(&mut stream, &mut next_id, m, p, s),
                on_notif,
            );
            if let Some(host) = attach_host {
                state.attach_existing_allowed_sws(port, Some(&host), |m, p, s| {
                    send_ws(&mut stream, &mut next_id, m, p, s)
                });
            }
        }
        match ws_recv(&mut stream) {
            Ok(text) => {
                if let Ok(ev) = serde_json::from_str::<serde_json::Value>(&text) {
                    state.handle_event(
                        &ev,
                        |m, p, s| send_ws(&mut stream, &mut next_id, m, p, s),
                        on_notif,
                    );
                }
            }
            Err(e)
                if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => break,
        }
    }
    if let Some(slot) = SW_INTERCEPTOR_CTRL_TX.get() {
        if let Ok(mut guard) = slot.lock() {
            *guard = None;
        }
    }
}

/// Selects and orders CDP targets eligible for safe `HeapProfiler.collectGarbage`:
/// 1. Background `page` targets (non-excluded http/https)
/// 2. `worker`, `shared_worker`, `service_worker`, and `iframe` targets (including empty-URL
///    and `blob:` DedicatedWorkers such as WhatsApp Web's 10+ workers, plus `chrome-extension:` SWs)
/// 3. Foreground `page` targets (only when `include_foreground_gc` is true)
fn select_reclaim_gc_targets<'a>(
    targets: &'a [serde_json::Value],
    excluded: &HashSet<String>,
    include_foreground_gc: bool,
) -> Vec<&'a serde_json::Value> {
    let mut bg_pages = Vec::new();
    let mut workers_and_frames = Vec::new();
    let mut fg_pages = Vec::new();

    for target in targets {
        let kind = target.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let url = target.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if url.starts_with("devtools://") || url.contains("chrome-devtools-frontend") {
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
            "worker" => {
                // Chromium 158 frequently reports DedicatedWorkers (`type: "worker"`, e.g.
                // WhatsApp Web's blob/module workers and GitHub workers) with an empty `url`.
                if url.is_empty()
                    || url.starts_with("http://")
                    || url.starts_with("https://")
                    || url.starts_with("blob:http://")
                    || url.starts_with("blob:https://")
                    || url.starts_with("chrome-extension://")
                {
                    workers_and_frames.push(target);
                }
            }
            "shared_worker" | "service_worker" => {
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

/// Discovers child `DedicatedWorker`s attached to `page_target` via `Target.setAutoAttach`
/// and triggers safe `HeapProfiler.collectGarbage` on any worker not already GC'd at the
/// browser target level.
fn gc_page_dedicated_workers(
    port: u16,
    page_target: &serde_json::Value,
    already_gced_ids: &mut HashSet<String>,
) {
    let extract_worker = |ev: &serde_json::Value| -> Option<(String, String)> {
        if ev.get("method").and_then(|v| v.as_str()) != Some("Target.attachedToTarget") {
            return None;
        }
        let params = ev.get("params")?;
        let sid = params.get("sessionId").and_then(|v| v.as_str())?;
        let info = params.get("targetInfo")?;
        let kind = info.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if kind != "worker" {
            return None;
        }
        let tid = info
            .get("targetId")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        Some((tid, sid.to_string()))
    };

    if pipe_on() {
        let Some(page_id) = page_target.get("id").and_then(|v| v.as_str()) else {
            return;
        };
        let _ = super::cdp_pipe::with_session_events(page_id, IO_TIMEOUT, |session, rx| {
            let _ = super::cdp_pipe::call(
                "Target.setAutoAttach",
                serde_json::json!({
                    "autoAttach": true,
                    "waitForDebuggerOnStart": false,
                    "flatten": true
                }),
                Some(session),
                FAST_IO_TIMEOUT,
            )?;
            let mut workers = Vec::new();
            let deadline = Instant::now() + Duration::from_millis(120);
            while Instant::now() < deadline && workers.len() < MAX_AUTO_ATTACH_WORKERS_PER_PAGE {
                let rem = deadline.saturating_duration_since(Instant::now());
                match rx.recv_timeout(rem.min(Duration::from_millis(40))) {
                    Ok(ev) => {
                        if let Some(pair) = extract_worker(&ev) {
                            workers.push(pair);
                        }
                    }
                    Err(_) => break,
                }
            }
            for (tid, worker_sid) in &workers {
                if tid.is_empty() || already_gced_ids.insert(tid.clone()) {
                    let _ = super::cdp_pipe::call(
                        "HeapProfiler.collectGarbage",
                        serde_json::json!({}),
                        Some(worker_sid.as_str()),
                        GC_IO_TIMEOUT,
                    );
                }
                let _ = super::cdp_pipe::call(
                    "Target.detachFromTarget",
                    serde_json::json!({ "sessionId": worker_sid }),
                    Some(session),
                    FAST_IO_TIMEOUT,
                );
            }
            let _ = super::cdp_pipe::call(
                "Target.setAutoAttach",
                serde_json::json!({
                    "autoAttach": false,
                    "waitForDebuggerOnStart": false,
                    "flatten": true
                }),
                Some(session),
                FAST_IO_TIMEOUT,
            );
            Ok(())
        });
        return;
    }

    let Some(ws_path) = page_target
        .get("webSocketDebuggerUrl")
        .and_then(|v| v.as_str())
        .and_then(ws_path_from_url)
    else {
        return;
    };
    let Ok(mut stream) = ws_open_with_timeout(port, ws_path, IO_TIMEOUT) else {
        return;
    };
    let mut events = Vec::new();
    let mut next_id = 1u32;
    if call_with_params_collecting(
        &mut stream,
        next_id,
        "Target.setAutoAttach",
        "{\"autoAttach\":true,\"waitForDebuggerOnStart\":false,\"flatten\":true}",
        None,
        &mut events,
    )
    .is_err()
    {
        return;
    }
    next_id += 1;
    drain_ws_events(
        &mut stream,
        &mut events,
        Duration::from_millis(120),
        Duration::from_millis(40),
    );
    let mut workers = Vec::new();
    for ev in &events {
        if let Some(pair) = extract_worker(ev) {
            workers.push(pair);
            if workers.len() >= MAX_AUTO_ATTACH_WORKERS_PER_PAGE {
                break;
            }
        }
    }
    let mut ignored = Vec::new();
    for (tid, worker_sid) in &workers {
        if tid.is_empty() || already_gced_ids.insert(tid.clone()) {
            let _ = call_with_params_collecting(
                &mut stream,
                next_id,
                "HeapProfiler.collectGarbage",
                "{}",
                Some(worker_sid.as_str()),
                &mut ignored,
            );
            next_id += 1;
        }
        let detach_params = serde_json::json!({ "sessionId": worker_sid }).to_string();
        let _ = call_with_params_collecting(
            &mut stream,
            next_id,
            "Target.detachFromTarget",
            &detach_params,
            None,
            &mut ignored,
        );
        next_id += 1;
    }
    let _ = call_with_params_collecting(
        &mut stream,
        next_id,
        "Target.setAutoAttach",
        "{\"autoAttach\":false,\"waitForDebuggerOnStart\":false,\"flatten\":true}",
        None,
        &mut ignored,
    );
}

/// Triggers Chromium's non-destructive `moderate` or `critical` memory pressure signal across
/// the browser, GPU, and renderer processes, plus safe V8 garbage collection
/// (`HeapProfiler.collectGarbage`) on live pages, iframes, DedicatedWorkers (both top-level
/// and page-attached via `Target.setAutoAttach`), and ServiceWorkers.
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
    let excluded: HashSet<String> = exclude_urls
        .iter()
        .map(|u| normalize_target_url(u))
        .collect();

    let selected = select_reclaim_gc_targets(&targets, &excluded, include_foreground_gc);
    let mut gced_ids: HashSet<String> = HashSet::new();
    let mut selected_pages: Vec<&serde_json::Value> = Vec::new();
    for target in selected {
        if let Some(id) = target.get("id").and_then(|v| v.as_str()) {
            gced_ids.insert(id.to_string());
        }
        let _ = target_calls(
            port,
            target,
            &[("HeapProfiler.collectGarbage", "{}")],
            GC_IO_TIMEOUT,
        );
        if target.get("type").and_then(|v| v.as_str()) == Some("page") {
            selected_pages.push(target);
        }
    }
    for page in selected_pages {
        gc_page_dedicated_workers(port, page, &mut gced_ids);
    }
}

/// Returns `true` when `host` matches (or is a subdomain of) any protected host in `keep_hosts`.
pub(crate) fn is_host_protected_for_worker(host: &str, keep_hosts: &HashSet<String>) -> bool {
    let h = host.trim().to_ascii_lowercase();
    if h.is_empty() {
        return true;
    }
    keep_hosts.iter().any(|k| {
        let kl = k.trim().to_ascii_lowercase();
        !kl.is_empty() && (h == kl || h.ends_with(&format!(".{kl}")))
    })
}

/// Pure helper: selects running `ServiceWorker.workerVersionUpdated` `versionId`s belonging to
/// sleeping http/https sites (strictly excluding `chrome-extension://` and every host in
/// `keep_hosts`).
pub(crate) fn select_orphan_worker_versions(
    versions: &[serde_json::Value],
    keep_hosts: &HashSet<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for ver in versions {
        let running = ver
            .get("runningStatus")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if running != "running" && running != "starting" {
            continue;
        }
        let script_url = ver
            .get("scriptURL")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if !(script_url.starts_with("http://") || script_url.starts_with("https://")) {
            continue;
        }
        let Some(host) = crate::filter::extract_host_lower(script_url) else {
            continue;
        };
        if is_host_protected_for_worker(&host, keep_hosts) {
            continue;
        }
        if let Some(vid) = ver.get("versionId").and_then(|v| v.as_str()) {
            if !vid.is_empty() && seen.insert(vid.to_string()) {
                out.push(vid.to_string());
            }
        }
    }
    out
}

/// Pure helper: selects orphaned `shared_worker` target IDs whose http/https host is not in
/// `keep_hosts` (never touches `chrome-extension://`).
pub(crate) fn select_orphan_shared_worker_ids(
    targets: &[serde_json::Value],
    keep_hosts: &HashSet<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    for target in targets {
        if target.get("type").and_then(|v| v.as_str()) != Some("shared_worker") {
            continue;
        }
        let url = target.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            continue;
        }
        let Some(host) = crate::filter::extract_host_lower(url) else {
            continue;
        };
        if is_host_protected_for_worker(&host, keep_hosts) {
            continue;
        }
        if let Some(id) = target.get("id").and_then(|v| v.as_str()) {
            if !id.is_empty() {
                out.push(id.to_string());
            }
        }
    }
    out
}

fn has_orphan_service_worker_target(
    targets: &[serde_json::Value],
    keep_hosts: &HashSet<String>,
) -> bool {
    targets.iter().any(|target| {
        if target.get("type").and_then(|v| v.as_str()) != Some("service_worker") {
            return false;
        }
        let url = target.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return false;
        }
        crate::filter::extract_host_lower(url)
            .map(|host| !is_host_protected_for_worker(&host, keep_hosts))
            .unwrap_or(false)
    })
}

/// Stops orphaned `service_worker` (via `ServiceWorker.enable` + `ServiceWorker.stopWorker`)
/// and `shared_worker` targets belonging strictly to sleeping tabs, freeing heavy renderers
/// (e.g. YouTube's `165+ MB` media/SW process) that Chromium otherwise keeps alive for 90+ s
/// after a tab hibernates. Never stops workers for awake tabs across any window, live Web
/// Panels/Glance, Chrome extensions, `never_hibernate_hosts`, or notification-allowed realtime
/// chat hosts.
pub fn stop_sleeping_tab_workers(port: u16, keep_hosts: &HashSet<String>) -> usize {
    if !transport_available(port) {
        return 0;
    }
    let Ok(targets) = list_targets(port, FAST_IO_TIMEOUT) else {
        return 0;
    };

    let mut stopped = 0usize;
    for sw_id in select_orphan_shared_worker_ids(&targets, keep_hosts) {
        if close_cdp_target(port, &sw_id).is_ok() {
            stopped += 1;
        }
    }

    if !has_orphan_service_worker_target(&targets, keep_hosts) {
        return stopped;
    }

    // `ServiceWorkerHandler` lives on `RenderFrameDevToolsAgentHost` (any live `page` target
    // in the default StoragePartition) and observes every ServiceWorker across all origins.
    let Some(host_page) = targets.iter().find(|t| {
        t.get("type").and_then(|v| v.as_str()) == Some("page")
            && !t
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .starts_with("devtools://")
    }) else {
        return stopped;
    };

    let collect_versions = |ev: &serde_json::Value, out: &mut Vec<serde_json::Value>| {
        if ev.get("method").and_then(|v| v.as_str()) == Some("ServiceWorker.workerVersionUpdated") {
            if let Some(arr) = ev
                .pointer("/params/versions")
                .and_then(|v| v.as_array())
            {
                out.extend(arr.iter().cloned());
            }
        }
    };

    if pipe_on() {
        let Some(page_id) = host_page.get("id").and_then(|v| v.as_str()) else {
            return stopped;
        };
        let sw_stopped = super::cdp_pipe::with_session_events(page_id, IO_TIMEOUT, |session, rx| {
            let _ = super::cdp_pipe::call(
                "ServiceWorker.enable",
                serde_json::json!({}),
                Some(session),
                FAST_IO_TIMEOUT,
            )?;
            let mut versions = Vec::new();
            let deadline = Instant::now() + Duration::from_millis(280);
            while Instant::now() < deadline {
                let wait = if versions.is_empty() {
                    Duration::from_millis(120)
                } else {
                    Duration::from_millis(50)
                };
                match rx.recv_timeout(wait) {
                    Ok(ev) => collect_versions(&ev, &mut versions),
                    Err(_) => {
                        if !versions.is_empty() {
                            break;
                        }
                    }
                }
            }
            let to_stop = select_orphan_worker_versions(&versions, keep_hosts);
            let mut count = 0usize;
            for vid in to_stop {
                if super::cdp_pipe::call(
                    "ServiceWorker.stopWorker",
                    serde_json::json!({ "versionId": vid }),
                    Some(session),
                    FAST_IO_TIMEOUT,
                )
                .is_ok()
                {
                    count += 1;
                }
            }
            let _ = super::cdp_pipe::call(
                "ServiceWorker.disable",
                serde_json::json!({}),
                Some(session),
                FAST_IO_TIMEOUT,
            );
            Ok(count)
        })
        .unwrap_or(0);
        return stopped + sw_stopped;
    }

    let Some(ws_path) = host_page
        .get("webSocketDebuggerUrl")
        .and_then(|v| v.as_str())
        .and_then(ws_path_from_url)
    else {
        return stopped;
    };
    let Ok(mut stream) = ws_open_with_timeout(port, ws_path, IO_TIMEOUT) else {
        return stopped;
    };
    let mut events = Vec::new();
    let mut next_id = 1u32;
    if call_with_params_collecting(
        &mut stream,
        next_id,
        "ServiceWorker.enable",
        "{}",
        None,
        &mut events,
    )
    .is_err()
    {
        return stopped;
    }
    next_id += 1;
    drain_ws_events(
        &mut stream,
        &mut events,
        Duration::from_millis(260),
        Duration::from_millis(60),
    );
    let mut versions = Vec::new();
    for ev in &events {
        collect_versions(ev, &mut versions);
    }
    let to_stop = select_orphan_worker_versions(&versions, keep_hosts);
    let mut ignored = Vec::new();
    for vid in to_stop {
        let params = serde_json::json!({ "versionId": vid }).to_string();
        if call_with_params_collecting(
            &mut stream,
            next_id,
            "ServiceWorker.stopWorker",
            &params,
            None,
            &mut ignored,
        )
        .is_ok()
        {
            stopped += 1;
        }
        next_id += 1;
    }
    let _ = call_with_params_collecting(
        &mut stream,
        next_id,
        "ServiceWorker.disable",
        "{}",
        None,
        &mut ignored,
    );
    stopped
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
/// GC times out or fails, unless `abort_before_freeze()` reports the tab became foreground
/// during GC (prevents a slow background GC from freezing a newly active tab).
fn execute_freeze_steps(
    frozen: bool,
    mut run_gc: impl FnMut() -> io::Result<()>,
    mut abort_before_freeze: impl FnMut() -> bool,
    mut run_lifecycle: impl FnMut((&'static str, &'static str)) -> io::Result<()>,
) -> bool {
    if frozen {
        let _ = run_gc();
        if abort_before_freeze() {
            return false;
        }
    }
    run_lifecycle(lifecycle_state_command(frozen)).is_ok()
}

/// Transitions a live Chromium page target matching `url` between Chrome's native `frozen`
/// and `active` Page Lifecycle states via CDP `Page.setWebLifecycleState`.
///
/// * `frozen == true`: runs best-effort V8 GC (`HeapProfiler.collectGarbage`, 2.5s timeout)
///   and freezes the hidden page (aborting if it returned to the foreground during GC) so its
///   JS timers/tasks pause with 0% CPU and ~30–60% lower RAM while preserving DOM, scroll,
///   form inputs, and paused media state.
/// * `frozen == false`: resumes the page to `active` in `<30ms` with zero reload.
pub fn set_tab_frozen_by_url(port: u16, url: &str, frozen: bool) -> bool {
    if !transport_available(port) {
        return false;
    }
    let normalized = normalize_target_url(url);
    if !(normalized.starts_with("http://") || normalized.starts_with("https://")) {
        return false;
    }
    if frozen && foreground_urls_snapshot().iter().any(|u| u == &normalized) {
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
            || foreground_urls_snapshot().iter().any(|u| u == &normalized),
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
            json!({ "id": "w_empty", "type": "worker", "url": "" }),
            json!({ "id": "sw1", "type": "service_worker", "url": "chrome-extension://dagcmkpagjlhakfdhnbomgmjdpkdklff/background.js" }),
            json!({ "id": "if1", "type": "iframe", "url": "https://accounts.google.com/frame" }),
            json!({ "id": "bg", "type": "page", "url": "https://web.whatsapp.com/" }),
        ];
        let mut excluded = HashSet::new();
        excluded.insert(normalize_target_url("https://www.youtube.com/watch?v=1"));

        let bg_only: Vec<&str> = select_reclaim_gc_targets(&targets, &excluded, false)
            .into_iter()
            .filter_map(|t| t.get("id").and_then(|v| v.as_str()))
            .collect();
        assert_eq!(bg_only, vec!["bg", "w1", "w_empty", "sw1", "if1"]);

        let with_fg: Vec<&str> = select_reclaim_gc_targets(&targets, &excluded, true)
            .into_iter()
            .filter_map(|t| t.get("id").and_then(|v| v.as_str()))
            .collect();
        assert_eq!(with_fg, vec!["bg", "w1", "w_empty", "sw1", "if1", "fg"]);
    }

    #[test]
    fn orphan_service_and_shared_worker_selection_respects_keep_hosts_and_extensions() {
        let mut keep = HashSet::new();
        keep.insert("web.whatsapp.com".to_string());
        keep.insert("github.com".to_string());

        let versions = vec![
            json!({
                "versionId": "10",
                "scriptURL": "https://web.whatsapp.com/sw.js",
                "runningStatus": "running"
            }),
            json!({
                "versionId": "11",
                "scriptURL": "https://www.youtube.com/sw.js",
                "runningStatus": "running"
            }),
            json!({
                "versionId": "12",
                "scriptURL": "https://www.youtube.com/sw-old.js",
                "runningStatus": "stopped"
            }),
            json!({
                "versionId": "13",
                "scriptURL": "chrome-extension://abcdef123456/bg.js",
                "runningStatus": "running"
            }),
            json!({
                "versionId": "14",
                "scriptURL": "https://docs.google.com/document/sw.js",
                "runningStatus": "starting"
            }),
            json!({
                "versionId": "15",
                "scriptURL": "https://gist.github.com/sw.js",
                "runningStatus": "running"
            }),
        ];
        assert_eq!(
            select_orphan_worker_versions(&versions, &keep),
            vec!["11".to_string(), "14".to_string()]
        );

        let targets = vec![
            json!({ "id": "sh1", "type": "shared_worker", "url": "https://www.youtube.com/shared.js" }),
            json!({ "id": "sh2", "type": "shared_worker", "url": "https://web.whatsapp.com/shared.js" }),
            json!({ "id": "sh3", "type": "shared_worker", "url": "chrome-extension://abc/shared.js" }),
            json!({ "id": "pg1", "type": "page", "url": "https://www.youtube.com/" }),
        ];
        assert_eq!(
            select_orphan_shared_worker_ids(&targets, &keep),
            vec!["sh1".to_string()]
        );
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
            || false,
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

        // If the tab returned to the foreground while GC ran, freeze must abort cleanly.
        let mut aborted_lifecycle_called = false;
        let ok_aborted = execute_freeze_steps(
            true,
            || Ok(()),
            || true,
            |_| {
                aborted_lifecycle_called = true;
                Ok(())
            },
        );
        assert!(!ok_aborted, "freeze must abort when tab became foreground during GC");
        assert!(!aborted_lifecycle_called);

        let mut gc_ran_resume = false;
        let mut resume_cmd: Option<(&str, &str)> = None;
        let ok_resume = execute_freeze_steps(
            false,
            || {
                gc_ran_resume = true;
                Ok(())
            },
            || true,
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

    #[test]
    fn sw_interceptor_resumes_and_detaches_non_allowed_and_handles_detach_cleanly() {
        let mut state = SwInterceptorState::default();
        let mut cmds: Vec<(String, Option<String>)> = Vec::new();
        let noop_notif: fn(&str, &str, &str) = |_, _, _| {};

        // Non-allowed SW target must ALWAYS receive `runIfWaitingForDebugger` and `detachFromTarget`
        // so it can never stall at startup.
        let ev_sw = json!({
            "method": "Target.attachedToTarget",
            "params": {
                "sessionId": "S1",
                "waitingForDebugger": true,
                "targetInfo": {
                    "targetId": "T1",
                    "type": "service_worker",
                    "url": "https://never-allowed-ixo-test.invalid/sw.js"
                }
            }
        });
        state.handle_event(
            &ev_sw,
            |m, _p, s| cmds.push((m.to_string(), s.map(|v| v.to_string()))),
            noop_notif,
        );
        assert_eq!(
            cmds,
            vec![
                ("Runtime.runIfWaitingForDebugger".to_string(), Some("S1".to_string())),
                ("Target.detachFromTarget".to_string(), None),
            ]
        );
        assert!(state.sessions.is_empty());

        // Duplicate attach to an already-tracked SW target must detach immediately so
        // `Runtime.bindingCalled` never fires duplicate notifications.
        state.sessions.insert("S2".to_string(), "web.whatsapp.com".to_string());
        state.target_to_session.insert("T2".to_string(), "S2".to_string());
        let mut dup_cmds = Vec::new();
        let ev_dup = json!({
            "method": "Target.attachedToTarget",
            "params": {
                "sessionId": "S2_DUP",
                "waitingForDebugger": false,
                "targetInfo": {
                    "targetId": "T2",
                    "type": "service_worker",
                    "url": "https://web.whatsapp.com/sw.js"
                }
            }
        });
        state.handle_event(&ev_dup, |m, _p, _| dup_cmds.push(m.to_string()), noop_notif);
        assert_eq!(dup_cmds, vec!["Target.detachFromTarget".to_string()]);
        assert!(!state.sessions.contains_key("S2_DUP"));

        // Simulated tracked session detaches cleanly on `Target.detachedFromTarget`.
        let ev_detach = json!({
            "method": "Target.detachedFromTarget",
            "params": { "sessionId": "S2" }
        });
        state.handle_event(&ev_detach, |_, _, _| {}, noop_notif);
        assert!(state.sessions.is_empty());
        assert!(state.target_to_session.is_empty());

        // Revoking Notifications permission detaches the tracked SW session immediately.
        state.sessions.insert("S3".to_string(), "web.whatsapp.com".to_string());
        state.target_to_session.insert("T3".to_string(), "S3".to_string());
        let mut revoke_cmds = Vec::new();
        let ev_revoke = json!({
            "__ixo_perm_changed": {
                "host": "web.whatsapp.com",
                "allowed": false
            }
        });
        state.handle_event(
            &ev_revoke,
            |m, _p, _| revoke_cmds.push(m.to_string()),
            noop_notif,
        );
        assert_eq!(revoke_cmds, vec!["Target.detachFromTarget".to_string()]);
        assert!(state.sessions.is_empty());
        assert!(state.target_to_session.is_empty());
    }

    #[test]
    fn sw_interceptor_pauses_patches_before_resume_and_reinjects_on_context_created() {
        assert_eq!(
            sw_auto_attach_params()
                .get("waitForDebuggerOnStart")
                .and_then(|v| v.as_bool()),
            Some(true),
            "SW auto-attach must pause on start so showNotification is patched before push handlers run"
        );

        let mut state = SwInterceptorState::default();
        let mut cmds: Vec<(String, Option<String>, Option<i64>)> = Vec::new();
        let noop_notif: fn(&str, &str, &str) = |_, _, _| {};
        let allow_wa = |h: &str| h == "web.whatsapp.com";

        let ev_attach = json!({
            "method": "Target.attachedToTarget",
            "params": {
                "sessionId": "SW_WA",
                "waitingForDebugger": true,
                "targetInfo": {
                    "targetId": "TID_WA",
                    "type": "service_worker",
                    "url": "https://web.whatsapp.com/serviceworker.js"
                }
            }
        });
        state.handle_event_with_allow(
            &ev_attach,
            |m, p, s| {
                let cid = p.get("contextId").and_then(|v| v.as_i64());
                cmds.push((m.to_string(), s.map(|v| v.to_string()), cid));
            },
            noop_notif,
            allow_wa,
        );
        assert_eq!(
            cmds,
            vec![
                ("Runtime.enable".to_string(), Some("SW_WA".to_string()), None),
                ("Runtime.addBinding".to_string(), Some("SW_WA".to_string()), None),
                ("Runtime.evaluate".to_string(), Some("SW_WA".to_string()), None),
                ("Runtime.runIfWaitingForDebugger".to_string(), Some("SW_WA".to_string()), None),
                ("Runtime.evaluate".to_string(), Some("SW_WA".to_string()), None),
            ]
        );

        let mut ctx_cmds: Vec<(String, Option<String>, Option<i64>)> = Vec::new();
        let ev_ctx = json!({
            "method": "Runtime.executionContextCreated",
            "sessionId": "SW_WA",
            "params": { "context": { "id": 7 } }
        });
        state.handle_event_with_allow(
            &ev_ctx,
            |m, p, s| {
                let cid = p.get("contextId").and_then(|v| v.as_i64());
                ctx_cmds.push((m.to_string(), s.map(|v| v.to_string()), cid));
            },
            noop_notif,
            allow_wa,
        );
        assert_eq!(
            ctx_cmds,
            vec![("Runtime.evaluate".to_string(), Some("SW_WA".to_string()), Some(7))]
        );

        let ev_destroyed = json!({
            "method": "Target.targetDestroyed",
            "params": { "targetId": "TID_WA" }
        });
        state.handle_event_with_allow(&ev_destroyed, |_, _, _| {}, noop_notif, allow_wa);
        assert!(state.sessions.is_empty());
        assert!(state.target_to_session.is_empty());
    }

    #[test]
    fn sw_interceptor_never_detaches_non_service_worker_sessions_on_shared_pipe() {
        let mut state = SwInterceptorState::default();
        let mut cmds: Vec<(String, Option<String>)> = Vec::new();
        let noop_notif: fn(&str, &str, &str) = |_, _, _| {};

        for (kind, sid, tid, url) in [
            ("page", "DEVTOOLS_PAGE_SID", "PAGE_1", "https://www.youtube.com/watch?v=abc"),
            ("iframe", "IFRAME_SID", "IFRAME_1", "https://accounts.google.com/o/oauth2"),
            ("worker", "WORKER_SID", "WORKER_1", "https://www.youtube.com/worker.js"),
            ("shared_worker", "SWK_SID", "SWK_1", "https://web.whatsapp.com/shared.js"),
        ] {
            let ev = json!({
                "method": "Target.attachedToTarget",
                "params": {
                    "sessionId": sid,
                    "waitingForDebugger": false,
                    "targetInfo": {
                        "targetId": tid,
                        "type": kind,
                        "url": url
                    }
                }
            });
            state.handle_event_with_allow(
                &ev,
                |m, _p, s| cmds.push((m.to_string(), s.map(|v| v.to_string()))),
                noop_notif,
                |_| false,
            );
        }

        assert!(
            cmds.is_empty(),
            "SwInterceptorState must NEVER detach page/iframe/worker sessions on the shared CDP pipe; got {cmds:?}"
        );
        assert!(state.sessions.is_empty());
        assert!(state.target_to_session.is_empty());
    }
}

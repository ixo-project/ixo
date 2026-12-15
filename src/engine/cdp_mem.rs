use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;

const POLL_INTERVAL: Duration = Duration::from_secs(5);
const IO_TIMEOUT: Duration = Duration::from_millis(1500);
const MAX_FRAME_BYTES: u64 = 1 << 20;
const MAX_MESSAGES_PER_CALL: usize = 24;

static HEAP_BY_URL: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();

fn heap_map() -> &'static Mutex<HashMap<String, u64>> {
    HEAP_BY_URL.get_or_init(|| Mutex::new(HashMap::new()))
}

fn normalize(url: &str) -> String {
    url.split('#')
        .next()
        .unwrap_or(url)
        .trim_end_matches('/')
        .to_string()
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

fn connect(port: u16) -> io::Result<TcpStream> {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let stream = TcpStream::connect_timeout(&addr, IO_TIMEOUT)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    Ok(stream)
}

fn http_get(port: u16, path: &str) -> io::Result<String> {
    let mut stream = connect(port)?;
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

fn ws_open(port: u16, path: &str) -> io::Result<TcpStream> {
    let mut stream = connect(port)?;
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

fn call(stream: &mut TcpStream, id: u32, method: &str) -> io::Result<serde_json::Value> {
    ws_send(stream, &format!("{{\"id\":{id},\"method\":\"{method}\"}}"))?;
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

fn page_heap_bytes(port: u16, ws_path: &str) -> io::Result<u64> {
    let mut stream = ws_open(port, ws_path)?;
    call(&mut stream, 1, "Performance.enable")?;
    let reply = call(&mut stream, 2, "Performance.getMetrics")?;
    let metrics = reply
        .pointer("/result/metrics")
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

fn poll_once(port: u16) -> io::Result<HashMap<String, u64>> {
    let listing = http_get(port, "/json")?;
    let targets: serde_json::Value =
        serde_json::from_str(&listing).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    let mut totals: HashMap<String, u64> = HashMap::new();
    for target in targets.as_array().into_iter().flatten() {
        if target.get("type").and_then(|v| v.as_str()) != Some("page") {
            continue;
        }
        let url = target.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            continue;
        }
        let Some(ws_url) = target.get("webSocketDebuggerUrl").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(ws_path) = ws_url
            .split_once("://")
            .and_then(|(_, rest)| rest.find('/').map(|i| &rest[i..]))
        else {
            continue;
        };
        if let Ok(bytes) = page_heap_bytes(port, ws_path) {
            *totals.entry(normalize(url)).or_insert(0) += bytes;
        }
    }
    Ok(totals)
}

pub fn start_poller(port: u16) {
    if port == 0 {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("shoclaw-cdp-mem".to_string())
        .spawn(move || loop {
            std::thread::sleep(POLL_INTERVAL);
            if let Ok(totals) = poll_once(port) {
                if let Ok(mut map) = heap_map().lock() {
                    *map = totals;
                }
            }
        });
}

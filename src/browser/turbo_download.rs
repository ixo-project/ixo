//! Ixo Turbo Downloader — pure-Rust multi-segment HTTP Range parallel downloader.
//!
//! Splits eligible HTTP/HTTPS downloads (>= 2 MB with `Accept-Ranges: bytes`) into
//! 4–16 concurrent connections writing directly to file offsets (no large RAM buffers,
//! no post-download merge pass), with true Pause/Resume and automatic CEF fallback.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::engine::EngineEvent;
use crate::storage::{DownloadEntry, DownloadStatus};

/// Minimum file size (512 KB) before activating multi-segment parallel download.
pub const TURBO_MIN_BYTES: u64 = 512 * 1024;
/// Minimum chunk size per segment (256 KB) to avoid excessive TCP overhead on small files.
const MIN_SEGMENT_BYTES: u64 = 256 * 1024;
/// Streaming I/O buffer size per worker thread (64 KB).
const IO_BUF_BYTES: usize = 64 * 1024;
/// Maximum automatic retries per segment on transient network interruption.
const MAX_SEGMENT_RETRIES: usize = 3;

const TURBO_USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36";

static TURBO_ENABLED: AtomicBool = AtomicBool::new(true);
static TURBO_SEGMENTS: AtomicU8 = AtomicU8::new(8);
static DIRECT_DL_ID: AtomicU64 = AtomicU64::new(0);

fn next_direct_dl_id() -> u64 {
    let cur = DIRECT_DL_ID.load(Ordering::Relaxed);
    if cur == 0 {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(1_000_000)
            .saturating_mul(100);
        let _ = DIRECT_DL_ID.compare_exchange(0, seed, Ordering::SeqCst, Ordering::Relaxed);
    }
    DIRECT_DL_ID.fetch_add(1, Ordering::Relaxed)
}

struct SingleStreamCtrl {
    paused: AtomicBool,
    canceled: AtomicBool,
}

fn single_stream_map() -> &'static Mutex<HashMap<u64, Arc<SingleStreamCtrl>>> {
    static MAP: OnceLock<Mutex<HashMap<u64, Arc<SingleStreamCtrl>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn filename_from_url(url: &str) -> String {
    let without_query = url.split('?').next().unwrap_or(url);
    let without_frag = without_query.split('#').next().unwrap_or(without_query);
    let seg = without_frag.rsplit('/').next().unwrap_or("");
    let decoded = percent_encoding::percent_decode_str(seg)
        .decode_utf8_lossy()
        .trim()
        .to_string();
    if decoded.is_empty() || decoded == "." || decoded == ".." {
        "download.bin".to_string()
    } else {
        decoded.replace(['/', '\\', '\0'], "_")
    }
}

/// Starts or retries a direct HTTP/HTTPS download from the UI (e.g. Retry button on
/// `ixo://downloads`), using multi-segment parallel mode whenever supported and falling
/// back to a single streaming connection otherwise.
pub fn start_direct_download(url: String, tx: mpsc::Sender<EngineEvent>) {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return;
    }
    let dl_id = next_direct_dl_id();
    let raw_name = filename_from_url(&url);
    let dir = crate::storage::effective_downloads_dir();
    let _ = fs::create_dir_all(&dir);
    let mut dest = dir.join(&raw_name);
    if dest.exists() {
        dest = dir.join(format!("{}_{}", dl_id % 10000, raw_name));
    }
    let final_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
        .unwrap_or(raw_name);
    let started_at = chrono::Local::now().format("%H:%M").to_string();

    let _ = std::thread::Builder::new()
        .name(format!("ixo-dl-retry-{dl_id}"))
        .spawn(move || {
            if is_turbo_enabled() {
                if let Some(probe) = probe_range_support(&url, "", "", 0) {
                    if start_turbo_download(
                        dl_id,
                        final_name.clone(),
                        url.clone(),
                        probe.resolved_url,
                        String::new(),
                        String::new(),
                        dest.clone(),
                        probe.total_bytes,
                        started_at.clone(),
                        tx.clone(),
                    )
                    .is_ok()
                    {
                        return;
                    }
                }
            }
            // Single-stream fallback when parallel mode is off or server lacks Range support.
            run_single_stream_download(dl_id, final_name, url, dest, started_at, tx);
        });
}

fn run_single_stream_download(
    id: u64,
    filename: String,
    url: String,
    dest_path: PathBuf,
    started_at: String,
    tx: mpsc::Sender<EngineEvent>,
) {
    let dest_str = dest_path.to_string_lossy().to_string();
    let agent = build_agent(8, 30);
    let resp = match agent.get(&url).set("User-Agent", TURBO_USER_AGENT).call() {
        Ok(r) if (200..300).contains(&r.status()) => r,
        _ => {
            let _ = tx.send(EngineEvent::DownloadUpdated(DownloadEntry {
                id,
                filename,
                url,
                destination: dest_str,
                progress: 0.0,
                received_bytes: 0,
                total_bytes: 0,
                speed_bytes_per_sec: 0,
                status: DownloadStatus::Failed,
                started_at,
                is_turbo: false,
                turbo_segments: 0,
                segment_progress: Vec::new(),
            }));
            return;
        }
    };
    let total_bytes = resp
        .header("content-length")
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let part_path = PathBuf::from(format!("{}.ixopart", dest_str));
    let Ok(mut file) = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&part_path)
    else {
        return;
    };
    let ctrl = Arc::new(SingleStreamCtrl {
        paused: AtomicBool::new(false),
        canceled: AtomicBool::new(false),
    });
    if let Ok(mut m) = single_stream_map().lock() {
        m.insert(id, ctrl.clone());
    }
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; IO_BUF_BYTES];
    let mut received = 0u64;
    let mut last_tick = Instant::now();
    let mut last_bytes = 0u64;

    loop {
        if ctrl.canceled.load(Ordering::Acquire) {
            drop(file);
            let _ = fs::remove_file(&part_path);
            if let Ok(mut m) = single_stream_map().lock() {
                m.remove(&id);
            }
            let _ = tx.send(EngineEvent::DownloadUpdated(DownloadEntry {
                id,
                filename,
                url,
                destination: dest_str,
                progress: 0.0,
                received_bytes: received,
                total_bytes,
                speed_bytes_per_sec: 0,
                status: DownloadStatus::Canceled,
                started_at,
                is_turbo: false,
                turbo_segments: 0,
                segment_progress: Vec::new(),
            }));
            return;
        }
        while ctrl.paused.load(Ordering::Acquire) && !ctrl.canceled.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(120));
        }
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if file.write_all(&buf[..n]).is_err() {
                    let _ = fs::remove_file(&part_path);
                    let _ = tx.send(EngineEvent::DownloadUpdated(DownloadEntry {
                        id,
                        filename,
                        url,
                        destination: dest_str,
                        progress: 0.0,
                        received_bytes: received,
                        total_bytes,
                        speed_bytes_per_sec: 0,
                        status: DownloadStatus::Failed,
                        started_at,
                        is_turbo: false,
                        turbo_segments: 0,
                        segment_progress: Vec::new(),
                    }));
                    return;
                }
                received += n as u64;
                if last_tick.elapsed() >= Duration::from_millis(160) {
                    let dt = last_tick.elapsed().as_secs_f64().max(0.05);
                    let speed = ((received - last_bytes) as f64 / dt) as u64;
                    let progress = if total_bytes > 0 {
                        (received as f64 / total_bytes as f64).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let _ = tx.send(EngineEvent::DownloadUpdated(DownloadEntry {
                        id,
                        filename: filename.clone(),
                        url: url.clone(),
                        destination: dest_str.clone(),
                        progress,
                        received_bytes: received,
                        total_bytes,
                        speed_bytes_per_sec: speed,
                        status: DownloadStatus::InProgress,
                        started_at: started_at.clone(),
                        is_turbo: false,
                        turbo_segments: 0,
                        segment_progress: Vec::new(),
                    }));
                    last_tick = Instant::now();
                    last_bytes = received;
                }
            }
            Err(_) => {
                let _ = fs::remove_file(&part_path);
                let _ = tx.send(EngineEvent::DownloadUpdated(DownloadEntry {
                    id,
                    filename,
                    url,
                    destination: dest_str,
                    progress: 0.0,
                    received_bytes: received,
                    total_bytes,
                    speed_bytes_per_sec: 0,
                    status: DownloadStatus::Failed,
                    started_at,
                    is_turbo: false,
                    turbo_segments: 0,
                    segment_progress: Vec::new(),
                }));
                return;
            }
        }
    }
    drop(file);
    if let Ok(mut m) = single_stream_map().lock() {
        m.remove(&id);
    }
    let ok = fs::rename(&part_path, &dest_path).is_ok()
        || (fs::copy(&part_path, &dest_path).is_ok() && fs::remove_file(&part_path).is_ok());
    let _ = tx.send(EngineEvent::DownloadUpdated(DownloadEntry {
        id,
        filename,
        url,
        destination: dest_str,
        progress: if ok { 1.0 } else { 0.0 },
        received_bytes: received,
        total_bytes: total_bytes.max(received),
        speed_bytes_per_sec: 0,
        status: if ok {
            DownloadStatus::Completed
        } else {
            DownloadStatus::Failed
        },
        started_at,
        is_turbo: false,
        turbo_segments: 0,
        segment_progress: Vec::new(),
    }));
}

pub fn set_turbo_config(enabled: bool, segments: u8) {
    TURBO_ENABLED.store(enabled, Ordering::Relaxed);
    let clamped = match segments {
        0..=4 => 4,
        5..=12 => 8,
        _ => 16,
    };
    TURBO_SEGMENTS.store(clamped, Ordering::Relaxed);
}

pub fn is_turbo_enabled() -> bool {
    TURBO_ENABLED.load(Ordering::Relaxed)
}

pub fn turbo_segment_count() -> u8 {
    TURBO_SEGMENTS.load(Ordering::Relaxed).clamp(2, 16)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeResult {
    pub resolved_url: String,
    pub total_bytes: u64,
}

/// Parses an HTTP `Content-Range` header (e.g. `bytes 0-0/104857600`) to extract total bytes.
pub fn parse_content_range_total(header: &str) -> Option<u64> {
    let trimmed = header.trim();
    let (_, total_part) = trimmed.rsplit_once('/')?;
    let total_str = total_part.trim();
    if total_str == "*" {
        return None;
    }
    total_str.parse::<u64>().ok().filter(|&n| n > 0)
}

/// Partitions `[0, total_bytes - 1]` into inclusive `(start, end)` segment byte ranges.
pub fn compute_segments(total_bytes: u64, requested_segments: u8) -> Vec<(u64, u64)> {
    if total_bytes == 0 {
        return Vec::new();
    }
    let max_by_size = (total_bytes / MIN_SEGMENT_BYTES).max(1) as usize;
    let count = (requested_segments.clamp(2, 16) as usize).min(max_by_size).max(1);
    let base = total_bytes / (count as u64);
    let rem = total_bytes % (count as u64);
    let mut out = Vec::with_capacity(count);
    let mut offset = 0u64;
    for i in 0..count {
        let len = base + if (i as u64) < rem { 1 } else { 0 };
        if len == 0 {
            continue;
        }
        let end = offset + len - 1;
        out.push((offset, end));
        offset = end + 1;
    }
    out
}

fn build_agent(connect_secs: u64, read_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(connect_secs))
        .timeout_read(Duration::from_secs(read_secs))
        .redirects(10)
        .build()
}

/// Probes `url` with a lightweight `GET Range: bytes=0-0` (falling back to `HEAD`) to verify
/// byte-range support, resolve redirects to the final CDN URL, and determine exact `total_bytes`.
pub fn probe_range_support(
    url: &str,
    cookies: &str,
    referer: &str,
    hint_total_bytes: u64,
) -> Option<ProbeResult> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return None;
    }
    let agent = build_agent(8, 12);
    let mut req = agent
        .get(url)
        .set("Range", "bytes=0-0")
        .set("User-Agent", TURBO_USER_AGENT);
    if !cookies.is_empty() {
        req = req.set("Cookie", cookies);
    }
    if !referer.is_empty() {
        req = req.set("Referer", referer);
    }
    if let Ok(resp) = req.call() {
        let resolved_url = resp.get_url().to_string();
        if resp.status() == 206 {
            let total_bytes = resp
                .header("content-range")
                .and_then(parse_content_range_total)
                .or_else(|| (hint_total_bytes >= TURBO_MIN_BYTES).then_some(hint_total_bytes))?;
            if total_bytes >= TURBO_MIN_BYTES {
                return Some(ProbeResult {
                    resolved_url,
                    total_bytes,
                });
            }
            return None;
        }
        if resp.status() == 200 {
            let is_html = resp
                .header("content-type")
                .map(|v| v.to_ascii_lowercase().contains("text/html"))
                .unwrap_or(false);
            let accepts_bytes = resp
                .header("accept-ranges")
                .map(|v| v.to_ascii_lowercase().contains("bytes"))
                .unwrap_or(false);
            let total_bytes = resp
                .header("content-length")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(hint_total_bytes);
            if !is_html && accepts_bytes && total_bytes >= TURBO_MIN_BYTES {
                return Some(ProbeResult {
                    resolved_url,
                    total_bytes,
                });
            }
        }
    }

    // Fallback: some CDNs reject `Range: bytes=0-0` with 416/405 but advertise
    // `Accept-Ranges: bytes` + `Content-Length` cleanly on `HEAD`.
    let mut head_req = agent.head(url).set("User-Agent", TURBO_USER_AGENT);
    if !cookies.is_empty() {
        head_req = head_req.set("Cookie", cookies);
    }
    if !referer.is_empty() {
        head_req = head_req.set("Referer", referer);
    }
    let head_resp = head_req.call().ok()?;
    if !(200..300).contains(&head_resp.status()) {
        return None;
    }
    let is_html = head_resp
        .header("content-type")
        .map(|v| v.to_ascii_lowercase().contains("text/html"))
        .unwrap_or(false);
    let accepts_bytes = head_resp
        .header("accept-ranges")
        .map(|v| v.to_ascii_lowercase().contains("bytes"))
        .unwrap_or(false);
    let total_bytes = head_resp
        .header("content-length")
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(hint_total_bytes);
    if is_html || !accepts_bytes || total_bytes < TURBO_MIN_BYTES {
        return None;
    }
    Some(ProbeResult {
        resolved_url: head_resp.get_url().to_string(),
        total_bytes,
    })
}

struct TurboJob {
    id: u64,
    filename: String,
    original_url: String,
    resolved_url: String,
    cookies: String,
    referer: String,
    dest_path: PathBuf,
    part_path: PathBuf,
    total_bytes: u64,
    started_at: String,
    segments: Vec<(u64, u64)>,
    segment_done: Vec<AtomicU64>,
    paused: AtomicBool,
    canceled: AtomicBool,
    running: AtomicBool,
}

impl TurboJob {
    fn total_received(&self) -> u64 {
        self.segment_done
            .iter()
            .map(|a| a.load(Ordering::Relaxed))
            .sum()
    }

    fn segment_fractions(&self) -> Vec<f32> {
        self.segments
            .iter()
            .zip(self.segment_done.iter())
            .map(|(&(start, end), done)| {
                let len = (end - start + 1).max(1) as f64;
                let got = done.load(Ordering::Relaxed) as f64;
                (got / len).clamp(0.0, 1.0) as f32
            })
            .collect()
    }

    fn make_entry(&self, status: DownloadStatus, speed_bps: u64) -> DownloadEntry {
        let received = self.total_received().min(self.total_bytes);
        let progress = if status == DownloadStatus::Completed {
            1.0
        } else if self.total_bytes > 0 {
            (received as f64 / self.total_bytes as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        DownloadEntry {
            id: self.id,
            filename: self.filename.clone(),
            url: self.original_url.clone(),
            destination: self.dest_path.to_string_lossy().to_string(),
            progress,
            received_bytes: received,
            total_bytes: self.total_bytes,
            speed_bytes_per_sec: if status == DownloadStatus::InProgress {
                speed_bps
            } else {
                0
            },
            status,
            started_at: self.started_at.clone(),
            is_turbo: true,
            turbo_segments: self.segments.len() as u8,
            segment_progress: self.segment_fractions(),
        }
    }
}

fn jobs_map() -> &'static Mutex<HashMap<u64, Arc<TurboJob>>> {
    static MAP: OnceLock<Mutex<HashMap<u64, Arc<TurboJob>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn is_turbo_job(id: u64) -> bool {
    jobs_map()
        .lock()
        .map(|m| m.contains_key(&id))
        .unwrap_or(false)
}

pub fn pause_turbo_download(id: u64) -> bool {
    if let Ok(m) = jobs_map().lock() {
        if let Some(job) = m.get(&id) {
            job.paused.store(true, Ordering::Release);
            return true;
        }
    }
    if let Ok(m) = single_stream_map().lock() {
        if let Some(ctrl) = m.get(&id) {
            ctrl.paused.store(true, Ordering::Release);
            return true;
        }
    }
    false
}

pub fn cancel_turbo_download(id: u64, tx: Option<mpsc::Sender<EngineEvent>>) -> bool {
    let mut paused_entry: Option<DownloadEntry> = None;
    let mut found = false;
    if let Ok(mut m) = jobs_map().lock() {
        if let Some(job) = m.get(&id).cloned() {
            found = true;
            job.canceled.store(true, Ordering::Release);
            job.paused.store(false, Ordering::Release);
            // If the job was paused (no active coordinator thread), clean up & emit Canceled now.
            if !job.running.load(Ordering::Acquire) {
                let _ = fs::remove_file(&job.part_path);
                m.remove(&id);
                paused_entry = Some(job.make_entry(DownloadStatus::Canceled, 0));
            }
        }
    }
    if let (Some(entry), Some(sender)) = (paused_entry, tx) {
        let _ = sender.send(EngineEvent::DownloadUpdated(entry));
    }
    if found {
        return true;
    }
    if let Ok(m) = single_stream_map().lock() {
        if let Some(ctrl) = m.get(&id) {
            ctrl.canceled.store(true, Ordering::Release);
            ctrl.paused.store(false, Ordering::Release);
            return true;
        }
    }
    false
}

pub fn resume_turbo_download(id: u64, tx: mpsc::Sender<EngineEvent>) -> bool {
    let job = match jobs_map().lock() {
        Ok(m) => m.get(&id).cloned(),
        Err(_) => None,
    };
    if let Some(job) = job {
        if job.canceled.load(Ordering::Acquire) {
            return false;
        }
        if job.running.swap(true, Ordering::AcqRel) {
            return true;
        }
        job.paused.store(false, Ordering::Release);
        spawn_job_coordinator(job, tx);
        return true;
    }
    if let Ok(m) = single_stream_map().lock() {
        if let Some(ctrl) = m.get(&id) {
            ctrl.paused.store(false, Ordering::Release);
            return true;
        }
    }
    false
}

/// Starts a new multi-segment parallel download and streams progress via `tx`.
pub fn start_turbo_download(
    id: u64,
    filename: String,
    original_url: String,
    resolved_url: String,
    cookies: String,
    referer: String,
    dest_path: PathBuf,
    total_bytes: u64,
    started_at: String,
    tx: mpsc::Sender<EngineEvent>,
) -> Result<(), String> {
    if let Some(parent) = dest_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let part_path = PathBuf::from(format!("{}.ixopart", dest_path.to_string_lossy()));
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&part_path)
        .map_err(|e| format!("create part file failed: {e}"))?;
    file.set_len(total_bytes)
        .map_err(|e| format!("preallocate failed: {e}"))?;
    drop(file);

    let concurrent_running = jobs_map()
        .lock()
        .map(|m| m.values().filter(|j| j.running.load(Ordering::Relaxed)).count())
        .unwrap_or(0);
    // Cap segments per job when downloading multiple files simultaneously so servers don't
    // throttle per-IP connections and stall the first download.
    let effective_segs = if concurrent_running >= 1 {
        turbo_segment_count().min(4)
    } else {
        turbo_segment_count()
    };
    let segments = compute_segments(total_bytes, effective_segs);
    let segment_done = (0..segments.len()).map(|_| AtomicU64::new(0)).collect();
    let job = Arc::new(TurboJob {
        id,
        filename,
        original_url,
        resolved_url,
        cookies,
        referer,
        dest_path,
        part_path,
        total_bytes,
        started_at,
        segments,
        segment_done,
        paused: AtomicBool::new(false),
        canceled: AtomicBool::new(false),
        running: AtomicBool::new(true),
    });

    if let Ok(mut m) = jobs_map().lock() {
        m.insert(id, job.clone());
    }
    let _ = tx.send(EngineEvent::DownloadUpdated(
        job.make_entry(DownloadStatus::InProgress, 0),
    ));
    spawn_job_coordinator(job, tx);
    Ok(())
}

fn spawn_job_coordinator(job: Arc<TurboJob>, tx: mpsc::Sender<EngineEvent>) {
    let _ = std::thread::Builder::new()
        .name(format!("ixo-turbo-coord-{}", job.id))
        .spawn(move || {
            let any_failed = Arc::new(AtomicBool::new(false));
            let active_workers = Arc::new(AtomicU64::new(0));
            let mut handles = Vec::with_capacity(job.segments.len());

            for (idx, &(start, end)) in job.segments.iter().enumerate() {
                let seg_len = end - start + 1;
                if job.segment_done[idx].load(Ordering::Relaxed) >= seg_len {
                    continue;
                }
                active_workers.fetch_add(1, Ordering::AcqRel);
                let job_c = job.clone();
                let fail_c = any_failed.clone();
                let workers_c = active_workers.clone();
                let handle = std::thread::Builder::new()
                    .name(format!("ixo-turbo-{}-s{}", job.id, idx))
                    .spawn(move || {
                        let ok = run_segment_worker(&job_c, idx, start, end);
                        if !ok
                            && !job_c.paused.load(Ordering::Acquire)
                            && !job_c.canceled.load(Ordering::Acquire)
                        {
                            fail_c.store(true, Ordering::Release);
                        }
                        workers_c.fetch_sub(1, Ordering::AcqRel);
                    });
                if let Ok(h) = handle {
                    handles.push(h);
                } else {
                    active_workers.fetch_sub(1, Ordering::AcqRel);
                    any_failed.store(true, Ordering::Release);
                }
            }

            let mut last_tick = Instant::now();
            let mut last_bytes = job.total_received();
            let mut smoothed_speed: f64 = 0.0;

            while active_workers.load(Ordering::Acquire) > 0 {
                std::thread::sleep(Duration::from_millis(160));
                let now = Instant::now();
                let dt = now.duration_since(last_tick).as_secs_f64().max(0.05);
                let cur = job.total_received();
                let delta = cur.saturating_sub(last_bytes) as f64;
                let inst_speed = delta / dt;
                smoothed_speed = if smoothed_speed <= 0.1 {
                    inst_speed
                } else {
                    smoothed_speed * 0.55 + inst_speed * 0.45
                };
                last_tick = now;
                last_bytes = cur;

                if !job.paused.load(Ordering::Acquire) && !job.canceled.load(Ordering::Acquire) {
                    let _ = tx.send(EngineEvent::DownloadUpdated(
                        job.make_entry(DownloadStatus::InProgress, smoothed_speed as u64),
                    ));
                }
            }

            for h in handles {
                let _ = h.join();
            }
            job.running.store(false, Ordering::Release);

            if job.canceled.load(Ordering::Acquire) {
                let _ = fs::remove_file(&job.part_path);
                if let Ok(mut m) = jobs_map().lock() {
                    m.remove(&job.id);
                }
                let _ = tx.send(EngineEvent::DownloadUpdated(
                    job.make_entry(DownloadStatus::Canceled, 0),
                ));
            } else if job.paused.load(Ordering::Acquire) {
                let _ = tx.send(EngineEvent::DownloadUpdated(
                    job.make_entry(DownloadStatus::Paused, 0),
                ));
            } else if any_failed.load(Ordering::Acquire) || job.total_received() < job.total_bytes {
                let _ = tx.send(EngineEvent::DownloadUpdated(
                    job.make_entry(DownloadStatus::Failed, 0),
                ));
            } else {
                // Atomically finalize the completed file.
                let rename_ok = fs::rename(&job.part_path, &job.dest_path).is_ok()
                    || (fs::copy(&job.part_path, &job.dest_path).is_ok()
                        && fs::remove_file(&job.part_path).is_ok());
                if let Ok(mut m) = jobs_map().lock() {
                    m.remove(&job.id);
                }
                let final_status = if rename_ok {
                    DownloadStatus::Completed
                } else {
                    DownloadStatus::Failed
                };
                let _ = tx.send(EngineEvent::DownloadUpdated(
                    job.make_entry(final_status, 0),
                ));
            }
        });
}

fn run_segment_worker(job: &TurboJob, idx: usize, start: u64, end: u64) -> bool {
    let seg_len = end - start + 1;
    let Ok(mut file) = OpenOptions::new().write(true).open(&job.part_path) else {
        return false;
    };
    let agent = build_agent(8, 15);
    let mut buf = vec![0u8; IO_BUF_BYTES];

    for attempt in 0..=MAX_SEGMENT_RETRIES {
        if job.paused.load(Ordering::Acquire) || job.canceled.load(Ordering::Acquire) {
            return true;
        }
        let done = job.segment_done[idx].load(Ordering::Relaxed);
        if done >= seg_len {
            return true;
        }
        let cur_start = start + done;
        if file.seek(SeekFrom::Start(cur_start)).is_err() {
            return false;
        }
        let range_hdr = format!("bytes={cur_start}-{end}");
        let mut req = agent
            .get(&job.resolved_url)
            .set("Range", &range_hdr)
            .set("User-Agent", TURBO_USER_AGENT);
        if !job.cookies.is_empty() {
            req = req.set("Cookie", &job.cookies);
        }
        if !job.referer.is_empty() {
            req = req.set("Referer", &job.referer);
        }
        let resp = match req.call() {
            Ok(r) if r.status() == 206 || (r.status() == 200 && cur_start == 0) => r,
            _ => {
                if attempt < MAX_SEGMENT_RETRIES {
                    std::thread::sleep(Duration::from_millis(400 * (attempt as u64 + 1)));
                    continue;
                }
                return false;
            }
        };
        let mut reader = resp.into_reader();
        let mut err_hit = false;
        loop {
            if job.paused.load(Ordering::Acquire) || job.canceled.load(Ordering::Acquire) {
                return true;
            }
            let remaining = seg_len.saturating_sub(job.segment_done[idx].load(Ordering::Relaxed));
            if remaining == 0 {
                return true;
            }
            let to_read = (remaining as usize).min(buf.len());
            match reader.read(&mut buf[..to_read]) {
                Ok(0) => break,
                Ok(n) => {
                    if file.write_all(&buf[..n]).is_err() {
                        return false;
                    }
                    job.segment_done[idx].fetch_add(n as u64, Ordering::Relaxed);
                }
                Err(_) => {
                    err_hit = true;
                    break;
                }
            }
        }
        if job.segment_done[idx].load(Ordering::Relaxed) >= seg_len {
            return true;
        }
        if !err_hit && attempt >= MAX_SEGMENT_RETRIES {
            return false;
        }
        if attempt < MAX_SEGMENT_RETRIES {
            std::thread::sleep(Duration::from_millis(400 * (attempt as u64 + 1)));
        }
    }
    job.segment_done[idx].load(Ordering::Relaxed) >= seg_len
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_content_range_total() {
        assert_eq!(parse_content_range_total("bytes 0-0/10485760"), Some(10_485_760));
        assert_eq!(parse_content_range_total("bytes 0-1023/2048"), Some(2048));
        assert_eq!(parse_content_range_total("bytes 0-0/*"), None);
        assert_eq!(parse_content_range_total("invalid"), None);
    }

    #[test]
    fn test_compute_segments_even_and_odd() {
        let segs = compute_segments(16 * 1024 * 1024, 8);
        assert_eq!(segs.len(), 8);
        assert_eq!(segs.first().unwrap().0, 0);
        assert_eq!(segs.last().unwrap().1, 16 * 1024 * 1024 - 1);
        for w in segs.windows(2) {
            assert_eq!(w[0].1 + 1, w[1].0);
        }

        let odd = compute_segments(10_000_003, 8);
        assert_eq!(odd.len(), 8);
        let covered: u64 = odd.iter().map(|(s, e)| e - s + 1).sum();
        assert_eq!(covered, 10_000_003);
    }

    #[test]
    fn test_compute_segments_caps_small_files() {
        // 1 MB file with 16 requested segments should cap at 4 (256 KB minimum per segment)
        let segs = compute_segments(1024 * 1024, 16);
        assert_eq!(segs.len(), 4);
        assert_eq!(segs.last().unwrap().1, 1024 * 1024 - 1);
    }

    #[test]
    fn test_turbo_config_clamping() {
        set_turbo_config(true, 16);
        assert!(is_turbo_enabled());
        assert_eq!(turbo_segment_count(), 16);
        set_turbo_config(false, 2);
        assert!(!is_turbo_enabled());
        assert_eq!(turbo_segment_count(), 4);
        set_turbo_config(true, 8);
        assert_eq!(turbo_segment_count(), 8);
    }
}

use crate::engine::EngineEvent;
use crate::ipc::NoConsole;
use crate::storage::{DownloadEntry, DownloadStatus};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoQuality {
    Best1080p,
    Standard720p,
    AudioMp3,
}

impl VideoQuality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Best1080p => "1080p MP4",
            Self::Standard720p => "720p MP4",
            Self::AudioMp3 => "Audio MP3",
        }
    }
}

static NEXT_VIDEO_DL_ID: AtomicU64 = AtomicU64::new(0);
static ACTIVE_VIDEO_CANCELS: OnceLock<Mutex<HashMap<u64, Arc<AtomicBool>>>> = OnceLock::new();

fn alloc_video_dl_id() -> u64 {
    let cur = NEXT_VIDEO_DL_ID.load(Ordering::Relaxed);
    if cur == 0 {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(900_000)
            .saturating_mul(100)
            + 75;
        let _ = NEXT_VIDEO_DL_ID.compare_exchange(0, seed, Ordering::SeqCst, Ordering::Relaxed);
    }
    NEXT_VIDEO_DL_ID.fetch_add(1, Ordering::Relaxed)
}

pub fn cancel_video_download(id: u64) -> bool {
    if let Ok(map) = ACTIVE_VIDEO_CANCELS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
    {
        if let Some(flag) = map.get(&id) {
            flag.store(true, Ordering::SeqCst);
            return true;
        }
    }
    false
}

pub fn detect_video_site(url: &str) -> Option<&'static str> {
    let trimmed = url.trim();
    let after_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let (authority, path_q) = match after_scheme.find('/') {
        Some(i) => (&after_scheme[..i], &after_scheme[i..]),
        None => (after_scheme, "/"),
    };
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or(authority)
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let path = path_q.split(['?', '#']).next().unwrap_or("/");
    let path_l = path.to_ascii_lowercase();

    if host == "youtu.be" && path.len() > 1 {
        return Some("YouTube");
    }
    if host == "youtube.com" || host.ends_with(".youtube.com") {
        if path_l == "/watch" && path_q.contains("v=") {
            return Some("YouTube");
        }
        if path_l.starts_with("/shorts/") && path.len() > "/shorts/".len() {
            return Some("YouTube");
        }
    }
    if host == "tiktok.com" || host.ends_with(".tiktok.com") {
        if path_l.contains("/video/")
            || path_l.starts_with("/t/")
            || host == "vm.tiktok.com"
            || host == "vt.tiktok.com"
        {
            return Some("TikTok");
        }
    }
    if host == "instagram.com" || host.ends_with(".instagram.com") {
        if path_l.starts_with("/reel/")
            || path_l.starts_with("/reels/")
            || path_l.starts_with("/p/")
            || path_l.starts_with("/tv/")
        {
            return Some("Instagram");
        }
    }
    if host == "x.com"
        || host == "twitter.com"
        || host.ends_with(".x.com")
        || host.ends_with(".twitter.com")
    {
        if path_l.contains("/status/") {
            return Some("X");
        }
    }
    if (host == "reddit.com" || host.ends_with(".reddit.com")) && path_l.contains("/comments/") {
        return Some("Reddit");
    }
    if host == "fb.watch" && path.len() > 1 {
        return Some("Facebook");
    }
    if (host == "facebook.com" || host.ends_with(".facebook.com"))
        && (path_l.starts_with("/reel/") || path_l.starts_with("/watch"))
    {
        return Some("Facebook");
    }
    if (host == "vimeo.com" || host == "www.vimeo.com")
        && path.trim_start_matches('/').chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        return Some("Vimeo");
    }
    if (host == "twitch.tv" || host.ends_with(".twitch.tv"))
        && (path_l.starts_with("/videos/") || host == "clips.twitch.tv")
    {
        return Some("Twitch");
    }
    None
}

fn managed_yt_dlp_path() -> PathBuf {
    let name = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    crate::storage::data_dir().join("bin").join(name)
}

fn check_yt_dlp_exec(bin: &str) -> bool {
    Command::new(bin)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .no_console()
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn find_yt_dlp() -> Option<String> {
    let managed = managed_yt_dlp_path();
    if managed.is_file() {
        let s = managed.to_string_lossy().to_string();
        if check_yt_dlp_exec(&s) {
            return Some(s);
        }
    }
    let bin = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    check_yt_dlp_exec(bin).then(|| bin.to_string())
}

pub fn install_yt_dlp_managed() -> Result<(), String> {
    let url = if cfg!(target_os = "windows") {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos"
    } else {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux"
    };
    let dest = managed_yt_dlp_path();
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating bin directory: {e}"))?;
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .timeout_read(std::time::Duration::from_secs(120))
        .build();
    let resp = agent
        .get(url)
        .set("User-Agent", "Ixo-Browser")
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    let tmp = dest.with_extension("tmp");
    let mut file = std::fs::File::create(&tmp)
        .map_err(|e| format!("Failed creating temp file: {e}"))?;
    std::io::copy(&mut resp.into_reader(), &mut file)
        .map_err(|e| format!("Failed writing yt-dlp binary: {e}"))?;
    drop(file);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Failed setting executable permission: {e}"))?;
    }
    std::fs::rename(&tmp, &dest)
        .map_err(|e| format!("Failed finalizing yt-dlp binary: {e}"))?;
    let dest_str = dest.to_string_lossy().to_string();
    if !check_yt_dlp_exec(&dest_str) {
        let _ = std::fs::remove_file(&dest);
        return Err("Downloaded yt-dlp could not run on this system.".to_string());
    }
    Ok(())
}

pub fn install_hint() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "winget install yt-dlp.yt-dlp"
    }
    #[cfg(target_os = "macos")]
    {
        "brew install yt-dlp"
    }
    #[cfg(target_os = "linux")]
    {
        let has = |bin: &str| {
            Command::new("sh")
                .args(["-c", &format!("command -v {bin} >/dev/null 2>&1")])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        if has("pacman") {
            "sudo pacman -S yt-dlp"
        } else if has("apt-get") {
            "sudo apt install yt-dlp"
        } else if has("dnf") {
            "sudo dnf install yt-dlp"
        } else if has("zypper") {
            "sudo zypper install yt-dlp"
        } else {
            "pipx install yt-dlp"
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        "pipx install yt-dlp"
    }
}

pub fn parse_yt_dlp_progress(line: &str) -> Option<(f64, u64, u64, u64)> {
    let payload = line.trim().strip_prefix("__IXO_VPROG__:")?;
    let mut parts = payload.split('|');
    let parse_num = |s: Option<&str>| -> u64 {
        s.and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v as u64)
            .unwrap_or(0)
    };
    let received = parse_num(parts.next());
    let total_exact = parse_num(parts.next());
    let total_est = parse_num(parts.next());
    let speed = parse_num(parts.next());
    let total = if total_exact > 0 { total_exact } else { total_est };
    let progress = if total > 0 {
        (received as f64 / total as f64).clamp(0.0, 0.99)
    } else {
        0.0
    };
    Some((progress, received, total, speed))
}

pub fn start_video_download(
    url: String,
    site: &'static str,
    quality: VideoQuality,
    dest_dir: PathBuf,
    tx: mpsc::Sender<EngineEvent>,
) -> Result<u64, String> {
    let bin = find_yt_dlp()
        .ok_or_else(|| format!("yt-dlp not installed. Run: {}", install_hint()))?;
    let _ = std::fs::create_dir_all(&dest_dir);
    let dl_id = alloc_video_dl_id();
    let started_at = chrono::Local::now().format("%H:%M").to_string();
    let initial_name = format!("{site} ({})", quality.label());
    let cancel_flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut map) = ACTIVE_VIDEO_CANCELS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
    {
        map.insert(dl_id, Arc::clone(&cancel_flag));
    }

    let _ = tx.send(EngineEvent::DownloadUpdated(DownloadEntry {
        id: dl_id,
        filename: initial_name.clone(),
        url: url.clone(),
        destination: dest_dir.to_string_lossy().to_string(),
        progress: 0.0,
        received_bytes: 0,
        total_bytes: 0,
        speed_bytes_per_sec: 0,
        status: DownloadStatus::InProgress,
        started_at: started_at.clone(),
        is_turbo: false,
        turbo_segments: 0,
        segment_progress: Vec::new(),
    }));

    std::thread::Builder::new()
        .name(format!("ixo-ytdlp-{dl_id}"))
        .spawn(move || {
            let output_tpl = dest_dir
                .join("%(title).80s [%(id)s].%(ext)s")
                .to_string_lossy()
                .to_string();
            let mut cmd = Command::new(&bin);
            cmd.args([
                "--newline",
                "--no-playlist",
                "--no-warnings",
                "--progress-template",
                "download:__IXO_VPROG__:%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s",
                "--print",
                "after_move:__IXO_VFILE__:%(filepath)s",
                "-o",
                &output_tpl,
            ]);
            match quality {
                VideoQuality::Best1080p => {
                    cmd.args([
                        "-f",
                        "bv*[height<=1080][ext=mp4]+ba[ext=m4a]/b[height<=1080][ext=mp4]/bv*[height<=1080]+ba/b",
                        "--merge-output-format",
                        "mp4",
                    ]);
                }
                VideoQuality::Standard720p => {
                    cmd.args([
                        "-f",
                        "bv*[height<=720][ext=mp4]+ba[ext=m4a]/b[height<=720][ext=mp4]/bv*[height<=720]+ba/b",
                        "--merge-output-format",
                        "mp4",
                    ]);
                }
                VideoQuality::AudioMp3 => {
                    cmd.args(["-x", "--audio-format", "mp3"]);
                }
            }
            cmd.arg(&url)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .no_console();

            let mut final_filename = initial_name;
            let mut final_dest = dest_dir.to_string_lossy().to_string();
            let mut last_received = 0u64;
            let mut last_total = 0u64;
            let mut status = DownloadStatus::Failed;

            if let Ok(mut child) = cmd.spawn() {
                if let Some(stdout) = child.stdout.take() {
                    let reader = BufReader::new(stdout);
                    for line in reader.lines().map_while(Result::ok) {
                        if cancel_flag.load(Ordering::SeqCst) {
                            let _ = child.kill();
                            status = DownloadStatus::Canceled;
                            break;
                        }
                        if let Some(path_str) = line.trim().strip_prefix("__IXO_VFILE__:") {
                            let p = PathBuf::from(path_str.trim());
                            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                                final_filename = name.to_string();
                            }
                            final_dest = p.to_string_lossy().to_string();
                        } else if let Some((prog, recv, tot, spd)) = parse_yt_dlp_progress(&line) {
                            last_received = recv;
                            last_total = tot;
                            let _ = tx.send(EngineEvent::DownloadUpdated(DownloadEntry {
                                id: dl_id,
                                filename: final_filename.clone(),
                                url: url.clone(),
                                destination: final_dest.clone(),
                                progress: prog,
                                received_bytes: recv,
                                total_bytes: tot,
                                speed_bytes_per_sec: spd,
                                status: DownloadStatus::InProgress,
                                started_at: started_at.clone(),
                                is_turbo: false,
                                turbo_segments: 0,
                                segment_progress: Vec::new(),
                            }));
                        }
                    }
                }
                let exit_ok = child.wait().map(|s| s.success()).unwrap_or(false);
                if status != DownloadStatus::Canceled {
                    status = if exit_ok {
                        DownloadStatus::Completed
                    } else {
                        DownloadStatus::Failed
                    };
                }
            }

            if let Ok(mut map) = ACTIVE_VIDEO_CANCELS
                .get_or_init(|| Mutex::new(HashMap::new()))
                .lock()
            {
                map.remove(&dl_id);
            }

            let final_size = std::fs::metadata(&final_dest)
                .map(|m| m.len())
                .unwrap_or(last_total.max(last_received));
            let _ = tx.send(EngineEvent::DownloadUpdated(DownloadEntry {
                id: dl_id,
                filename: final_filename,
                url,
                destination: final_dest,
                progress: if status == DownloadStatus::Completed { 1.0 } else { 0.0 },
                received_bytes: if status == DownloadStatus::Completed { final_size } else { last_received },
                total_bytes: if status == DownloadStatus::Completed { final_size } else { last_total },
                speed_bytes_per_sec: 0,
                status,
                started_at,
                is_turbo: false,
                turbo_segments: 0,
                segment_progress: Vec::new(),
            }));
        })
        .ok();

    Ok(dl_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_supported_video_urls_and_ignores_others() {
        assert_eq!(detect_video_site("https://www.youtube.com/watch?v=dQw4w9WgXcQ"), Some("YouTube"));
        assert_eq!(detect_video_site("https://youtube.com/shorts/abc123"), Some("YouTube"));
        assert_eq!(detect_video_site("https://youtu.be/dQw4w9WgXcQ"), Some("YouTube"));
        assert_eq!(detect_video_site("https://www.tiktok.com/@user/video/7123456789"), Some("TikTok"));
        assert_eq!(detect_video_site("https://vt.tiktok.com/ZS8abc/"), Some("TikTok"));
        assert_eq!(detect_video_site("https://www.instagram.com/reel/Cx12345/"), Some("Instagram"));
        assert_eq!(detect_video_site("https://x.com/user/status/123456"), Some("X"));
        assert_eq!(detect_video_site("https://www.youtube.com/"), None);
        assert_eq!(detect_video_site("https://github.com/ixo-project/ixo"), None);
    }

    #[test]
    fn parses_yt_dlp_progress_template_lines() {
        let (p, r, t, s) = parse_yt_dlp_progress("__IXO_VPROG__:5242880|10485760|NA|2097152.5").unwrap();
        assert!((p - 0.5).abs() < 0.01);
        assert_eq!(r, 5_242_880);
        assert_eq!(t, 10_485_760);
        assert_eq!(s, 2_097_152);

        let (p2, r2, t2, _) = parse_yt_dlp_progress("__IXO_VPROG__:1000|NA|4000|500").unwrap();
        assert!((p2 - 0.25).abs() < 0.01);
        assert_eq!(r2, 1000);
        assert_eq!(t2, 4000);
    }
}

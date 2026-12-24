use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::data_dir;
use crate::tab::{default_workspace_id, Workspace};

const DEBOUNCE_DELAY: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTab {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default = "default_workspace_id")]
    pub workspace_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionState {
    #[serde(default)]
    pub tabs: Vec<SessionTab>,
    #[serde(default)]
    pub active_index: usize,
    #[serde(default)]
    pub closed_tabs: Vec<String>,
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
    #[serde(default = "default_workspace_id")]
    pub active_workspace_id: String,
    #[serde(default)]
    pub window_width: Option<f32>,
    #[serde(default)]
    pub window_height: Option<f32>,
    #[serde(default)]
    pub window_maximized: bool,
}

impl SessionState {
    fn file_path() -> PathBuf {
        data_dir().join("session.json")
    }

    pub fn load_raw() -> Option<Self> {
        let content = fs::read_to_string(Self::file_path()).ok()?;
        serde_json::from_str::<SessionState>(&content).ok()
    }

    pub fn load() -> Option<Self> {
        let state = Self::load_raw()?;
        if state.tabs.is_empty() {
            None
        } else {
            Some(state)
        }
    }

    pub fn save_to_path_if_allowed(&self, path: &Path, is_private: bool) {
        if is_private {
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = crate::storage::atomic_write(path, json.as_bytes());
        }
    }

    pub fn save(&self) {
        self.save_to_path_if_allowed(&Self::file_path(), super::is_private_mode());
    }
}

struct DebounceInner {
    pending: Option<(u64, SessionState)>,
    deadline: Option<Instant>,
    gen: u64,
    worker_running: bool,
}

struct DebouncedSessionSaver {
    inner: Mutex<DebounceInner>,
    cv: Condvar,
    /// Guards actual disk writes and records the highest generation written so a delayed
    /// background write can never overwrite a newer synchronous flush.
    write_lock: Mutex<u64>,
    delay: Duration,
    target_path: PathBuf,
}

impl DebouncedSessionSaver {
    fn new(target_path: PathBuf, delay: Duration) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(DebounceInner {
                pending: None,
                deadline: None,
                gen: 0,
                worker_running: false,
            }),
            cv: Condvar::new(),
            write_lock: Mutex::new(0),
            delay,
            target_path,
        })
    }

    fn schedule(self: &Arc<Self>, state: SessionState, is_private: bool) {
        if is_private {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.gen = inner.gen.wrapping_add(1).max(1);
        let gen = inner.gen;
        inner.pending = Some((gen, state));
        inner.deadline = Some(Instant::now() + self.delay);
        if !inner.worker_running {
            inner.worker_running = true;
            drop(inner);
            let saver = Arc::clone(self);
            let _ = std::thread::Builder::new()
                .name("ixo-session-save".to_string())
                .spawn(move || saver.worker_loop());
        } else {
            self.cv.notify_all();
        }
    }

    fn worker_loop(self: Arc<Self>) {
        loop {
            let next = {
                let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    let Some(deadline) = inner.deadline else {
                        inner.worker_running = false;
                        return;
                    };
                    let now = Instant::now();
                    if now >= deadline {
                        inner.deadline = None;
                        break inner.pending.take();
                    }
                    let wait = deadline.saturating_duration_since(now);
                    let (guard, _) = self
                        .cv
                        .wait_timeout(inner, wait)
                        .unwrap_or_else(|e| e.into_inner());
                    inner = guard;
                }
            };

            if let Some((gen, state)) = next {
                self.write_if_newer(gen, &state, super::is_private_mode());
            }
        }
    }

    fn flush(&self, is_private: bool) {
        let pending = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.deadline = None;
            let taken = inner.pending.take();
            if inner.worker_running {
                self.cv.notify_all();
            }
            taken
        };

        if let Some((gen, state)) = pending {
            self.write_if_newer(gen, &state, is_private);
        } else {
            // Wait for any in-flight background write to finish before returning.
            let _guard = self.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        }
    }

    fn write_if_newer(&self, gen: u64, state: &SessionState, is_private: bool) {
        let mut last_written = self.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        if gen > *last_written {
            state.save_to_path_if_allowed(&self.target_path, is_private);
            *last_written = gen;
        }
    }
}

static DEBOUNCED_SAVER: OnceLock<Arc<DebouncedSessionSaver>> = OnceLock::new();

fn global_debounced_saver() -> &'static Arc<DebouncedSessionSaver> {
    DEBOUNCED_SAVER.get_or_init(|| DebouncedSessionSaver::new(SessionState::file_path(), DEBOUNCE_DELAY))
}

/// Schedules a crash-safe write of `state` to `session.json` after ~3s of idle time,
/// coalescing rapid tab/window updates into a single disk write.
pub fn schedule_debounced_save(state: SessionState) {
    if super::is_private_mode() {
        return;
    }
    global_debounced_saver().schedule(state, false);
}

/// Immediately flushes any pending debounced session write (and waits for any in-flight write)
/// before returning — call during graceful app exit.
pub fn flush_debounced_save() {
    if let Some(saver) = DEBOUNCED_SAVER.get() {
        saver.flush(super::is_private_mode());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_session_path(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "ixo_session_debounce_{}_{}_{}.json",
            tag,
            std::process::id(),
            nanos
        ))
    }

    fn sample_state(url: &str) -> SessionState {
        SessionState {
            tabs: vec![SessionTab {
                url: url.to_string(),
                title: url.to_string(),
                is_pinned: false,
                workspace_id: default_workspace_id(),
            }],
            ..SessionState::default()
        }
    }

    #[test]
    fn debounced_saver_coalesces_rapid_updates_and_writes_latest_after_delay() {
        let path = temp_session_path("coalesce");
        let _ = fs::remove_file(&path);
        let saver = DebouncedSessionSaver::new(path.clone(), Duration::from_millis(80));

        saver.schedule(sample_state("https://first.example"), false);
        saver.schedule(sample_state("https://second.example"), false);
        saver.schedule(sample_state("https://third.example"), false);

        // Not yet flushed immediately after scheduling.
        assert!(!path.exists());

        std::thread::sleep(Duration::from_millis(180));
        let raw = fs::read_to_string(&path).expect("session file written after debounce");
        let saved: SessionState = serde_json::from_str(&raw).unwrap();
        assert_eq!(saved.tabs.len(), 1);
        assert_eq!(saved.tabs[0].url, "https://third.example");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn debounced_saver_flush_writes_immediately_before_deadline() {
        let path = temp_session_path("flush");
        let _ = fs::remove_file(&path);
        let saver = DebouncedSessionSaver::new(path.clone(), Duration::from_secs(30));

        saver.schedule(sample_state("https://pending-exit.example"), false);
        let start = Instant::now();
        saver.flush(false);
        assert!(start.elapsed() < Duration::from_secs(1));

        let raw = fs::read_to_string(&path).expect("session file written on flush");
        let saved: SessionState = serde_json::from_str(&raw).unwrap();
        assert_eq!(saved.tabs[0].url, "https://pending-exit.example");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn debounced_saver_ignores_private_mode() {
        let path = temp_session_path("private");
        let _ = fs::remove_file(&path);
        let saver = DebouncedSessionSaver::new(path.clone(), Duration::from_millis(50));

        saver.schedule(sample_state("https://secret.example"), true);
        saver.flush(true);
        assert!(!path.exists());
    }
}

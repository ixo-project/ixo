//! Closes Chromium's camera and screen capture service when nothing uses it.
//!
//! Chromium starts the Video Capture Service as soon as a page lists cameras and microphones
//! (YouTube and many other sites do this on load) and keeps it running for as long as that
//! page stays open, about 15 MB on Windows, even though nothing records. Ixo knows when a tab
//! really captures (Chromium reports camera, microphone and screen access per tab), so once no
//! tab has captured for a minute it ends the idle service. Chromium starts it again by itself
//! the next time a site asks for the camera, the microphone or screen sharing.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How long the service must sit unused before Ixo ends it.
const IDLE_BEFORE_CLOSE: Duration = Duration::from_secs(60);
/// A service that comes straight back after being closed belongs to a page that keeps using
/// it; after this many quick restarts Ixo leaves it alone for the rest of the session.
const MAX_QUICK_RESTARTS: u32 = 2;
const QUICK_RESTART: Duration = Duration::from_secs(120);

static CAPTURE_TABS: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
static IN_FLIGHT: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct ReaperState {
    /// When each service PID was first seen with no tab capturing.
    idle_since: HashMap<u32, Instant>,
    last_close: Option<Instant>,
    quick_restarts: u32,
    gave_up: bool,
}

static STATE: OnceLock<Mutex<ReaperState>> = OnceLock::new();

fn capture_tabs() -> &'static Mutex<HashSet<u64>> {
    CAPTURE_TABS.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Records whether a tab currently has camera, microphone or screen access.
pub fn set_tab_capturing(tab_id: u64, capturing: bool) {
    if let Ok(mut set) = capture_tabs().lock() {
        if capturing {
            set.insert(tab_id);
        } else {
            set.remove(&tab_id);
        }
    }
}

/// True while any tab captures the camera, the microphone or the screen.
pub fn any_tab_capturing() -> bool {
    capture_tabs().lock().map(|s| !s.is_empty()).unwrap_or(true)
        || super::screen_share::any_active()
}

/// Checks the capture service off the UI thread. Cheap to call often; one check runs at a time.
pub fn check_in_background() {
    if IN_FLIGHT.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("ixo-capture-idle".into())
        .spawn(|| {
            check_once();
            IN_FLIGHT.store(false, Ordering::Release);
        });
    if spawned.is_err() {
        IN_FLIGHT.store(false, Ordering::Release);
    }
}

fn check_once() {
    let state = STATE.get_or_init(|| Mutex::new(ReaperState::default()));
    if state.lock().map(|s| s.gave_up).unwrap_or(true) {
        return;
    }
    if any_tab_capturing() {
        if let Ok(mut s) = state.lock() {
            s.idle_since.clear();
        }
        return;
    }
    let pids = super::cdp_mem::video_capture_service_pids(super::cdp_port());
    let now = Instant::now();
    let mut to_close = Vec::new();
    if let Ok(mut s) = state.lock() {
        s.idle_since.retain(|pid, _| pids.contains(pid));
        for pid in &pids {
            if !s.idle_since.contains_key(pid) {
                // A service that reappears soon after Ixo closed it is in real use.
                if s.last_close.is_some_and(|t| now.duration_since(t) < QUICK_RESTART) {
                    s.quick_restarts += 1;
                    if s.quick_restarts >= MAX_QUICK_RESTARTS {
                        s.gave_up = true;
                        crate::diag::note(
                            "Video Capture Service keeps restarting; leaving it running",
                        );
                        return;
                    }
                }
                s.idle_since.insert(*pid, now);
            }
        }
        for (pid, since) in &s.idle_since {
            if now.duration_since(*since) >= IDLE_BEFORE_CLOSE {
                to_close.push(*pid);
            }
        }
    }
    for pid in to_close {
        // Re-check right before closing, in case a call or a recording just started.
        if any_tab_capturing() {
            return;
        }
        match super::efficiency::terminate_child_process(pid) {
            Ok(()) => {
                crate::diag::note(&format!("Closed idle Video Capture Service (pid {pid})"));
                if let Ok(mut s) = state.lock() {
                    s.idle_since.remove(&pid);
                    s.last_close = Some(Instant::now());
                }
            }
            Err(err) => {
                crate::diag::note(&format!("Could not close Video Capture Service: {err}"));
                if let Ok(mut s) = state.lock() {
                    s.gave_up = true;
                }
            }
        }
    }
}

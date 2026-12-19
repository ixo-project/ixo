//! A small run log, `ixo.log` next to the profile, so a start that ends without a window
//! leaves a trace: how far the start got, why Ixo exited, and any Rust panic with its
//! backtrace. The release build on Windows has no console, so stderr is lost there.

use std::io::Write;
use std::sync::Mutex;

static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

fn log_path() -> std::path::PathBuf {
    crate::storage::data_dir().join("ixo.log")
}

/// Starts a fresh log for this run and installs the panic hook. Call once, early in the
/// browser process (never in CEF subprocesses, which would overwrite it).
pub fn init() {
    let path = log_path();
    // Keep the previous run's log, so a crash is not lost when Ixo is opened again.
    let _ = std::fs::rename(&path, path.with_extension("prev.log"));
    if let Ok(file) = std::fs::File::create(&path) {
        if let Ok(mut g) = LOG.lock() {
            *g = Some(file);
        }
    }
    note(&format!(
        "Ixo v{} on {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let bt = std::backtrace::Backtrace::force_capture();
        note(&format!(
            "PANIC in thread '{}': {info}\n{bt}",
            thread.name().unwrap_or("unnamed")
        ));
        default_hook(info);
    }));
}

/// Adds one timestamped line to the run log.
pub fn note(msg: &str) {
    let ts = chrono::Local::now().format("%H:%M:%S%.3f");
    if let Ok(mut g) = LOG.lock() {
        if let Some(f) = g.as_mut() {
            let _ = writeln!(f, "[{ts}] {msg}");
            let _ = f.flush();
        }
    }
}

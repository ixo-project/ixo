#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

pub mod browser;
pub mod config;
pub mod engine;
pub mod filter;
pub mod ipc;
pub mod storage;
pub mod tab;
pub mod ui;

use iced::{window, Size};
use ui::IxoApp;

fn extract_cli_url() -> Option<String> {
    for arg in std::env::args().skip(1) {
        let a = arg.trim();
        if a.is_empty() || a.starts_with('-') {
            continue;
        }
        if a.starts_with("http://")
            || a.starts_with("https://")
            || a.starts_with("file://")
            || a.starts_with("ixo://")
            || a.starts_with("view-source:")
        {
            return Some(a.to_string());
        }
        let p = std::path::Path::new(a);
        if p.exists() {
            if let Ok(abs) = p.canonicalize() {
                return Some(format!("file://{}", abs.to_string_lossy()));
            }
        }
    }
    None
}

fn load_window_icon() -> Option<window::Icon> {
    const LOGO_BYTES: &[u8] = include_bytes!("../assets/icon.png");
    let dyn_img = image::load_from_memory(LOGO_BYTES).ok()?;
    let resized = dyn_img
        .resize_exact(128, 128, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    window::icon::from_rgba(resized.into_raw(), 128, 128).ok()
}

fn ensure_runtime_working_dir() {
    if let Ok(exe) = std::env::current_exe() {
        let resolved = exe.canonicalize().unwrap_or(exe);
        if let Some(dir) = resolved.parent() {
            if dir.join("icudtl.dat").exists() {
                let _ = std::env::set_current_dir(dir);
            }
        }
    }
}

fn log_startup_error(msg: &str) {
    eprintln!("[ixo][fatal] {msg}");
    let path = storage::data_dir().join("startup_error.log");
    let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let _ = std::fs::write(&path, format!("[{ts}] {msg}\n"));
}

fn tune_os_allocator() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // CEF shared-library builds on Linux fall back from PartitionAlloc-Everywhere to glibc
        // malloc for many C++/Blink/FFmpeg/Skia buffers. By default glibc ratchets
        // M_MMAP_THRESHOLD up to 32 MB and creates dozens of 64 MB per-thread arenas, causing
        // renderers (video/chat SPAs) and Ixo Browser Core to retain 300-450 MB of fragmented
        // freed buffers. Fixing M_MMAP_THRESHOLD=128KB forces every >=128KB buffer (video frames,
        // decoded images, filter lists) to mmap/munmap immediately back to the kernel on free,
        // and capping M_ARENA_MAX=2 stops 50-thread arena bloat across all CEF subprocesses.
        if std::env::var_os("MALLOC_ARENA_MAX").is_none() {
            std::env::set_var("MALLOC_ARENA_MAX", "2");
        }
        if std::env::var_os("MALLOC_MMAP_THRESHOLD_").is_none() {
            std::env::set_var("MALLOC_MMAP_THRESHOLD_", "131072");
        }
        if std::env::var_os("MALLOC_TRIM_THRESHOLD_").is_none() {
            std::env::set_var("MALLOC_TRIM_THRESHOLD_", "65536");
        }
        extern "C" {
            fn mallopt(param: std::os::raw::c_int, value: std::os::raw::c_int) -> std::os::raw::c_int;
        }
        const M_TRIM_THRESHOLD: std::os::raw::c_int = -1;
        const M_MMAP_THRESHOLD: std::os::raw::c_int = -3;
        const M_ARENA_MAX: std::os::raw::c_int = -8;
        unsafe {
            let _ = mallopt(M_ARENA_MAX, 2);
            let _ = mallopt(M_MMAP_THRESHOLD, 128 * 1024);
            let _ = mallopt(M_TRIM_THRESHOLD, 64 * 1024);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tune_os_allocator();
    engine::init_platform_env();

    if let Some(code) = engine::execute_subprocess() {
        std::process::exit(code);
    }

    let cli_url = extract_cli_url();
    // Anchor working directory to the bundle directory after parsing any relative CLI paths,
    // so shortcuts with empty/System32 WorkingDir (e.g. pinned taskbar icons) work reliably.
    ensure_runtime_working_dir();

    if let Some(ref url) = cli_url {
        if ipc::try_forward_url_to_running_instance(url) {
            return Ok(());
        }
    } else if ipc::try_focus_running_instance() {
        return Ok(());
    }

    println!(
        "Ixo v{} Initializing Chromium (CEF) + GPU (iced/wgpu)...",
        env!("CARGO_PKG_VERSION")
    );
    if let Err(err) = engine::initialize_cef() {
        log_startup_error(&format!("initialize_cef failed: {err}"));
        return Err(err);
    }

    let saved_session = storage::SessionState::load_raw();
    let init_w = saved_session
        .as_ref()
        .and_then(|s| s.window_width)
        .filter(|&w| w >= 640.0 && w <= 7680.0)
        .unwrap_or(1280.0);
    let init_h = saved_session
        .as_ref()
        .and_then(|s| s.window_height)
        .filter(|&h| h >= 420.0 && h <= 4320.0)
        .unwrap_or(820.0);
    let init_maximized = saved_session
        .as_ref()
        .map(|s| s.window_maximized)
        .unwrap_or(false);

    let res = iced::application(move || IxoApp::boot(cli_url.clone()), IxoApp::update, IxoApp::view)
        .title(IxoApp::title)
        .theme(IxoApp::theme)
        .subscription(IxoApp::subscription)
        .antialiasing(false)
        .window(window::Settings {
            size: Size::new(init_w, init_h),
            min_size: Some(Size::new(640.0, 420.0)),
            maximized: init_maximized,
            decorations: false,
            exit_on_close_request: false,
            icon: load_window_icon(),
            #[cfg(target_os = "linux")]
            platform_specific: window::settings::PlatformSpecific {
                application_id: "ixo".to_string(),
                ..Default::default()
            },
            ..window::Settings::default()
        })
        .run();

    engine::shutdown_cef();

    if let Err(e) = res {
        log_startup_error(&format!("iced application error: {e}"));
        return Err(Box::new(e));
    }
    Ok(())
}

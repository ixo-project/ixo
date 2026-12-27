#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

pub mod browser;
pub mod config;
pub mod diag;
pub mod engine;
pub mod filter;
pub mod ipc;
pub mod storage;
pub mod tab;
pub mod ui;

use ui::IxoDaemon;

fn has_private_flag_in_args<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().any(|a| {
        let s = a.as_ref().trim();
        s == "--private" || s == "--incognito"
    })
}

fn extract_cli_app_launch_from_args<I, S>(args: I) -> Option<(String, Option<String>)>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut app_url: Option<String> = None;
    let mut app_id: Option<String> = None;
    for raw in args {
        let a = raw.as_ref().trim();
        if let Some(u) = a.strip_prefix("--app=") {
            let u = u.trim();
            if u.starts_with("http://") || u.starts_with("https://") {
                app_url = Some(u.to_string());
            }
        } else if let Some(id) = a.strip_prefix("--app-id=") {
            let id = id.trim();
            if !id.is_empty() {
                app_id = Some(id.to_string());
            }
        }
    }
    app_url.map(|u| (u, app_id))
}

fn resolve_pwa_window_config(url: &str, app_id: Option<&str>) -> browser::pwa::PwaWindowConfig {
    let store = browser::pwa::PwaStore::load();
    if let Some(id) = app_id {
        if let Some(installed) = store.find_by_id(id) {
            let mut cfg = browser::pwa::PwaWindowConfig::from_installed(installed);
            if !url.is_empty() {
                cfg.start_url = url.to_string();
            }
            return cfg;
        }
    }
    if let Some(installed) = store.find_for_url(url) {
        let mut cfg = browser::pwa::PwaWindowConfig::from_installed(installed);
        if !url.is_empty() {
            cfg.start_url = url.to_string();
        }
        return cfg;
    }
    browser::pwa::PwaWindowConfig::from_ad_hoc(url, app_id)
}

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
                return Some(path_to_file_url(&abs.to_string_lossy()));
            }
        }
    }
    None
}

/// Builds a `file://` URL from an absolute path on any OS. Windows `canonicalize`
/// returns verbatim paths (`\\?\C:\...`, `\\?\UNC\server\share\...`), which are not
/// valid in a URL, and characters such as `#`, `?` or `%` in file names must be escaped.
fn path_to_file_url(path: &str) -> String {
    use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};
    const PATH_SET: &AsciiSet = &CONTROLS
        .add(b' ')
        .add(b'"')
        .add(b'#')
        .add(b'%')
        .add(b'<')
        .add(b'>')
        .add(b'?')
        .add(b'`')
        .add(b'{')
        .add(b'}');

    let (prefix, rest) = if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        ("file://", unc.to_string())
    } else if let Some(local) = path.strip_prefix(r"\\?\") {
        ("file:///", local.to_string())
    } else if let Some(unc) = path.strip_prefix(r"\\") {
        ("file://", unc.to_string())
    } else if path.starts_with('/') {
        ("file://", path.to_string())
    } else {
        ("file:///", path.to_string())
    };
    // Only Windows paths use `\\` as a separator; on Unix it is a legal file name character.
    let slashed = if path.starts_with('/') {
        rest
    } else {
        rest.replace('\\', "/")
    };
    format!("{prefix}{}", utf8_percent_encode(&slashed, PATH_SET))
}

#[cfg(test)]
mod file_url_tests {
    use super::path_to_file_url;

    #[test]
    fn builds_file_urls_for_every_platform_style() {
        assert_eq!(path_to_file_url("/home/a/My Page#1.html"), "file:///home/a/My%20Page%231.html");
        assert_eq!(
            path_to_file_url(r"\\?\C:\Users\a b\x.pdf"),
            "file:///C:/Users/a%20b/x.pdf"
        );
        assert_eq!(
            path_to_file_url(r"\\?\UNC\server\share\x.html"),
            "file://server/share/x.html"
        );
        assert_eq!(path_to_file_url(r"C:\dir\100%.html"), "file:///C:/dir/100%25.html");
    }

    #[test]
    fn parses_app_launch_cli_flags_and_ipc_roundtrip() {
        let parsed = super::extract_cli_app_launch_from_args([
            "--app=https://web.whatsapp.com/",
            "--app-id=web-whatsapp-com-deadbeef",
        ]);
        assert_eq!(
            parsed,
            Some((
                "https://web.whatsapp.com/".to_string(),
                Some("web-whatsapp-com-deadbeef".to_string())
            ))
        );
        assert!(super::extract_cli_app_launch_from_args(["https://example.com"]).is_none());
        let encoded = crate::ipc::encode_app_launch_target(
            "https://web.whatsapp.com/?a=1&b=2",
            Some("wa-1"),
        );
        assert_eq!(
            crate::ipc::decode_app_launch_target(&encoded),
            Some((
                "https://web.whatsapp.com/?a=1&b=2".to_string(),
                Some("wa-1".to_string())
            ))
        );
    }

    #[test]
    fn parses_private_cli_flag() {
        assert!(super::has_private_flag_in_args(["--private"]));
        assert!(super::has_private_flag_in_args(["https://example.com", "--private"]));
        assert!(super::has_private_flag_in_args(["--incognito"]));
        assert!(!super::has_private_flag_in_args(["https://example.com"]));
        assert!(!super::has_private_flag_in_args(["--private-other"]));
        assert!(!super::has_private_flag_in_args(std::iter::empty::<&str>()));
    }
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

/// Tells the user Ixo could not start. The usual cause is an earlier Ixo that is still running
/// without a window (for example after it was closed by force), which keeps the browser
/// profile locked.
fn show_startup_failure() {
    let log = storage::data_dir().join("startup_error.log");
    #[cfg(target_os = "windows")]
    let how = "If Ixo is still running in the background, open Task Manager (Ctrl+Shift+Esc), \
               end every ixo.exe on the Details tab, then open Ixo again.";
    #[cfg(not(target_os = "windows"))]
    let how = "If Ixo is still running in the background, close it (for example with: pkill -x ixo), \
               then open Ixo again.";
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Ixo could not start")
        .set_description(format!("{how}\n\nDetails: {}", log.display()))
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

fn tune_os_allocator() {
    let is_browser_process = !std::env::args_os()
        .any(|a| a.to_string_lossy().starts_with("--type="));
    if is_browser_process && std::env::var_os("TOKIO_WORKER_THREADS").is_none() {
        // `iced_futures` spawns 1 Tokio runtime worker thread per logical CPU by default
        // (12+ idle threads on modern laptops). Ixo only runs lightweight UI timers/subs
        // on Tokio, so 2 workers cut ~10 idle threads and reduce glibc arena fragmentation.
        std::env::set_var("TOKIO_WORKER_THREADS", "2");
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // CEF shared-library builds on Linux route C/FFmpeg/dav1d/Skia buffers through glibc
        // `__libc_malloc`. By default glibc ratchets M_MMAP_THRESHOLD up to 32 MB and creates
        // dozens of 64 MB per-thread arenas, causing media renderers and Core to retain
        // hundreds of MB of fragmented freed buffers. Fixing M_MMAP_THRESHOLD=64KB forces
        // >=64KB video/audio/image/filter buffers straight to mmap/munmap immediately on free,
        // while M_ARENA_MAX=2 + periodic renderer `malloc_trim(0)` keeps small-object arenas flat.
        if std::env::var_os("MALLOC_ARENA_MAX").is_none() {
            std::env::set_var("MALLOC_ARENA_MAX", "2");
        }
        if std::env::var_os("MALLOC_MMAP_THRESHOLD_").is_none() {
            std::env::set_var("MALLOC_MMAP_THRESHOLD_", "65536");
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
            let _ = mallopt(M_MMAP_THRESHOLD, 64 * 1024);
            let _ = mallopt(M_TRIM_THRESHOLD, 64 * 1024);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // First thing, before any file descriptor can land on 3 or 4: hand Chromium a private
    // DevTools pipe instead of a loopback port (skipped automatically in CEF subprocesses).
    engine::cdp_pipe::reserve();
    tune_os_allocator();
    engine::init_platform_env();

    if let Some(code) = engine::execute_subprocess() {
        std::process::exit(code);
    }

    if std::env::args().any(|a| a == "--av-self-test") {
        std::process::exit(browser::local_scan::run_self_test());
    }
    if std::env::args().any(|a| a == "--cdp-self-test") {
        println!(
            "[CDP self-test] transport: {}",
            if engine::cdp_pipe::is_reserved() { "private pipe" } else { "loopback port" }
        );
        if let Err(err) = engine::initialize_cef() {
            eprintln!("[CDP self-test] CEF failed to start: {err}");
            engine::cdp_pipe::print_chromium_log_tail();
            // Same safety net as a normal start, so CI shows whether users would still get in.
            if let Some(code) = engine::cdp_pipe::relaunch_with_port_after_failure() {
                eprintln!("[CDP self-test] fallback run with the loopback port exited with {code}");
            }
            std::process::exit(2);
        }
        std::process::exit(engine::cdp_pipe::run_self_test());
    }

    let is_private = has_private_flag_in_args(std::env::args().skip(1));
    storage::set_private_mode(is_private);

    let cli_app_raw = extract_cli_app_launch_from_args(std::env::args().skip(1));
    let cli_url = if cli_app_raw.is_some() {
        None
    } else {
        extract_cli_url()
    };
    // Anchor working directory to the bundle directory after parsing any relative CLI paths,
    // so shortcuts with empty/System32 WorkingDir (e.g. pinned taskbar icons) work reliably.
    ensure_runtime_working_dir();

    if ipc::should_use_single_instance_ipc(is_private) {
        if let Some((ref app_url, ref app_id)) = cli_app_raw {
            let ipc_target = ipc::encode_app_launch_target(app_url, app_id.as_deref());
            if ipc::try_forward_url_to_running_instance(&ipc_target) {
                return Ok(());
            }
        } else if let Some(ref url) = cli_url {
            if ipc::try_forward_url_to_running_instance(url) {
                return Ok(());
            }
        } else if ipc::try_focus_running_instance() {
            return Ok(());
        }
    }

    // Only the normal instance that opens its own window starts a fresh run log; a launch
    // that handed its URL to a running window or a private window must not wipe that log.
    if !is_private {
        diag::init();
    }

    println!(
        "Ixo v{} Initializing Chromium (CEF) + GPU (iced/wgpu)...",
        env!("CARGO_PKG_VERSION")
    );
    diag::note("Starting Chromium");
    if let Err(err) = engine::initialize_cef() {
        // Another Ixo instance may have been mid-startup when external links (e.g. Discord)
        // launched us simultaneously; retry single-instance IPC handoff briefly before failing.
        if ipc::should_use_single_instance_ipc(is_private) {
            for _ in 0..4 {
                std::thread::sleep(std::time::Duration::from_millis(250));
                let handed_off = if let Some((ref app_url, ref app_id)) = cli_app_raw {
                    let ipc_target = ipc::encode_app_launch_target(app_url, app_id.as_deref());
                    ipc::try_forward_url_to_running_instance(&ipc_target)
                } else if let Some(ref url) = cli_url {
                    ipc::try_forward_url_to_running_instance(url)
                } else {
                    ipc::try_focus_running_instance()
                };
                if handed_off {
                    return Ok(());
                }
            }
        }
        diag::note(&format!("Chromium failed to start: {err}"));
        log_startup_error(&format!("initialize_cef failed: {err}"));
        if let Some(code) = engine::cdp_pipe::relaunch_with_port_after_failure() {
            std::process::exit(code);
        }
        // Last attempt failed too: say so instead of vanishing without a window.
        show_startup_failure();
        return Err(err);
    }

    let cli_app = cli_app_raw
        .as_ref()
        .map(|(url, id)| resolve_pwa_window_config(url, id.as_deref()));

    diag::note("Chromium started; opening the window");
    let res = iced::daemon(
        move || IxoDaemon::boot_with_app(cli_url.clone(), cli_app.clone()),
        IxoDaemon::update,
        IxoDaemon::view,
    )
    .title(IxoDaemon::title)
    .theme(IxoDaemon::theme)
    .subscription(IxoDaemon::subscription)
    .antialiasing(false)
    .run();

    diag::note(&format!("Window loop ended: {res:?}"));
    engine::shutdown_cef();
    diag::note("Chromium shut down");

    if let Err(e) = res {
        log_startup_error(&format!("iced application error: {e}"));
        return Err(Box::new(e));
    }
    Ok(())
}

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::os::raw::c_int;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tao::event_loop::EventLoopProxy;

use cef::{
    rc::Rc as _,
    wrap_app, wrap_client, wrap_context_menu_handler, wrap_display_handler, wrap_download_handler,
    wrap_life_span_handler, wrap_load_handler, wrap_permission_handler, wrap_render_handler,
    wrap_request_handler, wrap_resource_request_handler, App, BeforeDownloadCallback, Browser,
    BrowserSettings, Callback, CefString, CefStringList, Client, CommandLine, ContextMenuHandler,
    ContextMenuParams, DisplayHandler, DownloadHandler, DownloadItem, DownloadItemCallback, Frame,
    ImplApp, ImplBeforeDownloadCallback, ImplBrowser, ImplBrowserHost, ImplClient, ImplCommandLine,
    ImplContextMenuHandler, ImplContextMenuParams, ImplCookieManager, ImplDisplayHandler,
    ImplDownloadHandler, ImplDownloadItem, ImplDownloadItemCallback, ImplFrame,
    ImplLifeSpanHandler, ImplLoadHandler,
    ImplMediaAccessCallback, ImplPermissionHandler, ImplPermissionPromptCallback,
    ImplPreferenceManager, ImplRenderHandler, ImplRequest, ImplRequestHandler,
    ImplResourceRequestHandler, ImplRunContextMenuCallback, ImplValue, KeyEvent, KeyEventType, LifeSpanHandler, LoadHandler, LogSeverity,
    MediaAccessCallback, MenuModel, MouseButtonType, MouseEvent, PaintElementType,
    PermissionHandler, PermissionPromptCallback, PermissionRequestResult, PopupFeatures, Rect,
    RenderHandler, Request, RequestHandler, ResourceRequestHandler, ReturnValue,
    RunContextMenuCallback, ScreenInfo, Settings, WindowInfo, WindowOpenDisposition, WrapApp,
    WrapClient, WrapContextMenuHandler, WrapDisplayHandler, WrapDownloadHandler,
    WrapLifeSpanHandler, WrapLoadHandler, WrapPermissionHandler, WrapRenderHandler,
    WrapRequestHandler, WrapResourceRequestHandler,
};

use crate::browser::AppEvent;
use crate::storage::{
    DownloadEntry, DownloadStatus, PermissionState, SitePermissionKind, SitePrefsStore,
};

#[cfg(target_os = "linux")]
use gtk::prelude::*;

/// Configures graphics environment flags cleanly before GTK/CEF startup.
pub fn init_gdk_x11_backend() {
    #[cfg(target_os = "linux")]
    if std::env::var_os("__NV_DISABLE_EXPLICIT_SYNC").is_none() {
        std::env::set_var("__NV_DISABLE_EXPLICIT_SYNC", "1");
    }
}

wrap_app! {
    struct ShoclawCefApp;

    impl App {
        fn on_before_command_line_processing(
            &self,
            _process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            if let Some(cmd) = command_line {
                cmd.append_switch(Some(&CefString::from("enable-smooth-scrolling")));
                cmd.append_switch(Some(&CefString::from("disable-vulkan")));
                cmd.append_switch(Some(&CefString::from("disable-gpu-sandbox")));
                cmd.append_switch(Some(&CefString::from("disable-accelerated-video-decode")));
                cmd.append_switch_with_value(
                    Some(&CefString::from("disable-features")),
                    Some(&CefString::from(
                        "VaapiVideoDecoder,VaapiVideoEncoder,VaapiIgnoreDriverChecks",
                    )),
                );
                if std::env::var_os("SHOCLAW_SOFTWARE_RENDER").is_some() {
                    cmd.append_switch_with_value(
                        Some(&CefString::from("use-gl")),
                        Some(&CefString::from("angle")),
                    );
                    cmd.append_switch_with_value(
                        Some(&CefString::from("use-angle")),
                        Some(&CefString::from("swiftshader")),
                    );
                    cmd.append_switch(Some(&CefString::from("enable-unsafe-swiftshader")));
                }
                cmd.append_switch_with_value(
                    Some(&CefString::from("remote-debugging-port")),
                    Some(&CefString::from("9222")),
                );
                cmd.append_switch_with_value(
                    Some(&CefString::from("remote-allow-origins")),
                    Some(&CefString::from("*")),
                );
                cmd.append_switch_with_value(
                    Some(&CefString::from("password-store")),
                    Some(&CefString::from("basic")),
                );
                cmd.append_switch(Some(&CefString::from("use-mock-keychain")));

                let cfg = crate::config::Config::load();
                if !cfg.performance.hardware_acceleration {
                    cmd.append_switch(Some(&CefString::from("disable-gpu")));
                    cmd.append_switch(Some(&CefString::from("disable-gpu-compositing")));
                } else {
                    cmd.append_switch(Some(&CefString::from("enable-gpu-rasterization")));
                }
                if !cfg.performance.smooth_scrolling {
                    cmd.append_switch(Some(&CefString::from("disable-smooth-scrolling")));
                }
                if !cfg.downloads.open_pdf_internally {
                    cmd.append_switch(Some(&CefString::from("disable-pdf-extension")));
                }
                cmd.append_switch_with_value(
                    Some(&CefString::from("enable-features")),
                    Some(&CefString::from("AsyncDns,DnsOverHttps")),
                );
                let doh_template = match cfg.privacy.doh_mode.as_str() {
                    "cloudflare" => Some("https://chrome.cloudflare-dns.com/dns-query"),
                    "quad9" => Some("https://dns.quad9.net/dns-query"),
                    "google" => Some("https://dns.google/dns-query{?dns}"),
                    "custom" if !cfg.privacy.doh_custom_url.trim().is_empty() => {
                        Some(cfg.privacy.doh_custom_url.trim())
                    }
                    _ => None,
                };
                if let Some(tmpl) = doh_template {
                    cmd.append_switch_with_value(
                        Some(&CefString::from("dns-over-https-mode")),
                        Some(&CefString::from("secure")),
                    );
                    cmd.append_switch_with_value(
                        Some(&CefString::from("dns-over-https-templates")),
                        Some(&CefString::from(tmpl)),
                    );
                }
            }
        }
    }
}

static MIN_FONT_SIZE: AtomicI32 = AtomicI32::new(12);

pub fn set_min_font_size(size: i32) {
    MIN_FONT_SIZE.store(size.clamp(6, 32), Ordering::Relaxed);
}

/// Executes CEF helper subprocesses when invoked with `--type=...`.
pub fn execute_subprocess() -> Option<i32> {
    let _ = cef::api_hash(cef::sys::CEF_API_VERSION_LAST, 0);
    let args = cef::args::Args::new();
    let mut app = ShoclawCefApp::new();
    let code = cef::execute_process(Some(args.as_main_args()), Some(&mut app), std::ptr::null_mut());
    if code >= 0 {
        Some(code)
    } else {
        None
    }
}

fn find_resources_dir(root: &std::path::Path, depth: u8) -> Option<std::path::PathBuf> {
    if root.join("resources.pak").exists() {
        return Some(root.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_resources_dir(&p, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn resolve_cef_runtime_dir() -> Option<std::path::PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            if exe_dir.join("resources.pak").exists() {
                return Some(exe_dir.to_path_buf());
            }
            let build_dir = exe_dir.join("build");
            if build_dir.join("resources.pak").exists() {
                return Some(build_dir);
            }
        }
    }
    if let Ok(cef_path) = std::env::var("CEF_PATH") {
        if let Some(found) = find_resources_dir(std::path::Path::new(&cef_path), 2) {
            return Some(found);
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let default_cef = std::path::PathBuf::from(home).join(".local/share/cef");
        if let Some(found) = find_resources_dir(&default_cef, 2) {
            return Some(found);
        }
    }
    None
}

/// Applies DNS-over-HTTPS preferences live to CEF's GLOBAL PreferenceManager (`Local State`)
/// AND `cef_profile/Local State` so Chromium 158's built-in async DNS client resolves via DoH immediately.
pub fn apply_doh_preference_live(doh_mode: &str, custom_url: &str) {
    let profile_dir = crate::storage::data_dir().join("cef_profile");
    let _ = std::fs::create_dir_all(&profile_dir);
    let (mode, templates) = match doh_mode {
        "off" => ("off", ""),
        "quad9" => ("secure", "https://dns.quad9.net/dns-query"),
        "google" => ("secure", "https://dns.google/dns-query{?dns}"),
        "custom" if !custom_url.trim().is_empty() => ("secure", custom_url.trim()),
        _ => ("secure", "https://chrome.cloudflare-dns.com/dns-query"),
    };

    let local_state_path = profile_dir.join("Local State");
    let mut root: serde_json::Value = std::fs::read_to_string(&local_state_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if let Some(obj) = root.as_object_mut() {
        obj.insert(
            "async_dns".to_string(),
            serde_json::json!({ "enabled": mode != "off" }),
        );
        obj.insert(
            "dns_over_https".to_string(),
            serde_json::json!({
                "mode": mode,
                "templates": templates,
            }),
        );
    }
    if let Ok(serialized) = serde_json::to_string(&root) {
        let _ = std::fs::write(local_state_path, serialized);
    }

    // `dns_over_https.*` and `async_dns.enabled` live in Chromium's GLOBAL preference manager (Local State)!
    if let Some(mgr) = cef::preference_manager_get_global() {
        if let Some(mut v_async) = cef::value_create() {
            v_async.set_bool(if mode != "off" { 1 } else { 0 });
            let mut err = CefString::default();
            let _ = mgr.set_preference(
                Some(&CefString::from("async_dns.enabled")),
                Some(&mut v_async),
                Some(&mut err),
            );
        }
        if let Some(mut v_tmpl) = cef::value_create() {
            v_tmpl.set_string(Some(&CefString::from(templates)));
            let mut err = CefString::default();
            let _ = mgr.set_preference(
                Some(&CefString::from("dns_over_https.templates")),
                Some(&mut v_tmpl),
                Some(&mut err),
            );
        }
        if let Some(mut v_mode) = cef::value_create() {
            v_mode.set_string(Some(&CefString::from(mode)));
            let mut err = CefString::default();
            let ok = mgr.set_preference(
                Some(&CefString::from("dns_over_https.mode")),
                Some(&mut v_mode),
                Some(&mut err),
            );
            if ok != 0 {
                println!("[DoH] Active: {} -> {}", mode, templates);
            } else {
                let err_str = err.to_string();
                if !err_str.is_empty() {
                    eprintln!("[DoH] set_preference error: {}", err_str);
                }
            }
        }
    }
}

/// Syncs Shoclaw's DNS-over-HTTPS setting into Chromium's `Local State` JSON before CEF boots
/// so modern Chromium (120+) actually activates DoH and bypasses ISP DNS hijacking.
fn sync_chromium_doh_local_state(profile_dir: &std::path::Path) {
    let cfg = crate::config::Config::load();
    let (mode, templates) = match cfg.privacy.doh_mode.as_str() {
        "off" => ("off", ""),
        "quad9" => ("secure", "https://dns.quad9.net/dns-query"),
        "google" => ("secure", "https://dns.google/dns-query{?dns}"),
        "custom" if !cfg.privacy.doh_custom_url.trim().is_empty() => {
            ("secure", cfg.privacy.doh_custom_url.trim())
        }
        _ => ("secure", "https://chrome.cloudflare-dns.com/dns-query"),
    };

    let local_state_path = profile_dir.join("Local State");
    let mut root: serde_json::Value = std::fs::read_to_string(&local_state_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));

    if let Some(obj) = root.as_object_mut() {
        obj.insert(
            "async_dns".to_string(),
            serde_json::json!({ "enabled": mode != "off" }),
        );
        obj.insert(
            "dns_over_https".to_string(),
            serde_json::json!({
                "mode": mode,
                "templates": templates,
            }),
        );
    }
    if let Ok(serialized) = serde_json::to_string(&root) {
        let _ = std::fs::write(local_state_path, serialized);
    }
}

/// Initializes the global Chromium Embedded Framework runtime in Windowless (OSR) mode
/// so it works natively on both Wayland and X11 with zero child-window visual conflicts.
pub fn initialize_cef() -> Result<(), Box<dyn std::error::Error>> {
    let _ = cef::api_hash(cef::sys::CEF_API_VERSION_LAST, 0);

    let profile_dir = crate::storage::data_dir().join("cef_profile");
    let _ = std::fs::create_dir_all(&profile_dir);
    sync_chromium_doh_local_state(&profile_dir);
    let profile_str = profile_dir.to_string_lossy().to_string();

    let mut settings = Settings::default();
    settings.no_sandbox = 1;
    settings.multi_threaded_message_loop = 0;
    settings.external_message_pump = 0;
    settings.windowless_rendering_enabled = 1;
    settings.persist_session_cookies = 1;
    settings.remote_debugging_port = 9222;
    settings.background_color = 0xFF0E1117;
    settings.log_severity = LogSeverity::WARNING;
    settings.root_cache_path = CefString::from(profile_str.as_str());
    settings.cache_path = CefString::from(profile_str.as_str());

    if let Some(runtime_dir) = resolve_cef_runtime_dir() {
        let res_str = runtime_dir.to_string_lossy().to_string();
        settings.resources_dir_path = CefString::from(res_str.as_str());
        let locales_dir = runtime_dir.join("locales");
        if locales_dir.exists() {
            let loc_str = locales_dir.to_string_lossy().to_string();
            settings.locales_dir_path = CefString::from(loc_str.as_str());
        }
    }

    let args = cef::args::Args::new();
    let mut app = ShoclawCefApp::new();
    let ok = cef::initialize(
        Some(args.as_main_args()),
        Some(&settings),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    if ok == 0 {
        return Err("Failed to initialize CEF Chromium runtime".into());
    }
    let cfg = crate::config::Config::load();
    apply_doh_preference_live(&cfg.privacy.doh_mode, &cfg.privacy.doh_custom_url);
    Ok(())
}

thread_local! {
    static CEF_PUMP_BUSY: Cell<bool> = const { Cell::new(false) };
}

/// Runs a single re-entrancy-guarded CEF message loop tick immediately.
#[cfg(target_os = "linux")]
fn pump_cef_once() {
    CEF_PUMP_BUSY.with(|busy| {
        if !busy.get() {
            busy.set(true);
            cef::do_message_loop_work();
            busy.set(false);
        }
    });
}

/// Chooses an optimal OSR frame rate that divides evenly into the monitor's refresh rate
/// without saturating PCIe/CPU bandwidth with 144+ full-screen readbacks per second.
#[cfg(target_os = "linux")]
fn osr_target_frame_rate() -> c_int {
    let hz = gtk::gdk::Display::default()
        .and_then(|d| d.primary_monitor().or_else(|| d.monitor(0)))
        .map(|m| m.refresh_rate() / 1000)
        .unwrap_or(60);
    match hz {
        h if h >= 230 => 80,
        h if h >= 160 => 82,
        h if h >= 140 => 72,
        _ => 60,
    }
}

/// Starts a 6ms GTK timer with re-entrancy guard to pump Chromium's message loop smoothly
/// without saturating CPU or stalling GTK scroll/input events.
#[cfg(target_os = "linux")]
pub fn start_cef_message_pump() {
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(6), move || {
        pump_cef_once();
        gtk::glib::ControlFlow::Continue
    });
}

/// Clears all cookies stored by CEF for the given site URL (or all cookies if empty).
pub fn clear_site_cookies(url: &str) {
    if let Some(mgr) = cef::cookie_manager_get_global_manager(None) {
        let cef_url = CefString::from(url);
        let _ = mgr.delete_cookies(Some(&cef_url), None, None);
        let _ = mgr.flush_store(None);
    }
}

/// Clears all cookies across all sites in CEF's global CookieManager.
pub fn clear_all_cookies() {
    if let Some(mgr) = cef::cookie_manager_get_global_manager(None) {
        let _ = mgr.delete_cookies(None, None, None);
        let _ = mgr.flush_store(None);
    }
}

/// Shuts down CEF cleanly on application exit.
pub fn shutdown_cef() {
    cef::shutdown();
}

#[cfg(target_os = "linux")]
fn current_time_hhmm() -> String {
    gtk::glib::DateTime::now_local()
        .ok()
        .and_then(|dt| dt.format("%H:%M").ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "--:--".to_string())
}

#[cfg(not(target_os = "linux"))]
fn current_time_hhmm() -> String {
    "--:--".to_string()
}

#[cfg(target_os = "linux")]
struct OsrSurface {
    surface: Option<gtk::cairo::ImageSurface>,
    width: i32,
    height: i32,
    edge_rgb: (f64, f64, f64),
    skipped_blanks: u8,
}

#[cfg(target_os = "linux")]
impl OsrSurface {
    fn new() -> Self {
        Self {
            surface: None,
            width: 0,
            height: 0,
            edge_rgb: (0.055, 0.067, 0.09),
            skipped_blanks: 0,
        }
    }

    fn is_blank_reset_frame(src: &[u8], width: usize, height: usize) -> bool {
        // Sample 9 points across the frame; skip transparent or uniform solid-color reset frames during resize.
        let stride = width * 4;
        let mut first_px: Option<(u8, u8, u8, u8)> = None;
        let mut all_transparent = true;
        let mut all_uniform = true;
        for &ry in &[height / 6, height / 2, (height * 5) / 6] {
            for &rx in &[width / 6, width / 2, (width * 5) / 6] {
                let off = ry.min(height - 1) * stride + rx.min(width - 1) * 4;
                if off + 3 >= src.len() {
                    continue;
                }
                let b = src[off];
                let g = src[off + 1];
                let r = src[off + 2];
                let a = src[off + 3];
                if a > 4 {
                    all_transparent = false;
                }
                match first_px {
                    None => first_px = Some((b, g, r, a)),
                    Some((fb, fg, fr, fa)) => {
                        if b.abs_diff(fb) > 2
                            || g.abs_diff(fg) > 2
                            || r.abs_diff(fr) > 2
                            || a.abs_diff(fa) > 2
                        {
                            all_uniform = false;
                        }
                    }
                }
                if !all_transparent && !all_uniform {
                    return false;
                }
            }
        }
        all_transparent || all_uniform
    }

    fn update_from_bgra(
        &mut self,
        ptr: *const u8,
        width: i32,
        height: i32,
        dirty_rects: Option<&[Rect]>,
    ) -> Option<bool> {
        if ptr.is_null() || width <= 0 || height <= 0 {
            return None;
        }
        let stride = (width as usize) * 4;
        let byte_len = stride * (height as usize);
        let src = unsafe { std::slice::from_raw_parts(ptr, byte_len) };

        let needs_recreate = self.surface.is_none() || self.width != width || self.height != height;
        if needs_recreate
            && self.surface.is_some()
            && self.skipped_blanks < 2
            && Self::is_blank_reset_frame(src, width as usize, height as usize)
        {
            self.skipped_blanks += 1;
            return None;
        }
        self.skipped_blanks = 0;
        if needs_recreate {
            // Format::Rgb24 uses the exact same 32-bit BGRX pixel layout as CEF's BGRA buffer
            // while marking the surface 100% opaque so Cairo/Pixman skips alpha blending.
            if let Ok(surf) =
                gtk::cairo::ImageSurface::create(gtk::cairo::Format::Rgb24, width, height)
            {
                self.surface = Some(surf);
                self.width = width;
                self.height = height;
            }
        }
        if let Some(surf) = self.surface.as_mut() {
            let mut partial_dirty = false;
            if let Ok(mut data) = surf.data() {
                if data.len() >= byte_len {
                    match dirty_rects {
                        Some(rects) if !needs_recreate && !rects.is_empty() => {
                            partial_dirty = true;
                            for r in rects {
                                let rx = r.x.clamp(0, width) as usize;
                                let ry = r.y.clamp(0, height) as usize;
                                let rw = (r.width.max(0) as usize).min((width as usize) - rx);
                                let rh = (r.height.max(0) as usize).min((height as usize) - ry);
                                if rw == 0 || rh == 0 {
                                    continue;
                                }
                                if rx == 0 && rw == width as usize {
                                    // Fast single contiguous memcpy for full-width scroll strips
                                    let start = ry * stride;
                                    let end = (ry + rh) * stride;
                                    data[start..end].copy_from_slice(&src[start..end]);
                                } else {
                                    let row_bytes = rw * 4;
                                    for row in ry..(ry + rh) {
                                        let off = row * stride + rx * 4;
                                        data[off..off + row_bytes]
                                            .copy_from_slice(&src[off..off + row_bytes]);
                                    }
                                }
                            }
                        }
                        _ => {
                            data[..byte_len].copy_from_slice(src);
                        }
                    }
                }
            }
            // Sample page background color inset from right scrollbar for seamless 1-frame resize fill.
            let sx = (width as usize).saturating_sub(28).min((width as usize) - 1);
            let sy = 12usize.min((height as usize) - 1);
            let off = sy * stride + sx * 4;
            if off + 3 < byte_len && src[off + 3] > 200 {
                self.edge_rgb = (
                    (src[off + 2] as f64) / 255.0,
                    (src[off + 1] as f64) / 255.0,
                    (src[off] as f64) / 255.0,
                );
            }
            if partial_dirty {
                if let Some(rects) = dirty_rects {
                    for r in rects {
                        surf.mark_dirty_rectangle(r.x, r.y, r.width, r.height);
                    }
                }
            } else {
                surf.mark_dirty();
            }
        }
        Some(needs_recreate)
    }
}

#[cfg(target_os = "linux")]
fn gdk_modifiers_to_cef(state: gtk::gdk::ModifierType) -> u32 {
    use gtk::gdk::ModifierType;
    let mut flags = 0u32;
    if state.contains(ModifierType::LOCK_MASK) {
        flags |= 1; // CAPS_LOCK_ON
    }
    if state.contains(ModifierType::SHIFT_MASK) {
        flags |= 2; // SHIFT_DOWN
    }
    if state.contains(ModifierType::CONTROL_MASK) {
        flags |= 4; // CONTROL_DOWN
    }
    if state.contains(ModifierType::MOD1_MASK) {
        flags |= 8; // ALT_DOWN
    }
    if state.contains(ModifierType::BUTTON1_MASK) {
        flags |= 16; // LEFT_MOUSE_BUTTON
    }
    if state.contains(ModifierType::BUTTON2_MASK) {
        flags |= 32; // MIDDLE_MOUSE_BUTTON
    }
    if state.contains(ModifierType::BUTTON3_MASK) {
        flags |= 64; // RIGHT_MOUSE_BUTTON
    }
    flags
}

#[cfg(target_os = "linux")]
fn gdk_keyval_to_vkey(keyval: gtk::gdk::keys::Key) -> c_int {
    use gtk::gdk::keys::constants as k;
    match keyval {
        k::BackSpace => 0x08,
        k::Tab | k::ISO_Left_Tab => 0x09,
        k::Return | k::KP_Enter => 0x0D,
        k::Escape => 0x1B,
        k::space => 0x20,
        k::Page_Up => 0x21,
        k::Page_Down => 0x22,
        k::End => 0x23,
        k::Home => 0x24,
        k::Left => 0x25,
        k::Up => 0x26,
        k::Right => 0x27,
        k::Down => 0x28,
        k::Insert => 0x2D,
        k::Delete => 0x2E,
        k::F1 => 0x70,
        k::F2 => 0x71,
        k::F3 => 0x72,
        k::F4 => 0x73,
        k::F5 => 0x74,
        k::F6 => 0x75,
        k::F7 => 0x76,
        k::F8 => 0x77,
        k::F9 => 0x78,
        k::F10 => 0x79,
        k::F11 => 0x7A,
        k::F12 => 0x7B,
        _ => {
            if let Some(ch) = keyval.to_unicode() {
                let up = ch.to_ascii_uppercase();
                if up.is_ascii_alphanumeric() {
                    return up as c_int;
                }
                match ch {
                    ';' | ':' => 0xBA,
                    '=' | '+' => 0xBB,
                    ',' | '<' => 0xBC,
                    '-' | '_' => 0xBD,
                    '.' | '>' => 0xBE,
                    '/' | '?' => 0xBF,
                    '`' | '~' => 0xC0,
                    '[' | '{' => 0xDB,
                    '\\' | '|' => 0xDC,
                    ']' | '}' => 0xDD,
                    '\'' | '"' => 0xDE,
                    _ => 0,
                }
            } else {
                0
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn attach_osr_canvas_handlers(
    area: &gtk::DrawingArea,
    browser_slot: Rc<RefCell<Option<Browser>>>,
    size_slot: Rc<Cell<(i32, i32)>>,
    surface: Rc<RefCell<OsrSurface>>,
    shortcut_ctx: Option<(u64, EventLoopProxy<AppEvent>)>,
) {
    use gtk::gdk::EventMask;

    area.set_can_focus(true);
    area.add_events(
        EventMask::POINTER_MOTION_MASK
            | EventMask::BUTTON_PRESS_MASK
            | EventMask::BUTTON_RELEASE_MASK
            | EventMask::SCROLL_MASK
            | EventMask::SMOOTH_SCROLL_MASK
            | EventMask::KEY_PRESS_MASK
            | EventMask::KEY_RELEASE_MASK
            | EventMask::LEAVE_NOTIFY_MASK
            | EventMask::FOCUS_CHANGE_MASK,
    );

    {
        let surf_c = surface.clone();
        area.connect_draw(move |w, cr| {
            let borrowed = surf_c.borrow();
            if let Some(surf) = borrowed.surface.as_ref() {
                let aw = w.allocated_width().max(1);
                let ah = w.allocated_height().max(1);
                let sw = borrowed.width.max(1);
                let sh = borrowed.height.max(1);
                let dw = (aw - sw).abs();
                let dh = (ah - sh).abs();
                // Opaque CEF frame: Operator::Source avoids expensive CPU alpha-blending on every scroll frame.
                cr.set_operator(gtk::cairo::Operator::Source);
                if aw == sw && ah == sh {
                    let _ = cr.set_source_surface(surf, 0.0, 0.0);
                    let _ = cr.paint();
                } else if (dw > 0 || dh > 0) && dw <= 96 && dh <= 96 {
                    let _ = cr.save();
                    cr.scale(aw as f64 / sw as f64, ah as f64 / sh as f64);
                    let pat = gtk::cairo::SurfacePattern::create(surf);
                    pat.set_filter(gtk::cairo::Filter::Fast);
                    let _ = cr.set_source(&pat);
                    let _ = cr.paint();
                    let _ = cr.restore();
                } else {
                    let (r, g, b) = borrowed.edge_rgb;
                    cr.set_source_rgb(r, g, b);
                    let _ = cr.paint();
                    let _ = cr.set_source_surface(surf, 0.0, 0.0);
                    let _ = cr.paint();
                }
            } else {
                let (r, g, b) = borrowed.edge_rgb;
                cr.set_source_rgb(r, g, b);
                let _ = cr.paint();
            }
            gtk::glib::Propagation::Stop
        });
    }

    {
        let browser_c = browser_slot.clone();
        let size_c = size_slot.clone();
        let surf_c = surface.clone();
        let resize_gen = Rc::new(Cell::new(0u64));
        area.connect_size_allocate(move |_w, alloc| {
            let new_size = (alloc.width().max(1), alloc.height().max(1));
            if size_c.get() != new_size {
                size_c.set(new_size);
                if let Some(b) = browser_c.borrow().as_ref() {
                    if let Some(host) = b.host() {
                        host.was_resized();
                        pump_cef_once();
                    }
                }
                let gen = resize_gen.get().wrapping_add(1);
                resize_gen.set(gen);
                let gen_c = resize_gen.clone();
                let b_settle = browser_c.clone();
                let sz_settle = size_c.clone();
                let sf_settle = surf_c.clone();
                gtk::glib::timeout_add_local_once(
                    std::time::Duration::from_millis(120),
                    move || {
                        if gen_c.get() != gen {
                            return;
                        }
                        let (tw, th) = sz_settle.get();
                        let mismatched = {
                            let s = sf_settle.borrow();
                            s.width != tw || s.height != th
                        };
                        if mismatched {
                            if let Some(b) = b_settle.borrow().as_ref() {
                                if let Some(host) = b.host() {
                                    host.was_resized();
                                    host.invalidate(PaintElementType::VIEW);
                                }
                            }
                        }
                    },
                );
            }
        });
    }

    {
        let browser_c = browser_slot.clone();
        area.connect_motion_notify_event(move |_w, ev| {
            if let Some(b) = browser_c.borrow().as_ref() {
                if let Some(host) = b.host() {
                    let (x, y) = ev.position();
                    let me = MouseEvent {
                        x: x as c_int,
                        y: y as c_int,
                        modifiers: gdk_modifiers_to_cef(ev.state()),
                    };
                    host.send_mouse_move_event(Some(&me), 0);
                }
            }
            gtk::glib::Propagation::Proceed
        });
    }

    {
        let browser_c = browser_slot.clone();
        area.connect_leave_notify_event(move |_w, ev| {
            if let Some(b) = browser_c.borrow().as_ref() {
                if let Some(host) = b.host() {
                    let (x, y) = ev.position();
                    let me = MouseEvent {
                        x: x as c_int,
                        y: y as c_int,
                        modifiers: gdk_modifiers_to_cef(ev.state()),
                    };
                    host.send_mouse_move_event(Some(&me), 1);
                }
            }
            gtk::glib::Propagation::Proceed
        });
    }

    {
        let browser_c = browser_slot.clone();
        area.connect_button_press_event(move |w, ev| {
            if ev.button() == 8 {
                if let Some(b) = browser_c.borrow().as_ref() {
                    b.go_back();
                }
                return gtk::glib::Propagation::Stop;
            }
            if ev.button() == 9 {
                if let Some(b) = browser_c.borrow().as_ref() {
                    b.go_forward();
                }
                return gtk::glib::Propagation::Stop;
            }
            w.grab_focus();
            if let Some(b) = browser_c.borrow().as_ref() {
                if let Some(host) = b.host() {
                    host.set_focus(1);
                    let (x, y) = ev.position();
                    let me = MouseEvent {
                        x: x as c_int,
                        y: y as c_int,
                        modifiers: gdk_modifiers_to_cef(ev.state()),
                    };
                    let btn = match ev.button() {
                        1 => MouseButtonType::LEFT,
                        2 => MouseButtonType::MIDDLE,
                        3 => MouseButtonType::RIGHT,
                        _ => MouseButtonType::LEFT,
                    };
                    let clicks = match ev.event_type() {
                        gtk::gdk::EventType::DoubleButtonPress => 2,
                        gtk::gdk::EventType::TripleButtonPress => 3,
                        _ => 1,
                    };
                    host.send_mouse_click_event(Some(&me), btn, 0, clicks);
                }
            }
            gtk::glib::Propagation::Stop
        });
    }

    {
        let browser_c = browser_slot.clone();
        area.connect_button_release_event(move |_w, ev| {
            if ev.button() == 8 || ev.button() == 9 {
                return gtk::glib::Propagation::Stop;
            }
            if let Some(b) = browser_c.borrow().as_ref() {
                if let Some(host) = b.host() {
                    let (x, y) = ev.position();
                    let me = MouseEvent {
                        x: x as c_int,
                        y: y as c_int,
                        modifiers: gdk_modifiers_to_cef(ev.state()),
                    };
                    let btn = match ev.button() {
                        1 => MouseButtonType::LEFT,
                        2 => MouseButtonType::MIDDLE,
                        3 => MouseButtonType::RIGHT,
                        _ => MouseButtonType::LEFT,
                    };
                    host.send_mouse_click_event(Some(&me), btn, 1, 1);
                }
            }
            gtk::glib::Propagation::Stop
        });
    }

    {
        let browser_c = browser_slot.clone();
        let sc_scroll = shortcut_ctx.clone();
        area.connect_scroll_event(move |_w, ev| {
            let state = ev.state();
            if state.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
                if let Some((_, ref proxy)) = sc_scroll {
                    match ev.direction() {
                        gtk::gdk::ScrollDirection::Up => {
                            let _ = proxy.send_event(AppEvent::ZoomIn);
                            return gtk::glib::Propagation::Stop;
                        }
                        gtk::gdk::ScrollDirection::Down => {
                            let _ = proxy.send_event(AppEvent::ZoomOut);
                            return gtk::glib::Propagation::Stop;
                        }
                        gtk::gdk::ScrollDirection::Smooth => {
                            let (_, sdy) = ev.delta();
                            if sdy < -0.05 {
                                let _ = proxy.send_event(AppEvent::ZoomIn);
                                return gtk::glib::Propagation::Stop;
                            } else if sdy > 0.05 {
                                let _ = proxy.send_event(AppEvent::ZoomOut);
                                return gtk::glib::Propagation::Stop;
                            }
                        }
                        _ => {}
                    }
                }
            }
            if let Some(b) = browser_c.borrow().as_ref() {
                if let Some(host) = b.host() {
                    let (x, y) = ev.position();
                    let me = MouseEvent {
                        x: x as c_int,
                        y: y as c_int,
                        modifiers: gdk_modifiers_to_cef(state),
                    };
                    let (dx, dy) = match ev.direction() {
                        gtk::gdk::ScrollDirection::Up => (0, 120),
                        gtk::gdk::ScrollDirection::Down => (0, -120),
                        gtk::gdk::ScrollDirection::Left => (120, 0),
                        gtk::gdk::ScrollDirection::Right => (-120, 0),
                        gtk::gdk::ScrollDirection::Smooth => {
                            let (sdx, sdy) = ev.delta();
                            ((-sdx * 120.0) as c_int, (-sdy * 120.0) as c_int)
                        }
                        _ => (0, 0),
                    };
                    if dx != 0 || dy != 0 {
                        host.send_mouse_wheel_event(Some(&me), dx, dy);
                    }
                }
            }
            gtk::glib::Propagation::Stop
        });
    }

    {
        let browser_c = browser_slot.clone();
        area.connect_key_press_event(move |_w, ev| {
            use gtk::gdk::keys::constants as keys;
            let keyval = ev.keyval();
            let state = ev.state();
            let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
            let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
            let alt = state.contains(gtk::gdk::ModifierType::MOD1_MASK);

            if let Some((_, ref proxy)) = shortcut_ctx {
                if ctrl && matches!(keyval, keys::plus | keys::equal | keys::KP_Add) {
                    let _ = proxy.send_event(AppEvent::ZoomIn);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && matches!(keyval, keys::minus | keys::underscore | keys::KP_Subtract) {
                    let _ = proxy.send_event(AppEvent::ZoomOut);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && matches!(keyval, keys::_0 | keys::KP_0) {
                    let _ = proxy.send_event(AppEvent::ZoomReset);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && !shift && matches!(keyval, keys::f | keys::F) {
                    let _ = proxy.send_event(AppEvent::OpenFindBar);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && !shift && matches!(keyval, keys::d | keys::D) {
                    let _ = proxy.send_event(AppEvent::ToggleBookmarkCurrent);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && shift && matches!(keyval, keys::o | keys::O) {
                    let _ = proxy.send_event(AppEvent::OpenBookmarks);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && shift && matches!(keyval, keys::h | keys::H) {
                    let _ = proxy.send_event(AppEvent::OpenHistoryPage);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && shift && matches!(keyval, keys::s | keys::S) {
                    let _ = proxy.send_event(AppEvent::ToggleSplitView);
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && !shift && matches!(keyval, keys::q | keys::Q) {
                    let _ = proxy.send_event(AppEvent::Quit);
                    return gtk::glib::Propagation::Stop;
                }
                let is_global_shortcut = keyval == keys::F12
                    || (ctrl && shift && matches!(keyval, keys::i | keys::I | keys::m | keys::M | keys::t | keys::T | keys::b | keys::B))
                    || (ctrl && !shift && matches!(keyval, keys::k | keys::K | keys::l | keys::L | keys::h | keys::H | keys::j | keys::J | keys::comma | keys::t | keys::T | keys::w | keys::W | keys::b | keys::B | keys::r | keys::R))
                    || (alt && matches!(keyval, keys::Left | keys::Right));
                if is_global_shortcut {
                    // Handled once by tao's WindowEvent::KeyboardInput; do not double-trigger or pass to CEF.
                    return gtk::glib::Propagation::Stop;
                }
            }

            if let Some(b) = browser_c.borrow().as_ref() {
                if let Some(host) = b.host() {
                    let modifiers = gdk_modifiers_to_cef(state);
                    let vkey = gdk_keyval_to_vkey(keyval);
                    let raw_char = keyval.to_unicode().map(|c| c as u16).unwrap_or(0);

                    let mut key_ev = KeyEvent {
                        size: std::mem::size_of::<cef::sys::_cef_key_event_t>(),
                        type_: KeyEventType::RAWKEYDOWN,
                        modifiers,
                        windows_key_code: vkey,
                        native_key_code: ev.hardware_keycode() as c_int,
                        is_system_key: 0,
                        character: raw_char,
                        unmodified_character: raw_char,
                        focus_on_editable_field: 0,
                    };
                    host.send_key_event(Some(&key_ev));

                    if !ctrl && !alt {
                        if keyval == keys::Return || keyval == keys::KP_Enter {
                            key_ev.type_ = KeyEventType::CHAR;
                            key_ev.windows_key_code = 0x0D;
                            key_ev.character = '\r' as u16;
                            key_ev.unmodified_character = '\r' as u16;
                            host.send_key_event(Some(&key_ev));
                        } else if let Some(ch) = keyval.to_unicode() {
                            if !ch.is_control() {
                                key_ev.type_ = KeyEventType::CHAR;
                                key_ev.windows_key_code = ch as c_int;
                                key_ev.character = ch as u16;
                                key_ev.unmodified_character = ch as u16;
                                host.send_key_event(Some(&key_ev));
                            }
                        }
                    }
                }
            }
            gtk::glib::Propagation::Stop
        });
    }

    {
        let browser_c = browser_slot.clone();
        area.connect_key_release_event(move |_w, ev| {
            if let Some(b) = browser_c.borrow().as_ref() {
                if let Some(host) = b.host() {
                    let keyval = ev.keyval();
                    let modifiers = gdk_modifiers_to_cef(ev.state());
                    let vkey = gdk_keyval_to_vkey(keyval);
                    let raw_char = keyval.to_unicode().map(|c| c as u16).unwrap_or(0);
                    let key_ev = KeyEvent {
                        size: std::mem::size_of::<cef::sys::_cef_key_event_t>(),
                        type_: KeyEventType::KEYUP,
                        modifiers,
                        windows_key_code: vkey,
                        native_key_code: ev.hardware_keycode() as c_int,
                        is_system_key: 0,
                        character: raw_char,
                        unmodified_character: raw_char,
                        focus_on_editable_field: 0,
                    };
                    host.send_key_event(Some(&key_ev));
                }
            }
            gtk::glib::Propagation::Stop
        });
    }

    {
        let browser_c = browser_slot.clone();
        area.connect_focus_in_event(move |_w, _| {
            if let Some(b) = browser_c.borrow().as_ref() {
                if let Some(host) = b.host() {
                    host.set_focus(1);
                }
            }
            gtk::glib::Propagation::Proceed
        });
    }

    {
        let browser_c = browser_slot;
        area.connect_focus_out_event(move |_w, _| {
            if let Some(b) = browser_c.borrow().as_ref() {
                if let Some(host) = b.host() {
                    host.set_focus(0);
                }
            }
            gtk::glib::Propagation::Proceed
        });
    }
}

wrap_display_handler! {
    struct ShoclawDisplayHandler {
        tab_id: u64,
        proxy: EventLoopProxy<AppEvent>,
    }

    impl DisplayHandler {
        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let Some(t) = title {
                let s = t.to_string();
                if !s.is_empty() {
                    let _ = self.proxy.send_event(AppEvent::TitleChanged {
                        tab_id: self.tab_id,
                        title: s,
                    });
                }
            }
        }

        fn on_address_change(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            url: Option<&CefString>,
        ) {
            let is_main = frame.map(|f| f.is_main() != 0).unwrap_or(true);
            if is_main {
                if let Some(u) = url {
                    let s = u.to_string();
                    if !s.is_empty() {
                        let _ = self.proxy.send_event(AppEvent::UrlChanged {
                            tab_id: self.tab_id,
                            url: s,
                        });
                    }
                }
            }
        }
        fn on_favicon_urlchange(
            &self,
            _browser: Option<&mut Browser>,
            icon_urls: Option<&mut CefStringList>,
        ) {
            if let Some(list) = icon_urls {
                if let Some(icon_url) = list
                    .clone()
                    .into_iter()
                    .find(|u| u.starts_with("http://") || u.starts_with("https://"))
                {
                    let _ = self.proxy.send_event(AppEvent::FaviconChanged {
                        tab_id: self.tab_id,
                        icon_url,
                    });
                }
            }
        }

        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: c_int,
        ) -> c_int {
            let Some(msg) = message else { return 0; };
            let text = msg.to_string();
            if let Some(audio_flag) = text.strip_prefix("__SHOCLAW_AUDIO__:") {
                let playing = audio_flag.trim() == "1";
                let _ = self.proxy.send_event(AppEvent::AudioState {
                    tab_id: self.tab_id,
                    playing,
                });
                return 1;
            }
            if let Some(pw_payload) = text.strip_prefix("__SHOCLAW_PW__:") {
                #[derive(serde::Deserialize)]
                struct CapturedCred {
                    origin: String,
                    username: String,
                    password: String,
                }
                if let Ok(cred) = serde_json::from_str::<CapturedCred>(pw_payload) {
                    if !cred.origin.is_empty() && !cred.password.is_empty() {
                        let _ = self.proxy.send_event(AppEvent::OfferSavePassword {
                            origin: cred.origin,
                            username: cred.username,
                            password: cred.password,
                        });
                    }
                }
                return 1;
            }
            let Some(payload) = text.strip_prefix("__SHOCLAW_TR__:") else {
                return 0;
            };
            #[derive(serde::Deserialize)]
            struct TrBatch {
                lang: String,
                offset: usize,
                texts: Vec<String>,
            }
            if let Ok(batch) = serde_json::from_str::<TrBatch>(payload) {
                let tab_id = self.tab_id;
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    if let Some(translated) = translate_batch_via_curl(&batch.lang, &batch.texts) {
                        let _ = proxy.send_event(AppEvent::ApplyTranslation {
                            tab_id,
                            offset: batch.offset,
                            items: translated,
                        });
                    }
                });
            }
            1
        }
    }
}

fn translate_batch_via_curl(target_lang: &str, texts: &[String]) -> Option<Vec<String>> {
    if texts.is_empty() {
        return None;
    }
    let sep = "\n@@SHOCLAW_SEP@@\n";
    let joined = texts.join(sep);
    let output = std::process::Command::new("curl")
        .args([
            "-sS",
            "--max-time",
            "8",
            "-G",
            "https://translate.googleapis.com/translate_a/single",
            "--data-urlencode",
            "client=gtx",
            "--data-urlencode",
            "sl=auto",
            "--data-urlencode",
            &format!("tl={}", target_lang),
            "--data-urlencode",
            "dt=t",
            "--data-urlencode",
            &format!("q={}", joined),
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let sentences = val.get(0)?.as_array()?;
    let mut full = String::new();
    for seg in sentences {
        if let Some(s) = seg.get(0).and_then(|v| v.as_str()) {
            full.push_str(s);
        }
    }
    let parts: Vec<String> = full
        .split("@@SHOCLAW_SEP@@")
        .map(|s| s.trim().to_string())
        .collect();
    if parts.len() == texts.len() {
        Some(parts)
    } else {
        // Fallback: translate individually if separator was altered
        None
    }
}

static CANCEL_DOWNLOAD_IDS: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
static FORCE_SAVE_DIALOG: AtomicBool = AtomicBool::new(false);

pub fn cancel_download(id: u64) {
    if let Ok(mut set) = CANCEL_DOWNLOAD_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.insert(id);
    }
}

pub fn request_save_dialog_next() {
    FORCE_SAVE_DIALOG.store(true, Ordering::Relaxed);
}

fn take_cancel_request(id: u64) -> bool {
    if let Ok(mut set) = CANCEL_DOWNLOAD_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.remove(&id)
    } else {
        false
    }
}

wrap_download_handler! {
    struct ShoclawDownloadHandler {
        proxy: EventLoopProxy<AppEvent>,
    }

    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _url: Option<&CefString>,
            _request_method: Option<&CefString>,
        ) -> c_int {
            1
        }

        fn on_before_download(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> c_int {
            let raw_name = suggested_name
                .map(|s| s.to_string())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "download.bin".to_string());

            let dl_id = download_item.as_ref().map(|d| d.id() as u64).unwrap_or(1);
            let url = download_item
                .as_ref()
                .map(|d| CefString::from(&d.url()).to_string())
                .unwrap_or_default();
            let total_bytes = download_item
                .as_ref()
                .map(|d| d.total_bytes().max(0) as u64)
                .unwrap_or(0);

            let force_dialog = FORCE_SAVE_DIALOG.swap(false, Ordering::Relaxed);
            let ask_dialog = force_dialog || crate::storage::should_ask_where_to_save();

            #[cfg(target_os = "linux")]
            if ask_dialog {
                if let Some(cb) = callback {
                    let cb_cloned = cb.clone();
                    let proxy_c = self.proxy.clone();
                    let name_c = raw_name.clone();
                    let url_c = url.clone();
                    gtk::glib::idle_add_local_once(move || {
                        let chooser = gtk::FileChooserNative::new(
                            Some("Save As"),
                            gtk::Window::NONE,
                            gtk::FileChooserAction::Save,
                            Some("Save"),
                            Some("Cancel"),
                        );
                        chooser.set_do_overwrite_confirmation(true);
                        let _ = chooser.set_current_folder(crate::storage::effective_downloads_dir());
                        chooser.set_current_name(&name_c);
                        let resp = chooser.run();
                        if resp == gtk::ResponseType::Accept {
                            if let Some(path) = chooser.filename() {
                                let dest_str = path.to_string_lossy().to_string();
                                let final_name = path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .map(|s| s.to_string())
                                    .unwrap_or_else(|| name_c.clone());
                                cb_cloned.cont(Some(&CefString::from(dest_str.as_str())), 0);
                                let _ = proxy_c.send_event(AppEvent::DownloadUpdated(DownloadEntry {
                                    id: dl_id,
                                    filename: final_name,
                                    url: url_c,
                                    destination: dest_str,
                                    progress: 0.0,
                                    received_bytes: 0,
                                    total_bytes,
                                    speed_bytes_per_sec: 0,
                                    status: DownloadStatus::InProgress,
                                    started_at: current_time_hhmm(),
                                }));
                            }
                        }
                        chooser.destroy();
                    });
                    return 1;
                }
            }

            let mut dest = crate::storage::effective_downloads_dir().join(&raw_name);
            if dest.exists() {
                dest = crate::storage::effective_downloads_dir()
                    .join(format!("{}_{}", dl_id % 10000, raw_name));
            }
            let dest_str = dest.to_string_lossy().to_string();

            if let Some(cb) = callback {
                cb.cont(Some(&CefString::from(dest_str.as_str())), 0);
            }

            let _ = self.proxy.send_event(AppEvent::DownloadUpdated(DownloadEntry {
                id: dl_id,
                filename: raw_name,
                url,
                destination: dest_str,
                progress: 0.0,
                received_bytes: 0,
                total_bytes,
                speed_bytes_per_sec: 0,
                status: DownloadStatus::InProgress,
                started_at: current_time_hhmm(),
            }));

            1
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            let Some(item) = download_item else {
                return;
            };
            if item.is_valid() == 0 {
                return;
            }
            let dl_id = item.id() as u64;
            let cancel_requested = take_cancel_request(dl_id);
            if cancel_requested {
                if let Some(cb) = callback {
                    cb.cancel();
                }
            }

            let full_path = CefString::from(&item.full_path()).to_string();
            let filename = std::path::Path::new(&full_path)
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    let s = CefString::from(&item.suggested_file_name()).to_string();
                    if s.is_empty() {
                        "download.bin".to_string()
                    } else {
                        s
                    }
                });

            let url = CefString::from(&item.url()).to_string();
            let received = item.received_bytes().max(0) as u64;
            let pct = item.percent_complete();
            let total = item.total_bytes();
            let progress = if item.is_complete() != 0 {
                1.0
            } else if pct >= 0 {
                (pct as f64) / 100.0
            } else if total > 0 {
                (received as f64) / (total as f64)
            } else {
                0.0
            };

            let status = if cancel_requested || item.is_canceled() != 0 {
                DownloadStatus::Canceled
            } else if item.is_complete() != 0 {
                DownloadStatus::Completed
            } else if item.is_interrupted() != 0 {
                DownloadStatus::Failed
            } else {
                DownloadStatus::InProgress
            };

            let speed = if status == DownloadStatus::InProgress {
                item.current_speed().max(0) as u64
            } else {
                0
            };
            let _ = self.proxy.send_event(AppEvent::DownloadUpdated(DownloadEntry {
                id: dl_id,
                filename,
                url,
                destination: full_path,
                progress,
                received_bytes: received,
                total_bytes: total.max(0) as u64,
                speed_bytes_per_sec: speed,
                status,
                started_at: current_time_hhmm(),
            }));
        }
    }
}

#[cfg(target_os = "linux")]
wrap_render_handler! {
    struct ShoclawRenderHandler {
        size_slot: Rc<Cell<(i32, i32)>>,
        surface: Rc<RefCell<OsrSurface>>,
        drawing_area: gtk::DrawingArea,
    }

    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            if let Some(r) = rect {
                let (w, h) = self.size_slot.get();
                r.x = 0;
                r.y = 0;
                r.width = w.max(100);
                r.height = h.max(100);
            }
        }

        fn screen_info(
            &self,
            _browser: Option<&mut Browser>,
            screen_info: Option<&mut ScreenInfo>,
        ) -> c_int {
            if let Some(si) = screen_info {
                let (w, h) = self.size_slot.get();
                let rect = Rect {
                    x: 0,
                    y: 0,
                    width: w.max(100),
                    height: h.max(100),
                };
                si.device_scale_factor = 1.0;
                si.depth = 32;
                si.depth_per_component = 8;
                si.is_monochrome = 0;
                si.rect = rect.clone();
                si.available_rect = rect;
                return 1;
            }
            0
        }

        fn on_paint(
            &self,
            _browser: Option<&mut Browser>,
            type_: PaintElementType,
            dirty_rects: Option<&[Rect]>,
            buffer: *const u8,
            width: c_int,
            height: c_int,
        ) {
            if type_ == PaintElementType::VIEW {
                let Some(full) = self
                    .surface
                    .borrow_mut()
                    .update_from_bgra(buffer, width, height, dirty_rects)
                else {
                    return;
                };
                if full {
                    self.drawing_area.queue_draw();
                } else if let Some(rects) = dirty_rects {
                    if rects.is_empty() {
                        self.drawing_area.queue_draw();
                    } else {
                        for r in rects {
                            self.drawing_area.queue_draw_area(r.x, r.y, r.width, r.height);
                        }
                    }
                } else {
                    self.drawing_area.queue_draw();
                }
            }
        }
    }
}

wrap_life_span_handler! {
    struct ShoclawLifeSpanHandler {
        tab_id: u64,
        browser_slot: Rc<RefCell<Option<Browser>>>,
        proxy: EventLoopProxy<AppEvent>,
    }

    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(b) = browser {
                let cloned = b.clone();
                if let Some(host) = cloned.host() {
                    host.was_resized();
                }
                if let Ok(mut slot) = self.browser_slot.try_borrow_mut() {
                    *slot = Some(cloned);
                }
            }
        }

        fn on_before_popup(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _popup_id: c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            user_gesture: c_int,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<cef::DictionaryValue>>,
            _no_javascript_access: Option<&mut c_int>,
        ) -> c_int {
            let page_url = frame
                .map(|f| CefString::from(&f.url()).to_string())
                .or_else(|| {
                    browser
                        .and_then(|b| b.main_frame())
                        .map(|f| CefString::from(&f.url()).to_string())
                })
                .unwrap_or_default();
            let page_host = crate::filter::extract_host_lower(&page_url).unwrap_or_default();

            let shield_on = crate::filter::is_global_shield_enabled()
                && crate::filter::is_shield_enabled_for_host(&page_host);

            if let Some(u) = target_url {
                let s = u.to_string();
                if s.is_empty() || s == "about:blank" {
                    // Block blank script-spawned ad popunders
                    if shield_on {
                        crate::filter::record_blocked_for_tab(self.tab_id);
                        return 1;
                    }
                    return 0;
                }
                // Check adblock filter rules first
                if crate::filter::should_block_request(&s, Some(&page_host)) {
                    crate::filter::record_blocked_for_tab(self.tab_id);
                    return 1;
                }
                // Block unsolicited popups or cross-origin popunder windows when adblock is enabled
                if shield_on {
                    let target_host = crate::filter::extract_host_lower(&s).unwrap_or_default();
                    let same_site = !page_host.is_empty()
                        && (target_host == page_host
                            || target_host.ends_with(&format!(".{}", page_host))
                            || page_host.ends_with(&format!(".{}", target_host)));
                    if user_gesture == 0 && !same_site {
                        crate::filter::record_blocked_for_tab(self.tab_id);
                        return 1;
                    }
                    if target_disposition == WindowOpenDisposition::NEW_POPUP
                        && !same_site
                        && !target_host.contains("google.com")
                        && !target_host.contains("github.com")
                        && !target_host.contains("microsoftonline.com")
                        && !target_host.contains("apple.com")
                        && !target_host.contains("discord.com")
                    {
                        crate::filter::record_blocked_for_tab(self.tab_id);
                        return 1;
                    }
                }
                let _ = self.proxy.send_event(AppEvent::OpenUrlInNewTab(s));
                return 1;
            }
            1
        }

        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            if let Ok(mut slot) = self.browser_slot.try_borrow_mut() {
                *slot = None;
            }
        }
    }
}

wrap_load_handler! {
    struct ShoclawLoadHandler {
        tab_id: u64,
        main_loading: Arc<AtomicBool>,
        proxy: EventLoopProxy<AppEvent>,
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: c_int,
            can_go_back: c_int,
            can_go_forward: c_int,
        ) {
            let main_is_loading = if is_loading == 0 {
                self.main_loading.store(false, Ordering::Relaxed);
                false
            } else {
                self.main_loading.load(Ordering::Relaxed)
            };
            let _ = self.proxy.send_event(AppEvent::NavStateChanged {
                tab_id: self.tab_id,
                is_loading: main_is_loading,
                can_go_back: can_go_back != 0,
                can_go_forward: can_go_forward != 0,
            });
        }

        fn on_load_start(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition_type: cef::TransitionType,
        ) {
            if frame.map(|f| f.is_main() != 0).unwrap_or(false) {
                self.main_loading.store(true, Ordering::Relaxed);
                let can_back = browser.as_ref().map(|b| b.can_go_back() != 0).unwrap_or(false);
                let can_fwd = browser.as_ref().map(|b| b.can_go_forward() != 0).unwrap_or(false);
                let _ = self.proxy.send_event(AppEvent::NavStateChanged {
                    tab_id: self.tab_id,
                    is_loading: true,
                    can_go_back: can_back,
                    can_go_forward: can_fwd,
                });
            }
        }

        fn on_load_error(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _error_code: cef::Errorcode,
            _error_text: Option<&CefString>,
            _failed_url: Option<&CefString>,
        ) {
            if frame.map(|f| f.is_main() != 0).unwrap_or(false) {
                self.main_loading.store(false, Ordering::Relaxed);
                let can_back = browser.as_ref().map(|b| b.can_go_back() != 0).unwrap_or(false);
                let can_fwd = browser.as_ref().map(|b| b.can_go_forward() != 0).unwrap_or(false);
                let _ = self.proxy.send_event(AppEvent::NavStateChanged {
                    tab_id: self.tab_id,
                    is_loading: false,
                    can_go_back: can_back,
                    can_go_forward: can_fwd,
                });
            }
        }

        fn on_load_end(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _http_status_code: c_int,
        ) {
            let Some(f) = frame else { return; };
            if f.is_main() == 0 {
                return;
            }
            self.main_loading.store(false, Ordering::Relaxed);
            let can_back = browser.as_ref().map(|b| b.can_go_back() != 0).unwrap_or(false);
            let can_fwd = browser.as_ref().map(|b| b.can_go_forward() != 0).unwrap_or(false);
            let _ = self.proxy.send_event(AppEvent::NavStateChanged {
                tab_id: self.tab_id,
                is_loading: false,
                can_go_back: can_back,
                can_go_forward: can_fwd,
            });
            let url = CefString::from(&f.url()).to_string();
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return;
            }
            let observer_js = CefString::from(
                r#"(function(){
                    if (window.__shoclawPwHooked) return;
                    window.__shoclawPwHooked = true;
                    let lastSent = '';
                    function findUserNear(pwEl) {
                        const root = pwEl.form || pwEl.closest('form') || document;
                        const inputs = Array.from(root.querySelectorAll('input')).filter(i => {
                            const t = (i.type || 'text').toLowerCase();
                            return t === 'email' || t === 'text' || t === 'tel' || t === 'username';
                        });
                        const idx = Array.from(root.querySelectorAll('input')).indexOf(pwEl);
                        const all = Array.from(root.querySelectorAll('input'));
                        for (let j = idx - 1; j >= 0; j--) {
                            const t = (all[j].type || 'text').toLowerCase();
                            if ((t === 'email' || t === 'text' || t === 'tel') && all[j].value && all[j].value.trim()) {
                                return all[j].value.trim();
                            }
                        }
                        for (const inp of inputs) {
                            if (inp.value && inp.value.trim()) return inp.value.trim();
                        }
                        return '';
                    }
                    function capture() {
                        const pws = Array.from(document.querySelectorAll('input[type="password"]'));
                        for (const pw of pws) {
                            if (pw.value && pw.value.length > 0) {
                                const user = findUserNear(pw);
                                const sig = location.origin + '|' + user + '|' + pw.value;
                                if (sig !== lastSent) {
                                    lastSent = sig;
                                    console.log('__SHOCLAW_PW__:' + JSON.stringify({
                                        origin: location.origin,
                                        username: user,
                                        password: pw.value
                                    }));
                                }
                                break;
                            }
                        }
                    }
                    document.addEventListener('submit', capture, true);
                    document.addEventListener('click', function(e) {
                        const btn = e.target && e.target.closest ? e.target.closest('button,input[type="submit"]') : null;
                        if (btn) capture();
                    }, true);
                    document.addEventListener('keydown', function(e) {
                        if (e.key === 'Enter' && e.target && e.target.tagName === 'INPUT') capture();
                    }, true);

                    if (!window.__shoclawAudioHooked) {
                        window.__shoclawAudioHooked = true;
                        let lastAudio = false;
                        function checkAudio() {
                            const media = document.querySelectorAll('audio,video');
                            let playing = false;
                            for (const m of media) {
                                if (!m.paused && !m.ended && m.readyState >= 2 && m.volume > 0 && !m.muted) {
                                    playing = true;
                                    break;
                                }
                            }
                            if (playing !== lastAudio) {
                                lastAudio = playing;
                                console.log('__SHOCLAW_AUDIO__:' + (playing ? '1' : '0'));
                            }
                        }
                        for (const ev of ['play', 'playing', 'pause', 'ended', 'emptied', 'volumechange']) {
                            document.addEventListener(ev, checkAudio, true);
                        }
                        setInterval(checkAudio, 1500);
                        checkAudio();
                    }
                })();"#,
            );
            let empty = CefString::from("");
            f.execute_java_script(Some(&observer_js), Some(&empty), 0);
            let _ = self.proxy.send_event(AppEvent::PageLoadedForAutofill {
                tab_id: self.tab_id,
                url,
            });
        }
    }
}

wrap_resource_request_handler! {
    struct ShoclawResourceRequestHandler {
        tab_id: u64,
    }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let Some(req) = request else {
                return ReturnValue::CONTINUE;
            };
            let req_url = CefString::from(&req.url()).to_string();
            let page_host = browser
                .and_then(|b| b.main_frame())
                .map(|f| CefString::from(&f.url()).to_string())
                .and_then(|u| crate::filter::extract_host_lower(&u));
            if crate::filter::should_block_request(&req_url, page_host.as_deref()) {
                crate::filter::record_blocked_for_tab(self.tab_id);
                return ReturnValue::CANCEL;
            }
            if crate::filter::should_send_dnt_gpc() {
                req.set_header_by_name(Some(&CefString::from("DNT")), Some(&CefString::from("1")), 1);
                req.set_header_by_name(
                    Some(&CefString::from("Sec-GPC")),
                    Some(&CefString::from("1")),
                    1,
                );
            }
            ReturnValue::CONTINUE
        }
    }
}

fn is_internal_or_web_scheme(scheme: &str) -> bool {
    matches!(
        scheme,
        "http"
            | "https"
            | "about"
            | "data"
            | "blob"
            | "javascript"
            | "view-source"
            | "devtools"
            | "chrome"
            | "chrome-extension"
            | "file"
            | "shoclaw"
            | "ws"
            | "wss"
    )
}

wrap_request_handler! {
    struct ShoclawRequestHandler {
        tab_id: u64,
        resource_handler: ResourceRequestHandler,
        proxy: EventLoopProxy<AppEvent>,
    }

    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: c_int,
            _is_redirect: c_int,
        ) -> c_int {
            let Some(req) = request else {
                return 0;
            };
            let url = CefString::from(&req.url()).to_string();
            if let Some((raw_scheme, _)) = url.split_once(':') {
                let scheme = raw_scheme.trim().to_ascii_lowercase();
                if !scheme.is_empty()
                    && scheme
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
                    && !is_internal_or_web_scheme(&scheme)
                {
                    let origin = frame
                        .map(|f| CefString::from(&f.url()).to_string())
                        .and_then(|u| crate::filter::extract_host_lower(&u))
                        .unwrap_or_else(|| "This website".to_string());
                    let _ = self.proxy.send_event(AppEvent::ConfirmExternalProtocol {
                        scheme,
                        url,
                        origin,
                    });
                    return 1;
                }
            }
            0
        }

        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            is_navigation: c_int,
            _is_download: c_int,
            _request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut c_int>,
        ) -> Option<ResourceRequestHandler> {
            if is_navigation != 0 {
                crate::filter::reset_tab_blocked_count(self.tab_id);
                return None;
            }
            Some(self.resource_handler.clone())
        }
    }
}

fn cef_permission_bits_to_kind(bits: u32) -> Option<SitePermissionKind> {
    // CEF cef_permission_request_types_t bitmask values
    const NOTIFICATIONS: u32 = 1 << 11;
    const GEOLOCATION: u32 = 1 << 7;
    const MIC_STREAM: u32 = 1 << 8;
    const CAMERA_STREAM: u32 = 1 << 3;
    const CLIPBOARD: u32 = 1 << 4;
    if bits & NOTIFICATIONS != 0 {
        Some(SitePermissionKind::Notifications)
    } else if bits & CAMERA_STREAM != 0 {
        Some(SitePermissionKind::Camera)
    } else if bits & MIC_STREAM != 0 {
        Some(SitePermissionKind::Microphone)
    } else if bits & GEOLOCATION != 0 {
        Some(SitePermissionKind::Location)
    } else if bits & CLIPBOARD != 0 {
        Some(SitePermissionKind::Clipboard)
    } else {
        None
    }
}

wrap_permission_handler! {
    struct ShoclawPermissionHandler;

    impl PermissionHandler {
        fn on_request_media_access_permission(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut MediaAccessCallback>,
        ) -> c_int {
            let Some(cb) = callback else { return 0; };
            let origin = requesting_origin.map(|s| s.to_string()).unwrap_or_default();
            let Some(host) = crate::filter::extract_host_lower(&origin) else { return 0; };
            let prefs = SitePrefsStore::load();
            let mut allowed: u32 = 0;
            // CEF_MEDIA_PERMISSION_DEVICE_AUDIO_CAPTURE = 1, DEVICE_VIDEO_CAPTURE = 2
            if requested_permissions & 1 != 0 {
                match prefs.permission(&host, SitePermissionKind::Microphone) {
                    PermissionState::Allow => allowed |= 1,
                    PermissionState::Block => {}
                    PermissionState::Ask => return 0,
                }
            }
            if requested_permissions & 2 != 0 {
                match prefs.permission(&host, SitePermissionKind::Camera) {
                    PermissionState::Allow => allowed |= 2,
                    PermissionState::Block => {}
                    PermissionState::Ask => return 0,
                }
            }
            if allowed != 0 {
                cb.cont(allowed);
            } else {
                cb.cancel();
            }
            1
        }

        fn on_show_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            _prompt_id: u64,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> c_int {
            let Some(cb) = callback else { return 0; };
            let origin = requesting_origin.map(|s| s.to_string()).unwrap_or_default();
            let Some(host) = crate::filter::extract_host_lower(&origin) else { return 0; };
            let Some(kind) = cef_permission_bits_to_kind(requested_permissions) else {
                return 0;
            };
            let prefs = SitePrefsStore::load();
            match prefs.permission(&host, kind) {
                PermissionState::Allow => {
                    cb.cont(PermissionRequestResult::ACCEPT);
                    1
                }
                PermissionState::Block => {
                    cb.cont(PermissionRequestResult::DENY);
                    1
                }
                PermissionState::Ask => 0,
            }
        }
    }
}

#[cfg(target_os = "linux")]
wrap_context_menu_handler! {
    struct ShoclawContextMenuHandler {
        host_widget: gtk::DrawingArea,
        proxy: EventLoopProxy<AppEvent>,
    }

    impl ContextMenuHandler {
        fn run_context_menu(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            _model: Option<&mut MenuModel>,
            callback: Option<&mut RunContextMenuCallback>,
        ) -> c_int {
            if let Some(cb) = callback {
                cb.cancel();
            }
            let Some(p) = params else {
                return 1;
            };
            let x = p.xcoord();
            let y = p.ycoord();
            let link_url = CefString::from(&p.link_url()).to_string();
            let source_url = CefString::from(&p.source_url()).to_string();
            let page_url = CefString::from(&p.page_url()).to_string();
            let selection = CefString::from(&p.selection_text()).to_string();
            let has_image = p.has_image_contents() != 0 || !source_url.is_empty();
            let is_editable = p.is_editable() != 0;

            let can_back = browser.as_ref().map(|b| b.can_go_back() != 0).unwrap_or(false);
            let can_fwd = browser.as_ref().map(|b| b.can_go_forward() != 0).unwrap_or(false);
            let browser_c = browser.map(|b| b.clone());
            let frame_c = frame.map(|f| f.clone());
            let host_w = self.host_widget.clone();
            let proxy = self.proxy.clone();

            gtk::glib::idle_add_local_once(move || {
                use crate::ui::icons;

                let pop = gtk::Popover::new(Some(&host_w));
                pop.style_context().add_class("shoclaw-popover");
                pop.set_position(gtk::PositionType::Bottom);
                pop.set_pointing_to(&gtk::gdk::Rectangle::new(x.max(1), y.max(1), 1, 1));

                let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
                menu.set_border_width(6);
                menu.set_size_request(235, -1);

                // Top Firefox-style 4-icon navigation bar: Back, Forward, Reload, Bookmark
                let nav_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
                nav_row.set_homogeneous(true);
                let make_nav = |svg: &str, tip: &str, enabled: bool| {
                    let b = gtk::Button::new();
                    b.style_context().add_class("shoclaw-icon-btn");
                    b.set_relief(gtk::ReliefStyle::None);
                    let col = if enabled { "#fb923c" } else { "#52525b" };
                    b.set_image(Some(&icons::svg_image_colored(svg, 14, col)));
                    b.set_tooltip_text(Some(tip));
                    b.set_sensitive(enabled);
                    b
                };

                let b_back = make_nav(icons::ICON_BACK, "Back", can_back);
                let b_fwd = make_nav(icons::ICON_FORWARD, "Forward", can_fwd);
                let b_rel = make_nav(icons::ICON_RELOAD, "Reload", true);
                let b_star = make_nav(icons::ICON_STAR, "Bookmark Page", true);

                {
                    let p_c = proxy.clone();
                    let pc = pop.clone();
                    b_back.connect_clicked(move |_| {
                        pc.popdown();
                        let _ = p_c.send_event(AppEvent::GoBack);
                    });
                }
                {
                    let p_c = proxy.clone();
                    let pc = pop.clone();
                    b_fwd.connect_clicked(move |_| {
                        pc.popdown();
                        let _ = p_c.send_event(AppEvent::GoForward);
                    });
                }
                {
                    let p_c = proxy.clone();
                    let pc = pop.clone();
                    b_rel.connect_clicked(move |_| {
                        pc.popdown();
                        let _ = p_c.send_event(AppEvent::Reload);
                    });
                }
                {
                    let p_c = proxy.clone();
                    let pc = pop.clone();
                    b_star.connect_clicked(move |_| {
                        pc.popdown();
                        let _ = p_c.send_event(AppEvent::ToggleBookmarkCurrent);
                    });
                }

                nav_row.pack_start(&b_back, true, true, 0);
                nav_row.pack_start(&b_fwd, true, true, 0);
                nav_row.pack_start(&b_rel, true, true, 0);
                nav_row.pack_start(&b_star, true, true, 0);
                menu.pack_start(&nav_row, false, false, 2);

                let add_sep = |m: &gtk::Box| {
                    let s = gtk::Separator::new(gtk::Orientation::Horizontal);
                    s.style_context().add_class("shoclaw-divider");
                    m.pack_start(&s, false, false, 3);
                };
                let add_item = |m: &gtk::Box, label: &str| {
                    let b = gtk::Button::with_label(label);
                    b.style_context().add_class("shoclaw-menu-item");
                    b.set_relief(gtk::ReliefStyle::None);
                    if let Some(l) = b.child().and_then(|c| c.downcast::<gtk::Label>().ok()) {
                        l.set_xalign(0.0);
                    }
                    m.pack_start(&b, false, false, 0);
                    b
                };

                add_sep(&menu);

                // Link actions
                if !link_url.is_empty() {
                    let open_link = add_item(&menu, "Open Link in New Tab");
                    let copy_link = add_item(&menu, "Copy Link Address");
                    let save_link = add_item(&menu, "Save Link As...");
                    {
                        let u = link_url.clone();
                        let p_c = proxy.clone();
                        let pc = pop.clone();
                        open_link.connect_clicked(move |_| {
                            pc.popdown();
                            let _ = p_c.send_event(AppEvent::OpenUrlInNewTab(u.clone()));
                        });
                    }
                    {
                        let u = link_url.clone();
                        let pc = pop.clone();
                        copy_link.connect_clicked(move |_| {
                            let clip = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
                            clip.set_text(&u);
                            pc.popdown();
                        });
                    }
                    {
                        let u = link_url.clone();
                        let b_dl = browser_c.clone();
                        let pc = pop.clone();
                        save_link.connect_clicked(move |_| {
                            pc.popdown();
                            if let Some(ref b) = b_dl {
                                if let Some(host) = b.host() {
                                    request_save_dialog_next();
                                    host.start_download(Some(&CefString::from(u.as_str())));
                                }
                            }
                        });
                    }
                    add_sep(&menu);
                }

                // Image / Media actions (Save Image As...)
                if has_image && !source_url.is_empty() {
                    let save_img = add_item(&menu, "Save Image As...");
                    let open_img = add_item(&menu, "Open Image in New Tab");
                    let copy_img = add_item(&menu, "Copy Image Address");
                    {
                        let u = source_url.clone();
                        let b_dl = browser_c.clone();
                        let pc = pop.clone();
                        save_img.connect_clicked(move |_| {
                            pc.popdown();
                            if let Some(ref b) = b_dl {
                                if let Some(host) = b.host() {
                                    request_save_dialog_next();
                                    host.start_download(Some(&CefString::from(u.as_str())));
                                }
                            }
                        });
                    }
                    {
                        let u = source_url.clone();
                        let p_c = proxy.clone();
                        let pc = pop.clone();
                        open_img.connect_clicked(move |_| {
                            pc.popdown();
                            let _ = p_c.send_event(AppEvent::OpenUrlInNewTab(u.clone()));
                        });
                    }
                    {
                        let u = source_url.clone();
                        let pc = pop.clone();
                        copy_img.connect_clicked(move |_| {
                            let clip = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
                            clip.set_text(&u);
                            pc.popdown();
                        });
                    }
                    add_sep(&menu);
                }

                // Editable field actions
                if is_editable {
                    let cut_b = add_item(&menu, "Cut");
                    let copy_b = add_item(&menu, "Copy");
                    let paste_b = add_item(&menu, "Paste");
                    {
                        let f_c = frame_c.clone();
                        let pc = pop.clone();
                        cut_b.connect_clicked(move |_| {
                            pc.popdown();
                            if let Some(ref f) = f_c {
                                f.cut();
                            }
                        });
                    }
                    {
                        let f_c = frame_c.clone();
                        let pc = pop.clone();
                        copy_b.connect_clicked(move |_| {
                            pc.popdown();
                            if let Some(ref f) = f_c {
                                f.copy();
                            }
                        });
                    }
                    {
                        let f_c = frame_c.clone();
                        let pc = pop.clone();
                        paste_b.connect_clicked(move |_| {
                            pc.popdown();
                            if let Some(ref f) = f_c {
                                f.paste();
                            }
                        });
                    }
                    add_sep(&menu);
                } else if !selection.trim().is_empty() {
                    let copy_sel = add_item(&menu, "Copy");
                    let snippet: String = selection.trim().chars().take(24).collect();
                    let search_lbl = if selection.trim().chars().count() > 24 {
                        format!("Search for \"{}...\"", snippet)
                    } else {
                        format!("Search for \"{}\"", snippet)
                    };
                    let search_sel = add_item(&menu, &search_lbl);
                    {
                        let f_c = frame_c.clone();
                        let pc = pop.clone();
                        copy_sel.connect_clicked(move |_| {
                            pc.popdown();
                            if let Some(ref f) = f_c {
                                f.copy();
                            }
                        });
                    }
                    {
                        let q = selection.trim().to_string();
                        let p_c = proxy.clone();
                        let pc = pop.clone();
                        search_sel.connect_clicked(move |_| {
                            pc.popdown();
                            let tmpl = crate::config::Config::load().general.search_engine;
                            let target = crate::browser::navigation::normalize_url(&q, &tmpl);
                            let _ = p_c.send_event(AppEvent::OpenUrlInNewTab(target));
                        });
                    }
                    add_sep(&menu);
                }

                // Page actions
                let save_page = add_item(&menu, "Save Page As...");
                let select_all = add_item(&menu, "Select All");
                add_sep(&menu);
                let view_src = add_item(&menu, "View Page Source");
                let inspect = add_item(&menu, "Inspect");

                {
                    let u = page_url.clone();
                    let b_dl = browser_c;
                    let pc = pop.clone();
                    save_page.connect_clicked(move |_| {
                        pc.popdown();
                        if !u.is_empty() {
                            if let Some(ref b) = b_dl {
                                if let Some(host) = b.host() {
                                    request_save_dialog_next();
                                    host.start_download(Some(&CefString::from(u.as_str())));
                                }
                            }
                        }
                    });
                }
                {
                    let f_c = frame_c;
                    let pc = pop.clone();
                    select_all.connect_clicked(move |_| {
                        pc.popdown();
                        if let Some(ref f) = f_c {
                            f.select_all();
                        }
                    });
                }
                {
                    let u = page_url;
                    let p_c = proxy.clone();
                    let pc = pop.clone();
                    view_src.connect_clicked(move |_| {
                        pc.popdown();
                        if !u.is_empty() {
                            let _ = p_c.send_event(AppEvent::OpenUrlInNewTab(format!(
                                "view-source:{}",
                                u
                            )));
                        }
                    });
                }
                {
                    let p_c = proxy;
                    let pc = pop.clone();
                    inspect.connect_clicked(move |_| {
                        pc.popdown();
                        let _ = p_c.send_event(AppEvent::ToggleDevTools);
                    });
                }

                menu.show_all();
                pop.add(&menu);
                pop.popup();
            });

            1
        }
    }
}

wrap_client! {
    struct ShoclawCefClient {
        display: DisplayHandler,
        download: DownloadHandler,
        life_span: LifeSpanHandler,
        load: LoadHandler,
        request: RequestHandler,
        permission: PermissionHandler,
        context_menu: Option<ContextMenuHandler>,
        render: Option<RenderHandler>,
    }

    impl Client {
        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(self.display.clone())
        }

        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(self.download.clone())
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(self.life_span.clone())
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(self.load.clone())
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(self.request.clone())
        }

        fn permission_handler(&self) -> Option<PermissionHandler> {
            Some(self.permission.clone())
        }

        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            self.context_menu.clone()
        }

        fn render_handler(&self) -> Option<RenderHandler> {
            self.render.clone()
        }
    }
}

wrap_life_span_handler! {
    struct DevToolsLifeSpanHandler {
        browser_slot: Rc<RefCell<Option<Browser>>>,
        proxy: EventLoopProxy<AppEvent>,
    }

    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(b) = browser {
                let cloned = b.clone();
                if let Some(host) = cloned.host() {
                    host.was_resized();
                }
                *self.browser_slot.borrow_mut() = Some(cloned);
            }
        }

        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            if let Ok(mut slot) = self.browser_slot.try_borrow_mut() {
                *slot = None;
            }
            let _ = self.proxy.send_event(AppEvent::DevToolsClosed);
        }
    }
}

wrap_load_handler! {
    struct DevToolsLoadHandler;

    impl LoadHandler {
        fn on_load_start(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition_type: cef::TransitionType,
        ) {
            if let Some(f) = frame {
                if f.is_main() != 0 {
                    let js = CefString::from(
                        "try{localStorage.setItem('showViewportSizeOnResize','false');if(!window.__shoclawOverlayPatched){window.__shoclawOverlayPatched=true;const s=WebSocket.prototype.send;WebSocket.prototype.send=function(d){if(typeof d==='string'&&d.includes('setShowViewportSizeOnResize')){d=d.replace('\"show\":true','\"show\":false');}return s.call(this,d);};}}catch(e){}",
                    );
                    let empty = CefString::from("");
                    f.execute_java_script(Some(&js), Some(&empty), 0);
                }
            }
        }
    }
}

wrap_client! {
    struct ShoclawDevToolsClient {
        life_span: LifeSpanHandler,
        load: LoadHandler,
        render: Option<RenderHandler>,
    }

    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(self.life_span.clone())
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(self.load.clone())
        }

        fn render_handler(&self) -> Option<RenderHandler> {
            self.render.clone()
        }
    }
}

/// Queries Chromium's local CDP endpoint (`127.0.0.1:9222/json`) on a background thread
/// using HTTP/1.0 (no chunked encoding) so the main GTK/CEF UI thread stays unblocked.
fn fetch_devtools_frontend_url(active_url: &str) -> Option<String> {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let mut stream = TcpStream::connect("127.0.0.1:9222").ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
    stream
        .write_all(b"GET /json HTTP/1.1\r\nHost: 127.0.0.1:9222\r\nConnection: close\r\n\r\n")
        .ok()?;

    // Read until Content-Length is satisfied so we never block waiting for HTTP/1.1 keep-alive timeout.
    let mut raw = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let mut expected_total: Option<usize> = None;
    while let Ok(n) = stream.read(&mut chunk) {
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&chunk[..n]);
        if expected_total.is_none() {
            if let Some(hdr_end) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                let hdr_str = String::from_utf8_lossy(&raw[..hdr_end]);
                let content_len = hdr_str
                    .lines()
                    .find_map(|line| {
                        let lower = line.to_ascii_lowercase();
                        lower
                            .strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse::<usize>().ok())
                    });
                if let Some(cl) = content_len {
                    expected_total = Some(hdr_end + 4 + cl);
                }
            }
        }
        if let Some(total) = expected_total {
            if raw.len() >= total {
                break;
            }
        }
    }

    let response = String::from_utf8_lossy(&raw);
    let body = response.split("\r\n\r\n").nth(1)?.trim();
    let json_start = body.find('[')?;
    let json_end = body.rfind(']')?;
    let entries: serde_json::Value = serde_json::from_str(&body[json_start..=json_end]).ok()?;
    let arr = entries.as_array()?;

    let pick = arr
        .iter()
        .find(|e| {
            e.get("type").and_then(|v| v.as_str()) == Some("page")
                && e.get("url").and_then(|v| v.as_str()) == Some(active_url)
        })
        .or_else(|| {
            arr.iter().find(|e| {
                let u = e.get("url").and_then(|v| v.as_str()).unwrap_or("");
                e.get("type").and_then(|v| v.as_str()) == Some("page")
                    && !u.starts_with("http://127.0.0.1:9222")
                    && !u.starts_with("devtools://")
            })
        })?;

    if let Some(ws_url) = pick.get("webSocketDebuggerUrl").and_then(|v| v.as_str()) {
        let stripped = ws_url.trim_start_matches("ws://");
        return Some(format!(
            "http://127.0.0.1:9222/devtools/devtools_app.html?ws={}",
            stripped
        ));
    }

    if let Some(rel) = pick.get("devtoolsFrontendUrl").and_then(|v| v.as_str()) {
        let cleaned = rel.replace("inspector.html", "devtools_app.html");
        if cleaned.starts_with("http://") || cleaned.starts_with("https://") {
            return Some(cleaned);
        }
        if cleaned.starts_with('/') {
            return Some(format!("http://127.0.0.1:9222{}", cleaned));
        }
        if let Some(rest) = cleaned.strip_prefix("devtools://devtools/bundled/") {
            return Some(format!("http://127.0.0.1:9222/devtools/{}", rest));
        }
    }

    None
}

#[cfg(target_os = "linux")]
pub struct DevToolsPane {
    pub widget: gtk::DrawingArea,
    browser_slot: Rc<RefCell<Option<Browser>>>,
    attached_url: Rc<RefCell<String>>,
    size_slot: Rc<Cell<(i32, i32)>>,
    surface: Rc<RefCell<OsrSurface>>,
}

#[cfg(target_os = "linux")]
impl DevToolsPane {
    pub fn new() -> Self {
        let widget = gtk::DrawingArea::new();
        widget.set_hexpand(true);
        widget.set_size_request(-1, 220);

        let browser_slot = Rc::new(RefCell::new(None));
        let attached_url = Rc::new(RefCell::new(String::new()));
        let size_slot = Rc::new(Cell::new((900, 300)));
        let surface = Rc::new(RefCell::new(OsrSurface::new()));

        attach_osr_canvas_handlers(
            &widget,
            browser_slot.clone(),
            size_slot.clone(),
            surface.clone(),
            None,
        );

        Self {
            widget,
            browser_slot,
            attached_url,
            size_slot,
            surface,
        }
    }

    pub fn open_for_url(&self, active_url: &str, proxy: EventLoopProxy<AppEvent>) -> bool {
        // Reuse existing DevTools instance when reopening on the same tab (0ms instant, no refresh!)
        if self.browser_slot.borrow().is_some() && *self.attached_url.borrow() == active_url {
            if let Some(b) = self.browser_slot.borrow().as_ref() {
                if let Some(host) = b.host() {
                    host.was_resized();
                }
            }
            self.widget.queue_draw();
            return true;
        }

        self.close();
        *self.attached_url.borrow_mut() = active_url.to_string();

        #[allow(deprecated)]
        let (tx, rx) =
            gtk::glib::MainContext::channel::<Option<String>>(gtk::glib::Priority::DEFAULT);

        let url_owned = active_url.to_string();
        std::thread::spawn(move || {
            let dt_url = fetch_devtools_frontend_url(&url_owned);
            let _ = tx.send(dt_url);
        });

        let widget_c = self.widget.clone();
        let size_c = self.size_slot.clone();
        let surf_c = self.surface.clone();
        let browser_slot = self.browser_slot.clone();

        rx.attach(None, move |maybe_url| {
            let Some(dt_url) = maybe_url else {
                eprintln!("[DevTools] Could not fetch CDP target from 127.0.0.1:9222/json");
                return gtk::glib::ControlFlow::Break;
            };
            if !widget_c.is_visible() {
                return gtk::glib::ControlFlow::Break;
            }
            println!("[DevTools] Opening docked inspector: {}", dt_url);

            let w = widget_c.allocated_width().max(800);
            let h = widget_c.allocated_height().max(280);
            size_c.set((w, h));

            let wi = WindowInfo::default().set_as_windowless(0);
            let render = ShoclawRenderHandler::new(size_c.clone(), surf_c.clone(), widget_c.clone());
            let mut dt_client = ShoclawDevToolsClient::new(
                DevToolsLifeSpanHandler::new(browser_slot.clone(), proxy.clone()),
                DevToolsLoadHandler::new(),
                Some(render),
            );
            let mut settings = BrowserSettings::default();
            settings.windowless_frame_rate = osr_target_frame_rate();
            settings.background_color = 0xFF14161D;
            let target = CefString::from(dt_url.as_str());
            cef::browser_host_create_browser(
                Some(&wi),
                Some(&mut dt_client),
                Some(&target),
                Some(&settings),
                None,
                None,
            );
            gtk::glib::ControlFlow::Break
        });
        true
    }

    pub fn close(&self) {
        self.attached_url.borrow_mut().clear();
        let browser = self.browser_slot.borrow_mut().take();
        if let Some(b) = browser {
            if let Some(host) = b.host() {
                host.close_browser(1);
            }
        }
    }
}

pub struct CefTabHandle {
    pub tab_id: u64,
    browser: Rc<RefCell<Option<Browser>>>,
    #[cfg(target_os = "linux")]
    host_widget: gtk::DrawingArea,
    #[cfg(target_os = "linux")]
    surface: Rc<RefCell<OsrSurface>>,
    devtools_open: Arc<AtomicBool>,
    proxy: EventLoopProxy<AppEvent>,
}

impl CefTabHandle {
    #[cfg(target_os = "linux")]
    pub fn create(
        tab_id: u64,
        url: &str,
        parent_box: &gtk::Box,
        proxy: EventLoopProxy<AppEvent>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let browser = Rc::new(RefCell::new(None));
        let init_w = parent_box.allocated_width().max(800);
        let init_h = parent_box.allocated_height().max(600);
        let size_slot = Rc::new(Cell::new((init_w, init_h)));
        let surface = Rc::new(RefCell::new(OsrSurface::new()));

        let host_widget = gtk::DrawingArea::new();
        host_widget.set_hexpand(true);
        host_widget.set_vexpand(true);
        host_widget.show();
        parent_box.pack_start(&host_widget, true, true, 0);

        attach_osr_canvas_handlers(
            &host_widget,
            browser.clone(),
            size_slot.clone(),
            surface.clone(),
            Some((tab_id, proxy.clone())),
        );

        let initial_url = url.to_string();
        let browser_slot = browser.clone();
        let size_c = size_slot.clone();
        let surf_c = surface.clone();
        let host_c = host_widget.clone();
        let proxy_c = proxy.clone();

        gtk::glib::idle_add_local_once(move || {
            let w = host_c.allocated_width().max(init_w);
            let h = host_c.allocated_height().max(init_h);
            size_c.set((w, h));

            let window_info = WindowInfo::default().set_as_windowless(0);
            let context_menu_handler = ShoclawContextMenuHandler::new(host_c.clone(), proxy_c.clone());
            let render_handler = ShoclawRenderHandler::new(size_c, surf_c, host_c);

            let resource_handler = ShoclawResourceRequestHandler::new(tab_id);
            let request_handler = ShoclawRequestHandler::new(tab_id, resource_handler, proxy_c.clone());
            let permission_handler = ShoclawPermissionHandler::new();

            let mut client = ShoclawCefClient::new(
                ShoclawDisplayHandler::new(tab_id, proxy_c.clone()),
                ShoclawDownloadHandler::new(proxy_c.clone()),
                ShoclawLifeSpanHandler::new(tab_id, browser_slot, proxy_c.clone()),
                ShoclawLoadHandler::new(tab_id, Arc::new(AtomicBool::new(false)), proxy_c),
                request_handler,
                permission_handler,
                Some(context_menu_handler),
                Some(render_handler),
            );
            let mut bsettings = BrowserSettings::default();
            bsettings.windowless_frame_rate = osr_target_frame_rate();
            bsettings.background_color = 0xFF0E1117;
            bsettings.minimum_font_size = MIN_FONT_SIZE.load(Ordering::Relaxed);
            let target = CefString::from(initial_url.as_str());
            cef::browser_host_create_browser(
                Some(&window_info),
                Some(&mut client),
                Some(&target),
                Some(&bsettings),
                None,
                None,
            );
        });

        Ok(Self {
            tab_id,
            browser,
            host_widget,
            surface,
            devtools_open: Arc::new(AtomicBool::new(false)),
            proxy,
        })
    }

    #[cfg(target_os = "linux")]
    pub fn capture_thumbnail(&self, w: i32, h: i32) -> Option<gtk::cairo::ImageSurface> {
        let borrowed = self.surface.borrow();
        let src = borrowed.surface.as_ref()?;
        let sw = borrowed.width.max(1) as f64;
        let sh = borrowed.height.max(1) as f64;
        let tw = w.max(1);
        let th = h.max(1);
        let thumb = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, tw, th).ok()?;
        let cr = gtk::cairo::Context::new(&thumb).ok()?;
        let scale = (tw as f64 / sw).max(th as f64 / sh);
        cr.scale(scale, scale);
        let pat = gtk::cairo::SurfacePattern::create(src);
        pat.set_filter(gtk::cairo::Filter::Bilinear);
        let _ = cr.set_source(&pat);
        let _ = cr.paint();
        Some(thumb)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn create(
        tab_id: u64,
        _url: &str,
        proxy: EventLoopProxy<AppEvent>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            tab_id,
            browser: Rc::new(RefCell::new(None)),
            devtools_open: Arc::new(AtomicBool::new(false)),
            proxy,
        })
    }

    #[cfg(target_os = "linux")]
    pub fn host_widget(&self) -> &gtk::DrawingArea {
        &self.host_widget
    }

    pub fn set_visible(&self, visible: bool) {
        #[cfg(target_os = "linux")]
        {
            self.host_widget.set_visible(visible);
            if visible {
                self.host_widget.queue_draw();
                if let Some(b) = self.browser.borrow().as_ref() {
                    if let Some(host) = b.host() {
                        host.was_resized();
                    }
                }
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = visible;
    }

    pub fn load_url(&self, url: &str) {
        if let Some(b) = self.browser.borrow().as_ref() {
            if let Some(frame) = b.main_frame() {
                frame.load_url(Some(&CefString::from(url)));
            }
        }
    }

    pub fn reload(&self) {
        if let Some(b) = self.browser.borrow().as_ref() {
            b.reload();
        }
    }

    pub fn execute_js(&self, code: &str) {
        if let Some(b) = self.browser.borrow().as_ref() {
            if let Some(frame) = b.main_frame() {
                let js = CefString::from(code);
                let empty = CefString::from("");
                frame.execute_java_script(Some(&js), Some(&empty), 0);
            }
        }
    }

    /// Extracts visible DOM text nodes and sends them to Rust for CSP-proof translation,
    /// caching original strings so `restore_original_page()` reverts cleanly.
    pub fn translate_page(&self, target_lang: &str) {
        let lang = target_lang.replace('\'', "").replace('"', "");
        let js = format!(
            r#"(function() {{
                const tl = '{lang}';
                if (!window.__shoclawOrigText) window.__shoclawOrigText = new WeakMap();
                const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {{
                    acceptNode(node) {{
                        const p = node.parentElement;
                        if (!p) return NodeFilter.FILTER_REJECT;
                        const tag = p.tagName;
                        if (tag === 'SCRIPT' || tag === 'STYLE' || tag === 'CODE' || tag === 'PRE' || tag === 'NOSCRIPT' || tag === 'SVG') return NodeFilter.FILTER_REJECT;
                        const t = node.nodeValue ? node.nodeValue.trim() : '';
                        if (t.length < 2) return NodeFilter.FILTER_REJECT;
                        return NodeFilter.FILTER_ACCEPT;
                    }}
                }});
                const nodes = [];
                let n;
                while ((n = walker.nextNode())) {{
                    if (!window.__shoclawOrigText.has(n)) window.__shoclawOrigText.set(n, n.nodeValue);
                    nodes.push(n);
                    if (nodes.length >= 160) break;
                }}
                window.__shoclawTrNodes = nodes;
                const batchSize = 20;
                for (let i = 0; i < nodes.length; i += batchSize) {{
                    const texts = nodes.slice(i, i + batchSize).map(x => (window.__shoclawOrigText.get(x) || '').trim());
                    console.log('__SHOCLAW_TR__:' + JSON.stringify({{ lang: tl, offset: i, texts }}));
                }}
            }})();"#,
            lang = lang
        );
        self.execute_js(&js);
    }

    pub fn apply_translation(&self, offset: usize, items: &[String]) {
        if let Ok(json) = serde_json::to_string(items) {
            let js = format!(
                r#"(function() {{
                    const nodes = window.__shoclawTrNodes;
                    if (!nodes) return;
                    const items = {json};
                    for (let i = 0; i < items.length; i++) {{
                        const node = nodes[{offset} + i];
                        if (node && items[i]) node.nodeValue = items[i];
                    }}
                }})();"#,
                json = json,
                offset = offset
            );
            self.execute_js(&js);
        }
    }

    /// Restores DOM text nodes previously translated by `translate_page()`.
    pub fn restore_original_page(&self) {
        let js = r#"(function() {
            if (!window.__shoclawOrigText) return;
            const nodes = window.__shoclawTrNodes || [];
            for (const n of nodes) {
                if (window.__shoclawOrigText.has(n)) {
                    n.nodeValue = window.__shoclawOrigText.get(n);
                }
            }
        })();"#;
        self.execute_js(js);
    }

    pub fn go_back(&self) {
        if let Some(b) = self.browser.borrow().as_ref() {
            if b.can_go_back() != 0 {
                b.go_back();
            }
        }
    }

    pub fn go_forward(&self) {
        if let Some(b) = self.browser.borrow().as_ref() {
            if b.can_go_forward() != 0 {
                b.go_forward();
            }
        }
    }

    pub fn stop(&self) {
        if let Some(b) = self.browser.borrow().as_ref() {
            b.stop_load();
        }
    }

    pub fn find(&self, query: &str, forward: bool, find_next: bool) {
        if let Some(b) = self.browser.borrow().as_ref() {
            if let Some(host) = b.host() {
                if query.is_empty() {
                    host.stop_finding(1);
                } else {
                    let q = CefString::from(query);
                    host.find(
                        Some(&q),
                        if forward { 1 } else { 0 },
                        0,
                        if find_next { 1 } else { 0 },
                    );
                }
            }
        }
    }

    pub fn stop_finding(&self) {
        if let Some(b) = self.browser.borrow().as_ref() {
            if let Some(host) = b.host() {
                host.stop_finding(1);
            }
        }
    }

    pub fn set_zoom_level(&self, zoom_level: f64) {
        if let Some(b) = self.browser.borrow().as_ref() {
            if let Some(host) = b.host() {
                host.set_zoom_level(zoom_level);
            }
        }
    }

    pub fn set_audio_muted(&self, muted: bool) {
        if let Some(b) = self.browser.borrow().as_ref() {
            if let Some(host) = b.host() {
                host.set_audio_muted(if muted { 1 } else { 0 });
            }
        }
    }

    pub fn apply_color_scheme(&self, scheme: &str) {
        let (pref_cs, cs) = match scheme {
            "light" => ("light", "light"),
            "system" => ("", "light dark"),
            _ => ("dark", "dark"),
        };
        if let Some(b) = self.browser.borrow().as_ref() {
            if let Some(host) = b.host() {
                let msg = format!(
                    r#"{{"id":9001,"method":"Emulation.setEmulatedMedia","params":{{"features":[{{"name":"prefers-color-scheme","value":"{}"}}]}}}}"#,
                    pref_cs
                );
                host.send_dev_tools_message(Some(msg.as_bytes()));
            }
        }
        let js = format!(
            r#"(function(){{
                try {{
                    document.documentElement.style.colorScheme = '{cs}';
                    let m = document.querySelector('meta[name="color-scheme"]');
                    if (!m) {{
                        m = document.createElement('meta');
                        m.name = 'color-scheme';
                        if (document.head) document.head.appendChild(m);
                    }}
                    if (m) m.content = '{cs}';
                }} catch(e) {{}}
            }})();"#,
            cs = cs
        );
        self.execute_js(&js);
    }

    #[cfg(target_os = "linux")]
    pub fn reparent_to(&self, target: &gtk::Box) {
        if let Some(parent) = self
            .host_widget
            .parent()
            .and_then(|p| p.downcast::<gtk::Container>().ok())
        {
            if parent.upcast_ref::<gtk::Widget>() == target.upcast_ref::<gtk::Widget>() {
                return;
            }
            parent.remove(&self.host_widget);
        }
        target.pack_start(&self.host_widget, true, true, 0);
        self.host_widget.set_hexpand(true);
        self.host_widget.set_vexpand(true);
        self.host_widget.show();
        if let Some(b) = self.browser.borrow().as_ref() {
            if let Some(host) = b.host() {
                host.was_resized();
            }
        }
        self.host_widget.queue_draw();
    }

    /// Autofills username/email and password fields on the page (React/Vue-compatible via native setter).
    pub fn autofill_credentials(&self, username: &str, password: &str) {
        let Ok(u_json) = serde_json::to_string(username) else {
            return;
        };
        let Ok(p_json) = serde_json::to_string(password) else {
            return;
        };
        let js = format!(
            r#"(function(){{
                const uname = {u};
                const pass = {p};
                const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
                function fill(el, val) {{
                    if (!el || !val) return;
                    setter.call(el, val);
                    el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    el.dispatchEvent(new Event('change', {{ bubbles: true }}));
                }}
                const pws = Array.from(document.querySelectorAll('input[type="password"]'))
                    .filter(el => el.offsetParent !== null || el.getClientRects().length > 0);
                const pwEl = pws[0] || document.querySelector('input[type="password"]');
                if (pwEl) {{
                    const root = pwEl.form || pwEl.closest('form') || document;
                    const all = Array.from(root.querySelectorAll('input'));
                    const idx = all.indexOf(pwEl);
                    for (let j = idx - 1; j >= 0; j--) {{
                        const t = (all[j].type || 'text').toLowerCase();
                        if (t === 'email' || t === 'text' || t === 'tel' || t === 'username') {{
                            fill(all[j], uname);
                            break;
                        }}
                    }}
                    fill(pwEl, pass);
                }}
            }})();"#,
            u = u_json,
            p = p_json
        );
        self.execute_js(&js);
    }

    #[cfg(target_os = "linux")]
    pub fn show_dev_tools(&self, pane: &DevToolsPane, active_url: &str) {
        if pane.open_for_url(active_url, self.proxy.clone()) {
            self.devtools_open.store(true, Ordering::Relaxed);
        }
    }

    pub fn close_dev_tools(&self) {
        if let Some(b) = self.browser.borrow().as_ref() {
            if let Some(host) = b.host() {
                host.close_dev_tools();
            }
        }
        self.devtools_open.store(false, Ordering::Relaxed);
    }

    pub fn has_dev_tools(&self) -> bool {
        if let Some(b) = self.browser.borrow().as_ref() {
            if let Some(host) = b.host() {
                return host.has_dev_tools() != 0;
            }
        }
        self.devtools_open.load(Ordering::Relaxed)
    }

    pub fn start_download(&self, url: &str) {
        if let Some(b) = self.browser.borrow().as_ref() {
            if let Some(host) = b.host() {
                host.start_download(Some(&CefString::from(url)));
            }
        }
    }

    pub fn close_now(&self) {
        let browser = self.browser.borrow_mut().take();
        if let Some(b) = browser {
            if let Some(host) = b.host() {
                host.close_dev_tools();
                host.close_browser(1);
            }
        }
        #[cfg(target_os = "linux")]
        if let Some(parent) = self.host_widget.parent() {
            if let Ok(container) = parent.downcast::<gtk::Container>() {
                container.remove(&self.host_widget);
            }
        }
    }
}

impl Drop for CefTabHandle {
    fn drop(&mut self) {
        self.close_now();
    }
}

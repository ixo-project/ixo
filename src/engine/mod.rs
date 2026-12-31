mod cdp_mem;
pub mod cdp_pipe;
mod efficiency;
#[cfg(target_os = "linux")]
mod notif_dbus;
pub(crate) mod page_icon;
mod screen_share;
pub mod widevine;
pub use cdp_mem::{
    close_cdp_target, foreground_urls_snapshot, normalize_target_url, reclaim_browser_memory,
    set_foreground_urls, set_tab_frozen_by_url, set_task_manager_open, stop_sleeping_tab_workers,
    CdpTargetInfo,
};

/// Live DevTools targets (pages, iframes, workers) in the `/json` shape.
pub fn list_cdp_targets(timeout: std::time::Duration) -> Vec<serde_json::Value> {
    cdp_mem::list_targets(cdp_port(), timeout).unwrap_or_default()
}

/// Built-in DevTools frontend URL for a target returned by [`list_cdp_targets`].
pub fn devtools_url_for_target(target: &serde_json::Value) -> Option<String> {
    cdp_mem::devtools_url_for_target(cdp_port(), target)
}

/// `host:port` that built-in DevTools URLs use, so they can be kept out of history.
pub fn devtools_host() -> String {
    cdp_mem::devtools_host(cdp_port())
}
pub use efficiency::{
    global_window_stats_snapshot, latest_process_tree_memory_bytes, process_tree_memory_bytes,
    request_process_tree_memory_refresh, set_efficiency_mode, set_global_window_stats,
    snapshot_task_manager, terminate_child_process, trim_os_working_sets,
    trim_os_working_sets_in_background, GlobalWindowStats, OsProcessInfo, ProcessRole,
    TaskManagerSnapshot,
};
#[cfg(windows)]
mod win_toast;
pub mod capture_idle;

#[cfg(target_os = "macos")]
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::os::raw::c_int;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU16, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};

use cef::{
    rc::Rc as _, wrap_browser_process_handler, wrap_render_process_handler, wrap_string_visitor,
    BrowserHost, BrowserProcessHandler, CefStringVisitor, DictionaryValue,
    ImplBrowserProcessHandler, ImplCefStringVisitor, ImplDictionaryValue, ImplListValue,
    ImplProcessMessage, ImplRenderProcessHandler, ImplV8Context, ProcessId, ProcessMessage,
    RenderProcessHandler, V8Context, WrapBrowserProcessHandler, WrapCefStringVisitor,
    WrapRenderProcessHandler,
    wrap_app, wrap_client, wrap_context_menu_handler, wrap_cookie_visitor, wrap_display_handler, wrap_download_handler,
    wrap_dialog_handler, wrap_life_span_handler, wrap_load_handler, wrap_permission_handler, wrap_render_handler,
    wrap_request_handler, wrap_resource_handler,
    wrap_resource_request_handler, wrap_task,
    AcceleratedPaintInfo, AlphaType, App,
    BeforeDownloadCallback, Browser,
    BrowserSettings, Callback, CefString, CefStringList, Client, ColorType, CommandLine, ContextMenuHandler,
    ContextMenuParams, Cookie, CookieVisitor, CursorInfo, CursorType, DialogHandler, DisplayHandler, DragData, DragOperationsMask, DownloadHandler, DownloadItem, DownloadItemCallback, Frame,
    FileDialogCallback, FileDialogMode, ImplApp, ImplBeforeDownloadCallback, ImplBinaryValue, ImplBrowser, ImplBrowserHost, ImplClient, ImplCommandLine,
    ImplContextMenuHandler, ImplContextMenuParams, ImplCookieManager, ImplCookieVisitor, ImplDialogHandler,
    ImplDisplayHandler, ImplDragData, ImplFileDialogCallback,
    ImplDownloadHandler, ImplDownloadItem, ImplDownloadItemCallback, ImplFrame, ImplImage,
    ImplLifeSpanHandler, ImplLoadHandler, ImplMediaAccessCallback, ImplPermissionHandler,
    ImplPermissionPromptCallback, ImplPreferenceManager,
    ImplRenderHandler, ImplRequest, ImplRequestHandler,
    ImplResourceHandler, ImplResourceRequestHandler, ImplResponse,
    ImplRunContextMenuCallback, ImplTask, ImplValue,
    KeyEvent, KeyEventType, LifeSpanHandler, LoadHandler, LogSeverity, MediaAccessCallback,
    MenuModel, MouseButtonType, MouseEvent, PaintElementType, PermissionHandler,
    PermissionPromptCallback, PermissionRequestResult, PopupFeatures, Rect,
    RenderHandler, Request, RequestHandler, ResourceHandler,
    ResourceReadCallback, ResourceRequestHandler, ResourceType, Response,
    ReturnValue,
    RunContextMenuCallback, ScreenInfo,
    Settings, Task, TerminationStatus, ThreadId, WindowInfo, WindowOpenDisposition, WrapApp, WrapClient, WrapContextMenuHandler,
    WrapCookieVisitor, WrapDialogHandler,
    WrapDisplayHandler, WrapDownloadHandler, WrapLifeSpanHandler, WrapLoadHandler,
    WrapPermissionHandler, WrapRenderHandler, WrapRequestHandler,
    WrapResourceHandler, WrapResourceRequestHandler, WrapTask,
};

use crate::storage::{
    DownloadEntry, DownloadStatus, PermissionState, SitePermissionKind, SitePrefsStore,
};

#[derive(Debug, Clone)]
pub struct WebDragPreview {
    pub rgba: Option<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    pub hotspot_x: f32,
    pub hotspot_y: f32,
    pub label: Option<String>,
}

/// Platform-agnostic events emitted by the CEF engine to the cross-platform UI shell.
#[derive(Debug, Clone)]
pub enum EngineEvent {
    /// A page opened a real popup window (`window.open`) that Ixo created as a tab with the
    /// opener link intact. Take its handle with [`take_popup_handle`].
    PopupOpened {
        tab_id: u64,
        opener_tab_id: u64,
        url: String,
    },
    /// A popup closed itself (`window.close()`), as sign-in popups do when they finish.
    PageClosedTab {
        tab_id: u64,
    },
    TitleChanged {
        tab_id: u64,
        title: String,
    },
    UrlChanged {
        tab_id: u64,
        url: String,
    },
    NavStateChanged {
        tab_id: u64,
        is_loading: bool,
        can_go_back: bool,
        can_go_forward: bool,
    },
    FaviconChanged {
        tab_id: u64,
        icon_url: String,
    },
    AudioState {
        tab_id: u64,
        playing: bool,
    },
    FullscreenModeChanged {
        tab_id: u64,
        fullscreen: bool,
    },
    OpenUrlInNewTab(String),
    OpenInGlance(String),
    /// The Chrome Web Store page's own install button was pressed for this extension id.
    WebStoreInstall(String),
    /// A web page advertised an installable Web App Manifest (`<link rel="manifest">`).
    PwaManifestDetected {
        tab_id: u64,
        candidate: crate::browser::pwa::PwaCandidate,
    },
    /// On-demand visible text and selection extracted from a webpage for the opt-in AI panel.
    AiPageContextExtracted {
        tab_id: u64,
        title: String,
        url: String,
        text: String,
        selection: String,
    },
    UserscriptInstalled(Result<String, String>),
    ChromeExtensionInstalled(Result<String, String>),
    WidevineInstalled(Result<widevine::WidevineStatus, String>),
    DownloadUpdated(DownloadEntry),
    OfferSavePassword {
        origin: String,
        username: String,
        password: String,
    },
    PasswordFieldFocused {
        tab_id: u64,
        origin: String,
        is_password: bool,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        query: String,
    },
    PasswordFieldBlurred {
        tab_id: u64,
    },
    StatusMessage {
        tab_id: u64,
        text: String,
    },
    ConfirmExternalProtocol {
        scheme: String,
        url: String,
        origin: String,
    },
    /// A top-level navigation hit the phishing / malware list and was stopped.
    DangerousSiteBlocked {
        tab_id: u64,
        url: String,
        host: String,
        kind: &'static str,
    },
    /// A main-frame load failed (network/DNS/TLS error) or the tab's renderer process crashed.
    LoadError {
        tab_id: u64,
        url: String,
        code: String,
        detail: String,
        is_crash: bool,
    },
    /// Clears any previous [`EngineEvent::LoadError`] once a main-frame load starts or completes.
    LoadCleared {
        tab_id: u64,
    },
    RequestSitePermission {
        prompt_id: u64,
        host: String,
        kind: SitePermissionKind,
        media_mask: u32,
    },
    AdBlocked {
        tab_id: u64,
        count: u32,
    },
    ContextMenu {
        tab_id: u64,
        x: i32,
        y: i32,
        link_url: String,
        source_url: String,
        page_url: String,
        selection: String,
        has_image: bool,
        is_editable: bool,
        can_back: bool,
        can_fwd: bool,
    },
    WebDragStarted(WebDragPreview),
    WebDragEnded,
}

#[cfg(target_os = "linux")]
pub struct AcceleratedPlane {
    pub fd: std::os::fd::OwnedFd,
    pub stride: u32,
    pub offset: u64,
}

#[cfg(target_os = "linux")]
pub struct AcceleratedFrame {
    pub planes: Vec<AcceleratedPlane>,
    pub format: cef::sys::cef_color_type_t,
    pub modifier: u64,
    pub width: u32,
    pub height: u32,
}

#[cfg(target_os = "windows")]
pub struct AcceleratedFrame {
    pub handle: usize,
    pub format: cef::sys::cef_color_type_t,
    pub width: u32,
    pub height: u32,
}

#[cfg(target_os = "windows")]
impl Drop for AcceleratedFrame {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(
                    windows::Win32::Foundation::HANDLE(self.handle as isize),
                );
            }
            self.handle = 0;
        }
    }
}

#[cfg(target_os = "macos")]
pub struct AcceleratedFrame {
    pub io_surface: usize,
    pub format: cef::sys::cef_color_type_t,
    pub width: u32,
    pub height: u32,
}

#[cfg(target_os = "macos")]
extern "C" {
    fn CFRetain(cf: *const std::ffi::c_void) -> *const std::ffi::c_void;
    fn CFRelease(cf: *const std::ffi::c_void);
}

#[cfg(target_os = "macos")]
impl Drop for AcceleratedFrame {
    fn drop(&mut self) {
        if self.io_surface != 0 {
            unsafe {
                CFRelease(self.io_surface as *const std::ffi::c_void);
            }
            self.io_surface = 0;
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub struct AcceleratedFrame {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PopupRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Shared frame buffer written by CEF's `on_paint` or `on_accelerated_paint` and rendered to GPU texture.
pub struct FrameBuffer {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    pub accelerated: Option<AcceleratedFrame>,
    pub generation: u64,
    pub edge_rgb: [f32; 3],
    pub dirty_y_min: u32,
    pub dirty_y_max: u32,
    pub dirty_rects: Vec<(u32, u32, u32, u32)>,
    pub full_dirty: bool,
    skipped_blanks: u8,
    pub popup_visible: bool,
    pub popup_rect: PopupRect,
    pub popup_bgra: Vec<u8>,
    pub popup_width: u32,
    pub popup_height: u32,
    pub popup_accelerated: Option<AcceleratedFrame>,
    pub popup_generation: u64,
}

impl Default for FrameBuffer {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            bgra: Vec::new(),
            accelerated: None,
            generation: 0,
            edge_rgb: [0.055, 0.067, 0.09],
            dirty_y_min: u32::MAX,
            dirty_y_max: 0,
            dirty_rects: Vec::new(),
            full_dirty: true,
            skipped_blanks: 0,
            popup_visible: false,
            popup_rect: PopupRect::default(),
            popup_bgra: Vec::new(),
            popup_width: 0,
            popup_height: 0,
            popup_accelerated: None,
            popup_generation: 0,
        }
    }
}

impl FrameBuffer {
    fn is_blank_reset_frame(src: &[u8], width: usize, height: usize) -> bool {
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

    pub fn update_from_bgra(
        &mut self,
        ptr: *const u8,
        width: i32,
        height: i32,
        dirty_rects: Option<&[Rect]>,
    ) -> bool {
        if ptr.is_null() || width <= 0 || height <= 0 {
            return false;
        }
        let w = width as usize;
        let h = height as usize;
        let stride = w * 4;
        let byte_len = stride * h;
        let src = unsafe { std::slice::from_raw_parts(ptr, byte_len) };

        let needs_recreate =
            self.width != width as u32 || self.height != height as u32 || self.bgra.len() != byte_len;
        if needs_recreate
            && !self.bgra.is_empty()
            && self.skipped_blanks < 6
            && Self::is_blank_reset_frame(src, w, h)
        {
            self.skipped_blanks += 1;
            return false;
        }
        self.skipped_blanks = 0;

        if needs_recreate {
            self.bgra.resize(byte_len, 255);
            self.width = width as u32;
            self.height = height as u32;
            self.dirty_y_min = 0;
            self.dirty_y_max = height as u32;
            self.dirty_rects.clear();
            self.full_dirty = true;
        }

        match dirty_rects {
            Some(rects) if !needs_recreate && !rects.is_empty() => {
                for r in rects {
                    let rx = r.x.clamp(0, width) as usize;
                    let ry = r.y.clamp(0, height) as usize;
                    let rw = (r.width.max(0) as usize).min(w - rx);
                    let rh = (r.height.max(0) as usize).min(h - ry);
                    if rw == 0 || rh == 0 {
                        continue;
                    }
                    self.dirty_y_min = self.dirty_y_min.min(ry as u32);
                    self.dirty_y_max = self.dirty_y_max.max((ry + rh) as u32);
                    if !self.full_dirty {
                        if self.dirty_rects.len() < 12 {
                            self.dirty_rects
                                .push((rx as u32, ry as u32, rw as u32, rh as u32));
                        } else {
                            // Too many small rects accumulated before GPU read; fall back to band upload
                            self.dirty_rects.clear();
                        }
                    }
                    if rx == 0 && rw == w {
                        let start = ry * stride;
                        let end = (ry + rh) * stride;
                        self.bgra[start..end].copy_from_slice(&src[start..end]);
                    } else {
                        let row_bytes = rw * 4;
                        for row in ry..(ry + rh) {
                            let off = row * stride + rx * 4;
                            self.bgra[off..off + row_bytes]
                                .copy_from_slice(&src[off..off + row_bytes]);
                        }
                    }
                }
            }
            _ => {
                self.bgra[..byte_len].copy_from_slice(src);
                self.dirty_y_min = 0;
                self.dirty_y_max = height as u32;
                self.dirty_rects.clear();
                self.full_dirty = true;
            }
        }

        let sx = w.saturating_sub(28).min(w - 1);
        let sy = 12usize.min(h - 1);
        let off = sy * stride + sx * 4;
        if off + 3 < byte_len && src[off + 3] > 200 {
            self.edge_rgb = [
                (src[off + 2] as f32) / 255.0,
                (src[off + 1] as f32) / 255.0,
                (src[off] as f32) / 255.0,
            ];
        }

        self.generation = self.generation.wrapping_add(1);
        true
    }

    fn update_popup_from_bgra(&mut self, buffer: *const u8, width: i32, height: i32) -> bool {
        if buffer.is_null() || width <= 0 || height <= 0 {
            return false;
        }
        let w = width as usize;
        let h = height as usize;
        let Some(byte_len) = w.checked_mul(h).and_then(|px| px.checked_mul(4)) else {
            return false;
        };
        let src = unsafe { std::slice::from_raw_parts(buffer, byte_len) };
        if self.popup_bgra.len() != byte_len {
            self.popup_bgra.resize(byte_len, 0);
        }
        self.popup_bgra.copy_from_slice(src);
        self.popup_width = width as u32;
        self.popup_height = height as u32;
        self.popup_accelerated = None;
        self.popup_generation = self.popup_generation.wrapping_add(1);
        self.generation = self.generation.wrapping_add(1);
        true
    }

    fn clear_popup(&mut self) {
        self.popup_visible = false;
        self.popup_rect = PopupRect::default();
        self.popup_bgra.clear();
        self.popup_bgra.shrink_to_fit();
        self.popup_width = 0;
        self.popup_height = 0;
        self.popup_accelerated = None;
        self.popup_generation = self.popup_generation.wrapping_add(1);
    }

    fn release(&mut self) {
        self.bgra.clear();
        self.bgra.shrink_to_fit();
        self.accelerated = None;
        self.width = 0;
        self.height = 0;
        self.dirty_y_min = 0;
        self.dirty_y_max = 0;
        self.dirty_rects.clear();
        self.dirty_rects.shrink_to_fit();
        self.full_dirty = true;
        self.clear_popup();
    }
}

pub fn send_os_notification(title: &str, body: &str) {
    show_desktop_notification(title, body, "ixo.local");
}

#[cfg(target_os = "linux")]
const LINUX_NOTIF_ICON_PNG: &[u8] = include_bytes!("../../assets/logo_128.png");

#[cfg(target_os = "linux")]
fn materialize_linux_notif_icon_in(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let path = dir.join("ixo.png");
    let up_to_date = std::fs::read(&path)
        .map(|bytes| bytes.as_slice() == LINUX_NOTIF_ICON_PNG)
        .unwrap_or(false);
    if !up_to_date {
        std::fs::create_dir_all(dir).ok()?;
        std::fs::write(&path, LINUX_NOTIF_ICON_PNG).ok()?;
    }
    Some(path)
}

/// Materializes Ixo's embedded 128x128 PNG logo in the local data directory so Linux
/// notification daemons (Quickshell, SwayNC, Dunst, Mako, KDE, GNOME) always resolve a real
/// icon file instead of falling back to Chromium or a generic info/exclamation icon.
#[cfg(target_os = "linux")]
fn linux_ixo_notif_icon_path() -> String {
    materialize_linux_notif_icon_in(&crate::storage::data_dir())
        .or_else(|| materialize_linux_notif_icon_in(&std::env::temp_dir().join("ixo-notif")))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "ixo".to_string())
}

fn normalize_notif_lines(raw: &str, sep: &str) -> String {
    let mut parts = Vec::new();
    for line in raw.lines() {
        let cleaned: String = line
            .chars()
            .filter(|&c| !c.is_control() || c == '\t')
            .map(|c| if c == '\t' { ' ' } else { c })
            .collect();
        let trimmed = cleaned.trim();
        if !trimmed.is_empty() {
            parts.push(trimmed.to_string());
        }
    }
    parts.join(sep)
}

/// Formats `(summary, body)` for Linux desktop notifications so:
/// - Multi-line titles (e.g. group + sender) and bodies stay visible even on 1-line collapsed
///   notification popups instead of being pushed off-screen behind `origin\n\nmessage`.
/// - Web notifications always indicate their source host (`title · web.whatsapp.com`), while
///   internal browser notifications (`ixo.local`) omit the pseudo-host.
fn format_linux_notification(title: &str, body: &str, host: &str) -> (String, String) {
    let clean_title = normalize_notif_lines(title, " — ");
    let clean_body = normalize_notif_lines(body, " · ");
    let host_clean = host.trim().to_ascii_lowercase();
    let is_web_host = !host_clean.is_empty() && host_clean != "ixo.local";

    let base_title = if !clean_title.is_empty() {
        clean_title
    } else if is_web_host {
        host_clean.clone()
    } else {
        "Ixo".to_string()
    };

    if !is_web_host {
        return (base_title, clean_body);
    }

    if clean_body.is_empty() {
        if base_title.eq_ignore_ascii_case(&host_clean) {
            (base_title, String::new())
        } else {
            (base_title, host_clean)
        }
    } else if base_title.to_ascii_lowercase().ends_with(&host_clean) {
        (base_title, clean_body)
    } else {
        (format!("{base_title} · {host_clean}"), clean_body)
    }
}

fn show_desktop_notification(title: &str, body: &str, host: &str) {
    let title_s = title.trim().to_string();
    let body_s = body.trim().to_string();
    let host_s = host.trim().to_ascii_lowercase();
    if title_s.is_empty() && body_s.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        #[cfg(not(target_os = "windows"))]
        let _ = &host_s;
        #[cfg(target_os = "linux")]
        {
            let icon_arg = linux_ixo_notif_icon_path();
            let (summary, body_text) = format_linux_notification(&title_s, &body_s, &host_s);
            let mut cmd = std::process::Command::new("notify-send");
            // Mark Linux desktop notifications transient so KDE Plasma / GNOME do not leave
            // a permanent unread badge ("1") stuck on the taskbar icon after the user reads
            // the message inside the webpage, and attach desktop-entry + materialized PNG
            // path so every Linux notification daemon renders Ixo's logo reliably.
            cmd.args([
                "-a",
                "Ixo",
                "-u",
                "normal",
                "-h",
                "boolean:transient:true",
                "-h",
                "string:desktop-entry:ixo",
                "-h",
                &format!("string:image-path:file://{icon_arg}"),
                "-i",
                &icon_arg,
                "--",
                &summary,
            ]);
            if !body_text.is_empty() {
                cmd.arg(&body_text);
            }
            match cmd.output() {
                Ok(out) if !out.status.success() => {
                    eprintln!(
                        "[ixo][notify] notify-send exited with {}: {}",
                        out.status,
                        String::from_utf8_lossy(&out.stderr).trim()
                    );
                }
                Err(err) => {
                    eprintln!("[ixo][notify] failed to spawn notify-send: {err}");
                }
                _ => {}
            }
        }
        #[cfg(target_os = "macos")]
        {
            let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
            let (summary, body_text) = format_linux_notification(&title_s, &body_s, &host_s);
            let script = format!(
                "display notification \"{}\" with title \"{}\"",
                esc(&body_text),
                esc(&summary)
            );
            let _ = std::process::Command::new("osascript")
                .args(["-e", &script])
                .output();
        }
        #[cfg(target_os = "windows")]
        {
            let icon = crate::ui::favicon_cache::cached_favicon_path(&format!("https://{host_s}"));
            let eff_title = if title_s.is_empty() { &host_s } else { &title_s };
            if let Err(err) = win_toast::show(eff_title, &body_s, &host_s, icon.as_deref()) {
                eprintln!("[notify] toast failed: {err}");
            }
        }
    });
}

pub fn read_os_clipboard_image_png() -> Option<Vec<u8>> {
    #[cfg(target_os = "linux")]
    {
        const PNG_SIG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            // Our own wl_data_source only ever serves text; avoid spawning wl-paste when we own it.
            if winit::platform::wayland::owns_wayland_clipboard() {
                return None;
            }
            if let Ok(out) = std::process::Command::new("wl-paste")
                .args(["--no-newline", "--type", "image/png"])
                .output()
            {
                if out.status.success() && out.stdout.starts_with(PNG_SIG) {
                    return Some(out.stdout);
                }
            }
        }
        if std::env::var_os("DISPLAY").is_some() {
            if let Ok(out) = std::process::Command::new("xclip")
                .args(["-selection", "clipboard", "-t", "image/png", "-o"])
                .output()
            {
                if out.status.success() && out.stdout.starts_with(PNG_SIG) {
                    return Some(out.stdout);
                }
            }
        }
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

pub fn read_os_clipboard_text() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            if let Some(s) = winit::platform::wayland::read_wayland_clipboard_text() {
                if !s.is_empty() {
                    return Some(s);
                }
            }
            if let Ok(out) = std::process::Command::new("wl-paste")
                .args(["--no-newline", "--type", "text/plain;charset=utf-8"])
                .output()
            {
                if out.status.success() && !out.stdout.is_empty() {
                    if let Ok(s) = String::from_utf8(out.stdout) {
                        return Some(s);
                    }
                }
            }
            if let Ok(out) = std::process::Command::new("wl-paste")
                .args(["--no-newline"])
                .output()
            {
                if out.status.success() && !out.stdout.is_empty() {
                    if let Ok(s) = String::from_utf8(out.stdout) {
                        return Some(s);
                    }
                }
            }
        }
        if std::env::var_os("DISPLAY").is_some() {
            if let Ok(out) = std::process::Command::new("xclip")
                .args(["-selection", "clipboard", "-o"])
                .output()
            {
                if out.status.success() && !out.stdout.is_empty() {
                    if let Ok(s) = String::from_utf8(out.stdout) {
                        return Some(s);
                    }
                }
            }
        }
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Builds an isolated, JSON-escaped JS snippet that fills a login form's username and/or
/// password inputs using the native `HTMLInputElement.prototype.value` setter so React, Vue,
/// Angular, Google, and standard HTML forms all observe the update cleanly.
pub fn build_password_autofill_js(username: &str, password: &str) -> String {
    let u_json = serde_json::to_string(username).unwrap_or_else(|_| "\"\"".to_string());
    let p_json = serde_json::to_string(password).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"(function(u,p){{
  function setVal(el,val){{
    if(!el||el.disabled||el.readOnly)return false;
    try{{
      var desc=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value');
      if(desc&&desc.set)desc.set.call(el,val);
      else el.value=val;
      el.dispatchEvent(new Event('input',{{bubbles:true}}));
      el.dispatchEvent(new Event('change',{{bubbles:true}}));
      return true;
    }}catch(_){{return false;}}
  }}
  function isVisible(el){{
    if(!el||el.type==='hidden'||el.disabled||el.readOnly)return false;
    var r=el.getBoundingClientRect();
    return r&&r.width>4&&r.height>4;
  }}
  function isUserField(el){{
    if(!el||el.tagName!=='INPUT'||!isVisible(el))return false;
    var t=(el.type||'text').toLowerCase();
    if(t==='password'||t==='checkbox'||t==='radio'||t==='submit'||t==='button'||t==='search'||t==='file'||t==='number'||t==='date')return false;
    if(t==='email')return true;
    var ac=(el.autocomplete||'').toLowerCase();
    if(ac.indexOf('username')!==-1||ac.indexOf('email')!==-1)return true;
    var nm=((el.name||'')+' '+(el.id||'')+' '+(el.placeholder||'')+' '+(el.getAttribute&&el.getAttribute('aria-label')||'')).toLowerCase();
    if(/user|email|e-mail|login|ident|account|phone|nim|npm|nip/.test(nm))return true;
    return (t==='text'||t==='tel')&&!!(el.form&&el.form.querySelector('input[type="password"]'));
  }}
  var active=document.activeElement;
  var scope=(active&&active.form)||document;
  var userEl=(active&&isUserField(active))?active:null;
  var pwEl=(active&&active.tagName==='INPUT'&&(active.type||'').toLowerCase()==='password'&&isVisible(active))?active:null;
  var inputs=scope.querySelectorAll('input');
  for(var i=0;i<inputs.length;i++){{
    var el=inputs[i];
    if(!pwEl&&(el.type||'').toLowerCase()==='password'&&isVisible(el))pwEl=el;
    if(!userEl&&isUserField(el))userEl=el;
  }}
  if(userEl&&u)setVal(userEl,u);
  if(pwEl&&p)setVal(pwEl,p);
}})({u_json},{p_json});"#
    )
}

const PASSWORD_CAPTURE_JS: &str = r#"(function(){
if(window.__ixoPwHooked)return;
window.__ixoPwHooked=true;
var UKEY='__ixo_pw_u';
var lastUser='';
var lastPw='';
var lastEmitted='';
function readSavedUser(){
  try{return sessionStorage.getItem(UKEY)||'';}catch(_){return '';}
}
function saveUser(v){
  if(!v)return;
  lastUser=v;
  try{sessionStorage.setItem(UKEY,v);}catch(_){}
}
function isUserInput(el){
  if(!el||el.tagName!=='INPUT')return false;
  var t=(el.type||'text').toLowerCase();
  if(t==='password'||t==='hidden'||t==='checkbox'||t==='radio'||t==='submit'||t==='button'||t==='search'||t==='file'||t==='number'||t==='date')return false;
  if(t==='email')return true;
  var ac=(el.autocomplete||'').toLowerCase();
  if(ac.indexOf('username')!==-1||ac.indexOf('email')!==-1)return true;
  var nm=((el.name||'')+' '+(el.id||'')+' '+(el.placeholder||'')+' '+(el.getAttribute&&el.getAttribute('aria-label')||'')).toLowerCase();
  if(/user|email|e-mail|login|ident|account|phone|nim|npm|nip/.test(nm))return true;
  if((t==='text'||t==='tel')&&el.form&&el.form.querySelector('input[type="password"]'))return true;
  return false;
}
var activeField=null;
var blurTimer=null;
function emitLog(msg){
  var logFn=window.__ixoLog||(typeof console!=='undefined'&&console.log&&console.log.bind(console));
  if(logFn){try{logFn(msg);}catch(_){}}
}
function emitFocus(el){
  if(window!==window.top)return;
  if(!el||el.tagName!=='INPUT'||el.disabled||el.readOnly)return;
  var t=(el.type||'text').toLowerCase();
  var isPw=(t==='password');
  if(!isPw&&!isUserInput(el))return;
  var origin=location.origin||'';
  if(!origin||origin==='null')return;
  var r=el.getBoundingClientRect();
  if(!r||r.width<10||r.height<8)return;
  if(blurTimer){clearTimeout(blurTimer);blurTimer=null;}
  activeField=el;
  emitLog('__IXO_PW_FOCUS__:'+JSON.stringify({
    origin:origin,
    is_password:isPw,
    x:Math.round(r.left),
    y:Math.round(r.top),
    width:Math.round(r.width),
    height:Math.round(r.height),
    query:isPw?'':(el.value||'').trim().slice(0,64)
  }));
}
function scheduleBlur(){
  if(blurTimer)clearTimeout(blurTimer);
  blurTimer=setTimeout(function(){
    blurTimer=null;
    activeField=null;
    emitLog('__IXO_PW_BLUR__');
  },220);
}
function findUsername(scope){
  var root=scope||document;
  var inputs=root.querySelectorAll('input');
  for(var i=0;i<inputs.length;i++){
    var el=inputs[i];
    if(isUserInput(el)&&el.value&&el.value.trim()){
      return el.value.trim();
    }
  }
  return lastUser||readSavedUser()||'';
}
function findPassword(scope){
  var root=scope||document;
  var pws=root.querySelectorAll('input[type="password"]');
  for(var i=0;i<pws.length;i++){
    if(pws[i].value&&pws[i].value.length>0)return pws[i].value;
  }
  return lastPw||'';
}
function emitCred(scope){
  var pw=findPassword(scope);
  if(!pw)return;
  var user=findUsername(scope);
  var origin=location.origin||'';
  if(!origin||origin==='null')return;
  var key=origin+'\0'+user+'\0'+pw;
  if(key===lastEmitted)return;
  lastEmitted=key;
  lastPw='';
  try{sessionStorage.removeItem(UKEY);}catch(_){}
  var logFn=window.__ixoLog||(typeof console!=='undefined'&&console.log&&console.log.bind(console));
  if(logFn){
    try{logFn('__IXO_PW__:'+JSON.stringify({origin:origin,username:user,password:pw}));}catch(_){}
  }
}
function onInput(e){
  var el=e&&e.target;
  if(!el||el.tagName!=='INPUT')return;
  var t=(el.type||'').toLowerCase();
  if(t==='password'){
    if(el.value&&el.value.length>0)lastPw=el.value;
  }else if(isUserInput(el)&&el.value&&el.value.trim()){
    saveUser(el.value.trim());
  }
  if(el===activeField)emitFocus(el);
}
document.addEventListener('input',onInput,true);
document.addEventListener('change',onInput,true);
document.addEventListener('focusin',function(e){emitFocus(e&&e.target);},true);
document.addEventListener('click',function(e){
  if(e&&e.target&&e.target.tagName==='INPUT')emitFocus(e.target);
},true);
document.addEventListener('focusout',function(e){
  if(activeField&&e&&e.target===activeField)scheduleBlur();
},true);
window.addEventListener('scroll',function(){if(activeField)scheduleBlur();},true);
if(document.activeElement&&document.activeElement.tagName==='INPUT'){
  emitFocus(document.activeElement);
}
document.addEventListener('submit',function(e){
  emitCred(e&&e.target&&e.target.querySelectorAll?e.target:document);
},true);
document.addEventListener('keydown',function(e){
  if(e&&e.key==='Enter'&&e.target&&e.target.tagName==='INPUT'&&(e.target.type||'').toLowerCase()==='password'){
    emitCred(e.target.form||document);
  }
},true);
document.addEventListener('click',function(e){
  if(!lastPw&&!document.querySelector('input[type="password"]'))return;
  var btn=e&&e.target&&e.target.closest?e.target.closest('button,input[type="submit"],[role="button"]'):null;
  if(!btn)return;
  var scope=btn.form||document;
  if(findPassword(scope))emitCred(scope);
},true);
window.addEventListener('pagehide',function(){
  if(lastPw)emitCred(document);
},true);
})();"#;

#[cfg(target_os = "linux")]
const CLIPBOARD_WRITE_BRIDGE_JS: &str = r#"(function(){
    if (window.__ixoClipBridge) return;
    window.__ixoClipBridge = true;
    const sendClip = (val) => {
        try {
            const s = typeof val === 'string' ? val : String(val == null ? '' : val);
            if (!s) return;
            const log = window.__ixoLog || console.log.bind(console);
            log('__IXO_CLIP__:' + JSON.stringify(s));
        } catch (_) {}
    };
    const deepActiveElement = () => {
        let el = document.activeElement;
        while (el && el.shadowRoot && el.shadowRoot.activeElement) {
            el = el.shadowRoot.activeElement;
        }
        return el;
    };
    const readSelectionText = () => {
        try {
            const el = deepActiveElement();
            if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA') && typeof el.selectionStart === 'number') {
                const slice = el.value.slice(el.selectionStart, el.selectionEnd);
                if (slice) return slice;
            }
            if (window.getSelection) {
                const s = String(window.getSelection() || '');
                if (s) return s;
            }
        } catch (_) {}
        return '';
    };
    try {
        if (typeof Clipboard !== 'undefined' && Clipboard.prototype) {
            const origWriteText = Clipboard.prototype.writeText;
            if (typeof origWriteText === 'function') {
                Clipboard.prototype.writeText = function(text) {
                    const s = typeof text === 'string' ? text : String(text == null ? '' : text);
                    sendClip(s);
                    try {
                        const p = origWriteText.call(this, s);
                        return p && typeof p.catch === 'function' ? p.catch(() => undefined) : Promise.resolve();
                    } catch (_) {
                        return Promise.resolve();
                    }
                };
            }
            const origWrite = Clipboard.prototype.write;
            if (typeof origWrite === 'function') {
                Clipboard.prototype.write = function(items) {
                    try {
                        if (items && typeof items[Symbol.iterator] === 'function') {
                            for (const item of items) {
                                if (item && Array.isArray(item.types) && item.types.includes('text/plain') && typeof item.getType === 'function') {
                                    item.getType('text/plain').then(b => b && b.text ? b.text() : '').then(sendClip).catch(() => {});
                                }
                            }
                        }
                    } catch (_) {}
                    try {
                        const p = origWrite.call(this, items);
                        return p && typeof p.catch === 'function' ? p.catch(() => undefined) : Promise.resolve();
                    } catch (_) {
                        return Promise.resolve();
                    }
                };
            }
        }
    } catch (_) {}
    try {
        const origSetData = typeof DataTransfer !== 'undefined' && DataTransfer.prototype && DataTransfer.prototype.setData;
        let inCopyEvent = false;
        if (typeof origSetData === 'function') {
            DataTransfer.prototype.setData = function(format, data) {
                if (inCopyEvent && typeof format === 'string' && format.toLowerCase().startsWith('text/plain')) {
                    sendClip(data);
                }
                return origSetData.apply(this, arguments);
            };
        }
        document.addEventListener('copy', () => { inCopyEvent = true; queueMicrotask(() => { inCopyEvent = false; }); }, true);
        document.addEventListener('cut', () => { inCopyEvent = true; queueMicrotask(() => { inCopyEvent = false; }); }, true);
        const origExec = document.execCommand;
        if (typeof origExec === 'function') {
            document.execCommand = function(cmd) {
                const c = typeof cmd === 'string' ? cmd.toLowerCase() : '';
                if (c === 'copy' || c === 'cut') {
                    const sel = readSelectionText();
                    if (sel) sendClip(sel);
                }
                return origExec.apply(this, arguments);
            };
        }
    } catch (_) {}
})();"#;

pub fn write_os_clipboard_text(text: &str) {
    #[cfg(target_os = "linux")]
    {
        use std::io::Write as _;
        if text.is_empty() {
            return;
        }
        let payload = text.to_string();
        std::thread::spawn(move || {
            if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                let mut copied = false;
                if let Ok(mut child) = std::process::Command::new("wl-copy")
                    .args(["--type", "text/plain;charset=utf-8"])
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                {
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(payload.as_bytes());
                    }
                    copied = child.wait().is_ok_and(|s| s.success());
                }
                if !copied {
                    let _ = winit::platform::wayland::write_wayland_clipboard_text(payload.clone());
                }
            }
            if std::env::var_os("DISPLAY").is_some() {
                if let Ok(mut child) = std::process::Command::new("xclip")
                    .args(["-selection", "clipboard"])
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                {
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(payload.as_bytes());
                    }
                    let _ = child.wait();
                }
            }
        });
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = text;
    }
}

static ZERO_COPY_GPU_INIT: OnceLock<()> = OnceLock::new();
static ZERO_COPY_GPU_ACTIVE: AtomicBool = AtomicBool::new(false);
static ZERO_COPY_FALLBACK_PENDING: AtomicBool = AtomicBool::new(false);
static ZERO_COPY_FALLBACK_RECREATE: AtomicBool = AtomicBool::new(false);
static ZERO_COPY_FALLBACK_REASON: OnceLock<String> = OnceLock::new();

#[cfg(target_os = "linux")]
fn linux_has_hardware_vulkan_icd() -> bool {
    let is_hw_icd = |name: &str| {
        let lower = name.to_ascii_lowercase();
        lower.ends_with(".json")
            && !lower.contains("lvp_")
            && !lower.contains("lavapipe")
            && !lower.contains("swiftshader")
    };
    for var in ["VK_ICD_FILENAMES", "VK_DRIVER_FILES"] {
        if let Ok(val) = std::env::var(var) {
            for p in val.split(':') {
                if !p.is_empty() && std::path::Path::new(p).is_file() && is_hw_icd(p) {
                    return true;
                }
            }
        }
    }
    for dir in [
        "/usr/share/vulkan/icd.d",
        "/etc/vulkan/icd.d",
        "/usr/local/share/vulkan/icd.d",
    ] {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if is_hw_icd(&name) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn is_zero_copy_gpu_enabled() -> bool {
    ZERO_COPY_GPU_INIT.get_or_init(|| {
        let enabled = if !cfg!(any(target_os = "linux", target_os = "windows", target_os = "macos"))
        {
            false
        } else if let Ok(val) = std::env::var("IXO_ZERO_COPY") {
            let v = val.trim().to_ascii_lowercase();
            !matches!(v.as_str(), "0" | "false" | "off" | "no")
        } else if std::env::var_os("IXO_SOFTWARE_RENDER").is_some() {
            false
        } else {
            #[cfg(target_os = "linux")]
            let hw_vulkan = linux_has_hardware_vulkan_icd();
            #[cfg(not(target_os = "linux"))]
            let hw_vulkan = true;
            if !hw_vulkan {
                eprintln!(
                    "[ixo][gpu] No hardware Vulkan ICD found; falling back to Compatibility mode"
                );
                false
            } else {
                let cfg = crate::config::Config::load();
                cfg.performance.hardware_acceleration && cfg.performance.zero_copy_gpu
            }
        };
        ZERO_COPY_GPU_ACTIVE.store(enabled, Ordering::Release);
    });
    ZERO_COPY_GPU_ACTIVE.load(Ordering::Acquire)
}

/// Automatically disable Zero-Copy GPU rendering at runtime when the active GPU driver
/// cannot import shared textures or emits no accelerated frames, preventing a blank/gray
/// viewport. `needs_recreate` asks the UI layer to recreate existing `shared_texture_enabled=1`
/// CEF browsers in Compatibility (`on_paint`) mode.
pub fn trigger_zero_copy_fallback(reason: &str, needs_recreate: bool) {
    let _ = is_zero_copy_gpu_enabled();
    if needs_recreate {
        ZERO_COPY_FALLBACK_RECREATE.store(true, Ordering::Release);
    }
    if ZERO_COPY_GPU_ACTIVE.swap(false, Ordering::AcqRel) {
        let _ = ZERO_COPY_FALLBACK_REASON.set(reason.to_string());
        ZERO_COPY_FALLBACK_PENDING.store(true, Ordering::Release);
        eprintln!("[ixo][gpu] Auto-fallback to Compatibility Mode: {reason}");
        #[cfg(not(test))]
        {
            let log_path = crate::storage::data_dir().join("gpu_fallback.log");
            let line = format!(
                "{} Auto-fallback to Compatibility Mode: {reason}\n",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
            );
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)
                .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
        }
        wake_ui_event_loop();
    }
}

pub fn take_zero_copy_fallback_pending() -> Option<(String, bool)> {
    if ZERO_COPY_FALLBACK_PENDING.swap(false, Ordering::AcqRel) {
        let reason = ZERO_COPY_FALLBACK_REASON
            .get()
            .cloned()
            .unwrap_or_else(|| "Zero-Copy GPU unavailable".to_string());
        let needs_recreate = ZERO_COPY_FALLBACK_RECREATE.swap(false, Ordering::AcqRel);
        Some((reason, needs_recreate))
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn select_linux_vulkan_icds(
    drm_vendors: &[String],
    icd_files: &[std::path::PathBuf],
    prefer_low_power: bool,
) -> (bool, Option<String>) {
    let is_software_icd = |name: &str| {
        name.contains("lvp_")
            || name.contains("lavapipe")
            || name.contains("swiftshader")
            || name.contains("virtio")
    };
    let has_hw_icd = icd_files.iter().any(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .map(|n| {
                let lower = n.to_ascii_lowercase();
                lower.ends_with(".json") && !is_software_icd(&lower)
            })
            .unwrap_or(false)
    });
    if !prefer_low_power || !has_hw_icd {
        return (has_hw_icd, None);
    }

    // On hybrid laptops (Intel/AMD iGPU + NVIDIA dGPU), `libvulkan` dlopens every ICD in
    // `/usr/share/vulkan/icd.d/` during adapter enumeration — mapping 15-25 MB of unused
    // NVIDIA driver libraries into Ixo Browser Core even though `WGPU_POWER_PREF=low` always
    // selects the iGPU. Pin `VK_DRIVER_FILES` to the iGPU's ICD(s) when an Intel or AMD DRM
    // render node is present, leaving NVIDIA-only desktops completely untouched.
    let has_intel = drm_vendors.iter().any(|v| v.eq_ignore_ascii_case("0x8086"));
    let has_amd = drm_vendors.iter().any(|v| v.eq_ignore_ascii_case("0x1002"));
    let prefixes: &[&str] = if has_intel {
        &["intel_"]
    } else if has_amd {
        &["radeon_", "amd_"]
    } else {
        return (has_hw_icd, None);
    };

    let mut matched: Vec<String> = icd_files
        .iter()
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| {
                    let lower = n.to_ascii_lowercase();
                    lower.ends_with(".json")
                        && prefixes.iter().any(|pref| lower.starts_with(pref))
                })
                .unwrap_or(false)
        })
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    matched.sort();
    matched.dedup();
    if matched.is_empty() {
        (has_hw_icd, None)
    } else {
        (has_hw_icd, Some(matched.join(":")))
    }
}

#[cfg(target_os = "linux")]
fn probe_linux_drm_and_vulkan_icds() -> (Vec<String>, Vec<std::path::PathBuf>) {
    let mut vendors = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
        let mut nodes: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("renderD"))
                    .unwrap_or(false)
            })
            .collect();
        nodes.sort();
        for node in nodes {
            if let Ok(v) = std::fs::read_to_string(node.join("device/vendor")) {
                let trimmed = v.trim();
                if !trimmed.is_empty() {
                    vendors.push(trimmed.to_string());
                }
            }
        }
    }
    let mut icds = Vec::new();
    for dir in ["/usr/share/vulkan/icd.d", "/etc/vulkan/icd.d"] {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    icds.push(path);
                }
            }
        }
    }
    (vendors, icds)
}

pub fn init_platform_env() {
    let zero_copy = is_zero_copy_gpu_enabled();
    let is_browser_process = !std::env::args_os()
        .any(|a| a.to_string_lossy().starts_with("--type="));
    // Prefer the integrated / low-power GPU across all OSes & render modes (Linux Zero-Copy
    // + Compat, Windows DX12 + GL, macOS) unless the user explicitly sets WGPU_POWER_PREF.
    // Prevents iced_wgpu from waking discrete GPUs on hybrid laptops just to draw browser
    // chrome, and keeps Linux DMA-BUF imports on the same iGPU as Chromium/Wayland.
    if std::env::var_os("WGPU_POWER_PREF").is_none() {
        std::env::set_var("WGPU_POWER_PREF", "low");
    }
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("__NV_DISABLE_EXPLICIT_SYNC").is_none() {
            std::env::set_var("__NV_DISABLE_EXPLICIT_SYNC", "1");
        }
        // Ensure GTK's OsSettingsProviderGtk::PrefersOverlayScrollbars() returns true
        // even on KDE Plasma where gtk-overlay-scrolling defaults to 0.
        if std::env::var_os("GTK_OVERLAY_SCROLLING").is_none() {
            std::env::set_var("GTK_OVERLAY_SCROLLING", "1");
        }
        // Chromium's MPRIS media session (KDE/GNOME/Hyprland media widgets) reads
        // $CHROME_DESKTOP for its `DesktopEntry` and otherwise falls back to
        // "chromium-browser", which makes shells show the Chromium name and logo for
        // YouTube/Spotify playback. Point it at Ixo's own desktop file (Icon=ixo).
        if std::env::var_os("CHROME_DESKTOP").is_none() {
            std::env::set_var("CHROME_DESKTOP", "ixo.desktop");
        }
        // On Wayland, winit already paces RedrawRequested to the compositor's exact
        // wl_surface::frame VSync callback via pre_present_notify(). Keeping wgpu in
        // AutoVsync (Fifo) + desired_maximum_frame_latency=1 adds a second blocking
        // wl_surface::frame inside Mesa's Vulkan WSI, slashing 144Hz down to ~36fps.
        // AutoNoVsync (Immediate/Mailbox fallback) eliminates the double-VSync stall
        // while remaining compositor-VSynced and tear-free under Wayland.
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && std::env::var_os("ICED_PRESENT_MODE").is_none()
        {
            std::env::set_var("ICED_PRESENT_MODE", "no_vsync");
        }
        if is_browser_process {
            let prefer_low = std::env::var("WGPU_POWER_PREF")
                .map(|v| !v.eq_ignore_ascii_case("high"))
                .unwrap_or(true);
            let (drm_vendors, icd_files) = probe_linux_drm_and_vulkan_icds();
            let (has_hw_vk, igpu_icds) =
                select_linux_vulkan_icds(&drm_vendors, &icd_files, prefer_low);
            // Force Vulkan backend on Linux whenever a hardware Vulkan ICD exists (both
            // Zero-Copy ON and Compatibility mode) so `iced_wgpu` never probes OpenGL/EGL
            // alongside Vulkan (saves ~15-25 MB of unused Mesa Gallium/LLVM/NVIDIA libs).
            if std::env::var_os("WGPU_BACKEND").is_none() && (zero_copy || has_hw_vk) {
                std::env::set_var("WGPU_BACKEND", "vulkan");
            }
            if std::env::var_os("VK_DRIVER_FILES").is_none()
                && std::env::var_os("VK_ICD_FILENAMES").is_none()
            {
                if let Some(files) = igpu_icds {
                    std::env::set_var("VK_DRIVER_FILES", &files);
                }
            }
        }
        if zero_copy {
            if std::env::var_os("WGPU_BACKEND").is_none() {
                std::env::set_var("WGPU_BACKEND", "vulkan");
            }
            // Workaround upstream CEF #4313 on AMD/Mesa Wayland (DCC modifier failure).
            if std::env::var_os("AMD_DEBUG").is_none() {
                std::env::set_var("AMD_DEBUG", "nodcc");
            }
            if is_browser_process {
                eprintln!("[ixo][gpu] Render mode: Zero-Copy GPU (Linux Vulkan DMA-BUF, auto-fallback enabled)");
            }
        } else if is_browser_process {
            eprintln!("[ixo][gpu] Render mode: Compatibility (CPU->GPU on_paint)");
        }
    }
    #[cfg(target_os = "windows")]
    {
        win_toast::set_process_app_id();
        if std::env::var_os("WGPU_BACKEND").is_none() {
            if zero_copy {
                std::env::set_var("WGPU_BACKEND", "dx12");
            } else {
                std::env::set_var("WGPU_BACKEND", "gl");
            }
        }
        if is_browser_process {
            if zero_copy {
                eprintln!("[ixo][gpu] Render mode: Zero-Copy GPU (Windows DX12 DXGI, auto-fallback enabled)");
            } else {
                eprintln!("[ixo][gpu] Render mode: Compatibility (OpenGL + CPU->GPU on_paint)");
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if is_browser_process {
            if zero_copy {
                eprintln!("[ixo][gpu] Render mode: Zero-Copy GPU (macOS Metal IOSurface, auto-fallback enabled)");
            } else {
                eprintln!("[ixo][gpu] Render mode: Compatibility (CPU->GPU on_paint)");
            }
        }
    }
}

fn current_time_hhmm() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

/// Verified, non-redundant Chromium `--disable-features` shared across all platforms.
const BASE_DISABLED_FEATURES: &str = "BackForwardCache,SpareRendererForSitePerProcess,MediaRouter,OptimizationHints,OptimizationGuideModelDownloading,OptimizationGuideOnDeviceModel,Prerender2,PreloadMediaEngagementData,Translate,TranslateUI,AutofillServerCommunication,InterestFeedContentSuggestions,HeavyAdPrivacyMitigations,FedCm,LiveCaption,LiveCaptionMultiLanguage,GlobalMediaControls,LensOverlay,TabOrganization,HistoryEmbeddings,ReadingList,ShoppingList,BrowsingTopics,Fledge,InterestGroupStorage,AttributionReportingCrossAppWeb,ConversionMeasurement,SharedStorageAPI,PrivateAggregationApi,PrivacySandboxAdsAPIsOverride,FencedFrames,SpeculationRulesPrefetchFuture,SpeculationRulesPointerHoverHeuristics,PreloadingHeuristicsMLModel,kFileChooserMinWindowSize,FileChooserMinWindowSize";

#[cfg(target_os = "linux")]
fn linux_vaapi_opt_in() -> bool {
    std::env::var("IXO_ENABLE_VAAPI")
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "on" | "yes"
            )
        })
        .unwrap_or(false)
}

fn chromium_disabled_features(is_linux: bool, disable_vulkan: bool, enable_vaapi: bool) -> String {
    let mut out = String::with_capacity(BASE_DISABLED_FEATURES.len() + 72);
    if is_linux && !enable_vaapi {
        out.push_str("VaapiVideoDecoder,VaapiVideoEncoder,VaapiIgnoreDriverChecks,");
    }
    out.push_str(BASE_DISABLED_FEATURES);
    if is_linux && disable_vulkan {
        out.push_str(",Vulkan");
    }
    out
}

fn chromium_enabled_features(is_linux: bool) -> &'static str {
    if is_linux {
        "AsyncDns,DnsOverHttps,OverlayScrollbar:mode/overlay,OverlayScrollbarFlashWhenMouseEnter,IntensiveWakeUpThrottling,QuickIntensiveWakeUpThrottlingAfterLoading,MemoryPurgeInBackground,MemoryPurgeOnFreeze,WebRTCPipeWireCapturer"
    } else {
        "AsyncDns,DnsOverHttps,OverlayScrollbar:mode/overlay,OverlayScrollbarFlashWhenMouseEnter,IntensiveWakeUpThrottling,QuickIntensiveWakeUpThrottlingAfterLoading,MemoryPurgeInBackground,MemoryPurgeOnFreeze"
    }
}

#[derive(Debug, Clone)]
struct RendererBrowserConfig {
    shield: bool,
    disabled_shield_hosts: HashSet<String>,
    wayland_share: bool,
    is_devtools: bool,
    notif_perms: HashMap<String, String>,
}

impl Default for RendererBrowserConfig {
    fn default() -> Self {
        let mut shield = true;
        let mut disabled_shield_hosts = HashSet::new();
        let mut wayland_share = false;
        for arg in std::env::args() {
            if let Some(v) = arg.strip_prefix("--ixo-shield=") {
                shield = v != "0";
            } else if let Some(v) = arg.strip_prefix("--ixo-shield-disabled-hosts=") {
                for host in v.split(',') {
                    let h = host.trim().to_ascii_lowercase();
                    if !h.is_empty() {
                        disabled_shield_hosts.insert(h);
                    }
                }
            } else if let Some(v) = arg.strip_prefix("--ixo-wayland-share=") {
                wayland_share = v == "1";
            }
        }
        Self {
            shield,
            disabled_shield_hosts,
            wayland_share,
            is_devtools: false,
            notif_perms: HashMap::new(),
        }
    }
}

impl RendererBrowserConfig {
    fn from_extra_info(extra_info: Option<&mut DictionaryValue>) -> Self {
        let mut cfg = RENDERER_FALLBACK_CONFIG
            .get_or_init(|| Mutex::new(RendererBrowserConfig::default()))
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        cfg.is_devtools = false;
        let Some(dict) = extra_info else {
            return cfg;
        };
        let k_shield = CefString::from("shield");
        if dict.has_key(Some(&k_shield)) != 0 {
            cfg.shield = dict.bool(Some(&k_shield)) != 0;
        }
        let k_disabled = CefString::from("shield_disabled_hosts");
        if dict.has_key(Some(&k_disabled)) != 0 {
            let raw = CefString::from(&dict.string(Some(&k_disabled))).to_string();
            if let Ok(parsed) = serde_json::from_str::<Vec<String>>(&raw) {
                cfg.disabled_shield_hosts = parsed
                    .into_iter()
                    .map(|h| h.trim().to_ascii_lowercase())
                    .filter(|h| !h.is_empty())
                    .collect();
            }
        }
        let k_wl = CefString::from("wayland_share");
        if dict.has_key(Some(&k_wl)) != 0 {
            cfg.wayland_share = dict.bool(Some(&k_wl)) != 0;
        }
        let k_dt = CefString::from("is_devtools");
        if dict.has_key(Some(&k_dt)) != 0 {
            cfg.is_devtools = dict.bool(Some(&k_dt)) != 0;
        }
        let k_np = CefString::from("notif_perms");
        if dict.has_key(Some(&k_np)) != 0 {
            let raw = CefString::from(&dict.string(Some(&k_np))).to_string();
            if let Ok(parsed) = serde_json::from_str::<HashMap<String, String>>(&raw) {
                cfg.notif_perms = parsed;
            }
        }
        cfg
    }

    fn is_shield_active_for_url(&self, url: &str) -> bool {
        if !self.shield {
            return false;
        }
        let Some(host) = crate::filter::extract_host_lower(url) else {
            return true;
        };
        !self.disabled_shield_hosts.contains(&host)
    }

    fn apply_shield_update(&mut self, global_state: i32, host: &str, host_enabled: bool) {
        if global_state >= 0 {
            self.shield = global_state != 0;
        }
        let h = host.trim().to_ascii_lowercase();
        if !h.is_empty() {
            if host_enabled {
                self.disabled_shield_hosts.remove(&h);
            } else {
                self.disabled_shield_hosts.insert(h);
            }
        }
    }

    fn notif_perms_json(&self) -> String {
        serde_json::to_string(&self.notif_perms).unwrap_or_else(|_| "{}".to_string())
    }
}

static RENDERER_BROWSER_CONFIG: OnceLock<Mutex<HashMap<i32, RendererBrowserConfig>>> =
    OnceLock::new();
static RENDERER_FALLBACK_CONFIG: OnceLock<Mutex<RendererBrowserConfig>> = OnceLock::new();

fn is_webstore_url(url: &str) -> bool {
    let Some(host) = crate::filter::extract_host_lower(url) else {
        return false;
    };
    host == "chromewebstore.google.com"
        || (host == "chrome.google.com" && url.contains("/webstore"))
}

fn is_youtube_url(url: &str) -> bool {
    let Some(host) = crate::filter::extract_host_lower(url) else {
        return false;
    };
    host == "youtube.com" || host.ends_with(".youtube.com")
}

/// YouTube hosts where `youtube_ads.js` should inject (excluding sign-in, consent, and Studio).
fn is_youtube_stealth_target(url: &str) -> bool {
    if !is_youtube_url(url) {
        return false;
    }
    let Some(host) = crate::filter::extract_host_lower(url) else {
        return false;
    };
    host != "accounts.youtube.com"
        && host != "consent.youtube.com"
        && host != "studio.youtube.com"
}

fn eval_in_context(ctx: &V8Context, code: &str, script_name: &str) {
    let code_cef = CefString::from(code);
    let url_cef = CefString::from(script_name);
    let mut retval = None;
    let mut exc = None;
    let _ = ctx.eval(
        Some(&code_cef),
        Some(&url_cef),
        1,
        Some(&mut retval),
        Some(&mut exc),
    );
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
static LAST_RENDERER_TRIM_MS: AtomicU64 = AtomicU64::new(0);

fn trim_renderer_glibc_heap(force: bool) {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        let now_ms = monotonic_ms();
        let prev = LAST_RENDERER_TRIM_MS.load(Ordering::Relaxed);
        if !force && now_ms.saturating_sub(prev) < 8_000 {
            return;
        }
        if LAST_RENDERER_TRIM_MS
            .compare_exchange(prev, now_ms, Ordering::AcqRel, Ordering::Relaxed)
            .is_err()
        {
            return;
        }
        extern "C" {
            fn malloc_trim(pad: usize) -> c_int;
        }
        unsafe {
            let _ = malloc_trim(0);
        }
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    let _ = force;
}

#[cfg(target_os = "linux")]
static RENDERER_HOST_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(target_os = "linux")]
static RENDERER_COMM_TAG: OnceLock<String> = OnceLock::new();
#[cfg(target_os = "linux")]
static RESOLVED_TAG_PIDS: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();

#[cfg(target_os = "linux")]
fn set_linux_thread_comm(name: &str) {
    let mut buf = [0u8; 16];
    let bytes = name.as_bytes();
    let n = bytes.len().min(15);
    buf[..n].copy_from_slice(&bytes[..n]);
    buf[n] = 0;
    unsafe {
        let _ = libc::prctl(libc::PR_SET_NAME, buf.as_ptr() as libc::c_ulong, 0, 0, 0);
    }
}

#[cfg(target_os = "linux")]
fn format_renderer_comm_tag(seed: u64) -> String {
    format!("ixoR{:08x}", (seed ^ (seed >> 32)) as u32)
}

#[cfg(target_os = "linux")]
fn renderer_pid_and_tag() -> (u32, String) {
    let cached = RENDERER_HOST_PID.load(Ordering::Acquire);
    if cached > 1 {
        return (cached, String::new());
    }
    let raw = std::process::id();
    if raw > 1 {
        RENDERER_HOST_PID.store(raw, Ordering::Release);
        return (raw, String::new());
    }
    // Inside Chromium's Linux PID namespace (`CLONE_NEWPID`), `getpid()` always returns 1.
    // Briefly tag `/proc/<host_pid>/comm` via seccomp-allowed `PR_SET_NAME` until the
    // browser process resolves the real host PID and acknowledges with `"ixo-renderer-pid-ack"`.
    let tag = RENDERER_COMM_TAG.get_or_init(|| {
        use std::hash::{BuildHasher, Hasher};
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        h.write_usize(&RENDERER_HOST_PID as *const _ as usize);
        format_renderer_comm_tag(h.finish())
    });
    set_linux_thread_comm(tag);
    (1, tag.clone())
}

#[cfg(not(target_os = "linux"))]
fn renderer_pid_and_tag() -> (u32, String) {
    (std::process::id(), String::new())
}

fn send_renderer_pid_message(frame: &Frame, url: &str) {
    let Some(mut msg) = cef::process_message_create(Some(&CefString::from("ixo-renderer-pid")))
    else {
        return;
    };
    let (pid, tag) = renderer_pid_and_tag();
    if let Some(args) = msg.argument_list() {
        args.set_int(0, pid as c_int);
        args.set_string(1, Some(&CefString::from(url)));
        args.set_string(2, Some(&CefString::from(tag.as_str())));
    }
    frame.send_process_message(ProcessId::BROWSER, Some(&mut msg));
}

wrap_browser_process_handler! {
    struct IxoBrowserProcessHandler;

    impl BrowserProcessHandler {
        fn on_before_child_process_launch(&self, command_line: Option<&mut CommandLine>) {
            let Some(cmd) = command_line else { return; };
            let shield_val = if crate::filter::is_global_shield_enabled() {
                "1"
            } else {
                "0"
            };
            cmd.append_switch_with_value(
                Some(&CefString::from("ixo-shield")),
                Some(&CefString::from(shield_val)),
            );
            let disabled_hosts = crate::filter::disabled_shield_hosts_snapshot();
            if !disabled_hosts.is_empty() {
                let csv = disabled_hosts.join(",");
                cmd.append_switch_with_value(
                    Some(&CefString::from("ixo-shield-disabled-hosts")),
                    Some(&CefString::from(csv.as_str())),
                );
            }
            if screen_share::is_native_wayland_screen_share_available() {
                cmd.append_switch_with_value(
                    Some(&CefString::from("ixo-wayland-share")),
                    Some(&CefString::from("1")),
                );
            }
        }
    }
}

wrap_render_process_handler! {
    struct IxoRenderProcessHandler;

    impl RenderProcessHandler {
        fn on_browser_created(
            &self,
            browser: Option<&mut Browser>,
            extra_info: Option<&mut DictionaryValue>,
        ) {
            let Some(b) = browser else { return; };
            let cfg = RendererBrowserConfig::from_extra_info(extra_info);
            if let Ok(mut fb) = RENDERER_FALLBACK_CONFIG
                .get_or_init(|| Mutex::new(RendererBrowserConfig::default()))
                .lock()
            {
                fb.shield = cfg.shield;
                fb.disabled_shield_hosts = cfg.disabled_shield_hosts.clone();
                fb.wayland_share = cfg.wayland_share;
                if !cfg.notif_perms.is_empty() {
                    fb.notif_perms = cfg.notif_perms.clone();
                }
            }
            if let Ok(mut map) = RENDERER_BROWSER_CONFIG
                .get_or_init(|| Mutex::new(HashMap::new()))
                .lock()
            {
                map.insert(b.identifier(), cfg);
            }
        }

        fn on_browser_destroyed(&self, browser: Option<&mut Browser>) {
            let Some(b) = browser else { return; };
            if let Some(map) = RENDERER_BROWSER_CONFIG.get() {
                if let Ok(mut guard) = map.lock() {
                    guard.remove(&b.identifier());
                }
            }
        }

        fn on_context_created(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            let (Some(b), Some(f), Some(ctx)) = (browser, frame, context) else {
                return;
            };
            let url = CefString::from(&f.url()).to_string();
            let is_main = f.is_main() != 0;
            if is_main {
                send_renderer_pid_message(f, &url);
            }
            if url.starts_with("devtools://")
                || !(url.starts_with("http://") || url.starts_with("https://"))
            {
                return;
            }
            let cfg = RENDERER_BROWSER_CONFIG
                .get()
                .and_then(|m| m.lock().ok())
                .and_then(|m| m.get(&b.identifier()).cloned())
                .unwrap_or_else(|| {
                    RENDERER_FALLBACK_CONFIG
                        .get_or_init(|| Mutex::new(RendererBrowserConfig::default()))
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default()
                });
            if cfg.is_devtools {
                return;
            }
            let notif_js = build_notification_bridge_boot_js_from_json(&cfg.notif_perms_json());
            eval_in_context(ctx, &notif_js, "ixo://boot/notif.js");
            if cfg.wayland_share {
                eval_in_context(
                    ctx,
                    screen_share::build_screen_share_boot_js(),
                    "ixo://boot/screen_share.js",
                );
            }
            if is_main && is_webstore_url(&url) {
                eval_in_context(ctx, include_str!("webstore_shim.js"), "ixo://boot/webstore.js");
            }
            if is_main && cfg.is_shield_active_for_url(&url) && is_youtube_stealth_target(&url) {
                eval_in_context(ctx, include_str!("youtube_ads.js"), "ixo://boot/youtube_ads.js");
            }
        }

        fn on_process_message_received(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            source_process: ProcessId,
            message: Option<&mut ProcessMessage>,
        ) -> c_int {
            if source_process.get_raw() != ProcessId::BROWSER.get_raw() {
                return 0;
            }
            let Some(msg) = message else { return 0; };
            let name = CefString::from(&msg.name()).to_string();
            let Some(args) = msg.argument_list() else { return 0; };
            match name.as_str() {
                "ixo-notif-perm-update" => {
                    let host = CefString::from(&args.string(0))
                        .to_string()
                        .to_ascii_lowercase();
                    let state = CefString::from(&args.string(1)).to_string();
                    if !host.is_empty() {
                        let apply = |cfg: &mut RendererBrowserConfig| {
                            if state == "granted" || state == "denied" {
                                cfg.notif_perms.insert(host.clone(), state.clone());
                            } else {
                                cfg.notif_perms.remove(&host);
                            }
                        };
                        if let Some(b) = browser {
                            if let Ok(mut map) = RENDERER_BROWSER_CONFIG
                                .get_or_init(|| Mutex::new(HashMap::new()))
                                .lock()
                            {
                                if let Some(cfg) = map.get_mut(&b.identifier()) {
                                    apply(cfg);
                                }
                            }
                        }
                        if let Ok(mut fb) = RENDERER_FALLBACK_CONFIG
                            .get_or_init(|| Mutex::new(RendererBrowserConfig::default()))
                            .lock()
                        {
                            apply(&mut fb);
                        }
                    }
                    1
                }
                "ixo-shield-update" => {
                    let global_state = args.int(0);
                    let host = if args.size() >= 2 {
                        CefString::from(&args.string(1)).to_string()
                    } else {
                        String::new()
                    };
                    let host_enabled = args.size() >= 3 && args.int(2) != 0;
                    if let Some(b) = browser {
                        if let Ok(mut map) = RENDERER_BROWSER_CONFIG
                            .get_or_init(|| Mutex::new(HashMap::new()))
                            .lock()
                        {
                            if let Some(cfg) = map.get_mut(&b.identifier()) {
                                cfg.apply_shield_update(global_state, &host, host_enabled);
                            }
                        }
                    }
                    if let Ok(mut fb) = RENDERER_FALLBACK_CONFIG
                        .get_or_init(|| Mutex::new(RendererBrowserConfig::default()))
                        .lock()
                    {
                        fb.apply_shield_update(global_state, &host, host_enabled);
                    }
                    1
                }
                "ixo-renderer-pid-ack" => {
                    #[cfg(target_os = "linux")]
                    {
                        let host_pid = args.int(0);
                        if host_pid > 1 {
                            RENDERER_HOST_PID.store(host_pid as u32, Ordering::Release);
                            set_linux_thread_comm("ixo");
                        }
                    }
                    1
                }
                "ixo-trim-heap" => {
                    let force = args.int(0) != 0;
                    trim_renderer_glibc_heap(force);
                    1
                }
                _ => 0,
            }
        }
    }
}

wrap_app! {
    struct IxoCefApp {
        browser_handler: BrowserProcessHandler,
        render_handler: RenderProcessHandler,
    }

    impl App {
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(self.browser_handler.clone())
        }

        fn render_process_handler(&self) -> Option<RenderProcessHandler> {
            Some(self.render_handler.clone())
        }

        fn on_before_command_line_processing(
            &self,
            _process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            if let Some(cmd) = command_line {
                let cfg = crate::config::Config::load();
                // Disable Chromium's mouse-wheel-only ScrollAnimator so CEF OSR executes
                // 1:1 touchpad pixel deltas with 0ms lag and lets CefViewport drive 144Hz
                // smooth-wheel physics cleanly for discrete mouse wheels.
                cmd.append_switch(Some(&CefString::from("disable-smooth-scrolling")));
                if cfg.appearance.theme != "light" {
                    cmd.append_switch(Some(&CefString::from("force-dark-mode")));
                }
                if cfg.performance.hardware_acceleration
                    && std::env::var_os("IXO_SOFTWARE_RENDER").is_none()
                {
                    cmd.append_switch(Some(&CefString::from("ignore-gpu-blocklist")));
                    cmd.append_switch(Some(&CefString::from("enable-gpu-rasterization")));
                    // Promote nested overflow:auto/scroll containers (e.g. chat rooms over
                    // non-opaque backgrounds) to GPU-composited scroll layers even at 1.0x DPI,
                    // preventing Blink from falling back to slow main-thread repaint scrolling.
                    // Skipped only in Eco Mode to trim extra per-scroller layer memory.
                    if !cfg.performance.eco_mode {
                        cmd.append_switch(Some(&CefString::from(
                            "enable-prefer-compositing-to-lcd-text",
                        )));
                    }
                    #[cfg(not(target_os = "linux"))]
                    cmd.append_switch(Some(&CefString::from("enable-zero-copy")));
                }
                if cfg!(target_os = "linux") && !cef_sandbox_enabled() {
                    cmd.append_switch(Some(&CefString::from("disable-gpu-sandbox")));
                }
                #[cfg(target_os = "linux")]
                {
                    let mut disable_vulkan_feature = false;
                    if is_zero_copy_gpu_enabled() {
                        cmd.append_switch_with_value(
                            Some(&CefString::from("use-gl")),
                            Some(&CefString::from("angle")),
                        );
                        cmd.append_switch_with_value(
                            Some(&CefString::from("use-angle")),
                            Some(&CefString::from("gl-egl")),
                        );
                        let ozone = std::env::var("IXO_OZONE").unwrap_or_else(|_| {
                            if std::env::var_os("DISPLAY").is_some() {
                                "x11".to_string()
                            } else {
                                "wayland".to_string()
                            }
                        });
                        if ozone == "wayland" {
                            cmd.append_switch(Some(&CefString::from("disable-vulkan")));
                            disable_vulkan_feature = true;
                        }
                        cmd.append_switch_with_value(
                            Some(&CefString::from("ozone-platform")),
                            Some(&CefString::from(ozone.as_str())),
                        );
                    } else {
                        cmd.append_switch(Some(&CefString::from("disable-vulkan")));
                        disable_vulkan_feature = true;
                    }
                    let enable_vaapi = linux_vaapi_opt_in();
                    if !enable_vaapi {
                        cmd.append_switch(Some(&CefString::from(
                            "disable-accelerated-video-decode",
                        )));
                    }
                    let linux_disabled =
                        chromium_disabled_features(true, disable_vulkan_feature, enable_vaapi);
                    cmd.append_switch_with_value(
                        Some(&CefString::from("disable-features")),
                        Some(&CefString::from(linux_disabled.as_str())),
                    );
                }
                #[cfg(not(target_os = "linux"))]
                {
                    let disabled = chromium_disabled_features(false, false, false);
                    cmd.append_switch_with_value(
                        Some(&CefString::from("disable-features")),
                        Some(&CefString::from(disabled.as_str())),
                    );
                }
                cmd.append_switch(Some(&CefString::from("process-per-site")));
                cmd.append_switch(Some(&CefString::from("disable-field-trial-config")));
                let eco_startup = cfg.performance.eco_mode;
                let total_ram_mb = efficiency::total_physical_memory_mb();
                let proc_limit = efficiency::renderer_process_limit(
                    eco_startup,
                    cfg.performance.max_active_tabs,
                    total_ram_mb,
                )
                .to_string();
                cmd.append_switch_with_value(
                    Some(&CefString::from("renderer-process-limit")),
                    Some(&CefString::from(proc_limit.as_str())),
                );
                cmd.append_switch_with_value(
                    Some(&CefString::from("disk-cache-size")),
                    Some(&CefString::from("134217728")),
                );
                cmd.append_switch_with_value(
                    Some(&CefString::from("media-cache-size")),
                    Some(&CefString::from("16777216")),
                );
                cmd.append_switch_with_value(
                    Some(&CefString::from("gpu-program-cache-size-kb")),
                    Some(&CefString::from("8192")),
                );
                cmd.append_switch_with_value(
                    Some(&CefString::from("num-raster-threads")),
                    Some(&CefString::from("2")),
                );
                let gpu_budget =
                    efficiency::gpu_memory_budget_mb(eco_startup, total_ram_mb).to_string();
                cmd.append_switch_with_value(
                    Some(&CefString::from("force-gpu-mem-available-mb")),
                    Some(&CefString::from(gpu_budget.as_str())),
                );
                let gpu_discardable =
                    efficiency::gpu_discardable_limit_mb(eco_startup, total_ram_mb).to_string();
                cmd.append_switch_with_value(
                    Some(&CefString::from("force-gpu-mem-discardable-limit-mb")),
                    Some(&CefString::from(gpu_discardable.as_str())),
                );
                let skia_cache =
                    efficiency::skia_resource_cache_limit_mb(eco_startup).to_string();
                cmd.append_switch_with_value(
                    Some(&CefString::from("skia-resource-cache-limit-mb")),
                    Some(&CefString::from(skia_cache.as_str())),
                );
                let decoded_img =
                    efficiency::decoded_image_cache_limit_mb(eco_startup).to_string();
                cmd.append_switch_with_value(
                    Some(&CefString::from("max-decoded-image-size-mb")),
                    Some(&CefString::from(decoded_img.as_str())),
                );
                let heap_mb = efficiency::renderer_js_heap_limit_mb(eco_startup, total_ram_mb);
                let semi_mb = efficiency::renderer_semi_space_limit_mb(eco_startup);
                let js_flags = format!(
                    "--max-old-space-size={heap_mb} --max-semi-space-size={semi_mb} --optimize-for-size --memory-reducer-delay-ms=4000"
                );
                cmd.append_switch_with_value(
                    Some(&CefString::from("js-flags")),
                    Some(&CefString::from(js_flags.as_str())),
                );
                cmd.append_switch(Some(&CefString::from("enable-aggressive-domstorage-flushing")));
                cmd.append_switch(Some(&CefString::from(
                    "disable-component-extensions-with-background-pages",
                )));
                let chrome_extensions = crate::browser::extensions::chrome_load_paths();
                if chrome_extensions.is_empty() {
                    cmd.append_switch(Some(&CefString::from("disable-extensions")));
                } else {
                    cmd.append_switch_with_value(
                        Some(&CefString::from("load-extension")),
                        Some(&CefString::from(chrome_extensions.join(",").as_str())),
                    );
                }
                cmd.append_switch(Some(&CefString::from("disable-sync")));
                cmd.append_switch(Some(&CefString::from("disable-translate")));
                cmd.append_switch(Some(&CefString::from("disable-default-apps")));
                cmd.append_switch(Some(&CefString::from("disable-client-side-phishing-detection")));
                cmd.append_switch(Some(&CefString::from("disable-speech-api")));
                cmd.append_switch(Some(&CefString::from("disable-speech-synthesis-api")));
                cmd.append_switch(Some(&CefString::from("no-pings")));
                cmd.append_switch(Some(&CefString::from("metrics-recording-only")));
                cmd.append_switch(Some(&CefString::from("disable-background-networking")));
                cmd.append_switch(Some(&CefString::from("disable-component-update")));
                cmd.append_switch(Some(&CefString::from("disable-domain-reliability")));
                cmd.append_switch(Some(&CefString::from("disable-breakpad")));
                if std::env::var_os("IXO_SOFTWARE_RENDER").is_some() {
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
                // Chromium treats `--remote-debugging-pipe` as a browser under automation and
                // sets `navigator.webdriver` to true, which makes Google refuse sign-in ("This
                // browser or app may not be secure"). Ixo drives its own engine, not a test
                // robot, so keep that flag off like any normal browser.
                cmd.append_switch_with_value(
                    Some(&CefString::from("disable-blink-features")),
                    Some(&CefString::from("AutomationControlled")),
                );
                if cdp_pipe::is_reserved() {
                    // DevTools over a private pipe only this process holds: no TCP port that
                    // other programs or other user accounts could connect to.
                    cmd.append_switch(Some(&CefString::from("remote-debugging-pipe")));
                    if let Some(handles) = cdp_pipe::io_pipes_switch() {
                        cmd.append_switch_with_value(
                            Some(&CefString::from("remote-debugging-io-pipes")),
                            Some(&CefString::from(handles.as_str())),
                        );
                    }
                } else {
                    let cdp_str = cdp_port().to_string();
                    cmd.append_switch_with_value(
                        Some(&CefString::from("remote-debugging-address")),
                        Some(&CefString::from("127.0.0.1")),
                    );
                    cmd.append_switch_with_value(
                        Some(&CefString::from("remote-debugging-port")),
                        Some(&CefString::from(cdp_str.as_str())),
                    );
                    cmd.append_switch_with_value(
                        Some(&CefString::from("remote-allow-origins")),
                        Some(&CefString::from("devtools://devtools")),
                    );
                }
                // Linux: let Chromium pick the desktop keyring (GNOME Keyring / KWallet via
                // Secret Service) so cookies and saved site data are encrypted with a key the
                // OS protects. Chromium falls back to its built-in key when no keyring runs, and
                // still reads data written with that key, so nobody gets logged out by this.
                // IXO_BASIC_PASSWORD_STORE=1 keeps the old built-in key (e.g. for kiosk setups).
                #[cfg(target_os = "linux")]
                if std::env::var_os("IXO_BASIC_PASSWORD_STORE").is_some() {
                    cmd.append_switch_with_value(
                        Some(&CefString::from("password-store")),
                        Some(&CefString::from("basic")),
                    );
                }
                // macOS: unsigned builds would ask for Keychain access after every update, and
                // switching keys would make existing cookies unreadable, so the mock keychain
                // stays until releases are signed with a Developer ID.
                #[cfg(target_os = "macos")]
                cmd.append_switch(Some(&CefString::from("use-mock-keychain")));
                cmd.append_switch_with_value(
                    Some(&CefString::from("force-webrtc-ip-handling-policy")),
                    Some(&CefString::from("default_public_interface_only")),
                );

                if !cfg.performance.hardware_acceleration {
                    cmd.append_switch(Some(&CefString::from("disable-gpu")));
                    cmd.append_switch(Some(&CefString::from("disable-gpu-compositing")));
                }
                if !cfg.downloads.open_pdf_internally {
                    cmd.append_switch(Some(&CefString::from("disable-pdf-extension")));
                }
                cmd.append_switch(Some(&CefString::from("enable-overlay-scrollbar")));
                cmd.append_switch_with_value(
                    Some(&CefString::from("blink-settings")),
                    Some(&CefString::from("overlayScrollbarsEnabled=true")),
                );
                let enabled_features = chromium_enabled_features(cfg!(target_os = "linux"));
                cmd.append_switch_with_value(
                    Some(&CefString::from("enable-features")),
                    Some(&CefString::from(enabled_features)),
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
static WEBSITE_COLOR_SCHEME: AtomicU8 = AtomicU8::new(0); // 0=system, 1=light, 2=dark
static TARGET_FRAME_RATE: AtomicI32 = AtomicI32::new(60);

pub fn set_target_frame_rate(fps: i32) {
    TARGET_FRAME_RATE.store(fps.clamp(15, 240), Ordering::Relaxed);
}

pub fn target_frame_rate() -> i32 {
    TARGET_FRAME_RATE.load(Ordering::Relaxed)
}

pub fn detect_display_refresh_rate() -> i32 {
    static DETECTED_HZ: OnceLock<i32> = OnceLock::new();
    *DETECTED_HZ.get_or_init(|| {
        if let Ok(val) = std::env::var("IXO_MAX_FPS") {
            if let Ok(parsed) = val.trim().parse::<i32>() {
                return parsed.clamp(30, 240);
            }
        }
        #[cfg(target_os = "linux")]
        {
            if let Some(hz) = detect_linux_refresh_rate() {
                return hz;
            }
        }
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
            let mut mode = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if unsafe { EnumDisplaySettingsW(windows::core::PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool()
                && mode.dmDisplayFrequency > 1
            {
                return (mode.dmDisplayFrequency as i32).clamp(60, 144);
            }
        }
        60
    })
}

#[cfg(target_os = "linux")]
fn detect_linux_refresh_rate() -> Option<i32> {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        if let Ok(out) = std::process::Command::new("hyprctl")
            .args(["monitors", "-j"])
            .output()
        {
            if out.status.success() {
                if let Some(hz) = parse_hyprctl_refresh_rate(&out.stdout) {
                    return Some(hz);
                }
            }
        }
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        if let Ok(out) = std::process::Command::new("wlr-randr").output() {
            if out.status.success() {
                if let Some(hz) = parse_wlr_randr_refresh_rate(&String::from_utf8_lossy(&out.stdout)) {
                    return Some(hz);
                }
            }
        }
        if let Ok(out) = std::process::Command::new("kscreen-doctor")
            .arg("-o")
            .output()
        {
            if out.status.success() {
                if let Some(hz) = parse_kscreen_refresh_rate(&String::from_utf8_lossy(&out.stdout)) {
                    return Some(hz);
                }
            }
        }
    }
    if let Ok(out) = std::process::Command::new("xrandr")
        .arg("--current")
        .output()
    {
        if out.status.success() {
            return parse_xrandr_refresh_rate(&String::from_utf8_lossy(&out.stdout));
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn clamp_detected_hz(hz: f64) -> Option<i32> {
    if hz.is_finite() && hz >= 50.0 {
        Some((hz.round() as i32).clamp(60, 144))
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn parse_hyprctl_refresh_rate(stdout: &[u8]) -> Option<i32> {
    let val: serde_json::Value = serde_json::from_slice(stdout).ok()?;
    let mut best = 0i32;
    for mon in val.as_array()? {
        if let Some(hz) = mon.get("refreshRate").and_then(|v| v.as_f64()).and_then(clamp_detected_hz) {
            best = best.max(hz);
        }
    }
    (best >= 60).then_some(best)
}

#[cfg(target_os = "linux")]
fn parse_wlr_randr_refresh_rate(text: &str) -> Option<i32> {
    let mut best = 0i32;
    for line in text.lines() {
        if !line.contains("current") {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        for pair in tokens.windows(2) {
            if pair[1].starts_with("Hz") {
                if let Ok(hz) = pair[0].parse::<f64>() {
                    if let Some(clamped) = clamp_detected_hz(hz) {
                        best = best.max(clamped);
                    }
                }
            }
        }
    }
    (best >= 60).then_some(best)
}

#[cfg(target_os = "linux")]
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for esc in chars.by_ref() {
                if esc.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(target_os = "linux")]
fn parse_kscreen_refresh_rate(text: &str) -> Option<i32> {
    let clean = strip_ansi(text);
    let mut best = 0i32;
    for tok in clean.split_whitespace() {
        if tok.contains('*') && tok.contains('@') {
            if let Some(after_at) = tok.rsplit('@').next() {
                let num: String = after_at
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                if let Ok(hz) = num.parse::<f64>() {
                    if let Some(clamped) = clamp_detected_hz(hz) {
                        best = best.max(clamped);
                    }
                }
            }
        }
    }
    (best >= 60).then_some(best)
}

#[cfg(target_os = "linux")]
fn parse_xrandr_refresh_rate(text: &str) -> Option<i32> {
    let mut best = 0i32;
    for line in text.lines() {
        for tok in line.split_whitespace() {
            if tok.contains('*') {
                let clean: String = tok
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                if let Ok(hz) = clean.parse::<f64>() {
                    if let Some(clamped) = clamp_detected_hz(hz) {
                        best = best.max(clamped);
                    }
                }
            }
        }
    }
    (best >= 60).then_some(best)
}

#[cfg(all(test, target_os = "linux"))]
mod refresh_rate_tests {
    use super::*;

    #[test]
    fn parses_hyprctl_monitors_json() {
        let sample = br#"[{"name":"eDP-1","refreshRate":144.003},{"name":"HDMI-A-1","refreshRate":60.0}]"#;
        assert_eq!(parse_hyprctl_refresh_rate(sample), Some(144));
    }

    #[test]
    fn parses_wlr_randr_current_mode() {
        let sample = "  1920x1080 px, 144.003006 Hz (preferred, current)\n  1920x1080 px, 60.000000 Hz\n";
        assert_eq!(parse_wlr_randr_refresh_rate(sample), Some(144));
    }

    #[test]
    fn parses_kscreen_doctor_active_mode() {
        let sample = "Modes:  \x1b[01;32m1:1920x1080@144*\x1b[0m!  2:1920x1080@60";
        assert_eq!(parse_kscreen_refresh_rate(sample), Some(144));
    }

    #[test]
    fn parses_xrandr_current_mode() {
        let sample = "   1920x1080     60.00   144.00*+";
        assert_eq!(parse_xrandr_refresh_rate(sample), Some(144));
    }
}

pub fn is_on_battery_power() -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if name.to_string_lossy().starts_with("BAT") {
                    if let Ok(status) = std::fs::read_to_string(entry.path().join("status")) {
                        if status.trim().eq_ignore_ascii_case("Discharging") {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

pub fn set_min_font_size(size: i32) {
    MIN_FONT_SIZE.store(size.clamp(6, 32), Ordering::Relaxed);
}

pub fn set_website_color_scheme(mode: &str) {
    let val = if mode.eq_ignore_ascii_case("light") {
        1
    } else if mode.eq_ignore_ascii_case("dark") {
        2
    } else {
        0
    };
    WEBSITE_COLOR_SCHEME.store(val, Ordering::Relaxed);
}

/// Page script for trackpad swipe navigation. Chromium receives two-finger horizontal swipes
/// as horizontal wheel events; this turns a long, mostly horizontal swipe into Back/Forward,
/// but only when nothing under the pointer (a wide table, a carousel, the page itself) can
/// still scroll that way, so normal horizontal scrolling keeps working. Ctrl+wheel (pinch
/// zoom) and short flicks are ignored. An arrow at the page edge shows the swipe's progress.
fn swipe_nav_js(can_back: bool, can_fwd: bool) -> String {
    format!(
        r#"(function(){{
  window.__ixoNav = {{ b: {can_back}, f: {can_fwd} }};
  if (window.__ixoSwipeHooked) return;
  window.__ixoSwipeHooked = true;
  var THRESHOLD = 170, MIN_EVENTS = 4, GAP_MS = 180;
  var acc = 0, count = 0, last = 0, blocked = false, done = false, dir = 0, ind = null, hideT = 0;
  function canScroll(el, d) {{
    for (; el && el.nodeType === 1; el = el.parentElement) {{
      var root = el === document.scrollingElement || el === document.documentElement || el === document.body;
      var ox = root ? 'auto' : getComputedStyle(el).overflowX;
      if ((ox === 'auto' || ox === 'scroll' || ox === 'overlay') && el.scrollWidth > el.clientWidth + 1) {{
        if (d < 0 ? el.scrollLeft > 0 : el.scrollLeft + el.clientWidth < el.scrollWidth - 1) return true;
      }}
    }}
    var se = document.scrollingElement;
    return !!se && (d < 0 ? se.scrollLeft > 0 : se.scrollLeft + se.clientWidth < se.scrollWidth - 1);
  }}
  function allowed(d) {{
    // __ixoNav is set when the page loads; a page restored from the back/forward cache keeps
    // its old value, so also ask the Navigation API. Ixo checks again before navigating.
    var n = window.__ixoNav || {{}}, nav = window.navigation;
    if (d < 0) return !!(n.b || history.length > 1 || (nav && nav.canGoBack));
    return !!(n.f || (nav && nav.canGoForward));
  }}
  function indicator() {{
    if (ind && ind.isConnected) return ind;
    var host = document.createElement('div');
    host.style.cssText = 'position:fixed;top:0;left:0;width:0;height:0;z-index:2147483647;pointer-events:none;';
    var sh = host.attachShadow ? host.attachShadow({{ mode: 'closed' }}) : host;
    var c = document.createElement('div');
    c.style.cssText = 'position:fixed;top:50%;width:44px;height:44px;margin-top:-22px;border-radius:50%;' +
      'display:flex;align-items:center;justify-content:center;font:600 22px system-ui,sans-serif;' +
      'color:#fff;background:rgba(30,32,40,.82);box-shadow:0 4px 18px rgba(0,0,0,.35);opacity:0;' +
      'transition:opacity .12s, background .12s;';
    sh.appendChild(c);
    (document.body || document.documentElement).appendChild(host);
    ind = host; ind.__c = c;
    return ind;
  }}
  function show(d, p) {{
    var c = indicator().__c;
    c.textContent = d < 0 ? '\u2190' : '\u2192';
    var off = Math.round(-44 + 64 * Math.min(p, 1));
    c.style.left = d < 0 ? off + 'px' : '';
    c.style.right = d < 0 ? '' : off + 'px';
    c.style.opacity = String(Math.min(p, 1));
    c.style.background = p >= 1 ? 'rgba(242,107,42,.95)' : 'rgba(30,32,40,.82)';
    clearTimeout(hideT);
    hideT = setTimeout(function () {{ c.style.opacity = '0'; }}, 260);
  }}
  window.addEventListener('wheel', function (e) {{
    var now = Date.now();
    if (now - last > GAP_MS) {{ acc = 0; count = 0; blocked = false; done = false; dir = 0; }}
    last = now;
    if (e.ctrlKey || done || blocked) return;
    var dx = e.deltaX, dy = e.deltaY;
    if (e.deltaMode === 1) {{ dx *= 40; dy *= 40; }}
    if (Math.abs(dx) < 0.5 || Math.abs(dx) < Math.abs(dy) * 1.5) return;
    var d = dx < 0 ? -1 : 1;
    if (dir !== d) {{
      dir = d; acc = 0; count = 0;
      if (canScroll(e.target, d) || !allowed(d)) {{ blocked = true; return; }}
    }}
    acc += Math.abs(dx); count++;
    var p = acc / THRESHOLD;
    show(d, p);
    if (p >= 1 && count >= MIN_EVENTS) {{
      done = true;
      (window.__ixoLog || console.log)('__IXO_SWIPE__:' + (d < 0 ? 'back' : 'forward'));
    }}
  }}, {{ capture: true, passive: true }});
}})();"#
    )
}

fn color_scheme_js(mode: &str) -> &'static str {
    if mode.eq_ignore_ascii_case("light") {
        "(function(){var r=document.documentElement;if(r)r.style.colorScheme='light';var m=document.querySelector('meta[name=\"color-scheme\"]');if(!m&&document.head){m=document.createElement('meta');m.name='color-scheme';document.head.appendChild(m);}if(m)m.content='light';})();"
    } else if mode.eq_ignore_ascii_case("dark") {
        "(function(){var r=document.documentElement;if(r)r.style.colorScheme='dark';var m=document.querySelector('meta[name=\"color-scheme\"]');if(!m&&document.head){m=document.createElement('meta');m.name='color-scheme';document.head.appendChild(m);}if(m)m.content='dark';})();"
    } else {
        "(function(){var r=document.documentElement;if(r)r.style.colorScheme='';var m=document.querySelector('meta[name=\"color-scheme\"]');if(m)m.content='normal';})();"
    }
}

pub fn execute_subprocess() -> Option<i32> {
    let _ = cef::api_hash(cef::sys::CEF_API_VERSION_LAST, 0);
    let args = cef::args::Args::new();
    let mut app = IxoCefApp::new(
        IxoBrowserProcessHandler::new(),
        IxoRenderProcessHandler::new(),
    );
    let code = cef::execute_process(Some(args.as_main_args()), Some(&mut app), std::ptr::null_mut());
    if code >= 0 {
        Some(code)
    } else {
        None
    }
}

fn find_resources_dir(root: &std::path::Path, depth: usize) -> Option<std::path::PathBuf> {
    if root.join("icudtl.dat").exists() {
        return Some(root.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if let Some(found) = find_resources_dir(&p, depth - 1) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn resolve_cef_runtime_dir() -> Option<std::path::PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("icudtl.dat").exists() {
                return Some(dir.to_path_buf());
            }
        }
    }
    if let Ok(cef_path) = std::env::var("CEF_PATH") {
        let p = std::path::PathBuf::from(cef_path);
        if let Some(found) = find_resources_dir(&p, 2) {
            return Some(found);
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let local_sdk = cwd.join(".cef-sdk");
        if let Some(found) = find_resources_dir(&local_sdk, 2) {
            return Some(found);
        }
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let default_cef = std::path::PathBuf::from(home).join(".local/share/cef");
        if let Some(found) = find_resources_dir(&default_cef, 2) {
            return Some(found);
        }
    }
    None
}

static PRIVATE_PROFILE_DIR: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

fn create_private_profile_dir() -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "ixo-private-{}-{}",
        std::process::id(),
        nanos
    ));
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut g) = PRIVATE_PROFILE_DIR.lock() {
        *g = Some(dir.clone());
    }
    dir
}

fn active_cef_profile_dir() -> std::path::PathBuf {
    if crate::storage::is_private_mode() {
        if let Ok(g) = PRIVATE_PROFILE_DIR.lock() {
            if let Some(ref dir) = *g {
                return dir.clone();
            }
        }
    }
    crate::storage::data_dir().join("cef_profile")
}

pub fn apply_doh_preference_live(doh_mode: &str, custom_url: &str) {
    crate::ipc::set_curl_doh(doh_mode, custom_url);
    let profile_dir = active_cef_profile_dir();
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

    // Chromium preferences may only be changed on the CEF UI thread, which on Windows
    // and Linux is CEF's own thread rather than the iced thread.
    let mode = mode.to_string();
    let templates = templates.to_string();
    post_to_cef_ui(move || {
        let mode = mode.as_str();
        let templates = templates.as_str();
        if let Some(mgr) = cef::preference_manager_get_global() {
            if let Some(mut v_async) = cef::value_create() {
                v_async.set_bool(if mode != "off" { 1 } else { 0 });
                let mut err = pref_error_out();
                let _ = mgr.set_preference(
                    Some(&CefString::from("async_dns.enabled")),
                    Some(&mut v_async),
                    Some(&mut err),
                );
            }
            if let Some(mut v_tmpl) = cef::value_create() {
                v_tmpl.set_string(Some(&CefString::from(templates)));
                let mut err = pref_error_out();
                let _ = mgr.set_preference(
                    Some(&CefString::from("dns_over_https.templates")),
                    Some(&mut v_tmpl),
                    Some(&mut err),
                );
            }
            if let Some(mut v_mode) = cef::value_create() {
                v_mode.set_string(Some(&CefString::from(mode)));
                let mut err = pref_error_out();
                let ok = mgr.set_preference(
                    Some(&CefString::from("dns_over_https.mode")),
                    Some(&mut v_mode),
                    Some(&mut err),
                );
                if ok != 0 {
                    println!("[DoH] Active: {} -> {}", mode, templates);
                } else {
                    let err_str = err.to_string().trim().to_string();
                    if !err_str.is_empty() {
                        eprintln!("[DoH] set_preference error: {}", err_str);
                    }
                }
            }
        }
    });
}

/// Turns off Chromium's own Google Safe Browsing in the profile before CEF starts. Left on,
/// Chromium downloads Google's lists and sends details of finished downloads (the file's
/// address and hash) to sb-ssl.google.com. Ixo checks sites against public lists on the
/// device and checks downloads locally instead, so nothing about browsing goes to Google.
fn disable_google_safe_browsing(profile_dir: &std::path::Path) {
    let dir = profile_dir.join("Default");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("Preferences");
    let mut root: serde_json::Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    let Some(obj) = root.as_object_mut() else {
        return;
    };
    let sb = obj
        .entry("safebrowsing".to_string())
        .or_insert_with(|| serde_json::json!({}));
    if let Some(sb) = sb.as_object_mut() {
        let wanted = [
            ("enabled", false),
            ("enhanced", false),
            ("scout_reporting_enabled", false),
        ];
        let already = wanted
            .iter()
            .all(|(k, v)| sb.get(*k).and_then(|x| x.as_bool()) == Some(*v));
        if already {
            return;
        }
        for (k, v) in wanted {
            sb.insert(k.to_string(), serde_json::json!(v));
        }
    }
    if let Ok(serialized) = serde_json::to_string(&root) {
        let tmp = path.with_extension("ixo-tmp");
        if std::fs::write(&tmp, serialized).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

fn extract_host_from_chromium_content_setting_pattern(pattern: &str) -> Option<String> {
    let primary = pattern.split(',').next()?.trim();
    if primary.is_empty() || primary == "*" {
        return None;
    }
    let cleaned = primary.replace("://[*.]", "://");
    crate::storage::site_prefs::host_from_url(&cleaned)
}

fn collect_chromium_granted_notification_hosts(profile_dir: &std::path::Path) -> Vec<String> {
    let path = profile_dir.join("Default").join("Preferences");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let Ok(root) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return Vec::new();
    };
    let Some(exceptions) = root
        .pointer("/profile/content_settings/exceptions/notifications")
        .and_then(|v| v.as_object())
    else {
        return Vec::new();
    };
    let mut hosts = Vec::new();
    for (pattern, entry) in exceptions {
        if entry.get("setting").and_then(|v| v.as_i64()) != Some(1) {
            continue;
        }
        if let Some(host) = extract_host_from_chromium_content_setting_pattern(pattern) {
            if !hosts.contains(&host) {
                hosts.push(host);
            }
        }
    }
    hosts
}

/// Imports any origins that already had `notifications: Allow (1)` saved in Chromium's
/// `Default/Preferences` into Ixo's `SitePrefsStore` (only when `SitePrefsStore` currently has
/// `Ask`, never overriding explicit `Block`). This ensures Ixo's Service Worker CDP interceptor
/// attaches to legacy-granted sites like `web.whatsapp.com` instead of detaching and letting
/// Chromium's `NotificationPlatformBridgeLinux` emit unformatted toasts.
fn sync_chromium_granted_notifications_into_site_prefs(profile_dir: &std::path::Path) {
    let granted_hosts = collect_chromium_granted_notification_hosts(profile_dir);
    if granted_hosts.is_empty() {
        return;
    }
    let mut prefs = SitePrefsStore::load();
    for host in granted_hosts {
        if prefs.permission(&host, SitePermissionKind::Notifications) == PermissionState::Ask {
            prefs.set_permission(
                &host,
                SitePermissionKind::Notifications,
                PermissionState::Allow,
            );
        }
    }
}

const SW_CACHE_STORAGE_MAX_BYTES: u64 = 150 * 1024 * 1024;
const SW_SCRIPT_CACHE_MAX_BYTES: u64 = 64 * 1024 * 1024;
const SW_TOTAL_MAX_BYTES: u64 = 250 * 1024 * 1024;
const CODE_CACHE_MAX_BYTES: u64 = 150 * 1024 * 1024;
const HTTP_CACHE_MAX_BYTES: u64 = 200 * 1024 * 1024;

/// Computes total file size under `path` without following symlinks.
fn dir_size_bytes(path: &std::path::Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(entry.path());
            } else if ft.is_file() {
                if let Ok(meta) = entry.metadata() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
    }
    total
}

fn remove_dir_if_exists(path: &std::path::Path, label: &str, cleaned: &mut Vec<String>) {
    if path.exists() && std::fs::remove_dir_all(path).is_ok() {
        cleaned.push(label.to_string());
    }
}

/// Automatic, zero-config CEF cache & Service Worker hygiene run before `cef::initialize()`.
///
/// Clears ONLY disposable caches (`Cache`, `Code Cache`, `GPUCache`, `Service Worker` caches)
/// when Ixo upgrades to a new version or when those directories exceed safe size limits.
/// Cookies, logins, Local Storage, IndexedDB, Preferences, bookmarks, history, and passwords
/// are never touched.
fn maintain_cef_profile_caches(
    profile_dir: &std::path::Path,
    current_version: &str,
    last_seen_version: &str,
) {
    maintain_cef_profile_caches_with_limits(
        profile_dir,
        current_version,
        last_seen_version,
        SW_CACHE_STORAGE_MAX_BYTES,
        SW_SCRIPT_CACHE_MAX_BYTES,
        SW_TOTAL_MAX_BYTES,
        CODE_CACHE_MAX_BYTES,
        HTTP_CACHE_MAX_BYTES,
    );
}

#[allow(clippy::too_many_arguments)]
fn maintain_cef_profile_caches_with_limits(
    profile_dir: &std::path::Path,
    current_version: &str,
    last_seen_version: &str,
    sw_cache_storage_limit: u64,
    sw_script_cache_limit: u64,
    sw_total_limit: u64,
    code_cache_limit: u64,
    http_cache_limit: u64,
) {
    let default_dir = profile_dir.join("Default");
    if !default_dir.is_dir() {
        return;
    }
    let http_cache = default_dir.join("Cache");
    let code_cache = default_dir.join("Code Cache");
    let gpu_cache = default_dir.join("GPUCache");
    let sw_dir = default_dir.join("Service Worker");
    let sw_cache_storage = sw_dir.join("CacheStorage");
    let sw_script_cache = sw_dir.join("ScriptCache");

    let cur = current_version.trim();
    let prev = last_seen_version.trim();
    let is_upgrade = !prev.is_empty() && !cur.is_empty() && prev != cur;
    let mut cleaned = Vec::new();

    if is_upgrade {
        remove_dir_if_exists(&code_cache, "Code Cache (upgrade)", &mut cleaned);
        remove_dir_if_exists(&gpu_cache, "GPUCache (upgrade)", &mut cleaned);
        remove_dir_if_exists(
            &sw_cache_storage,
            "Service Worker/CacheStorage (upgrade)",
            &mut cleaned,
        );
        remove_dir_if_exists(
            &sw_script_cache,
            "Service Worker/ScriptCache (upgrade)",
            &mut cleaned,
        );
    }

    if sw_dir.is_dir() {
        if dir_size_bytes(&sw_dir) > sw_total_limit {
            remove_dir_if_exists(&sw_dir, "Service Worker (size cap)", &mut cleaned);
        } else {
            if dir_size_bytes(&sw_cache_storage) > sw_cache_storage_limit {
                remove_dir_if_exists(
                    &sw_cache_storage,
                    "Service Worker/CacheStorage (size cap)",
                    &mut cleaned,
                );
            }
            if dir_size_bytes(&sw_script_cache) > sw_script_cache_limit {
                remove_dir_if_exists(
                    &sw_script_cache,
                    "Service Worker/ScriptCache (size cap)",
                    &mut cleaned,
                );
            }
        }
    }

    if code_cache.is_dir() && dir_size_bytes(&code_cache) > code_cache_limit {
        remove_dir_if_exists(&code_cache, "Code Cache (size cap)", &mut cleaned);
    }
    if http_cache.is_dir() && dir_size_bytes(&http_cache) > http_cache_limit {
        remove_dir_if_exists(&http_cache, "Cache (size cap)", &mut cleaned);
    }

    if !cleaned.is_empty() {
        eprintln!("[ixo][cache] Auto-cleaned: {}", cleaned.join(", "));
    }
}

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

static CDP_PORT: AtomicU16 = AtomicU16::new(9222);

pub fn tab_js_heap(url: &str) -> u64 {
    cdp_mem::js_heap_bytes(url)
}

pub fn cdp_port() -> u16 {
    CDP_PORT.load(Ordering::Relaxed)
}

fn select_free_cdp_port() -> u16 {
    if let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") {
        if let Ok(addr) = listener.local_addr() {
            return addr.port();
        }
    }
    0
}

fn cef_sandbox_enabled() -> bool {
    static SANDBOX_ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SANDBOX_ENABLED.get_or_init(|| {
        if std::env::var_os("IXO_NO_SANDBOX").is_some() {
            return false;
        }
        #[cfg(target_os = "linux")]
        {
            let userns_ok = std::fs::read_to_string("/proc/sys/user/max_user_namespaces")
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .map(|v| v > 0)
                .unwrap_or(false)
                && std::fs::read_to_string("/proc/sys/kernel/unprivileged_userns_clone")
                    .map(|s| s.trim() != "0")
                    .unwrap_or(true)
                && std::fs::read_to_string("/proc/sys/kernel/apparmor_restrict_unprivileged_userns")
                    .map(|s| s.trim() != "1")
                    .unwrap_or(true);

            let setuid_path = resolve_cef_runtime_dir().and_then(|dir| {
                use std::os::unix::fs::MetadataExt;
                let sb = dir.join("chrome-sandbox");
                std::fs::metadata(&sb)
                    .ok()
                    .filter(|m| m.is_file() && m.uid() == 0 && (m.mode() & 0o4755) == 0o4755)
                    .map(|_| sb)
            });

            if userns_ok {
                return true;
            }
            if let Some(sb_path) = setuid_path {
                if std::env::var_os("CHROME_DEVEL_SANDBOX").is_none() {
                    std::env::set_var("CHROME_DEVEL_SANDBOX", &sb_path);
                }
                return true;
            }
            eprintln!(
                "[Security] Linux userns/setuid sandbox unavailable; falling back to no_sandbox (set IXO_NO_SANDBOX=1 to silence)"
            );
            return false;
        }
        #[cfg(not(target_os = "linux"))]
        {
            // cef-rs 158 passes sandbox_info = null_mut() (cef_sandbox static lib not linked);
            // keep no_sandbox = 1 for process launch compatibility while retaining GPU sandbox.
            false
        }
    })
}

pub fn initialize_cef() -> Result<(), Box<dyn std::error::Error>> {
    let _ = cef::api_hash(cef::sys::CEF_API_VERSION_LAST, 0);

    let cdp = if cdp_pipe::is_reserved() {
        0
    } else {
        select_free_cdp_port()
    };
    CDP_PORT.store(cdp, Ordering::Relaxed);

    let is_private = crate::storage::is_private_mode();
    let profile_dir = if is_private {
        create_private_profile_dir()
    } else {
        crate::storage::data_dir().join("cef_profile")
    };
    let _ = std::fs::create_dir_all(&profile_dir);
    let cfg = crate::config::Config::load();
    if !is_private {
        widevine::prepare_on_startup(&profile_dir, cfg.privacy.enable_drm);
        maintain_cef_profile_caches(
            &profile_dir,
            crate::browser::updater::CURRENT_VERSION,
            cfg.general.last_seen_version.as_str(),
        );
    }
    sync_chromium_doh_local_state(&profile_dir);
    disable_google_safe_browsing(&profile_dir);
    if !is_private {
        sync_chromium_granted_notifications_into_site_prefs(&profile_dir);
    }
    let profile_str = profile_dir.to_string_lossy().to_string();

    let mut settings = Settings::default();
    #[cfg(target_os = "windows")]
    {
        // Windows CEF sandbox requires statically linked cef_sandbox.lib; disable until linked.
        // Multi-threaded message loop runs CEF on its own Win32 thread so it never steals
        // PeekMessage/DispatchMessage from iced/winit's main window loop (prevents 100% CPU freeze).
        settings.no_sandbox = 1;
        settings.multi_threaded_message_loop = 1;
        settings.external_message_pump = 0;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let sandbox_on = cef_sandbox_enabled();
        settings.no_sandbox = if sandbox_on { 0 } else { 1 };
        if sandbox_on {
            println!("[Security] Chromium OS sandbox enabled");
        }
        // CEF supports multi_threaded_message_loop on Linux & Windows (only macOS requires main-thread pumping).
        // Running CEF on its own UI thread prevents iced tick/frame starvation and restores smooth 60-144Hz scrolling.
        #[cfg(target_os = "linux")]
        {
            settings.multi_threaded_message_loop = 1;
        }
        #[cfg(not(target_os = "linux"))]
        {
            settings.multi_threaded_message_loop = 0;
        }
        settings.external_message_pump = 0;
    }
    settings.windowless_rendering_enabled = 1;
    settings.persist_session_cookies = if is_private { 0 } else { 1 };
    settings.remote_debugging_port = cdp as i32;
    settings.background_color = 0xFF0E1117;
    settings.log_severity = if debug_media_enabled() {
        LogSeverity::INFO
    } else {
        LogSeverity::WARNING
    };
    // Chromium's own log. Left unset it goes next to ixo.exe, which is not writable in
    // Program Files, so a failed start left no trace there.
    let chromium_log = if is_private {
        profile_dir.join("chromium.log")
    } else {
        crate::storage::data_dir().join("chromium.log")
    };
    let _ = std::fs::remove_file(&chromium_log);
    settings.log_file = CefString::from(chromium_log.to_string_lossy().as_ref());
    settings.root_cache_path = CefString::from(profile_str.as_str());
    // In private mode, leave cache_path empty so CEF uses in-memory storage for cookies,
    // cache, localStorage, and IndexedDB while keeping root_cache_path in an isolated temp dir.
    settings.cache_path = if is_private {
        CefString::default()
    } else {
        CefString::from(profile_str.as_str())
    };

    #[cfg(not(target_os = "macos"))]
    if let Ok(exe) = std::env::current_exe() {
        let exe_path = exe.canonicalize().unwrap_or(exe);
        let exe_str = exe_path.to_string_lossy().to_string();
        settings.browser_subprocess_path = CefString::from(exe_str.as_str());
    }

    if let Some(runtime_dir) = resolve_cef_runtime_dir() {
        let res_str = runtime_dir.to_string_lossy().to_string();
        settings.resources_dir_path = CefString::from(res_str.as_str());
        let locales_dir = runtime_dir.join("locales");
        if locales_dir.exists() {
            let loc_str = locales_dir.to_string_lossy().to_string();
            settings.locales_dir_path = CefString::from(loc_str.as_str());
        }
    }

    // Reader thread for the private DevTools pipe (no-op when the TCP port is used).
    cdp_pipe::start();

    let args = cef::args::Args::new();
    let mut app = IxoCefApp::new(
        IxoBrowserProcessHandler::new(),
        IxoRenderProcessHandler::new(),
    );
    let ok = cef::initialize(
        Some(args.as_main_args()),
        Some(&settings),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    if ok == 0 {
        return Err("Failed to initialize CEF Chromium runtime".into());
    }
    apply_doh_preference_live(&cfg.privacy.doh_mode, &cfg.privacy.doh_custom_url);
    cdp_mem::start_poller(cdp);
    cdp_mem::start_sw_notification_interceptor(cdp, show_desktop_notification);
    #[cfg(windows)]
    win_toast::prepare();
    Ok(())
}

#[cfg(target_os = "macos")]
thread_local! {
    static CEF_PUMP_BUSY: Cell<bool> = const { Cell::new(false) };
}

pub fn pump_cef_once() {
    #[cfg(target_os = "macos")]
    CEF_PUMP_BUSY.with(|busy| {
        if !busy.get() {
            busy.set(true);
            cef::do_message_loop_work();
            busy.set(false);
        }
    });
}

/// Runs a bounded burst of CEF message-loop ticks (max 2.5ms budget) on macOS where
/// multi_threaded_message_loop is unsupported; no-op on Windows & Linux.
static FRAME_READY: AtomicBool = AtomicBool::new(false);
static FRAME_WAKER: iced::futures::task::AtomicWaker = iced::futures::task::AtomicWaker::new();
static CEF_FRAME_GEN: AtomicU64 = AtomicU64::new(0);
static CEF_PAINT_COUNT: AtomicU64 = AtomicU64::new(0);
static FAST_DRAW_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static ENGINE_EPOCH: OnceLock<std::time::Instant> = OnceLock::new();
static WEB_CURSOR_KIND: AtomicU8 = AtomicU8::new(0);

#[cfg(target_os = "windows")]
type CefCursorHandleArg = cef::sys::HCURSOR;
#[cfg(target_os = "macos")]
type CefCursorHandleArg = *mut u8;
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
type CefCursorHandleArg = ::std::os::raw::c_ulong;

fn cef_cursor_to_code(ct: cef::sys::cef_cursor_type_t) -> u8 {
    use cef::sys::cef_cursor_type_t as C;
    match ct {
        C::CT_HAND => 1,
        C::CT_IBEAM | C::CT_VERTICALTEXT => 2,
        C::CT_CROSS => 3,
        C::CT_GRAB => 4,
        C::CT_GRABBING => 5,
        C::CT_MOVE | C::CT_MIDDLEPANNING | C::CT_MIDDLE_PANNING_VERTICAL | C::CT_MIDDLE_PANNING_HORIZONTAL => 6,
        C::CT_WAIT => 7,
        C::CT_PROGRESS => 8,
        C::CT_NOTALLOWED => 9,
        C::CT_NODROP => 10,
        C::CT_HELP => 11,
        C::CT_CELL => 12,
        C::CT_CONTEXTMENU => 13,
        C::CT_ALIAS => 14,
        C::CT_COPY => 15,
        C::CT_NONE => 16,
        C::CT_ZOOMIN => 17,
        C::CT_ZOOMOUT => 18,
        C::CT_EASTWESTRESIZE | C::CT_EASTRESIZE | C::CT_WESTRESIZE => 19,
        C::CT_NORTHSOUTHRESIZE | C::CT_NORTHRESIZE | C::CT_SOUTHRESIZE => 20,
        C::CT_NORTHEASTSOUTHWESTRESIZE | C::CT_NORTHEASTRESIZE | C::CT_SOUTHWESTRESIZE => 21,
        C::CT_NORTHWESTSOUTHEASTRESIZE | C::CT_NORTHWESTRESIZE | C::CT_SOUTHEASTRESIZE => 22,
        C::CT_COLUMNRESIZE => 23,
        C::CT_ROWRESIZE => 24,
        _ => 0,
    }
}

pub fn current_web_cursor() -> iced::mouse::Interaction {
    use iced::mouse::Interaction as I;
    match WEB_CURSOR_KIND.load(Ordering::Relaxed) {
        1 => I::Pointer,
        2 => I::Text,
        3 => I::Crosshair,
        4 => I::Grab,
        5 => I::Grabbing,
        6 => I::Move,
        7 => I::Wait,
        8 => I::Progress,
        9 => I::NotAllowed,
        10 => I::NoDrop,
        11 => I::Help,
        12 => I::Cell,
        13 => I::ContextMenu,
        14 => I::Alias,
        15 => I::Copy,
        16 => I::Hidden,
        17 => I::ZoomIn,
        18 => I::ZoomOut,
        19 => I::ResizingHorizontally,
        20 => I::ResizingVertically,
        21 => I::ResizingDiagonallyUp,
        22 => I::ResizingDiagonallyDown,
        23 => I::ResizingColumn,
        24 => I::ResizingRow,
        _ => I::Idle,
    }
}

pub fn reset_web_cursor() {
    WEB_CURSOR_KIND.store(0, Ordering::Relaxed);
}

#[inline]
fn monotonic_ms() -> u64 {
    ENGINE_EPOCH
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}

#[inline]
pub fn cef_frame_generation() -> u64 {
    CEF_FRAME_GEN.load(Ordering::Acquire)
}

#[inline]
pub fn extend_fast_draw_until(duration_ms: u64) {
    let target = monotonic_ms().saturating_add(duration_ms);
    FAST_DRAW_UNTIL_MS.fetch_max(target, Ordering::Release);
}

#[inline]
pub fn take_cef_paint_count() -> u64 {
    CEF_PAINT_COUNT.swap(0, Ordering::Relaxed)
}

/// Immediately wakes the Iced UI event loop (`frame_ready_stream`) so background engine
/// events and single-instance IPC URL/focus signals are drained with <1ms latency even when
/// the idle housekeeping timer runs at 1000ms+.
#[inline]
pub fn wake_ui_event_loop() {
    FRAME_READY.store(true, Ordering::SeqCst);
    FRAME_WAKER.wake();
}

#[derive(Clone)]
struct EngineEventSender(mpsc::Sender<EngineEvent>);

impl EngineEventSender {
    #[inline]
    fn send(&self, ev: EngineEvent) -> bool {
        let ok = self.0.send(ev).is_ok();
        if ok {
            wake_ui_event_loop();
        }
        ok
    }

    #[inline]
    fn clone_inner(&self) -> mpsc::Sender<EngineEvent> {
        self.0.clone()
    }
}

#[inline]
fn notify_cef_frame_painted() {
    CEF_FRAME_GEN.fetch_add(1, Ordering::Release);
    CEF_PAINT_COUNT.fetch_add(1, Ordering::Relaxed);
    // When CefViewport is actively pacing redraws via Action::request_redraw() (0 view()
    // rebuilds), skip waking frame_ready_stream() so Iced doesn't rebuild the entire UI tree
    // on every webpage frame. Once CefViewport goes idle, FAST_DRAW_UNTIL_MS expires first,
    // guaranteeing the next CEF paint wakes the event loop cleanly.
    if monotonic_ms() >= FAST_DRAW_UNTIL_MS.load(Ordering::Acquire) {
        wake_ui_event_loop();
    }
}

pub fn frame_ready_stream() -> impl iced::futures::Stream<Item = ()> {
    iced::futures::stream::poll_fn(|cx| {
        FRAME_WAKER.register(cx.waker());
        if FRAME_READY.swap(false, Ordering::SeqCst) {
            std::task::Poll::Ready(Some(()))
        } else {
            std::task::Poll::Pending
        }
    })
}

pub fn pump_cef_burst() {
    #[cfg(target_os = "macos")]
    CEF_PUMP_BUSY.with(|busy| {
        if !busy.get() {
            busy.set(true);
            let start = std::time::Instant::now();
            for _ in 0..6 {
                cef::do_message_loop_work();
                if start.elapsed().as_micros() >= 2500 {
                    break;
                }
            }
            busy.set(false);
        }
    });
}

pub fn clear_site_cookies(url: &str) {
    if let Some(mgr) = cef::cookie_manager_get_global_manager(None) {
        let cef_url = CefString::from(url);
        let _ = mgr.delete_cookies(Some(&cef_url), None, None);
        if let Some(host) = crate::filter::extract_host_lower(url) {
            let base = cdp_mem::registrable_domain(&host);
            if !base.is_empty() && base != host {
                let base_url = format!("https://{base}/");
                let _ = mgr.delete_cookies(Some(&CefString::from(base_url.as_str())), None, None);
            }
        }
        let _ = mgr.flush_store(None);
    }
    match cdp_mem::clear_origin_site_data(cdp_port(), url) {
        Ok(n) => eprintln!("[ixo][storage] Cleared site data for {url} ({n} cookies removed)"),
        Err(e) => eprintln!("[ixo][storage] clearDataForOrigin failed for {url}: {e}"),
    }
}

pub fn clear_all_cookies() {
    if let Some(mgr) = cef::cookie_manager_get_global_manager(None) {
        let _ = mgr.delete_cookies(None, None, None);
        let _ = mgr.flush_store(None);
    }
}

pub fn shutdown_cef() {
    cdp_pipe::clear_browser_event_sink();
    cef::shutdown();
    if let Ok(mut g) = PRIVATE_PROFILE_DIR.lock() {
        if let Some(dir) = g.take() {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

static CANCEL_DOWNLOAD_IDS: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
static TURBO_HANDOFF_IDS: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
static TURBO_PROBING_IDS: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
static CEF_PAUSED_IDS: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
static CEF_TO_UI_DL_ID: OnceLock<Mutex<HashMap<u64, u64>>> = OnceLock::new();
static NEXT_DL_UI_ID: AtomicU64 = AtomicU64::new(0);
static FORCE_SAVE_DIALOG: AtomicBool = AtomicBool::new(false);

struct SendBeforeDownloadCallback(BeforeDownloadCallback);
unsafe impl Send for SendBeforeDownloadCallback {}

struct SendDownloadItemCallback(DownloadItemCallback);
unsafe impl Send for SendDownloadItemCallback {}

fn cef_dl_callbacks() -> &'static Mutex<HashMap<u64, SendDownloadItemCallback>> {
    static MAP: OnceLock<Mutex<HashMap<u64, SendDownloadItemCallback>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn allocate_download_ui_id(cef_id: u64) -> u64 {
    let cur = NEXT_DL_UI_ID.load(Ordering::Relaxed);
    if cur == 0 {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(500_000)
            .saturating_mul(100)
            + 50;
        let _ = NEXT_DL_UI_ID.compare_exchange(0, seed, Ordering::SeqCst, Ordering::Relaxed);
    }
    let ui_id = NEXT_DL_UI_ID.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut map) = CEF_TO_UI_DL_ID
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
    {
        map.insert(cef_id, ui_id);
    }
    ui_id
}

fn lookup_download_ui_id(cef_id: u64) -> Option<u64> {
    CEF_TO_UI_DL_ID
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .ok()
        .and_then(|m| m.get(&cef_id).copied())
}

fn cleanup_download_tracking(cef_id: u64, ui_id: u64) {
    if let Ok(mut m) = CEF_TO_UI_DL_ID
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
    {
        m.remove(&cef_id);
    }
    if let Ok(mut set) = TURBO_HANDOFF_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.remove(&cef_id);
    }
    if let Ok(mut set) = TURBO_PROBING_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.remove(&cef_id);
    }
    if let Ok(mut set) = CEF_PAUSED_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.remove(&ui_id);
    }
    if let Ok(mut set) = CANCEL_DOWNLOAD_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.remove(&ui_id);
    }
    if let Ok(mut m) = cef_dl_callbacks().lock() {
        m.remove(&ui_id);
    }
}

fn mark_turbo_probing(cef_id: u64) {
    if let Ok(mut set) = TURBO_PROBING_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.insert(cef_id);
    }
}

fn clear_turbo_probing(cef_id: u64) {
    if let Ok(mut set) = TURBO_PROBING_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.remove(&cef_id);
    }
}

fn is_turbo_probing(cef_id: u64) -> bool {
    TURBO_PROBING_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .ok()
        .map(|set| set.contains(&cef_id))
        .unwrap_or(false)
}

#[cfg(test)]
mod download_tracking_tests {
    use super::*;

    #[test]
    fn unmapped_cef_download_id_returns_none_and_cleans_up_probing() {
        let cef_id = 987_654_321u64;
        assert_eq!(lookup_download_ui_id(cef_id), None);
        let ui_id = allocate_download_ui_id(cef_id);
        assert_eq!(lookup_download_ui_id(cef_id), Some(ui_id));
        mark_turbo_probing(cef_id);
        assert!(is_turbo_probing(cef_id));
        cleanup_download_tracking(cef_id, ui_id);
        assert_eq!(lookup_download_ui_id(cef_id), None);
        assert!(!is_turbo_probing(cef_id));
    }
}

fn mark_turbo_handoff(cef_id: u64) {
    if let Ok(mut set) = TURBO_HANDOFF_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.insert(cef_id);
    }
}

fn is_turbo_handoff(cef_id: u64) -> bool {
    TURBO_HANDOFF_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .map(|set| set.contains(&cef_id))
        .unwrap_or(false)
}

pub fn cancel_download(ui_id: u64, tx: Option<mpsc::Sender<EngineEvent>>) {
    if crate::browser::turbo_download::cancel_turbo_download(ui_id, tx) {
        return;
    }
    if let Ok(mut set) = CANCEL_DOWNLOAD_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.insert(ui_id);
    }
    if let Ok(mut set) = CEF_PAUSED_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.remove(&ui_id);
    }
    if let Some(cb) = cef_dl_callbacks().lock().ok().and_then(|mut m| m.remove(&ui_id)) {
        post_to_cef_ui(move || {
            cb.0.cancel();
        });
    }
}

pub fn pause_download(ui_id: u64) {
    if crate::browser::turbo_download::pause_turbo_download(ui_id) {
        return;
    }
    if let Ok(mut set) = CEF_PAUSED_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.insert(ui_id);
    }
    if let Some(cb) = cef_dl_callbacks()
        .lock()
        .ok()
        .and_then(|m| m.get(&ui_id).map(|c| SendDownloadItemCallback(c.0.clone())))
    {
        post_to_cef_ui(move || {
            cb.0.pause();
        });
    }
}

pub fn resume_download(ui_id: u64, tx: mpsc::Sender<EngineEvent>) {
    if crate::browser::turbo_download::resume_turbo_download(ui_id, tx) {
        return;
    }
    if let Ok(mut set) = CEF_PAUSED_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.remove(&ui_id);
    }
    if let Some(cb) = cef_dl_callbacks()
        .lock()
        .ok()
        .and_then(|m| m.get(&ui_id).map(|c| SendDownloadItemCallback(c.0.clone())))
    {
        post_to_cef_ui(move || {
            cb.0.resume();
        });
    }
}

pub fn request_save_dialog_next() {
    FORCE_SAVE_DIALOG.store(true, Ordering::Relaxed);
}

fn take_cancel_request(ui_id: u64) -> bool {
    if let Ok(mut set) = CANCEL_DOWNLOAD_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
    {
        set.remove(&ui_id)
    } else {
        false
    }
}

wrap_cookie_visitor! {
    struct TurboCookieCollector {
        pairs: Arc<Mutex<Vec<String>>>,
        done_tx: Arc<Mutex<Option<mpsc::Sender<()>>>>,
    }

    impl CookieVisitor {
        fn visit(
            &self,
            cookie: Option<&Cookie>,
            count: c_int,
            total: c_int,
            _delete_cookie: Option<&mut c_int>,
        ) -> c_int {
            if let Some(c) = cookie {
                let name = c.name.to_string();
                let value = c.value.to_string();
                if !name.is_empty() {
                    if let Ok(mut list) = self.pairs.lock() {
                        list.push(format!("{name}={value}"));
                    }
                }
            }
            if count + 1 >= total {
                if let Ok(mut tx_opt) = self.done_tx.lock() {
                    if let Some(tx) = tx_opt.take() {
                        let _ = tx.send(());
                    }
                }
            }
            1
        }
    }
}

/// Fetches browser cookies (including HttpOnly session cookies) for `url` from CEF's
/// global CookieManager with a bounded 350ms wait so Turbo Downloader works on
/// authenticated sites (Google Drive, MediaFire, Discord, GitHub, forums, etc.).
fn fetch_cookies_for_url(url: &str) -> String {
    let Some(mgr) = cef::cookie_manager_get_global_manager(None) else {
        return String::new();
    };
    let pairs = Arc::new(Mutex::new(Vec::<String>::new()));
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let mut visitor = TurboCookieCollector::new(
        pairs.clone(),
        Arc::new(Mutex::new(Some(done_tx))),
    );
    let cef_url = CefString::from(url);
    if mgr.visit_url_cookies(Some(&cef_url), 1, Some(&mut visitor)) == 0 {
        return String::new();
    }
    let _ = done_rx.recv_timeout(std::time::Duration::from_millis(350));
    pairs
        .lock()
        .map(|v| v.join("; "))
        .unwrap_or_default()
}

fn is_cef_paused(ui_id: u64) -> bool {
    CEF_PAUSED_IDS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .map(|set| set.contains(&ui_id))
        .unwrap_or(false)
}

wrap_display_handler! {
    struct IxoDisplayHandler {
        tab_id: u64,
        tx: EngineEventSender,
    }

    impl DisplayHandler {
        fn on_media_access_change(
            &self,
            _browser: Option<&mut Browser>,
            has_video_access: ::std::os::raw::c_int,
            has_audio_access: ::std::os::raw::c_int,
        ) {
            capture_idle::set_tab_capturing(
                self.tab_id,
                has_video_access != 0 || has_audio_access != 0,
            );
        }

        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let Some(t) = title {
                let s = t.to_string();
                if !s.is_empty() {
                    let _ = self.tx.send(EngineEvent::TitleChanged {
                        tab_id: self.tab_id,
                        title: s,
                    });
                }
            }
        }

        fn on_status_message(&self, _browser: Option<&mut Browser>, value: Option<&CefString>) {
            let text = value.map(|v| v.to_string()).unwrap_or_default();
            let _ = self.tx.send(EngineEvent::StatusMessage {
                tab_id: self.tab_id,
                text,
            });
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
                        let _ = self.tx.send(EngineEvent::UrlChanged {
                            tab_id: self.tab_id,
                            url: s,
                        });
                    }
                }
            }
        }

        fn on_fullscreen_mode_change(&self, _browser: Option<&mut Browser>, fullscreen: c_int) {
            let _ = self.tx.send(EngineEvent::FullscreenModeChanged {
                tab_id: self.tab_id,
                fullscreen: fullscreen != 0,
            });
        }

        fn on_cursor_change(
            &self,
            _browser: Option<&mut Browser>,
            _cursor: CefCursorHandleArg,
            type_: CursorType,
            _custom_cursor_info: Option<&CursorInfo>,
        ) -> c_int {
            let code = cef_cursor_to_code(*type_.as_ref());
            if WEB_CURSOR_KIND.swap(code, Ordering::Relaxed) != code {
                wake_ui_event_loop();
            }
            1
        }

        fn on_favicon_urlchange(
            &self,
            _browser: Option<&mut Browser>,
            icon_urls: Option<&mut CefStringList>,
        ) {
            if let Some(list) = icon_urls {
                if let Some(icon_url) = list.clone().into_iter().find(|u| {
                    u.starts_with("http://")
                        || u.starts_with("https://")
                        || u.starts_with("data:image/")
                }) {
                    let _ = self.tx.send(EngineEvent::FaviconChanged {
                        tab_id: self.tab_id,
                        icon_url,
                    });
                }
            }
        }

        fn on_console_message(
            &self,
            browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: c_int,
        ) -> c_int {
            let Some(msg) = message else { return 0; };
            let text = msg.to_string();
            if let Some(req_raw) = text.strip_prefix("__IXO_SCREENSHARE_START__:") {
                if let (Ok(req_id), Some(b)) = (req_raw.trim().parse::<u64>(), browser) {
                    screen_share::start_screen_share(self.tab_id, req_id, b.clone());
                }
                return 1;
            }
            if let Some(req_raw) = text.strip_prefix("__IXO_SCREENSHARE_STOP__:") {
                if let Ok(req_id) = req_raw.trim().parse::<u64>() {
                    screen_share::stop_screen_share(self.tab_id, req_id);
                }
                return 1;
            }
            if let Some(audio_flag) = text.strip_prefix("__IXO_AUDIO__:") {
                let playing = audio_flag.trim() == "1";
                let _ = self.tx.send(EngineEvent::AudioState {
                    tab_id: self.tab_id,
                    playing,
                });
                return 1;
            }
            if let Some(host_raw) = text.strip_prefix("__IXO_NOTIF_REQ__:") {
                let host = host_raw.trim().to_ascii_lowercase();
                if !host.is_empty() {
                    let prefs = SitePrefsStore::load();
                    if prefs.permission(&host, SitePermissionKind::Notifications)
                        == PermissionState::Ask
                    {
                        let pid = NEXT_PERM_PROMPT_ID.fetch_add(1, Ordering::Relaxed);
                        let _ = self.tx.send(EngineEvent::RequestSitePermission {
                            prompt_id: pid,
                            host,
                            kind: SitePermissionKind::Notifications,
                            media_mask: 0,
                        });
                    }
                }
                return 1;
            }
            if let Some(notif_payload) = text.strip_prefix("__IXO_NOTIF_SHOW__:") {
                dispatch_web_notification_payload(notif_payload);
                return 1;
            }
            if let Some(dir) = text.strip_prefix("__IXO_SWIPE__:") {
                if let Some(b) = browser {
                    match dir.trim() {
                        "back" if b.can_go_back() != 0 => b.go_back(),
                        "forward" if b.can_go_forward() != 0 => b.go_forward(),
                        _ => {}
                    }
                }
                return 1;
            }
            if let Some(glance_url) = text.strip_prefix("__IXO_GLANCE__:") {
                let trimmed = glance_url.trim();
                if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                    let _ = self.tx.send(EngineEvent::OpenInGlance(trimmed.to_string()));
                }
                return 1;
            }
            if let Some(store_id) = text.strip_prefix("__IXO_WEBSTORE_INSTALL__:") {
                // Only the store's own detail page may start an install, and only for the
                // extension that page shows.
                let page_url = browser
                    .and_then(|b| b.main_frame())
                    .map(|f| CefString::from(&f.url()).to_string())
                    .unwrap_or_default();
                let page_id = crate::browser::extensions::web_store_detail_id(&page_url);
                if page_id.as_deref() == Some(store_id.trim()) {
                    let _ = self.tx.send(EngineEvent::WebStoreInstall(store_id.trim().to_string()));
                }
                return 1;
            }
            if let Some(pwa_payload) = text.strip_prefix("__IXO_PWA_MANIFEST__:") {
                #[derive(serde::Deserialize)]
                struct PwaPayload {
                    #[serde(default)]
                    manifest_url: String,
                    #[serde(default)]
                    start_url: String,
                    #[serde(default)]
                    name: String,
                    #[serde(default)]
                    scope: String,
                    #[serde(default)]
                    icon_url: Option<String>,
                    #[serde(default)]
                    theme_color: Option<String>,
                    #[serde(default)]
                    auto_prompt: bool,
                }
                if let Ok(p) = serde_json::from_str::<PwaPayload>(pwa_payload) {
                    let page_host = browser
                        .and_then(|b| b.main_frame())
                        .map(|f| CefString::from(&f.url()).to_string())
                        .and_then(|u| crate::filter::extract_host_lower(&u));
                    let start_host = crate::filter::extract_host_lower(&p.start_url);
                    let valid_start = p.start_url.starts_with("http://")
                        || p.start_url.starts_with("https://");
                    let same_host = page_host.is_some() && page_host == start_host;
                    let clean_name = p.name.trim();
                    if valid_start && same_host && !clean_name.is_empty() {
                        let host = start_host.unwrap_or_default();
                        let scope = if p.scope.starts_with("http://") || p.scope.starts_with("https://") {
                            p.scope
                        } else {
                            crate::browser::pwa::origin_of_url(&p.start_url)
                                .unwrap_or_else(|| p.start_url.clone())
                        };
                        let _ = self.tx.send(EngineEvent::PwaManifestDetected {
                            tab_id: self.tab_id,
                            candidate: crate::browser::pwa::PwaCandidate {
                                manifest_url: p.manifest_url,
                                start_url: p.start_url,
                                name: clean_name.chars().take(64).collect(),
                                scope,
                                icon_url: p.icon_url.filter(|u| {
                                    u.starts_with("http://") || u.starts_with("https://")
                                }),
                                theme_color: p.theme_color.filter(|c| !c.trim().is_empty()),
                                host,
                                auto_prompt_eligible: p.auto_prompt,
                            },
                        });
                    }
                }
                return 1;
            }
            if let Some(clip_payload) = text.strip_prefix("__IXO_CLIP__:") {
                if let Ok(clip_text) = serde_json::from_str::<String>(clip_payload) {
                    if !clip_text.is_empty() {
                        write_os_clipboard_text(&clip_text);
                    }
                }
                return 1;
            }
            if let Some(ai_payload) = text.strip_prefix("__IXO_AI_CTX__:") {
                #[derive(serde::Deserialize)]
                struct AiCtxPayload {
                    #[serde(default)]
                    title: String,
                    #[serde(default)]
                    url: String,
                    #[serde(default)]
                    text: String,
                    #[serde(default)]
                    selection: String,
                }
                if let Ok(p) = serde_json::from_str::<AiCtxPayload>(ai_payload) {
                    let _ = self.tx.send(EngineEvent::AiPageContextExtracted {
                        tab_id: self.tab_id,
                        title: p.title,
                        url: p.url,
                        text: p.text,
                        selection: p.selection,
                    });
                }
                return 1;
            }
            if let Some(pw_payload) = text.strip_prefix("__IXO_PW__:") {
                #[derive(serde::Deserialize)]
                struct CapturedCred {
                    origin: String,
                    username: String,
                    password: String,
                }
                if let Ok(cred) = serde_json::from_str::<CapturedCred>(pw_payload) {
                    if !cred.origin.is_empty() && !cred.password.is_empty() {
                        let _ = self.tx.send(EngineEvent::OfferSavePassword {
                            origin: cred.origin,
                            username: cred.username,
                            password: cred.password,
                        });
                    }
                }
                return 1;
            }
            if let Some(focus_payload) = text.strip_prefix("__IXO_PW_FOCUS__:") {
                #[derive(serde::Deserialize)]
                struct PwFocus {
                    origin: String,
                    is_password: bool,
                    x: f32,
                    y: f32,
                    width: f32,
                    height: f32,
                    #[serde(default)]
                    query: String,
                }
                if let Ok(f) = serde_json::from_str::<PwFocus>(focus_payload) {
                    if !f.origin.is_empty() && f.width >= 10.0 && f.height >= 8.0 {
                        let _ = self.tx.send(EngineEvent::PasswordFieldFocused {
                            tab_id: self.tab_id,
                            origin: f.origin,
                            is_password: f.is_password,
                            x: f.x,
                            y: f.y,
                            width: f.width,
                            height: f.height,
                            query: f.query,
                        });
                    }
                }
                return 1;
            }
            if text == "__IXO_PW_BLUR__" {
                let _ = self.tx.send(EngineEvent::PasswordFieldBlurred {
                    tab_id: self.tab_id,
                });
                return 1;
            }
            0
        }
    }
}

wrap_download_handler! {
    struct IxoDownloadHandler {
        tx: EngineEventSender,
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
            browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> c_int {
            let raw_name = suggested_name
                .map(|s| s.to_string())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "download.bin".to_string());

            let cef_dl_id = download_item.as_ref().map(|d| d.id() as u64).unwrap_or(1);
            let url = download_item
                .as_ref()
                .map(|d| CefString::from(&d.url()).to_string())
                .unwrap_or_default();

            // 1-Click Auto-Install for `.user.js` userscripts clicked on any webpage.
            let url_no_query = url.split('?').next().unwrap_or(&url);
            if (url.starts_with("http://") || url.starts_with("https://"))
                && (raw_name.ends_with(".user.js") || url_no_query.ends_with(".user.js"))
            {
                mark_turbo_handoff(cef_dl_id);
                let tx_c = self.tx.clone();
                let url_c = url.clone();
                let _ = std::thread::Builder::new()
                    .name(format!("ixo-ext-install-{cef_dl_id}"))
                    .spawn(move || {
                        let res = crate::browser::extensions::ExtensionStore::install_userscript_url(
                            &url_c,
                        )
                        .map(|r| r.name);
                        let _ = tx_c.send(EngineEvent::UserscriptInstalled(res));
                    });
                return 1;
            }
            let ui_dl_id = allocate_download_ui_id(cef_dl_id);
            let referer = browser
                .and_then(|b| b.main_frame())
                .map(|f| CefString::from(&f.url()).to_string())
                .unwrap_or_default();
            let total_bytes = download_item
                .as_ref()
                .map(|d| d.total_bytes().max(0) as u64)
                .unwrap_or(0);

            let force_dialog = FORCE_SAVE_DIALOG.swap(false, Ordering::Relaxed);
            let ask_dialog = force_dialog || crate::storage::should_ask_where_to_save();

            let mut dest = crate::storage::effective_downloads_dir().join(&raw_name);
            let mut final_name = raw_name.clone();

            if ask_dialog {
                if let Some(chosen) = rfd::FileDialog::new()
                    .set_directory(crate::storage::effective_downloads_dir())
                    .set_file_name(&raw_name)
                    .save_file()
                {
                    final_name = chosen
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| raw_name.clone());
                    dest = chosen;
                } else {
                    cleanup_download_tracking(cef_dl_id, ui_dl_id);
                    return 1;
                }
            } else if dest.exists() {
                dest = crate::storage::effective_downloads_dir()
                    .join(format!("{}_{}", ui_dl_id % 10000, raw_name));
            }

            let dest_str = dest.to_string_lossy().to_string();
            let try_turbo = crate::browser::turbo_download::is_turbo_enabled()
                && (url.starts_with("http://") || url.starts_with("https://"))
                && (total_bytes == 0
                    || total_bytes >= crate::browser::turbo_download::TURBO_MIN_BYTES);

            if try_turbo {
                if let Some(cb) = callback {
                    let cb_send = SendBeforeDownloadCallback(cb.clone());
                    let tx_c = self.tx.clone();
                    let started_at = current_time_hhmm();
                    // Immediately show the download entry so the user sees feedback & can cancel
                    // even while the Range probe is in flight.
                    let _ = tx_c.send(EngineEvent::DownloadUpdated(DownloadEntry {
                        id: ui_dl_id,
                        filename: final_name.clone(),
                        url: url.clone(),
                        destination: dest_str.clone(),
                        progress: 0.0,
                        received_bytes: 0,
                        total_bytes,
                        speed_bytes_per_sec: 0,
                        status: DownloadStatus::InProgress,
                        started_at: started_at.clone(),
                        is_turbo: false,
                        turbo_segments: 0,
                        segment_progress: Vec::new(),
                    }));
                    mark_turbo_probing(cef_dl_id);
                    std::thread::Builder::new()
                        .name(format!("ixo-turbo-probe-{ui_dl_id}"))
                        .spawn(move || {
                            let cookies = fetch_cookies_for_url(&url);
                            let probe = crate::browser::turbo_download::probe_range_support(
                                &url,
                                &cookies,
                                &referer,
                                total_bytes,
                            );
                            if take_cancel_request(ui_dl_id) {
                                mark_turbo_handoff(cef_dl_id);
                                clear_turbo_probing(cef_dl_id);
                                drop(cb_send);
                                cleanup_download_tracking(cef_dl_id, ui_dl_id);
                                return;
                            }
                            if let Some(probe) = probe {
                                if crate::browser::turbo_download::start_turbo_download(
                                    ui_dl_id,
                                    final_name.clone(),
                                    url.clone(),
                                    probe.resolved_url,
                                    cookies,
                                    referer,
                                    dest,
                                    probe.total_bytes,
                                    started_at.clone(),
                                    tx_c.clone_inner(),
                                )
                                .is_ok()
                                {
                                    mark_turbo_handoff(cef_dl_id);
                                    clear_turbo_probing(cef_dl_id);
                                    drop(cb_send);
                                    return;
                                }
                            }
                            clear_turbo_probing(cef_dl_id);
                            // Fallback seamlessly to CEF's native downloader on CEF's UI thread
                            // so concurrent downloads never race or stall Chromium's DownloadManager.
                            let dest_for_cef = dest_str.clone();
                            post_to_cef_ui(move || {
                                cb_send.0.cont(Some(&CefString::from(dest_for_cef.as_str())), 0);
                            });
                        })
                        .ok();
                    return 1;
                }
            }

            if let Some(cb) = callback {
                cb.cont(Some(&CefString::from(dest_str.as_str())), 0);
            }

            let _ = self.tx.send(EngineEvent::DownloadUpdated(DownloadEntry {
                id: ui_dl_id,
                filename: final_name,
                url,
                destination: dest_str,
                progress: 0.0,
                received_bytes: 0,
                total_bytes,
                speed_bytes_per_sec: 0,
                status: DownloadStatus::InProgress,
                started_at: current_time_hhmm(),
                is_turbo: false,
                turbo_segments: 0,
                segment_progress: Vec::new(),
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
            let cef_dl_id = item.id() as u64;
            if is_turbo_handoff(cef_dl_id) {
                if let Some(cb) = callback {
                    cb.cancel();
                }
                return;
            }
            if is_turbo_probing(cef_dl_id) {
                return;
            }
            let Some(ui_dl_id) = lookup_download_ui_id(cef_dl_id) else {
                return;
            };
            let cancel_requested = take_cancel_request(ui_dl_id);
            if cancel_requested {
                if let Some(ref cb) = callback {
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
            } else if is_cef_paused(ui_dl_id) {
                DownloadStatus::Paused
            } else {
                DownloadStatus::InProgress
            };

            if matches!(status, DownloadStatus::InProgress | DownloadStatus::Paused) {
                if let Some(cb) = callback {
                    if let Ok(mut m) = cef_dl_callbacks().lock() {
                        m.insert(ui_dl_id, SendDownloadItemCallback(cb.clone()));
                    }
                }
            } else {
                cleanup_download_tracking(cef_dl_id, ui_dl_id);
            }

            let speed = if status == DownloadStatus::InProgress {
                item.current_speed().max(0) as u64
            } else {
                0
            };
            let _ = self.tx.send(EngineEvent::DownloadUpdated(DownloadEntry {
                id: ui_dl_id,
                filename,
                url,
                destination: full_path,
                progress,
                received_bytes: received,
                total_bytes: total.max(0) as u64,
                speed_bytes_per_sec: speed,
                status,
                started_at: current_time_hhmm(),
                is_turbo: false,
                turbo_segments: 0,
                segment_progress: Vec::new(),
            }));
        }
    }
}

struct SendBrowser(Browser);
unsafe impl Send for SendBrowser {}

/// Metadata reported by `IxoRenderProcessHandler` over CEF's native IPC channel so the Task
/// Manager and Linux process classifier know the exact OS renderer PID owning every live tab,
/// side panel, Glance preview, or DevTools view — with zero DevTools sessions attached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RendererProcMeta {
    pub pid: u32,
    pub host: String,
    pub is_devtools: bool,
}

static RENDERER_PID_MAP: OnceLock<Mutex<HashMap<u64, RendererProcMeta>>> = OnceLock::new();

fn renderer_pid_map() -> &'static Mutex<HashMap<u64, RendererProcMeta>> {
    RENDERER_PID_MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn register_tab_renderer_pid(tab_id: u64, pid: u32, host: String, is_devtools: bool) {
    if pid == 0 {
        return;
    }
    if let Ok(mut map) = renderer_pid_map().lock() {
        map.insert(
            tab_id,
            RendererProcMeta {
                pid,
                host,
                is_devtools,
            },
        );
    }
}

pub(crate) fn unregister_tab_renderer_pid(tab_id: u64) {
    if let Some(map) = RENDERER_PID_MAP.get() {
        if let Ok(mut guard) = map.lock() {
            guard.remove(&tab_id);
        }
    }
}

/// Snapshot of `tab_id -> (os_pid, host)` for every live renderer-backed view.
pub fn renderer_pid_snapshot() -> HashMap<u64, (u32, String)> {
    RENDERER_PID_MAP
        .get()
        .and_then(|m| m.lock().ok())
        .map(|g| {
            g.iter()
                .map(|(&tid, meta)| (tid, (meta.pid, meta.host.clone())))
                .collect()
        })
        .unwrap_or_default()
}

/// Reverse snapshot of `os_pid -> Vec<(tab_id, host, is_devtools)>` for Task Manager labeling.
pub fn pid_owners_snapshot() -> HashMap<u32, Vec<(u64, String, bool)>> {
    let mut out: HashMap<u32, Vec<(u64, String, bool)>> = HashMap::new();
    if let Some(map) = RENDERER_PID_MAP.get() {
        if let Ok(guard) = map.lock() {
            for (&tid, meta) in guard.iter() {
                out.entry(meta.pid)
                    .or_default()
                    .push((tid, meta.host.clone(), meta.is_devtools));
            }
        }
    }
    out
}

/// `Browser.setPermission` mutates Chromium's profile-wide `HostContentSettingsMap`, so the
/// persisted site permissions only need to be synced once per process via browser-level CDP.
static INITIAL_PERMS_SYNCED: AtomicBool = AtomicBool::new(false);

fn dispatch_web_notification_payload(payload: &str) {
    #[derive(serde::Deserialize)]
    struct WebNotif {
        host: String,
        title: String,
        #[serde(default)]
        body: String,
    }
    if let Ok(n) = serde_json::from_str::<WebNotif>(payload) {
        let prefs = SitePrefsStore::load();
        let perm = prefs.permission(&n.host, SitePermissionKind::Notifications);
        if (!n.title.trim().is_empty() || !n.body.trim().is_empty())
            && perm == PermissionState::Allow
        {
            show_desktop_notification(&n.title, &n.body, &n.host);
        }
    }
}

wrap_task! {
    struct ClosureTask {
        func: Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>,
    }

    impl Task {
        fn execute(&self) {
            if let Ok(mut guard) = self.func.lock() {
                if let Some(f) = guard.take() {
                    f();
                }
            }
        }
    }
}

/// Out-parameter for `set_preference` errors. CEF rejects the call outright when this
/// pointer is null, and `CefString::default()` is null, so every preference change
/// (DoH included) used to fail silently. Start with a non-empty buffer.
fn pref_error_out() -> CefString {
    CefString::from(" ")
}

fn post_to_cef_ui(f: impl FnOnce() + Send + 'static) {
    let mut task: Task = ClosureTask::new(Arc::new(Mutex::new(Some(Box::new(f)))));
    cef::post_task(
        ThreadId::from(cef::sys::cef_thread_id_t::TID_UI),
        Some(&mut task),
    );
}

#[inline]
fn debug_media_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("IXO_DEBUG_MEDIA").is_some())
}

struct SendDragData(DragData);
unsafe impl Send for SendDragData {}

struct WebDragSession {
    drag_data: SendDragData,
    allowed_ops: cef::sys::cef_drag_operations_mask_t,
    current_op: cef::sys::cef_drag_operations_mask_t,
    entered: bool,
    last_x: i32,
    last_y: i32,
}

struct WebDragState {
    active: AtomicBool,
    inner: Mutex<Option<WebDragSession>>,
    tx: EngineEventSender,
}

impl WebDragState {
    fn new(tx: EngineEventSender) -> Self {
        Self {
            active: AtomicBool::new(false),
            inner: Mutex::new(None),
            tx,
        }
    }
}

const MAX_DRAG_PREVIEW_W: u32 = 560;
const MAX_DRAG_PREVIEW_H: u32 = 360;

fn build_web_drag_rgba_preview(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    hotspot_x: i32,
    hotspot_y: i32,
) -> Option<(Vec<u8>, u32, u32, f32, f32)> {
    if src_w == 0 || src_h == 0 || src_w > 4096 || src_h > 4096 {
        return None;
    }
    let expected = (src_w as usize).checked_mul(src_h as usize)?.checked_mul(4)?;
    if src.len() < expected {
        return None;
    }
    let step_x = src_w.div_ceil(MAX_DRAG_PREVIEW_W).max(1);
    let step_y = src_h.div_ceil(MAX_DRAG_PREVIEW_H).max(1);
    let step = step_x.max(step_y);
    let out_w = (src_w / step).max(1);
    let out_h = (src_h / step).max(1);
    let mut out = Vec::with_capacity((out_w as usize) * (out_h as usize) * 4);
    for oy in 0..out_h {
        let sy = (oy * step).min(src_h - 1) as usize;
        let row_off = sy * (src_w as usize) * 4;
        for ox in 0..out_w {
            let sx = (ox * step).min(src_w - 1) as usize;
            let idx = row_off + sx * 4;
            let r = src[idx];
            let g = src[idx + 1];
            let b = src[idx + 2];
            // Soft ~86% translucency so target drop slots stay visible beneath the lifted card.
            let a = ((src[idx + 3] as u16) * 220 / 255) as u8;
            out.push(r);
            out.push(g);
            out.push(b);
            out.push(a);
        }
    }
    let hs_x = ((hotspot_x as f32) / (step as f32)).clamp(0.0, out_w as f32);
    let hs_y = ((hotspot_y as f32) / (step as f32)).clamp(0.0, out_h as f32);
    Some((out, out_w, out_h, hs_x, hs_y))
}

fn extract_web_drag_preview(dd: &DragData) -> WebDragPreview {
    if dd.has_image() != 0 {
        if let Some(img) = dd.image() {
            let mut pw: c_int = 0;
            let mut ph: c_int = 0;
            if let Some(bin) = img.as_bitmap(
                1.0,
                ColorType::RGBA_8888,
                AlphaType::POSTMULTIPLIED,
                Some(&mut pw),
                Some(&mut ph),
            ) {
                if pw > 0 && ph > 0 {
                    let raw = bin.raw_data();
                    let size = bin.size();
                    if !raw.is_null() && size > 0 {
                        let bytes = unsafe { std::slice::from_raw_parts(raw as *const u8, size) };
                        let hs = dd.image_hotspot();
                        if let Some((rgba, w, h, hs_x, hs_y)) =
                            build_web_drag_rgba_preview(bytes, pw as u32, ph as u32, hs.x, hs.y)
                        {
                            if debug_media_enabled() {
                                eprintln!(
                                    "[ixo][dnd] drag preview bitmap {}x{} -> {}x{} hotspot=({:.0},{:.0})",
                                    pw, ph, w, h, hs_x, hs_y
                                );
                            }
                            return WebDragPreview {
                                rgba: Some(rgba),
                                width: w,
                                height: h,
                                hotspot_x: hs_x,
                                hotspot_y: hs_y,
                                label: None,
                            };
                        }
                    }
                }
            }
        }
    }
    let raw_label = [
        CefString::from(&dd.link_title()).to_string(),
        CefString::from(&dd.fragment_text()).to_string(),
        CefString::from(&dd.link_url()).to_string(),
    ]
    .into_iter()
    .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
    .find(|s| !s.is_empty());

    let label = raw_label.map(|s| {
        if s.chars().count() > 38 {
            format!("{}…", s.chars().take(37).collect::<String>())
        } else {
            s
        }
    });
    WebDragPreview {
        rgba: None,
        width: 0,
        height: 0,
        hotspot_x: 0.0,
        hotspot_y: 0.0,
        label,
    }
}

#[inline]
fn drag_op_to_cursor_code(op: cef::sys::cef_drag_operations_mask_t) -> u8 {
    use cef::sys::cef_drag_operations_mask_t as D;
    if op == D::DRAG_OPERATION_NONE {
        10 // NoDrop
    } else if (op & D::DRAG_OPERATION_COPY) != D::DRAG_OPERATION_NONE {
        15 // Copy
    } else if (op & D::DRAG_OPERATION_LINK) != D::DRAG_OPERATION_NONE {
        14 // Alias
    } else {
        5 // Grabbing (Move / Generic / Private)
    }
}

#[inline]
fn should_drop_web_drag(
    drop_in_bounds: bool,
    entered: bool,
    current_op: cef::sys::cef_drag_operations_mask_t,
) -> bool {
    drop_in_bounds
        && entered
        && current_op != cef::sys::cef_drag_operations_mask_t::DRAG_OPERATION_NONE
}

fn drive_web_drag_move(
    browser: &Arc<Mutex<Option<SendBrowser>>>,
    web_drag: &Arc<WebDragState>,
    x: i32,
    y: i32,
    modifiers: u32,
    leave: bool,
) {
    let Ok(guard) = browser.lock() else {
        return;
    };
    let Some(host) = guard.as_ref().and_then(|sb| sb.0.host()) else {
        return;
    };
    let send_host = SendBrowserHost(host);
    let wd = web_drag.clone();
    post_to_cef_ui(move || {
        if leave {
            let was_entered = wd
                .inner
                .lock()
                .ok()
                .and_then(|mut g| {
                    let sess = g.as_mut()?;
                    let prev = sess.entered;
                    sess.entered = false;
                    sess.current_op = cef::sys::cef_drag_operations_mask_t::DRAG_OPERATION_NONE;
                    Some(prev)
                })
                .unwrap_or(false);
            if was_entered {
                send_host.0.drag_target_drag_leave();
            }
            if WEB_CURSOR_KIND.swap(10, Ordering::Relaxed) != 10 {
                wake_ui_event_loop();
            }
            return;
        }
        let step = wd.inner.lock().ok().and_then(|mut g| {
            let sess = g.as_mut()?;
            sess.last_x = x;
            sess.last_y = y;
            let allowed = sess.allowed_ops;
            let enter_data = if !sess.entered {
                sess.entered = true;
                let d = ImplDragData::clone(&sess.drag_data.0)?;
                d.reset_file_contents();
                Some(d)
            } else {
                None
            };
            Some((enter_data, allowed))
        });
        if let Some((enter_data, allowed)) = step {
            let me = MouseEvent {
                x,
                y,
                modifiers: modifiers | (1 << 4),
            };
            let ops = DragOperationsMask::from(allowed);
            if let Some(mut data) = enter_data {
                send_host
                    .0
                    .drag_target_drag_enter(Some(&mut data), Some(&me), ops);
            }
            send_host.0.drag_target_drag_over(Some(&me), ops);
        }
    });
    #[cfg(target_os = "macos")]
    pump_cef_once();
}

fn finish_web_drag(
    browser: &Arc<Mutex<Option<SendBrowser>>>,
    web_drag: &Arc<WebDragState>,
    drop_pos: Option<(i32, i32)>,
    modifiers: u32,
) {
    if !web_drag.active.swap(false, Ordering::AcqRel) {
        return;
    }
    let _ = web_drag.tx.send(EngineEvent::WebDragEnded);
    WEB_CURSOR_KIND.store(0, Ordering::Relaxed);
    wake_ui_event_loop();
    let host_opt = browser
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|sb| sb.0.host()));
    let Some(host) = host_opt else {
        if let Ok(mut g) = web_drag.inner.lock() {
            *g = None;
        }
        return;
    };
    let send_host = SendBrowserHost(host);
    let wd = web_drag.clone();
    post_to_cef_ui(move || {
        let Some(sess) = wd.inner.lock().ok().and_then(|mut g| g.take()) else {
            return;
        };
        let (x, y) = drop_pos.unwrap_or((sess.last_x, sess.last_y));
        if should_drop_web_drag(drop_pos.is_some(), sess.entered, sess.current_op) {
            let me = MouseEvent {
                x,
                y,
                modifiers: modifiers & !(1 << 4),
            };
            if (x, y) != (sess.last_x, sess.last_y) {
                send_host.0.drag_target_drag_over(
                    Some(&me),
                    DragOperationsMask::from(sess.allowed_ops),
                );
            }
            if debug_media_enabled() {
                eprintln!(
                    "[ixo][dnd] web drag drop ({x},{y}) op={:?}",
                    sess.current_op
                );
            }
            send_host.0.drag_target_drop(Some(&me));
            send_host
                .0
                .drag_source_ended_at(x, y, DragOperationsMask::from(sess.current_op));
            send_host.0.drag_source_system_drag_ended();
        } else {
            if debug_media_enabled() {
                eprintln!(
                    "[ixo][dnd] web drag cancel ({x},{y}) entered={} op={:?}",
                    sess.entered, sess.current_op
                );
            }
            if sess.entered {
                send_host.0.drag_target_drag_leave();
            }
            send_host.0.drag_source_ended_at(
                x,
                y,
                DragOperationsMask::from(
                    cef::sys::cef_drag_operations_mask_t::DRAG_OPERATION_NONE,
                ),
            );
            send_host.0.drag_source_system_drag_ended();
        }
    });
    #[cfg(target_os = "macos")]
    pump_cef_once();
}

wrap_render_handler! {
    struct IxoRenderHandler {
        size_slot: Arc<Mutex<(i32, i32)>>,
        frame: Arc<Mutex<FrameBuffer>>,
        frame_gen: Arc<AtomicU64>,
        web_drag: Arc<WebDragState>,
    }

    impl RenderHandler {
        fn root_screen_rect(
            &self,
            _browser: Option<&mut Browser>,
            rect: Option<&mut Rect>,
        ) -> c_int {
            if let Some(r) = rect {
                let (w, h) = self.size_slot.lock().map(|g| *g).unwrap_or((1280, 800));
                r.x = 0;
                r.y = 0;
                r.width = w.max(400);
                r.height = h.max(300);
                return 1;
            }
            0
        }

        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            if let Some(r) = rect {
                let (w, h) = self.size_slot.lock().map(|g| *g).unwrap_or((1024, 768));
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
                let (w, h) = self.size_slot.lock().map(|g| *g).unwrap_or((1024, 768));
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

        fn on_popup_show(&self, _browser: Option<&mut Browser>, show: c_int) {
            if let Ok(mut fb) = self.frame.lock() {
                if show != 0 {
                    fb.popup_visible = true;
                } else {
                    fb.clear_popup();
                }
                fb.generation = fb.generation.wrapping_add(1);
                self.frame_gen.store(fb.generation, Ordering::Release);
                notify_cef_frame_painted();
            }
        }

        fn on_popup_size(&self, _browser: Option<&mut Browser>, rect: Option<&Rect>) {
            let Some(r) = rect else {
                return;
            };
            if let Ok(mut fb) = self.frame.lock() {
                fb.popup_rect = PopupRect {
                    x: r.x,
                    y: r.y,
                    width: r.width.max(0) as u32,
                    height: r.height.max(0) as u32,
                };
                fb.generation = fb.generation.wrapping_add(1);
                self.frame_gen.store(fb.generation, Ordering::Release);
                notify_cef_frame_painted();
            }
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
                if is_zero_copy_gpu_enabled() {
                    // CEF fell back to CPU on_paint automatically (e.g. driver cannot export
                    // shared textures). Accept the frame immediately and persist Compatibility
                    // Mode without discarding frames or forcing a reload.
                    trigger_zero_copy_fallback("CEF fell back to CPU on_paint", false);
                }
                if let Ok(mut fb) = self.frame.lock() {
                    fb.accelerated = None;
                    if fb.update_from_bgra(buffer, width, height, dirty_rects) {
                        self.frame_gen.store(fb.generation, Ordering::Release);
                        #[cfg(not(target_os = "macos"))]
                        {
                            notify_cef_frame_painted();
                        }
                        #[cfg(target_os = "macos")]
                        {
                            // Avoid queuing a duplicate Message::Tick when on_paint already ran
                            // synchronously inside handle_tick() -> pump_cef_burst().
                            let in_pump = CEF_PUMP_BUSY.with(|b| b.get());
                            if !in_pump {
                                notify_cef_frame_painted();
                            } else {
                                CEF_FRAME_GEN.fetch_add(1, Ordering::Release);
                                CEF_PAINT_COUNT.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                }
            } else if type_ == PaintElementType::POPUP {
                if let Ok(mut fb) = self.frame.lock() {
                    if fb.update_popup_from_bgra(buffer, width, height) {
                        self.frame_gen.store(fb.generation, Ordering::Release);
                        #[cfg(not(target_os = "macos"))]
                        {
                            notify_cef_frame_painted();
                        }
                        #[cfg(target_os = "macos")]
                        {
                            let in_pump = CEF_PUMP_BUSY.with(|b| b.get());
                            if !in_pump {
                                notify_cef_frame_painted();
                            } else {
                                CEF_FRAME_GEN.fetch_add(1, Ordering::Release);
                                CEF_PAINT_COUNT.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                }
            }
        }

        fn on_accelerated_paint(
            &self,
            _browser: Option<&mut Browser>,
            type_: PaintElementType,
            _dirty_rects: Option<&[Rect]>,
            info: Option<&AcceleratedPaintInfo>,
        ) {
            if (type_ != PaintElementType::VIEW && type_ != PaintElementType::POPUP)
                || !is_zero_copy_gpu_enabled()
            {
                return;
            }
            let Some(info) = info else {
                return;
            };
            let w = info.extra.coded_size.width as u32;
            let h = info.extra.coded_size.height as u32;
            if w == 0 || h == 0 {
                return;
            }

            #[cfg(target_os = "linux")]
            let accel_opt: Option<AcceleratedFrame> = {
                use std::os::fd::BorrowedFd;
                let mut planes = Vec::with_capacity(info.plane_count as usize);
                let mut ok = info.plane_count > 0;
                for p in info.planes.get(..info.plane_count as usize).unwrap_or_default() {
                    if p.fd < 0 || p.stride == 0 {
                        ok = false;
                        break;
                    }
                    match unsafe { BorrowedFd::borrow_raw(p.fd) }.try_clone_to_owned() {
                        Ok(owned_fd) => planes.push(AcceleratedPlane {
                            fd: owned_fd,
                            stride: p.stride,
                            offset: p.offset,
                        }),
                        Err(err) => {
                            eprintln!("[ixo][gpu] Failed to dup DMA-BUF fd: {err}");
                            ok = false;
                            break;
                        }
                    }
                }
                if ok && !planes.is_empty() {
                    Some(AcceleratedFrame {
                        planes,
                        format: *info.format.as_ref(),
                        modifier: info.modifier,
                        width: w,
                        height: h,
                    })
                } else {
                    None
                }
            };

            #[cfg(target_os = "windows")]
            let accel_opt: Option<AcceleratedFrame> = {
                use windows::Win32::Foundation::{
                    DuplicateHandle, DUPLICATE_SAME_ACCESS, HANDLE,
                };
                use windows::Win32::System::Threading::GetCurrentProcess;
                if info.shared_texture_handle.is_null() {
                    None
                } else {
                    let mut dup = HANDLE::default();
                    let proc = unsafe { GetCurrentProcess() };
                    let res = unsafe {
                        DuplicateHandle(
                            proc,
                            HANDLE(info.shared_texture_handle as isize),
                            proc,
                            &mut dup,
                            0,
                            false,
                            DUPLICATE_SAME_ACCESS,
                        )
                    };
                    if res.is_ok() && dup.0 != 0 {
                        Some(AcceleratedFrame {
                            handle: dup.0 as usize,
                            format: *info.format.as_ref(),
                            width: w,
                            height: h,
                        })
                    } else {
                        eprintln!("[ixo][gpu] Failed to duplicate Windows shared texture handle");
                        None
                    }
                }
            };

            #[cfg(target_os = "macos")]
            let accel_opt: Option<AcceleratedFrame> = {
                if info.shared_texture_io_surface.is_null() {
                    None
                } else {
                    unsafe {
                        CFRetain(info.shared_texture_io_surface);
                    }
                    Some(AcceleratedFrame {
                        io_surface: info.shared_texture_io_surface as usize,
                        format: *info.format.as_ref(),
                        width: w,
                        height: h,
                    })
                }
            };

            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            let accel_opt: Option<AcceleratedFrame> = None;

            if let Some(accel) = accel_opt {
                if type_ == PaintElementType::VIEW {
                    static LOGGED_FIRST: AtomicBool = AtomicBool::new(false);
                    if !LOGGED_FIRST.swap(true, Ordering::Relaxed) {
                        eprintln!("[ixo][gpu] First Zero-Copy frame received from CEF ({w}x{h})");
                    }
                    if let Ok(mut fb) = self.frame.lock() {
                        fb.width = w;
                        fb.height = h;
                        fb.accelerated = Some(accel);
                        fb.generation = fb.generation.wrapping_add(1);
                        self.frame_gen.store(fb.generation, Ordering::Release);
                        notify_cef_frame_painted();
                    }
                } else if type_ == PaintElementType::POPUP {
                    if let Ok(mut fb) = self.frame.lock() {
                        fb.popup_width = w;
                        fb.popup_height = h;
                        fb.popup_bgra.clear();
                        fb.popup_bgra.shrink_to_fit();
                        fb.popup_accelerated = Some(accel);
                        fb.popup_generation = fb.popup_generation.wrapping_add(1);
                        fb.generation = fb.generation.wrapping_add(1);
                        self.frame_gen.store(fb.generation, Ordering::Release);
                        notify_cef_frame_painted();
                    }
                }
            } else if type_ == PaintElementType::VIEW {
                trigger_zero_copy_fallback(
                    "CEF emitted invalid or empty Zero-Copy GPU texture handle",
                    true,
                );
            }
        }

        fn start_dragging(
            &self,
            browser: Option<&mut Browser>,
            drag_data: Option<&mut DragData>,
            allowed_ops: DragOperationsMask,
            x: c_int,
            y: c_int,
        ) -> c_int {
            let Some(dd) = drag_data else {
                return 0;
            };
            let Some(cloned) = ImplDragData::clone(dd) else {
                return 0;
            };
            cloned.reset_file_contents();
            let allowed = *allowed_ops.as_ref();
            let preview = extract_web_drag_preview(dd);
            if debug_media_enabled() {
                eprintln!("[ixo][dnd] start_dragging ({x},{y}) allowed_ops={allowed:?}");
            }
            if let Ok(mut guard) = self.web_drag.inner.lock() {
                *guard = Some(WebDragSession {
                    drag_data: SendDragData(cloned),
                    allowed_ops: allowed,
                    current_op: cef::sys::cef_drag_operations_mask_t::DRAG_OPERATION_NONE,
                    entered: false,
                    last_x: x,
                    last_y: y,
                });
            } else {
                return 0;
            }
            self.web_drag.active.store(true, Ordering::Release);
            let _ = self.web_drag.tx.send(EngineEvent::WebDragStarted(preview));
            WEB_CURSOR_KIND.store(5, Ordering::Relaxed);
            wake_ui_event_loop();
            if let Some(host) = browser.and_then(|b| b.host()) {
                let send_host = SendBrowserHost(host);
                let wd = self.web_drag.clone();
                post_to_cef_ui(move || {
                    let enter_info = wd.inner.lock().ok().and_then(|mut guard| {
                        let sess = guard.as_mut()?;
                        if sess.entered {
                            return None;
                        }
                        let data = ImplDragData::clone(&sess.drag_data.0)?;
                        data.reset_file_contents();
                        sess.entered = true;
                        Some((data, sess.last_x, sess.last_y, sess.allowed_ops))
                    });
                    if let Some((mut data, lx, ly, allowed)) = enter_info {
                        let me = MouseEvent {
                            x: lx,
                            y: ly,
                            modifiers: 1 << 4,
                        };
                        let ops = DragOperationsMask::from(allowed);
                        send_host
                            .0
                            .drag_target_drag_enter(Some(&mut data), Some(&me), ops);
                        send_host.0.drag_target_drag_over(Some(&me), ops);
                    }
                });
            }
            1
        }

        fn update_drag_cursor(
            &self,
            _browser: Option<&mut Browser>,
            operation: DragOperationsMask,
        ) {
            let op = *operation.as_ref();
            if let Ok(mut guard) = self.web_drag.inner.lock() {
                if let Some(ref mut sess) = *guard {
                    sess.current_op = op;
                }
            }
            if self.web_drag.active.load(Ordering::Relaxed) {
                let code = drag_op_to_cursor_code(op);
                if WEB_CURSOR_KIND.swap(code, Ordering::Relaxed) != code {
                    wake_ui_event_loop();
                }
            }
        }
    }
}

wrap_life_span_handler! {
    struct IxoLifeSpanHandler {
        tab_id: u64,
        browser_slot: Arc<Mutex<Option<SendBrowser>>>,
        closed: Arc<AtomicBool>,
        tx: EngineEventSender,
        is_popup: bool,
        pending_popups: Arc<Mutex<HashMap<c_int, u64>>>,
    }

    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(b) = browser {
                let cloned = b.clone();
                let already_closed = if let Ok(mut slot) = self.browser_slot.lock() {
                    if self.closed.load(Ordering::SeqCst) {
                        true
                    } else {
                        *slot = Some(SendBrowser(cloned.clone()));
                        false
                    }
                } else {
                    self.closed.load(Ordering::SeqCst)
                };
                if already_closed {
                    if let Some(host) = cloned.host() {
                        host.close_dev_tools();
                        host.close_browser(1);
                    }
                    return;
                }
                if let Some(host) = cloned.host() {
                    host.was_resized();
                }
                if !INITIAL_PERMS_SYNCED.swap(true, Ordering::AcqRel) {
                    let port = cdp_port();
                    let _ = std::thread::Builder::new()
                        .name("ixo-perm-sync".to_string())
                        .spawn(move || cdp_mem::sync_all_saved_permissions(port));
                    cdp_mem::start_sw_notification_interceptor(port, show_desktop_notification);
                }
            }
        }

        fn on_before_popup(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            popup_id: c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            user_gesture: c_int,
            _popup_features: Option<&PopupFeatures>,
            window_info: Option<&mut WindowInfo>,
            client: Option<&mut Option<Client>>,
            settings: Option<&mut BrowserSettings>,
            extra_info: Option<&mut Option<cef::DictionaryValue>>,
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
                    if shield_on {
                        let c = crate::filter::record_blocked_for_tab(self.tab_id);
                        let _ = self.tx.send(EngineEvent::AdBlocked { tab_id: self.tab_id, count: c });
                        return 1;
                    }
                    return 0;
                }
                if let Some((raw_scheme, _)) = s.split_once(':') {
                    let scheme = raw_scheme.trim().to_ascii_lowercase();
                    if !scheme.is_empty()
                        && scheme
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
                        && !is_internal_or_web_scheme(&scheme)
                    {
                        let _ = self.tx.send(EngineEvent::ConfirmExternalProtocol {
                            scheme,
                            url: s,
                            origin: if page_host.is_empty() {
                                "This website".to_string()
                            } else {
                                page_host
                            },
                        });
                        return 1;
                    }
                }
                if crate::filter::should_block_request(&s, Some(&page_host)) {
                    let c = crate::filter::record_blocked_for_tab(self.tab_id);
                    let _ = self.tx.send(EngineEvent::AdBlocked { tab_id: self.tab_id, count: c });
                    return 1;
                }
                if shield_on {
                    let target_host = crate::filter::extract_host_lower(&s).unwrap_or_default();
                    let same_site = !page_host.is_empty()
                        && (target_host == page_host
                            || target_host.ends_with(&format!(".{}", page_host))
                            || page_host.ends_with(&format!(".{}", target_host)));
                    if user_gesture == 0 && !same_site {
                        let c = crate::filter::record_blocked_for_tab(self.tab_id);
                        let _ = self.tx.send(EngineEvent::AdBlocked { tab_id: self.tab_id, count: c });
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
                        let c = crate::filter::record_blocked_for_tab(self.tab_id);
                        let _ = self.tx.send(EngineEvent::AdBlocked { tab_id: self.tab_id, count: c });
                        return 1;
                    }
                }
                // Sign-in popups (Google, Colab, GitHub, Microsoft...) report back to the page
                // that opened them through `window.opener`. Reopening their URL in a fresh tab
                // cut that link, so the sign-in finished but the page never heard ("credential
                // propagation was unsuccessful" in Colab). Let Chromium create those popups and
                // show them as Ixo tabs, which keeps the opener.
                if wants_native_popup(target_disposition, &page_host, &s) {
                    if let (Some(wi), Some(cl), Some(st)) = (window_info, client, settings) {
                        let tab_id = NEXT_POPUP_TAB_ID.fetch_add(1, Ordering::Relaxed);
                        let (w, h) = last_viewport_size();
                        let parts = CefTabHandle::build(tab_id, w, h, self.tx.clone_inner(), true);
                        *wi = parts.window_info;
                        *st = parts.settings;
                        *cl = Some(parts.client);
                        if let Some(ei) = extra_info {
                            *ei = parts.extra_info;
                        }
                        if let Ok(mut pending) = self.pending_popups.lock() {
                            pending.insert(popup_id, tab_id);
                        }
                        if let Ok(mut map) = popup_handles().lock() {
                            map.insert(tab_id, parts.handle);
                        }
                        let _ = self.tx.send(EngineEvent::PopupOpened {
                            tab_id,
                            opener_tab_id: self.tab_id,
                            url: s,
                        });
                        return 0;
                    }
                }
                if target_disposition == WindowOpenDisposition::NEW_WINDOW && user_gesture != 0 {
                    let _ = self.tx.send(EngineEvent::OpenInGlance(s));
                    return 1;
                }
                let _ = self.tx.send(EngineEvent::OpenUrlInNewTab(s));
                return 1;
            }
            1
        }

        fn on_before_popup_aborted(&self, _browser: Option<&mut Browser>, popup_id: c_int) {
            let aborted_tab_id = self
                .pending_popups
                .lock()
                .ok()
                .and_then(|mut map| map.remove(&popup_id));
            if let Some(tid) = aborted_tab_id {
                if let Ok(mut map) = popup_handles().lock() {
                    map.remove(&tid);
                }
                unregister_tab_renderer_pid(tid);
            }
        }

        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            screen_share::stop_tab_screen_shares(self.tab_id);
            capture_idle::set_tab_capturing(self.tab_id, false);
            unregister_tab_renderer_pid(self.tab_id);
            cancel_pending_permissions_for_tab(self.tab_id);
            let orphaned_popups: Vec<u64> = self
                .pending_popups
                .lock()
                .map(|mut pending| pending.drain().map(|(_, tid)| tid).collect())
                .unwrap_or_default();
            if !orphaned_popups.is_empty() {
                let handles: Vec<CefTabHandle> = popup_handles()
                    .lock()
                    .map(|mut map| {
                        orphaned_popups
                            .iter()
                            .filter_map(|tid| map.remove(tid))
                            .collect()
                    })
                    .unwrap_or_default();
                for h in handles {
                    h.close_now();
                }
            }
            // Ixo empties the slot before it closes a browser itself, so a browser that is
            // still in its slot here was closed by the page (`window.close()`).
            let closed_by_page = self
                .browser_slot
                .lock()
                .map(|mut slot| slot.take().is_some())
                .unwrap_or(false);
            if closed_by_page && self.is_popup {
                let _ = self.tx.send(EngineEvent::PageClosedTab { tab_id: self.tab_id });
            }
        }
    }
}

wrap_string_visitor! {
    struct IconSourceVisitor {
        tab_id: u64,
        page_url: String,
        tx: EngineEventSender,
    }

    impl CefStringVisitor {
        fn visit(&self, string: Option<&CefString>) {
            let Some(source) = string else {
                return;
            };
            if let Some(icon_url) = page_icon::pick_icon_href(&source.to_string(), &self.page_url) {
                let _ = self.tx.send(EngineEvent::FaviconChanged {
                    tab_id: self.tab_id,
                    icon_url,
                });
            }
        }
    }
}

wrap_load_handler! {
    struct IxoLoadHandler {
        tab_id: u64,
        main_loading: Arc<AtomicBool>,
        tx: EngineEventSender,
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
            let _ = self.tx.send(EngineEvent::NavStateChanged {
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
            if let Some(f) = frame {
                if f.is_main() != 0 {
                    screen_share::stop_tab_screen_shares(self.tab_id);
                    let _ = self.tx.send(EngineEvent::AudioState {
                        tab_id: self.tab_id,
                        playing: false,
                    });
                    self.main_loading.store(true, Ordering::Relaxed);
                    let _ = self.tx.send(EngineEvent::LoadCleared {
                        tab_id: self.tab_id,
                    });
                    let can_back = browser.as_ref().map(|b| b.can_go_back() != 0).unwrap_or(false);
                    let can_fwd = browser.as_ref().map(|b| b.can_go_forward() != 0).unwrap_or(false);
                    let _ = self.tx.send(EngineEvent::NavStateChanged {
                        tab_id: self.tab_id,
                        is_loading: true,
                        can_go_back: can_back,
                        can_go_forward: can_fwd,
                    });
                    // Capture original console.log before page scripts can override it, then
                    // inject the Notification/ServiceWorker/Permissions bridge early.
                    let empty = CefString::from("");
                    let cap_js = CefString::from(
                        "if(!window.__ixoLog&&typeof console!=='undefined'&&typeof console.log==='function'){window.__ixoLog=console.log.bind(console);}",
                    );
                    f.execute_java_script(Some(&cap_js), Some(&empty), 0);
                    #[cfg(target_os = "linux")]
                    {
                        let clip_js = CefString::from(CLIPBOARD_WRITE_BRIDGE_JS);
                        f.execute_java_script(Some(&clip_js), Some(&empty), 0);
                    }
                    let url = CefString::from(&f.url()).to_string();
                    if let Some(host) = crate::filter::extract_host_lower(&url) {
                        let js_str = build_notification_bridge_js(&host);
                        let js = CefString::from(js_str.as_str());
                        f.execute_java_script(Some(&js), Some(&empty), 0);
                    }
                    for ext_js in crate::browser::extensions::build_injection_scripts_for_url(
                        &url,
                        "document_start",
                    ) {
                        let js = CefString::from(ext_js.as_str());
                        f.execute_java_script(Some(&js), Some(&empty), 0);
                    }
                }
            }
        }

        fn on_load_error(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error_code: cef::Errorcode,
            error_text: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            if frame.map(|f| f.is_main() != 0).unwrap_or(false) {
                self.main_loading.store(false, Ordering::Relaxed);
                let can_back = browser.as_ref().map(|b| b.can_go_back() != 0).unwrap_or(false);
                let can_fwd = browser.as_ref().map(|b| b.can_go_forward() != 0).unwrap_or(false);
                let _ = self.tx.send(EngineEvent::NavStateChanged {
                    tab_id: self.tab_id,
                    is_loading: false,
                    can_go_back: can_back,
                    can_go_forward: can_fwd,
                });
                if error_code == cef::Errorcode::ABORTED {
                    return;
                }
                let url = failed_url
                    .map(|u| u.to_string())
                    .unwrap_or_default();
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    return;
                }
                let err_text = error_text
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                let (code, detail) = describe_load_error(error_code.get_raw(), &err_text);
                let _ = self.tx.send(EngineEvent::LoadError {
                    tab_id: self.tab_id,
                    url,
                    code,
                    detail,
                    is_crash: false,
                });
            }
        }

        fn on_load_end(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            http_status_code: c_int,
        ) {
            let Some(f) = frame else { return; };
            let frame_url = CefString::from(&f.url()).to_string();
            let is_http_frame =
                frame_url.starts_with("http://") || frame_url.starts_with("https://");
            #[cfg(target_os = "linux")]
            {
                let empty = CefString::from("");
                let clip_js = CefString::from(CLIPBOARD_WRITE_BRIDGE_JS);
                f.execute_java_script(Some(&clip_js), Some(&empty), 0);
            }
            if is_http_frame && !crate::storage::is_private_mode() {
                let empty = CefString::from("");
                let pw_js = CefString::from(PASSWORD_CAPTURE_JS);
                f.execute_java_script(Some(&pw_js), Some(&empty), 0);
            }
            if f.is_main() == 0 {
                return;
            }
            self.main_loading.store(false, Ordering::Relaxed);
            if is_http_frame && http_status_code > 0 {
                let _ = self.tx.send(EngineEvent::LoadCleared {
                    tab_id: self.tab_id,
                });
            }
            let can_back = browser.as_ref().map(|b| b.can_go_back() != 0).unwrap_or(false);
            let can_fwd = browser.as_ref().map(|b| b.can_go_forward() != 0).unwrap_or(false);
            let _ = self.tx.send(EngineEvent::NavStateChanged {
                tab_id: self.tab_id,
                is_loading: false,
                can_go_back: can_back,
                can_go_forward: can_fwd,
            });
            let url = CefString::from(&f.url()).to_string();
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return;
            }
            // Skip full-page HTML serialization when the host already has a valid cached
            // favicon on disk (Chromium's `on_favicon_urlchange` still reports icon URLs).
            if crate::ui::favicon_cache::cached_favicon_path(&url).is_none() {
                let mut icon_visitor =
                    IconSourceVisitor::new(self.tab_id, url.clone(), self.tx.clone());
                f.source(Some(&mut icon_visitor));
            }
            let observer_js = CefString::from(
                r#"(function(){
                    if (!window.__ixoAudioHooked) {
                        window.__ixoAudioHooked = true;
                        let lastAudio = false;
                        const activeMedia = new Set();
                        let pruneTimer = 0;
                        function syncPruneTimer() {
                            if (activeMedia.size > 0) {
                                if (!pruneTimer) {
                                    pruneTimer = setInterval(emitAudio, 4000);
                                }
                            } else if (pruneTimer) {
                                clearInterval(pruneTimer);
                                pruneTimer = 0;
                            }
                        }
                        function emitAudio() {
                            let playing = false;
                            for (const m of activeMedia) {
                                if (!m.isConnected || m.paused || m.ended || m.muted || m.volume === 0) {
                                    activeMedia.delete(m);
                                    continue;
                                }
                                if (m.readyState >= 2) {
                                    playing = true;
                                }
                            }
                            syncPruneTimer();
                            if (playing !== lastAudio) {
                                lastAudio = playing;
                                (window.__ixoLog || console.log)('__IXO_AUDIO__:' + (playing ? '1' : '0'));
                            }
                        }
                        function ensureMediaArtwork(el) {
                            try {
                                if (!('mediaSession' in navigator) || typeof MediaMetadata !== 'function') return;
                                const cur = navigator.mediaSession.metadata;
                                if (cur && cur.artwork && cur.artwork.length > 0) return;
                                let art = '';
                                if (el && el.tagName === 'VIDEO' && el.poster) art = el.poster;
                                if (!art) {
                                    const og = document.querySelector('meta[property="og:image"],meta[name="twitter:image"]');
                                    if (og && og.content) art = og.content;
                                }
                                if (!art) {
                                    const ico = document.querySelector('link[rel*="icon"]');
                                    if (ico && ico.href) art = ico.href;
                                }
                                if (!art && location.origin && location.origin !== 'null') {
                                    art = location.origin + '/favicon.ico';
                                }
                                if (!art) return;
                                const abs = new URL(art, location.href).href;
                                navigator.mediaSession.metadata = new MediaMetadata({
                                    title: (cur && cur.title) || document.title || location.hostname || 'Ixo',
                                    artist: (cur && cur.artist) || location.hostname || 'Ixo',
                                    album: (cur && cur.album) || '',
                                    artwork: [{ src: abs }],
                                });
                            } catch (_) {}
                        }
                        function onMediaEvent(e) {
                            const t = e && e.target;
                            if (t && (t.tagName === 'AUDIO' || t.tagName === 'VIDEO')) {
                                if (t.isConnected && !t.paused && !t.ended && !t.muted && t.volume > 0) {
                                    activeMedia.add(t);
                                    ensureMediaArtwork(t);
                                } else {
                                    activeMedia.delete(t);
                                }
                            }
                            emitAudio();
                        }
                        for (const ev of ['play', 'playing', 'pause', 'ended', 'emptied', 'abort', 'suspend', 'volumechange']) {
                            document.addEventListener(ev, onMediaEvent, { capture: true, passive: true });
                        }
                        document.addEventListener('visibilitychange', emitAudio, { passive: true });
                        window.addEventListener('pagehide', function() {
                            activeMedia.clear();
                            syncPruneTimer();
                            if (lastAudio) {
                                lastAudio = false;
                                (window.__ixoLog || console.log)('__IXO_AUDIO__:0');
                            }
                        }, { passive: true });
                        for (const m of document.querySelectorAll('audio,video')) {
                            if (!m.paused && !m.ended && !m.muted && m.volume > 0) activeMedia.add(m);
                        }
                        emitAudio();
                    }
                    if (!window.__ixoGlanceHooked) {
                        window.__ixoGlanceHooked = true;
                        document.addEventListener('click', function(e) {
                            if (!e.shiftKey || e.button !== 0 || e.ctrlKey || e.metaKey || e.altKey) return;
                            var el = e.target;
                            while (el && el.tagName !== 'A') el = el.parentElement;
                            if (!el || !el.href) return;
                            var href = el.href;
                            if (href.startsWith('http://') || href.startsWith('https://')) {
                                e.preventDefault();
                                e.stopImmediatePropagation();
                                (window.__ixoLog || console.log)('__IXO_GLANCE__:' + href);
                            }
                        }, true);
                    }
                })();"#,
            );
            let empty = CefString::from("");
            f.execute_java_script(Some(&observer_js), Some(&empty), 0);
            // Two-finger horizontal swipe on a trackpad goes back/forward, like other browsers.
            let swipe_js = CefString::from(swipe_nav_js(can_back, can_fwd).as_str());
            f.execute_java_script(Some(&swipe_js), Some(&empty), 0);
            // Do NOT inject ::-webkit-scrollbar CSS: Blink's CustomScrollbar::IsOverlayScrollbar()
            // always returns false, which disables true floating overlay scrollbars.
            for ext_js in crate::browser::extensions::build_injection_scripts_for_url(
                &url,
                "document_end",
            ) {
                let js = CefString::from(ext_js.as_str());
                f.execute_java_script(Some(&js), Some(&empty), 0);
            }
            if let Some(host) = crate::filter::extract_host_lower(&url) {
                let notif_js_str = build_notification_bridge_js(&host);
                let notif_js = CefString::from(notif_js_str.as_str());
                f.execute_java_script(Some(&notif_js), Some(&empty), 0);

                let pwa_js = CefString::from(PWA_DETECT_JS);
                f.execute_java_script(Some(&pwa_js), Some(&empty), 0);

                if crate::filter::is_global_shield_enabled()
                    && crate::filter::is_shield_enabled_for_host(&host)
                {
                    let css_js = CefString::from(crate::filter::COSMETIC_AD_HIDE_JS);
                    f.execute_java_script(Some(&css_js), Some(&empty), 0);
                }
            }
            match WEBSITE_COLOR_SCHEME.load(Ordering::Relaxed) {
                1 => {
                    let cs_js = CefString::from(color_scheme_js("light"));
                    f.execute_java_script(Some(&cs_js), Some(&empty), 0);
                }
                2 => {
                    let cs_js = CefString::from(color_scheme_js("dark"));
                    f.execute_java_script(Some(&cs_js), Some(&empty), 0);
                }
                _ => {}
            }
        }
    }
}

const PWA_DETECT_JS: &str = r#"(function(){
try{
if(location.protocol!=='http:'&&location.protocol!=='https:')return;
var link=document.querySelector('link[rel~="manifest" i]');
if(!link||!link.href)return;
var mUrl=new URL(link.href,location.href).href;
if(window.__ixoPwaScanned===mUrl)return;
window.__ixoPwaScanned=mUrl;
fetch(mUrl,{credentials:'include'}).then(function(r){
if(!r||!r.ok)return null;
return r.json();
}).then(function(m){
if(!m||typeof m!=='object')return;
var name=String(m.short_name||m.name||'').trim();
if(!name)return;
var disp=String(m.display||'').toLowerCase();
var hasIcons=Array.isArray(m.icons)&&m.icons.length>0;
var appDisplay=(disp==='standalone'||disp==='minimal-ui'||disp==='fullscreen'||disp==='window-controls-overlay');
if(!appDisplay&&!hasIcons)return;
var startUrl=new URL(m.start_url||location.href,mUrl).href;
if(new URL(startUrl).origin!==location.origin)return;
var scopeUrl=new URL(m.scope||'.',mUrl).href;
var iconUrl=null;
if(hasIcons){
var bestScore=-1;
for(var i=0;i<m.icons.length;i++){
var ic=m.icons[i];
if(!ic||!ic.src)continue;
var src='';
try{src=new URL(ic.src,mUrl).href;}catch(_){continue;}
var sizes=String(ic.sizes||'');
var type=String(ic.type||'').toLowerCase();
var maxSz=0;
var mSz=sizes.match(/\d+/g);
if(mSz){for(var j=0;j<mSz.length;j++){var n=parseInt(mSz[j],10);if(n>maxSz)maxSz=n;}}
var score=0;
if(maxSz>=128&&maxSz<=512)score+=1000+maxSz;
else if(maxSz>512)score+=800;
else if(maxSz>0)score+=maxSz;
else if(sizes.toLowerCase()==='any')score+=900;
if(type.indexOf('png')>=0||src.toLowerCase().indexOf('.png')>=0)score+=200;
else if(type.indexOf('webp')>=0)score+=150;
else if(type.indexOf('svg')>=0||src.toLowerCase().indexOf('.svg')>=0)score+=120;
if(score>bestScore){bestScore=score;iconUrl=src;}
}
}
var log=window.__ixoLog||(typeof console!=='undefined'&&console.log?console.log.bind(console):null);
if(log){
log('__IXO_PWA_MANIFEST__:'+JSON.stringify({
manifest_url:mUrl,
start_url:startUrl,
name:name,
scope:scopeUrl,
icon_url:iconUrl,
theme_color:typeof m.theme_color==='string'?m.theme_color:null,
auto_prompt:Boolean(appDisplay&&hasIcons)
}));
}
}).catch(function(){});
}catch(_){}
})();"#;

fn request_origin_header(req: &Request) -> Option<String> {
    let origin = CefString::from(&req.header_by_name(Some(&CefString::from("Origin")))).to_string();
    let trimmed = origin.trim();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        Some(trimmed.to_string())
    } else {
        None
    }
}

// Local zero-network surrogate resource handler used for YouTube anti-adblock bait/telemetry
// endpoints (200 OK) and internal Service Worker notification beacons (204 No Content).
wrap_resource_handler! {
    struct SurrogateResourceHandler {
        status: c_int,
        status_text: &'static str,
        mime: &'static str,
        body: &'static [u8],
        allow_origin: Option<String>,
        offset: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl ResourceHandler {
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle_request: Option<&mut c_int>,
            _callback: Option<&mut Callback>,
        ) -> c_int {
            if let Some(hr) = handle_request {
                *hr = 1;
            }
            1
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            if let Some(resp) = response {
                resp.set_status(self.status);
                resp.set_status_text(Some(&CefString::from(self.status_text)));
                resp.set_mime_type(Some(&CefString::from(self.mime)));
                if let Some(ref origin) = self.allow_origin {
                    resp.set_header_by_name(
                        Some(&CefString::from("Access-Control-Allow-Origin")),
                        Some(&CefString::from(origin.as_str())),
                        1,
                    );
                    resp.set_header_by_name(
                        Some(&CefString::from("Access-Control-Allow-Credentials")),
                        Some(&CefString::from("true")),
                        1,
                    );
                    resp.set_header_by_name(
                        Some(&CefString::from("Vary")),
                        Some(&CefString::from("Origin")),
                        1,
                    );
                } else {
                    resp.set_header_by_name(
                        Some(&CefString::from("Access-Control-Allow-Origin")),
                        Some(&CefString::from("*")),
                        1,
                    );
                }
                resp.set_header_by_name(
                    Some(&CefString::from("Cache-Control")),
                    Some(&CefString::from("no-store")),
                    1,
                );
            }
            if let Some(len) = response_length {
                *len = self.body.len() as i64;
            }
        }

        #[allow(clippy::not_unsafe_ptr_arg_deref)]
        fn read(
            &self,
            data_out: *mut u8,
            bytes_to_read: c_int,
            bytes_read: Option<&mut c_int>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> c_int {
            let Some(out_read) = bytes_read else {
                return 0;
            };
            if bytes_to_read <= 0 || data_out.is_null() {
                *out_read = 0;
                return 0;
            }
            let pos = self.offset.load(Ordering::Acquire);
            if pos >= self.body.len() {
                *out_read = 0;
                return 0;
            }
            let avail = self.body.len() - pos;
            let n = avail.min(bytes_to_read as usize);
            unsafe {
                std::ptr::copy_nonoverlapping(self.body.as_ptr().add(pos), data_out, n);
            }
            self.offset.store(pos + n, Ordering::Release);
            *out_read = n as c_int;
            1
        }
    }
}

wrap_resource_request_handler! {
    struct IxoResourceRequestHandler {
        tab_id: u64,
        tx: EngineEventSender,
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
            let page_url = browser
                .and_then(|b| b.main_frame())
                .map(|f| CefString::from(&f.url()).to_string())
                .unwrap_or_default();
            let rtype = cef_resource_type_str(req.resource_type());
            // Serve local `200 OK` surrogates in `resource_handler()` for YouTube anti-adblock
            // bait/telemetry URLs instead of returning `CANCEL` (`ERR_BLOCKED_BY_CLIENT`).
            if crate::filter::youtube_stealth_surrogate(&req_url, &page_url, rtype).is_some() {
                let c = crate::filter::record_blocked_for_tab(self.tab_id);
                let _ = self.tx.send(EngineEvent::AdBlocked { tab_id: self.tab_id, count: c });
                return ReturnValue::CONTINUE;
            }
            if crate::filter::should_block_request_typed(&req_url, &page_url, rtype) {
                let c = crate::filter::record_blocked_for_tab(self.tab_id);
                let _ = self.tx.send(EngineEvent::AdBlocked { tab_id: self.tab_id, count: c });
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

        fn resource_handler(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let req = request?;
            let req_url = CefString::from(&req.url()).to_string();
            let page_url = browser
                .and_then(|b| b.main_frame())
                .map(|f| CefString::from(&f.url()).to_string())
                .unwrap_or_default();
            let rtype = cef_resource_type_str(req.resource_type());
            let surr = crate::filter::youtube_stealth_surrogate(&req_url, &page_url, rtype)?;
            let origin = request_origin_header(req);
            Some(SurrogateResourceHandler::new(
                200,
                "OK",
                surr.mime,
                surr.body,
                origin,
                Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            ))
        }
    }
}

fn cef_resource_type_str(rt: ResourceType) -> &'static str {
    if rt == ResourceType::MAIN_FRAME {
        "main_frame"
    } else if rt == ResourceType::SUB_FRAME {
        "sub_frame"
    } else if rt == ResourceType::STYLESHEET {
        "stylesheet"
    } else if rt == ResourceType::SCRIPT {
        "script"
    } else if rt == ResourceType::IMAGE {
        "image"
    } else if rt == ResourceType::FONT_RESOURCE {
        "font"
    } else if rt == ResourceType::MEDIA {
        "media"
    } else if rt == ResourceType::XHR {
        "xmlhttprequest"
    } else {
        "other"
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
            | "ixo"
            | "ws"
            | "wss"
    )
}

wrap_request_handler! {
    struct IxoRequestHandler {
        tab_id: u64,
        resource_handler: ResourceRequestHandler,
        tx: EngineEventSender,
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
            if let Some(kind) = crate::filter::threats::check_url(&url) {
                let is_main = frame.as_ref().map(|f| f.is_main() != 0).unwrap_or(true);
                if is_main {
                    let _ = self.tx.send(EngineEvent::DangerousSiteBlocked {
                        tab_id: self.tab_id,
                        url: url.clone(),
                        host: crate::filter::threats::host_of(&url).unwrap_or_default(),
                        kind: kind.as_str(),
                    });
                }
                return 1;
            }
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
                    let _ = self.tx.send(EngineEvent::ConfirmExternalProtocol {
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

        fn on_render_process_terminated(
            &self,
            browser: Option<&mut Browser>,
            status: TerminationStatus,
            error_code: c_int,
            error_string: Option<&CefString>,
        ) {
            let url = browser
                .and_then(|b| b.main_frame())
                .map(|f| CefString::from(&f.url()).to_string())
                .unwrap_or_default();
            let extra = error_string.map(|s| s.to_string()).unwrap_or_default();
            let (code, detail) = describe_termination_status(status, error_code, &extra);
            eprintln!(
                "[ixo][renderer] tab {} terminated: {} ({}) url={}",
                self.tab_id, code, detail, url
            );
            let _ = self.tx.send(EngineEvent::LoadError {
                tab_id: self.tab_id,
                url,
                code,
                detail,
                is_crash: true,
            });
        }
    }
}

fn describe_load_error(raw_code: i32, error_text: &str) -> (String, String) {
    let trimmed = error_text.trim();
    let code = if trimmed.is_empty() {
        format!("ERR_CODE_{raw_code}")
    } else {
        trimmed.to_string()
    };
    let detail = match code.as_str() {
        "ERR_NAME_NOT_RESOLVED" => {
            "The server's DNS address could not be found. Check the domain or your DNS/DoH settings."
        }
        "ERR_INTERNET_DISCONNECTED" => {
            "No internet connection detected. Check your network and try again."
        }
        "ERR_CONNECTION_TIMED_OUT" | "ERR_TIMED_OUT" | "ERR_DNS_TIMED_OUT" => {
            "The site took too long to respond. The server may be down or blocked by your network."
        }
        "ERR_CONNECTION_REFUSED" => {
            "The server actively refused the connection."
        }
        "ERR_CONNECTION_RESET" | "ERR_CONNECTION_CLOSED" | "ERR_EMPTY_RESPONSE" => {
            "The connection was reset or closed unexpectedly before the page could load."
        }
        "ERR_BLOCKED_BY_CLIENT" => {
            "This request was blocked by Ixo Shield or a browser extension."
        }
        c if c.starts_with("ERR_CERT_") || c.starts_with("ERR_SSL_") => {
            "A secure HTTPS connection could not be established (certificate or TLS error)."
        }
        _ => "Chromium could not load this page.",
    };
    (code, detail.to_string())
}

fn describe_termination_status(
    status: TerminationStatus,
    error_code: i32,
    extra: &str,
) -> (String, String) {
    let (code, base) = if status == TerminationStatus::PROCESS_OOM {
        (
            "RESULT_CODE_OOM",
            "This tab ran out of memory and its renderer process was terminated.",
        )
    } else if status == TerminationStatus::EVICTED_FOR_MEMORY {
        (
            "TS_EVICTED_FOR_MEMORY",
            "This tab's renderer process was evicted to reclaim memory.",
        )
    } else if status == TerminationStatus::PROCESS_WAS_KILLED {
        (
            "TS_PROCESS_WAS_KILLED",
            "This tab's renderer process was killed externally.",
        )
    } else if status == TerminationStatus::LAUNCH_FAILED {
        (
            "TS_LAUNCH_FAILED",
            "Failed to launch the renderer process for this tab.",
        )
    } else if status == TerminationStatus::INTEGRITY_FAILURE {
        (
            "TS_INTEGRITY_FAILURE",
            "The renderer process failed an OS code-integrity check.",
        )
    } else if status == TerminationStatus::PROCESS_CRASHED {
        (
            "TS_PROCESS_CRASHED",
            "This tab's renderer process crashed unexpectedly.",
        )
    } else {
        (
            "TS_ABNORMAL_TERMINATION",
            "This tab's renderer process exited abnormally.",
        )
    };
    let trimmed = extra.trim();
    let detail = if !trimmed.is_empty() {
        format!("{base} ({trimmed}, exit={error_code})")
    } else if error_code != 0 {
        format!("{base} (exit={error_code})")
    } else {
        base.to_string()
    };
    (code.to_string(), detail)
}

fn cef_permission_bits_to_kind(bits: u32) -> Option<SitePermissionKind> {
    use cef::sys::cef_permission_request_types_t as P;
    const NOTIFICATIONS: u32 = P::CEF_PERMISSION_TYPE_NOTIFICATIONS as u32;
    const GEOLOCATION: u32 = P::CEF_PERMISSION_TYPE_GEOLOCATION as u32;
    const MIC_STREAM: u32 = P::CEF_PERMISSION_TYPE_MIC_STREAM as u32;
    const CAMERA_STREAM: u32 = (P::CEF_PERMISSION_TYPE_CAMERA_STREAM as u32)
        | (P::CEF_PERMISSION_TYPE_CAMERA_PAN_TILT_ZOOM as u32);
    const CLIPBOARD: u32 = P::CEF_PERMISSION_TYPE_CLIPBOARD as u32;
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

enum PendingCefPermission {
    Media(MediaAccessCallback, u32),
    Prompt(PermissionPromptCallback),
}

struct SendPendingPerm {
    tab_id: u64,
    cef_prompt_id: Option<u64>,
    perm: PendingCefPermission,
}
unsafe impl Send for SendPendingPerm {}

struct SendFileDialogCallback(FileDialogCallback);
unsafe impl Send for SendFileDialogCallback {}

struct SendBrowserHost(BrowserHost);
unsafe impl Send for SendBrowserHost {}

static NEXT_PERM_PROMPT_ID: AtomicU64 = AtomicU64::new(1);
static PENDING_PERMS: OnceLock<Mutex<std::collections::HashMap<u64, SendPendingPerm>>> =
    OnceLock::new();

fn pending_perms_map() -> &'static Mutex<std::collections::HashMap<u64, SendPendingPerm>> {
    PENDING_PERMS.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

fn finish_pending_perm(entry: SendPendingPerm, allow: bool) {
    post_to_cef_ui(move || match entry.perm {
        PendingCefPermission::Media(cb, mask) => {
            if allow {
                cb.cont(mask);
            } else {
                cb.cancel();
            }
        }
        PendingCefPermission::Prompt(cb) => {
            cb.cont(if allow {
                PermissionRequestResult::ACCEPT
            } else {
                PermissionRequestResult::DENY
            });
        }
    });
}

pub fn respond_site_permission(prompt_id: u64, allow: bool) {
    let entry = pending_perms_map()
        .lock()
        .ok()
        .and_then(|mut m| m.remove(&prompt_id));
    if debug_media_enabled() {
        eprintln!(
            "[ixo][perm] respond_site_permission prompt_id={prompt_id} allow={allow} found={}",
            entry.is_some()
        );
    }
    if let Some(entry) = entry {
        finish_pending_perm(entry, allow);
    }
}

/// Cancels and removes all pending CEF permission callbacks owned by `tab_id` so closing
/// or hibernating a tab never leaks `MediaAccessCallback` / `PermissionPromptCallback` refs.
pub fn cancel_pending_permissions_for_tab(tab_id: u64) {
    let Some(map) = PENDING_PERMS.get() else {
        return;
    };
    let evicted: Vec<SendPendingPerm> = match map.lock() {
        Ok(mut m) => {
            let keys: Vec<u64> = m
                .iter()
                .filter(|(_, e)| e.tab_id == tab_id)
                .map(|(&k, _)| k)
                .collect();
            keys.into_iter().filter_map(|k| m.remove(&k)).collect()
        }
        Err(_) => return,
    };
    for entry in evicted {
        finish_pending_perm(entry, false);
    }
}

wrap_permission_handler! {
    struct IxoPermissionHandler {
        tab_id: u64,
        tx: EngineEventSender,
    }

    impl PermissionHandler {
        fn on_request_media_access_permission(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut MediaAccessCallback>,
        ) -> c_int {
            let Some(cb) = callback else { return 1; };
            let origin = requesting_origin.map(|s| s.to_string()).unwrap_or_default();
            if debug_media_enabled() {
                eprintln!(
                    "[ixo][media] on_request_media_access_permission origin={origin} mask={requested_permissions}"
                );
            }
            let Some(host) = crate::filter::extract_host_lower(&origin) else {
                cb.cancel();
                return 1;
            };
            let prefs = SitePrefsStore::load();
            let mut allowed: u32 = 0;
            let mut needs_ask = false;
            if requested_permissions & 1 != 0 {
                match prefs.permission(&host, SitePermissionKind::Microphone) {
                    PermissionState::Allow => allowed |= 1,
                    PermissionState::Block => {}
                    PermissionState::Ask => needs_ask = true,
                }
            }
            if requested_permissions & 2 != 0 {
                match prefs.permission(&host, SitePermissionKind::Camera) {
                    PermissionState::Allow => allowed |= 2,
                    PermissionState::Block => {}
                    PermissionState::Ask => needs_ask = true,
                }
            }
            let wants_screen = requested_permissions & 12 != 0;
            if needs_ask || wants_screen {
                let prompt_id = NEXT_PERM_PROMPT_ID.fetch_add(1, Ordering::Relaxed);
                let kind = if wants_screen {
                    SitePermissionKind::ScreenShare
                } else if requested_permissions & 2 != 0 {
                    SitePermissionKind::Camera
                } else {
                    SitePermissionKind::Microphone
                };
                let cb_owned = cb.clone();
                if let Ok(mut m) = pending_perms_map().lock() {
                    m.insert(
                        prompt_id,
                        SendPendingPerm {
                            tab_id: self.tab_id,
                            cef_prompt_id: None,
                            perm: PendingCefPermission::Media(cb_owned, requested_permissions),
                        },
                    );
                }
                let _ = self.tx.send(EngineEvent::RequestSitePermission {
                    prompt_id,
                    host,
                    kind,
                    media_mask: requested_permissions,
                });
                return 1;
            }
            let cb_owned = SendPendingPerm {
                tab_id: self.tab_id,
                cef_prompt_id: None,
                perm: PendingCefPermission::Media(cb.clone(), allowed),
            };
            post_to_cef_ui(move || {
                if let PendingCefPermission::Media(cb, mask) = cb_owned.perm {
                    if mask > 0 {
                        cb.cont(mask);
                    } else {
                        cb.cancel();
                    }
                }
            });
            1
        }

        fn on_show_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            cef_prompt_id: u64,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> c_int {
            use cef::sys::cef_permission_request_types_t as P;
            let Some(cb) = callback else { return 1; };
            let origin = requesting_origin.map(|s| s.to_string()).unwrap_or_default();
            if debug_media_enabled() {
                eprintln!(
                    "[ixo][perm] on_show_permission_prompt origin={origin} bits={requested_permissions:#x}"
                );
            }
            // Allow pointer/keyboard lock and captured surface control without triggering a native Chrome bubble.
            const AUTO_ALLOW_LOCKS: u32 = (P::CEF_PERMISSION_TYPE_POINTER_LOCK as u32)
                | (P::CEF_PERMISSION_TYPE_KEYBOARD_LOCK as u32)
                | (P::CEF_PERMISSION_TYPE_CAPTURED_SURFACE_CONTROL as u32);
            if requested_permissions != 0 && (requested_permissions & !AUTO_ALLOW_LOCKS) == 0 {
                cb.cont(PermissionRequestResult::ACCEPT);
                return 1;
            }
            let Some(host) = crate::filter::extract_host_lower(&origin) else {
                cb.cont(PermissionRequestResult::DISMISS);
                return 1;
            };
            let prefs = SitePrefsStore::load();
            const MIC_BIT: u32 = P::CEF_PERMISSION_TYPE_MIC_STREAM as u32;
            const CAM_BITS: u32 = (P::CEF_PERMISSION_TYPE_CAMERA_STREAM as u32)
                | (P::CEF_PERMISSION_TYPE_CAMERA_PAN_TILT_ZOOM as u32);
            let wants_mic = requested_permissions & MIC_BIT != 0;
            let wants_cam = requested_permissions & CAM_BITS != 0;
            if wants_mic || wants_cam {
                let mut media_mask: u32 = 0;
                let mut any_block = false;
                let mut any_ask = false;
                if wants_mic {
                    media_mask |= 1;
                    match prefs.permission(&host, SitePermissionKind::Microphone) {
                        PermissionState::Allow => {}
                        PermissionState::Block => any_block = true,
                        PermissionState::Ask => any_ask = true,
                    }
                }
                if wants_cam {
                    media_mask |= 2;
                    match prefs.permission(&host, SitePermissionKind::Camera) {
                        PermissionState::Allow => {}
                        PermissionState::Block => any_block = true,
                        PermissionState::Ask => any_ask = true,
                    }
                }
                if any_block {
                    cb.cont(PermissionRequestResult::DENY);
                    return 1;
                }
                if !any_ask {
                    cb.cont(PermissionRequestResult::ACCEPT);
                    return 1;
                }
                let kind = if wants_cam {
                    SitePermissionKind::Camera
                } else {
                    SitePermissionKind::Microphone
                };
                let pid = NEXT_PERM_PROMPT_ID.fetch_add(1, Ordering::Relaxed);
                let cb_owned = cb.clone();
                if let Ok(mut m) = pending_perms_map().lock() {
                    m.insert(
                        pid,
                        SendPendingPerm {
                            tab_id: self.tab_id,
                            cef_prompt_id: Some(cef_prompt_id),
                            perm: PendingCefPermission::Prompt(cb_owned),
                        },
                    );
                }
                let _ = self.tx.send(EngineEvent::RequestSitePermission {
                    prompt_id: pid,
                    host,
                    kind,
                    media_mask,
                });
                return 1;
            }
            let Some(kind) = cef_permission_bits_to_kind(requested_permissions) else {
                // Never return 0 in OSR (windowless): CEF's default native permission bubble
                // dereferences a NULL BrowserWindow and SIGSEGVs on unhandled permission prompts.
                cb.cont(PermissionRequestResult::DISMISS);
                return 1;
            };
            match prefs.permission(&host, kind) {
                PermissionState::Allow => {
                    cb.cont(PermissionRequestResult::ACCEPT);
                    1
                }
                PermissionState::Block => {
                    cb.cont(PermissionRequestResult::DENY);
                    1
                }
                PermissionState::Ask => {
                    let pid = NEXT_PERM_PROMPT_ID.fetch_add(1, Ordering::Relaxed);
                    let cb_owned = cb.clone();
                    if let Ok(mut m) = pending_perms_map().lock() {
                        m.insert(
                            pid,
                            SendPendingPerm {
                                tab_id: self.tab_id,
                                cef_prompt_id: Some(cef_prompt_id),
                                perm: PendingCefPermission::Prompt(cb_owned),
                            },
                        );
                    }
                    let _ = self.tx.send(EngineEvent::RequestSitePermission {
                        prompt_id: pid,
                        host,
                        kind,
                        media_mask: 0,
                    });
                    1
                }
            }
        }

        fn on_dismiss_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            cef_prompt_id: u64,
            _result: PermissionRequestResult,
        ) {
            if let Some(map) = PENDING_PERMS.get() {
                if let Ok(mut m) = map.lock() {
                    m.retain(|_, entry| {
                        !(entry.tab_id == self.tab_id && entry.cef_prompt_id == Some(cef_prompt_id))
                    });
                }
            }
        }
    }
}

wrap_context_menu_handler! {
    struct IxoContextMenuHandler {
        tab_id: u64,
        tx: EngineEventSender,
    }

    impl ContextMenuHandler {
        fn run_context_menu(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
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
            let link_url = CefString::from(&p.link_url()).to_string();
            let source_url = CefString::from(&p.source_url()).to_string();
            let page_url = CefString::from(&p.page_url()).to_string();
            let selection = CefString::from(&p.selection_text()).to_string();
            let has_image = p.has_image_contents() != 0 || !source_url.is_empty();
            let is_editable = p.is_editable() != 0;
            let can_back = browser.as_ref().map(|b| b.can_go_back() != 0).unwrap_or(false);
            let can_fwd = browser.as_ref().map(|b| b.can_go_forward() != 0).unwrap_or(false);
            let _ = self.tx.send(EngineEvent::ContextMenu {
                tab_id: self.tab_id,
                x: p.xcoord(),
                y: p.ycoord(),
                link_url,
                source_url,
                page_url,
                selection,
                has_image,
                is_editable,
                can_back,
                can_fwd,
            });
            1
        }
    }
}

wrap_dialog_handler! {
    struct IxoDialogHandler;

    impl DialogHandler {
        fn on_file_dialog(
            &self,
            _browser: Option<&mut Browser>,
            mode: FileDialogMode,
            title: Option<&CefString>,
            default_file_path: Option<&CefString>,
            _accept_filters: Option<&mut CefStringList>,
            accept_extensions: Option<&mut CefStringList>,
            _accept_descriptions: Option<&mut CefStringList>,
            callback: Option<&mut FileDialogCallback>,
        ) -> c_int {
            use cef::sys::cef_file_dialog_mode_t as M;
            let Some(cb) = callback else { return 0; };
            let cb_owned = SendFileDialogCallback(cb.clone());
            let mode_raw = *mode.as_ref();
            let title_str = title.map(|t| t.to_string()).filter(|t| !t.is_empty());
            let default_path = default_file_path.map(|p| p.to_string()).unwrap_or_default();
            let mut seen = HashSet::new();
            let extensions: Vec<String> = accept_extensions
                .and_then(|list| cef::string_list_copy(Some(list)))
                .into_iter()
                .flatten()
                .flat_map(|group| {
                    group
                        .split(|c| c == ';' || c == ',')
                        .map(|e| {
                            e.trim()
                                .trim_start_matches("*.")
                                .trim_start_matches('.')
                                .to_ascii_lowercase()
                        })
                        .filter(|e| {
                            !e.is_empty()
                                && e.len() <= 16
                                && e.chars()
                                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                        })
                        .collect::<Vec<_>>()
                })
                .filter(|e| seen.insert(e.clone()))
                .collect();

            if debug_media_enabled() {
                eprintln!(
                    "[ixo][dialog] on_file_dialog mode={mode_raw:?} exts={}",
                    extensions.len()
                );
            }

            std::thread::spawn(move || {
                let mut dialog = rfd::FileDialog::new();
                if let Some(t) = title_str {
                    dialog = dialog.set_title(t);
                }
                if !default_path.is_empty() {
                    let path = std::path::Path::new(&default_path);
                    if path.is_dir() {
                        dialog = dialog.set_directory(path);
                    } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        dialog = dialog.set_file_name(name);
                    }
                }
                if !extensions.is_empty() {
                    dialog = dialog.add_filter("Supported files", &extensions);
                    dialog = dialog.add_filter("All files", &["*"]);
                }
                let picked: Vec<std::path::PathBuf> = std::panic::catch_unwind(
                    std::panic::AssertUnwindSafe(move || match mode_raw {
                        M::FILE_DIALOG_OPEN_MULTIPLE => dialog.pick_files().unwrap_or_default(),
                        M::FILE_DIALOG_OPEN_FOLDER => dialog.pick_folder().into_iter().collect(),
                        M::FILE_DIALOG_SAVE => dialog.save_file().into_iter().collect(),
                        _ => dialog.pick_file().into_iter().collect(),
                    }),
                )
                .unwrap_or_default();
                if debug_media_enabled() {
                    eprintln!("[ixo][dialog] picked {} path(s)", picked.len());
                }
                post_to_cef_ui(move || {
                    if picked.is_empty() {
                        cb_owned.0.cancel();
                        return;
                    }
                    let mut paths = CefStringList::new();
                    for path in &picked {
                        paths.append(&path.to_string_lossy());
                    }
                    cb_owned.0.cont(Some(&mut paths));
                });
            });
            1
        }
    }
}

wrap_client! {
    struct IxoCefClient {
        tab_id: u64,
        dialog: DialogHandler,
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
        fn dialog_handler(&self) -> Option<DialogHandler> {
            Some(self.dialog.clone())
        }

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

        fn on_process_message_received(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            source_process: ProcessId,
            message: Option<&mut ProcessMessage>,
        ) -> c_int {
            if source_process.get_raw() != ProcessId::RENDERER.get_raw() {
                return 0;
            }
            let Some(msg) = message else { return 0; };
            if CefString::from(&msg.name()).to_string() != "ixo-renderer-pid" {
                return 0;
            }
            let Some(args) = msg.argument_list() else { return 1; };
            let raw_pid = args.int(0);
            if raw_pid <= 0 {
                return 1;
            }
            let url = CefString::from(&args.string(1)).to_string();
            let resolved_pid: Option<u32> = if raw_pid > 1 {
                Some(raw_pid as u32)
            } else {
                #[cfg(target_os = "linux")]
                {
                    let tag = CefString::from(&args.string(2)).to_string();
                    if tag.is_empty() {
                        None
                    } else {
                        let cached = RESOLVED_TAG_PIDS
                            .get_or_init(|| Mutex::new(HashMap::new()))
                            .lock()
                            .ok()
                            .and_then(|m| m.get(&tag).copied());
                        let found = cached
                            .or_else(|| efficiency::find_linux_descendant_pid_by_comm(&tag));
                        if let Some(host_pid) = found {
                            let live_pids: HashSet<u32> = RENDERER_PID_MAP
                                .get()
                                .and_then(|m| m.lock().ok())
                                .map(|g| g.values().map(|v| v.pid).collect())
                                .unwrap_or_default();
                            if let Ok(mut map) = RESOLVED_TAG_PIDS
                                .get_or_init(|| Mutex::new(HashMap::new()))
                                .lock()
                            {
                                if !live_pids.is_empty() {
                                    map.retain(|_, p| live_pids.contains(p));
                                }
                                if map.len() >= 128 {
                                    map.clear();
                                }
                                map.insert(tag, host_pid);
                            }
                            if let Some(f) = frame {
                                if let Some(mut ack) = cef::process_message_create(Some(
                                    &CefString::from("ixo-renderer-pid-ack"),
                                )) {
                                    if let Some(a) = ack.argument_list() {
                                        a.set_int(0, host_pid as c_int);
                                    }
                                    f.send_process_message(ProcessId::RENDERER, Some(&mut ack));
                                }
                            }
                        }
                        found
                    }
                }
                #[cfg(not(target_os = "linux"))]
                {
                    let _ = frame;
                    Some(raw_pid as u32)
                }
            };
            let Some(pid) = resolved_pid else {
                return 1;
            };
            let is_devtools =
                crate::tab::is_devtools_tab_id(self.tab_id) || url.starts_with("devtools://");
            let host = if is_devtools {
                "devtools".to_string()
            } else {
                crate::filter::extract_host_lower(&url).unwrap_or_default()
            };
            register_tab_renderer_pid(self.tab_id, pid, host, is_devtools);
            1
        }
    }
}

fn notification_perms_json() -> String {
    let store = SitePrefsStore::load();
    let mut perm_map: std::collections::HashMap<String, &'static str> =
        std::collections::HashMap::new();
    for (host, pref) in &store.sites {
        if let Some(state) = pref.permissions.get(&SitePermissionKind::Notifications) {
            match state {
                PermissionState::Allow => {
                    perm_map.insert(host.to_ascii_lowercase(), "granted");
                }
                PermissionState::Block => {
                    perm_map.insert(host.to_ascii_lowercase(), "denied");
                }
                PermissionState::Ask => {}
            }
        }
    }
    serde_json::to_string(&perm_map).unwrap_or_else(|_| "{}".to_string())
}

fn build_browser_extra_info(tab_id: u64) -> Option<DictionaryValue> {
    let dict = cef::dictionary_value_create()?;
    let shield = if crate::filter::is_global_shield_enabled() {
        1
    } else {
        0
    };
    let wayland_share = if screen_share::is_native_wayland_screen_share_available() {
        1
    } else {
        0
    };
    let is_devtools = if crate::tab::is_devtools_tab_id(tab_id) {
        1
    } else {
        0
    };
    dict.set_bool(Some(&CefString::from("shield")), shield);
    let disabled_shield_json = crate::filter::disabled_shield_hosts_json();
    dict.set_string(
        Some(&CefString::from("shield_disabled_hosts")),
        Some(&CefString::from(disabled_shield_json.as_str())),
    );
    dict.set_bool(Some(&CefString::from("wayland_share")), wayland_share);
    dict.set_bool(Some(&CefString::from("is_devtools")), is_devtools);
    let perms_json = notification_perms_json();
    dict.set_string(
        Some(&CefString::from("notif_perms")),
        Some(&CefString::from(perms_json.as_str())),
    );
    Some(dict)
}

#[cfg(test)]
fn build_notification_bridge_boot_js() -> String {
    build_notification_bridge_boot_js_from_json(&notification_perms_json())
}

fn build_notification_bridge_boot_js_from_json(perm_map_json: &str) -> String {
    format!(
        r#"(function(){{
            const nativeLog = (typeof console !== 'undefined' && typeof console.log === 'function')
                ? console.log.bind(console)
                : function() {{}};
            if (!window.__ixoLog) {{
                window.__ixoLog = nativeLog;
            }}
            const origLog = function(msg) {{
                try {{
                    nativeLog(msg);
                }} catch (_) {{}}
            }};
            const permMap = {perm_map_json};
            const hostKey = (location && location.hostname ? location.hostname : '').toLowerCase();
            const initPerm = permMap[hostKey] || 'default';
            if (window.__ixoNotifHooked) {{
                if (window.__ixoSetNotifPerm) window.__ixoSetNotifPerm(initPerm);
                return;
            }}
            window.__ixoNotifHooked = true;
            let perm = initPerm;
            const resolvers = [];
            const permStatuses = [];
            const MAX_PERM_STATUSES = 16;
            const hasWeakRef = typeof WeakRef === 'function';
            function derefStatus(entry) {{
                if (!entry) return null;
                return hasWeakRef && typeof entry.deref === 'function' ? entry.deref() : entry;
            }}
            function prunePermStatuses() {{
                let write = 0;
                for (let i = 0; i < permStatuses.length; i++) {{
                    if (derefStatus(permStatuses[i])) {{
                        permStatuses[write++] = permStatuses[i];
                    }}
                }}
                permStatuses.length = write;
                if (permStatuses.length > MAX_PERM_STATUSES) {{
                    permStatuses.splice(0, permStatuses.length - MAX_PERM_STATUSES);
                }}
            }}
            function toPermApiState(p) {{
                return p === 'default' ? 'prompt' : p;
            }}
            window.__ixoSetNotifPerm = function(p) {{
                perm = p;
                const st = toPermApiState(p);
                prunePermStatuses();
                for (let i = 0; i < permStatuses.length; i++) {{
                    const item = derefStatus(permStatuses[i]);
                    if (!item) continue;
                    try {{
                        item._setState(st);
                    }} catch (_) {{}}
                }}
                while (resolvers.length) {{
                    const r = resolvers.shift();
                    try {{ r(p); }} catch (_) {{}}
                }}
            }};
            function emitNotif(title, options) {{
                if (perm !== 'granted') return;
                const t = String(title || '');
                const b = options && options.body ? String(options.body) : '';
                if (!t && !b) return;
                try {{
                    origLog('__IXO_NOTIF_SHOW__:' + JSON.stringify({{
                        host: (location && location.hostname ? location.hostname : ''),
                        title: t,
                        body: b
                    }}));
                }} catch (_) {{}}
            }}
            function IxoNotification(title, options) {{
                const opts = options || {{}};
                this.title = String(title || '');
                this.body = opts.body ? String(opts.body) : '';
                this.tag = opts.tag ? String(opts.tag) : '';
                this.icon = opts.icon ? String(opts.icon) : '';
                this.silent = !!opts.silent;
                this.data = opts.data !== undefined ? opts.data : null;
                this.dir = opts.dir || 'auto';
                this.lang = opts.lang || '';
                this.onclick = null;
                this.onshow = null;
                this.onclose = null;
                this.onerror = null;
                this._listeners = {{}};
                emitNotif(this.title, opts);
                const self = this;
                setTimeout(function() {{
                    self.dispatchEvent({{ type: 'show', target: self }});
                }}, 0);
            }}
            if (typeof EventTarget !== 'undefined' && EventTarget.prototype) {{
                IxoNotification.prototype = Object.create(EventTarget.prototype);
                IxoNotification.prototype.constructor = IxoNotification;
            }}
            IxoNotification.prototype.addEventListener = function(type, fn) {{
                if (typeof fn !== 'function') return;
                (this._listeners[type] = this._listeners[type] || []).push(fn);
            }};
            IxoNotification.prototype.removeEventListener = function(type, fn) {{
                const arr = this._listeners[type];
                if (!arr) return;
                const idx = arr.indexOf(fn);
                if (idx >= 0) arr.splice(idx, 1);
            }};
            IxoNotification.prototype.dispatchEvent = function(ev) {{
                if (!ev || !ev.type) return true;
                const handler = this['on' + ev.type];
                if (typeof handler === 'function') {{
                    try {{ handler.call(this, ev); }} catch (_) {{}}
                }}
                const arr = this._listeners[ev.type] || [];
                for (let i = 0; i < arr.length; i++) {{
                    try {{ arr[i].call(this, ev); }} catch (_) {{}}
                }}
                return true;
            }};
            IxoNotification.prototype.close = function() {{
                this.dispatchEvent({{ type: 'close', target: this }});
            }};
            Object.defineProperty(IxoNotification, 'permission', {{
                get: function() {{ return perm; }},
                configurable: true
            }});
            Object.defineProperty(IxoNotification, 'maxActions', {{
                get: function() {{ return 2; }},
                configurable: true
            }});
            IxoNotification.requestPermission = function(cb) {{
                return new Promise(function(resolve) {{
                    const done = function(p) {{
                        if (typeof cb === 'function') {{
                            try {{ cb(p); }} catch (_) {{}}
                        }}
                        resolve(p);
                    }};
                    if (perm !== 'default') {{
                        done(perm);
                        return;
                    }}
                    resolvers.push(done);
                    origLog('__IXO_NOTIF_REQ__:' + (location && location.hostname ? location.hostname : ''));
                }});
            }};
            try {{
                Object.defineProperty(window, 'Notification', {{
                    value: IxoNotification,
                    configurable: true,
                    writable: true
                }});
            }} catch (_) {{
                window.Notification = IxoNotification;
            }}

            function patchReg(reg) {{
                if (!reg || reg.__ixoNotifPatched) return reg;
                try {{
                    reg.__ixoNotifPatched = true;
                    reg.showNotification = function(title, options) {{
                        emitNotif(title, options);
                        return Promise.resolve();
                    }};
                }} catch (_) {{}}
                return reg;
            }}
            if (typeof ServiceWorkerRegistration !== 'undefined' && ServiceWorkerRegistration.prototype) {{
                try {{
                    ServiceWorkerRegistration.prototype.showNotification = function(title, options) {{
                        emitNotif(title, options);
                        return Promise.resolve();
                    }};
                }} catch (_) {{}}
            }}
            if (navigator.serviceWorker) {{
                try {{
                    const sw = navigator.serviceWorker;
                    if (typeof sw.register === 'function') {{
                        const origRegister = sw.register.bind(sw);
                        sw.register = function() {{
                            return origRegister.apply(sw, arguments).then(patchReg);
                        }};
                    }}
                    if (typeof sw.getRegistration === 'function') {{
                        const origGetReg = sw.getRegistration.bind(sw);
                        sw.getRegistration = function() {{
                            return origGetReg.apply(sw, arguments).then(patchReg);
                        }};
                    }}
                    if (typeof sw.getRegistrations === 'function') {{
                        const origGetRegs = sw.getRegistrations.bind(sw);
                        sw.getRegistrations = function() {{
                            return origGetRegs.apply(sw, arguments).then(function(regs) {{
                                return Array.isArray(regs) ? regs.map(patchReg) : regs;
                            }});
                        }};
                    }}
                    const origReadyDesc = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(sw), 'ready');
                    if (origReadyDesc && typeof origReadyDesc.get === 'function') {{
                        Object.defineProperty(sw, 'ready', {{
                            get: function() {{
                                return origReadyDesc.get.call(sw).then(patchReg);
                            }},
                            configurable: true
                        }});
                    }}
                    if (typeof sw.addEventListener === 'function') {{
                        sw.addEventListener('message', function(ev) {{
                            const n = ev && ev.data && ev.data.__ixoSwNotif;
                            if (n && (n.title || n.body)) {{
                                emitNotif(n.title || '', {{ body: n.body || '' }});
                            }}
                        }});
                    }}
                }} catch (_) {{}}
            }}

            if (navigator.permissions && typeof navigator.permissions.query === 'function') {{
                try {{
                    const origQuery = navigator.permissions.query.bind(navigator.permissions);
                    navigator.permissions.query = function(desc) {{
                        if (desc && desc.name === 'notifications') {{
                            let state = toPermApiState(perm);
                            const ls = [];
                            const status = {{
                                name: 'notifications',
                                get state() {{ return state; }},
                                onchange: null,
                                addEventListener: function(t, fn) {{ if (t === 'change' && typeof fn === 'function') ls.push(fn); }},
                                removeEventListener: function(t, fn) {{
                                    if (t !== 'change') return;
                                    const i = ls.indexOf(fn);
                                    if (i >= 0) ls.splice(i, 1);
                                }},
                                _setState: function(next) {{
                                    if (state === next) return;
                                    state = next;
                                    const ev = {{ type: 'change', target: status }};
                                    if (typeof status.onchange === 'function') status.onchange(ev);
                                    for (let i = 0; i < ls.length; i++) ls[i](ev);
                                }}
                            }};
                            prunePermStatuses();
                            permStatuses.push(hasWeakRef ? new WeakRef(status) : status);
                            return Promise.resolve(status);
                        }}
                        return origQuery(desc);
                    }};
                }} catch (_) {{}}
            }}
        }})();"#,
    )
}

fn build_notification_bridge_js(host: &str) -> String {
    let init_perm = match SitePrefsStore::load()
        .permission(host, SitePermissionKind::Notifications)
    {
        PermissionState::Allow => "granted",
        PermissionState::Block => "denied",
        PermissionState::Ask => "default",
    };
    let mut single_map = std::collections::HashMap::new();
    if init_perm != "default" {
        single_map.insert(host.to_ascii_lowercase(), init_perm);
    }
    let map_json = serde_json::to_string(&single_map).unwrap_or_else(|_| "{}".to_string());
    let boot = build_notification_bridge_boot_js_from_json(&map_json);
    format!(
        r#"(function(){{
            if (window.__ixoNotifHooked) {{
                if (window.__ixoSetNotifPerm) window.__ixoSetNotifPerm('{init_perm}');
                return;
            }}
            {boot}
        }})();"#,
    )
}

/// Set when typing or scrolling went straight to a page, which the window's update never
/// sees; the next tick counts it as user activity so idle housekeeping (memory reclaim,
/// cache flushes) does not run in the middle of typing.
static DIRECT_INPUT_SEEN: AtomicBool = AtomicBool::new(false);
static DIRECT_TYPED_CHARS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn take_direct_input_seen() -> bool {
    DIRECT_INPUT_SEEN.swap(false, Ordering::Relaxed)
}

pub fn take_direct_typed_chars() -> u32 {
    DIRECT_TYPED_CHARS.swap(0, Ordering::Relaxed)
}

/// Lightweight cloneable handle for forwarding high-frequency mouse/wheel input directly
/// from `CefViewport::update` to `CefBrowserHost` without triggering Iced chrome `view()` rebuilds.
#[derive(Clone)]
pub struct DirectInputHandle {
    browser: Arc<Mutex<Option<SendBrowser>>>,
    web_drag: Arc<WebDragState>,
}

impl DirectInputHandle {
    #[inline]
    pub fn is_web_dragging(&self) -> bool {
        self.web_drag.active.load(Ordering::Acquire)
    }

    pub fn end_web_drag(&self, drop_pos: Option<(i32, i32)>, modifiers: u32) {
        finish_web_drag(&self.browser, &self.web_drag, drop_pos, modifiers);
    }

    pub fn cancel_web_drag(&self) {
        finish_web_drag(&self.browser, &self.web_drag, None, 0);
    }

    pub fn send_mouse_move(&self, x: i32, y: i32, modifiers: u32, leave: bool) {
        if self.web_drag.active.load(Ordering::Acquire) {
            drive_web_drag_move(&self.browser, &self.web_drag, x, y, modifiers, leave);
            return;
        }
        if let Ok(guard) = self.browser.lock() {
            if let Some(ref sb) = *guard {
                if let Some(host) = sb.0.host() {
                    let me = MouseEvent { x, y, modifiers };
                    host.send_mouse_move_event(Some(&me), if leave { 1 } else { 0 });
                }
            }
        }
    }

    pub fn send_mouse_wheel(&self, x: i32, y: i32, dx: i32, dy: i32, modifiers: u32) {
        DIRECT_INPUT_SEEN.store(true, Ordering::Relaxed);
        if let Ok(guard) = self.browser.lock() {
            if let Some(ref sb) = *guard {
                if let Some(host) = sb.0.host() {
                    let me = MouseEvent { x, y, modifiers };
                    host.send_mouse_wheel_event(Some(&me), dx, dy);
                }
            }
        }
        #[cfg(target_os = "macos")]
        pump_cef_once();
    }

    /// Typing goes straight to the page like the mouse does, without a round trip through
    /// the window's update and a rebuild of the whole browser UI for every key.
    pub fn send_key_event(&self, kind: u8, vk: i32, ch: u16, native: i32, modifiers: u32) {
        const SHORTCUT_MOD_MASK: u32 = (1 << 2) | (1 << 3) | (1 << 7); // Ctrl | Alt | Super
        DIRECT_INPUT_SEEN.store(true, Ordering::Relaxed);
        if kind == 2 && ch >= 0x20 && (modifiers & SHORTCUT_MOD_MASK) == 0 {
            DIRECT_TYPED_CHARS.fetch_add(1, Ordering::Relaxed);
        }
        if let Ok(guard) = self.browser.lock() {
            if let Some(ref sb) = *guard {
                if let Some(host) = sb.0.host() {
                    let mut ke = KeyEvent::default();
                    ke.type_ = match kind {
                        1 => KeyEventType::KEYUP,
                        2 => KeyEventType::CHAR,
                        _ => KeyEventType::RAWKEYDOWN,
                    };
                    ke.windows_key_code = vk;
                    ke.native_key_code = native;
                    ke.character = ch;
                    ke.unmodified_character = ch;
                    ke.modifiers = modifiers;
                    host.send_key_event(Some(&ke));
                }
            }
        }
        #[cfg(target_os = "macos")]
        pump_cef_once();
    }

    pub fn drag_files_enter(&self, x: i32, y: i32, paths: &[std::path::PathBuf]) {
        let Ok(guard) = self.browser.lock() else { return; };
        let Some(host) = guard.as_ref().and_then(|sb| sb.0.host()) else { return; };
        let send_host = SendBrowserHost(host);
        let paths_owned = paths.to_vec();
        post_to_cef_ui(move || {
            let Some(mut data) = cef::drag_data_create() else { return; };
            if paths_owned.is_empty() {
                let placeholder = std::env::temp_dir().join("ixo-dnd-file");
                data.add_file(
                    Some(&CefString::from(placeholder.to_string_lossy().as_ref())),
                    Some(&CefString::from("file")),
                );
            } else {
                for path in &paths_owned {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    data.add_file(
                        Some(&CefString::from(path.to_string_lossy().as_ref())),
                        Some(&CefString::from(name.as_str())),
                    );
                }
            }
            data.reset_file_contents();
            if debug_media_enabled() {
                eprintln!(
                    "[ixo][dnd] drag_target_drag_enter ({x},{y}) files={}",
                    paths_owned.len()
                );
            }
            let me = MouseEvent { x, y, modifiers: 0 };
            let ops =
                DragOperationsMask::from(cef::sys::cef_drag_operations_mask_t::DRAG_OPERATION_EVERY);
            send_host.0.drag_target_drag_enter(Some(&mut data), Some(&me), ops);
            send_host.0.drag_target_drag_over(Some(&me), ops);
        });
    }

    pub fn drag_files_over(&self, x: i32, y: i32) {
        let Ok(guard) = self.browser.lock() else { return; };
        let Some(host) = guard.as_ref().and_then(|sb| sb.0.host()) else { return; };
        let send_host = SendBrowserHost(host);
        post_to_cef_ui(move || {
            let me = MouseEvent { x, y, modifiers: 0 };
            let ops =
                DragOperationsMask::from(cef::sys::cef_drag_operations_mask_t::DRAG_OPERATION_EVERY);
            send_host.0.drag_target_drag_over(Some(&me), ops);
        });
    }

    pub fn drag_files_leave(&self) {
        let Ok(guard) = self.browser.lock() else { return; };
        let Some(host) = guard.as_ref().and_then(|sb| sb.0.host()) else { return; };
        let send_host = SendBrowserHost(host);
        post_to_cef_ui(move || {
            send_host.0.drag_target_drag_leave();
        });
    }

    pub fn drag_files_drop(&self, x: i32, y: i32) {
        let Ok(guard) = self.browser.lock() else { return; };
        let Some(host) = guard.as_ref().and_then(|sb| sb.0.host()) else { return; };
        let send_host = SendBrowserHost(host);
        post_to_cef_ui(move || {
            let me = MouseEvent { x, y, modifiers: 0 };
            send_host.0.drag_target_drop(Some(&me));
        });
    }
}

struct TabParts {
    handle: CefTabHandle,
    client: Client,
    window_info: WindowInfo,
    settings: BrowserSettings,
    extra_info: Option<DictionaryValue>,
}

/// Popup tabs get IDs far above the ones the tab list hands out, so the two never meet.
static NEXT_POPUP_TAB_ID: AtomicU64 = AtomicU64::new(1 << 40);
static LAST_VIEWPORT: AtomicU64 = AtomicU64::new((1280u64 << 32) | 800);

fn last_viewport_size() -> (i32, i32) {
    let v = LAST_VIEWPORT.load(Ordering::Relaxed);
    (((v >> 32) as i32).max(320), ((v & 0xffff_ffff) as i32).max(240))
}

fn popup_handles() -> &'static Mutex<HashMap<u64, CefTabHandle>> {
    static MAP: OnceLock<Mutex<HashMap<u64, CefTabHandle>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The tab handle of a popup announced by [`EngineEvent::PopupOpened`].
pub fn take_popup_handle(tab_id: u64) -> Option<CefTabHandle> {
    popup_handles().lock().ok()?.remove(&tab_id)
}

/// Sign-in and account hosts whose windows talk back to the page that opened them.
fn is_sign_in_host(host: &str) -> bool {
    const HOSTS: &[&str] = &[
        "accounts.google.com",
        "accounts.youtube.com",
        "login.microsoftonline.com",
        "login.live.com",
        "appleid.apple.com",
        "github.com",
        "gitlab.com",
        "discord.com",
        "www.facebook.com",
        "api.twitter.com",
        "x.com",
        "auth0.com",
        "okta.com",
        "slack.com",
    ];
    HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

/// Whether a `window.open` should become a real popup that keeps `window.opener`: popup
/// windows always, and new foreground tabs that go to a sign-in host or the same site.
fn wants_native_popup(disposition: WindowOpenDisposition, page_host: &str, target_url: &str) -> bool {
    if !(target_url.starts_with("https://") || target_url.starts_with("http://")) {
        return false;
    }
    if disposition == WindowOpenDisposition::NEW_POPUP {
        return true;
    }
    if disposition != WindowOpenDisposition::NEW_FOREGROUND_TAB {
        return false;
    }
    let target_host = crate::filter::extract_host_lower(target_url).unwrap_or_default();
    if target_host.is_empty() {
        return false;
    }
    let same_site = !page_host.is_empty()
        && (target_host == page_host
            || target_host.ends_with(&format!(".{page_host}"))
            || page_host.ends_with(&format!(".{target_host}")));
    is_sign_in_host(&target_host) || (same_site && is_sign_in_host(page_host))
        || target_host.ends_with("googleusercontent.com")
        || (same_site && page_host.ends_with("colab.research.google.com"))
}

pub struct CefTabHandle {
    pub tab_id: u64,
    browser: Arc<Mutex<Option<SendBrowser>>>,
    closed: Arc<AtomicBool>,
    size_slot: Arc<Mutex<(i32, i32)>>,
    frame: Arc<Mutex<FrameBuffer>>,
    frame_gen: Arc<AtomicU64>,
    web_drag: Arc<WebDragState>,
}

impl CefTabHandle {
    fn with_browser<R>(&self, f: impl FnOnce(&Browser) -> R) -> Option<R> {
        let guard = self.browser.lock().ok()?;
        guard.as_ref().map(|sb| f(&sb.0))
    }

    pub fn create(
        tab_id: u64,
        url: &str,
        init_w: i32,
        init_h: i32,
        tx: mpsc::Sender<EngineEvent>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut parts = Self::build(tab_id, init_w, init_h, tx, false);
        let target = CefString::from(url);
        cef::browser_host_create_browser(
            Some(&parts.window_info),
            Some(&mut parts.client),
            Some(&target),
            Some(&parts.settings),
            parts.extra_info.as_mut(),
            None,
        );
        Ok(parts.handle)
    }

    /// Everything a browser for this tab needs; `create` uses it for normal tabs, and popups
    /// hand the same pieces to Chromium from `on_before_popup`.
    fn build(
        tab_id: u64,
        init_w: i32,
        init_h: i32,
        tx: mpsc::Sender<EngineEvent>,
        is_popup: bool,
    ) -> TabParts {
        let browser = Arc::new(Mutex::new(None));
        let closed = Arc::new(AtomicBool::new(false));
        let size_slot = Arc::new(Mutex::new((init_w.max(320), init_h.max(240))));
        let frame = Arc::new(Mutex::new(FrameBuffer::default()));
        let frame_gen = Arc::new(AtomicU64::new(0));
        let tx = EngineEventSender(tx);
        let web_drag = Arc::new(WebDragState::new(tx.clone()));

        #[cfg(target_os = "windows")]
        let mut window_info =
            WindowInfo::default().set_as_windowless(cef::sys::HWND(std::ptr::null_mut()));
        #[cfg(target_os = "macos")]
        let mut window_info = WindowInfo::default().set_as_windowless(std::ptr::null_mut());
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let mut window_info = WindowInfo::default().set_as_windowless(0);
        window_info.bounds = Rect {
            x: 0,
            y: 0,
            width: init_w.max(400),
            height: init_h.max(300),
        };
        if is_zero_copy_gpu_enabled() {
            window_info.shared_texture_enabled = 1;
        }
        let render_handler = IxoRenderHandler::new(
            size_slot.clone(),
            frame.clone(),
            frame_gen.clone(),
            web_drag.clone(),
        );
        let context_menu_handler = IxoContextMenuHandler::new(tab_id, tx.clone());
        let resource_handler = IxoResourceRequestHandler::new(tab_id, tx.clone());
        let request_handler = IxoRequestHandler::new(tab_id, resource_handler, tx.clone());
        let permission_handler = IxoPermissionHandler::new(tab_id, tx.clone());

        let client = IxoCefClient::new(
            tab_id,
            IxoDialogHandler::new(),
            IxoDisplayHandler::new(tab_id, tx.clone()),
            IxoDownloadHandler::new(tx.clone()),
            IxoLifeSpanHandler::new(
                tab_id,
                browser.clone(),
                closed.clone(),
                tx.clone(),
                is_popup,
                Arc::new(Mutex::new(HashMap::new())),
            ),
            IxoLoadHandler::new(tab_id, Arc::new(AtomicBool::new(false)), tx),
            request_handler,
            permission_handler,
            Some(context_menu_handler),
            Some(render_handler),
        );

        let mut bsettings = BrowserSettings::default();
        bsettings.windowless_frame_rate = target_frame_rate();
        bsettings.background_color = 0xFF0E1117;
        bsettings.minimum_font_size = MIN_FONT_SIZE.load(Ordering::Relaxed);

        TabParts {
            handle: Self {
                tab_id,
                browser,
                closed,
                size_slot,
                frame,
                frame_gen,
                web_drag,
            },
            client,
            window_info,
            settings: bsettings,
            extra_info: build_browser_extra_info(tab_id),
        }
    }

    pub fn current_url(&self) -> Option<String> {
        self.with_browser(|b| {
            b.main_frame()
                .map(|f| CefString::from(&f.url()).to_string())
                .filter(|u| !u.is_empty())
        })
        .flatten()
    }

    pub fn frame_buffer(&self) -> Arc<Mutex<FrameBuffer>> {
        let _ = self.frame_gen.load(Ordering::Relaxed);
        self.frame.clone()
    }

    pub fn direct_input(&self) -> DirectInputHandle {
        DirectInputHandle {
            browser: self.browser.clone(),
            web_drag: self.web_drag.clone(),
        }
    }

    pub fn resize(&self, w: i32, h: i32) {
        let nw = w.max(200);
        let nh = h.max(160);
        LAST_VIEWPORT.store(((nw as u64) << 32) | nh as u64, Ordering::Relaxed);
        let changed = self
            .size_slot
            .lock()
            .map(|mut g| {
                if *g != (nw, nh) {
                    *g = (nw, nh);
                    true
                } else {
                    false
                }
            })
            .unwrap_or(false);
        if changed {
            self.with_browser(|b| {
                if let Some(host) = b.host() {
                    host.was_resized();
                }
            });
        }
    }

    pub fn send_mouse_move(&self, x: i32, y: i32, modifiers: u32, leave: bool) {
        if self.web_drag.active.load(Ordering::Acquire) {
            drive_web_drag_move(&self.browser, &self.web_drag, x, y, modifiers, leave);
            return;
        }
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                let me = MouseEvent { x, y, modifiers };
                host.send_mouse_move_event(Some(&me), if leave { 1 } else { 0 });
            }
        });
    }

    pub fn send_mouse_click(
        &self,
        x: i32,
        y: i32,
        button: u8,
        mouse_up: bool,
        clicks: i32,
        modifiers: u32,
    ) {
        if mouse_up && button == 1 && self.web_drag.active.load(Ordering::Acquire) {
            finish_web_drag(&self.browser, &self.web_drag, Some((x, y)), modifiers);
            return;
        }
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                if !mouse_up {
                    host.set_focus(1);
                }
                let me = MouseEvent { x, y, modifiers };
                let btn = match button {
                    2 => MouseButtonType::MIDDLE,
                    3 => MouseButtonType::RIGHT,
                    _ => MouseButtonType::LEFT,
                };
                host.send_mouse_click_event(Some(&me), btn, if mouse_up { 1 } else { 0 }, clicks);
            }
        });
    }

    pub fn send_mouse_wheel(&self, x: i32, y: i32, dx: i32, dy: i32, modifiers: u32) {
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                let me = MouseEvent { x, y, modifiers };
                host.send_mouse_wheel_event(Some(&me), dx, dy);
            }
        });
    }

    pub fn send_key_event(&self, kind: u8, vk: i32, ch: u16, native: i32, modifiers: u32) {
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                let mut ke = KeyEvent::default();
                ke.type_ = match kind {
                    1 => KeyEventType::KEYUP,
                    2 => KeyEventType::CHAR,
                    _ => KeyEventType::RAWKEYDOWN,
                };
                ke.windows_key_code = vk;
                ke.native_key_code = native;
                ke.character = ch;
                ke.unmodified_character = ch;
                ke.modifiers = modifiers;
                host.send_key_event(Some(&ke));
            }
        });
    }

    pub fn copy_selection_to_os_clipboard(&self) {
        self.execute_js_in_focused_frame(
            r#"(function(){
                try {
                    let txt = '';
                    let el = document.activeElement;
                    while (el && el.shadowRoot && el.shadowRoot.activeElement) {
                        el = el.shadowRoot.activeElement;
                    }
                    if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA') && typeof el.selectionStart === 'number') {
                        txt = el.value.slice(el.selectionStart, el.selectionEnd);
                    }
                    if (!txt && window.getSelection) {
                        txt = String(window.getSelection() || '');
                    }
                    if (txt) {
                        const log = window.__ixoLog || console.log.bind(console);
                        log('__IXO_CLIP__:' + JSON.stringify(txt));
                    }
                } catch (_) {}
            })();"#,
        );
    }

    /// On-demand extraction of visible webpage text and selection for the opt-in AI panel.
    pub fn extract_ai_page_context(&self) {
        self.execute_js(
            r#"(function(){
                try {
                    const log = window.__ixoLog || console.log.bind(console);
                    const sel = window.getSelection ? String(window.getSelection() || '').trim().slice(0, 3000) : '';
                    const body = document.body ? String(document.body.innerText || '').trim().slice(0, 12000) : '';
                    log('__IXO_AI_CTX__:' + JSON.stringify({
                        title: document.title || '',
                        url: location.href || '',
                        text: body,
                        selection: sel
                    }));
                } catch (_) {}
            })();"#,
        );
    }

    pub fn paste_text(&self, text: &str) {
        if text.is_empty() {
            return;
        }
        let Ok(json_txt) = serde_json::to_string(text) else {
            return;
        };
        let js = format!(
            r#"(function(){{
                try {{
                    const txt = {json_txt};
                    let target = document.activeElement || document.body;
                    while (target && target.shadowRoot && target.shadowRoot.activeElement) {{
                        target = target.shadowRoot.activeElement;
                    }}
                    if (!target) return;
                    const dt = new DataTransfer();
                    dt.setData('text/plain', txt);
                    const ev = new ClipboardEvent('paste', {{
                        bubbles: true,
                        cancelable: true,
                        clipboardData: dt
                    }});
                    const notCanceled = target.dispatchEvent(ev);
                    if (notCanceled) {{
                        if (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA') {{
                            const before = target.value;
                            let inserted = false;
                            try {{
                                inserted = document.execCommand('insertText', false, txt) && target.value !== before;
                            }} catch (_) {{}}
                            if (!inserted) {{
                                try {{
                                    const s = typeof target.selectionStart === 'number' ? target.selectionStart : before.length;
                                    const e = typeof target.selectionEnd === 'number' ? target.selectionEnd : before.length;
                                    target.setRangeText(txt, s, e, 'end');
                                    inserted = true;
                                }} catch (_) {{
                                    const proto = target.tagName === 'TEXTAREA'
                                        ? HTMLTextAreaElement.prototype
                                        : HTMLInputElement.prototype;
                                    const desc = Object.getOwnPropertyDescriptor(proto, 'value');
                                    if (desc && typeof desc.set === 'function') {{
                                        desc.set.call(target, before + txt);
                                    }} else {{
                                        target.value = before + txt;
                                    }}
                                    inserted = true;
                                }}
                                if (inserted) {{
                                    target.dispatchEvent(new InputEvent('input', {{
                                        bubbles: true,
                                        inputType: 'insertFromPaste',
                                        data: txt
                                    }}));
                                }}
                            }}
                        }} else {{
                            document.execCommand('insertText', false, txt);
                        }}
                    }}
                }} catch (_) {{}}
            }})();"#,
        );
        self.execute_js_in_focused_frame(&js);
    }

    pub fn paste_png_image(&self, png_bytes: &[u8]) {
        use base64::Engine as _;
        if png_bytes.is_empty() {
            return;
        }
        let b64 = base64::engine::general_purpose::STANDARD.encode(png_bytes);
        let js = format!(
            r#"(function(){{
                try {{
                    const raw = atob('{b64}');
                    const arr = new Uint8Array(raw.length);
                    for (let i = 0; i < raw.length; i++) arr[i] = raw.charCodeAt(i);
                    const file = new File([arr], 'screenshot.png', {{ type: 'image/png' }});
                    const dt = new DataTransfer();
                    dt.items.add(file);
                    let target = document.activeElement || document.body;
                    while (target && target.shadowRoot && target.shadowRoot.activeElement) {{
                        target = target.shadowRoot.activeElement;
                    }}
                    const ev = new ClipboardEvent('paste', {{
                        bubbles: true,
                        cancelable: true,
                        clipboardData: dt
                    }});
                    if (target) target.dispatchEvent(ev);
                }} catch (_) {{}}
            }})();"#,
        );
        self.execute_js_in_focused_frame(&js);
    }

    pub fn resolve_notification_permission(&self, allowed: bool) {
        let state = if allowed { "granted" } else { "denied" };
        let js = format!(
            "if (window.__ixoSetNotifPerm) window.__ixoSetNotifPerm('{}');",
            state
        );
        self.execute_js(&js);
    }

    pub fn load_url(&self, url: &str) {
        self.with_browser(|b| {
            if let Some(frame) = b.main_frame() {
                frame.load_url(Some(&CefString::from(url)));
            }
        });
    }

    pub fn go_back(&self) {
        self.with_browser(|b| b.go_back());
    }

    pub fn go_forward(&self) {
        self.with_browser(|b| b.go_forward());
    }

    pub fn reload(&self) {
        self.with_browser(|b| b.reload());
    }

    pub fn reload_ignore_cache(&self) {
        self.with_browser(|b| b.reload_ignore_cache());
    }

    /// Synchronizes global and/or per-host Shield state directly into this tab's CEF renderer
    /// process (`ixo-shield-update`) so boot scripts such as `youtube_ads.js` immediately respect
    /// Shield OFF/ON without requiring a browser restart. When `reload_after` is true, reloads
    /// ignoring cache in the same CEF UI closure so the IPC message precedes the new context.
    pub fn notify_shield_state(
        &self,
        global_enabled: Option<bool>,
        host_override: Option<(String, bool)>,
        reload_after: bool,
    ) {
        self.with_browser(move |b| {
            if let Some(frame) = b.main_frame() {
                if let Some(mut msg) =
                    cef::process_message_create(Some(&CefString::from("ixo-shield-update")))
                {
                    if let Some(args) = msg.argument_list() {
                        let global_code = match global_enabled {
                            Some(true) => 1,
                            Some(false) => 0,
                            None => -1,
                        };
                        args.set_int(0, global_code);
                        if let Some((ref host, enabled)) = host_override {
                            let h = host.trim().to_ascii_lowercase();
                            args.set_string(1, Some(&CefString::from(h.as_str())));
                            args.set_int(2, if enabled { 1 } else { 0 });
                        }
                    }
                    frame.send_process_message(ProcessId::RENDERER, Some(&mut msg));
                }
            }
            if reload_after {
                b.reload_ignore_cache();
            }
        });
    }

    pub fn stop(&self) {
        self.stop_load();
    }

    pub fn stop_load(&self) {
        self.with_browser(|b| b.stop_load());
    }

    pub fn set_zoom_level(&self, zoom_level: f64) {
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                host.set_zoom_level(zoom_level);
            }
        });
    }

    pub fn set_audio_muted(&self, muted: bool) {
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                host.set_audio_muted(if muted { 1 } else { 0 });
            }
        });
    }

    pub fn start_download(&self, url: &str) {
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                host.start_download(Some(&CefString::from(url)));
            }
        });
    }

    pub fn execute_js(&self, js: &str) {
        self.with_browser(|b| {
            if let Some(frame) = b.main_frame() {
                let code = CefString::from(js);
                let empty = CefString::from("");
                frame.execute_java_script(Some(&code), Some(&empty), 0);
            }
        });
    }

    pub fn execute_js_in_focused_frame(&self, js: &str) {
        self.with_browser(|b| {
            if let Some(frame) = b.focused_frame().or_else(|| b.main_frame()) {
                let code = CefString::from(js);
                let empty = CefString::from("");
                frame.execute_java_script(Some(&code), Some(&empty), 0);
            }
        });
    }

    pub fn apply_color_scheme(&self, mode: &str) {
        self.execute_js(color_scheme_js(mode));
    }

    pub fn frame_generation(&self) -> u64 {
        self.frame_gen.load(Ordering::Relaxed)
    }

    pub fn set_hidden(&self, hidden: bool) {
        if hidden && self.web_drag.active.load(Ordering::Acquire) {
            finish_web_drag(&self.browser, &self.web_drag, None, 0);
        }
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                host.was_hidden(if hidden { 1 } else { 0 });
                if !hidden {
                    host.was_resized();
                    host.invalidate(PaintElementType::VIEW);
                }
            }
        });
    }

    pub fn set_window_focus(&self, focused: bool) {
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                host.set_focus(if focused { 1 } else { 0 });
            }
        });
    }

    pub fn release_frame_buffer(&self) {
        if let Ok(mut fb) = self.frame.lock() {
            fb.accelerated = None;
            fb.release();
        }
    }

    pub fn set_windowless_frame_rate(&self, fps: i32) {
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                host.set_windowless_frame_rate(fps.clamp(5, 240));
            }
        });
    }

    pub fn exit_fullscreen(&self) {
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                host.exit_fullscreen(1);
            }
        });
    }

    pub fn sync_site_permission(
        &self,
        site_host: &str,
        kind: SitePermissionKind,
        state: PermissionState,
    ) {
        let host_str = site_host.to_string();
        let port = cdp_port();
        let host_for_cdp = host_str.clone();
        let _ = std::thread::Builder::new()
            .name("ixo-cdp-perm".to_string())
            .spawn(move || {
                cdp_mem::set_browser_permission(port, &host_for_cdp, kind, state);
            });
        if kind == SitePermissionKind::Notifications {
            cdp_mem::notify_sw_permission_changed(&host_str, state == PermissionState::Allow);
            let notif_state = match state {
                PermissionState::Allow => "granted",
                PermissionState::Block => "denied",
                PermissionState::Ask => "default",
            };
            self.with_browser(|b| {
                if let Some(frame) = b.main_frame() {
                    if let Some(mut msg) = cef::process_message_create(Some(&CefString::from(
                        "ixo-notif-perm-update",
                    ))) {
                        if let Some(args) = msg.argument_list() {
                            args.set_string(0, Some(&CefString::from(host_str.as_str())));
                            args.set_string(1, Some(&CefString::from(notif_state)));
                        }
                        frame.send_process_message(ProcessId::RENDERER, Some(&mut msg));
                    }
                }
            });
        }
    }

    pub fn invalidate_view(&self) {
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                host.invalidate(PaintElementType::VIEW);
            }
        });
    }

    pub fn find_in_page(&self, query: &str, forward: bool, find_next: bool) {
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                if query.is_empty() {
                    host.stop_finding(1);
                } else {
                    host.find(
                        Some(&CefString::from(query)),
                        if forward { 1 } else { 0 },
                        0,
                        if find_next { 1 } else { 0 },
                    );
                }
            }
        });
    }

    pub fn stop_finding(&self) {
        self.with_browser(|b| {
            if let Some(host) = b.host() {
                host.stop_finding(1);
            }
        });
    }

    /// Asks this tab's Chromium renderer process to invoke `malloc_trim(0)` on Linux GNU,
    /// returning freed glibc arena pages (e.g. from software AV1/VP9 `dav1d`/FFmpeg/Skia
    /// video decoding) back to the OS without disturbing live DOM or JS state.
    pub fn trim_renderer_heap(&self, force: bool) {
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        self.with_browser(|b| {
            if let Some(frame) = b.main_frame() {
                if let Some(mut msg) =
                    cef::process_message_create(Some(&CefString::from("ixo-trim-heap")))
                {
                    if let Some(args) = msg.argument_list() {
                        args.set_int(0, if force { 1 } else { 0 });
                    }
                    frame.send_process_message(ProcessId::RENDERER, Some(&mut msg));
                }
            }
        });
        #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
        let _ = force;
    }

    pub fn close_now(&self) {
        self.closed.store(true, Ordering::SeqCst);
        if self.web_drag.active.swap(false, Ordering::AcqRel) {
            let _ = self.web_drag.tx.send(EngineEvent::WebDragEnded);
            wake_ui_event_loop();
        }
        if let Ok(mut g) = self.web_drag.inner.lock() {
            *g = None;
        }
        unregister_tab_renderer_pid(self.tab_id);
        cancel_pending_permissions_for_tab(self.tab_id);
        self.release_frame_buffer();
        let browser = self
            .browser
            .lock()
            .ok()
            .and_then(|mut g| g.take())
            .map(|sb| sb.0);
        if let Some(b) = browser {
            if let Some(host) = b.host() {
                host.close_dev_tools();
                host.close_browser(1);
            }
        }
    }
}

impl Drop for CefTabHandle {
    fn drop(&mut self) {
        self.close_now();
    }
}

#[cfg(test)]
mod zero_copy_fallback_tests {
    use super::*;

    #[test]
    fn zero_copy_fallback_transitions_once_and_drains_pending() {
        let _ = ZERO_COPY_GPU_INIT.set(());
        ZERO_COPY_GPU_ACTIVE.store(true, Ordering::Release);
        ZERO_COPY_FALLBACK_PENDING.store(false, Ordering::Release);
        ZERO_COPY_FALLBACK_RECREATE.store(false, Ordering::Release);

        assert!(is_zero_copy_gpu_enabled());
        assert!(take_zero_copy_fallback_pending().is_none());

        trigger_zero_copy_fallback("test driver mismatch", true);
        assert!(!is_zero_copy_gpu_enabled());

        let pending = take_zero_copy_fallback_pending();
        assert!(pending.is_some());
        let (_reason, needs_recreate) = pending.unwrap();
        assert!(needs_recreate);

        // Subsequent triggers after fallback are no-ops and do not re-queue pending state.
        trigger_zero_copy_fallback("second error", true);
        assert!(take_zero_copy_fallback_pending().is_none());
    }

    #[test]
    fn web_drag_cursor_and_drop_rules_match_cef_ops() {
        use cef::sys::cef_drag_operations_mask_t as D;

        assert_eq!(drag_op_to_cursor_code(D::DRAG_OPERATION_NONE), 10);
        assert_eq!(drag_op_to_cursor_code(D::DRAG_OPERATION_COPY), 15);
        assert_eq!(drag_op_to_cursor_code(D::DRAG_OPERATION_LINK), 14);
        assert_eq!(drag_op_to_cursor_code(D::DRAG_OPERATION_MOVE), 5);
        assert_eq!(drag_op_to_cursor_code(D::DRAG_OPERATION_GENERIC), 5);

        assert!(should_drop_web_drag(true, true, D::DRAG_OPERATION_MOVE));
        assert!(should_drop_web_drag(true, true, D::DRAG_OPERATION_COPY));
        assert!(!should_drop_web_drag(true, true, D::DRAG_OPERATION_NONE));
        assert!(!should_drop_web_drag(false, true, D::DRAG_OPERATION_MOVE));
        assert!(!should_drop_web_drag(true, false, D::DRAG_OPERATION_MOVE));
    }

    #[test]
    fn web_drag_preview_tints_alpha_and_downsamples_oversized_bitmaps() {
        // 4x2 native card stays 4x2 with ~86% alpha translucency.
        let small = vec![255u8; 4 * 2 * 4];
        let (rgba, w, h, hx, hy) =
            build_web_drag_rgba_preview(&small, 4, 2, 3, 1).expect("small preview");
        assert_eq!((w, h), (4, 2));
        assert_eq!(rgba.len(), 4 * 2 * 4);
        assert_eq!(rgba[3], 220);
        assert_eq!((hx, hy), (3.0, 1.0));

        // 1120x720 image downsamples 2x to 560x360 and halves hotspot cleanly.
        let big = vec![200u8; 1120 * 720 * 4];
        let (rgba2, w2, h2, hx2, hy2) =
            build_web_drag_rgba_preview(&big, 1120, 720, 100, 40).expect("big preview");
        assert_eq!((w2, h2), (560, 360));
        assert_eq!(rgba2.len(), 560 * 360 * 4);
        assert_eq!((hx2, hy2), (50.0, 20.0));
    }
}

#[cfg(test)]
mod popup_tests {
    use super::*;

    #[test]
    fn sign_in_popups_keep_their_opener() {
        let popup = WindowOpenDisposition::NEW_POPUP;
        let tab = WindowOpenDisposition::NEW_FOREGROUND_TAB;
        let bg = WindowOpenDisposition::NEW_BACKGROUND_TAB;
        assert!(wants_native_popup(popup, "colab.research.google.com", "https://accounts.google.com/o/oauth2/auth"));
        assert!(wants_native_popup(tab, "colab.research.google.com", "https://accounts.google.com/signin"));
        assert!(wants_native_popup(tab, "colab.research.google.com", "https://colab.research.google.com/auth"));
        assert!(!wants_native_popup(tab, "news.example", "https://other.example/article"));
        assert!(!wants_native_popup(bg, "colab.research.google.com", "https://accounts.google.com/"));
        assert!(!wants_native_popup(popup, "a.example", "javascript:alert(1)"));
        assert!(is_sign_in_host("login.microsoftonline.com"));
        assert!(!is_sign_in_host("notgithub.com"));
    }

    #[test]
    fn chromium_feature_flags_include_verified_perf_flags_and_exclude_rejected_ones() {
        for is_linux in [false, true] {
            let enabled = chromium_enabled_features(is_linux);
            assert!(enabled.contains("IntensiveWakeUpThrottling"));
            assert!(enabled.contains("QuickIntensiveWakeUpThrottlingAfterLoading"));
            assert!(enabled.contains("MemoryPurgeInBackground"));
            assert!(enabled.contains("MemoryPurgeOnFreeze"));

            let disabled = chromium_disabled_features(is_linux, false, false);
            for required in [
                "FencedFrames",
                "SpeculationRulesPrefetchFuture",
                "SpeculationRulesPointerHoverHeuristics",
                "PreloadingHeuristicsMLModel",
            ] {
                assert!(disabled.contains(required), "missing {required}");
            }
            for rejected in ["PaintHolding", "Spellcheck", "ScreenAI"] {
                assert!(!disabled.contains(rejected), "unexpected {rejected}");
            }
        }
        assert!(chromium_disabled_features(true, true, false).ends_with(",Vulkan"));
        assert!(!chromium_disabled_features(true, false, false).contains("Vulkan"));
        assert!(chromium_disabled_features(true, false, false).contains("VaapiVideoDecoder"));
        assert!(!chromium_disabled_features(true, false, true).contains("VaapiVideoDecoder"));
    }

    #[test]
    fn frame_buffer_release_clears_cpu_and_accelerated_state() {
        let mut fb = FrameBuffer {
            width: 1920,
            height: 1080,
            bgra: vec![42u8; 64],
            accelerated: None,
            generation: 7,
            edge_rgb: [0.1, 0.2, 0.3],
            dirty_y_min: 10,
            dirty_y_max: 200,
            dirty_rects: vec![(0, 0, 100, 100)],
            full_dirty: false,
            skipped_blanks: 0,
            popup_visible: true,
            popup_rect: PopupRect {
                x: 10,
                y: 20,
                width: 120,
                height: 80,
            },
            popup_bgra: vec![9u8; 32],
            popup_width: 120,
            popup_height: 80,
            popup_accelerated: None,
            popup_generation: 3,
        };
        #[cfg(target_os = "linux")]
        {
            fb.accelerated = Some(AcceleratedFrame {
                planes: Vec::new(),
                format: cef::sys::cef_color_type_t::CEF_COLOR_TYPE_BGRA_8888,
                modifier: 0,
                width: 1920,
                height: 1080,
            });
        }
        fb.release();
        assert!(fb.bgra.is_empty());
        assert!(fb.accelerated.is_none());
        assert_eq!((fb.width, fb.height), (0, 0));
        assert!(fb.dirty_rects.is_empty());
        assert!(fb.full_dirty);
        assert!(!fb.popup_visible);
        assert!(fb.popup_bgra.is_empty());
        assert!(fb.popup_accelerated.is_none());
        assert_eq!((fb.popup_width, fb.popup_height), (0, 0));
    }

    #[test]
    fn wake_ui_event_loop_wakes_frame_ready_stream() {
        use iced::futures::Stream;
        use std::sync::atomic::AtomicUsize;
        use std::task::{Context, Poll, Wake, Waker};

        struct CountingWaker(AtomicUsize);
        impl Wake for CountingWaker {
            fn wake(self: Arc<Self>) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
            fn wake_by_ref(self: &Arc<Self>) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }

        let counter = Arc::new(CountingWaker(AtomicUsize::new(0)));
        let waker = Waker::from(counter.clone());
        let mut cx = Context::from_waker(&waker);
        let stream = frame_ready_stream();
        let mut stream = std::pin::pin!(stream);

        // Drain any pre-existing wake flag from parallel tests and register our waker.
        let _ = stream.as_mut().poll_next(&mut cx);
        let before = counter.0.load(Ordering::SeqCst);

        wake_ui_event_loop();
        assert!(counter.0.load(Ordering::SeqCst) > before);
        assert_eq!(stream.as_mut().poll_next(&mut cx), Poll::Ready(Some(())));
    }

    #[test]
    fn notification_bridge_boot_js_prunes_permission_statuses() {
        let js = build_notification_bridge_boot_js();
        assert!(js.contains("prunePermStatuses"));
        assert!(js.contains("WeakRef"));
        assert!(js.contains("MAX_PERM_STATUSES"));
    }

    #[test]
    fn renderer_pid_registry_tracks_and_cleans_tab_owners() {
        let tid = 9_999_001u64;
        let dt_tid = 9_999_002u64;
        register_tab_renderer_pid(tid, 54321, "web.whatsapp.com".to_string(), false);
        register_tab_renderer_pid(dt_tid, 54322, "devtools".to_string(), true);

        let snap = renderer_pid_snapshot();
        assert_eq!(snap.get(&tid), Some(&(54321, "web.whatsapp.com".to_string())));

        let owners = pid_owners_snapshot();
        assert!(owners
            .get(&54321)
            .map(|v| v.iter().any(|(id, h, dt)| *id == tid && h == "web.whatsapp.com" && !dt))
            .unwrap_or(false));
        assert!(owners
            .get(&54322)
            .map(|v| v.iter().any(|(id, h, dt)| *id == dt_tid && h == "devtools" && *dt))
            .unwrap_or(false));

        unregister_tab_renderer_pid(tid);
        unregister_tab_renderer_pid(dt_tid);
        assert!(!renderer_pid_snapshot().contains_key(&tid));
        assert!(!renderer_pid_snapshot().contains_key(&dt_tid));
    }

    #[test]
    fn host_scoped_boot_script_matchers_are_exact() {
        assert!(is_youtube_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert!(is_youtube_url("https://music.youtube.com/"));
        assert!(!is_youtube_url("https://notyoutube.com/"));
        assert!(!is_youtube_url("https://web.whatsapp.com/"));

        assert!(is_youtube_stealth_target("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert!(is_youtube_stealth_target("https://music.youtube.com/"));
        assert!(!is_youtube_stealth_target("https://accounts.youtube.com/ServiceLogin"));
        assert!(!is_youtube_stealth_target("https://consent.youtube.com/m"));
        assert!(!is_youtube_stealth_target("https://studio.youtube.com/"));

        assert!(is_webstore_url("https://chromewebstore.google.com/detail/ublock/abc"));
        assert!(is_webstore_url("https://chrome.google.com/webstore/detail/abc"));
        assert!(!is_webstore_url("https://chrome.google.com/other"));
        assert!(!is_webstore_url("https://github.com/"));
    }

    #[test]
    fn renderer_shield_config_respects_global_and_per_site_updates() {
        let mut cfg = RendererBrowserConfig {
            shield: true,
            disabled_shield_hosts: HashSet::new(),
            wayland_share: false,
            is_devtools: false,
            notif_perms: HashMap::new(),
        };
        assert!(cfg.is_shield_active_for_url("https://www.youtube.com/watch?v=abc"));

        // Per-site disable turns Shield OFF for www.youtube.com while keeping global Shield ON.
        cfg.apply_shield_update(-1, "WWW.YOUTUBE.COM", false);
        assert!(cfg.shield);
        assert!(!cfg.is_shield_active_for_url("https://www.youtube.com/watch?v=abc"));
        assert!(cfg.is_shield_active_for_url("https://music.youtube.com/"));

        // Per-site re-enable restores it.
        cfg.apply_shield_update(-1, "www.youtube.com", true);
        assert!(cfg.is_shield_active_for_url("https://www.youtube.com/watch?v=abc"));

        // Global disable turns Shield OFF everywhere.
        cfg.apply_shield_update(0, "", false);
        assert!(!cfg.is_shield_active_for_url("https://www.youtube.com/watch?v=abc"));
        assert!(!cfg.is_shield_active_for_url("https://example.com/"));
    }

    #[test]
    fn load_error_and_termination_status_format_clear_messages() {
        let (code, detail) = describe_load_error(-105, "ERR_NAME_NOT_RESOLVED");
        assert_eq!(code, "ERR_NAME_NOT_RESOLVED");
        assert!(detail.contains("DNS"));

        let (fallback_code, _) = describe_load_error(-21, "");
        assert_eq!(fallback_code, "ERR_CODE_-21");

        let (crash_code, crash_detail) =
            describe_termination_status(TerminationStatus::PROCESS_OOM, 137, "");
        assert_eq!(crash_code, "RESULT_CODE_OOM");
        assert!(crash_detail.contains("memory"));
        assert!(crash_detail.contains("137"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_renderer_comm_tag_fits_task_comm_limit() {
        let tag = format_renderer_comm_tag(0x1234_5678_9abc_def0);
        assert!(tag.starts_with("ixoR"));
        assert_eq!(tag.len(), 12);
        assert!(tag.len() <= 15);
        assert!(tag.is_ascii());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_vulkan_icd_selector_pins_igpu_on_hybrid_and_preserves_nvidia_only() {
        use std::path::PathBuf;
        let hybrid_icds = vec![
            PathBuf::from("/usr/share/vulkan/icd.d/nvidia_icd.json"),
            PathBuf::from("/usr/share/vulkan/icd.d/intel_icd.json"),
            PathBuf::from("/usr/share/vulkan/icd.d/intel_hasvk_icd.json"),
        ];
        // Hybrid Intel + NVIDIA under low-power preference: selects Intel ICDs only.
        let (has_hw, pinned) = select_linux_vulkan_icds(
            &["0x8086".into(), "0x10de".into()],
            &hybrid_icds,
            true,
        );
        assert!(has_hw);
        assert_eq!(
            pinned.as_deref(),
            Some("/usr/share/vulkan/icd.d/intel_hasvk_icd.json:/usr/share/vulkan/icd.d/intel_icd.json")
        );

        // High-power preference leaves VK_DRIVER_FILES untouched.
        let (has_hw_hi, pinned_hi) = select_linux_vulkan_icds(
            &["0x8086".into(), "0x10de".into()],
            &hybrid_icds,
            false,
        );
        assert!(has_hw_hi);
        assert!(pinned_hi.is_none());

        // NVIDIA-only desktop leaves VK_DRIVER_FILES untouched.
        let nv_only = vec![PathBuf::from("/usr/share/vulkan/icd.d/nvidia_icd.json")];
        let (has_nv, pinned_nv) = select_linux_vulkan_icds(&["0x10de".into()], &nv_only, true);
        assert!(has_nv);
        assert!(pinned_nv.is_none());

        // Software-only lavapipe ICD does not force hardware Vulkan backend.
        let sw_only = vec![PathBuf::from("/usr/share/vulkan/icd.d/lvp_icd.x86_64.json")];
        let (has_sw, pinned_sw) = select_linux_vulkan_icds(&[], &sw_only, true);
        assert!(!has_sw);
        assert!(pinned_sw.is_none());
    }

    #[test]
    fn youtube_stealth_script_masks_native_tostring_and_preserves_tracking_param_integrity() {
        let js = include_str!("youtube_ads.js");
        assert!(js.contains("[native code]"));
        assert!(js.contains("google_ad_status"));
        assert!(js.contains("bkaEnforcementMessageViewModel"));
        assert!(js.contains("enforcementMessageViewModel"));
        assert!(js.contains("ytd-enforcement-message-view-model"));
        assert!(js.contains("__ixoYtStealth"));
        // Regression guard: never strip `bkaEnforcementMessageViewModel` /
        // `enforcementMessageViewModel` from `playerResponse.auxiliaryUi.messageRenderers`,
        // which fails YouTube's `trackingParam` checksum and triggers error `282054944`.
        assert!(!js.contains("delete msgRenderers.bkaEnforcementMessageViewModel"));
        assert!(!js.contains("delete msgRenderers.enforcementMessageViewModel"));
        assert!(!js.contains("delete obj.bkaEnforcementMessageViewModel"));
        // Regression guard: never wrap `JSON.parse` globally (caught by YouTube's `yCX()`
        // honeypot) and guard `Response.prototype.json` by `isRealYoutubeUrl` (avoiding
        // `fUS()` `data:` URI honeypots) without self-shadowing recursion.
        assert!(!js.contains("JSON.parse ="));
        assert!(js.contains("isRealYoutubeUrl"));
        assert!(js.contains("origResponseJson.apply"));
        assert!(!js.contains("return json.apply("));

        let fill = build_password_autofill_js("muh.caesar", "p@ss\"'\\123");
        assert!(fill.contains("HTMLInputElement.prototype"));
        assert!(fill.contains("\"muh.caesar\""));
        assert!(fill.contains("\"p@ss\\\"'\\\\123\""));
        assert!(PASSWORD_CAPTURE_JS.contains("__IXO_PW_FOCUS__:"));
        assert!(PASSWORD_CAPTURE_JS.contains("__IXO_PW_BLUR__"));
    }

    #[test]
    fn format_linux_notification_handles_dm_group_multiline_and_internal() {
        // WhatsApp Web DM: sender + message + origin visible immediately.
        assert_eq!(
            format_linux_notification("Budi", "Halo bro", "web.whatsapp.com"),
            ("Budi · web.whatsapp.com".to_string(), "Halo bro".to_string())
        );

        // WhatsApp Web Group (classic): group in title, sender: message in body.
        assert_eq!(
            format_linux_notification(
                "02M | Orang orangan",
                "mahardikuy: gas mabar",
                "web.whatsapp.com"
            ),
            (
                "02M | Orang orangan · web.whatsapp.com".to_string(),
                "mahardikuy: gas mabar".to_string()
            )
        );

        // WhatsApp Web Group (multiline title + multiline body): flattened cleanly so
        // 1-line collapsed notification daemons never hide the message behind `origin\n\n`.
        assert_eq!(
            format_linux_notification(
                "02M | Orang orangan\nmahardikuy",
                "baris 1\nbaris 2",
                "web.whatsapp.com"
            ),
            (
                "02M | Orang orangan — mahardikuy · web.whatsapp.com".to_string(),
                "baris 1 · baris 2".to_string()
            )
        );

        // Empty body puts host in body instead of duplicating.
        assert_eq!(
            format_linux_notification("HIMPUNAN MAHASIGMA", "", "web.whatsapp.com"),
            ("HIMPUNAN MAHASIGMA".to_string(), "web.whatsapp.com".to_string())
        );

        // Internal Ixo notifications omit `ixo.local`.
        assert_eq!(
            format_linux_notification("Download complete", "file.zip", "ixo.local"),
            ("Download complete".to_string(), "file.zip".to_string())
        );
    }

    #[test]
    fn sw_notif_shim_uses_cdp_binding_with_window_fallback() {
        let shim = cdp_mem::SW_NOTIF_SHIM_JS;
        assert!(shim.contains("self.__ixoSwNotify"));
        assert!(shim.contains("ServiceWorkerRegistration.prototype"));
        assert!(shim.contains("showNotification"));
        assert!(shim.contains("__ixoSwNotif"));
        assert!(shim.contains("v:4"));
    }

    #[test]
    fn collects_chromium_granted_notification_hosts_only() {
        assert_eq!(
            extract_host_from_chromium_content_setting_pattern("https://web.whatsapp.com:443,*"),
            Some("web.whatsapp.com".to_string())
        );
        assert_eq!(
            extract_host_from_chromium_content_setting_pattern("https://[*.]discord.com:443,*"),
            Some("discord.com".to_string())
        );
        assert_eq!(extract_host_from_chromium_content_setting_pattern("*"), None);

        let dir = std::env::temp_dir().join(format!("ixo_pref_notif_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Default")).unwrap();
        std::fs::write(
            dir.join("Default").join("Preferences"),
            r#"{
                "profile": {
                    "content_settings": {
                        "exceptions": {
                            "notifications": {
                                "https://web.whatsapp.com:443,*": { "setting": 1 },
                                "https://spam.example:443,*": { "setting": 2 },
                                "https://discord.com:443,*": { "setting": 1 }
                            }
                        }
                    }
                }
            }"#,
        )
        .unwrap();
        let mut hosts = collect_chromium_granted_notification_hosts(&dir);
        hosts.sort();
        assert_eq!(
            hosts,
            vec!["discord.com".to_string(), "web.whatsapp.com".to_string()]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_notif_icon_materializes_valid_png() {
        let dir = std::env::temp_dir().join(format!("ixo_notif_icon_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let icon_path = materialize_linux_notif_icon_in(&dir)
            .expect("materialized ixo.png must be created in temp dir");
        let bytes = std::fs::read(&icon_path).expect("materialized ixo.png must exist on disk");
        assert_eq!(&bytes[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        // Second call is idempotent and returns the same path.
        assert_eq!(materialize_linux_notif_icon_in(&dir).as_ref(), Some(&icon_path));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn auto_cache_hygiene_cleans_on_upgrade_and_size_caps_without_touching_logins() {
        let dir = std::env::temp_dir().join(format!("ixo_cache_hygiene_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let def = dir.join("Default");
        std::fs::create_dir_all(def.join("Cache")).unwrap();
        std::fs::create_dir_all(def.join("Code Cache")).unwrap();
        std::fs::create_dir_all(def.join("GPUCache")).unwrap();
        std::fs::create_dir_all(def.join("Service Worker").join("CacheStorage")).unwrap();
        std::fs::create_dir_all(def.join("Service Worker").join("ScriptCache")).unwrap();
        std::fs::create_dir_all(def.join("Service Worker").join("Database")).unwrap();
        std::fs::write(def.join("Cookies"), b"keep-cookies").unwrap();
        std::fs::write(def.join("Preferences"), b"{}").unwrap();
        std::fs::write(def.join("Cache").join("a"), vec![1u8; 32]).unwrap();
        std::fs::write(def.join("Code Cache").join("b"), vec![2u8; 32]).unwrap();
        std::fs::write(def.join("GPUCache").join("c"), vec![3u8; 16]).unwrap();
        std::fs::write(
            def.join("Service Worker").join("CacheStorage").join("d"),
            vec![4u8; 64],
        )
        .unwrap();
        std::fs::write(
            def.join("Service Worker").join("ScriptCache").join("e"),
            vec![5u8; 32],
        )
        .unwrap();

        // Same version with plenty of headroom -> nothing removed.
        maintain_cef_profile_caches_with_limits(
            &dir, "1.8.14", "1.8.14", 1024, 1024, 2048, 1024, 1024,
        );
        assert!(def.join("Code Cache").exists());
        assert!(def.join("Service Worker").join("CacheStorage").exists());

        // Version upgrade -> clears Code Cache, GPUCache, SW CacheStorage & ScriptCache, keeps Cookies/Preferences/SW Database.
        maintain_cef_profile_caches_with_limits(
            &dir, "1.8.15", "1.8.14", 1024, 1024, 2048, 1024, 1024,
        );
        assert!(!def.join("Code Cache").exists());
        assert!(!def.join("GPUCache").exists());
        assert!(!def.join("Service Worker").join("CacheStorage").exists());
        assert!(!def.join("Service Worker").join("ScriptCache").exists());
        assert!(def.join("Service Worker").join("Database").exists());
        assert!(def.join("Cache").exists());
        assert_eq!(std::fs::read(def.join("Cookies")).unwrap(), b"keep-cookies");
        assert_eq!(std::fs::read(def.join("Preferences")).unwrap(), b"{}");

        // Same version but oversized caches -> automatically pruned while keeping Cookies/Preferences.
        std::fs::create_dir_all(def.join("Code Cache")).unwrap();
        std::fs::write(def.join("Code Cache").join("big"), vec![9u8; 200]).unwrap();
        std::fs::create_dir_all(def.join("Service Worker").join("CacheStorage")).unwrap();
        std::fs::write(
            def.join("Service Worker").join("CacheStorage").join("big"),
            vec![9u8; 200],
        )
        .unwrap();
        maintain_cef_profile_caches_with_limits(
            &dir, "1.8.15", "1.8.15", 50, 50, 100, 50, 16,
        );
        assert!(!def.join("Cache").exists());
        assert!(!def.join("Code Cache").exists());
        assert!(!def.join("Service Worker").exists());
        assert_eq!(std::fs::read(def.join("Cookies")).unwrap(), b"keep-cookies");
        assert_eq!(std::fs::read(def.join("Preferences")).unwrap(), b"{}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_origin_url_extraction_handles_http_https_ports_and_paths() {
        assert_eq!(
            cdp_mem::origin_from_url("https://www.youtube.com/watch?v=QtqXuLfINvk&t=3s"),
            Some("https://www.youtube.com".to_string())
        );
        assert_eq!(
            cdp_mem::origin_from_url("http://localhost:3000/app#home"),
            Some("http://localhost:3000".to_string())
        );
        assert_eq!(cdp_mem::origin_from_url("ixo://settings"), None);
        assert_eq!(cdp_mem::origin_from_url("not-a-url"), None);

        let targets = vec![
            serde_json::json!({ "id": "sw1", "type": "service_worker", "url": "https://www.youtube.com/sw.js" }),
            serde_json::json!({ "id": "p1", "type": "page", "url": "https://github.com/" }),
            serde_json::json!({ "id": "p2", "type": "page", "url": "https://www.youtube.com/watch?v=abc" }),
        ];
        assert_eq!(
            cdp_mem::pick_page_target_for_origin(&targets, "https://www.youtube.com")
                .and_then(|t| t.get("id"))
                .and_then(|v| v.as_str()),
            Some("p2")
        );
        assert_eq!(
            cdp_mem::pick_page_target_for_origin(&targets, "https://other.example")
                .and_then(|t| t.get("id"))
                .and_then(|v| v.as_str()),
            Some("p1")
        );

        assert_eq!(cdp_mem::registrable_domain("www.youtube.com"), "youtube.com");
        assert_eq!(cdp_mem::registrable_domain("music.youtube.com"), "youtube.com");
        assert_eq!(cdp_mem::registrable_domain("berdampak.widyatama.ac.id"), "widyatama.ac.id");
        assert_eq!(cdp_mem::registrable_domain("localhost"), "localhost");
        assert!(cdp_mem::cookie_matches_base_domain(".youtube.com", "youtube.com"));
        assert!(cdp_mem::cookie_matches_base_domain("www.youtube.com", "youtube.com"));
        assert!(cdp_mem::cookie_matches_base_domain("youtube.com", "youtube.com"));
        assert!(!cdp_mem::cookie_matches_base_domain(".google.com", "youtube.com"));
        assert!(!cdp_mem::cookie_matches_base_domain("notyoutube.com", "youtube.com"));
    }
}

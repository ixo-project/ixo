//! Wayland `wl_data_device` file drag-and-drop and clipboard handling.
//!
//! Wayland compositors such as Hyprland route both drag-and-drop and clipboard selection offers
//! only to a client's single/first `wl_data_device` per seat. Keeping DnD and clipboard unified on
//! this single `wl_data_device` avoids creating a competing second `wl_data_device` via
//! `smithay-clipboard`.

use std::ffi::OsString;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::io::{AsRawFd, RawFd};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use sctk::compositor::SurfaceData;
use sctk::data_device_manager::data_device::{DataDeviceData, DataDeviceHandler};
use sctk::data_device_manager::data_offer::{DataOfferHandler, DragOffer, SelectionOffer};
use sctk::data_device_manager::data_source::DataSourceHandler;
use sctk::data_device_manager::WritePipe;
use sctk::reexports::calloop::channel::Sender as CalloopSender;
use sctk::reexports::calloop::PostAction;
use sctk::reexports::client::protocol::wl_data_device::WlDataDevice;
use sctk::reexports::client::protocol::wl_data_device_manager::DndAction;
use sctk::reexports::client::protocol::wl_data_source::WlDataSource;
use sctk::reexports::client::protocol::wl_surface::WlSurface;
use sctk::reexports::client::{Connection, Proxy, QueueHandle};

use crate::dpi::{LogicalPosition, PhysicalPosition};
use crate::event::WindowEvent;
use crate::platform_impl::wayland::state::WinitState;
use crate::platform_impl::wayland::{self, DeviceId, WindowId};

const URI_LIST_MIME: &str = "text/uri-list";
const MAX_URI_LIST_BYTES: usize = 512 * 1024;

const SELF_SOURCE_MIME: &str = "application/x-ixo-clipboard-self";
const CLIPBOARD_MIME_TYPES: [&str; 4] =
    ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", SELF_SOURCE_MIME];
const MAX_CLIPBOARD_BYTES: usize = 16 * 1024 * 1024;
const CLIPBOARD_READ_TIMEOUT_MS: u64 = 500;

#[derive(Default)]
struct SharedClipboard {
    conn: Option<Connection>,
    /// Live `WlDataDevice` owned by winit. We query `DataDeviceData::selection_offer()` on demand
    /// instead of caching a cloned `SelectionOffer`, because `sctk` destroys the previous offer on
    /// `Event::Selection { id: None }` without invoking `DataDeviceHandler::selection`.
    data_device: Option<WlDataDevice>,
    owned_text: Option<String>,
    write_tx: Option<CalloopSender<String>>,
}

fn clipboard_bridge() -> &'static Mutex<SharedClipboard> {
    static BRIDGE: OnceLock<Mutex<SharedClipboard>> = OnceLock::new();
    BRIDGE.get_or_init(|| Mutex::new(SharedClipboard::default()))
}

pub(crate) fn register_clipboard_channel(
    conn: Connection,
    data_device: Option<WlDataDevice>,
    write_tx: CalloopSender<String>,
) {
    let mut bridge = clipboard_bridge().lock().unwrap();
    bridge.conn = Some(conn);
    if data_device.is_some() {
        bridge.data_device = data_device;
    }
    bridge.write_tx = Some(write_tx);
}

pub(crate) fn register_clipboard_data_device(data_device: WlDataDevice) {
    clipboard_bridge().lock().unwrap().data_device = Some(data_device);
}

pub(crate) fn owns_wayland_clipboard() -> bool {
    clipboard_bridge().lock().unwrap().owned_text.is_some()
}

pub(crate) fn write_wayland_clipboard_text(text: String) -> bool {
    let tx = {
        let mut bridge = clipboard_bridge().lock().unwrap();
        bridge.owned_text = Some(text.clone());
        bridge.write_tx.clone()
    };
    if let Some(tx) = tx {
        tx.send(text).is_ok()
    } else {
        false
    }
}

pub(crate) fn read_wayland_clipboard_text() -> Option<String> {
    let (conn, offer) = {
        let bridge = clipboard_bridge().lock().unwrap();
        if let Some(ref owned) = bridge.owned_text {
            return Some(owned.clone());
        }
        let offer = bridge
            .data_device
            .as_ref()
            .and_then(|dd| dd.data::<DataDeviceData>())
            .and_then(|data| data.selection_offer());
        (bridge.conn.clone(), offer)
    };
    if let (Some(conn), Some(offer)) = (conn, offer) {
        // When a live Wayland SelectionOffer exists, trust its advertised MIME types directly
        // (do not fall back to wl-paste if the clipboard holds e.g. an image with no text MIME).
        return read_selection_offer(&conn, &offer);
    }
    fallback_wl_paste()
}

fn set_non_blocking(raw_fd: RawFd) -> std::io::Result<()> {
    let flags = unsafe { libc::fcntl(raw_fd, libc::F_GETFL) };
    if flags < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let res = unsafe { libc::fcntl(raw_fd, libc::F_SETFL, flags | libc::O_NONBLOCK) };
    if res < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

fn is_allowed_text_mime(mime: &str) -> bool {
    matches!(
        mime,
        "text/plain;charset=utf-8" | "text/plain; charset=utf-8" | "UTF8_STRING" | "text/plain"
    )
}

fn offer_is_self_source(offer: &SelectionOffer) -> bool {
    offer.with_mime_types(|mimes| mimes.iter().any(|m| m == SELF_SOURCE_MIME))
}

fn pick_text_mime(offer: &SelectionOffer) -> Option<(String, bool)> {
    offer.with_mime_types(|mimes| {
        for preferred in ["text/plain;charset=utf-8", "text/plain; charset=utf-8"] {
            if mimes.iter().any(|m| m == preferred) {
                return Some((preferred.to_string(), true));
            }
        }
        if mimes.iter().any(|m| m == "UTF8_STRING") {
            return Some(("UTF8_STRING".to_string(), false));
        }
        if mimes.iter().any(|m| m == "text/plain") {
            return Some(("text/plain".to_string(), true));
        }
        None
    })
}

fn read_selection_offer(conn: &Connection, offer: &SelectionOffer) -> Option<String> {
    let (mime, normalize_crlf) = pick_text_mime(offer)?;
    let mut pipe = offer.receive(mime).ok()?;
    let _ = conn.flush();

    let raw_fd = pipe.as_raw_fd();
    set_non_blocking(raw_fd).ok()?;

    let deadline = Instant::now() + Duration::from_millis(CLIPBOARD_READ_TIMEOUT_MS);
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];

    loop {
        match pipe.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let remaining = MAX_CLIPBOARD_BYTES.saturating_sub(buf.len());
                if remaining > 0 {
                    buf.extend_from_slice(&chunk[..n.min(remaining)]);
                }
                if buf.len() >= MAX_CLIPBOARD_BYTES {
                    break;
                }
            },
            Err(err) if err.kind() == ErrorKind::Interrupted => continue,
            Err(err) if err.kind() == ErrorKind::WouldBlock => {
                let now = Instant::now();
                if now >= deadline {
                    break;
                }
                let wait_ms = (deadline - now).as_millis().min(i32::MAX as u128) as libc::c_int;
                let mut pfd = libc::pollfd {
                    fd: raw_fd,
                    events: libc::POLLIN | libc::POLLHUP | libc::POLLERR,
                    revents: 0,
                };
                let ret = unsafe { libc::poll(&mut pfd, 1, wait_ms) };
                if ret <= 0 {
                    if ret < 0 && std::io::Error::last_os_error().kind() == ErrorKind::Interrupted {
                        continue;
                    }
                    break;
                }
            },
            Err(_) => break,
        }
    }

    let text = match String::from_utf8(buf) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    };
    let text = if normalize_crlf {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        text
    };
    Some(text)
}

fn fallback_wl_paste() -> Option<String> {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return None;
    }
    for args in [
        &["--no-newline", "--type", "text/plain;charset=utf-8"][..],
        &["--no-newline"][..],
    ] {
        if let Ok(out) = std::process::Command::new("wl-paste").args(args).output() {
            if out.status.success() && !out.stdout.is_empty() {
                if let Ok(s) = String::from_utf8(out.stdout) {
                    return Some(s);
                }
            }
        }
    }
    None
}

impl WinitState {
    pub(crate) fn publish_clipboard_selection(&mut self, text: String) {
        let Some(ref ddm) = self.data_device_manager_state else {
            return;
        };
        let seat = self
            .latest_clipboard_seat
            .as_ref()
            .and_then(|id| self.seats.get(id))
            .filter(|s| s.data_device.is_some())
            .or_else(|| self.seats.values().find(|s| s.data_device.is_some()));
        let Some(seat) = seat else {
            return;
        };
        let Some(data_device) = seat.data_device.as_ref() else {
            return;
        };
        let serial = seat.latest_input_serial;
        let source = ddm.create_copy_paste_source(&self.queue_handle, CLIPBOARD_MIME_TYPES);
        source.set_selection(data_device, serial);
        self.clipboard_sources.push((source, Arc::from(text.into_bytes())));
        let _ = self.wayland_conn.flush();
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DndTarget {
    pub window_id: WindowId,
    pub scale_factor: f64,
    pub x: f64,
    pub y: f64,
}

fn dnd_device_id() -> crate::event::DeviceId {
    crate::event::DeviceId(crate::platform_impl::DeviceId::Wayland(DeviceId))
}

fn offer_has_uri_list(offer: &DragOffer) -> bool {
    offer.with_mime_types(|mimes| mimes.iter().any(|m| m == URI_LIST_MIME))
}

fn decode_percent_bytes(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

#[inline]
fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn parse_uri_list(raw: &[u8]) -> Vec<PathBuf> {
    let text = String::from_utf8_lossy(raw);
    let mut paths = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let rest = if let Some(r) = trimmed.strip_prefix("file://localhost") {
            r
        } else if let Some(r) = trimmed.strip_prefix("file://") {
            r
        } else {
            continue;
        };
        if !rest.starts_with('/') {
            continue;
        }
        let decoded = decode_percent_bytes(rest);
        if !decoded.is_empty() {
            paths.push(PathBuf::from(OsString::from_vec(decoded)));
        }
    }
    paths
}

impl DataDeviceHandler for WinitState {
    fn enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        data_device: &WlDataDevice,
        x: f64,
        y: f64,
        wl_surface: &WlSurface,
    ) {
        let Some(dd_data) = data_device.data::<DataDeviceData>() else {
            return;
        };
        let seat_id = dd_data.seat().id();
        let Some(offer) = dd_data.drag_offer() else {
            return;
        };

        let parent_surface = match wl_surface.data::<SurfaceData>() {
            Some(data) => data.parent_surface().unwrap_or(wl_surface),
            None => wl_surface,
        };
        let window_id = wayland::make_wid(parent_surface);
        let scale_factor = match self.windows.get_mut().get(&window_id) {
            Some(window) => window.lock().unwrap().scale_factor(),
            None => return,
        };

        if offer_has_uri_list(&offer) {
            offer.accept_mime_type(offer.serial, Some(URI_LIST_MIME.to_string()));
            offer.set_actions(DndAction::Copy, DndAction::Copy);

            if let Some(seat_state) = self.seats.get_mut(&seat_id) {
                seat_state.dnd_target = Some(DndTarget { window_id, scale_factor, x, y });
            }

            let position: PhysicalPosition<f64> =
                LogicalPosition::new(x, y).to_physical(scale_factor);
            self.events_sink.push_window_event(
                WindowEvent::CursorMoved { device_id: dnd_device_id(), position },
                window_id,
            );
            self.events_sink.push_window_event(WindowEvent::HoveredFile(PathBuf::new()), window_id);
            self.dispatched_events = true;
        } else {
            offer.accept_mime_type(offer.serial, None);
            offer.set_actions(DndAction::None, DndAction::None);
            if let Some(seat_state) = self.seats.get_mut(&seat_id) {
                seat_state.dnd_target = None;
            }
        }
    }

    fn leave(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, data_device: &WlDataDevice) {
        let Some(dd_data) = data_device.data::<DataDeviceData>() else {
            return;
        };
        let dropped = dd_data.drag_offer().map(|o| o.dropped).unwrap_or(false);
        let seat_id = dd_data.seat().id();
        if let Some(target) = self.seats.get_mut(&seat_id).and_then(|s| s.dnd_target.take()) {
            if !dropped {
                self.events_sink
                    .push_window_event(WindowEvent::HoveredFileCancelled, target.window_id);
                self.dispatched_events = true;
            }
        }
    }

    fn motion(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        data_device: &WlDataDevice,
        x: f64,
        y: f64,
    ) {
        let Some(dd_data) = data_device.data::<DataDeviceData>() else {
            return;
        };
        let seat_id = dd_data.seat().id();
        let Some(target) = self.seats.get_mut(&seat_id).and_then(|s| s.dnd_target.as_mut()) else {
            return;
        };
        target.x = x;
        target.y = y;
        let window_id = target.window_id;
        let scale_factor = target.scale_factor;
        let position: PhysicalPosition<f64> = LogicalPosition::new(x, y).to_physical(scale_factor);
        self.events_sink.push_window_event(
            WindowEvent::CursorMoved { device_id: dnd_device_id(), position },
            window_id,
        );
        self.dispatched_events = true;
    }

    fn selection(
        &mut self,
        conn: &Connection,
        _qh: &QueueHandle<Self>,
        data_device: &WlDataDevice,
    ) {
        let offer = data_device.data::<DataDeviceData>().and_then(|dd| dd.selection_offer());
        let is_self = offer.as_ref().is_some_and(offer_is_self_source);
        let mut bridge = clipboard_bridge().lock().unwrap();
        bridge.conn = Some(conn.clone());
        bridge.data_device = Some(data_device.clone());
        if !is_self {
            bridge.owned_text = None;
        }
    }

    fn drop_performed(
        &mut self,
        conn: &Connection,
        _qh: &QueueHandle<Self>,
        data_device: &WlDataDevice,
    ) {
        let Some(dd_data) = data_device.data::<DataDeviceData>() else {
            return;
        };
        let seat_id = dd_data.seat().id();
        let target = self.seats.get_mut(&seat_id).and_then(|s| s.dnd_target.take());
        let Some(offer) = dd_data.drag_offer() else {
            return;
        };
        let Some(target) = target else {
            offer.destroy();
            return;
        };
        if !offer_has_uri_list(&offer) {
            offer.destroy();
            return;
        }
        let Ok(pipe) = offer.receive(URI_LIST_MIME.to_string()) else {
            offer.destroy();
            return;
        };
        let _ = conn.flush();

        let conn_clone = conn.clone();
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        let _ = self.loop_handle.insert_source(pipe, move |_, file, state| {
            let file_ref = unsafe { file.get_mut() };
            match file_ref.read(&mut chunk) {
                Ok(0) => {
                    let paths = parse_uri_list(&buf);
                    offer.finish();
                    offer.destroy();
                    let _ = conn_clone.flush();
                    if !paths.is_empty() {
                        let position: PhysicalPosition<f64> =
                            LogicalPosition::new(target.x, target.y)
                                .to_physical(target.scale_factor);
                        state.events_sink.push_window_event(
                            WindowEvent::CursorMoved { device_id: dnd_device_id(), position },
                            target.window_id,
                        );
                        for path in paths {
                            state
                                .events_sink
                                .push_window_event(WindowEvent::DroppedFile(path), target.window_id);
                        }
                        state.dispatched_events = true;
                    }
                    PostAction::Remove
                },
                Ok(n) => {
                    let remaining = MAX_URI_LIST_BYTES.saturating_sub(buf.len());
                    if remaining > 0 {
                        buf.extend_from_slice(&chunk[..n.min(remaining)]);
                    }
                    PostAction::Continue
                },
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => PostAction::Continue,
                Err(_) => {
                    offer.destroy();
                    let _ = conn_clone.flush();
                    PostAction::Remove
                },
            }
        });
    }
}

impl DataOfferHandler for WinitState {
    fn source_actions(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        offer: &mut DragOffer,
        _actions: DndAction,
    ) {
        if offer_has_uri_list(offer) {
            offer.set_actions(DndAction::Copy, DndAction::Copy);
        }
    }

    fn selected_action(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _offer: &mut DragOffer,
        _actions: DndAction,
    ) {
    }
}

impl DataSourceHandler for WinitState {
    fn accept_mime(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _source: &WlDataSource,
        _mime: Option<String>,
    ) {
    }

    fn send_request(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        source: &WlDataSource,
        mime: String,
        mut fd: WritePipe,
    ) {
        if !is_allowed_text_mime(&mime) {
            return;
        }
        let Some(contents) = self
            .clipboard_sources
            .iter()
            .rev()
            .find(|(s, _)| s.inner() == source)
            .map(|(_, bytes)| Arc::clone(bytes))
        else {
            return;
        };
        if set_non_blocking(fd.as_raw_fd()).is_err() {
            return;
        }
        let mut written = 0usize;
        while written < contents.len() {
            match fd.write(&contents[written..]) {
                Ok(0) => return,
                Ok(n) => written += n,
                Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                Err(_) => return,
            }
        }
        if written >= contents.len() {
            return;
        }
        let _ = self.loop_handle.insert_source(fd, move |_, file, _| {
            let file = unsafe { file.get_mut() };
            loop {
                if written >= contents.len() {
                    break PostAction::Remove;
                }
                match file.write(&contents[written..]) {
                    Ok(0) => break PostAction::Remove,
                    Ok(n) => {
                        written += n;
                        if written >= contents.len() {
                            break PostAction::Remove;
                        }
                    },
                    Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                    Err(err) if err.kind() == ErrorKind::WouldBlock => break PostAction::Continue,
                    Err(_) => break PostAction::Remove,
                }
            }
        });
    }

    fn cancelled(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, source: &WlDataSource) {
        self.clipboard_sources.retain(|(s, _)| s.inner() != source);
        if self.clipboard_sources.is_empty() {
            clipboard_bridge().lock().unwrap().owned_text = None;
        }
    }

    fn dnd_dropped(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _source: &WlDataSource) {
    }

    fn dnd_finished(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _source: &WlDataSource,
    ) {
    }

    fn action(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _source: &WlDataSource,
        _action: DndAction,
    ) {
    }
}

sctk::delegate_data_device!(WinitState);

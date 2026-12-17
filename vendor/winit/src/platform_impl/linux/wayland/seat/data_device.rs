//! Wayland `wl_data_device` file drag-and-drop handling.

use std::ffi::OsString;
use std::io::Read;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use sctk::compositor::SurfaceData;
use sctk::data_device_manager::data_device::{DataDeviceData, DataDeviceHandler};
use sctk::data_device_manager::data_offer::{DataOfferHandler, DragOffer};
use sctk::data_device_manager::data_source::DataSourceHandler;
use sctk::data_device_manager::WritePipe;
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
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _data_device: &WlDataDevice,
    ) {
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
        _source: &WlDataSource,
        _mime: String,
        _fd: WritePipe,
    ) {
    }

    fn cancelled(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _source: &WlDataSource) {}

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

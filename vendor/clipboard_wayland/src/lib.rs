//! Wayland clipboard provider backed by vendored `winit`'s single `wl_data_device`.
//!
//! Avoids spawning `smithay-clipboard` (which binds a second `wl_data_device` on the same
//! Wayland client/seat and breaks selection delivery on compositors such as Hyprland).

use std::error::Error;
use std::ffi::c_void;
use std::io;

pub struct Clipboard {
    _private: (),
}

impl Clipboard {
    /// Connects to the Wayland clipboard managed by vendored `winit`.
    ///
    /// # Safety
    /// Kept `unsafe` to match upstream `clipboard_wayland::Clipboard::connect`.
    pub unsafe fn connect(_display: *mut c_void) -> Clipboard {
        Clipboard { _private: () }
    }

    pub fn read(&self) -> Result<String, Box<dyn Error>> {
        winit::platform::wayland::read_wayland_clipboard_text()
            .ok_or_else(|| Box::new(io::Error::other("wayland clipboard is empty")) as Box<dyn Error>)
    }

    pub fn read_primary(&self) -> Result<String, Box<dyn Error>> {
        Err(Box::new(io::Error::other("wayland primary selection unavailable")))
    }

    pub fn write(&mut self, data: String) -> Result<(), Box<dyn Error>> {
        if winit::platform::wayland::write_wayland_clipboard_text(data) {
            Ok(())
        } else {
            Err(Box::new(io::Error::other("wayland clipboard channel unavailable")))
        }
    }

    pub fn write_primary(&mut self, _data: String) -> Result<(), Box<dyn Error>> {
        Err(Box::new(io::Error::other("wayland primary selection unavailable")))
    }
}

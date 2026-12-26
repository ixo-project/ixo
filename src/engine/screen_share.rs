//! Native Linux Wayland Screen Share via xdg-desktop-portal ScreenCast + PipeWire.
//!
//! CEF OSR (windowless Alloy runtime) has no Chrome DesktopMediaPicker UI, and on Wayland
//! under `--ozone-platform=x11` Chromium's X11 screen capturer cannot open the desktop portal.
//! This module invokes `org.freedesktop.portal.ScreenCast` via `ashpd` to show the native
//! KDE/GNOME/wlroots monitor & window picker, connects dynamically to `libpipewire-0.3.so.0`
//! (zero build-time C header or libclang dependency), encodes captured frames to JPEG, and
//! pushes them into the requesting page's `getDisplayMedia()` `CanvasCaptureMediaStream`.

use cef::Browser;
// Only the Linux portal capture talks to the page, so the rest of CEF is Linux-only here.
#[cfg(target_os = "linux")]
use cef::{CefString, ImplBrowser, ImplFrame};

#[cfg(target_os = "linux")]
use super::post_to_cef_ui;

#[cfg(target_os = "linux")]
use std::collections::HashMap;
#[cfg(target_os = "linux")]
use std::ffi::{c_char, c_int, c_void, CString};
#[cfg(target_os = "linux")]
use std::os::fd::IntoRawFd;
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "linux")]
use std::sync::{Arc, Mutex, OnceLock};
#[cfg(target_os = "linux")]
use std::time::Instant;

/// Returns `true` when running inside a Linux Wayland session where the native
/// `xdg-desktop-portal` ScreenCast picker should handle `getDisplayMedia()`.
pub fn is_native_wayland_screen_share_available() -> bool {
    #[cfg(target_os = "linux")]
    {
        let wayland_session = std::env::var("XDG_SESSION_TYPE")
            .map(|v| v.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false);
        wayland_session || std::env::var_os("WAYLAND_DISPLAY").is_some()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Boot script injected via `Page.addScriptToEvaluateOnNewDocument` on Linux Wayland.
/// Wraps `navigator.mediaDevices.getDisplayMedia` to invoke Ixo's native OS ScreenCast
/// picker and stream the chosen monitor/window into a CSP-safe `MediaStream`.
pub fn build_screen_share_boot_js() -> &'static str {
    r#"(function(){
if(window.__ixoScreenShareInstalled)return;
window.__ixoScreenShareInstalled=true;
if(!navigator.mediaDevices)return;
var seq=0;
var sessions=Object.create(null);

function b64ToBytes(b64){
  var bin=atob(b64);
  var len=bin.length;
  var out=new Uint8Array(len);
  for(var i=0;i<len;i++)out[i]=bin.charCodeAt(i);
  return out;
}

window.__ixoScreenShareReady=function(id,w,h){
  var s=sessions[id];
  if(!s||s.settled)return;
  s.settled=true;
  if(w>0&&h>0){s.canvas.width=w;s.canvas.height=h;}
  s.ctx.fillStyle='#000';
  s.ctx.fillRect(0,0,s.canvas.width,s.canvas.height);
  var stream=s.canvas.captureStream(24);
  var tracks=stream.getVideoTracks();
  if(tracks&&tracks[0]){
    var tr=tracks[0];
    s.track=tr;
    var origStop=tr.stop.bind(tr);
    tr.stop=function(){
      if(!s.stopped){
        s.stopped=true;
        delete sessions[id];
        try{console.debug('__IXO_SCREENSHARE_STOP__:'+id);}catch(e){}
      }
      return origStop();
    };
    try{
      var origSettings=tr.getSettings?tr.getSettings.bind(tr):null;
      tr.getSettings=function(){
        var st=origSettings?origSettings():{};
        st.width=s.canvas.width;
        st.height=s.canvas.height;
        st.frameRate=24;
        st.aspectRatio=s.canvas.height>0?(s.canvas.width/s.canvas.height):(16/9);
        st.displaySurface='monitor';
        st.cursor='always';
        st.resizeMode='none';
        st.deviceId='ixo-screen-'+id;
        return st;
      };
      tr.getCapabilities=function(){
        return {
          width:{min:1,max:4096},
          height:{min:1,max:4096},
          frameRate:{min:1,max:60},
          displaySurface:'monitor',
          cursor:['always'],
          resizeMode:['none'],
          deviceId:'ixo-screen-'+id
        };
      };
      tr.applyConstraints=function(){return Promise.resolve();};
      Object.defineProperty(tr,'label',{configurable:true,get:function(){return 'Screen';}});
    }catch(e){}
  }
  s.resolve(stream);
};

window.__ixoScreenShareReject=function(id,msg){
  var s=sessions[id];
  if(!s||s.settled)return;
  s.settled=true;
  s.stopped=true;
  delete sessions[id];
  s.reject(new DOMException(msg||'Permission denied','NotAllowedError'));
};

window.__ixoScreenShareFrame=function(id,w,h,b64){
  var s=sessions[id];
  if(!s||s.stopped||s.decoding)return;
  s.decoding=true;
  try{
    var bytes=b64ToBytes(b64);
    var blob=new Blob([bytes],{type:'image/jpeg'});
    createImageBitmap(blob).then(function(bmp){
      s.decoding=false;
      if(s.stopped){bmp.close();return;}
      if(w>0&&h>0&&(s.canvas.width!==w||s.canvas.height!==h)){
        s.canvas.width=w;
        s.canvas.height=h;
      }
      s.ctx.drawImage(bmp,0,0,s.canvas.width,s.canvas.height);
      bmp.close();
    }).catch(function(){s.decoding=false;});
  }catch(e){s.decoding=false;}
};

window.__ixoScreenShareEnded=function(id){
  var s=sessions[id];
  if(!s)return;
  s.stopped=true;
  delete sessions[id];
  if(s.track){
    try{s.track.stop();}catch(e){}
    try{s.track.dispatchEvent(new Event('ended'));}catch(e){}
  }
};

var nativeGetDisplayMedia=navigator.mediaDevices.getDisplayMedia
  ?navigator.mediaDevices.getDisplayMedia.bind(navigator.mediaDevices):null;

try{
  navigator.mediaDevices.getDisplayMedia=function(_constraints){
    if(_constraints&&_constraints.controller){
      try{_constraints.controller.setFocusBehavior=function(){};}catch(e){}
    }
    return new Promise(function(resolve,reject){
      var id=++seq;
      var canvas=document.createElement('canvas');
      canvas.width=1280;
      canvas.height=720;
      var ctx=canvas.getContext('2d',{alpha:false});
      sessions[id]={
        canvas:canvas,
        ctx:ctx,
        resolve:resolve,
        reject:reject,
        settled:false,
        stopped:false,
        decoding:false,
        track:null
      };
      try{
        console.debug('__IXO_SCREENSHARE_START__:'+id);
      }catch(e){
        delete sessions[id];
        if(nativeGetDisplayMedia){nativeGetDisplayMedia(_constraints).then(resolve,reject);}
        else{reject(new DOMException('Screen capture unavailable','NotSupportedError'));}
      }
    });
  };
}catch(e){}
})();"#
}

#[cfg(not(target_os = "linux"))]
pub fn start_screen_share(_tab_id: u64, _req_id: u64, _browser: Browser) {}

#[cfg(not(target_os = "linux"))]
pub fn stop_screen_share(_tab_id: u64, _req_id: u64) {}

#[cfg(not(target_os = "linux"))]
pub fn stop_tab_screen_shares(_tab_id: u64) {}

/// True while Ixo's own Linux screen capture runs for some tab.
#[cfg(not(target_os = "linux"))]
pub fn any_active() -> bool {
    false
}

#[cfg(target_os = "linux")]
pub fn any_active() -> bool {
    sessions_map().lock().map(|m| !m.is_empty()).unwrap_or(true)
}

#[cfg(target_os = "linux")]
struct SendBrowserHandle(Browser);
#[cfg(target_os = "linux")]
unsafe impl Send for SendBrowserHandle {}

#[cfg(target_os = "linux")]
impl Clone for SendBrowserHandle {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

#[cfg(target_os = "linux")]
struct ActiveSession {
    tab_id: u64,
    stop_flag: Arc<AtomicBool>,
}

#[cfg(target_os = "linux")]
static ACTIVE_SESSIONS: OnceLock<Mutex<HashMap<(u64, u64), ActiveSession>>> = OnceLock::new();

#[cfg(target_os = "linux")]
fn sessions_map() -> &'static Mutex<HashMap<(u64, u64), ActiveSession>> {
    ACTIVE_SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(target_os = "linux")]
fn eval_in_browser(browser: &SendBrowserHandle, js: String) {
    let b = browser.clone();
    post_to_cef_ui(move || {
        if let Some(frame) = b.0.main_frame() {
            let code = CefString::from(js.as_str());
            let url = CefString::from("ixo://screen-share");
            frame.execute_java_script(Some(&code), Some(&url), 0);
        }
    });
}

#[cfg(target_os = "linux")]
pub fn stop_screen_share(tab_id: u64, req_id: u64) {
    if let Ok(mut map) = sessions_map().lock() {
        if let Some(sess) = map.remove(&(tab_id, req_id)) {
            sess.stop_flag.store(true, Ordering::SeqCst);
        }
    }
}

#[cfg(target_os = "linux")]
pub fn stop_tab_screen_shares(tab_id: u64) {
    if let Ok(mut map) = sessions_map().lock() {
        let keys: Vec<(u64, u64)> = map
            .iter()
            .filter(|(_, s)| s.tab_id == tab_id)
            .map(|(k, _)| *k)
            .collect();
        for k in keys {
            if let Some(sess) = map.remove(&k) {
                sess.stop_flag.store(true, Ordering::SeqCst);
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub fn start_screen_share(tab_id: u64, req_id: u64, browser: Browser) {
    let stop_flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut map) = sessions_map().lock() {
        map.insert(
            (tab_id, req_id),
            ActiveSession {
                tab_id,
                stop_flag: stop_flag.clone(),
            },
        );
    }
    let handle = SendBrowserHandle(browser);
    std::thread::spawn(move || {
        run_screen_share_worker(tab_id, req_id, handle, stop_flag);
    });
}

#[cfg(target_os = "linux")]
fn run_screen_share_worker(
    tab_id: u64,
    req_id: u64,
    browser: SendBrowserHandle,
    stop_flag: Arc<AtomicBool>,
) {
    let result = pollster::block_on(async {
        use ashpd::desktop::screencast::{CursorMode, Screencast, SourceType};
        use ashpd::desktop::PersistMode;

        let proxy = Screencast::new().await.map_err(|e| format!("ScreenCast portal: {e}"))?;
        let session = proxy
            .create_session()
            .await
            .map_err(|e| format!("CreateSession: {e}"))?;
        proxy
            .select_sources(
                &session,
                CursorMode::Embedded,
                SourceType::Monitor | SourceType::Window,
                false,
                None,
                PersistMode::DoNot,
            )
            .await
            .map_err(|e| format!("SelectSources: {e}"))?;
        let response = proxy
            .start(&session, None)
            .await
            .map_err(|e| format!("Start: {e}"))?
            .response()
            .map_err(|e| format!("User cancelled or portal error: {e}"))?;
        let stream = response
            .streams()
            .first()
            .ok_or_else(|| "No screen or window selected".to_string())?;
        let node_id = stream.pipe_wire_node_id();
        let initial_size = stream.size().unwrap_or((1280, 720));
        let pw_fd = proxy
            .open_pipe_wire_remote(&session)
            .await
            .map_err(|e| format!("OpenPipeWireRemote: {e}"))?;
        Ok::<_, String>((session, node_id, initial_size, pw_fd))
    });

    let (portal_session, node_id, (init_w, init_h), pw_fd) = match result {
        Ok(ok) => ok,
        Err(err) => {
            if super::debug_media_enabled() {
                eprintln!("[ixo][screenshare] portal aborted: {err}");
            }
            let msg_json = serde_json::to_string(&err).unwrap_or_else(|_| "\"Cancelled\"".into());
            eval_in_browser(
                &browser,
                format!("window.__ixoScreenShareReject&&window.__ixoScreenShareReject({req_id},{msg_json});"),
            );
            stop_screen_share(tab_id, req_id);
            return;
        }
    };

    if stop_flag.load(Ordering::SeqCst) {
        let _ = pollster::block_on(portal_session.close());
        return;
    }

    let src_w = init_w.max(320) as u32;
    let src_h = init_h.max(180) as u32;
    let (ready_w, ready_h) = clamp_dimensions(src_w, src_h);
    if super::debug_media_enabled() {
        eprintln!(
            "[ixo][screenshare] portal granted node_id={node_id} size={src_w}x{src_h} -> stream {ready_w}x{ready_h}"
        );
    }

    if let Err(err) = run_pipewire_capture(
        node_id,
        pw_fd,
        src_w,
        src_h,
        req_id,
        browser.clone(),
        stop_flag.clone(),
    ) {
        if super::debug_media_enabled() {
            eprintln!("[ixo][screenshare] pipewire error: {err}");
        }
        let msg_json = serde_json::to_string(&err).unwrap_or_else(|_| "\"Capture error\"".into());
        eval_in_browser(
            &browser,
            format!("window.__ixoScreenShareReject&&window.__ixoScreenShareReject({req_id},{msg_json});"),
        );
    } else {
        eval_in_browser(
            &browser,
            format!("window.__ixoScreenShareEnded&&window.__ixoScreenShareEnded({req_id});"),
        );
    }

    let _ = pollster::block_on(portal_session.close());
    stop_screen_share(tab_id, req_id);
}

#[cfg(target_os = "linux")]
fn clamp_dimensions(w: u32, h: u32) -> (u32, u32) {
    const MAX_W: u32 = 1280;
    const MAX_H: u32 = 720;
    if w == 0 || h == 0 {
        return (MAX_W, MAX_H);
    }
    if w <= MAX_W && h <= MAX_H {
        return (w & !1, h & !1);
    }
    let scale = (MAX_W as f64 / w as f64).min(MAX_H as f64 / h as f64);
    let out_w = ((w as f64 * scale).round() as u32).max(2) & !1;
    let out_h = ((h as f64 * scale).round() as u32).max(2) & !1;
    (out_w, out_h)
}

// ---------------------------------------------------------------------------
// Minimal zero-build-dep PipeWire 0.3 + SPA 0.2 ABI bindings (runtime dlopen)
// Verified against /usr/include/pipewire-0.3 & /usr/include/spa-0.2 on x86_64.
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
const PW_VERSION_STREAM_EVENTS: u32 = 2;
#[cfg(target_os = "linux")]
const PW_DIRECTION_INPUT: u32 = 0;
#[cfg(target_os = "linux")]
const PW_STREAM_FLAG_AUTOCONNECT: u32 = 1;
#[cfg(target_os = "linux")]
const PW_STREAM_FLAG_MAP_BUFFERS: u32 = 4;
#[cfg(target_os = "linux")]
const PW_STREAM_STATE_ERROR: c_int = -1;
#[cfg(target_os = "linux")]
const PW_STREAM_STATE_UNCONNECTED: c_int = 0;

#[cfg(target_os = "linux")]
const SPA_TYPE_ID: u32 = 3;
#[cfg(target_os = "linux")]
const SPA_TYPE_INT: u32 = 4;
#[cfg(target_os = "linux")]
const SPA_TYPE_RECTANGLE: u32 = 10;
#[cfg(target_os = "linux")]
const SPA_TYPE_FRACTION: u32 = 11;
#[cfg(target_os = "linux")]
const SPA_TYPE_OBJECT: u32 = 15;
#[cfg(target_os = "linux")]
const SPA_TYPE_CHOICE: u32 = 19;

#[cfg(target_os = "linux")]
const SPA_CHOICE_RANGE: u32 = 1;
#[cfg(target_os = "linux")]
const SPA_CHOICE_ENUM: u32 = 3;

#[cfg(target_os = "linux")]
const SPA_TYPE_OBJECT_FORMAT: u32 = 262147;
#[cfg(target_os = "linux")]
const SPA_TYPE_OBJECT_PARAM_BUFFERS: u32 = 262148;
#[cfg(target_os = "linux")]
const SPA_PARAM_ENUM_FORMAT: u32 = 3;
#[cfg(target_os = "linux")]
const SPA_PARAM_FORMAT: u32 = 4;
#[cfg(target_os = "linux")]
const SPA_PARAM_BUFFERS: u32 = 5;

#[cfg(target_os = "linux")]
const SPA_FORMAT_MEDIA_TYPE: u32 = 1;
#[cfg(target_os = "linux")]
const SPA_FORMAT_MEDIA_SUBTYPE: u32 = 2;
#[cfg(target_os = "linux")]
const SPA_FORMAT_VIDEO_FORMAT: u32 = 131073;
#[cfg(target_os = "linux")]
const SPA_FORMAT_VIDEO_SIZE: u32 = 131075;
#[cfg(target_os = "linux")]
const SPA_FORMAT_VIDEO_FRAMERATE: u32 = 131076;

#[cfg(target_os = "linux")]
const SPA_MEDIA_TYPE_VIDEO: u32 = 2;
#[cfg(target_os = "linux")]
const SPA_MEDIA_SUBTYPE_RAW: u32 = 1;

#[cfg(target_os = "linux")]
const SPA_VIDEO_FORMAT_RGBX: u32 = 7;
#[cfg(target_os = "linux")]
const SPA_VIDEO_FORMAT_BGRX: u32 = 8;
#[cfg(target_os = "linux")]
const SPA_VIDEO_FORMAT_RGBA: u32 = 11;
#[cfg(target_os = "linux")]
const SPA_VIDEO_FORMAT_BGRA: u32 = 12;
#[cfg(target_os = "linux")]
const SPA_VIDEO_FORMAT_RGB: u32 = 15;
#[cfg(target_os = "linux")]
const SPA_VIDEO_FORMAT_BGR: u32 = 16;

#[cfg(target_os = "linux")]
const SPA_PARAM_BUFFERS_BUFFERS: u32 = 1;
#[cfg(target_os = "linux")]
const SPA_PARAM_BUFFERS_BLOCKS: u32 = 2;
#[cfg(target_os = "linux")]
const SPA_PARAM_BUFFERS_DATA_TYPE: u32 = 6;
#[cfg(target_os = "linux")]
const SPA_DATA_MEM_PTR: u32 = 1;
#[cfg(target_os = "linux")]
const SPA_DATA_MEM_FD: u32 = 2;
#[cfg(target_os = "linux")]
const SPA_CHUNK_FLAG_CORRUPTED: i32 = 1;

#[cfg(target_os = "linux")]
#[repr(C)]
struct SpaHook {
    _opaque: [u8; 48],
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct PwStreamEvents {
    version: u32,
    _pad: u32,
    destroy: Option<unsafe extern "C" fn(*mut c_void)>,
    state_changed: Option<unsafe extern "C" fn(*mut c_void, c_int, c_int, *const c_char)>,
    control_info: Option<unsafe extern "C" fn(*mut c_void, u32, *const c_void)>,
    io_changed: Option<unsafe extern "C" fn(*mut c_void, u32, *mut c_void, u32)>,
    param_changed: Option<unsafe extern "C" fn(*mut c_void, u32, *const c_void)>,
    add_buffer: Option<unsafe extern "C" fn(*mut c_void, *mut PwBuffer)>,
    remove_buffer: Option<unsafe extern "C" fn(*mut c_void, *mut PwBuffer)>,
    process: Option<unsafe extern "C" fn(*mut c_void)>,
    drained: Option<unsafe extern "C" fn(*mut c_void)>,
    command: Option<unsafe extern "C" fn(*mut c_void, *const c_void)>,
    trigger_done: Option<unsafe extern "C" fn(*mut c_void)>,
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct SpaChunk {
    offset: u32,
    size: u32,
    stride: i32,
    flags: i32,
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct SpaData {
    data_type: u32,
    flags: u32,
    fd: i64,
    mapoffset: u32,
    maxsize: u32,
    data: *mut c_void,
    chunk: *mut SpaChunk,
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct SpaBuffer {
    n_metas: u32,
    n_datas: u32,
    metas: *mut c_void,
    datas: *mut SpaData,
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct PwBuffer {
    buffer: *mut SpaBuffer,
    user_data: *mut c_void,
    size: u64,
    requested: u64,
    time: u64,
}

#[cfg(target_os = "linux")]
struct PipeWireLib {
    pw_init: unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char),
    pw_thread_loop_new: unsafe extern "C" fn(*const c_char, *const c_void) -> *mut c_void,
    pw_thread_loop_destroy: unsafe extern "C" fn(*mut c_void),
    pw_thread_loop_get_loop: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    pw_thread_loop_start: unsafe extern "C" fn(*mut c_void) -> c_int,
    pw_thread_loop_stop: unsafe extern "C" fn(*mut c_void),
    pw_thread_loop_lock: unsafe extern "C" fn(*mut c_void),
    pw_thread_loop_unlock: unsafe extern "C" fn(*mut c_void),
    pw_context_new: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void,
    pw_context_destroy: unsafe extern "C" fn(*mut c_void),
    pw_context_connect_fd:
        unsafe extern "C" fn(*mut c_void, c_int, *mut c_void, usize) -> *mut c_void,
    pw_core_disconnect: unsafe extern "C" fn(*mut c_void) -> c_int,
    pw_properties_new: unsafe extern "C" fn(*const c_char, ...) -> *mut c_void,
    pw_stream_new: unsafe extern "C" fn(*mut c_void, *const c_char, *mut c_void) -> *mut c_void,
    pw_stream_destroy: unsafe extern "C" fn(*mut c_void),
    pw_stream_add_listener:
        unsafe extern "C" fn(*mut c_void, *mut SpaHook, *const PwStreamEvents, *mut c_void),
    pw_stream_connect: unsafe extern "C" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        *mut *const c_void,
        u32,
    ) -> c_int,
    pw_stream_update_params: unsafe extern "C" fn(*mut c_void, *mut *const c_void, u32) -> c_int,
    pw_stream_disconnect: unsafe extern "C" fn(*mut c_void) -> c_int,
    pw_stream_dequeue_buffer: unsafe extern "C" fn(*mut c_void) -> *mut PwBuffer,
    pw_stream_queue_buffer: unsafe extern "C" fn(*mut c_void, *mut PwBuffer) -> c_int,
}

#[cfg(target_os = "linux")]
unsafe impl Sync for PipeWireLib {}
#[cfg(target_os = "linux")]
unsafe impl Send for PipeWireLib {}

#[cfg(target_os = "linux")]
fn load_pipewire() -> Result<&'static PipeWireLib, String> {
    static LIB: OnceLock<Result<PipeWireLib, String>> = OnceLock::new();
    LIB.get_or_init(|| unsafe {
        let name = CString::new("libpipewire-0.3.so.0").unwrap();
        let handle = libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL);
        if handle.is_null() {
            return Err("libpipewire-0.3.so.0 not found".to_string());
        }
        macro_rules! sym {
            ($s:literal, $t:ty) => {{
                let cname = CString::new($s).unwrap();
                let ptr = libc::dlsym(handle, cname.as_ptr());
                if ptr.is_null() {
                    return Err(format!("Missing PipeWire symbol: {}", $s));
                }
                std::mem::transmute::<*mut c_void, $t>(ptr)
            }};
        }
        let lib = PipeWireLib {
            pw_init: sym!("pw_init", unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char)),
            pw_thread_loop_new: sym!(
                "pw_thread_loop_new",
                unsafe extern "C" fn(*const c_char, *const c_void) -> *mut c_void
            ),
            pw_thread_loop_destroy: sym!(
                "pw_thread_loop_destroy",
                unsafe extern "C" fn(*mut c_void)
            ),
            pw_thread_loop_get_loop: sym!(
                "pw_thread_loop_get_loop",
                unsafe extern "C" fn(*mut c_void) -> *mut c_void
            ),
            pw_thread_loop_start: sym!(
                "pw_thread_loop_start",
                unsafe extern "C" fn(*mut c_void) -> c_int
            ),
            pw_thread_loop_stop: sym!("pw_thread_loop_stop", unsafe extern "C" fn(*mut c_void)),
            pw_thread_loop_lock: sym!("pw_thread_loop_lock", unsafe extern "C" fn(*mut c_void)),
            pw_thread_loop_unlock: sym!(
                "pw_thread_loop_unlock",
                unsafe extern "C" fn(*mut c_void)
            ),
            pw_context_new: sym!(
                "pw_context_new",
                unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void
            ),
            pw_context_destroy: sym!("pw_context_destroy", unsafe extern "C" fn(*mut c_void)),
            pw_context_connect_fd: sym!(
                "pw_context_connect_fd",
                unsafe extern "C" fn(*mut c_void, c_int, *mut c_void, usize) -> *mut c_void
            ),
            pw_core_disconnect: sym!(
                "pw_core_disconnect",
                unsafe extern "C" fn(*mut c_void) -> c_int
            ),
            pw_properties_new: sym!(
                "pw_properties_new",
                unsafe extern "C" fn(*const c_char, ...) -> *mut c_void
            ),
            pw_stream_new: sym!(
                "pw_stream_new",
                unsafe extern "C" fn(*mut c_void, *const c_char, *mut c_void) -> *mut c_void
            ),
            pw_stream_destroy: sym!("pw_stream_destroy", unsafe extern "C" fn(*mut c_void)),
            pw_stream_add_listener: sym!(
                "pw_stream_add_listener",
                unsafe extern "C" fn(*mut c_void, *mut SpaHook, *const PwStreamEvents, *mut c_void)
            ),
            pw_stream_connect: sym!(
                "pw_stream_connect",
                unsafe extern "C" fn(*mut c_void, u32, u32, u32, *mut *const c_void, u32) -> c_int
            ),
            pw_stream_update_params: sym!(
                "pw_stream_update_params",
                unsafe extern "C" fn(*mut c_void, *mut *const c_void, u32) -> c_int
            ),
            pw_stream_disconnect: sym!(
                "pw_stream_disconnect",
                unsafe extern "C" fn(*mut c_void) -> c_int
            ),
            pw_stream_dequeue_buffer: sym!(
                "pw_stream_dequeue_buffer",
                unsafe extern "C" fn(*mut c_void) -> *mut PwBuffer
            ),
            pw_stream_queue_buffer: sym!(
                "pw_stream_queue_buffer",
                unsafe extern "C" fn(*mut c_void, *mut PwBuffer) -> c_int
            ),
        };
        (lib.pw_init)(std::ptr::null_mut(), std::ptr::null_mut());
        Ok(lib)
    })
    .as_ref()
    .map_err(|e| e.clone())
}

// ---------------------------------------------------------------------------
// Compact 8-byte-aligned SPA POD builder & video format parser
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
struct PodBuilder {
    buf: Vec<u32>,
}

#[cfg(target_os = "linux")]
impl PodBuilder {
    fn new() -> Self {
        Self {
            buf: Vec::with_capacity(64),
        }
    }

    fn pad8(&mut self) {
        if self.buf.len() % 2 != 0 {
            self.buf.push(0);
        }
    }

    fn start_object(&mut self, obj_type: u32, obj_id: u32) -> usize {
        let idx = self.buf.len();
        self.buf.push(0); // size placeholder
        self.buf.push(SPA_TYPE_OBJECT);
        self.buf.push(obj_type);
        self.buf.push(obj_id);
        idx
    }

    fn end_pod(&mut self, start_idx: usize) {
        let body_bytes = (self.buf.len() - start_idx - 2) * 4;
        self.buf[start_idx] = body_bytes as u32;
        self.pad8();
    }

    fn prop_id(&mut self, key: u32, val: u32) {
        self.buf.push(key);
        self.buf.push(0);
        self.buf.push(4);
        self.buf.push(SPA_TYPE_ID);
        self.buf.push(val);
        self.pad8();
    }

    fn prop_int(&mut self, key: u32, val: i32) {
        self.buf.push(key);
        self.buf.push(0);
        self.buf.push(4);
        self.buf.push(SPA_TYPE_INT);
        self.buf.push(val as u32);
        self.pad8();
    }

    fn prop_choice_enum_ids(&mut self, key: u32, ids: &[u32]) {
        self.buf.push(key);
        self.buf.push(0);
        let pod_idx = self.buf.len();
        self.buf.push(0); // size placeholder
        self.buf.push(SPA_TYPE_CHOICE);
        self.buf.push(SPA_CHOICE_ENUM);
        self.buf.push(0);
        self.buf.push(4); // child.size
        self.buf.push(SPA_TYPE_ID);
        for &id in ids {
            self.buf.push(id);
        }
        self.end_pod(pod_idx);
    }

    fn prop_choice_range_int(&mut self, key: u32, def: i32, min: i32, max: i32) {
        self.buf.push(key);
        self.buf.push(0);
        let pod_idx = self.buf.len();
        self.buf.push(0);
        self.buf.push(SPA_TYPE_CHOICE);
        self.buf.push(SPA_CHOICE_RANGE);
        self.buf.push(0);
        self.buf.push(4);
        self.buf.push(SPA_TYPE_INT);
        self.buf.extend_from_slice(&[def as u32, min as u32, max as u32]);
        self.end_pod(pod_idx);
    }

    fn prop_choice_range_rect(&mut self, key: u32, def: (u32, u32), min: (u32, u32), max: (u32, u32)) {
        self.buf.push(key);
        self.buf.push(0);
        let pod_idx = self.buf.len();
        self.buf.push(0);
        self.buf.push(SPA_TYPE_CHOICE);
        self.buf.push(SPA_CHOICE_RANGE);
        self.buf.push(0);
        self.buf.push(8);
        self.buf.push(SPA_TYPE_RECTANGLE);
        self.buf.extend_from_slice(&[def.0, def.1, min.0, min.1, max.0, max.1]);
        self.end_pod(pod_idx);
    }

    fn prop_choice_range_frac(&mut self, key: u32, def: (u32, u32), min: (u32, u32), max: (u32, u32)) {
        self.buf.push(key);
        self.buf.push(0);
        let pod_idx = self.buf.len();
        self.buf.push(0);
        self.buf.push(SPA_TYPE_CHOICE);
        self.buf.push(SPA_CHOICE_RANGE);
        self.buf.push(0);
        self.buf.push(8);
        self.buf.push(SPA_TYPE_FRACTION);
        self.buf.extend_from_slice(&[def.0, def.1, min.0, min.1, max.0, max.1]);
        self.end_pod(pod_idx);
    }

    fn as_ptr(&self) -> *const c_void {
        self.buf.as_ptr() as *const c_void
    }
}

#[cfg(target_os = "linux")]
fn build_video_format_pod() -> PodBuilder {
    let mut b = PodBuilder::new();
    let obj = b.start_object(SPA_TYPE_OBJECT_FORMAT, SPA_PARAM_ENUM_FORMAT);
    b.prop_id(SPA_FORMAT_MEDIA_TYPE, SPA_MEDIA_TYPE_VIDEO);
    b.prop_id(SPA_FORMAT_MEDIA_SUBTYPE, SPA_MEDIA_SUBTYPE_RAW);
    b.prop_choice_enum_ids(
        SPA_FORMAT_VIDEO_FORMAT,
        &[
            SPA_VIDEO_FORMAT_BGRX,
            SPA_VIDEO_FORMAT_BGRX,
            SPA_VIDEO_FORMAT_BGRA,
            SPA_VIDEO_FORMAT_RGBX,
            SPA_VIDEO_FORMAT_RGBA,
            SPA_VIDEO_FORMAT_RGB,
            SPA_VIDEO_FORMAT_BGR,
        ],
    );
    b.prop_choice_range_rect(SPA_FORMAT_VIDEO_SIZE, (1280, 720), (1, 1), (4096, 4096));
    b.prop_choice_range_frac(SPA_FORMAT_VIDEO_FRAMERATE, (24, 1), (0, 1), (60, 1));
    b.end_pod(obj);
    b
}

#[cfg(target_os = "linux")]
fn build_mem_buffers_pod() -> PodBuilder {
    let mut b = PodBuilder::new();
    let obj = b.start_object(SPA_TYPE_OBJECT_PARAM_BUFFERS, SPA_PARAM_BUFFERS);
    b.prop_choice_range_int(SPA_PARAM_BUFFERS_BUFFERS, 4, 2, 8);
    b.prop_int(SPA_PARAM_BUFFERS_BLOCKS, 1);
    let data_types = (1 << SPA_DATA_MEM_FD) | (1 << SPA_DATA_MEM_PTR);
    b.prop_int(SPA_PARAM_BUFFERS_DATA_TYPE, data_types as i32);
    b.end_pod(obj);
    b
}

#[cfg(target_os = "linux")]
unsafe fn parse_video_format_pod(pod_ptr: *const c_void) -> Option<(u32, u32, u32)> {
    if pod_ptr.is_null() {
        return None;
    }
    let header = std::slice::from_raw_parts(pod_ptr as *const u32, 4);
    let pod_size = header[0] as usize;
    let pod_type = header[1];
    if pod_type != SPA_TYPE_OBJECT || pod_size < 8 || pod_size > 65536 {
        return None;
    }
    let total_u32s = (8 + pod_size) / 4;
    let words = std::slice::from_raw_parts(pod_ptr as *const u32, total_u32s);
    let mut format = 0u32;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut pos = 4usize; // skip pod(2) + obj_type(1) + obj_id(1)
    while pos + 4 <= words.len() {
        let key = words[pos];
        let val_size = words[pos + 2] as usize;
        let val_type = words[pos + 3];
        let body_start = pos + 4;
        let body_words = (val_size + 7) / 8 * 2;
        if body_start + body_words > words.len() {
            break;
        }
        if key == SPA_FORMAT_VIDEO_FORMAT {
            if val_type == SPA_TYPE_ID && val_size >= 4 {
                format = words[body_start];
            } else if val_type == SPA_TYPE_CHOICE
                && val_size >= 20
                && words[body_start + 3] == SPA_TYPE_ID
            {
                format = words[body_start + 4];
            }
        } else if key == SPA_FORMAT_VIDEO_SIZE {
            if val_type == SPA_TYPE_RECTANGLE && val_size >= 8 {
                width = words[body_start];
                height = words[body_start + 1];
            } else if val_type == SPA_TYPE_CHOICE
                && val_size >= 24
                && words[body_start + 3] == SPA_TYPE_RECTANGLE
            {
                width = words[body_start + 4];
                height = words[body_start + 5];
            }
        }
        pos = body_start + body_words;
    }
    if width > 0 && height > 0 && format > 0 {
        Some((format, width, height))
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
struct CaptureCtx {
    lib: &'static PipeWireLib,
    stream: *mut c_void,
    req_id: u64,
    browser: SendBrowserHandle,
    stop_flag: Arc<AtomicBool>,
    ready_sent: bool,
    pix_fmt: u32,
    src_w: u32,
    src_h: u32,
    last_frame_at: Instant,
    rgb_buf: Vec<u8>,
    jpeg_buf: Vec<u8>,
}

#[cfg(target_os = "linux")]
unsafe extern "C" fn on_stream_state_changed(
    user_data: *mut c_void,
    _old: c_int,
    state: c_int,
    error: *const c_char,
) {
    let ctx = &mut *(user_data as *mut CaptureCtx);
    if super::debug_media_enabled() {
        let err_s = if error.is_null() {
            ""
        } else {
            std::ffi::CStr::from_ptr(error).to_str().unwrap_or("")
        };
        eprintln!("[ixo][screenshare] pw state={state} {err_s}");
    }
    if state == PW_STREAM_STATE_ERROR || (state == PW_STREAM_STATE_UNCONNECTED && ctx.ready_sent) {
        ctx.stop_flag.store(true, Ordering::SeqCst);
    }
}

#[cfg(target_os = "linux")]
unsafe extern "C" fn on_stream_param_changed(
    user_data: *mut c_void,
    id: u32,
    param: *const c_void,
) {
    if id != SPA_PARAM_FORMAT || param.is_null() {
        return;
    }
    let ctx = &mut *(user_data as *mut CaptureCtx);
    if let Some((fmt, w, h)) = parse_video_format_pod(param) {
        ctx.pix_fmt = fmt;
        ctx.src_w = w;
        ctx.src_h = h;
        let (out_w, out_h) = clamp_dimensions(w, h);
        if super::debug_media_enabled() {
            eprintln!("[ixo][screenshare] negotiated format={fmt} {w}x{h} -> {out_w}x{out_h}");
        }
        if !ctx.ready_sent {
            ctx.ready_sent = true;
            eval_in_browser(
                &ctx.browser,
                format!(
                    "window.__ixoScreenShareReady&&window.__ixoScreenShareReady({},{out_w},{out_h});",
                    ctx.req_id
                ),
            );
        }
    }
    let buf_pod = build_mem_buffers_pod();
    let mut ptr = buf_pod.as_ptr();
    (ctx.lib.pw_stream_update_params)(ctx.stream, &mut ptr, 1);
}

#[cfg(target_os = "linux")]
unsafe extern "C" fn on_stream_process(user_data: *mut c_void) {
    let ctx = &mut *(user_data as *mut CaptureCtx);
    let pw_buf = (ctx.lib.pw_stream_dequeue_buffer)(ctx.stream);
    if pw_buf.is_null() {
        return;
    }

    let should_encode = !ctx.stop_flag.load(Ordering::Relaxed)
        && ctx.src_w > 0
        && ctx.src_h > 0
        && ctx.last_frame_at.elapsed().as_millis() >= 42;

    let mut frame_dims: Option<(u32, u32)> = None;
    if should_encode {
        let spa_buf = (*pw_buf).buffer;
        if !spa_buf.is_null() && (*spa_buf).n_datas > 0 && !(*spa_buf).datas.is_null() {
            let d = &*(*spa_buf).datas;
            if !d.data.is_null() && !d.chunk.is_null() {
                let chunk = &*d.chunk;
                if (chunk.flags & SPA_CHUNK_FLAG_CORRUPTED) == 0 && chunk.size > 0 {
                    let bpp: usize = match ctx.pix_fmt {
                        SPA_VIDEO_FORMAT_RGB | SPA_VIDEO_FORMAT_BGR => 3,
                        _ => 4,
                    };
                    let stride = if chunk.stride > 0 {
                        chunk.stride as usize
                    } else {
                        ctx.src_w as usize * bpp
                    };
                    let mut frame_w = ctx.src_w as usize;
                    let mut frame_h = ctx.src_h as usize;
                    if chunk.stride > 0 && (chunk.size as usize) >= stride {
                        let inferred_h = (chunk.size as usize) / stride;
                        let inferred_w = stride / bpp;
                        if inferred_w >= 64 && inferred_h >= 64 && (inferred_w != frame_w || inferred_h != frame_h) {
                            frame_w = inferred_w;
                            frame_h = inferred_h;
                            ctx.src_w = frame_w as u32;
                            ctx.src_h = frame_h as u32;
                        }
                    }
                    let avail = d.maxsize.saturating_sub(chunk.offset) as usize;
                    let needed = stride.saturating_mul(frame_h);
                    if avail >= needed && needed > 0 {
                        let base = (d.data as *const u8).add(chunk.offset as usize);
                        let src = std::slice::from_raw_parts(base, needed);
                        let (out_w, out_h) = clamp_dimensions(frame_w as u32, frame_h as u32);
                        convert_and_scale_to_rgb(
                            src,
                            frame_w,
                            frame_h,
                            stride,
                            ctx.pix_fmt,
                            out_w as usize,
                            out_h as usize,
                            &mut ctx.rgb_buf,
                        );
                        frame_dims = Some((out_w, out_h));
                    }
                }
            }
        }
    }

    // Always return the PipeWire buffer immediately before JPEG encoding.
    (ctx.lib.pw_stream_queue_buffer)(ctx.stream, pw_buf);

    if let Some((out_w, out_h)) = frame_dims {
        ctx.last_frame_at = Instant::now();
        ctx.jpeg_buf.clear();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut ctx.jpeg_buf, 72);
        if enc
            .encode(&ctx.rgb_buf, out_w, out_h, image::ColorType::Rgb8)
            .is_ok()
        {
            use base64::Engine as _;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&ctx.jpeg_buf);
            if !ctx.ready_sent {
                ctx.ready_sent = true;
                eval_in_browser(
                    &ctx.browser,
                    format!(
                        "window.__ixoScreenShareReady&&window.__ixoScreenShareReady({},{out_w},{out_h});",
                        ctx.req_id
                    ),
                );
            }
            eval_in_browser(
                &ctx.browser,
                format!(
                    "window.__ixoScreenShareFrame&&window.__ixoScreenShareFrame({},{out_w},{out_h},\"{b64}\");",
                    ctx.req_id
                ),
            );
        }
    }
}

#[cfg(target_os = "linux")]
#[allow(clippy::too_many_arguments)]
fn convert_and_scale_to_rgb(
    src: &[u8],
    src_w: usize,
    src_h: usize,
    stride: usize,
    pix_fmt: u32,
    dst_w: usize,
    dst_h: usize,
    out: &mut Vec<u8>,
) {
    out.clear();
    out.resize(dst_w * dst_h * 3, 0);
    let bpp = match pix_fmt {
        SPA_VIDEO_FORMAT_RGB | SPA_VIDEO_FORMAT_BGR => 3,
        _ => 4,
    };
    let is_bgr = matches!(
        pix_fmt,
        SPA_VIDEO_FORMAT_BGRX | SPA_VIDEO_FORMAT_BGRA | SPA_VIDEO_FORMAT_BGR
    );
    for dy in 0..dst_h {
        let sy = dy * src_h / dst_h;
        let row_off = sy * stride;
        let dst_row = dy * dst_w * 3;
        for dx in 0..dst_w {
            let sx = dx * src_w / dst_w;
            let p = row_off + sx * bpp;
            let o = dst_row + dx * 3;
            if is_bgr {
                out[o] = src[p + 2];
                out[o + 1] = src[p + 1];
                out[o + 2] = src[p];
            } else {
                out[o] = src[p];
                out[o + 1] = src[p + 1];
                out[o + 2] = src[p + 2];
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn run_pipewire_capture(
    node_id: u32,
    pw_fd: std::os::fd::OwnedFd,
    init_src_w: u32,
    init_src_h: u32,
    req_id: u64,
    browser: SendBrowserHandle,
    stop_flag: Arc<AtomicBool>,
) -> Result<(), String> {
    let lib = load_pipewire()?;
    unsafe {
        let loop_name = CString::new("ixo-screen").unwrap();
        let thread_loop = (lib.pw_thread_loop_new)(loop_name.as_ptr(), std::ptr::null());
        if thread_loop.is_null() {
            return Err("Failed to create PipeWire thread loop".into());
        }
        let pw_loop = (lib.pw_thread_loop_get_loop)(thread_loop);
        let context = (lib.pw_context_new)(pw_loop, std::ptr::null_mut(), 0);
        if context.is_null() {
            (lib.pw_thread_loop_destroy)(thread_loop);
            return Err("Failed to create PipeWire context".into());
        }
        // Transfer fd ownership to PipeWire (`pw_context_connect_fd` closes it even on error).
        let raw_pw_fd = pw_fd.into_raw_fd();
        let core = (lib.pw_context_connect_fd)(context, raw_pw_fd, std::ptr::null_mut(), 0);
        if core.is_null() {
            (lib.pw_context_destroy)(context);
            (lib.pw_thread_loop_destroy)(thread_loop);
            return Err("Failed to connect to PipeWire remote fd".into());
        }

        let k_type = CString::new("media.type").unwrap();
        let v_video = CString::new("Video").unwrap();
        let k_cat = CString::new("media.category").unwrap();
        let v_cap = CString::new("Capture").unwrap();
        let k_role = CString::new("media.role").unwrap();
        let v_screen = CString::new("Screen").unwrap();
        let props = (lib.pw_properties_new)(
            k_type.as_ptr(),
            v_video.as_ptr(),
            k_cat.as_ptr(),
            v_cap.as_ptr(),
            k_role.as_ptr(),
            v_screen.as_ptr(),
            std::ptr::null::<c_char>(),
        );
        let stream_name = CString::new("ixo-capture").unwrap();
        let stream = (lib.pw_stream_new)(core, stream_name.as_ptr(), props);
        if stream.is_null() {
            (lib.pw_core_disconnect)(core);
            (lib.pw_context_destroy)(context);
            (lib.pw_thread_loop_destroy)(thread_loop);
            return Err("Failed to create PipeWire stream".into());
        }

        let mut ctx = Box::new(CaptureCtx {
            lib,
            stream,
            req_id,
            browser: browser.clone(),
            stop_flag: stop_flag.clone(),
            ready_sent: false,
            pix_fmt: SPA_VIDEO_FORMAT_BGRX,
            src_w: init_src_w,
            src_h: init_src_h,
            last_frame_at: Instant::now() - std::time::Duration::from_secs(1),
            rgb_buf: Vec::new(),
            jpeg_buf: Vec::with_capacity(64 * 1024),
        });

        let events = PwStreamEvents {
            version: PW_VERSION_STREAM_EVENTS,
            _pad: 0,
            destroy: None,
            state_changed: Some(on_stream_state_changed),
            control_info: None,
            io_changed: None,
            param_changed: Some(on_stream_param_changed),
            add_buffer: None,
            remove_buffer: None,
            process: Some(on_stream_process),
            drained: None,
            command: None,
            trigger_done: None,
        };
        let mut listener = SpaHook { _opaque: [0u8; 48] };
        (lib.pw_stream_add_listener)(
            stream,
            &mut listener,
            &events,
            &mut *ctx as *mut CaptureCtx as *mut c_void,
        );

        let fmt_pod = build_video_format_pod();
        let mut param_ptr = fmt_pod.as_ptr();
        let res = (lib.pw_stream_connect)(
            stream,
            PW_DIRECTION_INPUT,
            node_id,
            PW_STREAM_FLAG_AUTOCONNECT | PW_STREAM_FLAG_MAP_BUFFERS,
            &mut param_ptr,
            1,
        );
        if res < 0 {
            (lib.pw_stream_destroy)(stream);
            (lib.pw_core_disconnect)(core);
            (lib.pw_context_destroy)(context);
            (lib.pw_thread_loop_destroy)(thread_loop);
            return Err(format!("pw_stream_connect failed: {res}"));
        }

        if (lib.pw_thread_loop_start)(thread_loop) < 0 {
            (lib.pw_stream_disconnect)(stream);
            (lib.pw_stream_destroy)(stream);
            (lib.pw_core_disconnect)(core);
            (lib.pw_context_destroy)(context);
            (lib.pw_thread_loop_destroy)(thread_loop);
            return Err("pw_thread_loop_start failed".into());
        }

        while !stop_flag.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(80));
        }

        (lib.pw_thread_loop_lock)(thread_loop);
        (lib.pw_stream_disconnect)(stream);
        (lib.pw_stream_destroy)(stream);
        (lib.pw_core_disconnect)(core);
        (lib.pw_context_destroy)(context);
        (lib.pw_thread_loop_unlock)(thread_loop);
        (lib.pw_thread_loop_stop)(thread_loop);
        (lib.pw_thread_loop_destroy)(thread_loop);
        drop(ctx);
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn test_clamp_dimensions_preserves_aspect_and_even_bounds() {
        assert_eq!(clamp_dimensions(1920, 1080), (1280, 720));
        assert_eq!(clamp_dimensions(2560, 1440), (1280, 720));
        assert_eq!(clamp_dimensions(800, 600), (800, 600));
        assert_eq!(clamp_dimensions(901, 501), (900, 500));
    }

    #[test]
    fn test_spa_format_pod_roundtrip_parser() {
        let mut b = PodBuilder::new();
        let obj = b.start_object(SPA_TYPE_OBJECT_FORMAT, SPA_PARAM_FORMAT);
        b.prop_id(SPA_FORMAT_MEDIA_TYPE, SPA_MEDIA_TYPE_VIDEO);
        b.prop_id(SPA_FORMAT_MEDIA_SUBTYPE, SPA_MEDIA_SUBTYPE_RAW);
        b.prop_id(SPA_FORMAT_VIDEO_FORMAT, SPA_VIDEO_FORMAT_BGRA);
        b.buf.push(SPA_FORMAT_VIDEO_SIZE);
        b.buf.push(0);
        b.buf.push(8);
        b.buf.push(SPA_TYPE_RECTANGLE);
        b.buf.push(1920);
        b.buf.push(1080);
        b.end_pod(obj);

        let parsed = unsafe { parse_video_format_pod(b.as_ptr()) };
        assert_eq!(parsed, Some((SPA_VIDEO_FORMAT_BGRA, 1920, 1080)));
    }

    #[test]
    fn test_spa_pods_match_c_spa_pod_builder_bytes() {
        let fmt = build_video_format_pod();
        let expected_fmt: &[u32] = &[
            232, 15, 262147, 3, 1, 0, 4, 3, 2, 0, 2, 0, 4, 3, 1, 0, 131073, 0, 44, 19, 3, 0, 4, 3,
            8, 8, 12, 7, 11, 15, 16, 0, 131075, 0, 40, 19, 1, 0, 8, 10, 1280, 720, 1, 1, 4096,
            4096, 131076, 0, 40, 19, 1, 0, 8, 11, 24, 1, 0, 1, 60, 1,
        ];
        assert_eq!(fmt.buf.as_slice(), expected_fmt);

        let bufs = build_mem_buffers_pod();
        let expected_bufs: &[u32] = &[
            104, 15, 262148, 5, 1, 0, 28, 19, 1, 0, 4, 4, 4, 2, 8, 0, 2, 0, 4, 4, 1, 0, 6, 0, 4, 4,
            6, 0,
        ];
        assert_eq!(bufs.buf.as_slice(), expected_bufs);
    }
}

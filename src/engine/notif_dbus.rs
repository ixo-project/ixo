//! Linux catch-all for Chromium's native desktop notifications.
//!
//! Whatever path a web notification takes (page `Notification`, window or Service Worker
//! `showNotification`, Web Push), a toast that Chromium shows itself ends in an
//! `org.freedesktop.Notifications.Notify` D-Bus call made through libdbus from `libcef.so`.
//! The executable exports `dbus_connection_send*` under the `LIBDBUS_1_3` version (see
//! `build.rs`), so `libcef.so` binds to the functions below first. They rewrite `Notify`
//! calls (Ixo icon and desktop entry, no `Activate`/`Settings` buttons, origin moved next to
//! the sender so the message is visible without expanding) and forward everything else to
//! the real libdbus untouched.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::OnceLock;

type Msg = *mut c_void;

const TYPE_METHOD_CALL: c_int = 1;
const T_STRING: c_int = b's' as c_int;
const T_UINT32: c_int = b'u' as c_int;

#[repr(C, align(8))]
struct Iter([u64; 16]);

impl Iter {
    fn new() -> Self {
        Iter([0; 16])
    }
    fn p(&mut self) -> *mut c_void {
        self as *mut Iter as *mut c_void
    }
}

struct Api {
    new_method_call: unsafe extern "C" fn(*const c_char, *const c_char, *const c_char, *const c_char) -> Msg,
    get_type: unsafe extern "C" fn(Msg) -> c_int,
    get_member: unsafe extern "C" fn(Msg) -> *const c_char,
    get_interface: unsafe extern "C" fn(Msg) -> *const c_char,
    get_path: unsafe extern "C" fn(Msg) -> *const c_char,
    get_destination: unsafe extern "C" fn(Msg) -> *const c_char,
    iter_init: unsafe extern "C" fn(Msg, *mut c_void) -> u32,
    iter_get_arg_type: unsafe extern "C" fn(*mut c_void) -> c_int,
    iter_get_basic: unsafe extern "C" fn(*mut c_void, *mut c_void),
    iter_next: unsafe extern "C" fn(*mut c_void) -> u32,
    iter_init_append: unsafe extern "C" fn(Msg, *mut c_void),
    iter_append_basic: unsafe extern "C" fn(*mut c_void, c_int, *const c_void) -> u32,
    iter_open_container: unsafe extern "C" fn(*mut c_void, c_int, *const c_char, *mut c_void) -> u32,
    iter_close_container: unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32,
    unref: unsafe extern "C" fn(Msg),
}

unsafe fn sym<T: Copy>(handle: *mut c_void, name: &str) -> Option<T> {
    let c = CString::new(name).ok()?;
    let p = libc::dlsym(handle, c.as_ptr());
    if p.is_null() {
        None
    } else {
        Some(std::mem::transmute_copy::<*mut c_void, T>(&p))
    }
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let name = CString::new("libdbus-1.so.3").ok()?;
        let h = libc::dlopen(name.as_ptr(), libc::RTLD_NOW);
        if h.is_null() {
            return None;
        }
        Some(Api {
            new_method_call: sym(h, "dbus_message_new_method_call")?,
            get_type: sym(h, "dbus_message_get_type")?,
            get_member: sym(h, "dbus_message_get_member")?,
            get_interface: sym(h, "dbus_message_get_interface")?,
            get_path: sym(h, "dbus_message_get_path")?,
            get_destination: sym(h, "dbus_message_get_destination")?,
            iter_init: sym(h, "dbus_message_iter_init")?,
            iter_get_arg_type: sym(h, "dbus_message_iter_get_arg_type")?,
            iter_get_basic: sym(h, "dbus_message_iter_get_basic")?,
            iter_next: sym(h, "dbus_message_iter_next")?,
            iter_init_append: sym(h, "dbus_message_iter_init_append")?,
            iter_append_basic: sym(h, "dbus_message_iter_append_basic")?,
            iter_open_container: sym(h, "dbus_message_iter_open_container")?,
            iter_close_container: sym(h, "dbus_message_iter_close_container")?,
            unref: sym(h, "dbus_message_unref")?,
        })
    })
    .as_ref()
}

fn cstr_opt(p: *const c_char) -> Option<String> {
    if p.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
    }
}

fn looks_like_host(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.contains('.')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
}

/// Chromium prefixes web notification bodies with `origin\n\n`. Returns `(origin, message)`.
fn split_origin(body: &str) -> (String, String) {
    for sep in ["\n\n", "\n"] {
        if let Some((first, rest)) = body.split_once(sep) {
            let first = first.trim();
            if looks_like_host(first) {
                return (first.to_ascii_lowercase(), rest.trim().to_string());
            }
        }
    }
    (String::new(), body.to_string())
}

fn ixo_icon_cstring() -> &'static CString {
    static ICON: OnceLock<CString> = OnceLock::new();
    ICON.get_or_init(|| {
        CString::new(super::linux_ixo_notif_icon_path()).unwrap_or_else(|_| CString::new("ixo").unwrap())
    })
}

unsafe fn read_arg(a: &Api, it: &mut Iter, ty: c_int) -> Option<u64> {
    if (a.iter_get_arg_type)(it.p()) != ty {
        return None;
    }
    let mut v: u64 = 0;
    (a.iter_get_basic)(it.p(), &mut v as *mut u64 as *mut c_void);
    (a.iter_next)(it.p());
    Some(v)
}

unsafe fn append_basic(a: &Api, it: *mut c_void, ty: u8, value: u64) {
    (a.iter_append_basic)(it, ty as c_int, &value as *const u64 as *const c_void);
}

unsafe fn append_str(a: &Api, it: *mut c_void, s: &str) {
    let c = CString::new(s.replace('\0', "")).unwrap_or_default();
    let p = c.as_ptr() as u64;
    append_basic(a, it, b's', p);
}

unsafe fn append_variant_dict_entry(a: &Api, arr: *mut c_void, key: &str, sig: &CStr, ty: u8, value: ValueArg<'_>) {
    let mut entry = Iter::new();
    (a.iter_open_container)(arr, b'e' as c_int, std::ptr::null(), entry.p());
    append_str(a, entry.p(), key);
    let mut var = Iter::new();
    (a.iter_open_container)(entry.p(), b'v' as c_int, sig.as_ptr(), var.p());
    match value {
        ValueArg::Str(s) => append_str(a, var.p(), s),
        ValueArg::Num(n) => append_basic(a, var.p(), ty, n),
    }
    (a.iter_close_container)(entry.p(), var.p());
    (a.iter_close_container)(arr, entry.p());
}

enum ValueArg<'a> {
    Str(&'a str),
    Num(u64),
}

/// Returns a rewritten replacement for a `Notify` method call, or `None` to send `msg` as is.
unsafe fn rewrite_notify(msg: Msg) -> Option<Msg> {
    if msg.is_null() {
        return None;
    }
    let a = api()?;
    if (a.get_type)(msg) != TYPE_METHOD_CALL {
        return None;
    }
    if cstr_opt((a.get_interface)(msg)).as_deref() != Some("org.freedesktop.Notifications")
        || cstr_opt((a.get_member)(msg)).as_deref() != Some("Notify")
    {
        return None;
    }
    let mut it = Iter::new();
    if (a.iter_init)(msg, it.p()) == 0 {
        return None;
    }
    let _app = read_arg(a, &mut it, T_STRING)?;
    let replaces = read_arg(a, &mut it, T_UINT32)?;
    let _icon = read_arg(a, &mut it, T_STRING)?;
    let summary = cstr_opt(read_arg(a, &mut it, T_STRING)? as *const c_char)?;
    let body = cstr_opt(read_arg(a, &mut it, T_STRING)? as *const c_char)?;

    let (host, message) = split_origin(&body);
    let (summary, body) = super::format_linux_notification(&summary, &message, &host);

    let path = cstr_opt((a.get_path)(msg)).unwrap_or_else(|| "/org/freedesktop/Notifications".into());
    let path_c = CString::new(path).ok()?;
    let iface = CString::new("org.freedesktop.Notifications").ok()?;
    let method = CString::new("Notify").ok()?;
    let dest = cstr_opt((a.get_destination)(msg)).and_then(|d| CString::new(d).ok());
    let out = (a.new_method_call)(
        dest.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()),
        path_c.as_ptr(),
        iface.as_ptr(),
        method.as_ptr(),
    );
    if out.is_null() {
        return None;
    }
    let mut w = Iter::new();
    (a.iter_init_append)(out, w.p());
    append_str(a, w.p(), "Ixo");
    append_basic(a, w.p(), b'u', replaces);
    append_str(a, w.p(), &ixo_icon_cstring().to_string_lossy());
    append_str(a, w.p(), &summary);
    append_str(a, w.p(), &body);

    let sig_s = CString::new("s").ok()?;
    let mut actions = Iter::new();
    (a.iter_open_container)(w.p(), b'a' as c_int, sig_s.as_ptr(), actions.p());
    append_str(a, actions.p(), "default");
    append_str(a, actions.p(), "Open");
    (a.iter_close_container)(w.p(), actions.p());

    let sig_dict = CString::new("{sv}").ok()?;
    let mut hints = Iter::new();
    (a.iter_open_container)(w.p(), b'a' as c_int, sig_dict.as_ptr(), hints.p());
    let sig_y = CString::new("y").ok()?;
    let sig_b = CString::new("b").ok()?;
    append_variant_dict_entry(a, hints.p(), "urgency", &sig_y, b'y', ValueArg::Num(1));
    append_variant_dict_entry(a, hints.p(), "desktop-entry", &sig_s, b's', ValueArg::Str("ixo"));
    append_variant_dict_entry(a, hints.p(), "transient", &sig_b, b'b', ValueArg::Num(1));
    // Shells such as Quickshell/SwayNC/Dunst draw `image-path` as the notification picture
    // while `app_icon` alone can fall back to a generic info icon.
    let icon_uri = format!("file://{}", ixo_icon_cstring().to_string_lossy());
    append_variant_dict_entry(a, hints.p(), "image-path", &sig_s, b's', ValueArg::Str(&icon_uri));
    (a.iter_close_container)(w.p(), hints.p());

    let expire: i32 = -1;
    (a.iter_append_basic)(w.p(), b'i' as c_int, &expire as *const i32 as *const c_void);
    Some(out)
}

unsafe fn next_fn(cell: &'static OnceLock<usize>, name: &str) -> usize {
    *cell.get_or_init(|| {
        let c = CString::new(name).unwrap();
        libc::dlsym(libc::RTLD_NEXT, c.as_ptr()) as usize
    })
}

#[no_mangle]
pub unsafe extern "C" fn dbus_connection_send(conn: *mut c_void, msg: Msg, serial: *mut u32) -> u32 {
    static NEXT: OnceLock<usize> = OnceLock::new();
    let real: unsafe extern "C" fn(*mut c_void, Msg, *mut u32) -> u32 =
        std::mem::transmute(next_fn(&NEXT, "dbus_connection_send"));
    let repl = rewrite_notify(msg);
    let r = real(conn, repl.unwrap_or(msg), serial);
    if let (Some(m), Some(a)) = (repl, api()) {
        (a.unref)(m);
    }
    r
}

#[no_mangle]
pub unsafe extern "C" fn dbus_connection_send_with_reply(
    conn: *mut c_void,
    msg: Msg,
    pending: *mut *mut c_void,
    timeout: c_int,
) -> u32 {
    static NEXT: OnceLock<usize> = OnceLock::new();
    let real: unsafe extern "C" fn(*mut c_void, Msg, *mut *mut c_void, c_int) -> u32 =
        std::mem::transmute(next_fn(&NEXT, "dbus_connection_send_with_reply"));
    let repl = rewrite_notify(msg);
    let r = real(conn, repl.unwrap_or(msg), pending, timeout);
    if let (Some(m), Some(a)) = (repl, api()) {
        (a.unref)(m);
    }
    r
}

#[no_mangle]
pub unsafe extern "C" fn dbus_connection_send_with_reply_and_block(
    conn: *mut c_void,
    msg: Msg,
    timeout: c_int,
    err: *mut c_void,
) -> Msg {
    static NEXT: OnceLock<usize> = OnceLock::new();
    let real: unsafe extern "C" fn(*mut c_void, Msg, c_int, *mut c_void) -> Msg =
        std::mem::transmute(next_fn(&NEXT, "dbus_connection_send_with_reply_and_block"));
    let repl = rewrite_notify(msg);
    let r = real(conn, repl.unwrap_or(msg), timeout, err);
    if let (Some(m), Some(a)) = (repl, api()) {
        (a.unref)(m);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_chromium_origin_prefix() {
        assert_eq!(
            split_origin("web.whatsapp.com\n\nhalo sayang"),
            ("web.whatsapp.com".to_string(), "halo sayang".to_string())
        );
        assert_eq!(
            split_origin("Web.WhatsApp.com\nline"),
            ("web.whatsapp.com".to_string(), "line".to_string())
        );
        assert_eq!(split_origin("ok.thanks"), (String::new(), "ok.thanks".to_string()));
        assert_eq!(
            split_origin("hello there\n\nworld"),
            (String::new(), "hello there\n\nworld".to_string())
        );
    }

    #[test]
    fn rewrites_notify_and_ignores_other_calls() {
        let Some(a) = api() else {
            eprintln!("libdbus-1 not available; skipping");
            return;
        };
        unsafe {
            let dest = CString::new("org.freedesktop.Notifications").unwrap();
            let path = CString::new("/org/freedesktop/Notifications").unwrap();
            let iface = CString::new("org.freedesktop.Notifications").unwrap();
            let m = CString::new("Notify").unwrap();
            let msg = (a.new_method_call)(dest.as_ptr(), path.as_ptr(), iface.as_ptr(), m.as_ptr());
            let mut w = Iter::new();
            (a.iter_init_append)(msg, w.p());
            append_str(a, w.p(), "chromium");
            append_basic(a, w.p(), b'u', 0);
            append_str(a, w.p(), "");
            append_str(a, w.p(), "GarudaPS | Public");
            append_str(a, w.p(), "web.whatsapp.com\n\nhalo semua");
            let sig_s = CString::new("s").unwrap();
            let mut arr = Iter::new();
            (a.iter_open_container)(w.p(), b'a' as c_int, sig_s.as_ptr(), arr.p());
            (a.iter_close_container)(w.p(), arr.p());
            let sig_d = CString::new("{sv}").unwrap();
            let mut hints = Iter::new();
            (a.iter_open_container)(w.p(), b'a' as c_int, sig_d.as_ptr(), hints.p());
            (a.iter_close_container)(w.p(), hints.p());
            let exp: i32 = -1;
            (a.iter_append_basic)(w.p(), b'i' as c_int, &exp as *const i32 as *const c_void);

            let out = rewrite_notify(msg).expect("Notify must be rewritten");
            let mut it = Iter::new();
            assert_ne!((a.iter_init)(out, it.p()), 0);
            let app = cstr_opt(read_arg(a, &mut it, T_STRING).unwrap() as *const c_char).unwrap();
            assert_eq!(app, "Ixo");
            read_arg(a, &mut it, T_UINT32).unwrap();
            let icon = cstr_opt(read_arg(a, &mut it, T_STRING).unwrap() as *const c_char).unwrap();
            assert!(icon.ends_with("ixo.png"), "icon was {icon}");
            let summary = cstr_opt(read_arg(a, &mut it, T_STRING).unwrap() as *const c_char).unwrap();
            let body = cstr_opt(read_arg(a, &mut it, T_STRING).unwrap() as *const c_char).unwrap();
            assert_eq!(summary, "GarudaPS | Public · web.whatsapp.com");
            assert_eq!(body, "halo semua");
            (a.unref)(out);

            let other = (a.new_method_call)(dest.as_ptr(), path.as_ptr(), iface.as_ptr(), c"GetCapabilities".as_ptr());
            assert!(rewrite_notify(other).is_none());
            (a.unref)(other);
            (a.unref)(msg);
        }
    }
}

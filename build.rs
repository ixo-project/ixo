#[cfg(target_os = "linux")]
use std::env;
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
fn find_libcef_dir(root: &Path, depth: u8) -> Option<PathBuf> {
    if root.join("libcef.so").exists() {
        return Some(root.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_libcef_dir(&p, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

#[cfg(windows)]
fn embed_windows_resources() {
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/ixo.ico");
    // Shown in Explorer's Details tab, Task Manager and the "Open with" list.
    resource.set("FileDescription", "Ixo Browser");
    resource.set("ProductName", "Ixo Browser");
    resource.set("CompanyName", "Ixo");
    resource.set("LegalCopyright", "Copyright (c) Ixo contributors. MIT License.");
    resource.set("InternalName", "ixo");
    resource.set("OriginalFilename", "ixo.exe");
    if let Err(err) = resource.compile() {
        println!("cargo:warning=windows resources not embedded: {err}");
    }
}

#[cfg(not(windows))]
fn embed_windows_resources() {}

fn main() {
    println!("cargo:rerun-if-changed=assets/ixo.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_resources();
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        // Export `dbus_connection_send*` from the executable under libdbus's own version so
        // `libcef.so` binds to Ixo's interposers (src/engine/notif_dbus.rs) before libdbus.
        if let Ok(out_dir) = std::env::var("OUT_DIR") {
            let dir = std::path::PathBuf::from(out_dir);
            let syms = "dbus_connection_send;\n  dbus_connection_send_with_reply;\n  dbus_connection_send_with_reply_and_block;";
            let ver = dir.join("ixo_dbus.map");
            let dynl = dir.join("ixo_dbus.list");
            let _ = std::fs::write(&ver, format!("LIBDBUS_1_3 {{\n global:\n  {syms}\n}};\n"));
            let _ = std::fs::write(&dynl, format!("{{\n  {syms}\n}};\n"));
            println!("cargo:rustc-link-arg-bins=-Wl,--dynamic-list={}", dynl.display());
            println!("cargo:rustc-link-arg-bins=-Wl,--version-script={}", ver.display());
        }
    }
    println!("cargo:rerun-if-env-changed=CEF_PATH");
    println!("cargo:rerun-if-env-changed=IXO_RELEASE_BUILD");

    #[cfg(target_os = "linux")]
    {
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");

        if env::var_os("IXO_RELEASE_BUILD").is_none() {
            if let Ok(out_dir) = env::var("OUT_DIR") {
                let out = PathBuf::from(out_dir);
                // OUT_DIR = target/<profile>/build/<pkg>/out -> parent x3 = target/<profile>
                if let Some(target_profile_dir) = out
                    .parent()
                    .and_then(|p| p.parent())
                    .and_then(|p| p.parent())
                {
                    println!(
                        "cargo:rustc-link-arg=-Wl,-rpath,{}",
                        target_profile_dir.display()
                    );
                }
            }

            let search_root = env::var_os("CEF_PATH")
                .map(PathBuf::from)
                .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share/cef")));

            if let Some(root) = search_root {
                if let Some(cef_dir) = find_libcef_dir(&root, 2) {
                    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", cef_dir.display());
                }
            }
        }
    }
}

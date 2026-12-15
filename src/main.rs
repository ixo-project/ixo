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
use ui::ShoclawApp;

fn extract_cli_url() -> Option<String> {
    for arg in std::env::args().skip(1) {
        let a = arg.trim();
        if a.is_empty() || a.starts_with('-') {
            continue;
        }
        if a.starts_with("http://")
            || a.starts_with("https://")
            || a.starts_with("file://")
            || a.starts_with("shoclaw://")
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
    const LOGO_BYTES: &[u8] = include_bytes!("../assets/logo.png");
    let dyn_img = image::load_from_memory(LOGO_BYTES).ok()?;
    let resized = dyn_img
        .resize_exact(128, 128, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    window::icon::from_rgba(resized.into_raw(), 128, 128).ok()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    engine::init_platform_env();

    if let Some(code) = engine::execute_subprocess() {
        std::process::exit(code);
    }

    let cli_url = extract_cli_url();

    if let Some(ref url) = cli_url {
        if ipc::try_forward_url_to_running_instance(url) {
            return Ok(());
        }
    }

    println!("Shoclaw v1.0.0-beta Initializing Chromium (CEF) + GPU (iced/wgpu)...");
    engine::initialize_cef()?;

    let res = iced::application(ShoclawApp::title, ShoclawApp::update, ShoclawApp::view)
        .theme(ShoclawApp::theme)
        .subscription(ShoclawApp::subscription)
        .antialiasing(true)
        .window(window::Settings {
            size: Size::new(1280.0, 820.0),
            min_size: Some(Size::new(640.0, 420.0)),
            decorations: false,
            icon: load_window_icon(),
            ..window::Settings::default()
        })
        .run_with(move || ShoclawApp::boot(cli_url));

    engine::shutdown_cef();

    if let Err(e) = res {
        return Err(Box::new(e));
    }
    Ok(())
}

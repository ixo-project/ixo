pub mod ai;
pub mod download_scan;
pub mod extensions;
pub mod external_open;
pub mod gcal;
pub mod import;
pub mod local_scan;
pub mod navigation;
pub mod pwa;
pub mod reader;
pub mod turbo_download;
pub mod updater;
pub mod video_download;

pub use navigation::{execute_navigation, normalize_url, NavigationAction};

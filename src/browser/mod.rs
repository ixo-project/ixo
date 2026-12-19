pub mod download_scan;
pub mod extensions;
pub mod local_scan;
pub mod external_open;
pub mod navigation;
pub mod reader;
pub mod turbo_download;
pub mod updater;

pub use navigation::{execute_navigation, normalize_url, NavigationAction};

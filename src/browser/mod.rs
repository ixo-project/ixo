pub mod extensions;
pub mod navigation;
pub mod reader;
pub mod turbo_download;
pub mod updater;

pub use navigation::{execute_navigation, normalize_url, NavigationAction};

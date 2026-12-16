pub mod manager;
pub mod tab_item;

pub use manager::TabManager;
pub use tab_item::{
    default_workspace_id, default_workspaces, Tab, TabState, Workspace, DEFAULT_WORKSPACE_ID,
};

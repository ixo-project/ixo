pub mod manager;
pub mod tab_item;

pub use manager::{
    allocate_global_devtools_tab_id, allocate_global_tab_id, is_devtools_tab_id, TabManager,
    DEVTOOLS_TAB_ID_BASE,
};
pub use tab_item::{
    default_workspace_id, default_workspaces, Tab, TabLoadError, TabState, Workspace,
    DEFAULT_WORKSPACE_ID,
};

pub const SHOCLAW_GTK_CSS: &str = r#"
* {
    outline-style: none;
}

.shoclaw-shell {
    background-color: #101116;
    color: #f4f4f5;
}

.shoclaw-topbar {
    background-color: #0b0d12;
    background-image: none;
    border-bottom: 1px solid rgba(255, 255, 255, 0.05);
    padding: 3px 6px;
    min-height: 0;
}

.shoclaw-url-pill {
    background-color: transparent;
    border: 1px solid transparent;
    border-radius: 9999px;
    padding: 0 8px;
    min-height: 28px;
    transition: all 140ms ease;
}

.shoclaw-url-pill:hover {
    background-color: rgba(255, 255, 255, 0.045);
    border-color: rgba(255, 255, 255, 0.07);
}

.shoclaw-url-pill.is-focused {
    background-color: rgba(249, 115, 22, 0.08);
    border-color: rgba(249, 115, 22, 0.72);
    box-shadow: 0 0 0 2px rgba(249, 115, 22, 0.14);
}

.shoclaw-bookmarks-bar {
    background-color: #0e1017;
    border-bottom: 1px solid rgba(255, 255, 255, 0.07);
    padding: 3px 10px;
    min-height: 28px;
}

.shoclaw-bm-sep {
    background-color: rgba(255, 255, 255, 0.16);
    min-width: 1px;
    min-height: 16px;
    margin: 4px 5px;
}

.shoclaw-folder-tree {
    background-color: #13151d;
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 9px;
    padding: 4px;
}

.shoclaw-customize-section {
    color: #e4e4e7;
    font-size: 12.5px;
    font-weight: 600;
    margin-top: 6px;
}

button.shoclaw-link-btn {
    background-color: transparent;
    background-image: none;
    color: #fb923c;
    border: 1px solid transparent;
    border-radius: 7px;
    padding: 6px 8px;
    font-size: 12.5px;
    box-shadow: none;
    transition: all 130ms ease;
}

button.shoclaw-link-btn:hover {
    background-color: rgba(249, 115, 22, 0.12);
    color: #ffedd5;
}

button.shoclaw-engine-pill {
    background-color: rgba(255, 255, 255, 0.08);
    background-image: none;
    color: #e4e4e7;
    border: 1px solid transparent;
    border-radius: 9999px;
    padding: 2px 7px;
    min-height: 22px;
    min-width: 0;
    box-shadow: none;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

button.shoclaw-engine-pill:hover {
    background-color: rgba(249, 115, 22, 0.18);
    border-color: rgba(249, 115, 22, 0.35);
    color: #ffffff;
}

button.shoclaw-engine-pill:active {
    background-color: rgba(249, 115, 22, 0.26);
}

button.shoclaw-bm-bar-item {
    background-color: transparent;
    background-image: none;
    color: #fdba74;
    border: 1px solid transparent;
    border-radius: 7px;
    padding: 3px 8px;
    min-height: 22px;
    font-size: 12px;
    box-shadow: none;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

button.shoclaw-bm-bar-item:hover {
    background-color: rgba(249, 115, 22, 0.12);
    border-color: rgba(249, 115, 22, 0.28);
    color: #ffedd5;
}

.shoclaw-bm-drawer {
    background-color: #0d0f15;
    border-right: 1px solid rgba(255, 255, 255, 0.08);
    color: #e4e4e7;
}

.shoclaw-bm-search {
    background-color: rgba(255, 255, 255, 0.05);
    background-image: none;
    color: #f4f4f5;
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 9999px;
    padding: 4px 12px;
    min-height: 28px;
    font-size: 12px;
    box-shadow: none;
}

.shoclaw-bm-search:focus {
    border-color: #f97316;
    background-color: rgba(249, 115, 22, 0.07);
}

button.shoclaw-folder-opt {
    background-color: rgba(255, 255, 255, 0.04);
    background-image: none;
    color: #d4d4d8;
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 8px;
    padding: 6px 10px;
    font-size: 12px;
    box-shadow: none;
}

button.shoclaw-folder-opt:hover {
    background-color: rgba(249, 115, 22, 0.12);
    border-color: rgba(249, 115, 22, 0.35);
}

button.shoclaw-folder-opt-active {
    background-color: rgba(249, 115, 22, 0.18);
    border-color: #f97316;
    color: #ffedd5;
}

.shoclaw-topbar-url {
    background-color: transparent;
    background-image: none;
    color: #fdba74;
    border: none;
    border-radius: 0;
    padding: 2px 6px;
    min-height: 24px;
    font-size: 12px;
    box-shadow: none;
}

.shoclaw-topbar-url:hover {
    background-color: transparent;
    border: none;
}

.shoclaw-topbar-url:focus {
    background-color: transparent;
    border: none;
    color: #ffedd5;
    box-shadow: none;
}

.shoclaw-win-btn {
    background-color: transparent;
    background-image: none;
    color: #9ca3af;
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 2px 7px;
    min-height: 22px;
    min-width: 24px;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-win-btn:hover {
    background-color: rgba(255, 255, 255, 0.12);
    border-color: rgba(255, 255, 255, 0.08);
    color: #ffffff;
}

.shoclaw-win-btn:active {
    background-color: rgba(255, 255, 255, 0.18);
}

.shoclaw-win-close:hover {
    background-color: #dc2626;
    border-color: #ef4444;
    color: #ffffff;
}

paned > separator {
    background-color: rgba(255, 255, 255, 0.06);
    background-image: none;
    min-width: 1px;
    min-height: 1px;
}

paned > separator:hover {
    background-color: rgba(255, 255, 255, 0.12);
}

expander > title {
    border-radius: 6px;
    padding: 4px 6px;
    transition: background-color 120ms ease;
}

expander > title:hover {
    background-color: rgba(255, 255, 255, 0.08);
}

.shoclaw-viewport {
    background-color: #14151a;
}

.shoclaw-sidebar {
    background-color: #0b0d12;
    border-right: 1px solid rgba(255, 255, 255, 0.05);
    color: #e4e4e7;
}

.shoclaw-sidebar-right {
    border-right: none;
    border-left: 1px solid rgba(255, 255, 255, 0.05);
}

.shoclaw-icon-btn {
    background-color: transparent;
    background-image: none;
    color: #9ca3af;
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 2px 5px;
    min-height: 22px;
    min-width: 22px;
    box-shadow: none;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

.shoclaw-icon-btn:hover {
    background-color: rgba(249, 115, 22, 0.16);
    border-color: rgba(249, 115, 22, 0.28);
    color: #ffffff;
}

.shoclaw-icon-btn:active {
    background-color: rgba(249, 115, 22, 0.26);
}

.shoclaw-icon-disabled,
.shoclaw-icon-disabled:hover,
.shoclaw-icon-disabled:active {
    background-color: transparent;
    border-color: transparent;
}

.shoclaw-rdm-handle {
    background-color: rgba(255, 255, 255, 0.08);
    border-radius: 3px;
    transition: background-color 120ms ease;
}

.shoclaw-rdm-handle:hover {
    background-color: rgba(249, 115, 22, 0.55);
}

.shoclaw-tab-row {
    background-color: transparent;
    border-radius: 10px;
    border: 1.5px solid transparent;
    padding: 2px 4px;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

.shoclaw-tab-row.is-hovered {
    background-color: rgba(249, 115, 22, 0.16);
    border-color: transparent;
}

.shoclaw-tab-row-active {
    background-color: rgba(249, 115, 22, 0.06);
    border: 1.5px solid #f97316;
    border-radius: 10px;
    padding: 2px 4px;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

.shoclaw-tab-row-active.is-hovered {
    background-color: rgba(249, 115, 22, 0.14);
    border-color: #fb923c;
}

.shoclaw-tab-row-compact {
    padding: 0;
    min-width: 36px;
    min-height: 36px;
    border-radius: 10px;
}

.shoclaw-tab-btn {
    background-color: transparent;
    background-image: none;
    border: none;
    border-radius: 6px;
    box-shadow: none;
    color: #e4e4e7;
    font-size: 12.5px;
    padding: 4px 5px;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

.shoclaw-tab-btn-compact {
    padding: 0;
    min-width: 34px;
    min-height: 34px;
}

.shoclaw-tab-btn:hover {
    color: #ffffff;
}

.shoclaw-tab-sleeping {
    color: #71717a;
}

.shoclaw-tab-close {
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    color: #9ca3af;
    min-width: 20px;
    min-height: 20px;
    padding: 2px;
    border-radius: 6px;
    transition: all 130ms ease;
}

.shoclaw-tab-close:hover {
    background-color: rgba(249, 115, 22, 0.22);
    color: #ffedd5;
}

button.shoclaw-pinned-pill {
    background-color: transparent;
    background-image: none;
    border: 1px solid transparent;
    border-radius: 8px;
    min-height: 30px;
    padding: 4px 8px;
    box-shadow: none;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

button.shoclaw-pinned-pill-compact {
    padding: 0;
    min-width: 36px;
    min-height: 36px;
}

button.shoclaw-pinned-pill:hover {
    background-color: rgba(249, 115, 22, 0.16);
    border-color: transparent;
}

button.shoclaw-pinned-pill-active {
    background-color: rgba(249, 115, 22, 0.06);
    border: 1.5px solid #f97316;
}

button.shoclaw-pinned-circle {
    background-color: transparent;
    background-image: none;
    border: 1.5px solid transparent;
    border-radius: 10px;
    min-width: 34px;
    min-height: 34px;
    padding: 0;
    box-shadow: none;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

button.shoclaw-pinned-circle:hover {
    background-color: rgba(249, 115, 22, 0.16);
    border-color: transparent;
}

button.shoclaw-pinned-circle-active {
    background-color: rgba(249, 115, 22, 0.06);
    border: 1.5px solid #f97316;
    border-radius: 10px;
}

button.shoclaw-footer-active {
    background-color: rgba(249, 115, 22, 0.18);
    border: 1.5px solid #f97316;
    border-radius: 9999px;
}

button.shoclaw-bm-item {
    background-color: transparent;
    background-image: none;
    color: #e4e4e7;
    border: 1px solid transparent;
    border-radius: 7px;
    padding: 5px 8px;
    font-size: 12.5px;
    box-shadow: none;
    transition: all 120ms ease;
}

button.shoclaw-bm-item:hover {
    background-color: rgba(249, 115, 22, 0.14);
    border-color: rgba(249, 115, 22, 0.42);
    color: #ffedd5;
}

.shoclaw-drop-before {
    border-top: 2px solid #f97316;
    background-color: rgba(249, 115, 22, 0.10);
}

.shoclaw-drop-after {
    border-bottom: 2px solid #f97316;
    background-color: rgba(249, 115, 22, 0.10);
}

.shoclaw-pw-card {
    background-color: #141720;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 12px;
    padding: 12px;
}

.shoclaw-pw-field-lbl {
    color: #71717a;
    font-size: 10px;
    font-weight: 600;
}

.shoclaw-pw-origin {
    color: #fb923c;
    font-size: 12.5px;
    font-weight: 600;
}

.shoclaw-split-header {
    background-color: #0b0d12;
    border-bottom: 1px solid rgba(249, 115, 22, 0.28);
    padding: 2px 8px;
}

.shoclaw-find-bar {
    background-color: #0d0f15;
    border-bottom: 1px solid rgba(249, 115, 22, 0.35);
    padding: 4px 10px;
}

scrolledwindow.shoclaw-clean-scroll scrollbar {
    background-color: transparent;
    border: none;
}

scrolledwindow.shoclaw-clean-scroll scrollbar slider {
    background-color: rgba(249, 115, 22, 0.28);
    min-width: 4px;
    border-radius: 9999px;
}

.shoclaw-pinned-divider {
    background-color: #f97316;
    min-height: 2px;
    border-radius: 2px;
    margin: 4px 6px;
}

.shoclaw-resizer {
    background-color: transparent;
    min-width: 4px;
    transition: background-color 140ms ease;
}

.shoclaw-resizer:hover {
    background-color: rgba(249, 115, 22, 0.55);
}

button.shoclaw-compact-close {
    background-color: #0d0f15;
    background-image: none;
    border: 1.2px solid #f97316;
    border-radius: 9999px;
    min-width: 15px;
    min-height: 15px;
    padding: 0;
    margin: 0;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.65);
    transition: background-color 120ms ease;
}

button.shoclaw-compact-close:hover {
    background-color: #dc2626;
    border-color: #ef4444;
}

.shoclaw-shield-banner {
    background-color: rgba(249, 115, 22, 0.14);
    border: 1px solid rgba(249, 115, 22, 0.35);
    border-radius: 10px;
    padding: 10px 12px;
}

.shoclaw-shield-banner-off {
    background-color: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 10px;
    padding: 10px 12px;
}

button.shoclaw-perm-pill {
    background-color: rgba(255, 255, 255, 0.05);
    background-image: none;
    color: #e4e4e7;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 9999px;
    padding: 2px 10px;
    min-height: 22px;
    font-size: 11px;
    box-shadow: none;
}

button.shoclaw-perm-pill:hover {
    background-color: rgba(249, 115, 22, 0.16);
    border-color: rgba(249, 115, 22, 0.55);
}

button.shoclaw-perm-allow {
    background-color: rgba(249, 115, 22, 0.18);
    border-color: rgba(249, 115, 22, 0.65);
    color: #fdba74;
}

button.shoclaw-perm-block {
    background-color: rgba(239, 68, 68, 0.16);
    border-color: rgba(239, 68, 68, 0.55);
    color: #fca5a5;
}

.shoclaw-dl-active {
    background-color: rgba(249, 115, 22, 0.20);
    border-color: rgba(249, 115, 22, 0.55);
    color: #fb923c;
}

.shoclaw-progress trough {
    background-color: rgba(255, 255, 255, 0.08);
    border-radius: 9999px;
    min-height: 5px;
}

.shoclaw-progress progress {
    background-color: #f97316;
    border-radius: 9999px;
    min-height: 5px;
}

.shoclaw-rdm-bar {
    background-color: #101218;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    padding: 4px 10px;
}

.shoclaw-rdm-active {
    border: 1px solid rgba(249, 115, 22, 0.55);
    box-shadow: 0 12px 36px rgba(0, 0, 0, 0.6);
}

.shoclaw-devtools {
    background-color: #0e1016;
    border-top: 1px solid rgba(255, 255, 255, 0.14);
    color: #e4e4e7;
}

button.shoclaw-dt-node {
    background-color: transparent;
    background-image: none;
    color: #cbd5e1;
    border: none;
    border-radius: 4px;
    padding: 2px 6px;
    font-family: monospace;
    font-size: 12px;
    box-shadow: none;
    transition: background-color 100ms ease;
}

button.shoclaw-dt-node:hover {
    background-color: rgba(255, 255, 255, 0.09);
    color: #ffffff;
}

.shoclaw-devtools-header {
    background-color: #13151d;
    border-bottom: 1px solid rgba(255, 255, 255, 0.07);
    padding: 3px 8px;
}

button.shoclaw-dt-tab {
    background-color: transparent;
    background-image: none;
    color: #8b90a0;
    border: none;
    border-bottom: 2px solid transparent;
    border-radius: 0;
    padding: 4px 10px;
    font-size: 12px;
    font-weight: 500;
    box-shadow: none;
    transition: all 130ms ease;
}

button.shoclaw-dt-tab:hover {
    color: #f4f4f5;
    background-color: rgba(255, 255, 255, 0.05);
}

button.shoclaw-dt-tab-active {
    color: #f97316;
    border-bottom: 2px solid #f97316;
}

.shoclaw-dt-repl {
    background-color: #13151d;
    border-top: 1px solid rgba(255, 255, 255, 0.07);
    padding: 2px 8px;
}

.shoclaw-dt-prompt {
    color: #f97316;
    font-weight: 700;
}

.shoclaw-dt-text {
    background-color: #0e1016;
    color: #d4d4d8;
    font-size: 12px;
    padding: 8px;
}

.shoclaw-dt-log {
    color: #e4e4e7;
    font-family: monospace;
    font-size: 12px;
}

.shoclaw-dt-res {
    color: #38bdf8;
    font-family: monospace;
    font-size: 12px;
}

.shoclaw-dt-warn {
    color: #fbbf24;
    font-family: monospace;
    font-size: 12px;
}

.shoclaw-dt-err {
    color: #f87171;
    font-family: monospace;
    font-size: 12px;
}

.shoclaw-newtab-btn {
    background-color: transparent;
    background-image: none;
    color: #9ca3af;
    border: 1.5px solid transparent;
    border-radius: 10px;
    padding: 6px 8px;
    font-size: 12.5px;
    font-weight: 500;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-newtab-btn:hover {
    background-color: rgba(249, 115, 22, 0.16);
    border-color: transparent;
    color: #ffedd5;
}

.shoclaw-newtab-btn:active {
    background-color: rgba(249, 115, 22, 0.24);
}

.shoclaw-startpage {
    background-color: #14151a;
    color: #f4f4f5;
}

.shoclaw-brand-hero {
    color: #f4f4f5;
    font-size: 32px;
    font-weight: 700;
}

.shoclaw-omnibar-box {
    background-color: #1f212a;
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 9999px;
    padding: 6px 16px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.28);
    transition: all 160ms ease;
}

.shoclaw-omnibar-box:hover {
    background-color: #252834;
    border-color: rgba(255, 255, 255, 0.19);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.36);
}

.shoclaw-omnibar-box:focus-within {
    border-color: rgba(249, 115, 22, 0.78);
    background-color: #262a37;
    box-shadow: 0 0 0 3px rgba(249, 115, 22, 0.18), 0 12px 30px rgba(0, 0, 0, 0.40);
}

.shoclaw-omnibar {
    background-color: transparent;
    background-image: none;
    color: #f4f4f5;
    border: none;
    padding: 6px 4px;
    font-size: 14px;
    box-shadow: none;
}

.shoclaw-shortcut-btn {
    background-color: #1e2029;
    background-image: none;
    color: #d4d4d8;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 14px;
    min-width: 68px;
    min-height: 68px;
    padding: 12px;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.22);
    transition: all 160ms ease;
}

.shoclaw-shortcut-btn:hover {
    background-color: #292d3b;
    border-color: rgba(255, 255, 255, 0.24);
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.36);
    color: #ffffff;
}

.shoclaw-shortcut-btn:active {
    background-color: #303546;
}

.shoclaw-shortcut-label {
    color: #b4b8c5;
    font-size: 11.5px;
    font-weight: 500;
    transition: color 140ms ease;
}

.shoclaw-shortcut-menu-btn {
    background-color: #2b2f3e;
    background-image: none;
    color: #e4e4e7;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 9999px;
    min-width: 20px;
    min-height: 20px;
    padding: 0 3px;
    margin: 4px;
    font-size: 11px;
    font-weight: 700;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.45);
    opacity: 0;
    transition: all 140ms ease;
}

.shoclaw-shortcut-menu-btn.is-visible,
.shoclaw-shortcut-menu-btn:hover,
.shoclaw-shortcut-menu-btn:focus {
    opacity: 1;
}

.shoclaw-shortcut-menu-btn:hover {
    background-color: #f97316;
    border-color: #fb923c;
    color: #090a0d;
}

.shoclaw-popover {
    background-color: #1c1e27;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 12px;
    color: #f4f4f5;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.55);
}

button.shoclaw-menu-item {
    background-color: transparent;
    background-image: none;
    color: #e4e4e7;
    border: 1px solid transparent;
    border-radius: 7px;
    padding: 7px 12px;
    font-size: 12.5px;
    box-shadow: none;
    transition: all 130ms ease;
}

button.shoclaw-menu-item:hover {
    background-color: rgba(255, 255, 255, 0.13);
    border-color: rgba(255, 255, 255, 0.08);
    color: #ffffff;
}

button.shoclaw-menu-danger {
    color: #f87171;
}

button.shoclaw-menu-danger:hover {
    background-color: rgba(239, 68, 68, 0.24);
    border-color: rgba(239, 68, 68, 0.35);
    color: #fecaca;
}

.shoclaw-divider {
    background-color: rgba(255, 255, 255, 0.08);
    min-height: 1px;
}

.shoclaw-input {
    background-color: #121319;
    background-image: none;
    color: #f4f4f5;
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 8px;
    padding: 7px 10px;
    font-size: 13px;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-input:hover {
    border-color: rgba(255, 255, 255, 0.22);
}

.shoclaw-input:focus {
    border-color: #f97316;
}

.shoclaw-palette-backdrop {
    background-color: rgba(7, 8, 12, 0.66);
}

.shoclaw-palette-modal {
    background-color: #171922;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 14px;
    color: #f4f4f5;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.72);
}

.shoclaw-palette-header {
    background-color: #1d202b;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 14px 14px 0 0;
    padding: 6px 14px;
}

.shoclaw-palette-entry {
    background-color: transparent;
    background-image: none;
    color: #f4f4f5;
    border: none;
    padding: 10px 8px;
    font-size: 15px;
    box-shadow: none;
}

.shoclaw-palette-list {
    background-color: #171922;
    padding: 6px;
}

.shoclaw-palette-row {
    padding: 9px 12px;
    border-radius: 9px;
    color: #e4e4e7;
    transition: all 120ms ease;
}

.shoclaw-palette-row:hover {
    background-color: rgba(255, 255, 255, 0.08);
}

.shoclaw-palette-row:selected {
    background-color: #272b3b;
    color: #ffffff;
}

.shoclaw-kbd {
    background-color: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 5px;
    color: #b4b8c5;
    font-size: 10.5px;
    padding: 2px 6px;
}

.shoclaw-palette-footer {
    background-color: #12141c;
    border-top: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 0 0 14px 14px;
    color: #71717a;
    font-size: 11px;
    padding: 8px 14px;
}

.shoclaw-settings {
    background-color: #14151a;
    color: #f4f4f5;
}

.shoclaw-settings-rail {
    background-color: #101116;
    border-right: 1px solid rgba(255, 255, 255, 0.07);
}

.shoclaw-settings-heading {
    color: #f4f4f5;
    font-size: 20px;
    font-weight: 600;
}

.shoclaw-settings-section {
    color: #b4b8c5;
    font-size: 12px;
    font-weight: 600;
}

.shoclaw-settings-nav-btn {
    background-color: transparent;
    background-image: none;
    color: #a1a1aa;
    border: 1px solid transparent;
    border-radius: 9px;
    padding: 8px 12px;
    font-size: 13px;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-settings-nav-btn:hover {
    background-color: rgba(255, 255, 255, 0.09);
    color: #ffffff;
}

.shoclaw-settings-nav-active {
    background-color: #222532;
    border: 1px solid rgba(255, 255, 255, 0.14);
    color: #ffffff;
}

.shoclaw-settings-card {
    background-color: #1b1d26;
    border: 1px solid rgba(255, 255, 255, 0.09);
    border-radius: 12px;
    padding: 16px;
}

.shoclaw-muted {
    color: #8b90a0;
    font-size: 12px;
}

.shoclaw-primary-btn {
    background-color: #f97316;
    background-image: none;
    color: #090a0d;
    border: none;
    border-radius: 9px;
    padding: 8px 14px;
    font-weight: 600;
    font-size: 12.5px;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-primary-btn:hover {
    background-color: #fb923c;
}

.shoclaw-drag-ghost {
    background-color: #141720;
    color: #ffffff;
    border: 1.5px solid #f97316;
    border-radius: 10px;
    padding: 5px 10px;
    box-shadow: 0 10px 24px rgba(0, 0, 0, 0.65), 0 0 0 1px rgba(249, 115, 22, 0.25);
}

.shoclaw-drag-preview-float {
    background-color: #141720;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 10px;
    padding: 6px;
    box-shadow: 0 16px 36px rgba(0, 0, 0, 0.72);
}

.shoclaw-split-drop-hint {
    background-color: rgba(249, 115, 22, 0.12);
    border: 2px dashed rgba(249, 115, 22, 0.78);
    border-radius: 14px;
    margin: 14px;
    color: #ffedd5;
    font-weight: 600;
    font-size: 14px;
}

.shoclaw-density-compact .shoclaw-topbar {
    padding: 1px 4px;
}

.shoclaw-density-compact .shoclaw-url-pill {
    min-height: 24px;
}

.shoclaw-density-compact .shoclaw-tab-btn {
    padding: 3px 6px;
}

.shoclaw-density-touch .shoclaw-topbar {
    padding: 6px 10px;
}

.shoclaw-density-touch .shoclaw-url-pill {
    min-height: 34px;
}

.shoclaw-density-touch .shoclaw-tab-btn {
    padding: 9px 10px;
}

.shoclaw-choice-card {
    background-color: #15171f;
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 10px;
    padding: 10px 12px;
    color: #d4d4d8;
    transition: all 140ms ease;
}

.shoclaw-choice-card:hover {
    background-color: #1d202b;
    border-color: rgba(255, 255, 255, 0.22);
    color: #ffffff;
}

.shoclaw-choice-card-active {
    background-color: rgba(249, 115, 22, 0.14);
    border: 1.5px solid #f97316;
    border-radius: 10px;
    padding: 10px 12px;
    color: #ffffff;
}

.shoclaw-settings-subrow {
    background-color: #14161e;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 9px;
    padding: 10px 12px;
}

.shoclaw-engine-row {
    background-color: #15171f;
    border: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 8px;
    padding: 6px 10px;
}

.shoclaw-recent-card {
    background-color: rgba(20, 22, 30, 0.84);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 10px;
    padding: 10px 14px;
}

button.shoclaw-zoom-pill {
    background-color: rgba(249, 115, 22, 0.16);
    background-image: none;
    color: #fb923c;
    border: 1px solid rgba(249, 115, 22, 0.42);
    border-radius: 9999px;
    padding: 1px 9px;
    min-height: 20px;
    min-width: 0;
    font-size: 11px;
    font-weight: 700;
    box-shadow: none;
    transition: all 120ms ease;
}

button.shoclaw-zoom-pill:hover {
    background-color: rgba(249, 115, 22, 0.28);
    color: #ffedd5;
}

button.shoclaw-suggest-primary {
    background-color: rgba(249, 115, 22, 0.24);
    border: 1px solid rgba(249, 115, 22, 0.50);
    border-radius: 8px;
    color: #ffffff;
}

button.shoclaw-suggest-primary:hover {
    background-color: rgba(249, 115, 22, 0.34);
}

.shoclaw-suggest-section {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.02em;
}

.shoclaw-dl-row {
    border-radius: 8px;
    padding: 4px 6px;
    transition: background-color 140ms ease;
}

.shoclaw-dl-row:hover,
.shoclaw-dl-row.is-hovered {
    background-color: rgba(255, 255, 255, 0.09);
}

button.shoclaw-dl-main-btn,
button.shoclaw-dl-main-btn:hover,
button.shoclaw-dl-main-btn:active {
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    padding: 2px 4px;
}

button.shoclaw-audio-badge {
    background-color: #11131a;
    background-image: none;
    border: 1.5px solid #fb923c;
    border-radius: 9999px;
    padding: 0;
    min-width: 16px;
    min-height: 16px;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.55);
}

button.shoclaw-audio-badge:hover {
    background-color: #f97316;
    border-color: #ffedd5;
}

button.shoclaw-audio-badge-muted {
    border-color: #71717a;
}

.shoclaw-htabbar {
    background-color: #090b10;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    padding: 4px 8px 2px 8px;
}

.shoclaw-htab-pill {
    background-color: transparent;
    border: 1.5px solid transparent;
    border-radius: 9px;
    padding: 0 4px 0 2px;
    min-height: 30px;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

.shoclaw-htab-pill.is-hovered {
    background-color: rgba(249, 115, 22, 0.14);
}

.shoclaw-htab-pill-active {
    background-color: #171923;
    border: 1.5px solid #f97316;
    border-radius: 9px;
    padding: 0 4px 0 2px;
    min-height: 30px;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

.shoclaw-htab-pill-active.is-hovered {
    background-color: #1d2030;
    border-color: #fb923c;
}

button.shoclaw-htab-inner {
    background-color: transparent;
    background-image: none;
    border: none;
    color: #a1a1aa;
    padding: 3px 4px 3px 8px;
    min-height: 26px;
    box-shadow: none;
    transition: color 160ms ease;
}

.shoclaw-htab-pill.is-hovered button.shoclaw-htab-inner,
.shoclaw-htab-pill-active button.shoclaw-htab-inner {
    color: #ffffff;
}

button.shoclaw-htab {
    background-color: transparent;
    background-image: none;
    color: #a1a1aa;
    border: 1px solid transparent;
    border-radius: 8px;
    padding: 4px 8px;
    min-height: 28px;
    box-shadow: none;
    transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

button.shoclaw-htab:hover {
    background-color: rgba(249, 115, 22, 0.14);
    color: #ffffff;
}

button.shoclaw-htab-active {
    background-color: #171923;
    background-image: none;
    color: #ffffff;
    border: 1px solid #f97316;
    border-radius: 8px;
    padding: 4px 8px;
    min-height: 28px;
    box-shadow: none;
}

button.shoclaw-htab-pinned {
    background-color: rgba(255, 255, 255, 0.05);
    background-image: none;
    border: 1px solid transparent;
    border-radius: 8px;
    padding: 4px 7px;
    min-height: 28px;
    min-width: 28px;
    box-shadow: none;
}

button.shoclaw-htab-pinned:hover {
    background-color: rgba(249, 115, 22, 0.18);
}

button.shoclaw-htab-pinned-active {
    background-color: #171923;
    border: 1px solid #f97316;
}

.shoclaw-preview-card {
    background-color: #11131b;
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 10px;
    padding: 8px;
}

.shoclaw-secondary-btn {
    background-color: #232633;
    background-image: none;
    color: #e4e4e7;
    border: 1px solid rgba(255, 255, 255, 0.11);
    border-radius: 9px;
    padding: 8px 14px;
    font-weight: 500;
    font-size: 12.5px;
    box-shadow: none;
    transition: all 140ms ease;
}

.shoclaw-secondary-btn:hover {
    background-color: #2f3447;
    border-color: rgba(255, 255, 255, 0.22);
    color: #ffffff;
}
"#;

pub const LOGO_PNG_BYTES: &[u8] = include_bytes!("../../assets/logo_128.png");

#[cfg(target_os = "linux")]
pub fn load_logo_pixbuf(size: i32) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    build_full_bleed_logo_pixbuf(size)
}

#[cfg(target_os = "linux")]
pub fn create_logo_image(size: i32) -> gtk::Image {
    match load_logo_pixbuf(size) {
        Some(pb) => gtk::Image::from_pixbuf(Some(&pb)),
        None => gtk::Image::from_icon_name(Some("web-browser"), gtk::IconSize::Dialog),
    }
}

#[cfg(target_os = "linux")]
fn build_full_bleed_logo_pixbuf(target_size: i32) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    use gtk::gdk_pixbuf::prelude::PixbufLoaderExt;

    let loader = gtk::gdk_pixbuf::PixbufLoader::new();
    loader.write(LOGO_PNG_BYTES).ok()?;
    loader.close().ok()?;
    let pb = loader.pixbuf()?;
    let w = pb.width();
    let h = pb.height();
    let n_ch = pb.n_channels();
    let stride = pb.rowstride() as usize;

    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0;
    let mut max_y = 0;

    if n_ch == 4 {
        let pixels = unsafe { pb.pixels() };
        for y in 0..h {
            let row = (y as usize) * stride;
            for x in 0..w {
                let alpha = pixels[row + (x as usize) * 4 + 3];
                if alpha > 64 {
                    if x < min_x { min_x = x; }
                    if y < min_y { min_y = y; }
                    if x > max_x { max_x = x; }
                    if y > max_y { max_y = y; }
                }
            }
        }
    }

    if max_x > min_x && max_y > min_y {
        let pad = 2;
        min_x = (min_x - pad).max(0);
        min_y = (min_y - pad).max(0);
        max_x = (max_x + pad).min(w - 1);
        max_y = (max_y + pad).min(h - 1);
        let bw = (max_x - min_x + 1).max(1);
        let bh = (max_y - min_y + 1).max(1);
        let side = bw.max(bh);
        let cx = min_x + bw / 2;
        let cy = min_y + bh / 2;
        let sx = (cx - side / 2).clamp(0, (w - side).max(0));
        let sy = (cy - side / 2).clamp(0, (h - side).max(0));
        let crop_w = side.min(w - sx);
        let crop_h = side.min(h - sy);
        let cropped = pb.new_subpixbuf(sx, sy, crop_w, crop_h);
        cropped.scale_simple(
            target_size,
            target_size,
            gtk::gdk_pixbuf::InterpType::Hyper,
        )
    } else {
        pb.scale_simple(
            target_size,
            target_size,
            gtk::gdk_pixbuf::InterpType::Hyper,
        )
    }
}

#[cfg(target_os = "linux")]
pub fn ensure_wayland_app_identity() {
    gtk::glib::set_prgname(Some("shoclaw"));
    gtk::glib::set_application_name("Shoclaw");

    if let Some(home) = std::env::var_os("HOME") {
        let base = std::path::PathBuf::from(home).join(".local/share");
        let icon_dir_256 = base.join("icons/hicolor/256x256/apps");
        let icon_dir_128 = base.join("icons/hicolor/128x128/apps");
        let app_dir = base.join("applications");
        let _ = std::fs::create_dir_all(&icon_dir_256);
        let _ = std::fs::create_dir_all(&icon_dir_128);
        let _ = std::fs::create_dir_all(&app_dir);

        let icon_path = icon_dir_256.join("shoclaw.png");
        if let Some(full_bleed) = build_full_bleed_logo_pixbuf(256) {
            let _ = full_bleed.savev(&icon_path, "png", &[]);
        } else {
            let _ = std::fs::write(&icon_path, LOGO_PNG_BYTES);
        }
        let icon_path_128 = icon_dir_128.join("shoclaw.png");
        if let Some(full_bleed_128) = build_full_bleed_logo_pixbuf(128) {
            let _ = full_bleed_128.savev(&icon_path_128, "png", &[]);
        }

        let _ = std::process::Command::new("gtk-update-icon-cache")
            .args(["-f", "-t"])
            .arg(base.join("icons/hicolor"))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();

        let desktop_path = app_dir.join("shoclaw.desktop");
        let exe_str = std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "shoclaw".to_string());
        let desktop_entry = format!(
            "[Desktop Entry]\nType=Application\nName=Shoclaw\nComment=Lightweight Native Rust Browser\nExec={} %u\nIcon={}\nTerminal=false\nCategories=Network;WebBrowser;\nMimeType=text/html;text/xml;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;\nStartupWMClass=shoclaw\n",
            exe_str,
            icon_path.to_string_lossy()
        );
        let _ = std::fs::write(&desktop_path, desktop_entry);
    }
}

fn mimeapps_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    base.join("mimeapps.list")
}

pub fn is_default_browser() -> bool {
    if let Ok(content) = std::fs::read_to_string(mimeapps_path()) {
        for line in content.lines() {
            let l = line.trim();
            if (l.starts_with("x-scheme-handler/http=") || l.starts_with("x-scheme-handler/https="))
                && l.to_lowercase().contains("shoclaw")
            {
                return true;
            }
        }
    }
    false
}

#[cfg(target_os = "linux")]
pub fn set_as_default_browser() -> bool {
    ensure_wayland_app_identity();
    let path = mimeapps_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = existing.lines().map(|s| s.to_string()).collect();
    if !lines.iter().any(|l| l.trim() == "[Default Applications]") {
        lines.insert(0, "[Default Applications]".to_string());
    }
    let keys = [
        "text/html",
        "x-scheme-handler/http",
        "x-scheme-handler/https",
    ];
    for key in keys {
        let entry = format!("{}=shoclaw.desktop", key);
        if let Some(slot) = lines
            .iter_mut()
            .find(|l| l.trim_start().starts_with(&format!("{}=", key)))
        {
            *slot = entry;
        } else if let Some(pos) = lines.iter().position(|l| l.trim() == "[Default Applications]") {
            lines.insert(pos + 1, entry);
        }
    }
    let written = std::fs::write(&path, format!("{}\n", lines.join("\n"))).is_ok();
    let _ = std::process::Command::new("xdg-settings")
        .args(["set", "default-web-browser", "shoclaw.desktop"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    written
}

const SHOCLAW_LIGHT_OVERRIDE_CSS: &str = r#"
.shoclaw-shell {
    background-color: #f4f5f7;
    color: #18181b;
}

.shoclaw-topbar,
.shoclaw-bookmarks-bar {
    background-color: #ebedf0;
    border-bottom: 1px solid rgba(0, 0, 0, 0.08);
    color: #18181b;
}

.shoclaw-url-pill:hover {
    background-color: rgba(0, 0, 0, 0.05);
    border-color: rgba(0, 0, 0, 0.08);
}

.shoclaw-url-pill.is-focused {
    background-color: #ffffff;
    border-color: #f97316;
}

.shoclaw-topbar-url {
    color: #18181b;
    caret-color: #f97316;
}

.shoclaw-sidebar {
    background-color: #eaedf2;
    border-right: 1px solid rgba(0, 0, 0, 0.08);
    color: #18181b;
}

.shoclaw-tab-row {
    color: #3f3f46;
}

.shoclaw-tab-row.is-hovered {
    background-color: rgba(249, 115, 22, 0.14);
    color: #18181b;
}

.shoclaw-tab-row-active {
    background-color: #ffffff;
    border: 1px solid #f97316;
    color: #18181b;
}

.shoclaw-tab-btn {
    color: #18181b;
}

.shoclaw-pinned-pill,
.shoclaw-pinned-circle {
    background-color: #dfe3ea;
    color: #18181b;
}

.shoclaw-pinned-pill-active,
.shoclaw-pinned-circle-active {
    background-color: #ffffff;
    border: 1.5px solid #f97316;
}

.shoclaw-newtab-btn {
    color: #3f3f46;
}

.shoclaw-newtab-btn:hover {
    background-color: rgba(249, 115, 22, 0.14);
    color: #18181b;
}

.shoclaw-bm-drawer {
    background-color: #f1f3f6;
    border-right: 1px solid rgba(0, 0, 0, 0.09);
    color: #18181b;
}

.shoclaw-bm-search,
.shoclaw-input {
    background-color: #ffffff;
    color: #18181b;
    border: 1px solid rgba(0, 0, 0, 0.15);
}

.shoclaw-popover {
    background-color: #ffffff;
    color: #18181b;
    border: 1px solid rgba(0, 0, 0, 0.12);
}

.shoclaw-menu-item {
    color: #27272a;
}

.shoclaw-menu-item:hover {
    background-color: rgba(249, 115, 22, 0.14);
    color: #18181b;
}

.shoclaw-settings {
    background-color: #f6f7f9;
    color: #18181b;
}

.shoclaw-settings-rail {
    background-color: #eceef2;
    border-right: 1px solid rgba(0, 0, 0, 0.08);
}

.shoclaw-settings-heading,
.shoclaw-settings-section {
    color: #18181b;
}

.shoclaw-settings-nav-btn {
    color: #52525b;
}

.shoclaw-settings-nav-btn:hover {
    background-color: rgba(0, 0, 0, 0.06);
    color: #18181b;
}

.shoclaw-settings-nav-active {
    background-color: #ffffff;
    border: 1px solid rgba(0, 0, 0, 0.12);
    color: #18181b;
}

.shoclaw-settings-card,
.shoclaw-pw-card,
.shoclaw-palette-modal {
    background-color: #ffffff;
    border: 1px solid rgba(0, 0, 0, 0.09);
    color: #18181b;
}

.shoclaw-settings-subrow,
.shoclaw-engine-row,
.shoclaw-choice-card {
    background-color: #f4f5f7;
    border: 1px solid rgba(0, 0, 0, 0.09);
    color: #27272a;
}

.shoclaw-choice-card-active {
    background-color: rgba(249, 115, 22, 0.14);
    border: 1.5px solid #f97316;
    color: #18181b;
}

.shoclaw-secondary-btn {
    background-color: #e4e7ec;
    color: #18181b;
    border: 1px solid rgba(0, 0, 0, 0.12);
}

.shoclaw-secondary-btn:hover {
    background-color: #d6dae2;
    color: #09090b;
}

.shoclaw-muted {
    color: #52525b;
}

.shoclaw-drag-ghost {
    background-color: #ffffff;
    color: #18181b;
    border: 1.5px solid #f97316;
}

.shoclaw-startpage {
    background-color: #f4f5f7;
    color: #18181b;
}

.shoclaw-brand-hero {
    color: #18181b;
}

.shoclaw-omnibar-box {
    background-color: #ffffff;
    border: 1px solid rgba(0, 0, 0, 0.14);
}

.shoclaw-omnibar {
    color: #18181b;
}

.shoclaw-shortcut-btn {
    background-color: rgba(255, 255, 255, 0.85);
    border: 1px solid rgba(0, 0, 0, 0.10);
}

.shoclaw-shortcut-label {
    color: #18181b;
}

.shoclaw-htabbar {
    background-color: #e4e7ec;
    border-bottom: 1px solid rgba(0, 0, 0, 0.08);
}

button.shoclaw-htab,
button.shoclaw-htab-inner {
    color: #3f3f46;
}

.shoclaw-htab-pill.is-hovered {
    background-color: rgba(249, 115, 22, 0.12);
}

.shoclaw-htab-pill.is-hovered button.shoclaw-htab-inner,
.shoclaw-htab-pill-active button.shoclaw-htab-inner {
    color: #18181b;
}

.shoclaw-htab-pill-active,
button.shoclaw-htab-active,
button.shoclaw-htab-pinned-active {
    background-color: #ffffff;
    color: #18181b;
    border: 1.5px solid #f97316;
}

button.shoclaw-htab-pinned {
    background-color: rgba(0, 0, 0, 0.05);
}

button.shoclaw-zoom-pill {
    background-color: rgba(249, 115, 22, 0.14);
    color: #ea580c;
    border: 1px solid rgba(249, 115, 22, 0.45);
}

.shoclaw-preview-card {
    background-color: #ffffff;
    border: 1px solid rgba(0, 0, 0, 0.14);
    color: #18181b;
}

.shoclaw-sidebar-right {
    border-right: none;
    border-left: 1px solid rgba(0, 0, 0, 0.08);
}

button.shoclaw-engine-pill {
    background-color: rgba(0, 0, 0, 0.07);
    color: #18181b;
}

button.shoclaw-engine-pill:hover {
    background-color: rgba(249, 115, 22, 0.16);
    border-color: rgba(249, 115, 22, 0.35);
}

.shoclaw-folder-tree {
    background-color: #f4f5f7;
    border: 1px solid rgba(0, 0, 0, 0.12);
}

.shoclaw-customize-section {
    color: #18181b;
}

button.shoclaw-bm-bar-item {
    color: #3f3f46;
}

button.shoclaw-bm-bar-item:hover {
    background-color: rgba(249, 115, 22, 0.12);
    color: #18181b;
}

.shoclaw-bm-sep {
    background-color: rgba(0, 0, 0, 0.15);
}
"#;

pub fn detect_system_prefers_light() -> bool {
    if let Ok(out) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .stderr(std::process::Stdio::null())
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout).to_lowercase();
        if s.contains("prefer-dark") {
            return false;
        }
        if s.contains("prefer-light") || s.contains("default") {
            return true;
        }
    }
    false
}

#[cfg(target_os = "linux")]
std::thread_local! {
    static ACTIVE_CSS_PROVIDER: std::cell::RefCell<Option<gtk::CssProvider>> =
        const { std::cell::RefCell::new(None) };
}

pub fn accent_palette(accent_hex: &str) -> (&'static str, &'static str, &'static str) {
    match accent_hex.to_lowercase().as_str() {
        "#ef4444" => ("#ef4444", "#f87171", "239, 68, 68"),
        "#06b6d4" => ("#06b6d4", "#22d3ee", "6, 182, 212"),
        "#10b981" => ("#10b981", "#34d399", "16, 185, 129"),
        "#8b5cf6" => ("#8b5cf6", "#a78bfa", "139, 92, 246"),
        _ => ("#f97316", "#fb923c", "249, 115, 22"),
    }
}

#[cfg(target_os = "linux")]
pub fn install_global_css_themed(accent_hex: &str, color_scheme: &str) {
    use gtk::prelude::*;

    let use_light = match color_scheme {
        "light" => true,
        "system" => detect_system_prefers_light(),
        _ => false,
    };

    let mut raw = String::from(SHOCLAW_GTK_CSS);
    if use_light {
        raw.push('\n');
        raw.push_str(SHOCLAW_LIGHT_OVERRIDE_CSS);
    }

    let (primary, light, rgb) = accent_palette(accent_hex);
    let themed_css = if primary == "#f97316" {
        raw
    } else {
        raw.replace("#f97316", primary)
            .replace("#fb923c", light)
            .replace("249, 115, 22", rgb)
    };

    let provider = gtk::CssProvider::new();
    if let Err(err) = provider.load_from_data(themed_css.as_bytes()) {
        eprintln!("[UI Theme] Failed to parse GTK CSS: {}", err);
        return;
    }

    if let Some(screen) = gtk::gdk::Screen::default() {
        ACTIVE_CSS_PROVIDER.with(|slot| {
            let mut prev = slot.borrow_mut();
            if let Some(old) = prev.take() {
                gtk::StyleContext::remove_provider_for_screen(&screen, &old);
            }
            gtk::StyleContext::add_provider_for_screen(
                &screen,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
            *prev = Some(provider);
        });
    }
}

#[cfg(target_os = "linux")]
pub fn install_global_css_with_accent(accent_hex: &str) {
    install_global_css_themed(accent_hex, "dark");
}

#[cfg(target_os = "linux")]
pub fn install_global_css() {
    install_global_css_themed("#f97316", "dark");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gtk_css_contains_core_selectors() {
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-shell"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-topbar"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-sidebar"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-startpage"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-shortcut-menu-btn"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-settings"));
        assert!(SHOCLAW_GTK_CSS.contains(".shoclaw-palette-modal"));
    }

    #[test]
    fn test_embedded_logo_is_valid_png() {
        assert!(LOGO_PNG_BYTES.len() > 100);
        assert_eq!(&LOGO_PNG_BYTES[0..4], b"\x89PNG");
    }
}

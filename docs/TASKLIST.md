# Master Tasklist & Implementation Roadmap

## Project: Shoclaw Browser
**Current Phase:** Phase 9 (Cross-Platform GPU UI Migration — `iced` + `wgpu` → `v1.0.0-beta`)  
**Status Key:**
- `[ ]` Pending
- `[-]` In Progress
- `[x]` Completed

---

### Phase 1: Environment & Tooling Setup
- [x] Create project repository structure and documentation folder
- [x] Author comprehensive Product Requirements Document (`docs/PRD.md`)
- [x] Author Technical Architecture Document (`docs/ARCHITECTURE.md`)
- [x] Author Master Tasklist & Roadmap (`docs/TASKLIST.md`)
- [x] Initialize living changelog and session tracker (`session.md`)
- [x] Standardize Linux build environment (`cargo check` / `cargo test` with system `gtk3`, `webkit2gtk-4.1`, `libsoup-3.0`, removing NixOS flake dependency)

---

### Phase 2: Configuration & Data Modeling
- [x] Define `Config` data structures (`general`, `performance`, `appearance`, `keybindings`)
- [x] Implement TOML config loader with automatic default fallback (`~/.config/shoclaw/config.toml`)
- [x] Define `Tab` struct with lifecycle states (`Active`, `Idle`, `Sleeping`)
- [x] Implement `TabManager` skeleton (tab collection, active index pointer, LRU tracking)
- [x] Write unit tests for config parsing and tab state transitions

---

### Phase 3: Core Window & Chromium (CEF) Runtime
- [x] Implement `tao` native window initialization with custom window decorations
- [x] Migrate web rendering runtime from `wry` (WebKitGTK) to Chromium Embedded Framework (`cef` 158.1) with X11 child-window embedding inside GTK3 (`src/engine/mod.rs`)
- [x] Configure persistent Chromium profile (`~/.local/share/shoclaw/cef_profile`), session cookies, hardware acceleration, and Chrome DevTools docking (`F12` / `Ctrl+Shift+I`)
- [x] Handle window resize events, vertical DevTools splitter, and dynamic viewport bounds
- [x] Build navigation controls (`load_url`, `go_back`, `go_forward`, `reload`, `stop`, popup -> new tab, download hooks, and global keyboard shortcuts)

---

### Phase 4: Aggressive Tab Hibernation Engine
- [x] Implement `max_active_tabs` enforcement in `TabManager`
- [x] Implement WebKit teardown (`drop(webview)`) on tab hibernation
- [x] Implement instant WebKit reconstruction on wake-from-sleep
- [x] Implement Audio Guard: detect media playback to prevent active streaming tabs from sleeping
- [x] Measure and benchmark RAM consumption across 10, 20, and 50 open tabs

---

### Phase 5: Hybrid UI & Shoclaw Startpage
- [x] Migrate Hybrid UI & Startpage to pure Native GTK3 Rust widgets (`src/ui/theme.rs`, `src/ui/sidebar.rs`, `src/ui/startpage.rs`) with zero `.html` files and 0 MB WebKit Startpage
- [x] Implement Mode `expanded` (250px fixed vertical sidebar with tab titles and status)
- [x] Implement Mode `compact` (48px fixed icon-only vertical sidebar)
- [x] Implement Mode `hidden` (100% full-bleed web canvas)
- [x] Implement Mode `autohide` (mouse edge hover trigger for slide-in sidebar)
- [x] Implement IPC protocol (`AppEvent`) for bidirectional communication between Rust host and UI shell (`new_tab`, `switch_tab`, `close_tab`, `toggle_sidebar`, `navigate`, `go_back`, `go_forward`, `reload`, `audio_state`, `title_changed`)

---

### Phase 6: Floating Command Palette (Raycast / Spotlight Omnibar)
- [x] Migrate Floating Command Palette to Native GTK3 `gtk::Overlay` modal (`src/ui/palette.rs`, removing `assets/shoclaw_palette.html`)
- [x] Implement global shortcut listener (`Ctrl+K` / `Ctrl+T`) to toggle the palette across Tao window, sidebar, startpage, and content webviews
- [x] Implement fuzzy search filtering over open tabs (with real-time memory state badges: Active, Idle, 0 MB Sleeping)
- [x] Implement URL detection vs. default search engine query dispatcher
- [x] Implement command execution mode (prefix `>` for internal browser actions: `> sleep all`, `> sidebar expanded`, `> sidebar compact`, `> sidebar hidden`, `> new tab`, `> close tab`, `> reload`, `> back`, `> forward`, `> quit`)

---

### Phase 7: Content Shield & Adblocker
- [x] Integrate adblock filter into the CEF request interception pipeline
- [x] Block tracking beacons, advertising scripts, and telemetry requests
- [x] Add per-site Shield, Permissions, Cookies, Translate & Bookmarks UI

---

### Phase 8: Polish, Storage & Release
- [ ] Implement local SQLite database for search history and bookmarks
- [x] Add session restore (reopen tabs from previous session in sleeping state)
- [ ] Package standalone release binary (`cargo build --release`)
- [ ] Comprehensive performance profiling and leak checks

---

### Phase 9: Cross-Platform GPU UI Migration (`iced` + `wgpu`) & `v1.0.0-beta` Release
> **Goal:** Zero-copy GPU-accelerated 144fps+ UI & CEF rendering, minimal RAM/CPU on low-end laptops, 100% pure Rust (no HTML UI, no Electron), cross-platform Linux + Windows + macOS, and automated GitHub Actions builds.

- [x] **9.1 — Foundation & GPU CEF Viewport (`feat/v1-crossplatform`)**
  - [x] Decouple CEF core (`src/engine/mod.rs`) from Linux-only GTK3 (`gtk::DrawingArea` / `gtk::Popover` / `gtk::FileChooserNative`) into platform-agnostic frame + event channels
  - [x] Add `iced` (`wgpu` backend) + `rfd` (native file dialogs) in `Cargo.toml` and build the main GPU-accelerated window shell
  - [x] Render CEF OSR frames via `wgpu` texture upload / `iced::widget::shader` (144fps+ GPU scaling & compositing, zero CPU Cairo blit)
  - [x] Implement core Topbar (Back, Forward, Reload/Stop, URL Bar, Window Controls) and basic Tab switching/opening/closing

- [x] **9.2 — Tabs, Sidebar, Split View & Animations**
  - [x] Implement Vertical Sidebar (`Expanded`, `Compact`, `Hidden`, `Hover Expand`, Left/Right dock) + Horizontal Tab Bar
  - [x] Implement Pinned Tabs, Sleeping (0-MB) indicator, Audio/Mute clickable speaker badge, and smooth Loading Spinner + Comet Progress Bar
  - [x] Implement smooth Tab Drag & Drop reordering, Floating Tab Hover Preview, and Side-by-Side Split View

- [x] **9.3 — Startpage, Search Suggestions & Bookmarks**
  - [x] Implement `iced` Startpage with bundled/custom Wallpapers, Logo, Search Engine Picker, and customizable Quick Shortcuts
  - [x] Implement Live Web Search Suggestions + `Shoclaw Suggest` dropdown with full Keyboard Arrow (`↑`/`↓`/`Enter`) navigation
  - [x] Implement Bookmarks Toolbar (auto-hide when empty, custom folders, separators, right-click menu) + Bookmarks Drawer & Star Popover

- [x] **9.4 — Downloads, History, Passwords & OS Integration**
  - [x] Implement Firefox-style Downloads Popover & Library view (file-type badges, animated progress ring, Cancel `×`, Retry `↻`, Missing file detection, right-click menu)
  - [x] Integrate `rfd` native Save As dialog (Linux XDG Portal, Windows Win32, macOS Cocoa)
  - [x] Implement History Drawer & View, Password Manager (Save/Update prompt, Autofill, Vault Lock, CSV Import/Export)
  - [x] Implement Webpage Right-Click Context Menu, External Protocol Permission Dialog (`vscode://`, `antigravity://`, etc.), and Cross-Platform Single-Instance IPC (Unix socket on Linux/macOS + Named Pipe / Local TCP on Windows)

- [x] **9.5 — Full Settings, DevTools, CI/CD & `v1.0.0-beta` Release**
  - [x] Migrate all 8 Settings categories (`Home & Startup`, `Search`, `Privacy & Security`, `Passwords & Autofill`, `Appearance`, `Downloads`, `Tabs & Browsing`, `Shortcuts`) with live theme/accent switching
  - [x] Migrate Docked DevTools Pane & Responsive Design Mode (`Ctrl+Shift+M`)
  - [x] Add `.github/workflows/release.yml` for automated `cargo check` / `cargo test` + release builds for **Linux (`x86_64`)** and **Windows (`x86_64-pc-windows-msvc`)**
  - [x] Bump `Cargo.toml` to `1.0.0-beta`, run full verification, and tag `v1.0.0-beta`

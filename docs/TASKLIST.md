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

---

### Phase 10: Cross-Platform Low-Resource & High-FPS Performance Optimization (Tier 1 – Tier 3)
> **Goal:** Keep Shoclaw lightweight (~380–900 MB RAM even with 50+ medium/heavy tabs open, ~0.2–1.5% idle CPU) and native-smooth (60–144Hz scroll & video) across **Linux, Windows, and macOS** — strictly pure Rust + `iced`/`wgpu` + CEF (Zero Electron).

#### Tier 1 — Quick Wins (RAM, VRAM, Battery & Low-End Laptop Friendly)
- [ ] **10.1 — Pause Background Tabs (`host.was_hidden(true)`) + RAM/VRAM Buffer Cleanup**
  - [ ] Call `host.was_hidden(1)` when switching away from an active tab (and `was_hidden(0)` when visible) so Chromium halts background compositors, CSS animations, and GPU allocations without discarding tab state
  - [ ] Release/shrink `FrameBuffer.bgra` on hidden active tabs (retain only lightweight `240×140` hover thumbnail ~0.13 MB)
  - [ ] Cap `CefGpuPipeline` VRAM texture cache in `src/ui/viewport.rs` strictly to visible panes (1–3 textures instead of 8) to save shared RAM on iGPU laptops
- [ ] **10.2 — Idle-Aware Demand-Driven Frame Scheduling**
  - [ ] Replace constant 60–144Hz `window::frames()` polling in `src/ui/app.rs` with demand-driven ticks (high-rate ticks only when a CEF frame `generation` changes, UI animations run, or active drag/scroll is happening; drop to low-power ~10Hz/idle when static)
- [ ] **10.3 — Auto Monitor Refresh Rate + Eco / Potato Mode**
  - [ ] Auto-match CEF `windowless_frame_rate` to the active display's refresh rate (60Hz on standard laptops, 120–144Hz on high-refresh monitors) across Linux, Windows, and macOS
  - [ ] Add live **Eco / Potato Mode** toggle in `shoclaw://settings` (cap 60fps, disable tab hover thumbnails, `max_active_tabs = 2`, disable non-essential UI animations)

#### Tier 2 — Heavy Website Smoothness & Input Efficiency
- [ ] **10.4 — Coalesced / Direct `MouseMove` Forwarding in Webpage Viewport**
  - [ ] Prevent per-pixel `MouseMove` events inside `CefViewport` from triggering full Iced chrome `view()` widget tree rebuilds (coalesce to 1x/frame or forward directly to `CefBrowserHost`)
- [ ] **10.5 — Chromium Process/Cache Tuning & Native `adblock-rust` Filter Engine**
  - [ ] Add cross-platform Chromium memory switches (`--process-per-site`, bounded `--disk-cache-size` and `--media-cache-size`) to reduce per-tab renderer overhead on 4–8 GB RAM laptops
  - [ ] Upgrade Content Shield (`src/filter/`) to a full native Rust filter engine (`adblock-rust` + EasyList/EasyPrivacy) to block heavy ad/tracker scripts at the network layer before JS parsing

#### Tier 3 — Ultimate Native-Class 120–144Hz & Video Smoothness (Cross-Platform)
- [ ] **10.6 — Zero-Copy Shared GPU Texture (`on_accelerated_paint`)**
  - [ ] Implement zero-copy GPU surface import from CEF `on_accelerated_paint` into `wgpu` via `wgpu-hal` per OS:
    - [ ] **Linux:** DMA-BUF / Vulkan external memory import
    - [ ] **Windows:** D3D11 / DXGI shared texture handle import
    - [ ] **macOS:** `IOSurface` / Metal texture import
  - [ ] Keep automatic fallback to the optimized partial dirty-row `on_paint` path on older GPUs, software renderers, or VMs

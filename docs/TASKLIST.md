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

- [x] **9.5 — Full Settings, DevTools, CI/CD & `v0.9.9-beta` Checkpoint**
  - [x] Migrate all 8 Settings categories (`Home & Startup`, `Search`, `Privacy & Security`, `Passwords & Autofill`, `Appearance`, `Downloads`, `Tabs & Browsing`, `Shortcuts`) with live theme/accent switching
  - [x] Migrate Docked DevTools Pane (resizable right/bottom + persisted state) & Responsive Design Mode (`Ctrl+Shift+M`)
  - [x] Add `.github/workflows/release.yml` for automated `cargo check` / `cargo test` + release builds for **Linux (`x86_64`)** and **Windows (`x86_64-pc-windows-msvc`)**
  - [x] Verify full suite (`cargo check`, 30/30 tests, `--release` build) and create `v0.9.9-beta` checkpoint tag before `v1.0.0` hardening

---

### Phase 10: Clean Architecture Refactor (`src/ui/app.rs` Modularization)
> **Goal:** Break down the ~9.7k-line `src/ui/app.rs` God File into clean, maintainable, domain-focused sub-modules (without over-engineering) before adding Security, Eco Mode, Onboarding, and Performance Tier 1–3.

- [ ] **10.1 — Split UI State & Message Definitions**
  - [ ] Extract `Message`, `ShoclawApp` state structs, and theme/style helpers into dedicated `src/ui/state.rs` & `src/ui/theme.rs`
- [ ] **10.2 — Split Chrome, Startpage & Overlay Views**
  - [ ] Extract `view_topbar`, `view_horizontal_tabbar`, `view_sidebar`, and `view_bookmarks_toolbar` into `src/ui/chrome.rs`
  - [ ] Extract `view_startpage` and quick-shortcut popover into `src/ui/startpage.rs`
  - [ ] Extract hover previews, drag ghosts, tab context menu, site controls, and bookmark/translate/shield popovers into `src/ui/overlays.rs`
- [ ] **10.3 — Split `update()` Handlers by Domain & Dead-Code Audit**
  - [ ] Split `ShoclawApp::update` into clean domain handler modules (`tabs`, `navigation`, `settings`, `overlays`, `events`)
  - [ ] Run full dead-code / unused-asset audit and verify 0 warnings + all unit tests pass

---

### Phase 11: Security & Privacy Hardening (Pre-`v1.0.0` Mandatory Gate)
> **Goal:** Close all critical security gaps so user credentials, cookies, and OS processes are protected to production browser standards across Linux, Windows, and macOS.

- [ ] **11.1 — Encrypted Password Vault (`AES-256-GCM` / `ChaCha20-Poly1305` + OS Keyring + `Argon2id`)**
  - [ ] Replace plaintext `passwords.json` storage in `src/storage/mod.rs` with authenticated encryption (`AES-256-GCM` or `ChaCha20-Poly1305`)
  - [ ] Store/retrieve the vault master key via native OS Keyring (Linux Secret Service/KWallet, Windows DPAPI/Credential Manager, macOS Keychain)
  - [ ] Upgrade Primary Password hashing to `Argon2id` with per-vault random salt and seamless one-time migration from legacy `passwords.json`
- [ ] **11.2 — Production Chromium Sandbox Enablement**
  - [ ] Re-enable Chromium process & GPU sandbox (`no_sandbox = 0`) for production builds across Windows, macOS, and Linux (userns/setuid sandbox with safe fallback flag for dev containers)
- [ ] **11.3 — Lock Down CDP Remote Debugging Surface**
  - [ ] Replace `--remote-allow-origins=*` with strict `--remote-allow-origins=devtools://devtools` (and restrict CDP port exposure so third-party websites/local scripts cannot hijack tabs or read cookies)

---

### Phase 12: Cross-Platform Low-Resource & High-FPS Performance Optimization (Tier 1 – Tier 3)
> **Goal:** Keep Shoclaw lightweight (~380–900 MB RAM even with 50+ medium/heavy tabs open, ~0.2–1.5% idle CPU) and native-smooth (60–144Hz scroll & video) across **Linux, Windows, and macOS** — strictly pure Rust + `iced`/`wgpu` + CEF (Zero Electron).

#### Tier 1 — Quick Wins (RAM, VRAM, Battery & Low-End Laptop Friendly)
- [ ] **12.1 — Pause Background Tabs (`host.was_hidden(true)`) + RAM/VRAM Buffer Cleanup**
  - [ ] Call `host.was_hidden(1)` when switching away from an active tab (and `was_hidden(0)` when visible) so Chromium halts background compositors, CSS animations, and GPU allocations without discarding tab state
  - [ ] Release/shrink `FrameBuffer.bgra` on hidden active tabs (retain only lightweight `240×140` hover thumbnail ~0.13 MB)
  - [ ] Cap `CefGpuPipeline` VRAM texture cache in `src/ui/viewport.rs` strictly to visible panes (1–3 textures instead of 8) to save shared RAM on iGPU laptops
- [ ] **12.2 — Idle-Aware Demand-Driven Frame Scheduling**
  - [ ] Replace constant 60–144Hz `window::frames()` polling in `src/ui/app.rs` with demand-driven ticks (high-rate ticks only when a CEF frame `generation` changes, UI animations run, or active drag/scroll is happening; drop to low-power ~10Hz/idle when static)
- [ ] **12.3 — Auto Monitor Refresh Rate + Normal / Eco / Auto Eco on Battery Mode**
  - [ ] Auto-match CEF `windowless_frame_rate` to the active display's refresh rate (60Hz on standard laptops, 120–144Hz on high-refresh monitors) across Linux, Windows, and macOS
  - [ ] Add **Normal / Eco Mode** selector + **Auto Eco on Battery** toggle in `shoclaw://settings` (`Tabs & Browsing` → `Memory & Performance`) and quick-toggle in the Hamburger menu (`≡`) (Eco Mode: 60fps cap, disable hover thumbnails, `max_active_tabs = 2`, faster idle hibernation, minimal UI animations)

#### Tier 2 — Heavy Website Smoothness & Input Efficiency
- [ ] **12.4 — Coalesced / Direct `MouseMove` Forwarding in Webpage Viewport**
  - [ ] Prevent per-pixel `MouseMove` events inside `CefViewport` from triggering full Iced chrome `view()` widget tree rebuilds (coalesce to 1x/frame or forward directly to `CefBrowserHost`)
- [ ] **12.5 — Chromium Process/Cache Tuning & Native `adblock-rust` Filter Engine**
  - [ ] Add cross-platform Chromium memory switches (`--process-per-site`, bounded `--disk-cache-size` and `--media-cache-size`) to reduce per-tab renderer overhead on 4–8 GB RAM laptops
  - [ ] Upgrade Content Shield (`src/filter/`) to a full native Rust filter engine (`adblock-rust` + EasyList/EasyPrivacy) to block heavy ad/tracker scripts at the network layer before JS parsing

#### Tier 3 — Ultimate Native-Class 120–144Hz & Video Smoothness (Cross-Platform)
- [ ] **12.6 — Zero-Copy Shared GPU Texture (`on_accelerated_paint`)**
  - [ ] Implement zero-copy GPU surface import from CEF `on_accelerated_paint` into `wgpu` via `wgpu-hal` per OS:
    - [ ] **Linux:** DMA-BUF / Vulkan external memory import
    - [ ] **Windows:** D3D11 / DXGI shared texture handle import
    - [ ] **macOS:** `IOSurface` / Metal texture import
  - [ ] Keep automatic fallback to the optimized partial dirty-row `on_paint` path on older GPUs, software renderers, or VMs

---

### Phase 13: First-Run Onboarding Experience
> **Goal:** Lightweight (~0 MB Chromium overhead) pure-Rust Iced welcome flow shown once on fresh install (`onboarding_completed == false`).

- [ ] **13.1 — Multi-Step Native Iced Onboarding Flow**
  - [ ] Step 1: Welcome to Shoclaw (crisp vector illustration + lightweight/fast overview)
  - [ ] Step 2: Choose Browser Layout (`Horizontal`, `Vertical`, `Compact`, `Zen`) & Accent Color
  - [ ] Step 3: Choose Default Search Engine & Performance Mode (`Normal` vs `Eco` + `Auto Eco on Battery`)
  - [ ] Step 4: Optional Set as Default Browser / Import Bookmarks & Passwords → launch straight into Startpage

---

### Phase 14: SQLite Storage, Cross-Platform Installers & `v1.0.0` Stable Release
> **Goal:** Production packaging, code signing / trust, long-running leak verification, and official `v1.0.0` Stable release.

- [ ] **14.1 — Local SQLite Storage Migration**
  - [ ] Migrate high-volume `history.json` & `bookmarks.json` to crash-safe local SQLite with automatic JSON import
- [ ] **14.2 — Cross-Platform Installers & Packaging**
  - [ ] **Linux:** Standalone **AppImage** + `.deb` / `.rpm` packages with bundled CEF runtime and `.desktop` protocol handlers
  - [ ] **Windows:** Setup Wizard (**Inno Setup** or **NSIS** / **MSI**) bundling CEF DLLs, Start Menu shortcuts, Default Browser registry registration, and clean Uninstaller
  - [ ] **macOS:** Signed & notarized **`.dmg`** containing `Shoclaw.app` bundle
  - [ ] **Trust & Anti-False-Positive:** Configure CI SHA256 checksums, Windows Code Signing (Azure Trusted Signing / OV), and macOS Notarization
- [ ] **14.3 — Long-Run Profiling & `v1.0.0` Stable Tag**
  - [ ] Run 24h soak test / memory leak profiling across 50+ tabs and release official `v1.0.0` Stable

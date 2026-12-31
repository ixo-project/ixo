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
- [x] Implement local SQLite database for search history and bookmarks
- [x] Add session restore (reopen tabs from previous session in sleeping state)
- [x] Package standalone release binary (`cargo build --release`)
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

- [x] **10.1 — Split UI State & Message Definitions**
  - [x] Extract theme/style helpers (`src/ui/theme.rs`) and expose clean `pub(super)` state boundaries on `ShoclawApp`
- [x] **10.2 — Split Chrome, Startpage & Overlay Views**
  - [x] Extract `view_topbar`, `view_horizontal_tabbar`, `view_sidebar`, and `view_bookmarks_toolbar` into `src/ui/chrome.rs`
  - [x] Extract `view_startpage` and pane views into `src/ui/startpage.rs`
  - [x] Extract hover previews, drag ghosts, tab context menu, site controls, and bookmark/translate/shield popovers into `src/ui/overlays.rs`
- [x] **10.3 — Split `update()` Handlers by Domain & Dead-Code Audit**
  - [x] Split `ShoclawApp::update` settings handlers into `src/ui/update_settings.rs`
  - [x] Run full dead-code / unused-asset audit and verify 0 warnings + all unit tests pass

---

### Phase 11: Security & Privacy Hardening (Pre-`v1.0.0` Mandatory Gate)
> **Goal:** Close all critical security gaps so user credentials, cookies, and OS processes are protected to production browser standards across Linux, Windows, and macOS.

- [x] **11.1 — Encrypted Password Vault (`AES-256-GCM` / `ChaCha20-Poly1305` + OS Keyring + `Argon2id`)**
  - [x] Replace plaintext `passwords.json` storage in `src/storage/mod.rs` with authenticated encryption (`AES-256-GCM` or `ChaCha20-Poly1305`)
  - [x] Store/retrieve the vault master key via native OS Keyring (Linux Secret Service/KWallet, Windows DPAPI/Credential Manager, macOS Keychain)
  - [x] Upgrade Primary Password hashing to `Argon2id` with per-vault random salt and seamless one-time migration from legacy `passwords.json`
- [x] **11.2 — Production Chromium Sandbox Enablement**
  - [x] Re-enable Chromium process & GPU sandbox (`no_sandbox = 0`) for production builds across Windows, macOS, and Linux (userns/setuid sandbox with safe fallback flag for dev containers)
- [x] **11.3 — Lock Down CDP Remote Debugging Surface**
  - [x] Replace `--remote-allow-origins=*` with strict `--remote-allow-origins=devtools://devtools` (and restrict CDP port exposure so third-party websites/local scripts cannot hijack tabs or read cookies)

---

### Phase 12: Cross-Platform Low-Resource & High-FPS Performance Optimization (Tier 1 – Tier 3)
> **Goal:** Keep Shoclaw lightweight (~380–900 MB RAM even with 50+ medium/heavy tabs open, ~0.2–1.5% idle CPU) and native-smooth (60–144Hz scroll & video) across **Linux, Windows, and macOS** — strictly pure Rust + `iced`/`wgpu` + CEF (Zero Electron).

#### Tier 1 — Quick Wins (RAM, VRAM, Battery & Low-End Laptop Friendly)
- [x] **12.1 — Pause Background Tabs (`host.was_hidden(true)`) + RAM/VRAM Buffer Cleanup**
  - [x] Call `host.was_hidden(1)` when switching away from an active tab (and `was_hidden(0)` when visible) so Chromium halts background compositors, CSS animations, and GPU allocations without discarding tab state
  - [x] Release/shrink `FrameBuffer.bgra` on hidden active tabs (retain only lightweight `240×140` hover thumbnail ~0.13 MB)
  - [x] Cap `CefGpuPipeline` VRAM texture cache in `src/ui/viewport.rs` strictly to visible panes (1–3 textures instead of 8) to save shared RAM on iGPU laptops
- [x] **12.2 — Idle-Aware Demand-Driven Frame Scheduling**
  - [x] Replace constant 60–144Hz `window::frames()` polling in `src/ui/app.rs` with demand-driven ticks (high-rate ticks only when a CEF frame `generation` changes, UI animations run, or active drag/scroll is happening; drop to low-power ~10Hz/idle when static)
- [x] **12.3 — Auto Monitor Refresh Rate + Normal / Eco / Auto Eco on Battery Mode**
  - [x] Auto-match CEF `windowless_frame_rate` to the active display's refresh rate (60Hz on standard laptops, 120–144Hz on high-refresh monitors) across Linux, Windows, and macOS
  - [x] Add **Normal / Eco Mode** selector + **Auto Eco on Battery** toggle in `shoclaw://settings` (`Tabs & Browsing` → `Memory & Performance`) and quick-toggle in the Hamburger menu (`≡`) (Eco Mode: 60fps cap, disable hover thumbnails, `max_active_tabs = 2`, faster idle hibernation, minimal UI animations)

#### Tier 2 — Heavy Website Smoothness & Input Efficiency
- [x] **12.4 — Coalesced / Direct `MouseMove` Forwarding in Webpage Viewport**
  - [x] Prevent per-pixel `MouseMove` events inside `CefViewport` from triggering full Iced chrome `view()` widget tree rebuilds (coalesce to 1x/frame or forward directly to `CefBrowserHost`)
- [x] **12.5 — Chromium Process/Cache Tuning & Native `adblock-rust` Filter Engine**
  - [x] Add cross-platform Chromium memory switches (`--process-per-site`, bounded `--disk-cache-size` and `--media-cache-size`) to reduce per-tab renderer overhead on 4–8 GB RAM laptops
  - [x] Upgrade Content Shield (`src/filter/`) to a full native Rust filter engine (`adblock-rust` + EasyList/EasyPrivacy) to block heavy ad/tracker scripts at the network layer before JS parsing

#### Tier 3 — Ultimate Native-Class 120–144Hz & Video Smoothness (Cross-Platform)
- [x] **12.6 — Zero-Copy Shared GPU Texture (`on_accelerated_paint`) & 2D Dirty-Rect GPU Upload**
  - [x] **2D Sub-Rect Dirty GPU Upload (`on_paint` → `wgpu`):** Upload exact 2D `dirty_rects` sub-regions via `queue.write_texture` (with automatic band/full fallback above 65% area) to cut partial-paint PCIe/RAM bandwidth by up to 90% on Linux, Windows, and macOS
  - [x] **True Zero-Copy `on_accelerated_paint` (`wgpu 27` + `vendor/wgpu-hal` DMA-BUF patch + Settings Kill-Switch):**
    - [x] **Linux:** Vulkan DMA-BUF direct bind (`VK_KHR_external_memory_fd`, `VK_EXT_external_memory_dma_buf`, `VK_EXT_image_drm_format_modifier`, `VK_EXT_queue_family_foreign`) via `ash 0.38` + `wgpu-hal 27` (0 CPU copy, 0 GPU copy, 0 extra `queue.submit`)
    - [x] **Windows:** D3D11 / DXGI shared NT handle direct bind (`ID3D12Device::OpenSharedHandle` + `wgpu-hal 27` DX12 `create_texture_from_hal`; auto `dx12` when enabled, `gl` in compatibility mode)
    - [x] **macOS:** `IOSurface` / Metal direct bind (`MTLDevice::newTextureWithDescriptor:iosurface:plane:` + `wgpu-hal 27` Metal `create_texture_from_hal`)
  - [x] Settings kill-switch (`ixo://settings` → `Memory & Performance` → `"Switch to Compatibility Mode"`, plus `IXO_ZERO_COPY=0` env override) to switch between Zero-Copy GPU (no silent fallback) and Compatibility `on_paint` rendering

---

### Phase 13: First-Run Onboarding Experience
> **Goal:** Lightweight (~0 MB Chromium overhead) pure-Rust Iced welcome flow shown once on fresh install (`onboarding_completed == false`).

- [x] **13.1 — Multi-Step Native Iced Onboarding Flow**
  - [x] Step 1: Welcome to Shoclaw (crisp vector illustration + lightweight/fast overview)
  - [x] Step 2: Choose Browser Layout (`Horizontal`, `Vertical`, `Compact`, `Zen`) & Accent Color
  - [x] Step 3: Choose Default Search Engine & Performance Mode (`Normal` vs `Eco` + `Auto Eco on Battery`)
  - [x] Step 4: Optional Set as Default Browser / Import Bookmarks & Passwords → launch straight into Startpage

---

### Phase 14: SQLite Storage, Cross-Platform Installers & `v1.0.0` Stable Release
> **Goal:** Production packaging, code signing / trust, long-running leak verification, and official `v1.0.0` Stable release.

- [x] **14.1 — Local SQLite Storage Migration**
  - [x] Migrate high-volume `history.json` & `bookmarks.json` to crash-safe local SQLite with automatic JSON import
  - [x] Split `src/storage/mod.rs` into modular domain files (`history.rs`, `bookmarks.rs`, `downloads.rs`, `passwords.rs`, `site_prefs.rs`, `session.rs`) alongside the SQLite migration
- [x] **14.2 — Cross-Platform Installers & Packaging**
  - [x] **Linux:** Standalone **AppImage** + `.deb` / `.rpm` / `.tar.gz` packages with bundled CEF runtime, `.desktop` protocol handlers, and clean-room privacy audit
  - [x] **Windows:** Setup Wizard (**Inno Setup** `shoclaw.iss`) + portable `.zip` bundling CEF DLLs, Start Menu shortcuts, Default Browser registry registration, and clean Uninstaller
  - [x] **macOS:** Signed & notarization-ready **`.dmg`** containing `Shoclaw.app` bundle (`Info.plist`, `.icns`, CEF Framework)
  - [x] **Trust & Anti-False-Positive:** Configured CI `SHA256SUMS.txt` checksums, optional Windows Authenticode signing, and macOS Developer ID + `notarytool` notarization hooks
- [-] **14.3 — Long-Run Profiling & Stable Releases**
  - [x] Release stable tags (`v1.0.0` – `v1.5.3`) across Linux, Windows, and macOS
  - [ ] Run 24h soak test / memory leak profiling across 50+ tabs

---

### Phase 15: Full Rebrand to Ixo Browser & Minimalist Visual Identity
> **Goal:** Completely replace all `Shoclaw` / `shoclaw` branding, binary names, internal schemes, storage paths, packaging, assets, and wallpapers with **Ixo Browser** (`ixo`) + clean minimalist wallpapers matching the Obsidian + Ember Orange theme.

- [x] **15.1 — Brand Assets & Minimalist Wallpapers**
  - [x] Import V2 transparent app icon (`ixo_logo_v2_icon_transparent.png`) and mark-only logo (`ixo_logo_v2_mark_transparent.png`) into `assets/`
  - [x] Generate multi-size `assets/ixo.ico` (Windows), `assets/ixo.png` (Linux/UI), and macOS `.icns` pipeline inputs; remove legacy `shoclaw` icon/logo files
  - [x] Generate 2 clean, minimalist dark wallpapers (Obsidian + subtle Ember Orange geometric/ambient gradients) for Startpage & Settings wallpaper selector, replacing legacy wallpapers
- [x] **15.2 — Core Codebase, Binary, Internal Scheme & Data Paths**
  - [x] Rename crate & binary in `Cargo.toml` (`name = "ixo"`), `build.rs`, `src/main.rs`, and all internal Rust identifiers/structs/titles (`ShoclawApp` → `IxoApp`, `Shoclaw Shield` → `Ixo Shield`, window titles, User-Agent/app name, IPC socket/port naming, toast/notification app name)
  - [x] Migrate internal URL scheme `shoclaw://` → `ixo://` (`ixo://start`, `ixo://settings`, `ixo://history`, `ixo://bookmarks`, `ixo://downloads`, `ixo://passwords`)
  - [x] Migrate config & data directories (`~/.config/ixo`, `~/.local/share/ixo`, `%APPDATA%\ixo`, `~/Library/Application Support/ixo`, SQLite `ixo.db`, keyring service `ixo`)
  - [x] Clean up all remaining `shoclaw` references across `src/`, tests, and comments (zero legacy references)
- [x] **15.3 — Cross-Platform Packaging, CI & Documentation**
  - [x] Rename and update Linux packaging (`packaging/linux/ixo.desktop`, `packaging/linux/ixo.spec`, `build-linux-packages.sh`, `/opt/ixo`, `/usr/bin/ixo`)
  - [x] Rename and update Windows packaging (`packaging/windows/ixo.iss`, `build-windows-installer.ps1`, Start Menu/Default Apps registry keys, `Ixo-Setup-*-x64.exe`)
  - [x] Rename and update macOS packaging (`packaging/macos/Info.plist`, `build-macos-dmg.sh`, `Ixo.app` / `Ixo-*.dmg`)
  - [x] Update `.github/workflows/release.yml`, `README.md`, `AGENTS.md`, and `packaging/README.md` to **Ixo Browser**
  - [x] Verify clean build (`cargo check`, `cargo test`, `cargo build --release`) with 0 warnings and all unit tests passing

---

### Phase 16: `iced` & `wgpu` Dependency Upgrade (Zero-Copy Readiness & Smoother Rendering)
> **Goal:** Upgrade `iced` (from `0.13` / `wgpu 0.19`) to the latest stable release to improve frame pacing, Wayland/Windows rendering smoothness, and unlock modern `wgpu` capabilities for zero-copy OSR.

- [x] **16.1 — Audit & Plan Breaking Changes**
  - [x] Check latest stable `iced` + `wgpu` versions on crates.io and audit breaking API changes (`Application`/`daemon`, `widget::shader::Program`, `wgpu::Device`/`Queue`/`Texture` descriptors, `window::frames()`, `Theme`/styling APIs)
- [x] **16.2 — Migrate UI & GPU Viewport Pipeline**
  - [x] Update `Cargo.toml` dependencies and migrate `src/ui/viewport.rs` (`CefGpuPipeline` / `CefPrimitive` / `CefViewport`) to the new `iced` + `wgpu` shader API
  - [x] Migrate remaining `src/ui/*.rs` modules (app, chrome, panels, overlays, settings, onboarding, startpage) to compile with 0 warnings
- [x] **16.3 — Evaluate Zero-Copy OSR & Verify Smoothness**
  - [x] Evaluate CEF `on_accelerated_paint` / external GPU texture import compatibility with the upgraded `wgpu` version (keeping optimized 1D/2D `on_paint` fallback)
  - [x] Verify `cargo check`, `cargo test`, and smooth 60–144 FPS scroll/render on Linux & Windows

---

### Phase 17: Glance Mode (`Shift + Click` Quick Preview Modal)
> **Goal:** Arc/Zen-inspired floating quick-preview modal so users can peek at links without cluttering the tab bar, then dismiss or expand into a full tab seamlessly.

- [x] **17.1 — Engine Link Interception (`Shift + Click`)**
  - [x] Detect `Shift + Left-Click` on hyperlinks via viewport/JS click interceptor or CEF navigation hook (`OpenInGlance(url)`) without opening a full tab
- [x] **17.2 — Floating Glance Overlay & Embedded CEF Viewport**
  - [x] Render a centered, dimmed-backdrop floating modal (~82% viewport width × 86% height, rounded obsidian frame) hosting a dedicated temporary `CefTabHandle`
  - [x] Add minimal Glance top bar: site favicon + domain/title, Back/Forward/Reload, **Copy URL**, **Expand to Full Tab** (promotes the live `CefTabHandle` directly into `TabManager` with zero reload!), and **Close** button
- [x] **17.3 — Keyboard, Dismiss & Zero-Overhead Cleanup**
  - [x] Close Glance cleanly via `Esc`, clicking the dimmed backdrop outside the modal, or Close button — immediately destroying the temporary `CefTabHandle` so 0 MB remains in RAM
  - [x] Add unit tests for Glance state transitions (open, expand-to-tab promotion, close cleanup) and verify with `cargo check` & `cargo test`

---

### Phase 18: Ixo Turbo Downloader (IDM-Style Multi-Segment Parallel Engine)
> **Goal:** Built-in pure-Rust multi-connection HTTP Range downloader (8–16 parallel segments) with real Pause/Resume, zero-copy offset writes, automatic CEF cookie/header handoff, and seamless fallback to CEF for non-range or small files.

- [x] **18.1 — Pure-Rust Segmented Download Engine (`src/browser/turbo_download.rs`)**
  - [x] Probe target URL (`HEAD` / `Range: bytes=0-0`) for `Content-Length` and `Accept-Ranges: bytes` (forwarding CEF session cookies, User-Agent, and Referer)
  - [x] Split eligible downloads (≥ 2 MB) into configurable 8–16 parallel HTTP Range segments writing directly to file offsets via `pwrite` / `seek_write` (minimal RAM, no post-merge duplication)
  - [x] Support true Pause, Resume, and Cancel with atomic byte counters, per-segment progress tracking, and real-time speed calculation
- [x] **18.2 — CEF Download Handoff & Seamless Fallback**
  - [x] Intercept eligible HTTP/HTTPS downloads in `IxoDownloadHandler::on_before_download`, extract CEF cookies for the URL, and hand off to `TurboDownloadManager` (or fall back seamlessly to CEF if Range is unsupported)
  - [x] Persist `Paused` state & turbo metadata (`segments`, `is_turbo`) in `DownloadEntry` (`src/storage/downloads.rs`)
- [x] **18.3 — Turbo Download UI, Controls & Verification**
  - [x] Add Pause/Resume/Cancel buttons, "TURBO 8x" badge, and visual multi-segment progress bar in `ixo://downloads` and the Downloads popover
  - [x] Add `turbo_download_enabled` & `turbo_segments` (4 / 8 / 16) setting in `ixo://settings` → Downloads
  - [x] Add unit tests for segment range partitioning, pause/resume state, and fallback logic; verify with `cargo check` & `cargo test`

---

### Phase 19: Web Panels (Multitasking Floating Side Apps)
> **Goal:** Pin 1–3 favorite web apps to the sidebar as toggleable slide-over Web Panels with lazy initialization and zero idle RAM overhead when closed.

- [x] **19.1 — Web Panel State & Lazy `CefTabHandle` Lifecycle**
  - [x] Add configurable `web_panels` entries in `Config` (`src/config.rs`) with add/remove/reorder controls
  - [x] Lazily instantiate panel `CefTabHandle` on first open and support instant hibernate/sleep when closed
- [x] **19.2 — Slide-Over Panel UI & Controls**
  - [x] Render pinned panel icons in the sidebar and a resizable slide-over drawer hosting the live panel viewport with Reload, Open in Tab, Sleep, and Close actions

---

### Phase 20: Ixo Userscripts & Micro-Extensions (`ixo://extensions`)
> **Goal:** Ultra-lightweight (< 1 MB overhead, zero background processes) extensibility supporting `.user.js` userscripts and unpacked Manifest V3 content-script extensions across Linux, Windows, and macOS.

- [x] **20.1 — Userscript & Unpacked MV3 Content-Script Loader**
  - [x] Parse `==UserScript==` metadata (`@name`, `@match`, `@include`, `@exclude`, `@run-at`) and unpacked `manifest.json` (`content_scripts` JS/CSS + URL match patterns)
  - [x] Inject matching scripts/styles at document-start via CDP `Page.addScriptToEvaluateOnNewDocument` with per-extension enable/disable toggle
- [x] **20.2 — `ixo://extensions` Manager UI**
  - [x] Build clean Extensions manager page to install `.user.js` or load unpacked folder, toggle on/off, inspect matched domains, and remove

---

### Phase 21: Workspaces / Spaces (Auto-Hibernate Tab Groups)
> **Goal:** Organize tabs into switchable Workspaces (Personal, Work, Dev, etc.) that automatically hibernate tabs from inactive workspaces to keep RAM ultra-low.

- [x] **21.1 — Workspace Model & Session Persistence**
  - [x] Add `Workspace` list and `workspace_id` per tab in `TabManager` & `SessionState` with create/rename/delete/icon support
  - [x] Auto-hibernate non-audio, non-whitelisted tabs in inactive workspaces upon switching
- [x] **21.2 — Sidebar Workspace Switcher & Command Palette Integration**
  - [x] Add compact Workspace switcher pills in the sidebar + keyboard shortcuts (`Ctrl+1..9`) and `Ctrl+K` Command Palette actions

---

### Phase 22: Built-in Reader Mode & Quick Scratchpad
> **Goal:** Distraction-free reading for long articles and an instant local notes scratchpad right in the sidebar (~0 MB RAM overhead).

- [x] **22.1 — One-Click Reader Mode**
  - [x] Add Reader Mode toggle button in the address bar that extracts clean article typography/content (dark/sepia/light themes + font size controls) without ads or clutter
- [x] **22.2 — Quick Scratchpad Drawer**
  - [x] Add a lightweight local Scratchpad drawer (`scratchpad.md` auto-saved in profile dir) with 1-click **"Clip Current Page URL/Title"** for fast notes while browsing

---

### Phase 23: Live Memory & Eco Dashboard ("Free RAM Now")
> **Goal:** Showcase Ixo's core ultra-lightweight identity with live memory visibility and one-click RAM reclamation.

- [x] **23.1 — Live Process RAM & Tab State Telemetry**
  - [x] Display active vs. sleeping tab counts and live Ixo total process memory (PSS/Working Set) in a compact Eco pill / dashboard
- [x] **23.2 — One-Click "Free RAM Now" Action**
  - [x] Add a 1-click **"Hibernate Idle Tabs & Free RAM"** button that sleeps all eligible background tabs, trims allocator heap, and shows a toast of how much RAM was reclaimed
- [x] **23.3 — Built-in Ixo Task Manager (Real Process & Tab Usage Monitor)**
  - [x] Add **"Task Manager · See All Usages"** button below "Free RAM Now" in the Memory & Eco popover (plus `Shift+Esc` shortcut & `Ctrl+K` action)
  - [x] Build real cross-platform OS process telemetry (PID, PSS/Working Set RAM, delta CPU%, process role classification, safe child-process termination) + live CDP target enumeration (pages, OOPIF iframes, workers, service workers)
  - [x] Build centered Windows-Task-Manager-style modal showing current tab, all tabs/panels with expandable sub-processes/targets, expandable OS process tree, sortable columns, and interactive right-click context menus on every row

---

### Phase 24: Supercharged Command Palette (`Ctrl+K`)
> **Goal:** Keyboard-first power-user command bar to jump anywhere or trigger any browser action in milliseconds.

- [x] **24.1 — Unified Search & Action Index**
  - [x] Fuzzy-search across open tabs, bookmarks, history, workspaces, Web Panels, and built-in actions (`Sleep Idle Tabs`, `Toggle Reader Mode`, `Open Extensions`, `Free RAM Now`, `New Workspace`, etc.)
- [x] **24.2 — Keyboard Navigation & Instant Execution**
  - [x] Add `↑`/`↓`/`Enter`/`Esc` keyboard navigation with crisp category badges and shortcut hints

---

### Phase 25: Built-in Chrome-Style Auto-Updater
> **Goal:** Zero-hosting-cost, SHA-256 verified in-app auto-updater powered by GitHub Releases across Windows, Linux, and macOS with 0 MB idle RAM overhead.

- [x] **25.1 — Core Updater Engine & Streaming SHA-256 Verifier (`src/browser/updater.rs`)**
  - [x] SemVer parser/comparator and dual-source GitHub Releases resolver (`latest.json` primary + GitHub API + `SHA256SUMS.txt` fallback) with strict HTTPS origin validation
  - [x] Streaming 64 KB chunk downloader with live progress, FIPS 180-4 SHA-256 verification, stale installer cleanup, and per-OS install-kind detection (Windows Inno Setup / Portable ZIP, Linux `.deb` / `.rpm` / `.tar.gz` / AppImage, macOS `.dmg`)
  - [x] Detached apply-and-relaunch flow across Windows, Linux, and macOS
- [x] **25.2 — Chrome-Style UI, Background Check & Settings Controls**
  - [x] Add `auto_check_updates` & `auto_download_updates` toggles in `GeneralConfig`
  - [x] Delayed one-shot background startup check + optional background download with topbar **"Update"** accent pill, App Menu **"Restart to update"** banner, `ixo://settings` Updates card, and `Ctrl+K` action
- [x] **25.3 — CI Release Manifest (`latest.json`) & Windows Silent Restart Packaging**
  - [x] Generate `latest.json` alongside `SHA256SUMS.txt` in `.github/workflows/release.yml`
  - [x] Enable `CloseApplications=force` & silent `/relaunch=1` hook in `packaging/windows/ixo.iss` for seamless silent updates
- [x] **25.4 — Post-Update `ixo://whats-new` Page & Ixo Night Owl Mascot**
  - [x] Embed lightweight `assets/mascot_owl.jpg` (14 KB, lazily decoded) and build native Rust `ixo://whats-new` highlights page (0 MB CEF RAM)
  - [x] Track `last_seen_version` in `GeneralConfig` so `ixo://whats-new` opens strictly once on startup AFTER restarting into a newer version (never mid-session while browsing, never interrupting fresh-install Onboarding)

---

### Phase 26: Native HTML5 Drag-and-Drop & Multi-OS Package Manager Distribution
> **Goal:** Complete CEF OSR in-page HTML5 drag-and-drop with lifted ghost previews (0 bytes idle RAM) and 100% free automated package distribution across Linux (`apt`, `dnf`, `AUR`, `Nix`), Windows (`Scoop`, `WinGet`), and macOS (`Homebrew`).

- [x] **26.1 — CEF OSR HTML5 In-Page Drag-and-Drop & Lifted Ghost Preview**
  - [x] Implement `RenderHandler::start_dragging` & `update_drag_cursor`, full `drag_target_*` → `drag_source_*` ordering, Escape/blur/tab-hide cancellation, and outside-bounds mouse release handling (`src/engine/mod.rs`, `src/ui/viewport.rs`)
  - [x] Extract `DragData::image()` RGBA bitmap + `image_hotspot()` (capped at `560×360`, ~86% translucency, text/link pill fallback) and render a mouse-transparent floating preview overlay freed immediately on drop (`src/ui/app.rs`, `src/ui/overlays.rs`, `src/ui/update_events.rs`)
- [x] **26.2 — Cross-Platform Public Package Repositories & Automated CI Publishing**
  - [x] Build stdlib manifest generator `scripts/generate-pkg-manifests.py` with `--self-test` producing SHA-256-verified manifests for Arch AUR (`packaging/aur/`), Nix (`packaging/nix/release.json` + root `flake.nix`), Windows Scoop (`bucket/ixo.json`), Windows WinGet v1.6.0 (`packaging/winget/`), and macOS Homebrew Cask (`Casks/ixo.rb`)
  - [x] Upgrade `.github/workflows/release.yml` with `concurrency` cancellation, flat APT repo generation (`Packages`, `Packages.gz`, `Release`), DNF/RPM `createrepo_c --baseurl` GitHub Pages deployment (`packaging/linux/ixo.repo`), auto-commit manifest sync, and optional AUR/WinGet/Homebrew Tap publishing
  - [x] Document package installation & 1-time maintainer setup in `README.md` and `docs/DISTRIBUTION.md`

---

### Phase 27: v1.6 Zero-Bloat Feature Pack (`feat/v1.6-features`)
> **Goal:** Deliver high-value daily-driver features with zero new crates, zero background overhead, and zero changes to resource/efficiency/hibernation/GPU/zram subsystems.

- [x] **27.1 — Per-Site Zoom Memory (`src/storage/site_prefs.rs`, `src/ui/`)**
  - [x] Persist optional per-host `zoom_level` in `SitePrefsStore` (pruning default-only entries when reset to `0.0`)
  - [x] Automatically apply saved host zoom level on startup, webview creation, tab switches, split-pane swaps, URL changes, and load completion
- [x] **27.2 — Trackpad & Scroll Speed Slider (`src/config.rs`, `src/ui/viewport.rs`, `src/ui/settings_view.rs`)**
  - [x] Add clamped `scroll_speed: f32` (`0.5..=2.0`, default `1.0`) in `PerformanceConfig` and lock-free `AtomicU32` multiplier in `viewport.rs` preserving the Linux Wayland smoothstep baseline
  - [x] Add `Scroll & Trackpad Speed` slider (`0.5×`–`2.0×`, step `0.1`, live readout + Reset) in `Settings -> Tabs & Browsing`
- [x] **27.3 — 1-Click Bookmark Import (`src/browser/import.rs`, `src/ui/settings_view.rs`)**
  - [x] Auto-detect installed Chromium-family (`Bookmarks` JSON) and Firefox-family (lock-safe temp-copy read-only `places.sqlite`) profiles on demand across Linux, macOS, and Windows, plus Netscape HTML import via `rfd`
  - [x] Deduplicate against `BookmarkStore` and display 1-click browser buttons + inline import report banner in `Settings -> Home & Startup`
- [x] **27.4 — Private / Incognito Window (`src/main.rs`, `src/ipc.rs`, `src/engine/mod.rs`, `src/storage/`, `src/ui/`)**
  - [x] Support `--private` / `--incognito` CLI launch (`Ctrl+Shift+N`, Hamburger menu, Command Palette) bypassing single-instance IPC
  - [x] Use isolated temp `root_cache_path` (cleaned on exit) with in-memory `cache_path`, block writes to history/session/closed tabs/downloads/passwords, and render purple `Private` badge + Startpage banner

---

### Phase 28: `v1.6.1` Bugfixes & Polish Backlog
> **Goal:** Track reported bugs and upcoming additions before starting the next patch batch.

- [x] **28.1 — Stale Cached Update (`pending.json`) Skips Newer Releases (`src/browser/updater.rs`)**
  - [x] Compare cached `pending.json` version against the latest GitHub release (or bypass cache on manual "Check for updates") so older cached downloads (e.g. `1.4.2`) never block jumping straight to the latest version (e.g. `1.6.0`), and ensure failed apply/restart prompts clear stale state cleanly on Windows
- [x] **28.2 — Phantom Sidebar Tab Hover / Preview Stuck When Cursor Is Elsewhere (`src/ui/chrome.rs`, `src/ui/overlays.rs`, `src/ui/update_events.rs`)**
  - [x] Reproduce and fix compact vertical sidebar tabs showing the hover ring/outline and preview tooltip (`New Tab` / `ixo://...`) when the cursor is not over that tab (and active tab indicator mismatch)
- [x] **28.3 — External Link Launch (`Ixo could not start`) While Minimized / Fullscreen / Cold-Start on Windows (`src/ui/app.rs`, `src/main.rs`)**
  - [x] Keep the 100ms tick timer active alongside `window::frames()` so `ipc_rx` always drains & ACKs forwarded URLs even when Windows pauses VSync frames (minimized or behind a fullscreen game), and retry single-instance IPC handoff briefly if `initialize_cef()` collides with a concurrent startup
- [x] **28.4 — Preserve Saved Session Tabs When Launching via External Link (`src/ui/app.rs`)**
  - [x] Always restore saved session tabs (sleeping, 0 MB) when `restore_session` is enabled even if Ixo was launched by clicking an external link, opening the clicked URL as the new active tab on top instead of wiping the previous session
- [x] **28.5 — Web Copy Buttons (`navigator.clipboard.writeText` / `execCommand('copy')`) Not Reaching Linux OS Clipboard (`src/engine/mod.rs`)**
  - [x] Inject idempotent `CLIPBOARD_WRITE_BRIDGE_JS` on Linux (main frame + subframes) hooking `Clipboard.prototype.writeText`, `Clipboard.prototype.write`, `DataTransfer.prototype.setData` during `copy`/`cut`, and `document.execCommand('copy'|'cut')` to mirror copied text via `__IXO_CLIP__:` to `wl-copy`/`xclip`

---

### Phase 29: Zero-Bloat Ixo AI Side Panel (BYOK / Local Ollama)
> **Goal:** Deliver Dia-inspired page-aware AI assistance in pure Rust (`ureq` + `serde_json`, 0 new crates, 0 MB idle RAM / 0% CPU when closed, strictly opt-in with zero telemetry).

- [x] **29.1 — Provider Config & Encrypted API Key Storage**
  - [x] Support OpenAI-compatible endpoints (Gemini API free tier, Groq, OpenRouter, OpenAI, DeepSeek, or local Ollama / LM Studio on `localhost:11434`)
  - [x] Store API keys securely inside Ixo's existing AES-256-GCM vault (disabled by default until configured)
- [x] **29.2 — Native Iced AI Side Panel & Page Context**
  - [x] Extract active tab visible text or selection on demand via CEF JS (`document.body.innerText` / `window.getSelection()`) for instant summarize, explain, translate, and Q&A
  - [x] Optional multi-tab context selector to compare or summarize 2–3 open tabs together
- [x] **29.3 — Quick Skills, Context Menu & Command Palette**
  - [x] Built-in and user-editable quick prompt skills (`/tldr`, `/explain`, `/email`, `/translate`) inside the side panel and `Ctrl+K` Command Palette
  - [x] Webpage right-click selection actions (*"Ask Ixo AI"*, *"Summarize"*, *"Rewrite"*)
- [x] **29.4 — Local Reminders, Missed Reminders & Phone Push (0-Server)**
  - [x] Store reminders in local SQLite (`ixo.db`: title, due time, repeat, done, optional tab URL) with a lightweight timer firing OS desktop notifications (`notify-send` / Windows Toast / macOS)
  - [x] Show **"Missed reminders"** notification / banner on startup when reminders passed while Ixo was closed
  - [x] Optional 1-time **`ntfy.sh`** topic integration (HTTP POST with scheduled `At:` timestamp) so reminders ring on Android/iOS even when the laptop is off — zero Ixo server required
  - [x] Optional `.ics` calendar export for one-click manual import into Google/Apple/Outlook Calendar
  - [x] Optional Google Calendar API sync (OAuth 2.0 PKCE loopback + encrypted vault token refresh + 1-click `GCal` web fallback for zero-setup users)

---

### Phase 30: AI & Reminders UI Polish, Provider Guides & Smart Hibernation
> **Goal:** Fix sidebar/drawer UI rough edges, separate Reminders into its own drawer, add beginner-friendly API key setup guides, and introduce zero-bloat Smart Hibernation so active work tabs aren't wiped while keeping total RAM identical.

- [x] **30.1 — Sidebar Icons, Separate Reminders Drawer & Sidebar Toggles**
  - [x] Fix stretched sidebar `AI` button and replace plain text with crisp 16px SVG **Sparkles** icon (`src/ui/icons.rs`, `src/ui/chrome.rs`)
  - [x] Separate **Reminders** into its own `ActiveDrawer::Reminders` with a crisp 16px SVG **Bell** icon in the sidebar (`src/ui/app.rs`, `src/ui/chrome.rs`, `src/ui/panels.rs`)
  - [x] Add `show_ai` and `show_reminders` toggles to `SidebarConfig`, `Settings -> Sidebar`, and the Customize Sidebar drawer (`src/config.rs`, `src/ui/settings_view.rs`, `src/ui/panels.rs`)
- [x] **30.2 — AI & Reminders UI Polish + Beginner Provider Setup Guides**
  - [x] Style checkboxes and toggles in AI/Reminders/Settings to match Ixo's accent theme instead of Iced's default blue, fix wrapped `"Use Local Ollama"` button, and declutter drawer headers (`src/ui/panels.rs`, `src/ui/settings_view.rs`)
  - [x] Add a dynamic 3-step **Quick Setup Guide** + 1-click direct link button per AI provider (Google AI Studio, Groq Console, OpenRouter, OpenAI, DeepSeek, Ollama) in `Settings -> AI Assistant` (`src/browser/ai.rs`, `src/ui/settings_view.rs`)
- [x] **30.3 — Smart Hibernation, `Keep Awake` & Fading Star (`★`) Indicator (Zero Bloat)**
  - [x] Add zero-leak `keep_awake_session: bool`, `typing_chars: u8`, and `active_work_at: Option<Instant>` on `TabItem` (`src/tab/tab_item.rs`, `src/tab/manager.rs`): auto-mark a tab as active work after `>= 5` typed characters (max 2 auto-protected tabs, 30-min grace, auto-cleared on URL navigation), prioritizing static/reading tabs for LRU eviction while preserving `max_active_tabs = 3`
  - [x] Add tab right-click menu actions: **`Keep Awake (Until Closed)`** (session-only, auto-clears on tab close) and **`Never Hibernate <domain>`** (adds directly to permanent whitelist) (`src/ui/overlays.rs`, `src/ui/update_tabs.rs`)
  - [x] Render a subtle corner star (`★`) on protected/important tabs that gradually fades toward gray as its idle time nears hibernation, plus live countdown text in the tab hover tooltip (`★ Active work · sleeps in 24m` / `★ Kept awake` / `Sleeps in 7m`) (`src/ui/chrome.rs`, `src/ui/overlays.rs`)
- [x] **30.4 — Zero-Popup Windows In-App Auto-Update (`src/browser/updater.rs`)**
  - [x] Switch Inno Setup auto-update args from `/SILENT` to `/VERYSILENT` + `/SUPPRESSMSGBOXES` so in-app updates apply invisibly without showing the Setup progress window (while fresh manual installs still display the full Setup wizard; Linux `.deb`/`.rpm` keeps standard `pkexec` prompt)

---

### Phase 31: Wayland & Post-Release Polish
- [x] **31.1 — Native Linux Wayland Refresh Rate Detection (`src/engine/mod.rs`)**
  - [x] Detect display refresh rate via `hyprctl monitors -j`, `wlr-randr`, and `kscreen-doctor -o` before falling back to `xrandr --current` so Hyprland/Wayland sessions without XWayland report 144Hz instead of 60Hz
- [x] **31.2 — Settings Error Toast Styling (`src/ui/settings_view.rs`)**
  - [x] Render error toasts (`Update error:`, `Failed...`, etc.) in red danger tone with clean rounded corners (`12px` when wrapped) instead of the theme accent pill

---

### Phase 32: Post-`v1.7.2` Bugfixes & UX Polish
- [x] **32.1 — Duplicate Ghost `download.bin` Entry During Turbo Handoff (`src/engine/mod.rs`)**
  - [x] Ignore `on_download_updated` callbacks for unmapped `cef_dl_id` values before `on_before_download` allocates `ui_dl_id`, eliminating stuck `0 B/s · 0 B` `download.bin` ghost entries alongside active Turbo downloads
- [x] **32.2 — Restore Save Password Capture Script (`src/engine/mod.rs`)**
  - [x] Re-add lightweight JS capture for `input[type="password"]` + form submit / SPA multi-step logins (e.g. Google Sign-In) emitting `__IXO_PW__:` to the existing `OfferSavePassword` handler (respecting Private mode and `ask_save_passwords`)
- [x] **32.3 — Favicon Decoding & Startpage Shortcut Fallback (`src/ui/favicon_cache.rs`)**
  - [x] Support classic BMP/DIB-encoded `.ico` files (pure Rust, zero new crates) instead of dropping them silently, parse `<link rel="icon">` via `page_icon::pick_icon_href()` for unvisited Startpage shortcuts (`YouTube`, `Linear`, `Figma`, `Rust Docs`), and add a negative-cache TTL to avoid repeated failing `curl` retries

---

### Phase 33: Sidebar Declutter (Hybrid Topbar + Tools Popup) & Opt-In Video Downloader
- [x] **33.1 — Sidebar Redesign: Hybrid Topbar + `Tools` Popup (`src/ui/chrome.rs`, `src/ui/overlays.rs`, `src/ui/settings_view.rs`, `src/config.rs`)**
  - [x] Keep sidebar bottom minimal (essential icons + `Tools` popup button grouping `Bookmarks`, `History`, `Passwords`, `Downloads`, `Scratchpad`, `Customize Sidebar`)
  - [x] Allow moving frequently used utilities (`AI`, `Reminders`, `Scratchpad`) to the topbar right area with configurable visibility toggles in `Settings -> Sidebar` / Customize Sidebar (Hybrid Option B + C)
- [x] **33.2 — Zero-Bloat Video Downloader (`yt-dlp` Bridge) (`src/browser/`, `src/ui/`)**
  - [x] Detect supported video pages (TikTok, Instagram Reels, YouTube, etc.) and show an opt-in **"Download Video"** action (address bar / context menu / `Ctrl+K`) with quality picker (`1080p` / `720p` / `Audio MP3`)
  - [x] Shell out to OS-installed `yt-dlp` (0 MB binary bloat, 0 new crates, 0 MB idle RAM) with live progress routed into the existing Downloads drawer and a helpful 1-click install hint if `yt-dlp` is missing

---

### Phase 34: True Floating Sign-In / OAuth Popups
- [x] **34.1 — Render Native Popups (`PopupOpened`) as Floating Modal (`src/ui/app.rs`, `src/ui/overlays.rs`, `src/engine/mod.rs`)**
  - [x] Route native `window.open` / sign-in popups (`PopupOpened`) into the floating modal overlay (keeping the opener tab visible & awake underneath so `window.opener` and Google One Tap / OAuth work cleanly without cluttering the tab bar or consuming `max_active_tabs`), auto-closing on `PageClosedTab` (`window.close()`), while normal links still open as regular tabs
- [x] **34.2 — Arch Linux (AUR) On-Disk Upgrade Detection & Restart Prompt (`src/browser/updater.rs`, `src/ui/panels.rs`, `src/ui/update_events.rs`)**
  - [x] Detect when `pacman`/`paru`/`yay` upgrades `ixo-bin` on disk while Ixo is open (checked during update checks and throttled on window focus), showing the native `Restart now / Later` popup and cleanly relaunching `/usr/bin/ixo` when confirmed

---

### Phase 35: Save Password Form Polish & Distinct Download File-Type Badges
- [x] **35.1 — Editable Save Password Popup with Reveal Toggle (`src/ui/app.rs`, `src/ui/panels.rs`, `src/ui/update_overlays.rs`)**
  - [x] Upgrade the `Save Password?` overlay to show editable `Username / Email` and `Password` inputs with a Show/Hide password reveal toggle before saving
- [x] **35.2 — Distinct Color-Coded Download File-Type Badges (`src/ui/panels.rs`)**
  - [x] Replace generic shared document icons in Downloads popover & `ixo://downloads` with distinct, recognizable file-type badges (`PDF`, `DOC`, `XLS`, `PPT`, `IMG`, `VID`, `YT`, `MP3`, `EXE`, `ZIP`, `RAR`, `7Z`, `TAR`, `DEB`, `RPM`, `ISO`, `DMG`, `APK`, `APP`, `TXT`)

---

### Phase 36: Distinct SVG File-Type Icons & MPRIS Artwork Fallback
- [x] **36.1 — Distinct SVG Silhouettes for Downloads (`src/ui/file_icons.rs`, `src/ui/panels.rs`)**
  - [x] Build lazy-cached, zero-crate SVG file-type icons with distinct shapes + crisp extension tags: archives (`zip`/`7z` zipper folder, `rar` WinRAR stacked books, `tar` sealed crate), installers (`deb` Debian swirl, `rpm` dial gauge, `exe`, `iso` disc, `dmg`, `apk`, `app`), documents (`pdf`, `docx`, `xlsx`, `pptx`, `pbix` Power BI bars, `txt`), media (`img`, `vid`, `mp3`, `yt-dlp` YouTube/TikTok/IG), and popular code languages (`rs`, `py`, `js`, `ts`, `tsx`/`jsx`, `html`, `css`, `json`/`toml`/`yaml`, `sql`, `sh`, `go`, `php`, `blade.php`, `c`, `cpp`, `java`, `kt`, `dart`, `vue`, `svelte`, `astro`, `graphql`, `cs`, `rb`, `ex`, `scala`, `swift`, `m`, `zig`, `lua`, `r`, `pl`, `ps1`, `nix`, `hs`, `sol`, `prisma`, `ipynb`)
- [x] **36.2 — MPRIS Media Artwork Fallback (`src/engine/mod.rs`)**
  - [x] Fill missing `navigator.mediaSession.metadata.artwork` with `video.poster`, `og:image`, or the site's favicon when playback starts so Linux Waybar/Quickshell media widgets stop falling back to the Chromium logo

---

### Phase 37: Resource Usage Audit Fixes (CPU, GPU, I/O & Tab Sleep)
- [x] **37.1 — Fix `CefViewport` Redraw Pacing for 24–60fps Video & Animations (`src/ui/viewport.rs`, `src/engine/mod.rs`)**
  - [x] Tune `rapid` frame-interval detection so 60fps video doesn't force continuous 144 FPS window redraws and 24–30fps video doesn't wake `frame_ready_stream()` to rebuild the full `IxoApp::view()` tree every frame (`FramePacer` + `RedrawPace::{None, NextFrame, At}`)
- [x] **37.2 — Throttle `/proc` `smaps_rollup` & Favicon Disk Polling (`src/ui/update_events.rs`)**
  - [x] Run `request_process_tree_memory_refresh()` every 4s only while Eco popover or Task Manager is open (back off to 30s when closed)
  - [x] Only call `favicons.reload_if_cached()` for tabs/entries missing an in-memory handle instead of running `create_dir_all` + `fs::metadata` on every open tab every 4s
- [x] **37.3 — Cache `detect_install_kind()` & Reorder Throttle in Updater (`src/browser/updater.rs`)**
  - [x] Cache `detect_install_kind()` in a `OnceLock<InstallKind>` and check the 5s throttle in `spawn_pacman_disk_check()` before querying package databases so Alt-Tab focus never forks `pacman`/`rpm`/`dpkg-query` synchronously on the UI thread
- [x] **37.4 — Skip Redundant Favicon Refetch & Full-HTML Serialization (`src/ui/favicon_cache.rs`, `src/engine/mod.rs`)**
  - [x] Avoid clearing cached handles and re-downloading via `curl` in `cache_from_url()` when a valid icon is already cached on disk for the same host/URL
  - [x] Skip full-page `f.source(...)` HTML serialization in `on_load_end` when the host already has a valid cached favicon
- [x] **37.5 — Tab Sleep Policy & Exempt/Background Bugfixes**
  - [x] Keep `is_exempt_from_limit` (**A**) and `mark_idle()` resetting `last_accessed` (**D**) as-is so active tabs/videos don't unexpectedly reload
  - [x] Fix **C1**: call `enforce_hibernation_limit()` immediately when an exempt status clears (`AudioState { playing: false }`, unpin `TogglePinTab`, `TabToggleKeepAwake`, `SettingKeepAudioAwake` / `SettingKeepPinnedAwake`, and removing `never_hibernate_hosts`)
  - [x] Fix **C2**: call `sync_tab_visibility()` after `ensure_tab_webview()` in `OpenUrlInNewTab` when `switch_to_new_tab == false` so newly opened background tabs are immediately hidden
  - [x] *(Optional tuning deferred)* Smart Hibernation grace kept conservative now that Stage-1 Chrome Native Freeze (`38.9`) covers form/reading/paused-video tabs with 0% reload

---

### Phase 38: Deep RAM, VRAM & CPU Optimization (Zero-UX-Loss Audit)

#### Round-2 Audit (Core Runtime, GPU Atlas, Adblock, CDP & Storage)
- [x] **38.1 — Compact `ThreatDb` Hash Table (`src/filter/threats.rs`)** *[~25–45 MB RAM saved]*
  - [x] Replace `HashMap<String, ThreatKind>` (hundreds of thousands of heap `String`s) with sorted `Vec<u128>` (`malware_hosts`, `phishing_hosts`, 128-bit truncated SHA-256 via `ring`) + flat `path_hosts`/`path_spans`/`path_arena` queried via `binary_search`, plus `shrink_to_fit()` + `malloc_trim(0)` on Linux gnu after load/refresh
- [x] **38.2 — Cap Linux DMA-BUF Texture Ring to 6 Slots & Evict on Minimize (`src/ui/viewport.rs`)** *[~50–150 MB VRAM/shared RAM saved]*
  - [x] Lower `dmabuf_ring` eviction cap from `12` to `6` (`DMABUF_RING_MAX_SLOTS = 6`)
- [x] **38.3 — `iced_wgpu` `Atlas::shrink()` & Compressed Built-in Wallpapers (`vendor/iced_wgpu/src/image/atlas.rs`, `assets/`)** *[~16–20 MB VRAM/RAM saved]*
  - [x] Add `Atlas::shrink()` in vendored `iced_wgpu` so trailing empty layers freed by `deallocate()` release GPU/shared memory (respecting GL min 2 layers & 6-layer cubemap guard)
  - [x] Convert `assets/ixo_bg1.png` (1.3 MB) & `assets/ixo_bg2.png` (826 KB) to high-quality 1920x1080 sRGB 4:4:4 `assets/ixo_bg1.jpg` (153 KiB) & `assets/ixo_bg2.jpg` (94 KiB) and remove obsolete PNGs
- [x] **38.4 — `adblock::Engine` Binary Cache (`engine.dat`) & Deduplicate Hot-Path Checks (`src/filter/mod.rs`)** *[~20–40 MB startup RAM spike saved + faster startup/CPU]*
  - [x] Persist compiled `adblock::Engine` via `Engine::serialize()` / `Engine::deserialize()` into `filters/engine.dat` with SHA-256 fingerprint sidecar (`engine.dat.meta`) and corrupt fallback
  - [x] Remove duplicate linear scans of `BLOCKED_HOST_SUFFIXES` / `BLOCKED_URL_PATTERNS` & per-request `request_url.to_lowercase()` already handled inside `adblock::Engine` — **keeping** `if STRICT_MODE` (`STRICT_THIRD_PARTY_DOMAINS` / `PATHS`) intact
- [x] **38.5 — Event-Driven UI Wakeups Replacing 100ms Tick Loop (`src/ui/app.rs`, `src/engine/mod.rs`, `src/ipc.rs`)** *[Lower idle CPU & battery]*
  - [x] Wake `FRAME_WAKER` immediately via `wake_ui_event_loop()` on `EngineEventSender` sends & `ipc::serve_one` (<1ms latency) and slow idle housekeeping timer from `100ms` → `1000ms`
- [x] **38.6 — Stop Idle `cdp_mem` Background Polling & Enable Fast JS Throttling (`src/engine/cdp_mem.rs`, `src/engine/mod.rs`)** *[Lower idle CPU]*
  - [x] Gate `cdp_mem::start_poller` behind `set_task_manager_open(bool)` so CDP `Performance.getMetrics` only runs while Task Manager is open
  - [x] Add `QuickIntensiveWakeUpThrottlingAfterLoading` to Chromium `--enable-features`
- [x] **38.7 — Audit & Minimize Idle `Page.enable` DevTools Observer (`src/engine/mod.rs`)** *[Lower per-tab IPC/CPU overhead]*
  - [x] Audited `IxoDevToolsObserver`/`DEVTOOLS_REGS`/`Page.enable`: kept `Page.enable` (required by Blink `InspectorPageAgent` for `addScriptToEvaluateOnNewDocument` across navigations) while returning `1` in `on_dev_tools_message` to short-circuit JSON dispatch, syncing `Browser.setPermission` once per session (`INITIAL_PERMS_SYNCED`), and skipping early scripts on F12 DevTools
- [x] **38.8 — Incremental SQLite History, Debounced Session Writes & Cached `SitePrefsStore` (`src/storage/`, `src/engine/mod.rs`, `src/ui/app.rs`)** *[Zero UI-thread hitches & disk churn]*
  - [x] Replace full `DELETE FROM history` + 2,000-row rewrite with incremental FIFO-queued SQLite ops + 2,000-row pruning in `history.rs` (and incremental ops in `bookmarks.rs`, plus per-path schema-init `OnceLock` & lean PRAGMAs in `db.rs`)
  - [x] Debounce `save_session()` writes (`schedule_debounced_save` + crash-safe `flush_debounced_save` on exit) and cache `SitePrefsStore` in memory (`OnceLock<RwLock<SitePrefsStore>>`)

#### Round-3 Audit (Tab Freezing, DevTools/WebPanel Leaks, `iced_wgpu` Trim Bug & Chromium Flags)
- [x] **38.9 — Two-Stage Tab Lifecycle: Live → Chrome Native Freeze (`Page.setWebLifecycleState("frozen")`) → Sleeping (`src/engine/cdp_mem.rs`, `src/ui/app.rs`, `src/tab/`)** *[~30–60% RAM & 0% CPU per background tab, ZERO reload!]*
  - [x] Added middle **Frozen** stage via CDP `HeapProfiler.collectGarbage` + `Page.setWebLifecycleState({ state: "frozen" })` after 75s hidden, strictly skipping tabs with playing audio, active capture/screen share, granted `Notification` permission, `keep_awake`, pinned-awake, `never_hibernate_hosts`, or duplicate-URL collision with any visible/exempt tab/WebPanel/Glance
  - [x] Resume instantly (`<30ms`) via `Page.setWebLifecycleState({ state: "active" })` on tab switch with form inputs, scroll position, and paused YouTube timestamps preserved
- [x] **38.10 — Auto-Close Hidden DevTools (`F12`) After Grace Window (`src/ui/update_tabs.rs`, `src/ui/app.rs`, `src/ui/update_events.rs`)** *[~60–120 MB RAM saved]*
  - [x] Keep closed DevTools hidden for a 180s grace window, then automatically call `close_now()` + `evict_gpu_tab(u64::MAX - 1)` + `trim_process_heap()`
- [x] **38.11 — Release Hidden Web Panel Buffers/Textures & Idle Auto-Freeze/Sleep (`src/ui/app.rs`, `src/ui/update_events.rs`)** *[~80–200 MB RAM + GPU texture saved]*
  - [x] Call `release_frame_buffer()` and `evict_gpu_tab(live.tab_id)` in `sync_web_panel_visibility()` whenever a Web Panel drawer is hidden
  - [x] Add 120s idle auto-freeze for closed Web Panels strictly skipping audio/granted `Notification` permission/`never_hibernate_hosts`/duplicate-URL collisions
- [x] **38.12 — Fix `iced_wgpu` `raster::Cache::trim()` Wallpaper Leak, `StagingBelt` Retention & Zero-Copy Static Wallpaper (`vendor/iced_wgpu/src/image/`, `src/ui/app.rs`)** *[~16–24 MB VRAM/RAM saved]*
  - [x] Replaced `should_trim` early return with `missed_frames` staleness (`MAX_MISSED_FRAMES = 3`) so leaving Startpage evicts wallpaper textures even with zero new inserts
  - [x] Lowered `StagingBelt` chunk size to 256 KiB and recreate belt after oversized (>256 KiB) uploads
  - [x] Replaced `WALLPAPER_*_BYTES.to_vec()` in `load_wallpaper_handle_for()` with zero-copy `Handle::from_bytes(WALLPAPER_*_BYTES)`
- [x] **38.13 — Release Frame Buffers, Evict GPU Textures & Hide Overlays on Window Minimize (`src/ui/app.rs`, `src/ui/update_events.rs`)** *[~30–100 MB VRAM/RAM saved while minimized]*
  - [x] In `set_window_minimized(true)`, release frame buffers & evict GPU textures on visible tabs and hide open Glance, DevTools, and Web Panel webviews (restoring with `invalidate_view()` on un-minimize)
  - [x] Trigger debounced `spawn_background_memory_reclaim(true)` 8s after minimizing (30s cooldown)
- [x] **38.14 — Verified Unused Chromium Features & Eco Compositing Benchmark (`src/engine/mod.rs`)** *[Zero breaking changes; audited flag-by-flag]*
  - [x] Added ONLY verified, non-redundant disables: `FencedFrames,SpeculationRulesPrefetchFuture,SpeculationRulesPointerHoverHeuristics,PreloadingHeuristicsMLModel`
  - [x] Kept `PaintHolding`, `Spellcheck` untouched and skipped redundant/CEF-absent flags
  - [x] Kept `--enable-prefer-compositing-to-lcd-text` ON in Normal Mode and gated it off in Eco Mode
- [x] **38.15 — Bound In-Memory UI Caches (`src/ui/icons.rs`, `src/ui/favicon_cache.rs`)** *[Prevents long-session RAM creep]*
  - [x] Keyed `icon_cache()` by compact 64-bit FNV-1a hash instead of owned full SVG `String`s and call `clear_icon_cache()` on theme/accent changes
  - [x] Capped `FaviconCache::handles` to 128 MRU hosts via `prune_handles(&keep_hosts)` preserving tabs, bookmarks toolbar, Startpage shortcuts, search engines & Web Panels

#### Round-4 Audit (GPU Pipeline Eviction Leaks, Cross-OS dGPU Wakeup & Dead Dependency Overhead)
- [x] **38.16 — Implement `Pipeline::trim()` on `CefGpuPipeline` (`src/ui/viewport.rs`)** *[~100–175 MB VRAM/shared RAM leak fixed on Startpage/Settings/minimize]*
  - [x] Overrode `fn trim(&mut self) { drain_gpu_evictions(&mut self.tabs); }` on `impl Pipeline for CefGpuPipeline`
- [x] **38.17 — Evict GPU Textures on Glance & OAuth Popup Close (`src/ui/app.rs`)** *[~30–100 MB VRAM/shared RAM leak fixed]*
  - [x] Added `evict_gpu_tab(g.tab_id)` and `trim_process_heap()` inside `finalize_close_glance()`
- [x] **38.18 — Default `WGPU_POWER_PREF="low"` Across All OSes & Render Modes (`src/engine/mod.rs`)** *[~50–150 MB dGPU RAM/VRAM + battery saved on hybrid laptops]*
  - [x] Set default `WGPU_POWER_PREF="low"` (when unset) at top of `init_platform_env()` across all OSes and render modes
- [x] **38.19 — Remove Unused `iced` `"svg"` Feature & Audit `ashpd` Runtime (`Cargo.toml`, `Cargo.lock`)** *[Smaller binary, removes duplicate `resvg 0.45`/`usvg 0.45` & dead `vector::Cache`]*
  - [x] Removed `"svg"` from `iced` features in `Cargo.toml`; verified duplicate `resvg 0.45.1` + `usvg 0.45.1` gone from `Cargo.lock`
  - [x] Audited `ashpd`: safely kept `features = ["async-std"]` (switching conflicts with `rfd 0.15`'s `ashpd/async-std` feature and `screen_share.rs`'s `pollster::block_on` without a Tokio reactor)
- [x] **38.20 — Clean Up Unbounded Long-Session Maps (`src/filter/mod.rs`, `src/engine/efficiency.rs`, `src/ui/favicon_cache.rs`)** *[Prevents long-session creep]*
  - [x] Wired `clear_tab_blocked_count` on tab/Glance/WebPanel close, pruned dead PIDs in `PREV_SAMPLES`, and added `prune_failed_hosts()` for >10m expired entries in `FAILED_HOSTS`

#### Round-5 Audit (Zero-Copy Frame Handle Leak & CDP Pipe Buffer Retention)
- [x] **38.21 — Clear `fb.accelerated = None` Inside `release_frame_buffer()` (`src/engine/mod.rs`)** *[~8–15 MB VRAM/shared RAM per hidden tab in Zero-Copy mode]*
  - [x] Cleared `fb.accelerated = None` inside `CefTabHandle::release_frame_buffer()`
- [x] **38.22 — Zero-Copy Parse & Shrink `cdp_pipe::reader_loop` Buffer (`src/engine/cdp_pipe.rs`)** *[Fixes permanent 10–256 MB RAM retention after heavy DevTools inspection]*
  - [x] Parsed JSON directly from `&buf[start..end]` before draining (0× extra copy) and call `buf.shrink_to(64 * 1024)` when empty and `capacity > 256 * 1024`

---

### Phase 39: Multi-Window Support ("Open in New Window")
- [x] **39.1 — Single-Process Multi-Window Architecture via `iced::daemon` + `window::open` (`src/main.rs`, `src/ui/daemon.rs`, `src/ui/app.rs`, `src/tab/manager.rs`, `src/engine/mod.rs`, `src/ui/viewport.rs`)**
  - [x] Architecture locked to **Option A**: single-process multi-window (`iced::daemon` + `window::open`) so new windows share cookies/logins/bookmarks/history/extensions AND share one CEF GPU/Network/Adblock/ThreatDb runtime (saves ~250–400 MB RAM per extra window vs spawning a separate OS process, and avoids Chromium `SingletonLock` profile conflict)
  - [x] Refactored `IxoApp` root into `IxoDaemon` (`src/ui/daemon.rs`, `HashMap<window::Id, IxoApp>`) with process-global `AtomicU64` tab/Glance/panel/DevTools IDs, unique per-window widget IDs, scaled `CefGpuPipeline` LRU cap, and cross-window aggregated `set_foreground_urls`/`set_task_manager_open`/`set_efficiency_mode`
  - [x] Routed daemon-owned single-instance IPC to focused/last-focused/first window, per-window `listen_with(wid)` events, clean single-window webview/GPU/adblock teardown vs last-window exit, and secondary-window session safety (`is_session_owner`)
- [x] **39.2 — Right-Click Context Menu & Shortcuts (`src/ui/panels.rs`, `src/ui/overlays.rs`, `src/ui/update_tabs.rs`, `src/ui/update_overlays.rs`, `src/ui/update_events.rs`)**
  - [x] Added **"Open Link in New Window"** to the webpage right-click context menu (`view_web_context_menu_overlay`)
  - [x] Added **"Move Tab to New Window"** to the tab right-click context menu, plus **"New Window" (`Ctrl+N`)** in App Menu & Command Palette (distinct from `Ctrl+Shift+N` Private Window)

---

### Phase 40: Freeze-First Mode (`Freeze Only · 1h Sleep`)
- [x] **40.1 — Config & Two-Stage Freeze-Only Lifecycle (`src/config.rs`, `src/tab/manager.rs`, `src/ui/app.rs`, `src/ui/update_events.rs`, `src/ui/chrome.rs`)**
  - [x] Add `PerformanceConfig::freeze_only_mode: bool` (default `false`, backward-compatible) and sync to `TabManager::freeze_only_mode`
  - [x] When enabled: skip `max_active_tabs` eviction so switching tabs never triggers surprise reloads, keep Stage-1 Chrome Native Freeze at 75s (0% CPU, `<30ms` zero-reload resume), and auto-hibernate only after 60 minutes (1 hour) idle
  - [x] When disabled: immediately re-enforce `max_active_tabs` and restore configured idle timeout; sync across all open `IxoDaemon` windows
- [x] **40.2 — Eco Popover Confirmation Modal & Settings Warning Card (`src/ui/overlays.rs`, `src/ui/settings_view.rs`, `src/ui/update_overlays.rs`, `src/ui/update_settings.rs`, `src/ui/daemon.rs`)**
  - [x] In **Eco Popover**: add **"Freeze Only (1h Sleep)"** toggle switch that opens a warning confirmation dialog when turning ON (`Cancel`/Escape/backdrop keeps OFF; `OK, Enable` enables immediately); turning OFF switches directly without popup
  - [x] In **Settings → Memory & Performance**: add direct **"Freeze Only Mode (1h Auto-Sleep)"** toggle card with an inline amber warning box explaining the higher RAM usage trade-off vs normal Hibernate mode

---

### Phase 41: Agent Testing & Universal MCP Control (`IXO_DEBUG_IPC=1`)
- [x] **41.1 — Modular Debug Control Socket (`src/ui/debug_ipc/`)** *[Env-gated via `IXO_DEBUG_IPC=1`; 0 RAM/CPU/socket overhead when unset]*
  - [x] Create `src/ui/debug_ipc/mod.rs` — env gate, `DebugCommand`, `DebugRequest`, `DebugReply` types, `start_if_enabled()` returning `Option<mpsc::Receiver<DebugRequest>>`
  - [x] Create `src/ui/debug_ipc/server.rs` — Unix socket listener at `<data_dir>/debug.sock` (`0600` perms, stale-socket cleanup, 64 KB line cap, 2s timeout, no `unwrap()` panics, wakes UI via `wake_ui_event_loop()`)
  - [x] Create `src/ui/debug_ipc/handlers.rs` — JSON `state` dump, semantic actions (`ping`, `open_url`, `new_tab`, `close_tab`, `switch_tab`, `open_settings`, `close_settings`, `toggle_drawer`, `resize`, `focus`, `close_overlays`), and background-thread PNG encoder for `iced::window::screenshot`
  - [x] Add unit tests for JSON request parsing, invalid command error replies, and socket permission setup
- [x] **41.2 — Minimal `IxoDaemon` Wiring (`src/ui/mod.rs`, `src/ui/daemon.rs`)**
  - [x] Expose `pub(crate) mod debug_ipc;` in `src/ui/mod.rs`
  - [x] Add `debug_rx` and `drain_debug_requests()` wiring (uses `Task::then` so no extra `DaemonMessage` variant is needed; zero bloat in `app.rs`)
- [x] **41.3 — Unified CLI Helper (`scripts/ixo-ctl.py`)** *[Pure Python 3 stdlib; 0 pip deps]*
  - [x] Debug IPC commands: `ping`, `state`, `screenshot`, `open-url`, `new-tab`, `close-tab`, `switch-tab`, `open-settings`, `close-settings`, `drawer`, `close-overlays`, `resize`
  - [x] Hyprland/Wayland OS-level commands: `window-geo`, `focus`, `shot-hypr`, `click`, `move`, `scroll`, `type`, `key` (window-relative coords using `hyprctl`, `grim`, `ydotool`, `wtype`)
  - [x] CEF CDP commands (`IXO_CDP_PORT=1`): `cdp-targets`, `cdp-eval`, `cdp-shot` (auto-discovers dynamic `cdp_port` from `state`, pure-Python stdlib RFC 6455 WebSocket client)
- [x] **41.4 — Universal External Stdio MCP Server (`scripts/ixo-mcp.py`)** *[Pure Python 3 stdlib; works with Antigravity, OpenCode, Claude Code, Cursor, etc.]*
  - [x] Implement stdio JSON-RPC 2.0 MCP server (`initialize`, `tools/list`, `tools/call`) wrapping `scripts/ixo-ctl.py`
  - [x] Expose 20 typed tools (`ixo_state`, `ixo_screenshot`, `ixo_open_url`, `ixo_new_tab`, `ixo_close_tab`, `ixo_switch_tab`, `ixo_open_settings`, `ixo_close_settings`, `ixo_toggle_drawer`, `ixo_close_overlays`, `ixo_resize`, `ixo_focus`, `ixo_window_geo`, `ixo_click`, `ixo_move`, `ixo_scroll`, `ixo_type`, `ixo_key`, `ixo_cdp_targets`, `ixo_cdp_eval`)
- [x] **41.5 — Agent Testing Documentation (`docs/AGENT_TESTING.md`)**
  - [x] Document launch command (`IXO_DEBUG_IPC=1 IXO_CDP_PORT=1 cargo run`), MCP JSON config snippet for other agents, and CLI cheat sheet
- [x] **41.6 — Verification & Smoke Tests**
  - [x] Run `cargo test debug_ipc`, `cargo check`, `cargo test` (242/242 passed), and `python3 -m py_compile scripts/ixo-ctl.py scripts/ixo-mcp.py`
  - [x] Smoke test `scripts/ixo-mcp.py` (`initialize` + `tools/list` -> 20 tools)
  - [x] Live verification against running Ixo (`IXO_DEBUG_IPC=1 IXO_CDP_PORT=1`): `ping`, `state`, `window-geo`, `screenshot` (captures both Iced chrome and CEF webview pixel-perfectly), `shot-hypr`, `open-settings Appearance`, `close-settings`, `cdp-targets`, `cdp-eval`, and live MCP `tools/call` (`ixo_state`) all passed

---

### Phase 42: Memory Management Audit & Runaway Renderer Fixes (`fix/memory-management-audit`)
- [x] **42.1 — Fix Renderer Process Co-Location Trap, V8/GPU Budgets & Linux Cgroup Ownership (`src/engine/efficiency.rs`, `src/engine/mod.rs`)**
  - [x] Replace hardcoded `--renderer-process-limit=2` (which packed transient tabs into surviving WhatsApp/YouTube renderers and prevented OS process exit on hibernation) with `efficiency::renderer_process_limit()` scaled above `max_active_tabs` + exempt headroom while keeping `--process-per-site`
  - [x] Tighten `renderer_js_heap_limit_mb()` (`1024 MB` → `640 MB` on >=12 GB RAM), add `--max-semi-space-size` (`4`/`8` MB) for multi-worker SPAs like WhatsApp Web, and lower `gpu_memory_budget_mb()` (`384 MB` → `256 MB`)
  - [x] Add opt-in `IXO_ENABLE_VAAPI=1` Linux video decode toggle (keeping safe software default)
  - [x] Fix `linux_reclaim_idle_pages()` cgroup guard to verify actual `cgroup.procs ⊆ linux_descendant_tree()` ownership (handles `app-org.chromium.Chromium-<pid>.scope` safely without ever touching shared `session-*.scope`)
- [x] **42.2 — Upgrade CDP Memory Reclaim, Worker GC, Freeze Reliability & Pressure Escalation (`src/engine/cdp_mem.rs`)**
  - [x] Use dedicated `GC_IO_TIMEOUT = 2500ms` for `HeapProfiler.collectGarbage` and freeze operations instead of 400ms
  - [x] Run `Page.setWebLifecycleState("frozen")` even if pre-freeze GC times out so Stage-1 Freeze never silently aborts
  - [x] Extend `reclaim_browser_memory()` to support `critical` vs `moderate` pressure escalation and GC `page`, `iframe`, `worker`, `shared_worker`, and `service_worker` targets (never using `Memory.forciblyPurgeJavaScriptMemory`)
- [x] **42.3 — Fix Zombie Browser Race, Audio Guard Stale State, `permStatuses` Leak & `close_now()` Cleanup (`src/engine/mod.rs`)**
  - [x] Add shared `closed: Arc<AtomicBool>` between `CefTabHandle` and `IxoLifeSpanHandler::on_after_created` to prevent orphaned zombie `CefBrowser` instances on fast close/hibernate
  - [x] Emit `AudioState { playing: false }` on main-frame `on_load_start` / `navigate_active` and harden `__ixoAudioHooked` against detached `<video>` elements (`abort`/`suspend`/`pagehide`/`visibilitychange` + auto-stopping 4s watchdog while active)
  - [x] Replace unbounded `permStatuses` array in `build_notification_bridge_boot_js()` with pruned `WeakRef` tracking (capped at 16)
  - [x] Drop `DEVTOOLS_REGS[tab_id]` and call `release_frame_buffer()` immediately inside `CefTabHandle::close_now()`
- [x] **42.4 — Two-Tier Auto-Reclaim, Freeze Retry, Chat-Scoped Notification Exemption, Hidden-Tab FPS Cap & Accurate `FreeRamNow` (`src/ui/app.rs`, `src/ui/update_events.rs`, `src/ui/update_overlays.rs`, `src/ui/update_tabs.rs`)**
  - [x] Implement two-tier auto-reclaim in `handle_window_tick()` (Tier 1 moderate background reclaim; Tier 2 critical pressure + foreground/worker GC above high-water mark)
  - [x] Report `spawn_cdp_set_tab_frozen` completion over a channel and revert `tab.is_frozen` on failure so the next 15s tick retries cleanly
  - [x] Scope Stage-1 Freeze notification exemption to `never_hibernate_hosts` + realtime/chat hosts (`Option A`) so paused hidden YouTube tabs freeze at 75s
  - [x] Cap hidden background tabs' `windowless_frame_rate` to `10 FPS` (restoring `base_fps` when visible)
  - [x] Report post-reclaim measured RAM delta asynchronously for `Message::FreeRamNow` and wire ignored `hibernated` vectors through `handle_hibernated_tabs()`
- [x] **42.5 — Unit Tests & Full Verification**
  - [x] Add targeted unit tests for all Phase 42 fixes and verify `cargo check` (0 warnings) & `cargo test` (248/248 passed)

---

### Phase 43: Global Memory Audit, Native Renderer PID Attribution & Worker/GPU Cache Fixes
- [x] **43.1 — Native `CefRenderProcessHandler` PID Attribution & Permanent DevTools Removal (`src/engine/mod.rs`)**
  - [x] Add `RENDERER_PID_MAP` tracking live `(pid, host, is_devtools)` per `tab_id` via `CefRenderProcessHandler` → `CefProcessMessage("ixo-renderer-pid")` and `IxoCefClient::on_process_message_received`
  - [x] Replace permanent per-tab `IxoDevToolsObserver` / `DEVTOOLS_REGS` (`Page.enable`) with sandbox-safe `OnBrowserCreated` (`extra_info`) + `OnContextCreated` synchronous `V8Context::eval` host-scoped boot scripts
  - [x] Route `Browser.setPermission` (startup sync & live permission changes) directly over the browser-level CDP pipe instead of per-tab DevTools sessions
  - [x] Clean aborted popup handles in `IxoLifeSpanHandler::on_before_popup_aborted`
- [x] **43.2 — Linux `ServiceWorker` Classifier Fix, Multi-Window Stats & Real PID Task Manager (`src/engine/efficiency.rs`, `src/ui/task_manager.rs`, `src/ui/daemon.rs`, `src/ui/overlays.rs`)**
  - [x] Fix Linux `snapshot_os_processes()` dead-code bug (inspect `/proc/<pid>/task/*/comm` on `ProcessRole::Renderer` too, and stop requiring `!has_compositor` since Chromium SW processes include a `Compositor` thread)
  - [x] Enrich OS Process rows with real owners (`Renderer · <host>`, `Service Worker · <host>`, `Extension · <Name>`, `DevTools Process`, `Unassigned Renderer`) and show real OS PID + OS RAM on awake Tab rows
  - [x] Sync global multi-window awake/sleeping/panel counts and awake-host set across `IxoDaemon`
- [x] **43.3 — Global Chromium 158 Memory Tuning (`src/engine/efficiency.rs`, `src/engine/mod.rs`, `src/ui/viewport.rs`)**
  - [x] Enable `MemoryPurgeInBackground` and `MemoryPurgeOnFreeze` in `chromium_enabled_features()`
  - [x] Add verified switches `--force-gpu-mem-discardable-limit-mb`, `--skia-resource-cache-limit-mb`, `--max-decoded-image-size-mb`, `--enable-aggressive-domstorage-flushing`, `--disable-component-extensions-with-background-pages`, and `--memory-reducer-delay-ms=4000`
  - [x] Keep Normal Mode V8 heap at `640 MB` (≥12 GB RAM) and keep `--enable-prefer-compositing-to-lcd-text` ON in Normal Mode for zero regressions on heavy apps; tighten GPU budget (`192 MB` Normal / `64 MB` Eco) & Eco Mode V8 cap (`320`/`384 MB`)
  - [x] Trim `DMABUF_RING_MAX_SLOTS` from `6` to `4` in `src/ui/viewport.rs`
- [x] **43.4 — DedicatedWorker GC, Sleeping-Tab ServiceWorker Cleanup, Session Restore & `FreeRamNow` (`src/engine/cdp_pipe.rs`, `src/engine/cdp_mem.rs`, `src/ui/app.rs`, `src/ui/update_overlays.rs`)**
  - [x] Fix `select_reclaim_gc_targets()` bug where empty-URL `DedicatedWorker` targets (WhatsApp's 10 workers + GitHub workers) were skipped by `if url.is_empty()` and add `Target.setAutoAttach` child-worker GC via `cdp_pipe::with_session_events()`
  - [x] Stop orphaned `service_worker` / `shared_worker` targets belonging strictly to sleeping tabs during hibernation & `FreeRamNow` (preserving awake tabs across all windows, live panels/glance, extensions, `never_hibernate_hosts`, and notification-allowed realtime chat hosts)
  - [x] Fix `boot_window()` session restore to add non-active restored tabs via `add_sleeping_tab()` instead of leaving them `Idle` with no webview
  - [x] Lower `DEVTOOLS_GRACE_SECS` (`180s` → `60s`) and immediately close hidden `devtools_webview` & closing `glance` on `Message::FreeRamNow`
- [x] **43.5 — Unit Tests, Release Build & Live `v1.8.11` vs Phase 43 Benchmark Verification**
  - [x] Add targeted unit tests and verify `cargo check`, `cargo test`, and `cargo build --release`
  - [x] Run live `T0`–`T4` + `Free RAM Now` + feature regression verification against `v1.8.11` baseline and record walkthrough

---

### Phase 44: Core Memory Diet, YouTube Anti-Adblock Stealth & Deep Leak Audit Fixes
> **Constraints:** Keep Zero-Copy GPU (`zero_copy_gpu`) and `max_active_tabs` intact; preserve 100% ad-free YouTube playback without triggering YouTube's 3-video anti-adblock enforcement dialog.

- [x] **44.1 — `Ixo Browser Core` Memory Diet (`~45–60 MB` Core RAM Reduction)**
  - [x] **`ThreatDb` Indexed On-Disk Binary (`src/filter/threats.rs`) — `-27.8 MB`:** Compile `threats-malware.txt` + `threats-phishing.txt` (`290,073` path rules across only `463` unique hosts + `17,620` host-only entries) into a fingerprint-cached binary `~/.local/share/ixo/filters/threats.bin`; keep only sorted `Vec<u64>` host hashes in RAM (`~141 KB` total instead of `28.0 MB`) and seek+read the single matching host's path slice from `threats.bin` only on the `<0.01%` of navigations hitting one of those 463 hosts
  - [x] **Eliminate Triple GPU Driver Stack Load in Core (`src/main.rs`) — `-15–25 MB`:** On Linux, set `WGPU_BACKEND=vulkan` whenever a hardware Vulkan ICD is available (both Zero-Copy ON and OFF) so `iced_wgpu` stops probing unused OpenGL/EGL/Gallium/LLVM libraries; under `WGPU_POWER_PREF=low` (when `VK_DRIVER_FILES`/`VK_ICD_FILENAMES` are unset), match `/sys/class/drm/renderD*` Intel (`0x8086`) / AMD (`0x1002`) iGPU to its `/usr/share/vulkan/icd.d/` JSON so unused NVIDIA driver libraries (`libnvidia-gpucomp`, `libnvidia-glcore`, `libnvidia-eglcore`) are never `dlopen`ed into Core (falls back untouched on NVIDIA-only desktops)
  - [x] **Trim Idle Tokio Worker Threads (`src/main.rs`) — `-2–6 MB` + less glibc arena fragmentation:** Default `TOKIO_WORKER_THREADS=2` (if unset) so `iced_futures` doesn't spawn 12 idle runtime worker threads per logical CPU
- [x] **44.2 — YouTube Anti-Adblock Stealth (Zero Ads + Bypass 3-Video Block Dialog)**
  - [x] **Local `200 OK` Surrogate `CefResourceHandler` (`src/engine/mod.rs`, `src/filter/mod.rs`):** Implement an in-memory `SurrogateResourceHandler` (`wrap_resource_handler!`) inside `IxoResourceRequestHandler::resource_handler()` for YouTube bait/telemetry URLs (`ad_status.js`, `adsbygoogle.js`, `doubleclick.net/pagead/id`, `youtube.com/pagead/*`, `api/stats/ads`, `ptracking`, `get_midroll_info`, `pcs/activeview`) when `page_url` is `youtube.com` / `*.youtube.com` and Shield is enabled — return `ReturnValue::CONTINUE` in `on_before_resource_load()` (while still counting blocked hits) so CEF serves `200 OK` local JS/JSON/1×1 GIF with zero ad-server network contact and zero `ERR_BLOCKED_BY_CLIENT` detection signals
  - [x] **Stealth-Harden `src/engine/youtube_ads.js`:** Spoof native `[native code]` `.toString()` (via WeakMap-backed `Function.prototype.toString` mask) + preserve `name`/`length` on wrapped `JSON.parse`, `Response.prototype.json`, and `XMLHttpRequest.prototype.response` getter; pre-seed `window.google_ad_status = 1` & `window.adsbygoogle` stub at `document_start`; strip `bkaEnforcementMessageViewModel`, `enforcementMessageViewModel`, and `adBlockEnforcement` from `ytInitialPlayerResponse`, `ytInitialData`, `/youtubei/v1/player`, and `/youtubei/v1/next` (plus clean any rendered enforcement overlay and resume playback cleanly)
  - [x] **Harden YouTube Cosmetic CSS (`src/filter/mod.rs`):** Remove bait-sensitive `#masthead-ad` `display: none !important` from `COSMETIC_AD_HIDE_JS` (already removed cleanly at JSON layer by `youtube_ads.js` before DOM insertion) so YouTube `getComputedStyle`/bait-height probes are never tripped
- [x] **44.3 — Deep Memory Leak Audit Fixes (`src/engine/mod.rs`, `src/engine/cdp_mem.rs`, `src/ui/app.rs`, `src/ui/icons.rs`, `src/ui/update_overlays.rs`)**
  - [x] **Fix `PENDING_PERMS` CEF Callback & Browser-Ref Leak (`src/engine/mod.rs`, `src/ui/app.rs`):** Track `(cef_prompt_id, tab_id)` on `PENDING_PERMS`, implement `IxoPermissionHandler::on_dismiss_permission_prompt` to evict dismissed prompts, cancel/clean entries on tab close/navigation (`close_now()`), and drain `pending_site_permission` + `pending_site_permission_queue` inside `IxoApp::shutdown_all_webviews()`
  - [x] **Bound & Prune `download_scans` (`src/ui/app.rs`, `src/ui/update_overlays.rs`):** Remove matching `download_scans` entry on download deletion, clear on Clear Downloads & `shutdown_all_webviews()`, and prune stale IDs not in `self.downloads.entries`
  - [x] **Clean Residual Static Maps & Edge-Case Leaks (`src/engine/mod.rs`, `src/engine/cdp_mem.rs`, `src/engine/cdp_pipe.rs`, `src/engine/screen_share.rs`, `src/ui/app.rs`):** Remove `ui_id` from `CANCEL_DOWNLOAD_IDS` inside `cleanup_download_tracking()`; prune dead PIDs / cap `RESOLVED_TAG_PIDS` (max 128); clear + `shrink_to_fit()` `HEAP_BY_URL` when `set_task_manager_open(false)` runs; call `fb.popup_bgra.shrink_to_fit()` on Zero-Copy popup paint; remove unanswered `id_map` keys from `pipe.pending` when DevTools WS `serve_connection()` closes; close any orphaned `popup_handles()` on opener/window teardown; keep `pw_fd` as `OwnedFd` until `pw_context_connect_fd` takes ownership in `screen_share.rs`
  - [x] **Cap `icon_cache()` Safety Ceiling (`src/ui/icons.rs`):** Enforce a hard ceiling (`MAX_ICON_CACHE_ENTRIES = 256`) so repeated workspace/container accent changes never accumulate rasterized RGBA icon handles without bound
  - [x] **Linux Renderer Glibc Arena Trim (`ixo-trim-heap` → `libc::malloc_trim(0)`) & YouTube `1.74 GB` Bloat Fix (`src/engine/mod.rs`, `src/main.rs`, `src/ui/app.rs`):** Live `/proc/152484/smaps` profiling proved a long-running YouTube renderer had only `175 MB` in V8 + PartitionAlloc (`73 + 68 + 34 MB`), while **`1,585 MB`** (`21 × 64 MB` non-main arena sub-heaps + `196 MB` `[heap]`) was trapped in glibc `__libc_malloc` (used by `libcef.so` / `dav1d` / FFmpeg / Skia) because `malloc_trim(0)` is currently only called in Core and never inside renderer subprocesses — add `"ixo-trim-heap"` IPC inside `IxoRenderProcessHandler` calling `libc::malloc_trim(0)` (seccomp-safe `madvise(MADV_DONTNEED)`) on `FreeRamNow`, auto-reclaim, tab hide/freeze, and navigation settle, tune `M_MMAP_THRESHOLD` (`64 KB`) if live benchmark confirms fewer pinned sub-heaps, and verify multi-video YouTube RAM stability
  - [x] **Fix Fullscreen Stale Hover Tooltip Bug (`src/ui/app.rs`, `src/ui/viewport.rs`):** On `EngineEvent::FullscreenModeChanged`, send `mouse_leave` (`send_mouse_move(0, 0, 0, true)`) to clear stale `:hover` / YouTube `.ytp-tooltip` ("Pull up for precise seeking") stuck at pre-fullscreen player coordinates and suppress synthetic compositor `CursorMoved` jitter during the ~150ms fullscreen layout/resize transition
- [x] **44.4 — Unit Tests, Release Build & Live Verification**
  - [x] Add targeted unit tests for `ThreatDb` binary index (`threats.bin` lookup parity & RAM footprint), Linux Vulkan/iGPU ICD selector, YouTube stealth surrogate routing + JSON enforcement stripping, `PENDING_PERMS` dismissal/cleanup, and `download_scans`/`icon_cache` pruning
  - [x] Run `cargo check --all-targets`, `cargo test`, `cargo build --release`, live Core `/proc/<pid>/smaps` before/after comparison, and live YouTube multi-video playback verification (0 ads + 0 enforcement popups)

---

### Phase 45: YouTube Stealth Regression & Native Desktop Notification Audit Fixes
- [x] **45.1 — Fix YouTube Blank Feed / Offline / Frozen Progress Bar / Playback Error (`src/engine/youtube_ads.js`, `src/engine/mod.rs`)**
  - [x] Fix infinite recursion (`RangeError: Maximum call stack size exceeded`) caused by named function expressions `function parse` / `function json` shadowing `const parse` / `const json` in `src/engine/youtube_ads.js`, and add idempotency guard
  - [x] Echo request `Origin` + `Access-Control-Allow-Credentials: true` in `SurrogateResourceHandler` so credentialed cross-origin fetches never fail CORS
- [x] **45.2 — Fix Linux Notification Icon, Formatting & Service Worker Interception (`src/engine/mod.rs`)**
  - [x] Materialize embedded Ixo logo (`assets/logo_128.png`) to `data_dir()/ixo.png` (with temp fallback) for Linux `notify-send -i` + `-h string:desktop-entry:ixo` so notifications always show Ixo's logo (never Chromium or fallback info/exclamation mark)
  - [x] Format Linux notifications with `format_linux_notification()` so DM (`sender · host` + `message`) and group chats (`group · host` + `sender: message` or `group — sender · host` + `message`) always show sender/group, message body, and website origin even on collapsed 1-line daemons
  - [x] Intercept Service Worker `showNotification()` with zero CDP overhead via shared `CefRequestContextHandler` + streaming `ResponseFilter` on `ResourceType::SERVICE_WORKER`, local `/__ixo_sw_notif__` handler (`204 No Content`), and one-shot cached SW auto-upgrade ping
- [x] **45.3 — Fix Tab Stage-1 Freeze / Unfreeze Race Conditions (`src/ui/app.rs`, `src/engine/cdp_mem.rs`)**
  - [x] Do not clear `tab.is_frozen` while `window_minimized == true` in `sync_webview_visibility()` (prevents permanently frozen tabs after unminimizing)
  - [x] Re-check `foreground_urls_snapshot()` after pre-freeze GC in `set_tab_frozen_by_url()` so an active tab is never frozen by a delayed background freeze thread
- [x] **45.4 — Unit Tests & Verification**
  - [x] Add unit tests for `youtube_ads.js` real `JSON.parse`/`Response.prototype.json` execution, `format_linux_notification()`, Service Worker response filter streaming, Linux PNG icon materialization, and freeze abort guard; verify `cargo check --all-targets` (0 warnings) & `cargo test` (263/263 passed)
- [x] **45.5 — Fix Service Worker Notification Bypass via Browser-Level CDP (`web.whatsapp.com` / `discord.com` never falling back to Chromium toast or Chromium logo)**
  - [x] Live CEF 158 testing proved Service Worker script loads (`sw.js`) bypass `CefRequestHandler` and `CefRequestContextHandler` completely; removed the dead `SwNotifResponseFilter` / `SwScriptResourceRequestHandler` / `IxoRequestContextHandler` / `shared_request_context` code from `src/engine/mod.rs`
  - [x] Added browser-event sink + `send_no_wait()` to `src/engine/cdp_pipe.rs` and implemented a lightweight `service_worker`-only CDP interceptor (`Target.setDiscoverTargets` + `Target.setAutoAttach` with `waitForDebuggerOnStart: false` + `Runtime.addBinding("__ixoSwNotify")` + duplicate-target dedup) in `src/engine/cdp_mem.rs` supporting both production `--remote-debugging-pipe` and `IXO_CDP_PORT=1`
  - [x] Wired startup launch (`start_sw_notification_interceptor`) and live permission updates (`notify_sw_permission_changed`) in `src/engine/mod.rs`, preserving `CHROME_DESKTOP=ixo.desktop` for MPRIS media playback logo
  - [x] Verified `cargo check --all-targets` (0 warnings), `cargo test --locked --offline` (`264/264` passed), and live CEF end-to-end Service Worker verification in both production `cdp_pipe` and `IXO_CDP_PORT=1` modes (exact 1 `notify-send` call with `ixo.png` + `Wifeyy💝 · localhost` + `Halo sayang udah makan?`)

---

### Phase 46: Native PWA Detection, Install UI & Standalone App Windows
- [x] **46.1 — Core PWA Store, Icon Materializer & Cross-OS Launcher Installer (`src/browser/pwa.rs`)**
  - [x] Implement `PwaCandidate`, `InstalledPwa`, `PwaStore` (`~/.local/share/ixo/pwa_apps.json`), deterministic app IDs, icon download/decode to 128×128 PNG (`~/.local/share/ixo/pwa_icons/<id>.png`), and native OS shortcut install/uninstall (Linux `.desktop` with `StartupWMClass=ixo-pwa-<id>`, Windows Start Menu `.lnk` + `.ico`, macOS `.app` launcher)
- [x] **46.2 — CLI `--app=<url>` & Single-Instance IPC App Launch (`src/main.rs`, `src/ipc.rs`, `src/ui/daemon.rs`)**
  - [x] Parse `--app=<url>` + `--app-id=<id>`, forward `ixo://__app__?...` over single-instance IPC, focus existing open App Window or spawn a new standalone App Window in the same Ixo process with per-app window icon and Wayland `application_id`
- [x] **46.3 — Automatic Web App Manifest Detection (`src/engine/mod.rs`)**
  - [x] Detect `<link rel="manifest">` on `on_load_end` via authenticated page `fetch()`, resolve `start_url`/`scope`/`icons`, emit `EngineEvent::PwaManifestDetected`, and clear on main-frame navigation
- [x] **46.4 — Address Bar Install Icon, Popover, App Menu & Standalone App Titlebar (`src/ui/icons.rs`, `src/ui/chrome.rs`, `src/ui/overlays.rs`, `src/ui/panels.rs`, `src/ui/app.rs`, `src/ui/update_*.rs`)**
  - [x] Add `ICON_INSTALL_APP` to address bar when a PWA manifest is detected (plus "Open App" when already installed), Install/Manage popover with editable app name, App Menu install/launch entries, and minimal chrome-free Standalone App Window titlebar
- [x] **46.5 — Unit Tests, Live Verification & Release `v1.8.14`**
  - [x] Verify `cargo check --all-targets`, `cargo test` (269/269), Node.js manifest detector check, `scripts/release-notes.py --check`, live PWA verification, and cut `v1.8.14` release
- [x] **46.6 — Fix Wayland URL Bar & Searchbar Paste (`vendor/winit`, `vendor/clipboard_wayland`, `src/engine/mod.rs`)**
  - [x] Unify Wayland clipboard (`wl_data_device` selection + `CopyPasteSource` + input serial tracking) onto vendored `winit`'s single `wl_data_device` alongside file drag-and-drop so Hyprland/wlroots compositors never drop selection offers across competing data devices
  - [x] Patch `clipboard_wayland` (`vendor/clipboard_wayland`) to route `iced` clipboard reads/writes through `winit`'s unified `wl_data_device` (eliminating `smithay-clipboard`'s duplicate `wl_data_device` and background thread) and read unified Wayland clipboard first in `src/engine/mod.rs` to avoid self-paste deadlocks
  - [x] Verify `cargo check --all-targets --locked --offline` (0 warnings), `cargo test --locked --offline` (269/269), `scripts/release-notes.py --check`, and re-point `v1.8.14` tag to the updated commit
- [x] **46.7 — Declutter Address Bar PWA Pill & Harden Service Worker Notification Interception (`src/ui/chrome.rs`, `src/ui/panels.rs`, `src/ui/update_overlays.rs`, `src/engine/cdp_mem.rs`, `src/engine/mod.rs`)**
  - [x] Remove the noisy orange `Install` pill / icon from the address bar so PWA install & management live cleanly inside the hamburger (`≡`) app menu with menu-anchored popover placement
  - [x] Harden Linux Service Worker notification interception (`waitForDebuggerOnStart: true` + `SW_NOTIF_SHIM_JS` injected before `Runtime.runIfWaitingForDebugger` and on `Runtime.executionContextCreated`, startup interceptor init in `initialize_cef()`, Chromium `Preferences` notification-allow import into `SitePrefsStore`, and `Target.targetDestroyed` cleanup) so Chromium's `NotificationPlatformBridgeLinux` (`web.whatsapp.com\n\n...` + `Activate`/`Settings`) never leaks through
  - [x] Verify with `cargo check --all-targets`, `cargo test` (`271/271` passed), and `cargo build --release`, then commit locally without cutting a release tag
- [x] **46.8 — Non-Intrusive PWA Auto-Install Prompt, Per-Site Dismissal Persistence & Desktop Shortcut Option (`src/storage/site_prefs.rs`, `src/browser/pwa.rs`, `src/engine/mod.rs`, `src/ui/`)**
  - [x] Persist per-host PWA prompt dismissal (`pwa_prompt_dismissed_at`) in `SitePrefsStore` (`site_prefs.json`) with in-memory private-mode isolation and automatic reset on Clear History / Clear Cookies / Clear Cache / Clear Site Data / Clear Cookies on Close
  - [x] Gate auto-prompt strictly to real installable PWAs (`appDisplay && hasIcons`), active foreground tab, non-installed apps, and once-per-session fallback while keeping Hamburger Menu install always accessible
  - [x] Add non-blocking top-right "Install app" prompt card and cross-OS "Add desktop shortcut" checkbox (with clean uninstall removal)
  - [x] Verify with `cargo check --all-targets --locked --offline` (0 warnings) and `cargo test --locked --offline` (`273/273` passed)

---

### Phase 47: Catch-all Linux Notification Rewrite (D-Bus layer)
- [-] **47.1 — Interpose `dbus_connection_send*` to rewrite Chromium `Notify` calls (`src/engine/notif_dbus.rs`, `build.rs`)**
  - [x] Export interposers under `LIBDBUS_1_3`, rewrite icon/hints/actions/origin, unit tests
  - [ ] Live verification with real WhatsApp notification (user)

---

### Phase 48: Fix F12 DevTools CDP Filter Regression, Per-Site Shield Renderer IPC & Page Load/Crash Error Screen
- [x] **48.1 — Restore `Target.getTargets` Page Discovery & DevTools Child-Session Routing on Shared CDP Pipe (`src/engine/cdp_pipe.rs`)**
  - [x] Pass explicit match-all `"filter": [{}]` in `cdp_pipe::list_targets()` (with fallback to `{}`) so `Target.setDiscoverTargets`'s `service_worker`-only filter never hides `page` targets from F12 DevTools, Stage-1 Freeze, Task Manager JS heap, or Free RAM Now GC
  - [x] Preserve child `sessionId`s (`Target.attachedToTarget` / `Target.detachedFromTarget`) inside `cdp_pipe::serve_connection()` so DevTools Network/Sources/subframe/worker sessions receive events and `Runtime.runIfWaitingForDebugger` instead of hanging reloads on every page while DevTools is open
- [x] **48.2 — Propagate Global & Per-Site Shield State to Renderer Processes (`src/filter/mod.rs`, `src/engine/mod.rs`, `src/ui/update_overlays.rs`, `src/ui/update_settings.rs`, `src/ui/app.rs`, `src/ui/daemon.rs`)**
  - [x] Pass per-site `disabled_shield_hosts` via renderer boot args, `extra_info`, and live `"ixo-shield-update"` IPC so toggling Shield OFF (per-site or global) immediately disables `youtube_ads.js` without requiring a browser restart; scope `youtube_ads.js` injection to main frames (`is_main`)
- [x] **48.3 — Native Page Load Error & Renderer Crash Screen (`src/engine/mod.rs`, `src/tab/tab_item.rs`, `src/ui/app.rs`, `src/ui/startpage.rs`, `src/ui/update_tabs.rs`)**
  - [x] Emit `EngineEvent::LoadError` from `on_load_error` (ignoring `ERR_ABORTED`) and `on_render_process_terminated` so failed loads or crashed renderers display a clear native error card with exact Chromium `ERR_*` / crash status, URL, and **Try Again** button instead of a silent grey screen
- [x] **48.4 — Automatic CEF Cache & Service Worker Self-Healing (`src/engine/mod.rs`)**
  - [x] Run `maintain_cef_profile_caches()` automatically before `cef::initialize()` (non-private only): clear stale `Code Cache`, `GPUCache`, `Service Worker/CacheStorage`, and `Service Worker/ScriptCache` on version upgrade, and enforce safe size caps (`CacheStorage > 150 MB`, `ScriptCache > 64 MB`, total `Service Worker > 250 MB`, `Code Cache > 150 MB`, `Cache > 200 MB`) while preserving cookies, logins, bookmarks, history, and passwords

---

### Phase 49: Fix Dead F12 DevTools & Partitioned-Cookie Clear Site Data (`v1.8.18`)
- [x] **49.1 — Prevent SW Notification Interceptor from Detaching DevTools & Page CDP Sessions (`src/engine/cdp_mem.rs`, `src/engine/cdp_pipe.rs`, `src/ui/app.rs`, `src/ui/update_tabs.rs`, `src/ui/debug_ipc/`)**
  - [x] Ignore non-`service_worker` `Target.attachedToTarget` events in `SwInterceptorState::handle_event_with_allow()` so it never sends `Target.detachFromTarget` for F12 DevTools, `Storage.clearDataForOrigin`, Freeze, or GC page sessions on the shared CDP pipe
  - [x] Add `AttachGuard` suppression in `cdp_pipe::attach_target_session()` and synchronous child-session registration in `cdp_pipe::dispatch()` so early subframe/worker events never drop on DevTools reload
  - [x] Call `wv.set_hidden(false)` when reusing `devtools_webview` across tabs and clear cross-pane focus flags cleanly
  - [x] Live end-to-end verification in default `cdp_pipe` mode (real `inspector.html` WS `101`, Console `1+1`, Network `/api/ping` capture, Shield `Clear cookies & site data` wiping cookies + localStorage, `0` detached-session errors)
- [x] **49.2 — Complete Domain & CHIPS Partitioned Cookie Deletion in `Clear cookies & site data` (`src/engine/cdp_mem.rs`, `src/engine/mod.rs`)**
  - [x] Clear both `origin` and `registrable_domain` via `Storage.clearDataForOrigin`, enumerate cookies via `Storage.getCookies`, and explicitly delete every matching domain & CHIPS partitioned cookie via `Network.deleteCookies` (preserving `partitionKey`) plus `CookieManager::delete_cookies` on the base domain
- [x] **49.3 — Fix YouTube Playback Error `282054944` (`trackingParam` Integrity Mismatch in `youtube_ads.js`) (`src/engine/youtube_ads.js`, `src/filter/mod.rs`, `src/engine/mod.rs`)**
  - [x] Stop deleting `auxiliaryUi.messageRenderers.bkaEnforcementMessageViewModel` / `enforcementMessageViewModel` (and `adBreakHeartbeatParams`/`adBreakParams`) from `ytInitialPlayerResponse` so YouTube's `trackingParam` checksum (`Vn0`) passes (`status: "OK"`) while still stripping `adPlacements`/`playerAds`/`adSlots` and dismissing popup dialogs via DOM observer
  - [x] Serve `200 OK` stealth surrogates for `google.*/pagead/*` beacons on YouTube pages so ad-bait probes never see `ERR_BLOCKED_BY_CLIENT`
  - [x] Live end-to-end verification on cloned user profile (logged-in YouTube + Shield ON -> `status: "OK"`, `readyState: 4`, 24s video + 30s audio buffered, `errText: ""`, zero `282054944`, zero `google.*/pagead/lvz` failures)
- [x] **49.4 — Fix Web File Picker Suppression, Password Vault Autofill Suggestions & Bottom-Left Link Hover URL Bubble (`src/engine/mod.rs`, `src/storage/passwords.rs`, `src/ui/`)**
  - [x] Disable Chromium 158's CEF-OSR false-positive `kFileChooserMinWindowSize,FileChooserMinWindowSize` check in `BASE_DISABLED_FEATURES`, implement `IxoRenderHandler::root_screen_rect` + `window_info.bounds` (`>= 400x300`), and wrap `rfd` calls in `catch_unwind` so `<input type="file">` dialogs (WhatsApp attachments, GitHub avatar upload, etc.) open reliably
  - [x] Add `PasswordStore::matching_for_url()` (exact origin, `www.` equivalence, legacy scheme-less entries, HTTPS-to-HTTP guard), `PASSWORD_CAPTURE_JS` login-input focus/blur tracking, `build_password_autofill_js()`, and native Iced floating autofill suggestion dropdown anchored under focused login fields
  - [x] Wire `IxoDisplayHandler::on_status_message` -> `EngineEvent::StatusMessage` and render a bottom-left (auto-flipping bottom-right) hover URL status bubble inside the web viewport
  - [x] Verified with `cargo check --all-targets` (0 warnings), `cargo test` (`284/284` passed), and live CEF verification (`[ixo][dialog] on_file_dialog mode=FILE_DIALOG_OPEN_MULTIPLE exts=21`, `0` suppressed dialogs, `PASSWORD_CAPTURE_JS` hooked)

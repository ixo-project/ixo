<p align="center">
  <img src="assets/icon.png" alt="Ixo Browser" width="112" />
</p>

<h1 align="center">Ixo Browser</h1>

<p align="center">
  An ultra-lightweight, cross-platform, GPU-accelerated native Rust web browser built with <strong>Iced 0.14 (<code>wgpu 27</code>)</strong> and <strong>CEF (Chromium Embedded Framework)</strong> — zero Electron, zero Node.js runtime overhead.
</p>

<p align="center">
  <strong>Status:</strong> <code>v1.3.0</code> (Stable) · Linux · Windows · macOS · <a href="LICENSE">MIT License</a>
</p>

---

## What's New in v1.3.0

- **Built-in Chrome-Style Auto-Updater (Linux, Windows & macOS):** Zero-hosting-cost updater powered by GitHub Releases (`latest.json` + `SHA256SUMS.txt` fallback), streaming 64 KB downloads with mandatory FIPS 180-4 SHA-256 verification, 0 MB idle RAM background checks, topbar `Update` pill, App Menu `Restart to update` banner, `ixo://settings` Updates card, and silent restart support across Windows Installer/Portable, Linux `.deb`/`.rpm`/`.tar.gz`/AppImage, and macOS `.dmg`.
- **Ixo Night Owl Mascot & Post-Update `ixo://whats-new` Page:** Clean editorial 2-column native Rust What's New page (0 MB CEF RAM) backed by `docs/WHATS_NEW.toml` that opens once on startup after restarting into a newer version.
- **Windows Maximized Video Fullscreen & Taskbar Fix:** Fixed borderless maximized windows cropping fullscreen video or leaving the Windows taskbar covered after exiting fullscreen.
- **Workspace Accent Persistence & Pinned Tab Polish:** Fixed per-workspace accent colors resetting across workspace switches, protected pinned tabs from `Ctrl+W` (right-click → Close Tab only), and added drag-across-divider pin/unpin when at least one pinned tab exists.

## What's New in v1.2.2

- **Automatic Zero-Copy GPU Fallback (Hybrid-GPU & Driver Compatibility):** Added 3-layer runtime auto-fallback from Zero-Copy GPU to Compatibility (`on_paint`) mode whenever a GPU driver rejects shared texture import (`DMA-BUF`/`DXGI`/`IOSurface`), CEF falls back to CPU `on_paint`, or 0 frames arrive after page load — eliminating blank/gray viewports on hybrid-GPU laptops while keeping full 144Hz Zero-Copy on supported GPUs.

## What's New in v1.2.1

- **Linux Compatibility (Mint / Debian / Ubuntu 22.04+):** Rebuilt Linux release artifacts on Ubuntu 22.04 (`GLIBC <= 2.35`), added automatic AppArmor `CHROME_DEVEL_SANDBOX` handling, and added automatic Vulkan ICD detection with Compatibility fallback so systems without hardware Vulkan drivers launch cleanly.
- **Windows Taskbar Shortcut & Clean Exit:** Anchored working directory to the install folder at startup, unified `AppUserModelID: "Ixo"` across installer shortcuts and runtime, added single-instance window focus/unminimize when re-launched with no URL, and ensured `iced::exit()` cleanly releases Chromium locks on exit.

## What's New in v1.2.0

**New features**

- **Full Proprietary Media Codecs (Linux, Windows & macOS):** Bundles SHA-256 verified CEF `158.0.7` built with H.264, AAC, and HEVC support (`proprietary_codecs=true`, `ffmpeg_branding="Chrome"`), enabling web video playback, HLS/MSE streams, and messaging media across all 3 platforms.
- **Linux DRM / Widevine CDM Loader (`ixo://settings` → Privacy & Security):** Zero-network startup auto-detection of local Widevine CDM installations plus a 1-click SHA-256 verified installer/updater in Settings for protected streaming media on Linux.
- **Native Linux Wayland Screen Share & Drag-and-Drop:** Built-in `xdg-desktop-portal` ScreenCast monitor/window picker + dynamic PipeWire stream bridge (`getDisplayMedia`), alongside native `wl_data_device` file drag-and-drop with live drop-zone hover previews.
- **144Hz Smooth Mouse-Wheel & 1:1 Touchpad Scrolling:** Frame-rate-independent exponential smooth-scroll engine for discrete mouse wheels, 0ms 1:1 touchpad pixel forwarding, GPU-composited nested scrollers (`--enable-prefer-compositing-to-lcd-text`), and a 24-slot LRU Linux DMA-BUF ring cache.

**Fixes**

- **Async Native File Picker & Site Permissions:** Moved file dialogs off CEF's UI thread and synced Mic, Camera, Notifications, Location, and Clipboard permissions cleanly to Chromium via per-permission CDP updates.
- **Session & Download Persistence:** Atomic `session.json` saves on URL changes and OS window close (`Alt+F4`/close button), plus atomic `downloads.json` saves and startup reconciliation so finished downloads never get stuck at 100% on restart.
- **Web Cursor & Hover Responsiveness:** Wired `DisplayHandler::on_cursor_change` to Iced's mouse interaction and flushed deferred hover coordinates on redraw so pointer/text/grab cursors and hover states react immediately.

## Highlights

- **Pure-Rust GPU UI (`iced 0.14` + `wgpu 27`):** Every piece of browser chrome (tabs, vertical/horizontal/compact/zen sidebar, URL bar, startpage, popovers, settings, onboarding, Command Palette, and Glance) is rendered natively in Rust.
- **Cross-Platform True Zero-Copy GPU Rendering (`on_accelerated_paint`):**
  - **Linux:** Direct Vulkan DMA-BUF import (`ash` + `wgpu-hal` with DRM format modifiers + 24-slot LRU per-tab kernel inode ring cache at ~3–6 µs/frame) and zero-`view()` 144Hz frame pacing.
  - **Windows:** Direct DX12 / DXGI shared texture import (`ID3D12Device::OpenSharedHandle`).
  - **macOS:** Direct Metal `IOSurface` texture import.
  - **Built-in Compatibility Kill-Switch:** Experiencing black screens or driver glitches? Toggle **Switch to Compatibility Mode** in `ixo://settings` → *Memory & Performance* (or set `IXO_ZERO_COPY=0`) to switch back to standard CPU-to-GPU `on_paint` (and OpenGL on Windows to save ~60 MB RAM).
- **Workspaces / Spaces (`Ctrl+1..9`):**
  - 9 lazy Spaces ready out of the box (0 MB RAM until opened) with **Hyprland-style GPU slide transitions**, automatic hibernation of inactive Space tabs, 9 unique Space icons, per-Space accent color / theme / Startpage wallpaper overrides, exact last-Space session restore, a left-click Space info & quick-jump popover, and a right-click **View All Workspaces** manager.
- **Supercharged Command Palette (`Ctrl+K`):**
  - Instant keyboard-first fuzzy search across built-in browser actions, all 9 Spaces, open tabs across Spaces, Web Panels, bookmarks, and history with `↑`/`↓`/`Enter`/`Esc` navigation.
- **Live Memory & Eco Dashboard ("Free RAM Now"):**
  - Click the topbar Eco bolt icon for real-time process-tree RAM telemetry (Linux PSS / Windows Working Set), awake vs. sleeping tab counts, Eco Mode toggle, and a 1-click **"Free RAM Now"** button that hibernates idle tabs & inactive Web Panels, trims allocator heap, and reports reclaimed RAM.
- **Multi-Segment Parallel Downloader:**
  - Pure-Rust IDM-style multi-connection downloader (`up to 8× streams`) with pause/resume, live speed/ETA, per-segment progress bars, and automatic single-stream fallback.
- **Web Panels (Slide-Over Side Apps):**
  - Pin companion web apps to the sidebar with lazy loading, drag-to-resize (up to 75% window width), right-click context menu, and 0 MB sleep.
- **Built-in Reader Mode & Quick Scratchpad:**
  - One-click distraction-free **Reader Mode** in the address bar on article/documentation pages (Dark/Sepia/Light themes, `A-`/`A+` font sizing, Serif/Sans toggle, `Esc` exit).
  - Auto-saved local **Scratchpad** drawer (`scratchpad.md`) with **`+ Clip Page`** and right-click **"Save Selection to Scratchpad"** quote clipping — toggleable from *Customize Sidebar*.
- **Chrome Extensions, Userscripts & Micro-Extensions (`ixo://extensions`):**
  - Install real Manifest V3 Chrome extensions from a Chrome Web Store link or an unpacked folder, run by Chromium's own extension system.
  - Pure-Rust `.user.js` engine with 1-click `.user.js` web auto-install and a curated 0-MB Discover gallery.
- **Glance Mode (`Shift + Click`):**
  - `Shift + Left-Click` any link (or right-click → **Open Link in Glance**) to peek at pages in a frameless, animated floating preview card without cluttering your tab bar, with 1-click **Expand to Tab** (zero reload) or `Esc` to dismiss and free 100% of preview RAM.
- **Aggressive Tab Hibernation & Power Efficiency:**
  - Automatically unloads inactive tabs above the active-tab limit or after an idle timeout, keeping tabs in the strip at **0 MB** until clicked.
  - **Audio Guard** protects tabs actively playing audio; **Never Hibernate Sites** whitelist protects chosen domains.
  - **Unfocused Window Auto-Throttle:** Drops background silent tabs to `20 FPS` when unfocused and restores full display refresh rate (`60–144 Hz`) immediately on focus.
  - **Normal / Eco / Auto-Eco on Battery** modes + automatic Windows EcoQoS efficiency mode.
- **Built-in Content Shield (`adblock-rust`):**
  - Network-layer ad & tracker blocking with per-site toggles and automatic background caching of EasyList & EasyPrivacy filter lists.
- **Encrypted Local Password Vault & Crash-Safe Storage:**
  - Passwords encrypted with **AES-256-GCM** using a master key stored in the native OS Keyring (Linux Secret Service/KWallet, Windows Credential Manager, macOS Keychain) + **Argon2id** Primary Password hashing and CSV import/export.
  - History and bookmarks stored in local **SQLite (WAL mode)** (`ixo.db`); session restore persists Spaces, open tabs, recently closed tabs (`Ctrl+Shift+T`), and window size/maximized state.
- **Flexible Layouts & Native Dark Mode:**
  - **Layouts:** Vertical sidebar, Horizontal top tabs, Compact icon rail, or Hidden (Zen) mode, plus Split View (`Ctrl+Shift+S`), native HTML5 video fullscreen, native overlay scrollbars, and docked resizable DevTools (`F12`).
  - **Native Dark Scheme:** Automatically advertises `prefers-color-scheme: dark` to websites when Ixo is in dark mode.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + K` | Open Command Palette (fuzzy search tabs, Spaces, bookmarks, history & actions) |
| `Ctrl + 1..9` | Switch Workspace / Space (1–9) with auto-hibernate & slide animation |
| `Alt + 1..9` | Switch Tab (1–9) within the active Space |
| `Ctrl + T` / `Ctrl + W` | New Tab / Close Active Tab |
| `Ctrl + Shift + T` | Reopen Last Closed Tab |
| `Shift + Click` | Open link in Glance Mode preview |
| `Ctrl + Shift + S` | Toggle Split View |
| `Ctrl + B` / `Ctrl + Shift + B` | Toggle Sidebar / Toggle Vertical vs. Horizontal Tabs |
| `Ctrl + L` / `Ctrl + F` | Focus Address Bar / Find in Page |
| `Ctrl + J` / `Ctrl + H` / `Ctrl + ,` | Downloads / History / Settings |
| `F12` | Toggle Developer Tools |

---

## Benchmarks

### Linux Head-to-Head (`v1.1.0-beta`, Wayland, Hybrid Intel UHD + RTX 3050 Laptop)
Measured with PSS (Proportional Set Size from `/proc/*/smaps_rollup`) and 10-second CPU averages on the same pages with fresh sessions:

| Scenario | Ixo (`v1.1.0-beta`) | Brave | Firefox |
| :--- | :--- | :--- | :--- |
| **Startpage (Idle)** | **413.7 MB** · 2.5% CPU (Peak 5%) | 583.5 MB · 2.1% CPU (Peak 15%) | 828.1 MB · 9.9% CPU (Peak 14%) |
| **Animated Portfolio Page (Unfocused)** | **541.9 MB** · **74.9% CPU** (Peak 84%) | 647.8 MB · 199.2% CPU (Peak 213%) | 922.9 MB · 126.6% CPU (Peak 147%) |

### Windows Efficiency & Frame-Rate Baseline
Measured on Windows 11 (RTX 3050 Laptop GPU, 1920×1080 @ 144 Hz, CPU seconds per 10s wall time):

| Scenario | Before Paint-Driven / EcoQoS | After |
| :--- | :--- | :--- |
| Video playing, window visible (main thread) | 5.83 s | **1.22 s** |
| Video playing, window minimized (main thread) | 5.36 s | **0.44 s** |
| Video playing, minimized (private working set, all processes) | 460 MB (visible) | **166–185 MB** |
| WebGL Aquarium (`webglsamples.org`) | 65 FPS | **111–160 FPS** |

---

## Honest Notes & Current Limitations

- **Chromium Engine Baseline:** Because Ixo renders webpages with CEF (Chromium 158), a single heavy web app still uses standard Chromium renderer memory. Ixo's RAM advantage comes from its pure-Rust UI, strict renderer caps, `was_hidden` background pausing, and automatic 0 MB tab hibernation across many open tabs.
- **Zero-Copy Driver Sensitivity:** True zero-copy GPU texture sharing depends on OS/GPU drivers (Vulkan DMA-BUF on Linux, DX12 on Windows, Metal on macOS). If a specific GPU driver exhibits flicker or a blank viewport, switch to **Compatibility Mode** in `ixo://settings` (or launch with `IXO_ZERO_COPY=0`).
- **Media Codecs & DRM:** Official release packages ship with a CEF 158 build compiled with `proprietary_codecs=true` and `ffmpeg_branding="Chrome"` (H.264, AAC, HEVC, MP4, HLS/MSE playback work across web video players and messaging apps). DRM-protected streaming (Widevine CDM) is not bundled in the installer due to third-party licensing restrictions.
- **Chrome Extension UI:** Extension toolbar icons and popups are not shown yet, and the Web Store "Add to Chrome" button does not work. Install by pasting the Web Store link in `ixo://extensions`.
- **Unsigned Community Binaries:** Release binaries are not yet signed with paid Windows EV/OV or Apple Developer ID certificates, so Windows SmartScreen or macOS Gatekeeper may show a first-run warning. Every release includes a `SHA256SUMS.txt` checksum file.

---

## Installation

Download the latest release for your OS from [GitHub Releases](https://github.com/ryhndastra/ixo/releases).

### Linux (x86_64)

- **Fedora / RHEL / openSUSE (`.rpm`):**
  ```bash
  sudo dnf install ./ixo-*.rpm
  ```
- **Ubuntu / Debian / Linux Mint (`.deb`):**
  ```bash
  sudo apt install ./ixo_*_amd64.deb
  ```
- **Universal Tarball (`.tar.gz`, no `sudo` required):**
  ```bash
  tar -xzf ixo-*-linux-x86_64.tar.gz
  cd ixo-*-linux-x86_64 && ./install.sh
  ```
- **AppImage (when provided):**
  ```bash
  chmod +x Ixo-*.AppImage && ./Ixo-*.AppImage
  ```

### Windows (64-bit)

- **Setup Wizard (recommended):** Download and run `Ixo-Setup-*-x64.exe`. Displays the MIT License agreement, supports per-user or system-wide install, Start Menu shortcuts, Windows Default Apps (`http`/`https`) registration, and a clean uninstaller.
  - *SmartScreen note:* On unsigned builds, click **More info → Run anyway**.
- **Portable Archive:** Extract `ixo-*-windows-x86_64-portable.zip` and run `ixo.exe` directly.

### macOS

1. Download `Ixo-*-macos-*.dmg`.
2. Open the `.dmg` and drag **Ixo.app** into **Applications**.
3. If Gatekeeper blocks an unsigned build on first launch, right-click **Ixo.app → Open** (or run `xattr -cr /Applications/Ixo.app`).

---

## Building from Source

### Prerequisites

- **Rust** stable toolchain (`rustup`, Rust 1.88+)
- **Linux system libraries:** `libxkbcommon-dev`, `libwayland-dev`, `libvulkan-dev`, `libnss3`, `libnspr4`, `libatk1.0-0`, `libatk-bridge2.0-0`, `libcups2`, `libdrm2`, `libgbm1`, `libasound2`
- **CEF SDK:** Run `python3 scripts/fetch-cef-codecs.py` once to download and verify the SHA-256 pinned CEF 158 SDK with proprietary codecs (H.264/AAC/HEVC) into `.cef-sdk/`, or let `cargo build` auto-download the stock CEF SDK.

### Build & Test

```bash
git clone https://github.com/ryhndastra/ixo.git
cd ixo
python3 scripts/fetch-cef-codecs.py
cargo test --locked
cargo build --release --locked
```

To build clean-room platform installers locally, see [packaging/README.md](packaging/README.md).

---

## Project Layout

```text
src/
├── browser/           # Navigation, Turbo multi-segment downloader, Reader Mode, Scratchpad, Userscripts/MV3
├── config.rs          # TOML configuration & OS-native config paths
├── engine/            # CEF lifecycle, 3-OS zero-copy OSR, process-tree RAM telemetry, direct input & sandbox
├── filter/            # Native adblock-rust Content Shield & EasyList/EasyPrivacy sync
├── storage/           # SQLite (history, bookmarks), AES-256-GCM vault, downloads, session & Spaces
├── tab/               # Tab manager, 9 lazy Spaces, auto-hibernate, audio guard & Glance promotion
└── ui/                # Iced 0.14 UI modules (chrome, startpage, overlays, Command Palette, Eco Dashboard, viewport)
vendor/wgpu-hal/       # Minimal wgpu-hal 27 patch enabling Vulkan DMA-BUF DRM modifiers
vendor/winit/          # Minimal winit 0.30 patch adding native Wayland wl_data_device file drag-and-drop
scripts/               # Cross-platform SHA-256 verified CEF proprietary-codecs SDK fetcher
packaging/             # Clean-room Linux (.rpm/.deb/.tar.gz/.AppImage), Windows (Inno Setup), macOS (.dmg)
```

---

## License

Licensed under the [MIT License](LICENSE).

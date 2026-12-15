# Shoclaw Browser

A native Rust web browser built with **Iced (`wgpu`)** for the desktop chrome and **CEF (Chromium Embedded Framework)** for web rendering — with zero Electron or Node.js runtime overhead.

> **Status:** `v1.0.0-beta` — Active development across Linux, Windows, and macOS.

---

## What Shoclaw Does

- **Native Rust UI (`iced` + `wgpu`):** All browser chrome (tabs, sidebar, URL bar, popovers, startpage, settings, onboarding) is rendered natively in Rust rather than in a second Chromium/Electron instance.
- **Tab Hibernation & Memory Controls:**
  - Automatically unloads inactive tabs above the active-tab limit or after an idle timeout, keeping tabs open in the strip and reloading on click.
  - **Audio Guard** prevents hibernating tabs that are actively playing audio.
  - **Never Hibernate Sites** whitelist lets you protect sites like `web.whatsapp.com` or `discord.com` from automatic hibernation.
  - **Normal / Eco / Auto-Eco on Battery** modes adjust frame-rate caps (matching monitor refresh rate on AC, capping at 60Hz on Eco/battery), hover previews, and active tab slots.
- **Built-in Content Shield (`adblock-rust`):**
  - Network-layer ad & tracker blocking powered by Brave's Rust `adblock` engine with per-site toggles and automatic background caching of EasyList & EasyPrivacy filter lists.
- **Encrypted Local Password Vault:**
  - Credentials are encrypted with **AES-256-GCM** using a master key stored in the native OS Keyring (Linux Secret Service/KWallet, Windows Credential Manager, macOS Keychain), with **Argon2id** hashing for Primary Password protection and CSV import/export.
- **Crash-Safe Local Storage:**
  - History and bookmarks are stored in a local **SQLite (WAL mode)** database (`shoclaw.db`) with automatic one-time migration from legacy JSON files.
- **Flexible Workspace UI:**
  - **Layouts:** Vertical sidebar, Horizontal top tabs, Compact icon rail, or Hidden (Zen) mode.
  - **Themes & Customization:** System / Light / Dark UI & webpage color scheme, custom accent colors, startpage wallpapers, tab groups/containers, split-pane view, and docked/resizable DevTools.
  - **First-Run Onboarding:** Lightweight native welcome flow shown once on fresh installs (`0` Chromium tabs spawned until completed).

---

## Our Focus

Shoclaw aims to be a full Chromium-compatible browser that stays quiet when you are not looking at it. In order of priority:

1. **Low idle cost:** no CPU, GPU or power spent on pages and windows you cannot see.
2. **Responsiveness when it matters:** full display refresh rate for games and animations, and no extra work for static pages.
3. **Privacy by default:** built-in blocking and a local-only encrypted vault, with no account and no sync service.
4. **Cross-platform parity:** the same behavior on Linux, Windows and macOS wherever the OS allows it.

## Why Shoclaw

- **Paint-driven rendering:** the native UI redraws only when Chromium actually produces a new frame, instead of polling at the monitor rate. A static page costs almost nothing, and a 30 FPS video redraws at 30 FPS.
- **Real background pausing:** minimizing the window hides the active tab from Chromium (`document.visibilityState` becomes `hidden`), so painting stops while audio keeps playing.
- **Automatic efficiency mode (Windows):** when the window is minimized, or unfocused for 30 seconds, Shoclaw applies EcoQoS and idle priority to itself and every CEF child process and trims their working sets. Normal priority returns on restore or focus. macOS App Nap covers the same case natively.
- **Display-matched frame rate:** the web frame rate follows the monitor refresh rate (60-144 Hz) on Linux and Windows, so WebGL games are not capped at 60 FPS. Eco mode and battery mode still cap at 60.
- **YouTube ad stripping:** with the shield on, a document-start script removes ad placements from YouTube player data, on top of network-level blocking.
- **Game-ready input:** key events carry the native per-OS key code, so `KeyboardEvent.code` (WASD, arrows) works in browser games.
- **Permission prompts that work:** camera, microphone, geolocation, clipboard and notification requests go through a per-site prompt and are remembered per site.

## Benchmarks

Measured on `v1.0.0-beta.3` release builds with a fresh profile. Test machine: Windows 11, NVIDIA GeForce RTX 3050 Laptop GPU, 1920x1080 at 144 Hz, `gl` UI backend. CPU figures are CPU seconds used per 10 seconds of wall time, so `10 s` equals one full core.

| Scenario | Before | After |
|---|---|---|
| YouTube playing, window visible: browser main thread | 5.83 s | 1.22 s |
| YouTube playing, window minimized: browser main thread | 5.36 s | 0.44 s |
| YouTube playing, minimized: private working set, all processes | 460 MB (visible) | 166-185 MB |
| WebGL Aquarium (`webglsamples.org`): page frame rate | 65 FPS | 111-160 FPS |
| YouTube player response: ad placement fields | present | removed |

Notes:

- "Before" is the previous `v1.0.0-beta.3` build without paint-driven redraw, minimize detection and efficiency mode. "After" is the current `main`.
- Video playback was verified to continue while minimized (`currentTime` kept advancing).
- At 144 FPS a WebGL game uses more CPU than at 60 FPS, because each frame is still copied from the GPU to the CPU and back (see the zero-copy limitation below).
- These numbers come from one machine and are not a comparison with other browsers.

---

## Honest Notes & Current Limitations

- **Chromium Engine Baseline:** Because Shoclaw renders webpages using CEF (Chromium 158), active webpages still use standard Chromium renderer memory. Shoclaw lowers total RAM compared to running many live tabs by using a native Rust UI, strict renderer caps, `was_hidden` background pausing, and automatic tab hibernation — not by replacing Blink/V8.
- **Zero-Copy GPU Textures (`on_accelerated_paint`):** Shoclaw currently uses 2D partial dirty-rect GPU uploads (`on_paint` → `wgpu`), which works reliably across Linux, Windows, and macOS. True zero-copy DMA-BUF / DXGI / IOSurface texture import is planned for `v1.1.0` alongside an upgrade from `iced 0.13` (`wgpu 0.19`) to `iced 0.14+`.
- **Platform Gaps:** Automatic efficiency mode is Windows-only, and refresh rate detection is not implemented on macOS yet (macOS stays at 60 FPS).
- **Unsigned Beta Binaries:** Pre-release builds are not yet signed with paid Windows EV/OV or Apple Developer ID certificates, so Windows SmartScreen or macOS Gatekeeper may show a first-run warning. Every release includes a `SHA256SUMS.txt` checksum file for verification.

---

## Installation

Download the latest release for your OS from [GitHub Releases](https://github.com/ryhndastra/shoclaw/releases).

### Linux (x86_64)

- **Fedora / RHEL / openSUSE (`.rpm`):**
  ```bash
  sudo dnf install ./shoclaw-*.rpm
  ```
- **Ubuntu / Debian / Linux Mint (`.deb`):**
  ```bash
  sudo apt install ./shoclaw_*_amd64.deb
  ```
- **Universal Tarball (`.tar.gz`, no `sudo` required):**
  ```bash
  tar -xzf shoclaw-*-linux-x86_64.tar.gz
  cd shoclaw-*-linux-x86_64 && ./install.sh
  ```
- **AppImage (when provided):**
  ```bash
  chmod +x Shoclaw-*.AppImage && ./Shoclaw-*.AppImage
  ```

### Windows (64-bit)

- **Setup Wizard (recommended):** Download and run `Shoclaw-Setup-*-x64.exe`. Supports per-user or system-wide install, Start Menu shortcuts, Windows Default Apps (`http`/`https`) registration, and a clean uninstaller.
  - *SmartScreen note:* If Windows SmartScreen warns on unsigned beta builds, click **More info → Run anyway**.
- **Portable Archive:** Extract `shoclaw-*-windows-x86_64-portable.zip` and run `shoclaw.exe` directly without modifying the registry.

### macOS

1. Download `Shoclaw-*-macos-*.dmg`.
2. Open the `.dmg` and drag **Shoclaw.app** into **Applications**.
3. If Gatekeeper blocks an unsigned beta build on first launch, right-click **Shoclaw.app → Open** (or run `xattr -cr /Applications/Shoclaw.app`).

---

## Building from Source

### Prerequisites

- **Rust** stable toolchain (`rustup`)
- **Linux system libraries:** `libxkbcommon-dev`, `libwayland-dev`, `libvulkan-dev`, `libnss3`, `libnspr4`, `libatk1.0-0`, `libatk-bridge2.0-0`, `libcups2`, `libdrm2`, `libgbm1`, `libasound2`
- **CEF SDK:** Automatically downloaded on build or pointed to via `CEF_PATH` (e.g. `~/.local/share/cef`)

### Build & Test

```bash
git clone https://github.com/ryhndastra/shoclaw.git
cd shoclaw
cargo test
cargo build --release
```

To build clean-room platform installers locally, see [packaging/README.md](packaging/README.md).

---

## Project Layout

```text
src/
├── config.rs          # TOML configuration & OS-native config paths
├── engine/            # CEF lifecycle, OSR rendering, sandbox & input forwarding
├── filter/            # Native adblock-rust Content Shield & EasyList/EasyPrivacy sync
├── storage/           # SQLite (history, bookmarks), AES-256-GCM vault, downloads, session
├── tab/               # Tab manager, groups, LRU hibernation, audio guard & whitelist
└── ui/                # Iced UI modules (chrome, startpage, overlays, settings, onboarding, viewport)
packaging/             # Clean-room Linux (.rpm/.deb/.tar.gz/.AppImage), Windows (Inno Setup), macOS (.dmg)
```

---

## License

Licensed under the [MIT License](LICENSE).

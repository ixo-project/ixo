<p align="center">
  <a href="docs/media/ixo-launch-film.mp4"><img src="docs/media/banner.gif" alt="Ixo Browser. Your browser should feel light. Meet Ixo: Chromium inside, pure Rust outside." width="800" /></a>
</p>

<p align="center">
  An ultra-lightweight, cross-platform, GPU-accelerated native Rust web browser built with <strong>Iced 0.14 (<code>wgpu 27</code>)</strong> and <strong>CEF (Chromium Embedded Framework)</strong> — zero Electron, zero Node.js runtime overhead.
</p>

<p align="center">
  <strong>Status:</strong> <code>v1.8.18</code> (Stable) · Linux · Windows · macOS · <a href="LICENSE">MIT License</a> · <a href="docs/media/ixo-launch-film.mp4">Watch the launch film (41 s, 1080p60)</a>
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img alt="Rust 2021" src="https://img.shields.io/badge/Rust-2021_edition-CE422B?logo=rust&logoColor=white" /></a>
  <a href="https://iced.rs/"><img alt="iced 0.14" src="https://img.shields.io/badge/iced-0.14-3645FF" /></a>
  <a href="https://wgpu.rs/"><img alt="wgpu 27" src="https://img.shields.io/badge/wgpu-27-005A9C?logo=webgpu&logoColor=white" /></a>
  <a href="https://bitbucket.org/chromiumembedded/cef"><img alt="Chromium CEF 158" src="https://img.shields.io/badge/Chromium-CEF_158-4285F4?logo=googlechrome&logoColor=white" /></a>
  <a href="https://github.com/brave/adblock-rust"><img alt="adblock-rust 0.13" src="https://img.shields.io/badge/adblock--rust-0.13-FB542B?logo=brave&logoColor=white" /></a>
  <a href="https://www.sqlite.org/"><img alt="SQLite" src="https://img.shields.io/badge/SQLite-bundled-003B57?logo=sqlite&logoColor=white" /></a>
</p>

<p align="center">
  <img alt="Platform Windows" src="https://img.shields.io/badge/Platform-Windows_x64-0078D4" />
  <img alt="Platform macOS" src="https://img.shields.io/badge/Platform-macOS_Apple_Silicon-000000?logo=apple&logoColor=white" />
  <img alt="Platform Linux" src="https://img.shields.io/badge/Platform-Linux_x86__64-FCC624?logo=linux&logoColor=black" />
  <a href="https://github.com/ixo-project/ixo/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/ixo-project/ixo?label=Release&color=2EA44F" /></a>
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/License-MIT-blue" /></a>
</p>

---

## What's New in v1.8.18

- **Fixed YouTube `282054944` Playback Error (All OSes):** Preserved YouTube's `trackingParam`-checked response fields while keeping ad stripping active, evaded `yCX()`/`fUS()` honeypots, and added `200 OK` stealth surrogates for `google.*/pagead/*` beacons on YouTube.
- **Fixed Dead F12 DevTools:** Prevented the Service Worker notification interceptor from detaching DevTools/page CDP sessions on the shared `--remote-debugging-pipe` and added synchronous child-session routing.
- **Fixed Web File Pickers:** Disabled Chromium 158's CEF-OSR false-positive `kFileChooserMinWindowSize` suppression and implemented `root_screen_rect()` so WhatsApp attachments, GitHub avatar uploads, and `<input type="file">` dialogs open again.
- **Password Vault Autofill Suggestions:** Focusing a login field now opens a native dropdown of matching saved logins (exact origin, `www.` equivalents, legacy entries, HTTPS-only guard).
- **Bottom-Left Link Hover URL Preview:** Hovering links now shows the destination URL in the bottom-left corner (auto-flipping bottom-right when covered by the cursor).
- **Complete Partitioned Cookie Clearing:** `Clear cookies & site data` now wipes domain and CHIPS partitioned cookies alongside origin storage.

<details>
<summary>Previous releases (v1.8.17 – v1.3.5)</summary>

- **v1.8.17:** Routed CDP `Storage.clearDataForOrigin` onto a matched `page` session, added `storage_buckets`, logged any errors, and triggered `reload_ignore_cache()`.

- **v1.8.16:** Initial full per-origin `Clear cookies & site data` via CDP `Storage.clearDataForOrigin`.

- **v1.8.15:** F12 DevTools target discovery & Network child-session routing fix, automatic CEF cache & Service Worker self-healing, live Shield renderer IPC, native load-error/crash screen, and Linux D-Bus notification rewrite.

- **v1.8.14:** Native PWA Install & Standalone App Windows (`ixo --app=<url>`), Wayland unified `wl_data_device` copy/paste fix, and browser-level CDP Service Worker notification interception.

- **v1.8.13:** YouTube blank homepage / false offline / frozen progress bar / playback error hotfix, native Linux notification PNG icon & DM/group message formatting, and Stage-1 freeze race fixes.

- **v1.8.12:** Core memory diet (~90–110 MB saved), Linux renderer `malloc_trim(0)` eliminating multi-video YouTube `1.7 GB+` glibc arena bloat, native Task Manager PID attribution, YouTube anti-adblock stealth, fullscreen hover tooltip fix, and deep lifecycle leak fixes.

- **v1.8.11:** Memory management audit & runaway renderer fixes (scaled `--renderer-process-limit`, tighter V8/GPU/hidden-FPS caps, two-tier auto-reclaim, Stage-1 Freeze retry, and opt-in `IXO_ENABLE_VAAPI=1`).

- **v1.8.10:** Freeze Only Mode (`1h Auto-Sleep`) toggle in the Eco Popover and Settings with instant multi-window sync.

- **v1.8.9:** Single-process Multi-Window (`Ctrl+N`), zero-reload 75s native tab Freeze, HTML `<select>` dropdown popup rendering fix, Linux Wayland/X11 copy-paste fix, and 27 zero-UX-loss RAM, VRAM & CPU optimizations.

- **v1.8.2:** Editable Save Password form with `Show / Hide` reveal toggle, 54 distinct SVG file-type icons in Downloads, and Linux MPRIS media artwork fallback.

- **v1.8.1:** Arch Linux (AUR) live upgrade detection & native **`Restart now / Later`** popup after `paru` / `yay` / `pacman` upgrades while Ixo is open.

- **v1.8.0:** Hybrid Sidebar & Topbar (`Tools` popup), zero-bloat `yt-dlp` Video Downloader with 1-click setup, true floating Sign-In / OAuth popups, plus fixes for ghost `download.bin`, Save Password prompts, and BMP `.ico` / Startpage favicons.

- **v1.7.3:** Smarter tab sleep (idle time starts when leaving a tab; pinned, audio, kept-awake, and never-hibernate tabs no longer consume `max_active_tabs` slots; split view never sleeps; limit changes apply immediately).
- **v1.7.2:** Native Linux Wayland 120–144Hz detection (`hyprctl`, `wlr-randr`, `kscreen-doctor`) and clearer danger-red Settings error toasts.
- **v1.7.1:** Reliable Ixo Turbo Downloader by default (real browser cookies including `HttpOnly`, `512 KB` threshold), concurrent download stability, universal Pause/Resume & Cancel, and transient Linux notifications.
- **v1.7.0:** Opt-in Ixo AI Side Panel (BYOK & Local Ollama, 0 MB idle RAM), SQLite Reminders Drawer (Google Calendar PKCE sync, `ntfy.sh`, `.ics`), Smart Hibernation with fading `★` indicator, silent Windows updates, and Linux Wayland copy-button bridge.
- **v1.6.0:** Private / Incognito windows (`Ctrl+Shift+N`) with dedicated wallpaper, 1-click bookmark import, per-site zoom memory, and Scroll & Trackpad Speed slider (`0.5×–2.0×`) + Wayland smoothstep scrolling.
- **v1.5.0 – v1.5.3:** Download flight animation, Chrome Web Store `Add to Ixo`, ~15 MB delta `.ixopack` updates on Program Files & `.rpm`, honest Linux Task Manager memory, YouTube ad-slot backfill, and Windows maximize/restore + Linux zram fixes.
- **v1.4.0 – v1.4.2:** Direct-typing low-latency input, ~15 MB `.ixopack` delta updates, trackpad swipe navigation, Chrome Web Store extension installer, Google Sign-In & OAuth popup fixes, and zero Google Safe Browsing / favicon pings.
- **v1.3.5 – v1.3.6:** On-device phishing/malware site warnings, local antivirus download scanning (Defender / ClamAV / Gatekeeper), private DevTools pipe, Ed25519 signed updates, MPRIS identity, and DRM site handoff.

</details>

> See [CHANGELOG.md](CHANGELOG.md) and [GitHub Releases](https://github.com/ixo-project/ixo/releases) for full version-by-version notes.

## Demo

<p align="center">
  <a href="docs/media/ixo-demo.mp4"><img src="docs/media/demo-preview.gif" alt="Ixo walkthrough: setup, start page, Memory and Eco, privacy settings, a dangerous download warning and the update prompt" width="720" /></a>
  <br />
  <sub><a href="docs/media/ixo-demo.mp4">Watch the full walkthrough (55 s)</a>: first-start setup, the start page, Memory &amp; Eco, Privacy &amp; Security, a program disguised as a PDF being flagged, and the update prompt. Recorded in Ixo on Linux.</sub>
</p>

## How it works

<p align="center">
  <img src="docs/images/how-it-works.png" alt="How Ixo works: websites pass through the privacy layer into the Chromium engine, which paints pages straight into the native Rust interface" width="900" />
</p>

Web pages run in Chromium (CEF 158) in its own processes. Ixo's interface is a separate native Rust app that shows those pages without copying frames through the CPU.

```mermaid
flowchart LR
    Web["Websites"] --> Shield["Privacy layer<br/>adblock-rust Shield, local phishing/malware lists, DoH"]
    Shield --> CEF["Chromium engine<br/>CEF 158, off-screen rendering"]
    CEF -- "shared GPU texture<br/>(DMA-BUF / DX12 / IOSurface)" --> UI["Ixo interface<br/>Rust, iced 0.14 + wgpu 27"]
    Web -- "finished downloads" --> Scan["Download check<br/>disguised files, Defender / ClamAV, optional VirusTotal"]
    CEF <--> Pipe["Private DevTools pipe"]
    UI -.-> Pipe
    UI --> Data["Your data<br/>SQLite history & bookmarks, AES-256-GCM vault, signed updates"]
```

## Highlights

<p align="center">
  <img src="docs/images/hero.png" alt="Ixo: light, private, native" width="900" />
</p>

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
- **Live Memory, Eco Dashboard & Task Manager (`Shift+Esc`):**
  - Click the topbar Eco bolt icon for real-time process-tree RAM telemetry (Linux PSS / Windows Working Set / macOS RSS), awake vs. sleeping tab counts, Eco Mode toggle, 1-click **"Free RAM Now"**, and the centered **Ixo Task Manager** showing every real OS process (PID, CPU%, RAM) and expandable tab subframes/workers with right-click termination & hibernation controls.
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
| `Shift + Esc` | Open Ixo Task Manager (real OS processes, CPU%, RAM & tab subframes/workers) |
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

## Ixo compared

<p align="center">
  <img src="docs/images/compared.png" alt="Ixo compared with Chrome, Brave and Edge" width="900" />
</p>

| | Ixo | Chrome | Brave | Edge |
|---|---|---|---|---|
| **Open source** | Yes (MIT) | No, built on open-source Chromium | Yes (MPL 2.0) | No |
| **Engine** | Chromium (CEF 158) | Chromium | Chromium | Chromium |
| **Interface** | Native Rust (`iced` + `wgpu`) | Chromium's own UI | Chromium's own UI | Chromium's own UI |
| **Ad and tracker blocking** | Built in: adblock-rust Shield with EasyList and EasyPrivacy | Only ads on sites that fail the Better Ads Standards | Built in: Brave Shields | Tracking prevention, no ad blocker |
| **Phishing and malware warnings** | Public lists checked on your device | Google Safe Browsing | Google Safe Browsing through a Brave proxy | Microsoft Defender SmartScreen |
| **Download check** | Disguised-file check plus Windows Defender or ClamAV, optional VirusTotal | Google Safe Browsing | Google Safe Browsing | Microsoft Defender SmartScreen |
| **Platforms** | Windows, macOS (Apple Silicon), Linux | Windows, macOS, Linux, ChromeOS, Android, iOS | Windows, macOS, Linux, Android, iOS | Windows, macOS, Linux, Android, iOS |
| **Price** | Free | Free | Free | Free |

<sub>Details for other browsers as of December 2026.</sub>

---

## Installation

Install via your OS package manager or download installers directly from [GitHub Releases](https://github.com/ixo-project/ixo/releases). See [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md) for full repository details.

### Linux (x86_64)

- **Debian / Ubuntu / Linux Mint (APT repository):**
  ```bash
  echo "deb [arch=amd64 trusted=yes] https://github.com/ixo-project/ixo/releases/latest/download/ ./" | sudo tee /etc/apt/sources.list.d/ixo.list
  sudo apt update && sudo apt install ixo
  ```
- **Fedora / RHEL / openSUSE (DNF repository):**
  ```bash
  sudo curl -fsSL https://ixo-project.github.io/ixo/rpm/ixo.repo -o /etc/yum.repos.d/ixo.repo
  sudo dnf install ixo
  ```
- **Arch Linux (AUR — `ixo-bin`):**
  ```bash
  yay -S ixo-bin
  ```
- **Nix / NixOS (Flake):**
  ```bash
  nix run github:ixo-project/ixo
  # or install permanently:
  nix profile install github:ixo-project/ixo
  ```
- **Manual `.deb` / `.rpm` / Universal `.tar.gz` (no `sudo` required):**
  ```bash
  # .deb:  sudo apt install ./ixo_*_amd64.deb
  # .rpm:  sudo dnf install ./ixo-*.rpm
  # .tar.gz:
  tar -xzf ixo-*-linux-x86_64.tar.gz && cd ixo-*-linux-x86_64 && ./install.sh
  ```

### Windows (64-bit)

- **Scoop:**
  ```powershell
  scoop bucket add ixo https://github.com/ixo-project/ixo.git
  scoop install ixo/ixo
  ```
- **WinGet** *(once initial `microsoft/winget-pkgs` PR is merged)*:
  ```powershell
  winget install Ixo.Browser
  ```
- **Setup Wizard (recommended direct download):** Run `Ixo-Setup-*-x64.exe` (supports per-user or system-wide install, Windows Default Apps registration, and built-in auto-updates).
  - *SmartScreen note:* On unsigned builds, click **More info → Run anyway**.
- **Portable Archive:** Extract `ixo-*-windows-x86_64-portable.zip` and run `ixo.exe`.

### macOS (Apple Silicon)

- **Homebrew Cask:**
  ```bash
  brew tap ixo-project/ixo https://github.com/ixo-project/ixo.git
  brew install --cask --no-quarantine ixo-project/ixo/ixo
  ```
- **Direct `.dmg`:** Download `Ixo-*-macos-arm64.dmg`, drag **Ixo.app** into **Applications**, and on first launch of an unsigned build right-click **Ixo.app → Open** (or run `xattr -cr /Applications/Ixo.app`).

---

## Building from Source

### Prerequisites

- **Rust** stable toolchain (`rustup`, Rust 1.88+)
- **Linux system libraries:** `libxkbcommon-dev`, `libwayland-dev`, `libvulkan-dev`, `libnss3`, `libnspr4`, `libatk1.0-0`, `libatk-bridge2.0-0`, `libcups2`, `libdrm2`, `libgbm1`, `libasound2`
- **CEF SDK:** Run `python3 scripts/fetch-cef-codecs.py` once to download and verify the SHA-256 pinned CEF 158 SDK with proprietary codecs (H.264/AAC/HEVC) into `.cef-sdk/`, or let `cargo build` auto-download the stock CEF SDK.

### Build & Test

```bash
git clone https://github.com/ixo-project/ixo.git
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

## Contributing

Bug reports and pull requests are welcome.

1. Fork the repository and create a branch from `main`.
2. Fetch the CEF SDK once: `python3 scripts/fetch-cef-codecs.py`.
3. Make your change, then run `cargo test --locked` and `cargo build --release --locked`.
4. Open a pull request to `main`. CI builds and smoke-tests Ixo on Windows, macOS and Linux.

For bugs, open an [issue](https://github.com/ixo-project/ixo/issues) with your OS, Ixo version and steps to reproduce.

---

## License

Licensed under the [MIT License](LICENSE).

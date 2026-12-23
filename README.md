<p align="center">
  <a href="docs/media/ixo-launch-film.mp4"><img src="docs/media/banner.gif" alt="Ixo Browser. Your browser should feel light. Meet Ixo: Chromium inside, pure Rust outside." width="800" /></a>
</p>

<p align="center">
  An ultra-lightweight, cross-platform, GPU-accelerated native Rust web browser built with <strong>Iced 0.14 (<code>wgpu 27</code>)</strong> and <strong>CEF (Chromium Embedded Framework)</strong> — zero Electron, zero Node.js runtime overhead.
</p>

<p align="center">
  <strong>Status:</strong> <code>v1.7.3</code> (Stable) · Linux · Windows · macOS · <a href="LICENSE">MIT License</a> · <a href="docs/media/ixo-launch-film.mp4">Watch the launch film (41 s, 1080p60)</a>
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

## What's New in v1.7.3

- **Smarter Sleeping Tabs:** A tab's idle time now starts when you leave it, so the tab you were just reading no longer falls asleep first.
- **Fairer Max Active Tabs:** Pinned, playing, kept-awake and never-hibernate tabs (such as WhatsApp) no longer use up slots of the limit, split view is never put to sleep, and lowering the limit applies right away.

## What's New in v1.7.2

- **Native Wayland High-Refresh Detection (120–144Hz):** Queries `hyprctl`, `wlr-randr`, and `kscreen-doctor` before falling back to `xrandr` so pure Wayland setups (Hyprland, Sway, KDE Wayland) run at native 144Hz instead of 60Hz.
- **Clearer Settings Error Toasts:** Error notifications in `ixo://settings` now use danger red styling with clean multi-line corners instead of inheriting the theme accent color.

## What's New in v1.7.1

- **Reliable Ixo Turbo Downloader by Default:** Forwards real browser cookies (including `HttpOnly`) into Turbo probes & workers, lowers the Turbo threshold to `512 KB`, and adds `Accept-Ranges` + `HEAD` fallback probing.
- **Concurrent Downloads & Universal Pause/Cancel:** Eliminates 2-file download stalls (session-unique IDs, `TID_UI` callback dispatch, concurrent segment throttling), adds Pause (`||`) / Resume (`▶`) to all downloads (Turbo + native CEF + Retry), and fixes Cancel on stalled/paused downloads.
- **Linux Taskbar Badge Fix:** Marks `notify-send` toasts transient so KDE Plasma / GNOME no longer leave a stuck `1` badge on the taskbar icon after reading messages.

## What's New in v1.7.0

- **Ixo AI Side Panel (BYOK / Local Ollama):** Strictly opt-in native AI sidebar (0 MB idle RAM) supporting Gemini free tier, Local Ollama, Groq, OpenRouter, OpenAI, and DeepSeek with encrypted vault keys, multi-tab context, quick skills (`/tldr`, `/explain`, `/email`, `/translate`), right-click selection actions, and beginner 3-step setup guides.
- **Local Reminders Drawer & Phone Sync:** Dedicated `Bell` drawer backed by SQLite with OS desktop notifications, startup Missed Reminders, optional 1-click Google Calendar Auto-Sync (OAuth 2.0 PKCE), `ntfy.sh` phone push, and `.ics` export.
- **Smart Hibernation & Fading Star (`★`):** Protects active form/typing tabs (30-min grace, max 2 auto-tabs) while keeping `max_active_tabs = 3` and RAM identical, plus right-click `Keep Awake (Until Closed)`, `Never Hibernate <domain>`, and live hover sleep countdowns.
- **Silent Windows Auto-Updates & Polish:** Zero-popup `/VERYSILENT` Windows in-app updates, stale updater cache recovery, reliable Windows external-link IPC & session restore, Linux Wayland/X11 web Copy button bridge, and phantom tab hover / resize edge fixes.

## What's New in v1.6.0

- **Private / Incognito Window (`Ctrl+Shift+N`):** Isolated in-memory private window with zero writes to history, session, closed tabs, downloads, or passwords, a subtle `Private` badge, and a clean dedicated Incognito Startpage with its own private-only wallpaper.
- **1-Click Bookmark Import:** Auto-detects Chrome, Chromium, Brave, Edge, Vivaldi, Firefox, Zen, and LibreWolf profiles on demand (plus Netscape HTML files) in `Settings → Home & Startup` with automatic deduplication.
- **Per-Site Zoom Memory:** Automatically saves and restores zoom levels per website across tab switches, reloads, and restarts.
- **Scroll & Trackpad Speed Slider (`0.5×`–`2.0×`) & Smooth Wayland Scrolling:** Live scroll sensitivity tuning in `Settings → Tabs & Browsing`, plus responsive Linux Wayland trackpad scrolling across both webpages and native Iced pages.

## What's New in v1.5.3

- **Ixo Always Opens Its Window on Windows:** If Ixo was closed while maximized, it could start with no window at all and keep running in the background. The window now opens at its normal size and is maximized right after it appears.
- **Snappier Ixo on Linux with zram:** Ixo moves its memory to swap only while it is in the background, so it no longer feels slow right after startup on Fedora and other systems that use zram.
- **Small Updates for the .rpm:** Ixo installed from the .rpm (Fedora) now gets the ~17 MB update with one administrator prompt instead of the full 171 MB package.

## What's New in v1.5.2

- **YouTube Homepage Ad-Slot Backfill:** Blocked feed ads are stripped in JSON before layout runs, and removed slots above shelves like Shorts are backfilled with real videos so rows stay full without loosening ad blocking.
- **Startpage Startup Trim & Linux zram Reclaim:** Trims idle working sets ~2 seconds after opening on the Startpage (skipped when restoring websites) and safely reclaims cold memory on Linux zram/swap.
- **Extra Minimize-Restore Guard & Quiet Wayland Logs:** Hardens `0×0` viewport guards on restore-from-minimize and silences the Linux Wayland+Vulkan startup error.

## What's New in v1.5.1

- **Small Updates in Program Files:** Ixo installed for all users (in `C:\Program Files\Ixo`) downloaded the full 145 MB installer for every update. It now downloads the ~15 MB update and asks Windows once for administrator rights to install it, the same prompt the installer shows.
- **Restore After Minimize:** On Windows, the page no longer sits squeezed in a corner after Ixo is minimized and opened again.

## What's New in v1.5.0

- **See Your Download Start:** When a download starts, the file's icon (with its type, such as PDF) pops up in the middle of the page, arcs over to the download button and turns into the progress ring, so it is clear the file is downloading.
- **Add to Chrome Works in Ixo:** The Chrome Web Store's own `Add to Chrome` button closed Ixo on Linux. It now installs the extension through Ixo, the same way the `Add to Ixo` toolbar button does.
- **Less Memory:** The camera and screen-capture service closes when no tab has used the camera, microphone or screen sharing for a minute, and Ixo's interface uses 24 to 32 MB less memory on computers with integrated or software graphics.
- **Honest Memory on Linux:** Ixo's Task Manager on Linux no longer counts shared program files as memory, so its numbers match Windows and Chrome (Ixo Core about half of what 1.4.2 showed).

## What's New in v1.4.2

- **No More Typing Lag:** Typing in pages such as WhatsApp Web goes straight to the page instead of through Ixo's interface first, so letters appear without a delay, also on slower laptops.
- **Ixo Always Opens:** A leftover from an Ixo that was closed by force (for example during an update) could make every new start close at once without a window. A new start now only hands over to a running Ixo that answers, and otherwise opens normally.
- **Easier to Diagnose:** Ixo writes `ixo.log` and `chromium.log` in its data folder (`%LOCALAPPDATA%\ixo` on Windows), recording how far a start got and why Ixo closed, and shows a message instead of vanishing when it cannot start.
- **Arch Linux (AUR):** Installs from the AUR no longer download the `.rpm`; Ixo shows the new version with the command to update it through your AUR helper.

## What's New in v1.4.1

- **Google Sign-In Works Again:** Google refused to sign in with "This browser or app may not be secure" because Chromium marked Ixo as a browser under automation (`navigator.webdriver` was true since 1.3.5). Ixo now reports itself like any normal browser.
- **Sign-In Popups Stay Connected:** Popups opened by a page (Google Colab's `auth.authenticate_user()`, "Sign in with Google/GitHub/Microsoft") keep their link to the page that opened them and close themselves when done, so the page gets the result.
- **Ixo as Publisher:** `ixo.exe` and the Setup program carry version details with Ixo as the company, and the installer is ready to be code-signed in CI.

## What's New in v1.4.0

- **Updates You Can See:** When a new version is found, Ixo shows a prompt with the version, its What's New notes and `Update now` / `Later` (Later hides it until the next start). The startup check retries after 30 seconds, 2 minutes and 5 minutes when the network is not ready yet (previously one failed check waited 15 minutes). A background download shows its progress in the toolbar (`Updating 42%`) and continues where it stopped if Ixo was closed or the connection dropped. Release builds now put the What's New notes into `latest.json`.
- **Much Smaller Updates:** Windows (installer and portable) and Linux `.tar.gz` installs download a ~15 MB `.ixopack` with only Ixo's own files when every Chromium/CEF file already matches the release's per-file SHA-256 list, instead of the 151–214 MB full package. Files are unpacked and verified in a staging folder and swapped after Ixo exits, with backups and rollback; anything unusual falls back to the full package. `.deb`/`.rpm`, AppImage and macOS keep full updates.
- **Trackpad Swipe Navigation:** Two-finger swipe right goes Back and swipe left goes Forward, with an arrow at the page edge. It only navigates when nothing under the pointer can scroll further that way, so wide tables, carousels and sideways-scrolling pages keep working. Pinch zoom and mouse wheel notches are ignored.
- **Find and Add Chrome Extensions:** The Extensions page lists popular Chrome Web Store extensions with one-click `Add` and a search box, `Search Chrome Web Store` opens the store, and an `Add to Ixo` button appears on any extension's store page. `Open` shows an extension's popup or options page in a tab. Web Store packages are checked against the extension's own signature before they are installed.
- **Load Unpacked No Longer Freezes Ixo:** The folder picker for `Load Unpacked (MV3)` and the other file pickers now open without freezing the window, and `manifest.json` is found one folder down.
- **Nothing Sent to Google:** Chromium's built-in Google Safe Browsing is switched off in the profile (it reported finished downloads to `sb-ssl.google.com`), and the favicon fallback through `www.google.com/s2/favicons` is removed. Ixo's on-device site lists and local download check stay on.

## What's New in v1.3.6

- **Malware Check Without an API Key:** Finished downloads are checked on-device. Ixo flags programs disguised as documents or photos (double extensions like `foto.jpg.apk`, a `.pdf`/`.jpg` whose bytes are a Windows program or Android app, right-to-left filename tricks) and asks the installed antivirus for a verdict: Microsoft Defender (`MpCmdRun.exe`) on Windows, ClamAV (`clamdscan`, or `clamscan` for files that can carry code) on Linux. macOS files get the quarantine flag so Gatekeeper/XProtect check them on first open. Nothing leaves the machine; the VirusTotal key is optional.

## What's New in v1.3.5

- **Dangerous Site Warnings:** Phishing and malware sites from the Phishing URL Blocklist and URLhaus (the lists uBlock Origin offers) are stopped before they load, with a `Visit anyway` option. Matching happens on-device; no URL is sent anywhere.
- **Malware Check for Downloads:** Finished downloads are hashed in the background. Program files (`.exe`, `.apk`, `.bat`, ...) get a caution label, and with your own VirusTotal API key (Settings > Privacy > Download Protection) the SHA-256 is looked up on VirusTotal and dangerous files open a warning with the threat name and a `Delete file` button. Only the hash leaves the machine.
- **Private DevTools Connection:** Chromium's remote-debugging TCP port is replaced by `--remote-debugging-pipe`; the built-in DevTools panel connects through a token-protected loopback bridge. Set `IXO_CDP_PORT=1` to get the old port back for external tools.
- **Signed Updates (opt-in for maintainers):** With the `IXO_UPDATE_PUBKEY` variable and `IXO_UPDATE_SIGNING_KEY` secret set (see `scripts/gen-update-signing-key.sh`), releases ship an Ed25519-signed `SHA256SUMS.txt` and the updater refuses unsigned or altered installers.
- **Fullscreen Tab-Switch Fix:** Switching tabs with `Alt+1..9` (or any other way) while a video is fullscreen now exits that video's fullscreen and restores the topbar and sidebar.
- **Ixo Identity in Media Controls:** Linux MPRIS media widgets (KDE, GNOME, Hyprland) show Ixo's name and icon instead of Chromium (`CHROME_DESKTOP=ixo.desktop` + rebranded CEF locale product name via `scripts/rebrand-cef-locales.py`).
- **Open DRM Sites in Another Browser:** Netflix, Prime Video, Disney+ and similar sites show an `Open in Edge` button in the address bar (Safari on macOS, another installed browser on Linux) when Widevine playback isn't available in Ixo. The address bar's right-click menu can open any page there too.
- **Fewer Background Wake-ups:** The per-tab JS heap poller re-measures hidden tabs every 60 s instead of every 15 s, so always-on apps like WhatsApp Web are not woken just to be measured.
- **Memory Limits That Fit Your Laptop:** The per-tab JS heap limit scales with installed RAM (384 MB to 1 GB) instead of a fixed 320 MB, and process memory is sampled off the UI thread.
- **Fewer Ad-Tracking APIs:** Topics, Protected Audience (FLEDGE), Attribution Reporting, Shared Storage and Private Aggregation are disabled; DNS over HTTPS changes apply live.
- **Cross-Platform Fixes:** `Cmd` shortcuts on macOS (`Cmd+[` / `Cmd+]` for Back/Forward), AltGr typing on Windows non-US layouts, valid `file://` URLs for files opened from Explorer, atomic config writes, no lost logins on Linux when `XDG_DATA_HOME` is empty, cookie encryption through the desktop keyring on Linux, and DoH for ixo's own background requests.
- **Includes all `v1.3.4` improvements:** HTML5 in-page drag-and-drop, public package manager distribution, safe idle reclaim and the built-in Ixo Task Manager (`Shift+Esc`).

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

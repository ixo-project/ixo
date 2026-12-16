<p align="center">
  <img src="assets/icon.png" alt="Ixo Browser" width="112" />
</p>

<h1 align="center">Ixo Browser</h1>

<p align="center">
  An ultra-lightweight, cross-platform, GPU-accelerated native Rust web browser built with <strong>Iced 0.14 (<code>wgpu 27</code>)</strong> and <strong>CEF (Chromium Embedded Framework)</strong> — zero Electron, zero Node.js runtime overhead.
</p>

<p align="center">
  <strong>Status:</strong> <code>v1.1.0</code> (Stable) · Linux · Windows · macOS · <a href="LICENSE">MIT License</a>
</p>

---

## Highlights

- **Pure-Rust GPU UI (`iced 0.14` + `wgpu 27`):** Every piece of browser chrome (tabs, vertical/horizontal/compact/zen sidebar, URL bar, startpage, popovers, settings, onboarding, and Glance) is rendered natively in Rust.
- **Cross-Platform True Zero-Copy GPU Rendering (`on_accelerated_paint`):**
  - **Linux:** Direct Vulkan DMA-BUF import (`ash` + `wgpu-hal` with DRM format modifiers).
  - **Windows:** Direct DX12 / DXGI shared texture import (`ID3D12Device::OpenSharedHandle`).
  - **macOS:** Direct Metal `IOSurface` texture import.
  - **Built-in Compatibility Kill-Switch:** Experiencing black screens or driver glitches? Toggle **Switch to Compatibility Mode** in `ixo://settings` → *Memory & Performance* (or set `IXO_ZERO_COPY=0`) to switch back to standard CPU-to-GPU `on_paint` (and OpenGL on Windows to save ~60 MB RAM).
- **Glance Mode (`Shift + Click`):**
  - `Shift + Left-Click` any link (or right-click → **Open Link in Glance**) to peek at pages in a frameless, animated floating preview card without cluttering your tab bar.
  - Floating side action buttons to **Expand to Tab** (promotes the live webview directly into the tab bar with **zero reload**), **Reload**, or **Close** (`Esc` or click outside — immediately frees 100% of preview RAM).
- **Aggressive Tab Hibernation & Power Efficiency:**
  - Automatically unloads inactive tabs above the active-tab limit or after an idle timeout, keeping tabs in the strip at **0 MB** until clicked.
  - **Audio Guard** protects tabs actively playing audio; **Never Hibernate Sites** whitelist protects chosen domains.
  - **Unfocused Window Auto-Throttle:** Drops background silent tabs to `20 FPS` when unfocused (e.g. inactive workspace) and restores full display refresh rate (`60–144 Hz`) immediately on focus.
  - **Normal / Eco / Auto-Eco on Battery** modes + automatic Windows EcoQoS efficiency mode.
- **Built-in Content Shield (`adblock-rust`):**
  - Network-layer ad & tracker blocking with per-site toggles and automatic background caching of EasyList & EasyPrivacy filter lists.
- **Encrypted Local Password Vault & Crash-Safe Storage:**
  - Passwords encrypted with **AES-256-GCM** using a master key stored in the native OS Keyring (Linux Secret Service/KWallet, Windows Credential Manager, macOS Keychain) + **Argon2id** Primary Password hashing and CSV import/export.
  - History and bookmarks stored in local **SQLite (WAL mode)** (`ixo.db`); session restore persists open tabs, recently closed tabs (`Ctrl+Shift+T`), and window size/maximized state.
- **Flexible Workspace & Dark Mode:**
  - **Layouts:** Vertical sidebar, Horizontal top tabs, Compact icon rail, or Hidden (Zen) mode, plus Split View and docked resizable DevTools (`F12`).
  - **Native Dark Scheme:** Automatically advertises `prefers-color-scheme: dark` to websites when Ixo is in dark mode.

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
- **Unsigned Beta Binaries:** Pre-release builds are not yet signed with paid Windows EV/OV or Apple Developer ID certificates, so Windows SmartScreen or macOS Gatekeeper may show a first-run warning. Every release includes a `SHA256SUMS.txt` checksum file.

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
  - *SmartScreen note:* On unsigned beta builds, click **More info → Run anyway**.
- **Portable Archive:** Extract `ixo-*-windows-x86_64-portable.zip` and run `ixo.exe` directly.

### macOS

1. Download `Ixo-*-macos-*.dmg`.
2. Open the `.dmg` and drag **Ixo.app** into **Applications**.
3. If Gatekeeper blocks an unsigned beta build on first launch, right-click **Ixo.app → Open** (or run `xattr -cr /Applications/Ixo.app`).

---

## Building from Source

### Prerequisites

- **Rust** stable toolchain (`rustup`, Rust 1.88+)
- **Linux system libraries:** `libxkbcommon-dev`, `libwayland-dev`, `libvulkan-dev`, `libnss3`, `libnspr4`, `libatk1.0-0`, `libatk-bridge2.0-0`, `libcups2`, `libdrm2`, `libgbm1`, `libasound2`
- **CEF SDK:** Automatically downloaded on build or pointed to via `CEF_PATH` (e.g. `~/.local/share/cef`)

### Build & Test

```bash
git clone https://github.com/ryhndastra/ixo.git
cd ixo
cargo test --locked
cargo build --release --locked
```

To build clean-room platform installers locally, see [packaging/README.md](packaging/README.md).

---

## Project Layout

```text
src/
├── config.rs          # TOML configuration & OS-native config paths
├── engine/            # CEF lifecycle, 3-OS zero-copy OSR, direct input & sandbox
├── filter/            # Native adblock-rust Content Shield & EasyList/EasyPrivacy sync
├── storage/           # SQLite (history, bookmarks), AES-256-GCM vault, downloads, session
├── tab/               # Tab manager, groups, LRU hibernation, audio guard & Glance promotion
└── ui/                # Iced 0.14 UI modules (chrome, startpage, overlays, Glance, settings, viewport)
vendor/wgpu-hal/       # Minimal wgpu-hal 27 patch enabling Vulkan DMA-BUF DRM modifiers
packaging/             # Clean-room Linux (.rpm/.deb/.tar.gz/.AppImage), Windows (Inno Setup), macOS (.dmg)
```

---

## License

Licensed under the [MIT License](LICENSE).

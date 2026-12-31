# Changelog

Every release has a section here. The release workflow publishes the section for the tag as the
GitHub Release notes and refuses to release a version without one, so add the section in the
same pull request that changes the version in `Cargo.toml`.

Versions follow `major.minor.patch`: new features raise the minor number, fixes only raise the
patch number.

## [1.8.18] - 2026-12-31

Fixes **YouTube `282054944` playback error** (logged-in + Shield ON across all OSes),
**dead F12 DevTools** on the shared CDP pipe, **web `<input type="file">` picker suppression**
in Chromium 158 OSR, and **complete domain/partitioned cookie clearing** — while adding
**Password Vault autofill suggestions** and the **bottom-left link hover URL bubble**.

### New Features

- **Password Vault Autofill Suggestions:** Focusing a username, email, or password input on a site with saved credentials now shows a native floating dropdown anchored under the field (`PasswordStore::matching_for_url()` supports exact origin, `www.` equivalents, and legacy scheme-less entries while blocking HTTPS-to-HTTP leaks, and respects `autofill_passwords`, private mode, and primary-password vault lock). Clicking fills the form via the native `HTMLInputElement.prototype.value` setter so React, Vue, Google, and standard HTML login forms accept the value.
- **Bottom-Left Link Hover URL Preview:** Wired `IxoDisplayHandler::on_status_message` to render a clean destination URL status bubble at the bottom-left of the web viewport (auto-flipping to bottom-right when the cursor approaches the bottom-left corner).

### Bug Fixes

- **YouTube `282054944` & Anti-Adblock Honeypot Fix:** Stopped `youtube_ads.js` from deleting `bkaEnforcementMessageViewModel` / `enforcementMessageViewModel` (and `adBreakHeartbeatParams`/`adBreakParams`) from `ytInitialPlayerResponse` so YouTube's `trackingParam` integrity check (`Vn0`) passes while ad-stripping (`adPlacements`, `playerAds`, `adSlots`) and DOM popup dismissal remain active. Removed global `JSON.parse` wrapping and gated `Response.prototype.json` / XHR response pruning to `https://*.youtube.com/` URLs (`isRealYoutubeUrl`) to evade `yCX()`/`fUS()` honeypots, and added `200 OK` stealth surrogates for `google.*/pagead/*` beacons on YouTube.
- **F12 DevTools & Shared CDP Pipe Fix:** Ignored non-`service_worker` `Target.attachedToTarget` events in `SwInterceptorState` so it no longer detaches F12 DevTools or page CDP sessions (`Session with given id not found`). Added `AttachGuard` suppression and synchronous child-session registration in `cdp_pipe`, plus `wv.set_hidden(false)` when reusing `devtools_webview` across tabs.
- **Web File Picker Suppression Fix:** Disabled Chromium 158's CEF-OSR false-positive `kFileChooserMinWindowSize,FileChooserMinWindowSize` check, implemented `IxoRenderHandler::root_screen_rect()` with `window_info.bounds` (`>= 400x300`), and wrapped `rfd` calls in `catch_unwind` so WhatsApp attachments, GitHub avatar uploads, and other `<input type="file">` dialogs open reliably.
- **Complete Domain & Partitioned Cookie Clearing:** Upgraded `clear_origin_site_data()` and `clear_site_cookies()` to clear both `origin` and `registrable_domain`, enumerate cookies via `Storage.getCookies`, and delete every matching domain and CHIPS partitioned cookie via `Network.deleteCookies` (preserving `partitionKey`) plus `CookieManager::delete_cookies`.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.17] - 2026-12-30

Fixes **`Clear cookies & site data`** silently failing in `v1.8.16` by dispatching
`Storage.clearDataForOrigin` on a matched **page CDP session** (instead of the browser root
target), clearing `storage_buckets` as well, logging any CDP errors, and reloading ignoring cache.

### Bug Fixes

- **Page-Session `Storage.clearDataForOrigin` Fix:** Routed `clear_origin_site_data()` through `target_calls()` on a matched `page` session (`pick_page_target_for_origin`), added `storage_buckets` to `storageTypes`, logged failures instead of swallowing them, and switched `ClearActiveSiteCookies` to `wv.reload_ignore_cache()` so stuck YouTube/SPA `IndexedDB` and `Service Worker` state is actually removed in one click.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.16] - 2026-12-30

Fixes **"Clear cookies & site data"** so it genuinely wipes full per-origin site storage
(`cookies`, `local_storage`, `indexeddb`, `cache_storage`, `service_workers`, `file_systems`)
via CDP `Storage.clearDataForOrigin`, resolving stale YouTube/SPA storage errors (such as
`282054944`) with one click instead of requiring manual DevTools clearing.

### Bug Fixes

- **Full Per-Origin Site Data Clearing:** Upgraded `clear_site_cookies()` to invoke Chromium's `Storage.clearDataForOrigin` alongside `CookieManager::delete_cookies()`, ensuring **Clear cookies & site data** removes stale `Local Storage`, `IndexedDB`, `CacheStorage`, `Service Worker`, and `FileSystem` state for that origin while leaving all other sites' logins intact.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.15] - 2026-12-29

Restores **F12 DevTools** discovery and **Network/Reload** stability on the shared CDP pipe, adds
**automatic CEF cache & Service Worker self-healing** (zero user action, logins untouched),
propagates **Shield ON/OFF** live to renderer processes, adds a **native load-error & crash card**,
and includes a D-Bus catch-all notification rewrite on Linux alongside the cleaner **PWA menu &
non-blocking auto-prompt**.

### New & Improvements

- **Automatic Cache & Service Worker Self-Healing:** Before Chromium initializes (non-private profiles only), Ixo automatically clears stale `Code Cache`, `GPUCache`, `Service Worker/CacheStorage`, and `Service Worker/ScriptCache` on version upgrades and prunes oversized caches (`CacheStorage > 150 MB`, `ScriptCache > 64 MB`, total `Service Worker > 250 MB`, `Code Cache > 150 MB`, `Cache > 200 MB`) — preventing blank grey pages and broken playback from stale/corrupted caches without ever touching cookies, logins, bookmarks, history, or passwords.
- **Native Page Load Error & Renderer Crash Screen:** Implemented `on_load_error` (ignoring `ERR_ABORTED`) and `on_render_process_terminated` so unreachable sites or crashed tabs show a clear error card with the exact Chromium `ERR_*` / crash status, URL, **Try Again**, and **Go Back** buttons instead of a silent grey viewport.
- **Linux Catch-All Notification Rewrite (D-Bus Layer):** Interposed `dbus_connection_send*` under `LIBDBUS_1_3` so any Chromium `org.freedesktop.Notifications.Notify` call carries Ixo's icon (`app_icon` + `image-path`), `desktop-entry=ixo`, clean sender/message/origin formatting, and no redundant `Activate`/`Settings` buttons.
- **Cleaner PWA Install UX:** Consolidated PWA install/management into the hamburger (`≡`) menu, added a non-blocking top-right auto-install prompt gated to real installable PWAs with per-site dismissal persistence (reset on clear data), and added a cross-OS **Add desktop shortcut** option.

### Bug Fixes

- **F12 DevTools Discovery & Child-Session Routing Fix:** Passed explicit match-all `"filter": [{}]` in `cdp_pipe::list_targets()` so the Service Worker notification interceptor's `Target.setDiscoverTargets` filter no longer hides `page` targets from F12 DevTools, Stage-1 Freeze, or Task Manager JS heap readings. Preserved child `sessionId`s (`Target.attachedToTarget` / `Target.detachedFromTarget`) inside `cdp_pipe::serve_connection()` so DevTools Network/Sources panels and page reloads never hang on paused child targets.
- **Live Shield ON/OFF Propagation to Renderers:** Synchronized global Shield and per-site `disabled_shield_hosts` via renderer boot args, `extra_info`, live `"ixo-shield-update"` IPC (`reload_ignore_cache()`), and multi-window `SyncShieldState` so disabling Shield immediately turns off `youtube_ads.js` without requiring a restart. Scoped `youtube_ads.js` strictly to main frames excluding `accounts`/`consent`/`studio.youtube.com`.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.14] - 2026-12-27

Adds native PWA detection, address-bar **Install** button, OS app launcher shortcuts, and chrome-free
Standalone App Windows, plus a live-verified browser-level CDP Service Worker notification
interceptor fixing WhatsApp Web / Discord notifications reverting to Chromium's native logo or
collapsing behind `web.whatsapp.com...`.

### New & Improvements

- **Native PWA Install & Standalone App Windows:** Detects `<link rel="manifest">` on any website via authenticated page fetch, shows an **Install** pill/icon in the address bar (plus **"Install Page as App..."** in the App Menu for any site), downloads and normalizes the app's own 128×128 PNG icon, creates native OS application shortcuts (Linux `~/.local/share/applications/ixo-pwa-<id>.desktop` with matching `StartupWMClass`, Windows Start Menu `.lnk` + `.ico`, macOS `.app` bundle), and launches clean chrome-free Standalone App Windows (`ixo --app=<url> --app-id=<id>`) inside the same single Ixo process via single-instance IPC — with Back/Forward/Reload, app icon & title, **Open in Ixo**, and **Uninstall**.

### Bug Fixes

- **Wayland URL Bar & Searchbar Copy/Paste Fix (Hyprland / wlroots Unified `wl_data_device`):** Fixed `Ctrl+V` / `Ctrl+C` / `Ctrl+X` and right-click **Paste / Paste & Go** failing across the URL bar, Startpage searchbar, and all native `iced` text inputs on Wayland compositors such as Hyprland. Unified Wayland clipboard handling directly onto vendored `winit`'s single `wl_data_device` (alongside native file drag-and-drop), patched `clipboard_wayland` to route through it instead of spawning `smithay-clipboard` with a conflicting second `wl_data_device`, and wired `src/engine/mod.rs` to read from the unified Wayland clipboard first (preventing self-paste deadlocks between UI inputs and webpages).
- **Service Worker Notification Interception Fix (WhatsApp Web / Discord Logo & Collapsed Message):** Replaced the CEF `CefResponseFilter` approach (which CEF 158 never invoked for `sw.js` script loads) with a lightweight `service_worker`-only browser-level CDP interceptor (`Target.setDiscoverTargets` + `Target.setAutoAttach` with `waitForDebuggerOnStart: false` + `Runtime.addBinding("__ixoSwNotify")` + duplicate-target dedup) supporting both default `--remote-debugging-pipe` and `IXO_CDP_PORT=1`. Already-cached Service Workers, background tabs, and Web Push now reliably show Ixo's PNG logo and immediate DM/group message text (`Sender · web.whatsapp.com` + `Message`) without needing to expand first, while preserving `CHROME_DESKTOP=ixo.desktop` for MPRIS media playback.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.13] - 2026-12-27

Hotfix release resolving YouTube blank homepage, false offline screen, frozen watch-page progress
bar, and playback errors introduced in `v1.8.12`, plus native Linux desktop notifications with
guaranteed Ixo branding, full DM/group message visibility, and zero-CDP Service Worker interception.

### Bug Fixes

- **YouTube Blank Feed, False Offline, Frozen Progress Bar & Playback Error Fix (`youtube_ads.js`):** Fixed infinite self-recursion (`RangeError: Maximum call stack size exceeded`) caused by named function expressions `function parse` / `function json` shadowing `const parse` / `const json` in `src/engine/youtube_ads.js`, added an idempotency guard (`window.__ixoYtStealth`), and updated `SurrogateResourceHandler` to echo `Origin` + `Access-Control-Allow-Credentials: true` for credentialed cross-origin requests.
- **Linux Desktop Notification Icon, Message Formatting & Service Worker Interception:** Intercepted Service Worker `self.registration.showNotification()` (e.g. WhatsApp Web `sw.js`) with zero CDP overhead via a shared `CefRequestContextHandler` + `IxoRequestHandler` and streaming `SwNotifResponseFilter` routing through local `/__ixo_sw_notif__` (`204 No Content`) with `clients.matchAll` fallback and one-shot cached SW auto-upgrade ping; materialized Ixo's embedded `128×128` PNG logo to `data_dir()/ixo.png` for `notify-send -i` + `-h string:desktop-entry:ixo` (never showing Chromium or generic info/exclamation icons); and formatted Linux notifications via `format_linux_notification()` so DMs (`Sender · web.whatsapp.com` + `Message`) and group chats (`Group · web.whatsapp.com` + `Sender: Message`) always show sender/group, message body, and site origin even when collapsed to 1 line.
- **Stage-1 Tab Freeze / Unfreeze Race Fixes:** Prevented `sync_webview_visibility()` from clearing `tab.is_frozen` while `window_minimized == true` without unfreezing, and re-checked `foreground_urls_snapshot()` after pre-freeze GC in `set_tab_frozen_by_url()` so a background freeze thread can never freeze a newly active tab.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.12] - 2026-12-26

Deep global memory diet across `Ixo Browser Core` and Chromium renderers (Phases 43 & 44), native
OS PID attribution in Task Manager, YouTube anti-adblock stealth (`200 OK` local surrogates +
`[native code]` masking), Linux renderer glibc arena trimming (eliminating multi-video YouTube
`1.7 GB+` bloat), and YouTube fullscreen hover tooltip fix.

### New & Improvements

- **Native Renderer PID Attribution & Real Task Manager Metrics:** Replaced permanent per-tab `IxoDevToolsObserver` (`Page.enable`) with native CEF `RenderProcessHandler` IPC (`ixo-renderer-pid`, including Linux `CLONE_NEWPID` host PID resolution) and synchronous `V8Context::eval` boot scripts, showing real OS PID, CPU, and RAM on awake Tab / Side Panel rows, exact owner labels (`Renderer · <host>`, `Service Worker · <host>`, `Extension · <Name>`) on OS Process rows, and process-wide multi-window stats.
- **`Ixo Browser Core` Memory Diet (`~90–110 MB` Saved):** Compiled `ThreatDb` path rules (~290k rules across ~463 unique hosts) into a fingerprint-cached indexed binary `filters/threats.bin` keeping `<300 KB` in RAM instead of `28 MB`; forced Linux `WGPU_BACKEND=vulkan` + hybrid Intel/AMD iGPU `VK_DRIVER_FILES` selection under `WGPU_POWER_PREF=low` so unused NVIDIA/Gallium drivers are never `dlopen`ed into Core (NVIDIA-only desktops untouched); defaulted `TOKIO_WORKER_THREADS=2`.
- **YouTube Anti-Adblock Stealth (0 Ads + Zero 3-Video Block Dialog):** Added an in-memory `200 OK` `SurrogateResourceHandler` inside `IxoResourceRequestHandler::resource_handler()` for YouTube ad-bait/telemetry endpoints (`ad_status.js`, `adsbygoogle.js`, `doubleclick.net/pagead/id`, `/pagead/*`, `/api/stats/ads`, `/ptracking`, `/get_midroll_info`, `/pcs/activeview`) so zero packets contact ad servers and YouTube never sees `ERR_BLOCKED_BY_CLIENT`; masked wrapped `JSON.parse`/`Response.prototype.json`/`XHR.response`/`Function.prototype.toString` as `[native code]`, pre-seeded `google_ad_status=1` & `adsbygoogle.loaded=true`, stripped `bkaEnforcementMessageViewModel` / `enforcementMessageViewModel` / `adBlockEnforcement` payloads, and removed bait-sensitive `#masthead-ad` from YouTube cosmetic CSS.

### Bug Fixes

- **YouTube Multi-Video `1.7 GB+` Linux Glibc Arena Bloat Fix:** Tuned `MALLOC_MMAP_THRESHOLD_=65536` (`64 KB`) and added seccomp-safe `"ixo-trim-heap"` IPC calling `libc::malloc_trim(0)` directly inside Linux Chromium renderer processes every 45s, on navigation/video switches, tab hide, minimize, and **Free RAM Now** — preventing 12-thread software AV1 (`dav1d`) / FFmpeg / Skia decoding from trapping 20+ 64 MB glibc sub-heaps in RAM.
- **Global Worker GC, Sleeping-Tab ServiceWorker Cleanup & Chromium Cache Caps:** Fixed empty-URL `DedicatedWorker` GC skipping and added `Target.setAutoAttach` child-worker GC; terminated orphaned `service_worker`/`shared_worker` targets of sleeping tabs on hibernation & **Free RAM Now**; fixed Linux `ServiceWorker` process classification; enabled `MemoryPurgeInBackground` & `MemoryPurgeOnFreeze` alongside verified GPU discardable, Skia, and decoded-image cache caps; lowered `DEVTOOLS_GRACE_SECS` (`180s` → `60s`), closed hidden DevTools & closing Glance immediately on **Free RAM Now**, fixed session restore phantom `Idle` tabs, and trimmed `DMABUF_RING_MAX_SLOTS` (`6` → `4`).
- **YouTube Fullscreen Stale Hover Tooltip Fix:** Dispatched `mouse_leave` and suppressed synthetic compositor `CursorMoved` jitter for `200ms` during `FullscreenModeChanged` transitions so YouTube's seek-bar preview tooltip no longer sticks floating in mid-screen when clicking Fullscreen.
- **Deep Audit Lifecycle Leak Fixes:** Implemented `on_dismiss_permission_prompt`, tab-close cancellation, and window-shutdown draining for `PENDING_PERMS`; pruned `download_scans` on delete/clear/shutdown; capped `icon_cache()` at `256` entries; cleared `HEAP_BY_URL` when Task Manager closes; cleaned `CANCEL_DOWNLOAD_IDS`, `RESOLVED_TAG_PIDS`, `popup_handles()`, `popup_bgra` capacity, `cdp_pipe` unanswered `pipe.pending` IDs on DevTools close, and `screen_share.rs` `pw_fd` error-path ownership.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.11] - 2026-12-25

Fixed runaway renderer memory bloat (Phase 42 memory management audit) so hibernated tabs genuinely
release their OS renderer processes, heavy multi-worker SPAs stay bounded, and Stage-1 Freeze /
CDP memory reclamation fire reliably.

### Bug Fixes

- **Renderer Process Isolation (`--renderer-process-limit`):** Replaced the hardcoded limit of `2` (which packed transient tabs into surviving WhatsApp/YouTube renderer processes and prevented OS process exit on hibernation) with a scaled limit (`4–6` in eco/low-RAM, `6–10` normal) while keeping `--process-per-site`.
- **Tighter V8, Semi-Space, GPU & Background FPS Budgets:** Lowered `--max-old-space-size` (`1024 MB` → `640 MB` on >=12 GB RAM, `512 MB` on 6–12 GB, `320/448 MB` eco), added `--max-semi-space-size` (`4`/`8` MB) for multi-worker SPAs, reduced GPU memory budget (`384 MB` → `256 MB`), and capped hidden tabs and Web Panels at `10 FPS`. Added opt-in `IXO_ENABLE_VAAPI=1` Linux video decode toggle (safe software default unchanged).
- **Reliable CDP Worker GC, Pressure Escalation & Stage-1 Freeze:** Raised `HeapProfiler.collectGarbage` timeout from `400ms` to `2500ms`, decoupled `Page.setWebLifecycleState("frozen")` from GC timeouts with automatic retry on failure, added two-tier auto-reclaim (`moderate` routine + `critical` high-water-mark with foreground & worker GC covering `page`, `iframe`, `worker`, `shared_worker`, and `service_worker`), and reported accurate post-reclaim RAM delta asynchronously in **Free RAM Now**.
- **Lifecycle Leak & Race Fixes:** Fixed the `close_now()` vs `on_after_created()` zombie browser race via shared `closed: Arc<AtomicBool>`, removed `DEVTOOLS_REGS` and frame buffers immediately on close, reset stale `AudioState` on main-frame navigation and hardened detached `<video>` pruning, bounded `permStatuses` with pruned `WeakRef`s, scoped Stage-1 Freeze notification exemption to realtime chat/messaging hosts + `never_hibernate_hosts` (so paused hidden YouTube tabs freeze at 75s), wired ignored `hibernated` tab vectors through `handle_hibernated_tabs()`, and fixed Linux cgroup v2 ownership verification for `app-org.chromium.Chromium-*.scope`.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.10] - 2026-12-24

Added **Freeze Only Mode (`1h Auto-Sleep`)** so users can stop frequent tab-switch reloads while
keeping idle CPU at 0% and still auto-hibernating untouched tabs to 0 MB after 1 hour.

### New Features

- **Freeze Only Mode (1h Auto-Sleep):** Opt-in toggle in both the **Eco Popover** (with a confirmation warning popup before enabling; Cancel/Esc keeps it OFF) and **Settings → Tabs & Browsing → Memory & Performance** (with an inline amber RAM trade-off note). When enabled, switching tabs skips `max_active_tabs` eviction so forms, articles, and paused YouTube videos never reload unexpectedly, background tabs still freeze via Chrome Native Freeze after 75s (0% CPU, `<30ms` instant resume, skipping audio/notifications/capture/keep-awake/whitelisted hosts), and tabs untouched for **60 minutes** still auto-hibernate to 0 MB RAM. Takes effect immediately across all open windows without restarting.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.9] - 2026-12-24

Single-process **Multi-Window** support (`Open Link in New Window`, `Move Tab to New Window`, `Ctrl+N`)
sharing cookies, extensions, and one Chromium runtime, plus a deep **zero-UX-loss RAM, VRAM, and CPU
optimization sweep** (27 audited fixes across CEF, `iced_wgpu`, adblock, ThreatDb, SQLite, and tab lifecycle).

### New Features

- **Single-Process Multi-Window (`iced::daemon`):** Open multiple windows sharing logins, cookies, bookmarks, extensions, and one CEF/GPU/Network/Adblock runtime (saving ~250–400 MB RAM per extra window compared to spawning a separate process). Includes right-click **"Open Link in New Window"**, tab menu **"Move Tab to New Window"**, and **"New Window" (`Ctrl+N`)** in App Menu & Command Palette.

### Performance & Memory Fixes

- **Linux Wayland/X11 Copy & Paste Reliability:** Targeted `focused_frame()` + Shadow DOM (`shadowRoot.activeElement`) for copy/paste inside iframes and web components, fixed `paste_text` failing silently on `<input type="email">` / `<input type="number">` (`setRangeText` `InvalidStateError`) and React controlled inputs, and synced `wl-copy --type text/plain;charset=utf-8` alongside X11 clipboard.
- **HTML `<select>` & Native Popup Dropdown Rendering:** Implemented CEF OSR `on_popup_show`, `on_popup_size`, and `PaintElementType::POPUP` rendering (both Zero-Copy GPU and CPU Compatibility paths) so HTML `<select>` dropdown menus, `<datalist>`, date, and color pickers render crisply at their exact viewport coordinates.
- **Two-Stage Tab Lifecycle (Chrome Native Freeze):** Background tabs freeze after 75s (120s for hidden Web Panels) via `Page.setWebLifecycleState("frozen")` + V8 GC and resume in `<30ms` with **0% reload** (preserving form text, scroll position, and paused YouTube timestamps). Strictly skips tabs with audio, granted `Notification` permission (WhatsApp Web, Discord, Gmail), active WebRTC/capture, `keep_awake`, `never_hibernate_hosts`, or duplicate-URL collisions with visible tabs.
- **GPU & VRAM Leak Fixes:** Implemented `CefGpuPipeline::trim()` so evicted GPU/DMA-BUF textures free immediately on Startpage/Settings/minimize; fixed `iced_wgpu` `raster::Cache::trim()` & `StagingBelt` wallpaper leaks; added `Atlas::shrink()`; capped Linux DMA-BUF ring from `12` → `6`; cleared `fb.accelerated = None` in `release_frame_buffer()`; evicted GPU textures on Glance/OAuth popup close; auto-closed hidden DevTools after a 3-minute grace window; defaulted `WGPU_POWER_PREF="low"` across all OSes.
- **Core Runtime & Storage Savings:** Compacted `ThreatDb` into sorted 128-bit SHA-256 `Vec<u128>` arrays (~25–45 MB saved); persisted compiled `adblock::Engine` cache to `filters/engine.dat` (keeping Strict Mode intact); converted bundled wallpapers to crisp 1920×1080 JPEGs (`ixo_bg1.jpg` / `ixo_bg2.jpg`, ~1.9 MB smaller); dropped unused `iced` `"svg"` feature (8 fewer crates incl. duplicate `resvg 0.45.1`); switched History/Bookmarks to incremental SQLite, cached `SitePrefsStore`, and added off-thread debounced `SessionState` saves; made `cdp_pipe` parse zero-copy and shrink after large DevTools payloads; added `FramePacer` for 24–60fps video, event-driven UI wakeups (1000ms idle tick), Task-Manager-gated `cdp_mem` polling, and C1/C2 tab-sleep fixes.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.2] - 2026-12-23

Editable Save Password form with Show/Hide reveal toggle, 54 distinct SVG file-type icons with
extension tags for Downloads (archives, installers, documents, Power BI, media, `yt-dlp`, and
popular programming languages), and MPRIS media artwork fallback for Linux video widgets.

### Fixes & Improvements

- **Editable Save Password Form (`Show / Hide`):** Upgraded the `Save Password?` prompt with editable **Username or Email** and **Password** inputs plus a **Show / Hide** reveal toggle so credentials can be reviewed or adjusted before saving.
- **54 Distinct SVG File-Type Icons for Downloads:** Replaced generic shared document icons with lazy-cached, zero-bloat SVG silhouettes + crisp extension tags: `zip`/`7z` zipper folders, `rar` WinRAR stacked books, `tar` sealed crate, `deb` Debian swirl, `rpm` dial gauge, `pbix` Power BI bars, `exe`, `iso` disc, `dmg`, `apk`, `app`, `pdf`/`docx`/`xlsx`/`pptx`/`txt`, `img`/`vid`/`mp3`, `yt-dlp` YouTube/TikTok/Instagram emblems, and programming language icons (`blade.php`, `php`, `rs`, `py`, `js`, `ts`, `tsx`/`jsx`, `html`, `css`, `go`, `c`/`cpp`, `cs`, `java`, `kt`, `dart`, `vue`, `svelte`, `astro`, `graphql`, `rb`, `ex`, `scala`, `swift`, `m`, `zig`, `lua`, `r`, `pl`, `ps1`, `sh`, `nix`, `hs`, `sol`, `prisma`, `ipynb`, `sql`, `json`/`toml`/`yaml`).
- **MPRIS Media Artwork Fallback (Linux):** Automatically populates missing `navigator.mediaSession.metadata.artwork` from `video.poster`, `og:image`, or the site's favicon on playback start so Waybar / Quickshell / Hyprland media widgets stop falling back to the Chromium logo.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.1] - 2026-12-23

Automatic restart prompt on Arch Linux (AUR) when `paru` / `yay` / `pacman` upgrades `ixo-bin`
while Ixo is open, plus cleaner CI builds without duplicate runs.

### Fixes & Improvements

- **Arch Linux (AUR) Live Upgrade Detection & Restart Prompt:** Detects when `pacman` / `paru` / `yay` installs a newer `ixo-bin` package on disk while Ixo is still running (checked on update checks and throttled on window focus with 0 MB idle RAM), displays the native **`Restart now / Later`** prompt, and cleanly relaunches `/usr/bin/ixo` into the new version with session restore when confirmed.
- **CI Reliability:** Eliminated duplicate `main` CI runs on release tags, pinned macOS builds to `macos-15`, and added a stalled-runner retry watchdog.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.8.0] - 2026-12-23

Cleaner Hybrid Sidebar + Topbar layout with a quick `Tools` popup, zero-bloat 1-click Video
Downloader (`yt-dlp` bridge for YouTube, TikTok, Instagram Reels & more), true floating
Sign-In / OAuth popup modals, and fixes for duplicate ghost `download.bin` entries, Save Password
prompts, and BMP `.ico` / Startpage favicons — all with zero new dependencies and zero extra
background RAM.

### New

- **Hybrid Sidebar & Topbar Redesign (`Tools` Popup):** Declutters the sidebar footer by grouping Bookmarks, History, Passwords, Downloads, Scratchpad, and Customize into a single 2-column `Tools` popup, while moving AI Assistant, Reminders, and Scratchpad into the topbar right area. Both options are toggleable anytime in `Settings → Appearance → Sidebar & Topbar Tools` or Customize Sidebar.
- **Zero-Bloat Video Downloader (`yt-dlp` Bridge):** Shows a subtle dedicated video-download icon inside the address bar on YouTube/Shorts, TikTok, Instagram Reels/Posts, X, Reddit, Facebook, Vimeo, and Twitch with `1080p MP4`, `720p MP4`, and `Audio MP3` presets streamed straight into the Downloads drawer. Includes a 1-click managed `yt-dlp` installer (0 MB added to Ixo's installer) plus auto-detected OS install hints.
- **True Floating Sign-In / OAuth Popups:** Renders native `window.open` sign-in popups (Google, GitHub, Discord, Colab, OAuth) in a centered floating modal on top of the active tab so the opener stays visible and awake (`window.opener` stays live), the tab bar stays uncluttered, and popups auto-close cleanly on `window.close()` while normal links continue opening as regular tabs.

### Fixes & Improvements

- **No More Duplicate Ghost `download.bin` Entries:** Ignores pre-mapping `on_download_updated` callbacks and suppresses CEF progress updates while Ixo Turbo Downloader is probing Range support, eliminating stuck `0 B/s · 0 B` `download.bin` ghost items alongside active Turbo downloads.
- **Restored Save Password Prompts:** Re-added lightweight password capture for standard forms and multi-step SPA logins (such as Google Sign-In) with deduplication so already-saved logins don't re-prompt (respecting Private mode and `ask_save_passwords`).
- **Crisp BMP `.ico` & Startpage Shortcut Favicons:** Added a pure-Rust BMP/DIB-in-ICO decoder (32/24/8/4/1-bit + AND mask transparency), homepage `<link rel="icon">` HTML fallback for unvisited Startpage shortcuts (`YouTube`, `Linear`, `Figma`, `Rust Docs`), and a 10-minute negative-cache TTL.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.7.3] - 2026-12-23

Sleeping tabs and the max active tabs limit now pick the right tabs: idle time counts from when
you leave a tab, and tabs that stay awake on their own no longer use up slots of the limit.

### Fixes & Improvements

- **Idle Time Starts When You Leave a Tab:** The hibernate timer used to count from when a tab was opened, so a tab you had been reading for 20 minutes fell asleep a few seconds after you switched away, and the max active tabs limit put the tab you just left to sleep before older background tabs. Idle time now starts the moment a tab stops being the one in front.
- **Always-Awake Tabs No Longer Use Up the Limit:** Tabs on the never-hibernate list (such as WhatsApp), tabs kept awake, tabs playing audio and pinned tabs no longer count against **Max active tabs**, so adding a site to the never-hibernate list no longer means one fewer normal tab stays awake.
- **Limit Follows Your Keep Awake Settings:** The max active tabs limit now respects the *keep audio tabs awake* and *keep pinned tabs awake* settings just like the idle timer does, and never puts the split-view pane to sleep.
- **Lowering the Limit Applies Right Away:** Changing **Max active tabs** in Settings now sleeps extra tabs immediately instead of waiting for the next tab switch.

### Contributors

- [@iReexus](https://github.com/iReexus)

## [1.7.2] - 2026-12-22

Native Linux Wayland high-refresh-rate display detection (Hyprland, wlroots, and KDE Plasma)
and clearer error styling for Settings status toasts.

### Fixes & Improvements

- **Native Linux Wayland Refresh Rate Detection:** Queries `hyprctl monitors -j`, `wlr-randr`, and `kscreen-doctor -o` before falling back to `xrandr --current` so Wayland compositors without XWayland (such as Hyprland on Arch Linux) accurately detect 120–144Hz monitors instead of defaulting to 60Hz.
- **Settings Error Toast Styling:** Renders error toasts in `ixo://settings` (such as failed update checks or import errors) in danger red (`#f87171` dark / `#dc2626` light) with clean `12px` rounded corners when wrapped across multiple lines, instead of inheriting the theme's accent pill color.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.7.1] - 2026-12-22

Reliable Ixo Turbo Downloader by default (including authenticated sites via real browser cookies),
universal Pause / Resume and instant Cancel for all downloads, zero stalls when downloading
multiple files simultaneously, and cleaner Linux taskbar notifications.

### Fixes & Improvements

- **Ixo Turbo Downloader by Default (with Real Browser Cookies):** Forwards browser session cookies (including `HttpOnly` cookies via CEF `CookieManager`) into the Turbo probe and segment workers so logged-in downloads (Google Drive, MediaFire, Discord, GitHub, forums) use Turbo Downloader cleanly. Lowered the minimum Turbo threshold from `2 MB` to `512 KB`, raised probe timeouts (`8s` connect / `12s` read), added `200` + `Accept-Ranges: bytes` and `HEAD` fallback probing, and rejected `text/html` redirects so login pages never corrupt downloads.
- **Concurrent Multi-File Download Stability:** Fixed progress stalls when downloading two or more files simultaneously by allocating session-unique download IDs (eliminating collisions with `downloads.json`), dispatching CEF `BeforeDownloadCallback::cont()` on CEF's `TID_UI` thread, capping concurrent Turbo jobs to 4 segments per job to avoid server per-IP throttling, and shortening segment read timeout to `15s` for faster automatic retries.
- **Universal Pause / Resume & Instant Cancel:** Added Pause (`||`) and Resume (`▶`) buttons to **all** active downloads (both Turbo and native CEF downloads via stored `DownloadItemCallback` handles dispatched on `TID_UI`, plus single-stream Retry downloads), and fixed Cancel on stalled/paused CEF downloads, paused Turbo downloads, and in-flight probes.
- **Linux Taskbar Unread Badge Fix:** Marked Linux `notify-send` notifications with `-h boolean:transient:true` so KDE Plasma / GNOME show desktop toasts normally without leaving a stuck unread badge (`1`) on Ixo's taskbar icon after reading messages in WhatsApp Web or other web apps.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.7.0] - 2026-12-22

Zero-bloat Ixo AI Side Panel (BYOK & Local Ollama), dedicated Local SQLite Reminders with optional
1-click Google Calendar Auto-Sync and `ntfy.sh` phone push, Smart Hibernation with a fading star
indicator that protects active forms without increasing RAM, silent Windows in-app auto-updates,
and fixes for Linux web copy buttons, Windows external-link launches, and sidebar hover polish —
all with zero new dependencies and zero extra background RAM.

### New

- **Ixo AI Side Panel (BYOK / Local Ollama):** Strictly opt-in native AI sidebar (`Sparkles` icon, 0 MB idle RAM when closed) supporting OpenAI-compatible providers (**Google Gemini free tier, Local Ollama, Groq, OpenRouter, OpenAI, DeepSeek, Custom**) with API keys encrypted in your AES-256-GCM vault. Includes on-demand active page & multi-tab comparison context, quick slash skills (`/tldr`, `/explain`, `/email`, `/translate`), webpage right-click selection actions, `Ctrl+K` Command Palette entries, and beginner-friendly 3-step Quick Setup Guides with direct API key links in `Settings → AI Assistant`.
- **Local Reminders Drawer & Phone Sync:** Dedicated `Bell` sidebar drawer backed by local SQLite (`ixo.db`) with human-friendly time inputs (`15m`, `2h`, `18:30`, `YYYY-MM-DD HH:MM`), daily/weekly repeats, optional attached tab links, native OS desktop notifications, and a startup **Missed Reminders** banner. Supports optional 1-click **Google Calendar Auto-Sync** (OAuth 2.0 PKCE with encrypted vault tokens), optional **`ntfy.sh`** scheduled phone push, manual **"Add to Google Calendar"**, and **`.ics`** calendar export.
- **Smart Hibernation & Fading Star (`★`) Indicator:** Automatically protects tabs where you are actively typing (`>= 5` chars, capped at 2 auto-protected tabs with a 30-minute grace window, auto-cleared on navigation) by prioritizing static/reading tabs for eviction while keeping `max_active_tabs = 3` and memory usage identical. Adds tab right-click **`Keep Awake (Until Closed)`** and **`Never Hibernate <domain>`**, a subtle corner `★` that fades toward gray as hibernation approaches, and live sleep countdowns in the tab hover tooltip.
- **Sidebar Visibility Toggles:** Show or hide the AI Assistant and Reminders icons anytime from Customize Sidebar or `Settings → Appearance`.

### Fixes & Improvements

- **Zero-Popup Windows In-App Auto-Updates:** Switched in-app Windows Inno Setup updates to `/VERYSILENT` + `/SUPPRESSMSGBOXES` so updates apply invisibly without showing the Setup progress window (while fresh manual installs keep the full Setup wizard).
- **Stale Cached Updater Fix:** Checks GitHub even when an older `pending.json` cache exists on disk, purging superseded staged updates cleanly so older installs jump straight to the latest release.
- **Windows External-Link Launch & Session Restore Fix:** Keeps the 100ms IPC drain active alongside `window::frames()` so external links (e.g. from Discord) are always handled when Windows pauses VSync frames while minimized or behind fullscreen games, adds a cold-start IPC handoff retry, and preserves saved session tabs (sleeping, 0 MB) when launching Ixo via an external link.
- **Linux Wayland/X11 Web Copy Buttons Fix:** Bridges `navigator.clipboard.writeText`, `navigator.clipboard.write`, `DataTransfer.setData` during `copy`/`cut`, and `document.execCommand('copy')` directly to `wl-copy`/`xclip` so web Copy icons (WhatsApp Web, Google Cloud Console, GitHub, etc.) work reliably in CEF OSR.
- **Phantom Sidebar Tab Hover & Drawer Resize Edge Fix:** Uses live atomic cursor coordinates with race-free `HoverTabExit` checks to eliminate stuck compact-tab hover rings/tooltips, and clamps `WGSL_SHADER` UVs during drawer open/close so edge pixels never bleed into resize gaps.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.6.0] - 2026-12-21

Private / Incognito windows with a dedicated wallpaper, 1-click bookmark import from Chrome,
Brave, Edge, Firefox and HTML, per-site zoom memory, a Scroll & Trackpad Speed slider, and
responsive Linux Wayland trackpad scrolling — all with zero new dependencies and zero extra
background RAM.

### New

- **Private / Incognito Window (`Ctrl+Shift+N` / `--private`):** Opens an isolated private window with an in-memory CEF cache and a temporary profile cleaned up on exit. Never writes to browsing history, saved sessions, closed tabs, downloads, or the password vault. Features a subtle purple `Private` badge, `Ixo — Private` window title, and a clean dedicated Incognito Startpage with its own private-only wallpaper.
- **1-Click Bookmark Import:** Auto-detects installed Chrome, Chromium, Brave, Microsoft Edge, Vivaldi, Firefox, Zen, and LibreWolf profiles on demand across Linux, Windows, and macOS (including lock-safe read-only SQLite import for Firefox-family browsers), plus Netscape HTML file import. Deduplicates against existing bookmarks and reports imported vs. skipped counts right in `Settings → Home & Startup`.
- **Per-Site Zoom Memory:** Remembers zoom levels per host (`ZoomIn`, `ZoomOut`, `ZoomReset`) and automatically restores each site's zoom when switching tabs, creating webviews, or finishing navigation. Resetting to `100%` clears the host override cleanly.
- **Scroll & Trackpad Speed Slider (`0.5×`–`2.0×`):** Tune scroll sensitivity live from `Settings → Tabs & Browsing` with a step-snapped slider and one-click Reset to `1.0×`, applied lock-free to both trackpad gestures and mouse wheel notches.

### Fixes & Improvements

- **Responsive Linux Wayland Trackpad Scrolling:** Raised the Linux Wayland trackpad `1.0×` baseline with a smooth precision-to-flick curve (preserving exact scroll angle while leaving macOS and Windows native 1:1 scaling untouched) and boosted native Iced scrollables (`ixo://settings`, History, Bookmarks, Downloads, Passwords, Extensions, Sidebar, and overlays) so scrolling feels consistently smooth everywhere.
- **Organization Migration & Release Signing Readiness:** Migrated repository, auto-updater, and package repository URLs to the `ixo-project/ixo` GitHub organization and added OpenSSL 3+/4.x support in the Ed25519 release-signing key helper.
- **Single-Line GPU Startup Log:** Guarded the `[ixo][gpu] Render mode:` log so it prints once from the main browser process instead of duplicating from CEF subprocesses.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)

## [1.5.3] - 2026-12-21

Ixo always opens its window again on Windows, feels snappier on Linux systems with zram, and
.rpm installs get small updates.

### Fixes

- **Window Missing After Closing Maximized (Windows):** If Ixo was closed while maximized, the next start could run in the background with all tabs loaded but never show a window, a taskbar button or an Alt+Tab entry. The window now opens at its normal size and the saved maximized state is applied as soon as the window exists.
- **Slow Ixo on Linux with zram:** v1.5.2 moved Ixo's memory to swap/zram ~2 seconds after startup and on every idle memory trim, so the next clicks had to wait for it to come back. Ixo now moves memory to swap only while it is minimized or unfocused for a while; trims while you use it only release freed memory.

### Updates

- **Small Updates for .rpm Installs:** Ixo installed from the .rpm (Fedora) downloaded the full ~171 MB package for every update. It now downloads the ~17 MB update and asks once for administrator rights (pkexec) to put the changed files in `/opt/ixo`, then starts again as you. The .rpm package also no longer strips Chromium's files, which had kept small updates from ever matching; .rpm installs older than 1.5.3 download the full package once more.

### Contributors

- [@iReexus](https://github.com/iReexus)
- [@ryhndastra](https://github.com/ryhndastra)

## [1.5.2] - 2026-12-21

Cleaner YouTube homepage grids with zero empty ad slots, faster idle startup memory trim with safe
Linux zram/swap reclaim, harder minimize-restore protection, and quieter Linux Wayland logs.

### Fixes

- **YouTube Homepage Ad-Slot Backfill:** Blocked homepage feed ads (`adSlotRenderer`, `inFeedAdLayoutRenderer`, `displayAdRenderer`, promoted cards, and masthead banners) are now stripped at the JSON layer before layout runs, and removed slots above full-width shelves (such as Shorts) are automatically backfilled with the next real video card so rows stay completely full. Watch sidebar and search ad slots are pruned as well, and player/mid-roll ad blocking remains strictly enforced.
- **Extra Restore-After-Minimize Protection:** Alongside the `v1.5.1` `Resized(0×0)` fix, `CefViewport::update` now ignores minimized `0×0` bounds and immediately restores viewport dimensions on `Window::Focused` so pages never get stuck squeezed in a corner on Windows.
- **Quiet Linux Wayland / Compatibility Logs:** Appended `Vulkan` to Linux `--disable-features` when running Compatibility Mode or `--ozone-platform=wayland`, silencing Chromium's Wayland+Vulkan startup error.

### Performance

- **Startpage-Only Startup Memory Trim:** Triggers a single lightweight working-set trim ~2 seconds after launch when Ixo opens with no live webviews (Startpage / internal UI only). When session restore opens directly into an active website, the trim is skipped.
- **Safe Linux zram / Swap Reclaim:** `trim_os_working_sets()` now reclaims cold memory through `cgroup v2 memory.reclaim` strictly when running inside a dedicated Ixo scope/service, falling back safely to `madvise(MADV_PAGEOUT)` on own anonymous pages and `malloc_trim(0)`.

### Contributors

- [@ryhndastra](https://github.com/ryhndastra)
- [@iReexus](https://github.com/iReexus)

## [1.5.1] - 2026-12-20

Small updates now work for Ixo installed in Program Files, and pages fill the window again
right after restoring from minimize on Windows.

### Fixes

- **Small Updates in Program Files:** An Ixo installed for all users lives in `C:\Program Files\Ixo`, which a normal user cannot write to, so the updater skipped the ~15 MB `.ixopack` and downloaded the 145 MB installer for every update. The small update is now downloaded and checked as usual, and after Ixo closes, Windows asks once for administrator rights (the same prompt the installer shows) to swap the files; Ixo then starts again as you, not as administrator. Declining the prompt changes nothing, and the update is offered again later. This takes effect for updates after 1.5.1, because the updater that runs is the one already installed.
- **Restore After Minimize:** Windows reports a minimized window as 0×0. Ixo laid the page out for that size, which shrank it to 200×160, and after restoring the page stayed squeezed in a corner for up to two seconds until Ixo noticed the window was back. A minimized window now keeps its last size, and the page is shown at full size as soon as the window is restored.

## [1.5.0] - 2026-12-20

Downloads now show themselves starting, the Web Store's own install button works, and Ixo uses
less memory, with Linux memory counted honestly.

### New

- **See Your Download Start:** When a download starts, an icon of the file with its type (PDF, ZIP and so on) pops up in the middle of the page, arcs over to the toolbar's download button with a small bounce and lands there as the circular progress ring. A quick download shows its check mark once the icon has landed. The icon finds the button wherever the toolbar puts it (sidebar on either side or horizontal tabs), and there is no animation while Ixo is minimized.

### Fixes

- **Add to Chrome Works in Ixo:** On a Chrome Web Store extension page, the store's own `Add to Chrome` button called Chromium's built-in installer, which needs a Chrome window that Ixo does not have, and Ixo closed on Linux. The button now hands the extension to Ixo's installer, the same one the `Add to Ixo` toolbar button uses (it downloads the package and checks its signature), and opens the Extensions page with the progress. Ixo only accepts the request from the store page of that same extension.
- **Run Log Kept When a Link Opens Ixo:** Opening a link from another app while Ixo was running started a second Ixo for a moment, and that start wiped the running Ixo's `ixo.log`. The log is now only started after the link has been handed over.

### Performance

- **Camera Service Closes When Unused:** Chromium's Video Capture Service stays running after a site has looked for a camera, even when nothing uses it. Ixo now closes it when no tab has used the camera, microphone or screen sharing for a minute; Chromium starts it again the next time a site asks. If it keeps coming straight back, Ixo leaves it running.
- **Lighter Interface:** Ixo's interface reserved a 2048×2048 image atlas for icons, favicons and tab previews, created with two layers on OpenGL: 32 MB before any image was drawn. It is now 1024×1024 (8 MB on OpenGL, 4 MB on Vulkan, Metal and DirectX). On Linux with software graphics, Ixo Core went from 112 MB to 88 MB with one tab.

### Task Manager

- **Honest Memory on Linux:** Ixo's Task Manager on Linux counted proportional set size, which includes the program files (`libcef.so` and other libraries) that the system shares between processes. It now counts only each process's own memory (anonymous and shared memory), the same way Windows and Chrome count it. Ixo Core dropped from 229 MB to 113 MB in the same session, and the total from 540 MB to 270 MB.

## [1.4.2] - 2026-12-19

Fixes typing lag in pages such as WhatsApp Web, and Ixo failing to open after an interrupted update.

### Fixes

- **No More Typing Lag:** Each key used to pass through Ixo's own window as two or three messages, and every one of them rebuilt the whole browser interface before the page saw the key. Typing in heavy pages such as WhatsApp Web lagged on slower laptops. Plain typing now goes straight to the page, the same way the mouse wheel already did, and the page's answer is drawn as soon as it paints. Shortcuts, copy and paste are unchanged.
- **Ixo Always Opens:** Opening Ixo first hands off to an Ixo that is already running, and the new start exited as soon as anything accepted the connection. After Ixo was closed by force (for example by the installer during an update), its leftover port file could point at another program or at a stuck Ixo, so every start closed at once without a window. The running Ixo now answers once it has taken the request, a new start only exits on that answer, and a stale port file is removed.
- **Installer Restarts Ixo as You:** For an install for all users the update installer runs as administrator, and its silent restart opened Ixo as administrator too, where later starts from the Start menu could not reach it. The restart now runs as the signed-in user.
- **Arch Linux (AUR):** On Arch with the `rpm` tool installed, an `ixo-bin` install from the AUR was taken for an `.rpm` install, so Ixo downloaded the 172 MB `.rpm` and would have installed it over files pacman owns. Ixo now asks pacman first; AUR installs show the new version with the command to update (`yay -Syu ixo-bin` or paru) and never download or install anything themselves.

### Diagnostics

- **Run Log:** `ixo.log` in Ixo's data folder (`%LOCALAPPDATA%\ixo` on Windows) records how far a start got, why Ixo closed and any crash with its details; the previous run is kept as `ixo.prev.log`. Chromium's own log is now written to `chromium.log` there too, because the folder next to `ixo.exe` is not writable in Program Files. If Chromium cannot start, Ixo shows a message saying how to end a leftover `ixo.exe` instead of closing without a word.

### Build

- **CI on Node 24:** The cache and artifact actions moved to their Node 24 versions, which ends the `punycode` deprecation warnings in the CI logs, and the unused-import warnings in the Windows and macOS builds are gone.

## [1.4.1] - 2026-12-19

Fixes Google sign-in and sign-in popups such as Google Colab's.

### Fixes

- **Google Sign-In Works Again:** Google refused to sign in with "Couldn't sign you in. This browser or app may not be secure." Since 1.3.5 Ixo talks to its engine over a private DevTools pipe, and Chromium treats that as a browser under automation and sets `navigator.webdriver` to true. Ixo now turns that flag off, so it reports itself like any normal browser. Ixo's own DevTools connection keeps working.
- **Sign-In Popups Stay Connected:** Ixo used to reopen every popup's address in a fresh tab, which cut the popup's link back to the page that opened it. Sign-in popups (Google Colab's `auth.authenticate_user()`, "Sign in with Google", GitHub, Microsoft and others) finished signing in but the page never got the result, so Colab reported "credential propagation was unsuccessful". These popups now open as Ixo tabs created by Chromium itself, keep `window.opener`, and close themselves when they are done.

### Windows

- **Ixo as Publisher:** `ixo.exe` and the Setup program carry version details with **Ixo** as the company and product name, and the installer lists Ixo as the publisher. Windows still shows "Unknown publisher" in its security prompt until the files are signed with a code-signing certificate issued to Ixo; CI now signs both files automatically once that certificate is added as a secret, and stops the build if signing was asked for but cannot run.

## [1.4.0] - 2026-12-19

The biggest update since 1.3: updates you can see and that are about 10x smaller, Chrome Web
Store extensions you can find and add from Ixo, trackpad swipe navigation, and nothing sent to
Google.

### New

- **Updates You Can See:** When a new version is found, Ixo shows a prompt with the version, its What's New notes and `Update now` / `Later` (Later hides it until the next start). The startup check retries after 30 seconds, 2 minutes and 5 minutes when the network is not ready yet (previously one failed check waited 15 minutes). A background download shows its progress in the toolbar (`Updating 42%`) and continues where it stopped if Ixo was closed or the connection dropped. Release builds now put the What's New notes into `latest.json`.
- **Much Smaller Updates:** Windows (installer and portable) and Linux `.tar.gz` installs download a ~15 MB `.ixopack` with only Ixo's own files when every Chromium/CEF file already matches the release's per-file SHA-256 list, instead of the 151–214 MB full package. Files are unpacked and verified in a staging folder and swapped after Ixo exits, with backups and rollback; anything unusual falls back to the full package. `.deb`/`.rpm`, AppImage and macOS keep full updates.
- **Trackpad Swipe Navigation:** Two-finger swipe right goes Back and swipe left goes Forward, with an arrow at the page edge. It only navigates when nothing under the pointer can scroll further that way, so wide tables, carousels and sideways-scrolling pages keep working. Pinch zoom and mouse wheel notches are ignored.
- **Find and Add Chrome Extensions:** The Extensions page lists popular Chrome Web Store extensions (uBlock Origin Lite, Dark Reader, Bitwarden, 1Password, Privacy Badger, SponsorBlock and more) with one-click `Add`, and a search box that filters them and the built-in gallery. `Search Chrome Web Store` opens the store in a tab, and on any extension's store page an `Add to Ixo` button appears in the toolbar. Ixo has no extension toolbar, so each Chrome extension gets an `Open` button that shows its popup or options page in a tab. Chrome extensions start after Ixo restarts.
- **Verified Web Store Installs:** Before unpacking, Ixo checks that a Web Store package is for the requested extension and is signed by that extension's own key (CRX3). The key is kept in the manifest so the extension keeps its real Web Store ID, which extensions need for messaging and sign-in.

### Privacy

- **Nothing Sent to Google:** Chromium's built-in Google Safe Browsing is switched off in the profile (it reported finished downloads to `sb-ssl.google.com`), and the favicon fallback through `www.google.com/s2/favicons` is removed. Ixo's on-device site lists and local download check stay on.

### Fixes

- **Load Unpacked No Longer Freezes Ixo:** `Load Unpacked (MV3)` opened its folder picker inside the window's update loop, which froze Ixo. The picker, and the ones for userscripts, wallpaper, the downloads folder and bookmark and password import/export, now run on their own thread. Unpacked extensions are copied in the background, `manifest.json` is found one folder down, and copies stop at 256 MB.

### Docs

- **Sharper README and Launch Film:** README badges, How it works, Ixo compared, Contributing, an animated banner and a 40-second 1080p60 launch film built from real Ixo screens.

## [1.3.6] - 2026-12-19

- **Malware Check Without an API Key:** Finished downloads are checked on-device. Ixo flags programs disguised as documents or photos (double extensions like `foto.jpg.apk`, a `.pdf`/`.jpg` whose bytes are a Windows program or Android app, right-to-left filename tricks) and asks the installed antivirus for a verdict: Microsoft Defender (`MpCmdRun.exe`) on Windows, ClamAV (`clamdscan`, or `clamscan` for files that can carry code) on Linux. macOS files get the quarantine flag so Gatekeeper/XProtect check them on first open. Nothing leaves the machine; the VirusTotal key is optional.

## [1.3.5] - 2026-12-19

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

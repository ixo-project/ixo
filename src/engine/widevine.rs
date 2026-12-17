//! Widevine CDM discovery, staging, and on-demand installation for protected DRM playback.
//!
//! Uses Chromium's standard Linux hint file mechanism:
//! `<cef_profile>/WidevineCdm/latest-component-updated-widevine-cdm`
//! containing `{"Path": "<cef_profile>/WidevineCdm/<version>"}`.
//!
//! No Widevine binaries are bundled with Ixo. On Linux, Ixo can reuse an existing
//! local CDM installation or fetch the official package directly from the upstream
//! component update endpoint with SHA-256 verification.

#[cfg(any(target_os = "linux", test))]
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(any(target_os = "linux", test))]
const WIDEVINE_DIR_NAME: &str = "WidevineCdm";
#[cfg(any(target_os = "linux", test))]
const HINT_FILE_NAME: &str = "latest-component-updated-widevine-cdm";
#[cfg(target_os = "linux")]
const WIDEVINE_APP_ID: &str = "oimompecagnajdejgnnjijobebaeigek";
#[cfg(target_os = "linux")]
const OMAHA_UPDATE_URL: &str = "https://update.googleapis.com/service/update2/json";
#[cfg(target_os = "linux")]
const MAX_WIDEVINE_CRX_BYTES: u64 = 48 * 1024 * 1024;
#[cfg(target_os = "linux")]
const MIN_CDM_SO_BYTES: u64 = 1024 * 1024;

static WIDEVINE_LOADED_AT_BOOT: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidevineStatus {
    /// Widevine CDM is staged and hinted in `<profile_dir>/WidevineCdm/`.
    Ready {
        version: String,
        loaded_in_session: bool,
    },
    /// DRM is enabled in config, but no Widevine CDM binary is installed yet.
    NotInstalled,
    /// DRM playback is turned off in Settings.
    Disabled,
    /// Platform requires a commercially signed VMP host binary (Windows/macOS).
    UnsupportedPlatform,
}

impl WidevineStatus {
    pub fn summary_text(&self) -> String {
        match self {
            WidevineStatus::Ready {
                version,
                loaded_in_session: true,
            } => format!("Active (Widevine CDM v{version})"),
            WidevineStatus::Ready {
                version,
                loaded_in_session: false,
            } => format!("Installed (Widevine CDM v{version}) — restart Ixo to activate"),
            WidevineStatus::NotInstalled => {
                "Not installed — click Install to detect or fetch Widevine CDM".to_string()
            }
            WidevineStatus::Disabled => {
                if WIDEVINE_LOADED_AT_BOOT.load(Ordering::Acquire) {
                    "Disabled — takes effect after restarting Ixo".to_string()
                } else {
                    "Disabled".to_string()
                }
            }
            WidevineStatus::UnsupportedPlatform => {
                "Requires a signed VMP host license on this OS (H.264/AAC/HEVC playback is built in)"
                    .to_string()
            }
        }
    }
}

pub fn default_profile_dir() -> PathBuf {
    crate::storage::data_dir().join("cef_profile")
}

pub fn loaded_at_boot() -> bool {
    WIDEVINE_LOADED_AT_BOOT.load(Ordering::Acquire)
}

#[cfg(any(target_os = "linux", test))]
fn platform_arch_subdir() -> Option<&'static str> {
    #[cfg(target_arch = "x86_64")]
    {
        Some("linux_x64")
    }
    #[cfg(target_arch = "aarch64")]
    {
        Some("linux_arm64")
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        None
    }
}

#[cfg(target_os = "linux")]
fn omaha_arch_tuple() -> Option<(&'static str, &'static str, &'static str)> {
    #[cfg(target_arch = "x86_64")]
    {
        Some(("x64", "x86-64", "x86_64"))
    }
    #[cfg(target_arch = "aarch64")]
    {
        Some(("arm64", "arm", "arm64"))
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        None
    }
}

#[cfg(any(target_os = "linux", test))]
fn hint_file_path(profile_dir: &Path) -> PathBuf {
    profile_dir.join(WIDEVINE_DIR_NAME).join(HINT_FILE_NAME)
}

#[cfg(any(target_os = "linux", test))]
fn read_hint_target(hint_path: &Path) -> Option<PathBuf> {
    let raw = fs::read_to_string(hint_path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let target = val.get("Path")?.as_str()?.trim();
    if target.is_empty() {
        return None;
    }
    Some(PathBuf::from(target))
}

#[cfg(any(target_os = "linux", test))]
fn write_hint_file_atomic(profile_dir: &Path, target_dir: &Path) -> Result<(), String> {
    let wv_root = profile_dir.join(WIDEVINE_DIR_NAME);
    fs::create_dir_all(&wv_root).map_err(|e| format!("Failed to create Widevine directory: {e}"))?;
    let hint_path = wv_root.join(HINT_FILE_NAME);
    let tmp_path = wv_root.join(format!("{HINT_FILE_NAME}.tmp"));
    let payload = serde_json::json!({
        "Path": target_dir.to_string_lossy().as_ref(),
    });
    let json = serde_json::to_string(&payload)
        .map_err(|e| format!("Failed to serialize Widevine hint: {e}"))?;
    fs::write(&tmp_path, json).map_err(|e| format!("Failed to write Widevine hint: {e}"))?;
    fs::rename(&tmp_path, &hint_path)
        .map_err(|e| format!("Failed to finalize Widevine hint: {e}"))?;
    Ok(())
}

#[cfg(any(target_os = "linux", test))]
fn remove_hint_file(profile_dir: &Path) {
    let _ = fs::remove_file(hint_file_path(profile_dir));
}

#[cfg(any(target_os = "linux", test))]
fn validate_chromium_cdm_dir_with_min_size(dir: &Path, min_so_bytes: u64) -> Option<String> {
    let arch_dir = platform_arch_subdir()?;
    let manifest_path = dir.join("manifest.json");
    let so_path = dir
        .join("_platform_specific")
        .join(arch_dir)
        .join("libwidevinecdm.so");
    if !manifest_path.is_file() || !so_path.is_file() {
        return None;
    }
    let meta = fs::metadata(&so_path).ok()?;
    if meta.len() < min_so_bytes {
        return None;
    }
    let raw = fs::read_to_string(&manifest_path).ok()?;
    let parsed: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let version = parsed.get("version")?.as_str()?.trim();
    if version.is_empty() {
        return None;
    }
    // Ensure this is a Chromium CDM manifest (contains x-cdm-module-versions & x-cdm-interface-versions).
    if parsed.get("x-cdm-module-versions").is_none()
        || parsed.get("x-cdm-interface-versions").is_none()
    {
        return None;
    }
    Some(version.to_string())
}

#[cfg(target_os = "linux")]
fn validate_chromium_cdm_dir(dir: &Path) -> Option<String> {
    validate_chromium_cdm_dir_with_min_size(dir, MIN_CDM_SO_BYTES)
}

#[cfg(any(target_os = "linux", test))]
fn parse_version_tuple(ver: &str) -> Vec<u32> {
    ver.split('.')
        .map(|part| part.parse::<u32>().unwrap_or(0))
        .collect()
}

#[cfg(any(target_os = "linux", test))]
fn set_executable_perms(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

#[cfg(any(target_os = "linux", test))]
fn find_best_staged_in_profile(profile_dir: &Path, min_so_bytes: u64) -> Option<(String, PathBuf)> {
    let wv_root = profile_dir.join(WIDEVINE_DIR_NAME);
    let entries = fs::read_dir(&wv_root).ok()?;
    let mut best: Option<(Vec<u32>, String, PathBuf)> = None;
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        if let Some(ver) = validate_chromium_cdm_dir_with_min_size(&p, min_so_bytes) {
            let key = parse_version_tuple(&ver);
            let replace = match &best {
                None => true,
                Some((best_key, _, _)) => key > *best_key,
            };
            if replace {
                best = Some((key, ver, p));
            }
        }
    }
    best.map(|(_, ver, path)| (ver, path))
}

#[cfg(any(target_os = "linux", test))]
fn sanitize_version_dir_name(version: &str) -> String {
    let cleaned: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .collect();
    if cleaned.is_empty() {
        "staged".to_string()
    } else {
        cleaned
    }
}

#[cfg(any(target_os = "linux", test))]
fn stage_from_chromium_dir(
    profile_dir: &Path,
    src_dir: &Path,
    min_so_bytes: u64,
) -> Result<(String, PathBuf), String> {
    let arch_dir = platform_arch_subdir()
        .ok_or_else(|| "Unsupported CPU architecture for Widevine CDM".to_string())?;
    let version = validate_chromium_cdm_dir_with_min_size(src_dir, min_so_bytes)
        .ok_or_else(|| "Source directory does not contain a valid Widevine CDM".to_string())?;
    let dest_name = sanitize_version_dir_name(&version);
    let wv_root = profile_dir.join(WIDEVINE_DIR_NAME);
    let dest_dir = wv_root.join(&dest_name);
    let tmp_dir = wv_root.join(format!(".staging-{dest_name}-{}", std::process::id()));

    let _ = fs::remove_dir_all(&tmp_dir);
    let dest_arch = tmp_dir.join("_platform_specific").join(arch_dir);
    fs::create_dir_all(&dest_arch)
        .map_err(|e| format!("Failed to create Widevine staging folder: {e}"))?;

    let src_manifest = src_dir.join("manifest.json");
    let src_so = src_dir
        .join("_platform_specific")
        .join(arch_dir)
        .join("libwidevinecdm.so");
    let dst_so = dest_arch.join("libwidevinecdm.so");

    fs::copy(&src_manifest, tmp_dir.join("manifest.json"))
        .map_err(|e| format!("Failed to copy Widevine manifest: {e}"))?;
    fs::copy(&src_so, &dst_so).map_err(|e| format!("Failed to copy libwidevinecdm.so: {e}"))?;
    set_executable_perms(&dst_so);

    let src_license = src_dir.join("LICENSE");
    if src_license.is_file() {
        let _ = fs::copy(&src_license, tmp_dir.join("LICENSE"));
    }

    if dest_dir.exists() {
        let _ = fs::remove_dir_all(&dest_dir);
    }
    fs::rename(&tmp_dir, &dest_dir).map_err(|e| {
        let _ = fs::remove_dir_all(&tmp_dir);
        format!("Failed to finalize Widevine CDM directory: {e}")
    })?;
    write_hint_file_atomic(profile_dir, &dest_dir)?;
    Ok((version, dest_dir))
}

#[cfg(any(target_os = "linux", test))]
fn stage_from_standalone_so(
    profile_dir: &Path,
    src_so: &Path,
    version: &str,
    min_so_bytes: u64,
) -> Result<(String, PathBuf), String> {
    let arch_dir = platform_arch_subdir()
        .ok_or_else(|| "Unsupported CPU architecture for Widevine CDM".to_string())?;
    let meta = fs::metadata(src_so)
        .map_err(|e| format!("Unable to inspect libwidevinecdm.so: {e}"))?;
    if !meta.is_file() || meta.len() < min_so_bytes {
        return Err("Candidate libwidevinecdm.so is invalid or too small".to_string());
    }

    let version = if version.trim().is_empty() {
        "4.10.2891.0"
    } else {
        version.trim()
    };
    let dest_name = sanitize_version_dir_name(version);
    let wv_root = profile_dir.join(WIDEVINE_DIR_NAME);
    let dest_dir = wv_root.join(&dest_name);
    let tmp_dir = wv_root.join(format!(".staging-gmp-{dest_name}-{}", std::process::id()));

    let _ = fs::remove_dir_all(&tmp_dir);
    let dest_arch = tmp_dir.join("_platform_specific").join(arch_dir);
    fs::create_dir_all(&dest_arch)
        .map_err(|e| format!("Failed to create Widevine staging folder: {e}"))?;

    let dst_so = dest_arch.join("libwidevinecdm.so");
    fs::copy(src_so, &dst_so).map_err(|e| format!("Failed to copy libwidevinecdm.so: {e}"))?;
    set_executable_perms(&dst_so);

    let arch_short = if arch_dir == "linux_arm64" {
        "arm64"
    } else {
        "x64"
    };
    let manifest = serde_json::json!({
        "manifest_version": 2,
        "name": "WidevineCdm",
        "description": "Widevine Content Decryption Module",
        "version": version,
        "minimum_chrome_version": "68.0.3430.0",
        "x-cdm-module-versions": "4",
        "x-cdm-interface-versions": "10",
        "x-cdm-host-versions": "10,11",
        "x-cdm-codecs": "vp8,vp09,avc1,av01",
        "x-cdm-persistent-license-support": false,
        "x-cdm-supported-encryption-schemes": ["cenc", "cbcs"],
        "platforms": [
            {
                "os": "linux",
                "arch": arch_short,
                "sub_package_path": format!("_platform_specific/{arch_dir}/")
            }
        ]
    });
    let manifest_str = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Failed to generate Widevine manifest: {e}"))?;
    fs::write(tmp_dir.join("manifest.json"), manifest_str)
        .map_err(|e| format!("Failed to write Widevine manifest: {e}"))?;

    if dest_dir.exists() {
        let _ = fs::remove_dir_all(&dest_dir);
    }
    fs::rename(&tmp_dir, &dest_dir).map_err(|e| {
        let _ = fs::remove_dir_all(&tmp_dir);
        format!("Failed to finalize Widevine CDM directory: {e}")
    })?;
    write_hint_file_atomic(profile_dir, &dest_dir)?;
    Ok((version.to_string(), dest_dir))
}

#[cfg(target_os = "linux")]
fn stage_from_local_browsers(profile_dir: &Path) -> Option<(String, PathBuf)> {
    // 1. Reuse already-staged copy inside Ixo's own profile if present.
    if let Some((ver, dir)) = find_best_staged_in_profile(profile_dir, MIN_CDM_SO_BYTES) {
        if write_hint_file_atomic(profile_dir, &dir).is_ok() {
            return Some((ver, dir));
        }
    }

    let mut chromium_candidates: Vec<PathBuf> = Vec::new();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let xdg_config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".config")));

    // 2. Check existing user-profile hint files from installed Chromium-family browsers.
    if let Some(cfg_dir) = &xdg_config {
        for rel in [
            "google-chrome/WidevineCdm",
            "google-chrome-beta/WidevineCdm",
            "google-chrome-unstable/WidevineCdm",
            "chromium/WidevineCdm",
            "BraveSoftware/Brave-Browser/WidevineCdm",
            "vivaldi/WidevineCdm",
            "microsoft-edge/WidevineCdm",
            "opera/WidevineCdm",
        ] {
            let base = cfg_dir.join(rel);
            if let Some(hinted) = read_hint_target(&base.join(HINT_FILE_NAME)) {
                chromium_candidates.push(hinted);
            }
            chromium_candidates.push(base);
        }
    }

    // 3. Check standard system-wide installations.
    for sys in [
        "/opt/google/chrome/WidevineCdm",
        "/opt/google/chrome-beta/WidevineCdm",
        "/opt/google/chrome-unstable/WidevineCdm",
        "/opt/brave.com/brave/WidevineCdm",
        "/opt/vivaldi/WidevineCdm",
        "/opt/microsoft/msedge/WidevineCdm",
        "/usr/lib/chromium/WidevineCdm",
        "/usr/lib64/chromium/WidevineCdm",
        "/usr/lib/chromium-browser/WidevineCdm",
        "/usr/lib/widevine/WidevineCdm",
    ] {
        chromium_candidates.push(PathBuf::from(sys));
    }

    // Pick the newest valid Chromium CDM across all detected directories.
    let mut best_chromium: Option<(Vec<u32>, PathBuf)> = None;
    for candidate in chromium_candidates {
        if let Some(ver) = validate_chromium_cdm_dir(&candidate) {
            let key = parse_version_tuple(&ver);
            if best_chromium.as_ref().map(|(k, _)| key > *k).unwrap_or(true) {
                best_chromium = Some((key, candidate));
            }
            continue;
        }
        if let Ok(entries) = fs::read_dir(&candidate) {
            for entry in entries.flatten() {
                let sub = entry.path();
                if sub.is_dir() {
                    if let Some(ver) = validate_chromium_cdm_dir(&sub) {
                        let key = parse_version_tuple(&ver);
                        if best_chromium.as_ref().map(|(k, _)| key > *k).unwrap_or(true) {
                            best_chromium = Some((key, sub));
                        }
                    }
                }
            }
        }
    }
    if let Some((_, best_dir)) = best_chromium {
        if let Ok(staged) = stage_from_chromium_dir(profile_dir, &best_dir, MIN_CDM_SO_BYTES) {
            return Some(staged);
        }
    }

    // 4. Fallback: check existing Firefox GMP Widevine directories on disk.
    let mut gmp_roots: Vec<PathBuf> = Vec::new();
    if let Some(h) = &home {
        gmp_roots.push(h.join(".mozilla").join("firefox"));
    }
    if let Some(cfg_dir) = &xdg_config {
        gmp_roots.push(cfg_dir.join("mozilla").join("firefox"));
    }
    let mut best_gmp: Option<(Vec<u32>, String, PathBuf)> = None;
    for root in gmp_roots {
        let Ok(profiles) = fs::read_dir(&root) else {
            continue;
        };
        for prof in profiles.flatten() {
            let gmp_dir = prof.path().join("gmp-widevinecdm");
            let Ok(versions) = fs::read_dir(&gmp_dir) else {
                continue;
            };
            for ver_entry in versions.flatten() {
                let vdir = ver_entry.path();
                let so = vdir.join("libwidevinecdm.so");
                if !so.is_file() {
                    continue;
                }
                let Ok(meta) = fs::metadata(&so) else {
                    continue;
                };
                if meta.len() < MIN_CDM_SO_BYTES {
                    continue;
                }
                let ver_str = ver_entry.file_name().to_string_lossy().to_string();
                let key = parse_version_tuple(&ver_str);
                if best_gmp.as_ref().map(|(k, _, _)| key > *k).unwrap_or(true) {
                    best_gmp = Some((key, ver_str, so));
                }
            }
        }
    }
    if let Some((_, ver_str, so_path)) = best_gmp {
        if let Ok(staged) = stage_from_standalone_so(profile_dir, &so_path, &ver_str, MIN_CDM_SO_BYTES)
        {
            return Some(staged);
        }
    }

    None
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct OmahaPackageInfo {
    version: String,
    urls: Vec<String>,
    sha256: String,
}

#[cfg(any(target_os = "linux", test))]
fn parse_omaha_response(body: &str) -> Result<OmahaPackageInfo, String> {
    let trimmed = body
        .trim_start()
        .strip_prefix(")]}'")
        .unwrap_or(body)
        .trim_start();
    let root: serde_json::Value =
        serde_json::from_str(trimmed).map_err(|e| format!("Invalid update response JSON: {e}"))?;
    let app = root
        .pointer("/response/app/0")
        .ok_or_else(|| "Missing app entry in Widevine update response".to_string())?;
    let check = app
        .get("updatecheck")
        .ok_or_else(|| "Missing updatecheck in Widevine response".to_string())?;
    let status = check
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    if status != "ok" {
        return Err(format!("Widevine update server returned status '{status}'"));
    }
    let version = check
        .pointer("/manifest/version")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Missing version in Widevine manifest".to_string())?
        .to_string();
    let pkg = check
        .pointer("/manifest/packages/package/0")
        .ok_or_else(|| "Missing package metadata in Widevine manifest".to_string())?;
    let name = pkg
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Missing package filename".to_string())?;
    let sha256 = pkg
        .get("hash_sha256")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| "Missing valid SHA-256 digest in update manifest".to_string())?;

    let mut urls = Vec::new();
    if let Some(arr) = check.pointer("/urls/url").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(base) = item.get("codebase").and_then(|v| v.as_str()) {
                if base.starts_with("https://") {
                    let full = if base.ends_with('/') {
                        format!("{base}{name}")
                    } else {
                        format!("{base}/{name}")
                    };
                    if !urls.contains(&full) {
                        urls.push(full);
                    }
                }
            }
        }
    }
    if urls.is_empty() {
        return Err("No HTTPS download mirrors returned for Widevine CDM".to_string());
    }
    Ok(OmahaPackageInfo {
        version,
        urls,
        sha256,
    })
}

#[cfg(target_os = "linux")]
fn download_official_widevine(profile_dir: &Path) -> Result<(String, PathBuf), String> {
    let (arch, nacl_arch, os_arch) = omaha_arch_tuple()
        .ok_or_else(|| "Unsupported CPU architecture for Widevine CDM".to_string())?;
    let arch_dir = platform_arch_subdir()
        .ok_or_else(|| "Unsupported CPU architecture for Widevine CDM".to_string())?;

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout_read(std::time::Duration::from_secs(90))
        .redirects(6)
        .resolver(|addr: &str| {
            let mut addrs: Vec<std::net::SocketAddr> =
                std::net::ToSocketAddrs::to_socket_addrs(addr)?.collect();
            addrs.sort_by_key(|a| a.is_ipv6());
            Ok(addrs)
        })
        .build();

    let req_body = serde_json::json!({
        "request": {
            "@os": "linux",
            "@updater": "chromiumcrx",
            "acceptformat": "crx3,puff",
            "app": [{
                "appid": WIDEVINE_APP_ID,
                "enabled": true,
                "updatecheck": {},
                "version": "0.0.0.0"
            }],
            "arch": arch,
            "dedup": "cr",
            "nacl_arch": nacl_arch,
            "os": {
                "arch": os_arch,
                "platform": "Linux"
            },
            "prodversion": "140.0.7339.128",
            "protocol": "3.1",
            "updaterversion": "140.0.7339.128"
        }
    });

    let body_str = serde_json::to_string(&req_body)
        .map_err(|e| format!("Failed to encode update request: {e}"))?;
    let resp = agent
        .post(OMAHA_UPDATE_URL)
        .set("Content-Type", "application/json")
        .send_string(&body_str)
        .map_err(|e| format!("Failed to contact Widevine update server: {e}"))?;
    let resp_text = resp
        .into_string()
        .map_err(|e| format!("Failed to read Widevine update response: {e}"))?;
    let info = parse_omaha_response(&resp_text)?;

    let mut crx_bytes: Option<Vec<u8>> = None;
    let mut last_err = String::new();
    for url in &info.urls {
        match agent.get(url).call() {
            Ok(dl) => {
                let mut buf = Vec::new();
                match std::io::Read::read_to_end(
                    &mut std::io::Read::take(dl.into_reader(), MAX_WIDEVINE_CRX_BYTES + 1),
                    &mut buf,
                ) {
                    Ok(_) if (buf.len() as u64) > MAX_WIDEVINE_CRX_BYTES => {
                        last_err = "Downloaded Widevine package exceeded size limit".to_string();
                    }
                    Ok(_) => {
                        let actual_sha = sha256_hex(&buf);
                        if actual_sha != info.sha256 {
                            last_err = format!(
                                "SHA-256 verification failed (expected {}, got {actual_sha})",
                                info.sha256
                            );
                            continue;
                        }
                        crx_bytes = Some(buf);
                        break;
                    }
                    Err(e) => {
                        last_err = format!("Download read error: {e}");
                    }
                }
            }
            Err(e) => {
                last_err = format!("Mirror error: {e}");
            }
        }
    }

    let crx = crx_bytes.ok_or_else(|| {
        if last_err.is_empty() {
            "Failed to download Widevine CDM package".to_string()
        } else {
            last_err
        }
    })?;
    let zip = crate::browser::extensions::crx_zip_payload(&crx)?;

    let dest_name = sanitize_version_dir_name(&info.version);
    let wv_root = profile_dir.join(WIDEVINE_DIR_NAME);
    let dest_dir = wv_root.join(&dest_name);
    let tmp_dir = wv_root.join(format!(".dl-{dest_name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("Failed to create Widevine extraction directory: {e}"))?;

    if let Err(e) = crate::browser::extensions::unzip_into(zip, &tmp_dir) {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(format!("Failed to extract Widevine archive: {e}"));
    }

    let so_path = tmp_dir
        .join("_platform_specific")
        .join(arch_dir)
        .join("libwidevinecdm.so");
    set_executable_perms(&so_path);

    let verified_version = match validate_chromium_cdm_dir(&tmp_dir) {
        Some(v) => v,
        None => {
            let _ = fs::remove_dir_all(&tmp_dir);
            return Err("Extracted Widevine archive is missing manifest or binary".to_string());
        }
    };

    if dest_dir.exists() {
        let _ = fs::remove_dir_all(&dest_dir);
    }
    fs::rename(&tmp_dir, &dest_dir).map_err(|e| {
        let _ = fs::remove_dir_all(&tmp_dir);
        format!("Failed to install Widevine CDM: {e}")
    })?;
    write_hint_file_atomic(profile_dir, &dest_dir)?;
    Ok((verified_version, dest_dir))
}

/// Inspects current Widevine CDM readiness for the Settings UI.
pub fn inspect_status(profile_dir: &Path, enabled: bool) -> WidevineStatus {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (profile_dir, enabled);
        WidevineStatus::UnsupportedPlatform
    }
    #[cfg(target_os = "linux")]
    {
        if !enabled {
            return WidevineStatus::Disabled;
        }
        if let Some(target) = read_hint_target(&hint_file_path(profile_dir)) {
            if let Some(version) = validate_chromium_cdm_dir(&target) {
                return WidevineStatus::Ready {
                    version,
                    loaded_in_session: loaded_at_boot(),
                };
            }
        }
        WidevineStatus::NotInstalled
    }
}

/// Runs before `cef::initialize()`. Purely local filesystem check (< 2ms, zero network I/O).
pub fn prepare_on_startup(profile_dir: &Path, enabled: bool) {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (profile_dir, enabled);
    }
    #[cfg(target_os = "linux")]
    {
        if !enabled {
            remove_hint_file(profile_dir);
            WIDEVINE_LOADED_AT_BOOT.store(false, Ordering::Release);
            return;
        }
        if let Some(target) = read_hint_target(&hint_file_path(profile_dir)) {
            if let Some(version) = validate_chromium_cdm_dir(&target) {
                WIDEVINE_LOADED_AT_BOOT.store(true, Ordering::Release);
                println!("[DRM] Widevine CDM v{version} active");
                return;
            }
        }
        if let Some((version, _)) = stage_from_local_browsers(profile_dir) {
            WIDEVINE_LOADED_AT_BOOT.store(true, Ordering::Release);
            println!("[DRM] Widevine CDM v{version} staged from local installation");
        } else {
            WIDEVINE_LOADED_AT_BOOT.store(false, Ordering::Release);
        }
    }
}

/// Applies the Settings DRM toggle immediately on disk (takes effect on next restart).
pub fn set_drm_enabled(profile_dir: &Path, enabled: bool) -> WidevineStatus {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (profile_dir, enabled);
        WidevineStatus::UnsupportedPlatform
    }
    #[cfg(target_os = "linux")]
    {
        if !enabled {
            remove_hint_file(profile_dir);
            return WidevineStatus::Disabled;
        }
        if let Some(target) = read_hint_target(&hint_file_path(profile_dir)) {
            if let Some(version) = validate_chromium_cdm_dir(&target) {
                return WidevineStatus::Ready {
                    version,
                    loaded_in_session: loaded_at_boot(),
                };
            }
        }
        if let Some((version, _)) = stage_from_local_browsers(profile_dir) {
            return WidevineStatus::Ready {
                version,
                loaded_in_session: loaded_at_boot(),
            };
        }
        WidevineStatus::NotInstalled
    }
}

/// Detects a locally installed Widevine CDM or downloads the official verified package.
/// Intended to be invoked on a background thread from Settings UI.
pub fn install_or_detect(profile_dir: &Path, force_download: bool) -> Result<WidevineStatus, String> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (profile_dir, force_download);
        Ok(WidevineStatus::UnsupportedPlatform)
    }
    #[cfg(target_os = "linux")]
    {
        if !force_download {
            if let Some((version, _)) = stage_from_local_browsers(profile_dir) {
                return Ok(WidevineStatus::Ready {
                    version,
                    loaded_in_session: loaded_at_boot(),
                });
            }
        }
        let (version, _) = download_official_widevine(profile_dir)?;
        Ok(WidevineStatus::Ready {
            version,
            loaded_in_session: loaded_at_boot(),
        })
    }
}

/// Minimal FIPS 180-4 SHA-256 implementation (zero external crate dependencies).
#[cfg(any(target_os = "linux", test))]
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let j = i * 4;
            w[i] = u32::from_be_bytes([chunk[j], chunk[j + 1], chunk[j + 2], chunk[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn test_parse_omaha_response_extracts_https_and_sha256() {
        let sample = r#")]}'
{"response":{"app":[{"appid":"oimompecagnajdejgnnjijobebaeigek","status":"ok","updatecheck":{"status":"ok","urls":{"url":[{"codebase":"http://insecure.example/"},{"codebase":"https://edgedl.me.gvt1.com/edgedl/release2/chrome_component/test/"},{"codebase":"https://dl.google.com/release2/chrome_component/test/"}]},"manifest":{"version":"4.10.3112.0","packages":{"package":[{"hash_sha256":"1bf1f200dcccd461b2d029d000d0fcf800f0571c932db31467b9d5d301e0a98f","name":"pkg.crx3"}]}}}}]}}"#;
        let info = parse_omaha_response(sample).expect("parse omaha");
        assert_eq!(info.version, "4.10.3112.0");
        assert_eq!(
            info.sha256,
            "1bf1f200dcccd461b2d029d000d0fcf800f0571c932db31467b9d5d301e0a98f"
        );
        assert_eq!(info.urls.len(), 2);
        assert!(info.urls.iter().all(|u| u.starts_with("https://")));
        assert_eq!(
            info.urls[0],
            "https://edgedl.me.gvt1.com/edgedl/release2/chrome_component/test/pkg.crx3"
        );
    }

    #[test]
    fn test_stage_and_hint_roundtrip() {
        let Some(arch_dir) = platform_arch_subdir() else {
            return;
        };
        let base = std::env::temp_dir().join(format!("ixo_widevine_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src_chromium = base.join("src_chromium");
        let src_so_dir = src_chromium.join("_platform_specific").join(arch_dir);
        fs::create_dir_all(&src_so_dir).unwrap();
        fs::write(
            src_chromium.join("manifest.json"),
            r#"{"version":"4.10.3112.0","x-cdm-module-versions":"4","x-cdm-interface-versions":"10"}"#,
        )
        .unwrap();
        fs::write(src_so_dir.join("libwidevinecdm.so"), vec![0x7f; 64]).unwrap();

        let profile = base.join("profile");
        let (ver, staged_dir) = stage_from_chromium_dir(&profile, &src_chromium, 32).unwrap();
        assert_eq!(ver, "4.10.3112.0");
        assert_eq!(
            read_hint_target(&hint_file_path(&profile)),
            Some(staged_dir.clone())
        );
        assert_eq!(
            find_best_staged_in_profile(&profile, 32),
            Some(("4.10.3112.0".to_string(), staged_dir))
        );

        remove_hint_file(&profile);
        assert_eq!(read_hint_target(&hint_file_path(&profile)), None);

        // Verify standalone .so staging generates a valid Chromium manifest
        let standalone = base.join("libwidevinecdm.so");
        fs::write(&standalone, vec![0x7f; 64]).unwrap();
        let (ver2, staged2) =
            stage_from_standalone_so(&profile, &standalone, "4.10.3050.0", 32).unwrap();
        assert_eq!(ver2, "4.10.3050.0");
        assert_eq!(
            validate_chromium_cdm_dir_with_min_size(&staged2, 32),
            Some("4.10.3050.0".to_string())
        );

        let _ = fs::remove_dir_all(&base);
    }
}

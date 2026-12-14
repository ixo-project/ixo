# Shoclaw Cross-Platform Packaging & Clean-Room Installers

Every packaging script in `packaging/` enforces a **clean-room build**:
1. Bundles **only** the compiled `shoclaw` binary, clean CEF runtime files, app icon, and OS integration metadata.
2. Runs an automated **privacy audit** that aborts the build if any local profile/testing files (`shoclaw.db*`, `config.toml`, `history.json*`, `bookmarks.json*`, `passwords.*`, `session.json`, `vault.key`, `cef_profile`) exist in the staging directory.
3. Guarantees every fresh installation launches directly into the **Shoclaw First-Run Onboarding** (`onboarding_completed = false`) with zero developer data.

## Local Builds

### Linux (`.tar.gz`, `.deb`, `.rpm`, `.AppImage`)
```bash
SHOCLAW_RELEASE_BUILD=1 CEF_PATH="$HOME/.local/share/cef" cargo build --release
bash packaging/linux/build-linux-packages.sh
```
Outputs are written to `dist/linux/`.

### Windows (`Setup.exe` Wizard via Inno Setup + Portable `.zip`)
```powershell
$env:SHOCLAW_RELEASE_BUILD = "1"
cargo build --release
pwsh packaging/windows/build-windows-installer.ps1
```
Outputs are written to `dist/windows/`.

### macOS (`Shoclaw.app` inside `.dmg`)
```bash
SHOCLAW_RELEASE_BUILD=1 cargo build --release
bash packaging/macos/build-macos-dmg.sh
```
Outputs are written to `dist/macos/`.

## Code Signing & Anti-False-Positive Trust (GitHub Actions Secrets)

Unsigned binaries can trigger Windows SmartScreen or macOS Gatekeeper warnings. All releases automatically publish `SHA256SUMS.txt`. To enable signed releases, add these repository secrets in GitHub Settings:

- **Windows (Authenticode / OV / Azure Trusted Signing):**
  - `WINDOWS_SIGN_PFX_BASE64`: Base64-encoded `.pfx` certificate
  - `WINDOWS_SIGN_PASSWORD`: Certificate password
- **macOS (Apple Developer ID + Notarization):**
  - `APPLE_SIGN_IDENTITY`: e.g. `Developer ID Application: Your Name (TEAMID)`
  - `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD`

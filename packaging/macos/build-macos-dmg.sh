#!/usr/bin/env bash
set -euo pipefail

# Clean-room macOS packager for Shoclaw Browser (Shoclaw.app + .dmg).
# Strictly bundles ONLY the release binary + clean CEF Framework + icon + Info.plist.
# NEVER includes ~/Library/Application Support/shoclaw user profile data.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-$(grep '^version' "$ROOT_DIR/Cargo.toml" | head -n1 | sed -E 's/.*"([^"]+)".*/\1/')}"
ARCH="$(uname -m)"
OUT_DIR="${OUT_DIR:-$ROOT_DIR/dist/macos}"
APP_DIR="$OUT_DIR/Shoclaw.app"
BIN_PATH="${BIN_PATH:-$ROOT_DIR/target/release/shoclaw}"

if [[ ! -f "$BIN_PATH" ]]; then
    echo "[Error] Release binary not found at $BIN_PATH" >&2
    exit 1
fi

find_cef_framework() {
    local search_roots=()
    [[ -n "${CEF_PATH:-}" ]] && search_roots+=("$CEF_PATH")
    search_roots+=(
        "$ROOT_DIR/.cef-sdk"
        "$HOME/.local/share/cef"
        "$HOME/Library/Application Support/cef"
        "$ROOT_DIR/target/release"
        "$ROOT_DIR/target/release/build"
    )
    for root in "${search_roots[@]}"; do
        [[ -d "$root" ]] || continue
        local found
        found="$(find "$root" -maxdepth 6 -name 'Chromium Embedded Framework.framework' -print -quit 2>/dev/null || true)"
        if [[ -n "$found" ]]; then
            echo "$found"
            return 0
        fi
    done
    return 1
}

CEF_FW="$(find_cef_framework || true)"
if [[ -z "$CEF_FW" || ! -d "$CEF_FW" ]]; then
    echo "[Error] Could not locate Chromium Embedded Framework.framework. Set CEF_PATH." >&2
    exit 1
fi

echo "[Package] Shoclaw v$VERSION (macOS $ARCH)"
rm -rf "$OUT_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Frameworks" "$APP_DIR/Contents/Resources"

# 1. Stage binary, Info.plist, and CEF framework
cp "$BIN_PATH" "$APP_DIR/Contents/MacOS/shoclaw"
chmod 755 "$APP_DIR/Contents/MacOS/shoclaw"
sed "s/@VERSION@/$VERSION/g" "$ROOT_DIR/packaging/macos/Info.plist" > "$APP_DIR/Contents/Info.plist"
cp -R "$CEF_FW" "$APP_DIR/Contents/Frameworks/"

# Generate .icns icon from assets/logo.png when sips + iconutil exist
if command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
    ICONSET="$OUT_DIR/shoclaw.iconset"
    mkdir -p "$ICONSET"
    for sz in 16 32 64 128 256 512; do
        sips -z "$sz" "$sz" "$ROOT_DIR/assets/logo.png" --out "$ICONSET/icon_${sz}x${sz}.png" >/dev/null
        dbl=$((sz * 2))
        sips -z "$dbl" "$dbl" "$ROOT_DIR/assets/logo.png" --out "$ICONSET/icon_${sz}x${sz}@2x.png" >/dev/null
    done
    iconutil -c icns "$ICONSET" -o "$APP_DIR/Contents/Resources/shoclaw.icns"
    rm -rf "$ICONSET"
fi

# 2. Clean-room privacy audit
FORBIDDEN_PATTERNS=(
    "shoclaw.db*" "config.toml" "history.json*" "bookmarks.json*"
    "bookmark_folders.json*" "passwords.*" "session.json"
    "site_prefs.json" "vault.key" "cef_profile" "downloads.json"
)
for pat in "${FORBIDDEN_PATTERNS[@]}"; do
    leaked="$(find "$APP_DIR" -name "$pat" -print -quit 2>/dev/null || true)"
    if [[ -n "$leaked" ]]; then
        echo "[FATAL] Clean-room audit failed! User data found in bundle: $leaked" >&2
        exit 1
    fi
done
echo "[Audit] Clean-room privacy check passed (0 user profile/test files bundled)."

# 3. Optional code signing (Developer ID Application)
if [[ -n "${APPLE_SIGN_IDENTITY:-}" ]]; then
    echo "[Sign] Signing Shoclaw.app with $APPLE_SIGN_IDENTITY..."
    codesign --force --deep --options runtime --timestamp --sign "$APPLE_SIGN_IDENTITY" "$APP_DIR"
fi

# 4. Create .dmg with /Applications drop link
DMG_STAGE="$OUT_DIR/dmg_stage"
mkdir -p "$DMG_STAGE"
cp -R "$APP_DIR" "$DMG_STAGE/"
ln -s /Applications "$DMG_STAGE/Applications"

DMG_PATH="$OUT_DIR/Shoclaw-${VERSION}-macos-${ARCH}.dmg"
hdiutil create -volname "Shoclaw Browser" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_PATH"
echo "[OK] Built $DMG_PATH"

# 5. Optional notarization (xcrun notarytool)
if [[ -n "${APPLE_ID:-}" && -n "${APPLE_TEAM_ID:-}" && -n "${APPLE_APP_PASSWORD:-}" ]]; then
    echo "[Notarize] Submitting $DMG_PATH to Apple notarytool..."
    xcrun notarytool submit "$DMG_PATH" \
        --apple-id "$APPLE_ID" \
        --team-id "$APPLE_TEAM_ID" \
        --password "$APPLE_APP_PASSWORD" \
        --wait
    xcrun stapler staple "$DMG_PATH"
fi

rm -rf "$DMG_STAGE" "$APP_DIR"
ls -lh "$OUT_DIR"

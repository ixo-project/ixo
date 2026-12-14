#!/usr/bin/env bash
set -euo pipefail

# Clean-room Linux packager for Shoclaw Browser (.tar.gz, .deb, .rpm, .AppImage).
# Strictly bundles ONLY the release binary + clean CEF runtime + icon + .desktop.
# NEVER includes ~/.config/shoclaw or ~/.local/share/shoclaw user profile data.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-$(grep '^version' "$ROOT_DIR/Cargo.toml" | head -n1 | sed -E 's/.*"([^"]+)".*/\1/')}"
ARCH="amd64"
RPM_ARCH="x86_64"
OUT_DIR="${OUT_DIR:-$ROOT_DIR/dist/linux}"
STAGE_DIR="$OUT_DIR/stage/shoclaw"
BIN_PATH="${BIN_PATH:-$ROOT_DIR/target/release/shoclaw}"

if [[ ! -f "$BIN_PATH" ]]; then
    echo "[Error] Release binary not found at $BIN_PATH. Build with SHOCLAW_RELEASE_BUILD=1 cargo build --release first." >&2
    exit 1
fi

find_cef_dir() {
    local search_roots=()
    [[ -n "${CEF_PATH:-}" ]] && search_roots+=("$CEF_PATH")
    search_roots+=(
        "$ROOT_DIR/.cef-sdk"
        "$HOME/.local/share/cef"
        "$ROOT_DIR/target/release"
        "$ROOT_DIR/target/release/build"
    )
    for root in "${search_roots[@]}"; do
        [[ -d "$root" ]] || continue
        local found
        found="$(find "$root" -maxdepth 5 -name 'libcef.so' -print -quit 2>/dev/null || true)"
        if [[ -n "$found" ]]; then
            dirname "$found"
            return 0
        fi
    done
    return 1
}

CEF_DIR="$(find_cef_dir || true)"
if [[ -z "$CEF_DIR" || ! -f "$CEF_DIR/libcef.so" ]]; then
    echo "[Error] Could not locate libcef.so. Set CEF_PATH to your CEF runtime directory." >&2
    exit 1
fi

echo "[Package] Shoclaw v$VERSION (Linux x86_64)"
echo "[Package] Binary:  $BIN_PATH"
echo "[Package] CEF dir: $CEF_DIR"

rm -rf "$OUT_DIR"
mkdir -p "$STAGE_DIR"

# 1. Stage binary + clean CEF runtime files ONLY
cp "$BIN_PATH" "$STAGE_DIR/shoclaw"
chmod 755 "$STAGE_DIR/shoclaw"

CEF_FILES=(
    libcef.so
    libEGL.so
    libGLESv2.so
    libvk_swiftshader.so
    libvulkan.so.1
    vk_swiftshader_icd.json
    chrome-sandbox
    icudtl.dat
    v8_context_snapshot.bin
    snapshot_blob.bin
    resources.pak
    chrome_100_percent.pak
    chrome_200_percent.pak
)

for f in "${CEF_FILES[@]}"; do
    if [[ -f "$CEF_DIR/$f" ]]; then
        cp -a "$CEF_DIR/$f" "$STAGE_DIR/$f"
    fi
done

if [[ -d "$CEF_DIR/locales" ]]; then
    cp -a "$CEF_DIR/locales" "$STAGE_DIR/locales"
fi

# Strip debug symbols from staged copies to keep installers compact
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$STAGE_DIR/shoclaw" 2>/dev/null || true
    if [[ "${SHOCLAW_STRIP_CEF:-1}" == "1" ]]; then
        strip --strip-unneeded "$STAGE_DIR/libcef.so" 2>/dev/null || true
    fi
fi

# 2. Clean-room privacy audit: abort if ANY personal/test data leaked into stage
FORBIDDEN_PATTERNS=(
    "shoclaw.db*"
    "config.toml"
    "history.json*"
    "bookmarks.json*"
    "bookmark_folders.json*"
    "passwords.*"
    "session.json"
    "site_prefs.json"
    "vault.key"
    "cef_profile"
    "downloads.json"
)
for pat in "${FORBIDDEN_PATTERNS[@]}"; do
    leaked="$(find "$STAGE_DIR" -name "$pat" -print -quit 2>/dev/null || true)"
    if [[ -n "$leaked" ]]; then
        echo "[FATAL] Clean-room audit failed! User data found in bundle: $leaked" >&2
        exit 1
    fi
done
echo "[Audit] Clean-room privacy check passed (0 user profile/test files bundled)."

# 3. Build standalone .tar.gz with user install/uninstall helper
TAR_STAGE="$OUT_DIR/tar_stage/shoclaw-$VERSION-linux-x86_64"
mkdir -p "$TAR_STAGE"
cp -a "$STAGE_DIR/." "$TAR_STAGE/"
cp "$ROOT_DIR/packaging/linux/shoclaw.desktop" "$TAR_STAGE/shoclaw.desktop"
cp "$ROOT_DIR/assets/logo_128.png" "$TAR_STAGE/shoclaw.png"

cat > "$TAR_STAGE/install.sh" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail
SRC="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${HOME}/.local"
APP_DIR="$PREFIX/lib/shoclaw"
mkdir -p "$APP_DIR" "$PREFIX/bin" "$PREFIX/share/applications" "$PREFIX/share/icons/hicolor/128x128/apps"
rm -rf "$APP_DIR"/*
cp -a "$SRC/." "$APP_DIR/"
rm -f "$APP_DIR/install.sh" "$APP_DIR/uninstall.sh"
ln -sf "$APP_DIR/shoclaw" "$PREFIX/bin/shoclaw"
sed "s|^Exec=shoclaw|Exec=$PREFIX/bin/shoclaw|; s|^TryExec=shoclaw|TryExec=$PREFIX/bin/shoclaw|" \
    "$SRC/shoclaw.desktop" > "$PREFIX/share/applications/shoclaw.desktop"
cp "$SRC/shoclaw.png" "$PREFIX/share/icons/hicolor/128x128/apps/shoclaw.png"
update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
echo "Shoclaw installed to $APP_DIR (run 'shoclaw' or launch from your app menu)."
EOF
chmod +x "$TAR_STAGE/install.sh"

cat > "$TAR_STAGE/uninstall.sh" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail
PREFIX="${HOME}/.local"
rm -rf "$PREFIX/lib/shoclaw"
rm -f "$PREFIX/bin/shoclaw" "$PREFIX/share/applications/shoclaw.desktop" \
      "$PREFIX/share/icons/hicolor/128x128/apps/shoclaw.png"
update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
echo "Shoclaw uninstalled. Your profile in ~/.local/share/shoclaw was kept (delete manually if desired)."
EOF
chmod +x "$TAR_STAGE/uninstall.sh"

tar -czf "$OUT_DIR/shoclaw-${VERSION}-linux-x86_64.tar.gz" -C "$OUT_DIR/tar_stage" "shoclaw-$VERSION-linux-x86_64"
echo "[OK] Built $OUT_DIR/shoclaw-${VERSION}-linux-x86_64.tar.gz"

# 4. Build .deb package (when dpkg-deb is installed)
if command -v dpkg-deb >/dev/null 2>&1; then
    DEB_VER="$(echo "$VERSION" | sed 's/-/~/g')"
    DEB_ROOT="$OUT_DIR/deb_root"
    mkdir -p "$DEB_ROOT/DEBIAN" "$DEB_ROOT/opt/shoclaw" "$DEB_ROOT/usr/bin" \
             "$DEB_ROOT/usr/share/applications" "$DEB_ROOT/usr/share/icons/hicolor/128x128/apps" \
             "$DEB_ROOT/usr/share/pixmaps"
    cp -a "$STAGE_DIR/." "$DEB_ROOT/opt/shoclaw/"
    ln -sf /opt/shoclaw/shoclaw "$DEB_ROOT/usr/bin/shoclaw"
    sed 's|^Icon=shoclaw$|Icon=/usr/share/icons/hicolor/128x128/apps/shoclaw.png|' \
        "$ROOT_DIR/packaging/linux/shoclaw.desktop" > "$DEB_ROOT/usr/share/applications/shoclaw.desktop"
    cp "$ROOT_DIR/assets/logo_128.png" "$DEB_ROOT/usr/share/icons/hicolor/128x128/apps/shoclaw.png"
    cp "$ROOT_DIR/assets/logo_128.png" "$DEB_ROOT/usr/share/pixmaps/shoclaw.png"

    cat > "$DEB_ROOT/DEBIAN/control" << EOF
Package: shoclaw
Version: ${DEB_VER}
Section: web
Priority: optional
Architecture: ${ARCH}
Depends: libnss3, libnspr4, libatk1.0-0, libatk-bridge2.0-0, libcups2, libdrm2, libgbm1, libxkbcommon0, libasound2t64 | libasound2
Maintainer: Sho <sho@shoclaw.dev>
Description: Ultra-lightweight, private, native Rust web browser
 Shoclaw is a native Rust web browser powered by Iced/wgpu and CEF
 with auto-hibernating tabs, built-in adblock-rust Shield, and AES-256-GCM vault.
EOF

    cat > "$DEB_ROOT/DEBIAN/postinst" << 'EOF'
#!/bin/sh
set -e
if [ -f /opt/shoclaw/chrome-sandbox ]; then
    chown root:root /opt/shoclaw/chrome-sandbox || true
    chmod 4755 /opt/shoclaw/chrome-sandbox || true
fi
update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
EOF
    chmod 755 "$DEB_ROOT/DEBIAN/postinst"

    dpkg-deb --build --root-owner-group "$DEB_ROOT" "$OUT_DIR/shoclaw_${DEB_VER}_${ARCH}.deb"
    echo "[OK] Built $OUT_DIR/shoclaw_${DEB_VER}_${ARCH}.deb"
else
    echo "[Skip] dpkg-deb not found; skipping .deb build."
fi

# 5. Build .rpm package (when rpmbuild is installed)
if command -v rpmbuild >/dev/null 2>&1; then
    RPM_VER="$(echo "$VERSION" | tr '-' '_')"
    RPM_TOP="$OUT_DIR/rpmbuild"
    mkdir -p "$RPM_TOP"/{BUILD,RPMS,SOURCES/bundle,SPECS,SRPMS}
    cp -a "$STAGE_DIR/." "$RPM_TOP/SOURCES/bundle/"
    cp "$ROOT_DIR/packaging/linux/shoclaw.desktop" "$RPM_TOP/SOURCES/shoclaw.desktop"
    cp "$ROOT_DIR/assets/logo_128.png" "$RPM_TOP/SOURCES/logo_128.png"
    cp "$ROOT_DIR/packaging/linux/shoclaw.spec" "$RPM_TOP/SPECS/shoclaw.spec"
    rpmbuild --define "_topdir $RPM_TOP" --define "version $RPM_VER" -bb "$RPM_TOP/SPECS/shoclaw.spec"
    find "$RPM_TOP/RPMS" -name '*.rpm' -exec cp {} "$OUT_DIR/" \;
    echo "[OK] Built RPM in $OUT_DIR"
else
    echo "[Skip] rpmbuild not found; skipping .rpm build."
fi

# 6. Build .AppImage (when appimagetool is installed)
if command -v appimagetool >/dev/null 2>&1; then
    APPDIR="$OUT_DIR/Shoclaw.AppDir"
    mkdir -p "$APPDIR/usr/bin"
    cp -a "$STAGE_DIR/." "$APPDIR/usr/bin/"
    cp "$ROOT_DIR/packaging/linux/shoclaw.desktop" "$APPDIR/shoclaw.desktop"
    cp "$ROOT_DIR/assets/logo_128.png" "$APPDIR/shoclaw.png"
    ln -sf shoclaw.png "$APPDIR/.DirIcon"

    cat > "$APPDIR/AppRun" << 'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "${0}")")"
export LD_LIBRARY_PATH="${HERE}/usr/bin:${LD_LIBRARY_PATH:-}"
exec "${HERE}/usr/bin/shoclaw" "$@"
EOF
    chmod +x "$APPDIR/AppRun"

    ARCH="$RPM_ARCH" appimagetool "$APPDIR" "$OUT_DIR/Shoclaw-${VERSION}-x86_64.AppImage"
    echo "[OK] Built $OUT_DIR/Shoclaw-${VERSION}-x86_64.AppImage"
else
    echo "[Skip] appimagetool not found; skipping .AppImage build."
fi

rm -rf "$OUT_DIR/stage" "$OUT_DIR/tar_stage" "$OUT_DIR/deb_root" "$OUT_DIR/rpmbuild" "$OUT_DIR/Shoclaw.AppDir"
ls -lh "$OUT_DIR"

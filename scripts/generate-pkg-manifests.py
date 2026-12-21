#!/usr/bin/env python3
"""Generate cross-platform package manager manifests from GitHub Release SHA256SUMS.

Produces ready-to-publish, checksum-verified manifests for:
  - Arch Linux AUR (packaging/aur/PKGBUILD, packaging/aur/.SRCINFO)
  - Nix / NixOS flake metadata (packaging/nix/release.json)
  - Windows Scoop bucket (bucket/ixo.json)
  - Windows WinGet v1.6.0 manifests (packaging/winget/manifests/i/Ixo/Browser/<ver>/)
  - macOS Homebrew Cask (Casks/ixo.rb)

Zero external dependencies (Python 3 stdlib only).
"""

from __future__ import annotations

import argparse
import base64
import json
import pathlib
import sys
from typing import Dict, Optional


REPO_DEFAULT = "ixo-project/ixo"
HOMEPAGE = "https://github.com/ixo-project/ixo"
SHORT_DESC = "Ultra-lightweight, privacy-first, GPU-accelerated native Rust web browser"
LONG_DESC = (
    "Ixo is an ultra-lightweight, cross-platform, GPU-accelerated native Rust web "
    "browser built with Iced/wgpu and CEF, featuring aggressive tab hibernation, "
    "built-in adblock-rust Content Shield, Workspaces, Command Palette, and an "
    "AES-256-GCM encrypted password vault."
)


def parse_checksums(path: pathlib.Path) -> Dict[str, str]:
    out: Dict[str, str] = {}
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split(None, 1)
        if len(parts) != 2:
            continue
        digest, name = parts[0].strip().lower(), parts[1].strip().lstrip("*")
        name = pathlib.Path(name).name
        if len(digest) == 64:
            out[name] = digest
    return out


def hex_to_sri_sha256(hex_digest: str) -> str:
    raw = bytes.fromhex(hex_digest)
    return "sha256-" + base64.b64encode(raw).decode("ascii")


def find_asset(checksums: Dict[str, str], prefix: str, suffix: str) -> Optional[tuple[str, str]]:
    for name, digest in sorted(checksums.items()):
        if name.startswith(prefix) and name.endswith(suffix):
            return name, digest
    return None


def render_aur_pkgbuild(version: str, repo: str, tar_name: str, tar_sha256: str) -> str:
    pkgver = version.replace("-", "_")
    tag = f"v{version}"
    url = f"https://github.com/{repo}/releases/download/{tag}/{tar_name}"
    return f"""# Maintainer: Sho <sho@ixo.dev>
pkgname=ixo-bin
pkgver={pkgver}
pkgrel=1
pkgdesc="{SHORT_DESC}"
arch=('x86_64')
url="https://github.com/{repo}"
license=('MIT')
depends=(
  'alsa-lib'
  'at-spi2-core'
  'atk'
  'gtk3'
  'libcups'
  'libdrm'
  'libxkbcommon'
  'mesa'
  'nspr'
  'nss'
  'vulkan-icd-loader'
)
optdepends=(
  'vulkan-intel: Vulkan Zero-Copy GPU acceleration on Intel GPUs'
  'vulkan-radeon: Vulkan Zero-Copy GPU acceleration on AMD GPUs'
  'nvidia-utils: Vulkan Zero-Copy GPU acceleration on NVIDIA GPUs'
  'xdg-desktop-portal: Wayland screen sharing and native file dialogs'
)
provides=('ixo')
conflicts=('ixo')
options=('!strip')
install=ixo-bin.install
source=("$pkgname-$pkgver.tar.gz::{url}")
sha256sums=('{tar_sha256}')

package() {{
  local _src="$srcdir/ixo-{version}-linux-x86_64"
  install -dm755 "$pkgdir/opt/ixo" "$pkgdir/usr/bin"
  cp -a "$_src/." "$pkgdir/opt/ixo/"
  rm -f "$pkgdir/opt/ixo/install.sh" "$pkgdir/opt/ixo/uninstall.sh" \\
        "$pkgdir/opt/ixo/ixo.desktop" "$pkgdir/opt/ixo/ixo.png"
  chmod 755 "$pkgdir/opt/ixo/ixo"
  if [[ -f "$pkgdir/opt/ixo/chrome-sandbox" ]]; then
    chmod 4755 "$pkgdir/opt/ixo/chrome-sandbox"
  fi
  ln -sf /opt/ixo/ixo "$pkgdir/usr/bin/ixo"
  install -Dm644 "$_src/ixo.png" "$pkgdir/usr/share/icons/hicolor/128x128/apps/ixo.png"
  install -Dm644 "$_src/ixo.png" "$pkgdir/usr/share/pixmaps/ixo.png"
  sed 's|^Icon=ixo$|Icon=/usr/share/icons/hicolor/128x128/apps/ixo.png|' \\
    "$_src/ixo.desktop" > "$srcdir/ixo.desktop.patched"
  install -Dm644 "$srcdir/ixo.desktop.patched" "$pkgdir/usr/share/applications/ixo.desktop"
}}
"""


def render_aur_srcinfo(version: str, repo: str, tar_name: str, tar_sha256: str) -> str:
    pkgver = version.replace("-", "_")
    tag = f"v{version}"
    url = f"https://github.com/{repo}/releases/download/{tag}/{tar_name}"
    return f"""pkgbase = ixo-bin
\tpkgdesc = {SHORT_DESC}
\tpkgver = {pkgver}
\tpkgrel = 1
\turl = https://github.com/{repo}
\tinstall = ixo-bin.install
\tarch = x86_64
\tlicense = MIT
\tdepends = alsa-lib
\tdepends = at-spi2-core
\tdepends = atk
\tdepends = gtk3
\tdepends = libcups
\tdepends = libdrm
\tdepends = libxkbcommon
\tdepends = mesa
\tdepends = nspr
\tdepends = nss
\tdepends = vulkan-icd-loader
\toptdepends = vulkan-intel: Vulkan Zero-Copy GPU acceleration on Intel GPUs
\toptdepends = vulkan-radeon: Vulkan Zero-Copy GPU acceleration on AMD GPUs
\toptdepends = nvidia-utils: Vulkan Zero-Copy GPU acceleration on NVIDIA GPUs
\toptdepends = xdg-desktop-portal: Wayland screen sharing and native file dialogs
\tprovides = ixo
\tconflicts = ixo
\toptions = !strip
\tsource = ixo-bin-{pkgver}.tar.gz::{url}
\tsha256sums = {tar_sha256}

pkgname = ixo-bin
"""


def render_scoop_manifest(version: str, repo: str, zip_name: str, zip_sha256: str) -> str:
    tag = f"v{version}"
    manifest = {
        "version": version,
        "description": SHORT_DESC,
        "homepage": f"https://github.com/{repo}",
        "license": "MIT",
        "architecture": {
            "64bit": {
                "url": f"https://github.com/{repo}/releases/download/{tag}/{zip_name}",
                "hash": zip_sha256,
            }
        },
        "bin": "ixo.exe",
        "shortcuts": [["ixo.exe", "Ixo Browser"]],
        "checkver": "github",
        "autoupdate": {
            "architecture": {
                "64bit": {
                    "url": f"https://github.com/{repo}/releases/download/v$version/ixo-$version-windows-x86_64-portable.zip"
                }
            },
            "hash": {
                "url": f"https://github.com/{repo}/releases/download/v$version/SHA256SUMS.txt"
            },
        },
    }
    return json.dumps(manifest, indent=2) + "\n"


def render_homebrew_cask(version: str, repo: str, dmg_name: str, dmg_sha256: str) -> str:
    tag = f"v{version}"
    # Preserve standard Homebrew interpolation using #{version} when filename matches pattern.
    url_tail = dmg_name.replace(version, "#{version}")
    return f"""cask "ixo" do
  version "{version}"
  sha256 "{dmg_sha256}"

  url "https://github.com/{repo}/releases/download/v#{{version}}/{url_tail}"
  name "Ixo Browser"
  desc "{SHORT_DESC}"
  homepage "https://github.com/{repo}"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on arch: :arm64
  depends_on macos: ">= :ventura"

  app "Ixo.app"

  zap trash: [
    "~/Library/Application Support/ixo",
    "~/Library/Caches/ixo",
    "~/Library/Preferences/com.ixo.browser.plist",
    "~/Library/Saved Application State/com.ixo.browser.savedState",
  ]
end
"""


def render_nix_release_json(version: str, repo: str, tar_name: str, tar_sha256: str) -> str:
    tag = f"v{version}"
    payload = {
        "version": version,
        "url": f"https://github.com/{repo}/releases/download/{tag}/{tar_name}",
        "hash": hex_to_sri_sha256(tar_sha256),
        "sha256_hex": tar_sha256,
    }
    return json.dumps(payload, indent=2) + "\n"


def render_winget_manifests(
    version: str, repo: str, exe_name: str, exe_sha256: str
) -> Dict[str, str]:
    tag = f"v{version}"
    pkg_id = "Ixo.Browser"
    url = f"https://github.com/{repo}/releases/download/{tag}/{exe_name}"
    version_yaml = f"""# yaml-language-server: $schema=https://aka.ms/winget-manifest.version.1.6.0.schema.json
PackageIdentifier: {pkg_id}
PackageVersion: {version}
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.6.0
"""
    locale_yaml = f"""# yaml-language-server: $schema=https://aka.ms/winget-manifest.defaultLocale.1.6.0.schema.json
PackageIdentifier: {pkg_id}
PackageVersion: {version}
PackageLocale: en-US
Publisher: Ixo
PublisherUrl: https://github.com/{repo}
PublisherSupportUrl: https://github.com/{repo}/issues
PackageName: Ixo Browser
PackageUrl: https://github.com/{repo}
License: MIT
LicenseUrl: https://github.com/{repo}/blob/main/LICENSE
ShortDescription: {SHORT_DESC}
Description: {LONG_DESC}
Moniker: ixo
Tags:
  - browser
  - web-browser
  - rust
  - privacy
  - chromium
  - lightweight
ReleaseNotesUrl: https://github.com/{repo}/releases/tag/{tag}
ManifestType: defaultLocale
ManifestVersion: 1.6.0
"""
    installer_yaml = f"""# yaml-language-server: $schema=https://aka.ms/winget-manifest.installer.1.6.0.schema.json
PackageIdentifier: {pkg_id}
PackageVersion: {version}
Platform:
  - Windows.Desktop
MinimumOSVersion: 10.0.17763.0
InstallerType: inno
Scope: user
UpgradeBehavior: install
Installers:
  - Architecture: x64
    InstallerUrl: {url}
    InstallerSha256: {exe_sha256.upper()}
ManifestType: installer
ManifestVersion: 1.6.0
"""
    return {
        f"{pkg_id}.yaml": version_yaml,
        f"{pkg_id}.locale.en-US.yaml": locale_yaml,
        f"{pkg_id}.installer.yaml": installer_yaml,
    }


def generate_all(version: str, repo: str, checksums: Dict[str, str], out_root: pathlib.Path) -> list[str]:
    written: list[str] = []

    linux_tar = find_asset(checksums, "ixo-", "-linux-x86_64.tar.gz")
    if linux_tar:
        tar_name, tar_sha = linux_tar
        aur_dir = out_root / "packaging" / "aur"
        aur_dir.mkdir(parents=True, exist_ok=True)
        (aur_dir / "PKGBUILD").write_text(
            render_aur_pkgbuild(version, repo, tar_name, tar_sha), encoding="utf-8"
        )
        (aur_dir / ".SRCINFO").write_text(
            render_aur_srcinfo(version, repo, tar_name, tar_sha), encoding="utf-8"
        )
        written.extend(["packaging/aur/PKGBUILD", "packaging/aur/.SRCINFO"])

        nix_dir = out_root / "packaging" / "nix"
        nix_dir.mkdir(parents=True, exist_ok=True)
        (nix_dir / "release.json").write_text(
            render_nix_release_json(version, repo, tar_name, tar_sha), encoding="utf-8"
        )
        written.append("packaging/nix/release.json")

    win_zip = find_asset(checksums, "ixo-", "-windows-x86_64-portable.zip")
    if win_zip:
        zip_name, zip_sha = win_zip
        bucket_dir = out_root / "bucket"
        bucket_dir.mkdir(parents=True, exist_ok=True)
        (bucket_dir / "ixo.json").write_text(
            render_scoop_manifest(version, repo, zip_name, zip_sha), encoding="utf-8"
        )
        written.append("bucket/ixo.json")

    win_exe = find_asset(checksums, "Ixo-Setup-", "-x64.exe")
    if win_exe:
        exe_name, exe_sha = win_exe
        wg_dir = out_root / "packaging" / "winget" / "manifests" / "i" / "Ixo" / "Browser" / version
        wg_dir.mkdir(parents=True, exist_ok=True)
        for fname, content in render_winget_manifests(version, repo, exe_name, exe_sha).items():
            (wg_dir / fname).write_text(content, encoding="utf-8")
            written.append(f"packaging/winget/manifests/i/Ixo/Browser/{version}/{fname}")

    mac_dmg = find_asset(checksums, "Ixo-", "-macos-arm64.dmg")
    if mac_dmg:
        dmg_name, dmg_sha = mac_dmg
        casks_dir = out_root / "Casks"
        casks_dir.mkdir(parents=True, exist_ok=True)
        (casks_dir / "ixo.rb").write_text(
            render_homebrew_cask(version, repo, dmg_name, dmg_sha), encoding="utf-8"
        )
        written.append("Casks/ixo.rb")

    return written


def run_self_test() -> None:
    import tempfile

    dummy_hex = "a" * 64
    sri = hex_to_sri_sha256(dummy_hex)
    assert sri.startswith("sha256-") and len(sri) == 51, f"bad SRI: {sri}"

    sample = {
        "ixo-1.3.4-linux-x86_64.tar.gz": "1" * 64,
        "ixo-1.3.4-windows-x86_64-portable.zip": "2" * 64,
        "Ixo-Setup-1.3.4-x64.exe": "3" * 64,
        "Ixo-1.3.4-macos-arm64.dmg": "4" * 64,
    }
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        written = generate_all("1.3.4", REPO_DEFAULT, sample, root)
        assert len(written) == 8, f"expected 8 files, got {len(written)}: {written}"
        scoop = json.loads((root / "bucket" / "ixo.json").read_text())
        assert scoop["version"] == "1.3.4"
        assert scoop["architecture"]["64bit"]["hash"] == "2" * 64
        nix = json.loads((root / "packaging" / "nix" / "release.json").read_text())
        assert nix["hash"] == hex_to_sri_sha256("1" * 64)
        cask = (root / "Casks" / "ixo.rb").read_text()
        assert 'version "1.3.4"' in cask and 'sha256 "' + ("4" * 64) + '"' in cask
        pkgbuild = (root / "packaging" / "aur" / "PKGBUILD").read_text()
        assert "pkgver=1.3.4" in pkgbuild and ("1" * 64) in pkgbuild
        srcinfo = (root / "packaging" / "aur" / ".SRCINFO").read_text()
        assert "\tpkgver = 1.3.4" in srcinfo
        wg_inst = (
            root / "packaging" / "winget" / "manifests" / "i" / "Ixo" / "Browser" / "1.3.4" / "Ixo.Browser.installer.yaml"
        ).read_text()
        assert "InstallerType: inno" in wg_inst and ("3" * 64) in wg_inst
    print("[OK] generate-pkg-manifests self-test passed (8 manifests verified).")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true", help="Run built-in unit checks")
    parser.add_argument("--version", help="Release version without leading v (e.g. 1.3.4)")
    parser.add_argument("--repo", default=REPO_DEFAULT, help="GitHub owner/repo")
    parser.add_argument("--checksums", type=pathlib.Path, help="Path to SHA256SUMS.txt")
    parser.add_argument("--out-root", type=pathlib.Path, default=pathlib.Path("."))
    args = parser.parse_args()

    if args.self_test:
        run_self_test()
        return 0

    if not args.version or not args.checksums:
        parser.error("--version and --checksums are required unless --self-test is passed")

    version = args.version.lstrip("v")
    checksums = parse_checksums(args.checksums)
    if not checksums:
        print(f"[Error] No SHA-256 entries found in {args.checksums}", file=sys.stderr)
        return 1

    written = generate_all(version, args.repo, checksums, args.out_root)
    print(f"[Manifests] Generated {len(written)} files for Ixo v{version}:")
    for rel in written:
        print(f"  - {rel}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

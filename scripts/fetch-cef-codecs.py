#!/usr/bin/env python3
"""Download and install prebuilt CEF binaries with proprietary codecs (H.264/AAC/HEVC)
into CEF_PATH (default: <repo>/.cef-sdk) matching cef-dll-sys 158.1.0+158.0.7.

Source: https://github.com/anomalyco/cef-builds (exact CEF 158.0.7+g8900448+chromium-158.0.8127.108
built with proprietary_codecs=true, ffmpeg_branding="Chrome", enable_widevine=true).
Every archive is verified against a pinned SHA-256 digest before extraction.
"""

from __future__ import annotations

import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.parse
import urllib.request
from pathlib import Path

CEF_SHORT_VERSION = "158.0.7"
CEF_FULL_VERSION = "158.0.7+g8900448+chromium-158.0.8127.108"
RELEASE_BASE_URL = (
    "https://github.com/anomalyco/cef-builds/releases/download/"
    + urllib.parse.quote(CEF_FULL_VERSION, safe="")
)

# (cef_platform, download_cef_dir_name, is_macos, pinned_sha256)
PLATFORMS: dict[tuple[str, str], tuple[str, str, bool, str]] = {
    ("linux", "x86_64"): (
        "linux64",
        "cef_linux_x86_64",
        False,
        "660cb52d5e8436c417173f503ef0ad0ebbb68bac2bd95da28665da672d2d6ff8",
    ),
    ("linux", "aarch64"): (
        "linuxarm64",
        "cef_linux_aarch64",
        False,
        "becf50f97fd538018ef78ff1e33b6dd9e722b2fcb2f36456a065bed683e1b5e1",
    ),
    ("windows", "x86_64"): (
        "windows64",
        "cef_windows_x86_64",
        False,
        "c489f316efc1eab60e2d3c7b5af6b6431d1216581d21dfd0e54ff6e6248e32a7",
    ),
    ("windows", "aarch64"): (
        "windowsarm64",
        "cef_windows_aarch64",
        False,
        "1ed0a123ae09c412bc4928e10ed6af93694dcd0a48099d6b7ba9214a3d73708e",
    ),
    ("darwin", "aarch64"): (
        "macosarm64",
        "cef_macos_aarch64",
        True,
        "cdf694e055f7158de553ce39f71d65f69cba7f315092114ae72fa6dba66a72da",
    ),
    ("darwin", "x86_64"): (
        "macosx64",
        "cef_macos_x86_64",
        True,
        "6298cc61ccd8778ab3a9ac5e7b7727ccb4db05133f3f3fe7aff8c48c80e51b87",
    ),
}


def detect_platform() -> tuple[str, str]:
    sys_name = platform.system().lower()
    if sys_name.startswith("mingw") or sys_name.startswith("msys") or sys_name == "windows":
        os_key = "windows"
    elif sys_name == "darwin":
        os_key = "darwin"
    else:
        os_key = "linux"

    mach = platform.machine().lower()
    if mach in ("x86_64", "amd64"):
        arch_key = "x86_64"
    elif mach in ("aarch64", "arm64"):
        arch_key = "aarch64"
    else:
        raise RuntimeError(f"Unsupported architecture: {mach}")
    return os_key, arch_key


def download_and_hash(url: str, dest: Path) -> tuple[str, str]:
    print(f"[cef-codecs] Downloading {url}")
    req = urllib.request.Request(url, headers={"User-Agent": "ixo-browser-build/1.0"})
    sha256 = hashlib.sha256()
    sha1 = hashlib.sha1()
    total = 0
    with urllib.request.urlopen(req) as resp, open(dest, "wb") as out:
        content_len = int(resp.headers.get("Content-Length") or 0)
        last_pct = -1
        while True:
            chunk = resp.read(1024 * 256)
            if not chunk:
                break
            out.write(chunk)
            sha256.update(chunk)
            sha1.update(chunk)
            total += len(chunk)
            if content_len > 0:
                pct = int(total * 100 / content_len)
                if pct >= last_pct + 10:
                    print(
                        f"[cef-codecs]   {pct:3d}% ({total / (1024 * 1024):.1f} / {content_len / (1024 * 1024):.1f} MiB)",
                        flush=True,
                    )
                    last_pct = pct
    return sha256.hexdigest(), sha1.hexdigest()


def extract_tar_bz2(archive: Path, dest_dir: Path) -> None:
    tar_exe = shutil.which("tar")
    if tar_exe and os.name != "nt":
        subprocess.check_call([tar_exe, "-xjf", str(archive), "-C", str(dest_dir)])
        return
    with tarfile.open(archive, "r:bz2") as tf:
        if sys.version_info >= (3, 12):
            tf.extractall(dest_dir, filter="fully_trusted")
        else:
            tf.extractall(dest_dir)


def rebrand_locales(target_dir: Path) -> None:
    """Shows "Ixo" instead of "Chromium" in OS integrations (media session, audio mixer)."""
    script = Path(__file__).resolve().parent / "rebrand-cef-locales.py"
    if not script.exists():
        return
    subprocess.check_call([sys.executable, "-I", str(script), str(target_dir)])


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    cef_root = Path(os.environ.get("CEF_PATH") or (repo_root / ".cef-sdk"))
    if not cef_root.is_absolute():
        cef_root = (repo_root / cef_root).resolve()

    os_key, arch_key = detect_platform()
    cef_plat, cef_dir_name, is_macos, expected_sha256 = PLATFORMS[(os_key, arch_key)]
    archive_name = f"cef_binary_{CEF_FULL_VERSION}_{cef_plat}_minimal.tar.bz2"
    url = f"{RELEASE_BASE_URL}/{urllib.parse.quote(archive_name, safe='')}"

    version_dir = cef_root / CEF_SHORT_VERSION
    target_dir = version_dir / cef_dir_name
    marker_file = target_dir / ".ixo-proprietary-codecs"
    expected_marker = f"{CEF_FULL_VERSION}:{expected_sha256}\n"

    if marker_file.exists() and marker_file.read_text(encoding="utf-8") == expected_marker:
        if (target_dir / "archive.json").exists():
            print(f"[cef-codecs] Already installed and verified: {target_dir}")
            rebrand_locales(target_dir)
            return 0

    version_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="ixo-cef-", dir=str(version_dir)) as tmp:
        tmp_path = Path(tmp)
        archive_path = tmp_path / archive_name
        got_sha256, got_sha1 = download_and_hash(url, archive_path)
        if got_sha256.lower() != expected_sha256.lower():
            raise RuntimeError(
                f"SHA-256 mismatch for {archive_name}: got {got_sha256}, expected {expected_sha256}"
            )
        print(f"[cef-codecs] Verified SHA-256: {got_sha256}")

        print(f"[cef-codecs] Extracting {archive_name}...")
        extract_tar_bz2(archive_path, tmp_path)
        extracted_root = tmp_path / archive_name.removesuffix(".tar.bz2")
        if not extracted_root.is_dir():
            raise RuntimeError(f"Expected extracted directory not found: {extracted_root}")

        staged_dir = tmp_path / cef_dir_name
        shutil.move(str(extracted_root / "Release"), str(staged_dir))

        if not is_macos:
            resources_dir = extracted_root / "Resources"
            for entry in resources_dir.iterdir():
                shutil.move(str(entry), str(staged_dir / entry.name))

        for item in ("CMakeLists.txt", "cmake", "include", "libcef_dll", "CREDITS.html"):
            src = extracted_root / item
            if src.exists():
                shutil.move(str(src), str(staged_dir / item))

        archive_meta = {
            "type": "minimal",
            "name": archive_name,
            "sha1": got_sha1,
        }
        (staged_dir / "archive.json").write_text(
            json.dumps(archive_meta, indent=2) + "\n", encoding="utf-8"
        )
        (staged_dir / ".ixo-proprietary-codecs").write_text(expected_marker, encoding="utf-8")

        if target_dir.exists():
            shutil.rmtree(target_dir)
        shutil.move(str(staged_dir), str(target_dir))

    print(f"[cef-codecs] Installed proprietary-codecs CEF to {target_dir}")
    rebrand_locales(target_dir)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

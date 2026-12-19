#!/usr/bin/env python3
"""Build the files for small in-app updates.

Given a staged Ixo bundle, writes two release assets next to the full packages:

  ixo-<version>-<platform>-files.json  every file of the bundle with its SHA-256 and size,
                                       marked "app" (Ixo itself) or "runtime" (Chromium/CEF)
  ixo-<version>-<platform>.ixopack     a .tar.gz holding only the "app" files

The in-app updater downloads the small .ixopack when every "runtime" file on the user's
machine already matches this list, and the full installer otherwise (for example when the
Chromium version changes). The odd extension keeps older Ixo versions, which pick assets by
name, from mistaking the pack for a full package.

Usage: make-update-pack.py <stage_dir> <out_dir> <version> <platform> <app_file>...
"""

import gzip
import hashlib
import io
import json
import os
import pathlib
import sys
import tarfile


def sha256(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    if len(sys.argv) < 6:
        print(__doc__, file=sys.stderr)
        return 2
    stage = pathlib.Path(sys.argv[1]).resolve()
    out_dir = pathlib.Path(sys.argv[2])
    version, platform = sys.argv[3], sys.argv[4]
    app_files = set(sys.argv[5:])

    entries = []
    for p in sorted(stage.rglob("*")):
        if not p.is_file() or p.is_symlink():
            continue
        rel = p.relative_to(stage).as_posix()
        entries.append(
            {
                "path": rel,
                "sha256": sha256(p),
                "size": p.stat().st_size,
                "pack": "app" if rel in app_files else "runtime",
            }
        )
    missing = app_files - {e["path"] for e in entries}
    if missing:
        print(f"[Error] app files not in the bundle: {sorted(missing)}", file=sys.stderr)
        return 1

    out_dir.mkdir(parents=True, exist_ok=True)
    listing = out_dir / f"ixo-{version}-{platform}-files.json"
    listing.write_text(
        json.dumps({"version": version, "platform": platform, "files": entries}, indent=1) + "\n",
        encoding="utf-8",
    )

    # Reproducible pack: fixed order, owner and timestamps.
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for e in entries:
            if e["pack"] != "app":
                continue
            src = stage / e["path"]
            info = tarfile.TarInfo(e["path"])
            info.size = e["size"]
            info.mode = 0o755 if os.access(src, os.X_OK) else 0o644
            info.mtime = 0
            with src.open("rb") as f:
                tar.addfile(info, f)
    pack = out_dir / f"ixo-{version}-{platform}.ixopack"
    with pack.open("wb") as f:
        with gzip.GzipFile(fileobj=f, mode="wb", compresslevel=9, mtime=0) as gz:
            gz.write(raw.getvalue())

    runtime = sum(e["size"] for e in entries if e["pack"] == "runtime")
    print(
        f"[OK] Small update: {pack.name} {pack.stat().st_size / 1e6:.1f} MB "
        f"(runtime files kept: {runtime / 1e6:.0f} MB, {len(entries)} files listed)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())

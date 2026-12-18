#!/usr/bin/env python3
"""Rebrand the product name inside CEF's locale string packs from "Chromium" to "Ixo".

Why: CEF 158 runs the Chrome runtime, which reads its product name from the locale
`.pak` string tables (IDS_PRODUCT_NAME / IDS_SHORT_PRODUCT_NAME, value "Chromium").
That name is what OS integrations display for Ixo, e.g. the MPRIS media-session
`Identity` used by Linux media widgets, and the PulseAudio / PipeWire app name.

Only resources whose *entire* value is exactly "Chromium" are rewritten (the bare
brand string). Sentences that merely mention Chromium are left untouched, so no UI
text, layout or behaviour changes. The rewrite is idempotent and is safe to run on
every build.

Usage:
    python3 scripts/rebrand-cef-locales.py <cef_runtime_dir> [--name Ixo]
    python3 scripts/rebrand-cef-locales.py --self-test
"""

from __future__ import annotations

import argparse
import os
import struct
import sys
import tempfile
from pathlib import Path

OLD_NAME = "Chromium"
DEFAULT_NEW_NAME = "Ixo"

ENC_BINARY, ENC_UTF8, ENC_UTF16 = 0, 1, 2


def _encode(text: str, encoding: int) -> bytes:
    if encoding == ENC_UTF16:
        return text.encode("utf-16-le")
    return text.encode("utf-8")


def parse_pak(data: bytes):
    """Returns (version, encoding, [(id, bytes)], [(alias_id, entry_index)])."""
    version = struct.unpack_from("<I", data, 0)[0]
    if version == 5:
        encoding, count, alias_count = struct.unpack_from("<BxxxHH", data, 4)
        header = 12
    elif version == 4:
        count, encoding = struct.unpack_from("<IB", data, 4)
        alias_count = 0
        header = 9
    else:
        raise ValueError(f"unsupported pak version {version}")
    entries = [struct.unpack_from("<HI", data, header + i * 6) for i in range(count + 1)]
    alias_base = header + (count + 1) * 6
    aliases = [struct.unpack_from("<HH", data, alias_base + i * 4) for i in range(alias_count)]
    resources = []
    for i in range(count):
        rid, start = entries[i]
        end = entries[i + 1][1]
        if not (0 <= start <= end <= len(data)):
            raise ValueError("corrupt pak offsets")
        resources.append((rid, data[start:end]))
    return version, encoding, resources, aliases


def build_pak(version: int, encoding: int, resources, aliases) -> bytes:
    count = len(resources)
    if version == 5:
        header = struct.pack("<IBxxxHH", 5, encoding, count, len(aliases))
    else:
        header = struct.pack("<IIB", 4, count, encoding)
    table_size = (count + 1) * 6 + len(aliases) * 4
    offset = len(header) + table_size
    table = bytearray()
    for rid, blob in resources:
        table += struct.pack("<HI", rid, offset)
        offset += len(blob)
    table += struct.pack("<HI", 0, offset)
    for alias_id, index in aliases:
        table += struct.pack("<HH", alias_id, index)
    return header + bytes(table) + b"".join(blob for _, blob in resources)


def rebrand_bytes(data: bytes, new_name: str) -> tuple[bytes, int]:
    version, encoding, resources, aliases = parse_pak(data)
    if encoding not in (ENC_UTF8, ENC_UTF16):
        return data, 0
    old = _encode(OLD_NAME, encoding)
    new = _encode(new_name, encoding)
    changed = 0
    out = []
    for rid, blob in resources:
        if blob == old:
            out.append((rid, new))
            changed += 1
        else:
            out.append((rid, blob))
    if not changed:
        return data, 0
    return build_pak(version, encoding, out, aliases), changed


def locale_paks(root: Path):
    # Linux / Windows layout only (`<runtime>/locales/*.pak`). macOS keeps its strings
    # inside the signed framework bundle (`*.lproj/locale.pak`), which is left untouched
    # so the bundle's code-signature seal stays valid; macOS names the media session
    # after the app bundle anyway.
    for path in root.rglob("*.pak"):
        if path.parent.name == "locales":
            yield path


def rebrand_dir(root: Path, new_name: str) -> int:
    total = 0
    for pak in sorted(locale_paks(root)):
        data = pak.read_bytes()
        if len(data) < 16:
            continue
        try:
            patched, changed = rebrand_bytes(data, new_name)
        except (ValueError, struct.error) as err:
            print(f"[rebrand] skip {pak}: {err}", file=sys.stderr)
            continue
        if not changed:
            continue
        fd, tmp = tempfile.mkstemp(prefix=".rebrand-", dir=str(pak.parent))
        with os.fdopen(fd, "wb") as fh:
            fh.write(patched)
        os.chmod(tmp, pak.stat().st_mode & 0o777)
        os.replace(tmp, pak)
        total += changed
    return total


def self_test() -> int:
    resources = [(10, b"Hello"), (921, OLD_NAME.encode()), (930, b"Chromium is up to date")]
    aliases = [(922, 1)]
    original = build_pak(5, ENC_UTF8, resources, aliases)
    version, enc, parsed, parsed_aliases = parse_pak(original)
    assert (version, enc, parsed, parsed_aliases) == (5, ENC_UTF8, resources, aliases)
    patched, changed = rebrand_bytes(original, DEFAULT_NEW_NAME)
    assert changed == 1
    _, _, after, after_aliases = parse_pak(patched)
    assert after == [(10, b"Hello"), (921, b"Ixo"), (930, b"Chromium is up to date")]
    assert after_aliases == aliases
    again, changed_again = rebrand_bytes(patched, DEFAULT_NEW_NAME)
    assert changed_again == 0 and again == patched
    v4 = build_pak(4, ENC_UTF16, [(1, OLD_NAME.encode("utf-16-le"))], [])
    v4_patched, n = rebrand_bytes(v4, DEFAULT_NEW_NAME)
    assert n == 1 and parse_pak(v4_patched)[2] == [(1, "Ixo".encode("utf-16-le"))]
    print("[rebrand] self-test OK")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("cef_dir", nargs="?")
    parser.add_argument("--name", default=DEFAULT_NEW_NAME)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if not args.cef_dir:
        parser.error("cef_dir is required")
    root = Path(args.cef_dir)
    if not root.is_dir():
        parser.error(f"not a directory: {root}")
    changed = rebrand_dir(root, args.name)
    print(f"[rebrand] {changed} product-name string(s) set to {args.name!r} under {root}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

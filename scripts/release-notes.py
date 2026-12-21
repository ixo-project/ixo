#!/usr/bin/env python3
"""Release notes from CHANGELOG.md.

  release-notes.py --check                 CHANGELOG.md has a section for Cargo.toml's version
  release-notes.py --tag v1.4.0 OUT.md     write that version's section to OUT.md for the
                                           GitHub Release (fails if the tag, Cargo.toml and
                                           CHANGELOG.md disagree)

Every release needs notes, so CI runs --check on every build and the release job uses the
section as the release body.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def cargo_version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r'^\[package\][^\[]*?^version\s*=\s*"([^"]+)"', text, re.M | re.S)
    if not m:
        sys.exit("release-notes: no version in Cargo.toml")
    return m.group(1)


def section(version: str) -> str:
    text = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    m = re.search(
        r"^## \[" + re.escape(version) + r"\][^\n]*\n(.*?)(?=^## \[|\Z)", text, re.M | re.S
    )
    if not m or not m.group(1).strip():
        sys.exit(
            f"release-notes: CHANGELOG.md has no notes for {version}. "
            f"Add a '## [{version}] - YYYY-MM-DD' section before releasing."
        )
    return m.group(1).strip()


def main() -> None:
    args = sys.argv[1:]
    if args == ["--check"]:
        v = cargo_version()
        section(v)
        print(f"release-notes: CHANGELOG.md has notes for {v}")
        return
    if len(args) == 3 and args[0] == "--tag":
        tag, out = args[1], pathlib.Path(args[2])
        version = tag[1:] if tag.startswith("v") else tag
        cv = cargo_version()
        if version.split("-")[0] != cv:
            sys.exit(f"release-notes: tag {tag} does not match Cargo.toml version {cv}")
        body = section(cv)
        prev = re.findall(r"^## \[([^\]]+)\]", (ROOT / "CHANGELOG.md").read_text(encoding="utf-8"), re.M)
        older = prev[prev.index(cv) + 1] if cv in prev and prev.index(cv) + 1 < len(prev) else None
        lines = [f"## What's New in Ixo v{cv}", "", body, ""]
        if older:
            lines.append(
                f"**Full changelog**: https://github.com/ixo-project/ixo/compare/v{older}...{tag}"
            )
        out.write_text("\n".join(lines) + "\n", encoding="utf-8")
        print(out.read_text(encoding="utf-8"))
        return
    sys.exit(__doc__)


if __name__ == "__main__":
    main()

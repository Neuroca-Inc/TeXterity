#!/usr/bin/env python3
"""Fail when the RaTeX release set and reviewed evidence drift apart."""

from __future__ import annotations

import json
from pathlib import Path
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[1]


def fail(message: str) -> None:
    raise ValueError(message)


def exact_version(dependency: object, name: str) -> str:
    value = dependency.get("version") if isinstance(dependency, dict) else dependency
    if not isinstance(value, str) or not value.startswith("="):
        fail(f"workspace dependency `{name}` must use an exact `=version` pin")
    return value[1:]


def main() -> int:
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    direct = {
        name: exact_version(value, name)
        for name, value in workspace["workspace"]["dependencies"].items()
        if name.startswith("ratex-")
    }
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    locked = {
        package["name"]: package["version"]
        for package in lock["package"]
        if package["name"].startswith("ratex-")
    }
    golden = json.loads(
        (ROOT / "tests/golden/renderer/manifest.json").read_text(encoding="utf-8")
    )
    if golden.get("format") != 4:
        fail("renderer golden manifest must be regenerated at format 4")
    renderer = golden.get("renderer")
    if not isinstance(renderer, dict) or not isinstance(renderer.get("upstream"), dict):
        fail("renderer golden manifest lacks its pinned upstream release set")
    reviewed = renderer["upstream"]
    if locked != reviewed:
        fail(f"Cargo.lock RaTeX set {locked!r} differs from reviewed goldens {reviewed!r}")
    for name, version in direct.items():
        if reviewed.get(name) != version:
            fail(f"workspace pin `{name}={version}` differs from reviewed golden release")

    versions = set(reviewed.values())
    if len(versions) != 1:
        fail(f"mixed RaTeX release set is forbidden: {sorted(versions)}")
    release = versions.pop()
    for relative in ["content/corpus/renderer.toml", "content/generated/catalog.toml"]:
        asset = tomllib.loads((ROOT / relative).read_text(encoding="utf-8"))
        if asset.get("renderer_version") != f"ratex-{release}":
            fail(f"{relative} renderer_version does not match RaTeX {release}")
        if asset.get("font_version") != f"ratex-katex-fonts-{release}":
            fail(f"{relative} font_version does not match RaTeX {release}")

    adapter = workspace["workspace"]["package"]["version"]
    if renderer.get("adapter") != adapter:
        fail(f"golden adapter {renderer.get('adapter')!r} differs from workspace {adapter!r}")
    print(
        f"renderer pin: {len(reviewed)} RaTeX crates at {release}; "
        "Cargo, corpus, and golden evidence agree"
    )
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (KeyError, TypeError, ValueError, tomllib.TOMLDecodeError) as error:
        print(f"renderer pin check failed: {error}", file=sys.stderr)
        raise SystemExit(1) from error

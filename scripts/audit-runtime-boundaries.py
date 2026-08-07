#!/usr/bin/env python3
"""Fail when the native application gains a forbidden live dependency.

This complements the crate-layer architecture check with a resolved, host-
filtered dependency audit. Build tooling may use subprocesses and CI may use
the network; the installed application and its first-party runtime crates may
not acquire browser, JavaScript, HTTP-client, or TeX-engine dependencies.
"""

from __future__ import annotations

import json
from pathlib import Path
import re
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]

FORBIDDEN_PACKAGES = {
    # Browser shells and JavaScript engines.
    "boa_engine",
    "deno_core",
    "electron",
    "headless_chrome",
    "quick-js",
    "rquickjs",
    "tauri",
    "tauri-runtime",
    "tauri-runtime-wry",
    "web-view",
    "webbrowser",
    "webview",
    "webkit2gtk",
    "wry",
    # Live HTTP/network clients and servers.
    "awc",
    "curl",
    "hyper",
    "isahc",
    "reqwest",
    "surf",
    "tonic",
    "tokio-tungstenite",
    "tungstenite",
    "ureq",
    # TeX engines or wrappers. The optional document backend is absent in v1.
    "tectonic",
    "tectonic_bridge_core",
    "tectonic_engine_bibtex",
    "tectonic_engine_spx2html",
    "tectonic_engine_xdvipdfmx",
    "tectonic_engine_xetex",
}

FORBIDDEN_SOURCE_APIS = {
    r"\bstd::process::Command\b": "external process execution",
    r"\bprocess::Command\b": "external process execution",
    r"\bstd::net::(?:TcpStream|TcpListener|UdpSocket)\b": "direct network access",
    r"\b(?:reqwest|ureq|hyper|curl|isahc|surf)::": "network client API",
}


def host_triple() -> str:
    verbose = subprocess.check_output(["rustc", "-vV"], text=True)
    for line in verbose.splitlines():
        if line.startswith("host: "):
            return line.removeprefix("host: ")
    raise RuntimeError("rustc did not report its host triple")


def metadata() -> dict:
    output = subprocess.check_output(
        [
            "cargo",
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--filter-platform",
            host_triple(),
        ],
        cwd=ROOT,
        text=True,
    )
    return json.loads(output)


def runtime_package_ids(document: dict) -> set[str]:
    app_ids = {
        package["id"]
        for package in document["packages"]
        if package["name"] == "tutor_app"
    }
    if len(app_ids) != 1:
        raise RuntimeError("expected exactly one tutor_app package")

    nodes = {node["id"]: node for node in document["resolve"]["nodes"]}
    pending = list(app_ids)
    visited: set[str] = set()
    while pending:
        package_id = pending.pop()
        if package_id in visited:
            continue
        visited.add(package_id)
        for dependency in nodes[package_id]["deps"]:
            if any(kind["kind"] is None for kind in dependency["dep_kinds"]):
                pending.append(dependency["pkg"])
    return visited


def dependency_violations(document: dict) -> list[str]:
    runtime = runtime_package_ids(document)
    packages = {package["id"]: package for package in document["packages"]}
    return sorted(
        f"forbidden runtime package {packages[package_id]['name']} "
        f"{packages[package_id]['version']}"
        for package_id in runtime
        if packages[package_id]["name"].lower() in FORBIDDEN_PACKAGES
    )


def source_violations() -> list[str]:
    violations: list[str] = []
    for path in sorted((ROOT / "crates").glob("*/src/**/*.rs")):
        source = path.read_text(encoding="utf-8")
        for pattern, reason in FORBIDDEN_SOURCE_APIS.items():
            if re.search(pattern, source):
                violations.append(f"{path.relative_to(ROOT)}: {reason} is forbidden")
    return violations


def main() -> int:
    try:
        violations = dependency_violations(metadata()) + source_violations()
    except (OSError, RuntimeError, subprocess.CalledProcessError, KeyError) as error:
        print(f"runtime-boundary audit could not run: {error}", file=sys.stderr)
        return 2
    if violations:
        print("runtime-boundary audit failed:", file=sys.stderr)
        for violation in violations:
            print(f"  - {violation}", file=sys.stderr)
        return 1
    print("runtime-boundary audit passed: native app has no browser, network, or TeX engine")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

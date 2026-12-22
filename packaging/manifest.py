#!/usr/bin/env python3
"""Writes and signs latest.json, which the in-app updater reads.

    packaging/manifest.py DIST KEY.pem [BASE_URL]

DIST holds every installer. Fails when one is missing."""
import hashlib
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FILES = {
    "macos-aarch64": "Velic_mac_aarch64.app.tar.gz",
    "macos-x86_64": "Velic_mac_x64.app.tar.gz",
    "windows-x86_64": "Velic_windows_x64-setup.exe",
    "linux-appimage-x86_64": "Velic_linux_x64.AppImage",
    "linux-appimage-aarch64": "Velic_linux_aarch64.AppImage",
    "linux-deb-x86_64": "Velic_linux_x64.deb",
    "linux-deb-aarch64": "Velic_linux_aarch64.deb",
    "linux-rpm-x86_64": "Velic_linux_x64.rpm",
    "linux-rpm-aarch64": "Velic_linux_aarch64.rpm",
}
dist, key = sys.argv[1], sys.argv[2]
version = re.search(r'^version = "(.*)"', open(f"{ROOT}/Cargo.toml").read(), re.M).group(1)
base = sys.argv[3] if len(sys.argv) > 3 else f"https://github.com/harshrastogii/velic/releases/download/v{version}"
only = os.environ.get("ONLY")  # local tests: one target
files = {}
for target, name in FILES.items():
    if only and target != only:
        continue
    data = open(f"{dist}/{name}", "rb").read()
    files[target] = {"url": f"{base}/{name}", "sha256": hashlib.sha256(data).hexdigest(), "size": len(data)}
notes = open(f"{ROOT}/.github/release-notes.md").read().strip()
out = f"{dist}/latest.json"
with open(out, "w") as f:
    json.dump({"version": version, "notes": notes, "files": files}, f, indent=1)
subprocess.run([os.environ.get("OPENSSL", "openssl"), "pkeyutl", "-sign", "-rawin", "-inkey", key, "-in", out, "-out", f"{out}.sig"], check=True)
assert os.path.getsize(f"{out}.sig") == 64
print(f"signed {out}: {version}, {len(files)} files")

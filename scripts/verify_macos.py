#!/usr/bin/env python3
"""Verify a built app, never confuse ad-hoc packaging with public distribution."""
import argparse
import json
import plistlib
import re
import subprocess
from pathlib import Path


def run(*args):
    result = subprocess.run(args, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, check=True)
    return result.stdout.strip()


def signature_checks(signature):
    required = {
        "Developer ID Application signature": "Authority=Developer ID Application:" in signature,
        "hardened runtime": bool(re.search(r"flags=.*\bruntime\b", signature)),
        "secure timestamp": "Timestamp=" in signature and "Timestamp=none" not in signature,
        "team identifier": bool(re.search(r"TeamIdentifier=[A-Z0-9]{10}\b", signature)),
    }
    failed = [name for name, ok in required.items() if not ok]
    if failed:
        raise ValueError("Public release requires " + ", ".join(failed))


def verify(app, local=False):
    app = Path(app).resolve()
    with (app / "Contents/Info.plist").open("rb") as stream:
        info = plistlib.load(stream)
    expected = {"CFBundleIdentifier": "io.github.riley.Symphos", "CFBundleExecutable": "symphos", "LSMinimumSystemVersion": "14.2", "CFBundlePackageType": "APPL"}
    for key, value in expected.items():
        if info.get(key) != value:
            raise ValueError(f"Unexpected {key}: {info.get(key)!r}")
    version = info.get("CFBundleShortVersionString", "")
    if not re.fullmatch(r"\d+\.\d+\.\d+", version) or info.get("CFBundleVersion") != version:
        raise ValueError("Bundle versions must match the three-component Cargo version")
    if not info.get("NSAudioCaptureUsageDescription"):
        raise ValueError("Missing audio-capture privacy explanation")
    resources = app / "Contents/Resources"
    for name in ["THIRD_PARTY_NOTICES.md", "LICENSE", "Licenses/COPYING", "Licenses/LICENSE.txt", "Licenses/Cargo/cargo-packages.json"]:
        if not (resources / name).is_file():
            raise ValueError(f"Missing bundled license: {name}")
    executable = app / "Contents/MacOS/symphos"
    build = run(str(executable), "--version")
    if not build.startswith(f"Symphos {version} · build ") or "development" in build:
        raise ValueError("Bundle must contain the matching standard build, without development mode")
    architectures = run("lipo", "-archs", str(executable)).split()
    if not architectures or any(a not in ("arm64", "x86_64") for a in architectures):
        raise ValueError(f"Unexpected binary architecture: {architectures}")
    # Inspect all load commands; do not accept a binary that cannot run on the
    # minimum OS advertised by its Info.plist.
    commands = run("otool", "-l", str(executable))
    minimums = re.findall(r"^\s*minos (\d+(?:\.\d+){1,2})$", commands, re.M)
    if not minimums or any(tuple(map(int, v.split('.'))) > (14, 2, 0) for v in minimums):
        raise ValueError(f"Binary deployment target exceeds macOS 14.2: {minimums}")
    run("codesign", "--verify", "--deep", "--strict", str(app))
    signature = run("codesign", "-d", "--verbose=4", str(app))
    if not local:
        signature_checks(signature)
        run("xcrun", "stapler", "validate", str(app))
        run("spctl", "--assess", "--type", "execute", "--verbose=4", str(app))
    return {"version": version, "architectures": architectures, "minimum_macos": "14.2", "verification": "local-only" if local else "signed-notarized-stapled", "app": str(app), "build": build}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path)
    parser.add_argument("--local", action="store_true", help="Allow an ad-hoc local build; never use for public artifacts")
    args = parser.parse_args()
    try:
        print(json.dumps(verify(args.app, args.local), indent=2))
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Verification failed: {error}\n")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Build, notarize, verify and archive a release candidate. Never publishes it."""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path
from verify_macos import verify

ROOT = Path(__file__).resolve().parent.parent


def run(*args, **kwargs):
    return subprocess.run(args, cwd=ROOT, check=True, **kwargs)


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def require_environment(env):
    identity = env.get("SYMPHOS_SIGN_IDENTITY", "")
    profile = env.get("SYMPHOS_NOTARY_PROFILE", "")
    if not identity.startswith("Developer ID Application:") or not profile:
        raise ValueError("Set SYMPHOS_SIGN_IDENTITY to a Developer ID Application identity and SYMPHOS_NOTARY_PROFILE to an existing notarytool keychain profile. No credentials are stored in the repository.")
    return identity, profile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Check prerequisites without building, signing or uploading")
    args = parser.parse_args()
    try:
        if sys.platform != "darwin":
            raise ValueError("Build a macOS release on macOS")
        identity, profile = require_environment(os.environ)
        version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
        if output("git", "status", "--porcelain"):
            raise ValueError("Release candidates require a clean checkout, including untracked files")
        commit = output("git", "rev-parse", "HEAD")
        if output("git", "describe", "--exact-match", "--tags", "HEAD") != f"v{version}":
            raise ValueError(f"Create the reviewed v{version} tag before making a release candidate")
        run("xcrun", "--find", "notarytool", stdout=subprocess.DEVNULL)
        run("xcrun", "--find", "stapler", stdout=subprocess.DEVNULL)
        if args.check:
            print(f"Release prerequisites present for {version} ({commit[:12]}). Signing/notary credentials not yet exercised.")
            return
        env = os.environ.copy()
        env["MACOSX_DEPLOYMENT_TARGET"] = "14.2"
        # The existing local packager builds with --locked and no development feature.
        # Re-sign the complete bundle explicitly below with hardened runtime.
        env.pop("SYMPHOS_SIGN_IDENTITY", None)
        run("bash", "scripts/build-macos.sh", env=env)
        destination = ROOT / "target/distribution"
        destination.mkdir(parents=True, exist_ok=True)
        arch = "-".join(output("lipo", "-archs", str(ROOT / "target/macos/Symphos.app/Contents/MacOS/symphos")).split())
        prefix = f"Symphos-{version}-macOS-{arch}"
        if any(destination.glob(prefix + "*")):
            raise ValueError("Candidate artifacts already exist. Archive them before retrying; releases are never overwritten.")
        with tempfile.TemporaryDirectory(prefix="symphos-release-") as temporary:
            app = Path(temporary) / "Symphos.app"
            shutil.copytree(ROOT / "target/macos/Symphos.app", app)
            # Allow user-selected hardware audio inputs under the hardened runtime.
            keychain = os.environ.get("SYMPHOS_SIGN_KEYCHAIN")
            signing_keychain = ["--keychain", keychain] if keychain else []
            notary_keychain = ["--keychain", keychain] if keychain else []
            run("codesign", "--force", "--options", "runtime", "--entitlements", str(ROOT / "assets/macos/AudioInput.entitlements"), "--timestamp", "--sign", identity, *signing_keychain, str(app))
            submission = Path(temporary) / "submission.zip"
            run("ditto", "-c", "-k", "--keepParent", str(app), str(submission))
            result = output("xcrun", "notarytool", "submit", str(submission), "--keychain-profile", profile, *notary_keychain, "--wait", "--timeout", "30m", "--output-format", "json")
            notary = json.loads(result)
            (destination / f"{prefix}-notary.json").write_text(json.dumps(notary, indent=2) + "\n")
            if notary.get("status") != "Accepted":
                raise ValueError(f"Notarization did not succeed ({notary.get('id')}); retrieve its notarytool log before retrying")
            run("xcrun", "stapler", "staple", str(app))
            manifest = verify(app)
            manifest.pop("app", None)
            manifest.update({"commit": commit, "rust": output("rustc", "--version"), "notary_submission": notary["id"]})
            archive = destination / f"{prefix}.zip"
            run("ditto", "-c", "-k", "--keepParent", str(app), str(archive))
            # Corresponding MIT/LGPL source, including all vendored projectM
            # modifications and original scene assets; no local user/workspace data.
            source = destination / f"{prefix}-source.tar.gz"
            run("git", "archive", "--format=tar.gz", "--prefix=symphos/", "--output", str(source), "HEAD")
            manifest["sha256"] = {}
            for artifact in (archive, source):
                with artifact.open("rb") as stream:
                    manifest["sha256"][artifact.name] = hashlib.file_digest(stream, "sha256").hexdigest()
            (destination / f"{prefix}-manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
            (destination / f"{prefix}-SHA256SUMS.txt").write_text("".join(f"{digest}  {name}\n" for name, digest in manifest["sha256"].items()))
        print(f"Verified candidate: {destination / prefix}.zip\nComplete the hardware/clean-install release checklist before publishing.")
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Release stopped: {error}\n")


if __name__ == "__main__":
    main()

# Releasing Symphos

Symphos remains pre-release. A merged PR or a successful local app build is not a
public release. This process produces a reviewable release candidate and keeps
publication separate from building/signing.

## Repository checks

Run the normal and development checks in [CONTRIBUTING.md](../CONTRIBUTING.md),
including Python release-tool tests. The regular CI checks Linux/macOS source,
headless shaders, creative-document validation and local macOS packaging. GPU,
encoder, power and window-system tests require actual hardware.

Review [CHANGELOG.md](../CHANGELOG.md), dependency updates, license notices,
known issues and performance evidence. Bump the Cargo package/workspace version
as appropriate and commit Cargo.lock. Keep the version consistent across release
notes and the `vX.Y.Z` tag; bundle versions are generated from Cargo. The release
script refuses a dirty checkout or a mismatched/missing tag. Do not tag a build
that has not been reviewed and verified.

The bundled projectM source is statically linked. Publish the corresponding
source archive alongside each binary, including vendored modifications, lockfile,
licenses and the build/relink instructions in [milkdrop.md](milkdrop.md). Original
Symphos code is MIT; the combined executable includes other licensed components.
The license collector bundles Cargo license texts, metadata/author attribution,
upstream notices omitted by some crate packages, and independent font licenses.
Review entries marked `license_text_fallback` after dependency changes; a generic
SPDX text plus Cargo metadata is an audit aid, not a substitute for reviewing
upstream attribution requirements. Unknown fallback expressions stop packaging.

## Local build

```sh
./scripts/build-macos.sh
python3 scripts/verify_macos.py --local target/macos/Symphos.app
```

This is an ad-hoc/local developer build. Verification reports **local-only**.
Do not publish it as a signed/notarized download. The app targets macOS 14.2+;
its binary architecture is the build host's architecture. This workflow does
not claim a universal binary or an untested Intel build.

## Signed candidate

Use a Developer ID Application signing identity and an existing `notarytool`
keychain profile. Keep credentials out of the checkout and command transcripts.
`SYMPHOS_SIGN_KEYCHAIN` optionally selects a dedicated keychain. With the reviewed
version tag checked out:

```sh
export SYMPHOS_SIGN_IDENTITY='Developer ID Application: …'
export SYMPHOS_NOTARY_PROFILE='symphos-release'
python3 scripts/release_macos.py --check
python3 scripts/release_macos.py
```

The script builds with `--release --locked`, copies a fresh local bundle into a
temporary staging directory, signs with hardened runtime and a secure timestamp,
submits a ZIP to Apple's notary service, requires **Accepted**, staples the ticket,
and verifies code signature, deployment target, architecture, licenses, stapling
and Gatekeeper assessment. It then creates the final ZIP, corresponding source
archive, SHA-256 checksums and JSON provenance manifest in `target/distribution`.
It never publishes a GitHub Release or overwrites existing candidate artifacts.
If submission fails/times out, inspect the recorded submission ID and retrieve
its notarytool log; do not bypass verification or publish the submission ZIP.

The workflow follows Apple's [notarization requirements](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution/)
and [custom command-line workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow).
Review those requirements when updating the pipeline.

The manual **macOS release candidate** GitHub workflow checks out a supplied tag,
runs checks before accessing signing credentials, creates a temporary keychain,
builds/verifies the candidate and retains artifacts for fourteen days. Configure
a protected `release-candidate` environment with required reviewers and secrets:

- `MACOS_CERTIFICATE_BASE64`, `MACOS_CERTIFICATE_PASSWORD`
- `MACOS_SIGN_IDENTITY` (full Developer ID Application identity)
- `NOTARY_APPLE_ID`, `APPLE_TEAM_ID`, `NOTARY_APP_PASSWORD`

No credentials or environment protection are configured by this code change.
The workflow has read-only repository permissions and no publishing step.

## Hardware and clean-install gate

Record the candidate checksum, build ID, OS, architecture, GPU, display/scaling,
audio source, target cadence, test duration and evidence. Mark failures explicitly.

- [ ] Clean machine/user account: downloaded/quarantined app launches through
  Gatekeeper, with the stapled ticket also checked offline; drag to Applications.
- [ ] First capture permission, denial, later permission enablement, and clear
  recovery guidance; real system audio and each supported input source.
- [ ] Output open/close/reopen, source pinning, aspect ratio, F/Esc, editor
  minimized/occluded, native fullscreen transition and quitting with output open.
- [ ] External display: move between displays, mixed Retina scaling, fullscreen
  on intended screen, disconnect/reconnect, return from sleep, 60 Hz projector.
- [ ] Small editor (640×480), common laptop (1280×800 / 1440×900), large desktop
  (1920×1080 / 2560×1440), 1×/1.5× UI scaling, portrait/narrow output.
- [ ] A/B capture, recall, morph, Undo/Redo, project reopen, independent preset
  saves, scene duplication/deletion, imported media, old project migration.
- [ ] Record while output is open: same and different component, audio/video sync,
  Stop/finish/cancel, full disk, invalid destination, long recording.
- [ ] Sustained playback across representative CPU/GPU scenes; bounded particle
  counts/histories/readbacks and stable memory trend after warmup. Include frame
  p95/p99, capture drops, and actual output delivery cadence. An overnight run is
  still required before advertising unattended overnight reliability.
- [ ] Keep-awake enabled/disabled/paused and normal system sleep restored on quit.
- [ ] Corresponding-source/relink instructions, dependency attribution, and all
  redistributed media/font licenses reviewed for this exact candidate.
- [ ] Linux graphical PipeWire session verified for any Linux support claim.

## Publication and maintenance

After the candidate passes, publish the exact verified ZIP/source/checksums with
release notes, supported platforms, known limits and links for support. Do not
rebuild a different binary after approval. Keep the previous stable artifact for
rollback; if a critical issue appears, withdraw the affected download and link a
known-good version or source fix. Never silently replace a released artifact.

Triage crash/data-loss/capture regressions first. Give bug reports reproducible
fixtures and platform labels, maintain the changelog and roadmap, and review
weekly dependency PRs with the same format/lint/test/native gates. The pinned
framework fix must be retested before removing it during a framework upgrade.
Automated updating, purchase/licensing infrastructure, a public community site,
VST integration and a third-party visualizer SDK are separate product decisions.

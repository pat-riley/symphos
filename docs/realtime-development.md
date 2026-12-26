# Live reload development

Development builds use limited debug symbols and disable Rust's incremental
object cache to avoid accumulating large intermediate files during frequent
rebuilds. Before a supervised build, the watcher checks `target/debug`; above
12 GiB of allocated storage it waits for Cargo's build lock, clears the debug
artifacts while retaining that lock file, and rebuilds.
This retains `target/dev` (workspace, presets, and the last working app), release
builds, and all source files. With no builds running, manual reclamation can use
`cargo clean --profile dev`;
never remove the entire `target` directory while using the development workspace.

Run the development app and its file watcher with one command from this checkout:

```sh
./scripts/dev.sh
```

The first launch uses generated stereo audio. Later launches restore the saved
audio mode. The separate **Symphos Dev** app uses the same navigation as the
regular app, uses the development Cargo profile, and keeps the normal app's installation and runtime separate.
Rust, Python 3, and the usual platform build dependencies are required; no extra
watcher package is needed. On Mac, the supervisor creates and locally signs
`target/dev/Symphos Dev.app`. On Linux it runs `target/dev/symphos` in the current
graphical session.

## Edit and save

Rust/native source changes are debounced, compiled, and packaged while the
current app stays open. A successful build closes the supervised dev process,
replaces its executable, and relaunches it. A failed compile or packaging step
keeps the last working app open and reports the failure in the watcher terminal and `target/dev/build.log`.
The supervisor controls only the child it launched. Ctrl+C stops that development
session. One supervisor can run per checkout.

On macOS, use `./scripts/dev.sh --stage-only` to build a signed copy under
`target/dev/staging/` without touching the installed bundle. The script prints
the new path. If the installed app was launched independently or the process
list is unavailable, publishing also leaves the signed build in staging.
Replacing a running bundle can invalidate system audio capture when macOS
checks the app again. Quit the old copy before opening a staged build since
both use the same development workspace.

Code edits use rebuild and relaunch. Palette and UI-scale edits apply to the
running app without a restart. Rust function hot-patching is not implemented.
Incremental build times depend on the changes and the machine; small source
changes were observed in roughly 2–8 seconds on the development Mac after warming
the build cache. Initial builds and dependency changes take longer.

The saved development workspace includes all component settings in each
pane, pane assignments, selected pane, inspector visibility and width, divider
positions, shared analysis and meter controls, app theme, optional UI zoom, audio mode, and window size and
position. It deliberately excludes samples, histories, frozen frames, textures,
and meter peaks. Panel fullscreen and disclosure/scroll state remain transient.
State is checkpointed during use and on graceful exit. An
invalid/incompatible workspace starts with defaults and retains the rejected
file for inspection. The regular app also restores its workspace, using its
platform configuration directory. Dev state and presets remain isolated under
`target/dev`; see [workspace layouts and presets](workspace-layouts.md).

Useful command options:

```sh
./scripts/dev.sh --demo-audio    # Force generated audio on each relaunch
./scripts/dev.sh --system-audio  # Force real capture on each relaunch
./scripts/dev.sh --once          # Build and run without watching
./scripts/dev.sh --build-only    # Package without launching
./scripts/dev.sh --check         # Check normal and development builds
```

Generated audio does not play sound or open an audio device. It drives the real
analysis pipeline with pulsing bass and independent stereo tones. Choose
**Settings → Audio → Use system audio** to switch to computer playback while
running in demo mode. The workspace remembers the choice. Run
`./scripts/dev.sh --system-audio` for real capture, or `--demo-audio` for generated
audio. Rebuilding an ad-hoc signed Mac app may require
renewed system-audio permission; generated audio avoids that dependency while
working on visuals. The normal audio backend remains the path for real device
and performance validation.

## Live palette and scale

Edit `target/dev/theme.json` while the dev app runs. For example:

```json
{
  "name": "My development palette",
  "accent": "#f59e0b",
  "selection": "#a86210",
  "ui_scale": 1.1
}
```

Omitted fields use the built-in dev defaults. Colors use `#RRGGBB`; `ui_scale`
accepts 0.6–2.0. The app checks this file every 200 ms. Invalid JSON, unknown
keys, or invalid values keep the last working theme and record an
entry in the regular issue log. See `assets/development/theme.json` for the
complete palette.

In Settings → Theme & Colors, choose **Automatic** to use this live palette.
An explicit app theme takes precedence while the file continues to be watched.
Settings → Display & Layout → Interface zoom takes precedence over the file
scale; **Use default zoom** returns control to the file. The `navigation` color
controls the top bar. See [Application Settings](application-settings.md).

These overrides apply to the dev app. To retain an approved starting palette
in Git, copy the values into the tracked development template. Changes intended
for the normal app should be implemented in its theme system separately.

## Development files and diagnostics

| File under `target/dev` | Purpose |
| --- | --- |
| `theme.json` | Live palette and UI scale |
| `workspace.json` | Versioned settings-only checkpoint, including tiled layout |
| `presets.json` | User layout, full-view, and component preset library |
| `colors.json` | Shared saved gradients and named swatches |
| `workspace.rejected.json` | Most recent invalid checkpoint retained for recovery |
| `status.json` | Latest supervisor build status |
| `control.json` | Supervisor's graceful-close request |
| `build.log` | Latest compilation output |
| `app.log` | Development app stdout/stderr |

These generated files are ignored by Git. `cargo clean` removes the target
folder, including this development state; copy useful theme values
elsewhere first. The ordinary issue log remains available inside the app.

## Verification

The visualizer modulation milestone adds frequency/ADSR drag tests, per-target
routing isolation, silence/retrigger checks, layer redistribution, and migration
coverage. Its live Mac inspector was checked for spectrum/envelope contrast and
compact mapping rows. See [Audio mappings](audio-modulation.md) for usage.

Mac normal and development builds pass formatting, Clippy, and tests. The
normal suite passes 188 tests and the development suite passes 198 tests; both
retain six ignored manual timing probes (including cached features, Veroni, Strata, and Flux). Four Python supervisor tests
cover source watching, successful publishing, atomic control writes, and failed
builds retaining the current app. Settings coverage includes title-bar dragging,
category navigation, Escape priority, preference restoration, and manual theme/zoom
precedence over automatic palette refresh. A frozen-waveform rendering regression
checks that GUI skin changes leave visual colors, frozen samples, and component
settings unchanged.

A live watcher check intentionally introduced a compilation error, verified the
running build was retained, restored the source, and verified that the successful
relaunch restored pane/global settings. A live palette check changed the accent
and selection colors to amber while the build status/generation stayed unchanged.
The generated signal was exercised in the running app.

The Veroni timing probe can be run with:

```sh
cargo test --features development modules::veroni::tests::render_timing -- --ignored --nocapture
```

On the development Mac it measured approximately 0.44 ms/frame at 128 cells and
1.06 ms/frame at 240 cells for UI drawing and tessellation at 1600×900 points.
These are local CPU measurements, not end-to-end GPU frame times or Linux results.

Strata's corresponding probe is
`cargo test --features development modules::strata::tests::render_timing -- --ignored --nocapture`.
After adding per-layer frequency mapping, it measured 1.04 ms/frame at default settings and 5.51 ms/frame
at maximum layers, grid detail, dust, and grain counts. It includes geometry,
depth sorting, UI drawing, and tessellation; GPU presentation is excluded.

Flux's corresponding probe is
`cargo test --features development modules::flux::tests::render_timing -- --ignored --nocapture`.
With the dispersed cloud and orbit-magnetism model, it measured 2.44 ms/frame
at the default 6,000 particles and 10.57 ms/frame at 20,000 particles on the same Mac. It includes fixed-step simulation, depth
sorting, UI drawing, and tessellation; GPU presentation is excluded.

The current rendering probes were run serially to avoid contention between tests:
`cargo test --features development render_timing -- --ignored --nocapture --test-threads=1`.
The live app may still consume CPU/GPU, so these remain local measurements rather
than isolated benchmark or frame-rate guarantees.

`cargo test --features development feature_cache_timing -- --ignored --nocapture`
measured the shared feature-cache construction at 0.026 ms for FFT 8192 and
0.043 ms for FFT 16384. Twenty-four band queries against the reused cache took
0.944 µs and 1.065 µs respectively. These costs are on the analysis/UI test path,
not capture callbacks, and exclude the FFT itself.

CI includes the development feature and supervisor tests on Mac and Linux.
A real Omarchy session is still required for desktop-device and graphics
regression evidence; container checks cannot provide that hardware coverage.

### Reproducible session metrics

In supervised development builds, the same CSV capture available in Help →
Performance can be controlled through `target/dev/control.json`. Write a fresh
request value for each command, after the app reports Ready:

```json
{"action":"capture-performance","path":"/tmp/symphos-playback.csv","request":1}
```

The destination must not already exist. Stop/flush without closing the app with
`{"action":"stop-performance-capture","request":2}`. Commands are handled on
the UI lane and the bounded writer runs separately. Existing command contents
are ignored on app launch, so a rebuild does not silently restart a recording.
Always record the build, pane configuration, display target, capture source,
window visibility and competing CPU/GPU workloads when interpreting results.
Master diagnostics include canvas dimensions, the target and measured
render cadence, and the count of skips while the GPU queue was occupied.

### Master composition performance

Run the compositor and Retina editor probes separately to avoid GPU contention:

```sh
cargo test --locked --features development benchmark_master_preview -- --ignored --nocapture
cargo test --locked --features development benchmark_master_editor -- --ignored --nocapture
```

The first waits for GPU completion for each frame at 960 × 540, 1080p and
1440p canvases with two and four layers, with and without bloom. The second
renders the editor and mix together for 25 seconds at each of four
configurations, using generated audio features, a 1440 × 900 point viewport
at Retina scale, and Waterfall, Filament, Cymatics and Spectrum.

Measured on the Apple M4 Pro on December 18, 2026:

| Configuration | Before | Optimized |
| --- | ---: | ---: |
| 1080p, four layers with bloom, median frame time | 4.46 ms | 3.54 ms |
| 1440p, four layers with bloom, frame-time p95 | 5.44 ms | 4.25 ms |
| 1080p, two shader layers with bloom, frame-time p95 | 3.32 ms | 2.46 ms |

| Retina editor test | Canvas | Mean Master render FPS | GPU-busy skips |
| --- | --- | ---: | ---: |
| Expanded, 60 FPS target | 2880 × 1620 | 60.0 | 0 |
| Expanded, 120 FPS target | 2880 × 1620 | 119.2 | 0 |
| Docked, 60 FPS target | 1600 × 900 | 60.0 | 0 |
| Docked, 120 FPS target | 1600 × 900 | 120.0 | 0 |

Native testing used an isolated four-layer workspace with demo audio at
120 FPS. The windowed audience view ran at 1920 × 1080 near 120 render FPS;
automatic fullscreen reached 3840 × 2160 at approximately 118 render-loop FPS
over 28 seconds after warmup. Frame-interval p95 was roughly 12.6 ms and
physical footprint was approximately 881–885 MiB at 4K. No GPU-busy skips
or audio capture drops were observed. The native test included resizing and
fullscreen transitions, which can produce a temporary allocation hitch. These
measurements describe render cadence on this machine, and longer unattended
playback and physical external display tests remain part of release verification.

The existing `benchmark_all_output_paths_at_120_fps` probe also passed for
all 24 built-in visualizers at 1080p, including GPU readback. Undertow and
Holographic Knot had the highest p95 times at 8.65 and 8.94 ms, respectively,
slightly above the 8.33 ms frame budget. Their internal shader quality and
composition complexity remain relevant when selecting a 120 FPS target.

An accelerated signal-only lifecycle soak is available as
`cargo test --features development soak_one_hour_of_guided_signal_processing -- --ignored --nocapture`.
It is not a real-time renderer/memory soak. On macOS, the ignored
`native_assertions_are_idempotent_and_release_on_stop_and_drop` test verifies
process-owned power assertions with `pmset`.

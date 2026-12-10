# Output and release verification — 9 December 2026

This is development/release-candidate evidence, not approval to publish a binary.
Hardware: Apple M4 Pro, Mac16,8, 24 GiB RAM; macOS 26.6.1 (25G76), Rust 1.99.0.
Native GPU tests use Metal. UI/performance observations use an isolated
`/tmp/symphos-release-qa` development workspace with generated demo audio; the
user's saved workspace was not replaced. Builds/other desktop activity ran on
the same machine, so these are practical checks rather than isolated lab results.

## Independent native output

Observed through the packaged app:

- View → Output Window opens a separate native window containing the chosen image
  and normal macOS titlebar/traffic lights; no pane header or editor controls.
- F enters native fullscreen; Esc restores windowed output.
- Closing output leaves the editor running; it can be reopened.
- Output Settings can pin Frequency spectrum while the editor selection remains
  Waterfall; changing the selection does not silently change output.
- Output continues while the editor is minimized. The first pass exposed a
  framework cadence regression; the patched comparison below verifies the fix.

Physical external-display selection/hot-plug/mixed scaling and a clean-machine
notarized install were not tested. Follow [the release checklist](../../releasing.md).

## Native layout and interaction checks

The final packaged development app was exercised at approximately 768-, 1024-
and 1440-point editor widths on the built-in Retina display. At the compact
width, the scene-pack gallery wraps image/text cleanly, all four mapped factory
macro controls remain visible, and A/B capture/recall controls have their own row
above the morph slider. Solar Drift was added without replacing the initial
scene. Moving its morph to B visibly updated its four mapped values and the
particle/orb motion. Factory macros retain their artistic names while the label
below each knob identifies the underlying parameter; their ranges stay inside
the visualizer's supported limits.

Output was opened with a 3840×2160 canvas and then resized to approximately
320×180 content points; the image remained aspect-correct and the editor stayed
alive when output closed. This is a 4K render-target smoke check, not a measured
4K/60 FPS guarantee or an external-display test. The output controls were then
restored to 1920×1080.

Very small scientific multi-pane layouts still have crowded axis labels. That
existing layout limitation, physical external displays and prolonged all-hidden
recording are remaining manual verification items, not completed coverage.

## Minimized-editor playback comparison

Same four-pane default workspace, pinned Spectrum output, 1920×1080 canvas,
60 FPS target. The editor was minimized and output was visible. These captures
are from intermediate development builds on this branch, before the final
hidden-recording safeguard/editor texture optimization; they measure the native
parent/child cadence change. The CSV `minimized` flag was false on this AppKit
path despite the observed editor minimize action; use the native observation,
not that flag, to identify this scenario.

| Measurement | Before patch | After patch |
| --- | ---: | ---: |
| Captured duration | 171.0 s | 609.2 s |
| Average UI/render-loop cadence from frame deltas | 8.39 FPS | 59.90 FPS |
| Median rolling frame p95 | 121.43 ms | 16.78 ms |
| Median rolling frame p99 | 122.25 ms | 16.86 ms |
| Maximum sampled rolling p95 | 122.28 ms | 18.29 ms |
| Median rolling UI CPU p95 | 8.87 ms | 3.82 ms |
| Reported capture drops | 0 | 0 |
| Resident memory, first → last | 149.9 → 129.9 MiB | 161.3 → 142.1 MiB |
| Physical footprint, first → last | 365.0 → 357.9 MiB | 331.7 → 369.5 MiB |

Raw data: [before](output-before.csv), [after](output-after.csv).
The after run's final two minutes stayed between 361.0 and 369.5 MiB physical
footprint. Resident memory fell, but the footprint increase means this finite
run cannot establish absence of a slow leak. Perform the overnight/all-scene
memory gate and GPU allocation inspection before promising unattended reliability.
These counters describe render-loop cadence, not a measurement of physical
monitor scanout, audio-to-photon latency, or system-audio capture quality.

The fix is narrowly documented in
[the pinned framework patch](../../../vendor/eframe/SYMPHOS_PATCH.md). The framework
keeps its hidden-window idle protection when no visible immediate output depends
on the parent and active recording has not opted into offscreen frames.

## GPU and encoder checks

- All **19 visualizers** rendered into the offscreen target with GPU validation
  enabled; no validation errors. The test checks dimensions and readback delivery.
- All **six factory scenes** rendered with measured timestamped spectrum history,
  nontrivial pixel output, and no missed readbacks. Their shipped 640×360 previews
  come from those renders, not generated mockups.
- Hardware movie output passed at **60 and 120 FPS**: 60/120 captured frames,
  zero missed frames and zero dropped audio samples in the short pipeline test;
  the test verifies file tracks, timestamps and audio/video durations.
- [1080p benchmark](output-1080p.txt) includes GPU wait and pixel readback, which
  the clean output window does not need. Selected results:

| Default visualizer | Median | p95 | Worst |
| --- | ---: | ---: | ---: |
| Waterfall | 1.72 ms | 2.84 ms | 4.06 ms |
| Magnosphere | 3.16 ms | 4.51 ms | 5.24 ms |
| Spectral Bloom | 4.16 ms | 12.30 ms | 13.40 ms |
| Filament | 7.36 ms | 22.64 ms | 23.81 ms |
| Flux | 4.96 ms | 18.01 ms | 33.34 ms |

The benchmark name says “at 120 FPS” because of its configured render clock; it
is a throughput test, not evidence that every component sustains 120 FPS.
Filament/Flux tails exceeded a 60 FPS budget in this run. Adjust their complexity
and verify the intended workload/hardware rather than advertise blanket rates.
[Scene rendering timings](scene-rendering.txt) cover the factory settings at 640×360.

Reproduction:

```sh
MACOSX_DEPLOYMENT_TARGET=14.2 cargo test --features development all_visualizers_render_to_exact_output_dimensions -- --ignored --nocapture
MACOSX_DEPLOYMENT_TARGET=14.2 cargo test --features development factory_scene_output_previews -- --ignored --nocapture
MACOSX_DEPLOYMENT_TARGET=14.2 cargo test --features development benchmark_all_output_paths_at_120_fps -- --ignored --nocapture
MACOSX_DEPLOYMENT_TARGET=14.2 cargo test --features development output_to_movie_preserves_audio_and_60_or_120_fps_timestamps -- --ignored --nocapture
```

These ignored tests require native GPU/encoder access; headless/sandboxed execution
without a Metal adapter is not a rendering test result.

## Automated and packaging checks

`./scripts/dev.sh --check` passes formatting, normal/development Clippy and tests:
542 standard app tests, 600 development app tests, and 12 Python tests.
The separate visuals workspace suite passes seven ordinary tests; native GPU
checks are reported above rather than implied by headless CI.

Regression tests cover A/B immutable endpoints, finite/bounded morph values,
missing targets, old document defaults, save/reopen, creative Undo/Redo, source
pinning/deletion, and snapshot-control layouts at 240/320/480/640/1280-point dock
widths. These layout tests verify bounds and separation from the macro controls.
Native screen-size observations and remaining limitations belong in the PR.

Local release packaging was verified with arm64 architecture, macOS 14.2 minimum,
matching bundle versions, standard (non-development) build identity, strict code
signature, and collected notices for 204 Cargo packages including the vendored
framework. `--local` correctly reports **local-only**. No Developer ID identity,
notary account, GitHub environment secrets or protections were provisioned, and
no public binary was uploaded/published. The signed/notarized workflow remains
untested until those credentials and clean-install/hardware checks are supplied.

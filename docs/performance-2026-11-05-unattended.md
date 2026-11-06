# Unattended playback and guided response — 5 November 2026

This pass improves the existing guided Signals workflow and adds optional macOS
idle-sleep protection and bounded session diagnostics. It does not implement
visualizer authoring packages, an Export workspace, layered composition or VST.

## Response controls

Snappy, Balanced and Swell edit existing detector envelope timings; opening the
inspector never changes saved custom processing. Final smoothing is now visible
because a long final filter can mask a fast detector attack. Hit envelopes expose
decay and sustain. Both live trace values are labeled and share a scale. These are
control-response settings, not a measured audio-to-visible latency improvement.
Capture/analysis cadence and the independent audio callback are unchanged.

## Power behavior

The opt-in Display & Layout preference owns macOS system-idle and display-idle
power assertions while any pane plays or recording is active. It releases on
all-pane pause (unless recording), disabling, or exit. Acquisition failure is shown
in Settings and recorded once per request transition. The native test checks
idempotent acquisition and release on stop/drop using `pmset`. macOS also releases
assertions on process death. This feature does not change persistent OS sleep or
screen-lock settings, or override lid closure/explicit Sleep. See Apple's
[public IOPMLib contract](https://github.com/apple-oss-distributions/IOKitUser/blob/main/pwr_mgt.subproj/IOPMLib.h).
Other platforms currently show the preference disabled.

## Automated checks

- Normal workspace: 543 passing tests; development workspace: 599 passing tests.
  Clippy passes with warnings denied in both configurations. Hardware/explicit
  tests remain opt-in.
- Response shortcut persistence/identity and faster attack/release at 60/120/240 Hz.
- Existing guided-inspector/custom-chain preservation and audio/modulation routing checks.
- Session counters retain a hitch after it leaves the rolling 600-frame window;
  reset clears the counters. Metric buffers stay bounded.
- CSV capture rejects an existing destination, flushes on stop, and keeps a
  two-message writer queue; memory queries/disk writes run outside the UI lane.
- Accelerated one-hour simulation of six guided signal kinds at 120 Hz, with
  pulsed bass, observed hit events, periodic silence/reconnects, finite output, bounded histories/maps and removal
  cleanup. It completed in 1.84 seconds on this host. This is a simulation test,
  not an hour of physical audio capture or GPU rendering.

## Live run

Machine: Apple M4 Pro, 24 GB RAM, macOS 26.6.1, native Metal renderer. Optimized
development build `src-d08b5eaaf6925af2`. One 3D Sphere pane with live system audio,
three scene signals and a 120 FPS target, normal editor/inspector visible. The
user's scene was retained; this is an observed interactive session rather than an
isolated benchmark. Normal build/lint checks overlapped the early portion.

Numbers are filled from the completed finite diagnostic capture below. The file
samples process resident bytes and physical footprint plus rolling frame statistics
once per second. Percentiles refer to overlapping rolling 600-frame windows, not
an exact percentile over all frames in the entire run. Session counters span the
whole app session; reported deltas use the first and last captured rows.

| Measurement | Observed result |
| --- | --- |
| Continuous capture | 627.3 s (10.46 min), 624 CSV samples |
| Frames observed | 74,875; 119.35 frames/s average including diagnostic attachment |
| Typical rolling median / p95 / p99 interval | 8.333 / 8.526 / 8.623 ms |
| Largest sampled rolling p95 | 9.253 ms |
| Typical rolling UI CPU p95 | 1.163 ms; asynchronous GPU time excluded |
| Slow-frame counter delta (>12.5 ms at 120 FPS) | 7; includes native diagnostic attachment |
| Dropped audio samples | 0; capture epoch unchanged |
| Physical footprint, first / last minute medians | 673.5 / 570.8 MiB |
| Largest one-second footprint sample | 1212.7 MiB |
| Resident memory, final minute median | 414.9 MiB |

The temporary footprint increase returned to a lower plateau. This run shows no
sustained upward trend after the spike, but it does not identify the spike's
allocation source or certify leak-free overnight playback. Context stayed at one
pane, three signals, no paused panes, no minimization, target 120 FPS and capture
epoch 0 throughout. Raw evidence is saved locally at [symphos-unattended-1793936917517762000.csv](/tmp/symphos-unattended-1793936917517762000.csv).


A native `leaks`/`vmmap` inspection during the run temporarily stopped the process;
its frame stall must not be attributed to ordinary playback. The scanner reported
287 entries / 14,352 bytes in framework/XPC-related cycles and warned that this
signed process was not fully debuggable. That limited result cannot establish
absence of leaks or assign a defect to Symphos's Rust/GPU code. The final scan of the same process reported the same 287 entries / 14,352 bytes.
No increase was detected by that limited scanner. Longer controlled runs and a
fully instrumented debug build remain follow-ups.

The live capture preceded final signed-preview/interaction tests and removal of
duplicate pane-list construction in the diagnostics setup. Capture, power and DSP
algorithms were unchanged; final normal/development checks were rerun separately.

## Reproduce and extend

1. Run the dev app and choose the workload, quality settings, display target and
   audio source. Keep the same scene/window state for a controlled comparison.
2. In Help → Performance, start Capture session diagnostics, then close that
   window. Capture continues until Stop, app exit, an I/O error, or the 10 MB cap.
   Alternatively use the development control request in `realtime-development.md`.
3. Separate initial resource warm-up, UI/scene changes, sleep/wake, recording and
   diagnostic-tool attachment from steady playback. Record capture epochs as well
   as dropped-sample counts when changing sources.
4. Compare settled memory windows and sustained slopes, not only process peak
   memory. Rust allocation, native frameworks, renderer resources, reusable allocator
   pages and GPU driver accounting can all affect process measurements.
5. Extend to overnight fixed scenes, dense GPU particles/paths, multiple panes,
   MilkDrop, repeated scene/source switches, capture reconnects, recording and
   sleep/wake. This finite run does not certify those workloads or all platforms.

No automatic quality reduction was added. CSV diagnostics record counts and
resource measurements, without audio samples, media contents or screenshots.

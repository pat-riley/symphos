# Studio upgrade verification — December 18, 2026

Native macOS development bundle, Apple M4 Pro, 24 GiB RAM, macOS 26.6.1 (25G76).
The tests use an isolated workspace and generated stereo music. Audio is
produced by the demo capture engine, analyzed by the live FFT and signal worker,
rendered with Metal, and recorded with the native AVFoundation encoder.

## Build and interaction checks

`./scripts/dev.sh --check` passed formatting, warning-as-error Clippy, standard
and development test suites, and Python packaging tests. The standard app
passed 596 tests and the development app passed 675 tests. In both configurations
the SDK and visuals crates passed another 10 tests. Twelve Python tests passed.
Tests marked manual/ignored were exercised separately where relevant.

- All 24 installed visualizers rendered to exact requested output dimensions.
- All twelve factory scenes rendered; the three Performance Studies thumbnails
  come from their actual saved scene recipes.
- Native render checks cover Holographic Knot's twelve forms, eight Tunnel
  forms, the other Imagined Worlds forms, and five Cymatics looks.
- Scene launcher, library, visual presets and signal strips were rendered at
  1440, 900 and 640 logical-pixel widths. Macro assignment, source preservation,
  invalidation after scene changes, undo, and saved-project recovery passed.
- Synthetic detector tests exercised quiet and loud audio, silence, input
  replacement, automatic sensitivity, filtered routes, and bounded histories.
- A native editor recording stayed open through scene switches with Macros shown.

## Measured changes

Timings are medians and p95s from repeatable local fixtures. GPU work, scene
complexity, output size and display scheduling affect the result.

| 2560 × 1440 Master fixture | Before median / p95 | After median / p95 |
| --- | ---: | ---: |
| Two layers, bloom | 3.04 / 4.01 ms | 2.62 / 3.62 ms |
| Four layers, no bloom | 3.84 / 5.01 ms | 3.79 / 4.44 ms |
| Four layers, bloom | 4.12 / 4.52 ms | 4.16 / 4.82 ms |

The 100.07-second Retina editor benchmark delivered 59.9–60.0 FPS at a 60 FPS
Master target and 120.0 FPS at 120 FPS, with and without a dock, with zero GPU
busy skips in that fixture. CPU frame p95 ranged from 3.75 to 6.65 ms.

Ten recovery checkpoints for a 24.3 MiB fixture took 5.84 s before and 3.35 s
after retaining and comparing the last successful typed snapshot in the
background writer. Foreground clone and handoff averaged 1.56 ms afterward.

Native rehearsals identified excessive GPU work during saturated 4K capture and
an audio track that could outlast the last encoded image. The fixes bound
pending captures before rendering and extend a retained final image to the last
available cadence tick. A further rehearsal exposed a workspace validation
failure at a temporarily undersized native window. The saved dimensions now
respect the supported bounds. The final preflight completed 180.68 seconds,
verified five movies (including audio and changing imagery), minimized and restored
the editor, and saved/reopened the project without issues or recovery notices.

## One-hour native run

The native test runs an independent audience window, scene and dock changes,
three editor dimensions, adaptive signal outputs, filtered audio routes, macro
modulation, live effects and checkpoint recovery. The recorder creates H.264
1080p120, HEVC 4K60 at full shader resolution, HEVC 4K60 at balanced quality,
H.264 1080×1920 portrait60, and an eight-minute HEVC 1080p120 take across scene
transitions and effect changes. The editor is minimized during minute 46–48.

Reproduce on macOS with FFmpeg installed:

```sh
./scripts/dev.sh --build-only
python3 scripts/soak_macos.py --directory target/reliability/my-run --duration 3600
```

The directory must be new. The harness stores native performance CSV, ordered
events, movie files, the final portable project, issue log and verification
summary. Video frame rate varies if the native GPU workload exceeds budget.

### One-hour results

The native app ran from 22:28:42 to 23:28:42 CST (04:28:42–05:28:42 UTC on
December 19), completing 3,600.36 wall-clock seconds and exiting normally.
It logged 3,577 performance samples and 30 workload phases, with a maximum gap
of 1.317 seconds between diagnostic samples. The final project was saved and
reopened with identical scene books, including macro and signal mappings.
There were zero reported session issues, recovery notices or dropped analysis
samples. macOS reported both of the app's idle-sleep assertions during playback;
the process exit released them.

| Metric | Observed |
| --- | ---: |
| Editor frames | 358,944 |
| Master preview median at 60 FPS, excluding recordings | 59.91 FPS |
| Master preview median at 120 FPS, excluding recordings | 120.00 FPS |
| Master preview 5th percentile at 120 FPS | 119.36 FPS |
| Minimized editor, target 120 FPS (119 samples) | 120.00 FPS median |
| Peak physical footprint | 1,038.7 MiB |
| Peak resident memory | 428.8 MiB |
| Initial scene, minute 1–2 physical footprint | ~541 MiB |
| Return to original scene, minutes 50–56 | ~575 MiB |
| Final two minutes physical footprint | ~663 MiB |

The footprint falls after recording and scene transitions, with stable plateaus
in each repeated workload. The final plateau is above the warm baseline, so
this run does not establish a leak-free claim. It also recorded two approximately
one-second editor-frame intervals around workload changes/scheduling, and 433
slow editor frames overall. These are further targets for frame-pacing and
longer memory qualification. The one-hour run is software-only; a real audio
interface, live system-capture permissions and an external physical display
are still hardware release gates.

### Recording verification

| Format | Duration | Actual average FPS | Missed ticks | Video frames |
| --- | ---: | ---: | ---: | ---: |
| H.264 1920 × 1080, Maximum | 75.01 s | 120.00 | 0 | 9,001 |
| HEVC 3840 × 2160, full shader resolution | 45.03 s | 47.54 | 560 | 2,140 |
| HEVC 3840 × 2160, balanced | 45.01 s | 60.01 | 0 | 2,701 |
| H.264 1080 × 1920, portrait | 60.03 s | 60.01 | 0 | 3,602 |
| HEVC 1920 × 1080, scene switches | 480.01 s | 119.86 | 66 | 57,534 |

All five MP4s passed full VideoToolbox decoding, were tagged Rec.709, included
stereo 48 kHz AAC with measured audible content, and contained changing picture
content. The maximum audio/video track duration difference was 1.67 ms across
705.09 seconds of recorded audio. Zero audio sample drops, GPU busy skips or
encoder queue drops occurred within these recordings. The full-resolution 4K
fixture did not reach the 60 FPS target; balanced mode did. The five files and
raw evidence total approximately 3.4 GiB and remain under the ignored local
`target/reliability/2026-12-19-studio-hour` directory. `summary.json` records the
complete results and per-take verification. The harness returned exit code 0.

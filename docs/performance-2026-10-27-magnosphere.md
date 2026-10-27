# Magnosphere validation — 27 October 2026

Measured on macOS 26.6.1, arm64, Apple M4 Pro, Metal, with the optimized dev/test
profile. The adapter reported no driver version. These are bounded CPU/GPU tests,
not a claim about sustained editor FPS, audio-to-visible latency or memory growth.

| Workload | Measured time |
| --- | --- |
| Five orb bodies, pulsing input, 240 Hz spring/contact substeps, 20,000 display frames at 60 Hz | 1.89 µs per display frame |
| 32,768 GPU particles, three uploaded test orbs with changing radii, 1280×720, 120 frames | 1.44 ms per frame including submission, synchronized GPU work and image readback |

The orb solver owns five fixed-size bodies and does no per-step heap allocation.
It caps elapsed-time catch-up at 1/15 second, performs fixed 1/240-second substeps,
and resolves contacts with eight bounded pair passes. Display rates of 30/60/120
Hz are checked with silence and pulsing audio. Render-size and particle-count
budgets are unchanged; emission recycles the existing particle storage rather
than allocating a growing stream. The additional GPU frame rows total 256 bytes.

The real-GPU test verifies that moving a host-uploaded orb or changing its radius
changes actual pixels, exercises clustered surface emission, and retains existing
checks for moving/pulsing particle barriers, optical depth, paths, paused edits,
independent GPU instances, and finite cloud state. CPU tests cover tight settling,
orb separation, elastic momentum exchange, frequency-local size response,
size-driven contacts, freeze, source-response clearing and extreme controls.
The geometric mode remains available; its timing is not used as a before/after
comparison because its workload and force configuration differ.

Reproduce from the repository root:

```sh
MACOSX_DEPLOYMENT_TARGET=14.2 cargo test --features development --locked benchmark_magnosphere_cluster -- --ignored --nocapture
MACOSX_DEPLOYMENT_TARGET=14.2 SYMPHOS_GPU_PREVIEW_DIR=/tmp/symphos-magnosphere-previews cargo test -p symphos-visuals orbital_gpu_validation_and_timing --locked -- --ignored --nocapture
```

The second command requires a compute-capable GPU. `magnosphere-cluster.ppm` is a
render-pipeline test image, not a capture of the host's complete default preset.
Sustained multi-pane memory use and capture-to-visible response remain manual
acceptance checks. No general particle-to-particle rigid-body solver is introduced:
orb-to-orb contacts run on the CPU; particle flocking and orb-surface avoidance
remain on the GPU.

## Hard fields and Center gravity follow-up

On the same adapter/profile, a later 120-frame run with three uploaded test orbs
and changing radii measured **1.07 ms/frame** for Center gravity plus hard fields,
32,768 particles at 1280×720, including submission, synchronized GPU work and image
readback. The circulating cluster configuration in that run measured 1.33 ms/frame.
These configurations differ in active forces; this is not a general before/after
speed claim. Center gravity skips spatial particle binning and neighbor aggregation.
The new physics uniform rows add 32 bytes; particle/path storage budgets are unchanged.

The real compute test additionally seeds known particle states to check outer-shell
exclusion at zero repulsion, swept entry when both endpoints are outside, bounce
at restitution zero/one, growing and translating field impulses, expansion boost,
intersecting shells, paused edits without age/velocity advancement, center spring
and damping with legacy orbital/flocking forces turned up, and 180 frames of
speed-bounded, finite stress at mixed 30/60/120 Hz steps. The existing legacy field,
optics, world-path, palette, resizing and independent-instance checks still pass.

Hard fields constrain particle centers. Sprite extent and historical path segments
are visual geometry rather than colliding bodies. Extreme intersecting shells may
use a conservative outward position correction to enforce exclusion. This test
does not measure long-running memory usage or audio capture latency.

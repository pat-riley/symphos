# Building a Symphos visualizer

Authors can ship a data-only audio-reactive contour visualizer to an existing
host. Start with the [Tide Lace package](../examples/visualizers/tide-lace/tide-lace.visualizer.json)
and its [companion project](../examples/visualizers/tide-lace/tide-lace.symphos.json).
Choose a permanent reverse-domain visualizer ID, a positive settings version
and stable numeric parameter keys. Each layer declares its color, radius, lobe
count and the key controlling its deformation. Test opening the project with
the package absent, saving it, then installing from the inspector. See the
[package and recovery guide](visualizer-packages.md).

For native simulations and GPU effects, use the following source contribution
workflow. The SDK and package formats are experimental.

## Begin with an existing implementation

- `src/modules/dream.rs` adapts Cathedral, Asterion and Undertow to shared audio,
  parameter, camera and inspector conventions. `src/modules/dream/gpu.rs` is the
  desktop callback adapter. Their GPU implementation lives independently in
  `crates/symphos-visuals/src/dream.rs` and `dream.wgsl`.
- `src/modules/filament.rs` is the registered CPU geometry example. Cymatics is a stateful
  GPU simulation example. Use an implementation suited to the work rather than
  treating one shader interface as the finished extension API.
- `src/visualizer_catalog.rs` resolves bundled package descriptors to reviewed
  factories. The core/studio/season manifests live under `visualizers/`.
- The shared numeric contract is
  `crates/symphos-visualizer-sdk/src/parameter.rs`; host context/instance addressing
  stays in `src/parameter/schema.rs`. The portable project adapter translates targets at the file boundary.

Copy the small descriptor template at
`crates/symphos-visualizer-sdk/examples/manifest.json`. Choose a permanent lowercase
reverse-domain package ID and a visualizer ID below that namespace. Display names
may change; identities and parameter keys must not. Version is currently a numeric
`major.minor.patch` triplet. `schema_version` and `host_api` are both 1;
`settings_version` starts at 1 and changes only with an explicit settings migration.
Entrypoints are logical factory names, never file paths, shell commands or URLs.
Each package contains 1–128 descriptors and the manifest is capped at 1 MiB.

```sh
cargo run -p symphos-visualizer-sdk --bin symphos-visualizer-check -- crates/symphos-visualizer-sdk/examples/manifest.json
cargo test -p symphos-visualizer-sdk
```

For the native instance pilot, follow `UNDERTOW` in `src/modules/dream.rs`
and the host contract in `src/modules/registered.rs`. Supply the manifest ID,
legacy kind, inspector sections, default settings, dormant settings validation
and constructor. Add the registration to `FACTORIES`. Each pane can create its
own live instance; the host calls its render, inspector, camera and audio-reset
hooks. Saving reads creative settings from either a live or a dormant slot.
The v2 reader retains pane IDs and macro field paths. Portable v3 saves use the SDK settings envelope and stable visualizer IDs.
The regression fixture in `tests/fixtures/undertow-v2.symphos.json` exercises
restoration, live modulation, offstage morphing and re-open. The Copper Weave fixture exercises two independent Filament instances and v3 save/reload.

Successful metadata validation does not install the example. The current desktop
rejects unknown native factories and unimplemented runtimes. New registered native types still need the legacy
`ModuleKind`/`ModuleSettings` adapters, macro/section banks and migrations,
an icon and a bundled manifest entry. Keep existing ordering/serialized enum names unchanged; append
new native types and add complete legacy fixtures. This integration cost is
precisely what the next instance-registry milestone is intended to remove.

## Creative and runtime contract

Settings contain only creative recipes: finite parameters, palette/gradient,
camera and media references. Never save GPU handles, textures, frame history,
FFT/sample buffers, elapsed wall time or the state of the audio device. Preserve
unknown/future settings at the host boundary; reject unsupported settings versions
without silently substituting another visualizer.

Use host-routed immutable `AnalysisFrame` data and the pane's virtual clock;
do not capture audio, change playback or start a background device inside a
renderer. Sound remains independent of UI FPS. Implement frame-rate-independent
attack/release and bounded history; silence must settle, pause must hold and input
epoch changes must clear stale response. Multiple panes must have independent
simulation/camera state. The shared camera adapter keeps automatic motion out of
saved settings and supports pause and manual navigation consistently.

Numeric controls need a stable field path, name, range, safe range, default,
integer/log behavior and raw scale. Use `Parameter` in the current host; it uses
the SDK `ParameterSpec` for inspectors, macros, snapshots and MIDI. Keep help,
units and semantics consistent. Inspector controls use shared dropdowns, grouped
Geometry/Appearance/Camera tabs, gradient/color picker and scene background.

Render into the host-provided rectangle/format, respect premultiplied alpha and
the shared background, and omit editor UI from audience/recording output. Cache
pipelines and targets; resize only on configuration changes. Bound texture sizes,
particle/geometry counts, histories and ray work. Release inactive resources.
Do not read files, access the network or run commands from a render/update path.
Imported assets go through the project's generic media library. Package content
and media resolution will be formalized in the installable host contract.

## Submission evidence

Run the normal/development workspace formatting, Clippy and tests in
[CONTRIBUTING](../CONTRIBUTING.md). Include observable tests for serialization,
legacy/default migration, bounds, silence/source resets, pause, two independent
instances, macros and missing/future settings. Exercise every starting look and
minimum/maximum controls through native GPU validation, audience output and
recording; add native tests to the existing exact-size output suite.

Show actual app renders, with source and asset licenses. Record OS, GPU, build,
audio source, resolution, quality, frame-time tails, CPU/GPU/readback boundaries,
capture drops and sustained memory observations. A short sample does not establish
overnight stability or 4K/60 FPS. New package APIs stay experimental until at least
two substantially different renderers pass the same lifecycle tests and the
independent-installation exit gate.

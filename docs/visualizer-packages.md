# Visualizer packages, seasons and the marketplace boundary

Symphos should be a small host with a dependable sound suite, plus independently
versioned visualizer packages. A season is a curated release/collection of those
visualizers, not a fork of the application. Users should be able to keep using
installed compatible content offline. Free and paid content need the same
creative API; purchase status must not leak into a renderer.

## What works now

`symphos-visualizer-sdk` is a separate Rust crate with no desktop, audio capture,
egui or GPU dependency. The application now uses its `ParameterSpec` directly for
inspectors, MIDI and macros, preserving their existing serialized numeric fields
and behavior. This is an experimental source API, not a stable native plugin ABI.

Three validated manifests own catalog identity, names, summaries and categories:

| Package | Content | Current distribution |
| --- | --- | --- |
| `io.symphos.core` | Spectrum, Waveform, Spectrogram, Stereometer, Oscilloscope | Bundled, free |
| `io.symphos.studio` | Fourteen existing artistic/3D visualizers | Bundled, free |
| `io.symphos.season-one` | Cathedral, Asterion, Undertow | Bundled, free |

The browser reads these manifests instead of a second hand-maintained component
list. Stable IDs survive display-name and package ordering changes; the app checks
that each compiled native factory is accounted for exactly once. The CLI can
inspect this catalog without starting audio or opening a graphics window:

```sh
cargo run --locked -- --list-visualizers
cargo run -p symphos-visualizer-sdk --bin symphos-visualizer-check -- visualizers/season-01/manifest.json
```

No existing visualizer is removed, locked or charged for by this change. All
three packages remain installed in this development build. Core-only product
editions and optional installation are later product/runtime work.

The metadata supports `free`/`paid`, independent package version, schema/API
version, publisher text and settings version. That is catalog information only:
editing a JSON file cannot grant ownership, authenticate a publisher or install
a renderer. Package code licensing and a customer's purchase entitlement are
separate; bundled dependencies retain their own upstream licenses.

## What is still coupled

Undertow is the first registered native instance. The catalog binds
`io.symphos.season-one.undertow` to its compiled factory. A pane holds Undertow's
creative settings until the renderer or its controls are needed. Switching away
releases the live instance on the next draw. Macro edits, snapshot recall and
project saves can all address dormant settings. The other visualizers still
use pane-owned concrete renderers. Legacy projects store component settings,
inspector selections and macro banks in fixed enum/array schemas. A new native
visualizer therefore still requires an app rebuild and compatibility tests.
The new stable catalog IDs are not a claim that existing project files have
already migrated away from this format.

The SDK's `SettingsEnvelope` proves lossless storage of an unknown visualizer's
ID, settings version and opaque JSON payload. It is the target persistence
boundary, not a replacement silently applied to current projects. A missing
visualizer placeholder, missing-package recovery and version migrations must be
integrated before independent installation is enabled.

`wgsl` is reserved manifest metadata. The desktop explicitly refuses it as an
installed runtime today. The manifest checker validates metadata only; it does
not compile shaders, assess GPU cost, trust a publisher or execute anything.
There is no marketplace, payment, entitlement, downloader, arbitrary native
library loader or remote-code execution path in this milestone.

## Next architectural milestones, in order

1. **Instance and persistence registry.** Replace per-type pane fields and fixed
   macro/section banks with instances keyed by stable visualizer ID. Keep current
   per-pane instance IDs and parameter keys. Migrate legacy enums/arrays through
   an explicit compatibility adapter, with old-project fixtures and missing
   package placeholders that retain opaque settings, mappings and media refs.
2. **Prove the host contract across renderer types.** Undertow exercises a
   registered native factory, lazy instance lifetime, inspector and camera,
   settings snapshots and the common render path. Move a second, unrelated
   renderer onto this interface and extract its parameter schema. Feed immutable, host-owned audio and virtual clock; own pause,
   source changes, backgrounds, media resolution, palettes, camera, output and
   recording in the harness. Render to a host target without app chrome. Compare
   it to the existing implementation and convert a second unrelated type before
   calling the interface adequate. Do not freeze an ABI around only SDF art.
3. **Installable declarative GPU package.** Start with host-validated WGSL plus
   bounded uniforms/parameters and declared media, not downloaded Rust dylibs.
   Validate shader interfaces and format versions; restrict bindings, texture
   sizes, passes, allocations and work; compile off the presentation path;
   preserve last valid output on errors. WGSL validation alone does not prevent
   GPU hangs or expensive shaders: adversarial/resource stress testing and a
   stronger isolation/recovery strategy are release gates.
4. **Local installer and compatibility.** Stage and atomically install immutable
   versioned packages; reject path traversal, symlinks/oversized archives, ID
   collisions and unsupported APIs. Hash/sign the whole artifact, verify creator
   provenance, support rollback/uninstall and keep purchased project content
   recoverable. A manifest parser is not an archive/signature verifier.
5. **Season authoring and submission.** Package previews, example scenes,
   licenses, parameter help, measured budgets and migration fixtures with each
   release. Add a creator submission pipeline and automated GPU/output, sustained
   playback, pause/source reset, multiple-instance and supported-platform checks.
6. **Storefront and entitlements.** Separate catalog discovery, commerce and the
   local renderer. Define creator terms/revenue share and offline entitlement
   behavior; verify signed grants in the host. Curated seasons can reference
   existing package IDs without changing their permanent ownership namespace.
   No billing or always-online rendering requirement is assumed here.

Independent seasonal releases become real after steps 1–4, before a storefront.
That is the key architectural exit gate. A downloadable season must install and
open its saved scene without rebuilding Symphos, and survive absence, upgrade,
rollback and offline launch without losing creative work.

See [authoring today](visualizer-authoring.md) and the [roadmap](roadmap.md).

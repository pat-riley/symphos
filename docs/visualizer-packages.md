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

## Install the free Season 1 pilot

The normal launch includes all 22 built-ins. Launch with `--core-suite` to
start with five sound tools and activate installed seasons. From a source
checkout, run these commands in order. The export command creates a new file.

```sh
cargo run --locked -- --core-suite --list-visualizers
cargo run --locked -- --export-season /tmp/imagined-worlds.symphos-pack
cargo run --locked -- --install-season /tmp/imagined-worlds.symphos-pack
cargo run --locked -- --core-suite
```

The visualizer browser and Create menu now include Cathedral, Asterion and
Undertow. The scene gallery includes their three starter scenes. Save a scene
as a project, quit, run the following commands, then open the project again.

```sh
cargo run --locked -- --uninstall-season
cargo run --locked -- --core-suite
```

A missing pane names the required package. Audience output keeps the scene
background. Reinstall the pack and relaunch in the same profile to restore the
visualizer. Packages live in `visualizer-packages/` inside the app's local data
directory. For an isolated development profile use `--features development`,
pass `--dev` on **every** command and set `SYMPHOS_DEV_DIR` to a temporary directory.

The pack carries one reviewed shader, its manifest and three starting looks.
Versions in the 0.1.x series can revise form, flow, twist and glow within their
declared bounds. Installing a compatible file stages and replaces the local copy.
Reinstalling a previous file rolls back the starting looks. Saved scene values
take precedence over installed defaults. The host performs these reads locally.

The executable still contains the reviewed implementations. The pilot accepts
the known Season 1 descriptors and exact shader source. New renderer code,
arbitrary shaders, package signing, remote catalogs and commerce remain future work.

## Persistence and runtime

Undertow and Filament use registered, pane-local instances. Saving, offstage
macro edits and snapshot recall address settings even when the renderer has
been released. Other renderers retain their existing pane fields.

Portable project v3 records stable visualizer IDs, SDK settings envelopes,
ID-keyed section and macro banks and pane-specific macro, MIDI and A/B targets.
The reader migrates v1/v2 in memory and fills in defaults for visualizers
introduced after a v3 file was saved. Saving writes v3, so keep a v2 copy when
sharing with an earlier version of Symphos. Session recovery, scene fingerprints
and current presets retain their existing encodings. A known but unavailable
package can round-trip. Unknown IDs and unsupported settings versions produce
an open error and leave the current workspace intact.

## Next architectural milestones

1. **Unknown-package recovery.** Retain opaque future settings alongside active
   scenes, mappings and media. Test a scene created by a newer host and resave
   it without losing its unknown payload. Support changes in catalog membership.
2. **Complete runtime registration.** Extend the proven GPU-field and CPU-mesh
   lifecycle to stateful simulations, migrate remaining fixed runtime banks and
   extract renderer-independent parameter schemas.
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

The creator-release milestone is a downloadable season that introduces a new
renderer on a released host. Its saved scenes must survive absence, upgrade,
rollback and offline launch.

See [authoring today](visualizer-authoring.md) and the [roadmap](roadmap.md).

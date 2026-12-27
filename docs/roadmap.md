# Roadmap

Symphos is evolving from an analyzer into a visual instrument: users will build
scenes from visual elements, connect audio signals to their properties, tune
the response, and perform or share the result.

Live progress is tracked in the
[GitHub roadmap issue](https://github.com/pat-riley/symphos/issues/19).

### Instrument library and community presets

- Implemented the [Browser](library.md) with expandable visualizers, preset rows, seven named collections, shared media, project assets and gradients. Mixer owns layer editing. The center of the toolbar is reserved for transport.
- Implemented versioned instrument preset exchange for self-contained built-ins. Presets carry the visual settings and portable macro bank. Controller and signal assignments stay local.
- Next, add multi-file imports, missing-package resolution, migrations across settings versions, and asset bundles with a dependency review before installation. Preserve the distinction between an inert preset and installing a renderer.
- Plan audio file playback and transport separately from media storage. Keep the performance scene grid independent of instrument browsing.

Symphos is a standalone application first. The
[desktop and plugin plan](cross-platform-plan.md) retains future VST3/DAW
integration research, but plugin implementation and framework prototypes are
deferred while standalone audio responsiveness and usability improve.
The [landing page brief](landing-page-brief.md) covers the separate public site.

## Current priorities

### Workspace review stages

Review each stage in a rehearsal before starting the next. Session and recording controls are ready for rehearsal.

1. **Session** — Launch clips, assign inputs and mix in the same columns. Check how many rows should stay visible, whether the compact faders work on a laptop, and which sections should open by default.
2. **Recording and output** — Record and elapsed time live in the top bar. Export settings and External display have separate Properties views. Check the timeline, projector routing and recording controls during a set.
3. **Effects** — Compare an inline insert chain with detachable editors for clip and Master effects. Decide whether tracks also need a persistent chain across clip changes.
4. **Layouts** — Save the combinations that work in rehearsal. Consider freely dockable panes if saved arrangements still leave frequent window management.

### Public macOS beta plan

Target a downloadable early-access standalone release for Apple Silicon Macs
(macOS 14.2 or later, with exact supported versions confirmed on hardware).
Track release qualification separately from new creative features.

| Priority | Work | Acceptance |
| --- | --- | --- |
| Critical | Signed distribution | Configure Developer ID and the protected release-candidate environment; build, notarize, staple and verify the exact downloadable artifact on a clean Mac. |
| Critical | Long-duration reliability | Overnight playback and recording with stable memory after warmup, responsive 60 FPS and measured p95/p99 frame intervals; exercise sleep, wake and reconnect. |
| Critical | Hardware qualification | Real system playback, microphone/interface channel selection, controller input, external displays, mixed scaling and projector/fullscreen transitions. |
| High | Project browser and recovery | Recent projects, thumbnails, starter templates, portable folders, safe switching and recovery, backups and migration tests. |
| High | First-launch experience | Clearly guide audio permissions and source selection, show live input status, and open a working starter scene in a few actions. |
| High | Recording quality and adaptive rendering | Maintain stable live output under load, choose sensible quality defaults, expose frame delivery and verify recording sync, disk errors and recovery. |
| High | Audio-file playback | Import, play, pause, seek and loop tracks; route them to scenes and recordings, then support deterministic offline exports. |
| High | Scene performance | MIDI-mappable scene launch and transitions with a grid-controller workflow. |
| High | Release maintenance | Versioned releases, changelog, protected CI, update discovery and tested rollback. |
| Medium | Curated content | Polish factory scenes and preset browsing, with reliable default responsiveness and reproducible examples. |
| Medium | Public site and community | Publish tested downloads, compatibility and setup guides, release notes, contributor pathways and scene sharing. |

The current development focus is the Project Browser and first-launch audio
setup. Existing project and scene formats remain portable. Keep VST, Windows,
independently installable native visualizers and paid marketplace infrastructure
on the longer-term roadmap.

### Project Browser and onboarding milestone

- File menu manages new, open, recent, save, save as and previous revisions.
  The optional gallery provides saved canvas thumbnails, scene metadata,
  missing-file states and bundled starter scenes.
- Guide first-time users through audio source selection, live input verification
  and macOS permission recovery. Existing sessions reopen automatically.
- Protect unsaved work when switching projects, retain the previous valid
  project document beside its assets, and open that revision as a recovery copy.
- Pending release qualification: observed first-run permission behavior on a
  clean Mac, external storage and relocated-folder tests on physical hardware,
  and a usability pass with first-time users.

This branch adds a dedicated clean output window, scene-level A/B performance
looks with macro morphing, nine original starter scenes, and a maintained release
candidate/verification workflow. See [output and performance controls](output-performance.md)
and [release gates](releasing.md). These are implemented features, pending the
explicit physical-display, signed/notarized clean-install and long-duration checks.
It also adds [three imagined-world visualizers and Cymatics refinements](imagined-worlds.md),
using the same bounded rendering, parameter, persistence and verification conventions.
The [visualizer package foundation](visualizer-packages.md) now extracts the shared
numeric contract into an experimental SDK crate and drives the browser through
stable-ID core, studio and season manifests. [Contributor instructions](visualizer-authoring.md)
and a standalone manifest checker are included. The current release work includes
a first-party offline season pilot. Its scope and verification are tracked below.

The audience window and Export share a GPU renderer. Follow active scene, a
pinned pane, a four-pane mix, cuts and last-frame fades are implemented. A/B
looks include layer opacity and placement. Artistic sketches expose a live
input/drive trace and sensitivity, with attack and release for Punch. The first
Export version captures clean MP4 with stereo audio on macOS. Full-layout output,
offline rendering, VST and community hosting remain future work.

Projects/scenes, scene and component presets, Undo/Redo, macros, signal insert
chains, editable color libraries, a local macOS build, and Linux/macOS CI already
exist. Their presence does not establish release readiness or completion of the
full layered scene-composition model described below. The longer-term areas
should be read against this inventory rather than as a list of unstarted work.

### Rings, tunnel and holographic fields

- Restored the original 3D Rings and added [3D Rings 2](user-guide.md#3d-rings-2) with braided ribbons and a frequency range per ring.
- Added silk gates and fluting to [Spectrum Tunnel](user-guide.md#spectrum-tunnel)
  and two pressure fields with spectral echoes to [Holographic Knot](user-guide.md#holographic-knot).

### Reactive surfaces and particle motion

- Added [Cymatics 2](user-guide.md#cymatics-2) alongside Cymatics. Six
  presets share a high-resolution vibration field and persistent GPU grains.
- Added four Strata forms, traveling band responses and surface lighting.
- Gave Veroni points individual momentum, local currents and fading trails.

### Caldera

- Added [Caldera](user-guide.md#caldera) to Studio with an inward fractal
  flow, a live spectrum and a spectrogram. Caldera and Aurelia share the same
  sampling code for 96 bands and 24 rows of sound history.
- Include high recursion and several overlapping transparent views in the
  next sustained 4K output test.

### Plume

- Added [Plume](user-guide.md#plume) to Studio with rising spectral lanes,
  spring motion, editable gradients and adjustable focus. A fixed pool of
  up to 5,952 strokes shares one draw call per view.
- Include maximum density and wide defocus in the next layered 4K recording
  test to measure frame time when many soft strokes overlap.

### Floraison

- Added [Floraison](user-guide.md#floraison) as a registered Studio component.
  Each petal responds to a band of the spectrum. Rising growth and descending
  sound history have independent controls. The renderer shares a grid across
  the plant and uses depth testing and four-sample antialiasing.
- Include high-density stems in the next continuous 4K recording and
  multi-layer performance run.

### Aurelia

- Added a registered [Aurelia](user-guide.md#aurelia) renderer to Studio.
  Its glass surfaces share the tunnel's bounded 96-band history. Project
  settings include a reproducible school seed and macro controls.
- The GPU readback test covers the two surface modes, portrait and landscape
  frames, and one, seven and twelve bells. Include a multi-layer Aurelia scene
  in the next long-duration capture and external-display qualification run.

### 18 December studio upgrade

- Master and layer effect racks use a chooser with individual bypass, removal and
  editable parameter cards. Nine effects include soft focus, kaleidoscope,
  chromatic aberration, hue shift and posterization. Bloom uses a reduced-resolution
  halo and the original full-resolution source.
- Signals provides automatic level matching and visual response presets for
  punch, balanced, bass, groove, ambient and direct response. Additional guided
  detectors include sub-bass, mids, treble, percussive attacks and beat phase.
  The system audio and modulation strips share responsive plots and footer sizing.
- Scenes use launch and library grids, including factory thumbnail previews,
  reorder and searchable visual presets. Click **Map parameter** on an empty macro
  and select an inspector label, or assign a parameter from its context menu.
  A future grid controller can use the stable scene IDs behind the launcher.
- Artistic starting looks use six new palettes, revised framing and motion,
  a woven Filament knot and three additional Holographic Knot forms. The
  Performance Studies pack adds Brass Tapestry, Prismatic Chamber and Violet Transit.
- Cathedral is retired from the creation catalog, together with its Choir of Ice
  starter scene. Existing projects retain the original visualizer and mappings.
- Export supports H.264 and HEVC, three bitrate levels, stereo AAC, Rec.709 tags,
  and measured recording FPS and drop counters. The recorder bounds GPU work
  on saturation and extends a stalled final image through the audio endpoint.
- Native playback and recording diagnostics run in an isolated development profile.
  The harness exercises generated audio, simultaneous editor and audience output,
  scenes, macros, effects, recovery checkpoints and landscape/portrait MP4 files.
  Release qualification still requires real system capture, interfaces and display
  configurations alongside the software-only durability test.

The [December 18 verification report](verification/2026-12-18/README.md) records the completed one-hour native run, five decoded recordings, frame pacing and memory measurements. Full-resolution 4K remains below the 60 FPS target under the heavy shader fixture. External display and physical audio-device qualification remain open.

### Project media and playback

- Registered Image and Video components use the shared pane and mixer contract.
  The Media drawer imports original files, shows thumbnails and supports drag to
  split/replace or double-click to add. Native macOS video and GIF decoding use a
  bounded worker with one latest frame; still images use ImageIO. Playback has
  speed, play/pause, restart, trim/scrub, reverse, looping and ping-pong. Framing
  parameters and opacity can be mapped to macros.
- New saves use a named project folder with an Assets subfolder. Source bytes
  remain on disk; portable scene documents retain stable media references.
  Save As carries assets, relocated folders reopen, and legacy projects remain
  readable. Unambiguous project folders discover manually added assets on open.
  See [project media](media.md).
- The Colors drawer has a direct New swatch action with name, color picker and
  opacity, independent of the gradient editor's disclosure state.
- Next milestone: audio-file tracks with media transport, seeking, loop regions,
  per-track playback routing and recorded mix integration. Video playback is
  currently silent; live input still drives audio analysis and recording.

### Visualizer packages and seasonal releases

| Milestone | Status | Evidence or next acceptance check |
| --- | --- | --- |
| Register a GPU field | Implemented | Undertow creates a pane-local instance on demand. The pre-migration Tidal Paradox project retains its LFO, offstage edits and A/B looks after reopen. |
| Register a CPU mesh | Implemented | Filament uses the same lifecycle. A saved Copper Weave scene at 52% morph opens with its original mappings. Two panes can have different strand counts and cameras. |
| Address portable projects by ID | Implemented for known visualizers | Project saves write v3 IDs, versioned settings envelopes, ID-keyed section and macro banks, and addressed MIDI/A/B targets. The reader accepts v1, v2 and v3. Older app versions require a v2 copy. |
| Install a free season offline | Implemented as a command-line pilot | Core profile starts with five sound tools. Importing Imagined Worlds adds three visualizers. The same executable accepts revised 0.1.x starting looks. Invalid updates preserve the last installed package. |
| Recover a scene after uninstall | Implemented for known package types | The editor names the required package, output shows the scene background, and reinstall restores the saved parameters and macro targets. |
| Open projects with unknown visualizer IDs | Implemented for portable v3 | Missing panes retain their ID, versioned JSON, embedded assets, per-pane macro bank and inspector section. Scene macro slots, signal links, MIDI bindings and A/B values survive edits and Save As. |
| Install a matching visualizer and resume | Implemented for declarative contours | Install from the missing pane’s inspector. The same running host resolves the exact ID and settings version. [Tide Lace project and package](../examples/visualizers/tide-lace/) exercise the recovery path. |
| Expand renderer compatibility | Next | Preserve newer versions of known native types, define migrations between package settings versions, and add installed packages to the creation browser. Then validate a bounded GPU package interface. |
| Creator distribution | Planned | Introduce an independent renderer interface with resource limits and failure recovery, a graphical package manager, signed/versioned releases, rollback history and creator submissions. Verify a genuinely new renderer on an already-released host. |
| Marketplace | Deferred | Free and paid packages use the same render contract. Add storefront and offline entitlement checks after independent creator packages work. |

Verification on macOS used an isolated Core profile with the packaged executable.
Its catalog went from five visualizers to eight on install. A 0.1.1 look update,
a rejected invalid update, rollback, uninstall and offline reinstall were checked.
A Metal test opened a legacy Undertow project without its season, verified a
background-only frame, saved v3, reinstalled the season and rendered the recovered
scene. A separate Metal test rendered all 22 visualizers at the requested output
dimensions. The project reader also checks that older v3 catalogs can gain new
built-ins without losing saved mappings.

The Tide Lace regression opens an unknown pane, adds an Oscilloscope, renames
the scene and saves and reopens it. It rejects a mismatched install, then
activates the matching package. The saved fold is 0.68 and recalling Look B
produces 0.92. The test compares the saved envelope, inspector section, legacy
macro bank and scene mappings. A second test round-trips two unknown IDs with
identical parameter names in one pane. On macOS, Metal readback verified a solid
background before installation and visible contour geometry after installation
on the same pane. The packaged CLI installer was checked in an isolated profile.

The Core profile is opt-in during development. Desktop recovery, presets and the
in-memory editor retain their legacy adapters. The release history and runnable
commands live in [the package guide](visualizer-packages.md).

### 1. Audio responsiveness and understandable Signals

- Implemented per-pane audio routing in **Signals**. Each scene
  saves its connections. The strips show live input levels, spectra and response
  modes where supported. **Signals** combines audio routing, responses, MIDI, and LFOs.
  System playback remains active alongside independently selected macOS interface
  inputs; physical multi-device validation is pending.
- Improve transient, envelope, level and beat response alongside measured
  visualizer work. Plugin development remains deferred.
- Share capture and reusable fast/detailed analysis between consumers. Keep
  FFT resolution and device choices in application settings; do not require
  users to tune an FFT to create a responsive signal.
- Give each signal its own relevant frequency range, sensitivity, threshold,
  normalization and attack/release controls. Expose controls appropriate to
  that signal's purpose instead of showing every processor option at once.
- Use the chosen guided workflow: select a signal type, adjust its response,
  and preview the result. Put insert chains under Advanced. Explain what is
  detected, how the response is shaped, and which visual parameters it controls.
- Make input, detected value, final response and connected visual destination
  easy to compare live. Existing insert input/output monitors should make
  changes perceptible without requiring users to understand the chain first.
- Keep advanced processing available, preserve existing chains, stable signal
  identities and mappings, and avoid silently rewriting saved custom chains.
- Separate a signal's detection/response from the amount and range applied at
  each visual mapping. One shared signal can drive multiple destinations with
  different strengths.
- Clearly explain that processing affects visualization inputs/control values;
  it does not change the sound played through the speakers.
- Establish deterministic test audio for impulses, bass hits, sustained tones,
  varied-level music and silence. Measure response timing, false triggers,
  silence recovery and consistency across render rates. Distinguish FFT-window
  duration from measured capture-to-visible-response latency.

Exit condition: create a bass-driven visual response through understandable
signal controls, see the result of each adjustment, and retain useful behavior
across quiet/loud recordings without reconstructing an insert chain manually.
Existing projects and custom insert chains retain their behavior.

### 2. Performance and reliability alongside audio work

- Track capture drops, analysis cost, slow frames and sustained memory growth
  with representative scenes and repeatable workloads.
- Exercise device/source changes, silence, sleep/wake, recording and scene
  switching in sustained sessions; preserve the independent capture lane.
- Validate realistic 60/120 FPS workloads and report tail latency and overruns
  alongside average FPS. Publish measured limits before promising budgets.

### 3. Export workspace

- Implemented the [Export panel](live-recording.md) with a canvas preview, live
  audio level, portrait, landscape, square and custom framing, 30/60/120 FPS
  targets, storage estimate, frame counts and audio drop reporting.
- Implemented [Layers and output](output-performance.md) with editable source
  panes, drag ordering, Normal, Screen, Add and Multiply blending, and saved transforms.
- Mixer pins Master on the right and supports layer-order dragging, pane routing,
  24 blend modes and per-channel inspectors. Advanced blend modes composite on
  the GPU. Master properties include grading and a link to External display
  for audience settings. Export owns the movie settings.
- Added a Master preview and a Mixer with per-layer and Master effects, MIDI
  faders and A/B morphing. Dock the preview beside the scene by dragging it
  to a canvas edge. A/B controls live under **Scenes → ••• → Performance looks**.
  The Colors drawer lists factory and saved gradients in rows with a direct
  stop editor, nonuniform positions and opacity. The Scenes tab supports
  scene launches, transitions and reusable presets.
- Added repeatable landscape and portrait tests using eight seconds of stereo
  audio through the analyzer, GPU renderer and H.264/AAC encoder. The controlled
  1080p tests on 16 December captured 958–960 of 960 frames per run after
  shader sharing, with no audio drops. The tests do not measure the live
  desktop refresh rate or exercise the system audio permission flow.
- Next steps include deterministic offline audio-file rendering and optional
  full-layout output. Frame rate remains a live target.

### 4. VST3 and other DAW integration — deferred

Keep VST3 on the roadmap as a future way to use Symphos inside a DAW. Do not
start a plugin shell, framework migration or embedded-editor prototype in the
current milestone. Revisit the embedded-plugin versus standalone-sender choice
after the standalone workflow and audio response are reliable. Preserve the
existing independent audio/analysis/render boundaries in the meantime.

### 5. Visualizer authoring kit and agent workflow

Build a stable authoring contract on the existing visualizer harness after the
current audio-response work. A user should be able to give an agent the starter
module, input contract, parameter conventions and validation commands, then
develop a custom visualizer without understanding the editor's internals.

- Register each visualizer by a stable ID, display metadata and capabilities,
  replacing central dispatch edits and fixed component/macro-bank counts.
- Declare parameters with defaults, safe ranges, inspector groups, tooltips,
  numeric/toggle/choice/color/asset types and persistence versions. Reuse that
  schema for inspector controls, macros, MIDI and saved settings.
- Expose read-only audio, spectrum, modulation and media inputs alongside the
  pane's virtual clock and rendering context. The host owns routing, freeze,
  layout, background, common camera controls and resource lifecycle.
- Provide a starter module, CPU and GPU examples, authoring rules and validation
  for silence, source changes, resizing, freeze, multiple instances, save/reload,
  invalid settings and bounded rendering/memory use.
- Prove the internal contract by migrating Filament and one GPU visualizer.
  Exit condition: add another native visualizer without editing central app
  files, and retain compatibility with existing projects and parameter mappings.
- Follow with versioned, user-installable shader packages: WGSL plus a parameter
  manifest, package discovery, reload, diagnostics and last-valid-render recovery.
  Define native-extension loading/isolation separately before supporting
  arbitrary compiled code in installed packages.
- Give agents a documented local validate/preview/test/frame-capture workflow
  with machine-readable results, rather than relying on UI automation.

This extends the scene/shader contract below. It is independent of the deferred
VST/DAW integration work; the initial milestone is an authoring kit for native
modules, followed by packages that can be loaded without rebuilding the app.

The complete [analyzer feature backlog](analyzer-feature-backlog.md) records
the current parity inventory, shipped waveform work, proposed metering modules,
capture workflows, workspace features, and platform integrations. The
longer-term areas below describe the broader direction; the current priorities
above determine near-term delivery order:

- **Analyzer foundation:** independent component sources, Mid/Side routing,
  reference spectra, measurement cursors, Mel/piano views, and sharper
  spectrogram modes.
- **Analysis and metering:** shipped stereo-image/Lissajous and phase-correlation
  views and a pitch-following scope, followed by calibrated VU and
  standards-based loudness.
- **Projects and workspaces:** persistent module presets, user color maps,
  detached components, saved layouts, transparency, and desktop-bar behavior.
- **Capture and distribution:** audio recording, retrospective clips, DAW
  transport/audio bridges, plug-in evaluation, cross-platform builds, and
  platform video-output integrations such as Syphon.

## 1. Validate the analyzer foundation

- Exercise microphone and system-output capture across device changes.
- Scene Signals now include the permanent system audio input, per-visualizer
  routing, LFO/MIDI sources and audio detectors. macOS hardware inputs support
  independent mono channels and adjacent stereo pairs selected by device UID.
- Verify simultaneous system playback and multiple physical interface inputs
  across different interface models, sample rates, and disconnect/reconnect cycles.
- Extend independent hardware interface input selection to Linux.
- Investigate application and virtual audio sources, including per-application
  streams, loopback devices, virtual cables, and DAW routing. Defer plugin
  protocols until the standalone routing requirements are understood.
- Add sustained capture, silence, source-switch, and format-change tests.
- Measure capture-to-display latency, dropped samples, CPU use, GPU frame time,
  and memory growth.
- Improve onset and tempo accuracy with confidence and insufficient-data states.
- Automatically detect the musical key of a song from accumulated pitch-class
  evidence, with major/minor estimates, confidence, and an insufficient-audio state.
- Define named low, mid, and high bands alongside arbitrary frequency bands.
- Extend independent Left, Right, Mid, and Side routing from waveform panes to
  the other analyzer and metering components.
- Potential improvement: capture a reference spectrum as a faint overlay while
  live analysis continues, for comparing sounds or EQ changes. Evaluate range
  alignment and clearly distinguish the reference from peak hold.
- Potential improvement: an optional measurement cursor with pinned frequency/
  note, level, and time readouts, especially for frozen spectrogram inspection.
  Keep it distinct from Info View and avoid obscuring the visualization.

Exit condition: analysis signals remain stable during a 30-minute session and
the app reports enough timing data to diagnose a missed frame or audio sample;
multiple components can use different sources without blocking one another.

## 2. Build the modulation engine

A renderer-independent signal system, typed insert chains and signal mappings
are implemented. Improve their responsiveness and interaction model as described
in the current priorities, then expand the available musical information.

Signal sources:

- Peak, RMS, stereo balance, and waveform samples
- Named or custom frequency-band energy
- Dominant frequency, pitch class, centroid, rolloff, and flatness
- Onset events, beat phase, tempo, and silence state
- Time, scene age, and user-controlled values

Every continuous signal can pass through normalization, threshold, input and
output ranges, inversion, curve shaping, quantization, attack, release, and
hold. Event signals can trigger pulses, toggles, counters, and envelopes.

Exit condition: a custom bass-band signal can drive a test value smoothly and
predictably across quiet and loud material.

## 3. Establish the scene model

- Add a GPU canvas with resolution and aspect-ratio controls.
- Represent a scene as ordered layers with stable IDs.
- Start with circles, rectangles, lines, gradients, waveforms, spectrum bars,
  and a particle emitter, then expand into additional modes such as spheres and
  other 2D and 3D primitives.
- Give elements transform, color, opacity, blend, and element-specific fields.
- Save human-readable, versioned project files with a Symphos-specific file
  extension and load them safely. A project should contain its scene,
  component layout, routing, mappings, and references to required assets.
- Extend the shipped individual-component presets into the enclosing scene
  project workflow. Analyzer presets already save independently of layouts.
- Shipped: preset saves suggest a fresh, editable three-word name and add a new
  active library entry; subsequent creative edits display an `(edited)` marker.
- Save reusable user-authored color maps and reference-spectrum definitions.
- Add undo/redo and autosave before the editor becomes complex.

Exit condition: users can create a circle, edit it, save the project, restart
the app, and recover the same scene, window configuration, routing, and
mappings; an individual component preset can be reused in another project.

## 4. Add audio-to-visual mappings

The first complete authoring workflow is:

1. Add a circle.
2. Create or select a 30–150 Hz bass signal.
3. Map that signal to the circle radius.
4. Set the input range, output range, curve, attack, and release.
5. Preview the incoming signal and mapped value live.
6. Save, reload, and play the scene fullscreen.

Mappings should be reusable and allow multiple sources to combine through add,
multiply, minimum, maximum, or blend operations. Visual properties retain a
base value so modulation can be relative or absolute.

Exit condition: the circle-and-bass workflow works without editing a file or
writing code.

## 5. Shape the application workspaces

- **Analyze:** inspect audio and create named signals.
- **Create:** canvas, layers, element properties, and mappings.
- **Perform:** fullscreen output, scene switching, and a compact set of live
  controls.

### Instrument navigation

- Phase 1 separates instrument presets, scene launches, and workspace layouts.
  The browser targets one channel and searches saved and factory presets
  by name or note, with local favorites and independent saves. The Scenes tab
  launches and reorders project scenes in a full-width grid.
  View → Layouts & Full Views keeps the existing layout and full-view libraries accessible. See the [navigation guide](workspace-layouts.md#scenes-and-reusable-presets).
- Phase 2 adds up to 32 destinations per macro within one instrument.
  Each destination shows its source, reversible range and live result.
  Project saves, snapshots and undo preserve the links.
  Each pane starts with four to six instrument-specific controls.
  Each control offers an optional audio response. MIDI Learn controls the full knob. The numbered scene grid
  puts creation on the next free pad and groups management in one menu.
  See the [macro guide](performance-modulation.md#playing-the-starter-macros).
- Later, prototype controller banks, cueing, and named editor workspaces that can
  change monitor and panel arrangements during a show without recalling a scene.

### Other workspace ideas

- Extend the shipped tiled workspace, resizing, and pane expansion into
  multi-display workflows when required. Detached/floating panes are outside the
  current workspace design.
- Evaluate transparent component backgrounds and a Wayland desktop-bar mode
  after detached windows have stable sizing and input behavior.
- Extend the shipped named tiled layouts and last-session restoration with
  display-aware placement when multi-display workflows arrive.
- Rework the UI around the Analyze, Create, and Perform workflows once their
  core tasks and window model are validated.

Exit condition: users can arrange a workspace for editing or performance, save
it, and restore a usable layout even when the available displays have changed.

## 6. Effects and shader scenes

- Complete the [package architecture milestones](visualizer-packages.md): migrate
  fixed settings/macro banks to stable-ID runtime instances and missing-package
  placeholders; prove the factory/update/render/reset contract with unrelated
  built-ins; then validate/install bounded declarative GPU packages independently
  of app releases. Core sound tools and curated seasonal collections share the
  same host. Preserve projects across package absence, updates and rollback.
- Follow independent installation with creator submissions, signed/versioned
  artifacts, offline entitlements and a free/paid visualizer catalog. Marketplace
  discovery and billing stay separate from audio/rendering. The exit gate is a
  season that installs and restores saved scenes without rebuilding Symphos.
- Add trails, blur, bloom, feedback, distortion, color grading, and compositing.
- Expose a stable GPU input block containing time, resolution, audio signals,
  beat state, and selected FFT data.
- Prototype WGSL scene shaders and native Rust elements against the same scene
  contract.
- Add a composition mode where users combine built-in primitives, 3D geometry,
  shaders, effects, and audio mappings into a single reusable visual scene.
- Define camera, lighting, material, depth, and transform behavior before
  expanding the 3D primitive library.
- Report shader compilation errors in the editor and preserve the last valid
  render.
- Decide on a plugin ABI only after several built-in scenes expose its actual
  requirements.

Exit condition: built-in primitives and 3D geometry can be composed with a
custom shader, mapped to audio signals, saved in a project, and recovered
gracefully when shader compilation fails.

## 7. Performance, sharing, and distribution

- Adopt the staged review, testing, and compatibility gates described in the
  [development process](development-process.md) as contributors and releases
  make each stage worthwhile.
- Add performance presets for Apple Silicon/Asahi and conventional GPUs.
- Define frame-time, capture latency, memory, and CPU/GPU budgets for each
  supported workload and track them with repeatable benchmarks.
- Support higher and uncapped render rates where hardware and displays allow,
  without tying audio analysis correctness to render frequency.
- Add adaptive quality controls for expensive effects and scenes so missed
  frame budgets degrade visuals predictably instead of disrupting audio.
- Create deterministic demo audio and visual regression captures.
- Package scenes with their assets and import untrusted packages safely.
- Add scene thumbnails, metadata, and exportable bundles.
- Add bounded source recording and retrospective 10/60-second audio clips
  without moving file I/O onto the realtime capture path.
- Deferred: evaluate DAW sender/transport bridges and VST3, CLAP or Audio Unit
  integration after the standalone audio-response and usability milestones.
- Produce reproducible Arch Linux packages and signed GitHub releases.
- Separate audio capture and theme integration behind platform interfaces, then
  add macOS Core Audio and Windows WASAPI backends, including supported forms
  of system-output capture.
- Add macOS and Windows CI, packaging, signing/notarization, permissions, and
  downloadable releases.
- Evaluate platform-specific video output, including Syphon on macOS, after the
  renderer and window abstractions are portable.
- Document scene compatibility and migrations before declaring 1.0.

Exit condition: representative scenes meet their published performance budgets
at common refresh rates, and users can install a tested release on Linux,
macOS, or Windows.

## 8. Product identity and public presence

- Design a distinctive logo and derive the application icon, wordmark, and
  social/repository artwork from it.
- Launch a public website with downloads, feature examples, compatibility
  information, and links to the project and documentation.
- Build user documentation for installation, audio routing, analysis,
  authoring, performance, project files, presets, and troubleshooting.
- Build contributor documentation for architecture, platform backends, the
  scene format, shaders, testing, profiling, and release processes.

Exit condition: a new user can discover Symphos, install the correct build,
route an audio source, create or open a project, and troubleshoot common setup
problems without repository-specific knowledge.

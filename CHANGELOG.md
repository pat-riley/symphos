# Changelog

All notable changes to Symphos will be documented here. The project follows
[Semantic Versioning](https://semver.org/) once stable releases begin.

## [Unreleased]

- Restore the original 3D Rings and add 3D Rings 2 with braided ribbons,
  independent frequency ranges and a separate bank of macro mappings.
- Add smooth gates and twisting folds to both Spectrum Tunnel motion modes.
- Add Nautilus and Binary star to Holographic Knot with moving spectral echoes
  and glass ridges. Both GPU fields now offer a 2160-pixel preview budget.

- Add Cymatics 2 with six standing-wave presets, adjustable sand transport
  and independent responses to sound across eight frequency ranges.
- Add four Strata forms and traveling ripples. Replace floating wire shapes
  with sparks that follow the surface of each layer.
- Give Veroni particles inertia, local currents and adjustable trails.

- Add Caldera under Surfaces & Patterns with a folding glass funnel,
  spectrogram echoes, reversible flow and editable light colors.
- Add Plume under Particles & Flow. Sound lifts strokes from a rising
  current with adjustable cohesion, palette, grain and focus.
- Add Floraison under 3D Visualizations with spectral petals, flowing sound
  history, editable pigments and macro controls for blooming and contraction.
- Add Aurelia under Surfaces & Patterns with up to twelve swimming bells,
  live spectrum and spectrogram surfaces, seeded variations and custom gradients.
- Move per-pane macro banks to the heap to avoid stack exhaustion when loading
  larger visualizer catalogs. Existing projects keep their bank indices.

- Add Magno 2 to Particles & Flow with three formations, frequency-driven
  magnetic cores, GPU flocking, lensing, tracer paths and four quality levels.
- Add File-menu project management with Open Recent, template creation, and
  previous-save recovery. Keep a searchable Project Browser with thumbnails,
  starter scenes,
  a guided first-launch audio connection and level check, and unsaved-change
  protection when switching projects. Keep one previous valid revision with
  each portable project and open it as a recovery copy.
- Simplify the workspace toolbar. Project commands live in File, and the output
  window is available from View or the Master inspector.
- Reorganize application Settings with a navigation gear, aligned controls and
  responsive category pages. Default new workspaces to Live dark, and make
  full-canvas visualizers and their shared previews fill pane edges in both gap modes.
- Preserve calibrated frequency-spectrum analysis while adding 12–256 bands,
  band measurement modes, independent rise/fall timing, optional between-frame
  smoothing and accessible peak controls. Add a reversible Waveform mono mix.
- Introduce visual response Motion Feel presets and draggable build/trail timing.
- Reduce redundant workspace recovery validation and spectral surface mesh work.
  Opening the macOS development bundle now selects its isolated workspace.

- Open, edit and resave v3 projects containing unknown visualizers. Installing
  a matching declarative contour package from the inspector activates the
  saved pane, macro and MIDI assignments, and A/B looks.

- Extract the numeric parameter contract and versioned manifest validator into a
  separate experimental SDK crate. Drive the browser from stable-ID core/studio/
  season manifests; add a checker, creator example and authoring/architecture docs.
- Migrate Undertow and Filament to registered per-pane instances and write
  version 3 project files with stable visualizer IDs for settings and mappings.
  Version 1 and 2 projects remain readable.
- Add an opt-in Core profile with five sound tools and an offline Season 1
  package. Install, update or roll back its three starting looks from the CLI.
  Reinstalling the season restores the visualizers in saved projects.

- Add a dedicated clean Output Window with a pinned component, configurable
  canvas resolution/cadence, native fullscreen, and shared editor/recording preview.
- Add scene-level A/B performance looks and continuous morphing across mapped
  numeric macro controls, saved with projects and scene presets.
- Add nine original factory scenes across Gravity studies, Thread sculptures,
  Spectral worlds and Imagined worlds, each with four controls and two looks.
- Add Cathedral, Asterion and Undertow: three independent audio-reactive
  distance-field visualizers, nine forms, shared gradients/camera controls and
  bounded internal GPU resolution/step budgets.
- Refine Cymatics with independent spatial-pattern transitions, smoother grain
  agitation/forces, denser antialiased surfaces, five starting looks, optional
  grain overlays, speed color and explicit higher-mode emphasis. Group color,
  surface and lighting controls.
- Improve macro dock spacing and output configuration layout.
- Fix hidden-parent window throttling while a visible output depends on it.
- Add macOS release-candidate verification/notarization tooling, dependency
  license collection, contribution/security guidance, and release checklists.

- Add Snappy/Balanced/Swell signal response shortcuts, expose final smoothing
  and hit decay/sustain in the guided inspector, and label detected/output values
  with a common preview scale and fresh-hit indicator.
- Add optional macOS keep-awake during active visualization or recording, released
  when every pane is paused, disabled, or the app exits. Save the preference locally.
- Add session-wide frame diagnostics and opt-in bounded CSV capture of timing,
  audio drops and process memory, plus reproducible development capture controls.

- Keep Center gravity particles as a persistent fixed population, removing timed
  outer-cloud respawning so particles retain their position and momentum.

- Add Magnosphere Center gravity particle motion with an elastic return spring
  and independent damping. Default new panes to hard outer surface fields with
  adjustable bounce and audio expansion boost. Prevent entry with swept moving/
  growing collisions and overlap correction; retain Orbital flow, solid sliding
  and soft permeable fields as options and preserve saved legacy choices.

- Use the shared gradient and swatch picker for Magnosphere particles, including
  saved palettes, 2–8 editable stops, cyclic gradients and per-stop opacity.
  Apply the same gradient to trails and orbs set to Match particles, and inherit
  the app's starting palette for new panes.

- Rename Orbital to Magnosphere and default to a compact gravity cluster of
  spring-bound, colliding orbs. Frequency-local audio expands each orb and drives
  elastic rebounds; GPU particles launch from moving surfaces and react to audio
  and contact surges. Keep Geometric orbit as an option, expose cluster physics
  controls, enable surface fields and hide reference grids/axes by default.

- Align the Info View header and close icon with consistent padding, a square
  borderless close control and a crisp single-pixel divider above the help text.

- Show pane titles, drag handles and actions only while hovering over that pane
  by default. Keep headers visible during pane drags, and offer an always-visible
  alternative through View and Display & Layout preferences, saved locally.

- Overlay pane titles and controls transparently on the visualization, removing
  the empty header strip while keeping pane actions and drag grips accessible.

- Give every scene and visual/component preset save a fresh random name and a
  separate snapshot. Add optional song/reminder notes to save dialogs and saved
  metadata, show/search notes in the scene library and preserve earlier saves.
  Keep failed visual-preset saves open without changing the active preset or
  in-memory library; retain existing names and notes on disk failures.

- Give Filament selectable Sculptural bend, Spectrum reach and blended audio
  responses. Map bass-to-treble bands by strand or along each curve, with
  adjustable reach, fast attack and gated display visibility. Preserve saved
  sculptural behavior, route through the chosen audio feed and freeze/recover
  visual response independently of camera motion.

- Add the visualizer authoring kit to the roadmap: stable registration and
  parameter/input contracts, CPU/GPU examples, validation and agent preview
  commands, followed by versioned installable shader packages.

- Add optional Fine strands and Dense weave finishes to Filament, plus Spiral
  vortex, Gravity well and Orbital currents forms. A Centripetal flow starting
  preset creates fine, dense inward trails, with adjustable circulation speed,
  turns and central pull independent of the camera. Preserve existing looks
  and keep dense rendering bounded.

- Add Filament, a 3D thread-sculpture visualizer with sculpted loops, spindles and
  folded ribbons. Shape overlapping forms with strand density, folds, twist,
  taper and staggered breaks; use shared gradient palettes and scene backgrounds.
  Spectrum energy bends individual contours and expands the sculpture with
  adjustable smoothing. Support routed audio, macros, freeze, shared camera
  controls and older project migration with a bounded rendering budget.

- Give Signals wider strips, larger knobs and meters, and more separation between
  labels and controls. Keep audio/modulation readouts distinct, bound preview
  growth in tall docks, and scroll comfortably sized controls in short docks.

- Make auto-orbit, wobble and auto-pan independent across 3D cameras, including
  Waterfall. Enabling orbit no longer wakes another motion through a shared
  master switch. Keep disabled effect clocks paused, preserve motion settings
  when toggling another effect, and stop all motion for manual camera navigation.

- Separate Signals audio and modulation outputs with independent previews,
  level/value readouts and destination labels. List connected visualizers apart
  from mapped macros/parameters in the inspector. Clarify audio-only and control-only
  channels, rename Visual influence to Modulation amount in the guided strip,
  and protect preview heights with compact controls and vertical dock scrolling.

- Add a generic Media tool beneath + for project images, GIF/video file entries
  and embedded textures. Include the starter image in every project, show image
  previews and scene usage, and open the browser from inspector Choose image
  controls. Preserve unused uploads across saves and undo, without duplicating
  referenced images in the catalog or carrying imports into another project.

- Make visualizer browser categories collapsible and replace individual row
  dividers with section dividers for a cleaner list.

- Add a persistent left tool rail with a + button for the visualizer drawer and
  a separate top-left drawer icon. Group the browser into Primitives, 3D
  Visualizations, Particles & Flow, Surfaces & Patterns and Shader Visuals;
  preserve click-to-add, drag placement, drawer resizing and fullscreen behavior.

- Make Signals purpose-first: add Loudness, Bass Energy, Bass Hits and other
  ready-to-use detection types, then adjust their response with a live preview
  and connected-visual readout. Keep custom insert chains under Advanced and
  preserve existing signal IDs, routes and additional processors when changing
  detector type. Scale signal previews to show a useful full-range response.

- Extend Show Panel Gaps to the viewport's outer edges, including the toolbar,
  window sides, drawers, Info View, and visible Signals/Macros dock boundary.
  Keep drawer resize handles available along the touching edges.

- Add View → Show Panel Gaps (Cmd/Ctrl+Shift+G), with a remembered local
  preference. Hidden gaps join pane edges with square corners while preserving
  resize cursors, dragging, and double-click balancing along shared edges.

- Align inspector color-code text with standard property rows, place the shared
  scene-background note before its controls, and give the Color panel even
  padding, aligned slider endpoints, and consistent gaps between controls.

- Reduce development build debug artifacts and disable the incremental object
  cache. Reclaim debug build artifacts before supervised builds exceed a 12 GiB
  cache budget, preserving development workspaces, presets, and the working app.

- Use one inspector-colored, movable Color panel with an explicit close button,
  aligned format controls, a checkerboard opacity slider, and tighter spacing.
  Show editable hex codes beside inspector swatches. Persist color/gradient
  opacity and carry it through CPU and GPU drawing; older colors stay opaque.

- Redesign the shared color picker with a larger saturation/brightness field,
  rounded hue strip, and compact eyedropper. Add editable Hex, RGB, CSS, HSL,
  and HSB representations with validation; preserve existing opaque colors.

- Extend fullscreen scene backgrounds behind the native macOS traffic lights,
  including gradients, and restore the editor's title-bar inset on exit. Lower
  the minimum window width from 1024 to 768 and accept narrower saved workspaces.

- Add a shared eyedropper to every color popup on macOS, including gradient
  stops, scene backgrounds, macro colors, and individual visualizer colors.
  Use the native screen sampler, convert sampled colors to sRGB, and preserve
  colors on cancellation. Sampled changes participate in undo and preset edits.

- Move 3D Waterfall note labels and tuning into Appearance → Viewport guides.
  Add frequency/time grid divisions, minor lines, opacity, line width, optional
  level guides, and independent frequency/time/level labels. Guide density adapts
  to the projected viewport; presets retain the guide settings without changing audio.

- Give expanded macro docks wider strips and more generous control spacing.
  Show the mapped parameter beneath the knob/value, independently of its macro
  title, with component context and a separate modulation-source group.

- Apply the borderless context-menu style to pane menus and their submenus,
  parameter/MIDI actions, library entries, and saved swatches. Remove the older
  competing menu styling path and keep pane menus to two deliberate dividers.

- Place FPS/sample-rate readouts beside system audio meters on the right, and
  give the left-aligned Signals/Macros controls roomier icon/label padding.

- Make pane fullscreen a clean edge-to-edge presentation: hide pane headers,
  controls, outline, hover help, orientation navigator, and exit hint, while
  retaining the native macOS red/yellow/green window controls. Escape restores
  the workspace without changing visualizer settings; explicitly opened
  fullscreen macros remain available.

- Add a resizable Macros dock, including fullscreen, with double-click reset and
  a remembered local height. Center crisp resize guides evenly between pane,
  dock, and sidebar edges; resizing uses pointer movement without a grab jump.

- Left-align footer dock controls beside the performance readout, with Signals
  before Macros, matching levels/knob icons, and equal vertically centered buttons.

- Clean up channel and macro context menus with borderless rows, two deliberate
  group dividers, consistent menu padding, and roomier shared color swatches.

- Move Macros and Signals back to the footer with compact controls on narrow
  workspaces. Selected macro/signal strips use a subtle neutral background lift
  instead of colored outlines.
- Show audio-only channels in macro modulation pickers with an explicit action
  to add Overall intensity and connect the resulting control curve. The source
  editor uses the shared compact inspector/dropdown styling; opening it alone
  does not change a channel.

- Extend scene backgrounds to each pane’s rounded edges, including headers and
  content padding, with continuous gradients behind the inset visualization.

- Add scene-wide black, solid-color, linear and radial gradient backgrounds at
  the top of Appearance. Backgrounds follow scenes, presets, Undo and recordings;
  existing documents default to black. Milkdrop retains its preset-rendered canvas.

- Hide the macOS window title text beside the native window controls.

- Scene navigation, preset name, Library and Save now form one continuous
  toolbar with thin separators and softer theme-derived contrast.

- Signals, insert editors and Macros now share the visualizer inspector skin,
  pinned headers, spacing, aligned fields and flat disclosure groups without
  tabs. Older signal inspectors show their processing groups in one scroll view.

- Standardized every visualizer inspector on the Waterfall layout: pinned
  identity/audio source, Geometry and Appearance tabs, Camera for 3D views,
  flat property groups, compact dropdowns and a shared actions menu. Existing
  parameter addresses and Signals processing remain available.
- Shared axis/custom-axis orbit, sweeps, reversal, wobble, auto-pan, view buttons
  and orientation navigators across 3D visualizers. Flux and Strata gain full
  trackball/pan navigation and XYZ reference grids. Camera animation preserves
  saved starting views and does not create preset edits or Undo transactions.

- Component and inspector drawers now slide in and out with a smooth workspace
  resize. Waterfall property tabs have a thin divider below the pinned header.

- Fixed workspace recovery rejecting scenes linked to saved presets: change
  fingerprints now use hexadecimal metadata instead of passing through numeric
  parameter limits. Older numeric fingerprints remain readable, and invalid
  parameter values still retain the previous good recovery file.

- Unified dropdowns across visualizers, signals and settings with compact text,
  panel-matched theme surfaces and flush selection rows. Waterfall images now
  have explicit upload/replace and remove actions; an empty image slot persists
  in scenes and presets without restoring the stock image automatically.

- Expanded Waterfall auto-rotation with X/Y/Z or custom axes, continuous or
  eased back-and-forth motion, sweep range, independent horizontal/vertical
  wobble and rate, and motion restart. Animation preserves saved starting views
  and stops at the visible pose when controlled manually.

- Added image materials for 3D Waterfall with a bundled starter image, custom
  PNG/JPEG/BMP import, frequency/time or frequency/level mapping, and horizontal
  and vertical flips. Images travel with scenes and presets; Surface mode uses
  GPU texture mapping, and the other styles inherit the image colors.

- Prefill preset saves with fresh, memorable three-word names; activate each
  saved preset in the scene bar, mark creative changes as `(edited)`, and retain
  every save as a separate, searchable library entry.
- Signal channels now use Audio, LFO and MIDI sources with ordered visual inserts,
  built-in beat detection and compatible audio/control processors. Existing
  detector channels and mappings migrate in place.

### Experimental signal input routing

- Integrate System audio channels into the Signals mixer with live spectrum
  previews, shared channel actions and inspector-based sketch connections;
  remove the separate Modulation, Audio inputs and Sketch connections tabs.
- Add manually created named audio inputs in Signals, sharing processed stereo
  waveform, spectrum and measurements across sketches and modulation detectors.
- Add input gain, stereo/Mid/Side routing, high/low-pass filters, noise gate and
  live previews, with explicit Main audio or Unassigned sketch connections.
- Move sketch response, frequency and channel controls into Signals; retain
  appearance, geometry, physics and cameras in the visual inspector.
- Preserve old scene response settings and save routes with projects, presets
  and Undo/Redo; deleting an input disconnects consumers without replacing it.

### Spectral Bloom

- Add a sculptural spectrum component with connected frequency filaments,
  cascading layers, bent/curling tails and independently styled particle clouds.
- Add floating-point image feedback with time-based fade, expansion, rotation,
  drift, distortion and color separation; keep pause and resize behavior stable.
- Integrate inspector mapping, scene persistence, recording and legacy upgrades.

### Particle Waves

- Add layered spectrum-driven particle ribbons, rings, spirals and tunnels,
  with eight independently configurable layers and blue/lime/white defaults.
- Add GPU audio-driven drift, spring return, illustrated resonance, particle
  shapes, palettes, glow, depth of field and unrestricted 3D camera controls.
- Integrate layer parameters with macros/MIDI, scene persistence, Undo/Redo,
  pause and exact-resolution recording; upgrade older component banks safely.

### Editing and live-performance foundations

- Add creative Undo/Redo to the Edit menu, with grouped drags/typing, scene and
  signal restoration, and preservation of surviving simulation runtimes.
- Add scene-saved absolute MIDI Learn for numeric inspector parameters and
  assigned macros, mapping badges, and a mapping list in MIDI settings.
- Share parameter addressing, ranges, logarithmic behavior, and integer handling
  between inspectors, macros, and direct MIDI controls.
- Add optional signal transfer curves, dead zones, stepped output, inversion,
  and a floating signal processor with before/after traces. Keep normalization,
  envelope response, influence, and final smoothing in one visible workflow.
- Group component preset/reset/copy/paste commands under Component actions and
  add a development-only Design System gallery with release-asset placeholders.
- Add macOS live visualizer recording with incoming stereo audio, exact output
  dimensions, 30/60/120 FPS targets, asynchronous encoding, and explicit loss
  counters. Offline export and full-scene composition remain follow-up work.
- Add discreet frame-budget diagnostics, deadline-based display/signal pacing,
  and propagation of the current FPS target into MilkDrop preset equations.
- Reduce Resonance mesh construction cost and reuse paused Sphere/Cylinder meshes.
- Add Cymatics grain speed, recycling boundary, respawn radius, and renewal-rate
  controls; preserve existing scenes with backward-compatible defaults.

See the [workflow guide](docs/workflow-foundations.md),
[recording guide](docs/live-recording.md), and
[measured performance report](docs/performance-2026-10-21.md).

### MilkDrop-compatible visualizer

- Add a native projectM-backed MilkDrop component with `.milk` file/folder import,
  shader/equation playback, editable saved values, portable textures, and export.
- Add live inspector adjustments for motion, feedback, waveform color, echo,
  borders and native audio response, assignable to scene macros and Signals.
- Add per-component favorites, shuffle, auto play, transitions and preset lock.
- Preserve older projects with a fifteenth component slot and empty macro bank.
- Build the pinned native library offline; CMake and Linux EGL are new build dependencies.

### Added

- Add a full-screen scene Library with project/preset sections, saved previews,
  search, explicit loading, scene creation, duplication, renaming, deletion, and
  drag-to-reorder in grid and list views, plus double-click recall and contextual
  actions. Remember the view preference locally. Replace the scene toolbar plus with a Save icon and naming
  dialog; reusable scene presets capture complete setups and load as new scenes.

- Expand the application menu with Edit, Create, Scene, Playback, View, Window,
  and Help; expose component/source creation, scene management, playback,
  dock visibility, zoom, diagnostics, and direct settings categories. Share a
  command catalog with the shortcut reference and non-macOS menu; reflect live
  checkmarks, selection compatibility, modal state, and native text editing.

- Add Orbital, a native GPU orbital/flocking visualizer with configurable particles,
  attractor orbs, surface avoidance fields, world-space paths, arrow glyphs,
  XYZ camera guides, lensing cores, coronas and transient flares. Expose 111
  scene-saved macro parameters in grouped Particles, Orbs, Signal Response,
  Camera and Rendering inspectors, preserving older projects and mappings.
- Add the internal Rust/wgpu `symphos-visuals` library and a local display frame-rate
  preference (60 FPS default) independent of audio analysis and project settings.

- Add Flux, a music-reactive 3D particle cloud with moving attraction points,
  bass bursts, swirling currents, trails, four palettes and color mappings,
  42 controls, and orbit/roll/zoom/perspective camera controls. Add the Flux
  currents preset and preserve customized settings from older workspaces.

- Add Strata, an audio-reactive layered wire sculpture inspired by suspended
  membranes and granular fields. Include drifting dust, tumbling wire grains,
  39 controls, four palettes, drag/scroll camera controls, automatic orbit, and
  the Strata chamber preset. Preserve customized Veroni and older workspaces.

- Add Veroni, an audio-reactive Voronoi visualizer with flowing cells, luminous
  points, and fine connections. Include 30 inspector controls for geometry,
  motion, audio response, and appearance; component browser integration and Veroni
  flow preset; pause/fullscreen and saved settings. Upgrade existing six-module
  workspaces and view presets without losing their configuration.

### Changed

- Make the component browser resizable from its right edge, with double-click reset
  and a locally remembered width, matching the inspector’s resizing behavior.

- Replace the Add New capsule/dropdown with a borderless plus button matching
  the inspector icon’s styling. Browse, click to add, or drag all components from the left drawer.

- Tighten the top bar to a 42-pixel height with equal 8-pixel outer padding,
  uniform 26-pixel controls, and a smaller logo aligned with the toolbar icons.

- Compact the New component browser into single-line icon/name rows with six-dot
  drag grips. Remove visible descriptions, search, and category tabs, and simplify its header.

- Map Strata membranes to separate logarithmic bands from bass at the bottom
  to treble at the top. Automatically redistribute bands when layer count
  changes, with independent response envelopes, motion, and highlights.

- Use the white Symphos logo as the top-left component browser toggle. Give its browser
  a flush left sidebar with shared inspector styling and component icon rows.

- Center the preset controls on the full navbar and reduce the audio selector
  width, while retaining full device names in its menu.

- Add a far-right navbar button to show or hide the component inspector, with
  an active state while it is open.

- Give visualization panes one continuous background, with header controls
  floating above the same surface as the visualization.

- Unify inspector styling with edge-to-edge section dividers, full-width
  disclosure rows, quieter group labels, and consistent numeric fields. Add a
  pinned component header with its icon, visualization type, panel, status, and
  sample rate.

- Add a separate eye button beside panel fullscreen that opens the selected
  panel’s inspector. Show all parameter sections in one scrollable panel with
  collapsible headers, flush to the navbar and right/bottom window edges.

- Constrain visualization dropdown labels so narrow pane headers keep pause and
  inspect controls unobstructed.

- Avoid allocating sample lists and cloning themes on waterfall mesh cache hits;
  borrow numeric labels and format dynamic help only for the hovered control.
- Keep axis navigator endpoints on the stack and skip painting offscreen camera
  controls.
- Use concise native numeric formatting for exact entry and clear stale input
  errors after a valid adjustment.
- Center and orbit the waterfall around the floor grid's midpoint, with default
  framing sized to keep the full height range visible while rotating.
- Give camera transforms full-width rows, enlarge the XYZ navigator, and use
  compact labeled cube shortcuts with active-view feedback.
- Standardize compact properties dropdowns and show all eight isometric views
  with aligned entries and automatic closing after selection.

- Place inspector parameter labels above full-width numeric fields.
- Keep the horizontal resize cursor while hovering or dragging numeric fields;
  show the text cursor only during inline editing.
- Replace narrow module sliders and separate value boxes with full-width fields,
  slim range indicators, centered editable values, and relative dragging.
- Restyle module properties with compact recessed controls, aligned numeric
  labels, and collapsible section headers inspired by Blender's Properties editor.
- Remove the properties close button's background, using an accent-colored X
  on hover and press.

- Soften selected pane outlines to a muted accent tint.
- Dock the component inspector on the right, with an inspect
  button and a resize handle on its left.
  Selecting a component keeps a hidden inspector closed.
- Match the dark Mac navigation surface to the native title bar, with contrasting
  dropdown fields and visible hover, selection, and border states.
- Give the top navigation a uniform full-width surface and clear lower edge;
  remove the development toolbar while keeping live reload and CLI audio modes.

### Added

- Tiled workspace manager with close-and-fill behavior, resizable nested splits,
  pane rearrangement, and a searchable component library with edge/center drops.
- Persistent last workspace and a top preset browser for layout-only, full-view,
  and matching-component presets, including save, rename, and delete.

- Opt-in development app with rebuild-on-save, last-working-build retention,
  settings-only workspace restoration, generated stereo audio, and live palette
  and UI-scale editing.

- Initial macOS system-playback capture through a private, nonmuting Core Audio
  tap, with fresh analysis sessions on reconnect and a manual capture retry.
- Local macOS `.app` packaging, audio permission metadata, Mac shortcut labels,
  platform log paths, and macOS CI alongside the pinned Linux PipeWire baseline.
  The Mac build is a developer preview; plugins and microphone/input selection
  on Mac are separate milestones.

- Retained peak markers and latched clipping for the footer's independent Left,
  Right, and Mix meters, with an explicit reset action.
- Live reference capture and comparison overlays in Spectrum panes.
- Pinned frequency, note, level, and time measurements in frozen Spectrum and
  Spectrogram panes.
- A dedicated Oscilloscope module with local pitch-period locking, threshold
  triggering, free run, single/multiple-cycle views, Left/Right/Mid/Side routing,
  auto/manual scaling, RGB and multi-band traces, and aligned afterglow overlays.
- A Stereometer module with scaled, one-to-one rotated linear, and Lissajous
  vectorscopes; static, frequency-balanced RGB, and overlaid low/mid/high color
  modes; overall or multi-band phase correlation; and an RMS balance indicator.
- Independent one/two-lane waveform routing for Left, Right, Mid, and Side;
  static, multi-band, and level color-map modes; multi-band peak-history
  overlays; adjustable travel speed; and scrolling/static-loop motion.
- A documented analyzer feature backlog covering metering, capture, DAW,
  workspace, presentation, and cross-platform work.
- Fine parameter dragging, individual double-click resets, exact numeric entry,
  bounded custom values, and copyable diagnostic reports with rotated local logs.
- Basic pane/navigation shortcuts and a keyboard-reference modal in Settings.
- Typed settings-only Copy/Paste between matching modules, without persistence.
- Renderer-independent frequency capture so hidden/occluded history views catch
  up without stopping collection; source epochs reject obsolete capture packets.
- Waterfall mesh caching, linear-time diagnostic band summaries, throttled BPM
  estimation, and FFT-independent target-rate scheduling.
- Regression tests and opt-in CPU benchmarks for the capture/rendering changes.
- Per-pane pause/resume and module-only settings reset.
- Spectrum Line/Filled area styles, contextual appearance controls, timed or
  indefinite peak hold with independent release, palettes, and guide visibility.
- FFT-independent waveform windows, threshold triggering, automatic scaling,
  filled traces, and separate centerline/grid/label controls.
- Spectrogram orientation, smooth/pixelated raster, time/frequency display
  resolution, guide visibility, and sub-second history windows.
- Native PipeWire microphone and system-output capture.
- GPU-rendered analyzer interface with waveform, spectrum, spectrogram, meters,
  derived signal metrics, and raw FFT-bin inspection.
- Omarchy theme integration, desktop launcher metadata, and scalable app icon.
- User-local development installer and uninstaller.

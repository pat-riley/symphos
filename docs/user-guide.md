# Symphos user guide

## Current features

- [Dedicated Output Window](output-performance.md): a featured pane or layer mix
  on a separate native window, independent canvas resolution/cadence, fullscreen
  with F/Esc, and shared editor/recording preview. View → Output Window (Cmd+Shift+O).
- [A/B performance looks](output-performance.md#ab-performance-looks) capture
  mapped macro values and layer transforms and morph between them while audio modulation continues.
- [Imagined worlds](imagined-worlds.md): Asterion and Undertow,
  with six distinct sculptural forms, measured audio response and bounded GPU quality.
- Refined Cymatics with melting nodal patterns, smoother grain motion, five starting
  looks and optional particle overlays on wave/interference surfaces.
- [Eleven scene-pack looks](output-performance.md#original-scene-packs)
  in Library → Scene packs, with coordinated palettes and prepared performance controls.


- Tiled workspace with resizable dividers, draggable pane headers, close-and-fill
  behavior, and a compact component library. The first launch uses the default
  waterfall-on-top view; later launches restore the last workspace.
- Shared top scene navigation with a full-screen **Library** for project scenes
  and reusable scene presets. Select, rename, duplicate, delete, search, and drag
  scenes into performance order. The Save icon captures a named preset with its
  signals, mappings, visuals, macros, and a thumbnail. File → Save Project keeps
  the entire scene collection.

- Spectrogram/waterfall history continues while panes are hidden or the app window
  is occluded. Returning views catch up from the latest 30 seconds of independently
  captured frequency history. Only explicit pane Pause stops that pane's history;
  this is a rolling analyzer buffer, not an audio recording feature.
- Copy/Paste settings in the module sidebar (Ctrl+Shift+C / Ctrl+Shift+V) applies
  a settings-only snapshot to a matching module. Audio/history, pause state, and
  global FFT and footer-meter choices stay outside the destination pane. The
  clipboard is session-only; reusable component presets are available in the
  inspector’s **Component actions** menu.
- [Creative Undo/Redo, MIDI Learn, and visual signal processing](workflow-foundations.md)
  support grouped edits, absolute controller mappings, and a floating signal editor.
- [Export](live-recording.md) records the clean output with stereo audio as MP4
  on macOS at a 30, 60 or 120 FPS target. Use [Layers](output-performance.md#layers)
  to mix scene visualizers and keep one take running through scene changes.
- **Fine-tune response** in the artistic sketch inspector shows two seconds of
  input and visual drive. Auto sensitivity follows recording level; choose Punch,
  Balanced, Bass driven, Groove or Ambient to shape movement. Gold marks on
  transient previews show hits. Choose a Motion feel or drag the Build and Trail
  handles in Fine-tune response. Exact timing is available below the graph.
  Direct follows the input level. The measurement
  visualizers keep calibrated levels. Spectrum Tunnel shows wave energy from the far end toward
  the camera when Axial ripples is on.
- [Performance diagnostics](performance-2026-10-21.md) under Help show frame
  timing and component CPU preparation without adding persistent workspace UI.
- [Application Settings](application-settings.md): movable, categorized window
  with eight GUI theme choices, including Resolve- and Ableton-inspired skins,
  and saved interface zoom. Open from the application menu or Ctrl+,
  (Cmd+, on Mac); drag its title bar to move, and press Escape to close.
- **Settings → Help & About → Keyboard shortcuts** opens the shortcut reference modal (Ctrl+K).
  Space pauses the selected pane; Shift+Space pauses all/resumes all; N toggles
  the sidebar; I opens the selected panel’s inspector; F toggles panel fullscreen; 1–4 select panes; F1 toggles Info View;
  F11 toggles fullscreen; Escape exits panel fullscreen or dismisses a modal/menu.
  Typing, key-repeat events, and open menus/modals do not trigger application actions.
- [Compact component inspector and color library](component-colors.md) with
  icon tabs, aligned parameter rows, browsable gradient rows, draggable color
  stops, and saved palettes/swatches shared across components.
- Numeric module controls: drag the filled field to adjust, Shift-drag for fine
  adjustment, double-click beside its number to reset, or click the number to type
  an exact value (including scientific notation). Focused fields also accept
  left/right arrows to adjust and Enter to start typing.
  Slider ranges are comfortable working ranges; selected geometry/appearance fields
  accept larger custom values within documented safe limits. Buffer sizes, history,
  percentages, and algorithm limits remain bounded. Rejected values retain the last
  valid setting and appear in **Settings → Help & About → Issue log**, with a copyable report.
  Diagnostics also append to `$XDG_STATE_HOME/symphos/issues.log` (fallback
  `~/.local/state/symphos/issues.log`, 1 MiB plus one rotated previous log).
  Reports include typed-value changes, rejected values, capture errors, panic
  messages, and a preview of the selected module/current capture configuration.
  Review before sharing; no automatic uploads.
- Audio source selection in Settings → Audio, defaulting to system-output speakers
- Shared visualizer inspectors with pinned audio routing and Geometry, Appearance,
  and optional Camera tabs; 3D views share axis navigators, view presets, orbit,
  sweep, wobble and auto-pan controls.
- Resizable panes with interchangeable waterfall, sphere, cylinder, spectrum, waveform,
  spectrogram, stereometer, oscilloscope, Veroni, Strata, and Flux components
- [Flux particle cloud](workspace-layouts.md#flux-particle-cloud) with
  music-driven 3D currents, 200–20,000 particles, trails, and 42 controls including
  orbit, roll, perspective, and color mapping
- [Performance macros](performance-modulation.md) for each scene with twelve assignable rotary controls across components,
  musical Impact bursts, and morphing Rings/Helix/Knot/Vortex/Petals formations
- [Shared visualizer audio mappings](audio-modulation.md) with draggable
  frequency bands, independent movement/appearance destinations, graphical ADSR,
  ambient motion controls, and editable per-layer Strata response
- [Strata layered sculpture](workspace-layouts.md#strata-visualizer) with
  rippling wire membranes, drifting dust, tumbling grains, an orbitable camera,
  and 39 controls for structure, motion, audio response, and appearance
- [Veroni cellular visualizer](workspace-layouts.md#veroni-visualizer) with
  audio-reactive Voronoi cells, flowing lime points, and 30 controls for geometry,
  movement, audio response, and appearance
- A live 3D waterfall with Surface, Lines, Y Lines, Wireframe, Dots, Stems, and Bars render styles,
  fully hideable guides, rotation, zoom, and 0.1–30 second history (2 seconds by default)
- Independent waterfall X/Y lengths (0.25×–10×, default 1× each) without changing frequency range or history duration
- Independent frequency range, linear/log scale, time/frequency smoothing, gain, decay, and
  intensity controls for each frequency module
- Optional musical-note axis labels and adjustable A4 tuning reference
- Mode-specific appearance controls, heatmap contrast, eight isometric views, and camera auto-orbit
- Spectrum peak hold and waveform controls for independent L/R/Mid/Side lanes,
  scroll or loop motion, speed, static/multi-band/color-map rendering, multi-band
  peak history, triggering, time/amplitude, and color palettes
- Right-hand component inspector with a panel eye button, icon tabs, and collapsible groups
- Interactive camera orientation gizmos in the sidebar and waterfall viewport
- Toggleable bottom-left Info View with hover descriptions instead of popup tooltips
- Shared FFT size, window function, analysis channel, and frame-rate controls
- Bottom navigation switches Signals/Macros docks, with live levels, FPS, and sample rate
- Raw FFT-bin inspection, detailed diagnostics, and fullscreen mode
- GPU rendering with `wgpu` on native Wayland
- Colors derived from the active Omarchy theme

## Menus and common commands

On macOS, the menu bar exposes **File, Edit, Create, Scene, Playback, View,
Window, and Help**. Other desktops expose the same app commands under **Menu**.

- **Symphos → Settings…** opens preferences (Cmd+,). The **Preferences** submenu
  jumps directly to Audio, MIDI, Analysis & Meters, Display & Layout, or Theme & Colors.
- **File** creates, opens, and saves complete projects, opens the scene
  library, records a selected visualizer, and closes the selected component.
  **Edit** provides creative Undo/Redo (Cmd+Z / Cmd+Shift+Z), text clipboard
  commands, compatible component settings copy/paste, and component reset.
- **Create** adds any component or detector/LFO/MIDI signal channel, creates an
  empty scene (Cmd+Shift+N), or duplicates the current scene (Cmd+Shift+D).
  Creating components never creates signal channels automatically.
- **Scene** navigates previous/next scenes (Cmd+Option+Left/Right), renames the
  current scene, or opens the existing delete confirmation.
- **Playback** pauses one/all components, clears captured history, and resets
  peak/clip hold. **View** toggles the component browser (Cmd+Shift+A), inspector,
  Macros (Cmd+B), Signals (Cmd+Shift+B), and Info View; balances pane sizes;
  toggles panel gaps (Cmd+Shift+G); controls fullscreen; and changes interface
  zoom (Cmd+= / Cmd+- / Cmd+0).
- **Window** uses the native Minimize, Zoom, and Bring All to Front commands.
  **Help** opens the shortcut reference, performance and FFT diagnostics, issue
  log, and app information. Development mode adds **Dev > Design System**.

Checkmarks follow the live workspace. Unavailable actions are disabled, including
incompatible component paste and workspace changes while editing or in a modal.
Shortcuts above use Ctrl on other desktops (Alt in place of Option).
Device and interface preferences remain local; scene edits are saved in projects.

## Using the dashboard

Symphos automatically selects system-output speakers on startup (or another
system output if speakers are unavailable; it never automatically selects a
microphone). The compact selector at the top right lets you choose any source;
the picker stays a fixed width, while full names wrap inside a bounded, scrollable
dropdown. Choosing the current source does not restart capture. The list retains
source types and updates automatically as
devices are added or removed, without a refresh button. Manual choices are kept for
the session and are not replaced when other devices appear.
Pane titles, drag grips and action buttons appear while the pointer is over that
pane. Turn off **View → Pane Headers on Hover**, or **Settings → Display & Layout
→ Pane titles and controls → Show only on hover**, to keep them visible. This
preference is saved on this computer. Hovering does not resize the visualization.

Use **+** in the left rail to browse visualizers. Click to add beside the selected
pane, or drag to an edge to split and to the center to replace. Drag any divider
to resize its neighboring sections; double-click a divider to equalize that split.
Close a pane with its header X and its neighbor fills the space. Drag a pane's
dotted header grip to move it, or onto another pane's center to swap them.
See [workspace layouts and presets](workspace-layouts.md) for preset behavior.

Right-click a pane and choose **Inspect** to open its inspector on the right.
Parameters are grouped into tabs and collapsible sections. The fullscreen icon
in the pane header fills the app window with that visualization and hides its
header. Escape returns to the workspace. F11 toggles native application fullscreen.

A new **3D Waterfall** starts with 128 time slices, light frequency smoothing
and the surface mesh overlay hidden. **Appearance → Smooth surface** interpolates
the 96 measured bands into 191 points per row and blends adjacent captures in
time. This adds display detail without changing the FFT. Existing projects keep
their saved detail. To update an older pane, enable **Smooth surface** and set
**Geometry → Time & detail → Time slices** to 128.

Drag the waterfall to orbit fully around either axis, including over and under
the grid. Right-drag, middle-drag, or Shift + left-drag pans the view. Rotation
keeps the view's scale stable. Scroll to zoom (0.5×–10×, also adjustable under
Camera) and double-click to reset the
camera, including pan. **Center view** under Camera resets only the pan.
The Camera panel has an XYZ orientation gizmo. An optional compact version in the
waterfall's upper-right corner is hidden by default; enable **Navigation gizmo**
under Appearance → Viewport guides to show it. Drag either gizmo to orbit, click an axis to
align, and click it again to flip to the opposite side. Explicit Front, Back,
Left, Right, Top, and Bottom buttons always snap to the named orthographic view.
**Snap isometric…** offers four corner views from above and four from below,
with equal foreshortening along all three axes. View presets preserve pan and zoom.
**Camera → Auto-orbit** offers rotation around frequency X, time Y, level Z, or
a custom diagonal axis. Choose continuous motion or an eased back-and-forth
sweep, adjust speed/direction and sweep range, then optionally add **Wobble**
with separate horizontal/vertical amounts and a cycle rate. Set rotation speed
to zero for wobble alone. **Restart motion** returns to the saved starting view.
Manual camera adjustments stop animation at the visible angle; presets and
reset stop it too. Motion is time-based, independent of history and display rate,
and does not mark saved presets as edited while running.
X represents frequency, Y time, and Z level; angle fields use degrees.
The gizmos use colored lines and plain axis labels without endpoint circles;
axis clicking and dragging still work.
History is live only, without timeline playback. On macOS, **Cmd+Shift+R**
starts or stops a movie with the rendered performance and incoming audio.
Waterfall frequency, gain, smoothing, and decay controls reprocess the retained
history immediately. Under **Signal Response**, **Time smooth** softens changes
between frames, while **Freq. smooth** blends neighboring display bands (0 is off,
1–8 progressively softens jagged peaks). It does not change the FFT or audio.
Under **Frequency Range**, **Note labels** replaces Hz ticks with the nearest
equal-tempered note. **A4 Hz** changes the tuning reference (440 Hz by default).
These are axis references, not detected notes or key detection. Both controls also
work independently in the spectrum and spectrogram.
Height stretches the surface above its fixed floor.
The inspector runs flush from the navigation bar to the bottom and right edges of
the app, with a gap only beside the plots. Its header X closes it; any pane’s eye
button reopens it. Clicking a visualization updates selection without opening a
hidden inspector. Opening it resizes the visualization area.
Under **Appearance → Color & level**, choose **Color source → Image** to drape
the supplied starter image across the Waterfall. **Replace / upload image…** accepts PNG,
JPEG or BMP files; images are resized to at most 1024 pixels per edge and saved
inside the scene/preset. **Frequency × time** lays the image across the terrain,
while **Frequency × level** makes peaks reveal different image heights. Use
the horizontal/vertical flip controls to orient it. Surface mode shows the full
texture; lines, dots, stems and bars take their colors from the same image.
**Remove image** clears either a custom image or the starter and leaves an empty
**Upload image…** slot. Until another image is chosen, gradient colors are used.
The empty slot is saved with the scene; **Restore starter image** is explicit.

Under **Geometry → Time & detail**, **History s** sets the waterfall's displayed time window.
Under **Geometry**, **Length X** stretches the frequency axis and **Length Y**
stretches the time axis independently. Both default to 1× with a 0.25×–10× range.
The floor grid and labels follow both lengths, and framing accommodates the geometry.
Under **Appearance** (the paintbrush tab), the compact icon-labelled **Render style**
dropdown offers Surface, Lines, Y Lines, Wireframe, Dots, Stems, and Bars. All seven
options fit without scrolling whenever screen space allows; scrolling remains
available when the viewport is too short. Lines draws traces
across frequency; Y Lines draws traces along time, one per frequency band.
Wireframe connects both directions without filling the faces. Dots shows separate
colored points for each frequency/time sample with no connecting edges. Stems
draws a forest of colored pins from the floor to each signal level. Bars draws
solid 3D columns, with shaded sides to make their volume readable from any angle.
**Base floor** fills the underside of Surface mode at zero height, independently
of **Base walls** and the reference **Floor grid**. It defaults off and is saved
with the component. Missing history stays open instead of being bridged.
Only the selected style's parameters are shown directly below the dropdown:
surface mesh/base walls/base floor; line thickness and time-trace spacing; Y-line thickness
and band spacing; wireframe thickness and mesh spacing; dot size and point spacing;
stem thickness and spacing; or bar width/depth, bands per bar, and time spacing.
Bars defaults to 75% width, 65% depth, four display bands per bar, and every third
time slice. Width/depth adjust the gaps between columns, while **Bands/bar**
uses the peak within each frequency group so narrow peaks are retained.
Bar height still uses Geometry's Height and the module's dB range. Spacing
means every Nth trace/sample, not audio
sampling rate. Each style remembers its own settings during the session.
Geometry groups Length X, Length Y, and Height under Dimensions, and History s
and Time slices under Time & detail.
Neither length nor mode changes clear the audio history.
**Viewport guides → Show guides** hides every reference overlay, including the
surface mesh, floor grid, axes, labels, navigation text, and viewport gizmo.
Individual switches control the floor grid, axes/labels, and navigation gizmo;
turning guides back on restores those preferences. Sidebar camera controls
remain available even with all guides hidden.
Under **Appearance**, choose **Heatmap** for a full blue → cyan → green →
yellow → orange → red gradient. Cooler colors represent quieter levels and
warmer colors louder peaks, using the same signal level as waterfall height.
**Floor dB** and **Ceiling dB** set the mapped range. Heatmap's **Contrast** control
is color-only: 1 is neutral, higher values separate cool and warm levels more,
and lower values bring colors toward the middle without changing height.
Heatmap works in every
waterfall geometry mode and is also available in the spectrogram.
Click **? Help** at the far bottom left to show or hide **Info View** at the bottom
left. Hover over a control or visualization for a short description. Popup
tooltips are disabled even when Info View is hidden; existing descriptions are
retained in the shared help system. A capture-status indicator sits beside the
bottom-right meters; detailed status is in Settings → Audio and Analysis & Meters. When settings
are open, Info View docks underneath them; otherwise it
reserves space below the dashboard. It never covers a visualization.
The waterfall's icon tabs are ordered **Geometry**, **Frequency Range**,
**Signal Response**, **Appearance**, then **Camera** at the bottom. Geometry is
the default tab and includes history duration, so the waterfall no longer needs
a separate Time & History tab. Other modules show only relevant tabs; the
spectrogram retains its Time & History tab. One section is visible at a time; the selected tab
and scroll position are remembered separately for each pane/module/tab during the session. Waveform
has Channels, Time Window, Amplitude, and Appearance tabs; its channel layout is
independent for every pane. Stereometer has Display, Appearance, and Correlation
tabs. Oscilloscope has Channels, Synchronization, Time Window, Amplitude, and
Appearance tabs.

Each pane has a **pause/resume** icon beside expand/restore. Pausing freezes that
pane's captured frame and history clock while capture and other panes continue.
Settings remain editable; paused time is omitted when the pane resumes. Changing
source, FFT format, or the pane's module clears the frozen capture. **Reset module
settings** restores only the selected module in that pane, preserving retained
history and leaving global settings and other panes alone.

- **Frequency spectrum:** Bars, Line, and Filled area styles with contextual bar
  gap, thickness, and opacity controls. Geometry includes 12–256 measured frequency
  bands (96 by default), peak-bin, mean-power or mean-magnitude measurements, log/linear
  frequency ranges, display gain and dB limits, frequency smoothing, classic dB/s
  decay, independent rise/fall times, instant response, and optional between-frame
  smoothing. Peak behavior includes timed or indefinite hold and independent marker
  falloff. The default peak-bin response retains the original FFT and level ballistics.
  Appearance adds palettes, heatmap contrast, and independent grid/axis-label switches.
  Capture a live spectrum as a comparison overlay; frozen panes allow a frequency,
  note, and dBFS measurement to be pinned.
- **Waveform:** One or two independently selected Left, Right, Mid, or Side lanes.
  Geometry → Layout has a Mono mix toggle that displays (L+R)/2 as one full-height
  trace and restores the previous lane configuration when disabled.
  Adjustable 10–500 ms travel spans are independent of FFT size, with full-rate
  capture and peak-preserving display reduction. Optional rising/falling threshold
  trigger aligns repeating signals from the first lane, falling back to the latest
  window when no crossing exists. Scroll mode keeps new audio at the right edge;
  Loop mode advances a write head over a static trace. Static, low/mid/high
  multi-band, and level color-map modes are available, with an optional multi-band
  peak-history overlay. Auto scale uses a common, bounded gain for both lanes;
  manual amplitude remains available. Line/Filled area styles have
  thickness/opacity controls, plus separate centerline, grid, and label switches.
  Trigger, auto scale, peak history, and Loop default off; the travel span defaults
  to 250 ms.
- **Spectrogram:** 0.1–30 seconds of visible history (8 seconds by default), newest
  at right or bottom, smooth or pixelated rendering, 64–1024 time cells and 24–96
  frequency cells. Lower frequency display resolution preserves the loudest band
  in each cell. Display detail does not increase FFT resolution or the 30 Hz history
  capture rate. Palettes, contrast, levels, grid, and labels are independently
  adjustable without clearing history. Frozen panes allow a frequency, note,
  dBFS, and time measurement to be pinned in either orientation.
- **Stereometer:** Scaled, one-to-one rotated Linear, and unrotated Lissajous
  views of the recent full-rate stereo signal. Static color, frequency-balanced
  RGB dots, and separate red/green/blue low/mid/high overlays are available.
  The side meter shows overall phase correlation alone or alongside the three
  bands, from −1 through 0 to +1. Persistence, dot size/intensity, guides,
  labels, and the Left/Right RMS balance indicator are independent per pane.
  The display-only crossovers are 200 Hz and 2 kHz and do not alter capture or
  shared FFT analysis.
- **Oscilloscope:** A short, stabilized view for examining the repeating shape
  of Left, Right, Mid, or Side. Follow pitch estimates a local 30 Hz–2 kHz
  period and supports one or multiple detected cycles; Threshold trigger aligns
  a manual timebase to a selected level and slope; Free run shows the newest
  manual window. Auto/manual amplitude, static or frequency-balanced RGB color,
  separate low/mid/high overlays, configurable afterglow, centerline, grid, and
  status labels are independent per pane. Pitch detection and band splitting
  consume only the existing full-rate sample snapshot and do not alter capture
  or shared FFT analysis.

The bottom bar toggles **Signals**, **Macros**, and **Info View**. Signals and
Macros occupy one dock at a time, leaving the visualizations visible above.
**Settings → Analysis & Meters** contains FFT size, update rate, window,
frequency-analysis channel, stereo/single-meter mode, and single-meter channel.
These meter choices do not change waveform panes or captured history.
Level bars show RMS with live and retained peak markers. Left, Right, and Mix
maxima are held independently, clipping latches visibly, and both can be reset
from Settings → Analysis & Meters or by restarting capture. Mixed levels are measured from the
summed signal, including phase cancellation. Waveform time
windows are independent of the FFT capture window. The borderless plus button at the top left toggles the component browser;
the outline icon at the top right toggles the inspector. Audio source selection is in **Settings → Audio**.

**Symphos → Settings…** (Cmd+, on macOS; File → Settings… on other desktops) opens
pane-size balancing, fullscreen (F11), and the FFT inspector with
the detailed analyzer metrics and experimental tempo estimate. Pane assignments,
sizes, module settings, and Info View visibility restore automatically at the
next launch. Capture history and paused frames are not saved.

## Linux requirements

Symphos supports Linux desktops using PipeWire. Development is focused
on Omarchy and tested on ARM64 Apple Silicon with the Asahi graphics stack.

You need:

- Rust 1.95 or newer
- PipeWire 1.0 or newer and its development headers
- Wayland and XKB development headers
- A Vulkan, OpenGL, or other `wgpu`-supported graphics driver

On Arch Linux or Omarchy, install the native dependencies with:

```sh
omarchy pkg add base-devel pipewire libxkbcommon wayland
```

Install Rust with your distribution package or the official `rustup` installer.

## Build and run on Linux

Install Rust, a C++17 compiler, CMake 3.21+, and the PipeWire/EGL development
headers before building. MilkDrop’s pinned native dependencies are vendored.

```sh
git clone https://github.com/pat-riley/symphos.git
cd symphos
cargo run --release
```

The application needs access to your desktop session's PipeWire socket and GPU
render device. Run it from a normal graphical terminal.

To build and add Symphos to the Omarchy application menu for the current user:

```sh
./scripts/install-dev.sh
```

This checks formatting, runs lint and tests, builds the locked release, and
installs the verified binary and desktop metadata under `~/.local`. Run this
command after local UI changes to update the launcher, then close and reopen
Symphos. A running instance does not update itself.

Settings → Help & About shows the app version and a source build identifier,
with a **Copy build info** button. The identifier includes uncommitted source
changes, so it distinguishes local builds even before a commit. Compare it with
`symphos --version` when reporting issues or checking what the launcher runs.

The right-hand component inspector starts open on first launch and remembers
your last visibility choice afterward. Use a panel’s eye button or **I** to open it,
**N** to toggle it, and the header X to close it. Each parameter section has a
collapsible header. Drag the inspector's left edge to resize, or double-click to
restore its compact width. Width and visibility restore with the workspace;
disclosure states and each pane’s scroll position remain independent during the session.

Remove the installation with:

```sh
./scripts/uninstall-dev.sh
```

## Build and run on macOS

The initial Mac backend visualizes system playback on macOS 14.2 or newer,
without a virtual audio driver. Apple Silicon has been tested locally; Intel,
additional input devices, and public distribution are still pending validation.
Install Rust 1.95 or newer, Xcode command line tools, and CMake (`brew install cmake`), then run:

```sh
./scripts/build-macos.sh
open target/macos/Symphos.app
```

Allow system audio recording when macOS requests it. If capture needs to be
restarted, use **Settings → Audio → Retry capture**. Microphone/interface input
selection and DAW plugins are not part of this first Mac milestone. The build
is locally ad-hoc signed; public downloads will require release signing and
notarization. See [Mac setup and validation](macos-development.md).

## Signals and visualizers

### Getting motion from music

Select an input in **Settings → Audio**. New artistic sketches listen immediately.
Under **Driven by**, the inspector offers six response modes.

- **Punch** follows musical changes and emphasizes sudden attacks.
- **Balanced** gives gentler motion across different source levels.
- **Bass driven** follows deep bass and low-frequency impacts.
- **Groove** follows rhythmic bass accents and changing spectral activity.
- **Ambient** creates slower swells from musical energy.
- **Direct** follows the original input level.

New visualizers use automatic sensitivity, which level-matches quiet and loud
sources without altering the capture. Disable Auto sensitivity for manual gain.
Legacy panes retain their saved response and calibration; selecting a different
response activates the updated behavior.

Response changes only the selected sketch. The five analysis instruments keep
their measurement scales. Signals, macro sources and recorded audio keep their
original levels. Each scene saves the response with its pane and input routing.

Try **Filament → Silk currents** for pleated strands, with **Glass beads** under
Appearance. Try **Flux** for a braided knot. Lower **Orbit magnetism** to let the
particles spread into a cloud. **Reset pane settings** restores the new starting
look and response for an existing sketch, replacing its current adjustments.

### Signals and portable projects

Open **Signals** to route audio and create modulation channels. The permanent
system-audio strip shows the main spectrum and levels. Right-click inside the dock
to create audio sources, audio responses, LFOs or MIDI inputs. Select an audio
source's capture to use system audio or a connected macOS audio interface's
individual mono input or stereo pair. Use its routing menu to feed visualizers,
and choose a response to filter the audio or create a macro modulation signal.
Click a colored channel header to open its inspector. To keep the final image
visible alongside sources, drag the Master strip from Mixer to a canvas edge
or drop it onto an existing pane. Signals, Macros, Mixer, and Export share one dock height.
Drag its top edge to resize it. Pull below its minimum height to close it.
Reopening any tab restores the last height you set. Clicking a channel
shows its right inspector; clicking a visual pane returns to component settings.
The top-left plus button opens the component browser. Click an instrument or
visualizer to add it, or drag one into the workspace. Drag the browser’s right edge
to resize it; double-click that edge to restore its compact width. The width is
remembered locally across restarts. FFT size, analysis
rate and mono/stereo meters live in **Settings → Analysis & Meters**. **File → Save Project** saves signals,
mappings, layouts and component settings for every scene together. The scene
selector remains in the top bar, and switching retains edits. Use **Duplicate** to
copy a setup, or **New scene** to start fresh. **Library**
opens a full-screen manager: select cards without changing the playing scene,
then use **Load scene** or double-click to recall one and close Library. Switch
between thumbnail grid and compact list views; the choice is remembered locally.
Right-click an item or use **More** for rename, duplicate, delete and ordering
commands. New and duplicated cards stay unloaded
until you choose them. Drag cards (with search cleared), or use Move earlier / later,
to change order. The toolbar Save icon opens a naming dialog for a reusable scene
preset. Loading one adds a scene to the project and keeps existing scenes intact.
Scene presets include all channels, mappings, macros, components, and analysis
settings; MIDI port preferences and GUI preferences stay local. Thumbnails capture the
active workspace when opening Library or saving; **Refresh preview** updates the
active scene. Older scenes show a placeholder until captured. The Scene presets
section also links to the existing visual/component preset collection.
File → New Project starts a fresh scene collection; older projects become one
initial scene. GUI and hardware preferences stay local. On macOS, **Settings → MIDI** enables
hardware and virtual MIDI inputs. MIDI signal channels support Learn, CC, note
velocity/gates, pitch bend, and aftertouch; DAW tracks can send to **Symphos Input**.
OSC, direct Ableton integration, and file inputs remain planned.
See [the Signals guide](signal-sources.md#midi-inputs-macos).

### 3D Sphere

Add **3D Sphere** from the component library, or choose the **Spherical spectrum**
view preset. It wraps the same processed FFT history as 3D Waterfall onto a closed
sphere: frequency runs around the circumference, history flows from north to
south, and level pushes the surface outward. A mirrored frequency wrap closes
the seam; pole taper keeps both poles smooth. Reverse flow changes the direction.

The inspector includes shared frequency range, logarithmic/linear spacing, gain,
smoothing, decay, and dB limits, plus radius, displacement, three-axis stretch,
twist, longitude offset, spectrum repeats, history duration, and mesh resolution.
Choose wireframe, surface, rings, meridians, points, or radial spikes. Color by
frequency, level, or history with the shared palettes; adjust brightness, contrast,
opacity, rear visibility, and the resting grid independently.

Drag to orbit, Shift/right-drag to pan, scroll to zoom, and double-click to reset.
The Camera tab adds roll, axis views, and reversible auto-orbit. Numeric parameter
labels can be dragged onto the twelve empty macro slots, including scientific
processing controls. Project and view presets preserve settings and macro banks;
older projects gain a default Sphere bank without altering existing components.

Sphere’s **Geometry → Surface motion** picker also offers **Pole ripples**. Audio
energy and rising hits launch circular crests and troughs that travel from the top
pole toward the bottom pole. Adjust Travel speed, Ripple rate Hz, Damping, and
Hit emphasis; Displacement controls their depth. Reverse history flow starts
from the opposite pole. **Launch ripple** sends a manual wave, including in
silence. The numeric ripple controls can be assigned to macros.

Sphere rotation uses a free trackball: drag near the center to tilt, or around
the silhouette to roll. The pivot follows the sphere when panned, and rotation
remains free at the poles. The orientation gizmo reflects roll as well as yaw
and elevation. Shift/right-drag still pans; double-click restores the camera.


### 3D Cylinder

Add **3D Cylinder** from the component library or use the **Cylindrical spectrum**
view preset. Frequency wraps around the circumference, history travels down the
height, and audio level displaces the radius. **Geometry → Surface motion → Axial
ripples** sends audio-driven rings down the cylinder instead. Reverse flow starts
from the bottom; Launch ripple sends a manual wave even in silence.

Cylinder shares Sphere's frequency range and response processing, six rendering
styles, palettes, lighting, history resolution, twist, repeats, ripple settings,
free trackball rotation, pan/zoom, view presets, and auto-orbit. Its shape controls
add independent height, top/bottom radius multipliers, displacement falloff near
the rims, and optional end caps. Surface and wireframe caps follow the displaced
rims, so the cylinder can become a tapered column or an open tube. In Geometry,
uncheck **Show end caps** to remove the end faces and radial grid lines. Set
**Top radius ×** or **Bottom radius ×** to zero to taper that end to a true point;
audio displacement fades with the taper so the point stays closed.

Numeric inspector labels can be dragged onto its twelve initially empty macro
slots. Projects and presets preserve Cylinder settings and macro assignments;
older projects keep their existing components and receive a blank Cylinder bank.
No signal channels are created when adding or switching to Cylinder.

### 3D Rings

Add **3D Rings** from the component library or choose **Orbital waveforms** in the
view presets. Live time-domain audio bends closed lines into moving orbital
rings. Choose tilted orbital planes, concentric rings, or a vertical stack, with
one to twelve rings, adjustable spacing, inclination, spread, and ellipticity.

The waveform controls share Waveform's Left, Right, Mid, Side, and crossing
trigger behavior. Alternate stereo rings keep Left and Right aligned. Adjust the
capture window, repeats, seam blend, input gain, radial and sideways movement,
and temporal or line smoothing. Auto scale is optional; disabling it preserves
relative input amplitude. Orbit speed and trace spin set independent movement,
with optional alternating directions.

Appearance includes palettes, color by ring/amplitude/position, line width, glow,
audio-driven brightness, opacity, rear visibility, and resting orbit guides.
Free trackball rotation, roll, pan, zoom, and axis views work like the other 3D
primitives. Numeric controls can be dragged onto twelve initially empty macro
slots. Project and view presets save settings and assignments; adding Rings does
not create signal channels or alter existing components.

### 3D Resonance

Add **3D Resonance** for layered, petal-shaped wavefronts inspired by radiation
and merging-black-hole artwork. Start with **Radiation petals**, **Solar waves**,
or **Bloom** in Geometry. Adjust one to sixteen layers, one to eight petals,
spacing, depth, flattening, waist, sharpness, twist, and shell opening. This is
an artistic primitive rather than a physical simulation.

Flow controls layer expansion and recycling, with independent spin, traveling
ripples, phase spread, and optional alternating rotation. Audio can expand the
shells, displace their surfaces, and brighten them; frequency range, input gain,
and response smoothing control the reaction. Membranes, wireframe, contours,
and points share palettes and layer/petal/energy/position coloring, transparency,
rim light, and optional wire overlays. Detail is bounded to keep geometry costs
predictable as layers increase.

Free trackball rotation, roll, pan, zoom, and axis views match the other 3D
components. Numeric controls support scene macro assignment. Projects and
presets save the configuration; the **Resonance petals** view preset provides
another starting point. Existing projects gain default Resonance settings
without changing their components, macros, or signal channels.


### Magnosphere visualizer

Add **Magnosphere** for a compact cluster of elastic, colliding orbs that grow
with incoming audio and release GPU particle trails. A center spring pulls the
balls together while size changes and audio impulses push them apart. Each orb
responds to its own bass-to-treble territory. Surface fields start enabled;
reference grids, XYZ axes and the axis navigator start hidden.

In **Geometry → Orbs · Arrangement & motion**, choose **Gravity cluster** or
**Geometric orbit** to restore prescribed orbital paths. **Orbs · Cluster physics**
controls center spring, damping, bounce, audio impulse and particle release.
**Appearance → Particles · Color** uses the shared palette/gradient picker,
with saved swatches, 2–8 color stops, cyclic blending and stop opacity. Particle
heads, world-space trails and orbs set to **Match particles** share that gradient.

New panes use **Particles · Flow & motion → Center gravity**: particles return
elastically toward the middle, then bounce off the fields. The chosen particle
count remains a persistent population, without timed respawning at the outer edge. **Particles · Center gravity**
controls the particle spring and return damping separately from the orb bodies.
Choose **Orbital flow** for the circulating flock; its attraction, orbital force,
flocking and particle release controls are inactive in Center gravity mode.

**Orbs · Surface field → Hard field · bounce** blocks the complete shell out to
**Field reach**, even at zero repulsion. **Field bounce** sets restitution and
**Expansion boost** adds launch energy when audio grows the orbs. **Solid surface · slide**
blocks only the orb plus clearance; **Soft field** permits passage. Existing saved
panes retain their prior particle motion and surface behavior until changed.

The inspector exposes 120 continuous parameters that can be dragged
onto scene macros and connected to Signals. Audio force/light provide optional
main-audio response; turn those down to use only manual controls and signal mappings.

Start with **Balanced (32,768 particles)**; the Particles inspector also offers
16,384, 65,536 and 131,072. Quality and appearance are saved per component. The
**60 FPS display target** is a local preference under **Settings → Display & Layout**,
independent of analysis rate and project contents. Drag the canvas to rotate,
Shift/right-drag to pan, and scroll to zoom. **Camera** adds orthographic/perspective
views, XYZ grids, axis presets and auto-orbit. **Particles → Paths & trails** traces recent world-space
trajectories for a configurable subset of particles. Choose **Arrow** in Particles
to show travel direction; **Particles → Flow & motion** provides neighborhood, turning, drag,
minimum-speed, drift and confinement controls. Hover a control with Info View open
for practical guidance, defaults and related controls.

For the richer orb treatments, open **Rendering → Starting looks** and choose **Lensing swarm** or
**Solar ribbons**. These starting looks combine dark cores or radiant surfaces,
asymmetric rims, lens warping, fine irregular corona rays and surface-following flow.
**Orbs → Corona & rays** exposes the atmosphere controls. **Signal Response** groups
audio-reactive motion, lighting, size and transient flares; map a
Signal to **Burst drive** for direct control. **Core occlusion** hides particles
and paths behind an orb while retaining foreground motion. Lens distortion is a
stylized screen effect, separate from the actual particle forces in **Orbs → Surface field**.

The new [GPU visualizer library](gpu-visualizers.md) is independent of the UI
and capture engine. It provides the foundation for additional bespoke GPU sketches.
MilkDrop uses the separate compatibility engine below; Cinder integration remains
outside the current implementation.

### MilkDrop-compatible visualizer

**Component browser → MilkDrop** imports and edits `.milk` presets using a pinned native
projectM engine. Use inspector adjustments with scene macros and Signals, browse
favorites, blend between presets, and save preset source/textures with projects.
See [MilkDrop integration](milkdrop.md) for controls, compatibility limits,
build dependencies and GPU validation. Builds now require CMake 3.21+ and a C++
compiler; Linux additionally requires EGL development libraries.

The bundled projectM library has its own LGPL license. See
[third-party notices](../THIRD_PARTY_NOTICES.md), including source/relinking requirements.

### Signal input routing (experimental)

Open **Settings → Controller** for the live gamepad diagram and assignments.
MIDI inputs are in **Settings → MIDI**. On macOS connect a PlayStation controller by USB or pair
it in **System Settings → Bluetooth**. Select a visualizer pane. The left stick
orbits its camera and the right stick pans. The diagram shows both stick
positions, button presses, and trigger pressure. To override an input,
right-click a numeric inspector parameter and choose **Assign gamepad control**.
Bindings save with that pane in the project. Closing Settings keeps controls active.

Use **Signals** to create LFOs, MIDI sources and audio responses such as
Bass Hits, Percussive Attacks, Beat Phase, Loudness and Stereo Balance. You can
create and connect LFOs, MIDI sources and detector presets from a macro’s source
menu. Click a modulation channel to edit it and expand
**Advanced · Insert chain** for individual processors. Assign the audio feed
for each pane in **Signals**. See [Signals and routing](signal-sources.md).

### Particle Waves

Add **Particle Waves** for layered spectrum-driven ribbons, rings, spirals and
tunnels of luminous GPU particles. Configure up to eight layers, audio-driven
drift and spring return, palettes, glow and depth of field. Drag to rotate freely
or enable auto-rotation. Numeric controls support scene macros, Signals and MIDI;
recording uses the requested output resolution. See the [controls and rendering
notes](particle-waves.md).

### Spectrum Tunnel

Open **+ → 3D Visualizations → Spectrum Tunnel**. In **Geometry**, switch
**Spectrum placement** between Surround, Overhead, Side walls and Double helix.
Use **Geometry → Spectrum motion** to choose how sound travels.

- **Wrapped spectrum** mixes the live input into each passing gate. This is
  the default for new tunnels and projects saved before this option existed.
- **Axial ripples** shows the live spectrum at the far end. Each wave carries
  that sound toward you. **Travel time (s)** controls how quickly it arrives.
  Lower **Band detail** for smooth rings colored by the sound's frequency
  balance, or raise it to see each frequency bar travel down the tunnel.

Bass drives forward speed. Set **Flow & Motion → Flight speed** to zero to
hold the camera while the ripples keep coming. Use **Camera → Straight flight**
to remove the gentle bend. Drag to look around and double-click to face forward.

### Holographic Knot

Open **+ → Surfaces & Patterns → Holographic Knot**. Try **Geometry → View →
Field + sections** for a volume and two synchronized cross-sections. Equator
cuts across Z and Meridian across Y. **Slice position** moves the cut through
the field. The sections stay in object coordinates when you orbit the volume.

Switch **Form** between Trefoil, Chladni lattice, Vortex rose, Twin nuclei,
Honeycomb and Orbital shell. Wave number controls the spacing of interference
patterns. Torsion winds them through depth and Phase speed animates them.
The two sides of the Iridescence gradient distinguish positive and negative
wave amplitudes. This is an artistic interference model.

### Cymatics

The Cymatics component adds incoming-audio Chladni sand, shaded wave surfaces, nodal patterns, and artistic interference on rotatable square, rectangular, or circular plates. Its inspector exposes plate physics, GPU grains, color/material controls, audio response, and camera navigation; numeric controls support scene macros and Signals. Sand transport is approximate, with natural settling by default. It follows the global display FPS preference and never generates sound. See [the model, controls, and validation notes](cymatics.md).

**Spectral Bloom** turns measured spectrum columns into cascading luminous strands
and particle clouds, with configurable image feedback, layer palettes and a full
3D camera. See [Spectral Bloom](spectral-bloom.md) for controls and behavior.

Signal channels are **Audio**, **LFO** and **MIDI**, with ordered, type-aware
inserts for detection and shaping. Audio channels retain a separate waveform /
spectrum feed while detector inserts produce curves for macro modulation. See
[signal inserts](signal-inserts.md) for the main-audio plus bass-brightness workflow.

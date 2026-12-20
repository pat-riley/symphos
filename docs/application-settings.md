# Application Settings

Open Settings with the gear in the main navigation, from the application menu,
or **Cmd+,** on macOS / **Ctrl+,** on
Linux. The Preferences submenu opens a specific settings category directly.
Drag the Settings title bar to move the window; its position is constrained to
the app viewport. Close with the X, Escape, or a click outside. Settings blocks
workspace interactions while open, but capture and visualization continue.
Escape first dismisses an open dropdown, then Settings; a fullscreen pane stays
fullscreen until a subsequent Escape.

Changes apply immediately. Categories and window position are remembered while
the app is running. Theme and zoom preferences are checkpointed with the last
workspace and restored on launch, including development rebuilds. The window
itself starts closed.

| Category | Controls |
| --- | --- |
| Display & Layout | Global display target up to 120 FPS, optional macOS keep-awake during playback, performance diagnostics, interface zoom (60–200%), default zoom, application fullscreen, panel gaps, component inspector, Info View, balance pane sizes |
| Theme & Colors | Theme chooser and color preview, per-sketch colors and starting palette override |
| Audio | Capture source, connection status, format, signal level, retry capture, platform capture guidance |
| Controller | Gamepad selection, live diagram and bindings for the selected sketch |
| MIDI | Hardware/virtual inputs, held-value reset, direct controller mappings for the current scene |
| Analysis & Meters | FFT size/window/channel, update rate, meter layout/channel, reset peak and clip hold, dropped samples, FFT diagnostics |
| Help & About | Keyboard shortcuts, issue log, version/build, platform, current theme |

## App themes

**Live dark** is the default for new workspaces. Saved theme preferences are restored on launch. **Automatic**, **Symphos Dark**, **Studio charcoal**, **Graphite**,
**Midnight**, **Plum**, and **Ember** are available. Studio charcoal draws on
Resolve's cool charcoal workspace and restrained blue highlights; Live dark uses
Ableton-inspired flat gray surfaces and amber controls. Each skin sets the GUI's
surfaces, navigation, text, control accents, selection colors, dialogs, and
performance bar. These are dark skins. The operating system controls the native
window title bar.

GUI skins do not recolor visualizations or change their chosen palettes, camera,
parameters, capture history, or frozen state. Visual backdrops and default signal
colors continue to use the automatic platform/development palette. Choosing a
component gradient or swatch is a separate action in its Appearance tab.
**Edit colors** opens that tab; see the
[component color library](component-colors.md).

Automatic preserves existing platform behavior: Omarchy's active palette on
Linux, the default Symphos palette on Mac, and `target/dev/theme.json` for the
supervised development build. Automatic continues to refresh; explicit skins
remain selected even if the platform/development palette changes.

App appearance belongs to workspace preferences, independently of layout,
full-view, and component presets. Loading a visualization preset does not change
the app skin or interface zoom. Workspaces without a saved theme use Live dark
and their previous default scale.

## Analysis and audio

Changing FFT size, window, or analysis channel clears capture histories and resets
module analysis state, preserving the existing interpretation rules. Changing the
analysis update rate, meter layout/channel, theme, or zoom does not clear histories.
Retry capture starts a new capture epoch. Audio source selection lives in Settings.

FFT size, update rate, and mono/stereo controls live in Settings. The right-hand
component inspector handles each component's visual and audio mapping parameters;
Settings handles shared application preferences. See [MIDI Learn and signal
processing](workflow-foundations.md) and [live recording](live-recording.md).

## Unattended playback

Under **Display & Layout → Unattended playback**, enable **Keep display and
computer awake during playback** on macOS. This is off by default and saved
locally; scenes and presets do not change it. It prevents automatic idle sleep
while a pane is running or a recording is active. Pausing every pane releases
it unless recording is still active. Disabling the setting, quitting, or a
process exit releases the assertions. It does not override closing a laptop
lid, explicit Sleep, low-battery sleep, or screen-lock policy. The status below
the checkbox reports whether protection is active or unavailable. Other platforms
currently show the option disabled.

**Open performance diagnostics** shows rolling frame percentiles plus session-wide
slow-frame and worst-frame counts. **Capture session diagnostics** writes one CSV
sample per second with rolling median/p95/p99, UI CPU work, cumulative slow frames,
capture epoch and dropped samples, pane/signal counts, minimized state and process
memory (resident and macOS physical footprint). The CSV path is shown in the window.
Closing the window keeps capture running; **Stop diagnostic capture** flushes it.
The writer uses a bounded queue, skips samples if storage is slow, never overwrites
an existing file, and stops at 10 MB. No audio, images or media contents are recorded.
Frame intervals include scheduling and UI activity; they are not audio latency or
GPU execution measurements. Memory growth alone does not prove a leak.

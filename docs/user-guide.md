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
  behavior, and a compact component library. First launch opens a welcome page
  with audio setup and starter scenes. Later launches restore the last workspace.
- **File → New Project, Open Project, Open Recent, Save Project, Save Project As**
  manage the complete project. Open Recent lists recently used projects by name,
  and includes **Browse Projects** (Cmd/Ctrl+Shift+P) and Clear Recent Projects.
  Browse Projects offers a searchable thumbnail gallery. New Project from
  Template opens the starter scene picker, including the analyzer workspace.
  Connect system audio or choose an input on the welcome page and play audio to
  verify the live level meter. If capture is blocked, open Audio permissions
  and retry. Opening another project or starting a template prompts to save
  unsaved edits. Saved projects keep one previous valid revision; use File →
  Recover Previous Save to open that revision as an unsaved recovery copy.
- Select a pane and open the [Browser](library.md). The Save icon saves that
  instrument. **Session** in the bottom bar opens a performance grid with
  one-click launches and drag reordering. **File → Save Project** keeps the entire scene collection.
- The grid, waveform and fader icons beside Master toggle **Scenes**, **Inputs** and **Mixer** independently. Hiding the grid gives space back to the canvas. Drag the Session divider up to expand the horizontal opacity sliders into vertical faders. **Master → ••• → Mixer previews** turns on live monitors separately.
- **M** mutes a track in Master. **S** isolates one or more tracks. The eye in a header shows or hides its pane. Mute and Solo leave the pane and audio input running.
- The launcher starts with eight rows and grows as you fill the last row. Use **+ Add row** below Master to leave space between clips. Each column belongs to one visualizer pane. New clips use the track color and a row name such as **Scene 2**. Named presets keep their names. Drop a Browser visualizer or preset into the space to the right of the tracks to add a new pane. Two copies have independent macros and separate mixer channels.
- Drag a track header left or right and release at the thin insertion line. **Scenes** and **Mixer** share the same order, including the layer order in the Master mix. Clips stay in their rows and the pane layout stays in place.
- Select a clip, track header or Master row and press Cmd/Ctrl+R or F2 to edit its name inline. Enter or a click outside saves the name. Escape cancels.
- Drop a preset into its instrument’s column to save a variation. Dropping a different instrument there replaces the whole track’s clips. Cmd/Ctrl+Z restores the previous track. Drag a pane’s six-dot grip to a row to capture its current settings in its own column.
- Click a clip, drag it to the canvas, or press Enter or Space to recall its settings, colors and macros. The playing clip remembers edits, including camera position, when you switch clips or save the project. A green play triangle marks the running clip. Click it to launch again. Pause is available on the pane header. Its audio routing, mixer settings and MIDI bindings stay in place.
- Click anywhere on a row in **Master** to launch the whole row at once. Each empty slot clears its track, so an empty row clears the entire mix. Click individual clips to mix rows again, or click an empty slot to clear just that track. Drag the **Master** header onto a canvas edge to monitor the mix. Close all the instrument panes and Master fills the canvas. Reopen a track to restore the split.
- Right-click any **Master** row, even an empty one, to **Rename** it or choose a **Scene color** without launching it. You can also start a rename from Properties. Clear the name to show just the number. Choose **Automatic** to restore the default color. Names and colors stay with their row when clips move.
- Selecting a clip updates the inspector without opening it. Open the inspector to rename the clip, choose a color, update its thumbnail, add notes or set an incoming transition. Each clip keeps its own transition, even when launching a whole row.
- Open the **…** menu on Master or right-click the grid to choose **Text** (default), **Thumbnails** or **Live preview**. Live preview animates up to five visible clips at reduced resolution. Hover to prioritize one.
- Use arrows to browse, Cmd/Ctrl-click to toggle individual clips, Shift-click or Shift+arrows to select a range, and Cmd/Ctrl+A to select all. Selecting a group leaves playback running. Right-click to change the group’s color or edit it.
- Delete or Backspace clears selected slots immediately. Select a track header first to remove that track, its clips and its linked pane. Other clips stay in place. Undo restores the group in one step.
- In **Master**, Shift-click or use Shift+↑/↓ to select a range. Cmd/Ctrl-click toggles individual rows. Cmd/Ctrl+A selects every row, including empty ones. These gestures leave playback alone.
- Drag a row in **Master** to the insertion line. Hold Option (Alt) on release to copy. Selected rows travel together in top-to-bottom order, including names, colors and empty slots. The current mix keeps playing. Hover near the top or bottom to scroll, or press Escape to cancel.
- With a **Master** row selected, press Delete or Backspace to remove the whole row. To delete it without launching it, right-click the row and choose **Delete row**. Lower rows move up with their clips, names and colors. Cmd/Ctrl+Z restores the row in one step.
- **Duplicate and launch** with Cmd/Ctrl+D on a Master row. The copy appears directly below with independent clips, camera settings, macros, colors, transitions and the same empty slots. Later rows move down. Adjust the playing copy immediately or press Cmd/Ctrl+R to rename it. With several rows selected, copies go below the last selected row and the focused row’s copy plays. If the full selection would exceed 64 rows, nothing is inserted.
- Use ↑ and ↓ to select a Master row without launching it, or Page Up and Page Down to jump eight rows. Enter or Space launches the focused row. Cmd/Ctrl+↑ or ↓ moves selected rows one step, preserving gaps. Cmd/Ctrl+X or C cuts or copies the selected rows. Cmd/Ctrl+V inserts it below the selection and keeps the current mix playing. Clips follow their original instruments if you reorder tracks before pasting.
- From a Master row or a clip slot, Cmd/Ctrl+I inserts a blank row below. Cmd/Ctrl+Shift+I captures the clips currently playing across tracks into a new row below and launches it. Use this to save a combination you built by launching individual clips.
- Drag vertically or use Cmd/Ctrl+Up or Down to move or swap clips. Use Cmd/Ctrl+D to duplicate, or Cmd/Ctrl+X/C/V to cut, copy and paste. Option-drag (Alt-drag) to copy to a specific slot. Duplicating one clip launches the copy so you can edit it immediately. Click an empty slot or press Space on it to clear just that track from the canvas and output. Launch a clip to bring it back. To select a paste destination without affecting playback, use the arrow keys. Press Enter or choose **Capture track** from its context menu to save the current variation there.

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
  on macOS at a 30, 60 or 120 FPS target. Use [Mixer](output-performance.md#build-a-composition)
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
  four membrane forms, traveling ripples, surface sparks and an orbitable camera
- [Veroni cellular visualizer](workspace-layouts.md#veroni-visualizer) with
  flowing points, adjustable inertia, light trails and Voronoi cells
- [Cymatics 2](#cymatics-2) with six presets and up to 262,144 GPU grains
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

## Launch timing and transitions

The top-left clock starts at 120 BPM in 4/4. **Now** is the default and launches immediately. Pick **1 bar** to cue clips for the next downbeat. An amber clock marks queued slots. **Cancel cue** or Escape clears the queue. Pausing the internal clock holds pending cues while the visualizers keep running. Click the bar, beat and sixteenth counter to return to bar one and clear the queue. Tap quarter notes or drag the BPM value to set tempo.

- **Sync** lets you select an enabled MIDI Clock input on macOS. Enable the source in Settings → MIDI, or send MIDI Clock from your DAW to **Symphos Input**. Start resets to beat one, Stop holds position, and Continue resumes. If clock pulses disappear, quantized launches wait. The source and global timing are session controls.
- In **Session → Scenes**, use the arrow keys to select a destination clip without launching it. Open Properties with Cmd/Ctrl+P. **Launch → Timing** overrides the global grid for that clip. **Master** always cues every track at the same global boundary, including blanks. A later manual launch replaces only that track’s cue.
- Under **Transition**, choose **Cut**, **Crossfade** from the last rendered frame, or **Animate** between settings of the same instrument. Animate moves the camera and continuous controls together by default. Choose Camera or Parameters for just one group. Set easing and duration in seconds or beats. Beat durations use the tempo at launch. Menus, toggles and discrete values switch at launch. MilkDrop and external instruments support cut and crossfade.
- Select a Master row or several clips to assign one incoming transition to all selected clips. A mixed selection keeps each clip’s transition until you choose a mode. Clip timing and transitions are saved in the project.

## MIDI Map Mode

1. On macOS, open **Settings → MIDI**. Turn on **Remote** for your controller. **Sync** accepts MIDI Clock and **Signals** feeds modulation. Enable each role independently. For a DAW, send to **Symphos Input**.
2. Press **Cmd+M** or click **MIDI** in the transport. Select a blue control and move an absolute knob or fader, or press a note pad. The badge shows the channel and message. Select a mapping and press Delete to remove it. Press **Cmd+M** again or Escape to perform.
3. Map individual clip slots, Master rows or track headers. A blank pad clears its track. Master uses the global launch grid and clears empty slots in the row. Pads follow grid positions when clips move. Mixer and instrument mappings follow the instrument.
4. For an eight-by-eight note grid, choose **8×8** in Map Mode. Pick the corner that sends the lowest note and the distance between rows (8 or 10 notes), then press that corner pad. Notes must increase from left to right. This replaces the first eight rows and tracks of pad mappings and reassigns any matching trigger notes. Use Undo to restore them. Map **‹ 8** and **8 ›** to page the first eight rows of pads and Master buttons through longer sets. Map irregular grids one pad at a time.
5. In **Settings → MIDI**, adjust ranges or reverse a direct parameter, mixer, signal or tempo binding. **Pickup** waits for an absolute CC to reach the current value. **Pad LED output** is optional. Choose only a compatible controller output that does not echo back to the input. Symphos sends note velocities 0 for empty, 45 for loaded, 13 for queued and 21 for playing. Device colors vary.

Assignments are saved in the project. MIDI input roles, pickup and output ports stay on this Mac. Cmd+Shift+M still opens Macros. You can minimize the window from the Window menu.

## Follow Actions

Select a clip or Master row and open Properties with **Cmd+P**. Enable **Follow Actions**, set bars and beats, then choose actions A and B and their odds. Launch the clip or row to start the timer. For example, set A to Next at 75% and B to Repeat to vary a four-bar loop. Relaunch after changing a rule.

- The countdown starts when the clip plays, including after a quantized launch. Changing tempo changes the remaining time in seconds. Pausing the clock holds the countdown.
- **Next**, **Previous**, **First** and **Last** use occupied slots in the track. Next and Previous wrap around. **Random** can repeat the current slot. **Other** excludes it. **Jump** uses the displayed row number and can clear a track by targeting an empty slot.
- **Hold** leaves the visual playing and ends the chain. **Stop** clears the track or whole row. **Repeat** launches the same clip or row again.
- A Master follow rule takes priority over individual clips launched in that row. Without one, each launched clip runs its own rule. A manual cue takes over its track and cancels a pending Master follow. Rearranging the grid clears pending actions.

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
  current scene or deletes it immediately.
- **Playback** pauses one/all components, clears captured history, and resets
  peak/clip hold. **View** toggles the Browser (Cmd+B), Properties (Cmd+P),
  Macros (Cmd+Shift+M), Signals (Cmd+Shift+B), and Info View; balances pane sizes;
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

Open the [Browser](library.md) at the top left. Double-click a row to add beside the selected
pane, or drag to an edge to split and to the center to replace. Drag any divider
to resize its neighboring sections; double-click a divider to equalize that split.
Close a pane with its header X and its neighbor fills the space. The track stays
in Scenes and Mixer. Click its track header to reopen the pane without restarting
the clip, or launch a clip to reopen it with that variation. Drag a pane's
dotted header grip to move it, or onto another pane's center to swap them.
See [workspace layouts and presets](workspace-layouts.md) for preset behavior.

Right-click a pane and choose **Inspect** to open its inspector on the right.
Parameters are grouped into tabs and collapsible sections. The fullscreen icon
in the pane header fills the app window with that visualization and hides its
header. Escape returns to the workspace. F11 toggles native application fullscreen.

A new **3D Waterfall** starts with 144 time slices, light frequency smoothing
and the surface mesh overlay hidden. **Appearance → Smooth surface** interpolates
the 96 measured bands into 191 points per row and blends adjacent captures in
time. This adds display detail without changing the FFT. Existing projects keep
their saved detail. To update an older pane, enable **Smooth surface** and set
**Geometry → Time & detail → Time slices** to 144.

Under **Geometry → Crests**, try **Height curve** to lift quieter ridges,
**Trail falloff** to flatten older rows, and **Peak lean** to tilt the crests
toward bass or treble. **Frequency tint** moves the palette from level to
frequency when using a gradient. All four controls start at zero.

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
  falloff. New panes use **Smooth** with a 42 ms rise and 210 ms fall. Choose
  **Fast** for a tighter response or **Classic** for the original peak and decay.
  These controls leave the source FFT and the peak-bin measurement unchanged.
  Try **Appearance → Look → Prism** for tapered bars with a fading base and
  a bright tip. All three controls are adjustable on solid bars.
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
  at right or bottom, smooth or pixelated rendering, 64–1024 time cells and 24–256
  frequency cells. **Geometry → Layout & detail** offers Standard (240 × 96),
  High (480 × 192) and Ultra (1024 × 256). Higher detail samples the retained
  FFT bins again, including when paused. Lower frequency display resolution preserves the loudest band
  in each cell. Display detail does not increase FFT resolution or the 30 Hz history
  capture rate. Palettes, contrast, levels, grid, and labels are independently
  adjustable without clearing history. Frozen panes allow a frequency, note,
  dBFS, and time measurement to be pinned in either orientation.
- **Stereometer:** Scaled, one-to-one rotated Linear, and unrotated Lissajous
  views of the recent full-rate stereo signal. Static color, frequency-balanced
  RGB dots, and separate red/green/blue low/mid/high overlays are available.
  Turn on **Correlation meter** to show the optional sidebar. It shows overall phase correlation alone or alongside the three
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

The bottom bar switches between **Signals**, **Session** and **Macros**.
Use **Project** in Macros to control several tracks together or **Instrument**
to edit the selected visualizer’s starter knobs. Click **Info View** for help.
**Settings → Analysis & Meters** contains FFT size, update rate, window,
frequency-analysis channel, stereo/single-meter mode, and single-meter channel.
These meter choices do not change waveform panes or captured history.
Level bars show RMS with live and retained peak markers. Left, Right, and Mix
maxima are held independently, clipping latches visibly, and both can be reset
from Settings → Analysis & Meters or by restarting capture. Mixed levels are measured from the
summed signal, including phase cancellation. Waveform time
windows are independent of the FFT capture window. The top-left sidebar icon toggles the Browser and
the split icon beside **Output** toggles the inspector. Audio source selection is in **Settings → Audio**.

**Symphos → Settings…** (Cmd+, on macOS; File → Settings… on other desktops) opens
pane-size balancing, fullscreen (F11), and the FFT inspector with
the detailed analyzer metrics and experimental tempo estimate. Pane assignments,
sizes, module settings, and Info View visibility restore automatically at the
next launch. Capture history and paused frames are not saved.

## Browsing the Symphos library

Open the Browser with Cmd+B or Ctrl+B. Drag the vertical divider to resize
the list of locations. Double-click the divider to reset it.

**Places → Projects** lists projects in the library’s Projects folder and
available recent projects saved elsewhere. Search by name, then double-click
a result or press Enter. Use **Open…** for another folder and **Refresh** after
copying files into the library. On macOS, **Show Library** opens the shared
folder in Finder. **User Library** shows imported media, and **Current Project**
shows the assets used in the open project. Portable saves keep their own media.

In Properties, **Open in Signals** selects the driving audio channel.
**Auto sensitivity** applies across the selected visualizer’s tabs.
Use **Fine-tune response…** for manual gain and timing.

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
or drop it onto an existing pane. Session, Signals, and Macros share one dock height.
Click the red circle by Play/Pause to record and the red square to stop.
Open **Export settings** beside it for recording options. The monitor icon at
the far right opens **External display**. Both leave the dock in place.
Drag its top edge to resize it. Click the active tab to close the dock.
Reopening any tab restores the last height you set. Clicking a channel
shows its right inspector; clicking a visual pane returns to component settings.
The top-left plus button opens the component browser. Click an instrument or
visualizer to add it, or drag one into the workspace. Drag the browser’s right edge
to resize it; double-click that edge to restore its compact width. The width is
remembered locally across restarts. FFT size, analysis
rate and mono/stereo meters live in **Settings → Analysis & Meters**. **File → Save Project** saves signals,
mappings, layouts and component settings for every scene together. Use the **Session** tab to launch individual clips or whole rows. Capture a variation before switching to keep your edits. In the full-screen scene manager, select cards without changing the playing scene,
then use **Load scene** or double-click to recall one and close Library. Switch
between thumbnail grid and compact list views; the choice is remembered locally.
Right-click an item or use **More** for rename, duplicate, delete and ordering
commands. New and duplicated cards stay unloaded
until you choose them. Drag cards (with search cleared), or use Move earlier / later,
to change order. **Save layout preset…** opens a naming dialog for a reusable scene
preset. Loading one adds a scene to the project and keeps existing scenes intact.
Scene presets include all channels, mappings, macros, components, and analysis
settings; MIDI port preferences and GUI preferences stay local. Thumbnails capture the
active workspace when opening Library or saving; **Refresh preview** updates the
active scene. Older scenes show a placeholder until captured. Open **View → Layouts & Full Views…** to browse or save pane layouts and full views.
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

On both Sphere and Cylinder, choose **Geometry → Surface motion → Flowing
spectrogram** to paint the level of each frequency onto the surface. New sound
starts at the top by default. **History s** sets the travel time. Turn on
**Reverse history flow** to start at the bottom. **Relief** raises the loudest
bands, and **Surface grid** adds a wire overlay. Switch back to Wrapped spectrum
to restore your previous rendering style. Both modes offer **Live mix** for
immediate movement across the shape and **Trail falloff** to fade old rings.
Try **Crisp**, **Classic** or **Silk** under **History & resolution** to adjust
the rise and decay of the measured levels.

Under **Geometry → Surface motion**, choose **Pole ripples** on Sphere or
**Axial ripples** on Cylinder. Audio energy and rising hits launch circular
waves that travel from top to bottom. Adjust Travel speed, Ripple rate Hz,
Damping, Hit emphasis and Displacement to shape the wave. Both modes start
at 1.6 Hz with 200 ms of **Wave smoothing**. Lower smoothing for percussion
or raise it for gentler changes in height and color. **Reset ripple motion**
applies the new motion defaults to a saved pane while keeping its history
length, shape, palette and flow direction. Reverse history flow starts
from the opposite end. **Launch ripple** sends a manual wave, including in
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
rings. New panes start with six tilted orbits. Adjust spacing, inclination,
spread and ellipticity, or switch to concentric rings or a vertical stack.

### 3D Rings 2

Choose **3D Rings 2** from the same group or open the **Braided ribbons**
view preset. Nine strands start in a braid. In **Geometry**, use **Weave depth** to separate
the strands and **Folds** to change the number of bends per revolution.
**Band focus** blends the time-domain trace with the routed logarithmic
spectrum. At full focus each ring responds to its own range, ordered from
bass to treble. Set it to zero for the original channel waveform. **Silk
ribbons** draws translucent fabric along the moving lines.

Both versions keep independent settings and macro mappings. Projects that
already use the braid under **3D Rings** keep their saved appearance.
Resetting **3D Rings** restores its original six orbits.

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

### Lotus Flower

Start with **Silk lotus** for a slowly turning flower. Each petal follows
a slice of the selected frequency range, from bass to treble around the
flower. In **Geometry → Audio motion**, lower **Opening ms** for faster
movement or increase **Settling ms** to let the petals close gradually.
**Audio expansion** and **Attack accent** move the whole flower.

Choose **Geometry → Starting form → Echo bloom** for a petal spectrogram.
The innermost petals show the latest levels. Older levels travel outward
over the selected **History s**. Try **Night orchid** for five deeper petals
with a reversed curl. **Map spectrum** switches the mapping independently
of the form. The original layer, pole and mirrored petal modes remain available.

Drag **Petal curl**, **Spectrum movement** or **Vein light** onto a macro
to perform the shape and lighting. The flow, spin and camera controls remain
independent of the audio. Existing projects retain their saved forms.

### Caldera

Choose **Visualizers → Surfaces & Patterns → Caldera**. The default **Spectrogram**
surface wraps 96 frequency bands around a glass funnel. New sound appears at
the rim. Older sound travels inward through smaller reflections. Switch to
**Spectrum** to see the current bands across the entire surface.

- Under **Geometry**, narrow **Opening** to pull the folds together. Drag
  **Inward speed** below zero to send them outward. **Spin** rotates the
  pattern independently. **History (s)** controls how long sounds linger.
- **Symmetry** sets the number of repeating sectors. **Recursion** adds finer
  copies inside them. Try mapping **Folding**, **Twist** and **Opening** to
  macros, then turn up **Bass pull** to tighten the opening on low notes.
- Under **Geometry → Sound**, raise **Hit response** to emphasize new
  attacks. Bass tightens the opening, mids bend the folds and highs light
  the fine edges. Lower it for a smoother response to sustained sounds.
- Raise **Live rim** to bring out the current frequencies around the lip.
  **Band relief** controls their imprint across the glass. **Audio drive**
  controls the overall reaction. At zero, the motion continues on its own.
- In **Appearance**, edit the gradient, adjust **Glow** and **Dispersion**,
  or lower background alpha to reveal layers behind the glass. For a view
  straight into the opening, set **Camera → Elevation** to 90°.

### Plume

Choose **+ → Particles & Flow → Plume**. A ribbon of curved strokes rises
even in silence. Its 64 default lanes run from bass on the left to treble on
the right. Each lane recirculates the same 62 strokes. Sound lengthens and
brightens them, lifting some away from the ribbon before they drift back.

- In **Geometry**, set **Rise speed** for a steady current and **Bass surge**
  for an extra push. **Spread**, **Twist** and **Wave height** shape the folds.
- Try mapping **Lift off** and **Cohesion** to two macros. Raise the first
  and lower the second to scatter the strokes. Increase **Cohesion** to gather
  them again. **Eddies** bends their paths and **Damping** calms the rebound.
- **History mix** blends live bands with echoes traveling up the ribbon.
  **History (s)** sets the travel time. Use **Frequency Range** to isolate
  part of the spectrum.
- In **Appearance**, edit the gradient and **Paper** color. Set paper alpha
  to zero for layering. **Color shift** and **Pigment drift** move the colors.
  **Focus plane** selects the sharpest part of the ribbon. Set **Defocus**
  to zero to keep the whole current sharp.

### Floraison

Choose **+ → 3D Visualizations → Floraison**. The plant grows upward while
sound travels down. Each tier divides the selected frequency range into one
band per petal, running from low to high around the stem. A stronger band
unfolds, flexes and lights that petal. The default has five stems with eight
petals per tier.

- Start with **Geometry → Bloom**. Drag it to a macro to move between a tight
  cluster and open flowers. Map **Fan out** to spread the stems independently,
  **Curl** to turn their edges back, or **Fluidity** for a softer motion.
- **History mix** blends instant response at zero with the descending wave at
  one. **Travel time (s)** controls that wave. **Rise speed** sets the upward
  growth rate. **Breathing rate** controls the slower opening and closing cycle.
- Change **Stems**, **Tiers** and **Petals per tier** to vary density. Try
  one stem with wide petals to see the bands clearly. Reduce tiers for lighter
  rendering in a busy scene.
- In **Appearance**, edit the gradient and choose positions on it separately
  for petals, buds and filaments. Set **Color range** to zero for fixed
  pigments. The empty space shows the pane background or layers underneath.
- Drag to orbit, Shift-drag to pan, scroll to zoom and double-click to reset.

### Aurelia

Choose **+ → Surfaces & Patterns → Aurelia**. The default school has seven
glass bells. Set **Bells** to one to keep a single swimming bell in frame,
or choose up to twelve to watch a continuous upward current. Some bells
will be entering or leaving the frame at any given time.

In **Geometry → Surface**, choose **Spectrum** for 96 live frequency bands
mirrored around each bell. Switch to **Spectrogram** to watch earlier sounds
travel from the lip to the crown. **History (s)** controls the travel time.
Both modes use the same pane audio. Bass expands the bells, mids ripple
the surface and treble lights the rims and flares.

- Try **Shuffle school** to change the layout. **Seed** recalls a variation,
  and **Variation** sets how different the bells are. The seed and controls
  save with the project. The swimming cycle starts fresh on load.
- **Rise speed** controls travel. **Stroke rate** and **Contraction** change
  the swimming motion even during rests. Try mapping these to macros.
- In **Appearance**, edit the gradient, grain, inner reflections, flares and
  edge light. For a transparent overlay set **Deep blue haze** to zero.
  Turn off **Axis marks** and set **Plankton** to zero for just the glass.
- Drag to orbit, Shift-drag to pan, scroll to zoom and double-click to reset.

### Magno 2

Choose **+ → Particles & Flow → Magno 2**. Start with **Magnetic storm** for
five independently spinning cores. **Binary stars** divides the spectrum
between two poles at 350 Hz. **Polar helix** winds five poles around a vertical
axis. Choose the formation in **Geometry**.

Each core follows the audio routed to this pane in **Signals**. The five
frequency regions run from 24 Hz to 18 kHz, with splits at 115, 350, 1,300
and 4,800 Hz. Sustained tones feed the currents. A sudden rise pushes dust out
and lights the rim. Bass also expands the cluster, mids stir the field and
highs light individual grains.

- **Geometry → Sound** controls the strength of the response. Lower **Hit
  light** for gentler flashes while keeping **Hit force** high. Set **Audio
  drive** to zero for an unmodulated drifting field.
- **Geometry → Currents** controls the physics. Try mapping **Spin** to a
  macro and moving it through zero to reverse the current. **Core motion**
  and camera auto-orbit control separate movements.
- **Appearance** includes a gradient, particle size and streaks, 3D tracer
  paths, exposure, bloom, lensing and corona. **Particles** defaults to
  Balanced (262,144). Use Draft for crowded scenes. Fine and Ultra increase
  GPU time and memory. Ultra simulates two million particles. Changing the
  particle count starts a fresh flock.
- Drag to orbit, Shift-drag to pan, scroll to zoom and double-click to reset
  the view. Saving a project preserves the settings and mappings. The
  simulation starts fresh when reopened.

Magno 2 is an independent Symphos implementation inspired by Robert Hodgin’s
[Magnetosphere 2.0](https://roberthodgin.com/project/magnetosphere-2-0).
Existing Magnosphere projects keep their original renderer.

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

**Silk gates** blends the bars into continuous fabric. **Fluting** folds
the fabric into a twisting passage, with extra depth on strong notes.
Both controls work with either spectrum motion. Set both to zero for the
original straight-edged gates.

Bass drives forward speed. Set **Flow & Motion → Flight speed** to zero to
hold the camera while the ripples keep coming. Use **Camera → Straight flight**
to remove the gentle bend. Drag to look around and double-click to face forward.

### Holographic Knot

Open **+ → Surfaces & Patterns → Holographic Knot**. Try **Geometry → View →
Field + sections** for a volume and two synchronized cross-sections. Equator
cuts across Z and Meridian across Y. **Slice position** moves the cut through
the field. The sections stay in object coordinates when you orbit the volume.

New panes start with **Nautilus**, a coiled shell with alternating bands
of pressure. Try **Binary star** for two orbiting sources. **Spectral echoes**
carries recent sounds outward through the volume. **Travel time (s)** sets
the time to cross the shell and **Glass ridges** highlights its contours.
For live input alone, turn Spectral echoes down to zero.

Wave number controls the spacing of interference
patterns. Torsion winds them through depth and Phase speed animates them.
The two sides of the Iridescence gradient distinguish positive and negative
wave amplitudes. This is an artistic interference model.

### Cymatics 2

Add **Cymatics 2** from **Surfaces & Patterns**. In **Geometry**, choose
**Tidal rose** for radial petals, **Honeycomb** for a hexagonal lattice,
**Chladni glass** for a square plate, **Spiral tide** for rotating arms,
**Eclipse** for nested rings, or **Silk star** for folded interference.
A preset changes the pattern, palette and grain motion while preserving
your camera, frequency range, plate color and grain count.

- **Mode travel** bends the standing waves as the frequency balance changes.
  **Hit lift** kicks sand loose on sudden attacks. Turn up **Relief** and drag
  the plate to see the waves from the side.
- In **Particles**, increase **Node attraction** to redraw the quiet lines
  faster or lower **Damping** for longer slides. **Redistribute sand** scatters
  the grains across the plate. Changing grain count also starts a fresh bed.
- Choose 32,768 to 262,144 grains. Rendering follows the pane resolution
  up to 4,096 pixels on the longer side. Lower grain count for busy mixes.
- In **Appearance**, edit the gradient and plate color. Lower plate alpha
  to let other layers show through the sand.

The original **Cymatics** remains available for its physical plate modes.
Cymatics 2 uses artistic standing waves controlled by eight frequency ranges.

### Cymatics

The Cymatics component adds incoming-audio Chladni sand, shaded wave surfaces, nodal patterns, and artistic interference on rotatable square, rectangular, or circular plates. Its inspector exposes plate physics, GPU grains, color/material controls, audio response, and camera navigation; numeric controls support scene macros and Signals. Sand transport is approximate, with natural settling by default. It follows the global display FPS preference and never generates sound. See [the model, controls, and validation notes](cymatics.md).

**Spectral Bloom** turns measured spectrum columns into cascading luminous strands
and particle clouds, with configurable image feedback, layer palettes and a full
3D camera. See [Spectral Bloom](spectral-bloom.md) for controls and behavior.

Signal channels are **Audio**, **LFO** and **MIDI**, with ordered, type-aware
inserts for detection and shaping. Audio channels retain a separate waveform /
spectrum feed while detector inserts produce curves for macro modulation. See
[signal inserts](signal-inserts.md) for the main-audio plus bass-brightness workflow.

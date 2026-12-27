# Output and performance looks

## Monitor the mix while editing

Open **Session** and drag the Master header to an edge of the
canvas to dock the live composition. Drop it in the center of the canvas to show
Master in an existing pane. The Master strip is always pinned on the right.
Its **Dock** button toggles the independent Master monitor.
Drag the header to move the preview or the divider to resize it. Double-click
the divider to reset the split. Use the restore icon or Escape after expanding Master.

The preview stays visible when you change docks and shows the scene mix.
The editor can monitor Master while the audience window is pinned to an
individual visualizer. The preview belongs to the editor and stays out of the
saved scene, layers and audio routing. Closing it leaves output and recording running.

## Dedicated output

Click the monitor icon at the right of the top bar to open **External display**
in Properties. Choose the source and display format, then click **Open output**.
You can also open the window from Master properties or choose **View → Output Window** (**Cmd+Shift+O** on
macOS, Ctrl+Shift+O on other desktops). This creates a separate native window.
Move the window to the intended display. Press **F** to enter fullscreen and
**Esc** to return to a window. Closing output leaves the editor and any active
recording running.

On macOS, leave the editor on the Mac and move **Symphos Output** to an
extended display before pressing **F** or clicking the green button. Symphos
uses a stationary borderless window across Spaces on that display to keep the
picture in place during Mission Control. Only the separate audience window
is raised above the Dock. **Esc** restores the previous window and its level.
AirPlay display selection is independent of audio routing. For music playing
through the Mac speakers, keep **System audio** selected in Symphos.

Click a Master pane or the Master strip to reveal its inspector. **View → Output
Settings…** opens the same panel. Resolution defaults to **Automatic** and frame
rate to **Match editor**. The canvas follows the largest visible
monitor's fitted physical pixel size, up to 4K, so a Retina or fullscreen
preview stays sharp. Choose 720p, 1080p, 1440p, 4K, portrait or square resolutions and 30, 60 or 120 FPS.
The explicit resolution and frame rate also govern the live Master preview. The
output format, transition and shader quality are remembered in the local workspace. **Follow active scene** is on at launch. A scene
uses its layer mix, its remembered pane, or the pane selected when output starts.
Inspecting another pane leaves that choice alone. With follow off, choose a
single pinned source. Leaving its scene or removing it ends pinned output.
Opening a different project closes output.

The editor Master preview follows the bottom-right frame-rate setting when
**Match editor** is selected. Preview sizes are allocated in steps to avoid rebuilding textures
continuously while resizing. The program texture, mixer thumbnails and pane
mirrors reuse rendered layers. Shader-based visualizers retain their inspector
Render quality settings. Enable **Full-resolution shaders** in External display
to request native program resolution for those shaders when the GPU has room.

**Help → Performance** shows the Master canvas dimensions, render cadence and
GPU-busy frame skips. The preview limits outstanding GPU work to two frames to
keep audio response current during demanding scenes. A skipped frame holds the
last image. Actual monitor refresh and the selected visualizer's complexity
determine how much motion the audience can see.

In External display choose **Cut** or a default fade of 0.25 to 2 seconds.
To override it, select the incoming clip in **Scenes** and open **Properties →
Transition**. **Crossfade** blends the last rendered frame into the moving
destination over 0.05 to 2 seconds. A track without a previous frame starts
directly on the destination. **Animate** interpolates the saved camera and
continuous parameters on the same instrument. Each track transitions independently
in the editor, Master and recording. A scene with every layer hidden shows its
background. See [launch timing and transitions](user-guide.md#launch-timing-and-transitions)
for sync and queue controls.

## Build a composition

Choose **Master** from a pane title to monitor the composition alongside your
other visualizers, or use **View Master** in Mixer to enlarge the composed frame.
Use the restore icon or Escape to return to the editable layout. The separate
output window can remain open while editing.

Open **Session** in the bottom bar. Three icons beside Master show or hide sections independently. Hover over an icon for its name. From top to bottom they are

- **Scenes** (grid) shows clip slots and Master rows. Hide it to give the canvas more room. Show it again to restore the previous dock height.
- **Inputs** (waveform) shows each visualizer’s **Driven by** selection. Choose a shared audio input, system audio or **Unassigned**. Choose **Inspect input…** to edit the source in Signals. Media tracks have no audio selector.
- **Mixer** (faders) shows blend, opacity, Mute, Solo and FX under each track.

Track headers and the Master column remain available even with all three sections hidden. Session remembers these choices while you visit other panels. Drag the top of Session upward. When there is room for eight text rows and a vertical fader, the track opacity and Master level sliders turn upright. Drag down to return to horizontal sliders. **Master → ••• → Mixer previews** adds optional live monitors. Launching clips leaves input routing and mixer controls in place.

Double-click a track header or right-click it and choose **Rename track**. Channel names appear alongside the visualizer type in routing and preview menus. Names are saved with the scene. Existing compositions keep their saved visibility and blend settings. The eye in the track header only controls its editor pane.

**M** mutes the track in Master. **S** sends only soloed tracks to Master. You can solo several tracks together. Muted tracks stay muted, and a soloed track on a blank slot contributes nothing. Turn off the last Solo to restore the mix. Both buttons work with MIDI mapping and affect Master recordings and outputs. A pinned pane or a recording of an individual pane stays independent.

Layers are composited left to right. Drag their headers horizontally to reorder them, or drag a channel onto a pane to show its existing visualizer. Drop at a pane edge to move that channel to the new position. Click **FX** to inspect its compositing properties. Right-click a fader to choose a channel color from the shared Macro palette or restore Automatic color. Right-click a track header to override the default clip color for that column. Colors travel with the scene, including when tracks are reordered.

**Transform** controls scale and placement. A shift of 0.5 moves by half a
canvas width or height.

- **Screen** combines light and softens bright overlaps.
- **Add** sums the light. Lower opacity to keep highlight detail.
- **Normal** uses the sketch's own transparency. An opaque layer covers the
  layers below at full opacity.
- **Multiply** darkens the picture below. White leaves it unchanged.
- Other blend groups include darken, color burn, linear burn, lighten, color
  dodge, overlay, soft/hard/vivid/linear/pin light, hard mix, difference,
  exclusion, subtract, divide, hue, saturation, color and luminosity.
  Advanced modes sample the accumulated composition on the GPU; ordinary modes
  retain the single-pass blending path.

For a still image, select a layer and open **Source**. Pick a project image or
choose **Upload image…** for PNG, JPEG or BMP. The image fits inside the canvas
with its original aspect ratio. Use **Transform** to scale and position it.
Images use the same import limit as other project media (1024 pixels on the
long edge). The original pane stays editable. Select its name in **Source**
to return to the live feed without losing the layer settings.

Try Spectrum Tunnel at 75% with a smaller Holographic Knot above it using
Screen. Use the layer preset buttons to save the selected visualizer or load
another preset of that type.

## Mix live

Open **Session** and enable **Mixer**. Each source fader controls opacity. **Master** controls the
final visual level, including the scene background. The audio stays unchanged.
Double-click a fader to restore 100%. Right-click it and choose **Learn MIDI
CC…**, then move an absolute controller on an enabled MIDI input. The same
menu removes a mapping. Bindings travel with the scene.

Click **FX** under a visualizer or Master in **Session**
to open the right-hand inspector. **Add effect…** opens the effect chooser. Each
added effect has a collapsible parameter card, an individual bypass control and
a remove button. Bypassing preserves the parameters. The rack's **Bypass**
compares the entire unprocessed channel and **Reset** removes its effects.

Choose from nine effects, available for any layer or Master.

- **Kaleidoscope** folds the image around its center, with sector count,
  rotation and amount.
- **Soft focus** mixes a filtered image with the sharp source, with radius and
  amount.
- **Chromatic aberration** offsets the color channels toward the edges.
- **Color grade** adjusts exposure, contrast and saturation.
- **Bloom** adds a highlight halo with amount, radius and threshold.
- **Hue shift** rotates color chroma, with rotation and amount.
- **Posterize** reduces the color levels, with amount and number of levels.
- **Grain** adds animated film texture.
- **Vignette** shapes brightness toward the edges.

Effects appear in their processing order. The rack shares GPU sampling between
effects to reduce full-resolution passes. Bloom computes its soft halo at
quarter width and height. Soft focus uses a half-size filtered texture. Both
mix with the full-resolution source. Effects with zero strength or which are
bypassed use the normal blending path. Master processes the final scene after
all layers. Layer effects operate on their individual source and existing
presets retain their grading controls and A/B endpoints. Select **Follow active
scene** for mixed output. Pinned output isolates a single pane.

### Compositor verification

On an Apple M4 Pro, a synchronized preview benchmark at 2560 × 1440 using two
ray-marched visualizers with bloom had median frame time 2.62 ms (previously
3.04 ms) and 95th-percentile time 3.62 ms (previously 4.01 ms). A four-layer
Waterfall, Filament, Cymatics and Spectrum mix measured 4.16 ms median with
bloom (previously 4.12 ms). Bloom filtering reduces its pixel-sample workload
independently of the visualizers. Total frame cost still depends on the scene,
shader quality and display cadence. Hidden or zero-opacity sources keep their
renderer resources while in the layer stack but skip frame encoding until
visible again. The GPU regression exercises all effects on both an opaque
source and Master, including bypass, combined effects, blend modes and fades.

The output performance readout follows the recorder when sharing its frame.
Its captured FPS measures frames accepted by the encoder over the latest sample
interval. Outside recording it reports submitted preview frames. Export reports
encoder, readback and queue misses separately so the source of a recording
shortfall can be diagnosed.
When all three readbacks are outstanding, the recorder skips the next frame
before encoding its scene. This preserves the latest displayed image and
allows already submitted work to drain, while counting the missed capture.

Unchanged recovery checkpoints now compare the typed scene and preset snapshots
on the background writer. A read-only 24.3 MiB workspace fixture took 5.84 s
for the existing ten-checkpoint timing test before this change, and 3.35 s
afterward. Foreground snapshot and handoff averaged 1.56 ms. The writer keeps
the last successful snapshot, shares image and preview storage, and retries
a failed save on the next checkpoint.

## Colors and scenes

Use **Colors** on the left to pick a pane and edit its gradient live. Save it
for reuse from the palette menu. **Apply to all panes** copies the current
gradient to compatible visualizers in this scene. Shaders with fixed colors
keep their authored palette.

Open **Session** to launch a scene, set a cut or fade, or duplicate a look before
changing it. **Save scene…** stores a reusable scene with an optional
note. Open **Library** to add a saved or factory scene to the set.
Save the project to keep the whole sequence.

Choose the movie source in [Export](live-recording.md). The audience window
retains its own source and canvas. It can share a matching Master frame during
recording. Unused space is letterboxed. Editor controls stay off the canvas.

## A/B performance looks

Open **Session → ••• → Performance looks**. Capture A and B with different layer opacities, transforms,
effects and Master levels. MIDI bindings stay in place. Move **A ↔ B** to interpolate them while performing. For a
crossfade, keep both layers visible, then reverse their opacity values between
A and B. Changes to order, visibility and blending remain live. Removing a layer
prevents a recall from bringing it back.

You can also map numeric controls by dragging their
inspector labels to macro slots. **Capture A** records their base values. Adjust
the look and **Capture B**. **Recall A/B** restores either captured look;
**A ↔ B** interpolates the parameters present in both captures.

Captures save stable component IDs, parameter descriptors and numeric values
with the scene. They survive project save/reopen and scene-preset save/load.
Re-capturing A or B replaces only that endpoint. The morph always reads the saved
endpoints, so repeated dragging does not progressively change them. A/B recall
and morph edits participate in creative Undo/Redo.

Continuous fields interpolate numerically; logarithmic controls interpolate in
log space, and integer fields round to whole values. Values stay within the
captured descriptor's safe bounds. Unmatched controls remain unchanged. Audio
modulation continues on top of the resulting base values. These looks do not
capture audio routes, simulation history, media, palettes, discrete form/mode
choices, or the entire project. Prepare those independently before performing.
Removing a component removes its captured parameter entries too.

## Original scene packs

Open **Scenes → Library → Scene packs** and choose **Add scene**. The app adds a project
scene without replacing your existing ones or writing into Saved scenes. Each
scene includes four named macros and ready A/B looks. Save an edited scene as a
personal preset normally; shipped recipes stay unchanged.

| Collection | Scene | Character |
| --- | --- | --- |
| Gravity studies | Solar Drift | Copper trails, warm elastic orbs, bass-driven release |
| Gravity studies | Ion Garden | Cool pearl cores, restrained cyan particles, elastic rebound |
| Thread sculptures | Copper Weave | Fine folded strands over warm paper; spectrum reach |
| Thread sculptures | Centripetal Silk | Indigo gravity-well threads; spiraling current |
| Spectral worlds | Pearl Tide | Pale spectral shell over deep blue; rippled geometry |
| Spectral worlds | Midnight Bloom | Violet spectral dust; drift, release and return |
| Imagined worlds | Alien Orchard | Recursive, audio-driven crystalline branches |
| Imagined worlds | Tidal Paradox | Perforated tidal membranes and spectral vortices |

See [Imagined worlds and Cymatics](imagined-worlds.md) for forms, controls,
quality budgets and modeling limits.

These are original procedural scenes. They contain no bundled songs or external
media. The scene browser previews are rendered by the app with deterministic
test audio; live music and camera motion will produce different images.

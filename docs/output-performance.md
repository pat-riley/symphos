# Output and performance looks

## Monitor the mix while editing

Click **Mixer → Master pane** to dock the live composition on the right. You can
also drag that button or the Mixer thumbnail to any edge of the whole canvas.
Drag the header to move the preview or the divider to resize it. Double-click
the divider to reset the split. **Panes** restores the split after expanding Master.

The preview stays visible when you change docks and follows the program feed,
including pinned output. It belongs to the editor and stays out of the saved
scene, layers and audio routing. Closing it leaves output and recording running.

## Dedicated output

Click the monitor icon at the top of the editor or choose **View → Output Window** (**Cmd+Shift+O** on
macOS, Ctrl+Shift+O on other desktops). This creates a separate native window.
Move the window to the intended display. Press **F** to enter fullscreen and
**Esc** to return to a window. Closing output leaves the editor and any active
recording running.

**View → Output Settings…** selects a 720p, 1080p, 1440p or 4K canvas and
a 30, 60 or 120 FPS target. **Follow active scene** is on at launch. A scene
uses its layer mix, its remembered pane, or the pane selected when output starts.
Inspecting another pane leaves that choice alone. With follow off, choose a
single pinned source. Leaving its scene or removing it ends pinned output.
Opening a different project closes output.

Choose **Cut** for immediate switches or a fade from the previous scene's last
frame over 0.25 to 2 seconds. The new scene moves during the fade. The old scene
can release its simulation and GPU resources immediately. A scene without panes
or with every layer hidden shows its background.

## Build a composition

Switch between **Panes** and **Master** in the top bar. Panes keeps your editable
layout. Master previews the composed audience frame in the same editor. Leave
the external window open while editing either view. Fullscreen on the editor
only enlarges the workspace.

Open **Layers** on the left or choose **Mixer → Layers** at the bottom.
Use **Mix panes** to stack the first four open panes, or **+ Layer** to pick
an existing pane or create a visualizer. You can also right-click a pane to add
it to Master. With an empty stack, use the single-pane picker to feature one
source. **Clear** returns to a single source and keeps the panes intact.

The top row is frontmost. Drag a row or use its arrows to change order. Click
the eye to hide a layer. Click a row to edit its opacity and blend mode,
double-click to inspect the source, or choose **FX** to open its channel.
**Transform** controls scale and placement. A shift of 0.5 moves by half a
canvas width or height.

- **Screen** combines light and softens bright overlaps.
- **Add** sums the light. Lower opacity to keep highlight detail.
- **Normal** uses the sketch's own transparency. An opaque layer covers the
  layers below at full opacity.
- **Multiply** darkens the picture below. White leaves it unchanged.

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

Open **Mixer**. Each source fader controls opacity. **Master** controls the
final visual level, including the scene background. The audio stays unchanged.
Double-click a fader to restore 100%. Right-click it and choose **Learn MIDI
CC…**, then move an absolute controller on an enabled MIDI input. The same
menu removes a mapping. Bindings travel with the scene.

Choose **FX** on a channel to edit exposure, contrast, saturation, bloom, grain
and vignette. Use **Bypass** to compare and **Reset** to clear that channel's
effects. Master applies its effects after blending. Narrow windows switch
between **Faders** and **Effects**. For a live set, select **Follow active
scene** to mix. Pinned output isolates a single pane.

## Colors and scenes

Use **Colors** on the left to pick a pane and edit its gradient live. Save it
for reuse from the palette menu. **Apply to all panes** copies the current
gradient to compatible visualizers in this scene. Shaders with fixed colors
keep their authored palette.

Open **Scenes** to launch a scene, set a cut or fade, or duplicate a look before
changing it. **Save scene as preset…** stores a reusable scene with an optional
note. **New scene from preset…** adds a saved or factory scene to the set.
Save the project to keep the whole sequence.

The audience display and [Export](live-recording.md) share the composed frame.
With the external display open, it keeps its own canvas until recording starts.
During a take the audience display follows the movie's dimensions and cadence.
Unused space is letterboxed. Editor controls stay off the canvas.

## A/B performance looks

Open **Scenes → Performance looks**. Capture A and B with different layer opacities, transforms,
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

Open **Library → Scene packs** and choose **Add scene**. The app adds a project
scene without replacing your existing ones or writing into Saved presets. Each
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
| Imagined worlds | Choir of Ice | Spectral arches and floating rose windows |
| Imagined worlds | Alien Orchard | Recursive, audio-driven crystalline branches |
| Imagined worlds | Tidal Paradox | Perforated tidal membranes and spectral vortices |

See [Imagined worlds and Cymatics](imagined-worlds.md) for forms, controls,
quality budgets and modeling limits.

These are original procedural scenes. They contain no bundled songs or external
media. The scene browser previews are rendered by the app with deterministic
test audio; live music and camera motion will produce different images.

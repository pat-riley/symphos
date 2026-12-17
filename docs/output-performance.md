# Output and performance looks

## Dedicated output

Select a component, then choose **View → Output Window** (**Cmd+Shift+O** on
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

## Layers

Open the stacked icon below Media. Choose the featured pane under **Scene output**
or add existing panes to a mix. Layer settings travel with the project and scene
presets. The top row is frontmost. Click the name to inspect a sketch, the
chevrons to reorder, the checkbox to hide it or the × to remove it from the mix.
**Clear mix** leaves every source pane intact.

- **Screen** combines light on a dark background and softens bright overlaps.
- **Add** sums the light from both layers. Lower opacity to keep highlight detail.
- **Normal** uses the sketch's own transparency. An opaque effect covers what
  is behind it at full opacity.
- **Transform** changes scale and horizontal or vertical placement in the final
  canvas. A shift of 0.5 moves by half a canvas width or height.

For a first mix, try Spectrum Tunnel at 75% with a smaller Holographic Knot
above it using Screen. Edit each pane in the workspace while checking the
combined monitor. The output window and [Export](live-recording.md) use the same
source. While Export is open its canvas previews the framing. During recording
the audience window follows the movie's dimensions and cadence. Unused space
is letterboxed. Pane headers and editor controls stay off the canvas.

## A/B performance looks

Open **Macros**. Capture A and B with different layer opacity, scale and
positions. Move **A ↔ B** to interpolate them while performing. For a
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

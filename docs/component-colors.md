# Compact inspector and component colors

Open a component's inspector by right-clicking its pane and choosing **Inspect**, **I**, or the navbar inspector
button. The pinned inspector header sits above the shared **Geometry**, **Appearance**,
and optional **Camera** tabs. Color and lighting controls live in Appearance;
audio processing stays in Signals. Dropdowns use the surrounding panel theme,
compact text and flush selection rows.

The inspector uses 22-point property rows, 12-point labels, aligned numeric
fields, flat themed surfaces, compact disclosure groups, and full-width
rules. The header and tabs remain fixed while properties scroll. Tab
selection is saved with the pane; scroll and disclosure positions are independent
for each pane, module, and tab during the session. The performance bar's Inspect
action selects the relevant tab.

Signals, inserts, and Macros use this same inspector skin and pinned identity
header, without tabs. Their properties scroll through full-width collapsible
groups; values and source pickers share the same column alignment and field sizes.

## Scene background

The first group in **Appearance** sets the background for every sketch in the
current scene. Choose Black (the default), Solid color, Linear gradient, or
Radial gradient. Gradients expose two color swatches; linear gradients also
have an angle (0° left to right, 90° top to bottom). This setting is independent
of the application theme and travels with scenes, full-view presets, project
files, recovery and recordings. Component-only presets leave it unchanged.
Milkdrop presets paint their own opaque full-frame canvas and keep that behavior.

## Palette browser

**Settings → Theme & Colors → Default visualizer colors** sets the starting
palette for newly added visualizers, independently of the GUI theme. Choose **Use each sketch’s palette** for individual starting looks. You can
still choose **Classic LED**, another factory palette or a custom gradient for
all new visualizers. The upgrade treats the previous Classic LED launch setting
as the old default. Existing panes and presets keep their saved colors.
MilkDrop continues to use its own preset artwork.

Open **Colors** from the left toolbar to browse all gradients in rows, or choose **Palette** in the component’s Appearance inspector. The 31 factory gradients include
Moon dust, Porcelain, Tidal glass, Iridescence and Afterglow, plus Copper patina,
Bioluminescence, Alpenglow, Liquid metal, Black light and Coral reef.
**Default colors** follows
the automatic platform/development palette independently of the GUI skin. Existing Solar, Ion, Kiln, and Glacier presets remain compatible.
The browser lists your saved palettes alongside the built-in gradients. The compact inspector and Settings picker supports typing a gradient name to filter the list. Choose a row to apply it to the selected visualizer. **Apply to all panes** copies the active gradient across compatible visualizers.

These palettes style components independently of the application skin in
Settings → Theme & Colors. Veroni maps multi-color gradients across sites;
Strata maps them to membrane activity; Flux moves through their colors. Scientific
components retain their interpretation controls: waveform Color map maps signal
level, while Static selects lane colors. Stereometer and oscilloscope palettes
apply in Static mode; RGB and multiband modes keep their frequency colors.
Cymatics uses the same picker for sand grains, wave surfaces, nodal patterns,
and interference. Color driver selects grain variation/energy or vibration/signed
wave; spread, offset and contrast control the sampled range. Plate color remains
independent. Older two-color presets keep their exact endpoints until a palette
is chosen. Palette edits change rendering without scattering or restarting grains.
Particle Waves and Spectral Bloom share the same picker, including independent
palettes in each layer's appearance override. Their Color driver and Gradient
blend controls still select and blend colors. Older presets keep their authored
three-color distribution until a palette is selected. Color edits preserve
particle offsets and spectrum history.
The compact Viridis/Magma/Inferno/Plasma gradients use five color anchors.

## Edit and save

The selected gradient is editable directly in Colors. Expand or collapse **Edit** to browse more palette rows. In the inspector, expand **Edit gradient & swatches** to access the same editor.

1. Click the gradient bar to add a stop with the color at that position. Drag the handles to move stops, or enter their position as a percentage. Select a handle to edit its color using the shared color picker, hex entry and opacity controls.
2. Use **− Stop** or Delete to remove the selected stop (2–8 stops). Reverse flips the gradient and **Solid** fills it with the selected color. Cyclic blends the last stop back to the first.
3. Enter a name and click **Save palette**. Reusing a name offers **Update palette**. Saved gradients appear in the library alongside the factory gradients.
4. In the Colors drawer, use **+ New swatch** to create a named color with the same picker, hex field and opacity controls. The draft starts from the selected gradient stop. **Save swatch** adds it to the library, and **Update swatch** replaces an existing color with the same name. Click any saved swatch to apply it to the selected gradient stop. In the inspector, expand **Swatches** to save the selected color or reuse one.

Right-click a saved gradient or swatch to delete it from the library. Existing components retain their colors. The library supports 64 palettes and 64 swatches, with names up to 40 characters. Edits apply immediately and preserve simulation history.

## Storage and portability

A versioned `colors.json` file lives beside the workspace and visualization
presets: `target/dev/colors.json` for live development, and the normal platform
configuration directory for the regular app. Dev and regular libraries are
separate. Writes replace the file atomically. Invalid libraries are retained as
`colors.rejected.json`; failures show a notice instead of silently losing data.

Custom palettes embed their colors, stop positions, opacity and cyclic setting directly in component
snapshots. Copy/paste, full-view presets, component presets, and restored
workspaces therefore carry their colors without requiring the same library on
another computer. Library names are labels for reusable color data, rather than
external references. Older snapshots retain their colors and default newly added
scope palette fields to Theme.

## Spectrum textures and retro looks

In Frequency spectrum → Appearance → Starting look, choose **Pixel fire** for
red/orange/yellow square cells on black with floating neutral peaks. **Classic
LEDs**, **Neon matrix**, and **Phosphor dots** provide other starting points;
**Studio** restores the original solid-bar appearance. These are appearance
presets: capture, frequency range, gain, smoothing, reference data and macro
assignments stay in place. Peak tracking starts fresh when changing looks.

Under Texture & light, choose solid bars, LED cells, or dot matrix. Cell size and
gap adjust the raster, while Unlit cells reveals a faint inactive grid. The
96 analyzed bands remain unchanged; a band can contain multiple cells across
its width. Dense canvases automatically cap LED/dot mesh complexity.

Color direction can follow bar level, run vertically through each bar, run
across frequencies, or use a single palette endpoint. Reverse colors, Brightness,
Glow, and Black background provide independent styling. The same gradient
directions work on line and filled traces. Peaks & guides controls caps, blocks,
dots and neutral/palette-colored peaks; Signal Response retains hold/release
timing. Numeric styling parameters can be assigned to scene macros.

All appearance settings save with components, scenes and projects. Older
projects retain their existing solid-bar appearance. The retro controls draw
inspiration from [Winamp’s classic analyzer options](https://support.winamp.com/winamp-desktop-player-for-windows),
including color modes, band spacing, and separate peak falloff.


## Waveform and spectrogram textures

Both components now share **Appearance → Starting look** with Studio, Pixel fire,
Classic LEDs, Neon trace, and Phosphor dots. These are appearance starting points:
changing looks retains capture, channel selection, gain, frequency range, trigger,
scroll orientation, history duration, pinned measurements, and macro assignments.
All appearance controls are included in scene/project and component snapshots;
older projects keep their original smooth rendering.

**Waveform** offers smooth, LED-cell, and dot-matrix traces with cell size/gap,
brightness, glow, black canvas, and reversible gradients. Choose Static,
Multi-band, Amplitude gradient, Time gradient, or Signed gradient. Line and filled
styles remain available. Pixel traces preserve each display bucket’s extrema and
the looping cursor seam; automatic density limits keep rendering bounded.

**Spectrogram** offers smooth raster, LED cells, and dot matrix. Time cells and
Freq. cells determine the grid; Cell gap separates the cells, and Smooth pixels
applies only to the smooth raster. Energy, frequency, and time color directions,
optional stepped gradients, brightness, reverse, glow, and black canvas provide
additional styling. Frequency/time colors still use level to control brightness.
Fade floor fades weak cells toward the canvas, avoiding a solid colored noise
floor in retro looks. These controls change display styling, not captured dB
values or cursor measurements. Textures are cached while unchanged and capped at
4096 × 384 pixels (or the transposed orientation).

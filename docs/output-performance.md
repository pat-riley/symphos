# Output and performance looks

## Dedicated output

Select a component, then choose **View → Output Window** (**Cmd+Shift+O** on
macOS, Ctrl+Shift+O on other desktops). This creates a separate native window.
Its source stays pinned while you select other components or open an inspector.
Move the window to the intended display, press **F** to enter fullscreen, and
press **Esc** to return to a window. Native window buttons remain available in
windowed mode. Closing output leaves the editor running.

**View → Output Settings…** selects the source, canvas resolution (720p, 1080p,
1440p, or 4K) and 30/60 FPS target. The editor preview and audience window use the
same rendered image. Resizing either window scales that image with aspect ratio
preserved; it does not change the canvas or crop the sculpture. Black bars fill
unused space. Configure scene backgrounds, guides and camera framing in the
normal inspector. Headers, inspector controls, waiting/paused badges and help
text do not appear over the clean output. Scientific axes remain part of the
visualizer until disabled in its inspector.

When recording the same source, the output uses the recording's canvas and
cadence. Both previews share that image, avoiding a second simulation. Recording
another component is independent. Output does no pixel readback or encoding;
recording retains its bounded readback/encoder queues. Active recording opts
into offscreen rendering even when all native windows are hidden; ordinary
hidden playback retains idle throttling when no output is visible.

Changing scenes/projects closes output deliberately. Deleting its source also
closes it and explains why; it never silently changes to the newly selected
component. Opening output is an explicit action each launch. The app must remain
running. Use the existing **Keep awake during playback** preference for unattended
use; output does not change system sleep settings by itself.

This first version outputs one pinned component. Full-layout composition,
layered scene output, Syphon/NDI, and offline export are separate roadmap work.
Physical display hot-plug, mixed scaling, projector cadence, and extended-session
behavior are release checks, not guaranteed by the single-display smoke test.

## A/B performance looks

Open **Macros**. Map the numeric controls you want to perform by dragging their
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

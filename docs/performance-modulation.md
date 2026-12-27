# Assignable performance macros

**Macros** opens on **Project**. Its twelve knobs can each move up to 32 numeric
parameters across visualizers. Select a different pane to reach its controls
while keeping the same knob armed. Each strip names the first target.
Click its header to see every destination, adjust ranges or add another one.

An automatic color follows the connected signal. A manual knob follows its
first visualizer’s track color. Choose a custom color in the macro inspector
to override both. Project mappings stay in place when you launch clips.

Select **Instrument** to see the current visualizer’s twelve local slots,
including its starter controls. Two copies of a visualizer have independent
instrument knobs. Both banks keep working as you switch between them.

## Playing the starter macros

Each new built-in instrument supplies four to six controls. Click a header
to inspect the parameters it moves. For example, try these controls.

| Instrument | Knob | What changes |
| --- | --- | --- |
| Particle Waves | Scatter | Push particles outward while relaxing their return spring |
| Filament | Reach | Extend and bend strands with the spectrum |
| Tunnel | Spiral | Twist the tunnel and increase gate density |
| Floraison | Bloom | Open petals and widen their fan |
| Magno 2 | Streaks | Lengthen particle trails and streaks |
| Frequency spectrum | Fall time | Change how quickly bars settle after a peak |

Click **+ Bass** below Scatter to connect a matching enabled response or create
one on system audio. Drag the modulation ring to change the strength.
**Connect…** offers the full source list, including LFOs. Starter assignments
alone leave the picture, audio routing and analysis settings untouched.

To restore missing starter controls, select a pane and choose **Add starter macros** in the inspector menu beside
the property tabs. Symphos skips parameters already mapped and uses available
space. Editing a starter’s destinations or range turns it into a custom knob.
New instruments leave those custom knobs alone.

Right-click an assigned knob and choose **Learn MIDI controller…**. Move an
absolute control on an enabled input. MIDI controls keep driving their assigned knobs as you switch banks.
Direct parameter mappings stay attached to their original pane. A learned
macro binding travels with its knob when
reordered and drives all its destinations, including reversed ranges. Audio
and LFO modulation still act on top. For one parameter, use **Details** under
its destination. Review or remove either kind of mapping in **Settings → MIDI**.

## Assigning parameters

1. In **Macros**, click **+ Map parameter**, then click a numeric label in the
   instrument inspector. You can also drag the label onto a knob.
2. Click the knob and choose **+ Add destination**, or drop another label onto
   the same knob. Adding a destination preserves manual settings and the macro's
   source. A repeated drop of the same parameter leaves the mapping unchanged.
3. In **Destinations**, drag or type **From** and **To** in each parameter's own
   units. The arrows swap the endpoints. The bar shows the range, the thin mark
   shows the manual value and the dot tracks the combined live result. The
   source and live number appear below the bar. **Full range** restores the
   parameter's normal sweep. **Details** exposes individual manual and hardware controls.
4. Use the cross beside a destination to unlink just that parameter. Right-click
   the knob and choose **Delete** to clear the entire slot.

For example, map Filament's spectrum reach and fold to one knob. Give reach
an ascending range and reverse fold. Turn the knob to stretch the strands
while unfolding them. Connect an LFO to animate both movements together.

The first parameter sets the knob position. Symphos fits a new range through
the parameter's current value where possible. At an endpoint or when there
is no usable span, it falls back to the full range. Moving the knob then
sets every destination to its mapped value. Editing a range updates that
destination at the current knob position. Removing the first mapping promotes
the next one. Removing a pane keeps the other panes' mappings intact.

Mappings use stable component IDs and settings fields. Integer parameters
round and logarithmic controls retain their response. Multiple macros can
target the same parameter. They share its manual value and their modulation
contributions add.

## Showing and hiding

Use **Cmd-Shift-M** on Mac or **Ctrl-Shift-M** on Linux/Windows, or the **Macros** button in the
bottom toolbar. Cmd-K/Ctrl-K continues to open keyboard shortcuts. Shortcuts do
not fire while editing text or using a modal/menu.

Save the project to keep both banks. Full-view presets carry the instrument banks.
Device selection and GUI skin preferences remain local. No audio samples,
particle state, detector histories, or instantaneous modulation values are saved.

## Manual values and modulation

Drag a knob to move all its destinations. Hold Shift for fine adjustment.
Double-click to return the knob to the first parameter's default position.
Click the percentage to enter an exact value.
Drag the outer colored ring or the signed amount beside **Mod** to adjust that
slot's modulation depth. Mod bypasses its source without removing the assignment.
Changing the depth does not change the manual value or another macro.

The compact source popup contains only the parameter name, source selector, and
**Disconnect**. Create, duplicate, and configure sources in **Signals**. Sources
are never created by opening the macro bar or dropping a parameter. Deleting a
source unmaps it while retaining the parameter assignment. Disconnected providers
fade to zero and resume when connected again.

Each destination scales the shared signal by its signed sweep. A narrower
sweep limits that contribution. Full-range mappings retain the instrument's
existing safe limits. Integer values
round, and logarithmic controls use their normalized logarithmic domain. Rendering
uses temporary effective values; inspectors and project saves retain the manual
base. Writing macro values avoids blanket history or simulation resets.
Parameters such as particle count and pattern seed retain their normal effects.

Existing named artistic source assignments are converted to parameter slots on
load, preserving their source and effective depth. Strata's automatic per-layer
frequency bank remains available as a scientific extraction path. Existing
component presets still carry their component settings.

## Source → response → macro

```mermaid
flowchart LR
    A[Main audio] --> D[Named signal: band / detector]
    D --> E[Sensitivity and envelope]
    L[LFO: waveform / Hz / phase / depth] --> S[Signal output]
    E --> S
    S --> M[One connection: strength / range / polarity]
    B[Saved manual knob value] --> V[Bounded effective macro]
    M --> V
    V --> R[Visualizer motion and light]
```

Signals remains the place to manage, rename, inspect, reorder and remove sources.
The popup edits the same definitions. Enable MIDI inputs in **Settings → MIDI**.
Choose **+ New MIDI** to use a controller as a modulation source or **Learn
MIDI controller…** to set the knob’s manual position directly.

## LFO signals

An LFO runs on the independent 120 Hz signal worker without an audio connection.
It supports **Sine, Triangle, Saw and Square**, **0.01–20 Hz**, **phase 0–1 cycles**,
**depth 0–1**, and **bipolar/unipolar** output. Rate edits preserve accumulated
phase; editing the phase control deliberately shifts the waveform. There is no
BPM sync yet. Its preview shows a waveform cycle; the meters show its live output.
Muting a signal fades its influence out. Re-enabling resumes it immediately.
Audio disconnection fades audio influence to zero and reconnection resumes;
independent LFO sources keep running throughout.

## Bespoke control sets

| Flux | Veroni | Strata |
| --- | --- | --- |
| Brightness | Brightness | Brightness |
| Speed | Speed | Speed |
| Expansion | Expansion | Bend |
| Impact | Swirl | Ripples |
| Swirl | Turbulence | Shimmer |
| Turbulence | Drift | Turbulence |
| Magnetism | Clustering | Twist |
| Shape | Rounding | Spacing |
| Depth | Points | Lift |
| Trails | Edges | Spread |
| Glow | Links | Trails |
| Color drift | Glow | Glow |

Flux's formation menu provides Cloud, Rings, Helix, Knot, Vortex and Petals;
Shape morphs between the orbital forms and Magnetism attracts the cloud toward
them. Audio onsets connected to
Expansion/Turbulence still provide bespoke Impact accents.

Strata's Bend/Ripples/Shimmer retain **Automatic layer bands** as a source option.
Each layer gets its own logarithmic frequency subdivision, bass at the bottom
and treble at the top, normalized when the layer count changes. The macro dot
shows the strongest layer's influence, not an average or an extra combined
source. Choosing a named source broadcasts that one source to the layers.
Scientific components continue using their raw analysis path.

## Reaction presets and persistence

Each bar has three built-in **Reaction preset** choices:

- Flux: **Breathing cloud**, **Electric orbit**, **Slow nebula**.
- Veroni: **Breathing cells**, **Electric lattice**, **Slow drift**.
- Strata: **Breathing membranes**, **Impact strata**, **Slow sediment**.

Legacy artistic reaction presets define component settings and mapping depths.
They never create channels. New assignable macro banks are saved with projects
and full-view presets. The current visual palette and pane layout remain
independent. The header preset menu provides starting points; use a component
preset or **File → Save Project** to retain your customized result.

Projects and component presets save base values, modulation connections and LFO
configuration. They exclude oscillator runtime phase, instantaneous modulation,
particle positions, detector histories, and GUI/device preferences. Older signal
files receive default LFO configuration when loaded. Older duplicate routes are
retained for recovery in Advanced, with only the first enabled connection to a
destination contributing; the performance bar disables additional duplicates.

### Inspector modulation feedback

A parameter with a macro source shows a marker in that source’s channel color
next to its inspector label, plus a moving point on its numeric value track. The
number remains the manual base value. Hover the marker for the assigned macro,
source name, signed depth, and current value. Bypassed assignments use a muted
marker. Right-click anywhere on an assigned macro, including its knob, value,
source badge, or modulation row, and choose **Remove macro** to clear the slot
and its modulation without changing the parameter’s manual setting.


The Macros dock uses the same rounded frame, adjoining channel strips, bold
headers, recessed fields, and spacing as Signals. Empty slots have neutral
headers. Assigned parameters use the app accent, and connected parameters use
their signal channel’s color in the header and modulation ring. The twelve
columns remain in a single horizontally scrolling row on narrower windows.

Macro headers can be dragged to reorder the fixed twelve slots; a thin insertion
line marks the drop position. Right-click a slot for Cut, Copy, Paste, Duplicate,
Delete, Rename, Insert empty macro, Undo last edit, and the same 70-color palette
used by Signals. Paste works inside the same bank. To copy a whole instrument
with its assignments, duplicate its pane. Custom names, colors, order, parameter bindings, and source
mappings save with the scene. Automatic color follows the connected source.

Duplicate uses an empty slot and starts its modulation bypassed. Duplicated
controls share the parameter’s manual value. If multiple controls for that
parameter have modulation enabled, their depths add before the final safe limits.
The Macros dock is shown or hidden from the bottom toolbar or Cmd/Ctrl+Shift+M.

Projects, recovery files, scene copies and full-view presets include every
instrument bank. Switching back to an instrument in a pane restores its
assignments. Closing the pane removes its banks. Deleting a signal removes
only the source link.

Older scene-wide controls are split by instrument when loaded. A control
linked to two panes becomes two independent knobs in the same column, with
their original ranges and modulation. Older per-component banks keep their
original slot numbers. To coordinate several instruments, connect their
knobs to the same signal.

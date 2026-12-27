# Editing, controller mapping, and signal shaping

## Creative undo

**Edit > Undo / Redo** and Command-Z / Command-Shift-Z restore creative edits:
component parameters, scene changes, signal settings, macro assignments, and
controller mappings. A continuous drag is one edit; nearby typing is grouped.
Text fields retain their native local undo behavior while focused.

The in-memory journal retains up to 64 transactions and shares unchanged scene
library snapshots between edits. It is cleared on New/Open Project and is
separate from crash recovery and project saving. Device selection,
application preferences, pane selection, and inspector navigation are not
creative transactions. Opening Library, refreshing scene thumbnails, and
automatic camera rotation do not generate edits.
Restoring a parameter preserves surviving components' simulation and capture
state. Deleting and recreating a component necessarily recreates that runtime.

## Assigning macros

Open **Macros** after adding an instrument. Try **+ Bass** on Particle Waves’ Scatter for
audio modulation, or use **Connect…** to choose a source. See the
[starter controls](performance-modulation.md#playing-the-starter-macros).

Click **+ Map parameter** in an empty macro strip. The selected visualizer's
inspector opens with eligible numeric labels highlighted. Click the parameter
label to assign it, then choose its modulation source from the macro strip.
The mapping banner identifies the selected macro and offers cancellation.
Escape also cancels mapping. To assign from the inspector directly, right-click
any numeric parameter and choose **Map to Macro** or **Choose macro…**.
You can also drag the parameter label to a macro slot as before.

Reassigning a slot keeps its source, strength, name, and color. The macro knob
exposes its editable manual value and indicates live modulation.
A macro context menu or inspector offers MIDI Learn and, on macOS, gamepad
control assignment. Use the source selector to connect a shared audio response
or LFO, or create a new one. The first available macro is proposed automatically.

## Scene launcher and preset browser

Open **Session** in the bottom bar. Each instrument has a track. Launch individual
clips to combine variations or click a **Master** row to launch the whole row.
Empty slots clear their tracks. The play icons show what is running.
Switch to **Macros** to play the selected instrument.

With a Master row selected, Cmd/Ctrl+D inserts a copy below and launches it.
To save a combination of clips from different rows, use Cmd/Ctrl+Shift+I.
Right-click a row for editing commands. See the [user guide](user-guide.md)
for shortcuts and the difference between row and clip selection.

Select a pane and open the [Browser](library.md) to browse instrument presets. The arrows
step through compatible presets. The Save icon creates a new instrument preset.
Use **View → Layouts & Full Views…** for layouts and full views. Right-click a saved card to manage its name, note or deletion.
Factory scene packs also show preview cards by collection.

## MIDI Learn

Enable **Remote** for the desired input under **Settings → MIDI**. Use
[Cmd+M and the 8×8 grid setup](user-guide.md#midi-map-mode) for live
controls and scene launches. You can also right-click a numeric
component parameter or an assigned macro and choose **Learn MIDI controller**.
Move an absolute knob, fader, or pad. The next supported message from an enabled
input binds that parameter or the entire knob. A learned knob maps the controller
through each destination’s range and keeps its modulation source.

Mappings are saved with the scene, address components by stable identity, and
appear under Settings > MIDI. Mapped inspector fields display a small **M**.
Right-click again to relearn or remove the mapping. A controller can address
several parameters. Each parameter has one direct controller binding.

Symphos maps normalized absolute values into the parameter's ordinary range,
including logarithmic and integer behavior. Pitch bend maps its center to the
middle of the parameter range. A released note returns gate/velocity mappings to
zero. A controller that has not sent a new value does not continuously overwrite
a manual edit. For encoders, choose absolute CC mode on the controller.
Enable **Pickup** to avoid sudden jumps when changing clips.

MIDI Learn from a macro's menu follows the knob as you reorder it. Each
destination also has its own Learn action under **Details**. Direct bindings
stay on their parameter when you unlink it. To drive the entire group with
normalization, smoothing and modulation strength, connect a MIDI signal
channel to the macro.

## Visual signal processing

Signal processing follows:

`Input > Detector/envelope > Input range > Curve > Influence > Smoothing > Mappings`

The Output inspector shows raw, normalized, and final values plus a transfer
curve. For a detector moving only between 0.50 and 0.55, enable input-range
normalization and set those limits, or use **Learn range · 5 s** while the audio
plays. The range expands to 0–1 before influence and final smoothing. Learning
finishes even while the editor is hidden and retains a result message, including
the measured limits or an explanation when no changing live input was detected.

The optional curve stage adds exponent, dead zone, stepped output, and inversion.
It defaults to bypass, preserving existing scenes. Bipolar sources retain their
center and sign. Smoothing follows shaping and influence, so quantized or noisy
input can still produce a continuous final control signal. Each channel remains
independent; changing one shared source affects all its consumers.

Use **Open signal processor** in the channel context menu or Output inspector for
a resizable floating editor. The gray trace shows detector/envelope output before
normalization; the channel-colored trace shows final output, both on the same
scale over two seconds. Source, detector, response, output, and mapping controls
are the same controls as the inspector. Inapplicable stages disappear for MIDI
and LFO inputs. This is a built-in control-signal editor, not a VST/audio plug-in
host, and it can remain open while the Signals dock is hidden.

## Inspector and development UI

Component preset/reset/copy/paste actions are grouped under **Component actions**
instead of competing with the parameter hierarchy. Parameter addresses and ranges
now come from the same descriptor used by inspector dragging, macros, and MIDI.

Development-mode builds expose **Dev > Design System**. The gallery uses the
current theme and actual shared controls, and includes iconography plus explicit
placeholders for brand, app icon, splash screen, and release checks. It is absent
from normal application mode and is not a separate user-facing settings surface.

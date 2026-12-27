# Record a performance

Click **Export settings** beside the red record circle in the transport bar to see
the preview and recording controls in Properties. On narrow windows the label is **Export**.
On macOS you can also choose **File → Export Settings…**.
The movie contains the clean visual output and the selected stereo audio source.
Notifications, the cursor, the editor and other windows stay out of the movie.
A sketch's own guides and axes are part of its image. Turn them off in the
inspector if you want an uninterrupted canvas.

1. Play a track. In development builds, select **Settings → Audio → Use system
   audio** if the demo generator is active. Check that the
   input level above the preview moves. If no samples arrive, Export warns you that
   the take is video only. A connected but silent source can still produce a
   silent audio track.
2. Under **Video**, choose **Source**. **Master** records the composition, including the
   Mixer layers, transitions and Master effects. Choose a named pane to record
   just that visualizer before Mixer effects, even if its layer is muted.
   A blank clip shows the scene background. The selection follows the instrument
   through clip launches and reordering. It leaves the audience source and
   stereo audio input unchanged.
3. Pick **Output size** or click the two **Pixels** fields to enter an exact
   width and height. Use the arrow beside the fields to swap width and height.
   **4K UHD** is 3840 × 2160, **DCI 4K** is 4096 × 2160 and **Portrait 4K**
   is 2160 × 3840. The default is **1920 × 1080 at 60 FPS**. Choose **30 FPS**
   for a lower automatic bitrate or **120 FPS** for high frame rate work.
   QuickTime may offer slow-motion editing at 120 FPS.
4. Under **Destination**, click **Choose folder…** to select or create a folder on your Mac or a
   connected drive. Export starts in **Movies** and remembers the folder you
   choose. Leave **File name** blank to use the local date and time, for
   example `Symphos 2026-12-26 17.05.42.mp4`. Repeat names get a number such
   as `Concert (2).mp4`. Existing movies are never overwritten.
5. Click the red circle beside Play/Pause. It becomes a stop square and
   the timer shows elapsed time. In Export settings, the
   playhead follows a rolling 4–12 second view of the take. Video shows frames sampled
   twice per second. Audio shows the peaks of the recorded stereo signal.
   These lanes monitor capture and do not appear in the movie.
6. Perform in **Macros** or **Session** with Properties open or closed.
   Click the red square to finish the take. Click **Saved** or
   reopen **Export settings**, then click **Show in Finder** to reveal the finished
   MP4. You can use it directly without saving again from QuickTime.

**Cmd+Shift+R** starts or stops a recording with the current Export settings
without leaving Macros. After stopping, expand **Take details** to check the timeline,
frame counts, audio drops and saved location. Warnings remain visible when collapsed.

## Balance detail and file size

Expand **Encoding** to choose a codec, quality or custom bitrate.
**HEVC** is the default. Choose **H.264** for broader playback compatibility.
Both use 256 kb/s stereo AAC and Rec.709 video color metadata. **Compact**,
**High** (default) and **Maximum** calculate the video target from the codec,
pixel count and frame rate. At 1080p60, High targets about 123 MB/min with
HEVC or 189 MB/min with H.264, including stereo audio. Actual size varies
with the image. The saved take shows its final size.

Choose **Quality → Custom bitrate** to set a fixed target from 1 to 180 Mbps
in 0.1 Mbps increments. That target stays fixed if you change frame size or
rate. Check the estimate before recording. Very low rates can blur moving
textures even in a 4K file.

Custom sizes must be even, between 64 and 4096 pixels per side, with at most
4096 × 2160 pixels total. The preview scales to fit. Recording renders at the
selected size independently of the editor window. **Full-resolution shaders**
is on by default. Supported visualizers including Spectrum Tunnel, Holographic
Knot and Caldera render at movie dimensions, keeping their sampling settings.
If frames are missed, try a lower frame rate or turn this off to use the
visualizer’s own resolution limit. That limit can soften detail.

## Get smoother captures

Check **FPS captured** and **Missed frames** during a short rehearsal. The
Frame delivery breakdown lists missed cadence ticks, busy GPU readbacks, full
encoder queues and missed encoder submissions. 120 FPS
allows 8.33 ms per frame. Display scheduling, competing applications, shader
compilation, sketch quality and the encoder can all limit live throughput. If
frames are missed, try 720p at 120 FPS or 1080p at 60 FPS. For intricate motion
on a 60 Hz display, check the measured capture rate before committing to a long
take. Opening the audience window is optional. For finer timing on fast
transients, choose **Settings → Analysis & Meters → Analysis rate → 120 Hz**.
This changes how often Symphos analyzes the sound. Export controls the movie
frame rate independently.

The app temporarily requests at least
the capture cadence and keeps the editor preference intact. The GPU composites
the layers before readback in a batched submission. The movie retains its
selected resolution and cadence. The Export monitor uses the encoded take’s
render texture while recording. A different audience source or canvas may
require an additional render. Up to three pending readbacks and a three-frame
encoder queue bound the work. The worker copies mapped rows directly into the
encoder's pixel pool, including padded rows. Timestamps stay on the requested
frame grid. A late frame holds the previous image until the next sample.
Offline rendering from an audio file remains future work.

Audio comes from the analysis worker before FFT gain, visual sensitivity and
modulation. These controls leave recorded levels alone. The encoder timestamps
continuous audio by sample count and preserves gaps after disconnects. A sample
rate change ends the take and saves what was captured. Opening a different
project, starting a new project, quitting or removing the selected instrument
also ends the take. Master continues through scene changes. Replacing the
whole scene ends a single-pane take and resets Source to Master.

## Verify locally

Run the dedicated Metal and AVFoundation test in isolation with
`cargo test --locked --features development --bin symphos live_scene_ -- --ignored --nocapture --test-threads=1`.
It synthesizes a short stereo score, analyzes those samples, alternates single
and layered output, and writes temporary landscape and portrait MP4s.
The test prints the path, frame count, misses and audio drops. It exercises the renderer and encoder directly.
The editor event loop, display and actual audio device can produce different
results. Use `ffprobe -v error -show_streams <movie>` to inspect the streams.

A separate editor test follows the development audio generator through the
analysis worker and performs two scene switches while the Macros dock is open.
Run it on macOS with
`cargo test --locked --features development --bin symphos record_across_editor_scene_switches -- --ignored --nocapture --test-threads=1`.
Both tests use the global audio tap and must be run serially.

To generate an editable project for the same performance, run
`cargo test --locked --features development --bin symphos export_performance_project -- --ignored --nocapture`.
Open the printed JSON path with **File → Open Project**. The project starts on
Parallax. Use the Layers monitor, then sweep **A ↔ B** in **Session → ••• → Performance looks** to change the
size of the knot. **Cmd+Option+Left/Right** steps through the four scenes.
The last scene fades to black as you move to B. The project uses your current
audio source. The test score stays in the movie.

### Native app soak

After building the development bundle, run the isolated native harness with
`python3 scripts/soak_macos.py --directory target/reliability/my-run --duration 3600`. Use a new directory. It exercises generated stereo audio, the editor, audience window, scene switches, multiple output sizes, and actual H.264/HEVC recordings. It writes one-second performance metrics, final recording counters, a project round-trip, and media verification results. The recordings are generated test content; use your normal project and audio connection for a physical-device qualification.

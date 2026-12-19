# Record a performance

Open **Export** in the bottom bar, or choose **File → Export Settings…** on macOS.
The movie contains the clean visual output and the selected stereo audio source.
Notifications, the cursor, the editor and other windows stay out of the movie.
A sketch's own guides and axes are part of its image. Turn them off in the
inspector if you want an uninterrupted canvas.

1. Play a track. In development builds, select **Settings → Audio → Use system
   audio** if the demo generator is active. Check that the
   level next to **Export** moves. If no samples arrive, Export warns you that
   the take is video only. A connected but silent source can still produce a
   silent audio track.
2. Use **Layers** on the left to choose the visualizers included in Master. Check the
   preview. **Follow active scene** keeps the same movie running through scene
   switches. Use a cut or fade from the last frame of the previous scene. To
   record just one pane, turn follow off, select the pane and stay in that scene.
3. Choose landscape, portrait, square or custom dimensions. **1080p at 120 FPS**
   is the default. For a vertical clip use **Portrait · phone**. Select
   **Record…**, choose a destination and wait for **Recording performance**.
4. Switch to **Macros** or **Mixer** to perform. The red dot on Export indicates capture.
   Return to **Export** and press **Stop & save** to finalize the MP4.
   **Show in Finder** reveals the saved movie.

**Cmd+Shift+R** starts or stops a recording with the current Export settings
without leaving Macros. The first press opens a save dialog. The second press
ends the take. Open Export afterward to check frame counts and audio drops.

Choose **H.264** for broad sharing compatibility or **HEVC** for more efficient
compression. Both use 256 kb/s stereo AAC and Rec.709 video color metadata.
**Compact**, **High** (default) and **Maximum** adjust the video bitrate. Maximum
favors fine particles, threads and moving textures. The estimated space per
minute uses the target bitrate, and actual file size varies with the image. The
previous file at a destination is replaced only after the new movie finishes.
Custom sizes must be even, between 64 and 4096 pixels per side, with at most
4096 × 2160 pixels total. Changing the window size leaves the recording canvas
alone. By default the recorder respects each sketch’s render quality.
**Full-resolution shaders** renders Spectrum Tunnel, Holographic Knot and the
Imagined Worlds effects at the exact movie dimensions. It keeps the sketch’s
sampling settings. Leave it off for maximum frame rate, or try it for sharper
detail and check the measured frame rate before recording a full take.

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

Recording uses the shared program render. The app temporarily requests at least
the capture cadence and keeps the editor preference intact. The GPU composites
the layers before readback in a batched submission. The movie retains its
selected resolution and cadence while the editor and audience previews display
the same rendered frame. Up to three pending readbacks and a three-frame
encoder queue bound the work. The worker copies mapped rows directly into the
encoder's pixel pool, including padded rows. Timestamps stay on the requested
frame grid. A late frame holds the previous image until the next sample.
Offline rendering from an audio file remains future work.

Audio comes from the analysis worker before FFT gain, visual sensitivity and
modulation. These controls leave recorded levels alone. The encoder timestamps
continuous audio by sample count and preserves gaps after disconnects. A sample
rate change ends the take and saves what was captured. Opening a different
project, starting a new project, quitting or removing a pinned source also ends
the take. With follow enabled, an empty scene shows the scene background.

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
Parallax. Use the Layers monitor, then sweep **A ↔ B** in **Scenes → Performance looks** to change the
size of the knot. **Cmd+Option+Left/Right** steps through the four scenes.
The last scene fades to black as you move to B. The project uses your current
audio source. The test score stays in the movie.

### Native app soak

After building the development bundle, run the isolated native harness with
`python3 scripts/soak_macos.py --directory target/reliability/my-run --duration 3600`. Use a new directory. It exercises generated stereo audio, the editor, audience window, scene switches, multiple output sizes, and actual H.264/HEVC recordings. It writes one-second performance metrics, final recording counters, a project round-trip, and media verification results. The recordings are generated test content; use your normal project and audio connection for a physical-device qualification.

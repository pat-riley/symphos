<p align="center">
  <img src="assets/macos/Symphos.svg" width="112" alt="Symphos release app icon">
</p>

# Symphos

Symphos turns the music playing on your computer into live visuals. Start with a frequency spectrum, a vibrating sand plate, or a sculpture made of filaments. Choose how it responds to sound, save the scene, and send a visualizer to a second display while you keep editing on the first.

[![macOS and Linux CI](https://github.com/pat-riley/symphos/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/pat-riley/symphos/actions/workflows/ci.yml)

![Symphos on macOS showing Spectral Bloom responding to system audio, with macros below the canvas and geometry controls on the right.](docs/images/symphos-workspace.jpg)

## Run Symphos

Symphos is available to build from source. The macOS app captures system playback on macOS 14.2 or later and can simultaneously capture selected mono or stereo hardware inputs. Apple Silicon has been tested locally. On Linux, Symphos captures system output and microphones through PipeWire 1.0 or later.

Install Rust 1.95 or newer, CMake 3.21 or newer, and a C++17 compiler. On macOS, install the Xcode command line tools. On Linux, install the native audio and graphics dependencies for your distribution. [macOS setup](docs/macos-development.md) · [Linux setup](docs/user-guide.md#linux-requirements)

~~~sh
git clone https://github.com/pat-riley/symphos.git
cd symphos
~~~

**macOS** — build and open the app bundle, then allow system audio recording when prompted.

~~~sh
./scripts/build-macos.sh
open target/macos/Symphos.app
~~~

**Linux** — launch from a terminal in your graphical desktop session.

~~~sh
cargo run --release --locked
~~~

## Try your first scene

1. Play a song and select **System audio** as the source. Watch the level meter to confirm capture. On macOS, **Settings → Audio → Retry capture** reconnects after a permission change.
2. Open the [Browser](docs/library.md) with the top-left icon. Click **Visualizers** and expand an instrument to see its presets. Drag **Frequency spectrum** to the center of a pane to replace it, or to an edge to add it alongside the current visualizer.
3. Add **Cymatics** alongside the spectrum to see the same sound move grains across a plate. Open its inspector to change the plate shape and material.
4. Open **Signals** to route audio to visualizers and create audio responses, LFOs, and MIDI sources for **Macros**. System audio is always available. Right-click to add a source and select interface inputs from its capture menu.
5. Open **Session** to reorder layers, choose blend modes and adjust opacity. Drag a channel header or Master into the pane layout. Inspect Master to set output resolution, frame rate, add and tune effects, and open a separate output window. Select a channel to edit its source and transforms in the inspector.
6. Open **Browser → Media** to import reusable photos, videos or GIFs. Drag an asset onto a pane or double-click it to add an Image or Video component. [Project media](docs/media.md) covers playback, framing and the portable Assets folder.
7. Save your project to keep the set. Launch looks from the **Scenes** grid, open the [audience window](docs/output-performance.md) to perform or [Export](docs/live-recording.md) to record high-quality H.264 or HEVC with stereo audio on macOS.

## Build a visualizer

The experimental package format lets authors distribute audio-reactive contour visualizers that users can install in an existing copy of Symphos. The **Tide Lace** example includes a package and a project, so you can test what happens to settings and macro mappings when the package is missing and later installed. Custom native simulations and GPU effects ship through reviewed source contributions. [Tide Lace example](examples/visualizers/tide-lace) · [Authoring guide](docs/visualizer-authoring.md) · [Package compatibility](docs/visualizer-packages.md)

## Contribute and maintain

- **Contribute a first change.** Pick a [good first issue](https://github.com/pat-riley/symphos/contribute) or report a reproducible bug using the [issue forms](https://github.com/pat-riley/symphos/issues/new/choose). The [contributor guide](CONTRIBUTING.md) covers the development workspace and checks.
- **Help maintain Symphos.** We welcome help reproducing audio and GPU issues on real hardware, reviewing visualizer submissions, and verifying releases. Introduce yourself with the area you can help with in [Discussions](https://github.com/pat-riley/symphos/discussions).
- **Share work and ideas.** Show a scene, ask a setup question, or discuss a visualizer before implementing it. [Community discussions](https://github.com/pat-riley/symphos/discussions) · [Roadmap](docs/roadmap.md)
- **Report a security issue privately.** [Security policy](SECURITY.md) · [Private vulnerability report](https://github.com/pat-riley/symphos/security/advisories/new)

## Reference

[User guide](docs/user-guide.md) · [Signals and routing](docs/signal-sources.md) · [Architecture](docs/architecture.md) · [Release verification](docs/releasing.md) · [Changelog](CHANGELOG.md)

Symphos is licensed under the [MIT License](LICENSE). Bundled libraries and media carry their own [third-party notices](THIRD_PARTY_NOTICES.md).

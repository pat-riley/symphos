# Contributing to Symphos

Symphos is a native standalone audio visualizer. Small, reviewable contributions
that improve creative workflows, responsiveness, and sustained playback are welcome.
See [the roadmap](docs/roadmap.md) before starting a larger feature.

For new visualizers, begin with [the authoring guide](docs/visualizer-authoring.md)
and [package architecture](docs/visualizer-packages.md). The separate experimental
SDK provides the app's numeric parameter contract and a manifest validator;
native submissions still require review and compilation into the app.

Read [the architecture](docs/architecture.md) before changing capture/analysis.
The existing [development process](docs/development-process.md) remains the guide
for staged review and compatibility. Keep PipeWire/audio callbacks free of
allocation, locks, logging and analysis work. Discuss broad public APIs before
building multiple implementations around them.

## Help maintain the project

To get involved, introduce yourself in [Discussions](https://github.com/pat-riley/symphos/discussions) with the platforms you can test or the subsystem you know. Useful first tasks include reproducing a capture issue, checking a visualizer against a saved project, or running the hardware checks in the [release guide](docs/releasing.md).

For bug triage, ask for **Settings → Help & About → Copy build info**, the platform, and the smallest project or steps that reproduce the problem. For pull requests, check the user-visible behavior, project compatibility, and test evidence. Changes to `main` go through a pull request with passing Linux and macOS CI and resolved review conversations.

## Build and run

Install stable Rust with rustfmt and Clippy, Python 3.11+, CMake 3.21+, and a C++ compiler.
macOS builds require Xcode command-line tools and target macOS 14.2+. Linux
builds require the PipeWire, EGL, Wayland, XKB, and X11 development packages
listed in `.github/workflows/ci.yml`. Audio capture must work independently of UI FPS.

```sh
./scripts/dev.sh             # Supervised, isolated development workspace
./scripts/dev.sh --demo-audio
./scripts/dev.sh --check     # Normal/development lint + tests
```

The dev workspace lives in `target/dev`; its projects, theme, and logs survive
rebuilds. Opening the packaged **Symphos Dev.app** directly on macOS also uses
the development workspace. Use `SYMPHOS_DEV_DIR` with a directly launched
development binary for an independent QA workspace. Never overwrite a user's working project to test
migration, reset, factory content, or recovery. Keep runtime data and generated
build caches out of commits.

## Verify a change

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo clippy --workspace --all-targets --features development --locked -- -D warnings
cargo test --workspace --all-targets --features development --locked
python3 -m unittest discover -s scripts/tests
```

On macOS set `MACOSX_DEPLOYMENT_TARGET=14.2`. Native GPU/encoder/power tests are
explicitly ignored in headless CI: run relevant ones on real hardware and
record the command, OS/GPU, resolution, build mode, and result. See
[release verification](docs/releasing.md) and [output/performance controls](docs/output-performance.md).

For rendering/audio hot paths, report frame-time tails and capture drops,
not just average FPS. Exercise silence, resize, pause/resume, scene changes,
multiple open windows, and output while the editor is minimized. Keep histories,
readback queues, caches, and particle budgets bounded. Tests should check observable
behavior or a meaningful regression, not repeat implementation details.

## Conventions

- Use the shared parameter controls, gradient picker, dropdown styles, and inspector
  groups. Controls need names, ranges, reset defaults, and useful hover help.
- Parameter and component IDs are persistent addresses. Changing their semantics
  needs migration/validation tests. Keep old creative documents readable.
- Save only creative recipes; never serialize GPU resources, simulation history,
  device handles, window placement, or credentials into shared presets.
- Document user-visible behavior, validation, limits, and compatibility in the PR.
- Keep third-party source notices intact. Review `assets/licenses` and the license
  collector when updating dependencies. The small pinned eframe patch has its
  own maintenance notes in `vendor/eframe/SYMPHOS_PATCH.md`.

Original contributions use the repository's MIT license. Vendored libraries and
external media keep their own licenses and attribution; do not submit unlicensed
presets, music, fonts, images, or code.

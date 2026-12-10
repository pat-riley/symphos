# Symphos visualizer SDK (experimental)

Dependency-light package manifest, settings-envelope and numeric parameter
contracts. The desktop uses `ParameterSpec` directly for inspector, macro and
MIDI behavior and validated core/studio/season manifests for the browser.

```sh
cargo test -p symphos-visualizer-sdk
cargo run -p symphos-visualizer-sdk --bin symphos-visualizer-check -- crates/symphos-visualizer-sdk/examples/manifest.json
```

The checker reads a bounded manifest and validates metadata only. It installs,
executes and authorizes nothing. The native desktop requires reviewed compiled
factories; `wgsl` metadata is reserved and its runtime is not implemented.
`SettingsEnvelope` is a future persistence contract; legacy desktop projects
do not yet use it.

This crate is independently buildable and contains no egui, wgpu, device capture,
network or desktop dependencies. It is a Rust source/JSON contract, not a native
binary ABI, stable public SDK promise or complete renderer host.

See `docs/visualizer-authoring.md` and `docs/visualizer-packages.md` in the Symphos
repository for present integration and staged runtime work.

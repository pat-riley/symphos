# Symphos eframe patch

Upstream: eframe 0.36.1, crates.io package; source commit
4c1f2fae95475a40e524884ebb298bcb1714b08e. License: MIT OR Apache-2.0.
The crate source is preserved here because the patch must work in reproducible
CI/release builds without modifying a developer's Cargo registry.

Local changes (9 December 2026):

- `WinitApp::requires_hidden_ui` defaults to false; WGPU implements
  it from the current viewport graph and existing visibility predicate.
- `run.rs` does not clamp a hidden parent's repaint to 100 ms while a visible
  immediate child depends on that parent.
- The WGPU renderer skips its minimized-window sleep in the same situation.
- `App::requires_ui_when_hidden` defaults to false. Symphos opts in only during
  recording, so video capture continues even when every window is hidden. WGPU
  still skips native presentation for hidden windows and runs offscreen rendering.
- If recording is inactive and every dependent child is hidden/minimized/occluded, upstream idle protection
  remains in force. Independently rendering deferred viewports do not bypass it.

Native reproduction: open Output Window, keep it visible, minimize the editor.
Before the patch the output trace falls to approximately 8–9 FPS. The release
verification report records the after-patch measurement. Do not remove this patch
until a framework upgrade passes that same minimized-editor playback check.

The rest of the crate is unchanged. The packaged normalized Cargo manifest is
used; `.cargo-ok`, Cargo cache/VCS bookkeeping and the crate's own lock file are
excluded. Workspace Cargo.lock pins all dependencies.

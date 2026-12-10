## Behavior

Describe the problem and the resulting user-visible change. Link the issue and
include screenshots or a short recording for meaningful UI changes.

## Verification

- [ ] Formatting and Clippy pass for normal and development builds
- [ ] Relevant Rust and Python tests pass (`CONTRIBUTING.md`)
- [ ] Creative documents/presets retain their behavior, or migration is documented
- [ ] Native GPU/audio checks run when relevant; hardware and limitations listed
- [ ] Rendering changes tested at small/large windows and output resolution
- [ ] Hot-path performance evidence includes frame-time tails and capture drops

## Limits / release impact

State untested hardware, manual release gates, dependency/license changes, and
any remaining risks. Distinguish automated checks from observed native behavior.

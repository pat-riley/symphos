# Imagined worlds and Cymatics

Open **+ → Imagined Worlds** to add Asterion or Undertow. These are
original procedural sculptures with three forms each, not imported videos or
variations of the existing spectrum renderer. Their resting geometry is artistic;
measured audio deforms local structure. They do not estimate a song's key, model
real organisms or claim calibrated physical behavior.

- **Asterion:** repeated spatial folds grow coral-like branches, crystalline
  recursion or orbital seeds. Different frequency regions act on successive
  generations. Structure is bounded to six generations.
- **Undertow:** a perforated membrane passes through a tidal aperture, becomes a
  gyroid reef or folds into twin vortices. Angular frequency energy stretches the
  surface; internal flow is independent of camera motion.

Each exposes the shared gradient editor, local frequency range and response,
attack/release, material roughness, reflections, rim light, opacity and glow.
The common camera supplies named views, auto-orbit, independent wobble/pan,
trackball dragging, right/Shift-drag panning, scroll zoom and orthographic projection
borrowed from Cymatics. Double-click resets
framing and stops automatic camera motion. Numeric controls map to scene macros
and A/B looks using the existing conventions. Input selection remains per pane.

The shader uses a bounded ray count and an internal long-edge budget of
640/960/1440 pixels (Draft/Balanced/Fine). Audience/recording canvas dimensions do
not change when internal quality changes. Balanced is the default; large displays
and dense recursive structures should be measured on the intended hardware.
Persistent resources resize only when their target/format changes and are released
when switching away from a type. No geometry, history or GPU state is serialized.

**Library → Scene packs → Imagined worlds** includes Alien Orchard
and Tidal Paradox. Each supplies four mapped macros and prepared A/B looks. Adding
one retains existing scenes. Cathedral and Choir of Ice have been retired from the creation catalog; existing saved projects still load. The factory library has eight original scenes. The Performance studies collection adds three more.

## Cymatics refinements

Cymatics separates **Pattern transition ms** from the amplitude attack/release.
It blends the spatial energy distribution while preserving the global vibration
envelope, so new musical content can melt between figures without pumping the
whole plate's level. Zero restores immediate pattern changes. Force softness
widens the transport-gradient stencil without blurring the displayed nodal field.
Agitation fluidity blends raw grain kicks with smooth, deterministic motion;
silence and pause still stop new agitation/recycling.

Five starting looks cover settled gold sand, an ink atlas, luminous tide,
interference garden and prismatic nodes. They preserve camera framing and particle
quality and replace other Cymatics settings. Higher mode emphasis is an explicit
artistic reweighting: zero keeps the original physical modal amplitude ratios;
higher values expose finer structures without synthesizing new source audio.

Surface mesh density is increased for smoother silhouettes, circular boundaries
are antialiased, and color, surface finish and lighting controls are grouped.
Grains can optionally overlay wave/interference surfaces and use speed-based
color, borrowing useful layering and color controls from the particle modules.
The overlay uses the same flat-coordinate grain transport; it does not simulate
sand sliding downhill over the displayed displaced surface. Thin-plate modes and
approximate grain transport retain their existing modeling limitations.

Older projects retain existing module identities and macro-bank indices. New types
append to the schema; complete legacy component sets upgrade with defaults.
Malformed/incomplete component sets remain invalid.

## Reproducing the native visual check

```sh
MACOSX_DEPLOYMENT_TARGET=14.2 SYMPHOS_IMAGINED_PREVIEWS=/tmp/symphos-imagined-previews cargo test --features development imagined_worlds_and_cymatics_contact_sheets -- --ignored --nocapture
```

This uses measured test audio, native GPU validation and actual offscreen output
for all nine forms and five Cymatics starting looks. It checks nontrivial output
and distinct images, writes previews when requested and reports render/readback
timings. It needs native graphics access. Frame-perfect output, external displays
and sustained memory/cadence behavior still require the release hardware gates.

## Performance studies

Brass Tapestry uses the new Woven knot Filament sculpture, with dense antialiased threads and copper-to-teal color. Prismatic Chamber uses Holographic Knot’s Crystal lattice standing waves with adjustable node width and phase. Violet Transit uses the axial history mapping in Spectrum Tunnel’s double helix. All three have four pre-mapped creative controls and two performance looks. Holographic Knot also includes Twin helices and Quasicrystal forms. Near-side pressure now absorbs farther light to give the field layered depth.

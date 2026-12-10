# Imagined worlds and Cymatics verification

Local native Metal checks on the same M4 Pro / 24 GiB / macOS 26.6.1 host described
in the main report. Generated measured test audio; no user audio/media was used.
These are practical development checks with other desktop activity on the host.

All nine Cathedral/Asterion/Undertow forms and all five Cymatics starting looks
rendered nontrivial, distinct images with GPU validation enabled. The native test
saved actual 640×360 output/readback previews and reported steady timings after
warmup. [Raw form results](imagined-forms.txt) include all fourteen views. The
slowest measured form p95 was Asterion's branching form at 6.80 ms in that run.
This run preceded the final independent projection option and spectral-neighborhood
packing refinement; it is evidence for the fields/starting looks, not a blanket
performance guarantee for every setting or final configuration.

All nine factory scenes subsequently rendered from their actual recipes, including
the updated frequency-neighborhood response and three new A/B macro sets. Shipped
previews for Choir of Ice, Alien Orchard and Tidal Paradox come from those renders.
[Raw scene results](nine-scene-rendering.txt): new-scene p95 values were 2.88, 4.07
and 2.60 ms respectively at 640×360, including GPU wait/readback. Centripetal Silk's
p95 was 17.75 ms; its CPU thread geometry still needs a budget at higher complexity.
The scene run preceded the final projection UI option (default perspective is
unchanged). Internal ray-march quality is bounded to 640/960/1440 long-edge pixels;
canvas dimensions are separate. These timings do not establish 4K/60 FPS.

Regression coverage includes complete nineteen-component project migration,
unchanged existing settings/macro indices, scene/preset roundtrips, bounded macro
fields, audio response/silence/source resets, and spatial-pattern blending without
pumping global Cymatics energy. Existing legacy six-through-eighteen migration
fixtures now explicitly omit the three new types. Malformed sets remain invalid.

Native layout/interaction and final checks are recorded in the PR. External-display,
long-duration memory/cadence, permission and signed release gates remain open.

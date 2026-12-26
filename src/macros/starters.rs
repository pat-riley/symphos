//! Instrument controls in controller order. Companion parameters share a knob.
//! The inspector coverage test checks these ranges against the actual controls.
use super::*;
use crate::modules::ModulePane;
use scene::SceneMacros;
use signals::guided::Kind;

const LEGACY_ROLES: [(&str, [u8; 3]); 6] = [
    ("Drive", [255, 161, 61]),
    ("Motion", [58, 212, 202]),
    ("Shape", [188, 148, 255]),
    ("Spread", [100, 187, 250]),
    ("Light", [255, 216, 88]),
    ("Detail", [243, 136, 178]),
];

fn names(kind: ModuleKind) -> &'static [&'static str] {
    use ModuleKind::*;
    match kind {
        Waterfall => &[
            "Peak height",
            "History",
            "Peak lean",
            "Footprint",
            "Input gain",
            "Trail fade",
        ],
        Spectrum => &[
            "Gain",
            "Fall time",
            "Rise time",
            "Bar gap",
            "Brightness",
            "Glow & taper",
        ],
        Waveform => &[
            "Amplitude",
            "Sweep time",
            "Trigger",
            "Line weight",
            "Trace light",
            "Trace glow",
        ],
        Spectrogram => &[
            "Gain",
            "History",
            "Smoothing",
            "Noise floor",
            "Intensity",
            "Glow",
        ],
        Oscilloscope => &[
            "Amplitude",
            "Timebase",
            "Trigger",
            "Line weight",
            "Grid",
            "Afterglow",
        ],
        Stereometer => &["Intensity", "Persistence", "Trace decay", "Dot size"],
        Veroni => &[
            "Point dance",
            "Drift & wake",
            "Swirl",
            "Clustering",
            "Cell glow",
            "Edge width",
        ],
        Strata => &[
            "Echo lift",
            "Layer speed",
            "Weave",
            "Cloud width",
            "Glow",
            "Relief",
        ],
        Flux => &[
            "Impact",
            "Turbulence",
            "Vortex",
            "Expansion",
            "Radiance",
            "Trails",
        ],
        Sphere => &[
            "Displacement",
            "Decay",
            "Pole twist",
            "Radius",
            "Contrast",
            "Line width",
        ],
        Cylinder => &[
            "Displacement",
            "Decay",
            "Flare & twist",
            "Radius",
            "Contrast",
            "Line width",
        ],
        Rings => &[
            "Pulse",
            "Orbit",
            "Sway",
            "Fan out",
            "Brightness",
            "Ring weight",
        ],
        Rings2 => &[
            "Pulse",
            "Orbit",
            "Braid",
            "Spacing",
            "Brightness",
            "Ring weight",
        ],
        Resonance => &[
            "Ripples",
            "Layer flow",
            "Petal curl",
            "Opening",
            "Petal light",
            "Band depth",
        ],
        Orbital => &[
            "Orb pulse",
            "Impulse",
            "Gravity",
            "Spacing",
            "Brightness",
            "Trails",
        ],
        Milkdrop => &[
            "Beat gain",
            "Speed",
            "Warp",
            "Echo zoom",
            "Wave light",
            "Feedback",
        ],
        Cymatics => &[
            "Excitation",
            "Agitation",
            "Wave scale",
            "Node width",
            "Brightness",
            "Grain size",
        ],
        ParticleWaves => &[
            "Scatter",
            "Current",
            "Twist",
            "Wave width",
            "Brightness",
            "Particle size",
        ],
        SpectralBloom => &[
            "Scatter",
            "Drift",
            "Curl & bend",
            "Expansion",
            "Brightness",
            "Cloud",
        ],
        Filament => &[
            "Reach",
            "Flow",
            "Fold",
            "Separation",
            "Brightness",
            "Thread width",
        ],
        Asterion => &[
            "Deformation",
            "Flow",
            "Recursion",
            "Scale",
            "Field glow",
            "Branch width",
        ],
        Undertow => &[
            "Swell",
            "Current",
            "Twist",
            "Scale",
            "Reflections",
            "Wave edge",
        ],
        Tunnel => &[
            "Audio drive",
            "Flight speed",
            "Spiral",
            "Radius",
            "Gate glow",
            "Bar width",
        ],
        Hologram => &[
            "Deformation",
            "Phase speed",
            "Torsion",
            "Scale",
            "Field glow",
            "Node width",
        ],
        Magno2 => &[
            "Hit force",
            "Core motion",
            "Spin",
            "Core radius",
            "Exposure",
            "Streaks",
        ],
        Aurelia => &[
            "Contraction",
            "Rise",
            "Reflection",
            "Spread",
            "Exposure",
            "Rim relief",
        ],
        Floraison => &[
            "Band response",
            "Growth",
            "Petal curl",
            "Bloom",
            "Exposure",
            "Veins",
        ],
        Plume => &[
            "Bass surge",
            "Eddies",
            "Meander",
            "Width",
            "Exposure",
            "Stroke length",
        ],
        Caldera => &[
            "Bass pull",
            "Collapse",
            "Fold & twist",
            "Throat",
            "Exposure",
            "Dispersion",
        ],
        Cymatics2 => &[
            "Hit lift",
            "Fluidity",
            "Mode travel",
            "Color spread",
            "Exposure",
            "Contours",
        ],
        Image => &["Zoom", "Rotation", "Pan X", "Pan Y", "Opacity"],
        Video => &["Zoom", "Playback", "Pan X", "Pan Y", "Opacity", "Rotation"],
        Cathedral | External => &[],
    }
}

pub(super) fn rename_legacy(slot: &mut Slot, kind: ModuleKind) {
    if let Some(i) = slot.starter.map(usize::from)
        && let Some(name) = names(kind).get(i)
        && slot.name.as_deref() == Some(LEGACY_ROLES[i].0)
    {
        slot.name = Some((*name).into());
    }
}

fn param(field: &str, label: &str, min: f64, max: f64, default: f64) -> ParameterSpec {
    ParameterSpec {
        field: field.into(),
        label: label.into(),
        min,
        max,
        safe_min: min,
        safe_max: max,
        default,
        scale: 1.,
        integer: false,
        logarithmic: false,
    }
}
fn log(mut p: ParameterSpec) -> ParameterSpec {
    p.logarithmic = true;
    p
}
fn integer(mut p: ParameterSpec) -> ParameterSpec {
    p.integer = true;
    p
}

pub(crate) fn controls(kind: ModuleKind) -> Vec<(usize, ParameterSpec)> {
    use ModuleKind::*;
    match kind {
        Waterfall => vec![
            (0, param("height", "Height", 0.0, 2.0, 0.85)),
            (1, log(param("seconds", "History s", 0.1, 30.0, 2.0))),
            (2, param("lean", "Peak lean", -1.0, 1.0, 0.0)),
            (3, param("length_x", "Length X", 0.25, 10.0, 1.0)),
            (4, param("frequency.gain", "Gain dB", -24., 36., 0.)),
            (3, param("length_y", "Length Y", 0.25, 10.0, 1.0)),
            (5, param("trail_fade", "Trail falloff", 0.0, 1.0, 0.0)),
            (0, param("peak_curve", "Height curve", -1.0, 1.0, 0.0)),
        ],
        Spectrum => vec![
            (0, param("frequency.gain", "Gain dB", -24.0, 36.0, 0.0)),
            (
                1,
                param("band_response.fall_ms", "Fall ms", 0.0, 1500.0, 210.0),
            ),
            (
                2,
                param("band_response.rise_ms", "Rise ms", 0.0, 500.0, 42.0),
            ),
            (3, param("bar_gap", "Gap %", 0.0, 90.0, 15.0)),
            (
                4,
                param("appearance.brightness", "Brightness", 0.1, 2.0, 1.0),
            ),
            (5, param("appearance.glow", "Glow", 0.0, 1.0, 0.0)),
            (5, param("appearance.taper", "Bar taper", 0.0, 1.0, 0.0)),
        ],
        Waveform => vec![
            (0, log(param("amplitude", "Amplitude", 0.1, 10.0, 1.0))),
            (1, log(param("speed_ms", "Across ms", 10.0, 500.0, 250.0))),
            (2, param("trigger_level", "Threshold", -1.0, 1.0, 0.0)),
            (3, param("thickness", "Line px", 0.5, 4.0, 1.2)),
            (
                4,
                param("appearance.brightness", "Brightness", 0.1, 2.0, 1.0),
            ),
            (5, param("appearance.glow", "Glow", 0.0, 1.0, 0.0)),
        ],
        Spectrogram => vec![
            (0, param("frequency.gain", "Gain dB", -24.0, 36.0, 0.0)),
            (1, log(param("seconds", "History s", 0.1, 30.0, 8.0))),
            (
                2,
                integer(param(
                    "frequency.frequency_smoothing",
                    "Freq. smooth",
                    0.0,
                    8.0,
                    0.0,
                )),
            ),
            (
                3,
                param("appearance.fade_floor", "Fade floor", 0.0, 0.5, 0.0),
            ),
            (
                4,
                param("appearance.brightness", "Brightness", 0.1, 2.0, 1.0),
            ),
            (5, param("appearance.glow", "Glow", 0.0, 1.0, 0.0)),
        ],
        Oscilloscope => vec![
            (0, log(param("amplitude", "Amplitude", 0.1, 10.0, 1.0))),
            (1, log(param("timebase_ms", "Across ms", 1.0, 100.0, 20.0))),
            (2, param("trigger_level", "Threshold", -1.0, 1.0, 0.0)),
            (3, param("thickness", "Line px", 0.5, 4.0, 1.4)),
            (
                4,
                param("grid_detail.opacity", "Grid opacity", 0.0, 1.0, 0.28),
            ),
            (5, param("afterglow_opacity", "Afterglow", 0.03, 0.5, 0.16)),
        ],
        Stereometer => vec![
            (0, param("intensity", "Intensity", 0.1, 1.0, 0.9)),
            (
                1,
                log(param("window_ms", "Persistence ms", 20.0, 250.0, 120.0)),
            ),
            (2, param("fade", "Trace decay", 0.2, 5.0, 1.6)),
            (3, param("dot_size", "Size px", 1.0, 5.0, 2.2)),
        ],
        Veroni => vec![
            (0, param("dance", "Dance", 0.0, 2.0, 1.0)),
            (1, param("drift", "Drift", 0.0, 1.0, 0.55)),
            (2, param("swirl", "Swirl", 0.0, 1.0, 0.45)),
            (3, param("clustering", "Clustering", 0.0, 1.0, 0.65)),
            (4, param("glow", "Glow", 0.0, 1.0, 0.55)),
            (5, param("edge_width", "Edge width", 0.25, 4.0, 1.25)),
            (0, param("point_pulse", "Point response", 0.0, 3.0, 0.88)),
            (1, param("wake", "Light trails", 0.0, 1.0, 0.58)),
        ],
        Strata => vec![
            (0, param("resonance", "Echo wave", 0.0, 2.0, 0.9)),
            (1, param("speed", "Motion speed", 0.0, 2.0, 0.7)),
            (2, param("twist", "Layer twist", 0.0, 1.0, 0.18)),
            (3, param("spread", "Cloud spread", 0.1, 1.0, 0.85)),
            (4, param("glow", "Glow", 0.0, 1.0, 0.25)),
            (5, param("relief", "Relief", 0.0, 3.0, 1.24)),
            (0, param("lift", "Lift", -1.0, 1.0, 0.45)),
            (2, param("weave", "Cross threads", 0.0, 1.0, 0.82)),
        ],
        Flux => vec![
            (0, param("impact", "Impact", 0.0, 2.0, 0.65)),
            (1, param("speed", "Simulation speed", 0.0, 2.0, 1.0)),
            (2, param("swirl", "Swirl", -3.0, 3.0, 0.64)),
            (3, param("expansion", "Base expansion", 0.35, 2.0, 1.0)),
            (4, param("brightness", "Brightness", 0.0, 2.0, 1.0)),
            (5, param("trails", "Trail length", 0.0, 1.0, 0.22)),
            (1, param("turbulence", "Turbulence", 0.0, 2.0, 0.65)),
            (2, param("gravity", "Vertical pull", -1.0, 1.0, 0.0)),
        ],
        Sphere => vec![
            (0, param("displacement", "Displacement", 0.0, 2.0, 0.65)),
            (1, param("frequency.decay", "Decay dB/s", 6., 96., 78.)),
            (2, param("twist", "Twist °", -360.0, 360.0, 35.0)),
            (3, param("radius", "Radius", 0.2, 2.0, 1.0)),
            (4, param("brightness", "Brightness", 0.0, 2.0, 1.6)),
            (5, param("line_width", "Line width px", 0.3, 3.0, 0.85)),
            (4, param("contrast", "Color contrast", 0.25, 4.0, 1.0)),
            (2, param("pole_taper", "Pole taper", 0.1, 4.0, 1.0)),
        ],
        Cylinder => vec![
            (0, param("displacement", "Displacement", 0.0, 2.0, 0.65)),
            (1, param("frequency.decay", "Decay dB/s", 6., 96., 78.)),
            (2, param("twist", "Twist °", -360.0, 360.0, 35.0)),
            (3, param("radius", "Radius", 0.2, 2.0, 1.0)),
            (4, param("brightness", "Brightness", 0.0, 2.0, 1.6)),
            (5, param("line_width", "Line width px", 0.3, 3.0, 0.85)),
            (4, param("contrast", "Color contrast", 0.25, 4.0, 1.0)),
            (
                2,
                param("cylinder.top_radius", "Top radius ×", 0.0, 3.0, 1.0),
            ),
        ],
        Rings => vec![
            (0, param("amplitude", "Radial movement", 0.0, 2.0, 0.9)),
            (1, param("motion_speed", "Orbit °/s", -90.0, 90.0, 8.0)),
            (2, param("sideways", "Sideways movement", 0.0, 2.0, 0.22)),
            (3, param("spacing", "Ring spacing", 0.0, 0.4, 0.1)),
            (4, param("brightness", "Brightness", 0.0, 3.0, 1.2)),
            (5, param("thickness", "Line width px", 0.5, 5.0, 1.4)),
            (0, param("pulse_amount", "Level pulse", 0.0, 0.6, 0.2)),
            (3, param("fan", "Orbit spread °", 0.0, 360.0, 180.0)),
        ],
        Rings2 => vec![
            (0, param("amplitude", "Radial movement", 0.0, 2.0, 0.9)),
            (1, param("motion_speed", "Orbit °/s", -90.0, 90.0, 8.0)),
            (2, param("sideways", "Sideways movement", 0.0, 2.0, 0.22)),
            (3, param("spacing", "Ring spacing", 0.0, 0.4, 0.1)),
            (4, param("brightness", "Brightness", 0.0, 3.0, 1.2)),
            (5, param("thickness", "Line width px", 0.5, 5.0, 1.4)),
            (0, param("pulse_amount", "Level pulse", 0.0, 0.6, 0.2)),
            (2, param("braid_depth", "Weave depth", 0.0, 0.9, 0.36)),
        ],
        Resonance => vec![
            (0, param("audio_expand", "Audio expansion", 0.0, 1.5, 0.22)),
            (1, param("flow", "Layer flow Hz", -0.5, 0.5, 0.045)),
            (2, param("curl", "Petal curl", -1.0, 1.0, 0.56)),
            (3, param("opening", "Shell coverage", 0.1, 1.0, 1.0)),
            (4, param("brightness", "Brightness", 0.0, 3.0, 1.3)),
            (
                5,
                param("spectrum_depth", "Spectrum movement", 0.0, 1.0, 0.35),
            ),
            (0, param("audio_ripple", "Audio ripples", 0.0, 0.5, 0.12)),
            (4, param("spectrum_light", "Spectrum light", 0.0, 2.0, 0.55)),
        ],
        Orbital => vec![
            (0, param("orb_audio_size", "Audio size", 0.0, 2.0, 1.2)),
            (
                1,
                param("simulation_speed", "Simulation speed", 0.0, 2.0, 1.0),
            ),
            (2, param("orb_gravity", "Center spring", 0.0, 60.0, 14.0)),
            (3, param("spacing", "Geometric spacing", 0.0, 3.0, 1.3)),
            (4, param("brightness", "Overall brightness", 0.0, 3.0, 0.7)),
            (5, param("trails", "Trail half-life s", 0.0, 0.8, 0.09)),
            (0, param("audio_force", "Audio force", 0.0, 2.0, 0.97)),
            (1, param("orb_audio_kick", "Audio impulse", 0.0, 4.0, 2.2)),
        ],
        Milkdrop => vec![
            (0, param("audio_gain", "Audio gain", 0.0, 4.0, 1.0)),
            (1, param("speed", "Speed", 0.0, 3.0, 1.0)),
            (2, param("warp", "Warp", -2.0, 2.0, 0.0)),
            (3, param("echo_zoom", "Echo zoom", -1.0, 1.0, 0.0)),
            (4, param("brightness", "Brightness", -2.0, 2.0, 0.0)),
            (5, param("feedback", "Feedback", -0.25, 0.05, 0.0)),
            (0, param("sensitivity", "Beat sensitivity", 0.0, 3.0, 1.0)),
            (4, param("wave_alpha", "Wave opacity", -1.0, 1.0, 0.0)),
        ],
        Cymatics => vec![
            (0, param("gain", "Excitation gain", 0.0, 240.0, 40.0)),
            (1, param("agitation", "Vibration agitation", 0.0, 0.5, 0.06)),
            (2, param("wave_scale", "Interference scale", 0.2, 4.0, 1.0)),
            (
                3,
                param("node_width", "Nodal line width", 0.005, 0.3, 0.075),
            ),
            (4, param("brightness", "Brightness", 0.1, 3.0, 1.0)),
            (5, param("grain_size", "Grain size px", 0.4, 6.0, 1.2)),
            (0, param("damping", "Damping ratio", 0.005, 0.3, 0.035)),
            (1, param("turbulence", "Artistic turbulence", 0.0, 3.0, 0.3)),
        ],
        ParticleWaves => vec![
            (0, param("audio_scatter", "Audio scatter", 0.0, 6.0, 1.5)),
            (1, param("motion_speed", "Flow speed", 0.0, 3.0, 1.0)),
            (2, param("twist", "Twist", -2.0, 2.0, 0.15)),
            (3, param("width", "Width", 1.0, 12.0, 5.5)),
            (4, param("brightness", "Brightness", 0.0, 4.0, 0.85)),
            (5, param("size", "Radius px", 0.3, 8.0, 1.6)),
            (
                0,
                param("return_strength", "Return strength", 0.5, 30.0, 9.0),
            ),
            (1, param("turbulence", "Flow detail", 0.1, 6.0, 1.3)),
        ],
        SpectralBloom => vec![
            (0, param("audio_scatter", "Audio scatter", 0.0, 6.0, 1.5)),
            (1, param("drift", "Drift strength", 0.0, 3.0, 0.3)),
            (2, param("bloom.curl", "Curl", 0.0, 3.0, 0.45)),
            (
                3,
                param("bloom.expansion", "Echo expansion", -0.5, 0.5, 0.06),
            ),
            (4, param("brightness", "Brightness", 0.0, 4.0, 0.85)),
            (
                5,
                param("bloom.cloud", "Dissolve to particles", 0.0, 0.8, 0.22),
            ),
            (2, param("bloom.bend", "Strand bend", -4.0, 4.0, 1.1)),
            (
                0,
                param("return_strength", "Return strength", 0.5, 30.0, 9.0),
            ),
        ],
        Filament => vec![
            (0, param("spectrum_reach", "Spectrum reach", 0.0, 2.5, 0.32)),
            (1, param("drift", "Flow speed", 0.0, 1.0, 0.38)),
            (2, param("fold", "Fold amount", 0.0, 0.75, 0.32)),
            (3, param("spread", "Separation", 0.0, 1.5, 0.55)),
            (4, param("brightness", "Brightness", 0.0, 2.0, 1.15)),
            (5, param("line_width", "Thread width px", 0.3, 4.0, 1.25)),
            (0, param("audio_bend", "Spectrum bend", 0.0, 1.0, 0.5)),
            (3, param("audio_expand", "Audio expansion", 0.0, 0.6, 0.18)),
        ],
        Asterion | Undertow => vec![
            (0, param("reactivity", "Audio deformation", 0.0, 2.0, 1.4)),
            (1, param("flow", "Internal flow", 0.0, 2.0, 0.35)),
            (2, param("twist", "Twist", -3.0, 3.0, 0.7)),
            (3, param("scale", "Sculpture scale", 0.3, 1.4, 1.0)),
            (4, param("brightness", "Brightness", 0.0, 4.0, 1.85)),
            (
                5,
                param("thickness", "Wall / branch thickness", 0.025, 0.22, 0.07),
            ),
            if kind == Asterion {
                (2, param("complexity", "Structure", 3., 6., 5.))
            } else {
                (4, param("specular", "Reflections", 0., 2., 0.7))
            },
            (4, param("glow", "Field glow", 0.0, 3.0, 0.8)),
            (5, param("rim", "Edge light", 0.0, 2.0, 0.65)),
        ],
        Tunnel => vec![
            (0, param("reactivity", "Audio drive", 0.0, 2.0, 1.4)),
            (1, param("flow", "Flight speed", 0.0, 2.0, 0.35)),
            (2, param("twist", "Spiral", -3.0, 3.0, 0.7)),
            (3, param("scale", "Tunnel radius", 0.3, 1.4, 1.0)),
            (4, param("brightness", "Brightness", 0.0, 4.0, 1.85)),
            (5, param("thickness", "Bar width", 0.025, 0.22, 0.07)),
            (4, param("glow", "Field glow", 0.0, 3.0, 0.8)),
            (2, param("complexity", "Gate density", 3., 9., 5.)),
        ],
        Hologram => vec![
            (0, param("reactivity", "Audio deformation", 0.0, 2.0, 1.4)),
            (1, param("flow", "Phase speed", 0.0, 2.0, 0.35)),
            (2, param("twist", "Torsion", -3.0, 3.0, 0.7)),
            (3, param("scale", "Sculpture scale", 0.3, 1.4, 1.0)),
            (4, param("brightness", "Brightness", 0.0, 4.0, 1.85)),
            (5, param("thickness", "Node width", 0.025, 0.22, 0.07)),
            (4, param("glow", "Field glow", 0.0, 3.0, 0.8)),
            (2, param("complexity", "Wave number", 3., 9., 5.)),
        ],
        Magno2 => vec![
            (0, param("drive", "Audio drive", 0.0, 2.0, 1.0)),
            (1, param("motion", "Core motion", 0.0, 3.0, 1.0)),
            (2, param("spin", "Spin", -2.5, 2.5, 1.0)),
            (3, param("radius", "Core radius", 0.06, 0.4, 0.185)),
            (4, param("brightness", "Exposure", 0.0, 3.0, 1.0)),
            (5, param("trails", "Tracer time (s)", 0.0, 3.5, 0.75)),
            (0, param("kick", "Hit force", 0.0, 2.5, 1.0)),
            (5, param("streak", "Streak length", 0.0, 3.0, 0.94)),
        ],
        Aurelia => vec![
            (0, param("drive", "Audio drive", 0.0, 2.0, 1.0)),
            (1, param("rise", "Rise speed", 0.0, 3.0, 1.0)),
            (2, param("lobe", "Inner reflection", 0.0, 1.6, 0.86)),
            (3, param("spread", "Spread", 0.0, 1.4, 0.79)),
            (4, param("exposure", "Exposure", 0.0, 3.0, 1.0)),
            (5, param("rim", "Rim light", 0.0, 2.0, 0.9)),
            (0, param("pulse", "Contraction", 0.0, 1.8, 0.82)),
            (5, param("imprint", "Band relief", 0.0, 2.0, 1.0)),
        ],
        Floraison => vec![
            (0, param("drive", "Band response", 0.0, 2.0, 1.0)),
            (1, param("rise", "Rise speed", 0.0, 3.0, 1.0)),
            (2, param("curl", "Curl", -1.0, 2.0, 0.8)),
            (3, param("bloom", "Bloom", 0.0, 1.0, 0.76)),
            (4, param("exposure", "Exposure", 0.0, 2.5, 1.0)),
            (5, param("veins", "Veins", 0.0, 2.0, 0.58)),
            (1, param("fluidity", "Fluidity", 0.0, 2.0, 0.83)),
            (3, param("spread", "Fan out", 0.0, 1.8, 0.95)),
        ],
        Plume => vec![
            (0, param("drive", "Band response", 0.0, 2.0, 1.0)),
            (1, param("rise", "Rise speed", 0.05, 3.0, 1.0)),
            (2, param("meander", "Meander", 0.0, 2.0, 0.82)),
            (3, param("width", "Spread", 0.18, 2.2, 1.0)),
            (4, param("exposure", "Exposure", 0.0, 2.5, 1.0)),
            (5, param("length", "Stroke length", 0.08, 2.6, 1.0)),
            (0, param("surge", "Bass surge", 0.0, 2.0, 0.7)),
            (1, param("turbulence", "Eddies", 0.0, 2.0, 0.86)),
        ],
        Caldera => vec![
            (0, param("drive", "Audio drive", 0.0, 2.0, 1.0)),
            (1, param("collapse", "Inward speed", -3.0, 3.0, 1.0)),
            (2, param("fold", "Folding", 0.0, 2.0, 0.87)),
            (3, param("throat", "Opening", 0.23, 1.65, 1.0)),
            (4, param("exposure", "Exposure", 0.0, 3.0, 1.0)),
            (5, param("dispersion", "Dispersion", 0.0, 2.0, 0.82)),
            (0, param("pulse", "Bass pull", 0.0, 1.7, 0.72)),
            (2, param("twist", "Twist", -2.0, 2.0, 0.36)),
        ],
        Cymatics2 => vec![
            (0, param("drive", "Audio drive", 0.0, 2.0, 1.2)),
            (1, param("fluidity", "Fluidity", 0.0, 1.0, 0.58)),
            (2, param("morph", "Mode travel", 0.0, 2.0, 0.9)),
            (3, param("spread", "Color spread", 0.0, 2.0, 1.0)),
            (4, param("exposure", "Exposure", 0.0, 2.5, 1.0)),
            (5, param("contours", "Contours", 0.0, 1.5, 0.34)),
            (0, param("punch", "Hit lift", 0.0, 2.0, 1.1)),
            (1, param("agitation", "Scatter", 0.0, 1.5, 0.33)),
        ],
        Image => vec![
            (0, param("framing.zoom", "Zoom", 0.05, 8.0, 1.0)),
            (
                1,
                param("framing.rotation", "Rotation °", -180.0, 180.0, 0.0),
            ),
            (2, param("framing.offset_x", "Position X", -2.0, 2.0, 0.0)),
            (3, param("framing.offset_y", "Position Y", -2.0, 2.0, 0.0)),
            (4, param("framing.opacity", "Opacity", 0.0, 1.0, 1.0)),
        ],
        Video => vec![
            (0, param("framing.zoom", "Zoom", 0.05, 8.0, 1.0)),
            (1, param("speed", "Speed ×", 0.05, 4.0, 1.0)),
            (2, param("framing.offset_x", "Position X", -2.0, 2.0, 0.0)),
            (3, param("framing.offset_y", "Position Y", -2.0, 2.0, 0.0)),
            (4, param("framing.opacity", "Opacity", 0.0, 1.0, 1.0)),
            (
                5,
                param("framing.rotation", "Rotation °", -180.0, 180.0, 0.0),
            ),
        ],
        Cathedral | External => vec![],
    }
}

impl Slot {
    pub(super) fn suggested_response(&self) -> Option<(Kind, &'static str)> {
        let column = self.starter?;
        // Suggest a musical source for the actual gesture, independent of order.
        match self.parameter.as_ref()?.field.as_str() {
            "framing.offset_x" | "sideways" | "lean" => return Some((Kind::Balance, "Balance")),
            "fold" | "twist" | "warp" | "morph" | "meander" => {
                return Some((Kind::Change, "Change"));
            }
            "impact" | "orb_audio_size" | "resonance" => return Some((Kind::Hits, "Bass hits")),
            "throat" | "orb_gravity" | "echo_zoom" => return Some((Kind::SubBass, "Sub bass")),
            "amplitude" | "intensity" | "frequency.gain" | "framing.opacity" => {
                return Some((Kind::Loudness, "Level"));
            }
            "band_response.rise_ms" | "trigger_level" | "agitation" => {
                return Some((Kind::Attacks, "Attacks"));
            }
            _ => {}
        }
        Some(match column {
            0 => (Kind::Bass, "Bass"),
            1 => (Kind::Beat, "Beat"),
            2 => (Kind::Mid, "Mids"),
            3 => (Kind::Loudness, "Level"),
            4 => (Kind::Attacks, "Attacks"),
            5 => (Kind::High, "Treble"),
            _ => return None,
        })
    }
    pub(crate) fn connect_suggestion(&mut self, bank: &mut signals::Bank) {
        let Some((kind, _)) = self.suggested_response() else {
            return;
        };
        if self.signal.is_some() {
            return;
        }
        if let Some(channel) = bank
            .channels
            .iter()
            .find(|d| d.input == signals::Input::System && d.signal_kind() == kind && d.enabled)
        {
            self.signal = Some(channel.id);
        } else if let Some(id) = bank.add_source(signals::Input::System) {
            let d = bank.channels.last_mut().unwrap();
            d.set_signal_kind(kind);
            d.name = kind.label().into();
            bank.sync_audio_channels();
            self.signal = Some(id);
        }
        if self.signal.is_some() {
            self.enabled = true;
        }
    }
}

impl SceneMacros {
    // Only called on insertion or explicit opt-in. Loading and selecting a pane
    // must never recreate a mapping the performer has removed.
    pub(crate) fn add_starters(&mut self, panes: &[ModulePane], index: usize) -> usize {
        let pane = &panes[index];
        let context = pane.target_context();
        let slots = self.slots_for_mut(&context);
        let settings = pane.copy_settings();
        let mut added = 0;
        for (role, spec) in controls(pane.kind) {
            if slots.iter().any(|s| s.contains(&context, &spec.field)) {
                continue;
            }
            let name = names(pane.kind)[role];
            let color = LEGACY_ROLES[role].1;
            let Some(slot) = slots
                .iter()
                .position(|s| s.starter == Some(role as u8) && !s.full())
                .or_else(|| slots.iter().position(|s| *s == Slot::default()))
            else {
                continue;
            };
            let slot = &mut slots[slot];
            let payload = ParameterDrag {
                context: context.clone(),
                spec,
            };
            let mut travel = Travel::default();
            if let Some((_, p, r)) = slot.routes().next()
                && let Some(base) = get(&settings, &p.field)
                && let Some(value) = get(&settings, &payload.spec.field)
            {
                // Ease the restoring force while increasing scatter or vibration.
                let reverse = matches!(
                    payload.spec.field.as_str(),
                    "return_strength" | "damping" | "gravity"
                );
                let position = r.position(p, base / p.scale);
                let current = payload.spec.normalized(value / payload.spec.scale);
                let range =
                    Travel::through(if reverse { 1. - position } else { position }, current);
                if payload.spec.value(range.start) != payload.spec.value(range.end) {
                    travel = if reverse {
                        Travel {
                            start: range.end,
                            end: range.start,
                        }
                    } else {
                        range
                    };
                }
            }
            if slot.parameter.is_none() {
                slot.name = Some(name.into());
                slot.color = Some(color);
                slot.depth = 0.2;
            }
            slot.add_destination(&payload, travel);
            slot.starter = Some(role as u8);
            added += 1;
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_bank_is_playable_for_every_builtin_without_changing_its_initial_look() {
        let mut signatures = std::collections::HashSet::new();
        for kind in ModuleKind::ALL
            .into_iter()
            .filter(|k| *k != ModuleKind::Cathedral)
        {
            let panes = [ModulePane::new(kind)];
            let before = panes[0].copy_settings();
            let mut bank = SceneMacros::default();
            bank.add_starters(&panes, 0);
            assert_eq!(bank.add_starters(&panes, 0), 0, "{kind:?}");
            assert_eq!(panes[0].copy_settings(), before);
            assert!(bank.valid(&[panes[0].snapshot()]), "{kind:?}");
            let count = bank.slots.iter().filter(|s| s.parameter.is_some()).count();
            assert!((4..=6).contains(&count), "{kind:?}");
            assert_eq!(count, names(kind).len());
            assert!(
                signatures.insert(names(kind)),
                "duplicate bank for {kind:?}"
            );
            let mut seen = std::collections::HashSet::new();
            for slot in &bank.slots[..count] {
                let mut c = scene::Component::new(
                    0,
                    panes[0].target_context(),
                    before.clone(),
                    String::new(),
                );
                for (_, p, r) in slot.routes() {
                    assert!(seen.insert(p.field.clone()));
                    assert_ne!(r.value(p, 0.), r.value(p, 1.), "{kind:?} {p:?}");
                }
                for pos in [0., 1.] {
                    scene::move_knob(slot, std::slice::from_mut(&mut c), pos);
                    for (_, p, r) in slot.routes() {
                        let actual = get(&c.settings, &p.field).unwrap();
                        assert!(
                            (actual - r.value(p, pos)).abs() < 1e-4,
                            "{kind:?} {p:?} {actual}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn replacing_one_instrument_keeps_performance_connections_and_order() {
        let mut panes = [ModulePane::new(ModuleKind::Rings)];
        let mut bank = SceneMacros::default();
        bank.add_starters(&panes, 0);
        bank.slots[0].signal = Some(7);
        bank.slots[0].controller = Some(Default::default());
        bank.slots.swap(0, 4);
        panes[0].kind = ModuleKind::Filament;
        bank.ensure_instrument(&panes, 0);
        let slots = bank.slots_for(&panes[0].target_context());
        assert_eq!(slots[0].name.as_deref(), Some("Reach"));
        assert!(slots[0].controller.is_none() && slots[0].signal.is_none());
        panes[0].kind = ModuleKind::Rings;
        bank.ensure_instrument(&panes, 0);
        let slots = bank.slots_for(&panes[0].target_context());
        assert_eq!(slots[4].signal, Some(7));
        assert!(slots[4].controller.is_some());
        assert_eq!(slots[4].name.as_deref(), Some("Pulse"));
        assert!(bank.valid(&[panes[0].snapshot()]));
    }
    #[test]
    fn suggestions_are_explicit_reusable_and_safe_to_reconnect() {
        let mut bank = SceneMacros::default();
        bank.add_starters(&[ModulePane::new(ModuleKind::Floraison)], 0);
        let mut signals = signals::Bank::default();
        for slot in &mut bank.slots[..6] {
            assert!(slot.signal.is_none());
            slot.connect_suggestion(&mut signals);
            let id = slot.signal.take().unwrap();
            slot.connect_suggestion(&mut signals);
            assert_eq!(slot.signal, Some(id));
        }
        assert_eq!(signals.channels.len(), 6);
        assert!(signals.valid());
    }
    #[test]
    fn full_scene_has_six_independent_controls_per_pane_and_preserves_custom_mappings() {
        let panes: Vec<_> = (0..crate::workspace::MAX_PANES)
            .map(|_| ModulePane::new(ModuleKind::ParticleWaves))
            .collect();
        let mut bank = SceneMacros::default();
        bank.slots[0].name = Some("Reserved".into());
        for i in 0..panes.len() {
            bank.add_starters(&panes, i);
        }
        assert_eq!(bank.slots[0].name.as_deref(), Some("Reserved"));
        assert!(bank.slots[0].parameter.is_none());
        assert_eq!(bank.instruments.len(), panes.len() - 1);
        assert_eq!(bank.slots[1].routes().count(), 2);
        assert!(bank.slots[7].parameter.is_none());
        bank.capture_mix(0, &panes);
        let saved = panes.iter().map(ModulePane::snapshot).collect::<Vec<_>>();
        assert!(bank.valid(&saved));
        let decoded: SceneMacros =
            serde_json::from_slice(&serde_json::to_vec(&bank).unwrap()).unwrap();
        assert_eq!(decoded, bank);
        bank.remove_component(panes[0].instance_id());
        assert_eq!(bank.owner, Some(panes[1].target_context()));
        for pane in panes.iter().skip(1) {
            bank.remove_component(pane.instance_id());
        }
        assert!(bank.slots[1..].iter().all(|s| *s == Slot::default()));
    }
}

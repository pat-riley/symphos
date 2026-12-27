//! GPU sculptures and spectral fields with bounded work and shared
//! audio/palette/camera conventions. Settings contain no GPU or simulation state.
pub(super) mod gpu;
use super::{
    camera,
    frequency::{BANDS, FrequencyData, FrequencySettings},
    settings_group, settings_panel, trackball,
};
use crate::{
    analysis::AnalysisFrame, colors::Palette, help::HoverHelp, parameter::Parameter,
    theme::AppTheme,
};
use egui::Rect;
use std::time::Instant;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Cathedral,
    Asterion,
    Undertow,
    Tunnel,
    Hologram,
}
impl Kind {
    fn control(
        self,
        key: &str,
        label: &'static str,
        help: &'static str,
    ) -> (&'static str, &'static str) {
        match (self, key) {
            (Self::Tunnel, "flow") => (
                "Flight speed",
                "Forward travel in the tunnel. Zero holds position while the spectrum stays live.",
            ),
            (Self::Tunnel, "scale") => {
                ("Tunnel radius", "Space around the camera inside each gate.")
            }
            (Self::Tunnel, "thickness") => (
                "Bar width",
                "Space occupied by each illuminated frequency bar.",
            ),
            (Self::Tunnel, "twist") => (
                "Spiral",
                "Turn the spectrum along the tunnel, in either direction.",
            ),
            (Self::Tunnel, "reactivity") => (
                "Audio drive",
                "Height of the spectrum bars and the extra forward push on bass hits.",
            ),
            (Self::Tunnel, "roughness") => {
                ("Light diffusion", "Soften the boundaries of the bars.")
            }
            (Self::Tunnel, "rim") => ("Guide rails", "Intensity of longitudinal guide lights."),
            (Self::Tunnel, "specular") => {
                ("Peak caps", "Brightness of the bright edge of each bar.")
            }
            (Self::Hologram, "thickness") => {
                ("Node width", "Width of the luminous interference bands.")
            }
            (Self::Hologram, "twist") => ("Torsion", "Twist the wave field with depth."),
            (Self::Hologram, "flow") => (
                "Phase speed",
                "Speed of wave interference, independent of camera orbit.",
            ),
            (Self::Hologram, "roughness") => (
                "Softness",
                "Diffuse the transition between bright and dark regions.",
            ),
            (Self::Hologram, "rim") => (
                "Boundary",
                "Trace the outer sphere and the section perimeter.",
            ),
            (Self::Hologram, "specular") => (
                "Hot spots",
                "White cores at points of constructive interference.",
            ),
            _ => (label, help),
        }
    }
    fn quality_options(self) -> &'static [&'static str] {
        let names = &[
            "Draft · 640 px",
            "Balanced · 960 px",
            "Fine · 1440 px",
            "Ultra · 2160 px",
        ];
        if matches!(self, Self::Tunnel | Self::Hologram) {
            names
        } else {
            &names[..3]
        }
    }
    fn forms(self) -> &'static [&'static str] {
        match self {
            Self::Cathedral => &["Resonant nave", "Rose choir", "Crystal basilica"],
            Self::Asterion => &["Coral intelligence", "Crystal recursion", "Orbital seed"],
            Self::Undertow => &["Tidal aperture", "Gyroid reef", "Twin vortices"],
            Self::Tunnel => &["Surround", "Overhead", "Side walls", "Double helix"],
            Self::Hologram => &[
                "Trefoil",
                "Chladni lattice",
                "Vortex rose",
                "Twin nuclei",
                "Honeycomb",
                "Orbital shell",
                "Crystal lattice",
                "Twin helices",
                "Quasicrystal",
                "Nautilus",
                "Binary star",
            ],
        }
    }
}
#[derive(
    symphos_motion::ClipMotion, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize,
)]
#[serde(default)]
pub(crate) struct Sections {
    pub view: usize,
    pub slice: f32,
    pub echo: f32,
    pub relief: f32,
    pub travel_seconds: f32,
}
impl Default for Sections {
    fn default() -> Self {
        Self {
            view: 0,
            slice: 0.,
            echo: 0.,
            relief: 0.,
            travel_seconds: 1.6,
        }
    }
}
fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0., 1.)
    } else {
        0.
    }
}
impl Sections {
    fn hidden(&self) -> bool {
        *self == Self::default()
    }
}
#[derive(
    symphos_motion::ClipMotion, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize,
)]
#[serde(default)]
pub(crate) struct TunnelMotion {
    pub axial: bool,
    pub travel_seconds: f32,
    pub band_detail: f32,
    pub silk: f32,
    pub fluting: f32,
}
impl Default for TunnelMotion {
    fn default() -> Self {
        Self {
            axial: false,
            travel_seconds: 1.6,
            band_detail: 0.3,
            silk: 0.,
            fluting: 0.,
        }
    }
}
impl TunnelMotion {
    fn hidden(&self) -> bool {
        *self == Self::default()
    }
    fn sanitize(&mut self) {
        if !self.travel_seconds.is_finite() {
            self.travel_seconds = Self::default().travel_seconds;
        }
        if !self.band_detail.is_finite() {
            self.band_detail = Self::default().band_detail;
        }
        self.travel_seconds = self.travel_seconds.clamp(0.4, 4.);
        self.band_detail = self.band_detail.clamp(0., 1.);
        self.silk = unit(self.silk);
        self.fluting = unit(self.fluting);
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        super::property_row(ui, "Spectrum motion", |ui| {
            super::properties_combo("tunnel-motion", ui.available_width(), 2)
                .selected_text(if self.axial { "Axial ripples" } else { "Wrapped spectrum" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.axial, false, "Wrapped spectrum");
                    ui.selectable_value(&mut self.axial, true, "Axial ripples");
                }).response.help_text("Wrapped spectrum updates every gate with live audio. Axial ripples send each sound from the far end toward you.");
        });
        ui.add(
            Parameter::new(&mut self.silk, 0.0..=1., 0.)
                .key("tunnel_motion.silk")
                .text("Silk gates"),
        )
        .help_text(
            "Blend individual bars into continuous sheets that ripple along their leading edges.",
        );
        ui.add(
            Parameter::new(&mut self.fluting, 0.0..=1., 0.)
                .key("tunnel_motion.fluting")
                .text("Fluting"),
        )
        .help_text("Carve twisting ribs into the tunnel. Mids bend the folds as they pass.");
        if self.axial {
            ui.small("Live spectrum at the far end. Waves travel toward you.");
            let defaults = Self::default();
            ui.add(
                Parameter::new(&mut self.travel_seconds, 0.4..=4., defaults.travel_seconds)
                    .key("tunnel_motion.travel_seconds")
                    .text("Travel time (s)"),
            )
            .help_text("Seconds for a wave to reach you, independent of flight speed.");
            ui.add(Parameter::new(&mut self.band_detail, 0.0..=1., defaults.band_detail)
                .key("tunnel_motion.band_detail").text("Band detail"))
                .help_text("Blend smooth rings driven by the whole sound into individual frequency bars on each passing wave.");
        }
    }
}

macro_rules! parameters {
 ($($field:ident:$default:expr,$min:expr,$max:expr,$section:literal,$label:literal,$help:literal;)*)=>{
 #[derive(symphos_motion::ClipMotion)]
 #[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
 #[serde(default)]
 pub(crate) struct Settings {
    $(pub $field:f32,)* #[serde(skip_serializing_if="Sections::hidden")] pub sections: Sections, pub form:usize,pub quality:usize,pub palette:Palette,pub frequency:FrequencySettings,
    #[serde(skip_serializing_if="TunnelMotion::hidden")] pub tunnel_motion:TunnelMotion,
    pub yaw:f32,pub elevation:f32,pub roll:f32,pub zoom:f32,pub pan_x:f32,pub pan_y:f32,
    pub orthographic:bool,pub auto_orbit:bool,pub orbit_speed:f32,pub camera_motion:super::camera_motion::Settings,pub show_gizmo:bool,
 }
 impl Default for Settings {fn default()->Self {Self {
    $($field:$default,)*sections:Sections::default(),form:0,quality:1,palette:Palette::Ice,frequency:FrequencySettings {floor:-72.,ceiling:-6.,frequency_smoothing:2,..Default::default()},
    tunnel_motion:TunnelMotion::default(),yaw:0.42,elevation:0.18,roll:0.,zoom:1.,pan_x:0.,pan_y:0.,orthographic:false,auto_orbit:true,orbit_speed:3.,camera_motion:super::camera_motion::Settings::y_up_default(),show_gizmo:false,
 }}}
 impl Settings {
    fn sanitize(&mut self, kind:Kind) {self.tunnel_motion.sanitize();let d=Self::default();$(self.$field=if self.$field.is_finite(){self.$field.clamp($min,$max)}else{d.$field};)*self.form=self.form.min(kind.forms().len()-1); self.sections.view=self.sections.view.min(3);self.sections.slice=if self.sections.slice.is_finite(){self.sections.slice.clamp(-0.95,0.95)}else{0.};
      self.sections.travel_seconds=if self.sections.travel_seconds.is_finite(){self.sections.travel_seconds.clamp(0.4,4.)}else{1.6};self.sections.echo=unit(self.sections.echo);self.sections.relief=unit(self.sections.relief);
      self.quality=self.quality.min(kind.quality_options().len()-1);
      for (v,default,limit) in [(&mut self.yaw,d.yaw,100.),(&mut self.elevation,d.elevation,100.),(&mut self.roll,d.roll,100.),(&mut self.pan_x,0.,3.),(&mut self.pan_y,0.,3.),(&mut self.orbit_speed,3.,90.)] {*v=if v.is_finite(){v.clamp(-limit,limit)}else{default};}
      self.zoom=if self.zoom.is_finite(){self.zoom.clamp(0.25,3.)}else{1.};
    }
    fn controls(&mut self,ui:&mut egui::Ui,section:&str,kind:Kind){$(if section==$section && stringify!($field)!="complexity" {let (label,help)=kind.control(stringify!($field),$label,$help);
        ui.add(Parameter::new(&mut self.$field,$min..=$max,$default).key(stringify!($field)).text(label)).help_text(help);})*}
 }
 };
}
parameters! {
 complexity:5.,3.,9.,"Geometry","Structure","Ribs, folds or recursive generations. The Asterion field is capped at six generations; all ray-march work is bounded.";
 scale:1.,0.3,1.4,"Geometry","Sculpture scale","Size of the sculpture in its world. Zoom controls framing separately.";
 thickness:0.07,0.025,0.22,"Geometry","Wall / branch thickness","Thickness of arches, crystal branches or tidal membranes. Fine detail needs higher quality.";
 twist:0.7,-3.,3.,"Geometry","Twist","Bend architecture, rotate recursive folds or twist vortex membranes.";
 flow:0.35,0.,2.,"Flow & Motion","Internal flow","Speed of internal movement. Independent of the camera's auto-orbit. Zero holds the underlying sculpture while audio remains responsive.";
 reactivity:1.4,0.,2.,"Signal Response","Audio deformation","How strongly measured audio changes the shape. Bass breathes, mids reshape structure and high frequencies illuminate local detail.";
 attack_ms:12.,5.,500.,"Signal Response","Attack ms","Time for the sculpture to follow rising audio. Lower values feel more immediate.";
 release_ms:185.,30.,3000.,"Signal Response","Release ms","How slowly frequency-driven deformation relaxes. Independent of motion speed.";
 brightness:1.85,0.,4.,"Appearance","Brightness","Tone-mapped sculpture brightness; no effect on audio or geometry.";
 roughness:0.3,0.05,1.,"Appearance","Roughness","Spread the surface reflection into a softer sheen.";
 glow:0.8,0.,3.,"Appearance","Field glow","A bounded halo integrated along the viewing ray. Higher values reveal the space around the sculpture.";
 opacity:1.,0.,1.,"Appearance","Opacity","Transparency over the shared scene background, including output and recordings.";
 color_shift:0.,0.,1.,"Appearance","Color offset","Move the sampled range through the shared gradient.";
 color_spread:1.,0.,1.,"Appearance","Color spread","How much of the gradient is distributed across the structure.";
 rim:0.65,0.,2.,"Appearance","Edge light","Illuminate grazing edges to reveal fine branches and folded surfaces.";
 specular:0.7,0.,2.,"Appearance","Reflections","Strength of the broad white surface reflection.";
}
impl Settings {
    fn for_kind(kind: Kind) -> Self {
        let mut settings = match kind {
            Kind::Tunnel => Self {
                palette: Palette::Spectrum,
                yaw: 0.,
                elevation: 0.,
                auto_orbit: false,
                complexity: 6.,
                thickness: 0.10,
                twist: 0.42,
                flow: 0.95,
                glow: 1.,
                brightness: 1.45,
                reactivity: 1.25,
                quality: 2,
                frequency: FrequencySettings {
                    floor: -65.,
                    ceiling: -8.,
                    frequency_smoothing: 1,
                    decay: 95.,
                    ..Default::default()
                },
                ..Default::default()
            },
            Kind::Hologram => Self {
                palette: Palette::Iridescence,
                yaw: 0.26,
                elevation: 0.33,
                orbit_speed: 6.,
                complexity: 5.,
                thickness: 0.093,
                twist: 0.85,
                flow: 0.48,
                glow: 1.,
                brightness: 1.7,
                reactivity: 1.2,
                ..Default::default()
            },
            Kind::Cathedral => Self {
                palette: Palette::Ice,
                complexity: 7.,
                zoom: 0.67,
                thickness: 0.055,
                yaw: 0.5,
                elevation: 0.12,
                flow: 0.18,
                ..Default::default()
            },
            Kind::Asterion => Self {
                palette: Palette::Ultraviolet,
                complexity: 5.,
                thickness: 0.04,
                yaw: 0.6,
                elevation: 0.4,
                scale: 0.89,
                glow: 1.0,
                ..Default::default()
            },
            Kind::Undertow => Self {
                palette: Palette::Ocean,
                complexity: 5.,
                thickness: 0.06,
                yaw: 0.4,
                elevation: 0.48,
                twist: 1.1,
                zoom: 1.03,
                flow: 0.6,
                glow: 1.1,
                ..Default::default()
            },
        };
        let module = match kind {
            Kind::Hologram | Kind::Tunnel => return settings,
            Kind::Cathedral => super::ModuleKind::Cathedral,
            Kind::Asterion => super::ModuleKind::Asterion,
            Kind::Undertow => super::ModuleKind::Undertow,
        };
        if let Some(look) = crate::visualizer_catalog::season::starting_look(module) {
            settings.form = look.form;
            settings.flow = look.flow;
            settings.twist = look.twist;
            settings.glow = look.glow;
        }
        settings
    }
}
macro_rules! register {
    ($name:ident, $kind:ident, $id:literal) => {
        pub(super) const $name: super::registered::Registration = super::registered::Registration {
            id: $id,
            kind: super::ModuleKind::$kind,
            sections: {
                use super::SettingsSection::*;
                &[Geometry, Frequency, Response, Flow, Appearance, Camera]
            },
            defaults: || super::ModuleSettings::$kind(Box::new(Settings::for_kind(Kind::$kind))),
            normalize: |settings| {
                let super::ModuleSettings::$kind(s) = settings else {
                    unreachable!("registered settings")
                };
                s.sanitize(Kind::$kind);
            },
            create: |settings| {
                let mut dream =
                    RegisteredDream(Dream::new(Kind::$kind), super::ModuleSettings::$kind);
                super::registered::Instance::apply(&mut dream, settings);
                Box::new(dream)
            },
        };
    };
}
register!(UNDERTOW, Undertow, "io.symphos.season-one.undertow");
register!(TUNNEL, Tunnel, "io.symphos.studio.tunnel");
register!(HOLOGRAM, Hologram, "io.symphos.studio.hologram");

struct RegisteredDream(Dream, fn(Box<Settings>) -> super::ModuleSettings);

impl super::registered::Instance for RegisteredDream {
    fn snapshot(&self) -> super::ModuleSettings {
        (self.1)(Box::new(self.0.settings_snapshot()))
    }
    fn apply(&mut self, settings: &super::ModuleSettings) {
        use super::ModuleSettings::*;
        let (Undertow(s) | Tunnel(s) | Hologram(s)) = settings else {
            unreachable!("registered settings")
        };
        self.0.apply_settings(s);
    }
    fn controls(&mut self, ui: &mut egui::Ui) {
        self.0.controls(ui);
    }
    fn current_palette(&self) -> Palette {
        self.0.settings.palette
    }
    fn set_palette(&mut self, palette: Palette) {
        self.0.set_palette(palette);
    }
    fn studio_look(&mut self) {
        self.0.studio_look();
    }
    fn camera(&mut self) -> Option<&mut dyn camera::Controlled> {
        Some(&mut self.0)
    }
    fn clear_input(&mut self) {
        self.0.clear_input_history();
    }
    fn draw(&mut self, ctx: super::registered::Draw<'_>, runtime: &mut camera::Runtime) {
        camera::draw(
            &mut self.0,
            runtime,
            ctx.ui,
            ctx.rect,
            ctx.now,
            true,
            |m, ui| m.draw(ui, ctx.rect, ctx.audio, ctx.theme, ctx.now, ctx.live),
        );
    }
}

/// Shared envelope and spectral clock for the swimming bells and flowers.
/// The clock advances in silence so old sounds can travel off the surface.
pub(super) struct SpectralFlow {
    last: Option<Instant>,
    epoch: Option<u64>,
    pub(super) reset: bool,
    data: FrequencyData,
    levels: [f32; BANDS],
    pub(super) history: RippleHistory,
}
impl Default for SpectralFlow {
    fn default() -> Self {
        Self {
            last: None,
            epoch: None,
            reset: true,
            data: FrequencyData::default(),
            levels: [0.; BANDS],
            history: RippleHistory::default(),
        }
    }
}
impl SpectralFlow {
    pub(super) fn clear(&mut self) {
        self.data.clear();
        self.history = RippleHistory::default();
        self.levels.fill(0.);
    }
    pub(super) fn advance(
        &mut self,
        frame: &AnalysisFrame,
        live: bool,
        now: Instant,
        frozen: bool,
        frequency: &FrequencySettings,
        memory: f32,
    ) -> f32 {
        let dt = self.last.replace(now).map_or(1. / 60., |last| {
            now.saturating_duration_since(last).as_secs_f32().min(0.1)
        });
        if frozen {
            return 0.;
        }
        self.reset = self.epoch != Some(frame.capture_epoch);
        if self.reset {
            self.clear();
            self.epoch = Some(frame.capture_epoch);
        }
        self.data.settings.clone_from(frequency);
        if live && self.data.update(frame, now).1 {
            self.reset = true;
            self.history = RippleHistory::default();
            self.levels.fill(0.);
        }
        for (v, db) in self.levels.iter_mut().zip(self.data.levels) {
            let target = if live && db.is_finite() {
                frequency.intensity(db).powi(2)
            } else {
                0.
            };
            let tau = if target > *v { 0.026 } else { 0.14 };
            *v += (target - *v) * (-(-dt / tau).exp_m1());
        }
        self.history.advance(&self.levels, dt, memory);

        dt
    }
    // The same routed bands before the extra smoothing used by the glass.
    pub(super) fn input_levels(&self) -> &[f32; BANDS] {
        &self.data.levels
    }
    pub(super) fn octaves(&self) -> [f32; 8] {
        std::array::from_fn(|i| {
            self.levels[i * 12..i * 12 + 12]
                .iter()
                .copied()
                .fold(0., f32::max)
        })
    }
    pub(super) fn energies(&self, drive: f32) -> [f32; 3] {
        [0, 32, 64].map(|start| {
            let slice = &self.levels[start..start + 32];
            let peak = slice.iter().copied().fold(0.0_f32, f32::max);
            ((slice.iter().sum::<f32>() / 32.).sqrt() * 1.05 + peak * 0.5).min(1.) * drive
        })
    }
}
const GATES: usize = 24;
type PackedSpectrum = [[u32; 4]; BANDS / 16];
// Row zero is always live. Peak-hold the interval between launches so a
// transient shorter than the gate spacing cannot disappear between frames.
pub(super) struct RippleHistory {
    pub(super) rows: [PackedSpectrum; GATES],
    features: [[f32; 4]; GATES],
    peak: [f32; BANDS],
    pub(super) phase: f64,
}
impl Default for RippleHistory {
    fn default() -> Self {
        Self {
            rows: Default::default(),
            features: Default::default(),
            peak: [0.; BANDS],
            phase: 0.,
        }
    }
}
impl RippleHistory {
    pub(super) fn advance(&mut self, levels: &[f32; BANDS], dt: f32, seconds: f32) {
        self.phase += f64::from(dt) * (GATES - 1) as f64 / f64::from(seconds);
        let steps = (self.phase as usize).min(GATES);
        self.phase = self.phase.fract();
        if steps > 0 {
            // Hold the last observed spectrum across skipped ticks. Only
            // the oldest of those intervals contains the earlier peak.
            self.rows.rotate_right(steps);
            self.features.rotate_right(steps);
            if steps < GATES {
                let held = self.rows[steps];
                let features = self.features[steps];
                self.rows[1..steps].fill(held);
                self.features[1..steps].fill(features);
                self.rows[steps] = pack_spectrum(&self.peak);
                self.features[steps] = Self::features(&self.peak);
            } else {
                self.rows.fill(Default::default());
                self.features.fill(Default::default());
            }
            self.peak.fill(0.);
        }
        for (peak, level) in self.peak.iter_mut().zip(levels) {
            *peak = peak.max(*level);
        }
        self.rows[0] = pack_spectrum(levels);
        self.features[0] = Self::features(levels);
    }

    // In axial mode the 24 live-band vectors hold one summary per wave.
    // Full spectra stay in the same packed buffer as wrapped mode.
    fn features(levels: &[f32; BANDS]) -> [f32; 4] {
        let mut power = 0.;
        let mut moment = 0.;
        let mut strongest = 0.0_f32;
        for (i, &v) in levels.iter().enumerate() {
            power += v;
            moment += i as f32 * v;
            strongest = strongest.max(v);
        }
        let energy = (power / BANDS as f32).sqrt() * 1.15 + strongest.sqrt() * 0.45;
        let centroid = moment / (power.max(1e-8) * (BANDS - 1) as f32);
        [energy.min(1.), centroid, 0., 0.]
    }
}
struct GateHistory {
    rows: [PackedSpectrum; GATES],
    step: u64,
}
fn pack_spectrum(levels: &[f32; BANDS]) -> PackedSpectrum {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let base = i * 16 + j * 4;
            u32::from_le_bytes(std::array::from_fn(|k| {
                (levels[base + k].sqrt() * 255.) as u8
            }))
        })
    })
}
impl GateHistory {
    fn record(&mut self, step: u64, levels: &[f32; BANDS]) {
        let row = pack_spectrum(levels);
        let count = step.saturating_sub(self.step).min(GATES as u64) as usize;
        self.rows.rotate_right(count);
        self.rows[..count.max(1)].fill(row);
        self.step = step;
    }
}
pub(super) struct Dream {
    kind: Kind,
    settings: Settings,
    gpu: gpu::View,
    data: FrequencyData,
    bands: [f32; BANDS],
    time: f64,
    last: Option<Instant>,
    epoch: Option<u64>,
    // Each passing gate retains its own spectrum. Only flight needs this storage.
    gates: Option<Box<GateHistory>>,
    ripples: Option<Box<RippleHistory>>,
}
impl Dream {
    pub(super) fn studio_look(&mut self) {
        let s = &mut self.settings;
        match self.kind {
            Kind::Cathedral => {
                s.form = 1;
                s.zoom = 0.84;
                s.thickness = 0.048;
                s.roughness = 0.19;
                s.twist = 1.35;
                s.rim = 1.1;
                s.flow = 0.45;
            }
            Kind::Asterion => {
                s.form = 1;
                s.complexity = 4.0;
                s.zoom = 1.09;
                s.roughness = 0.16;
                s.rim = 1.1;
                s.specular = 1.2;
            }
            Kind::Undertow => {
                s.zoom = 1.18;
                s.flow = 0.95;
                s.reactivity = 1.7;
                s.twist = 1.5;
                s.roughness = 0.17;
                s.specular = 1.1;
            }
            Kind::Tunnel => {
                s.twist = 0.86;
                s.tunnel_motion.silk = 0.88;
                s.tunnel_motion.fluting = 0.58;
                s.flow = 0.73;
                s.palette = Palette::BlackLight;
                s.roughness = 0.25;
                s.rim = 0.55;
                s.reactivity = 1.55;
            }
            Kind::Hologram => {
                s.sections.echo = 0.66;
                s.sections.relief = 0.68;
                s.form = 9;
                s.quality = 2;
                s.complexity = 3.65;
                s.yaw = 0.14;
                s.elevation = 0.2;
                s.reactivity = 1.65;
                s.thickness = 0.055;
                s.glow = 0.35;
                s.rim = 0.25;
                s.roughness = 0.16;
                s.zoom = 1.02;
                s.brightness = 1.14;
                s.specular = 0.25;
            }
        }
    }

    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            settings: Settings::for_kind(kind),
            gpu: gpu::View::dream(kind),
            data: Default::default(),
            bands: [0.; BANDS],
            time: 0.,
            last: None,
            epoch: None,
            gates: None,
            ripples: None,
        }
    }
    pub fn settings_snapshot(&self) -> Settings {
        self.settings.clone()
    }
    pub fn apply_settings(&mut self, s: &Settings) {
        self.settings = s.clone();
        self.settings.sanitize(self.kind);
        if self.kind == Kind::Asterion {
            self.settings.complexity = self.settings.complexity.min(6.);
        }
    }
    pub(super) fn current_palette(&self) -> Palette {
        self.settings.palette
    }
    pub fn set_palette(&mut self, palette: Palette) {
        self.settings.palette = palette;
    }
    pub fn reset_settings(&mut self) {
        *self = Self::new(self.kind);
    }
    pub fn release_if_inactive(&mut self) {
        if self.last.is_some() {
            self.clear();
        }
    }
    pub fn clear(&mut self) {
        self.clear_input_history();
        self.time = 0.;
        self.gpu = gpu::View::dream(self.kind);
    }
    pub fn clear_input_history(&mut self) {
        self.data.clear();
        self.bands.fill(0.);
        self.last = None;
        self.epoch = None;
        self.gates = None;
        self.ripples = None;
    }
    pub fn controls(&mut self, ui: &mut egui::Ui) {
        self.settings.sanitize(self.kind);
        let kind = self.kind;
        let s = &mut self.settings;
        settings_panel(ui, "Geometry", |ui| {
            settings_group(
                ui,
                match kind {
                    Kind::Tunnel => "Flight path",
                    Kind::Hologram => "Wave field",
                    _ => "Sculpture",
                },
                |ui| {
                    super::property_row(
                        ui,
                        if kind == Kind::Tunnel {
                            "Spectrum placement"
                        } else {
                            "Form"
                        },
                        |ui| {
                            super::properties_combo(
                                "dream-form",
                                ui.available_width(),
                                kind.forms().len(),
                            )
                            .selected_text(kind.forms()[s.form])
                            .show_ui(ui, |ui| {
                                for (i, name) in kind.forms().iter().enumerate() {
                                    ui.selectable_value(&mut s.form, i, *name);
                                }
                            });
                        },
                    );
                    if kind == Kind::Tunnel {
                        s.tunnel_motion.controls(ui);
                        if s.tunnel_motion.axial
                            && let Some(history) = &self.ripples
                        {
                            ui.weak("Wave energy  ·  Far end → Camera");
                            let (r, _) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 34.),
                                egui::Sense::hover(),
                            );
                            ui.painter()
                                .rect_filled(r, 3., ui.visuals().extreme_bg_color);
                            let width = r.width() / history.features.len() as f32;
                            for (i, [energy, centroid, ..]) in
                                history.features.iter().copied().enumerate()
                            {
                                let x = r.left() + width * (i as f32 + 0.5);
                                let color = egui::Color32::from_rgb(67, 203, 228)
                                    .lerp_to_gamma(egui::Color32::from_rgb(255, 185, 75), centroid);
                                ui.painter().vline(
                                    x,
                                    r.bottom() - 2. - energy * (r.height() - 4.)..=r.bottom() - 2.,
                                    (width * 0.7, color),
                                );
                            }
                        }
                    }
                    if kind == Kind::Hologram {
                        ui.add(Parameter::new(&mut s.sections.echo,0.0..=1.,0.).key("sections.echo").text("Spectral echoes"))
                            .help_text("Let sounds travel from the center to the outer shell over time. Zero uses only live audio.");
                        if s.sections.echo > 0. {
                            ui.add(
                                Parameter::new(&mut s.sections.travel_seconds, 0.4..=4., 1.6)
                                    .key("sections.travel_seconds")
                                    .text("Travel time (s)"),
                            );
                        }
                        ui.add(
                            Parameter::new(&mut s.sections.relief, 0.0..=1., 0.)
                                .key("sections.relief")
                                .text("Glass ridges"),
                        )
                        .help_text("Trace fine ridges where vibrating regions meet.");
                        let views = ["3D field", "Equator", "Meridian", "Field + sections"];
                        super::property_row(ui, "View", |ui| {
                            super::properties_combo("knot-view", ui.available_width(), views.len())
                                .selected_text(views[s.sections.view])
                                .show_ui(ui, |ui| {
                                    for (i, label) in views.iter().enumerate() {
                                        ui.selectable_value(&mut s.sections.view, i, *label);
                                    }
                                });
                        });
                        if s.sections.view != 0 {
                            ui.add(Parameter::new(&mut s.sections.slice,-0.95..=0.95,0.).key("sections.slice").text("Slice position")).help_text("Move the section through the wave field. Zero passes through its center.");
                        }
                    }
                    let maximum = if kind == Kind::Asterion { 6.0 } else { 9.0 };
                    let (name, help) = match kind {
                        Kind::Tunnel if s.tunnel_motion.axial => (
                            "Gate density",
                            "Depth of the live spectrum. Higher density brings the source closer.",
                        ),
                        Kind::Tunnel => (
                            "Gate density",
                            "Number of equalizer gates along the flight path.",
                        ),
                        Kind::Hologram => (
                            "Wave number",
                            "Add more standing waves and finer nodes across the field.",
                        ),
                        _ => (
                            "Structure",
                            "Number of acoustic ribs, recursive generations or tidal folds. Higher values create finer structure and use more GPU work.",
                        ),
                    };
                    ui.add(
                        Parameter::new(&mut s.complexity, 3.0..=maximum, 5.0)
                            .key("complexity")
                            .text(name),
                    )
                    .help_text(help);
                    s.controls(ui, "Geometry", kind);
                },
            );
            if !matches!(kind, Kind::Tunnel | Kind::Hologram) {
                settings_group(ui, "Starting looks", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (i, name) in ["Quiet", "Luminous", "Unbound"].iter().enumerate() {
                            if ui.button(*name).clicked() {
                                let old_camera =
                                    (s.yaw, s.elevation, s.roll, s.zoom, s.pan_x, s.pan_y);
                                *s = Settings::for_kind(kind);
                                s.form = i;
                                match i {
                                    1 => {
                                        s.glow = 1.4;
                                        s.thickness = 0.09;
                                        s.flow = 0.28;
                                    }
                                    2 => {
                                        s.reactivity = 1.6;
                                        s.twist = 1.7;
                                        s.glow = 1.2;
                                        s.flow = 0.75;
                                    }
                                    _ => {}
                                }
                                (s.yaw, s.elevation, s.roll, s.zoom, s.pan_x, s.pan_y) = old_camera;
                            }
                        }
                    });
                });
            }
        });
        settings_panel(ui, "Flow & Motion", |ui| {
            s.controls(ui, "Flow & Motion", kind)
        });
        settings_panel(ui, "Frequency Range", |ui| s.frequency.range_controls(ui));
        settings_panel(ui, "Signal Response", |ui| {
            s.frequency.response_controls(ui);
            settings_group(ui, "Sculpture response", |ui| {
                s.controls(ui, "Signal Response", kind)
            });
        });
        settings_panel(ui, "Appearance", |ui| {
            settings_group(ui, "Palette", |ui| s.palette.controls(ui));
            settings_group(ui, "Material and light", |ui| {
                s.controls(ui, "Appearance", kind)
            });
            super::property_row(ui, "Render quality", |ui| {
                let choices = kind.quality_options();
                super::properties_combo("dream-quality", ui.available_width(), choices.len())
                    .selected_text(choices[s.quality])
                    .show_ui(ui, |ui| {
                        for (i, name) in choices.iter().enumerate() {
                            ui.selectable_value(&mut s.quality, i, *name);
                        }
                    })
                    .response
                    .help_text(
                        "Internal long-edge render budget. Higher quality uses more GPU time.",
                    );
            });
        });
        settings_panel(ui, "Camera", |ui| {
            if kind == Kind::Tunnel {
                crate::modules::toggle_row(ui, &mut s.orthographic, "Straight flight")
                    .help_text("Disable the gentle bends in the flight path.");
            } else {
                crate::modules::toggle_row(ui,&mut s.orthographic,"Orthographic").help_text("Keep parallel structures the same size at every depth. Borrowed from the plate camera; useful for graphic architectural and crystal compositions.");
            }
            settings_group(ui, "Framing", |ui| {
                for (key, label, angle) in [
                    ("yaw", "Yaw °", &mut s.yaw),
                    ("elevation", "Elevation °", &mut s.elevation),
                    ("roll", "Roll °", &mut s.roll),
                ] {
                    let mut degrees = angle.to_degrees();
                    if ui
                        .add(
                            Parameter::new(&mut degrees, -180.0..=180.0, 0.0)
                                .raw_scale(std::f64::consts::PI / 180.0)
                                .key(key)
                                .text(label),
                        )
                        .changed()
                    {
                        *angle = degrees.to_radians();
                    }
                }
                for (key, label, v, range) in [
                    ("zoom", "Zoom", &mut s.zoom, 0.25..=3.0),
                    ("pan_x", "Pan X", &mut s.pan_x, -2.0..=2.0),
                    ("pan_y", "Pan Y", &mut s.pan_y, -2.0..=2.0),
                ] {
                    ui.add(
                        Parameter::new(v, range, if key == "zoom" { 1.0 } else { 0.0 })
                            .key(key)
                            .text(label),
                    );
                }
            });
        });
    }
    fn update(&mut self, audio: &AnalysisFrame, now: Instant, live: bool) {
        self.settings.sanitize(self.kind);
        if self.epoch != Some(audio.capture_epoch) {
            self.clear_input_history();
            self.epoch = Some(audio.capture_epoch);
        }
        let dt = self.last.map_or(0., |t| {
            now.saturating_duration_since(t).as_secs_f32().min(0.1)
        });
        self.last = Some(now);
        // Integrate the current speed so a live flow knob changes velocity
        // continuously, even after hours of playback.
        let speed = if self.kind == Kind::Tunnel {
            let bass = self.bands[..32].iter().copied().fold(0., f32::max);
            self.settings.flow * (1. + bass * self.settings.reactivity * 0.65)
        } else if matches!(self.kind, Kind::Undertow | Kind::Hologram) {
            self.settings.flow
        } else {
            1.
        };
        self.time += f64::from(dt) * f64::from(speed);
        self.data.settings = self.settings.frequency.clone();
        if live && self.data.update(audio, now).1 {
            self.gates = None;
            self.ripples = None;
            self.bands.fill(0.);
        }
        for (v, db) in self.bands.iter_mut().zip(self.data.levels) {
            let target = if live && db.is_finite() {
                self.data.settings.intensity(db).clamp(0., 1.).powi(2)
            } else {
                0.
            };
            let ms = if target > *v {
                self.settings.attack_ms
            } else {
                self.settings.release_ms
            };
            *v += (target - *v) * (-(-dt * 1000. / ms).exp_m1());
        }
        let travel = match self.kind {
            Kind::Tunnel if self.settings.tunnel_motion.axial => {
                Some(self.settings.tunnel_motion.travel_seconds)
            }
            Kind::Hologram if self.settings.sections.echo > 0. => {
                Some(self.settings.sections.travel_seconds)
            }
            _ => None,
        };
        if let Some(seconds) = travel {
            self.gates = None;
            self.ripples
                .get_or_insert_with(Default::default)
                .advance(&self.bands, dt, seconds);
        } else {
            self.ripples = None;
        }
    }
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        audio: &AnalysisFrame,
        theme: &AppTheme,
        now: Instant,
        live: bool,
    ) {
        self.update(audio, now, live);
        let s = &mut self.settings;
        let r=ui.interact(rect,ui.id().with("dream-camera"),egui::Sense::click_and_drag()).help_text("Drag to rotate; right/Shift-drag pans; scroll to zoom. Audio deforms the sculpture; internal flow and auto-orbit are independent.");
        if r.dragged() && !camera::over_navigator(ui) {
            let d = ui.input(|i| i.pointer.delta());
            if r.dragged_by(egui::PointerButton::Secondary) || ui.input(|i| i.modifiers.shift) {
                s.pan_x += d.x / rect.width() * 2.;
                s.pan_y -= d.y / rect.height() * 2.;
            } else if let Some(p) = r.interact_pointer_pos() {
                trackball::drag(
                    &mut s.yaw,
                    &mut s.elevation,
                    &mut s.roll,
                    p - d,
                    p,
                    rect.center(),
                    rect.width().min(rect.height()) * 0.4,
                );
            }
        }
        if r.hovered() && !camera::over_navigator(ui) {
            s.zoom =
                (s.zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.002).exp()).clamp(0.25, 3.);
        }
        if r.double_clicked() && !camera::over_navigator(ui) {
            let d = Settings::for_kind(self.kind);
            s.yaw = d.yaw;
            s.elevation = d.elevation;
            s.roll = 0.;
            s.zoom = d.zoom;
            s.pan_x = 0.;
            s.pan_y = 0.;
            s.auto_orbit = false;
            s.camera_motion.wobble = false;
            s.camera_motion.pan = false;
        }
        let mut axes = trackball::orientation_axes(s.yaw, s.elevation, s.roll)
            .map(|v| [v[0] as f32, v[1] as f32, v[2] as f32, 0.]);
        // Studio shaders use xyz for orientation and the spare components
        // for material controls. Keep the packaged Season layout unchanged.
        match self.kind {
            Kind::Hologram => {
                axes[0][3] = s.sections.echo;
                axes[1][3] = s.sections.relief;
            }
            Kind::Tunnel => {
                axes[0][3] = s.tunnel_motion.silk;
                axes[1][3] = s.tunnel_motion.fluting;
            }
            _ => {}
        }
        let energy = |range: std::ops::Range<usize>| {
            ((self.bands[range].iter().sum::<f32>() / 32.).sqrt() * 2.0).clamp(0.0, 1.0)
        };
        let gradient = s.palette.gradient(theme);
        // Each structural region hears a neighborhood, so a narrow tone cannot
        // fall between the generations/arches sampled by the distance field.
        let mut bands = [[0.; 4]; 24];
        for (i, out) in bands.iter_mut().flatten().enumerate() {
            *out = if self.kind == Kind::Tunnel {
                self.bands[i].sqrt()
            } else {
                self.bands[i.saturating_sub(7)..(i + 9).min(BANDS)]
                    .iter()
                    .copied()
                    .fold(0.0_f32, f32::max)
                    .sqrt()
            };
        }
        let mut history = [[[0u32; 4]; BANDS / 16]; GATES];
        let mut travel = 0.;
        if let Some(ripples) = &self.ripples {
            history = ripples.rows;
            if self.kind == Kind::Tunnel {
                bands = ripples.features;
            }
            travel = ripples.phase as f32;
        } else if self.kind == Kind::Tunnel {
            // Integrate speed, then split position into gate index and fraction.
            let distance = self.time * 4.;
            let step = distance as u64;
            let gates = self.gates.get_or_insert_with(|| {
                Box::new(GateHistory {
                    rows: history,
                    step,
                })
            });
            gates.record(step, &self.bands);
            history = gates.rows;
            travel = distance.fract() as f32;
        }
        self.gpu.show(
            ui,
            rect,
            symphos_visuals::dream::Frame {
                clock: [
                    self.time as f32,
                    self.kind as u32 as f32,
                    s.form as f32,
                    [48., 76., 112., 152.][s.quality],
                ],
                shape: [s.complexity, s.scale, s.thickness, s.twist],
                motion: [
                    s.flow,
                    s.reactivity,
                    u8::from(s.orthographic) as f32,
                    if self.kind == Kind::Tunnel {
                        f32::from(s.tunnel_motion.axial)
                    } else {
                        s.sections.view as f32
                    },
                ],
                audio: [
                    energy(0..32),
                    energy(32..64),
                    energy(64..96),
                    if self.kind == Kind::Tunnel {
                        s.tunnel_motion.band_detail
                    } else {
                        s.sections.slice
                    },
                ],
                view: [rect.aspect_ratio(), s.zoom, s.pan_x, s.pan_y],
                axis_x: axes[0],
                axis_y: axes[1],
                axis_z: axes[2],
                light: [s.brightness, s.roughness, s.glow, s.opacity],
                color: [s.color_shift, s.color_spread, s.rim, s.specular],
                gradient: gradient.gpu(),
                palette: [
                    gradient.count as f32,
                    u8::from(gradient.cyclic) as f32,
                    travel,
                    f32::from(gradient.positions.is_some()),
                ],
                bands,
                history,
                gradient_positions: gradient.gpu_positions(),
            },
            s.quality,
        );
    }
}
impl camera::Controlled for Dream {
    fn camera(&mut self) -> camera::Camera<'_> {
        let s = &mut self.settings;
        camera::Camera {
            yaw: &mut s.yaw,
            elevation: &mut s.elevation,
            roll: &mut s.roll,
            zoom: &mut s.zoom,
            pan_x: &mut s.pan_x,
            pan_y: &mut s.pan_y,
            degrees: false,
            y_up: true,
            enabled: &mut s.auto_orbit,
            speed: &mut s.orbit_speed,
            speed_radians: false,
            default_speed: 3.,
            speed_limit: 90.,
            speed_key: "orbit_speed",
            reverse: None,
            motion: &mut s.camera_motion,
            gizmo: &mut s.show_gizmo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::{ModuleKind, ModulePane, PaneState};
    #[test]
    fn studio_materials_are_opt_in_for_legacy_projects_and_survive_mapping() {
        let old: Sections = serde_json::from_str(r#"{"view":2,"slice":0.2}"#).unwrap();
        assert_eq!(old.echo, 0.);
        assert_eq!(old.view, 2);
        let old: TunnelMotion =
            serde_json::from_str(r#"{"axial":true,"travel_seconds":0.8,"band_detail":0.6}"#)
                .unwrap();
        assert_eq!(old.silk, 0.);
        assert!(old.axial);
        for (kind, key) in [
            (ModuleKind::Hologram, "sections.echo"),
            (ModuleKind::Tunnel, "tunnel_motion.silk"),
            (ModuleKind::Rings2, "band_focus"),
        ] {
            let mut pane = ModulePane::new_with_palette(kind, Palette::Theme);
            let mut settings = pane.copy_settings();
            match &mut settings {
                crate::modules::ModuleSettings::Tunnel(s) => s.tunnel_motion = Default::default(),
                crate::modules::ModuleSettings::Hologram(s) => s.sections = Default::default(),
                _ => {}
            }
            assert!(crate::macros::set(&mut settings, key, 0.42));
            pane.apply_macro_settings(&settings);
            let saved = serde_json::to_vec(&pane.snapshot()).unwrap();
            let mut restored = ModulePane::new(kind);
            restored.restore(&serde_json::from_slice(&saved).unwrap());
            assert!(
                (crate::macros::get(&restored.copy_settings(), key).unwrap() - 0.42).abs() < 1e-5
            );
        }
    }
    #[test]
    fn hologram_keeps_live_and_delayed_bands_and_resets_on_reroute() {
        let mut m = Dream::new(Kind::Hologram);
        m.studio_look();
        let mut audio = crate::analysis::test_audio_frame(&[(440., 0.25)]);
        let start = Instant::now();
        for tick in 0..30 {
            audio.sequence = tick + 1;
            m.update(
                &audio,
                start + std::time::Duration::from_millis(20 * tick),
                true,
            );
        }
        let history = m.ripples.as_ref().unwrap();
        assert!(history.features[4][0] > 0.);
        assert_eq!(history.rows[0], pack_spectrum(&m.bands));
        let rows = history.rows;
        m.update(&audio, m.last.unwrap(), true);
        assert_eq!(rows, m.ripples.as_ref().unwrap().rows);
        audio.capture_epoch += 1;
        m.update(&audio, m.last.unwrap(), false);
        assert!(
            m.ripples
                .as_ref()
                .unwrap()
                .rows
                .iter()
                .flatten()
                .flatten()
                .all(|v| *v == 0)
        );
        m.settings.sections.echo = 0.;
        m.update(&audio, m.last.unwrap(), false);
        assert!(m.ripples.is_none());
    }
    #[test]
    fn axial_waves_carry_transients_from_live_source_to_camera() {
        let mut ripples = RippleHistory::default();
        let silence = [0.; BANDS];
        let mut bass = silence;
        bass[0] = 1.;
        let mut high = silence;
        high[95] = 1.;
        ripples.advance(&bass, 0., 1.);
        ripples.advance(&silence, 0.02, 1.);
        assert_eq!(ripples.rows[0], pack_spectrum(&silence));
        ripples.advance(&high, 0.03, 1.);
        assert_eq!(ripples.rows[0], pack_spectrum(&high));
        assert_eq!(ripples.features[0][1], 1.);
        assert_eq!(ripples.rows[1], pack_spectrum(&bass));
        assert_eq!(ripples.features[1][1], 0.);
        for _ in 0..19 {
            ripples.advance(&silence, 0.05, 1.);
        }
        assert_eq!(ripples.rows[23], pack_spectrum(&bass));
        assert_eq!(ripples.rows[22], pack_spectrum(&high));
        ripples.advance(&silence, 0.1, 1.);
        assert!(
            ripples
                .rows
                .iter()
                .all(|row| *row == pack_spectrum(&silence))
        );
    }

    #[test]
    fn axial_motion_is_independent_of_flight_and_clears_on_source_change() {
        let mut m = Dream::new(Kind::Tunnel);
        let mut audio = crate::analysis::test_audio_frame(&[(300., 0.2)]);
        let start = Instant::now();
        m.settings.flow = 0.;
        m.settings.tunnel_motion.axial = true;
        for tick in 0..20 {
            audio.sequence = tick + 1;
            m.update(
                &audio,
                start + std::time::Duration::from_millis(tick * 20),
                true,
            );
        }
        assert_eq!(m.time, 0.);
        let waves = m.ripples.as_ref().unwrap();
        assert!(waves.features[3][0] > 0.);
        let phase = waves.phase;
        let end = m.last.unwrap();
        m.update(&audio, end, true);
        assert_eq!(m.ripples.as_ref().unwrap().phase, phase);
        audio.capture_epoch += 1;
        m.update(&audio, end, false);
        assert!(
            m.ripples
                .as_ref()
                .unwrap()
                .features
                .iter()
                .all(|row| row[0] == 0.)
        );
    }

    #[test]
    fn tunnel_motion_roundtrips_and_older_projects_stay_wrapped() {
        let mut pane = ModulePane::new(ModuleKind::Tunnel);
        let mut settings = pane.copy_settings();
        let old = serde_json::to_value(&settings).unwrap();
        assert!(old["Tunnel"].get("tunnel_motion").is_none());
        assert_eq!(settings, serde_json::from_value(old).unwrap());
        let super::super::ModuleSettings::Tunnel(s) = &mut settings else {
            unreachable!()
        };
        assert!(!s.tunnel_motion.axial);
        s.tunnel_motion.axial = true;
        s.form = 2;
        assert!(crate::macros::set(
            &mut settings,
            "tunnel_motion.travel_seconds",
            2.5
        ));
        assert!(crate::macros::set(
            &mut settings,
            "tunnel_motion.band_detail",
            0.75
        ));
        pane.apply_macro_settings(&settings);
        assert_eq!(pane.copy_settings(), settings);
        let saved = pane.snapshot();
        assert_eq!(
            saved,
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap()
        );
    }

    #[test]
    fn a_tunnel_gate_keeps_its_sample_while_new_gates_enter() {
        let mut history = GateHistory {
            rows: [[[0; 4]; BANDS / 16]; GATES],
            step: 0,
        };
        let mut bands = [0.; BANDS];
        bands[0] = 1.;
        bands[95] = 1.;
        history.record(0, &bands);
        let first = history.rows[0];
        assert_eq!(first[0][0], 255);
        assert_eq!(first[5][3], 255 << 24);
        history.record(1, &[0.; BANDS]);
        assert_eq!(history.rows[1], first);
        history.record(3, &[0.; BANDS]);
        assert_eq!(history.rows[3], first);
        history.record(100, &[0.; BANDS]);
        assert!(history.rows.iter().flatten().flatten().all(|&i| i == 0));
    }

    #[test]
    fn undertow_flow_changes_velocity_without_jumping_or_drifting_at_zero() {
        use std::time::Duration;
        let mut m = Dream::new(Kind::Undertow);
        let audio = crate::analysis::test_audio_frame(&[]);
        let t = Instant::now();
        m.time = 7200.;
        m.settings.flow = 2.;
        m.update(&audio, t, false);
        m.update(&audio, t + Duration::from_millis(50), false);
        assert!((m.time - 7200.10).abs() < 1e-6);
        m.settings.flow = 0.;
        let stopped = m.time;
        m.update(&audio, t + Duration::from_millis(100), false);
        assert_eq!(m.time, stopped);
        m.settings.flow = 0.5;
        m.update(&audio, t + Duration::from_millis(150), false);
        assert!((m.time - stopped - 0.025).abs() < 1e-6);
    }
    #[test]
    fn nineteen_component_projects_upgrade_and_roundtrip_without_replacing_saved_types() {
        let original = ModulePane::new(ModuleKind::Filament).snapshot();
        let mut json = serde_json::to_value(&original).unwrap();
        json["settings"].as_array_mut().unwrap().retain(|v| {
            [
                "Cathedral",
                "Asterion",
                "Undertow",
                "Tunnel",
                "Hologram",
                "Image",
                "Video",
                "Magno2",
                "Aurelia",
                "Floraison",
                "Plume",
                "Caldera",
                "Cymatics2",
                "Rings2",
            ]
            .iter()
            .all(|k| v.get(*k).is_none())
        });
        json["sections"].as_array_mut().unwrap().truncate(19);
        json["macros"]["banks"].as_array_mut().unwrap().truncate(19);
        let upgraded: PaneState = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(upgraded, original);
        // An arbitrary incomplete set is not a recognized old schema.
        json["settings"].as_array_mut().unwrap().remove(1);
        let invalid: PaneState = serde_json::from_value(json).unwrap();
        assert_ne!(invalid.settings.len(), ModuleKind::ALL.len());
    }
    #[test]
    fn measured_audio_drives_each_sculpture_and_silence_and_source_changes_release_it() {
        for kind in [
            Kind::Cathedral,
            Kind::Asterion,
            Kind::Undertow,
            Kind::Tunnel,
            Kind::Hologram,
        ] {
            let mut m = Dream::new(kind);
            let start = Instant::now();
            let mut audio = crate::analysis::test_audio_frame(&[(300., 0.2)]);
            for tick in 0..60 {
                audio.sequence = tick + 1;
                m.update(
                    &audio,
                    start + std::time::Duration::from_secs_f32(tick as f32 / 60.),
                    true,
                );
            }
            let loud = m.bands.iter().sum::<f32>();
            assert!(loud > 0.01, "{kind:?}");
            for tick in 60..300 {
                m.update(
                    &audio,
                    start + std::time::Duration::from_secs_f32(tick as f32 / 60.),
                    false,
                );
            }
            assert!(m.bands.iter().sum::<f32>() < loud * 0.001);
            audio.capture_epoch += 1;
            m.update(&audio, start + std::time::Duration::from_secs(6), false);
            assert!(m.bands.iter().all(|x| *x == 0.));
        }
    }
    #[test]
    fn sculptural_parameters_are_finite_bounded_and_macro_edits_preserve_clock() {
        let mut m = Dream::new(Kind::Asterion);
        m.time = 12.0;
        let mut s = m.settings_snapshot();
        s.complexity = 100.;
        s.scale = f32::NAN;
        s.form = usize::MAX;
        s.quality = usize::MAX;
        m.apply_settings(&s);
        assert_eq!(m.time, 12.);
        assert_eq!(m.settings.complexity, 6.);
        assert_eq!(m.settings.scale, 1.);
        assert_eq!(m.settings.quality, 2);
        assert_eq!(m.settings.form, 2);
        for kind in [
            ModuleKind::Cathedral,
            ModuleKind::Asterion,
            ModuleKind::Undertow,
            ModuleKind::Tunnel,
            ModuleKind::Hologram,
        ] {
            let mut pane = ModulePane::new(kind);
            let mut settings = pane.copy_settings();
            assert!(crate::macros::set(&mut settings, "thickness", 0.12));
            pane.apply_macro_settings(&settings);
            let restored: PaneState =
                serde_json::from_slice(&serde_json::to_vec(&pane.snapshot()).unwrap()).unwrap();
            assert_eq!(restored, pane.snapshot());
        }
    }
}

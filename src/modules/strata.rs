//! A depth-sorted, translucent wire sculpture of audio-reactive membranes.
//! All simulation is bounded UI work; no audio callback or platform dependencies.
use super::{camera_gizmo::project_direction, mix, settings_panel};
use crate::modulation::{ModulationSettings, Modulator, Target, Visualizer};
use crate::{analysis::AnalysisFrame, help::HoverHelp, parameter::Parameter, theme::AppTheme};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use std::{f32::consts::TAU, time::Instant};

const MAX_LAYERS: usize = 12;
module_palette!(Strata, settings.palette);

#[cfg(test)]
const LOW_HZ: f32 = 20.0;
#[cfg(test)]
const HIGH_HZ: f32 = 20_000.0;

#[cfg(test)]
fn layer_range(layer: u32, layers: u32) -> (f32, f32) {
    let edge = |index: u32| LOW_HZ * (HIGH_HZ / LOW_HZ).powf(index as f32 / layers as f32);
    (edge(layer), edge(layer + 1))
}

// Each layer owns a nonoverlapping logarithmic band. Summed bin power keeps the
// response independent of the number of FFT bins in a band (no bin-count average).
#[cfg(test)]
fn layer_targets(frame: &AnalysisFrame, settings: &StrataSettings) -> [f32; MAX_LAYERS] {
    let mut powers = [0.0_f32; MAX_LAYERS];
    let edges: Vec<_> = (0..settings.layers)
        .map(|i| layer_range(i, settings.layers).1)
        .collect();
    for bin in frame.bins.iter() {
        if !bin.frequency_hz.is_finite()
            || !(LOW_HZ..=HIGH_HZ).contains(&bin.frequency_hz)
            || !bin.magnitude.is_finite()
            || bin.magnitude <= 0.0
        {
            continue;
        }
        let layer = edges
            .partition_point(|edge| bin.frequency_hz >= *edge)
            .min(settings.layers as usize - 1);
        powers[layer] += bin.magnitude.powi(2);
    }
    powers.map(|power| {
        super::reactive::amplitude_response(power.sqrt(), settings.sensitivity, settings.gate_db)
    })
}

// Blend the existing bass/mid/high controls by overlap, including broad bands
// when only two layers are present. Their weights always sum to one.
#[cfg(test)]
fn layer_weights(layer: u32, layers: u32) -> [f32; 3] {
    let (low, high) = layer_range(layer, layers);
    let width = (high / low).ln();
    [(LOW_HZ, 250.0_f32), (250.0, 4000.0), (4000.0, HIGH_HZ)]
        .map(|(a, b)| (high.min(b) / low.max(a)).ln().max(0.0) / width)
}

use crate::colors::Palette;

#[derive(
    symphos_motion::ClipMotion, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize,
)]
#[serde(default)]
pub(crate) struct StrataSettings {
    camera_motion: super::camera_motion::Settings,
    show_gizmo: bool,
    show_grid: bool,
    pan_x: f32,
    pan_y: f32,
    roll: f32,
    #[serde(default)]
    pub(crate) modulation: Option<ModulationSettings>,
    performance_open: bool,
    brightness: f32,
    ripple_amount: f32,
    shimmer_amount: f32,
    layers: u32,
    resolution: u32,
    pub(crate) form: usize,
    petals: u32,
    relief: f32,
    resonance: f32,
    weave: f32,
    hue_depth: f32,
    rim: f32,
    width: f32,
    depth: f32,
    height: f32,
    sag: f32,
    tension: f32,
    speed: f32,
    ripple_scale: f32,
    turbulence: f32,
    twist: f32,
    sensitivity: f32,
    gate_db: f32,
    attack_ms: f32,
    release_ms: f32,
    bass_bend: f32,
    mid_ripple: f32,
    high_shimmer: f32,
    particles: u32,
    grains: u32,
    seed: u32,
    lift: f32,
    spread: f32,
    grain_size: f32,
    point_size: f32,
    trails: f32,
    palette: Palette,
    line_width: f32,
    mesh_opacity: f32,
    particle_opacity: f32,
    glow: f32,
    show_frame: bool,
    show_layers: bool,
    labels: bool,
    yaw: f32,
    elevation: f32,
    zoom: f32,
    auto_orbit: bool,
    orbit_speed: f32,
}
impl Default for StrataSettings {
    fn default() -> Self {
        Self {
            camera_motion: Default::default(),
            show_gizmo: false,
            show_grid: false,
            pan_x: 0.0,
            pan_y: 0.0,
            roll: 0.0,
            modulation: Some(ModulationSettings::for_visualizer(Visualizer::Strata)),
            performance_open: true,
            brightness: 1.0,
            ripple_amount: 0.8,
            shimmer_amount: 0.25,
            layers: 7,
            resolution: 24,
            form: 0,
            petals: 6,
            relief: 1.24,
            resonance: 0.9,
            weave: 0.82,
            hue_depth: 0.64,
            rim: 0.85,
            width: 1.8,
            depth: 1.4,
            height: 2.2,
            sag: 0.6,
            tension: 0.5,
            speed: 0.7,
            ripple_scale: 2.6,
            turbulence: 0.4,
            twist: 0.18,
            sensitivity: 1.25,
            gate_db: -66.0,
            attack_ms: 55.0,
            release_ms: 700.0,
            bass_bend: 0.9,
            mid_ripple: 0.7,
            high_shimmer: 0.6,
            particles: 260,
            grains: 18,
            seed: 23,
            lift: 0.45,
            spread: 0.85,
            grain_size: 0.09,
            point_size: 1.15,
            trails: 0.35,
            palette: Palette::Kiln,
            line_width: 0.65,
            mesh_opacity: 0.68,
            particle_opacity: 0.55,
            glow: 0.25,
            show_frame: false,
            show_layers: true,
            labels: false,
            yaw: -32.0,
            elevation: 18.0,
            zoom: 1.0,
            auto_orbit: true,
            orbit_speed: 2.0,
        }
    }
}
impl StrataSettings {
    fn sanitize(&mut self) {
        self.layers = self.layers.clamp(2, 12);
        self.form = self.form.min(3);
        self.petals = self.petals.clamp(2, 14);
        self.resolution = self.resolution.clamp(8, 36);
        self.particles = self.particles.min(900);
        self.grains = self.grains.min(48);
        self.seed = self.seed.min(9999);
        let defaults = Self::default();
        macro_rules! bound { ($($field:ident: $lo:expr, $hi:expr);* $(;)?) => {$(
            self.$field = if self.$field.is_finite() { self.$field.clamp($lo, $hi) } else { defaults.$field };
        )*}; }
        bound! {
            relief:0.,3.; resonance:0.,2.; weave:0.,1.; hue_depth:0.,1.; rim:0.,2.;
            brightness: 0.0, 2.0; ripple_amount: 0.0, 2.0; shimmer_amount: 0.0, 2.0;
            width: 0.5, 3.0; depth: 0.5, 3.0; height: 0.5, 3.5;
            sag: 0.0, 1.0; tension: 0.0, 1.0; speed: 0.0, 2.0;
            ripple_scale: 0.5, 6.0; turbulence: 0.0, 1.0; twist: 0.0, 1.0;
            sensitivity: 0.0, 4.0; gate_db: -90.0, -20.0;
            attack_ms: 5.0, 500.0; release_ms: 50.0, 3000.0;
            bass_bend: 0.0, 2.0; mid_ripple: 0.0, 2.0; high_shimmer: 0.0, 2.0;
            lift: -1.0, 1.0; spread: 0.1, 1.0; grain_size: 0.025, 0.18;
            point_size: 0.4, 3.0; trails: 0.0, 1.0;
            line_width: 0.25, 2.0; mesh_opacity: 0.0, 1.0; particle_opacity: 0.0, 1.0; glow: 0.0, 1.0;
            yaw: -180.0, 180.0; elevation: -180.0, 180.0; zoom: 0.4, 2.5; orbit_speed: -12.0, 12.0;
        }
        let modulation = self.modulation.get_or_insert_with(|| {
            let mut m = ModulationSettings::migrate(
                Visualizer::Strata,
                self.sensitivity,
                self.gate_db,
                self.attack_ms,
                self.release_ms,
            );
            for r in &mut m.routes {
                match r.target {
                    Target::LayerBend => r.amount = self.bass_bend,
                    Target::LayerRipple => r.amount = self.mid_ripple,
                    Target::LayerShimmer => r.amount = self.high_shimmer,
                    _ => {}
                }
            }
            m
        });
        modulation.sanitize(Visualizer::Strata);
    }
}

#[derive(Default)]
pub struct Strata {
    modulator: Modulator,
    pub(crate) settings: StrataSettings,
    last_time: Option<Instant>,
    phase: f64,
    orbit: f64,
    energy: [f32; 4],
    layer_energy: [f32; MAX_LAYERS],
    layer_phase: [f64; MAX_LAYERS],
    mapped_layers: u32,
    impulses: [[f32; 32]; MAX_LAYERS],
    history_step: f32,
    render_settings: Option<StrataSettings>,
}
impl Strata {
    pub(super) fn studio_look(&mut self) {
        self.settings.zoom = 1.07;
        self.settings.form = 1;
        self.settings.depth = 2.35;
        self.settings.width = 2.35;
        self.settings.height = 1.95;
        self.settings.weave = 0.17;
        self.settings.particles = 105;
        self.settings.grains = 42;
        self.settings.speed = 1.16;
        self.settings.tension = 0.18;
        self.settings.relief = 1.9;
        self.settings.mesh_opacity = 0.8;
        self.settings.resolution = 32;
        self.settings.twist = 0.42;
        self.settings.ripple_amount = 1.1;
        self.settings.shimmer_amount = 0.55;
        self.settings.line_width = 0.8;
        self.settings.glow = 0.55;
    }

    pub(crate) fn macro_controls() -> [super::performance::Control; 12] {
        use super::performance::Control;
        [
            Control::new("Brightness", Target::Brightness, 0.0_f32, 2.0_f32, 1.0_f32),
            Control::new("Speed", Target::Motion, 0.0_f32, 2.0_f32, 0.7_f32),
            Control::new("Bend", Target::LayerBend, 0.0_f32, 1.0_f32, 0.6_f32),
            Control::new("Ripples", Target::LayerRipple, 0.0_f32, 2.0_f32, 0.8_f32),
            Control::new("Shimmer", Target::LayerShimmer, 0.0_f32, 2.0_f32, 0.25_f32),
            Control::new("Turbulence", Target::Turbulence, 0.0_f32, 1.0_f32, 0.4_f32),
            Control::new("Twist", Target::Swirl, 0.0_f32, 1.0_f32, 0.18_f32),
            Control::new("Spacing", Target::Depth, 0.5_f32, 3.5_f32, 2.2_f32),
            Control::new("Lift", Target::Steering, -1.0_f32, 1.0_f32, 0.45_f32),
            Control::new("Spread", Target::Expansion, 0.1_f32, 1.0_f32, 0.85_f32),
            Control::new("Trails", Target::Trails, 0.0_f32, 1.0_f32, 0.35_f32),
            Control::new("Glow", Target::Glow, 0.0_f32, 1.0_f32, 0.25_f32),
        ]
    }
    fn macro_values(s: &StrataSettings) -> [f32; 12] {
        [
            s.brightness,
            s.speed,
            s.sag,
            s.ripple_amount,
            s.shimmer_amount,
            s.turbulence,
            s.twist,
            s.height,
            s.lift,
            s.spread,
            s.trails,
            s.glow,
        ]
    }
    fn set_macro_values(s: &mut StrataSettings, v: [f32; 12]) {
        s.brightness = v[0];
        s.speed = v[1];
        s.sag = v[2];
        s.ripple_amount = v[3];
        s.shimmer_amount = v[4];
        s.turbulence = v[5];
        s.twist = v[6];
        s.height = v[7];
        s.lift = v[8];
        s.spread = v[9];
        s.trails = v[10];
        s.glow = v[11];
    }
    fn macro_effective(&self) -> [f32; 12] {
        let controls = Self::macro_controls();
        let values = Self::macro_values(&self.settings);
        std::array::from_fn(|i| {
            let c = controls[i];
            let modulation = if c.target.layered() {
                (0..self.settings.layers as usize)
                    .map(|l| self.modulator.layer(c.target, l))
                    .fold(0.0_f32, |a, b| if b.abs() > a.abs() { b } else { a })
            } else {
                self.modulator.value(c.target)
            };
            if i == 0 && values[i] == 0.0 {
                0.0
            } else {
                c.effective(values[i], modulation)
            }
        })
    }
    fn effective_settings(&self) -> StrataSettings {
        let mut s = self.settings.clone();
        let mut values = self.macro_effective();
        // Layer banks are evaluated individually in surface_with_response, never collapsed here.
        values[2] = self.settings.sag;
        values[3] = self.settings.ripple_amount;
        values[4] = self.settings.shimmer_amount;
        Self::set_macro_values(&mut s, values);
        s
    }
    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn toggle_performance(&mut self) {
        self.settings.performance_open = !self.settings.performance_open;
    }
    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn performance_height(&self, _width: f32) -> f32 {
        super::performance::height(self.settings.performance_open)
    }
    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn performance_bar(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        theme: &AppTheme,
        pane: usize,
    ) -> bool {
        self.settings.sanitize();
        let controls = Self::macro_controls();
        let mut values = Self::macro_values(&self.settings);
        let effective = self.macro_effective();
        let action = super::performance::bar(
            ui,
            rect,
            theme,
            pane,
            "Strata",
            &controls,
            &mut values,
            effective,
            self.settings.modulation.as_mut().unwrap(),
            &mut self.settings.performance_open,
            &["Breathing membranes", "Impact strata", "Slow sediment"],
        );
        Self::set_macro_values(&mut self.settings, values);
        if let Some(i) = action.preset {
            let defaults = Self::macro_values(&StrataSettings::default());
            let mut values = defaults;
            values[1] = match i {
                1 => 1.1,
                2 => 0.18,
                _ => 0.6,
            };
            values[4] = match i {
                1 => 0.7,
                2 => 0.12,
                _ => defaults[4],
            };
            values[11] = if i == 1 { 0.7 } else { 0.4 };
            Self::set_macro_values(&mut self.settings, values);
            super::performance::preset_routes(
                ui,
                Visualizer::Strata,
                i,
                &controls,
                self.settings.modulation.as_mut().unwrap(),
            );
        }
        if let Some(i) = action.selected {
            self.modulator.select_target(
                controls[i].target,
                self.settings.modulation.as_ref().unwrap(),
            );
        }
        action.inspect
    }

    pub(crate) fn settings_snapshot(&self) -> StrataSettings {
        self.settings.clone()
    }
    pub(crate) fn apply_settings(&mut self, settings: &StrataSettings) {
        self.modulator = Modulator::default();
        self.settings = settings.clone();
        self.settings.sanitize();
        self.render_settings = None;
    }
    pub fn clear(&mut self) {
        self.modulator = Modulator::default();
        self.render_settings = None;
        self.last_time = None;
        self.phase = 0.0;
        self.orbit = 0.0;
        self.energy = [0.0; 4];
        self.layer_energy = [0.0; MAX_LAYERS];
        self.layer_phase = [0.0; MAX_LAYERS];
        self.mapped_layers = 0;
        self.impulses = Default::default();
        self.history_step = 0.;
    }
    pub fn reset_settings(&mut self) {
        self.settings = StrataSettings::default();
        self.clear();
    }
    fn reset_camera(&mut self) {
        self.settings.auto_orbit = false;
        self.settings.pan_x = 0.0;
        self.settings.pan_y = 0.0;
        self.settings.roll = 0.0;
        let defaults = StrataSettings::default();
        self.settings.yaw = defaults.yaw;
        self.settings.elevation = defaults.elevation;
        self.settings.zoom = defaults.zoom;
        self.orbit = 0.0;
    }
    pub fn controls(&mut self, ui: &mut egui::Ui, frame: &AnalysisFrame) {
        self.settings.sanitize();
        let s = &mut self.settings;
        macro_rules! p {
            ($ui:ident, $field:ident, $range:expr, $label:expr, $help:expr) => {
                $ui.add(
                    Parameter::new(&mut s.$field, $range, StrataSettings::default().$field)
                        .key(stringify!($field))
                        .text($label),
                )
                .help_text($help);
            };
        }
        settings_panel(ui, "Geometry", |ui| {
            super::property_row(ui, "Surface", |ui| {
                let forms = ["Membrane", "Iris", "Atoll", "Folded silk"];
                super::properties_combo("strata-form", ui.available_width(), forms.len())
                    .selected_text(forms[s.form])
                    .show_ui(ui, |ui| {
                        for (index, name) in forms.iter().enumerate() {
                            ui.selectable_value(&mut s.form, index, *name);
                        }
                    });
            });
            if s.form != 0 {
                p!(
                    ui,
                    petals,
                    2..=14,
                    "Lobes",
                    "Number of lobes in the rim or folds across the cloth."
                );
            }
            p!(
                ui,
                relief,
                0.0..=3.0,
                "Relief",
                "Depth of surface motion within the space between adjacent layers."
            );
            p!(
                ui,
                layers,
                2..=12,
                "Layers",
                "Auto-band mappings redistribute their selected range across the layers. Bottom listens to the lowest band, top to the highest. Movement stays within each layer's space."
            );
            p!(
                ui,
                resolution,
                8..=36,
                "Mesh detail",
                "Grid divisions per surface. Higher detail and more layers increase drawing cost."
            );
            p!(
                ui,
                width,
                0.5..=3.0,
                "Width",
                "Width of the sculpture in scene units."
            );
            p!(
                ui,
                depth,
                0.5..=3.0,
                "Depth",
                "Front-to-back extent of each layer."
            );
            p!(
                ui,
                height,
                0.5..=3.5,
                "Stack height",
                "Vertical separation of the layers and height of the surrounding frame."
            );
            p!(
                ui,
                sag,
                0.0..=1.0,
                "Membrane sag",
                "Depth of the hanging bowl shape. Bass deepens this deformation."
            );
            p!(
                ui,
                tension,
                0.0..=1.0,
                "Edge tension",
                "How strongly deformation concentrates toward the center. Edges remain anchored."
            );
        });
        settings_panel(ui, "Flow & Motion", |ui| {
            p!(
                ui,
                resonance,
                0.0..=2.0,
                "Echo wave",
                "Carry attacks outward through each membrane over one second."
            );
            p!(
                ui,
                speed,
                0.0..=2.0,
                "Motion speed",
                "Continuous wave and particle clock. Zero holds ambient motion; audio deformation remains active."
            );
            p!(
                ui,
                ripple_scale,
                0.5..=6.0,
                "Ripple frequency",
                "Number of wave undulations across each membrane."
            );
            p!(
                ui,
                turbulence,
                0.0..=1.0,
                "Turbulence",
                "Add crossing currents to the surface waves."
            );
            p!(
                ui,
                twist,
                0.0..=1.0,
                "Layer twist",
                "Gently rotate the membranes relative to each other inside the frame."
            );
        });
        settings_panel(ui, "Audio mappings", |ui| {
            self.modulator.editor(
                ui,
                frame,
                s.modulation.as_mut().unwrap(),
                Visualizer::Strata,
                s.layers as usize,
            );
        });
        settings_panel(ui, "Particles", |ui| {
            p!(
                ui,
                particles,
                0..=900,
                "Dust count",
                "Small luminous motes drifting through the stack. Zero hides them."
            );
            p!(
                ui,
                grains,
                0..=48,
                "Surface sparks",
                "Points of light that follow each membrane and brighten as its band plays."
            );
            p!(
                ui,
                seed,
                0..=9999,
                "Pattern seed",
                "Repeatable particle arrangement stored in presets."
            );
            p!(
                ui,
                lift,
                -1.0..=1.0,
                "Lift",
                "Positive values rise; negative values fall. Particles fade at the frame boundaries."
            );
            p!(
                ui,
                spread,
                0.1..=1.0,
                "Cloud spread",
                "Concentrate the particles around the center or spread them across the volume."
            );
            p!(
                ui,
                grain_size,
                0.025..=0.18,
                "Spark radius",
                "Size of the highlights traveling across each layer."
            );
            p!(
                ui,
                point_size,
                0.4..=3.0,
                "Dust size",
                "Point radius in screen points."
            );
            p!(
                ui,
                trails,
                0.0..=1.0,
                "Dust trails",
                "Short motion streaks follow the current flow; zero hides them."
            );
        });
        settings_panel(ui, "Appearance", |ui| {
            p!(
                ui,
                weave,
                0.0..=1.0,
                "Cross threads",
                "Fade from parallel filaments to a woven grid."
            );
            p!(
                ui,
                hue_depth,
                0.0..=1.0,
                "Layer color",
                "Blend the response color with the layer’s position in the gradient."
            );
            p!(
                ui,
                rim,
                0.0..=2.0,
                "Rim light",
                "Light the membrane edge on notes in its frequency range."
            );
            s.palette.controls(ui);
            p!(
                ui,
                line_width,
                0.25..=2.0,
                "Wire width",
                "Membrane wire thickness in screen points."
            );
            p!(
                ui,
                mesh_opacity,
                0.0..=1.0,
                "Mesh opacity",
                "Visibility of the suspended wire surfaces."
            );
            p!(
                ui,
                particle_opacity,
                0.0..=1.0,
                "Particle opacity",
                "Visibility of dust and sparks."
            );
            p!(
                ui,
                glow,
                0.0..=1.0,
                "Glow",
                "Soft halos around particles and the strongest surface highlights."
            );
            crate::modules::toggle_row(ui, &mut s.show_layers, "Show membranes");
            crate::modules::toggle_row(ui, &mut s.show_frame, "Show volume frame");
        });
        settings_panel(ui, "Camera", |ui| {
            super::settings_group(ui, "Framing", |ui| {
                for (key, name, value) in [
                    ("pan_x", "Pan X", &mut s.pan_x),
                    ("pan_y", "Pan Y", &mut s.pan_y),
                ] {
                    ui.add(
                        Parameter::new(value, -2.0..=2.0, 0.0)
                            .bounds(-4.0..=4.0)
                            .key(key)
                            .text(name),
                    );
                }
                crate::modules::toggle_row(ui, &mut s.show_grid, "XYZ reference grid");
            });

            ui.add(
                Parameter::new(&mut s.roll, -180.0..=180.0, 0.0)
                    .key("roll")
                    .text("Roll °"),
            );
            p!(
                ui,
                yaw,
                -180.0..=180.0,
                "Rotation °",
                "Rotate around the vertical axis. Drag the scene to orbit directly."
            );
            p!(
                ui,
                elevation,
                -70.0..=70.0,
                "Elevation °",
                "Raise or lower the viewing angle."
            );
            p!(
                ui,
                zoom,
                0.4..=2.5,
                "Zoom",
                "Magnification; scrolling over the scene also adjusts zoom."
            );
            if super::visual_inspector(ui).is_none() {
                crate::modules::toggle_row(ui, &mut s.auto_orbit, "Auto orbit").help_text(
                    "Slowly orbit the sculpture. Dragging stops auto orbit at the current angle.",
                );
                p!(
                    ui,
                    orbit_speed,
                    -12.0..=12.0,
                    "Orbit °/s",
                    "Automatic camera rotation speed and direction; independent of the wave clock."
                );
            }
        });
    }
    fn advance(&mut self, now: Instant, frame: &AnalysisFrame, live: bool) {
        if self.settings.modulation.is_none() {
            self.settings.sanitize();
        }
        if self.mapped_layers != self.settings.layers {
            // Don't carry bass energy into a newly treble-mapped layer after a count change.
            self.layer_energy = [0.0; MAX_LAYERS];
            self.layer_phase = [self.phase; MAX_LAYERS];
            self.mapped_layers = self.settings.layers;
            self.impulses = Default::default();
            self.history_step = 0.;
        }
        let dt = self.last_time.map_or(0.0, |last| {
            now.saturating_duration_since(last).as_secs_f32().min(0.05)
        });
        self.last_time = Some(now);
        if dt == 0.0 {
            self.render_settings = Some(self.effective_settings());
            return;
        }
        self.modulator.advance(
            frame,
            live,
            self.settings.modulation.as_ref().unwrap(),
            dt,
            self.settings.layers as usize,
        );
        let brightness = self.modulator.value(Target::Brightness);
        self.energy = [brightness; 4];
        let ambient = self.settings.modulation.as_ref().unwrap().ambient;
        self.history_step += dt * 30.;
        let steps = self.history_step as usize;
        self.history_step = self.history_step.fract();
        let speed = self.macro_effective()[1];
        for layer in 0..self.settings.layers as usize {
            let response = self.layer_response(layer as u32);
            self.layer_energy[layer] = response.into_iter().fold(0.0_f32, f32::max);
            let history = &mut self.impulses[layer];
            if steps > 0 {
                let last = history[0];
                history.rotate_right(steps);
                history[..steps].fill(last);
            }
            history[0] = self.layer_energy[layer];
            self.layer_phase[layer] += f64::from(
                dt * speed * (ambient * 1.2 + self.layer_energy[layer] * 1.38).clamp(0.0, 3.0),
            );
        }
        self.phase += f64::from(dt * self.macro_effective()[1] * (ambient * 0.65).clamp(0.0, 3.0));
        if self.settings.auto_orbit {
            self.orbit = (self.orbit + f64::from(dt * self.settings.orbit_speed)).rem_euclid(360.0);
        }
        self.render_settings = Some(self.effective_settings());
    }

    fn render_settings(&self) -> &StrataSettings {
        self.render_settings.as_ref().unwrap_or(&self.settings)
    }

    fn layer_response(&self, layer: u32) -> [f32; 3] {
        [Target::LayerBend, Target::LayerRipple, Target::LayerShimmer]
            .map(|t| self.modulator.layer(t, layer as usize))
    }

    #[cfg(test)]
    fn surface(&self, layer: u32, u: f32, v: f32) -> ([f32; 3], f32) {
        self.surface_with_response(layer, u, v, self.layer_response(layer))
    }

    fn surface_with_response(
        &self,
        layer: u32,
        u: f32,
        v: f32,
        [bass, mid, high]: [f32; 3],
    ) -> ([f32; 3], f32) {
        let s = self.render_settings();
        let t = self.layer_phase[layer as usize];
        let l = layer as f32 / (s.layers - 1) as f32;
        let spacing = s.height / (s.layers - 1) as f32;
        let polar = matches!(s.form, 1 | 2);
        let r = (v + 1.) * 0.5;
        let theta = u * std::f32::consts::PI;
        let (sn, cs) = theta.sin_cos();
        let lobes = s.petals as f32;
        let angle_time = (t * 0.61) as f32 + l * 3.7;
        let fluted = if polar {
            (theta * lobes + angle_time + 2. * r).sin()
        } else {
            (u * lobes * 1.7 + v * 2. + angle_time).sin()
        };
        let distance = if polar { r } else { u.hypot(v).min(1.) };
        let age = (distance * 29. + 1. - self.history_step).max(0.);
        let i = age as usize;
        let echoes = &self.impulses[layer as usize];
        let delayed = echoes[i] + (echoes[i + 1] - echoes[i]) * age.fract();
        let echo = (delayed - echoes[i.saturating_sub(3)]) * s.resonance;
        let (u, v, mask) = if polar {
            let radius = if s.form == 2 {
                0.41 + 0.59 * r
            } else {
                0.025 + 0.975 * r
            };
            let lip = radius * (0.91 + 0.085 * fluted * (0.23 + 0.77 * r));
            (lip * cs, lip * sn, (1. - v * v).max(0.))
        } else {
            (u, v, (1.0 - u * u) * (1.0 - v * v))
        };
        let envelope = mask.max(0.0).powf(0.6 + s.tension * 1.6);
        let wave = (f64::from(u * s.ripple_scale + v * 1.8 + l * 2.4) - t * 1.7).sin() as f32;
        let cross =
            (f64::from(v * s.ripple_scale * 1.4 - u * 2.7 + l * 3.5) + t * 1.2).sin() as f32;
        let shimmer = (f64::from((u + v) * s.ripple_scale * 2.5) - t * 3.1).sin() as f32;
        let bend = s.sag * 0.38 + bass * 0.66;
        let ridge = if s.form == 0 {
            0.
        } else {
            fluted * (0.11 + 0.31 * mid)
        };
        let ripple = wave * (s.ripple_amount + mid * 2.) * 0.23
            + cross * s.turbulence * 0.25
            + shimmer * (s.shimmer_amount + high * 2.) * 0.115
            + ridge
            + echo * 1.42;
        let displacement = ((ripple - bend) * s.relief).tanh() * envelope * spacing * 0.44;
        let angle = s.twist * 0.35 * (t * 0.3 + f64::from(l * 3.0)).sin() as f32;
        // Twist an inscribed rectangle, so no layer escapes the volume frame.
        let fit = if polar {
            1.0
        } else {
            1.0 / (angle.cos().abs()
                + angle.sin().abs() * (s.width / s.depth).max(s.depth / s.width))
        };
        let x = u * 0.5 * fit;
        let z = v * 0.5 * fit;
        (
            [
                (x * angle.cos() - z * angle.sin()) * s.width,
                (l - 0.5) * s.height + displacement,
                (x * angle.sin() + z * angle.cos()) * s.depth,
            ],
            (envelope
                * (0.25
                    + displacement.abs() / spacing * 0.95
                    + echo.abs() * 0.7
                    + (bass + mid + high) * 0.4
                    + (mid * wave.abs() + high * shimmer.abs()) * 0.2))
                .clamp(0.0, 1.0),
        )
    }
    fn particle(&self, index: u32, lag: f64) -> ([f32; 3], f32) {
        let s = self.render_settings();
        let hash = |salt| random(index.wrapping_add(s.seed.wrapping_mul(8191)), salt);
        let t = self.phase - lag;
        let cycle = (f64::from(hash(1)) + t * f64::from(s.lift) * 0.12).rem_euclid(1.0) as f32;
        let fade = (cycle.min(1.0 - cycle) * 12.0).clamp(0.0, 1.0);
        let a = f64::from(hash(2) * TAU) + t * 0.12;
        let radius = hash(3).sqrt() * s.spread * 0.43;
        let wobble = (t * 0.6 + f64::from(hash(4) * TAU)).sin() as f32 * 0.05 * s.turbulence;
        (
            [
                (a.cos() as f32 * radius + wobble) * s.width,
                (cycle - 0.5) * s.height,
                (a.sin() as f32 * radius - wobble) * s.depth,
            ],
            fade,
        )
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        frame: &AnalysisFrame,
        theme: &AppTheme,
        now: Instant,
        live: bool,
    ) {
        if rect.width() < 4.0 || rect.height() < 4.0 {
            return;
        }
        self.advance(now, frame, live);
        let response = ui.interact(
            rect,
            ui.id().with("strata-orbit"),
            egui::Sense::click_and_drag(),
        );
        if response.dragged() && !super::camera::over_navigator(ui) {
            let delta = ui.input(|i| i.pointer.delta());
            if response.dragged_by(egui::PointerButton::Secondary)
                || response.dragged_by(egui::PointerButton::Middle)
                || ui.input(|i| i.modifiers.shift)
            {
                self.settings.pan_x += delta.x / rect.width();
                self.settings.pan_y += delta.y / rect.height();
            } else if let Some(p) = response.interact_pointer_pos() {
                let mut yaw = self.settings.yaw.to_radians();
                let mut elevation = self.settings.elevation.to_radians();
                let mut roll = self.settings.roll.to_radians();
                super::trackball::drag(
                    &mut yaw,
                    &mut elevation,
                    &mut roll,
                    p - delta,
                    p,
                    rect.center(),
                    rect.width().min(rect.height()) * 0.4,
                );
                self.settings.yaw = yaw.to_degrees();
                self.settings.elevation = elevation.to_degrees();
                self.settings.roll = roll.to_degrees();
            }
            self.settings.auto_orbit = false;
        }
        if response.double_clicked() && !super::camera::over_navigator(ui) {
            self.reset_camera();
        }
        if response.hovered() && !super::camera::over_navigator(ui) {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            self.settings.zoom = (self.settings.zoom * (scroll * 0.002).exp()).clamp(0.4, 2.5);
        }
        self.render_settings = Some(self.effective_settings());
        let camera = Camera::fit(rect.shrink(24.0), self.render_settings(), self.orbit as f32);
        if self.settings.show_grid {
            super::camera::grid(ui, rect, |p| camera.project(p).0);
        }
        let items = self.scene(&camera, theme);
        let mut mesh = egui::Mesh::default();
        for item in items {
            match item.shape {
                Primitive::Line(a, b, width) => {
                    if item.glow > 0.0 {
                        mesh_line(
                            &mut mesh,
                            a,
                            b,
                            width + 2.5,
                            item.color.gamma_multiply(item.glow * 0.12),
                        );
                    }
                    mesh_line(&mut mesh, a, b, width, item.color);
                }
                Primitive::Dot(p, radius) => {
                    if item.glow > 0.0 {
                        mesh_dot(
                            &mut mesh,
                            p,
                            radius * 3.0,
                            item.color.gamma_multiply(item.glow * 0.12),
                        );
                    }
                    mesh_dot(&mut mesh, p, radius, item.color);
                }
            }
        }
        ui.painter_at(rect).add(egui::Shape::mesh(mesh));
    }
    fn scene(&self, camera: &Camera, theme: &AppTheme) -> Vec<DrawItem> {
        let s = self.render_settings();
        let cool = s.palette.strata(0.0, theme);
        let n = s.resolution as usize;
        let polar = matches!(s.form, 1 | 2);
        let segments = if polar { n * 3 } else { n * 2 };
        let mut items = Vec::with_capacity(
            s.layers as usize * (segments + n) * (n + 1)
                + s.particles as usize * 2
                + s.grains as usize,
        );
        let add_line = |items: &mut Vec<DrawItem>, a, b, color, width, glow| {
            let (a, da) = camera.project(a);
            let (b, db) = camera.project(b);
            items.push(DrawItem {
                depth: (da + db) * 0.5,
                color,
                glow,
                shape: Primitive::Line(a, b, width),
            });
        };
        if s.show_frame {
            let corners = corners(s.width * 0.51, s.height * 0.5, s.depth * 0.51);
            for i in 0..8 {
                for bit in [1, 2, 4] {
                    let j = i ^ bit;
                    if i < j {
                        add_line(
                            &mut items,
                            corners[i],
                            corners[j],
                            theme.foreground.gamma_multiply(0.14),
                            0.6,
                            0.0,
                        );
                    }
                }
            }
        }
        if s.show_layers {
            for layer in 0..s.layers {
                // Per-layer modulation is constant across this entire membrane.
                let response = self.layer_response(layer);

                let points: Vec<_> = (0..=n)
                    .flat_map(|z| (0..=segments).map(move |x| (x, z)))
                    .map(|(x, z)| {
                        self.surface_with_response(
                            layer,
                            x as f32 / segments as f32 * 2.0 - 1.0,
                            z as f32 / n as f32 * 2.0 - 1.0,
                            response,
                        )
                    })
                    .collect();
                for z in 0..=n {
                    for x in 0..=segments {
                        let index = z * (segments + 1) + x;
                        for (along, next) in [(true, index + 1), (false, index + segments + 1)] {
                            if (along && x == segments)
                                || (!along
                                    && (s.weave < 0.01
                                        || z == n
                                        || (polar && x == segments)
                                        || x % (segments / n) != 0))
                            {
                                continue;
                            }
                            let (a, wa) = points[index];
                            let (b, wb) = points[next];
                            let heat = (wa + wb) * 0.5;
                            let level = layer as f32 / (s.layers - 1) as f32;
                            let band = self.layer_energy[layer as usize].clamp(0., 1.);
                            let rim = if along && (z == n || z == 0) {
                                s.rim * (0.45 + band)
                            } else {
                                0.
                            };
                            let tone = level * 0.72 + 0.15 * heat + 0.13 * band;
                            let color = s
                                .palette
                                .strata(heat + (tone - heat) * s.hue_depth, theme)
                                .gamma_multiply(
                                    s.mesh_opacity
                                        * (0.32 + 0.48 * heat + rim + 0.25 * band)
                                        * s.brightness
                                        * if along { 1. } else { s.weave },
                                );
                            add_line(
                                &mut items,
                                a,
                                b,
                                color,
                                s.line_width * (0.72 + 0.4 * heat + rim),
                                s.glow * (heat + rim).min(1.),
                            );
                        }
                    }
                }
            }
        }
        for i in 0..s.particles {
            let (p, fade) = self.particle(i, 0.0);
            let brightness = (0.35 + random(i, 8) * 0.4) * s.brightness.clamp(0.0, 1.0);
            let color = mix(theme.foreground, cool, 0.35)
                .gamma_multiply(s.particle_opacity * fade * brightness);
            let (screen, depth) = camera.project(p);
            items.push(DrawItem {
                depth,
                color,
                glow: s.glow,
                shape: Primitive::Dot(
                    screen,
                    s.point_size
                        * (0.65 + random(i, 8) * 0.4)
                        * (1.0 + self.modulator.value(Target::Size) * 0.3).max(0.05),
                ),
            });
            if s.trails > 0.0 {
                let (tail, _) = self.particle(i, f64::from(s.trails * 0.35));
                // Skip the wrap segment so a fading particle never draws a streak through the entire stack.
                if (p[1] - tail[1]).abs() < s.height * 0.25 {
                    add_line(&mut items, p, tail, color.gamma_multiply(0.5), 0.5, 0.0);
                }
            }
        }
        if s.show_layers {
            for i in 0..s.grains {
                let layer = i % s.layers;
                let t = self.layer_phase[layer as usize] as f32;
                let id = i + s.seed * 79;
                let phase = random(id, 16) * TAU + t * (0.16 + random(id, 3) * 0.19);
                let u = if matches!(s.form, 1 | 2) {
                    (phase / TAU).fract() * 2. - 1.
                } else {
                    phase.cos() * 0.94
                };
                let v = (phase * 0.64 + random(id, 7) * TAU).sin() * 0.88;
                let (p, heat) = self.surface_with_response(layer, u, v, self.layer_response(layer));
                let (screen, depth) = camera.project(p);
                let color = s.palette.strata((0.49 + 0.46 * heat).min(1.), theme);
                items.push(DrawItem {
                    depth: depth + 0.002,
                    color: mix(color, theme.foreground, 0.32)
                        .gamma_multiply(s.particle_opacity * s.brightness * (0.5 + heat)),
                    glow: s.glow,
                    shape: Primitive::Dot(screen, s.grain_size * (10. + 16. * heat)),
                });
            }
        }
        // Positive camera depth is nearer; translucent primitives paint back to front.
        items.sort_by(|a, b| a.depth.total_cmp(&b.depth));
        items
    }
}

fn random(index: u32, salt: u32) -> f32 {
    let mut x = index
        .wrapping_mul(747_796_405)
        .wrapping_add(salt.wrapping_mul(2_891_336_453));
    x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
    (((x >> 22) ^ x) >> 8) as f32 / 16_777_216.0
}
fn corners(x: f32, y: f32, z: f32) -> [[f32; 3]; 8] {
    std::array::from_fn(|i| {
        [
            if i & 1 == 0 { -x } else { x },
            if i & 2 == 0 { -y } else { y },
            if i & 4 == 0 { -z } else { z },
        ]
    })
}
struct Camera {
    roll: f32,
    yaw: f32,
    elevation: f32,
    scale: f32,
    center: Pos2,
}
impl Camera {
    fn fit(rect: Rect, settings: &StrataSettings, orbit: f32) -> Self {
        let yaw = (settings.yaw + orbit).to_radians();
        let elevation = settings.elevation.to_radians();
        let mut projected = Rect::NOTHING;
        for corner in corners(
            settings.width * 0.5,
            settings.height * 0.5,
            settings.depth * 0.5,
        ) {
            projected.extend_with(Pos2::ZERO + project_direction(yaw, elevation, corner).0);
        }
        let scale = (rect.width().max(1.0) / projected.width())
            .min(rect.height().max(1.0) / projected.height())
            * settings.zoom;
        Self {
            roll: settings.roll.to_radians(),
            yaw,
            elevation,
            scale,
            center: rect.center() + Vec2::new(settings.pan_x, settings.pan_y) * rect.size(),
        }
    }
    fn project(&self, p: [f32; 3]) -> (Pos2, f32) {
        let (point, depth) = project_direction(self.yaw, self.elevation, p);
        (
            self.center
                + Vec2::new(
                    point.x * self.roll.cos() - point.y * self.roll.sin(),
                    point.x * self.roll.sin() + point.y * self.roll.cos(),
                ) * self.scale,
            depth,
        )
    }
}
enum Primitive {
    Line(Pos2, Pos2, f32),
    Dot(Pos2, f32),
}
struct DrawItem {
    depth: f32,
    color: Color32,
    glow: f32,
    shape: Primitive,
}

fn mesh_line(mesh: &mut egui::Mesh, a: Pos2, b: Pos2, width: f32, color: Color32) {
    let direction = b - a;
    if direction.length_sq() < 0.0001 {
        return;
    }
    let normal = Vec2::new(-direction.y, direction.x).normalized();
    let inner = normal * width * 0.5;
    let outer = normal * (width * 0.5 + 0.6);
    let base = mesh.vertices.len() as u32;
    for (p, c) in [
        (a - outer, Color32::TRANSPARENT),
        (b - outer, Color32::TRANSPARENT),
        (a - inner, color),
        (b - inner, color),
        (a + inner, color),
        (b + inner, color),
        (a + outer, Color32::TRANSPARENT),
        (b + outer, Color32::TRANSPARENT),
    ] {
        mesh.colored_vertex(p, c);
    }
    for row in 0..3 {
        let v = base + row * 2;
        mesh.add_triangle(v, v + 1, v + 2);
        mesh.add_triangle(v + 1, v + 3, v + 2);
    }
}
fn mesh_dot(mesh: &mut egui::Mesh, center: Pos2, radius: f32, color: Color32) {
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(center, color);
    for i in 0..8 {
        mesh.colored_vertex(center + Vec2::angled(i as f32 * TAU / 8.0) * radius, color);
    }
    for i in 0..8 {
        mesh.add_triangle(base, base + 1 + i, base + 1 + (i + 1) % 8);
    }
}

impl super::camera::Controlled for Strata {
    fn camera(&mut self) -> super::camera::Camera<'_> {
        let s = &mut self.settings;
        super::camera::Camera {
            yaw: &mut s.yaw,
            elevation: &mut s.elevation,
            roll: &mut s.roll,
            zoom: &mut s.zoom,
            pan_x: &mut s.pan_x,
            pan_y: &mut s.pan_y,
            degrees: true,
            y_up: false,
            enabled: &mut s.auto_orbit,
            speed: &mut s.orbit_speed,
            speed_radians: false,
            default_speed: 2.0,
            speed_limit: 12.0,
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
    use crate::analysis::FrequencyBin;
    use std::time::Duration;

    fn signal() -> AnalysisFrame {
        AnalysisFrame {
            bins: [80.0, 1000.0, 8000.0]
                .into_iter()
                .map(|frequency_hz| FrequencyBin {
                    frequency_hz,
                    magnitude: 0.3,
                    dbfs: -10.0,
                })
                .collect(),
            mix_rms: 0.25,
            ..Default::default()
        }
    }

    #[test]
    fn membranes_stay_in_separate_slabs_with_anchored_edges() {
        let mut strata = Strata {
            phase: 8.2,
            energy: [1.0; 4],
            layer_phase: [8.2; MAX_LAYERS],
            layer_energy: [1.0; MAX_LAYERS],
            ..Default::default()
        };
        strata.settings.sag = 1.0;
        strata.settings.bass_bend = 2.0;
        strata.settings.mid_ripple = 2.0;
        strata.settings.high_shimmer = 2.0;
        strata.settings.turbulence = 1.0;
        strata.settings.twist = 1.0;
        for layers in [2, 7, 12] {
            strata.settings.layers = layers;
            for (width, depth) in [(0.5, 3.0), (3.0, 0.5), (1.8, 1.4)] {
                strata.settings.width = width;
                strata.settings.depth = depth;
                let spacing = strata.settings.height / (layers - 1) as f32;
                for layer in 0..layers {
                    let base = (layer as f32 / (layers - 1) as f32 - 0.5) * strata.settings.height;
                    for x in 0..=20 {
                        for z in 0..=20 {
                            let (p, heat) = strata.surface_with_response(
                                layer,
                                x as f32 * 0.1 - 1.0,
                                z as f32 * 0.1 - 1.0,
                                [4.0; 3],
                            );
                            assert!(p.iter().all(|value| value.is_finite()));
                            assert!((p[1] - base).abs() < spacing * 0.45);
                            assert!(
                                p[0].abs() <= width * 0.5 + 0.0001
                                    && p[2].abs() <= depth * 0.5 + 0.0001
                            );
                            assert!((0.0..=1.0).contains(&heat));
                            if x == 0 || x == 20 || z == 0 || z == 20 {
                                assert!((p[1] - base).abs() < 0.0001);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn music_deforms_membranes_and_frozen_time_stops_motion_and_orbit() {
        let start = Instant::now();
        let mut strata = Strata::default();
        let silent = strata.surface(3, 0.2, 0.3);
        for i in 0..=60 {
            strata.advance(start + Duration::from_millis(i * 16), &signal(), true);
        }
        assert!(strata.energy.iter().all(|e| *e > 0.5));
        let active = strata.surface(3, 0.2, 0.3);
        assert_ne!(active, silent);
        let particle = strata.particle(6, 0.0);
        let orbit = strata.orbit;
        let layers = strata.layer_energy;
        let phases = strata.layer_phase;
        for _ in 0..120 {
            strata.advance(
                start + Duration::from_millis(60 * 16),
                &AnalysisFrame::default(),
                true,
            );
        }
        assert_eq!(strata.surface(3, 0.2, 0.3), active);
        assert_eq!(strata.particle(6, 0.0), particle);
        assert_eq!(strata.orbit, orbit);
        assert_eq!(strata.layer_energy, layers);
        assert_eq!(strata.layer_phase, phases);
        for i in 61..=500 {
            strata.advance(start + Duration::from_millis(i * 16), &signal(), false);
        }
        assert!(strata.energy.iter().all(|e| *e < 0.001));
        assert!(strata.layer_energy.iter().all(|e| *e < 0.001));
    }

    #[test]
    fn logarithmic_bands_cover_spectrum_and_each_tone_moves_only_its_layer() {
        let start = Instant::now();
        for count in 2..=12 {
            let mut previous_high = LOW_HZ;
            for layer in 0..count {
                let (low, high) = layer_range(layer, count);
                assert!((low - previous_high).abs() < 0.01);
                assert!(high > low);
                previous_high = high;
                let weights = layer_weights(layer, count);
                assert!((weights.iter().sum::<f32>() - 1.0).abs() < 0.0001);
                let frame = AnalysisFrame {
                    bins: vec![FrequencyBin {
                        frequency_hz: (low * high).sqrt(),
                        magnitude: 0.3,
                        dbfs: -10.0,
                    }]
                    .into(),
                    mix_rms: 0.3,
                    ..Default::default()
                };
                let mut active = Strata::default();
                active.settings.layers = count;
                let mut silent = Strata::default();
                silent.settings.layers = count;
                for i in 0..=40 {
                    let now = start + Duration::from_millis(i * 16);
                    active.advance(now, &frame, true);
                    silent.advance(now, &AnalysisFrame::default(), true);
                }
                for other in 0..count {
                    if other == layer {
                        assert!(active.layer_energy[other as usize] > 0.5);
                        assert_ne!(
                            active.surface(other, 0.2, 0.3),
                            silent.surface(other, 0.2, 0.3)
                        );
                    } else {
                        assert_eq!(active.layer_energy[other as usize], 0.0);
                        assert_eq!(
                            active.surface(other, 0.2, 0.3),
                            silent.surface(other, 0.2, 0.3)
                        );
                    }
                }
            }
            assert!((previous_high - HIGH_HZ).abs() < 0.1);
        }
    }

    #[test]
    fn frequency_boundaries_are_unique_and_count_changes_remap_without_stale_energy() {
        let start = Instant::now();
        let mut strata = Strata::default();
        let tone = |frequency_hz| AnalysisFrame {
            bins: vec![FrequencyBin {
                frequency_hz,
                magnitude: 0.3,
                dbfs: -10.0,
            }]
            .into(),
            ..Default::default()
        };
        for count in [2, 7, 12] {
            strata.settings.layers = count;
            for layer in 0..count {
                let (low, high) = layer_range(layer, count);
                let targets = layer_targets(&tone(low), &strata.settings);
                assert!(targets[layer as usize] > 0.5);
                assert_eq!(targets.iter().filter(|e| **e > 0.0).count(), 1);
                if layer == count - 1 {
                    assert!(layer_targets(&tone(high), &strata.settings)[layer as usize] > 0.5);
                }
            }
        }
        strata.settings.layers = 7;
        for i in 0..=40 {
            strata.advance(start + Duration::from_millis(i * 16), &tone(80.0), true);
        }
        assert!(strata.layer_energy[1] > 0.5);
        strata.settings.layers = 12;
        // Count changes also remap safely while paused, without advancing clocks.
        strata.advance(start + Duration::from_millis(40 * 16), &tone(80.0), true);
        assert_eq!(strata.layer_energy, [0.0; MAX_LAYERS]);
        for i in 41..=80 {
            strata.advance(start + Duration::from_millis(i * 16), &tone(80.0), true);
        }
        assert!(strata.layer_energy[2] > 0.5);
        assert_eq!(strata.layer_energy[1], 0.0);
        for frequency in [0.0, 19.0, 20_001.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                layer_targets(&tone(frequency), &strata.settings),
                [0.0; MAX_LAYERS]
            );
        }
        let mut invalid = tone(80.0);
        std::sync::Arc::make_mut(&mut invalid.bins)[0].magnitude = f32::NAN;
        assert_eq!(layer_targets(&invalid, &strata.settings), [0.0; MAX_LAYERS]);
        strata.settings.sensitivity = 0.0;
        assert_eq!(
            layer_targets(&tone(80.0), &strata.settings),
            [0.0; MAX_LAYERS]
        );
        strata.clear();
        assert_eq!(strata.layer_energy, [0.0; MAX_LAYERS]);
        assert_eq!(strata.layer_phase, [0.0; MAX_LAYERS]);
    }

    #[test]
    fn particles_wrap_invisibly_and_settings_exclude_simulation() {
        let mut strata = Strata {
            phase: 12.4,
            orbit: 80.0,
            energy: [0.8; 4],
            ..Default::default()
        };
        for i in 0..900 {
            let (p, alpha) = strata.particle(i, 0.0);
            assert!(p.iter().all(|v| v.is_finite()));
            assert!(p[1].abs() <= strata.settings.height * 0.5);
            assert!((0.0..=1.0).contains(&alpha));
        }
        let encoded = serde_json::to_string(&strata.settings_snapshot()).unwrap();
        assert!(
            !encoded.contains("energy")
                && !encoded.contains("phase")
                && !encoded.contains("last_time")
        );
        let settings = serde_json::from_str(&encoded).unwrap();
        strata.apply_settings(&settings);
        assert_eq!(strata.settings_snapshot(), settings);
        let mut unsafe_settings = settings;
        unsafe_settings.layers = 0;
        unsafe_settings.resolution = u32::MAX;
        unsafe_settings.particles = u32::MAX;
        unsafe_settings.zoom = f32::NAN;
        unsafe_settings.release_ms = 0.0;
        strata.apply_settings(&unsafe_settings);
        assert_eq!(strata.settings.layers, 2);
        assert_eq!(strata.settings.resolution, 36);
        assert_eq!(strata.settings.particles, 900);
        assert!(strata.settings.zoom.is_finite());
        assert_eq!(strata.settings.release_ms, 50.0);
    }

    #[test]
    fn polar_surfaces_close_at_the_seam() {
        let mut m = Strata::default();
        for form in [1, 2] {
            m.settings.form = form;
            for v in [-1., -0.7, 0., 0.6, 1.] {
                let (a, _) = m.surface(1, -1., v);
                let (b, _) = m.surface(1, 1., v);
                for (a, b) in a.into_iter().zip(b) {
                    assert!((a - b).abs() < 0.0001);
                }
            }
        }
    }
    #[test]
    fn scene_is_depth_sorted_bounded_and_has_valid_mesh_indices() {
        let mut strata = Strata {
            energy: [1.0; 4],
            layer_energy: [1.0; MAX_LAYERS],
            ..Default::default()
        };
        strata.settings.layers = 12;
        strata.settings.resolution = 36;
        strata.settings.particles = 900;
        strata.settings.grains = 48;
        let theme = AppTheme::default();
        for (form, size, yaw, elevation) in [
            (0, Vec2::new(1600.0, 900.0), -32.0, 18.0),
            (1, Vec2::new(960., 960.), 0., 28.),
            (2, Vec2::new(180.0, 300.0), 90.0, 70.0),
            (3, Vec2::splat(20.0), -180.0, -70.0),
        ] {
            strata.settings.form = form;
            strata.settings.yaw = yaw;
            strata.settings.elevation = elevation;
            let camera = Camera::fit(Rect::from_min_size(Pos2::ZERO, size), &strata.settings, 0.0);
            let scene = strata.scene(&camera, &theme);
            assert!(scene.len() < 68_000);
            assert!(scene.windows(2).all(|pair| pair[0].depth <= pair[1].depth));
            let mut mesh = egui::Mesh::default();
            for item in scene {
                assert!(item.depth.is_finite());
                match item.shape {
                    Primitive::Line(a, b, width) => mesh_line(&mut mesh, a, b, width, item.color),
                    Primitive::Dot(p, radius) => mesh_dot(&mut mesh, p, radius, item.color),
                }
            }
            assert!(mesh.is_valid());
            assert!(mesh.vertices.iter().all(|v| v.pos.is_finite()));
            assert!(mesh.vertices.len() < 550_000);
        }
    }

    #[test]
    #[ignore = "manual rendering timing probe"]
    fn render_timing() {
        let ctx = egui::Context::default();
        let theme = AppTheme::default();
        let frame = signal();
        let mut strata = Strata::default();
        for max_detail in [false, true] {
            if max_detail {
                strata.settings.layers = 12;
                strata.settings.resolution = 36;
                strata.settings.particles = 900;
                strata.settings.grains = 48;
            }
            let start = Instant::now();
            for i in 0..120 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1600.0, 900.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        strata.draw(
                            ui,
                            ui.max_rect(),
                            &frame,
                            &theme,
                            start + Duration::from_millis(i * 16),
                            true,
                        );
                    },
                );
                output.textures_delta.clear();
                std::hint::black_box(ctx.tessellate(output.shapes, output.pixels_per_point));
            }
            eprintln!(
                "Strata {}: {:.2} ms/frame for UI + tessellation",
                if max_detail {
                    "maximum detail"
                } else {
                    "default"
                },
                start.elapsed().as_secs_f64() * 1000.0 / 120.0
            );
        }
    }
    #[test]
    fn every_macro_accepts_one_named_source_offline_without_overwriting_saved_bases() {
        let start = Instant::now();
        let controls = Strata::macro_controls();
        let mut targets = std::collections::HashSet::new();
        for (i, c) in controls.into_iter().enumerate() {
            assert!(targets.insert(c.target));
            let mut model = Strata::default();
            model.settings.modulation.as_mut().unwrap().routes = vec![crate::modulation::Route {
                signal: Some(7),
                target: c.target,
                amount: 0.15,
                ..Default::default()
            }];
            let saved = model.settings.clone();
            let base = Strata::macro_values(&saved)[i];
            let mut snapshot = crate::signals::Snapshot::default();
            snapshot.values.insert(
                7,
                crate::signals::Sample {
                    value: 0.4,
                    input: 0.4,
                    availability: 1.0,
                    status: crate::signals::Status::Live,
                    ..Default::default()
                },
            );
            let frame = AnalysisFrame {
                signals: Some(std::sync::Arc::new(snapshot)),
                ..Default::default()
            };
            model.advance(start, &frame, false);
            model.advance(start + std::time::Duration::from_millis(50), &frame, false);
            assert!(
                model.macro_effective()[i] > base,
                "{} did not receive the source",
                c.label
            );
            assert_eq!(
                model.settings, saved,
                "runtime modulation replaced a manual base"
            );
            assert!((c.min..=c.max).contains(&model.macro_effective()[i]));
        }
    }
}

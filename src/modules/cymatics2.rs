//! Cymatics 2. Spectral interference drives a persistent bed of GPU sand.
use super::{
    AnalysisFrame, ModuleKind, ModuleSettings, Palette, SettingsSection, camera, camera_motion,
    cymatics::gpu, dream::SpectralFlow, frequency::FrequencySettings, properties_combo,
    property_row, registered, settings_group, settings_panel, trackball,
};
use crate::{colors::Gradient, help::HoverHelp, parameter::Parameter};
use egui::Ui;
use std::sync::Arc;
use std::time::Instant;
use symphos_visuals::cymatics_gpu::{CymaticsFrame, DETAIL as N};

pub(super) fn palette() -> Palette {
    Palette::Custom(Gradient::from_hex(&[
        0x112947, 0x276e98, 0x2bd6cd, 0xa6fff1, 0xffda89, 0xff9a56, 0xfff8dc,
    ]))
}
pub(super) const REGISTRATION: registered::Registration = registered::Registration {
    id: "io.symphos.studio.cymatics2",
    kind: ModuleKind::Cymatics2,
    sections: &[
        SettingsSection::Geometry,
        SettingsSection::Particles,
        SettingsSection::Frequency,
        SettingsSection::Response,
        SettingsSection::Appearance,
        SettingsSection::Camera,
    ],
    defaults: || ModuleSettings::Cymatics2(Box::default()),
    normalize: |settings| {
        if let ModuleSettings::Cymatics2(s) = settings {
            s.sanitize()
        }
    },
    create: |settings| {
        let mut m = Cymatics2::default();
        registered::Instance::apply(&mut m, settings);
        Box::new(m)
    },
};

const LOOKS: [&str; 6] = [
    "Tidal rose",
    "Honeycomb",
    "Chladni glass",
    "Spiral tide",
    "Eclipse",
    "Silk star",
];
const QUALITY: [&str; 4] = ["32,768", "65,536", "131,072", "262,144"];
macro_rules! controls {
    ($($field:ident : $default:expr,$min:expr,$max:expr,$group:literal,$label:literal,$help:literal;)*) => {
        #[derive(symphos_motion::ClipMotion)]
        #[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
        #[serde(default)]
        pub(crate) struct Settings {
            $(pub $field:f32,)*
            pub look:usize, pub lobes:usize, pub square:bool, pub quality:usize,
            pub palette:Palette, pub frequency:FrequencySettings, pub paper:[u8;3], pub paper_alpha:u8,
            pub auto_orbit:bool,pub show_gizmo:bool,pub camera_motion:camera_motion::Settings,
        }
        impl Default for Settings {
            fn default()->Self {
                Self {$($field:$default,)*look:0,lobes:6,square:false,quality:2,
                    palette:palette(),frequency:FrequencySettings{floor:-68.,ceiling:-6.,frequency_smoothing:1,smoothing:0.15,decay:96.,..Default::default()},
                    paper:[4,7,15],paper_alpha:255,auto_orbit:false,show_gizmo:false,camera_motion:camera_motion::Settings::y_up_default()}
            }
        }
        impl Settings {
            fn sanitize(&mut self) {
                self.quality=self.quality.min(QUALITY.len()-1);
                self.look=self.look.min(LOOKS.len()-1);
                self.lobes=self.lobes.clamp(2,14);
                $(self.$field=if self.$field.is_finite(){self.$field.clamp($min,$max)}else{$default};)*
                self.frequency.smoothing=self.frequency.smoothing.clamp(0.,0.98);
                self.frequency.decay=self.frequency.decay.clamp(0.,240.);
                self.frequency.ceiling=self.frequency.ceiling.max(self.frequency.floor+1.);
            }
            fn group(&mut self,ui:&mut Ui,group:&str) {
                settings_group(ui,group,|ui|{
                    $(if group==$group {
                        ui.add(Parameter::new(&mut self.$field,$min..=$max,$default)
                            .key(stringify!($field)).text($label)).help_text($help);
                    })*
                });
            }
        }
    }
}
controls! {

    pitch:1.,0.35,1.7,"Pattern","Ring density","Change the spacing of standing waves.";
    twist:0.22,-2.,2.,"Pattern","Twist","Wind the plate modes around the center.";
    coupling:0.48,0.,1.,"Pattern","Interference","Blend in a second family of standing waves.";
    height:0.056,0.,0.22,"Pattern","Relief","Lift the surface out of the plate. Drag to see it from the side.";
    drive:1.2,0.,2.,"Sound","Audio drive","Excitation across the selected frequency range.";
    morph:0.9,0.,2.,"Sound","Mode travel","Let individual frequency bands reshape the pattern.";
    spin:0.24,-2.,2.,"Sound","Rotation","Musical energy turns the pattern. Negative values reverse it.";
    punch:1.1,0.,2.,"Sound","Hit lift","Shake grains free of the nodal lines with short attacks.";
    pull:1.65,0.,4.,"Transport","Node attraction","How quickly moving sand collects along the quiet lines.";
    drag:8.,2.,22.,"Transport","Damping","Higher values stop sliding grains sooner.";
    agitation:0.33,0.,1.5,"Transport","Scatter","Control the amount of jitter near vibration peaks.";
    fluidity:0.58,0.,1.,"Transport","Fluidity","Blend individual impacts into flowing movement.";
    size:1.14,0.4,3.5,"Sand","Grain radius","Grain radius at 1080p. Scales up with output resolution.";
    variation:0.7,0.,1.,"Sand","Size variation","Mix fine dust and larger grains.";
    opacity:0.87,0.,1.,"Sand","Sand opacity","Fade the sand to reveal the underlying plate.";
    exposure:1.,0.,2.5,"Light","Exposure","Brightness of the surface and grains.";
    glow:0.56,0.,2.,"Light","Luster","Light catching on the grains.";
    width:0.095,0.01,0.35,"Light","Node width","Softness of light beneath the sand.";
    contours:0.34,0.,1.5,"Light","Contours","Trace smaller interference fringes across the plate.";
    offset:0.,-1.,1.,"Light","Color shift","Move through the selected gradient.";
    spread:1.,0.,2.,"Light","Color spread","How much of the palette the sand explores.";
    zoom:1.,0.25,3.,"Framing","Zoom","Move closer to the plate.";
    pan_x:0.,-2.,2.,"Framing","Pan X","Horizontal framing.";
    pan_y:0.,-2.,2.,"Framing","Pan Y","Vertical framing.";
    yaw:0.,-100.,100.,"","Yaw","";
    elevation:-1.45,-100.,100.,"","Elevation","";
    roll:0.,-100.,100.,"","Roll","";
    orbit_speed:3.,-90.,90.,"","Orbit speed","";
}

impl Settings {
    // A look changes the physical character and light, keeping the user's
    // frequency range, camera, plate color and grain budget intact.
    pub(crate) fn apply_look(&mut self, index: usize) {
        self.look = index.min(LOOKS.len() - 1);
        self.square = self.look == 2;
        let (lobes, pitch, twist, coupling, spin, drag, pull, agitation, palette) = match self.look
        {
            1 => (
                3,
                1.22,
                0.,
                0.36,
                -0.14,
                10.,
                2.2,
                0.21,
                Palette::Custom(Gradient::from_hex(&[
                    0x371024, 0xc34323, 0xff992a, 0xffdc73, 0xfffbda,
                ])),
            ),
            2 => (
                5,
                0.85,
                0.,
                0.32,
                0.,
                12.,
                2.6,
                0.14,
                Palette::Custom(Gradient::from_hex(&[
                    0x131631, 0x4664bf, 0x81beff, 0xc7efff, 0xffffff,
                ])),
            ),
            3 => (
                4,
                0.77,
                1.08,
                0.39,
                0.52,
                5.,
                1.35,
                0.39,
                Palette::Custom(Gradient::from_hex(&[
                    0x200b56, 0x7e28b5, 0xff4c98, 0xffaf66, 0xfff0ba,
                ])),
            ),
            4 => (
                8,
                1.14,
                -0.18,
                0.29,
                0.16,
                8.,
                1.9,
                0.3,
                Palette::Custom(Gradient::from_hex(&[
                    0x121536, 0x4054b9, 0x84dbe2, 0xe2ffe5, 0xd3a2ff,
                ])),
            ),
            5 => (
                7,
                0.92,
                0.28,
                0.71,
                -0.22,
                6.,
                1.55,
                0.27,
                Palette::Custom(Gradient::from_hex(&[
                    0x102343, 0x0aa789, 0x9bec90, 0xffeb9d, 0xff625d,
                ])),
            ),
            _ => {
                let d = Self::default();
                (
                    d.lobes,
                    d.pitch,
                    d.twist,
                    d.coupling,
                    d.spin,
                    d.drag,
                    d.pull,
                    d.agitation,
                    d.palette,
                )
            }
        };
        self.palette = palette;
        self.lobes = lobes;
        self.pitch = pitch;
        self.twist = twist;
        self.coupling = coupling;
        self.spin = spin;
        self.drag = drag;
        self.pull = pull;
        self.agitation = agitation;
    }
}

#[derive(Default)]
struct Cymatics2 {
    settings: Settings,
    gpu: gpu::View,
    flow: SpectralFlow,
    field: Arc<Vec<[f32; 4]>>,
    phase: f64,
    elapsed: f64,
    envelope: [f32; 8],
    impact: f32,
    scatter: bool,
}

impl Cymatics2 {
    fn advance(&mut self, frame: &AnalysisFrame, live: bool, now: Instant, frozen: bool) -> f32 {
        let s = &self.settings;
        let dt = self
            .flow
            .advance(frame, live, now, frozen, &s.frequency, 3.);
        if dt > 0. {
            let mut peak = 0.0_f32;
            for (level, slow) in self.flow.octaves().into_iter().zip(&mut self.envelope) {
                peak = peak.max(level - *slow);
                *slow += (level - *slow) * (-(-dt / 0.24).exp_m1());
            }
            self.impact = (self.impact * (-dt / 0.12).exp()).max(peak * 2.2).min(1.);
            let [b, m, h] = self.flow.energies(s.drive);
            self.phase += f64::from(dt * s.spin * (b * 0.6 + m * 0.35 + h * 0.2));
            self.elapsed += f64::from(dt);
        }
        dt
    }

    fn plate(&mut self) {
        let s = &self.settings;
        let [b, m, h] = self.flow.energies(s.drive);
        let bands = self.flow.octaves().map(|v| v * s.drive * s.morph);
        let phase = self.phase.rem_euclid(std::f64::consts::TAU) as f32;
        let k = std::f32::consts::PI
            * s.pitch
            * (5.0 + 0.63 * s.morph * b + 0.48 * (bands[0] - bands[1]));
        let l = s.lobes as f32;
        let mix = s.coupling + 0.28 * (bands[3] - bands[5]);
        let lift = self.impact * s.drive * s.punch;
        let field = Arc::make_mut(&mut self.field);
        field.resize(N * N, [0.; 4]);
        let step = 2. / (N - 1) as f32;
        for (i, v) in field.iter_mut().enumerate() {
            let x = (i % N) as f32 * step - 1.;
            let y = (i / N) as f32 * step - 1.;
            let r = (x * x + y * y).sqrt();
            let a = y.atan2(x) + phase + s.twist * r * r + 0.18 * (bands[2] - bands[4]) * r;
            let petal = (l * a).cos();
            let radius = k * r + 0.66 * lift * (1. - r) + 0.55 * bands[6] * (l * a * 2.).cos() * r;

            let angular = (r * 5.).min(1.);
            let base = match s.look {
                1 => {
                    let (sin, cos) = a.sin_cos();
                    let (u, w) = (r * cos, r * sin);
                    let p = k * u;
                    let q = k * w * 0.8660254;
                    ((p + bands[2]).cos() + 2. * (p * 0.5).cos() * q.cos()) * 0.46
                        + mix * (l * a).cos() * angular * 0.55
                }
                2 => {
                    let (sin, cos) = a.sin_cos();
                    let (u, w) = (r * cos, r * sin);
                    let p = l * std::f32::consts::PI * 0.5 + bands[4];
                    ((k * u).cos() * (p * w).cos() - (k * w).cos() * (p * u).cos()) * 0.75
                        + mix * (radius * 1.25).cos()
                }
                3 => {
                    (radius + l * a).sin() * angular * 0.73
                        + mix * (radius * 1.56 - l * a).cos() * angular
                        + 0.28 * radius.cos()
                }
                4 => {
                    (radius * 1.48 + mix * 2.5 * petal * angular).cos() * 0.75
                        + 0.28 * (l * a * 2.).cos() * angular
                }
                5 => {
                    (radius * 0.65).cos() * 0.49
                        + angular
                            * (petal * (radius + bands[1]).sin()
                                + mix * (l * 2. * a).cos() * (radius * 0.52).sin())
                            * 0.72
                }
                _ => {
                    (radius * 0.84).cos() * 0.56
                        + petal * angular * (radius * 0.51 + bands[5]).sin() * 0.86
                        + mix * (radius * 1.54).cos() * 0.64
                }
            };
            let wave = base
                + 0.16 * h * s.morph * (radius * 1.98 + bands[7]).sin()
                + 0.13 * m * s.morph * (radius * 1.32 - l * a).cos() * angular;
            *v = [wave * wave, wave, 0., 0.];
        }
        // The gradient of squared displacement points away from quiet nodes.
        // Limit the steepest slopes to keep the integration stable at high pitch.
        for y in 0..N {
            for x in 0..N {
                let i = y * N + x;
                let dx = (field[if x + 1 < N { i + 1 } else { i }][0]
                    - field[if x > 0 { i - 1 } else { i }][0])
                    / (2. * step);
                let dy = (field[if y + 1 < N { i + N } else { i }][0]
                    - field[if y > 0 { i - N } else { i }][0])
                    / (2. * step);
                let scale = 18. / (324. + dx * dx + dy * dy).sqrt();
                field[i][2] = dx * scale;
                field[i][3] = dy * scale;
            }
        }
    }

    fn frame(&self, dt: f32, aspect: f32, theme: &crate::theme::AppTheme) -> CymaticsFrame {
        let s = &self.settings;
        let [bass, mid, high] = self.flow.energies(s.drive);
        let energy = (bass * 0.44 + mid * 0.34 + high * 0.32).min(1.5);
        let hit = self.impact * s.drive * s.punch;
        let axes = trackball::orientation_axes(s.yaw, s.elevation, s.roll)
            .map(|a| [a[0] as f32, a[1] as f32, a[2] as f32, 0.]);
        let g = s.palette.gradient(theme);
        let [r, gc, b] = s.paper.map(|v| v as f32 / 255.);
        CymaticsFrame {
            clock: [
                dt.min(0.05),
                self.elapsed.rem_euclid(3600.) as f32,
                f32::from(self.scatter),
                13.,
            ],
            geometry: [
                f32::from(!s.square),
                1.,
                4.,
                s.height * (0.65 + 0.46 * energy),
            ],
            motion: [
                s.pull * (0.62 + 0.74 * energy),
                s.drag,
                s.agitation * (0.6 * mid + high + hit),
                s.fluidity * energy * 1.5,
            ],
            grains: [s.size, s.variation, s.opacity, s.glow + high * 0.45],
            lifecycle: [1.35, s.fluidity, 1., N as f32],
            surface: [s.paper_alpha as f32 / 255., s.exposure, s.width, s.contours],
            view: [aspect, s.zoom, s.pan_x, s.pan_y],
            axis_x: axes[0],
            axis_y: axes[1],
            axis_z: axes[2],
            camera: [4., 3.68, 1., energy],
            color: [0., s.spread, s.offset, 1.],
            plate_color: [r, gc, b, 1.],
            gradient: g.gpu(),
            gradient_positions: g.gpu_positions(),
            palette: [
                g.count as f32,
                f32::from(g.cyclic),
                hit,
                f32::from(g.positions.is_some()),
            ],
            ..CymaticsFrame::zero()
        }
    }
}
fn choice(ui: &mut Ui, label: &str, value: &mut usize, names: &[&str]) {
    property_row(ui, label, |ui| {
        properties_combo(label, ui.available_width(), names.len())
            .selected_text(names[*value])
            .show_ui(ui, |ui| {
                for (i, name) in names.iter().enumerate() {
                    ui.selectable_value(value, i, *name);
                }
            });
    });
}

impl registered::Instance for Cymatics2 {
    fn snapshot(&self) -> ModuleSettings {
        ModuleSettings::Cymatics2(Box::new(self.settings.clone()))
    }
    fn apply(&mut self, settings: &ModuleSettings) {
        if let ModuleSettings::Cymatics2(s) = settings {
            self.settings.clone_from(s);
            self.settings.sanitize();
        }
    }
    fn current_palette(&self) -> Palette {
        self.settings.palette
    }
    fn set_palette(&mut self, palette: Palette) {
        self.settings.palette = palette;
    }
    fn studio_look(&mut self) {
        self.settings = Settings::default();
    }
    fn clear_input(&mut self) {
        self.flow.clear();
        self.impact = 0.;
        self.envelope.fill(0.);
    }
    fn camera(&mut self) -> Option<&mut dyn camera::Controlled> {
        Some(self)
    }

    fn controls(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        settings_panel(ui, "Geometry", |ui| {
            let mut look = s.look;
            choice(ui, "Preset", &mut look, &LOOKS);
            if look != s.look {
                s.apply_look(look);
            }
            crate::modules::toggle_row(ui, &mut s.square, "Square plate");
            ui.add(
                Parameter::new(&mut s.lobes, 2..=14, 6)
                    .key("lobes")
                    .text("Symmetry"),
            );
            s.group(ui, "Pattern");
            s.group(ui, "Sound");
        });
        settings_panel(ui, "Particles", |ui| {
            choice(ui, "Grains", &mut s.quality, &QUALITY);
            if ui.button("Redistribute sand").clicked() {
                self.scatter = true;
            }
            s.group(ui, "Transport");
            s.group(ui, "Sand");
        });
        settings_panel(ui, "Frequency Range", |ui| s.frequency.range_controls(ui));
        settings_panel(ui, "Signal Response", |ui| {
            s.frequency.response_controls(ui);
            settings_group(ui, "Display range", |ui| s.frequency.level_controls(ui));
        });
        settings_panel(ui, "Appearance", |ui| {
            settings_group(ui, "Palette", |ui| s.palette.controls(ui));
            property_row(ui, "Plate", |ui| {
                crate::color_picker::color_edit_button_srgba(ui, &mut s.paper, &mut s.paper_alpha)
                    .help_text("Set alpha to zero to reveal layers beneath the sand.");
            });
            s.group(ui, "Light");
        });
        settings_panel(ui, "Camera", |ui| {
            for (key, label, v) in [
                ("yaw", "Yaw °", &mut s.yaw),
                ("elevation", "Elevation °", &mut s.elevation),
                ("roll", "Roll °", &mut s.roll),
            ] {
                let mut deg = v.to_degrees();
                if ui
                    .add(
                        Parameter::new(
                            &mut deg,
                            -180.0..=180.0,
                            if key == "elevation" {
                                (-1.45_f32).to_degrees()
                            } else {
                                0.
                            },
                        )
                        .raw_scale(std::f64::consts::PI / 180.)
                        .key(key)
                        .text(label),
                    )
                    .changed()
                {
                    *v = deg.to_radians();
                }
            }
            s.group(ui, "Framing");
        });
    }
    fn draw(&mut self, ctx: registered::Draw<'_>, runtime: &mut camera::Runtime) {
        let dt = self.advance(ctx.audio, ctx.live, ctx.now, ctx.frozen);
        self.plate();
        camera::draw(self, runtime, ctx.ui, ctx.rect, ctx.now, true, |m, ui| {
            let rect = ctx.rect;
            camera::Controlled::camera(m).interact(ui, rect, "cymatics2-camera");
            m.gpu.show(
                ui,
                rect,
                m.frame(dt, rect.aspect_ratio(), ctx.theme),
                m.field.clone(),
                32768 << m.settings.quality,
            );
        });
        self.scatter = false;
    }
}
impl camera::Controlled for Cymatics2 {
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
    use crate::{analysis::test_audio_frame, modules::ModulePane, theme::AppTheme};
    use std::time::Duration;

    #[test]
    fn looks_are_distinct_bounded_and_freeze_on_pause() {
        let mut m = Cymatics2::default();
        let now = Instant::now();
        let input = test_audio_frame(&[(70., 0.4), (2100., 0.22)]);
        m.advance(&input, true, now, false);
        assert!(m.impact > 0.);
        let mut prints = Vec::new();
        for look in 0..LOOKS.len() {
            m.settings.apply_look(look);
            m.plate();
            assert!(
                m.field
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() < 19.)
            );
            let print: Vec<_> = m.field.iter().step_by(677).map(|v| v[1]).collect();
            assert!(!prints.contains(&print));
            prints.push(print);
        }
        let field = m.field.clone();
        let dt = m.advance(
            &test_audio_frame(&[]),
            false,
            now + Duration::from_secs(1),
            true,
        );
        m.plate();
        assert_eq!(field, m.field);
        assert_eq!(m.frame(dt, 1., &AppTheme::default()).clock[0], 0.);
        m.advance(
            &test_audio_frame(&[]),
            false,
            now + Duration::from_secs(2),
            false,
        );
        m.plate();
        assert_ne!(field, m.field);
    }
    #[test]
    fn bass_and_treble_produce_distinct_fields_and_zero_drive_suppresses_both() {
        let render = |hz, drive| {
            let mut m = Cymatics2::default();
            m.settings.drive = drive;
            m.advance(&test_audio_frame(&[(hz, 0.3)]), true, Instant::now(), false);
            m.plate();
            m.field
        };
        assert_ne!(render(72., 1.), render(7200., 1.));
        assert_eq!(render(72., 0.), render(7200., 0.));
    }
    #[test]
    fn mapped_modes_and_colors_survive_restore() {
        let mut pane = ModulePane::new(ModuleKind::Cymatics2);
        pane.apply_palette(Palette::CoralReef);
        let mut settings = pane.copy_settings();
        let ModuleSettings::Cymatics2(s) = &mut settings else {
            unreachable!()
        };
        s.square = true;
        s.paper = [22, 34, 56];
        s.paper_alpha = 11;
        for (key, v) in [
            ("pull", 0.48),
            ("lobes", 11.),
            ("drag", 6.),
            ("spin", -1.3),
            ("punch", 1.8),
            ("fluidity", 0.82),
        ] {
            assert!(crate::macros::set_many(&mut settings, &[(key.into(), v)]));
            assert!((crate::macros::get(&settings, key).unwrap() - v).abs() < 1e-5);
        }
        pane.apply_macro_settings(&settings);
        let mut other = ModulePane::new(ModuleKind::Plume);
        other.restore(
            &serde_json::from_slice(&serde_json::to_vec(&pane.snapshot()).unwrap()).unwrap(),
        );
        assert_eq!(settings, other.copy_settings());
        assert_eq!(other.current_palette(), Some(Palette::CoralReef));
    }
}

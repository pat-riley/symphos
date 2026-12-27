//! Aurelia. A seeded school of pulsing membranes, with a common spectral clock.
use super::{
    AnalysisFrame, ModuleKind, ModuleSettings, Palette, SettingsSection, camera, camera_motion,
    dream::{SpectralFlow, gpu},
    frequency::FrequencySettings,
    properties_combo, property_row, registered, settings_group, settings_panel, trackball,
};
use crate::{colors::Gradient, help::HoverHelp, parameter::Parameter};
use egui::Ui;
use std::time::Instant;
use symphos_visuals::dream::Frame;

pub(super) fn palette() -> Palette {
    Palette::Custom(Gradient::from_hex(&[
        0x548fe2, 0x254779, 0x101b34, 0x943608, 0xff820e, 0xffc746, 0xfff9ed,
    ]))
}
pub(super) const REGISTRATION: registered::Registration = registered::Registration {
    id: "io.symphos.studio.aurelia",
    kind: ModuleKind::Aurelia,
    sections: &[
        SettingsSection::Geometry,
        SettingsSection::Frequency,
        SettingsSection::Response,
        SettingsSection::Appearance,
        SettingsSection::Camera,
    ],
    defaults: || ModuleSettings::Aurelia(Box::default()),
    normalize: |settings| {
        if let ModuleSettings::Aurelia(s) = settings {
            s.sanitize()
        }
    },
    create: |settings| {
        let mut m = Aurelia::default();
        registered::Instance::apply(&mut m, settings);
        Box::new(m)
    },
};

const QUALITY: [&str; 4] = [
    "Draft · 640 px",
    "Balanced · 960 px",
    "Fine · 1440 px",
    "Ultra · 2160 px",
];
const MAX_BELLS: usize = 12;
macro_rules! controls {
    ($($field:ident : $default:expr,$min:expr,$max:expr,$group:literal,$label:literal,$help:literal;)*) => {
        #[derive(symphos_motion::ClipMotion)]
        #[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
        #[serde(default)]
        pub(crate) struct Settings {
            $(pub $field:f32,)*
            pub count:usize, pub seed:u32, pub spectrogram:bool, pub quality:usize,
            pub palette:Palette, pub frequency:FrequencySettings, pub guides:bool,
            pub auto_orbit:bool,pub show_gizmo:bool,pub camera_motion:camera_motion::Settings,
        }
        impl Default for Settings {
            fn default()->Self {
                Self {$($field:$default,)*count:7,seed:17,spectrogram:false,quality:2,
                    palette:palette(),frequency:FrequencySettings{floor:-68.,ceiling:-6.,frequency_smoothing:1,smoothing:0.15,decay:96.,..Default::default()},
                    guides:true,auto_orbit:false,show_gizmo:false,camera_motion:camera_motion::Settings::y_up_default()}
            }
        }
        impl Settings {
            fn sanitize(&mut self) {
                self.quality=self.quality.min(QUALITY.len()-1);
                self.count=self.count.clamp(1,MAX_BELLS);
                self.seed=self.seed.min(9999);
                $(self.$field=if self.$field.is_finite(){self.$field.clamp($min,$max)}else{$default};)*
                self.frequency.smoothing=self.frequency.smoothing.clamp(0.,0.98);
                self.frequency.decay=self.frequency.decay.clamp(0.,240.);
                self.frequency.ceiling=self.frequency.ceiling.max(self.frequency.floor+1.);
            }
            fn group(&mut self,ui:&mut Ui,group:&str) {
                settings_group(ui,group,|ui|{
                    $(if group==$group && (stringify!($field)!="memory" || self.spectrogram) {
                        ui.add(Parameter::new(&mut self.$field,$min..=$max,$default)
                            .key(stringify!($field)).text($label)).help_text($help);
                    })*
                });
            }
        }
    }
}
controls! {
    size:1.,0.28,2.2,"Shape","Bell size","Width of the membranes before each swimming stroke.";
    height:1.05,0.4,1.85,"Shape","Dome height","Flatten into saucers or stretch into lanterns.";
    spread:0.79,0.,1.4,"Shape","Spread","Spacing across the current.";
    variation:0.8,0.,1.,"Shape","Variation","Vary size, tilt, path and stroke timing using the saved seed.";
    rise:1.,0.,3.,"Swimming","Rise speed","Upward travel through the frame. A lone bell swims in place.";
    tempo:0.92,0.1,3.,"Swimming","Stroke rate","Frequency of the swimming strokes, independent of the upward current.";
    pulse:0.82,0.,1.8,"Swimming","Contraction","Squeeze the rim inward and lift the crown on each stroke.";
    drift:0.8,0.,2.,"Swimming","Sway","Sideways drift and rolling motion.";
    drive:1.,0.,2.,"Sound","Audio drive","Bass opens the bells, midrange excites the membranes and highs light the fine edges.";
    imprint:1.,0.,2.,"Sound","Band relief","Contrast of the measured spectrum on the glass.";
    memory:2.4,0.45,6.,"Sound","History (s)","Time for a sound to travel from the rim to the crown in Spectrogram mode.";
    exposure:1.,0.,3.,"Glass","Exposure","Brightness of the luminous membranes.";
    grain:0.55,0.,1.8,"Glass","Grain","Fine stippled texture on the membrane.";
    rim:0.9,0.,2.,"Glass","Rim light","Thin outline around the open end.";
    lobe:0.86,0.,1.6,"Glass","Inner reflection","Strength of the curved caustic inside each bell.";
    flare:0.75,0.,2.,"Glass","Star flare","Small star of refracted light at the base.";
    opacity:1.,0.,1.,"Glass","Opacity","Fade the entire school over the scene background.";
    haze:0.74,0.,1.,"Water","Deep blue haze","A faint wash over the scene. Zero keeps the background clear for mixing." ;
    dust:0.45,0.,1.5,"Water","Plankton","Sparse drifting flecks of light. Set to zero to hide.";
    offset:0.,-1.,1.,"Water","Color offset","Shift the surface through the palette.";
    zoom:1.,0.25,3.,"Framing","Zoom","Move closer to the membranes.";
    pan_x:0.,-2.,2.,"Framing","Pan X","Horizontal framing.";
    pan_y:0.,-2.,2.,"Framing","Pan Y","Vertical framing.";
    yaw:0.,-100.,100.,"","Yaw","";
    elevation:0.,-100.,100.,"","Elevation","";
    roll:0.,-100.,100.,"","Roll","";
    orbit_speed:3.,-90.,90.,"","Orbit speed","";
}

struct Aurelia {
    settings: Settings,
    gpu: gpu::View,
    flow: SpectralFlow,
    travel: f64,
    stroke: f64,
}
impl Default for Aurelia {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            gpu: gpu::View::aurelia(),
            flow: SpectralFlow::default(),
            travel: 0.,
            stroke: 0.,
        }
    }
}

// Reproducible per-bell variation without a runtime RNG or frame-to-frame jitter.
fn noise(seed: u32, i: usize, stream: u32) -> f32 {
    let mut v = seed + 10000 * (i as u32 + MAX_BELLS as u32 * stream);
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846ca68b);
    (v ^ (v >> 16)) as f32 / u32::MAX as f32 - 0.5
}

impl Aurelia {
    fn advance(&mut self, frame: &AnalysisFrame, live: bool, now: Instant, frozen: bool) {
        let s = &self.settings;
        let dt = self
            .flow
            .advance(frame, live, now, frozen, &s.frequency, s.memory);
        self.stroke += f64::from(dt * s.tempo * 2.55);
        self.travel += f64::from(dt * s.rise * (0.047 + 0.016 * self.flow.energies(s.drive)[0]));
    }

    fn frame(&self, aspect: f32, theme: &crate::theme::AppTheme) -> Frame {
        let s = &self.settings;
        let [bass, mid, high] = self.flow.energies(s.drive);
        let axes = trackball::orientation_axes(s.yaw, s.elevation, s.roll)
            .map(|a| [a[0] as f32, -a[1] as f32, a[2] as f32, 0.]);
        let g = s.palette.gradient(theme);
        // Each pair of vectors holds one bell's projected center and radius,
        // then its projected axis, axial stretch and stroke phase. The packed
        // history already contains all 96 live bands in row zero.
        let mut bells = [[0.; 4]; 24];
        let short = aspect.min(1.);
        let single = s.count == 1;
        for i in 0..s.count {
            let rand = |n| noise(s.seed, i, n) * s.variation;
            let idx = i as f32;
            let depth = 1. - idx / s.count as f32;
            let phase = (self.stroke * (1. + 0.16 * (idx as f64 * 1.8).sin())
                + f64::from(idx * 2.4 + rand(2) * 3.)) as f32;
            let squeeze = (0.5 + 0.5 * phase.sin()).powi(3) * s.pulse;
            let lift = (phase - 0.85).sin() * s.pulse;
            let t = (self.travel + 0.55 + 0.42361 * i as f64 + f64::from(rand(3)) * 0.19).fract()
                as f32;
            let y = if single { 0. } else { (t - 0.5) * 3.05 };
            let fade = if single {
                1.
            } else {
                (t.min(1. - t) * 8.).min(1.)
            };
            let lane = if single {
                0.
            } else {
                ((idx * 0.313 + 0.45).fract() - 0.5 + rand(4) * 0.39) * 1.88
            };
            let x = lane * s.spread * aspect
                + short * s.drift * (0.12 * (phase * 0.32).sin() + 0.028 * lift);
            let z = if single {
                0.
            } else {
                (depth - 0.5 + rand(5) * 0.35) * short
            };
            let radius = short
                * s.size
                * (if single {
                    0.86
                } else {
                    0.28 + 0.48 * depth.powi(2)
                })
                * (1. + rand(6) * 0.46)
                * (1. - 0.186 * squeeze + 0.17 * bass);
            let height = s.height * (1. + rand(7) * 0.82) * (1. + 0.22 * squeeze - 0.055 * bass);
            let lean = rand(8) * 1.29 + s.drift * 0.14 * (phase * 0.49).sin();
            let tilt = -0.29 + rand(9) * 0.56 + 0.082 * lift;
            let axis = [lean.sin() * tilt.cos(), lean.cos() * tilt.cos(), tilt.sin()];
            let project =
                |v: [f32; 3], k: usize| v[0] * axes[0][k] + v[1] * axes[1][k] + v[2] * axes[2][k];
            let dir = std::array::from_fn::<_, 3, _>(|k| project(axis, k));
            let center = [x, y + short * 0.057 * lift, z];
            bells[2 * i] = [
                project(center, 0) - dir[0] * radius * height * 0.36,
                project(center, 1) - dir[1] * radius * height * 0.36,
                radius,
                fade,
            ];
            bells[2 * i + 1] = [dir[0].atan2(dir[1]), dir[2].clamp(-1., 1.), height, phase];
        }
        Frame {
            clock: [
                self.stroke as f32,
                f32::from(s.guides),
                s.count as f32,
                self.travel as f32,
            ],
            shape: [s.rim, s.lobe, s.flare, s.dust],
            motion: [
                s.drive,
                s.imprint,
                f32::from(s.spectrogram),
                self.flow.history.phase as f32,
            ],
            audio: [bass, mid, high, 0.],
            view: [aspect, s.zoom, s.pan_x, s.pan_y],
            axis_x: axes[0],
            axis_y: axes[1],
            axis_z: axes[2],
            light: [s.exposure, s.grain, s.haze, s.opacity],
            color: [s.offset, 1., 0., 0.],
            gradient: g.gpu(),
            gradient_positions: g.gpu_positions(),
            palette: [
                g.count as f32,
                f32::from(g.cyclic),
                0.,
                f32::from(g.positions.is_some()),
            ],
            bands: bells,
            history: self.flow.history.rows,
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

impl registered::Instance for Aurelia {
    fn snapshot(&self) -> ModuleSettings {
        ModuleSettings::Aurelia(Box::new(self.settings.clone()))
    }
    fn apply(&mut self, settings: &ModuleSettings) {
        if let ModuleSettings::Aurelia(s) = settings {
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
    }
    fn camera(&mut self) -> Option<&mut dyn camera::Controlled> {
        Some(self)
    }

    fn controls(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        settings_panel(ui, "Geometry", |ui| {
            property_row(ui, "Surface", |ui| {
                properties_combo("aurelia-pattern",ui.available_width(),2)
                    .selected_text(if s.spectrogram {"Spectrogram"} else {"Spectrum"})
                    .show_ui(ui,|ui|{
                        ui.selectable_value(&mut s.spectrogram,false,"Spectrum");
                        ui.selectable_value(&mut s.spectrogram,true,"Spectrogram");
                    }).response.help_text("Spectrum wraps the current bands around every bell. Spectrogram carries older sounds from the rim to the crown.");
            });
            ui.add(
                Parameter::new(&mut s.count, 1..=MAX_BELLS, 7)
                    .key("count")
                    .text("Bells"),
            )
            .help_text("One bell swims in place. A school rises continuously.");
            ui.add(
                Parameter::new(&mut s.seed, 0..=9999, 17)
                    .key("seed")
                    .text("Seed"),
            )
            .help_text("Use the same seed and variation to reproduce a school.");
            if ui.button("Shuffle school").clicked() {
                s.seed = (s.seed * 7919 + 2713) % 10000;
            }
            s.group(ui, "Shape");
            s.group(ui, "Swimming");
            s.group(ui, "Sound");
        });
        settings_panel(ui, "Frequency Range", |ui| s.frequency.range_controls(ui));
        settings_panel(ui, "Signal Response", |ui| {
            s.frequency.response_controls(ui);
            settings_group(ui, "Display range", |ui| s.frequency.level_controls(ui));
        });
        settings_panel(ui, "Appearance", |ui| {
            choice(ui, "Quality", &mut s.quality, &QUALITY);
            settings_group(ui, "Palette", |ui| s.palette.controls(ui));
            s.group(ui, "Glass");
            s.group(ui, "Water");
            crate::modules::toggle_row(ui, &mut s.guides, "Axis marks")
                .help_text("Fine ticks and crosshairs on the larger bells.");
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
                        Parameter::new(&mut deg, -180.0..=180.0, 0.)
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
        self.advance(ctx.audio, ctx.live, ctx.now, ctx.frozen);
        camera::draw(self, runtime, ctx.ui, ctx.rect, ctx.now, true, |m, ui| {
            let rect = ctx.rect;
            camera::Controlled::camera(m).interact(ui, rect, "aurelia-camera");
            m.gpu.show(
                ui,
                rect,
                m.frame(rect.aspect_ratio(), ctx.theme),
                m.settings.quality,
            );
        });
    }
}
impl camera::Controlled for Aurelia {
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
    fn independent_bands_move_into_history_and_clear_on_a_source_change() {
        let mut m = Aurelia::default();
        let mut now = Instant::now();
        for (index, hz) in [75., 780., 8500.].into_iter().enumerate() {
            let mut audio = test_audio_frame(&[(hz, 0.38)]);
            audio.capture_epoch = index as u64;
            for tick in 1..=10 {
                audio.sequence = tick;
                m.advance(&audio, true, now, false);
                now += Duration::from_millis(20);
            }
            let f = m.frame(1., &AppTheme::default());
            assert!(f.audio[index] > 0.3);
            assert!(
                f.audio[..3]
                    .iter()
                    .enumerate()
                    .all(|(i, v)| i == index || *v < 0.1)
            );
            assert_ne!(f.history[1], [[0; 4]; 6]);
            m.advance(&audio, false, now, true);
            let held = m.frame(1., &AppTheme::default());
            assert_eq!(held.history, f.history);
            assert_eq!(held.bands, f.bands);
            audio.capture_epoch += 1;
            m.advance(&audio, false, now, false);
            assert!(
                m.flow
                    .history
                    .rows
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|v| *v == 0)
            );
        }
    }

    #[test]
    fn seeded_school_rises_in_silence_and_survives_a_round_trip() {
        let mut m = Aurelia::default();
        let theme = AppTheme::default();
        let initial = m.frame(1., &theme);
        let now = Instant::now();
        for i in 0..60 {
            m.advance(
                &AnalysisFrame::default(),
                false,
                now + Duration::from_secs_f64(i as f64 / 60.),
                false,
            );
        }
        assert!(m.frame(1., &theme).bands[0][1] > initial.bands[0][1]);
        let mut pane = ModulePane::new(ModuleKind::Aurelia);
        let mut settings = pane.copy_settings();
        let ModuleSettings::Aurelia(s) = &mut settings else {
            unreachable!()
        };
        s.spectrogram = true;
        s.seed = 991;
        s.count = 12;
        assert!(crate::macros::set_many(
            &mut settings,
            &[
                ("tempo".into(), 1.8),
                ("grain".into(), 0.42),
                ("memory".into(), 3.)
            ]
        ));
        pane.apply_macro_settings(&settings);
        let mut restored = ModulePane::new(ModuleKind::Magno2);
        restored.restore(
            &serde_json::from_slice(&serde_json::to_vec(&pane.snapshot()).unwrap()).unwrap(),
        );
        assert_eq!(restored.copy_settings(), settings);
        let mut other = Aurelia::default();
        assert_eq!(other.frame(1., &theme).bands, initial.bands);
        registered::Instance::apply(&mut other, &settings);
        assert_ne!(other.frame(1., &theme).bands[0], initial.bands[0]);
    }
}

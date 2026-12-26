//! Floraison. Rising tiers of flowers read a downward travelling spectrum.
use super::{
    AnalysisFrame, ModuleKind, ModuleSettings, Palette, SettingsSection, camera, camera_motion,
    dream::{SpectralFlow, gpu},
    frequency::{BANDS, FrequencySettings},
    properties_combo, property_row, registered, settings_group, settings_panel, trackball,
};
use crate::{colors::Gradient, help::HoverHelp, parameter::Parameter};
use egui::Ui;
use std::time::Instant;
use symphos_visuals::dream::Frame;

pub(super) fn palette() -> Palette {
    Palette::Custom(Gradient::from_hex(&[
        0x065057, 0x109b95, 0x78e8d2, 0xc66124, 0xffac54, 0xffdc94,
    ]))
}
pub(super) const REGISTRATION: registered::Registration = registered::Registration {
    id: "io.symphos.studio.floraison",
    kind: ModuleKind::Floraison,
    sections: &[
        SettingsSection::Geometry,
        SettingsSection::Frequency,
        SettingsSection::Response,
        SettingsSection::Appearance,
        SettingsSection::Camera,
    ],
    defaults: || ModuleSettings::Floraison(Box::default()),
    normalize: |settings| {
        if let ModuleSettings::Floraison(s) = settings {
            s.sanitize()
        }
    },
    create: |settings| {
        let mut m = Floraison::default();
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

const MAX_STEMS: usize = 8;
const MAX_PETALS: usize = 16;
macro_rules! controls {
    ($($field:ident : $default:expr,$min:expr,$max:expr,$group:literal,$label:literal,$help:literal;)*) => {
        #[derive(symphos_motion::ClipMotion)]
        #[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
        #[serde(default)]
        pub(crate) struct Settings {
            $(pub $field:f32,)*

            pub stems:usize, pub petals:usize, pub tiers:usize, pub quality:usize,
            pub palette:Palette, pub frequency:FrequencySettings,
            pub auto_orbit:bool,pub show_gizmo:bool,pub camera_motion:camera_motion::Settings,
        }
        impl Default for Settings {
            fn default()->Self {
                Self {$($field:$default,)*stems:5,petals:8,tiers:19,quality:2,
                    palette:palette(),frequency:FrequencySettings{floor:-66.,ceiling:-8.,frequency_smoothing:1,smoothing:0.1,decay:110.,..Default::default()},
                    auto_orbit:false,show_gizmo:false,camera_motion:camera_motion::Settings::y_up_default()}
            }
        }
        impl Settings {
            fn sanitize(&mut self) {
                self.quality=self.quality.min(QUALITY.len()-1);
                self.stems=self.stems.clamp(1,MAX_STEMS);
                self.petals=self.petals.clamp(3,MAX_PETALS);
                self.tiers=self.tiers.clamp(6,30);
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
    bloom:0.76,0.,1.,"Flower","Bloom","Close the plant into buds or unfurl every tier. Map this for a single performance gesture.";
    spread:0.95,0.,1.8,"Flower","Fan out","Open the stems like a fan, independently of the petals.";
    length:1.,0.3,2.,"Flower","Petal length","Reach of each petal from the stem.";
    width:1.,0.15,2.,"Flower","Petal width","Go from threadlike rays to broad overlapping petals.";
    curl:0.8,-1.,2.,"Flower","Curl","Roll the outer lips up or let them fall back.";
    twist:0.56,-2.,2.,"Flower","Spiral","Turn successive tiers around the stem.";
    buds:1.,0.,1.7,"Flower","Buds","Size of the folded scales at the growing tips.";
    florets:0.94,0.,1.6,"Flower","Side flowers","Size of the small outward-facing blossoms.";
    rise:1.,0.,3.,"Motion","Rise speed","Speed of new growth up the stems.";
    weave:0.8,0.,2.,"Motion","Weave","Bend and braid the growing stems in three dimensions.";
    fluidity:0.83,0.,2.,"Motion","Fluidity","Let the tips flutter and flex, with extra motion in active bands.";
    tempo:1.,0.,3.,"Motion","Breathing rate","Tempo of the unfurling wave. Independent of spectrum travel.";
    drive:1.,0.,2.,"Spectrum","Band response","How far each frequency band extends, curls and lights its own petal.";
    echo:0.72,0.,1.,"Spectrum","History mix","At zero every tier responds immediately. At full, the newest sound starts at the tips.";
    memory:2.5,0.45,6.,"Spectrum","Travel time (s)","Time for the spectral wave to roll down from the buds to the root.";
    exposure:1.,0.,2.5,"Material","Exposure","Brightness of the surface.";
    gloss:0.58,0.,2.,"Material","Glaze","Strength of the soft porcelain highlights.";
    veins:0.58,0.,2.,"Material","Veins","Fine ridges following the length of each petal.";
    opacity:1.,0.,1.,"Material","Opacity","Fade the plant over other layers.";
    foliage:0.21,0.,1.,"Pigment","Petal color","Position on the gradient for petals and stems.";
    pollen:0.8,0.,1.,"Pigment","Bud color","Position on the gradient for buds and flower centers.";
    stamen:0.39,0.,1.,"Pigment","Filament color","Position on the gradient for the fine stamens.";
    variation:0.8,0.,1.,"Pigment","Color range","Extend the pigments along the gradient with height and sound.";
    zoom:1.,0.25,3.,"Framing","Zoom","Move closer to the plant.";
    pan_x:0.,-2.,2.,"Framing","Pan X","Horizontal framing.";
    pan_y:0.,-2.,2.,"Framing","Pan Y","Vertical framing.";
    yaw:0.,-100.,100.,"","Yaw","";
    elevation:0.,-100.,100.,"","Elevation","";
    roll:0.,-100.,100.,"","Roll","";
    orbit_speed:3.,-90.,90.,"","Orbit speed","";
}

struct Floraison {
    settings: Settings,
    gpu: gpu::View,
    flow: SpectralFlow,
    travel: f64,
    stroke: f64,
}
impl Default for Floraison {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            gpu: gpu::View::floraison(),
            flow: SpectralFlow::default(),
            travel: 0.,
            stroke: 0.,
        }
    }
}

impl Floraison {
    fn advance(&mut self, frame: &AnalysisFrame, live: bool, now: Instant, frozen: bool) {
        let s = &self.settings;
        let dt = self
            .flow
            .advance(frame, live, now, frozen, &s.frequency, s.memory);
        self.stroke += f64::from(dt * s.tempo);
        self.travel += f64::from(dt * s.rise * (0.87 + 0.46 * self.flow.energies(s.drive)[0]));
    }

    fn frame(&self, aspect: f32, theme: &crate::theme::AppTheme) -> Frame {
        let s = &self.settings;
        let [bass, mid, high] = self.flow.energies(s.drive);
        let axes = trackball::orientation_axes(s.yaw, s.elevation, s.roll)
            .map(|a| [a[0] as f32, -a[1] as f32, a[2] as f32, 0.]);
        let g = s.palette.gradient(theme);

        // Project the 96-band history into petal bands before uploading. This
        // also makes changing the petal count mid-song preserve the echoes.
        let mut bands = [[0.; 4]; 24];
        let phase = self.flow.history.phase as f32;
        let mut history = [[[0u32; 4]; 6]; 24];
        for (row, packed) in self.flow.history.rows.iter().enumerate() {
            for petal in 0..s.petals {
                let range = petal * BANDS / s.petals..(petal + 1) * BANDS / s.petals;
                let mut peak = 0f32;
                let mut sum = 0.;
                let len = range.len() as f32;
                for k in range {
                    let v = packed[k / 16][k / 4 % 4].to_le_bytes()[k % 4] as f32 / 255.;
                    peak = peak.max(v);
                    sum += v * v;
                }
                let strength = (0.72 * peak * peak + 0.48 * sum / len).min(1.);
                history[row][petal / 4][petal % 4] = strength.to_bits();
            }
        }
        // One spine, paired petals and stamens, four bud ranks and three
        // lateral flowers (each with a center, a branch and paired petals).
        let per_stem = 1 + s.tiers * s.petals * 2 + 4 * s.petals + 3 * (2 + 2 * s.petals);
        bands[0] = [
            s.stems as f32,
            s.petals as f32,
            s.tiers as f32,
            per_stem as f32,
        ];
        bands[1] = [s.fluidity, s.twist, s.buds, s.florets];
        bands[2] = [s.foliage, s.pollen, s.stamen, s.variation];
        Frame {
            clock: [
                self.stroke as f32,
                self.travel.fract() as f32,
                phase,
                (s.stems * per_stem) as f32,
            ],
            shape: [s.bloom, s.spread, s.length, s.width],
            motion: [s.curl, s.weave, s.drive, s.echo],
            audio: [bass, mid, high, 0.],
            view: [aspect, s.zoom, s.pan_x, s.pan_y],
            axis_x: axes[0],
            axis_y: axes[1],
            axis_z: axes[2],
            light: [s.exposure, s.gloss, s.veins, s.opacity],
            color: [0., 1., 0., 0.],
            gradient: g.gpu(),
            gradient_positions: g.gpu_positions(),
            palette: [
                g.count as f32,
                f32::from(g.cyclic),
                0.,
                f32::from(g.positions.is_some()),
            ],

            bands,
            history,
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

impl registered::Instance for Floraison {
    fn snapshot(&self) -> ModuleSettings {
        ModuleSettings::Floraison(Box::new(self.settings.clone()))
    }
    fn apply(&mut self, settings: &ModuleSettings) {
        if let ModuleSettings::Floraison(s) = settings {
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
            s.group(ui, "Flower");
            settings_group(ui, "Structure", |ui| {
                ui.add(
                    Parameter::new(&mut s.stems, 1..=MAX_STEMS, 5)
                        .key("stems")
                        .text("Stems"),
                );
                ui.add(Parameter::new(&mut s.petals,3..=MAX_PETALS,8).key("petals").text("Petals per tier")).help_text("Divides the frequency range into one band per petal, low to high around each stem.");
                ui.add(
                    Parameter::new(&mut s.tiers, 6..=30, 19)
                        .key("tiers")
                        .text("Tiers"),
                );
            });
            s.group(ui, "Motion");
            s.group(ui, "Spectrum");
        });
        settings_panel(ui, "Frequency Range", |ui| s.frequency.range_controls(ui));
        settings_panel(ui, "Signal Response", |ui| {
            s.frequency.response_controls(ui);
            settings_group(ui, "Display range", |ui| s.frequency.level_controls(ui));
        });
        settings_panel(ui, "Appearance", |ui| {
            choice(ui, "Quality", &mut s.quality, &QUALITY);
            settings_group(ui, "Palette", |ui| s.palette.controls(ui));

            s.group(ui, "Pigment");
            s.group(ui, "Material");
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
            camera::Controlled::camera(m).interact(ui, rect, "floraison-camera");
            m.gpu.show(
                ui,
                rect,
                m.frame(rect.aspect_ratio(), ctx.theme),
                m.settings.quality,
            );
        });
    }
}
impl camera::Controlled for Floraison {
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
    fn bands_are_independent_and_history_moves_down_in_silence() {
        let mut m = Floraison::default();
        let mut now = Instant::now();
        let theme = AppTheme::default();
        let value = |f: &Frame, row: usize, k: usize| f32::from_bits(f.history[row][k / 4][k % 4]);
        for k in [0, 3, 7] {
            let hz = m.settings.frequency.frequency((k as f32 + 0.5) / 8., 48000);
            let mut audio = test_audio_frame(&[(hz, 0.55)]);
            audio.capture_epoch = k as u64;
            for tick in 1..=9 {
                audio.sequence = tick;
                m.advance(&audio, true, now, false);
                now += Duration::from_millis(20);
            }
            let f = m.frame(1., &theme);
            assert!(value(&f, 0, k) > 0.21, "{k} {}", value(&f, 0, k));
            assert!(value(&f, 0, (k + 4) % 8) < 0.02);
            m.advance(&audio, false, now, true);
            let held = m.frame(1., &theme);
            assert_eq!(held.history, f.history);
            assert_eq!(held.clock, f.clock);
            for _ in 0..30 {
                now += Duration::from_millis(20);
                m.advance(&audio, false, now, false);
            }
            let echo = m.frame(1., &theme);
            assert!(value(&echo, 0, k) < 0.02);
            assert!(value(&echo, 6, k) > 0.2);
            assert_ne!(echo.clock[1], held.clock[1]);
            audio.capture_epoch += 1;
            m.advance(&audio, false, now, false);
            assert!(
                m.frame(1., &theme)
                    .history
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|v| *v == 0)
            );
        }
    }

    #[test]
    fn mapped_flower_settings_and_palette_survive_restore() {
        let mut pane = ModulePane::new(ModuleKind::Floraison);
        pane.apply_palette(Palette::CoralReef);
        let mut settings = pane.copy_settings();
        for (key, v) in [
            ("bloom", 0.14),
            ("spread", 1.2),
            ("curl", -0.45),
            ("fluidity", 1.5),
            ("petals", 15.),
            ("tiers", 27.),
            ("stems", 6.),
            ("echo", 0.31),
            ("pollen", 0.68),
        ] {
            assert!(crate::macros::set_many(&mut settings, &[(key.into(), v)]));
            assert!((crate::macros::get(&settings, key).unwrap() - v).abs() < 1e-5);
        }
        pane.apply_macro_settings(&settings);
        let mut other = ModulePane::new(ModuleKind::Aurelia);
        other.restore(
            &serde_json::from_slice(&serde_json::to_vec(&pane.snapshot()).unwrap()).unwrap(),
        );
        assert_eq!(other.copy_settings(), settings);
        assert_eq!(other.current_palette(), Some(Palette::CoralReef));
    }
}

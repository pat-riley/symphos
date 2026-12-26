//! Caldera. An inward cascade of spectral echoes on nested glass surfaces.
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
        0x201353, 0x4544bf, 0xb49bfd, 0x9b1756, 0xf53c0d, 0xff9c12, 0xffdb64, 0xfff5db,
    ]))
}
pub(super) const REGISTRATION: registered::Registration = registered::Registration {
    id: "io.symphos.studio.caldera",
    kind: ModuleKind::Caldera,
    sections: &[
        SettingsSection::Geometry,
        SettingsSection::Frequency,
        SettingsSection::Response,
        SettingsSection::Appearance,
        SettingsSection::Camera,
    ],
    defaults: || ModuleSettings::Caldera(Box::default()),
    normalize: |settings| {
        if let ModuleSettings::Caldera(s) = settings {
            s.sanitize()
        }
    },
    create: |settings| {
        let mut m = Caldera::default();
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

macro_rules! controls {
    ($($field:ident : $default:expr,$min:expr,$max:expr,$group:literal,$label:literal,$help:literal;)*) => {
        #[derive(symphos_motion::ClipMotion)]
        #[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
        #[serde(default)]
        pub(crate) struct Settings {
            $(pub $field:f32,)*
            pub facets:usize, pub depth:usize, pub spectrogram:bool, pub quality:usize,
            pub palette:Palette, pub frequency:FrequencySettings, pub paper:[u8;3], pub paper_alpha:u8,
            pub auto_orbit:bool,pub show_gizmo:bool,pub camera_motion:camera_motion::Settings,
        }
        impl Default for Settings {
            fn default()->Self {
                Self {$($field:$default,)*facets:7,depth:5,spectrogram:true,quality:2,
                    palette:palette(),frequency:FrequencySettings{floor:-68.,ceiling:-6.,frequency_smoothing:1,smoothing:0.15,decay:96.,..Default::default()},
                    paper:[0;3],paper_alpha:255,auto_orbit:false,show_gizmo:false,camera_motion:camera_motion::Settings::y_up_default()}
            }
        }
        impl Settings {
            fn sanitize(&mut self) {
                self.quality=self.quality.min(QUALITY.len()-1);
                self.facets=self.facets.clamp(2,20);
                self.depth=self.depth.clamp(1,8);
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
    throat:1.,0.23,1.65,"Vessel","Opening","Draw the mouth together or open it into a broad lens.";
    height:1.,0.35,1.8,"Vessel","Height","Stretch the glass column vertically.";
    flare:1.,0.1,2.2,"Vessel","Flare","Spread the ends of the hourglass.";
    fold:0.87,0.,2.,"Fractal","Folding","Bend the lines of light into repeating lobes.";
    ratio:2.14,1.35,3.2,"Fractal","Scale ratio","Magnification between recursive folds.";
    twist:0.36,-2.,2.,"Fractal","Twist","Wind the folds into a spiral around the opening.";
    collapse:1.,-3.,3.,"Flow","Inward speed","Pull patterns toward the center. Negative values reverse the flow.";
    spin:0.22,-2.,2.,"Flow","Spin","Turn the spectral bands and reflections around the vessel.";
    ripple:0.8,0.,2.,"Flow","Ripple","Amount of fluid distortion along the glass.";
    drive:1.,0.,2.,"Sound","Audio drive","Bass contracts the opening, mids ripple the folds and highs light the edges.";
    strike:1.,0.,2.,"Sound","Hit response","Accent new sounds above sustained notes. Turn down for a smoother response.";
    rim:1.,0.,2.,"Sound","Live rim","Trace the current spectrum around the opening, even while older sounds travel inward.";
    imprint:1.,0.,2.5,"Sound","Band relief","How strongly each frequency leaves a luminous trace in the glass.";
    memory:3.,0.45,6.,"Sound","History (s)","Time for a sound to travel from the outside to the center.";
    pulse:0.72,0.,1.7,"Sound","Bass pull","How much bass tightens the opening and accelerates the flow.";
    exposure:1.,0.,3.,"Light","Exposure","Brightness of the entire field.";
    glow:0.92,0.,2.,"Light","Glow","Soft light around the brightest folds.";
    line:1.,0.2,2.8,"Light","Filament width","Thickness of the fine refracted lines.";
    dispersion:0.82,0.,2.,"Light","Dispersion","Separate nearby colors along the glass edges.";
    opacity:1.,0.,1.,"Light","Opacity","Fade the field and background together.";
    offset:0.,-1.,1.,"Light","Color shift","Move the image through the selected gradient.";
    zoom:1.,0.25,3.,"Framing","Zoom","Move closer to the central opening.";
    pan_x:0.,-2.,2.,"Framing","Pan X","Horizontal framing.";
    pan_y:0.,-2.,2.,"Framing","Pan Y","Vertical framing.";
    yaw:0.,-100.,100.,"","Yaw","";
    elevation:0.49,-100.,100.,"","Elevation","";
    roll:0.,-100.,100.,"","Roll","";
    orbit_speed:3.,-90.,90.,"","Orbit speed","";
}

// Follow positive changes within each frequency band so a sustained bass
// note cannot mask a new midrange note or repeatedly fire the same hit.
struct Accents {
    baseline: [f32; BANDS],
    hits: [f32; 3],
}

impl Default for Accents {
    fn default() -> Self {
        Self {
            baseline: [0.; BANDS],
            hits: [0.; 3],
        }
    }
}

impl Accents {
    fn advance(&mut self, flow: &SpectralFlow, frequency: &FrequencySettings, live: bool, dt: f32) {
        if flow.reset {
            *self = Self::default();
        }
        let follow = -(-dt / 0.085).exp_m1();
        let mut rise = [0.0_f32; 3];
        for (i, (&db, base)) in flow
            .input_levels()
            .iter()
            .zip(&mut self.baseline)
            .enumerate()
        {
            let level = if live && db.is_finite() {
                frequency.intensity(db).powi(2)
            } else {
                0.
            };
            let group = i / (BANDS / 3);
            rise[group] = rise[group].max(level - *base);
            *base += (level - *base) * follow;
        }
        for (hit, delta) in self.hits.iter_mut().zip(rise) {
            let target = (2.4 * delta).min(1.);
            let tau = if target > *hit { 0.012 } else { 0.105 };
            *hit += (target - *hit) * (-(-dt / tau).exp_m1());
        }
    }
}

struct Caldera {
    settings: Settings,
    gpu: gpu::View,
    flow: SpectralFlow,
    accents: Accents,
    travel: f64,
    spin: f64,
}
impl Default for Caldera {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            gpu: gpu::View::caldera(),
            flow: SpectralFlow::default(),
            accents: Accents::default(),
            travel: 0.,
            spin: 0.,
        }
    }
}

impl Caldera {
    fn advance(&mut self, frame: &AnalysisFrame, live: bool, now: Instant, frozen: bool) {
        let s = &self.settings;
        let dt = self
            .flow
            .advance(frame, live, now, frozen, &s.frequency, s.memory);
        if frozen {
            return;
        }
        self.accents.advance(&self.flow, &s.frequency, live, dt);
        let [bass, mid, high] = self.flow.energies(s.drive);
        let kick = self.accents.hits[0] * s.drive * s.strike;
        let activity = bass.max(mid).max(high);
        // Keep motion continuous across changes in macro speed or direction.
        let idle = 0.74 - 0.54 * s.drive.min(1.);
        let speed = idle + 0.7 * activity + s.pulse * (0.38 * bass + 1.15 * kick);
        self.travel += f64::from(dt * s.collapse * speed);
        self.spin += f64::from(dt * s.spin);
    }

    fn frame(&self, aspect: f32, theme: &crate::theme::AppTheme) -> Frame {
        let s = &self.settings;
        let [bass, mid, high] = self.flow.energies(s.drive);
        let axes = trackball::orientation_axes(s.yaw, s.elevation, s.roll)
            .map(|a| [a[0] as f32, -a[1] as f32, a[2] as f32, 0.]);
        let g = s.palette.gradient(theme);
        let mut bands = [[0.; 4]; 24];
        let [r, gc, b] = s.paper.map(|v| v as f32 / 255.);
        bands[0] = [r, gc, b, s.paper_alpha as f32 / 255.];
        bands[1] = [s.fold, s.ratio, s.twist, s.ripple];
        let [low, middle, air] = self.accents.hits.map(|h| (h * s.drive * s.strike).min(2.));
        bands[2] = [low, middle, air, s.rim];
        Frame {
            clock: [
                self.travel.rem_euclid(100. * std::f64::consts::TAU) as f32,
                self.spin.rem_euclid(std::f64::consts::TAU) as f32,
                s.facets as f32,
                s.depth as f32,
            ],
            shape: [s.throat, s.height, s.flare, s.line],
            motion: [
                s.drive,
                s.imprint,
                f32::from(s.spectrogram),
                self.flow.history.phase as f32,
            ],
            audio: [bass, mid, high, s.pulse],
            view: [aspect, s.zoom, s.pan_x, s.pan_y],
            axis_x: axes[0],
            axis_y: axes[1],
            axis_z: axes[2],
            light: [s.exposure, s.glow, s.dispersion, s.opacity],
            color: [s.offset, 1., 0., 0.],
            gradient: g.gpu(),
            gradient_positions: g.gpu_positions(),
            palette: [
                g.count as f32,
                f32::from(g.cyclic),
                0.,
                f32::from(g.positions.is_some()),
            ],
            bands,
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

impl registered::Instance for Caldera {
    fn snapshot(&self) -> ModuleSettings {
        ModuleSettings::Caldera(Box::new(self.settings.clone()))
    }
    fn apply(&mut self, settings: &ModuleSettings) {
        if let ModuleSettings::Caldera(s) = settings {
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
        self.accents = Accents::default();
    }
    fn camera(&mut self) -> Option<&mut dyn camera::Controlled> {
        Some(self)
    }

    fn controls(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        settings_panel(ui, "Geometry", |ui| {
            property_row(ui, "Surface", |ui| {
                properties_combo("caldera-pattern",ui.available_width(),2)
                    .selected_text(if s.spectrogram {"Spectrogram"} else {"Spectrum"})
                    .show_ui(ui,|ui|{
                        ui.selectable_value(&mut s.spectrogram,false,"Spectrum");
                        ui.selectable_value(&mut s.spectrogram,true,"Spectrogram");
                    }).response.help_text("Spectrum shows live sound throughout the glass. Spectrogram carries echoes from the rim to the center.");
            });
            s.group(ui, "Vessel");
            ui.add(
                Parameter::new(&mut s.facets, 2..=20, 7)
                    .key("facets")
                    .text("Symmetry"),
            )
            .help_text("Number of mirrored sectors around the opening.");
            ui.add(
                Parameter::new(&mut s.depth, 1..=8, 5)
                    .key("depth")
                    .text("Recursion"),
            )
            .help_text("Number of increasingly small reflections. Lower for faster rendering.");
            s.group(ui, "Fractal");
            s.group(ui, "Flow");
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
            property_row(ui, "Background", |ui| {
                crate::color_picker::color_edit_button_srgba(ui, &mut s.paper, &mut s.paper_alpha)
                    .help_text("Set alpha to zero to reveal layers beneath the glass.");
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
                                0.49_f32.to_degrees()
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
        self.advance(ctx.audio, ctx.live, ctx.now, ctx.frozen);
        camera::draw(self, runtime, ctx.ui, ctx.rect, ctx.now, true, |m, ui| {
            let rect = ctx.rect;
            camera::Controlled::camera(m).interact(ui, rect, "caldera-camera");
            m.gpu.show(
                ui,
                rect,
                m.frame(rect.aspect_ratio(), ctx.theme),
                m.settings.quality,
            );
        });
    }
}
impl camera::Controlled for Caldera {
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
    fn hits_release_over_sustained_notes_and_retrigger_independently() {
        let mut m = Caldera::default();
        let mut now = Instant::now();
        let theme = AppTheme::default();
        let mut bass = test_audio_frame(&[(75., 0.38)]);
        let mut chord = test_audio_frame(&[(75., 0.38), (780., 0.32)]);
        let mut air = test_audio_frame(&[(8500., 0.36)]);
        for tick in 1..=55 {
            bass.sequence = tick;
            m.advance(&bass, true, now, false);
            if tick == 3 {
                assert!(m.accents.hits[0] > 0.5);
            }
            now += Duration::from_millis(16);
        }
        assert!(m.accents.hits[0] < 0.02);
        assert!(m.frame(1., &theme).audio[0] > 0.3);
        for tick in 56..=59 {
            chord.sequence = tick;
            m.advance(&chord, true, now, false);
            now += Duration::from_millis(16);
        }
        let hit = m.frame(1., &theme).bands[2];
        assert!(hit[0] < 0.02 && hit[1] > 0.4 && hit[2] < 0.02);
        air.sequence = 60;
        m.advance(&air, true, now, true);
        assert_eq!(hit, m.frame(1., &theme).bands[2]);
        air.capture_epoch += 1;
        for tick in 60..=63 {
            air.sequence = tick;
            now += Duration::from_millis(16);
            m.advance(&air, true, now, false);
        }
        let hit = m.frame(1., &theme).bands[2];
        assert!(hit[0] == 0. && hit[1] == 0. && hit[2] > 0.4);
        m.settings.drive = 0.;
        let muted = m.frame(1., &theme);
        assert_eq!(&muted.bands[2][..3], &[0.; 3]);
        assert_eq!(&muted.audio[..3], &[0.; 3]);
    }

    #[test]
    fn bass_pull_relaxes_and_retriggers_on_the_same_note() {
        let mut m = Caldera::default();
        let mut now = Instant::now();
        let mut bass = test_audio_frame(&[(75., 0.36)]);
        let mut quiet = test_audio_frame(&[]);
        for tick in 1..=40 {
            let frame = if (5..=36).contains(&tick) {
                &mut quiet
            } else {
                &mut bass
            };
            frame.sequence = tick;
            m.advance(frame, true, now, false);
            now += Duration::from_millis(16);
            match tick {
                4 | 40 => assert!(m.accents.hits[0] > 0.5),
                36 => assert!(m.accents.hits[0] < 0.08),
                _ => {}
            }
        }
    }

    #[test]
    fn independent_bands_move_into_history_and_clear_on_a_source_change() {
        let mut m = Caldera::default();
        let mut now = Instant::now();
        for (index, hz) in [75., 780., 8500.].into_iter().enumerate() {
            let mut audio = test_audio_frame(&[(hz, 0.38)]);
            audio.capture_epoch = index as u64;
            for tick in 1..=12 {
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
            assert_eq!(held.clock, f.clock);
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
    fn current_can_stop_and_reverse_without_resetting() {
        let mut m = Caldera::default();
        let now = Instant::now();
        let audio = AnalysisFrame::default();
        m.advance(&audio, false, now, false);
        assert!(m.travel > 0.);
        m.settings.collapse = 0.;
        let travel = m.travel;
        m.advance(&audio, false, now + Duration::from_millis(20), false);
        assert_eq!(travel, m.travel);
        m.settings.collapse = -0.2;
        m.advance(&audio, false, now + Duration::from_millis(40), false);
        assert!(m.travel > 0. && m.travel < travel);
    }
    #[test]
    fn mapped_folds_and_colors_survive_restore() {
        let mut pane = ModulePane::new(ModuleKind::Caldera);
        pane.apply_palette(Palette::CoralReef);
        let mut settings = pane.copy_settings();
        let ModuleSettings::Caldera(s) = &mut settings else {
            unreachable!()
        };
        s.spectrogram = false;
        s.paper = [22, 34, 56];
        s.paper_alpha = 11;
        for (key, v) in [
            ("throat", 0.48),
            ("facets", 11.),
            ("depth", 6.),
            ("collapse", -1.3),
            ("memory", 2.8),
            ("strike", 0.5),
            ("rim", 1.6),
            ("dispersion", 1.2),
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

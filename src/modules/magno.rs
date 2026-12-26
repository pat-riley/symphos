//! Magno 2. The audio envelopes and moving poles live with the pane. The much
//! larger flock and its trajectories never leave the GPU.
use super::{
    AnalysisFrame, ModuleKind, ModuleSettings, Palette, SettingsSection, camera, camera_motion,
    properties_combo, property_row, registered, settings_group, settings_panel, trackball,
};
use crate::{colors::Gradient, help::HoverHelp, parameter::Parameter, visuals::GpuView};
use egui::Ui;
use std::time::Instant;
use symphos_visuals::Frame;

pub(super) fn palette() -> Palette {
    Palette::Custom(Gradient::from_hex(&[
        0x2916aa, 0x5443ff, 0x9160ff, 0xe188ff, 0xff7dcb, 0xffebff,
    ]))
}

pub(super) const REGISTRATION: registered::Registration = registered::Registration {
    id: "io.symphos.studio.magno-2",
    kind: ModuleKind::Magno2,
    sections: &[
        SettingsSection::Geometry,
        SettingsSection::Appearance,
        SettingsSection::Camera,
    ],
    defaults: || ModuleSettings::Magno2(Box::default()),
    normalize: |s| {
        if let ModuleSettings::Magno2(s) = s {
            s.sanitize()
        }
    },
    create: |s| {
        let mut m = Magno::default();
        registered::Instance::apply(&mut m, s);
        Box::new(m)
    },
};

const COUNTS: [u32; 4] = [65_536, 262_144, 786_432, 2_000_000];
const QUALITY: [&str; 4] = [
    "Draft · 65k",
    "Balanced · 262k",
    "Fine · 786k",
    "Ultra · 2M",
];
const FORMS: [&str; 3] = ["Magnetic storm", "Binary stars", "Polar helix"];

macro_rules! controls {
    ($($field:ident : $default:expr,$min:expr,$max:expr,$group:literal,$label:literal,$help:literal;)*) => {
        #[derive(symphos_motion::ClipMotion)]
        #[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
        #[serde(default)]
        pub(crate) struct Settings {
            $(pub $field:f32,)*
            pub form:usize,pub quality:usize,pub palette:Palette,
            pub auto_orbit:bool,pub show_gizmo:bool,pub camera_motion:camera_motion::Settings,
        }
        impl Default for Settings {
            fn default()->Self {
                Self {$($field:$default,)*form:0,quality:1,palette:palette(),
                    auto_orbit:true,show_gizmo:false,camera_motion:camera_motion::Settings::y_up_default()}
            }
        }
        impl Settings {
            fn sanitize(&mut self) {
                self.quality=self.quality.min(COUNTS.len()-1);
                self.form=self.form.min(FORMS.len()-1);
                $(self.$field=if self.$field.is_finite(){self.$field.clamp($min,$max)}else{$default};)*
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
    spacing:1.,0.3,1.65,"Magnetic field","Core spacing","Spread the magnetic poles apart or pull them together.";
    radius:0.185,0.06,0.4,"Magnetic field","Core radius","Size of the dark, light-bending cores and their collision surfaces.";
    motion:1.,0.,3.,"Magnetic field","Core motion","Speed of the moving constellation. Independent of camera motion.";
    attraction:1.,0.,2.5,"Currents","Attraction","Pull the flock back toward the spinning poles.";
    spin:1.,-2.5,2.5,"Currents","Spin","Strength and direction of rotation around each magnetic axis.";
    flock:0.9,0.,2.,"Currents","Flocking","Local alignment, cohesion and crowd separation. Zero lets each particle move independently.";
    turbulence:1.15,0.,3.,"Currents","Turbulence","Fold the streams into turbulent eddies.";
    drive:1.,0.,2.,"Sound","Audio drive","Bass expands the field, mids stir the vortices and highs illuminate the dust. Zero leaves the field drifting.";
    kick:1.,0.,2.5,"Sound","Hit force","How far new attacks throw particles away from the poles.";
    decay:0.19,0.05,0.8,"Sound","Hit decay (s)","How quickly each local burst dissipates.";
    flares:1.,0.,2.,"Sound","Hit light","Extra rays and rim light on attacks. Turn down for gentler flashes.";
    size:1.22,0.45,3.,"Dust","Grain size","Particle footprint, relative to canvas resolution.";
    streak:0.94,0.,3.,"Dust","Streak length","Stretch the dust along its direction of travel.";
    trails:0.75,0.,3.5,"Dust","Tracer time (s)","How much of the fastest paths to retain in 3D. Zero hides the paths.";
    brightness:1.,0.,3.,"Light","Exposure","Overall light level after lensing and bloom.";
    bloom:1.12,0.,3.,"Light","Bloom","Soft light scattered by the moving dust.";
    lens:0.79,0.,1.6,"Light","Lensing","Refraction and color separation near each core.";
    rim:0.85,0.,3.,"Light","Corona","Crescent of light along each magnetic horizon.";
    hue:0.,-1.,1.,"Light","Palette offset","Slide the field through the gradient.";
    zoom:1.,0.25,3.,"Framing","Zoom","Frame the entire constellation or fly into the field.";
    pan_x:0.,-2.,2.,"Framing","Pan X","Horizontal framing.";
    pan_y:0.,-2.,2.,"Framing","Pan Y","Vertical framing.";
    yaw:0.,-100.,100.,"","Yaw","";
    elevation:0.,-100.,100.,"","Elevation","";
    roll:0.,-100.,100.,"","Roll","";
    orbit_speed:3.,-90.,90.,"","Orbit speed","";
}

#[derive(Default)]
struct Response {
    epoch: Option<u64>,
    sequence: Option<u64>,
    levels: [f32; 5],
    previous: [f32; 5],
    reference: [f32; 5],
    bursts: [f32; 5],
}
impl Response {
    fn follow(&mut self, audio: &AnalysisFrame, live: bool, dt: f32, decay: f32) {
        if self.epoch != Some(audio.capture_epoch) {
            *self = Self {
                epoch: Some(audio.capture_epoch),
                ..Default::default()
            };
        }
        let fresh = live && self.sequence != Some(audio.sequence);
        let mut energy = [0.0_f32; 5];
        if live {
            for bin in audio.bins.iter() {
                if !(24.0..=18000.0).contains(&bin.frequency_hz) || !bin.magnitude.is_finite() {
                    continue;
                }
                let j = [115., 350., 1300., 4800.].partition_point(|&hz| bin.frequency_hz >= hz);
                energy[j] += bin.magnitude.powi(2);
            }
        }
        for (j, e) in energy.into_iter().enumerate() {
            let x = (e.sqrt() * [3.5, 4.2, 5., 7., 10.][j]).min(3.);
            let level = 1. - (-x * 1.45).exp();
            let ms = if level > self.levels[j] { 0.025 } else { 0.22 };
            self.levels[j] += (level - self.levels[j]) * (-(-dt / ms).exp_m1());
            self.bursts[j] *= (-dt / decay).exp();
            if fresh {
                // Only a rising edge injects momentum. A held note lights the
                // plume continuously, even if analysis runs slower than video.
                if self.sequence.is_some() {
                    let rise = (x - self.previous[j]).max(0.) / (0.13 + self.reference[j]);
                    self.bursts[j] = self.bursts[j].max(((rise - 0.1) * 1.1).clamp(0., 1.));
                }
                self.previous[j] = x;
            }
            self.reference[j] += (x - self.reference[j]) * (-(-dt / 0.35).exp_m1());
        }
        self.sequence = live.then_some(audio.sequence);
    }
}

#[derive(Default)]
struct Field {
    time: f64,
    orbit: f64,
    centers: [[f32; 3]; 5],
    velocity: [[f32; 3]; 5],
    initialized: bool,
}

impl Field {
    fn advance(&mut self, s: &Settings, input: &Response, dt: f32, f: &mut Frame) {
        self.time += f64::from(dt);
        self.orbit += f64::from(dt * s.motion);
        let t = self.orbit as f32;
        let count = if s.form == 1 { 2 } else { 5 };
        let bands = input.levels.map(|x| x * s.drive);
        let hits = input.bursts.map(|x| x * s.drive);
        let peak = hits.into_iter().fold(0., f32::max);
        f.clock = [dt, self.time as f32, 0., 0.];
        f.audio = [
            bands[0],
            0.5 * (bands[1] + bands[2]),
            bands[3].max(bands[4]),
            2.4,
        ];
        f.orbs[0] = count as f32;
        f.orb_flare[2] = peak * s.flares;
        for j in 0..count {
            let i = j as f32;
            let a = i * 2.39996 + t * (0.44 + 0.083 * i);
            let b = i * 1.77 + t * 0.77;
            let (level, hit) = if count == 2 {
                let group = if j == 0 { 0..2 } else { 2..5 };
                (
                    bands[group.clone()].iter().copied().fold(0., f32::max),
                    hits[group].iter().copied().fold(0., f32::max),
                )
            } else {
                (bands[j], hits[j])
            };
            let span = s.spacing * (0.90 + 0.17 * bands[0] + 0.11 * hit);
            let rest = match s.form {
                1 => {
                    let side = if j == 0 { 1. } else { -1. };
                    [
                        0.59 * side * (t * 0.72).cos(),
                        0.33 * side * (t * 1.07).sin(),
                        0.54 * side * (t * 0.72).sin(),
                    ]
                }
                2 => [0.34 * a.cos(), (i - 2.) * 0.35, 0.34 * a.sin()],
                _ => [
                    0.56 * a.cos() + 0.14 * b.sin(),
                    0.51 * b.sin() + 0.16 * a.cos(),
                    0.56 * (a + b * 0.37).sin(),
                ],
            };
            for (k, x) in rest.into_iter().enumerate() {
                let target = x * span;
                if !self.initialized {
                    self.centers[j][k] = target;
                }
                let v = &mut self.velocity[j][k];
                *v = (*v + dt * 35. * (target - self.centers[j][k])) * (-dt * 5.5).exp();
                self.centers[j][k] += dt * *v;
            }
            let radius = s.radius * (1.03 - i * 0.055) * (0.88 + level * 0.35 + hit * 0.21);
            f.orb_poses[j][3] = radius;
            let az = a * 1.4 + i;
            let tilt = 0.83 * b.cos();
            f.orb_motion[j] = [
                az.cos() * tilt.cos(),
                tilt.sin(),
                az.sin() * tilt.cos(),
                level,
            ];
            f.orb_colors[j] = [
                if count == 2 {
                    0.25 + i * 0.54
                } else {
                    [0.69, 0.34, 0.55, 0.22, 0.81][j]
                },
                0.,
                0.,
                hit,
            ];
        }
        // Resolve contacts in pairs so opposite charges can exchange momentum.
        for j in 0..count {
            for k in 0..j {
                let d: [f32; 3] = std::array::from_fn(|n| self.centers[j][n] - self.centers[k][n]);
                let distance = d.iter().map(|x| x * x).sum::<f32>().sqrt().max(0.0001);
                let overlap = f.orb_poses[j][3] + f.orb_poses[k][3] - distance;
                if overlap <= 0. || (dt == 0. && self.initialized) {
                    continue;
                }
                let normal = d.map(|x| x / distance);
                let approach = normal
                    .iter()
                    .enumerate()
                    .map(|(n, x)| x * (self.velocity[j][n] - self.velocity[k][n]))
                    .sum::<f32>();
                for (n, x) in normal.into_iter().enumerate() {
                    self.centers[j][n] += x * overlap * 0.5;
                    self.centers[k][n] -= x * overlap * 0.5;
                    self.velocity[j][n] -= x * approach.min(0.) * 0.76;
                    self.velocity[k][n] += x * approach.min(0.) * 0.76;
                }
            }
        }
        self.initialized = true;
        for j in 0..count {
            f.orb_poses[j][..3].copy_from_slice(&self.centers[j]);
        }
    }
}

struct Magno {
    settings: Settings,
    gpu: GpuView,
    last: Option<Instant>,
    response: Response,
    field: Field,
}
impl Default for Magno {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            gpu: GpuView::magno(),
            last: None,
            response: Response::default(),
            field: Field::default(),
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

impl registered::Instance for Magno {
    fn snapshot(&self) -> ModuleSettings {
        ModuleSettings::Magno2(Box::new(self.settings.clone()))
    }
    fn apply(&mut self, settings: &ModuleSettings) {
        if let ModuleSettings::Magno2(s) = settings {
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
        self.response = Response::default();
    }
    fn camera(&mut self) -> Option<&mut dyn camera::Controlled> {
        Some(self)
    }
    fn controls(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        settings_panel(ui, "Geometry", |ui| {
            choice(ui, "Formation", &mut s.form, &FORMS);
            s.group(ui, "Magnetic field");
            s.group(ui, "Currents");
            s.group(ui, "Sound");
        });
        settings_panel(ui, "Appearance", |ui| {
            choice(ui, "Particles", &mut s.quality, &QUALITY);
            settings_group(ui, "Palette", |ui| s.palette.controls(ui));
            s.group(ui, "Dust");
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
        let dt = self.last.replace(ctx.now).map_or(0., |t| {
            ctx.now
                .saturating_duration_since(t)
                .as_secs_f32()
                .min(0.042)
        });
        if !ctx.frozen {
            self.response
                .follow(ctx.audio, ctx.live, dt, self.settings.decay);
        }
        let mut f = Frame::default();
        self.field.advance(
            &self.settings,
            &self.response,
            if ctx.frozen { 0. } else { dt },
            &mut f,
        );
        camera::draw(self, runtime, ctx.ui, ctx.rect, ctx.now, true, |m, ui| {
            let rect = ctx.rect;
            camera::Controlled::camera(m).interact(ui, rect, "magno-camera");
            let s = &m.settings;
            let axes = trackball::orientation_axes(s.yaw, s.elevation, s.roll)
                .map(|a| [a[0] as f32, -a[1] as f32, a[2] as f32, 0.]);
            let g = s.palette.gradient(ctx.theme);
            f.axis_x = axes[0];
            f.axis_y = axes[1];
            f.axis_z = axes[2];
            f.view = [rect.aspect_ratio(), s.zoom, s.pan_x, s.pan_y];
            f.camera = [5., 3.65, 0., 0.];
            f.flock[0] = s.flock;
            f.forces = [s.attraction, s.spin, s.kick, s.turbulence];
            f.look = [s.size, s.streak, 1., s.hue];
            f.light = [0., s.bloom, s.brightness, 0.];
            f.orb_cluster[0] = 1.;
            f.orb_style = [0., 1., 1., 1.];
            f.orb_optics = [1., s.lens, 0., 0.];
            f.orb_corona = [s.rim, 0., s.flares, 0.];
            f.particle_palette = [
                g.count as f32,
                f32::from(g.cyclic),
                0.,
                f32::from(g.positions.is_some()),
            ];
            f.particle_stops = g.gpu();
            f.particle_positions = g.gpu_positions();
            f.particle_color = [0., 0., 1., 1.];
            f.paths = [f32::from(s.trails > 0.), 104., s.trails, 1.05];
            f.path_style = [0.135, 1.5, 0., 0.];
            m.gpu.show(ui, rect, f, COUNTS[s.quality], 1.);
        });
    }
}
impl camera::Controlled for Magno {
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
    use crate::{analysis::FrequencyBin, modules::ModulePane};
    #[test]
    fn onsets_follow_the_routed_band_once_and_release_on_disconnect() {
        for (j, frequency_hz) in [60., 220., 770., 2700., 7900.].into_iter().enumerate() {
            let mut input = Response::default();
            let mut audio = AnalysisFrame::default();
            input.follow(&audio, true, 0.016, 0.19);
            audio.bins = vec![FrequencyBin {
                frequency_hz,
                magnitude: 0.2,
                dbfs: -14.,
            }]
            .into();
            audio.sequence += 1;
            input.follow(&audio, true, 0.016, 0.19);
            assert!(input.levels[j] > 0.2);
            assert_eq!(input.bursts.iter().filter(|x| **x > 0.).count(), 1);
            assert_eq!(input.bursts[j], 1.);
            input.follow(&audio, true, 0.05, 0.19);
            assert!(input.bursts[j] < 0.8);
            audio.sequence += 1;
            input.follow(&audio, true, 0.05, 0.19);
            assert!(input.bursts[j] < 0.6);
            audio.capture_epoch += 1;
            input.follow(&audio, true, 0.05, 0.19);
            assert_eq!(input.bursts, [0.; 5]);
            input.follow(&audio, false, 2., 0.19);
            assert!(input.levels[j] < 0.001);
        }
    }

    #[test]
    fn camera_and_macro_controls_survive_saving_without_the_flock() {
        let mut pane = ModulePane::new(ModuleKind::Magno2);
        let mut settings = pane.copy_settings();
        assert!(crate::macros::set_many(
            &mut settings,
            &[
                ("spin".into(), -1.25),
                ("kick".into(), 0.5),
                ("lens".into(), 0.2),
                ("yaw".into(), 1.0)
            ]
        ));
        pane.apply_macro_settings(&settings);
        let saved = serde_json::to_vec(&pane.snapshot()).unwrap();
        let mut other = ModulePane::new(ModuleKind::Spectrum);
        other.restore(&serde_json::from_slice(&saved).unwrap());
        assert_eq!(other.copy_settings(), settings);
        assert_eq!(other.kind, ModuleKind::Magno2);
        assert_eq!(
            crate::visualizer_catalog::builtin().resolve(REGISTRATION.id),
            Some(other.kind)
        );
    }

    #[test]
    fn field_is_bounded_and_freezes_across_all_formations() {
        let mut s = Settings {
            form: usize::MAX,
            quality: usize::MAX,
            drive: 10.,
            spacing: f32::NAN,
            ..Default::default()
        };
        s.sanitize();
        assert_eq!(COUNTS[s.quality], 2_000_000);
        assert_eq!(s.spacing, 1.);
        assert_eq!(s.drive, 2.);
        let response = Response {
            levels: [1.; 5],
            bursts: [1.; 5],
            ..Default::default()
        };
        let mut field = Field::default();
        for form in 0..FORMS.len() {
            s.form = form;
            let mut frame = Frame::default();
            for _ in 0..1200 {
                field.advance(&s, &response, 1. / 30., &mut frame);
                assert!(frame.orb_poses.iter().flatten().all(|x| x.abs() < 3.));
            }
            let poses = frame.orb_poses;
            field.advance(&s, &response, 0., &mut frame);
            assert_eq!(poses, frame.orb_poses);
        }
    }
}

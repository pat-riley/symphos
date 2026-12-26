//! Plume. Lagrangian strokes on a rising sheet, with elastic detachment.
mod gpu;
use super::{
    AnalysisFrame, ModuleKind, ModuleSettings, Palette, SettingsSection, camera, camera_motion,
    dream::SpectralFlow,
    frequency::{BANDS, FrequencySettings},
    property_row, registered, settings_group, settings_panel, trackball,
};
use crate::{colors::Gradient, help::HoverHelp, parameter::Parameter};
use egui::Ui;
use std::time::Instant;
use symphos_visuals::plume::Stroke;

pub(super) fn palette() -> Palette {
    Palette::Custom(Gradient::from_hex(&[
        0x114b49, 0x178b76, 0x61d59b, 0xc0f9d5, 0xe1845e, 0xffce45, 0x327dc4, 0x145853,
    ]))
}
pub(super) const REGISTRATION: registered::Registration = registered::Registration {
    id: "io.symphos.studio.plume",
    kind: ModuleKind::Plume,
    sections: &[
        SettingsSection::Geometry,
        SettingsSection::Frequency,
        SettingsSection::Response,
        SettingsSection::Appearance,
        SettingsSection::Camera,
    ],
    defaults: || ModuleSettings::Plume(Box::default()),
    normalize: |settings| {
        if let ModuleSettings::Plume(s) = settings {
            s.sanitize()
        }
    },
    create: |settings| {
        let mut m = Plume::default();
        registered::Instance::apply(&mut m, settings);
        Box::new(m)
    },
};

const MAX_LANES: usize = 96;
const ROWS: usize = 62;
const PERIOD: f32 = 3.36;
macro_rules! controls {
    ($($field:ident : $default:expr,$min:expr,$max:expr,$group:literal,$label:literal,$help:literal;)*) => {
        #[derive(symphos_motion::ClipMotion)]
        #[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
        #[serde(default)]
        pub(crate) struct Settings {
            $(pub $field:f32,)*

            pub lanes:usize,
            pub paper:[u8;3],pub paper_alpha:u8,
            pub palette:Palette, pub frequency:FrequencySettings,
            pub auto_orbit:bool,pub show_gizmo:bool,pub camera_motion:camera_motion::Settings,
        }
        impl Default for Settings {
            fn default()->Self {
                Self {$($field:$default,)*lanes:64,paper:[24,26,30],paper_alpha:255,
                    palette:palette(),frequency:FrequencySettings{floor:-68.,ceiling:-8.,frequency_smoothing:1,smoothing:0.11,decay:112.,..Default::default()},
                    auto_orbit:false,show_gizmo:false,camera_motion:camera_motion::Settings::y_up_default()}
            }
        }
        impl Settings {
            fn sanitize(&mut self) {
                self.lanes=self.lanes.clamp(16,MAX_LANES);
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
    rise:1.,0.05,3.,"River","Rise speed","Move all strokes upstream, even in silence.";
    width:1.,0.18,2.2,"River","Spread","Open up the river or bring the lanes together.";
    meander:0.82,0.,2.,"River","Meander","Bend the path of the entire current.";
    folds:1.,0.,2.,"River","Wave height","Sculpt deeper folds and crests through the sheet.";
    scale:1.,0.4,2.5,"River","Wave frequency","Vary the spacing of waves across the river.";
    twist:0.76,-1.8,1.8,"River","Twist","Roll the current toward or away from you.";
    release:0.78,0.,2.,"Particles","Lift off","Let loose feathers drift away from the current. Zero keeps them attached.";
    pull:1.,0.15,3.,"Particles","Cohesion","Spring force that draws loose strokes back into their lanes.";
    drag:0.87,0.25,2.5,"Particles","Damping","Settle the springs or let them swing past their resting positions.";
    turbulence:0.86,0.,2.,"Particles","Eddies","Spin the loose strokes in local currents.";
    drive:1.,0.,2.,"Sound","Band response","Each lane carries a band from bass on the left to treble on the right.";
    surge:0.7,0.,2.,"Sound","Bass surge","Extra upward speed from the low frequencies.";
    memory:3.8,0.5,6.,"Sound","History (s)","Time for an echo to roll from the bottom to the top.";
    echo:0.64,0.,1.,"Sound","History mix","Blend immediate spectral motion with rising echoes.";
    length:1.,0.08,2.6,"Brush","Stroke length","From round motes to long feathers.";
    weight:1.,0.15,2.,"Brush","Thickness","Stroke width relative to the spacing between lanes.";
    edge:0.48,0.,1.8,"Brush","Outline","Pick out the fine lines on the underside of a wave.";
    contrast:1.,0.,2.,"Brush","Shadow depth","Darken the troughs or flatten the lighting.";
    exposure:1.,0.,2.5,"Brush","Exposure","Control brightness without changing the paper.";
    grain:0.7,0.,2.,"Brush","Grain","Fine texture over both paper and colored strokes.";
    opacity:1.,0.,1.,"Brush","Opacity","Fade the entire river, including the paper.";
    offset:0.,-1.,1.,"Pigments","Color shift","Move the color patches along the gradient.";
    wash:1.,0.,1.6,"Pigments","Accent spread","Bring out the accent colors in the current.";
    drift:0.45,0.,2.,"Pigments","Pigment drift","Rate at which the colors travel with the current.";
    focus:0.,-1.,1.,"Lens","Focus plane","Move the focal plane upstream or downstream.";
    aperture:0.98,0.,2.,"Lens","Defocus","Blur strokes near and far. Set to zero for sharp edges throughout.";
    zoom:1.,0.25,3.,"Framing","Zoom","Move closer to the current.";
    pan_x:0.,-2.,2.,"Framing","Pan X","Horizontal framing.";
    pan_y:0.,-2.,2.,"Framing","Pan Y","Vertical framing.";
    yaw:0.,-100.,100.,"","Yaw","";
    elevation:0.,-100.,100.,"","Elevation","";
    roll:0.,-100.,100.,"","Roll","";
    orbit_speed:3.,-90.,90.,"","Orbit speed","";
}

#[derive(Default)]
struct Plume {
    settings: Settings,
    flow: SpectralFlow,
    particles: Vec<Particle>,
    travel: f64,
    pigment: f64,
    epoch: Option<u64>,
}

#[derive(Clone, Copy)]
struct Particle {
    phase: f32,
    slack: f32,
    noise: f32,
    offset: egui::Vec2,
    velocity: egui::Vec2,
    power: f32,
}

fn hash(mut x: u32) -> f32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}
// Time coefficients use multiples of 0.05. Reduce the phase in f64 so
// even an overnight session retains sub-frame movement.
fn wave_time(travel: f64) -> f32 {
    travel.rem_euclid(20. * std::f64::consts::TAU) as f32
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Particle {
    fn new(index: usize) -> Self {
        let r = |j| hash(index as u32 * 4 + j);
        Self {
            phase: (index % ROWS) as f32 + 0.72 * r(0),
            slack: r(1).powi(6),
            noise: r(2) - 0.5,
            offset: egui::Vec2::ZERO,
            velocity: egui::Vec2::ZERO,
            power: 0.,
        }
    }
    fn height(&self, travel: f64) -> f32 {
        ((travel + f64::from(self.phase * PERIOD / ROWS as f32)).rem_euclid(f64::from(PERIOD)))
            as f32
            - PERIOD * 0.5
    }

    // A damped spring in the current's lateral/depth plane keeps each mark
    // attached to its lane. Only the compliant tail of the population sheds.
    fn integrate(&mut self, s: &Settings, dt: f32, u: f32, h: f32, time: f32, power: f32) {
        let attack = (power - self.power).max(0.);
        self.power = power;
        let phase = 5.2 * u + 4.8 * h - 6.1 * time + self.noise * 3.;
        let (sin, cos) = phase.sin_cos();
        let normal = egui::vec2(cos, sin);
        let eddy = smooth((sin + 0.18) * 1.17);
        let lift = s.release * self.slack;
        let force = normal * (lift * (5.6 * eddy * s.turbulence + 15. * power));
        self.velocity += normal * (lift * 1.95 * attack);
        let k = 37. * s.pull;
        let damping = 1.55 * k.sqrt() * s.drag;
        let steps = (dt * 120.).ceil().max(1.) as usize;
        let step = dt / steps as f32;
        for _ in 0..steps {
            let swirl = self.velocity.rot90() * (s.turbulence * 2.5 * cos);
            self.velocity += (force + swirl - k * self.offset - damping * self.velocity) * step;
            self.offset += self.velocity * step;
        }
    }
}

impl Plume {
    fn advance(&mut self, frame: &AnalysisFrame, live: bool, now: Instant, frozen: bool) {
        let s = &self.settings;
        if !frozen && self.epoch != Some(frame.capture_epoch) {
            self.particles.clear();
            self.epoch = Some(frame.capture_epoch);
        }
        let dt = self
            .flow
            .advance(frame, live, now, frozen, &s.frequency, s.memory);
        let count = s.lanes * ROWS;
        self.particles.truncate(count);
        self.particles
            .extend((self.particles.len()..count).map(Particle::new));
        if dt == 0. {
            return;
        }
        let [bass, _, _] = self.flow.energies(s.drive);
        self.travel += f64::from(dt * s.rise * (0.214 + 0.18 * bass * s.surge));
        self.pigment += f64::from(dt * s.drift * 0.22);
        let time = wave_time(self.travel);
        for (lane, group) in self.particles.chunks_mut(ROWS).enumerate() {
            let u = (lane as f32 + 0.5) * 2. / s.lanes as f32 - 1.;
            let mut signal = [0f32; 24];
            for (sample, row) in signal.iter_mut().zip(&self.flow.history.rows) {
                for k in lane * BANDS / s.lanes..(lane + 1) * BANDS / s.lanes {
                    let a = row[k / 16][k / 4 % 4].to_le_bytes()[k % 4] as f32 / 255.;
                    *sample = sample.max(a * a);
                }
            }
            for p in group {
                let h = p.height(self.travel);
                let age = ((h + 1.) * 11.).clamp(0., 22.);
                let phase = self.flow.history.phase as f32;
                let y = (age - phase).max(0.) + (age / phase.max(0.001)).min(1.);
                let i = y as usize;
                let past = signal[i] + (signal[(i + 1).min(23)] - signal[i]) * y.fract();
                let power = ((signal[0] + (past - signal[0]) * s.echo) * s.drive).min(1.65);
                p.integrate(s, dt, u, h, time, power);
            }
        }
    }

    fn strokes(&self, aspect: f32, theme: &crate::theme::AppTheme) -> Vec<Stroke> {
        let s = &self.settings;
        let aspect = aspect.max(0.01);
        let axes = trackball::orientation_axes(s.yaw, s.elevation, s.roll)
            .map(|a| [a[0] as f32, -a[1] as f32, a[2] as f32]);
        let project = |[x, y, z]: [f32; 3]| {
            let component = |i: usize| x * axes[0][i] + y * axes[1][i] + z * axes[2][i];
            let depth = component(2);
            let scale = s.zoom / (1. - 0.17 * depth).max(0.42);
            (
                egui::vec2(
                    component(0) * scale + s.pan_x * aspect,
                    component(1) * scale + s.pan_y,
                ),
                depth,
                scale,
            )
        };
        let mut out = Vec::with_capacity(self.particles.len() + 1);
        let paper = s.paper.map(|v| v as f32 / 255.);
        out.push(Stroke {
            position: [0.; 4],
            shape: [0.; 4],
            color: [
                paper[0],
                paper[1],
                paper[2],
                s.opacity * s.paper_alpha as f32 / 255.,
            ],
            finish: [0., s.grain, 0., aspect],
        });
        let time = wave_time(self.travel);
        let pigment = wave_time(self.pigment);
        let palette = s.palette.gradient(theme);
        let [bass, mid, high] = self.flow.energies(s.drive);
        let breadth = 0.635 * s.width * aspect.clamp(0.36, 1.55).powf(0.62);
        for (id, p) in self.particles.iter().enumerate() {
            let u = ((id / ROWS) as f32 + 0.5) * 2. / s.lanes as f32 - 1.;
            let h = p.height(self.travel);
            let power = p.power;
            let fade = smooth((PERIOD * 0.5 - h.abs()) / 0.31);
            let q = u * s.scale;
            // Two superimposed travelling waves roll a fan of streamlines in
            // depth. Project their tangents so the strokes turn with the flow.
            let wave = 8.65 * h - 4.3 * time
                + 0.96 * (5.8 * q - 2. * time + 2.4 * h).sin()
                + 0.58 * (2.8 * q + time).sin()
                + 0.34 * (11.8 * q - 4.1 * h + 1.6 * time).cos();
            let crest = 0.5 + 0.5 * wave.cos();
            let curl = (7. * h - 4. * time + 2.7 * q).sin();
            let tilt = s.twist * (4.2 * h - 2.6 * time + 1.7 * u).sin();
            let ripple = s.folds * (1. + 0.28 * mid);
            let drift = s.meander
                * (0.20 * (3.6 * h - 2.9 * time + 0.2).sin()
                    + 0.064 * (6.8 * h - 3.4 * time).sin());
            let fan = 1. + 0.14 * (5.2 * h - time * 2.).cos() + 0.12 * bass;
            let x = breadth
                * (drift + u * fan * (1. - 0.17 * tilt.abs()) + ripple * 0.055 * wave.sin());
            let y = h
                + ripple * (0.098 * (5. * q + 3. * h - time).sin() + 0.05 * tilt + 0.026 * curl)
                + 0.05 * power;
            let z = ripple * (0.29 * wave.sin() - 0.22 * u * u + 0.32 * tilt * u + power * 0.21);
            let pos = [x + p.offset.x, y, z + p.offset.y];
            let (xy, depth, scale) = project(pos);
            let curvature = ripple
                * (0.75 * (4.4 * h - 2.85 * time + u).sin() + 0.36 * wave.cos() - 0.32 * curl);
            let slope = breadth
                * (curvature + 0.53 * s.meander * (3.6 * h - 2.9 * time + 0.2).cos()
                    - 0.31 * u * tilt)
                + 0.27 * p.velocity.x;
            let (tip, _, _) = project([
                pos[0] + 0.03 * slope,
                y + 0.03,
                pos[2] + 0.028 * wave.cos() * ripple,
            ]);
            let angle = (tip.x - xy.x).atan2(tip.y - xy.y);
            let focus = 0.88 * h - 0.42 * depth - s.focus;
            let blur = 0.015 * s.aperture * smooth((focus.abs() - 0.05) * 1.6) * scale;
            let radius = breadth / s.lanes as f32
                * s.weight
                * scale
                * (1.04 + 0.12 * p.noise + 0.16 * power);
            let len =
                0.043 * s.length * scale * (0.91 + 0.41 * p.noise + 0.74 * power + 0.17 * crest);
            let extent = radius + len + blur * 2.;
            if xy.x.abs() > aspect + extent || xy.y.abs() > 1. + extent {
                continue;
            }
            let m = h - pigment;
            let dye = 0.5 + 0.5 * (4.6 * u + 3. * m + 0.82 * (8. * u - 4. * m).sin()).sin();
            let patch = (6.3 * u + 1.65 * m + 0.71 * (4. * m - 1.5 * u).sin()).cos()
                + 0.53 * (3.5 * u - 5.1 * m).sin()
                + 0.27 * (13. * u + 6.2 * m).cos();
            let accent = smooth((patch - 0.63) * 1.85) * s.wash;
            let base = 0.04 + 0.235 * dye + 0.14 * crest + 0.04 * p.noise;
            let position = (base
                + accent * (0.59 + 0.28 * (2.5 * m + 1.1 * u).sin() - base)
                + s.offset
                + 0.06 * power)
                .rem_euclid(1.);
            let [r, g, b, a] = palette.color(position).to_srgba_unmultiplied();
            let shade = (0.115
                + 0.87 * smooth((crest - 0.26) * 1.43)
                + 0.19 * p.noise
                + 0.37 * power
                + 0.08 * high)
                .clamp(0.05, 1.34);
            let light = (0.89 + (shade - 0.89) * s.contrast).max(0.035) * s.exposure;
            out.push(Stroke {
                position: [xy.x, xy.y, depth, angle],
                shape: [len, radius, blur, s.edge * s.exposure],
                color: [
                    r as f32 / 255.,
                    g as f32 / 255.,
                    b as f32 / 255.,
                    a as f32 / 255. * fade * s.opacity,
                ],
                finish: [light, s.grain, 0.14 * len * curvature, aspect],
            });
        }
        out[1..].sort_unstable_by(|a, b| a.position[2].total_cmp(&b.position[2]));
        out
    }
}
impl registered::Instance for Plume {
    fn snapshot(&self) -> ModuleSettings {
        ModuleSettings::Plume(Box::new(self.settings.clone()))
    }
    fn apply(&mut self, settings: &ModuleSettings) {
        if let ModuleSettings::Plume(s) = settings {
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
        self.particles.clear();
    }
    fn camera(&mut self) -> Option<&mut dyn camera::Controlled> {
        Some(self)
    }

    fn controls(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        settings_panel(ui, "Geometry", |ui| {
            s.group(ui, "River");
            ui.add(Parameter::new(&mut s.lanes,16..=MAX_LANES,64).key("lanes").text("Lanes"))
                .help_text("Number of spectral lanes. Each contains the same 62 particles throughout playback.");
            s.group(ui, "Particles");
            s.group(ui, "Sound");
        });
        settings_panel(ui, "Frequency Range", |ui| s.frequency.range_controls(ui));
        settings_panel(ui, "Signal Response", |ui| {
            s.frequency.response_controls(ui);
            settings_group(ui, "Display range", |ui| s.frequency.level_controls(ui));
        });
        settings_panel(ui, "Appearance", |ui| {
            settings_group(ui, "Palette", |ui| s.palette.controls(ui));
            property_row(ui, "Paper", |ui| {
                crate::color_picker::color_edit_button_srgba(ui, &mut s.paper, &mut s.paper_alpha)
                    .help_text("Background color. Set alpha to zero to reveal the scene beneath.");
            });
            s.group(ui, "Pigments");
            s.group(ui, "Brush");
            s.group(ui, "Lens");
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
            camera::Controlled::camera(m).interact(ui, rect, "plume-camera");
            gpu::show(ui, rect, m.strokes(rect.aspect_ratio(), ctx.theme));
        });
    }
}
impl camera::Controlled for Plume {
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
    fn current_wraps_in_silence_and_freezes_without_reseeding() {
        let mut m = Plume::default();
        m.settings.lanes = 16;
        m.settings.rise = 3.;
        let now = Instant::now();
        let frame = test_audio_frame(&[]);
        m.advance(&frame, false, now, false);
        let initial = m.particles.iter().map(|p| p.phase).collect::<Vec<_>>();
        for i in 1..=120 {
            let last = m.travel;
            m.advance(&frame, false, now + Duration::from_millis(i * 50), false);
            assert!(m.travel > last);
            assert_eq!(m.particles.len(), 16 * ROWS);
        }
        assert!(m.travel > f64::from(PERIOD));
        assert!(m.particles.iter().map(|p| p.phase).eq(initial));
        let theme = AppTheme::default();
        let before = m.strokes(0.8, &theme);
        m.advance(&frame, false, now + Duration::from_secs(7), true);
        assert_eq!(before, m.strokes(0.8, &theme));
    }

    #[test]
    fn bass_speeds_the_current_and_each_band_lifts_its_own_lane() {
        let mut m = Plume::default();
        m.settings.echo = 0.;
        let mut now = Instant::now();
        for (epoch, hz, low) in [(1, 75., true), (2, 8500., false)] {
            let mut frame = test_audio_frame(&[(hz, 0.55)]);
            frame.capture_epoch = epoch;
            let start = m.travel;
            for i in 1..=10 {
                frame.sequence = i;
                m.advance(&frame, true, now, false);
                now += Duration::from_millis(20);
            }
            let (l, r) = m.particles.split_at(m.particles.len() / 2);
            let (active, idle) = if low { (l, r) } else { (r, l) };
            assert!(active.iter().any(|p| p.power > 0.2));
            assert!(idle.iter().all(|p| p.power < 0.02));
            assert_eq!(m.travel - start > 0.046, low);
            frame.capture_epoch += 1;
            m.advance(&frame, false, now, false);
            assert!(m.particles.iter().all(|p| p.power == 0.));
            now += Duration::from_millis(20);
        }
    }

    #[test]
    fn loose_strokes_peel_off_and_return_under_damping() {
        let mut s = Settings::default();
        let mut p = Particle::new(10);
        p.slack = 1.;
        for _ in 0..10 {
            p.integrate(&s, 1. / 60., 0., 0., 0., 0.8);
        }
        assert!(p.offset.length() > 0.06);
        s.release = 0.;
        for _ in 0..240 {
            p.integrate(&s, 1. / 60., 0., 0., 0., 0.);
        }
        assert!(p.offset.length() < 1e-5 && p.velocity.length() < 1e-5);
    }

    #[test]
    fn mapped_river_and_palette_survive_restore() {
        let mut pane = ModulePane::new(ModuleKind::Plume);
        pane.apply_palette(Palette::CoralReef);
        let mut settings = pane.copy_settings();
        for (key, v) in [
            ("rise", 0.45),
            ("release", 1.6),
            ("pull", 2.),
            ("aperture", 0.1),
            ("width", 1.4),
            ("lanes", 47.),
            ("echo", 0.78),
            ("grain", 0.22),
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

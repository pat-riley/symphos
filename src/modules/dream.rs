//! Three original distance-field sculptures with bounded GPU work and shared
//! audio/palette/camera conventions. Settings contain no GPU or simulation state.
mod gpu;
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
}
impl Kind {
    fn forms(self) -> [&'static str; 3] {
        match self {
            Self::Cathedral => ["Resonant nave", "Rose choir", "Crystal basilica"],
            Self::Asterion => ["Coral intelligence", "Crystal recursion", "Orbital seed"],
            Self::Undertow => ["Tidal aperture", "Gyroid reef", "Twin vortices"],
        }
    }
}
macro_rules! parameters {
 ($($field:ident:$default:expr,$min:expr,$max:expr,$section:literal,$label:literal,$help:literal;)*)=>{
 #[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
 #[serde(default)]
 pub(crate) struct Settings {
    $(pub $field:f32,)* pub form:usize,pub quality:usize,pub palette:Palette,pub frequency:FrequencySettings,
    pub yaw:f32,pub elevation:f32,pub roll:f32,pub zoom:f32,pub pan_x:f32,pub pan_y:f32,
    pub orthographic:bool,pub auto_orbit:bool,pub orbit_speed:f32,pub camera_motion:super::camera_motion::Settings,pub show_gizmo:bool,
 }
 impl Default for Settings {fn default()->Self {Self {
    $($field:$default,)*form:0,quality:1,palette:Palette::Ice,frequency:FrequencySettings {floor:-72.,ceiling:-6.,frequency_smoothing:2,..Default::default()},
    yaw:0.42,elevation:0.18,roll:0.,zoom:1.,pan_x:0.,pan_y:0.,orthographic:false,auto_orbit:true,orbit_speed:3.,camera_motion:super::camera_motion::Settings::y_up_default(),show_gizmo:false,
 }}}
 impl Settings {
    fn sanitize(&mut self) {let d=Self::default();$(self.$field=if self.$field.is_finite(){self.$field.clamp($min,$max)}else{d.$field};)*self.form=self.form.min(2);self.quality=self.quality.min(2);
      for (v,default,limit) in [(&mut self.yaw,d.yaw,100.),(&mut self.elevation,d.elevation,100.),(&mut self.roll,d.roll,100.),(&mut self.pan_x,0.,3.),(&mut self.pan_y,0.,3.),(&mut self.orbit_speed,3.,90.)] {*v=if v.is_finite(){v.clamp(-limit,limit)}else{default};}
      self.zoom=if self.zoom.is_finite(){self.zoom.clamp(0.25,3.)}else{1.};
    }
    fn controls(&mut self,ui:&mut egui::Ui,section:&str){$(if section==$section && stringify!($field)!="complexity" {ui.add(Parameter::new(&mut self.$field,$min..=$max,$default).key(stringify!($field)).text($label)).help_text($help);})*}
 }
 };
}
parameters! {
 complexity:5.,3.,9.,"Geometry","Structure","Ribs, folds or recursive generations. The Asterion field is capped at six generations; all ray-march work is bounded.";
 scale:1.,0.3,1.4,"Geometry","Sculpture scale","Size of the sculpture in its world. Zoom controls framing separately.";
 thickness:0.07,0.025,0.22,"Geometry","Wall / branch thickness","Thickness of arches, crystal branches or tidal membranes. Fine detail needs higher quality.";
 twist:0.7,-3.,3.,"Geometry","Twist","Bend architecture, rotate recursive folds or twist vortex membranes.";
 flow:0.35,0.,2.,"Flow & Motion","Internal flow","Speed of internal movement. Independent of the camera's auto-orbit. Zero holds the underlying sculpture while audio remains responsive.";
 reactivity:1.,0.,2.,"Signal Response","Audio deformation","How strongly measured audio changes the shape. Bass breathes, mids reshape structure and high frequencies illuminate local detail.";
 attack_ms:35.,5.,500.,"Signal Response","Attack ms","Time for the sculpture to follow rising audio. Lower values feel more immediate.";
 release_ms:450.,30.,3000.,"Signal Response","Release ms","How slowly frequency-driven deformation relaxes. Independent of motion speed.";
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
            Kind::Cathedral => Self {
                palette: Palette::Ice,
                complexity: 7.,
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
                scale: 1.18,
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
                flow: 0.6,
                glow: 1.1,
                ..Default::default()
            },
        };
        let module = match kind {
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
pub(super) const UNDERTOW: super::registered::Registration = super::registered::Registration {
    id: "io.symphos.season-one.undertow",
    kind: super::ModuleKind::Undertow,
    sections: {
        use super::SettingsSection::*;
        &[Geometry, Frequency, Response, Flow, Appearance, Camera]
    },
    defaults: || super::ModuleSettings::Undertow(Box::new(Settings::for_kind(Kind::Undertow))),
    normalize: |settings| undertow_settings_mut(settings).sanitize(),
    create: |settings| {
        let mut dream = Undertow(Dream::new(Kind::Undertow));
        super::registered::Instance::apply(&mut dream, settings);
        Box::new(dream)
    },
};

fn undertow_settings_mut(settings: &mut super::ModuleSettings) -> &mut Settings {
    let super::ModuleSettings::Undertow(s) = settings else {
        unreachable!("Undertow registration")
    };
    s
}

struct Undertow(Dream);

impl super::registered::Instance for Undertow {
    fn snapshot(&self) -> super::ModuleSettings {
        super::ModuleSettings::Undertow(Box::new(self.0.settings_snapshot()))
    }
    fn apply(&mut self, settings: &super::ModuleSettings) {
        let super::ModuleSettings::Undertow(s) = settings else {
            unreachable!("Undertow registration")
        };
        self.0.apply_settings(s);
    }
    fn controls(&mut self, ui: &mut egui::Ui) {
        self.0.controls(ui);
    }
    fn set_palette(&mut self, palette: Palette) {
        self.0.set_palette(palette);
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

pub(super) struct Dream {
    kind: Kind,
    settings: Settings,
    gpu: gpu::View,
    data: FrequencyData,
    bands: [f32; BANDS],
    time: f64,
    last: Option<Instant>,
    epoch: Option<u64>,
}
impl Dream {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            settings: Settings::for_kind(kind),
            gpu: Default::default(),
            data: Default::default(),
            bands: [0.; BANDS],
            time: 0.,
            last: None,
            epoch: None,
        }
    }
    pub fn settings_snapshot(&self) -> Settings {
        self.settings.clone()
    }
    pub fn apply_settings(&mut self, s: &Settings) {
        self.settings = s.clone();
        self.settings.sanitize();
        if self.kind == Kind::Asterion {
            self.settings.complexity = self.settings.complexity.min(6.);
        }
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
        self.gpu = Default::default();
    }
    pub fn clear_input_history(&mut self) {
        self.data.clear();
        self.bands.fill(0.);
        self.last = None;
        self.epoch = None;
    }
    pub fn controls(&mut self, ui: &mut egui::Ui) {
        self.settings.sanitize();
        let kind = self.kind;
        let s = &mut self.settings;
        settings_panel(ui, "Geometry", |ui| {
            settings_group(ui, "Sculpture", |ui| {
                super::property_row(ui, "Form", |ui| {
                    super::properties_combo("dream-form", ui.available_width(), 3)
                        .selected_text(kind.forms()[s.form])
                        .show_ui(ui, |ui| {
                            for (i, name) in kind.forms().iter().enumerate() {
                                ui.selectable_value(&mut s.form, i, *name);
                            }
                        });
                });
                let maximum = if kind == Kind::Asterion { 6.0 } else { 9.0 };
                ui.add(Parameter::new(&mut s.complexity,3.0..=maximum,5.0).key("complexity").text("Structure")).help_text("Number of acoustic ribs, recursive generations or tidal folds. Higher values create finer structure and use more GPU work.");
                s.controls(ui, "Geometry");
            });
            settings_group(ui, "Starting looks", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, name) in ["Quiet", "Luminous", "Unbound"].iter().enumerate() {
                        if ui.button(*name).clicked() {
                            let old_camera = (s.yaw, s.elevation, s.roll, s.zoom, s.pan_x, s.pan_y);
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
        });
        settings_panel(ui, "Flow & Motion", |ui| s.controls(ui, "Flow & Motion"));
        settings_panel(ui, "Frequency Range", |ui| s.frequency.range_controls(ui));
        settings_panel(ui, "Signal Response", |ui| {
            s.frequency.response_controls(ui);
            settings_group(ui, "Sculpture response", |ui| {
                s.controls(ui, "Signal Response")
            });
        });
        settings_panel(ui, "Appearance", |ui| {
            settings_group(ui, "Palette", |ui| s.palette.controls(ui));
            settings_group(ui, "Material and light", |ui| s.controls(ui, "Appearance"));
            super::property_row(ui, "Render quality", |ui| {
                super::properties_combo("dream-quality",ui.available_width(),3).selected_text(["Draft · 640 px","Balanced · 960 px","Fine · 1440 px"][s.quality]).show_ui(ui,|ui| {for (i,name) in ["Draft · 640 px","Balanced · 960 px","Fine · 1440 px"].iter().enumerate(){ui.selectable_value(&mut s.quality,i,*name);}}).response.help_text("Internal long-edge render budget. Audience/output canvas keeps its chosen dimensions; the sculpture is upscaled. Fine costs more GPU time.");
            });
        });
        settings_panel(ui, "Camera", |ui| {
            ui.checkbox(&mut s.orthographic,"Orthographic").help_text("Keep parallel structures the same size at every depth. Borrowed from the plate camera; useful for graphic architectural and crystal compositions.");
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
        self.settings.sanitize();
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
        let speed = if self.kind == Kind::Undertow {
            self.settings.flow
        } else {
            1.
        };
        self.time += f64::from(dt) * f64::from(speed);
        self.data.settings = self.settings.frequency.clone();
        if live {
            self.data.update(audio, now);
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
        let axes = trackball::orientation_axes(s.yaw, s.elevation, s.roll)
            .map(|v| [v[0] as f32, v[1] as f32, v[2] as f32, 0.]);
        let energy = |range: std::ops::Range<usize>| {
            ((self.bands[range].iter().sum::<f32>() / 32.).sqrt() * 2.0).clamp(0.0, 1.0)
        };
        let gradient = s.palette.gradient(theme);
        // Each structural region hears a neighborhood, so a narrow tone cannot
        // fall between the generations/arches sampled by the distance field.
        let mut bands = [[0.; 4]; 24];
        for (i, out) in bands.iter_mut().flatten().enumerate() {
            *out = self.bands[i.saturating_sub(7)..(i + 9).min(BANDS)]
                .iter()
                .copied()
                .fold(0.0_f32, f32::max)
                .sqrt();
        }
        self.gpu.show(
            ui,
            rect,
            symphos_visuals::dream::Frame {
                clock: [
                    self.time as f32,
                    self.kind as u32 as f32,
                    s.form as f32,
                    [48., 76., 112.][s.quality],
                ],
                shape: [s.complexity, s.scale, s.thickness, s.twist],
                motion: [s.flow, s.reactivity, u8::from(s.orthographic) as f32, 0.],
                audio: [energy(0..32), energy(32..64), energy(64..96), 0.],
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
                    0.,
                    0.,
                ],
                bands,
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
            ["Cathedral", "Asterion", "Undertow"]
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
        for kind in [Kind::Cathedral, Kind::Asterion, Kind::Undertow] {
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

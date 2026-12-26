//! Disk-backed still and moving image components. Playback time is an instance
//! property; editor, mirrored panes and the compositor share the same decoder.
use super::{ModuleKind, ModuleSettings, Palette, SettingsSection, camera, registered};
use crate::media::{
    files::{AssetRef, Kind},
    video::Video,
};
use crate::parameter::Parameter;
use egui::{Color32, Context, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, mpsc},
    time::Instant,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Fit {
    #[default]
    Contain,
    Cover,
    Stretch,
}
impl Fit {
    const ALL: [Self; 3] = [Self::Contain, Self::Cover, Self::Stretch];
    fn label(self) -> &'static str {
        match self {
            Self::Contain => "Fit",
            Self::Cover => "Fill",
            Self::Stretch => "Stretch",
        }
    }
}

#[derive(symphos_motion::ClipMotion, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Framing {
    fit: Fit,
    zoom: f32,
    offset_x: f32,
    offset_y: f32,
    rotation: f32,
    flip_x: bool,
    flip_y: bool,
    opacity: f32,
}
impl Default for Framing {
    fn default() -> Self {
        Self {
            fit: Fit::Contain,
            zoom: 1.,
            offset_x: 0.,
            offset_y: 0.,
            rotation: 0.,
            flip_x: false,
            flip_y: false,
            opacity: 1.,
        }
    }
}
impl Framing {
    fn valid(&self) -> bool {
        (0.05..=8.).contains(&self.zoom)
            && (-2.0..=2.0).contains(&self.offset_x)
            && (-2.0..=2.0).contains(&self.offset_y)
            && (-180.0..=180.).contains(&self.rotation)
            && (0.0..=1.0).contains(&self.opacity)
    }
    fn controls(&mut self, ui: &mut egui::Ui) {
        super::property_row(ui, "Fit", |ui| {
            super::properties_combo("media-fit", ui.available_width(), Fit::ALL.len())
                .selected_text(self.fit.label())
                .show_ui(ui, |ui| {
                    for fit in Fit::ALL {
                        ui.selectable_value(&mut self.fit, fit, fit.label());
                    }
                });
        });
        ui.add(
            Parameter::new(&mut self.zoom, 0.05..=8., 1.)
                .text("Zoom")
                .key("framing.zoom"),
        );
        ui.add(
            Parameter::new(&mut self.offset_x, -2.0..=2.0, 0.)
                .text("Position X")
                .key("framing.offset_x"),
        );
        ui.add(
            Parameter::new(&mut self.offset_y, -2.0..=2.0, 0.)
                .text("Position Y")
                .key("framing.offset_y"),
        );
        ui.add(
            Parameter::new(&mut self.rotation, -180.0..=180., 0.)
                .text("Rotation °")
                .key("framing.rotation"),
        );
        ui.add(
            Parameter::new(&mut self.opacity, 0.0..=1.0, 1.)
                .text("Opacity")
                .key("framing.opacity"),
        );
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.flip_x, "Flip horizontal");
            ui.checkbox(&mut self.flip_y, "Flip vertical");
        });
    }
    fn paint(&self, ui: &mut egui::Ui, canvas: Rect, texture: egui::TextureId, size: [usize; 2]) {
        let native = Vec2::new(size[0] as f32, size[1] as f32);
        let ratio = canvas.size() / native;
        let fitted = match self.fit {
            Fit::Contain => native * ratio.min_elem(),
            Fit::Cover => native * ratio.max_elem(),
            Fit::Stretch => canvas.size(),
        } * self.zoom;
        let center = canvas.center() + canvas.size() * Vec2::new(self.offset_x, self.offset_y);
        let corners = [
            Vec2::new(-0.5, -0.5),
            Vec2::new(0.5, -0.5),
            Vec2::new(0.5, 0.5),
            Vec2::new(-0.5, 0.5),
        ];
        let (sin, cos) = self.rotation.to_radians().sin_cos();
        let mut mesh = egui::Mesh::with_texture(texture);
        for (corner, uv) in corners
            .into_iter()
            .zip([[0., 0.], [1., 0.], [1., 1.], [0., 1.]])
        {
            let v = corner * fitted;
            mesh.vertices.push(egui::epaint::Vertex {
                pos: center + Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos),
                uv: Pos2::new(
                    if self.flip_x { 1. - uv[0] } else { uv[0] },
                    if self.flip_y { 1. - uv[1] } else { uv[1] },
                ),
                color: Color32::WHITE.gamma_multiply(self.opacity),
            });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3]);
        ui.painter_at(canvas).add(egui::Shape::mesh(mesh));
    }
}

#[derive(symphos_motion::ClipMotion, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ImageSettings {
    pub asset: Option<AssetRef>,
    framing: Framing,
}
impl ImageSettings {
    pub fn valid(&self) -> bool {
        self.framing.valid()
            && self
                .asset
                .as_ref()
                .is_none_or(|a| a.valid() && a.kind == Kind::Image)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum LoopMode {
    Once,
    #[default]
    Loop,
    PingPong,
}
impl LoopMode {
    const ALL: [Self; 3] = [Self::Once, Self::Loop, Self::PingPong];
    fn label(self) -> &'static str {
        match self {
            Self::Once => "Once",
            Self::Loop => "Loop",
            Self::PingPong => "Ping-pong",
        }
    }
}
#[derive(symphos_motion::ClipMotion, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct VideoSettings {
    pub asset: Option<AssetRef>,
    framing: Framing,
    speed: f32,
    playing: bool,
    looping: LoopMode,
    trim_in: f32,
    trim_out: f32,
    reverse: bool,
}
impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            asset: None,
            framing: Framing::default(),
            speed: 1.,
            playing: true,
            looping: LoopMode::Loop,
            trim_in: 0.,
            trim_out: 1.,
            reverse: false,
        }
    }
}
impl VideoSettings {
    pub fn valid(&self) -> bool {
        self.framing.valid()
            && self
                .asset
                .as_ref()
                .is_none_or(|a| a.valid() && a.kind == Kind::Video)
            && (0.05..=4.0).contains(&self.speed)
            && (0.0..1.0).contains(&self.trim_in)
            && (self.trim_in + 0.0001..=1.0).contains(&self.trim_out)
    }
    fn range(&self, duration: f64) -> (f64, f64) {
        (
            duration * f64::from(self.trim_in),
            duration * f64::from(self.trim_out),
        )
    }
}

// Each instance owns only a small set of render-context textures. Output
// contexts can be recreated during scene changes; LRU eviction releases their
// GPU handles and avoids leaking textures for old components.
struct Texture {
    context: Context,
    image: Arc<egui::ColorImage>,
    handle: egui::TextureHandle,
}
#[derive(Default)]
struct Textures(Vec<Texture>);
impl Textures {
    fn get(&mut self, ui: &egui::Ui, frame: Arc<egui::ColorImage>) -> egui::TextureId {
        let options = egui::TextureOptions::LINEAR;
        let mut current =
            if let Some(index) = self.0.iter().position(|entry| &entry.context == ui.ctx()) {
                self.0.remove(index)
            } else {
                Texture {
                    context: ui.ctx().clone(),
                    handle: ui
                        .ctx()
                        .load_texture("media component", frame.clone(), options),
                    image: frame.clone(),
                }
            };
        if !Arc::ptr_eq(&current.image, &frame) {
            current.handle.set(frame.clone(), options);
            current.image = frame;
        }
        let id = current.handle.id();
        self.0.push(current);
        if self.0.len() > 4 {
            self.0.remove(0);
        }
        id
    }
}

pub(crate) fn load_image(path: &std::path::Path) -> Result<Arc<egui::ColorImage>, String> {
    #[cfg(target_os = "macos")]
    {
        crate::media::video::still(path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        load_raster(path).or_else(|_| crate::media::video::still(path))
    }
}
#[cfg(not(target_os = "macos"))]
fn load_raster(path: &std::path::Path) -> Result<Arc<egui::ColorImage>, String> {
    use image::ImageDecoder;
    let mut reader = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut image = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    if image.width().max(image.height()) > 4096 {
        image = image.resize(4096, 4096, image::imageops::FilterType::Lanczos3);
    }
    let image = image.into_rgba8();
    Ok(Arc::new(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        &image,
    )))
}

enum Loaded {
    Image(Arc<egui::ColorImage>),
    Video(Video),
}
#[derive(Default)]
struct Source {
    asset: Option<AssetRef>,
    pending: Option<mpsc::Receiver<Result<Loaded, String>>>,
    loaded: Option<Loaded>,
    error: Option<String>,
}
impl Source {
    fn poll(&mut self, asset: &Option<AssetRef>, ctx: &Context) {
        if self.asset != *asset {
            *self = Self {
                asset: asset.clone(),
                ..Default::default()
            };
            if let Some(asset) = asset.clone() {
                let (send, receive) = mpsc::sync_channel(1);
                self.pending = Some(receive);
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let result = if !asset.available() {
                        Err("Media file missing. Reimport the original from Media.".into())
                    } else {
                        match asset.kind {
                            Kind::Image => load_image(&asset.path()).map(Loaded::Image),
                            Kind::Video => Video::open(&asset.path()).map(Loaded::Video),
                            _ => Err("This file is not picture media.".into()),
                        }
                    };
                    let _ = send.send(result);
                    ctx.request_repaint();
                });
            }
        }
        if let Some(result) = &self.pending {
            match result.try_recv() {
                Ok(Ok(loaded)) => {
                    self.loaded = Some(loaded);
                    self.pending = None;
                }
                Ok(Err(error)) => {
                    self.error = Some(error);
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("Media loader stopped.".into());
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(33));
                }
            }
        }
        if let Some(Loaded::Video(video)) = &self.loaded
            && let Some(error) = video.error()
        {
            self.error = Some(error);
        }
    }
    fn controls(&mut self, ui: &mut egui::Ui, asset: &mut Option<AssetRef>) {
        self.poll(asset, ui.ctx());
        if let Some(asset) = asset {
            ui.add(egui::Label::new(&asset.name).truncate())
                .on_hover_text(&asset.name);
        }
        if ui
            .button(if asset.is_some() {
                "Choose media…"
            } else {
                "Choose from Media…"
            })
            .clicked()
        {
            ui.data_mut(|d| d.insert_temp(egui::Id::new(crate::media::CHOOSE_MEDIA_REQUEST), true));
        }
        if asset.is_some() && ui.button("Remove source").clicked() {
            *asset = None;
            *self = Self::default();
        }
        if let Some(Loaded::Image(image)) = &self.loaded {
            ui.weak(format!("{} × {}", image.size[0], image.size[1]));
        }
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
            if ui.button("Retry").clicked() {
                *self = Self::default();
            }
        } else if self.pending.is_some() {
            ui.spinner();
        }
    }
    fn placeholder(&self, ctx: &registered::Draw<'_>) {
        if !super::presenting(ctx.ui) {
            let text = if self.error.is_some() {
                "Media unavailable"
            } else if self.pending.is_some() {
                "Loading media…"
            } else {
                "Choose an asset from Media"
            };
            ctx.ui.painter_at(ctx.rect).text(
                ctx.rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(14.),
                ctx.theme.muted,
            );
        }
    }
}

#[derive(Default)]
struct Clock {
    last: Option<Instant>,
    travel: f64,
    position: f64,
    ended: bool,
}
impl Clock {
    fn seek(&mut self, settings: &VideoSettings, duration: f64, position: f64) {
        let (start, end) = settings.range(duration);
        let base = position.clamp(start, end);
        self.travel = if settings.reverse {
            end - base
        } else {
            base - start
        };
        if settings.looping == LoopMode::Loop {
            self.travel = self.travel.min((end - start - 0.0001).max(0.));
        }
        self.position = base;
        self.ended = false;
        self.last = None;
    }
    fn tick(
        &mut self,
        settings: &VideoSettings,
        duration: f64,
        time: Instant,
        frozen: bool,
    ) -> f64 {
        let (start, end) = settings.range(duration);
        let length = (end - start).max(0.00001);
        if let Some(last) = self.last
            && time >= last
            && settings.playing
            && !frozen
            && !self.ended
        {
            self.travel += time.duration_since(last).as_secs_f64() * f64::from(settings.speed);
        }
        // Repeated paints use an identical or nearly identical logical clock.
        // Never let an earlier renderer timestamp rewind the anchor.
        if self.last.is_none_or(|last| time > last) {
            self.last = Some(time);
        }
        // Keep a bounded phase for indefinite playback.
        if settings.looping == LoopMode::Loop {
            self.travel = self.travel.rem_euclid(length);
        }
        if settings.looping == LoopMode::PingPong {
            self.travel = self.travel.rem_euclid(length * 2.);
        }
        let offset = match settings.looping {
            LoopMode::Once => {
                self.ended = self.travel >= length;
                self.travel.min(length)
            }
            LoopMode::Loop => self.travel.rem_euclid(length),
            LoopMode::PingPong => {
                let phase = self.travel.rem_euclid(length * 2.);
                length - (length - phase).abs()
            }
        };
        self.position = if settings.reverse {
            end - offset
        } else {
            start + offset
        };
        self.position.min((duration - 0.0001).max(0.)).max(0.)
    }
}

struct ImageComponent {
    settings: ImageSettings,
    source: Source,
    textures: Textures,
}
struct VideoComponent {
    settings: VideoSettings,
    source: Source,
    clock: Clock,
    textures: Textures,
}

impl registered::Instance for ImageComponent {
    fn snapshot(&self) -> ModuleSettings {
        ModuleSettings::Image(self.settings.clone())
    }
    fn apply(&mut self, settings: &ModuleSettings) {
        if let ModuleSettings::Image(s) = settings
            && s.valid()
        {
            if self.settings.asset != s.asset {
                self.textures = Textures::default();
            }
            self.settings = s.clone();
        }
    }
    fn controls(&mut self, ui: &mut egui::Ui) {
        super::settings_panel(ui, "Geometry", |ui| {
            super::settings_group(ui, "Source", |ui| {
                let before = self.settings.asset.clone();
                self.source.controls(ui, &mut self.settings.asset);
                if before != self.settings.asset {
                    self.textures = Textures::default();
                }
            });
        });
        super::settings_panel(ui, "Appearance", |ui| {
            super::settings_group(ui, "Framing", |ui| self.settings.framing.controls(ui));
        });
    }
    fn current_palette(&self) -> Palette {
        Palette::Theme
    }
    fn set_palette(&mut self, _: Palette) {}
    fn studio_look(&mut self) {}
    fn camera(&mut self) -> Option<&mut dyn camera::Controlled> {
        None
    }
    fn clear_input(&mut self) {}
    fn draw(&mut self, ctx: registered::Draw<'_>, _: &mut camera::Runtime) {
        self.source.poll(&self.settings.asset, ctx.ui.ctx());
        if let Some(Loaded::Image(frame)) = &self.source.loaded {
            let image = self.textures.get(ctx.ui, frame.clone());
            self.settings
                .framing
                .paint(ctx.ui, ctx.rect, image, frame.size);
        } else {
            self.source.placeholder(&ctx);
        }
    }
}
impl registered::Instance for VideoComponent {
    fn snapshot(&self) -> ModuleSettings {
        ModuleSettings::Video(self.settings.clone())
    }
    fn apply(&mut self, settings: &ModuleSettings) {
        if let ModuleSettings::Video(s) = settings
            && s.valid()
        {
            if self.settings.asset != s.asset {
                self.clock = Clock::default();
                self.textures = Textures::default();
            }
            if self.settings.reverse != s.reverse
                || self.settings.trim_in != s.trim_in
                || self.settings.trim_out != s.trim_out
                || self.settings.looping != s.looping
            {
                self.clock = Clock::default();
            }
            if self.settings.playing != s.playing {
                self.clock.last = None;
            }
            self.settings = s.clone();
        }
    }
    fn controls(&mut self, ui: &mut egui::Ui) {
        super::settings_panel(ui, "Geometry", |ui| {
            super::settings_group(ui, "Source", |ui| {
                let before = self.settings.asset.clone();
                self.source.controls(ui, &mut self.settings.asset);
                if before != self.settings.asset {
                    self.clock = Clock::default();
                    self.textures = Textures::default();
                }
            });
            super::settings_group(ui, "Playback", |ui| {
                let duration = match &self.source.loaded {
                    Some(Loaded::Video(video)) => video.duration(),
                    _ => 0.,
                };
                if duration > 0. {
                    let (start, end) = self.settings.range(duration);
                    let mut position = self.clock.position.clamp(start, end);
                    ui.label(format!("{:.2}s / {:.2}s", position, duration));
                    if let Some(Loaded::Video(video)) = &self.source.loaded {
                        let [w, h] = video.size();
                        ui.weak(format!("{w} × {h}"));
                    }
                    if ui
                        .add(egui::Slider::new(&mut position, start..=end).show_value(false))
                        .changed()
                    {
                        self.clock.seek(&self.settings, duration, position);
                    }
                }
                ui.horizontal(|ui| {
                    let playing = self.settings.playing && !self.clock.ended;
                    if ui.button(if playing { "Pause" } else { "Play" }).clicked() {
                        if self.clock.ended {
                            self.clock = Clock::default();
                        }
                        self.settings.playing = !playing;
                        self.clock.last = None;
                    }
                    if ui.button("Restart").clicked() {
                        self.clock = Clock::default();
                    }
                    if ui.button("Stop").clicked() {
                        self.settings.playing = false;
                        self.clock = Clock::default();
                    }
                });
                ui.add(
                    Parameter::new(&mut self.settings.speed, 0.05..=4., 1.)
                        .text("Speed ×")
                        .key("speed"),
                );
                super::property_row(ui, "Repeat", |ui| {
                    super::properties_combo(
                        "media-loop",
                        ui.available_width(),
                        LoopMode::ALL.len(),
                    )
                    .selected_text(self.settings.looping.label())
                    .show_ui(ui, |ui| {
                        for mode in LoopMode::ALL {
                            if ui
                                .selectable_value(&mut self.settings.looping, mode, mode.label())
                                .changed()
                            {
                                self.clock = Clock::default();
                            }
                        }
                    });
                });
                if ui.checkbox(&mut self.settings.reverse, "Reverse").changed() {
                    self.clock = Clock::default();
                }
                let min_gap = 0.001;
                let mut start = self.settings.trim_in * 100.;
                let mut end = self.settings.trim_out * 100.;
                let changed = ui
                    .add(
                        Parameter::new(&mut start, 0.0..=(end - min_gap * 100.).max(0.), 0.)
                            .text("Trim start %"),
                    )
                    .changed();
                let changed = ui
                    .add(
                        Parameter::new(&mut end, (start + min_gap * 100.).min(100.)..=100., 100.)
                            .text("Trim end %"),
                    )
                    .changed()
                    || changed;
                if changed {
                    self.settings.trim_in = (start / 100.).clamp(0., 1. - min_gap);
                    self.settings.trim_out =
                        (end / 100.).clamp(self.settings.trim_in + min_gap, 1.);
                    self.clock = Clock::default();
                }
            });
        });
        super::settings_panel(ui, "Appearance", |ui| {
            super::settings_group(ui, "Framing", |ui| self.settings.framing.controls(ui));
        });
    }
    fn current_palette(&self) -> Palette {
        Palette::Theme
    }
    fn set_palette(&mut self, _: Palette) {}
    fn studio_look(&mut self) {}
    fn camera(&mut self) -> Option<&mut dyn camera::Controlled> {
        None
    }
    fn clear_input(&mut self) {}
    fn draw(&mut self, ctx: registered::Draw<'_>, _: &mut camera::Runtime) {
        self.source.poll(&self.settings.asset, ctx.ui.ctx());
        if let Some(Loaded::Video(video)) = &self.source.loaded {
            let position = self
                .clock
                .tick(&self.settings, video.duration(), ctx.now, ctx.frozen);
            if let Some(frame) = video.frame(
                position,
                self.settings.playing && !ctx.frozen && !self.clock.ended,
                self.settings.speed,
            ) {
                let id = self.textures.get(ctx.ui, frame.clone());
                self.settings
                    .framing
                    .paint(ctx.ui, ctx.rect, id, frame.size);
            }
        } else {
            self.source.placeholder(&ctx);
        }
    }
}

pub(crate) const IMAGE: registered::Registration = registered::Registration {
    id: "io.symphos.studio.image",
    kind: ModuleKind::Image,
    defaults: || ModuleSettings::Image(ImageSettings::default()),
    normalize: |s| {
        if let ModuleSettings::Image(settings) = s
            && !settings.valid()
        {
            *settings = ImageSettings::default();
        }
    },
    create: |s| {
        let mut component = ImageComponent {
            settings: Default::default(),
            source: Default::default(),
            textures: Default::default(),
        };
        registered::Instance::apply(&mut component, s);
        Box::new(component)
    },
    sections: &[SettingsSection::Geometry, SettingsSection::Appearance],
};
pub(crate) const VIDEO: registered::Registration = registered::Registration {
    id: "io.symphos.studio.video",
    kind: ModuleKind::Video,
    defaults: || ModuleSettings::Video(VideoSettings::default()),
    normalize: |s| {
        if let ModuleSettings::Video(settings) = s
            && !settings.valid()
        {
            *settings = VideoSettings::default();
        }
    },
    create: |s| {
        let mut component = VideoComponent {
            settings: Default::default(),
            source: Default::default(),
            clock: Default::default(),
            textures: Default::default(),
        };
        registered::Instance::apply(&mut component, s);
        Box::new(component)
    },
    sections: &[SettingsSection::Geometry, SettingsSection::Appearance],
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn after(start: Instant, seconds: f64) -> Instant {
        start + Duration::from_secs_f64(seconds)
    }

    #[test]
    fn clock_handles_pause_trim_speed_reverse_and_repeated_render_contexts() {
        let mut settings = VideoSettings {
            speed: 2.,
            trim_in: 0.2,
            trim_out: 0.8,
            ..Default::default()
        };
        let start = Instant::now();
        let mut clock = Clock::default();
        let close = |a: f64, b: f64| assert!((a - b).abs() < 0.001, "{a} vs {b}");
        close(clock.tick(&settings, 10., start, false), 2.);
        close(clock.tick(&settings, 10., after(start, 1.), false), 4.);
        close(clock.tick(&settings, 10., after(start, 1.), false), 4.);
        close(clock.tick(&settings, 10., after(start, 3.5), false), 3.);
        settings.playing = false;
        close(clock.tick(&settings, 10., after(start, 8.), false), 3.);
        settings.playing = true;
        clock.last = None;
        close(clock.tick(&settings, 10., after(start, 10.), false), 3.);
        close(clock.tick(&settings, 10., after(start, 11.), false), 5.);
        close(clock.tick(&settings, 10., after(start, 11.), true), 5.);
        settings.reverse = true;
        settings.looping = LoopMode::Once;
        clock = Clock::default();
        close(clock.tick(&settings, 10., start, false), 8.);
        close(clock.tick(&settings, 10., after(start, 4.), false), 2.);
        assert!(clock.ended);
        settings.reverse = false;
        settings.looping = LoopMode::PingPong;
        clock = Clock::default();
        close(clock.tick(&settings, 10., start, false), 2.);
        close(clock.tick(&settings, 10., after(start, 4.), false), 6.);
        clock.seek(&settings, 10., 3.25);
        close(clock.tick(&settings, 10., after(start, 9.), false), 3.25);
        settings.looping = LoopMode::Loop;
        settings.playing = false;
        clock.seek(&settings, 10., 8.);
        close(clock.tick(&settings, 10., after(start, 10.), false), 8.);
    }

    #[test]
    fn asset_reference_survives_macro_edits_and_legacy_component_bank_upgrade() {
        use crate::modules::ModulePane;
        let asset = AssetRef {
            id: "a".repeat(32),
            name: "Example.mov".into(),
            kind: Kind::Video,
            bytes: 1_000_000,
        };
        let mut pane = ModulePane::new(ModuleKind::Video);
        assert!(pane.use_media(asset.clone()));
        let mut settings = pane.copy_settings();
        assert!(crate::macros::set(&mut settings, "framing.zoom", 2.));
        assert!(settings.media_valid());
        assert_eq!(settings.media_asset(), Some(&asset));
        assert!(crate::macros::set(&mut settings, "speed", 0.5));
        assert!(pane.paste_settings(&settings));
        let saved = pane.snapshot();
        let decoded: crate::modules::PaneState =
            serde_json::from_value(serde_json::to_value(&saved).unwrap()).unwrap();
        assert_eq!(decoded, saved);
        let mut legacy =
            serde_json::to_value(ModulePane::new(ModuleKind::Spectrum).snapshot()).unwrap();
        legacy["settings"].as_array_mut().unwrap().truncate(24);
        legacy["sections"].as_array_mut().unwrap().truncate(24);
        legacy["macros"]["banks"]
            .as_array_mut()
            .unwrap()
            .truncate(24);
        let upgraded: crate::modules::PaneState = serde_json::from_value(legacy).unwrap();
        assert_eq!(upgraded.settings.len(), ModuleKind::ALL.len());
        assert!(upgraded.settings.iter().all(ModuleSettings::media_valid));
    }
}

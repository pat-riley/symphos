use std::time::Instant;

use eframe::egui::{self, Pos2, Rect, Sense, Stroke, Vec2};

use super::{
    Palette,
    camera_gizmo::{self, Axis},
    frequency::{BANDS, History},
    label, mix, settings_panel,
};
use crate::help::HoverHelp;
use crate::icons::{self, Icon};
use crate::{analysis::AnalysisFrame, theme::AppTheme};

mod guides;
mod motion;
pub(super) mod texture;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum ColorSource {
    #[default]
    Gradient,
    Image,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum ImageMapping {
    #[default]
    FrequencyTime,
    FrequencyLevel,
}

const MAX_HEIGHT: f32 = 2.0;
const MIN_LENGTH: f32 = 0.25;
const MAX_LENGTH: f32 = 10.0;
const MIN_ZOOM: f32 = 0.5;
const MAX_ZOOM: f32 = 10.0;
const DEFAULT_SLICES: usize = 128;
const DEFAULT_HISTORY_SECONDS: f32 = 2.0;
const MIN_HISTORY_SECONDS: f32 = 0.1;
const MAX_HISTORY_SECONDS: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum RenderMode {
    Surface,
    Lines,
    YLines,
    Dots,
    Wireframe,
    Stems,
    Bars,
}

impl RenderMode {
    const ALL: [Self; 7] = [
        Self::Surface,
        Self::Lines,
        Self::YLines,
        Self::Wireframe,
        Self::Dots,
        Self::Stems,
        Self::Bars,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Surface => "Surface",
            Self::Lines => "Lines",
            Self::YLines => "Y Lines",
            Self::Wireframe => "Wireframe",
            Self::Dots => "Dots",
            Self::Stems => "Stems",
            Self::Bars => "Bars",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Surface => Icon::Surface,
            Self::Lines => Icon::Lines,
            Self::YLines => Icon::YLines,
            Self::Wireframe => Icon::Wireframe,
            Self::Dots => Icon::Dots,
            Self::Stems => Icon::Stems,
            Self::Bars => Icon::Bars,
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Surface => "Filled terrain with optional mesh lines and walls down to the floor.",
            Self::Lines => "Frequency traces across X, one per time slice.",
            Self::YLines => "Time traces along Y, one per frequency band.",
            Self::Wireframe => "An open mesh of frequency and time traces.",
            Self::Dots => "A point cloud of individual frequency/time samples.",
            Self::Stems => "A forest of colored pins rising from the floor to each signal level.",
            Self::Bars => {
                "3D bars rising from the floor. Height shows the peak level within each frequency group at a time sample."
            }
        }
    }
}

pub struct Waterfall {
    history: History,
    seconds: f32,
    length_x: f32,
    length_y: f32,
    height: f32,
    peak_curve: f32,
    trail_fade: f32,
    lean: f32,
    spectrum_color: f32,
    detail: usize,
    smooth_surface: bool,
    yaw: f32,
    elevation: f32,
    zoom: f32,
    pan: Vec2,
    grid: bool,
    floor_grid: bool,
    guides: bool,
    axes: bool,
    guide_detail: guides::Settings,
    show_gizmo: bool,
    surface_walls: bool,
    surface_floor: bool,
    line_width: f32,
    line_spacing: usize,
    y_line_width: f32,
    y_line_spacing: usize,
    wire_width: f32,
    wire_spacing: usize,
    dot_size: f32,
    dot_spacing: usize,
    stem_width: f32,
    stem_spacing: usize,
    bar_width: f32,
    bar_depth: f32,
    bar_bands: usize,
    bar_time_step: usize,
    contrast: f32,
    auto_orbit: bool,
    orbit_speed: f32,
    orbit_reverse: bool,
    motion: motion::Settings,
    motion_runtime: motion::Runtime,
    last_draw: Option<Instant>,
    mode: RenderMode,
    palette: Palette,
    color_source: ColorSource,
    image: Option<texture::Asset>,
    image_removed: bool,
    image_mapping: ImageMapping,
    image_flip_x: bool,
    image_flip_y: bool,
    image_runtime: texture::Runtime,
    mesh_cache: Option<(MeshKey, std::sync::Arc<egui::Mesh>)>,
}

#[derive(PartialEq)]
struct MeshKey {
    settings: WaterfallSettings,
    plot: Rect,
    samples: Vec<Option<u64>>,
    interpolation_time: Option<Instant>,
    theme: AppTheme,
    texture: egui::TextureId,
    camera_angles: (f32, f32),
    camera_center: Pos2,
}

module_settings!(Waterfall, WaterfallSettings, {
frequency: super::frequency::FrequencySettings => history.data.settings,
seconds: f32 => seconds,
length_x: f32 => length_x,
length_y: f32 => length_y,
height: f32 => height,
#[serde(default)] peak_curve: f32 => peak_curve,
#[serde(default)] trail_fade: f32 => trail_fade,
#[serde(default)] lean: f32 => lean,
#[serde(default)] spectrum_color: f32 => spectrum_color,
detail: usize => detail,
#[serde(default)]
smooth_surface:bool=>smooth_surface,
yaw: f32 => yaw,
elevation: f32 => elevation,
zoom: f32 => zoom,
pan: Vec2 => pan,
grid: bool => grid,
floor_grid: bool => floor_grid,
guides: bool => guides,
axes: bool => axes,
#[serde(default)]
guide_detail: guides::Settings => guide_detail,
show_gizmo: bool => show_gizmo,
surface_walls: bool => surface_walls,
#[serde(default)]
surface_floor: bool => surface_floor,
line_width: f32 => line_width,
line_spacing: usize => line_spacing,
y_line_width: f32 => y_line_width,
y_line_spacing: usize => y_line_spacing,
wire_width: f32 => wire_width,
wire_spacing: usize => wire_spacing,
dot_size: f32 => dot_size,
dot_spacing: usize => dot_spacing,
stem_width: f32 => stem_width,
stem_spacing: usize => stem_spacing,
bar_width: f32 => bar_width,
bar_depth: f32 => bar_depth,
bar_bands: usize => bar_bands,
bar_time_step: usize => bar_time_step,
contrast: f32 => contrast,
auto_orbit: bool => auto_orbit,
orbit_speed: f32 => orbit_speed,
orbit_reverse: bool => orbit_reverse,
#[serde(default)]
motion: motion::Settings => motion,
mode: RenderMode => mode,
palette: Palette => palette,
#[serde(default)]
color_source: ColorSource => color_source,
#[serde(default)]
image: Option<texture::Asset> => image,
#[serde(default)]
image_removed: bool => image_removed,
#[serde(default)]
image_mapping: ImageMapping => image_mapping,
#[serde(default)]
image_flip_x: bool => image_flip_x,
#[serde(default)]
image_flip_y: bool => image_flip_y,
});

impl Default for Waterfall {
    fn default() -> Self {
        let mut history = History::default();
        history.data.settings.frequency_smoothing = 1;
        Self {
            history,
            seconds: DEFAULT_HISTORY_SECONDS,
            length_x: 1.0,
            length_y: 1.0,
            height: 0.85,
            peak_curve: 0.0,
            trail_fade: 0.0,
            lean: 0.0,
            spectrum_color: 0.0,
            detail: DEFAULT_SLICES,
            smooth_surface: true,
            yaw: -0.35,
            elevation: 0.65,
            zoom: 1.0,
            pan: Vec2::ZERO,
            grid: false,
            floor_grid: true,
            guides: true,
            axes: true,
            guide_detail: Default::default(),
            show_gizmo: false,
            surface_walls: true,
            surface_floor: false,
            line_width: 1.1,
            line_spacing: 1,
            y_line_width: 1.1,
            y_line_spacing: 1,
            wire_width: 1.1,
            wire_spacing: 1,
            dot_size: 3.2,
            dot_spacing: 1,
            stem_width: 1.2,
            stem_spacing: 4,
            bar_width: 75.0,
            bar_depth: 65.0,
            bar_bands: 4,
            bar_time_step: 3,
            contrast: 1.0,
            auto_orbit: false,
            orbit_speed: 10.0,
            orbit_reverse: false,
            motion: Default::default(),
            motion_runtime: Default::default(),
            last_draw: None,
            mode: RenderMode::Surface,
            palette: Palette::default(),
            color_source: ColorSource::Gradient,
            image: None,
            image_removed: false,
            image_mapping: ImageMapping::FrequencyTime,
            image_flip_x: false,
            image_flip_y: false,
            image_runtime: Default::default(),
            mesh_cache: None,
        }
    }
}

impl WaterfallSettings {
    pub(crate) fn imported_image(&self) -> Option<&texture::Asset> {
        self.image.as_ref()
    }
    pub(super) fn without_image(&self) -> Self {
        let mut settings = self.clone();
        settings.image = None;
        settings
    }

    pub(super) fn restore_image(&mut self, original: &Self) {
        self.image = original.image.clone();
        self.image_removed = original.image_removed;
    }
}

impl Waterfall {
    pub(super) fn studio_look(&mut self) {
        self.height = 1.0;
        self.detail = 144;
        self.smooth_surface = true;
        self.zoom = 1.48;
        self.yaw = -0.48;
        self.elevation = 0.54;
        self.guides = false;
        self.axes = false;
        self.floor_grid = false;
        self.surface_walls = false;
        self.history.data.settings.frequency_smoothing = 1;
        self.history.data.settings.floor = -78.0;
        self.history.data.settings.ceiling = -6.0;
        self.mesh_cache = None;
    }

    pub(super) fn imported_image(&self) -> Option<&texture::Asset> {
        self.image.as_ref()
    }
    pub(super) fn use_image(&mut self, image: texture::Asset) {
        self.image = (image != texture::Asset::starter()).then_some(image);
        self.image_removed = false;
        self.color_source = ColorSource::Image;
        self.image_runtime = Default::default();
    }
    pub(super) fn reset_camera_motion(&mut self) {
        self.motion_runtime = Default::default();
        self.last_draw = None;
    }

    pub(super) fn camera_angles(&self) -> (f32, f32) {
        if self.motion_runtime.active {
            self.motion_runtime.angles
        } else {
            (self.yaw, self.elevation)
        }
    }

    pub(super) fn take_view(&mut self, view: &WaterfallSettings) {
        self.stop_camera_motion();
        self.yaw = view.yaw;
        self.elevation = view.elevation;
        self.zoom = view.zoom;
        self.pan = view.pan;
    }

    pub(super) fn stop_camera_motion(&mut self) {
        (self.yaw, self.elevation) = self.camera_angles();
        if self.motion_runtime.active {
            self.pan += self.motion_runtime.pan;
        }
        self.auto_orbit = false;
        self.motion.wobble = false;
        self.motion.pan = false;
        self.motion_runtime = Default::default();
    }
    fn image_uv(&self, frequency: f32, age: f32, level: f32) -> Pos2 {
        let mut uv = Pos2::new(
            frequency,
            match self.image_mapping {
                ImageMapping::FrequencyTime => age,
                ImageMapping::FrequencyLevel => 1.0 - level,
            },
        );
        if self.image_flip_x {
            uv.x = 1.0 - uv.x;
        }
        if self.image_flip_y {
            uv.y = 1.0 - uv.y;
        }
        uv
    }

    fn material(&self) -> Option<texture::Asset> {
        (self.color_source == ColorSource::Image && !self.image_removed)
            .then(|| self.image.clone().unwrap_or_else(texture::Asset::starter))
    }

    fn color_at(&self, frequency: f32, age: f32, level: f32, theme: &AppTheme) -> egui::Color32 {
        if let Some(image) = self.material() {
            image.sample(self.image_uv(frequency, age, level))
        } else {
            self.palette.color_with_contrast(
                self.palette_level(level, frequency),
                self.contrast,
                theme,
            )
        }
    }
    pub fn ingest(&mut self, frame: &crate::capture_history::SpectralFrame, now: Instant) {
        self.history.ingest(frame, now);
    }

    #[cfg(test)]
    pub fn history_len(&self) -> usize {
        self.history.rows.len()
    }
    pub fn reset_settings(&mut self) {
        let mut history = std::mem::take(&mut self.history);
        history.data.settings = Default::default();
        history.data.settings.frequency_smoothing = 1;
        *self = Self {
            history,
            ..Self::default()
        };
    }

    pub fn clear(&mut self) {
        self.history.clear();
        self.mesh_cache = None;
    }

    fn reset_camera(&mut self) {
        self.stop_camera_motion();
        self.yaw = -0.35;
        self.elevation = 0.65;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
    }

    pub(super) fn navigate_gamepad(&mut self, orbit: Vec2, pan: Vec2) {
        self.stop_camera_motion();
        self.yaw = wrap_angle(self.yaw + orbit.x);
        self.elevation = wrap_angle(self.elevation + orbit.y);
        self.pan = (self.pan + pan).clamp(Vec2::splat(-2.), Vec2::splat(2.));
    }

    fn orbit(&mut self, delta: Vec2) {
        self.stop_camera_motion();
        self.yaw = wrap_angle(self.yaw + delta.x * 0.008);
        self.elevation = wrap_angle(self.elevation + delta.y * 0.006);
    }

    fn zoom_by_scroll(&mut self, scroll: f32) {
        if scroll != 0.0 {
            self.stop_camera_motion();
        }
        self.zoom = (self.zoom * (scroll * 0.002).exp()).clamp(MIN_ZOOM, MAX_ZOOM);
    }

    fn camera(&self, plot: Rect) -> Camera {
        let (yaw, elevation) = self.camera_angles();
        let mut camera = Camera::fit(
            plot,
            yaw,
            elevation,
            self.zoom,
            Vec2::new(self.length_x, self.length_y),
        );
        camera.center += (self.pan
            + if self.motion_runtime.active {
                self.motion_runtime.pan
            } else {
                Vec2::ZERO
            })
            * plot.size();
        camera
    }

    fn geometry_point(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        // The user-facing Y (time) axis is Z in the renderer's Y-up coordinates.
        [x * self.length_x, y, z * self.length_y]
    }

    fn crest_height(&self, intensity: f32, age: f32) -> f32 {
        let curve = self.peak_curve.clamp(-1.0, 1.0);
        // Bend the response while preserving the floor and ceiling.
        let shaped = intensity + curve * intensity * (1.0 - intensity);
        shaped * self.height * (1.0 - age * self.trail_fade.clamp(0.0, 1.0))
    }

    fn crest_point(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        [x + self.lean.clamp(-1.0, 1.0) * y, y, z]
    }

    fn palette_level(&self, level: f32, frequency: f32) -> f32 {
        level + (frequency - level) * self.spectrum_color.clamp(0.0, 1.0)
    }

    fn bars(&self, slices: &[Option<&[f32; BANDS]>], theme: &AppTheme) -> Vec<Bar> {
        let mut bars = Vec::new();
        let view = self.view_direction();
        let half_depth =
            self.bar_time_step as f32 / (self.detail - 1) as f32 * self.bar_depth / 100.0;
        for row in (0..slices.len()).step_by(self.bar_time_step) {
            let Some(levels) = slices[row] else {
                continue;
            };
            let z = 1.0 - row as f32 / (self.detail - 1) as f32 * 2.0;
            for band in (0..BANDS).step_by(self.bar_bands) {
                let end = (band + self.bar_bands).min(BANDS);
                let peak = levels[band..end]
                    .iter()
                    .copied()
                    .fold(f32::NEG_INFINITY, f32::max);
                let intensity = self.history.data.settings.intensity(peak);
                let height = self.crest_height(intensity, row as f32 / (self.detail - 1) as f32);
                if height <= 0.0 {
                    continue;
                }
                let x0 = -1.4 + band as f32 / BANDS as f32 * 2.8;
                let x1 = -1.4 + end as f32 / BANDS as f32 * 2.8;
                let inset = (x1 - x0) * (1.0 - self.bar_width / 100.0) * 0.5;
                bars.push(Bar {
                    min: Vec2::new(
                        (x0 + inset) * self.length_x,
                        (z - half_depth).max(-1.0) * self.length_y,
                    ),
                    max: Vec2::new(
                        (x1 - inset) * self.length_x,
                        (z + half_depth).min(1.0) * self.length_y,
                    ),
                    height,
                    color: self.color_at(
                        (band + end - 1) as f32 * 0.5 / (BANDS - 1) as f32,
                        row as f32 / (self.detail - 1) as f32,
                        intensity,
                        theme,
                    ),
                    order: [
                        if view[2] >= 0.0 {
                            slices.len() - 1 - row
                        } else {
                            row
                        },
                        if view[0] >= 0.0 {
                            band
                        } else {
                            BANDS - 1 - band
                        },
                    ],
                });
            }
        }
        bars.sort_by_key(|bar| bar.order);
        bars
    }

    fn view_direction(&self) -> [f32; 3] {
        let (yaw, elevation) = self.camera_angles();
        [
            -yaw.sin() * elevation.cos(),
            elevation.sin(),
            yaw.cos() * elevation.cos(),
        ]
    }

    fn snap_view(&mut self, angles: (f32, f32)) {
        self.stop_camera_motion();
        (self.yaw, self.elevation) = angles;
    }

    fn isometric_angles(corner: usize, above: bool) -> (f32, f32) {
        let yaw = -std::f32::consts::FRAC_PI_4 + corner as f32 * std::f32::consts::FRAC_PI_2;
        (
            wrap_angle(yaw),
            (1.0 / 3.0_f32.sqrt()).asin() * if above { 1.0 } else { -1.0 },
        )
    }

    pub(super) fn advance_camera(&mut self, now: Instant) {
        let dt = self
            .last_draw
            .map_or(0.0, |last| {
                now.saturating_duration_since(last).as_secs_f32()
            })
            .min(0.1);
        self.last_draw = Some(now);
        if self.auto_orbit || self.motion.wobble || self.motion.pan {
            self.motion_runtime.advance(
                (self.yaw, self.elevation),
                &self.motion,
                self.orbit_speed,
                self.orbit_reverse,
                dt,
                self.auto_orbit,
            );
        } else if self.motion_runtime.active {
            self.stop_camera_motion();
        }
    }

    fn orientation_gizmo(&mut self, ui: &mut egui::Ui, rect: Rect, compact: bool) {
        let (yaw, elevation) = self.camera_angles();
        let action = camera_gizmo::draw(ui, rect, yaw, elevation, compact);
        if action.orbit != Vec2::ZERO {
            self.orbit(action.orbit);
        }
        if let Some((axis, positive)) = action.snap {
            self.snap_view(axis.snap(positive, yaw, elevation));
        }
    }

    fn matches_view(&self, (yaw, elevation): (f32, f32)) -> bool {
        let current = self.camera_angles();
        (wrap_angle(current.0 - yaw)).abs() < 0.001 && (current.1 - elevation).abs() < 0.001
    }

    fn isometric_picker(&mut self, ui: &mut egui::Ui) {
        ui.scope(|ui| {
            ui.set_width(176.0);
            super::properties_combo("isometric-views", 176.0, 10)
                .selected_text("Snap isometric…")
                .show_ui(ui, |ui| {
                    for above in [true, false] {
                        ui.strong(if above { "From above" } else { "From below" });
                        for (corner, name) in ["Front right", "Front left", "Back left", "Back right"].into_iter().enumerate() {
                            let angles = Self::isometric_angles(corner, above);
                            // Left-align entries with the trigger and group headings.
                            if ui.selectable_label(self.matches_view(angles), name)
                                .help_text("True isometric view: equal foreshortening on all three axes. Keeps zoom and pan; stops auto-orbit.")
                                .clicked() {
                                self.snap_view(angles);
                                ui.close();
                            }
                        }
                    }
                }).response.help_text("Choose one of eight isometric corner views, above or below the waterfall.");
        });
    }

    pub fn controls(&mut self, ui: &mut egui::Ui) {
        settings_panel(ui, "Camera", |ui| {
            super::settings_group(ui, "View presets", |ui| {
                let diameter = ui.available_width().min(240.0);
                let (area, _) = ui
                    .allocate_exact_size(Vec2::new(ui.available_width(), diameter), Sense::hover());
                self.orientation_gizmo(
                    ui,
                    Rect::from_center_size(area.center(), Vec2::splat(diameter)),
                    false,
                );
                ui.small("X frequency · Y time · Z level");
                ui.add_space(3.0);
                let width = (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0;
                egui::Grid::new("camera-presets").num_columns(3).show(ui, |ui| {
                    for (i, (name, axis, positive)) in [
                        ("Front", Axis::Y, false), ("Right", Axis::X, true), ("Top", Axis::Z, true),
                        ("Back", Axis::Y, true), ("Left", Axis::X, false), ("Bottom", Axis::Z, false),
                    ].into_iter().enumerate() {
                        let angles = axis.angles(positive);
                        let selected = self.matches_view(angles);
                        if camera_gizmo::view_button(ui, name, axis, positive, width, selected)
                            .help_text_with(|| format!("Snap to the {name} orthographic view. Keeps zoom and pan; stops auto-orbit."))
                            .clicked() {
                            self.snap_view(angles);
                        }
                        if i % 3 == 2 { ui.end_row(); }
                    }
                });
                self.isometric_picker(ui);
            });
            super::settings_group(ui, "Transform", |ui| {
                // Parameters already lay out a complete label/value row.
                let current = (self.yaw, self.elevation);
                for (label, angle, default) in [
                    ("Rotation °", current.0, -0.35_f32),
                    ("Elevation °", current.1, 0.65_f32),
                ] {
                    let mut degrees = angle.to_degrees();
                    if ui.add(crate::parameter::Parameter::new(
                        &mut degrees, -180.0..=180.0, default.to_degrees())
                        .key(if label=="Rotation °" {"yaw"} else {"elevation"}).raw_scale(std::f64::consts::PI/180.0).bounds(-3600.0..=3600.0).text(label))
                        .help_text("Set the camera's starting view in degrees. Auto-rotation and wobble animate around this saved view without changing it. Editing an angle stops the animation; full rotation is supported.")
                        .changed() {
                        self.stop_camera_motion();
                        if label == "Rotation °" { self.yaw = wrap_angle(degrees.to_radians()); }
                        else { self.elevation = wrap_angle(degrees.to_radians()); }
                    }
                }
                if ui.add(crate::parameter::Parameter::new(&mut self.zoom, MIN_ZOOM..=MAX_ZOOM, 1.0).key("zoom").logarithmic(true).text("Zoom"))
                    .help_text("Magnify the view from 0.5× to 10× without changing history or geometry. Scroll over the waterfall to zoom; right-drag or Shift-drag to pan around a close-up.").changed() {
                    self.stop_camera_motion();
                }
                ui.add_space(4.0);
                let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                ui.horizontal(|ui| {
                    if ui.add_sized([width, 24.0], egui::Button::new("Center view"))
                        .help_text("Center the floor grid in the viewport; keep rotation and zoom").clicked() {
                        self.stop_camera_motion();
                        self.pan = Vec2::ZERO;
                    }
                    if ui.add_sized([width, 24.0], egui::Button::new("Reset camera"))
                        .help_text("Restore the default rotation, zoom, and pan. Audio history and geometry are unchanged.").clicked() {
                        self.reset_camera();
                    }
                });
            });
            super::settings_group(ui, "Auto-orbit", |ui| {
                let mut enabled = self.auto_orbit;
                if ui.push_id("auto-orbit-enabled", |ui| crate::modules::toggle_row(ui,&mut enabled, "Enable auto-rotation").help_text("Rotate around the waterfall's center. Wobble and auto-pan have independent switches. Manual navigation stops all camera motion at the visible view.")).inner.changed() {
                    if !enabled && !self.motion.wobble && !self.motion.pan {
                        self.stop_camera_motion();
                    } else {
                        self.auto_orbit = enabled;
                    }
                }
                ui.add_enabled_ui(self.auto_orbit, |ui| {
                self.motion.orbit_controls(ui);
                ui.add(crate::parameter::Parameter::new(&mut self.orbit_speed, 0.0..=90.0, 10.0).key("orbit_speed").bounds(0.0..=360.0).text("Speed °/s")).help_text("Degrees per second for rotation, or the fastest speed at the middle of a sweep. Wobble has its own enable switch and rate. Changing speed does not reset the motion phase.");
                crate::modules::toggle_row(ui,&mut self.orbit_reverse,"Reverse direction").help_text("Orbit in the opposite direction at the same speed.");
                if ui.button("Restart motion").help_text("Return to the saved starting angle and restart the orbit and wobble phases. Keeps all motion settings, zoom, pan and audio history.").clicked() { self.motion_runtime = Default::default(); }
            });
            });
            super::settings_group(ui, "Wobble", |ui| {
                self.motion.wobble_controls(ui);
            });
            super::settings_group(ui, "Auto-pan", |ui| {
                self.motion.pan_controls(ui, "motion");
            });
        });
        settings_panel(ui, "Geometry", |ui| {
            super::settings_group(ui, "Dimensions", |ui| {
                ui.add(crate::parameter::Parameter::new(&mut self.length_x, MIN_LENGTH..=MAX_LENGTH, 1.0).key("length_x").bounds(0.01..=100.0).text("Length X"))
                .help_text("Stretch or compress the frequency axis visually. 1 is the default size; frequency range and audio are unchanged.");
                ui.add(crate::parameter::Parameter::new(&mut self.length_y, MIN_LENGTH..=MAX_LENGTH, 1.0).key("length_y").bounds(0.01..=100.0).text("Length Y"))
                .help_text("Stretch or compress the time axis visually. 1 is the default size; history duration and audio are unchanged.");
                ui.add(
                    crate::parameter::Parameter::new(&mut self.height, 0.0..=MAX_HEIGHT, 0.85)
                        .key("height")
                        .bounds(0.0..=10.0)
                        .text("Height"),
                )
                .help_text("Scale signal peaks vertically above the fixed floor grid.");
            });
            super::settings_group(ui, "Crests", |ui| {
                use crate::parameter::Parameter;
                ui.add(Parameter::new(&mut self.peak_curve,-1.0..=1.0,0.0).key("peak_curve").text("Height curve")).help_text("Raise quiet details or isolate the tallest peaks. Color still reflects the measured level.");
                ui.add(
                    Parameter::new(&mut self.trail_fade, 0.0..=1.0, 0.0)
                        .key("trail_fade")
                        .text("Trail falloff"),
                )
                .help_text("Lower older peaks toward the floor as they recede.");
                ui.add(
                    Parameter::new(&mut self.lean, -1.0..=1.0, 0.0)
                        .key("lean")
                        .text("Peak lean"),
                )
                .help_text(
                    "Shear the peaks toward bass or treble while leaving their bases fixed.",
                );
                if self.material().is_none() {
                    ui.add(
                        Parameter::new(&mut self.spectrum_color, 0.0..=1.0, 0.0)
                            .key("spectrum_color")
                            .text("Frequency tint"),
                    )
                    .help_text(
                        "Sweep the gradient across frequencies instead of coloring by level.",
                    );
                }
            });
            super::settings_group(ui, "Time & detail", |ui| {
                ui.add(
                crate::parameter::Parameter::new(&mut self.seconds, MIN_HISTORY_SECONDS..=MAX_HISTORY_SECONDS, DEFAULT_HISTORY_SECONDS).key("seconds")
                    .logarithmic(true)
                    .text("History s"),
            ).help_text("How many seconds of recent audio are displayed. Does not change the waterfall's physical length.");
                ui.add(crate::parameter::Parameter::new(&mut self.detail, 24..=192, DEFAULT_SLICES).key("detail").bounds(8.0..=256.0).text("Time slices"))
                .help_text("Number of displayed time slices. More slices add detail and rendering work; history duration is unchanged.");
            });
        });
        settings_panel(ui, "Frequency Range", |ui| {
            self.history.data.settings.range_controls(ui)
        });
        settings_panel(ui, "Signal Response", |ui| {
            self.history.data.settings.response_controls(ui)
        });
        settings_panel(ui, "Appearance", |ui| {
            ui.spacing_mut().slider_width = 60.0;
            super::settings_group(ui, "Render style", |ui| {
                super::property_row(ui, "Style", |ui| render_style_picker(ui, &mut self.mode));
                ui.add_space(4.0);
                match self.mode {
                    RenderMode::Surface => {
                        crate::modules::toggle_row(ui,&mut self.smooth_surface,"Smooth surface").help_text("Interpolate captured spectra in time and round the terrain between frequency bands. Does not change audio analysis.");

                        crate::modules::toggle_row(ui,&mut self.surface_walls,"Base walls").help_text("Close the terrain's perimeter down to the fixed floor. Turn off for a floating sheet.");
                        crate::modules::toggle_row(ui,&mut self.surface_floor,"Base floor").help_text("Fill the bottom of the terrain with a flat surface at zero height. Independent of Base walls and the reference Floor grid; visible from underneath or through an open perimeter.");
                    }
                    RenderMode::Lines => {
                        ui.push_id("x-line-width", |ui| {
                            width_control(ui, &mut self.line_width, 1.1, "line_width")
                        });
                        spacing_control(
                            ui,
                            &mut self.line_spacing,
                            "line_spacing",
                            1,
                            "Trace spacing",
                            "Display every Nth time slice. Does not change history duration or audio sampling.",
                        );
                    }
                    RenderMode::YLines => {
                        ui.push_id("y-line-width", |ui| {
                            width_control(ui, &mut self.y_line_width, 1.1, "y_line_width")
                        });
                        spacing_control(
                            ui,
                            &mut self.y_line_spacing,
                            "y_line_spacing",
                            1,
                            "Band spacing",
                            "Display every Nth frequency trace. Does not change FFT resolution.",
                        );
                    }
                    RenderMode::Wireframe => {
                        ui.push_id("wire-width", |ui| {
                            width_control(ui, &mut self.wire_width, 1.1, "wire_width")
                        });
                        spacing_control(
                            ui,
                            &mut self.wire_spacing,
                            "wire_spacing",
                            1,
                            "Mesh spacing",
                            "Display every Nth frequency and time grid line; keeps the outer edges.",
                        );
                    }
                    RenderMode::Dots => {
                        ui.add(
                            crate::parameter::Parameter::new(&mut self.dot_size, 1.0..=12.0, 3.2)
                                .key("dot_size")
                                .bounds(0.1..=40.0)
                                .text("Dot size px"),
                        )
                        .help_text(
                            "Screen-space diameter of each dot, independent of camera zoom.",
                        );
                        spacing_control(
                            ui,
                            &mut self.dot_spacing,
                            "dot_spacing",
                            1,
                            "Point spacing",
                            "Display every Nth band and time slice for a more open point cloud.",
                        );
                    }
                    RenderMode::Stems => {
                        ui.push_id("stem-width", |ui| {
                            width_control(ui, &mut self.stem_width, 1.2, "stem_width")
                        });
                        spacing_control(
                            ui,
                            &mut self.stem_spacing,
                            "stem_spacing",
                            4,
                            "Stem spacing",
                            "Display every Nth band and time slice. Wider spacing makes individual pins easier to see.",
                        );
                    }
                    RenderMode::Bars => {
                        ui.add(crate::parameter::Parameter::new(&mut self.bar_width, 10.0..=100.0, 75.0).key("bar_width").bounds(1.0..=100.0).text("Width %")).help_text("Bar width as a percentage of its frequency group. Lower values leave wider gaps; 100% fills the group. Geometry Length X still controls the overall span.");
                        ui.add(crate::parameter::Parameter::new(&mut self.bar_depth, 10.0..=100.0, 65.0).key("bar_depth").bounds(1.0..=100.0).text("Depth %")).help_text("Bar depth as a percentage of its displayed time slot. Lower values leave more space between rows. Geometry Length Y controls the overall span.");
                        ui.add(crate::parameter::Parameter::new(&mut self.bar_bands, 1..=12, 4).key("bar_bands").text("Bands/bar")).help_text("Combine this many display bands into each bar, using their highest level so narrow peaks are retained. More bands makes fewer, broader bars; FFT resolution is unchanged.");
                        spacing_control(
                            ui,
                            &mut self.bar_time_step,
                            "bar_time_step",
                            3,
                            "Time spacing",
                            "Display every Nth time slice. Larger values give fewer rows of bars, without changing history duration or stored audio.",
                        );
                    }
                }
            });
            super::settings_group(ui, "Color & level", |ui| {
                super::property_row(ui, "Color source", |ui| {
                    crate::dropdown::ComboBox::from_id_salt("waterfall-color-source")
                        .selected_text(match self.color_source { ColorSource::Gradient => "Gradient", ColorSource::Image => "Image" })
                        .width(ui.available_width()).show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.color_source, ColorSource::Gradient, "Gradient");
                            ui.selectable_value(&mut self.color_source, ColorSource::Image, "Image");
                        }).response.help_text("Use a gradient based on signal level, or wrap an image over the waterfall. Image colors change appearance only; incoming audio still controls the height.");
                });
                if self.color_source == ColorSource::Image {
                    self.image_runtime
                        .controls(ui, &mut self.image, &mut self.image_removed);
                    super::property_row(ui, "Mapping", |ui| {
                        crate::dropdown::ComboBox::from_id_salt("waterfall-image-mapping")
                            .selected_text(match self.image_mapping { ImageMapping::FrequencyTime => "Frequency × time", ImageMapping::FrequencyLevel => "Frequency × level" })
                            .width(ui.available_width()).show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.image_mapping, ImageMapping::FrequencyTime, "Frequency × time");
                                ui.selectable_value(&mut self.image_mapping, ImageMapping::FrequencyLevel, "Frequency × level");
                            }).response.help_text("Frequency × time lays the whole image across the terrain: left to right is low to high frequency, top to bottom is newest to oldest audio. Frequency × level uses signal height for the image's vertical position, so peaks reveal different parts of the image.");
                    });
                    crate::modules::toggle_row(ui,&mut self.image_flip_x,"Flip horizontal").help_text("Mirror the image across the frequency axis without changing the audio or geometry.");
                    crate::modules::toggle_row(ui,&mut self.image_flip_y,"Flip vertical").help_text("Mirror the image along time, or signal height when using Frequency × level.");
                } else {
                    self.palette.controls(ui);
                    self.palette.contrast_controls(ui, &mut self.contrast);
                }
                self.history.data.settings.level_controls(ui);
            });
            super::settings_group(ui, "Viewport guides", |ui| {
                crate::modules::toggle_row(ui,&mut self.guides,"Show guides").help_text("Master switch: hide floor and surface grids, all axes and labels, navigation hints, and the viewport gizmo. Your individual guide settings are remembered.");
                if !self.guides {
                    ui.weak("All grids, axes, labels and the gizmo are hidden.");
                    return;
                }
                ui.weak("Controls all grids, labels and navigation guides.");
                ui.scope(|ui| {
                    if self.mode == RenderMode::Surface {
                        crate::modules::toggle_row(ui,&mut self.grid, "Surface mesh");
                    }
                    crate::modules::toggle_row(ui,&mut self.floor_grid,"Floor grid").help_text("Reference grid beneath the waterfall.");
                    self.guide_detail.grid_controls(ui, self.floor_grid, self.axes);
                    crate::modules::toggle_row(ui,&mut self.axes,"Axes & labels").help_text("Frequency, time, and level reference axes. Choose which labels to show below.");
                    self.guide_detail.label_controls(ui, self.axes);
                    ui.add_enabled_ui(self.axes && self.guide_detail.grid.x_labels, |ui| {
                        self.history.data.settings.label_options(ui);
                    });
                    crate::modules::toggle_row(ui,&mut self.show_gizmo,"Navigation gizmo").help_text("Show the small clickable axis navigator in the viewport. The sidebar camera controls remain available when hidden.");
                });
            });
        });
    }

    fn cached_mesh(
        &mut self,
        camera: &Camera,
        plot: Rect,
        now: Instant,
        theme: &AppTheme,
    ) -> std::sync::Arc<egui::Mesh> {
        let settings = self.settings_snapshot();
        let texture = self.material().map_or(egui::TextureId::default(), |_| {
            self.image_runtime.texture_id()
        });
        let samples = (0..self.detail).map(|row| {
            self.history
                .sample_row(now, row as f32 / (self.detail - 1) as f32 * self.seconds)
                .map(|sample| sample.sequence)
        });
        let interpolation_time = (self.mode == RenderMode::Surface
            && self.smooth_surface
            && self.history.rows.len() > 1)
            .then_some(now);
        if let Some((previous, mesh)) = &self.mesh_cache
            && previous.interpolation_time == interpolation_time
            && previous.settings == settings
            && previous.plot == plot
            && previous.theme == *theme
            && previous.texture == texture
            && previous.camera_angles == (camera.yaw, camera.elevation)
            && previous.camera_center == camera.center
            && samples.clone().eq(previous.samples.iter().copied())
        {
            return mesh.clone();
        }
        // Cache hits need neither a new sequence buffer nor an owned theme.
        let key = MeshKey {
            settings,
            texture,
            camera_angles: (camera.yaw, camera.elevation),
            camera_center: camera.center,
            plot,
            theme: theme.clone(),
            samples: samples.collect(),
            interpolation_time,
        };
        let mesh = std::sync::Arc::new(self.build_mesh(camera, now, theme));
        self.mesh_cache = Some((key, mesh.clone()));
        mesh
    }

    // The rendered surface is denser than the captured rows. Interpolate in
    // display space, never across dropouts, and keep discrete styles untouched.
    fn smooth_row(&self, now: Instant, age: f32) -> Option<[f32; BANDS]> {
        let time = now.checked_sub(std::time::Duration::from_secs_f32(age))?;
        let rows = &self.history.rows;
        let index = rows.partition_point(|row| row.time <= time);
        let left = rows.get(index.saturating_sub(1))?;
        let Some(right) = rows.get(index) else {
            return self.history.sample(now, age).copied();
        };
        let span = right.time.duration_since(left.time).as_secs_f32();
        if span == 0. || span >= 0.12 {
            return self.history.sample(now, age).copied();
        }
        let t = time.duration_since(left.time).as_secs_f32() / span;
        Some(std::array::from_fn(|i| {
            left.levels[i] + t * (right.levels[i] - left.levels[i])
        }))
    }

    fn build_mesh(&self, camera: &Camera, now: Instant, theme: &AppTheme) -> egui::Mesh {
        let project = |x, y, z| camera.project(self.geometry_point([x, y, z])).0;
        // CPU projection feeds a single GPU mesh. Surface cells use a ground-plane
        // visibility order; steep heights must not change which cell is in front.
        let settings = &self.history.data.settings;
        let smooth = self.mode == RenderMode::Surface && self.smooth_surface;
        let columns = if smooth { BANDS * 2 - 1 } else { BANDS };
        let age = |row: usize| row as f32 / (self.detail - 1) as f32 * self.seconds;
        let interpolated: Vec<_> = if smooth {
            (0..self.detail)
                .map(|row| self.smooth_row(now, age(row)))
                .collect()
        } else {
            Vec::new()
        };
        let slices: Vec<_> = (0..self.detail)
            .map(|row| {
                if smooth {
                    interpolated[row].as_ref()
                } else {
                    self.history.sample(now, age(row))
                }
            })
            .collect();
        let material = self.material();
        let mut vertices = Vec::with_capacity(self.detail * columns);
        for (row, levels) in slices.iter().enumerate() {
            let z = 1.0 - row as f32 / (self.detail - 1) as f32 * 2.0;
            for band in 0..columns {
                let intensity = levels.map_or(0.0, |values| {
                    if !smooth {
                        return settings.intensity(values[band]);
                    }
                    let i = band / 2;
                    let a = settings.intensity(values[i]);
                    if band % 2 == 0 {
                        return a;
                    }
                    // Catmull-Rom midpoint limited to its neighbors to avoid overshoot.
                    let b = settings.intensity(values[i + 1]);
                    let l = settings.intensity(values[i.saturating_sub(1)]);
                    let r = settings.intensity(values[(i + 2).min(BANDS - 1)]);
                    ((9. * (a + b) - l - r) / 16.).clamp(a.min(b), a.max(b))
                });
                let (pos, depth) = camera.project(self.crest_point(self.geometry_point([
                    -1.4 + band as f32 / (columns - 1) as f32 * 2.8,
                    self.crest_height(intensity, row as f32 / (self.detail - 1) as f32),
                    z,
                ])));
                vertices.push((
                    pos,
                    depth,
                    if let Some(image) = &material {
                        if self.mode == RenderMode::Surface {
                            egui::Color32::WHITE
                        } else {
                            image.sample(self.image_uv(
                                band as f32 / (columns - 1) as f32,
                                row as f32 / (self.detail - 1) as f32,
                                intensity,
                            ))
                        }
                    } else {
                        self.palette.color_with_contrast(
                            self.palette_level(intensity, band as f32 / (columns - 1) as f32),
                            self.contrast,
                            theme,
                        )
                    },
                    intensity,
                ));
            }
        }
        let mut mesh = egui::Mesh::default();
        match self.mode {
            RenderMode::Bars => {
                let view = self.view_direction();
                for bar in self.bars(&slices, theme) {
                    for (face, shade) in bar.faces(view).into_iter().zip([0.72, 0.52, 1.0]) {
                        let offset = mesh.vertices.len() as u32;
                        let color = mix(theme.background, bar.color, shade);
                        for point in face {
                            mesh.colored_vertex(camera.project(self.crest_point(point)).0, color);
                        }
                        mesh.add_triangle(offset, offset + 1, offset + 2);
                        mesh.add_triangle(offset, offset + 2, offset + 3);
                    }
                }
            }
            RenderMode::Dots | RenderMode::Stems => {
                let spacing = if self.mode == RenderMode::Dots {
                    self.dot_spacing
                } else {
                    self.stem_spacing
                };
                let mut points: Vec<_> = vertices
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| {
                        slices[index / BANDS].is_some()
                            && (index / BANDS).is_multiple_of(spacing)
                            && (index % BANDS).is_multiple_of(spacing)
                    })
                    .map(|(index, vertex)| (index, *vertex))
                    .collect();
                points.sort_unstable_by(|a, b| a.1.1.total_cmp(&b.1.1));
                for (index, (position, _, color, _)) in points {
                    if self.mode == RenderMode::Stems {
                        let base = project(
                            -1.4 + (index % BANDS) as f32 / (BANDS - 1) as f32 * 2.8,
                            0.0,
                            1.0 - (index / BANDS) as f32 / (self.detail - 1) as f32 * 2.0,
                        );
                        mesh_segment(
                            &mut mesh,
                            base,
                            position,
                            mix(theme.background, color, 0.35),
                            color,
                            self.stem_width,
                        );
                        mesh_dot(&mut mesh, position, color, self.stem_width + 1.0);
                    } else {
                        mesh_dot(&mut mesh, position, color, self.dot_size * 0.5);
                    }
                }
            }
            RenderMode::Lines | RenderMode::YLines | RenderMode::Wireframe => {
                let mut segments = Vec::with_capacity(self.detail * BANDS * 2);
                for (row, levels) in slices.iter().enumerate() {
                    if levels.is_none() {
                        continue;
                    }
                    let row_visible = match self.mode {
                        RenderMode::Lines => row % self.line_spacing == 0,
                        RenderMode::Wireframe => {
                            row % self.wire_spacing == 0 || row + 1 == self.detail
                        }
                        _ => false,
                    };
                    if row_visible {
                        for band in 0..BANDS - 1 {
                            let a = row * BANDS + band;
                            segments.push(((vertices[a].1 + vertices[a + 1].1) / 2.0, a, a + 1));
                        }
                    }
                    if self.mode != RenderMode::Lines
                        && row + 1 < self.detail
                        && slices[row + 1].is_some()
                    {
                        for band in 0..BANDS {
                            let spacing = if self.mode == RenderMode::YLines {
                                self.y_line_spacing
                            } else {
                                self.wire_spacing
                            };
                            if band % spacing != 0
                                && !(self.mode == RenderMode::Wireframe && band + 1 == BANDS)
                            {
                                continue;
                            }
                            let a = row * BANDS + band;
                            let b = a + BANDS;
                            segments.push(((vertices[a].1 + vertices[b].1) / 2.0, a, b));
                        }
                    }
                }
                segments.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                for (_, a, b) in segments {
                    mesh_segment(
                        &mut mesh,
                        vertices[a].0,
                        vertices[b].0,
                        vertices[a].2,
                        vertices[b].2,
                        match self.mode {
                            RenderMode::Lines => self.line_width,
                            RenderMode::YLines => self.y_line_width,
                            _ => self.wire_width,
                        },
                    );
                }
            }
            RenderMode::Surface => {
                for row in 0..self.detail {
                    let z = 1.0 - row as f32 / (self.detail - 1) as f32 * 2.0;
                    for band in 0..columns {
                        let (position, depth) = camera.project(self.geometry_point([
                            -1.4 + band as f32 / (columns - 1) as f32 * 2.8,
                            0.0,
                            z,
                        ]));
                        let color = mix(theme.background, vertices[row * columns + band].2, 0.6);
                        vertices.push((position, depth, color, vertices[row * columns + band].3));
                    }
                }
                let cell_view = Vec2::new(
                    -camera.yaw.sin() * camera.elevation.cos() * (columns - 1) as f32
                        / (2.8 * self.length_x),
                    camera.yaw.cos() * camera.elevation.cos() * (self.detail - 1) as f32
                        / (2.0 * self.length_y),
                );
                let valid: Vec<_> = slices.iter().map(Option::is_some).collect();
                // Share vertices across adjacent faces, preserving painter order
                // and keeping guide strokes interleaved with their triangles.
                let mut indices = vec![u32::MAX; vertices.len()];
                let grid_color = mix(theme.background, theme.foreground, 0.16);
                for face in surface_faces(
                    columns,
                    &valid,
                    cell_view,
                    self.guides && self.grid,
                    self.surface_walls,
                    self.surface_floor
                        .then_some(self.view_direction()[1] >= 0.0),
                ) {
                    for (triangle, edge) in face.triangles() {
                        let [a, b, c] = triangle.map(|index| {
                            if indices[index] == u32::MAX {
                                let (pos, _, color, level) = vertices[index];
                                indices[index] = mesh.vertices.len() as u32;
                                if let Some(image) = &material {
                                    let sample = index % (self.detail * columns);
                                    let uv = self.image_uv(
                                        (sample % columns) as f32 / (columns - 1) as f32,
                                        (sample / columns) as f32 / (self.detail - 1) as f32,
                                        level,
                                    );
                                    mesh.vertices.push(egui::epaint::Vertex {
                                        pos,
                                        uv: image.uv(uv),
                                        color: if index < self.detail * columns {
                                            egui::Color32::WHITE
                                        } else {
                                            egui::Color32::from_gray(153)
                                        },
                                    });
                                } else {
                                    mesh.colored_vertex(pos, color);
                                }
                            }
                            indices[index]
                        });
                        mesh.add_triangle(a, b, c);
                        if let Some([a, b]) = edge {
                            mesh_line(&mut mesh, vertices[a].0, vertices[b].0, grid_color);
                        }
                    }
                }
            }
        }
        // Keep the default ID while using egui's colored-vertex helpers for
        // guide strokes; those vertices address the atlas's white corner.
        if material.is_some() && self.mode == RenderMode::Surface {
            mesh.texture_id = self.image_runtime.texture_id();
        }
        mesh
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
        self.history.update(frame, now, live);
        if self.image_runtime.poll(ui.ctx(), &mut self.image) {
            self.image_removed = false;
        }
        if let Some(image) = self.material() {
            self.image_runtime.prepare(ui.ctx(), &image);
        }
        self.advance_camera(now);
        let plot = rect.shrink2(Vec2::new(44.0, 32.0));
        let response = ui.interact(
            rect,
            ui.id().with("waterfall-camera"),
            Sense::click_and_drag(),
        );
        let shift = ui.input(|input| input.modifiers.shift);
        let panning = response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
            || (shift && response.dragged_by(egui::PointerButton::Primary));
        if panning {
            self.stop_camera_motion();
            self.pan += response.drag_delta() / plot.size().max(Vec2::splat(1.0));
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if response.dragged_by(egui::PointerButton::Primary) {
            self.orbit(response.drag_delta());
        }
        if response.hovered() && shift && !response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            self.zoom_by_scroll(scroll);
        }
        if response.double_clicked_by(egui::PointerButton::Primary) && !shift {
            self.reset_camera();
        }
        response.help_text("Drag to rotate. Right-drag, middle-drag, or Shift + left-drag to pan. Scroll to zoom. Double-click to reset the camera.");
        let painter = ui.painter_at(rect);
        let camera = self.camera(plot);
        let mesh = self.cached_mesh(&camera, plot, now, theme);
        let project = |x, y, z| camera.project(self.geometry_point([x, y, z])).0;
        if self.guides {
            self.guide_detail
                .paint(&painter, &project, self.floor_grid, self.height, theme);
        }

        painter.add(egui::Shape::Mesh(mesh));
        let settings = &self.history.data.settings;
        if self.guides && self.axes {
            let axis_stroke = Stroke::new(1.0, theme.muted);
            painter.line_segment(
                [project(-1.4, 0.0, 1.0), project(1.4, 0.0, 1.0)],
                axis_stroke,
            );
            painter.line_segment(
                [project(1.4, 0.0, 1.0), project(1.4, 0.0, -1.0)],
                axis_stroke,
            );
            painter.line_segment(
                [project(-1.4, 0.0, 1.0), project(-1.4, self.height, 1.0)],
                axis_stroke,
            );
            let grid = &self.guide_detail.grid;
            if grid.x_labels {
                let extent = project(-1.4, 0.0, 1.0).distance(project(1.4, 0.0, 1.0));
                for t in grid.label_ticks(true, extent) {
                    label(
                        &painter,
                        project(-1.4 + t * 2.8, 0.0, 1.0) + Vec2::new(-8.0, 6.0),
                        settings.axis_label(t, frame.sample_rate),
                        theme.muted,
                    );
                }
            }
            if grid.y_labels {
                let extent = project(1.4, 0.0, 1.0).distance(project(1.4, 0.0, -1.0));
                // Time labels run from newest at the front to oldest at the back.
                for t in grid.label_ticks(false, extent / 2.0) {
                    label(
                        &painter,
                        project(1.4, 0.0, 1.0 - 2.0 * t) + Vec2::new(8.0, -12.0),
                        if t == 0.0 {
                            "now".to_owned()
                        } else {
                            format!("−{:.2} s", t * self.seconds)
                        },
                        theme.muted,
                    );
                }
            }
            if self.guide_detail.level_labels {
                let ticks = super::plot_grid::Settings {
                    y_divisions: self.guide_detail.level_divisions,
                    ..grid.clone()
                };
                let extent = project(-1.4, 0.0, 1.0).distance(project(-1.4, self.height, 1.0));
                for t in ticks.label_ticks(false, extent) {
                    label(
                        &painter,
                        project(-1.4, self.height * t, 1.0) + Vec2::new(-40.0, -12.0),
                        format!(
                            "{:.0} dBFS",
                            settings.floor + (settings.ceiling - settings.floor) * t
                        ),
                        theme.muted,
                    );
                }
            }
        }
        if self.guides && self.show_gizmo && !super::presenting(ui) {
            let gizmo_rect =
                Rect::from_min_size(rect.right_top() + Vec2::new(-88.0, 6.0), Vec2::splat(80.0));
            self.orientation_gizmo(ui, gizmo_rect, true);
        }
    }
}

fn render_style_picker(ui: &mut egui::Ui, mode: &mut RenderMode) {
    const WIDTH: f32 = 176.0;
    const ROW_HEIGHT: f32 = 24.0;
    let trigger_width = ui.available_width();
    let combo = ui
        .scope(|ui| {
            ui.set_width(trigger_width);
            super::properties_combo("render-mode", trigger_width, RenderMode::ALL.len())
                .selected_text(format!("      {}", mode.label()))
                .show_ui(ui, |ui| {
                    for value in RenderMode::ALL {
                        let response = ui.add_sized(
                            [WIDTH, ROW_HEIGHT],
                            egui::Button::selectable(
                                *mode == value,
                                format!("      {}", value.label()),
                            ),
                        );
                        let icon_rect = Rect::from_center_size(
                            response.rect.left_center() + Vec2::new(10.0, 0.0),
                            Vec2::splat(13.0),
                        );
                        icons::paint(
                            ui,
                            icon_rect,
                            value.icon(),
                            ui.style().interact(&response).fg_stroke.color,
                        );
                        if response.help_text(value.description()).clicked() {
                            *mode = value;
                            ui.close();
                        }
                    }
                })
        })
        .inner;
    let icon_rect = Rect::from_center_size(
        combo.response.rect.left_center() + Vec2::new(10.0, 0.0),
        Vec2::splat(13.0),
    );
    icons::paint(ui, icon_rect, mode.icon(), ui.visuals().text_color());
    combo.response.help_text(mode.description());
}

struct Bar {
    min: Vec2,
    max: Vec2,
    height: f32,
    color: egui::Color32,
    order: [usize; 2],
}

impl Bar {
    // Only the three camera-facing faces of this solid cuboid are needed.
    // Bars have disjoint footprints, so the ground-plane order stays correct
    // even when a far bar is much taller than its neighbor.
    fn faces(&self, view: [f32; 3]) -> [[[f32; 3]; 4]; 3] {
        let Vec2 { x: x0, y: z0 } = self.min;
        let Vec2 { x: x1, y: z1 } = self.max;
        let h = self.height;
        let x = if view[0] >= 0.0 { x1 } else { x0 };
        let z = if view[2] >= 0.0 { z1 } else { z0 };
        let cap = if view[1] >= 0.0 { h } else { 0.0 };
        [
            [[x, 0.0, z0], [x, h, z0], [x, h, z1], [x, 0.0, z1]],
            [[x0, 0.0, z], [x1, 0.0, z], [x1, h, z], [x0, h, z]],
            [[x0, cap, z0], [x1, cap, z0], [x1, cap, z1], [x0, cap, z1]],
        ]
    }
}

struct SurfaceFace {
    indices: [usize; 4],
    grid_edges: [bool; 2],
    reverse_triangles: bool,
    order: [usize; 3],
}

impl SurfaceFace {
    fn triangles(&self) -> [([usize; 3], Option<[usize; 2]>); 2] {
        let [a, b, c, d] = self.indices;
        let mut triangles = [
            ([a, b, c], self.grid_edges[0].then_some([a, b])),
            ([a, c, d], self.grid_edges[1].then_some([a, d])),
        ];
        if self.reverse_triangles {
            triangles.reverse();
        }
        triangles
    }
}

/// A heightfield's cells occupy disjoint vertical prisms. Along a viewing ray,
/// ground coordinates advance monotonically, so draw those cells far-to-near
/// on the ground plane, independent of peak height. Average 3D face depth is
/// not a valid ordering: a tall far peak can paint over a nearer low valley.
/// Within a non-planar cell, also order the two triangles by the ray's crossing
/// direction through their shared diagonal. Grid edges travel with their own
/// triangle, and each cell's facing walls come after its top, away walls before.
fn surface_faces(
    columns: usize,
    valid: &[bool],
    cell_view: Vec2,
    grid: bool,
    walls: bool,
    floor_above: Option<bool>,
) -> Vec<SurfaceFace> {
    let detail = valid.len();
    if detail < 2 {
        return Vec::new();
    }
    let floor = detail * columns;
    let mut faces = Vec::with_capacity(
        (detail - 1) * (columns - 1) * if floor_above.is_some() { 2 } else { 1 },
    );
    let order = |row: usize, band: usize, phase| {
        [
            if cell_view.y >= 0.0 {
                detail - 2 - row
            } else {
                row
            },
            if cell_view.x >= 0.0 {
                band
            } else {
                columns - 2 - band
            },
            phase,
        ]
    };
    let wall = |faces: &mut Vec<SurfaceFace>, indices, row, band, facing| {
        faces.push(SurfaceFace {
            indices,
            grid_edges: [false; 2],
            reverse_triangles: false,
            order: order(row, band, if facing { 2 } else { 0 }),
        });
    };
    for row in 0..detail - 1 {
        if !valid[row] || !valid[row + 1] {
            continue;
        }
        for band in 0..columns - 1 {
            let a = row * columns + band;
            faces.push(SurfaceFace {
                indices: [a, a + 1, a + columns + 1, a + columns],
                grid_edges: [
                    grid && row % 3 == 0,
                    grid && band % (if columns > BANDS { 8 } else { 4 }) == 0,
                ],
                reverse_triangles: cell_view.x + cell_view.y > 0.0,
                order: order(row, band, 1),
            });
            if let Some(above) = floor_above {
                // Keep the bottom in its own ground cell so it respects gaps
                // and occlusion. From below it must cover the terrain and walls;
                // from above those faces cover it instead.
                faces.push(SurfaceFace {
                    indices: [
                        floor + a,
                        floor + a + 1,
                        floor + a + columns + 1,
                        floor + a + columns,
                    ],
                    grid_edges: [false; 2],
                    reverse_triangles: false,
                    order: order(row, band, if above { 0 } else { 3 }),
                });
            }
            if walls && (row == 0 || !valid[row - 1]) {
                wall(
                    &mut faces,
                    [a, a + 1, floor + a + 1, floor + a],
                    row,
                    band,
                    cell_view.y >= 0.0,
                );
            }
            if walls && (row + 2 == detail || !valid[row + 2]) {
                let b = a + columns;
                wall(
                    &mut faces,
                    [b, b + 1, floor + b + 1, floor + b],
                    row,
                    band,
                    cell_view.y < 0.0,
                );
            }
        }
        if walls {
            let a = row * columns;
            wall(
                &mut faces,
                [a, a + columns, floor + a + columns, floor + a],
                row,
                0,
                cell_view.x < 0.0,
            );
            let b = a + columns - 1;
            wall(
                &mut faces,
                [b, b + columns, floor + b + columns, floor + b],
                row,
                columns - 2,
                cell_view.x >= 0.0,
            );
        }
    }
    faces.sort_by_key(|face| face.order);
    faces
}

fn width_control(ui: &mut egui::Ui, width: &mut f32, default: f32, key: &str) {
    ui.add(crate::parameter::Parameter::new(width, 0.5..=5.0, default).key(key).bounds(0.1..=20.0).text("Thickness px"))
        .help_text("Screen-space line thickness, independent of camera zoom. Remembered separately for each render style.");
}

fn spacing_control(
    ui: &mut egui::Ui,
    spacing: &mut usize,
    key: &str,
    default: usize,
    name: &str,
    description: &str,
) {
    ui.add(
        crate::parameter::Parameter::new(spacing, 1..=8, default)
            .key(key)
            .text(name),
    )
    .help_text(description);
}

struct Camera {
    yaw: f32,
    elevation: f32,
    scale: f32,
    center: Pos2,
}

impl Camera {
    fn fit(rect: Rect, yaw: f32, elevation: f32, zoom: f32, length: Vec2) -> Self {
        // Orbit around the floor grid's center. A sphere centered there must
        // enclose the full height above the floor, so default framing still
        // fits at every orientation without changing scale during rotation.
        let radius =
            ((1.4 * length.x.max(1.0)).powi(2) + length.y.max(1.0).powi(2) + MAX_HEIGHT.powi(2))
                .sqrt();
        Self {
            yaw,
            elevation,
            scale: rect.width().min(rect.height()).max(0.0) / (2.0 * radius) * zoom,
            center: rect.center(),
        }
    }

    fn project(&self, [x, y, z]: [f32; 3]) -> (Pos2, f32) {
        let (position, depth) =
            camera_gizmo::project_direction(self.yaw, self.elevation, [x, y, z]);
        (self.center + position * self.scale, depth)
    }
}

fn wrap_angle(angle: f32) -> f32 {
    (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn mesh_line(mesh: &mut egui::Mesh, a: Pos2, b: Pos2, color: egui::Color32) {
    mesh_segment(mesh, a, b, color, color, 0.6);
}

pub(super) fn mesh_dot(mesh: &mut egui::Mesh, center: Pos2, color: egui::Color32, radius: f32) {
    // Small screen-space discs stay legible at every zoom and share one GPU mesh.
    const SIDES: usize = 8;
    let offset = mesh.vertices.len() as u32;
    mesh.colored_vertex(center, color);
    for side in 0..SIDES {
        let angle = side as f32 * std::f32::consts::TAU / SIDES as f32;
        mesh.colored_vertex(center + Vec2::angled(angle) * radius, color);
    }
    for side in 0..SIDES as u32 {
        mesh.add_triangle(
            offset,
            offset + 1 + side,
            offset + 1 + (side + 1) % SIDES as u32,
        );
    }
}

pub(super) fn mesh_segment(
    mesh: &mut egui::Mesh,
    a: Pos2,
    b: Pos2,
    color_a: egui::Color32,
    color_b: egui::Color32,
    width: f32,
) {
    let delta = b - a;
    if delta.length_sq() < 1.0e-8 {
        // End-on traces still need a finite, visible cap in exact axis views.
        let offset = mesh.vertices.len() as u32;
        for corner in [
            Vec2::new(-1.0, -1.0),
            Vec2::new(1.0, -1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(-1.0, 1.0),
        ] {
            mesh.colored_vertex(a + corner * width * 0.5, color_a);
        }
        mesh.add_triangle(offset, offset + 1, offset + 2);
        mesh.add_triangle(offset, offset + 2, offset + 3);
        return;
    }
    let normal = Vec2::new(-delta.y, delta.x).normalized() * width * 0.5;
    let offset = mesh.vertices.len() as u32;
    for (point, color) in [
        (a + normal, color_a),
        (b + normal, color_b),
        (b - normal, color_b),
        (a - normal, color_a),
    ] {
        mesh.colored_vertex(point, color);
    }
    mesh.add_triangle(offset, offset + 1, offset + 2);
    mesh.add_triangle(offset, offset + 2, offset + 3);
}

module_palette!(Waterfall, palette);

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn optional_crest_controls_preserve_the_floor_and_default_shape() {
        let mut view = Waterfall::default();
        assert_eq!(view.crest_height(0.5, 0.75), 0.5 * view.height);
        assert_eq!(view.crest_point([0.0, 1.0, 1.0]), [0.0, 1.0, 1.0]);
        view.lean = 0.7;
        view.trail_fade = 1.0;
        view.peak_curve = 0.8;
        assert_eq!(view.crest_height(1.0, 1.0), 0.0);
        assert_eq!(view.crest_height(0.0, 0.0), 0.0);
        assert!(view.crest_height(0.5, 0.0) > 0.5 * view.height);
        assert_eq!(view.crest_point([0.0, 1.0, 1.0]), [0.7, 1.0, 1.0]);
    }
    #[test]
    fn smooth_surface_interpolates_real_rows_and_never_bridges_a_dropout() {
        let now = Instant::now();
        let mut waterfall = Waterfall::default();
        assert!(waterfall.smooth_surface && waterfall.detail == 128 && !waterfall.grid);
        for (i, (age, db)) in [(400, -80.), (40, -60.), (0, -20.)].into_iter().enumerate() {
            waterfall
                .history
                .rows
                .push_back(super::super::frequency::HistoryRow {
                    time: now - Duration::from_millis(age),
                    sequence: i as u64 + 1,
                    levels: [db; BANDS],
                    magnitudes: vec![].into(),
                });
        }
        assert!((waterfall.smooth_row(now, 0.02).unwrap()[0] + 40.).abs() < 0.001);
        assert!(waterfall.smooth_row(now, 0.2).is_none());
        let mut saved = serde_json::to_value(waterfall.settings_snapshot()).unwrap();
        saved.as_object_mut().unwrap().remove("smooth_surface");
        saved["detail"] = 72.into();
        waterfall.apply_settings(&serde_json::from_value(saved).unwrap());
        assert!(!waterfall.smooth_surface && waterfall.detail == 72);
        waterfall.reset_settings();
        assert!(waterfall.smooth_surface && waterfall.detail == DEFAULT_SLICES);
        assert_eq!(waterfall.history_len(), 3);
    }

    #[test]
    fn image_material_maps_the_surface_without_changing_audio_history_or_geometry() {
        let now = Instant::now();
        let mut waterfall = populated_waterfall(now);
        let context = egui::Context::default();
        let plot = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let theme = AppTheme::default();
        let baseline = waterfall.build_mesh(&waterfall.camera(plot), now, &theme);
        let history_len = waterfall.history_len();
        waterfall.color_source = ColorSource::Image;
        let asset = texture::Asset::starter();
        let texture = waterfall.image_runtime.prepare(&context, &asset);
        let first = waterfall.cached_mesh(&waterfall.camera(plot), plot, now, &theme);
        assert_eq!(first.texture_id, texture);
        assert!(first.is_valid());
        assert_eq!(first.indices, baseline.indices);
        assert_eq!(first.vertices.len(), baseline.vertices.len());
        assert!(
            first
                .vertices
                .iter()
                .zip(&baseline.vertices)
                .all(|(a, b)| a.pos == b.pos)
        );
        assert!(first.vertices.iter().all(|v| v.uv.is_finite()
            && (0.0..=1.0).contains(&v.uv.x)
            && (0.0..=1.0).contains(&v.uv.y)));
        assert!(
            first
                .vertices
                .iter()
                .any(|v| v.uv == egui::epaint::WHITE_UV)
        );
        assert!(first.vertices.iter().any(|v| v.uv.y > 0.5));
        assert!(std::sync::Arc::ptr_eq(
            &first,
            &waterfall.cached_mesh(&waterfall.camera(plot), plot, now, &theme)
        ));
        waterfall.image_flip_x = true;
        let flipped = waterfall.cached_mesh(&waterfall.camera(plot), plot, now, &theme);
        assert!(!std::sync::Arc::ptr_eq(&first, &flipped));
        assert!(
            first
                .vertices
                .iter()
                .zip(&flipped.vertices)
                .any(|(a, b)| a.uv != b.uv)
        );
        assert_eq!(waterfall.history_len(), history_len);
        waterfall.image_mapping = ImageMapping::FrequencyLevel;
        assert!(
            waterfall
                .image_uv(0.2, 0.8, 0.6)
                .distance(Pos2::new(0.8, 0.4))
                < 1.0e-6
        );
        for mode in RenderMode::ALL {
            waterfall.mode = mode;
            let mesh = waterfall.build_mesh(&waterfall.camera(plot), now, &theme);
            assert!(mesh.is_valid());
            assert!(!mesh.vertices.is_empty());
            assert!(mesh.vertices.iter().all(|v| v.pos.is_finite()));
        }
    }

    #[test]
    fn image_settings_survive_presets_and_parameter_modulation_and_legacy_defaults() {
        let waterfall = Waterfall {
            color_source: ColorSource::Image,
            image: Some(texture::Asset::starter()),
            image_flip_y: true,
            ..Default::default()
        };
        let mut settings = super::super::ModuleSettings::Waterfall(waterfall.settings_snapshot());
        let encoded = serde_json::to_value(&settings).unwrap();
        let restored: super::super::ModuleSettings =
            serde_json::from_value(encoded.clone()).unwrap();
        assert_eq!(restored, settings);
        assert!(settings.parameter_document().unwrap()["Waterfall"]["image"].is_null());
        assert!(crate::macros::set(&mut settings, "height", 1.25));
        let super::super::ModuleSettings::Waterfall(updated) = &settings else {
            unreachable!()
        };
        assert_eq!(updated.image, waterfall.image);
        assert_eq!(updated.height, 1.25);
        assert!(updated.image_flip_y);
        let mut old = encoded;
        for field in [
            "color_source",
            "image",
            "image_mapping",
            "image_flip_x",
            "image_flip_y",
        ] {
            old["Waterfall"].as_object_mut().unwrap().remove(field);
        }
        let super::super::ModuleSettings::Waterfall(legacy) = serde_json::from_value(old).unwrap()
        else {
            unreachable!()
        };
        assert_eq!(legacy.color_source, ColorSource::Gradient);
        assert!(legacy.image.is_none());
        assert!(!legacy.image_flip_x && !legacy.image_flip_y);
    }

    #[test]
    fn removed_images_stay_empty_across_save_reload_and_modulation() {
        let mut waterfall = Waterfall {
            color_source: ColorSource::Image,
            image: Some(texture::Asset::starter()),
            ..Default::default()
        };
        waterfall
            .image_runtime
            .remove(&mut waterfall.image, &mut waterfall.image_removed);
        assert!(
            waterfall.material().is_none(),
            "removal must not fall back to the stock image"
        );
        assert!(waterfall.image.is_none());
        let mut settings = super::super::ModuleSettings::Waterfall(waterfall.settings_snapshot());
        assert!(crate::macros::set(&mut settings, "height", 1.25));
        let encoded = serde_json::to_vec(&settings).unwrap();
        let super::super::ModuleSettings::Waterfall(restored) =
            serde_json::from_slice(&encoded).unwrap()
        else {
            unreachable!()
        };
        let mut reopened = Waterfall::default();
        reopened.apply_settings(&restored);
        assert!(reopened.image_removed && reopened.material().is_none());
        reopened.image_removed = false;
        assert!(
            reopened.material().is_some(),
            "starter can be restored explicitly"
        );
    }

    #[test]
    #[ignore = "manual material CPU benchmark"]
    fn benchmark_image_waterfall_material() {
        let now = Instant::now();
        let mut waterfall = populated_waterfall(now);
        let plot = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0));
        let camera = waterfall.camera(plot);
        let theme = AppTheme::default();
        waterfall
            .image_runtime
            .prepare(&egui::Context::default(), &texture::Asset::starter());
        for source in [ColorSource::Gradient, ColorSource::Image] {
            waterfall.color_source = source;
            let start = Instant::now();
            for _ in 0..100 {
                std::hint::black_box(waterfall.build_mesh(&camera, now, &theme));
            }
            eprintln!("Waterfall {source:?}: {:?} per mesh", start.elapsed() / 100);
            let start = Instant::now();
            let settings = super::super::ModuleSettings::Waterfall(waterfall.settings_snapshot());
            for _ in 0..100 {
                std::hint::black_box(settings.parameter_document().unwrap());
            }
            eprintln!(
                "Waterfall {source:?}: {:?} per parameter snapshot",
                start.elapsed() / 100
            );
        }
    }

    #[test]
    fn cached_mesh_reuses_unchanged_views_and_invalidates_data_camera_style_and_size() {
        let now = Instant::now();
        let mut waterfall = populated_waterfall(now);
        let mut plot = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let theme = AppTheme::default();
        let first = waterfall.cached_mesh(&waterfall.camera(plot), plot, now, &theme);
        let repeated = waterfall.cached_mesh(&waterfall.camera(plot), plot, now, &theme);
        assert!(std::sync::Arc::ptr_eq(&first, &repeated));
        let mut previous = repeated;
        for edit in 0..6 {
            match edit {
                0 => waterfall.yaw += 0.5,
                1 => waterfall.surface_floor = true,
                2 => waterfall.mode = RenderMode::Bars,
                3 => waterfall.palette = Palette::Heatmap,
                4 => plot = plot.translate(Vec2::new(10.0, 0.0)),
                _ => waterfall.history.rows[0].sequence = 2,
            }
            let next = waterfall.cached_mesh(&waterfall.camera(plot), plot, now, &theme);
            assert!(!std::sync::Arc::ptr_eq(&previous, &next));
            previous = next;
        }
        let expired = waterfall.cached_mesh(
            &waterfall.camera(plot),
            plot,
            now + std::time::Duration::from_secs(31),
            &theme,
        );
        assert!(!std::sync::Arc::ptr_eq(&previous, &expired));
        assert!(expired.vertices.is_empty());
    }

    #[test]
    #[ignore = "manual performance measurement; run with --ignored --nocapture"]
    fn benchmark_paused_waterfall_mesh_cache() {
        let now = Instant::now();
        let mut waterfall = Waterfall::default();
        for i in (0..90).rev() {
            waterfall
                .history
                .rows
                .push_back(super::super::frequency::HistoryRow {
                    time: now - std::time::Duration::from_millis(i * 34),
                    sequence: 90 - i,
                    levels: std::array::from_fn(|band| {
                        -60.0 + (band as f32 * 0.2 + i as f32 * 0.1).sin() * 25.0
                    }),
                    magnitudes: vec![].into(),
                });
        }
        let plot = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let camera = waterfall.camera(plot);
        let theme = AppTheme::default();
        let start = Instant::now();
        for _ in 0..100 {
            std::hint::black_box(waterfall.build_mesh(&camera, now, &theme));
        }
        let uncached = start.elapsed();
        waterfall.cached_mesh(&camera, plot, now, &theme);
        let start = Instant::now();
        for _ in 0..100 {
            std::hint::black_box(waterfall.cached_mesh(&camera, plot, now, &theme));
        }
        eprintln!(
            "100 paused waterfall mesh requests: uncached={uncached:?}, cached={:?}",
            start.elapsed()
        );
    }

    #[test]
    fn bars_preserve_group_peaks_and_respect_size_spacing_floor_and_history_gaps() {
        let mut waterfall = Waterfall {
            detail: 24,
            ..Waterfall::default()
        };
        let mut levels = [-120.0; BANDS];
        levels[2] = 0.0;
        let mut slices = vec![None; waterfall.detail];
        slices[0] = Some(&levels);
        slices[3] = Some(&levels);
        slices[6] = Some(&levels);
        let theme = AppTheme::default();
        let bars = waterfall.bars(&slices, &theme);
        assert_eq!(
            bars.len(),
            3,
            "one non-silent frequency group per valid sampled row"
        );
        assert!(
            bars.iter().all(|bar| bar.height == waterfall.height),
            "peak inside the group is not skipped"
        );
        let width = bars[0].max.x - bars[0].min.x;
        assert!((width - 2.8 / BANDS as f32 * 4.0 * 0.75).abs() < 1.0e-5);
        waterfall.bar_width = 25.0;
        let narrower = waterfall.bars(&slices, &theme);
        assert!((narrower[0].max.x - narrower[0].min.x - width / 3.0).abs() < 1.0e-5);
        waterfall.bar_depth = 20.0;
        let shallow = waterfall.bars(&slices, &theme);
        assert!(
            shallow
                .iter()
                .zip(&narrower)
                .all(|(a, b)| a.max.y - a.min.y < b.max.y - b.min.y)
        );
        waterfall.bar_time_step = 6;
        assert_eq!(waterfall.bars(&slices, &theme).len(), 2);
        waterfall.bar_bands = 1;
        let ungrouped = waterfall.bars(&slices, &theme);
        assert_eq!(ungrouped.len(), 2);
        assert!(ungrouped.iter().all(|bar| bar.height == waterfall.height));
        for bar in ungrouped {
            assert!(bar.min.x >= -1.4 && bar.max.x <= 1.4);
            assert!(bar.min.y >= -1.0 && bar.max.y <= 1.0);
            assert!(
                bar.faces(waterfall.view_direction())
                    .iter()
                    .flatten()
                    .all(|point| point[1] >= 0.0 && point[1] <= waterfall.height)
            );
        }
        waterfall.height = 0.0;
        assert!(waterfall.bars(&slices, &theme).is_empty());
        assert!(waterfall.bars(&[None; 24], &theme).is_empty());
    }

    #[test]
    fn bars_occlude_by_ground_position_at_every_isometric_corner() {
        let mut waterfall = Waterfall {
            detail: 24,
            bar_bands: 8,
            bar_time_step: 3,
            bar_width: 100.0,
            bar_depth: 100.0,
            ..Waterfall::default()
        };
        let levels: Vec<[f32; BANDS]> = (0..24)
            .map(|row| {
                std::array::from_fn(|band| -90.0 + ((row * 17 + band / 8 * 13) % 11) as f32 * 9.0)
            })
            .collect();
        let slices: Vec<_> = levels.iter().map(Some).collect();
        for above in [true, false] {
            for corner in 0..4 {
                waterfall.snap_view(Waterfall::isometric_angles(corner, above));
                let camera = Camera {
                    yaw: waterfall.yaw,
                    elevation: waterfall.elevation,
                    scale: 1.0,
                    center: Pos2::ZERO,
                };
                let mut vertices = Vec::new();
                let mut faces = Vec::new();
                for bar in waterfall.bars(&slices, &AppTheme::default()) {
                    for points in bar.faces(waterfall.view_direction()) {
                        let start = vertices.len();
                        vertices.extend(points.map(|point| camera.project(point)));
                        faces.push(SurfaceFace {
                            indices: [start, start + 1, start + 2, start + 3],
                            grid_edges: [false; 2],
                            reverse_triangles: false,
                            order: [0; 3],
                        });
                    }
                }
                assert_eq!(
                    depth_order_errors(&faces, &vertices),
                    0,
                    "corner {corner}, above {above}"
                );
            }
        }
    }

    #[test]
    fn isometric_menu_fits_and_selects_every_corner() {
        for trigger_y in [12.0, 630.0] {
            for choice in 0..8 {
                let context = egui::Context::default();
                let mut waterfall = Waterfall {
                    auto_orbit: true,
                    zoom: 2.0,
                    pan: Vec2::new(0.1, 0.2),
                    ..Default::default()
                };
                let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 700.0));
                let mut render = |events| {
                    let mut output = context.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            let mut child =
                                ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(
                                    Pos2::new(12.0, trigger_y),
                                    Vec2::new(190.0, 26.0),
                                )));
                            child.spacing_mut().interact_size.y = 24.0;
                            child.style_mut().override_font_id =
                                Some(egui::FontId::proportional(13.0));
                            waterfall.isometric_picker(&mut child);
                            assert!(child.min_rect().width() <= 176.1);
                        },
                    );
                    output.textures_delta.clear();
                    output
                };
                render(vec![]);
                let initial = render(vec![]);
                let trigger = text_position(&initial, "Snap isometric…");
                let click = |pos, pressed| {
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            pressed,
                            button: egui::PointerButton::Primary,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ]
                };
                for pressed in [true, false] {
                    render(click(trigger, pressed));
                }
                render(vec![]);
                let menu = render(vec![]);
                let entries: Vec<_> = menu
                    .shapes
                    .iter()
                    .filter_map(|shape| {
                        if let egui::Shape::Text(text) = &shape.shape
                            && ["Front right", "Front left", "Back left", "Back right"]
                                .contains(&text.galley.job.text.as_str())
                        {
                            let rect = Rect::from_min_size(text.pos, text.galley.size());
                            assert!(
                                shape.clip_rect.intersect(screen).contains_rect(rect),
                                "clipped option at trigger y={trigger_y}"
                            );
                            Some(rect)
                        } else {
                            None
                        }
                    })
                    .collect();
                assert_eq!(entries.len(), 8);
                assert!(
                    entries
                        .iter()
                        .all(|rect| (rect.left() - entries[0].left()).abs() < 0.1)
                );
                for pressed in [true, false] {
                    render(click(entries[choice].center(), pressed));
                }
                let closed = render(vec![]);
                assert!(!closed.shapes.iter().any(|shape| matches!(&shape.shape,
                    egui::Shape::Text(text) if text.galley.job.text == "From above")));
                assert!(
                    waterfall.matches_view(Waterfall::isometric_angles(choice % 4, choice < 4))
                );
                assert!(!waterfall.auto_orbit);
                assert_eq!(waterfall.zoom, 2.0);
                assert_eq!(waterfall.pan, Vec2::new(0.1, 0.2));
            }
        }
    }

    #[test]
    fn compact_style_menu_shows_all_seven_items_above_or_below_the_trigger() {
        for (screen_height, trigger_y, all_fit) in [
            (700.0, 12.0, true),
            (700.0, 630.0, true),
            (150.0, 12.0, false),
        ] {
            let context = egui::Context::default();
            let mut mode = RenderMode::Surface;
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, screen_height));
            let mut render = |events| {
                let mut output = context.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(
                            Rect::from_min_size(Pos2::new(12.0, trigger_y), Vec2::new(190.0, 26.0)),
                        ));
                        child.spacing_mut().interact_size.y = 24.0;
                        child.style_mut().override_font_id = Some(egui::FontId::proportional(13.0));
                        render_style_picker(&mut child, &mut mode);
                        assert!(child.min_rect().width() <= 190.1);
                    },
                );
                output.textures_delta.clear();
                output
            };
            render(vec![]);
            let output = render(vec![]);
            let pos = text_position(&output, "Surface");
            for pressed in [true, false] {
                render(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
            let menu = render(vec![]);
            let visible = |output: &egui::FullOutput, value: RenderMode| {
                output
                    .shapes
                    .iter()
                    .rev()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text.trim() == value.label() => {
                            Some(
                                shape.clip_rect.intersect(screen).contains_rect(
                                    Rect::from_min_size(text.pos, text.galley.size()),
                                ),
                            )
                        }
                        _ => None,
                    })
                    .unwrap_or(false)
            };
            let visible_count = RenderMode::ALL
                .iter()
                .filter(|&&value| visible(&menu, value))
                .count();
            if all_fit {
                assert_eq!(
                    visible_count,
                    RenderMode::ALL.len(),
                    "every style visible without scrolling at trigger y={trigger_y}"
                );
            } else {
                assert!(
                    visible_count < RenderMode::ALL.len(),
                    "small viewport legitimately needs scrolling"
                );
                let pointer = text_position(&menu, "Lines");
                render(vec![
                    egui::Event::PointerMoved(pointer),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0.0, -300.0),
                        phase: egui::TouchPhase::Move,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
                let mut scrolled = render(vec![]);
                for _ in 0..12 {
                    scrolled = render(vec![]);
                }
                assert!(
                    visible(&scrolled, RenderMode::Bars),
                    "last style remains reachable by scrolling"
                );
            }
        }
    }

    fn depth_at(triangle: [usize; 3], vertices: &[(Pos2, f32)], point: Pos2) -> Option<f32> {
        let [(a, da), (b, db), (c, dc)] = triangle.map(|i| vertices[i]);
        let denominator = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
        if denominator.abs() < 1.0e-8 {
            return None;
        }
        let u = ((b.y - c.y) * (point.x - c.x) + (c.x - b.x) * (point.y - c.y)) / denominator;
        let v = ((c.y - a.y) * (point.x - c.x) + (a.x - c.x) * (point.y - c.y)) / denominator;
        let w = 1.0 - u - v;
        (u.min(v).min(w) > 1.0e-5).then_some(u * da + v * db + w * dc)
    }

    fn depth_order_errors(faces: &[SurfaceFace], vertices: &[(Pos2, f32)]) -> usize {
        let bounds = Rect::from_points(&vertices.iter().map(|v| v.0).collect::<Vec<_>>());
        let triangles: Vec<_> = faces
            .iter()
            .flat_map(|face| face.triangles().map(|t| t.0))
            .collect();
        let mut errors = 0;
        for y in 0..39 {
            for x in 0..43 {
                let point = bounds.min
                    + bounds.size() * Vec2::new((x as f32 + 0.37) / 43.0, (y as f32 + 0.61) / 39.0);
                let mut nearest = f32::NEG_INFINITY;
                let mut painted = f32::NEG_INFINITY;
                for &triangle in &triangles {
                    if let Some(depth) = depth_at(triangle, vertices, point) {
                        nearest = nearest.max(depth);
                        painted = depth;
                    }
                }
                if nearest - painted > 0.0001 {
                    errors += 1;
                }
            }
        }
        errors
    }

    #[test]
    fn isometric_surface_painter_matches_nearest_depth_not_average_face_depth() {
        let detail = 5;
        let mut old_errors = 0;
        for length in [
            Vec2::splat(1.0),
            Vec2::new(0.25, 10.0),
            Vec2::new(10.0, 0.25),
        ] {
            for above in [true, false] {
                for corner in 0..4 {
                    let (yaw, elevation) = Waterfall::isometric_angles(corner, above);
                    let camera = Camera {
                        yaw,
                        elevation,
                        scale: 1.0,
                        center: Pos2::ZERO,
                    };
                    let mut vertices = Vec::new();
                    for floor in [false, true] {
                        for row in 0..detail {
                            for band in 0..BANDS {
                                let height = if floor {
                                    0.0
                                } else {
                                    ((row * 17 + (band / 8) * 13) % 11) as f32 * 0.2
                                };
                                vertices.push(camera.project([
                                    (-1.4 + band as f32 / (BANDS - 1) as f32 * 2.8) * length.x,
                                    height,
                                    (1.0 - row as f32 / (detail - 1) as f32 * 2.0) * length.y,
                                ]));
                            }
                        }
                    }
                    let view = Vec2::new(
                        -yaw.sin() * elevation.cos() * (BANDS - 1) as f32 / (2.8 * length.x),
                        yaw.cos() * elevation.cos() * (detail - 1) as f32 / (2.0 * length.y),
                    );
                    for walls in [false, true] {
                        for floor_above in [None, Some(above)] {
                            let faces = surface_faces(
                                BANDS,
                                &vec![true; detail],
                                view,
                                false,
                                walls,
                                floor_above,
                            );
                            assert_eq!(
                                depth_order_errors(&faces, &vertices),
                                0,
                                "corner {corner}, above {above}, length {length:?}, walls {walls}, floor {floor_above:?}"
                            );
                            if floor_above.is_none()
                                && length == Vec2::splat(1.0)
                                && above
                                && corner == 0
                                && !walls
                            {
                                let mut old = faces;
                                for face in &mut old {
                                    face.reverse_triangles = false;
                                }
                                old.sort_by(|a, b| {
                                    let depth = |face: &SurfaceFace| {
                                        face.indices.iter().map(|i| vertices[*i].1).sum::<f32>()
                                            / 4.0
                                    };
                                    depth(a).total_cmp(&depth(b))
                                });
                                old_errors = depth_order_errors(&old, &vertices);
                            }
                        }
                    }
                }
            }
        }
        assert!(
            old_errors > 0,
            "fixture must reproduce the former missing/overpainted terrain"
        );
    }

    #[test]
    fn base_floor_fills_only_valid_cells_without_requiring_walls() {
        let valid = [true, true, false, true, true];
        let floor_offset = valid.len() * BANDS;
        for above in [false, true] {
            let faces = surface_faces(
                BANDS,
                &valid,
                Vec2::new(1.0, -1.0),
                false,
                false,
                Some(above),
            );
            let bottoms: Vec<_> = faces
                .iter()
                .filter(|f| f.indices.iter().all(|i| *i >= floor_offset))
                .collect();
            assert_eq!(bottoms.len(), 2 * (BANDS - 1));
            assert_eq!(faces.len(), 2 * bottoms.len());
            for face in bottoms {
                assert_eq!(face.grid_edges, [false; 2]);
                assert!(
                    face.indices
                        .iter()
                        .all(|i| valid[(i - floor_offset) / BANDS])
                );
                assert_eq!(face.order[2], if above { 0 } else { 3 });
            }
        }
    }

    #[test]
    fn base_floor_checkbox_roundtrips_and_older_settings_remain_open() {
        use super::super::SettingsSection;
        let context = egui::Context::default();
        let now = Instant::now();
        let mut waterfall = populated_waterfall(now);
        let original_rows = waterfall.history.rows.len();
        let mut old = serde_json::to_value(waterfall.settings_snapshot()).unwrap();
        old.as_object_mut().unwrap().remove("surface_floor");
        let old: WaterfallSettings = serde_json::from_value(old).unwrap();
        assert!(!old.surface_floor);
        controls_frame(
            &mut waterfall,
            &context,
            SettingsSection::Appearance,
            vec![],
        );
        let output = controls_frame(
            &mut waterfall,
            &context,
            SettingsSection::Appearance,
            vec![],
        );
        click_control(
            &mut waterfall,
            &context,
            SettingsSection::Appearance,
            text_position(&output, "Base floor"),
        );
        assert!(waterfall.surface_floor);
        assert_eq!(waterfall.history.rows.len(), original_rows);
        let settings: WaterfallSettings =
            serde_json::from_slice(&serde_json::to_vec(&waterfall.settings_snapshot()).unwrap())
                .unwrap();
        let mut restored = Waterfall::default();
        restored.apply_settings(&settings);
        assert!(restored.surface_floor);
    }

    #[test]
    fn surface_order_retains_gaps_and_attaches_grid_edges_to_their_triangles() {
        let valid = [true, true, false, true, true];
        for view in [Vec2::new(1.0, 1.0), Vec2::new(-1.0, -1.0)] {
            let faces = surface_faces(BANDS, &valid, view, true, false, None);
            assert_eq!(faces.len(), 2 * (BANDS - 1));
            for face in faces {
                for (triangle, edge) in face.triangles() {
                    assert!(triangle.iter().all(|i| valid[i / BANDS]));
                    if let Some(edge) = edge {
                        assert!(edge.iter().all(|i| triangle.contains(i)));
                    }
                }
            }
        }
    }

    fn draw_frame(waterfall: &mut Waterfall, now: Instant) -> egui::FullOutput {
        let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            waterfall.draw(
                ui,
                Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)),
                &AnalysisFrame::default(),
                &AppTheme::default(),
                now,
                false,
            );
        });
        output.textures_delta.clear();
        output
    }

    fn populated_waterfall(now: Instant) -> Waterfall {
        let mut waterfall = Waterfall {
            detail: 24,
            grid: true,
            seconds: 0.1,
            ..Waterfall::default()
        };
        waterfall
            .history
            .rows
            .push_back(super::super::frequency::HistoryRow {
                time: now,
                sequence: 1,
                levels: [-45.0; BANDS],
                magnitudes: vec![].into(),
            });
        waterfall
    }

    fn controls_frame(
        waterfall: &mut Waterfall,
        context: &egui::Context,
        section: super::super::SettingsSection,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let mut width = 0.0;
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 1400.0))),
                events,
                ..Default::default()
            },
            |ui| {
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_min_size(Pos2::ZERO, Vec2::new(212.0, 1400.0))),
                );
                child.spacing_mut().item_spacing = Vec2::splat(6.0);
                child.spacing_mut().slider_width = 90.0;
                child.spacing_mut().button_padding = Vec2::new(7.0, 4.0);
                child.spacing_mut().interact_size.y = 24.0;
                for style in [egui::TextStyle::Body, egui::TextStyle::Button] {
                    child
                        .style_mut()
                        .text_styles
                        .insert(style, egui::FontId::proportional(13.0));
                }
                child.data_mut(|data| {
                    data.insert_temp(child.id().with("active-module-section"), section)
                });
                waterfall.controls(&mut child);
                width = child.min_rect().width();
            },
        );
        output.textures_delta.clear();
        assert!(
            width <= 212.1,
            "{section:?} settings overflow the sidebar: {width}"
        );
        output
    }

    fn text_position(output: &egui::FullOutput, label: &str) -> Pos2 {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text.trim() == label => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing label {label}"))
    }

    fn click_control(
        waterfall: &mut Waterfall,
        context: &egui::Context,
        section: super::super::SettingsSection,
        position: Pos2,
    ) -> egui::FullOutput {
        let mut output = None;
        for pressed in [true, false] {
            output = Some(controls_frame(
                waterfall,
                context,
                section,
                vec![
                    egui::Event::PointerMoved(position),
                    egui::Event::PointerButton {
                        pos: position,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            ));
        }
        output.unwrap()
    }

    #[test]
    fn appearance_dropdown_shows_only_mode_parameters_and_keeps_their_values() {
        use super::super::SettingsSection;
        let context = egui::Context::default();
        let mut waterfall = Waterfall {
            palette: Palette::Heatmap,
            line_width: 3.5,
            dot_size: 8.0,
            ..Waterfall::default()
        };
        let section = SettingsSection::Appearance;
        controls_frame(&mut waterfall, &context, section, vec![]);
        for target in [
            RenderMode::Dots,
            RenderMode::Stems,
            RenderMode::Bars,
            RenderMode::Lines,
            RenderMode::YLines,
            RenderMode::Wireframe,
            RenderMode::Surface,
        ] {
            let closed = controls_frame(&mut waterfall, &context, section, vec![]);
            assert!(!closed.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Length X")));
            let current = text_position(&closed, waterfall.mode.label());
            click_control(&mut waterfall, &context, section, current);
            let menu = controls_frame(&mut waterfall, &context, section, vec![]);
            // Entries are in the popup layer, after the closed selector's text.
            let target_pos = menu
                .shapes
                .iter()
                .rev()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text.trim() == target.label() => {
                        Some(text.pos + text.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap();
            click_control(&mut waterfall, &context, section, target_pos);
            assert_eq!(waterfall.mode, target);
            let selected = controls_frame(&mut waterfall, &context, section, vec![]);
            let labels: Vec<_> = selected
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(labels.contains(&"Dot size px"), target == RenderMode::Dots);
            assert_eq!(
                labels.contains(&"Base walls"),
                target == RenderMode::Surface
            );
            assert_eq!(
                labels.contains(&"Stem spacing"),
                target == RenderMode::Stems
            );
            assert_eq!(labels.contains(&"Bands/bar"), target == RenderMode::Bars);
            assert!(labels.contains(&"Contrast"));
        }
        assert_eq!(waterfall.line_width, 3.5);
        assert_eq!(waterfall.dot_size, 8.0);
        for section in [
            SettingsSection::Camera,
            SettingsSection::Geometry,
            SettingsSection::History,
            SettingsSection::Frequency,
            SettingsSection::Response,
        ] {
            controls_frame(&mut waterfall, &context, section, vec![]);
        }
    }

    #[test]
    fn camera_buttons_snap_explicitly_and_stop_auto_orbit() {
        use super::super::SettingsSection;
        let context = egui::Context::default();
        let mut waterfall = Waterfall {
            zoom: 2.0,
            pan: Vec2::new(0.1, 0.2),
            ..Waterfall::default()
        };
        let section = SettingsSection::Camera;
        controls_frame(&mut waterfall, &context, section, vec![]);
        for (name, axis, positive) in [
            ("Top", Axis::Z, true),
            ("Top", Axis::Z, true),
            ("Bottom", Axis::Z, false),
            ("Back", Axis::Y, true),
            ("Left", Axis::X, false),
        ] {
            waterfall.auto_orbit = true;
            let output = controls_frame(&mut waterfall, &context, section, vec![]);
            click_control(
                &mut waterfall,
                &context,
                section,
                text_position(&output, name),
            );
            assert_eq!((waterfall.yaw, waterfall.elevation), axis.angles(positive));
            assert!(!waterfall.auto_orbit);
            assert_eq!(waterfall.zoom, 2.0);
            assert_eq!(waterfall.pan, Vec2::new(0.1, 0.2));
        }
    }

    #[test]
    fn center_view_places_grid_midpoint_at_viewport_center() {
        use super::super::SettingsSection;
        let context = egui::Context::default();
        let mut waterfall = Waterfall {
            pan: Vec2::new(0.2, -0.3),
            yaw: 1.2,
            elevation: -0.4,
            zoom: 2.5,
            length_x: 2.0,
            length_y: 0.5,
            auto_orbit: true,
            ..Waterfall::default()
        };
        let section = SettingsSection::Camera;
        controls_frame(&mut waterfall, &context, section, vec![]);
        let output = controls_frame(&mut waterfall, &context, section, vec![]);
        click_control(
            &mut waterfall,
            &context,
            section,
            text_position(&output, "Center view"),
        );
        assert!(!waterfall.auto_orbit);
        assert_eq!(waterfall.pan, Vec2::ZERO);
        assert_eq!(
            (waterfall.yaw, waterfall.elevation, waterfall.zoom),
            (1.2, -0.4, 2.5)
        );
        assert_eq!((waterfall.length_x, waterfall.length_y), (2.0, 0.5));
        for size in [Vec2::new(1000.0, 500.0), Vec2::new(400.0, 700.0)] {
            let viewport = Rect::from_min_size(Pos2::new(80.0, 60.0), size);
            for angles in [
                (1.2, -0.4),
                (0.0, 0.0),
                (-0.35, 0.65),
                (0.0, std::f32::consts::FRAC_PI_2),
            ] {
                waterfall.snap_view(angles);
                let camera = waterfall.camera(viewport.shrink2(Vec2::new(44.0, 32.0)));
                let corners = [(-1.4, -1.0), (1.4, -1.0), (1.4, 1.0), (-1.4, 1.0)]
                    .map(|(x, z)| camera.project(waterfall.geometry_point([x, 0.0, z])).0);
                let bounds = Rect::from_points(&corners);
                assert!(bounds.center().distance(viewport.center()) < 0.001);
                assert_eq!(camera.project([0.0, 0.0, 0.0]).0, viewport.center());
            }
        }
    }

    #[test]
    fn guide_detail_roundtrips_and_changes_only_references() {
        let now = Instant::now();
        let mut waterfall = populated_waterfall(now);
        waterfall.grid = false; // Isolate reference grids from the surface overlay.
        let baseline = draw_frame(&mut waterfall, now);
        let lines = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .filter(|s| matches!(s.shape, egui::Shape::LineSegment { .. }))
                .count()
        };
        let mesh = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .find_map(|s| {
                    if let egui::Shape::Mesh(mesh) = &s.shape {
                        Some(mesh.clone())
                    } else {
                        None
                    }
                })
                .unwrap()
        };
        let original_audio = waterfall.history.data.settings.clone();
        waterfall.guide_detail.grid.x_divisions = 12;
        waterfall.guide_detail.grid.y_divisions = 6;
        waterfall.guide_detail.grid.subdivisions = 4;
        waterfall.guide_detail.grid.line_width = 1.5;
        waterfall.guide_detail.level_lines = true;
        let detailed = draw_frame(&mut waterfall, now);
        assert!(lines(&detailed) > lines(&baseline));
        assert_eq!(mesh(&baseline).vertices, mesh(&detailed).vertices);
        assert_eq!(waterfall.history.data.settings, original_audio);
        assert_eq!(waterfall.history_len(), 1);

        waterfall.guide_detail.grid.x_labels = false;
        waterfall.guide_detail.grid.y_labels = false;
        waterfall.guide_detail.level_labels = false;
        assert!(
            !draw_frame(&mut waterfall, now)
                .shapes
                .iter()
                .any(|s| matches!(s.shape, egui::Shape::Text(_)))
        );
        let saved = serde_json::to_value(waterfall.settings_snapshot()).unwrap();
        let mut restored = Waterfall::default();
        restored.apply_settings(&serde_json::from_value(saved.clone()).unwrap());
        assert_eq!(restored.guide_detail, waterfall.guide_detail);
        let mut old = saved;
        old.as_object_mut().unwrap().remove("guide_detail");
        let upgraded: WaterfallSettings = serde_json::from_value(old).unwrap();
        assert_eq!(upgraded.guide_detail, guides::Settings::default());
        waterfall.guides = false;
        assert_eq!(lines(&draw_frame(&mut waterfall, now)), 0);
    }

    #[test]
    fn note_labels_live_inside_viewport_guides() {
        let context = egui::Context::default();
        context.memory_mut(|m| m.set_everything_is_visible(true));
        let mut waterfall = Waterfall::default();
        waterfall.history.data.settings.note_labels = true;
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(440.0, 6000.0))),
                ..Default::default()
            },
            |ui| {
                ui.data_mut(|data| {
                    data.insert_temp(
                        ui.id().with("active-module-section"),
                        super::super::SettingsSection::Appearance,
                    )
                });
                waterfall.controls(ui);
            },
        );
        output.textures_delta.clear();
        assert!(
            text_position(&output, "Note labels").y > text_position(&output, "Viewport guides").y
        );
        assert!(text_position(&output, "A4 Hz").y > text_position(&output, "Note labels").y);
        assert!(
            !output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t)
            if t.galley.job.text == "Musical labels"))
        );
    }

    #[test]
    fn master_guides_switch_removes_every_reference_without_changing_history() {
        let now = Instant::now();
        let mut waterfall = populated_waterfall(now);
        waterfall.guides = false;
        let hidden = draw_frame(&mut waterfall, now);
        assert!(
            hidden
                .shapes
                .iter()
                .all(|shape| matches!(shape.shape, egui::Shape::Mesh(_) | egui::Shape::Noop))
        );
        let hidden_mesh = hidden
            .shapes
            .iter()
            .find_map(|shape| {
                if let egui::Shape::Mesh(mesh) = &shape.shape {
                    Some(mesh)
                } else {
                    None
                }
            })
            .unwrap();
        waterfall.guides = true;
        let shown = draw_frame(&mut waterfall, now);
        assert!(
            shown
                .shapes
                .iter()
                .any(|shape| matches!(shape.shape, egui::Shape::Text(_)))
        );
        let shown_mesh = shown
            .shapes
            .iter()
            .find_map(|shape| {
                if let egui::Shape::Mesh(mesh) = &shape.shape {
                    Some(mesh)
                } else {
                    None
                }
            })
            .unwrap();
        assert!(
            shown_mesh.vertices.len() > hidden_mesh.vertices.len(),
            "surface mesh overlay is also hidden"
        );
        waterfall.floor_grid = false;
        waterfall.axes = false;
        waterfall.show_gizmo = false;
        let individual = draw_frame(&mut waterfall, now);
        assert!(
            individual
                .shapes
                .iter()
                .all(|shape| matches!(shape.shape, egui::Shape::Mesh(_) | egui::Shape::Noop))
        );
        assert_eq!(waterfall.history.rows.len(), 1);
        assert_eq!(waterfall.history.rows[0].time, now);
    }

    #[test]
    fn styles_and_contrast_change_only_rendering_and_keep_finite_meshes() {
        let now = Instant::now();
        let mut waterfall = populated_waterfall(now);
        waterfall.guides = false;
        waterfall.palette = Palette::Heatmap;
        waterfall.history.rows[0].levels = [-67.5; BANDS];
        for mode in RenderMode::ALL {
            waterfall.mode = mode;
            let mesh_for = |waterfall: &mut Waterfall| {
                draw_frame(waterfall, now)
                    .shapes
                    .into_iter()
                    .find_map(|shape| {
                        if let egui::Shape::Mesh(mesh) = shape.shape {
                            Some(mesh)
                        } else {
                            None
                        }
                    })
                    .unwrap()
            };
            waterfall.contrast = 1.0;
            let original = mesh_for(&mut waterfall);
            waterfall.contrast = 3.0;
            let recolored = mesh_for(&mut waterfall);
            assert!(original.is_valid() && recolored.is_valid());
            assert_eq!(original.vertices.len(), recolored.vertices.len());
            assert!(
                original
                    .vertices
                    .iter()
                    .zip(&recolored.vertices)
                    .all(|(a, b)| a.pos == b.pos)
            );
            assert!(
                original
                    .vertices
                    .iter()
                    .zip(&recolored.vertices)
                    .any(|(a, b)| a.color != b.color)
            );
            for (yaw, elevation) in [
                Axis::Z.angles(true),
                Axis::Z.angles(false),
                Axis::X.angles(true),
                Waterfall::isometric_angles(0, true),
            ] {
                waterfall.snap_view((yaw, elevation));
                let mesh = mesh_for(&mut waterfall);
                assert!(
                    mesh.vertices
                        .iter()
                        .all(|v| v.pos.x.is_finite() && v.pos.y.is_finite())
                );
            }
            assert_eq!(waterfall.history.rows.len(), 1);
            assert_eq!(waterfall.history.rows[0].levels, [-67.5; BANDS]);
        }
    }

    #[test]
    fn mode_spacing_and_sizes_control_the_mesh_without_changing_history() {
        let now = Instant::now();
        let mut waterfall = populated_waterfall(now);
        let count = |waterfall: &mut Waterfall| {
            draw_frame(waterfall, now)
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::Shape::Mesh(mesh) = &shape.shape {
                        Some(mesh.vertices.len())
                    } else {
                        None
                    }
                })
                .sum::<usize>()
        };
        for mode in RenderMode::ALL {
            waterfall.mode = mode;
            let dense = count(&mut waterfall);
            match mode {
                RenderMode::Surface => waterfall.surface_walls = false,
                RenderMode::Lines => waterfall.line_spacing = 4,
                RenderMode::YLines => waterfall.y_line_spacing = 4,
                RenderMode::Wireframe => waterfall.wire_spacing = 4,
                RenderMode::Dots => waterfall.dot_spacing = 4,
                RenderMode::Stems => waterfall.stem_spacing = 8,
                RenderMode::Bars => {
                    waterfall.bar_bands = 12;
                    waterfall.bar_time_step = 8;
                }
            }
            assert!(count(&mut waterfall) < dense, "{mode:?}");
        }
        let mut mesh = egui::Mesh::default();
        mesh_dot(&mut mesh, Pos2::ZERO, egui::Color32::WHITE, 6.0);
        assert!((mesh.vertices[1].pos.distance(Pos2::ZERO) - 6.0).abs() < 0.001);
        assert_eq!(waterfall.history.rows.len(), 1);
    }

    #[test]
    fn isometric_views_have_equal_axis_lengths_and_snaps_preserve_framing() {
        let mut waterfall = Waterfall {
            zoom: 3.0,
            pan: Vec2::new(0.1, -0.2),
            auto_orbit: true,
            ..Waterfall::default()
        };
        let mut distinct = std::collections::HashSet::new();
        for above in [true, false] {
            for corner in 0..4 {
                let (yaw, elevation) = Waterfall::isometric_angles(corner, above);
                distinct.insert((yaw.to_bits(), elevation.to_bits()));
                let lengths = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|axis| {
                    camera_gizmo::project_direction(yaw, elevation, axis)
                        .0
                        .length()
                });
                assert!((lengths[0] - lengths[1]).abs() < 1.0e-5);
                assert!((lengths[1] - lengths[2]).abs() < 1.0e-5);
                waterfall.snap_view((yaw, elevation));
                assert!(!waterfall.auto_orbit);
                assert_eq!(waterfall.zoom, 3.0);
                assert_eq!(waterfall.pan, Vec2::new(0.1, -0.2));
            }
        }
        assert_eq!(distinct.len(), 8);
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            for sign in [true, false] {
                let angles = axis.angles(sign);
                waterfall.snap_view(angles);
                waterfall.snap_view(angles);
                assert_eq!(
                    (waterfall.yaw, waterfall.elevation),
                    angles,
                    "named presets never toggle to their opposite"
                );
            }
        }
    }

    #[test]
    fn auto_orbit_is_time_based_reversible_and_stops_for_manual_camera_actions() {
        use std::time::Duration;
        let now = Instant::now();
        for fps in [15, 30, 60, 120] {
            let mut waterfall = Waterfall {
                auto_orbit: true,
                orbit_speed: 12.0,
                ..Waterfall::default()
            };
            let initial = waterfall.yaw;
            let elevation = waterfall.elevation;
            waterfall.advance_camera(now);
            for step in 1..=fps {
                waterfall.advance_camera(now + Duration::from_secs_f64(step as f64 / fps as f64));
            }
            assert!((waterfall.camera_angles().0 - initial - 12.0_f32.to_radians()).abs() < 0.0001);
            assert_eq!(
                waterfall.yaw, initial,
                "animation does not edit the saved starting view"
            );
            assert_eq!(waterfall.elevation, elevation);
            waterfall.orbit_reverse = true;
            waterfall.advance_camera(now + Duration::from_millis(1100));
            assert!((waterfall.camera_angles().0 - initial - 10.8_f32.to_radians()).abs() < 0.0001);
            let before_gap = waterfall.camera_angles().0;
            waterfall.advance_camera(now + Duration::from_secs(60));
            assert!(
                (waterfall.camera_angles().0 - before_gap).abs() < 0.022,
                "no jump after hidden pane or suspend"
            );
            waterfall.orbit(Vec2::new(1.0, 1.0));
            assert!(!waterfall.auto_orbit);
            waterfall.auto_orbit = true;
            waterfall.zoom_by_scroll(1.0);
            assert!(!waterfall.auto_orbit);
            waterfall.auto_orbit = true;
            waterfall.reset_camera();
            assert!(!waterfall.auto_orbit);
            assert_eq!(waterfall.seconds, DEFAULT_HISTORY_SECONDS);
        }
    }

    #[test]
    fn camera_animation_invalidates_geometry_but_never_edits_saved_settings_or_history() {
        let now = Instant::now();
        let mut waterfall = populated_waterfall(now);
        waterfall.auto_orbit = true;
        waterfall.motion.axis = motion::Axis::Time;
        waterfall.motion.wobble = true;
        let saved = waterfall.settings_snapshot();
        let history = waterfall.history_len();
        let plot = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let theme = AppTheme::default();
        waterfall.advance_camera(now);
        let first = waterfall.cached_mesh(&waterfall.camera(plot), plot, now, &theme);
        let later = now + Duration::from_millis(80);
        waterfall.advance_camera(later);
        let next = waterfall.cached_mesh(&waterfall.camera(plot), plot, now, &theme);
        assert!(!std::sync::Arc::ptr_eq(&first, &next));
        assert!(
            first
                .vertices
                .iter()
                .zip(&next.vertices)
                .any(|(a, b)| a.pos != b.pos)
        );
        assert_eq!(
            saved,
            waterfall.settings_snapshot(),
            "runtime camera motion is not a creative edit"
        );
        assert_eq!(history, waterfall.history_len());
        let visible = waterfall.camera_angles();
        waterfall.stop_camera_motion();
        assert_eq!(
            waterfall.camera_angles(),
            visible,
            "stopping holds the visible pose"
        );
        waterfall.auto_orbit = true;
        waterfall.advance_camera(later + Duration::from_secs(1));
        assert!(wrap_angle(waterfall.camera_angles().0 - visible.0).abs() < 1.0e-5);
        assert!(wrap_angle(waterfall.camera_angles().1 - visible.1).abs() < 1.0e-5);
    }

    #[test]
    fn auto_pan_updates_cached_projection_without_editing_the_saved_view() {
        let mut waterfall = Waterfall {
            auto_orbit: true,
            orbit_speed: 0.0,
            motion: motion::Settings {
                pan: true,
                pan_horizontal: 0.2,
                pan_hz: 0.25,
                ..Default::default()
            },
            ..Default::default()
        };
        let now = Instant::now();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0));
        let theme = AppTheme::default();
        let saved = waterfall.settings_snapshot();
        waterfall.advance_camera(now);
        let initial = waterfall.camera(rect);
        let first = waterfall.cached_mesh(&initial, rect, now, &theme);
        for step in 1..=120 {
            waterfall.advance_camera(now + Duration::from_secs_f64(step as f64 / 120.0));
        }
        let moved = waterfall.camera(rect);
        assert!((moved.center.x - initial.center.x - 120.0).abs() < 0.01);
        let next = waterfall.cached_mesh(&moved, rect, now, &theme);
        assert!(!std::sync::Arc::ptr_eq(&first, &next));
        assert_eq!(waterfall.settings_snapshot(), saved);
        waterfall.stop_camera_motion();
        assert!((waterfall.camera(rect).center - moved.center).length() < 0.001);
    }

    #[test]
    fn waterfall_orbit_and_wobble_are_independent_in_controls_and_rendering() {
        use super::super::SettingsSection;
        let ctx = egui::Context::default();
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            ctx.style_mut_of(theme, |s| s.animation_time = 0.0);
        }
        let mut waterfall = Waterfall::default();
        let section = SettingsSection::Camera;
        controls_frame(&mut waterfall, &ctx, section, vec![]);
        for (label, orbit, wobble) in [
            ("Enable auto-rotation", true, false),
            ("Enable wobble", true, true),
            ("Enable auto-rotation", false, true),
            ("Enable wobble", false, false),
        ] {
            let out = controls_frame(&mut waterfall, &ctx, section, vec![]);
            click_control(&mut waterfall, &ctx, section, text_position(&out, label));
            assert_eq!(waterfall.auto_orbit, orbit);
            assert_eq!(waterfall.motion.wobble, wobble);
        }
        for (orbit, wobble) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut waterfall = Waterfall {
                auto_orbit: orbit,
                ..Default::default()
            };
            waterfall.motion.wobble = wobble;
            let saved = waterfall.settings_snapshot();
            let base = waterfall.camera_angles();
            let now = Instant::now();
            for step in 0..=60 {
                waterfall.advance_camera(now + Duration::from_secs_f64(step as f64 / 60.0));
            }
            let shown = waterfall.camera_angles();
            assert_eq!(waterfall.settings_snapshot(), saved);
            if wobble {
                assert!((shown.1 - base.1).abs() > 0.01);
            } else {
                assert!((shown.1 - base.1).abs() < 1e-5);
            }
            if !orbit && !wobble {
                assert_eq!(shown, base);
            }
            waterfall.snap_view((0.2, 0.4));
            assert!(!waterfall.auto_orbit && !waterfall.motion.wobble && !waterfall.motion.pan);
            waterfall.advance_camera(now + Duration::from_secs(2));
            assert_eq!(waterfall.camera_angles(), (0.2, 0.4));
        }
    }

    #[test]
    fn camera_motion_presets_roundtrip_and_legacy_orbits_keep_their_original_behavior() {
        let source = Waterfall {
            auto_orbit: true,
            orbit_speed: 42.0,
            orbit_reverse: true,
            motion: motion::Settings {
                axis: motion::Axis::Custom,
                custom_x: 1.0,
                custom_y: 0.7,
                path: motion::Path::Swing,
                swing_degrees: 65.0,
                wobble: true,
                wobble_horizontal: 12.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let settings = source.settings_snapshot();
        let mut encoded = serde_json::to_value(&settings).unwrap();
        let restored: WaterfallSettings = serde_json::from_value(encoded.clone()).unwrap();
        assert_eq!(settings, restored);
        encoded.as_object_mut().unwrap().remove("motion");
        let legacy: WaterfallSettings = serde_json::from_value(encoded).unwrap();
        assert_eq!(legacy.motion, motion::Settings::default());
        assert!(legacy.auto_orbit && legacy.orbit_reverse);
        assert_eq!(legacy.orbit_speed, 42.0);
    }

    #[test]
    fn dots_are_separate_discs_and_skip_missing_history() {
        use super::super::frequency::HistoryRow;
        let now = Instant::now();
        let mut waterfall = Waterfall {
            mode: RenderMode::Dots,
            detail: 24,
            seconds: 1.0,
            ..Waterfall::default()
        };
        waterfall.history.rows.push_back(HistoryRow {
            time: now,
            sequence: 1,
            levels: [-45.0; BANDS],
            magnitudes: Vec::new().into(),
        });
        let context = egui::Context::default();
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            waterfall.draw(
                ui,
                Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)),
                &AnalysisFrame::default(),
                &AppTheme::default(),
                now,
                false,
            );
        });
        output.textures_delta.clear();
        let mesh = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Mesh(mesh) => Some(mesh),
                _ => None,
            })
            .expect("dots mesh");
        // Only three slices lie within the 120 ms freshness limit.
        assert_eq!(mesh.vertices.len(), 3 * BANDS * 9);
        assert_eq!(mesh.indices.len(), 3 * BANDS * 24);
        for triangle in mesh.indices.as_chunks::<3>().0 {
            assert_eq!(triangle[0] / 9, triangle[1] / 9);
            assert_eq!(triangle[0] / 9, triangle[2] / 9);
        }
        for dot in mesh.vertices.as_chunks::<9>().0 {
            assert!(
                dot.iter()
                    .all(|vertex| vertex.pos.distance(dot[0].pos) <= 1.601)
            );
        }
    }

    #[test]
    fn changing_history_duration_preserves_audio_and_camera() {
        use super::super::frequency::HistoryRow;
        let mut waterfall = Waterfall {
            zoom: 5.0,
            pan: Vec2::new(0.2, -0.1),
            ..Waterfall::default()
        };
        let now = Instant::now();
        waterfall.history.rows.push_back(HistoryRow {
            time: now,
            sequence: 42,
            levels: [-45.0; BANDS],
            magnitudes: vec![0.1].into(),
        });
        for seconds in [
            MIN_HISTORY_SECONDS,
            DEFAULT_HISTORY_SECONDS,
            MAX_HISTORY_SECONDS,
        ] {
            waterfall.seconds = seconds;
            let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
                waterfall.draw(
                    ui,
                    Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)),
                    &AnalysisFrame::default(),
                    &AppTheme::default(),
                    now,
                    false,
                );
            });
            output.textures_delta.clear();
            assert_eq!(waterfall.seconds, seconds);
            assert_eq!(waterfall.history.rows.len(), 1);
            assert_eq!(waterfall.history.rows[0].time, now);
            assert_eq!(&*waterfall.history.rows[0].magnitudes, &[0.1]);
            assert_eq!(waterfall.zoom, 5.0);
            assert_eq!(waterfall.pan, Vec2::new(0.2, -0.1));
        }
    }

    #[test]
    fn y_lines_only_connect_time_samples_and_leave_stale_history_blank() {
        use super::super::frequency::HistoryRow;
        let now = Instant::now();
        let mut waterfall = Waterfall {
            mode: RenderMode::YLines,
            detail: 24,
            yaw: 0.0,
            height: 0.0,
            ..Waterfall::default()
        };
        waterfall.history.rows.push_back(HistoryRow {
            time: now,
            sequence: 1,
            levels: [-45.0; BANDS],
            magnitudes: Vec::new().into(),
        });
        let context = egui::Context::default();
        for (seconds, connections) in [(0.1, 23), (1.0, 2)] {
            waterfall.seconds = seconds;
            let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                waterfall.draw(
                    ui,
                    Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)),
                    &AnalysisFrame::default(),
                    &AppTheme::default(),
                    now,
                    false,
                );
            });
            output.textures_delta.clear();
            let mesh = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Mesh(mesh) => Some(mesh),
                    _ => None,
                })
                .expect("waterfall mesh");
            assert_eq!(mesh.vertices.len(), connections * BANDS * 4);
            for segment in mesh.vertices.as_chunks::<4>().0 {
                let a = (segment[0].pos.to_vec2() + segment[3].pos.to_vec2()) * 0.5;
                let b = (segment[1].pos.to_vec2() + segment[2].pos.to_vec2()) * 0.5;
                assert!((a.x - b.x).abs() < 0.001, "no cross-frequency connection");
                assert!((a.y - b.y).abs() > 0.01, "trace advances along time");
            }
        }
    }

    #[test]
    fn scroll_zoom_reaches_extended_limit_without_changing_pan_or_geometry() {
        let mut waterfall = Waterfall {
            pan: Vec2::new(0.2, -0.1),
            ..Waterfall::default()
        };
        waterfall.zoom_by_scroll(500.0);
        assert!(waterfall.zoom > 2.0);
        waterfall.zoom_by_scroll(10_000.0);
        assert_eq!(waterfall.zoom, MAX_ZOOM);
        assert_eq!(waterfall.pan, Vec2::new(0.2, -0.1));
        assert_eq!(
            (waterfall.length_x, waterfall.length_y, waterfall.seconds),
            (1.0, 1.0, 2.0)
        );
        waterfall.zoom_by_scroll(-10_000.0);
        assert_eq!(waterfall.zoom, MIN_ZOOM);
        waterfall.reset_camera();
        assert_eq!(waterfall.zoom, 1.0);
    }

    #[test]
    fn geometry_lengths_scale_frequency_and_time_independently() {
        let mut waterfall = Waterfall::default();
        let point = [1.0, 0.5, -1.0];
        let settings = waterfall.history.data.settings.clone();
        assert_eq!(waterfall.geometry_point(point), point);
        waterfall.length_x = 2.0;
        assert_eq!(waterfall.geometry_point(point), [2.0, 0.5, -1.0]);
        waterfall.length_y = 0.25;
        assert_eq!(waterfall.geometry_point(point), [2.0, 0.5, -0.25]);
        waterfall.reset_camera();
        assert_eq!(waterfall.geometry_point(point), [2.0, 0.5, -0.25]);
        assert_eq!(waterfall.seconds, 2.0);
        assert_eq!(waterfall.history.data.settings, settings);
    }

    #[test]
    fn viewport_gizmo_snaps_and_drags_without_panning_or_double_orbiting() {
        let context = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let gizmo =
            Rect::from_min_size(rect.right_top() + Vec2::new(-88.0, 6.0), Vec2::splat(80.0));
        let mut waterfall = Waterfall {
            pan: Vec2::new(0.2, -0.1),
            zoom: 1.5,
            show_gizmo: true,
            ..Waterfall::default()
        };
        let render = |waterfall: &mut Waterfall, events| {
            let mut output = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(rect),
                    events,
                    ..Default::default()
                },
                |ui| {
                    waterfall.draw(
                        ui,
                        rect,
                        &AnalysisFrame::default(),
                        &AppTheme::default(),
                        Instant::now(),
                        false,
                    );
                },
            );
            output.textures_delta.clear();
        };
        render(&mut waterfall, vec![]);
        let axis = gizmo.center()
            + camera_gizmo::project_direction(waterfall.yaw, waterfall.elevation, [1.0, 0.0, 0.0])
                .0
                * gizmo.width()
                * 0.31;
        for pressed in [true, false] {
            render(
                &mut waterfall,
                vec![
                    egui::Event::PointerMoved(axis),
                    egui::Event::PointerButton {
                        pos: axis,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert!((waterfall.yaw + std::f32::consts::FRAC_PI_2).abs() < 1.0e-5);
        assert_eq!(waterfall.elevation, 0.0);
        assert_eq!(waterfall.pan, Vec2::new(0.2, -0.1));
        assert_eq!(waterfall.zoom, 1.5);
        let before = (waterfall.yaw, waterfall.elevation);
        let start = gizmo.center();
        let delta = Vec2::new(12.0, 18.0);
        render(
            &mut waterfall,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        render(
            &mut waterfall,
            vec![egui::Event::PointerMoved(start + delta)],
        );
        assert!((waterfall.yaw - wrap_angle(before.0 + delta.x * 0.008)).abs() < 1.0e-5);
        assert!((waterfall.elevation - wrap_angle(before.1 + delta.y * 0.006)).abs() < 1.0e-5);
        assert_eq!(waterfall.pan, Vec2::new(0.2, -0.1));
    }

    #[test]
    fn pointer_gestures_pan_without_rotating_and_plain_left_drag_still_orbits() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let plot = rect.shrink2(Vec2::new(44.0, 32.0));
        for (button, shift, should_pan) in [
            (egui::PointerButton::Secondary, false, true),
            (egui::PointerButton::Middle, false, true),
            (egui::PointerButton::Primary, true, true),
            (egui::PointerButton::Primary, false, false),
        ] {
            let context = egui::Context::default();
            let mut waterfall = Waterfall::default();
            let initial_angles = (waterfall.yaw, waterfall.elevation);
            let initial_center = waterfall.camera(plot).center;
            let modifiers = egui::Modifiers {
                shift,
                ..Default::default()
            };
            let start = rect.center();
            let movement = Vec2::new(30.0, -20.0);
            for events in [
                vec![egui::Event::ModifiersChanged(modifiers)],
                vec![
                    egui::Event::PointerMoved(start),
                    egui::Event::PointerButton {
                        pos: start,
                        button,
                        pressed: true,
                        modifiers,
                    },
                ],
                vec![egui::Event::PointerMoved(start + movement)],
            ] {
                let mut output = context.run_ui(
                    egui::RawInput {
                        screen_rect: Some(rect),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        waterfall.draw(
                            ui,
                            rect,
                            &AnalysisFrame::default(),
                            &AppTheme::default(),
                            Instant::now(),
                            false,
                        )
                    },
                );
                output.textures_delta.clear();
            }
            if should_pan {
                assert_eq!((waterfall.yaw, waterfall.elevation), initial_angles);
                assert!(
                    (waterfall.camera(plot).center - initial_center - movement).length() < 0.01
                );
                waterfall.zoom = 2.0;
                waterfall.orbit(Vec2::new(100.0, 200.0));
                assert!(
                    (waterfall.camera(plot).center - initial_center - movement).length() < 0.01
                );
            } else {
                assert_eq!(waterfall.pan, Vec2::ZERO);
                assert_ne!((waterfall.yaw, waterfall.elevation), initial_angles);
            }
            waterfall.reset_camera();
            assert_eq!(waterfall.pan, Vec2::ZERO);
            assert_eq!(waterfall.zoom, 1.0);
            assert_eq!((waterfall.yaw, waterfall.elevation), initial_angles);
        }
    }

    #[test]
    fn camera_rotation_changes_depth_and_keeps_projection_finite() {
        let mut camera = Camera {
            yaw: 0.0,
            elevation: 0.65,
            scale: 100.0,
            center: Pos2::ZERO,
        };
        let (_, front) = camera.project([0.0, 0.0, 1.0]);
        camera.yaw = std::f32::consts::PI;
        let (position, back) = camera.project([0.0, 0.0, 1.0]);
        assert!(front > 0.0 && back < 0.0);
        assert!(position.x.is_finite() && position.y.is_finite());
    }

    #[test]
    fn full_height_range_fits_above_a_fixed_floor() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 500.0));
        for yaw in [-3.0, -1.5, 0.0, 1.5, 3.0] {
            for elevation in [0.15, 0.65, 1.45] {
                let camera = Camera::fit(rect, yaw, elevation, 1.0, Vec2::splat(1.0));
                for x in [-1.4, 0.0, 1.4] {
                    for z in [-1.0, 0.0, 1.0] {
                        let floor = camera.project([x, 0.0, z]).0;
                        for height in [0.0, 0.85, MAX_HEIGHT] {
                            let top = camera.project([x, height, z]).0;
                            assert!(rect.expand(0.01).contains(top));
                            assert!((top.x - floor.x).abs() < 0.01);
                            assert!(top.y <= floor.y + 0.01);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn dragging_orbits_through_poles_and_wraps_full_turns() {
        let mut waterfall = Waterfall::default();
        let initial = (waterfall.yaw, waterfall.elevation);
        waterfall.orbit(Vec2::new(0.0, 250.0));
        assert!(waterfall.elevation > std::f32::consts::FRAC_PI_2);
        waterfall.orbit(Vec2::new(0.0, -500.0));
        assert!(waterfall.elevation < 0.0);
        waterfall.reset_camera();
        waterfall.orbit(Vec2::new(
            std::f32::consts::TAU / 0.008,
            std::f32::consts::TAU / 0.006,
        ));
        assert!((waterfall.yaw - initial.0).abs() < 1.0e-5);
        assert!((waterfall.elevation - initial.1).abs() < 1.0e-5);
    }

    #[test]
    fn orbit_keeps_scale_and_center_stable_and_fits_all_orientations() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 500.0));
        for length_x in [MIN_LENGTH, 1.0, 3.0, MAX_LENGTH] {
            for length_y in [MIN_LENGTH, 1.0, 3.0, MAX_LENGTH] {
                let length = Vec2::new(length_x, length_y);
                let reference = Camera::fit(rect, 0.0, 0.0, 1.0, length);
                for yaw_step in -8..=8 {
                    for elevation_step in -8..=8 {
                        let camera = Camera::fit(
                            rect,
                            yaw_step as f32 * std::f32::consts::PI / 8.0,
                            elevation_step as f32 * std::f32::consts::PI / 8.0,
                            1.0,
                            length,
                        );
                        assert_eq!(camera.scale, reference.scale);
                        assert_eq!(camera.project([0.0, 0.0, 0.0]).0, rect.center());
                        for x in [-1.4 * length.x, 1.4 * length.x] {
                            for z in [-length.y, length.y] {
                                for y in [0.0, MAX_HEIGHT] {
                                    let position = camera.project([x, y, z]).0;
                                    assert!(rect.expand(0.01).contains(position));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn full_history_renders_bounded_finite_mesh_at_multiple_angles_and_sizes() {
        use super::super::frequency::HistoryRow;
        use std::time::Duration;

        let mut waterfall = Waterfall {
            detail: 128,
            grid: true,
            palette: Palette::Heatmap,
            show_gizmo: true,
            ..Waterfall::default()
        };
        let start = Instant::now();
        for row in 0..=240 {
            let mut levels = [-120.0; BANDS];
            for (band, level) in levels.iter_mut().enumerate() {
                *level = -45.0 + (band as f32 * 0.2 + row as f32 * 0.1).sin() * 30.0;
            }
            waterfall.history.rows.push_back(HistoryRow {
                time: start + Duration::from_secs_f32(row as f32 / 30.0),
                levels,
                magnitudes: Vec::new().into(),
                sequence: row + 1,
            });
        }
        let now = start + Duration::from_secs(8);
        let retained: Vec<_> = waterfall
            .history
            .rows
            .iter()
            .map(|row| (row.time, row.sequence, row.levels))
            .collect();
        let context = egui::Context::default();
        let theme = AppTheme::default();
        let started = Instant::now();
        for (size, mode, seconds, floor_grid, length) in [
            (
                Vec2::new(180.0, 200.0),
                RenderMode::Surface,
                2.0,
                true,
                MIN_LENGTH,
            ),
            (
                Vec2::new(1100.0, 500.0),
                RenderMode::Surface,
                0.1,
                false,
                MAX_LENGTH,
            ),
            (
                Vec2::new(180.0, 200.0),
                RenderMode::Lines,
                0.1,
                true,
                MIN_LENGTH,
            ),
            (
                Vec2::new(1100.0, 500.0),
                RenderMode::Lines,
                2.0,
                false,
                MAX_LENGTH,
            ),
            (
                Vec2::new(180.0, 200.0),
                RenderMode::YLines,
                0.1,
                true,
                MIN_LENGTH,
            ),
            (
                Vec2::new(180.0, 200.0),
                RenderMode::Dots,
                0.1,
                true,
                MIN_LENGTH,
            ),
            (
                Vec2::new(1100.0, 500.0),
                RenderMode::Dots,
                2.0,
                false,
                MAX_LENGTH,
            ),
            (
                Vec2::new(1100.0, 500.0),
                RenderMode::YLines,
                2.0,
                false,
                MAX_LENGTH,
            ),
            (
                Vec2::new(180.0, 200.0),
                RenderMode::Wireframe,
                0.1,
                true,
                MIN_LENGTH,
            ),
            (
                Vec2::new(1100.0, 500.0),
                RenderMode::Wireframe,
                2.0,
                false,
                MAX_LENGTH,
            ),
        ] {
            waterfall.mode = mode;
            waterfall.seconds = seconds;
            waterfall.floor_grid = floor_grid;
            waterfall.length_y = length;
            waterfall.length_x = MIN_LENGTH + MAX_LENGTH - length;
            // Include close-ups beyond the former 2× limit in each render mode.
            waterfall.zoom = if floor_grid { 1.0 } else { MAX_ZOOM };
            for yaw in [-3.0, -1.5, 0.0, 1.5, 3.0] {
                waterfall.yaw = yaw;
                waterfall.elevation = yaw;
                let rect = Rect::from_min_size(Pos2::ZERO, size);
                let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                    waterfall.draw(ui, rect, &AnalysisFrame::default(), &theme, now, false);
                });
                // This headless geometry check intentionally does not upload textures.
                output.textures_delta.clear();
                let meshes: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| {
                        if let egui::Shape::Mesh(mesh) = &shape.shape {
                            Some(mesh)
                        } else {
                            None
                        }
                    })
                    .collect();
                assert_eq!(meshes.len(), 1);
                let floor_and_axes = output
                    .shapes
                    .iter()
                    .filter(|shape| matches!(shape.shape, egui::Shape::LineSegment { .. }))
                    .count();
                assert_eq!(floor_and_axes, if floor_grid { 27 } else { 9 });
                let mesh = meshes[0];
                // Indexed surfaces now reuse vertices across triangles.
                assert!(mesh.indices.len() > 40_000 && mesh.vertices.len() < 120_000);
                if mode == RenderMode::Surface {
                    assert!(mesh.indices.len() > 140_000 && mesh.vertices.len() < 75_000);
                }
                assert!(mesh.is_valid());
                assert!(
                    mesh.vertices
                        .iter()
                        .all(|vertex| vertex.pos.x.is_finite() && vertex.pos.y.is_finite())
                );
                assert!(waterfall.history.rows.len() <= 901);
                assert_eq!(
                    waterfall
                        .history
                        .rows
                        .iter()
                        .map(|row| (row.time, row.sequence, row.levels))
                        .collect::<Vec<_>>(),
                    retained
                );
                assert_eq!(waterfall.seconds, seconds);
            }
        }
        eprintln!(
            "50 maximum-detail waterfall frames: {:?}",
            started.elapsed()
        );
    }
}

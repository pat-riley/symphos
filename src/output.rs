//! Audience output and editor monitors share one scene render.
//! No CPU readback, copied simulation, encoder, or persistent window-on-start state.
use crate::{analysis::AnalysisFrame, modules::ModulePane, theme::AppTheme};
use eframe::egui_wgpu;
use egui::{Color32, Pos2, Rect, Vec2};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

pub const VIEWPORT: &str = "symphos-audience-output";
const SIZES: [[u32; 2]; 8] = [
    [1280, 720],
    [1920, 1080],
    [2560, 1440],
    [3840, 2160],
    [1080, 1920],
    [1080, 1080],
    [2160, 3840],
    [2048, 2048],
];

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub resolution: Option<[u32; 2]>,
    pub fps: Option<u32>,
    pub full_resolution_shaders: bool,
    pub fade_seconds: f32,
}

#[derive(Default)]
pub struct Window {
    pub settings_open: bool,
    pub follow: bool,
    pub fade_seconds: f32,
    pub previewing: bool,
    pub preview_size: [u32; 2],
    pub preview_fps: u32,
    pub(crate) full_resolution_shaders: bool,
    preview_pixels: f32,
    measured_fps: f32,
    last_frame: Option<Instant>,
    last_ui_frame: Option<u64>,
    recording_metrics: Option<([u32; 2], u32, f32, u64)>,
    in_flight: Arc<AtomicUsize>,
    skipped: u64,
    format: Option<([u32; 2], u32)>,
    open: bool,
    target: Option<String>,
    state: Option<egui_wgpu::RenderState>,
    render: Option<crate::recording::render::Output>,
    image: Option<(egui::TextureId, [u32; 2])>,
    resolution: Option<usize>,
    fps_index: Option<usize>,
    fullscreen: bool,
    next: Option<Instant>,
    started: Option<Instant>,
    notice: Option<String>,
}
impl Window {
    pub fn preferences(&self) -> Preferences {
        Preferences {
            resolution: self.resolution.map(|index| SIZES[index]),
            fps: self.fps_index.map(|index| [30, 60, 120][index]),
            full_resolution_shaders: self.full_resolution_shaders,
            fade_seconds: self.fade_seconds,
        }
    }
    pub fn apply_preferences(&mut self, prefs: Preferences) {
        self.resolution = prefs
            .resolution
            .and_then(|size| SIZES.iter().position(|candidate| *candidate == size));
        self.fps_index = prefs
            .fps
            .and_then(|fps| [30, 60, 120].iter().position(|value| *value == fps));
        self.full_resolution_shaders = prefs.full_resolution_shaders;
        self.fade_seconds = prefs.fade_seconds.clamp(0., 2.);
    }
    pub(crate) fn new_preview(&self) -> Self {
        Self {
            previewing: true,
            full_resolution_shaders: self.full_resolution_shaders,
            ..Self::new(self.state.clone())
        }
    }

    pub fn new(state: Option<egui_wgpu::RenderState>) -> Self {
        Self {
            state,
            follow: true,
            preview_fps: 60,
            ..Default::default()
        }
    }
    pub fn canvas(&self) -> [u32; 2] {
        if let Some(index) = self.resolution {
            SIZES[index]
        } else if self.preview_size[0] > 0 && self.preview_size[1] > 0 {
            self.preview_size
        } else {
            SIZES[1]
        }
    }
    pub fn target_fps(&self) -> u32 {
        if self.open || self.previewing {
            self.fps_index.map_or(0, |index| [30, 60, 120][index])
        } else {
            0
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn close(&mut self) {
        self.open = false;
        self.fullscreen = false;
        self.image = None;
        self.last_ui_frame = None;
        self.recording_metrics = None;
        // Retire the texture next root frame, after this frame's editor paint.
        self.next = None;
    }
    pub fn toggle(&mut self, pane: &ModulePane) {
        if self.open {
            self.close();
        } else {
            if self.target.is_none() || (self.follow && !self.previewing) {
                self.target = Some(pane.instance_id().to_owned());
            }
            self.open = self.state.is_some();
            if !self.open {
                self.notice = Some("GPU output is unavailable.".into());
                self.settings_open = true;
            }
        }
    }
    pub fn select_default(&mut self, selected: Option<&ModulePane>) {
        if self.target.is_none() {
            self.target = selected.map(|p| p.instance_id().into());
        }
    }
    pub(crate) fn transition_pane(&mut self, id: &str, seconds: f32) {
        if let Some(render) = &mut self.render {
            render.transition_pane(id, seconds);
            self.next = None;
        }
    }
    pub fn transition(&mut self, seconds: f32) {
        if !self.follow {
            self.close();
            self.target = None;
            return;
        }
        self.target = None;
        self.next = None;
        if let Some(render) = &mut self.render {
            render.transition(seconds);
        }
    }
    pub fn routing(
        &mut self,
        ui: &mut egui::Ui,
        panes: &[ModulePane],
        ids: &[usize],
        selected: usize,
        locked: bool,
    ) {
        let before = (self.follow, self.target.clone());
        ui.add_enabled_ui(!locked, |ui| {
            ui.checkbox(&mut self.follow, "Follow active scene").on_hover_text(
                "Use each scene’s Layers mix or featured visualizer. Turn off to pin a single pane until you leave this scene.",
            );
            let width = (ui.available_width() - 98.).clamp(92., 220.);
            egui::Grid::new("output-routes")
                .num_columns(2)
                .min_col_width(66.)
                .spacing([12.,5.])
                .show(ui, |ui| {
                    if self.follow {
                        let label = |seconds:f32| if seconds==0. { "Cut".into() } else { format!("Fade · {seconds} s") };
                        ui.label("Transition");
                        crate::dropdown::ComboBox::from_id_salt("scene-transition")
                            .selected_text(label(self.fade_seconds))
                            .width(width)
                            .show_ui(ui, |ui| {
                                for t in [0.,0.25,0.5,1.,2.] {
                                    ui.selectable_value(&mut self.fade_seconds,t,label(t));
                                }
                            });
                    } else {
                        self.select_default(ids.contains(&selected).then(|| &panes[selected]));
                        let label = |i:usize|format!("{} · {}",i+1,panes[i].display_name());
                        let current = self.current_source(panes,ids).map(label)
                            .unwrap_or_else(||"Choose source".to_owned());
                        ui.label("Source");
                        crate::dropdown::ComboBox::from_id_salt("output-source")
                            .selected_text(current)
                            .width(width)
                            .show_ui(ui, |ui| {
                                for &i in ids {
                                    ui.selectable_value(&mut self.target, Some(panes[i].instance_id().to_owned()),label(i));
                                }
                            });
                    }
                    ui.end_row();
                });
            if !self.follow {
                ui.weak("Leaving this scene ends pinned output and recording.");
            }
        });
        if before != (self.follow, self.target.clone()) {
            self.next = None;
        }
    }
    pub fn current_source(&self, panes: &[ModulePane], ids: &[usize]) -> Option<usize> {
        ids.iter()
            .copied()
            .find(|i| Some(panes[*i].instance_id()) == self.target.as_deref())
    }
    pub fn source_index(&mut self, panes: &[ModulePane], ids: &[usize]) -> Option<usize> {
        if !self.open && !self.previewing {
            self.render = None;
            self.format = None;
            self.last_frame = None;
            self.measured_fps = 0.;
            self.skipped = 0;
            self.next = None;
            self.last_ui_frame = None;
            self.recording_metrics = None;
            if self.follow {
                self.target = None;
            }
            self.image = None;
            return None;
        }
        let index = self.current_source(panes, ids);
        if self.follow {
            let selected = crate::layers::source(panes, ids, index.unwrap_or(usize::MAX));
            if selected != index {
                self.target = selected.map(|i| panes[i].instance_id().to_string());
                self.next = None;
            }
            return selected;
        }
        if index.is_none() && self.target.is_some() {
            self.close();
            self.target = None;
            self.notice = Some("Output closed because its source is no longer in this scene. Choose a source to reopen it.".into());
            self.settings_open = true;
        }
        index
    }
    /// Record the largest visible fitted monitor in physical pixels. Consumers
    /// share one texture; a thumbnail cannot lower a full-size preview's resolution.
    pub(crate) fn note_preview(&mut self, rect: Rect, pixels_per_point: f32, aspect: [u32; 2]) {
        let fitted = fit(
            rect,
            self.resolution
                .map_or(if self.open { [1920, 1080] } else { aspect }, |index| {
                    SIZES[index]
                }),
        );
        let pixels = fitted.width().max(fitted.height()) * pixels_per_point;
        self.preview_pixels = self.preview_pixels.max(pixels);
    }

    pub(crate) fn take_preview_size(&mut self, aspect: [u32; 2], large: bool) -> [u32; 2] {
        let desired = std::mem::take(&mut self.preview_pixels);
        let limit = if large || self.open { 3840. } else { 2560. };
        let minimum = if large || self.open { 1280. } else { 480. };
        let edge = if desired > 0. {
            desired.clamp(minimum, limit)
        } else {
            minimum
        };
        if let Some(index) = self.resolution {
            SIZES[index]
        } else {
            preview_dimensions(
                if self.open { [1920, 1080] } else { aspect },
                edge,
                self.preview_size,
            )
        }
    }

    pub(crate) fn metrics(&self) -> Option<([u32; 2], u32, f32, u64)> {
        self.recording_metrics.or_else(|| {
            self.format
                .filter(|_| self.image.is_some())
                .map(|(size, fps)| (size, fps, self.measured_fps, self.skipped))
        })
    }

    pub(crate) fn set_recording_metrics(&mut self, metrics: Option<([u32; 2], u32, f32, u64)>) {
        self.recording_metrics = metrics;
    }

    pub fn render(
        &mut self,
        scene: &mut crate::recording::render::Scene<'_>,
        frame: &AnalysisFrame,
        theme: &AppTheme,
        live: bool,
        recording: Option<(egui::TextureId, [u32; 2])>,
        ui_frame: u64,
    ) {
        if let Some(image) = recording {
            self.render = None;
            self.image = Some(image);
            self.next = None;
            self.format = None;
            self.last_frame = None;
            self.last_ui_frame = None;
            return;
        }
        self.recording_metrics = None;
        if self.last_ui_frame == Some(ui_frame) {
            return;
        }
        self.last_ui_frame = Some(ui_frame);
        let now = Instant::now();
        let size = if self.open {
            self.canvas()
        } else {
            self.preview_size
        };
        let fps = self
            .fps_index
            .map_or(self.preview_fps.max(1), |index| [30, 60, 120][index]);
        let Some(state) = self.state.as_ref() else {
            return;
        };
        // Poll prior submissions once. A bounded queue prevents a slow GPU
        // building up seconds of stale audio-reactive frames or allocating
        // unbounded staging buffers. Reuse the last completed texture on a miss.
        let _ = state.device.poll(egui_wgpu::wgpu::PollType::Poll);
        let format_changed = self.format != Some((size, fps));
        let period = Duration::from_secs_f64(1.0 / f64::from(fps));
        // Match the editor's clock, with a small early-vsync tolerance.
        // An absolute deadline preserves the average target even when input
        // requests repaint faster than the display.
        let due = format_changed
            || (frame_due(self.next, now, period)
                && self
                    .last_frame
                    .is_none_or(|last| now.saturating_duration_since(last) >= period / 2));
        if !due {
            return;
        }
        if self.in_flight.load(Ordering::Relaxed) >= 2 {
            self.skipped += 1;
            return;
        }
        if format_changed {
            if let Some(render) = &mut self.render {
                render.configure(size, fps);
            }
            self.format = Some((size, fps));
            self.next = None;
            self.last_frame = None;
            self.measured_fps = 0.;
            self.skipped = 0;
        }
        if self.render.is_none() {
            self.render = Some(crate::recording::render::Output::new(
                state.clone(),
                size,
                fps,
            ));
            self.started = Some(now);
            self.last_frame = None;
            self.next = None;
        }
        self.render
            .as_mut()
            .unwrap()
            .set_native_effects(self.full_resolution_shaders);
        let renderer = self.render.as_mut().unwrap();
        renderer.draw_preview(
            scene,
            frame,
            theme,
            live,
            self.started.unwrap().elapsed().as_secs_f64(),
        );
        self.in_flight.fetch_add(1, Ordering::Relaxed);
        let pending = self.in_flight.clone();
        state.queue.on_submitted_work_done(move || {
            pending.fetch_sub(1, Ordering::Relaxed);
        });
        if let Some(last) = self.last_frame.replace(now) {
            let interval = now.duration_since(last).as_secs_f32().max(0.0001);
            // Smooth frame intervals, avoiding the upward bias of averaging
            // reciprocals during uneven frame pacing.
            let average = if self.measured_fps > 0. {
                self.measured_fps.recip() * 0.88 + interval * 0.12
            } else {
                interval
            };
            self.measured_fps = average.recip();
        }
        // A frame clock may skip missed deadlines, but never submit a
        // burst to catch up. Early frames keep their original phase.
        self.next = Some(next_frame(self.next, now, period));
        self.image = self.render.as_ref().map(|r| (r.id, size));
    }
    pub(crate) fn has_pane(&self, target: &str) -> bool {
        self.render
            .as_ref()
            .is_some_and(|renderer| renderer.has_pane(target))
    }
    pub fn preview(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        target: &str,
        interactive: bool,
        fill: bool,
    ) -> bool {
        self.render
            .as_mut()
            .is_some_and(|renderer| renderer.preview_pane(ui, rect, target, interactive, fill))
    }
    pub fn thumbnail(&self, target: &str) -> Option<egui::TextureId> {
        self.render.as_ref()?.thumbnail(target)
    }
    pub fn monitor(&self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 3., Color32::BLACK);
        self.paint_preview(ui, rect);
    }
    pub(crate) fn preview_image(&self) -> Option<(egui::TextureId, [u32; 2])> {
        self.image
    }
    pub(crate) fn paint_preview(&self, ui: &egui::Ui, rect: Rect) -> bool {
        let Some((id, size)) = self.image else {
            return false;
        };
        paint(ui, id, fit(rect, size));
        true
    }
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let image = self.image;
        let viewport = egui::ViewportId::from_hash_of(VIEWPORT);
        let builder = egui::ViewportBuilder::default()
            .with_title("Symphos Output")
            .with_inner_size([960.0, 540.0])
            .with_min_inner_size([320.0, 180.0]);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_fullscreen(self.fullscreen);
        ctx.show_viewport_immediate(viewport, builder, |ui, _| {
            if ui.input(|i| i.viewport().close_requested()) {
                self.close();
                return;
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                && self.fullscreen
            {
                self.fullscreen = false;
                #[cfg(not(target_os = "macos"))]
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F)) {
                self.fullscreen = !self.fullscreen;
                #[cfg(not(target_os = "macos"))]
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
            let rect = ui.ctx().content_rect();
            self.note_preview(rect, ui.ctx().pixels_per_point(), [1920, 1080]);
            ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
            if let Some((id, size)) = image {
                paint(ui, id, fit(rect, size));
            }
        });
        // Apply after the immediate viewport has presented and released its drawable.
        #[cfg(target_os = "macos")]
        if self.open {
            self.fullscreen = crate::window_chrome::output_fullscreen(self.fullscreen);
        }
    }
    pub(crate) fn copy_format_from(&mut self, other: &Self) {
        self.resolution = other.resolution;
        self.fps_index = other.fps_index;
        self.full_resolution_shaders = other.full_resolution_shaders;
    }
    pub(crate) fn format_controls(&mut self, ui: &mut egui::Ui, locked: bool) {
        ui.add_enabled_ui(!locked, |ui| {
            crate::modules::property_row(ui, "Resolution", |ui| {
                crate::dropdown::ComboBox::from_id_salt("output-size")
                    .selected_text(self.resolution.map_or_else(
                        || "Automatic".into(),
                        |i| format!("{} × {}", SIZES[i][0], SIZES[i][1]),
                    ))
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.resolution, None, "Automatic");
                        for (i, size) in SIZES.iter().enumerate() {
                            ui.selectable_value(
                                &mut self.resolution,
                                Some(i),
                                format!("{} × {}", size[0], size[1]),
                            );
                        }
                    });
            });
            crate::modules::property_row(ui, "Frame rate", |ui| {
                crate::dropdown::ComboBox::from_id_salt("output-fps")
                    .selected_text(self.fps_index.map_or_else(
                        || "Match editor".into(),
                        |i| format!("{} FPS", [30, 60, 120][i]),
                    ))
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.fps_index, None, "Match editor");
                        for (i, fps) in [30, 60, 120].iter().enumerate() {
                            ui.selectable_value(&mut self.fps_index, Some(i), format!("{fps} FPS"));
                        }
                    });
            });
            ui.checkbox(&mut self.full_resolution_shaders, "Full-resolution shaders")
                .on_hover_text(
                    "Render shader visualizers at the program canvas size. Uses more GPU time.",
                );
        });
        if locked {
            ui.weak("Recording uses the Export resolution and frame rate.");
        }
        if let Some((size, fps, actual, _)) = self.metrics() {
            let detail = if self.recording_metrics.is_some() {
                " captured"
            } else {
                ""
            };
            ui.weak(format!(
                "{} × {} · {:.0} / {fps} FPS{detail}",
                size[0], size[1], actual
            ));
        }
        if self.open
            && ui
                .button(if self.fullscreen {
                    "Exit fullscreen"
                } else {
                    "Fullscreen output"
                })
                .clicked()
        {
            self.fullscreen = !self.fullscreen;
            #[cfg(not(target_os = "macos"))]
            ui.ctx().send_viewport_cmd_to(
                egui::ViewportId::from_hash_of(VIEWPORT),
                egui::ViewportCommand::Fullscreen(self.fullscreen),
            );
        }
        if let Some(notice) = &self.notice {
            ui.label(notice);
        }
    }

    pub fn settings(
        &mut self,
        ctx: &egui::Context,
        panes: &[ModulePane],
        ids: &[usize],
        selected: usize,
        locked: bool,
    ) {
        if !self.settings_open {
            return;
        }
        let mut open = true;
        if self.target.is_none() && ids.contains(&selected) {
            self.target = Some(panes[selected].instance_id().to_owned());
        }
        egui::Window::new("Output").open(&mut open).default_width(350.0).resizable(false).show(ctx, |ui| {
            ui.label("A clean window for your display, projector or screen capture.");
            ui.add_space(8.0);
            self.routing(ui,panes,ids,selected,locked);
            self.format_controls(ui, locked);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(self.state.is_some() && !ids.is_empty(),egui::Button::new(if self.open {"Close output"} else {"Open output"})).clicked() {
                    if self.open { self.close(); } else { self.open = true; self.notice = None; }
                }
            });
            ui.add_space(6.0);
            ui.small("Move output to your display. F enters fullscreen. Esc returns to a window. Output and Export share the same source.");
            if self.open { ui.small("Recording this source uses the recording canvas and frame rate."); }
        });
        self.settings_open = open;
    }
}
fn frame_due(next: Option<Instant>, now: Instant, period: Duration) -> bool {
    next.is_none_or(|next| now + period / 4 >= next)
}
fn next_frame(next: Option<Instant>, now: Instant, period: Duration) -> Instant {
    let next = next.unwrap_or(now);
    let steps = now.saturating_duration_since(next).as_nanos() / period.as_nanos() + 1;
    next + period.mul_f64(steps as f64)
}

/// Round preview allocations to a small set of sizes so moving a divider by
/// a few pixels doesn't rebuild all GPU targets on every mouse event.
fn preview_dimensions(aspect: [u32; 2], desired: f32, current: [u32; 2]) -> [u32; 2] {
    let aspect = aspect.map(|dimension| dimension.max(1));
    let long = aspect[0].max(aspect[1]) as f32;
    let edge = [
        480., 640., 960., 1280., 1600., 1920., 2240., 2560., 2880., 3200., 3840.,
    ]
    .into_iter()
    .find(|&size| size >= desired)
    .unwrap_or(3840.);
    let size = aspect.map(|dimension| ((dimension as f32 / long * edge).round() as u32).max(1));
    let old_edge = current[0].max(current[1]) as f32;
    let ratio_matches = current[1] > 0
        && ((current[0] as f32 / current[1] as f32) - (aspect[0] as f32 / aspect[1].max(1) as f32))
            .abs()
            < 0.004;
    if ratio_matches && old_edge >= desired && old_edge <= edge * 1.25 && old_edge <= 3840. {
        current
    } else {
        size
    }
}

pub fn fit(rect: Rect, size: [u32; 2]) -> Rect {
    let size = size.map(|dimension| dimension.max(1));
    let scale = (rect.width() / size[0] as f32).min(rect.height() / size[1] as f32);
    Rect::from_center_size(
        rect.center(),
        Vec2::new(size[0] as f32 * scale, size[1] as f32 * scale),
    )
}
pub(crate) fn fill(rect: Rect, size: [u32; 2]) -> Rect {
    let size = Vec2::new(size[0].max(1) as f32, size[1].max(1) as f32);
    let scale = (rect.width() / size.x).max(rect.height() / size.y);
    Rect::from_center_size(rect.center(), size * scale)
}
pub fn paint(ui: &egui::Ui, id: egui::TextureId, dest: Rect) {
    ui.painter().image(
        id,
        dest,
        Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fill_preview_covers_panes_without_stretching() {
        for size in [[1920, 1080], [1080, 1920]] {
            let pane = Rect::from_min_size(Pos2::new(20., 40.), Vec2::new(600., 400.));
            let filled = fill(pane, size);
            assert!(filled.expand(0.001).contains_rect(pane));
            assert_eq!(filled.center(), pane.center());
            assert!(
                (filled.width() / filled.height() - size[0] as f32 / size[1] as f32).abs() < 0.001
            );
        }
    }
    #[test]
    fn preview_resolution_uses_largest_retina_monitor_and_preserves_aspect() {
        let mut output = Window::new(None);
        let aspect = [1920, 1080];
        let small = Rect::from_min_size(Pos2::ZERO, Vec2::new(180., 120.));
        let large = Rect::from_min_size(Pos2::ZERO, Vec2::new(1250., 820.));
        output.note_preview(large, 2., aspect);
        output.note_preview(small, 2., aspect);
        assert_eq!(output.take_preview_size(aspect, true), [2560, 1440]);
        output.preview_size = [2560, 1440];
        output.note_preview(large, 2., aspect);
        assert_eq!(output.take_preview_size(aspect, true), [2560, 1440]);
        output.note_preview(small, 2., aspect);
        assert_eq!(output.take_preview_size(aspect, false), [480, 270]);
        assert_eq!(
            preview_dimensions([1080, 1920], 2500., [0, 0]),
            [1440, 2560]
        );
    }

    #[test]
    fn audience_auto_follows_display_and_explicit_canvas_wins() {
        let mut output = Window::new(None);
        output.open = true;
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1920., 1080.));
        output.note_preview(rect, 2., [1080, 1920]);
        output.preview_size = output.take_preview_size([1080, 1920], false);
        assert_eq!(output.canvas(), [3840, 2160]);
        assert_eq!(output.target_fps(), 0);
        output.resolution = Some(1);
        output.fps_index = Some(2);
        output.note_preview(rect, 2., [1080, 1920]);
        output.preview_size = output.take_preview_size([1080, 1920], false);
        assert_eq!(output.canvas(), [1920, 1080]);
        assert_eq!(output.target_fps(), 120);
    }

    #[test]
    fn preview_clock_accepts_near_vsync_and_skips_missed_deadlines() {
        let start = Instant::now();
        let period = Duration::from_secs_f64(1. / 120.);
        let mut next = Some(next_frame(None, start, period));
        for frame in 1..120 {
            let now = start + period.mul_f64(frame as f64) - Duration::from_micros(200);
            assert!(frame_due(next, now, period));
            assert!(!frame_due(next, now - period / 2, period));
            next = Some(next_frame(next, now, period));
        }
        let now = start + Duration::from_secs(5);
        assert!(frame_due(next, now, period));
        let after = next_frame(next, now, period);
        assert!(after > now && after <= now + period);
    }

    #[test]
    fn output_remains_pinned_and_closes_when_source_is_removed() {
        let panes = vec![
            ModulePane::new(crate::modules::ModuleKind::Waterfall),
            ModulePane::new(crate::modules::ModuleKind::Spectrum),
        ];
        let mut output = Window {
            open: true,
            target: Some(panes[1].instance_id().into()),
            ..Default::default()
        };
        assert_eq!(output.source_index(&panes, &[0, 1]), Some(1));
        assert_eq!(output.source_index(&panes, &[1, 0]), Some(1));
        assert_eq!(output.source_index(&panes, &[0]), None);
        assert!(!output.is_open());
        assert!(output.settings_open);
        assert!(output.notice.is_some());
    }

    #[test]
    fn follow_survives_empty_scenes_and_recalls_the_featured_pane() {
        let mut panes = vec![
            ModulePane::new(crate::modules::ModuleKind::Tunnel),
            ModulePane::new(crate::modules::ModuleKind::Hologram),
        ];
        let mut window = Window::new(None);
        window.open = true;
        window.select_default(Some(&panes[0]));
        assert_eq!(window.source_index(&panes, &[0, 1]), Some(0));
        crate::layers::feature(&mut panes, 1);
        assert_eq!(window.source_index(&panes, &[0, 1]), Some(1));
        window.transition(window.fade_seconds);
        assert_eq!(window.source_index(&panes, &[]), None);
        assert!(window.is_open());
        assert_eq!(window.source_index(&panes, &[0, 1]), Some(1));
        window.follow = false;
        window.transition(window.fade_seconds);
        assert!(!window.is_open());
    }
    #[test]
    fn output_letterboxes_without_cropping_at_window_sizes() {
        for size in [
            [320., 180.],
            [640., 480.],
            [1440., 900.],
            [3840., 2160.],
            [600., 1000.],
        ] {
            let rect = Rect::from_min_size(Pos2::new(7., 13.), Vec2::new(size[0], size[1]));
            let fitted = fit(rect, [1920, 1080]);
            assert!(rect.contains_rect(fitted));
            assert!((fitted.aspect_ratio() - 16. / 9.).abs() < 0.001);
            assert_eq!(fitted.center(), rect.center());
        }
    }
}

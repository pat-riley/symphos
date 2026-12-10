//! Clean audience output. One bounded GPU target, shared with the editor preview.
//! No CPU readback, copied simulation, encoder, or persistent window-on-start state.
use crate::{analysis::AnalysisFrame, modules::ModulePane, theme::AppTheme};
use eframe::egui_wgpu;
use egui::{Color32, Pos2, Rect, Vec2};
use std::time::{Duration, Instant};

pub const VIEWPORT: &str = "symphos-audience-output";
const SIZES: [[u32; 2]; 4] = [[1280, 720], [1920, 1080], [2560, 1440], [3840, 2160]];

#[derive(Default)]
pub struct Window {
    pub settings_open: bool,
    open: bool,
    target: Option<String>,
    state: Option<egui_wgpu::RenderState>,
    render: Option<crate::recording::render::Output>,
    image: Option<(egui::TextureId, [u32; 2])>,
    resolution: usize,
    fps_index: usize,
    fullscreen: bool,
    next: Option<Instant>,
    started: Option<Instant>,
    notice: Option<String>,
}
impl Window {
    pub fn new(state: Option<egui_wgpu::RenderState>) -> Self {
        Self {
            state,
            resolution: 1,
            fps_index: 1,
            ..Default::default()
        }
    }
    pub fn target_fps(&self) -> u32 {
        if self.open {
            [30, 60][self.fps_index]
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
        // Retire the texture next root frame, after this frame's editor paint.
        self.next = None;
    }
    pub fn toggle(&mut self, pane: &ModulePane) {
        if self.open {
            self.close();
        } else {
            self.target = Some(pane.instance_id().to_owned());
            self.open = self.state.is_some();
            if !self.open {
                self.notice = Some("GPU output is unavailable.".into());
                self.settings_open = true;
            }
        }
    }
    pub fn source_index(&mut self, panes: &[ModulePane], ids: &[usize]) -> Option<usize> {
        if !self.open {
            self.render = None;
            self.image = None;
            return None;
        }
        let index = ids
            .iter()
            .copied()
            .find(|i| Some(panes[*i].instance_id()) == self.target.as_deref());
        if index.is_none() {
            self.close();
            self.notice = Some("Output closed because its source is no longer in this scene. Choose a source to reopen it.".into());
            self.settings_open = true;
        }
        index
    }
    pub fn render(
        &mut self,
        pane: &mut ModulePane,
        frame: &AnalysisFrame,
        theme: &AppTheme,
        live: bool,
        recording: Option<(egui::TextureId, [u32; 2])>,
    ) {
        if let Some(image) = recording {
            self.render = None;
            self.image = Some(image);
            self.next = None;
            return;
        }
        let now = Instant::now();
        let fps = [30, 60][self.fps_index];
        let size = SIZES[self.resolution];
        if self.render.is_none() {
            let Some(state) = self.state.clone() else {
                return;
            };
            self.render = Some(crate::recording::render::Output::new(state, size, fps));
            self.started = Some(now);
            self.next = None;
        }
        if self.next.is_none_or(|next| now >= next) {
            let renderer = self.render.as_mut().unwrap();
            renderer.draw_preview(
                pane,
                frame,
                theme,
                live,
                self.started.unwrap().elapsed().as_secs_f64(),
            );
            renderer.poll();
            let period = Duration::from_secs_f64(1.0 / f64::from(fps));
            let next = self.next.unwrap_or(now);
            let steps = now.saturating_duration_since(next).as_nanos() / period.as_nanos() + 1;
            self.next = Some(next + period.mul_f64(steps as f64));
        }
        self.image = self.render.as_ref().map(|r| (r.id, size));
    }
    pub fn preview(&mut self, ui: &mut egui::Ui, rect: Rect, target: &str) -> bool {
        if !self.open || self.target.as_deref() != Some(target) {
            return false;
        }
        let Some((id, size)) = self.image else {
            return false;
        };
        let dest = fit(rect, size);
        if let Some(renderer) = &mut self.render {
            renderer.preview_input(ui, dest);
        }
        ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
        paint(ui, id, dest);
        true
    }
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let image = self.image;
        let viewport = egui::ViewportId::from_hash_of(VIEWPORT);
        ctx.show_viewport_immediate(
            viewport,
            egui::ViewportBuilder::default()
                .with_title("Symphos Output")
                .with_inner_size([960.0, 540.0])
                .with_min_inner_size([320.0, 180.0])
                .with_fullscreen(self.fullscreen),
            |ui, _| {
                if ui.input(|i| i.viewport().close_requested()) {
                    self.close();
                    return;
                }
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                    && self.fullscreen
                {
                    self.fullscreen = false;
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                }
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F)) {
                    self.fullscreen = !self.fullscreen;
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
                }
                let rect = ui.ctx().content_rect();
                ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
                if let Some((id, size)) = image {
                    paint(ui, id, fit(rect, size));
                }
            },
        );
    }
    pub fn settings(
        &mut self,
        ctx: &egui::Context,
        panes: &[ModulePane],
        ids: &[usize],
        selected: usize,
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
            let before = (self.target.clone(),self.resolution,self.fps_index);
            egui::Grid::new("output-configuration").num_columns(2).spacing([16.0,8.0]).show(ui, |ui| {
                ui.label("Source");
                let label = ids.iter().find(|i| Some(panes[**i].instance_id()) == self.target.as_deref())
                    .map_or("Choose source".to_owned(), |i| format!("{} · {}",i+1,panes[*i].kind.label()));
                crate::dropdown::ComboBox::from_id_salt("output-source").selected_text(label).width(210.0).show_ui(ui, |ui| {
                    for i in ids {
                        ui.selectable_value(&mut self.target,Some(panes[*i].instance_id().to_owned()),format!("{} · {}",i+1,panes[*i].kind.label()));
                    }
                });
                ui.end_row();
                ui.label("Canvas");
                crate::dropdown::ComboBox::from_id_salt("output-size").selected_text(format!("{} × {}",SIZES[self.resolution][0],SIZES[self.resolution][1])).width(210.0).show_ui(ui, |ui| {
                    for (i,size) in SIZES.iter().enumerate() { ui.selectable_value(&mut self.resolution,i,format!("{} × {}",size[0],size[1])); }
                });
                ui.end_row();
                ui.label("Frame rate");
                crate::dropdown::ComboBox::from_id_salt("output-fps").selected_text(format!("{} FPS",[30,60][self.fps_index])).width(210.0).show_ui(ui, |ui| {
                    for (i,fps) in [30,60].iter().enumerate() { ui.selectable_value(&mut self.fps_index,i,format!("{fps} FPS")); }
                });
                ui.end_row();
            });
            if before != (self.target.clone(),self.resolution,self.fps_index) { self.render = None; self.image = None; }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(self.state.is_some() && !ids.is_empty(),egui::Button::new(if self.open {"Close output"} else {"Open output"})).clicked() {
                    if self.open { self.close(); } else { self.open = true; self.notice = None; }
                }
                if ui.add_enabled(self.open,egui::Button::new(if self.fullscreen {"Exit fullscreen"} else {"Fullscreen"})).clicked() {
                    self.fullscreen = !self.fullscreen;
                    ctx.send_viewport_cmd_to(egui::ViewportId::from_hash_of(VIEWPORT),egui::ViewportCommand::Fullscreen(self.fullscreen));
                }
            });
            ui.add_space(6.0);
            ui.small("Move output to your display. F enters fullscreen; Esc returns to a window. The source stays pinned while you edit.");
            if self.open { ui.small("Recording this source uses the recording canvas and frame rate."); }
            if let Some(notice) = &self.notice { ui.label(notice); }
        });
        self.settings_open = open;
    }
}
fn fit(rect: Rect, size: [u32; 2]) -> Rect {
    let scale = (rect.width() / size[0] as f32).min(rect.height() / size[1] as f32);
    Rect::from_center_size(
        rect.center(),
        Vec2::new(size[0] as f32 * scale, size[1] as f32 * scale),
    )
}
fn paint(ui: &egui::Ui, id: egui::TextureId, dest: Rect) {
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

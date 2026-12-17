//! Audience output and editor monitors share one scene render.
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
    pub follow: bool,
    pub fade_seconds: f32,
    pub previewing: bool,
    pub preview_size: [u32; 2],
    format: Option<([u32; 2], u32)>,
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
    pub(crate) fn new_preview(&self) -> Self {
        Self {
            previewing: true,
            ..Self::new(self.state.clone())
        }
    }

    pub fn new(state: Option<egui_wgpu::RenderState>) -> Self {
        Self {
            state,
            follow: true,
            resolution: 1,
            fps_index: 1,
            ..Default::default()
        }
    }
    pub fn canvas(&self) -> [u32; 2] {
        SIZES[self.resolution]
    }
    pub fn target_fps(&self) -> u32 {
        if self.open {
            [30, 60, 120][self.fps_index]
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
            if !self.previewing || self.target.is_none() {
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
    pub fn transition(&mut self) {
        if !self.follow {
            self.close();
            self.target = None;
            return;
        }
        self.target = None;
        self.next = None;
        if let Some(render) = &mut self.render {
            render.transition(self.fade_seconds);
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
                        let label = |i:usize|format!("{} · {}",i+1,panes[i].kind.label());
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
    pub fn render(
        &mut self,
        scene: &mut crate::recording::render::Scene<'_>,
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
        let (size, fps) = if self.open && !self.previewing {
            (SIZES[self.resolution], [30, 60, 120][self.fps_index])
        } else {
            (
                self.preview_size,
                if self.open { self.target_fps() } else { 60 },
            )
        };
        if self.format != Some((size, fps)) {
            self.render = None;
            self.format = Some((size, fps));
        }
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
                scene,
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
        self.render
            .as_mut()
            .is_some_and(|renderer| renderer.preview_pane(ui, rect, target))
    }
    pub fn thumbnail(&self, target: &str) -> Option<egui::TextureId> {
        self.render.as_ref()?.thumbnail(target)
    }
    pub fn monitor(&self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 3., Color32::BLACK);
        self.paint_preview(ui, rect);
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
            egui::Grid::new("output-configuration").num_columns(2).min_col_width(66.).spacing([12.0,5.0]).show(ui, |ui| {
                ui.label("Canvas");
                crate::dropdown::ComboBox::from_id_salt("output-size").selected_text(format!("{} × {}",SIZES[self.resolution][0],SIZES[self.resolution][1])).width(220.0).show_ui(ui, |ui| {
                    for (i,size) in SIZES.iter().enumerate() { ui.selectable_value(&mut self.resolution,i,format!("{} × {}",size[0],size[1])); }
                });
                ui.end_row();
                ui.label("Frame rate");
                crate::dropdown::ComboBox::from_id_salt("output-fps").selected_text(format!("{} FPS",[30,60,120][self.fps_index])).width(220.0).show_ui(ui, |ui| {
                    for (i,fps) in [30,60,120].iter().enumerate() { ui.selectable_value(&mut self.fps_index,i,format!("{fps} FPS")); }
                });
                ui.end_row();
            });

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
            ui.small("Move output to your display. F enters fullscreen. Esc returns to a window. Output and Export share the same source.");
            if self.open { ui.small("Recording this source uses the recording canvas and frame rate."); }
            if let Some(notice) = &self.notice { ui.label(notice); }
        });
        self.settings_open = open;
    }
}
pub fn fit(rect: Rect, size: [u32; 2]) -> Rect {
    let scale = (rect.width() / size[0] as f32).min(rect.height() / size[1] as f32);
    Rect::from_center_size(
        rect.center(),
        Vec2::new(size[0] as f32 * scale, size[1] as f32 * scale),
    )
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
        window.transition();
        assert_eq!(window.source_index(&panes, &[]), None);
        assert!(window.is_open());
        assert_eq!(window.source_index(&panes, &[0, 1]), Some(1));
        window.follow = false;
        window.transition();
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

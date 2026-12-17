//! The editor, audience viewport and movie all see the same program frame.
use super::*;
use crate::layers::{self, Blend, Layer, MAX_LAYERS};
use crate::recording::render::Scene;

impl SymphosApp {
    pub(super) fn render_outputs(&mut self, ctx: &egui::Context, frame: &AnalysisFrame) {
        let ids = self.open_panes();
        let layers_open = self.manager.library_open
            && self.manager.browser_tab == workspace_ui::BrowserTab::Layers;
        self.output.previewing = layers_open || self.recording.open || self.recording.active();
        self.output.settings(
            ctx,
            &self.panes,
            &ids,
            self.selected_pane,
            self.recording.active(),
        );
        if !self.output.previewing && !self.output.is_open() {
            self.output.source_index(&self.panes, &ids);
            return;
        }
        // Fit an inexpensive monitor to the export aspect until recording begins.
        let [w, h] = self.recording.canvas();
        let scale = (960. / w.max(h) as f32).min(1.);
        self.output.preview_size = [
            (w as f32 * scale).round().max(1.) as u32,
            (h as f32 * scale).round().max(1.) as u32,
        ];
        if self.output.is_open() {
            self.output.preview_size = if self.recording.open && self.recording.valid_canvas() {
                [w, h]
            } else {
                self.output.canvas()
            };
        }
        self.output.select_default(
            ids.contains(&self.selected_pane)
                .then(|| &self.panes[self.selected_pane]),
        );
        let index = self.output.source_index(&self.panes, &ids);
        if !self.output.follow && index.is_none() {
            self.recording.stop();
            return;
        }
        let stack = if self.output.follow {
            layers::stack(&self.panes, &ids)
        } else {
            Vec::new()
        };
        let single = index.filter(|_| stack.is_empty());
        for &i in stack.iter().chain(single.iter()) {
            self.panes[i].background = self.background;
            self.panes[i].set_scene_macros(&self.scene_macros);
        }
        let live = matches!(self.status, AudioStatus::Streaming);
        let mut scene = Scene {
            panes: &mut self.panes,
            single,
            layers: &stack,
            background: self.background,
        };
        self.recording
            .render(ctx, &mut scene, frame, &self.automatic_theme, live);
        self.output.render(
            &mut scene,
            frame,
            &self.automatic_theme,
            live,
            self.recording.preview(),
        );
    }

    fn monitor(&self, ui: &mut egui::Ui, height: f32) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        self.output.monitor(ui, rect);
    }

    pub(super) fn export_dock(&mut self, ui: &mut egui::Ui, dock: Rect, frame: &AnalysisFrame) {
        let rect = dock.shrink(8.);
        if rect.width() < 32. || rect.height() < 32. {
            return;
        }
        ui.painter().rect_filled(rect, 5., self.theme.navigation);
        let rect = rect.shrink(10.);
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("export-dock").max_rect(rect));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        let ids = self.open_panes();
        let wide = rect.width() >= 508.;
        let mut options = rect;
        if wide {
            let width = (rect.width() - 326.).min(rect.height() * 1.9);
            let monitor = Rect::from_min_size(rect.min, Vec2::new(width, rect.height()));
            self.output.monitor(&mut child, monitor);
            options.min.x = monitor.right() + 16.;
        }
        let mut controls = child.new_child(
            egui::UiBuilder::new()
                .id_salt("export-options")
                .max_rect(options),
        );
        controls.set_clip_rect(options.intersect(child.clip_rect()));
        workspace_ui::inspector_controls_style(&mut controls, &self.theme);
        controls.spacing_mut().item_spacing = Vec2::new(8., 4.);
        controls.set_max_width(options.width().min(440.));
        // Leave transport above the scroll region so it stays reachable even
        // when the monitor and custom dimensions need more vertical space.
        controls.horizontal(|ui| {
            let peak = frame.peak[0].max(frame.peak[1]);
            let streaming = matches!(self.status, AudioStatus::Streaming) && peak > 0.0001;
            let (text, color) = if streaming {
                (format!("{:.1} dB", 20. * peak.log10()), self.theme.accent)
            } else {
                ("No signal".into(), Color32::from_rgb(235, 153, 60))
            };
            if ui.available_width() > 240. {
                ui.strong("Export");
            }
            if ui.available_width() > 185. {
                ui.colored_label(color, text).on_hover_text(
                    "Source audio peak before visual effects. Check Settings → Audio if the source is silent.",
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.recording.transport(ui, !ids.is_empty(), frame.sample_rate);
            });
        });
        controls.separator();
        egui::ScrollArea::vertical()
            .id_salt("export-scroll")
            .auto_shrink([false, false])
            .show(&mut controls, |ui| {
                if !self.recording.busy() {
                    self.output
                        .routing(ui, &self.panes, &ids, self.selected_pane, false);
                }
                self.recording.controls(ui, !ids.is_empty());
                if !wide
                    && !(self.manager.library_open
                        && self.manager.browser_tab == workspace_ui::BrowserTab::Layers)
                {
                    self.monitor(ui, 110.);
                }
            });
    }

    pub(super) fn layers_drawer(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let (mut body, close) = workspace_ui::browser_frame(ui, rect, &self.theme, "Layers");
        if close {
            self.manager.library_open = false;
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut body, |ui| {
                egui::Frame::new()
                    .inner_margin(10)
                    .show(ui, |ui| self.layer_controls(ui));
            });
    }

    fn layer_controls(&mut self, ui: &mut egui::Ui) {
        let ids = self.open_panes();
        let mut stack = layers::stack(&self.panes, &ids);
        self.monitor(ui, (ui.available_width() * 0.56).clamp(76., 176.));
        ui.add_space(4.);
        if !self.output.follow {
            ui.weak("Output is pinned to one pane.");
            if ui
                .add_enabled(
                    !self.recording.active(),
                    egui::Button::new("Follow active scene"),
                )
                .clicked()
            {
                self.output.follow = true;
            } else {
                return;
            }
        }
        if ids.is_empty() {
            ui.weak("Add a visualizer with + to start a mix.");
            return;
        }
        if stack.is_empty() {
            self.source_controls(ui, &ids);
        } else {
            ui.horizontal(|ui| {
                ui.strong(format!("Mix · {} of {MAX_LAYERS}", stack.len()));
                if ui.small_button("Clear mix").clicked() {
                    for &i in &stack {
                        self.panes[i].layer = None;
                    }
                    stack.clear();
                }
            });
            ui.weak(
                "Top layer appears in front. Capture two mixes in Macros to morph between them.",
            );
        }
        let mut change = None;
        for (order, &i) in stack.iter().enumerate().rev() {
            ui.push_id(("layer", i), |ui| {
                if let Some(dest) = self.layer_row(ui, i, order, stack.len()) {
                    change = Some((order, dest));
                }
            });
        }
        if let Some((from, dest)) = change {
            if let Some(to) = dest {
                stack.swap(from, to);
            } else {
                self.panes[stack.remove(from)].layer = None;
            }
            for (order, &i) in stack.iter().enumerate() {
                self.panes[i].layer.as_mut().unwrap().order = order;
            }
        }
        ui.separator();
        ui.strong("Add to mix");
        if stack.len() == MAX_LAYERS {
            ui.weak("Remove a layer to add another.");
        } else if stack.len() == ids.len() {
            ui.weak("Add another pane with + to layer it here.");
        } else {
            for &i in &ids {
                if self.panes[i].layer.is_none()
                    && ui
                        .button(format!("+   {} · {}", i + 1, self.panes[i].kind.label()))
                        .clicked()
                {
                    for (order, &index) in stack.iter().enumerate() {
                        self.panes[index].layer.as_mut().unwrap().order = order;
                    }
                    self.panes[i].layer = Some(Layer {
                        order: stack.len(),
                        ..Default::default()
                    });
                }
            }
        }
    }

    fn source_controls(&mut self, ui: &mut egui::Ui, ids: &[usize]) {
        ui.strong("Scene output");
        let mut source = self
            .output
            .current_source(&self.panes, ids)
            .or_else(|| layers::source(&self.panes, ids, self.selected_pane))
            .unwrap();
        let label = |i: usize| format!("{} · {}", i + 1, self.panes[i].kind.label());
        let before = source;
        crate::dropdown::ComboBox::from_id_salt("featured-source")
            .selected_text(label(source))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for &i in ids {
                    ui.selectable_value(&mut source, i, label(i));
                }
            });
        if source != before {
            layers::feature(&mut self.panes, source);
        }
        if self.panes[source].featured {
            ui.weak("Saved with this scene");
        } else if ui.small_button("Remember for this scene").clicked() {
            layers::feature(&mut self.panes, source);
        }
        ui.weak("Mix existing panes for Export and the output window. The editor keeps each pane separate.");
    }

    // None leaves the stack intact. Some(None) removes this layer.
    fn layer_row(
        &mut self,
        ui: &mut egui::Ui,
        i: usize,
        order: usize,
        len: usize,
    ) -> Option<Option<usize>> {
        let mut change = None;
        ui.separator();
        let mut layer = self.panes[i].layer.unwrap();
        ui.horizontal(|ui| {
            ui.checkbox(&mut layer.visible, "")
                .on_hover_text("Visible in output");
            let label = format!("{} · {}", i + 1, self.panes[i].kind.label());
            if ui
                .selectable_label(self.selected_pane == i, label)
                .on_hover_text("Inspect this visualizer")
                .clicked()
            {
                self.inspect_panel(i);
            }
        });
        ui.horizontal(|ui| {
            crate::dropdown::ComboBox::from_id_salt("blend")
                .width(85.)
                .selected_text(format!("{:?}", layer.blend))
                .show_ui(ui, |ui| {
                    for blend in [Blend::Normal, Blend::Screen, Blend::Add] {
                        ui.selectable_value(&mut layer.blend, blend, format!("{blend:?}"));
                    }
                });
            for (icon, enabled, dest, hint) in [
                (
                    Icon::LayerUp,
                    order + 1 < len,
                    Some(order + 1),
                    "Bring forward",
                ),
                (
                    Icon::LayerDown,
                    order > 0,
                    order.checked_sub(1),
                    "Send backward",
                ),
                (Icon::Close, true, None, "Remove from mix"),
            ] {
                if ui
                    .add_enabled_ui(enabled, |ui| {
                        icons::sized_button(ui, icon, false, 22., hint)
                    })
                    .inner
                    .clicked()
                {
                    change = Some(dest);
                }
            }
        });
        ui.spacing_mut().slider_width = (ui.available_width() - 108.).max(30.);
        let mut pct = layer.opacity * 100.;
        if ui
            .add(
                egui::Slider::new(&mut pct, 0.0..=100.)
                    .text("Opacity")
                    .suffix("%"),
            )
            .changed()
        {
            layer.opacity = pct / 100.;
        }
        ui.collapsing("Transform", |ui| {
            ui.add(egui::Slider::new(&mut layer.scale, 0.1..=3.).text("Scale"));
            ui.add(egui::Slider::new(&mut layer.x, -1.0..=1.).text("X"));
            ui.add(egui::Slider::new(&mut layer.y, -1.0..=1.).text("Y"));
            if ui.small_button("Center & fit").clicked() {
                layer.x = 0.;
                layer.y = 0.;
                layer.scale = 1.;
            }
        });
        self.panes[i].layer = Some(layer);

        change
    }
}

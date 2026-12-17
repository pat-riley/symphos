//! The editor, audience viewport and movie all see the same program frame.
use super::*;
use crate::layers::{self, Layer, MAX_LAYERS};
use crate::recording::render::Scene;

impl SymphosApp {
    pub(super) fn render_outputs(&mut self, ctx: &egui::Context, frame: &AnalysisFrame) {
        let ids = self.open_panes();
        let mirrored: std::collections::BTreeSet<_> = self
            .studio
            .pane_views
            .iter()
            .filter_map(|(slot, view)| match *view {
                pane_menu::PaneContent::Visualizer(source)
                    if ids.contains(slot) && ids.contains(&source) =>
                {
                    Some(source)
                }
                _ => None,
            })
            .collect();
        self.studio
            .pane_previews
            .retain(|source, _| mirrored.contains(source));
        let live = matches!(self.status, AudioStatus::Streaming);
        // Render each mirrored source once. Stateful GPU visualizers can share
        // the finished image across differently sized panes.
        for source in mirrored {
            let preview = self
                .studio
                .pane_previews
                .entry(source)
                .or_insert_with(|| self.output.new_preview());
            let pane = &mut self.panes[source];
            pane.background = self.background;
            pane.set_scene_macros(&self.scene_macros);
            preview.preview_size = [960, 540];
            preview.render(
                &mut Scene {
                    background: self.background,
                    master: Default::default(),
                    panes: std::slice::from_mut(pane),
                    single: Some(0),
                    layers: &[],
                },
                frame,
                &self.automatic_theme,
                live,
                None,
            );
        }
        let master_in_pane = ids
            .iter()
            .any(|id| self.studio.pane_views.get(id) == Some(&pane_menu::PaneContent::Master));
        let layers_open = self.manager.library_open
            && self.manager.browser_tab == workspace_ui::BrowserTab::Layers;
        self.output.previewing = self.studio.master_view
            || (self.studio.master_pane.is_some() && self.tiles.is_some())
            || self.studio.mixer
            || layers_open
            || self.recording.open
            || self.recording.active()
            || (master_in_pane && self.output.follow);
        self.output.settings(
            ctx,
            &self.panes,
            &ids,
            self.selected_pane,
            self.recording.active(),
        );
        let [w, h] = self.recording.canvas();
        if master_in_pane && !self.output.follow {
            // Keep the editor's Master view independent of a pinned audience source.
            let stack = layers::stack(&self.panes, &ids);
            let single = if stack.is_empty() {
                layers::source(&self.panes, &ids, self.selected_pane)
            } else {
                None
            };
            for &i in stack.iter().chain(single.iter()) {
                self.panes[i].background = self.background;
                self.panes[i].set_scene_macros(&self.scene_macros);
            }
            let preview = self
                .studio
                .master_preview
                .get_or_insert_with(|| self.output.new_preview());
            let scale = (960. / w.max(h) as f32).min(1.);
            preview.preview_size = [
                (w as f32 * scale).round().max(1.) as u32,
                (h as f32 * scale).round().max(1.) as u32,
            ];
            preview.render(
                &mut Scene {
                    panes: &mut self.panes,
                    single,
                    master: self.scene_macros.master,
                    layers: &stack,
                    background: self.background,
                },
                frame,
                &self.automatic_theme,
                live,
                None,
            );
        } else {
            self.studio.master_preview = None;
        }
        if !self.output.previewing && !self.output.is_open() {
            self.output.source_index(&self.panes, &ids);
            return;
        }
        // Fit an inexpensive monitor to the export aspect until recording begins.
        let limit = if self.studio.master_view { 1920. } else { 960. };
        let scale = (limit / w.max(h) as f32).min(1.);
        self.output.preview_size = [
            (w as f32 * scale).round().max(1.) as u32,
            (h as f32 * scale).round().max(1.) as u32,
        ];
        if self.output.is_open() {
            self.output.preview_size = self.output.canvas();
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
        let mut scene = Scene {
            panes: &mut self.panes,
            single,
            master: self.scene_macros.master,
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

    pub(super) fn monitor(&self, ui: &mut egui::Ui, height: f32) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        self.output.monitor(ui, rect);
    }

    pub(super) fn export_dock(&mut self, ui: &mut egui::Ui, dock: Rect, frame: &AnalysisFrame) {
        let show_gaps = self.appearance.show_panel_gaps;
        let rect = dock.shrink(workspace_ui::dock_inset(show_gaps));
        if rect.width() < 32. || rect.height() < 32. {
            return;
        }
        ui.painter().rect_filled(
            rect,
            if show_gaps { 7.0 } else { 0.0 },
            self.theme.navigation,
        );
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
                if self.output.is_open() && !self.recording.active() && self.output.canvas()!=self.recording.canvas(){
                    let [w,h]=self.output.canvas();
                    ui.weak(format!("Preview uses live output ({w} × {h}). Recording switches both to the movie size."));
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

    pub(super) fn toggle_layer(&mut self, i: usize) {
        let ids = self.open_panes();
        if !ids.contains(&i) {
            return;
        }
        let mut stack = layers::stack(&self.panes, &ids);
        if let Some(pos) = stack.iter().position(|&index| index == i) {
            stack.remove(pos);
            self.panes[i].layer = None;
            self.panes[i].layer_image = None;
            if self.studio.fx_target == Some(i) {
                self.studio.fx_target = None;
            }
            self.studio.learn = None;
        } else if stack.len() < MAX_LAYERS {
            self.panes[i].layer = Some(Layer::default());
            stack.push(i);
            self.selected_pane = i;
        }
        self.order_layers(&stack);
    }

    fn order_layers(&mut self, stack: &[usize]) {
        for (order, &i) in stack.iter().enumerate() {
            if let Some(layer) = &mut self.panes[i].layer {
                layer.order = order;
            }
        }
    }

    pub(super) fn add_layer_menu(&mut self, ui: &mut egui::Ui, ids: &[usize], stack: &[usize]) {
        let room = stack.len() < MAX_LAYERS;
        ui.add_enabled_ui(room, |ui| {
            ui.menu_button("+ Layer", |ui| {
                ui.weak("From open panes");
                for &i in ids {
                    if self.panes[i].layer.is_none()
                        && ui
                            .button(format!("{} · {}", i + 1, self.panes[i].kind.label()))
                            .clicked()
                    {
                        self.toggle_layer(i);
                        ui.close();
                    }
                }
                if stack.len() == ids.len() {
                    ui.weak("Every pane is in the mix.");
                }
                if ids.len() < MAX_PANES {
                    ui.separator();
                    ui.menu_button("New visualizer", |ui| {
                        for (category, kinds) in &crate::visualizer_catalog::builtin().groups {
                            ui.menu_button(category, |ui| {
                                for &kind in kinds {
                                    if crate::visualizer_catalog::season::available(kind)
                                        && ui.button(kind.label()).clicked()
                                    {
                                        let master = self.studio.master_view;
                                        self.add_component(kind, self.selected_pane, Edge::Right);
                                        self.studio.master_view = master;
                                        self.toggle_layer(self.selected_pane);
                                        ui.close();
                                    }
                                }
                            });
                        }
                    });
                }
            });
        })
        .response
        .on_disabled_hover_text("Four layers in use. Remove one to add another.");
    }

    pub(super) fn follow_master(&mut self, ui: &mut egui::Ui) -> bool {
        if self.output.follow {
            return true;
        }
        ui.weak("Output pinned to a single pane");
        if ui
            .add_enabled(
                !self.recording.active(),
                egui::Button::new("Follow active scene"),
            )
            .on_disabled_hover_text("Stop recording to change routing")
            .clicked()
        {
            self.output.follow = true;
        }
        self.output.follow
    }

    fn layer_controls(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = Vec2::new(5., 5.);
        let ids = self.open_panes();
        let mut stack = layers::stack(&self.panes, &ids);
        ui.horizontal(|ui| {
            ui.strong(if self.output.follow {
                "Master"
            } else {
                "Pinned"
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Mixer").clicked() {
                    self.studio.fx_target = None;
                    self.open_mixer();
                }
                if icons::toolbar_toggle(
                    ui,
                    Icon::Fullscreen,
                    self.studio.master_view,
                    22.,
                    "Toggle large Master preview",
                )
                .clicked()
                {
                    self.studio.master_view = !self.studio.master_view;
                }
            });
        });
        self.monitor(ui, (ui.available_width() * 0.5625).clamp(78., 180.));
        if !self.follow_master(ui) {
            return;
        }
        let mut level = self.scene_macros.master.level;
        super::mixer::amount(ui, "Level", &mut level, 0.0..=1., 1.);
        self.scene_macros.master.level = level;
        ui.separator();
        ui.horizontal(|ui| {
            self.add_layer_menu(ui, &ids, &stack);
            if stack.is_empty()
                && ids.len() > 1
                && ui
                    .button("Mix panes")
                    .on_hover_text("Stack up to four open panes in layout order")
                    .clicked()
            {
                for &i in ids.iter().take(MAX_LAYERS) {
                    self.toggle_layer(i);
                }
            } else if !stack.is_empty() {
                ui.weak(format!("{}/{}", stack.len(), MAX_LAYERS));
                if ui
                    .button("Clear")
                    .on_hover_text("Remove all layers from Master and return to a single source")
                    .clicked()
                {
                    for &i in &stack {
                        self.toggle_layer(i);
                    }
                    stack.clear();
                }
            }
        });
        if stack.is_empty() {
            if ids.is_empty() {
                ui.weak("Add a visualizer to get started.");
                return;
            }
            ui.weak("Single pane");
            let mut source = layers::source(
                &self.panes,
                &ids,
                self.output
                    .current_source(&self.panes, &ids)
                    .unwrap_or(self.selected_pane),
            )
            .unwrap();
            let label = |i: usize| format!("{} · {}", i + 1, self.panes[i].kind.label());
            let old = source;
            crate::dropdown::ComboBox::from_id_salt("single-source")
                .width(ui.available_width())
                .selected_text(label(source))
                .show_ui(ui, |ui| {
                    for &i in &ids {
                        ui.selectable_value(&mut source, i, label(i));
                    }
                });
            if old != source
                || (!self.panes[source].featured
                    && ui.small_button("Remember this source").clicked())
            {
                layers::feature(&mut self.panes, source);
            }
            ui.weak("Add a layer to blend sources. Your panes stay editable.");
            return;
        }
        let selected = stack
            .iter()
            .copied()
            .find(|&i| i == self.selected_pane)
            .unwrap_or(*stack.last().unwrap());
        let mut layer = self.panes[selected].layer.unwrap();
        ui.horizontal(|ui| {
            super::mixer::blend(ui, &mut layer.blend, 94.);
            ui.weak("Opacity");
            let mut percent = layer.opacity * 100.;
            if ui
                .add(
                    egui::DragValue::new(&mut percent)
                        .range(0.0..=100.)
                        .suffix("%"),
                )
                .changed()
            {
                layer.opacity = percent / 100.;
            }
        });
        self.panes[selected].layer = Some(layer);
        let mut reorder = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 1.;
            for (order, &i) in stack.iter().enumerate().rev() {
                let pane = &self.panes[i];
                let id = pane.instance_id();
                let thumb = self
                    .recording
                    .thumbnail(id)
                    .or_else(|| self.output.thumbnail(id));
                let kind = pane.kind;
                let current = pane.layer.unwrap();
                let (row, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.), Sense::hover());
                let eye = Rect::from_min_size(row.min, Vec2::new(26., 42.));
                let hit = ui
                    .interact(eye, ui.id().with(("eye", i)), Sense::click())
                    .on_hover_text("Toggle layer visibility");
                let mut cell = row;
                cell.min.x += 26.;
                let response = ui
                    .interact(cell, ui.id().with(("layer", i)), Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::Grab);
                let fill = if i == selected {
                    self.theme.selection
                } else if response.hovered() {
                    self.theme.card
                } else {
                    self.theme.panel
                };
                ui.painter().rect_filled(row, 2., fill);
                if current.visible || hit.hovered() {
                    icons::paint(ui, eye, Icon::Eye, self.theme.foreground);
                } else {
                    ui.painter().hline(
                        eye.x_range().shrink(8.),
                        eye.center().y,
                        Stroke::new(1., self.theme.muted),
                    );
                }
                if hit.clicked() {
                    self.panes[i].layer.as_mut().unwrap().visible = !current.visible;
                }
                let preview = Rect::from_center_size(
                    cell.left_center() + Vec2::new(21., 0.),
                    Vec2::new(40., 28.),
                );
                ui.painter()
                    .rect_filled(preview, 2., Color32::from_gray(15));
                if let Some(texture) = thumb {
                    crate::output::paint(ui, texture, preview);
                } else {
                    icons::paint(ui, preview, kind.icon(), self.theme.muted);
                }
                let text = cell.min + Vec2::new(48., 5.);
                let painter = ui.painter_at(cell);
                painter.text(
                    text,
                    egui::Align2::LEFT_TOP,
                    self.panes[i].layer_name(),
                    FontId::proportional(12.),
                    self.theme.foreground,
                );
                painter.text(
                    text + Vec2::new(0., 17.),
                    egui::Align2::LEFT_TOP,
                    format!(
                        "{}   {:?}   {:.0}%",
                        i + 1,
                        current.blend,
                        current.opacity * 100.
                    ),
                    FontId::proportional(10.5),
                    self.theme.muted,
                );
                if response.clicked() {
                    self.selected_pane = i;
                    self.studio.fx_target = Some(i);
                    self.inspecting_macro = None;
                    self.inspecting_signal = false;
                }
                if response.double_clicked() {
                    self.inspect_panel(i);
                }
                response.dnd_set_drag_payload(LayerDrag(i));
                if let Some(drag) = response.dnd_hover_payload::<LayerDrag>()
                    && drag.0 != i
                {
                    let y = if stack
                        .iter()
                        .position(|&x| x == drag.0)
                        .is_some_and(|n| n < order)
                    {
                        row.top()
                    } else {
                        row.bottom()
                    };
                    painter.hline(row.x_range(), y, Stroke::new(2., self.theme.accent));
                }
                if let Some(drag) = response.dnd_release_payload::<LayerDrag>()
                    && let Some(from) = stack.iter().position(|&x| x == drag.0)
                {
                    reorder = Some((from, order));
                }
            }
        });
        let pos = stack.iter().position(|&i| i == selected).unwrap();
        ui.horizontal(|ui| {
            for (icon, enabled, to, hint) in [
                (
                    Icon::LayerUp,
                    pos + 1 < stack.len(),
                    pos + 1,
                    "Bring forward",
                ),
                (
                    Icon::LayerDown,
                    pos > 0,
                    pos.saturating_sub(1),
                    "Send backward",
                ),
            ] {
                if ui
                    .add_enabled_ui(enabled, |ui| {
                        icons::toolbar_toggle(ui, icon, false, 24., hint)
                    })
                    .inner
                    .clicked()
                {
                    reorder = Some((pos, to));
                }
            }
            if ui
                .button("FX")
                .on_hover_text("Edit the selected layer’s effects")
                .clicked()
            {
                self.studio.fx_target = Some(selected);
                self.open_mixer();
                self.studio.rack_only = true;
            }
            if ui
                .button("Remove")
                .on_hover_text("Remove from Master and keep the pane")
                .clicked()
            {
                self.toggle_layer(selected);
            }
        });
        if let Some((from, to)) = reorder {
            let moved = stack.remove(from);
            stack.insert(to, moved);
            self.order_layers(&stack);
            self.selected_pane = moved;
        }
        if self.panes[selected].layer.is_some() {
            self.layer_source(ui, selected);
        }
        if let Some(layer) = &mut self.panes[selected].layer {
            ui.collapsing("Transform", |ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 100.).max(36.);
                ui.add(egui::Slider::new(&mut layer.scale, 0.1..=3.).text("Scale"));
                ui.add(egui::Slider::new(&mut layer.x, -1.0..=1.).text("X"));
                ui.add(egui::Slider::new(&mut layer.y, -1.0..=1.).text("Y"));
                if ui.small_button("Center & fit").clicked() {
                    layer.x = 0.;
                    layer.y = 0.;
                    layer.scale = 1.;
                }
            });
        }
        if self.panes[selected].layer.is_some() && self.panes[selected].layer_image.is_none() {
            if ui.button("Save visualizer preset…").clicked() {
                self.selected_pane = selected;
                self.manager.begin_save(&self.storage, Scope::Component);
            }
            let kind = self.panes[selected].kind;
            let presets = self
                .storage
                .presets
                .iter()
                .filter(|p| matches!(&p.content, PresetContent::Component(s) if s.kind()==kind))
                .collect::<Vec<_>>();
            if !presets.is_empty() {
                let mut load = None;
                ui.menu_button("Apply visualizer preset…", |ui| {
                    for p in presets {
                        if ui.button(&p.name).clicked() {
                            load = Some(p.id.clone());
                            ui.close();
                        }
                    }
                });
                if let Some(id) = load {
                    self.selected_pane = selected;
                    self.apply_preset(&id);
                }
            }
        }
        ui.separator();
        self.background.controls(ui);
    }
}
#[derive(Clone, Copy)]
struct LayerDrag(usize);

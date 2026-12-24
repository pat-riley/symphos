//! The editor, audience viewport and movie all see the same program frame.
use super::*;
use crate::layers::{self, Layer};
use crate::recording::render::Scene;

impl SymphosApp {
    pub(super) fn render_outputs(&mut self, ctx: &egui::Context, frame: &AnalysisFrame) {
        let ids = self.open_panes();
        // Master monitor selection should construct its layer list even when the
        // Mixer dock is closed; output is scene-based from the first frame.
        if self.studio.master_view
            || self.studio.master_pane.is_some()
            || self.studio.inspecting_mix
            || self.studio.mixer
            || self
                .studio
                .pane_views
                .values()
                .any(|view| *view == pane_menu::PaneContent::Master)
        {
            self.ensure_mix_layers();
        }
        let editor_visible = !self.project_browser.open
            && ctx.input(|input| {
                input.viewport().visible().unwrap_or(true)
                    && !input.viewport().minimized.unwrap_or(false)
            });
        let mirrored: std::collections::BTreeSet<_> = self
            .studio
            .pane_views
            .iter()
            .filter_map(|(slot, view)| match *view {
                pane_menu::PaneContent::Visualizer(source)
                    if editor_visible && ids.contains(slot) && ids.contains(&source) =>
                {
                    Some(source)
                }
                _ => None,
            })
            .collect();
        let live = matches!(self.status, AudioStatus::Streaming);
        let ui_frame = ctx.cumulative_frame_nr();
        let fps = self
            .render_fps
            .max(self.recording.target_fps())
            .max(self.output.target_fps());
        let aspect = self.recording.canvas();
        let master_in_pane = ids
            .iter()
            .any(|id| self.studio.pane_views.get(id) == Some(&pane_menu::PaneContent::Master));
        let layers_open = editor_visible
            && self.manager.library_open
            && self.manager.browser_tab == workspace_ui::BrowserTab::Layers;
        let large = editor_visible
            && (self.studio.master_view
                || (self.studio.master_pane.is_some() && self.tiles.is_some())
                || master_in_pane);
        let master_visible = large || layers_open || (editor_visible && self.studio.mixer);
        self.output.settings(
            ctx,
            &self.panes,
            &ids,
            self.selected_pane,
            self.recording.active(),
        );
        // Routing settings can open or reconfigure the audience window here.
        // Use its new target immediately for all previews.
        let fps = fps.max(self.output.target_fps());
        self.output.previewing = (master_visible && self.output.follow)
            || (editor_visible && self.recording.open)
            || self.recording.active();
        self.output.preview_fps = fps;
        self.output.preview_size = self.output.take_preview_size(aspect, large);

        // All display paths use the same current settings. Build the macro
        // bank once, before rendering; mirrors never evaluate it separately.
        for &i in &ids {
            self.panes[i].background = self.background;
            self.panes[i].set_scene_macros(&self.scene_macros);
        }
        if master_visible && !self.output.follow {
            // The editor Master needs its own mix while an audience source is pinned.
            let stack = layers::stack(&self.panes, &ids);
            let single = stack
                .is_empty()
                .then(|| layers::source(&self.panes, &ids, self.selected_pane))
                .flatten();
            let preview = self
                .studio
                .master_preview
                .get_or_insert_with(|| self.output.new_preview());
            preview.copy_format_from(&self.output);
            preview.preview_fps = fps;
            preview.preview_size = preview.take_preview_size(aspect, large);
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
                ui_frame,
            );
        } else {
            self.studio.master_preview = None;
        }

        if !self.output.previewing && !self.output.is_open() {
            self.output.source_index(&self.panes, &ids);
        } else {
            self.output.select_default(
                ids.contains(&self.selected_pane)
                    .then(|| &self.panes[self.selected_pane]),
            );
            let index = self.output.source_index(&self.panes, &ids);
            if !self.output.follow && index.is_none() {
                self.recording.stop();
            } else {
                let stack = if self.output.follow {
                    layers::stack(&self.panes, &ids)
                } else {
                    Vec::new()
                };
                let single = index.filter(|_| stack.is_empty());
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
                    ui_frame,
                );
                self.output
                    .set_recording_metrics(self.recording.preview_metrics());
            }
        }

        // Reuse the actual mix's layer textures. Only render an independent
        // mirror when that source is absent from every active output.
        let needs_mirror = |source: usize| {
            let id = self.panes[source].instance_id();
            !self.output.has_pane(id)
                && !self.recording.has_pane(id)
                && !self
                    .studio
                    .master_preview
                    .as_ref()
                    .is_some_and(|p| p.has_pane(id))
        };
        self.studio
            .pane_previews
            .retain(|source, _| mirrored.contains(source) && needs_mirror(*source));
        for source in mirrored
            .into_iter()
            .filter(|&source| needs_mirror(source))
            .collect::<Vec<_>>()
        {
            let preview = self
                .studio
                .pane_previews
                .entry(source)
                .or_insert_with(|| self.output.new_preview());
            preview.full_resolution_shaders = self.output.full_resolution_shaders;
            preview.preview_fps = fps;
            preview.preview_size = preview.take_preview_size(aspect, true);
            let pane = &mut self.panes[source];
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
                ui_frame,
            );
        }
    }

    pub(super) fn monitor(&mut self, ui: &mut egui::Ui, height: f32) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let preview = self
            .studio
            .master_preview
            .as_mut()
            .unwrap_or(&mut self.output);
        preview.note_preview(rect, ui.ctx().pixels_per_point(), self.recording.canvas());
        preview.monitor(ui, rect);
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
            self.output.note_preview(
                monitor,
                ui.ctx().pixels_per_point(),
                self.recording.canvas(),
            );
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
                if self.output.is_open() && !self.recording.active() && self.output.canvas()!=self.recording.canvas(){
                    let [w,h]=self.output.canvas();
                    ui.weak(format!("Preview uses live output ({w} × {h}). Recording switches both to the movie size."));
                }
                self.recording.controls(ui, !ids.is_empty());
                if !wide
                    && !(self.manager.library_open
                        && self.manager.browser_tab == workspace_ui::BrowserTab::Layers)
                {
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 110.),
                        Sense::hover(),
                    );
                    self.output.note_preview(
                        rect,
                        ui.ctx().pixels_per_point(),
                        self.recording.canvas(),
                    );
                    self.output.monitor(ui, rect);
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

    /// Older scenes may have only a few explicitly composed layers. Retain their
    /// mix and add the other visualizers muted. A new mix starts with every pane.
    pub(super) fn ensure_mix_layers(&mut self) {
        let ids = self.open_panes();
        let mut stack = layers::stack(&self.panes, &ids);
        if stack.len() == ids.len() {
            return;
        }
        let visible = stack.is_empty();
        for &i in &ids {
            if self.panes[i].layer.is_none() {
                self.panes[i].layer = Some(Layer {
                    visible,
                    ..Default::default()
                });
                stack.push(i);
            }
        }
        self.order_layers(&stack);
    }

    pub(super) fn toggle_layer(&mut self, i: usize) {
        let ids = self.open_panes();
        if !ids.contains(&i) {
            return;
        }
        if let Some(layer) = &mut self.panes[i].layer {
            layer.visible = !layer.visible;
        } else {
            let stack = layers::stack(&self.panes, &ids);
            self.panes[i].layer = Some(Layer {
                order: stack.len(),
                ..Default::default()
            });
        }
        self.selected_pane = i;
    }

    pub(super) fn order_layers(&mut self, stack: &[usize]) {
        for (order, &i) in stack.iter().enumerate() {
            if let Some(layer) = &mut self.panes[i].layer {
                layer.order = order;
            }
        }
    }

    pub(super) fn follow_master(&mut self, ui: &mut egui::Ui) {
        if self.output.follow {
            return;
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
    }

    fn layer_controls(&mut self, ui: &mut egui::Ui) {
        self.ensure_mix_layers();
        ui.spacing_mut().item_spacing = Vec2::new(5., 5.);
        let ids = self.open_panes();
        let mut stack = layers::stack(&self.panes, &ids);
        ui.horizontal(|ui| {
            ui.strong("Master");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Mixer").clicked() {
                    self.open_mixer();
                    self.inspect_mix(None);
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
        self.follow_master(ui);
        let mut level = self.scene_macros.master.level;
        super::mixer::amount(ui, "Level", &mut level, 0.0..=1., 1.);
        self.scene_macros.master.level = level;
        ui.separator();
        if stack.is_empty() {
            ui.weak("Add a visualizer to get started.");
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
                    .studio
                    .master_preview
                    .as_ref()
                    .and_then(|preview| preview.thumbnail(id))
                    .or_else(|| self.recording.thumbnail(id))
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
                let pane = &self.panes[i];
                let name = if pane.channel_name().is_empty() {
                    pane.layer_name()
                } else {
                    pane.channel_name().into()
                };
                let detail = if pane.channel_name().is_empty() {
                    format!(
                        "{}   {:?}   {:.0}%",
                        i + 1,
                        current.blend,
                        current.opacity * 100.
                    )
                } else {
                    format!(
                        "{} · {:.0}%",
                        pane.visualizer_name(),
                        current.opacity * 100.
                    )
                };
                for (label, pos, size, color) in [
                    (name.into_owned(), text, 12., self.theme.foreground),
                    (detail, text + Vec2::new(0., 17.), 10.5, self.theme.muted),
                ] {
                    let galley =
                        egui::WidgetText::from(RichText::new(label).size(size).color(color))
                            .into_galley(
                                ui,
                                Some(egui::TextWrapMode::Truncate),
                                (cell.right() - text.x - 4.).max(0.),
                                FontId::proportional(size),
                            );
                    painter.galley(pos, galley, color);
                }
                let response = response.on_hover_text(format!(
                    "{} · {:?} · {:.0}%",
                    pane.layer_name(),
                    current.blend,
                    current.opacity * 100.
                ));
                if response.clicked() {
                    self.selected_pane = i;
                    self.studio.fx_target = Some(i);
                    self.studio.inspecting_mix = true;
                    self.inspecting_macro = None;
                    self.inspecting_signal = false;
                }
                if response.double_clicked() {
                    self.inspect_panel(i);
                }
                crate::dropdown::context_popup(ui, egui::Popup::context_menu(&response)).show(
                    |ui| {
                        if ui.button("Rename channel…").clicked() {
                            self.begin_channel_rename(i);
                            ui.close();
                        }
                    },
                );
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
                self.inspect_mix(Some(selected));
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

//! Editor-only navigation. Scene data stays in the same project and preset paths.
use super::*;
use crate::{colors::Palette, scenes::Action};

struct Import {
    project: u64,
    scene: u64,
    pane: String,
    result: std::sync::mpsc::Receiver<Result<crate::modules::ImageAsset, String>>,
}

pub(super) struct Studio {
    import: Option<Import>,
    pub inspecting_mix: bool,
    pub rename_channel: Option<(String, String, bool)>,
    pub master_view: bool,
    pub master_pane: Option<Edge>,
    pub pane_views: std::collections::BTreeMap<usize, pane_menu::PaneContent>,
    pub master_preview: Option<crate::output::Window>,
    pub pane_previews: std::collections::BTreeMap<usize, crate::output::Window>,
    pub master_fraction: f32,
    pub scenes: bool,
    pub mixer: bool,
    pub fx_target: Option<usize>,
    pub learn: Option<(Option<usize>, u64)>,
    pub serial: Option<u64>,
    gradient: Palette,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            import: None,
            inspecting_mix: false,
            rename_channel: None,
            master_view: false,
            master_pane: None,
            pane_views: Default::default(),
            master_preview: None,
            pane_previews: Default::default(),
            master_fraction: 0.5,
            scenes: false,
            mixer: false,
            fx_target: None,
            learn: None,
            serial: None,
            gradient: Palette::Aurora,
        }
    }
}

impl SymphosApp {
    pub(super) fn poll_layer_image(&mut self) {
        let Some(task) = self.studio.import.take() else {
            return;
        };
        if task.project != self.media_browser.scope {
            return;
        }
        let result = match task.result.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.studio.import = Some(task);
                return;
            }
            Err(_) => Err("Image import stopped.".into()),
        };
        match result {
            Ok(image) => {
                crate::media::remember(&mut self.scenes.media, image.clone());
                if task.scene == self.scenes.active_scene
                    && let Some(index) = self
                        .panes
                        .iter()
                        .position(|p| p.instance_id() == task.pane && p.layer.is_some())
                {
                    self.begin_edit(true);
                    self.panes[index].layer_image = Some(image);
                    self.finish_edit();
                }
            }
            Err(e) => self.storage.notice = Some(e),
        }
    }

    pub(super) fn layer_source(&mut self, ui: &mut egui::Ui, i: usize) {
        let pane = &self.panes[i];
        let id = pane.instance_id().to_owned();
        let previous = pane.layer_image.clone();
        let mut next = previous.clone();
        let mut upload = false;
        ui.horizontal(|ui| {
            ui.weak("Source");
            crate::dropdown::ComboBox::from_id_salt("layer-source")
                .width(ui.available_width())
                .selected_text(
                    previous
                        .as_ref()
                        .map_or_else(|| pane.visualizer_name(), |image| image.name().into()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut next, None, pane.display_name());
                    ui.separator();
                    ui.weak("Project images");
                    for entry in crate::media::entries(&self.scenes, &self.panes) {
                        ui.selectable_value(
                            &mut next,
                            Some(entry.image.clone()),
                            entry.image.name(),
                        );
                    }
                    if ui
                        .add_enabled(
                            self.studio.import.is_none(),
                            egui::Button::new("Upload image…"),
                        )
                        .clicked()
                    {
                        upload = true;
                        ui.close();
                    }
                });
        });
        if next != previous {
            self.panes[i].layer_image = next;
            if self.studio.import.as_ref().is_some_and(|t| t.pane == id) {
                self.studio.import = None;
            }
        }
        if upload {
            match crate::modules::choose_image() {
                Ok(Some(path)) => {
                    let (send, result) = std::sync::mpsc::sync_channel(1);
                    self.studio.import = Some(Import {
                        project: self.media_browser.scope,
                        scene: self.scenes.active_scene,
                        pane: id,
                        result,
                    });
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let _ = send.send(crate::modules::ImageAsset::import(&path));
                        ctx.request_repaint();
                    });
                }
                Ok(None) => {}
                Err(e) => self.storage.notice = Some(e),
            }
        }
        if self.studio.import.is_some() {
            ui.weak("Importing image…");
        }
    }

    pub(super) fn output_window_toggle(&mut self, ui: &mut egui::Ui) {
        let open = self.output.is_open();
        let label = if open { "Close output" } else { "Open output" };
        let enabled = open || self.tiles.is_some();
        let width = ui.available_width().clamp(26., 112.);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 26.), Sense::click());
        let fill = if open {
            self.theme.selection
        } else if response.hovered() && enabled {
            self.theme.card
        } else {
            self.theme.panel
        };
        let ink = if enabled {
            self.theme.foreground
        } else {
            self.theme.muted
        };
        ui.painter().rect_filled(rect, 4., fill);
        ui.painter().rect_stroke(
            rect,
            4.,
            Stroke::new(
                1.,
                if open {
                    self.theme.accent
                } else {
                    self.theme.muted.gamma_multiply(0.45)
                },
            ),
            egui::StrokeKind::Inside,
        );
        let icon = Rect::from_center_size(
            Pos2::new(rect.left() + 13., rect.center().y),
            Vec2::splat(20.),
        );
        icons::paint(ui, icon, Icon::Monitor, ink);
        if width >= 93. {
            ui.painter().text(
                Pos2::new(rect.left() + 27., rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                FontId::proportional(11.),
                ink,
            );
        }
        let response = response.on_hover_text(if open { "Close the separate Output Window" } else { "Open the Master output in a separate window. Move it to a second display; press F for fullscreen." });
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, open, label)
        });
        #[cfg(test)]
        ui.data_mut(|d| {
            d.insert_temp(
                egui::Id::new(("test-output-window", self.studio.inspecting_mix)),
                rect,
            )
        });
        if enabled && response.clicked() {
            self.output.toggle(&self.panes[self.selected_pane]);
        }
    }

    pub(super) fn colors_drawer(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let (mut body, close) = workspace_ui::browser_frame(ui, rect, &self.theme, "Gradients");
        if close {
            self.manager.library_open = false;
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut body, |ui| {
                egui::Frame::new()
                    .inner_margin(10)
                    .show(ui, |ui| self.color_controls(ui));
            });
    }

    fn color_controls(&mut self, ui: &mut egui::Ui) {
        let ids = self.open_panes();
        let current = self.selected_pane;
        let mut target = current;
        let label = |i: usize| format!("{} · {}", i + 1, self.panes[i].display_name());
        if !ids.is_empty() {
            crate::dropdown::ComboBox::from_id_salt("palette-target")
                .width(ui.available_width())
                .selected_text(label(target))
                .show_ui(ui, |ui| {
                    for &i in &ids {
                        ui.selectable_value(&mut target, i, label(i));
                    }
                });
        }
        self.selected_pane = target;
        let palette = ids
            .contains(&target)
            .then(|| self.panes[target].current_palette())
            .flatten();
        let mut draft = palette.unwrap_or(self.studio.gradient);
        if palette.is_none() {
            ui.weak(if ids.is_empty() {
                "Create a palette for your next visualizer."
            } else {
                "This shader uses authored colors. You can still create a saved palette."
            });
        }
        let apply = ui.add_enabled(!ids.is_empty(), egui::Button::new("Apply to all panes"));
        if apply
            .on_hover_text("Copy these colors to every compatible visualizer in this scene.")
            .clicked()
        {
            for &i in &ids {
                self.panes[i].apply_palette(draft);
            }
        }
        ui.separator();
        ui.push_id(
            (
                "palette",
                self.scenes.active_scene,
                self.panes[target].instance_id(),
                self.panes[target].kind as usize,
            ),
            |ui| draft.editor(ui, true),
        );
        if palette.is_some_and(|old| old != draft) {
            self.panes[target].apply_palette(draft);
        }
        self.studio.gradient = draft;
    }

    pub(super) fn scenes_dock(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let gaps = self.appearance.show_panel_gaps;
        let panel = rect.shrink2(Vec2::new(0., workspace_ui::dock_inset(gaps)));
        ui.painter()
            .rect_filled(panel, if gaps { 7. } else { 0. }, self.theme.navigation);
        let content = panel.shrink(9.);
        let mut body = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("scenes-dock")
                .max_rect(content),
        );
        body.set_clip_rect(content.intersect(ui.clip_rect()));
        workspace_ui::sidebar_style(&mut body, &self.theme);
        workspace_ui::dock_style(&mut body);
        body.spacing_mut().item_spacing = Vec2::new(5., 6.);
        self.scene_library.ensure_loaded(&self.storage.dir);
        let room = self.scenes.scenes.len() < crate::scenes::MAX_SCENES;
        let mut action = None;
        body.horizontal(|ui| {
            ui.menu_button("•••", |ui| {
                if ui
                    .add_enabled(room, egui::Button::new("New scene"))
                    .clicked()
                {
                    action = Some(Action::New);
                    ui.close();
                }
                if ui
                    .add_enabled(room, egui::Button::new("Duplicate scene"))
                    .clicked()
                {
                    action = Some(Action::Duplicate);
                    ui.close();
                }
                if ui.button("Rename scene…").clicked() {
                    self.scene_browser.rename_current(&self.scenes);
                    ui.close();
                }
                if ui.button("Save to library…").clicked() {
                    action = Some(Action::SavePreset);
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.scenes.scenes.len() > 1,
                        egui::Button::new("Delete scene…"),
                    )
                    .clicked()
                {
                    self.scene_browser.delete_current(&self.scenes);
                    ui.close();
                }
                ui.separator();
                ui.menu_button("Performance looks", |ui| self.performance_looks(ui));
            })
            .response
            .on_hover_text("Scene actions");
            if ui
                .button("Library")
                .on_hover_text("Browse saved scenes")
                .clicked()
            {
                action = Some(Action::Library);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.output.follow {
                    let label = |s: f32| {
                        if s == 0. {
                            "Cut".to_owned()
                        } else {
                            format!("Fade · {s} s")
                        }
                    };
                    crate::dropdown::ComboBox::from_id_salt("launch-transition")
                        .width(106.)
                        .selected_text(label(self.output.fade_seconds))
                        .show_ui(ui, |ui| {
                            for s in [0., 0.25, 0.5, 1., 2.] {
                                ui.selectable_value(&mut self.output.fade_seconds, s, label(s));
                            }
                        });
                    if ui.available_width() > 54.
                        && let Some(scene) = self.scenes.current()
                    {
                        ui.add(
                            egui::Label::new(
                                RichText::new(scene.display_name()).color(self.theme.accent),
                            )
                            .truncate(),
                        );
                    }
                } else {
                    if ui
                        .add_enabled(!self.recording.active(), egui::Button::new("Follow scene"))
                        .on_hover_text(
                            "Pinned output stops on scene change. Follow the active scene instead.",
                        )
                        .clicked()
                    {
                        self.output.follow = true;
                    }
                    ui.add(
                        egui::Label::new(RichText::new("Output pinned").color(self.theme.warning))
                            .truncate(),
                    )
                    .on_hover_text("Pinned output stops on scene change.");
                }
            });
        });
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut body, |ui| {
                let cols = ((ui.available_width() + 1.) / 126.).round().clamp(2., 8.) as usize;
                if let Some(launch) = self.scene_library.launch_grid(ui, &self.scenes, cols) {
                    action = Some(launch);
                }
            });
        if let Some(a) = action {
            self.pending_scene = Some(a);
        }
    }

    fn performance_looks(&mut self, ui: &mut egui::Ui) {
        for (index, label) in ["A", "B"].iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let saved = self.scene_macros.snapshots.looks[index].is_some();
                if ui
                    .button(format!("Capture {label}"))
                    .on_hover_text("Save Master, effects, macros and layer settings.")
                    .clicked()
                {
                    self.scene_macros.capture_mix(index, &self.panes);
                }
                if ui
                    .add_enabled(saved, egui::Button::new(format!("Recall {label}")))
                    .clicked()
                {
                    self.scene_macros.recall_mix(index, &mut self.panes);
                }
            });
        }
        let matched = self.scene_macros.snapshots.matched();
        let mut t = self.scene_macros.snapshots.position;
        ui.horizontal(|ui| {
            ui.label("A ↔ B");
            ui.spacing_mut().slider_width = (ui.available_width() - 8.0).clamp(40.0, 260.0);
            if ui
                .add_enabled(
                    matched > 0,
                    egui::Slider::new(&mut t, 0.0..=1.0).show_value(false),
                )
                .on_hover_text(format!(
                    "Morph {matched} shared controls. Capture A, adjust controls, then capture B."
                ))
                .changed()
            {
                self.scene_macros.morph_mix(t, &mut self.panes);
            }
        });
    }
}

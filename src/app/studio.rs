//! Editor-only navigation. Scene data stays in the same project and preset paths.
use super::*;
use crate::{
    colors::Palette,
    scenes::{
        Action,
        library::{Command, Selection},
    },
};

struct Import {
    project: u64,
    scene: u64,
    pane: String,
    result: std::sync::mpsc::Receiver<Result<crate::modules::ImageAsset, String>>,
}

pub(super) struct Studio {
    import: Option<Import>,
    pub rack_only: bool,
    pub master_view: bool,
    pub master_pane: Option<Edge>,
    pub pane_views: std::collections::BTreeMap<usize, pane_menu::PaneContent>,
    pub master_preview: Option<crate::output::Window>,
    pub pane_previews: std::collections::BTreeMap<usize, crate::output::Window>,
    pub master_fraction: f32,
    pub modulation: bool,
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
            rack_only: false,
            master_view: false,
            master_pane: None,
            pane_views: Default::default(),
            master_preview: None,
            pane_previews: Default::default(),
            master_fraction: 0.5,
            modulation: false,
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
                .selected_text(pane.layer_name())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut next, None, pane.kind.label());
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

    pub(super) fn view_switch(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.x = 2.;
        ui.selectable_value(&mut self.studio.master_view, false, "Panes")
            .on_hover_text("Arrange and edit individual sources");
        let master = ui
            .selectable_value(&mut self.studio.master_view, true, "Master")
            .on_hover_text("View the final composition. Open Mixer below to adjust its channels.");
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::new("test-master-view"), master.rect));
        if master.clicked() && self.tiles.is_none() {
            self.studio.master_view = false;
        }
    }

    pub(super) fn output_window_toggle(&mut self, ui: &mut egui::Ui) {
        ui.add_enabled_ui(self.output.is_open() || self.tiles.is_some(), |ui| {
            let open = self.output.is_open();
            let label = if open {
                "Close Output Window"
            } else {
                "Open Output Window"
            };
            let response = icons::toolbar_toggle(
                ui,
                Icon::Monitor,
                open,
                26.,
                if open {
                    "Close the separate Output Window"
                } else {
                    "Open a separate Output Window for a second screen. Press F to make it fullscreen."
                },
            )
            .on_hover_text(label);
            response.widget_info(|| egui::WidgetInfo::selected(
                egui::WidgetType::Button, response.enabled(), open, label,
            ));
            if response.clicked() {
                self.output.toggle(&self.panes[self.selected_pane]);
            }
        });
    }

    pub(super) fn mixer_output_controls(&mut self, ui: &mut egui::Ui) {
        self.output_window_toggle(ui);
        if ui.button("Output Settings…").clicked() {
            self.output.settings_open = true;
        }
    }

    pub(super) fn colors_drawer(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let (mut body, close) = workspace_ui::browser_frame(ui, rect, &self.theme, "Colors");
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
        let label = |i: usize| format!("{} · {}", i + 1, self.panes[i].kind.label());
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

    pub(super) fn scenes_drawer(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let (mut body, close) = workspace_ui::browser_frame(ui, rect, &self.theme, "Scenes");
        if close {
            self.manager.library_open = false;
        }
        self.scene_library.ensure_loaded(&self.storage.dir);
        let mut load = None;
        let mut action = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut body, |ui| {
                egui::Frame::new().inner_margin(9).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5., 5.);
                    let active = self.scenes.active_scene;
                    let room = self.scenes.scenes.len() < crate::scenes::MAX_SCENES;
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(room, egui::Button::new("+ New")).clicked() {
                            action = Some(Action::New);
                        }
                        if ui
                            .add_enabled(room, egui::Button::new("Duplicate"))
                            .clicked()
                        {
                            action = Some(Action::Duplicate);
                        }
                        if ui.button("Library").clicked() {
                            action = Some(Action::Library);
                        }
                    });
                    if !self.output.follow {
                        ui.colored_label(
                            self.theme.warning,
                            "Pinned output stops on scene change.",
                        );
                        if ui
                            .add_enabled(
                                !self.recording.active(),
                                egui::Button::new("Follow active scene"),
                            )
                            .clicked()
                        {
                            self.output.follow = true;
                        }
                    } else {
                        let label = |s: f32| {
                            if s == 0. {
                                "Cut".to_owned()
                            } else {
                                format!("Fade · {s} s")
                            }
                        };
                        ui.horizontal(|ui| {
                            ui.weak("Transition");
                            crate::dropdown::ComboBox::from_id_salt("launch-transition")
                                .width(ui.available_width())
                                .selected_text(label(self.output.fade_seconds))
                                .show_ui(ui, |ui| {
                                    for s in [0., 0.25, 0.5, 1., 2.] {
                                        ui.selectable_value(
                                            &mut self.output.fade_seconds,
                                            s,
                                            label(s),
                                        );
                                    }
                                });
                        });
                    }
                    ui.separator();
                    let mut position = 0;
                    for (i, s) in self.scenes.scenes.iter().enumerate() {
                        let live = s.id == active;
                        if live {
                            position = i;
                        }
                        let (row, r) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 38.),
                            Sense::click(),
                        );
                        let paint = ui.painter_at(row);
                        let accent = self.theme.accent;
                        let bg = if live {
                            self.theme.navigation.lerp_to_gamma(accent, 0.2)
                        } else if r.hovered() {
                            self.theme.card
                        } else {
                            self.theme.navigation
                        };
                        paint.rect_filled(row, 3., bg);
                        let color = if live { accent } else { self.theme.muted };
                        icons::paint(
                            ui,
                            Rect::from_center_size(
                                row.left_center() + egui::vec2(14., 0.),
                                Vec2::splat(20.),
                            ),
                            Icon::Play,
                            color,
                        );
                        paint.text(
                            row.left_center() + egui::vec2(28., 0.),
                            egui::Align2::LEFT_CENTER,
                            format!("{:02}", i + 1),
                            FontId::monospace(11.),
                            color,
                        );
                        paint.text(
                            row.left_center() + egui::vec2(52., 0.),
                            egui::Align2::LEFT_CENTER,
                            s.display_name(),
                            FontId::proportional(13.),
                            self.theme.foreground,
                        );
                        if r.on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(format!("Launch {}\n{}", s.name, s.note))
                            .clicked()
                        {
                            action = Some(Action::Switch(s.id));
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        for (icon, enable, step, hint) in [
                            (Icon::LayerUp, position > 0, -1, "Move earlier"),
                            (
                                Icon::LayerDown,
                                position + 1 < self.scenes.scenes.len(),
                                1,
                                "Move later",
                            ),
                        ] {
                            if ui
                                .add_enabled_ui(enable, |ui| {
                                    icons::sized_button(ui, icon, false, 22., hint)
                                })
                                .inner
                                .clicked()
                            {
                                action = Some(Action::Move(active, step));
                            }
                        }
                        if ui.button("Rename").clicked() {
                            self.scene_browser.rename_current(&self.scenes);
                        }
                        if ui
                            .add_enabled(self.scenes.scenes.len() > 1, egui::Button::new("Delete…"))
                            .clicked()
                        {
                            self.scene_browser.delete_current(&self.scenes);
                        }
                    });
                    ui.small(
                        "Changes stay with each scene. Save the project to keep the whole set.",
                    );
                    ui.separator();
                    if ui
                        .add_sized(
                            [ui.available_width(), 26.],
                            egui::Button::new("Save scene as preset…"),
                        )
                        .clicked()
                    {
                        action = Some(Action::SavePreset);
                    }
                    ui.add_enabled_ui(room, |ui| {
                        ui.menu_button("New scene from preset…", |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(320.)
                                .show(ui, |ui| {
                                    for p in &self.scene_library.presets.entries {
                                        if ui.button(&p.name).clicked() {
                                            load = Some(Command::Load(Selection::Preset(p.id)));
                                            ui.close();
                                        }
                                    }
                                    ui.weak("Factory scenes");
                                    for (i, p) in crate::scenes::packs::all().iter().enumerate() {
                                        if ui.button(p.name).on_hover_text(p.description).clicked()
                                        {
                                            load = Some(Command::Factory(i));
                                            ui.close();
                                        }
                                    }
                                });
                        });
                    });
                    if ui
                        .button("Visual presets…")
                        .on_hover_text("Apply a saved visual preset to the current scene")
                        .clicked()
                    {
                        action = Some(Action::Presets);
                    }
                    ui.collapsing("Performance looks", |ui| self.performance_looks(ui));
                });
            });
        if let Some(cmd) = load {
            self.scene_library_command(cmd);
        }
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

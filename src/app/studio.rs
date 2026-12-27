//! Editor-only navigation. Scene data stays in the same project and preset paths.
use super::*;
use crate::{colors::Palette, scenes::Action};

struct Import {
    project: u64,
    scene: u64,
    pane: String,
    result: std::sync::mpsc::Receiver<Result<crate::modules::ImageAsset, String>>,
}

/// Local workspace choices survive switching docks without entering a scene snapshot.
pub(super) struct SessionDock {
    pub open: bool,
    pub scenes: bool,
    pub mixer: bool,
    pub inputs: bool,
    pub mixer_previews: bool,
}

impl Default for SessionDock {
    fn default() -> Self {
        Self {
            open: false,
            scenes: true,
            mixer: true,
            inputs: true,
            mixer_previews: false,
        }
    }
}

impl SessionDock {
    const MIN_TRAVEL: f32 = 80.;
    const MAX_TRAVEL: f32 = 200.;
    const FOLDED_HEADER: f32 = 42.;

    pub fn scenes_visible(&self) -> bool {
        self.open && self.scenes
    }
    pub fn mixer_visible(&self) -> bool {
        self.open && self.mixer
    }
    pub fn mixer_previews_visible(&self) -> bool {
        self.mixer_visible() && self.mixer_previews
    }

    // Each input row uses 22 points plus spacing. A compact mixer has three
    // such rows; vertical faders get their own travel above the value row.
    pub fn compact_height(&self) -> f32 {
        let inputs = if self.inputs { 24. } else { 0. };
        let mixer = if self.mixer { 74. } else { 0. };
        let previews = if self.mixer_previews_visible() {
            52.
        } else {
            0.
        };
        inputs + mixer + previews
    }

    pub fn vertical_faders(&self, height: f32) -> bool {
        self.mixer && height >= self.compact_height() + Self::MIN_TRAVEL
    }

    fn strip_height(&self, content_height: f32) -> f32 {
        let compact = self.compact_height();
        // Leave room for the header, eight text rows and the Add row footer
        // (or several thumbnail rows) before expanding the faders.
        let grid = 30. + 8. * 26. + 26.;
        let available = content_height - grid - 2.;
        if self.vertical_faders(available) {
            available.min(compact + Self::MAX_TRAVEL)
        } else {
            compact
        }
    }

    // Folding the grid preserves the size of the other sections.
    pub fn collapsed_height(&self, gaps: bool, expanded_height: f32) -> f32 {
        let inset = if gaps {
            2. * (workspace_ui::dock_inset(true) + 1.)
        } else {
            0.
        };
        (Self::FOLDED_HEADER + self.strip_height(expanded_height - inset)).max(74.) + inset
    }

    fn section_rail(&mut self, ui: &mut egui::Ui, rail: Rect, theme: &AppTheme) {
        let step = (rail.height() / 3.).min(24.);
        for (index, (label, icon, shown)) in [
            ("Scenes", Icon::GridView, &mut self.scenes),
            ("Inputs", Icon::Waveform, &mut self.inputs),
            ("Mixer", Icon::Mixer, &mut self.mixer),
        ]
        .into_iter()
        .enumerate()
        {
            let center = rail.center_bottom() - Vec2::Y * (2.5 - index as f32) * step;
            let rect = Rect::from_center_size(center, Vec2::splat(step.min(22.)));
            let mut response = ui.interact(
                rect,
                ui.id().with(("session-section", label)),
                Sense::click(),
            );
            if response.clicked() {
                *shown = !*shown;
                response.mark_changed();
                ui.ctx().request_repaint();
            }
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *shown, label)
            });
            let hover = response.hovered() || response.has_focus();
            if hover || *shown {
                let tint = if *shown {
                    theme.accent
                } else {
                    theme.foreground
                };
                ui.painter().circle_filled(
                    center,
                    10.,
                    tint.gamma_multiply(if hover { 0.23 } else { 0.12 }),
                );
            }
            icons::browser_icon(
                ui,
                rect,
                icon,
                if *shown {
                    theme.accent
                } else if hover {
                    theme.foreground
                } else {
                    theme.muted
                },
            );
            #[cfg(test)]
            ui.data_mut(|d| d.insert_temp(egui::Id::new(("session-section", label)), rect));
            response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .help_text(format!("{} {label}", if *shown { "Hide" } else { "Show" }));
        }
    }
}

pub(super) struct Studio {
    pub remote: super::remote::Remote,
    pub transport: super::transport::Transport,
    import: Option<Import>,
    pub inspecting_mix: bool,
    pub instrument_macros: bool,
    pub output_panel: Option<OutputPanel>,
    pub inspecting_scene: bool,
    pub solo_clip: Option<usize>,
    pub clips: super::scene_clips::LiveClips,
    pub rename_channel: Option<(String, String, bool)>,
    pub master_view: bool,
    pub master_pane: Option<Edge>,
    pub pane_views: std::collections::BTreeMap<usize, pane_menu::PaneContent>,
    pub master_preview: Option<crate::output::Window>,
    pub pane_previews: std::collections::BTreeMap<usize, crate::output::Window>,
    pub master_fraction: f32,
    pub session: SessionDock,
    pub fx_target: Option<usize>,
    pub learn: Option<(Option<usize>, u64)>,
    pub serial: Option<u64>,
    gradient: Palette,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            remote: Default::default(),
            transport: Default::default(),
            import: None,
            inspecting_mix: false,
            instrument_macros: false,
            output_panel: None,
            inspecting_scene: false,
            solo_clip: None,
            clips: Default::default(),
            rename_channel: None,
            master_view: false,
            master_pane: None,
            pane_views: Default::default(),
            master_preview: None,
            pane_previews: Default::default(),
            master_fraction: 0.5,
            session: Default::default(),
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
            |ui| {
                let (cursor, query) = self.manager.gradient_browser();
                cursor.begin();
                draft.editor(ui, true, Some((cursor, query)));
                cursor.finish(ui.ctx());
            },
        );
        if palette.is_some_and(|old| old != draft) {
            self.panes[target].apply_palette(draft);
        }
        self.studio.gradient = draft;
    }

    pub(super) fn session_dock(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let gaps = self.appearance.show_panel_gaps;
        let panel = rect.shrink2(Vec2::new(0., workspace_ui::dock_inset(gaps)));
        if panel.width() < 120. || panel.height() < 42. {
            return;
        }
        ui.painter()
            .rect_filled(panel, if gaps { 7. } else { 0. }, self.theme.navigation);
        let mut content = panel.shrink(if gaps { 1. } else { 0. });
        let rail = Rect::from_min_max(content.right_top() - Vec2::X * 28., content.max);
        content.max.x = rail.left();
        ui.painter().vline(
            rail.left(),
            rail.y_range(),
            Stroke::new(1., pane_border_color(&self.theme, false)),
        );
        self.studio.session.section_rail(ui, rail, &self.theme);
        self.scenes_dock(ui, content);
        if gaps {
            paint_pane_frame(ui, panel, &self.theme, false);
        }
    }

    fn scenes_dock(&mut self, ui: &mut egui::Ui, mut content: Rect) {
        let mixer = self.studio.session.mixer;
        let scenes = self.studio.session.scenes;
        let height = if scenes {
            self.studio.session.strip_height(content.height())
        } else {
            content.height() - SessionDock::FOLDED_HEADER
        };
        let min_grid = if scenes { 62. } else { 40. };
        let strips = Rect::from_min_max(
            Pos2::new(
                content.left(),
                (content.bottom() - height).max(content.top() + min_grid + 2.),
            ),
            content.max,
        );
        if strips.is_positive() {
            content.max.y = strips.top() - 2.;
        }
        if mixer {
            self.ensure_mix_layers();
        }
        if content.width() < 120. || content.height() < 38. {
            return;
        }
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
        self.ensure_launcher();
        let mut action = None;
        use crate::workspace_ui::DragPayload;
        let drag = egui::DragAndDrop::payload::<DragPayload>(ui.ctx());
        self.scene_library.dragged_kind = match drag.as_deref() {
            Some(DragPayload::Component(kind)) => Some(*kind),
            Some(DragPayload::Preset(id)) => self
                .storage
                .presets
                .iter()
                .find(|p| p.id == *id)
                .and_then(|p| match &p.content {
                    PresetContent::Component(settings) => Some(settings.kind()),
                    _ => None,
                }),
            _ => None,
        };
        let original_view = self.scene_library.view;
        let selection = &self.scene_library.clips.ids;
        let count = selection.len();
        let target = selection.last().copied().filter(|_| scenes);
        let menu_rect = Rect::from_min_size(
            content.right_top() - Vec2::new(26., 0.),
            Vec2::new(26., 28.),
        );
        let columns = self.scenes.launcher.as_ref().unwrap().tracks.len();
        let adding = columns < MAX_PANES && self.scene_library.dragged_kind.is_some();
        let menu = body.new_child(
            egui::UiBuilder::new()
                .max_rect(menu_rect)
                .id_salt("scene-settings"),
        );
        let menu_response = menu.interact(
            menu_rect,
            menu.id().with("button"),
            if adding {
                Sense::hover()
            } else {
                Sense::click()
            },
        );
        crate::dropdown::context_popup(&menu, egui::Popup::menu(&menu_response)).show(|ui| {
            if scenes {
                self.scene_library.view_menu(ui);
            }
            ui.checkbox(&mut self.studio.session.mixer_previews, "Mixer previews")
                .on_hover_text("Show live preview monitors above the mixer controls");
            ui.separator();
            if let Some(target) = target {
                if ui.button("Duplicate selected").clicked() {
                    action = Some(Action::Clip(target, crate::scenes::ClipCommand::Duplicate));
                    ui.close();
                }
                if count == 1 && ui.button("Rename clip").clicked() {
                    action = Some(Action::Clip(target, crate::scenes::ClipCommand::Rename));
                    ui.close();
                }
                if ui.button("Delete selected").clicked() {
                    action = Some(Action::Clip(target, crate::scenes::ClipCommand::Delete));
                    ui.close();
                }
                ui.separator();
            }
            if ui
                .add_enabled(
                    self.tiles.is_some(),
                    egui::Button::new("Capture selected pane"),
                )
                .clicked()
            {
                let grid = self.scenes.launcher.as_ref().unwrap();
                let c = grid
                    .column(self.panes[self.selected_pane].instance_id())
                    .unwrap_or(grid.tracks.len());
                if c < MAX_PANES {
                    action = grid
                        .free(c, 0)
                        .map(|s| Action::Capture(Some(self.selected_pane), s));
                }
                ui.close();
            }
            if ui
                .button("Save layout preset…")
                .on_hover_text("Save the complete scene layout and its mappings to the library.")
                .clicked()
            {
                action = Some(Action::SavePreset);
                ui.close();
            }
            ui.separator();
            ui.menu_button("Performance looks", |ui| self.performance_looks(ui));
            if !self.output.follow {
                ui.separator();
                if ui
                    .add_enabled(!self.recording.active(), egui::Button::new("Follow scene"))
                    .clicked()
                {
                    self.output.follow = true;
                    ui.close();
                }
            }
        });
        let grid = self.scenes.launcher.as_ref().unwrap();
        let visible_panes = if self.studio.master_view {
            Vec::new()
        } else {
            self.canvas_layout()
                .map_or_else(Vec::new, |tree| tree.ids())
        };
        let headers = grid
            .tracks
            .iter()
            .enumerate()
            .map(|(c, track)| {
                let pane = self.track_pane(c);
                let name = pane
                    .map(|i| self.panes[i].display_name().into_owned())
                    .unwrap_or_else(|| {
                        grid.kind(c)
                            .map_or_else(|| "Empty".into(), |k| k.label().to_owned())
                    });
                crate::scenes::library::TrackHeader {
                    visible: pane.is_some_and(|i| {
                        visible_panes.iter().any(|&slot| {
                            self.pane_content(slot) == pane_menu::PaneContent::Visualizer(i)
                        })
                    }),
                    frozen: pane.is_some_and(|i| self.panes[i].is_frozen()),
                    pane,
                    name,
                    color: self.clip_track_color(track, pane),
                }
            })
            .collect::<Vec<_>>();
        self.scene_library.queued_row = self.studio.transport.queued_row();
        self.scene_library.queued = self.studio.transport.queued(grid);
        let selected = self.scene_library.clips.ids.clone();
        let (grid_action, columns) = self.scene_library.launch_grid(
            &mut body,
            grid,
            &headers,
            self.mixer_color(None),
            scenes,
        );
        if let Some(a) = grid_action {
            action = Some(a);
        } else if selected != self.scene_library.clips.ids
            && !self.scene_library.clips.ids.is_empty()
        {
            self.inspect_scene();
        }
        if !adding {
            let master = self.mixer_color(None);
            let ink = if master.intensity() > 0.43 {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            let painter = menu.painter();
            painter.rect_filled(menu_rect, 0., master);
            if menu_response.hovered() {
                painter.rect_filled(menu_rect, 0., ink.gamma_multiply(0.12));
            }
            for i in [-1., 0., 1.] {
                painter.circle_filled(menu_rect.center() + Vec2::new(i * 4., 0.), 1.1, ink);
            }
            menu_response.on_hover_text("Scene actions and clip view");
        }
        if strips.is_positive()
            && let Some(columns) = columns
        {
            self.session_strips(ui, strips, columns, &headers);
        }
        if original_view != self.scene_library.view
            && let Ok(bytes) = serde_json::to_vec(&self.scene_library.view)
            && let Err(error) =
                workspace::atomic_write(&self.storage.dir.join("launcher-view.json"), &bytes)
        {
            self.storage.notice = Some(format!("Could not save clip view preference · {error}"));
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

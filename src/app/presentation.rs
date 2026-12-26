//! The editor, audience viewport and movie all see the same program frame.
use super::*;
use crate::layers::{self, Layer};
use crate::recording::render::Scene;

impl SymphosApp {
    pub(super) fn program_sources(
        &self,
        ids: &[usize],
        follow: bool,
        source: Option<usize>,
    ) -> (Vec<usize>, Option<usize>) {
        let mut stack = if follow {
            layers::stack(&self.panes, ids)
        } else {
            Vec::new()
        };
        // Resolve routing first. Blanking the last layer must not switch to a fallback pane.
        let single = source.filter(|&i| stack.is_empty() && !self.track_blank(i));
        stack.retain(|&i| !self.track_blank(i));
        (stack, single)
    }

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
        let mut mirrored: std::collections::BTreeSet<_> = self
            .studio
            .pane_views
            .iter()
            .filter_map(|(slot, view)| match *view {
                pane_menu::PaneContent::Visualizer(source)
                    if editor_visible
                        && ids.contains(slot)
                        && ids.contains(&source)
                        && !self.track_blank(source) =>
                {
                    Some(source)
                }
                _ => None,
            })
            .collect();
        // Keep a previous frame available for crossfades, even without an
        // audience window. Reuse a mix texture whenever one already exists.
        if editor_visible && let Some(grid) = &self.scenes.launcher {
            for (column, track) in grid.tracks.iter().enumerate() {
                if !track.pane_hidden
                    && !track.blank
                    && (0..grid.display_rows()).any(|r| {
                        grid.at_slot(crate::scenes::launcher::cell(column, r))
                            .is_some_and(|clip| {
                                clip.launch.animation.is_none()
                                    && clip.fade_seconds.unwrap_or(self.output.fade_seconds) > 0.
                            })
                    })
                    && let Some(i) = ids
                        .iter()
                        .find(|&&i| self.panes[i].instance_id() == track.pane)
                {
                    mirrored.insert(*i);
                }
            }
        }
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
        let large = editor_visible
            && (self.studio.master_view
                || (self.studio.master_pane.is_some() && self.tiles.is_some())
                || master_in_pane);
        let clips = editor_visible
            && self.studio.scenes
            && !self.scene_library.open
            && self.panel_fullscreen.is_none()
            && self.scene_library.view == crate::scenes::library::GridView::Live;
        let master_visible = large || (editor_visible && self.studio.mixer);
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
            let (stack, single) = self.program_sources(
                &ids,
                true,
                layers::source(&self.panes, &ids, self.selected_pane),
            );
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
                let (stack, single) = self.program_sources(&ids, self.output.follow, index);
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
        self.render_clips(ctx, frame, clips, live);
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
}

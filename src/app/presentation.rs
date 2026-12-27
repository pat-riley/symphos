//! Share frames across matching monitors while keeping export routing independent.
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
        // Decide isolation before removing blank tracks. A soloed blank slot
        // must black out Master, never reveal the rest of the mix.
        let solo = |&i: &usize| self.panes[i].layer.is_some_and(|layer| layer.solo);
        if stack.iter().any(solo) {
            stack.retain(solo);
        }
        stack.retain(|&i| !self.track_blank(i));
        (stack, single)
    }

    pub(super) fn export_sources(&self, ids: &[usize]) -> (Vec<usize>, Option<usize>) {
        if self.recording.source.is_some() {
            return self.program_sources(ids, false, self.recording.source_index(&self.panes, ids));
        }
        // Match the first opening of Mixer without adding layers to the saved project.
        if ids.iter().all(|&i| self.panes[i].layer.is_none()) {
            return (
                ids.iter()
                    .copied()
                    .filter(|&i| !self.track_blank(i))
                    .collect(),
                None,
            );
        }
        self.program_sources(ids, true, None)
    }

    fn render_export(
        &mut self,
        ctx: &egui::Context,
        ids: &[usize],
        frame: &AnalysisFrame,
        visible: bool,
        live: bool,
        fps: u32,
    ) {
        if self.recording.source.is_some()
            && self.recording.source_index(&self.panes, ids).is_none()
        {
            // Never splice a different visualizer or the mix into a take.
            self.recording.reset_source();
        }
        if !visible && !self.recording.active() {
            self.recording.monitor = None;
            return;
        }

        let (stack, single) = self.export_sources(ids);
        let mut scene = Scene {
            panes: &mut self.panes,
            single,
            master: if self.recording.source.is_none() {
                self.scene_macros.master
            } else {
                Default::default()
            },
            layers: &stack,
            background: self.background,
        };
        self.recording
            .render(ctx, &mut scene, frame, &self.automatic_theme, live);
        if visible && self.recording.preview().is_none() {
            let size = self.recording.canvas();
            let native = self.recording.full_resolution();
            let monitor = self
                .recording
                .monitor
                .get_or_insert_with(|| Box::new(self.output.new_preview()));
            monitor.preview_fps = fps;
            monitor.full_resolution_shaders = native;
            monitor.preview_size = monitor.take_preview_size(size, false);
            monitor.render(
                &mut scene,
                frame,
                &self.automatic_theme,
                live,
                None,
                ctx.cumulative_frame_nr(),
            );
        } else {
            self.recording.monitor = None;
        }
    }

    pub(super) fn render_outputs(&mut self, ctx: &egui::Context, frame: &AnalysisFrame) {
        let ids = self.open_panes();
        // Master monitor selection should construct its layer list even when the
        // Mixer dock is closed; output is scene-based from the first frame.
        if self.studio.master_view
            || self.studio.master_pane.is_some()
            || self.studio.inspecting_mix
            || self.studio.session.mixer_visible()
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
        let aspect = self.recording.master_aspect();
        let master_in_pane = ids
            .iter()
            .any(|id| self.studio.pane_views.get(id) == Some(&pane_menu::PaneContent::Master));
        let large = editor_visible
            && (self.studio.master_view
                || (self.studio.master_pane.is_some() && self.tiles.is_some())
                || master_in_pane);
        let clips = editor_visible
            && self.studio.session.scenes_visible()
            && !self.scene_library.open
            && self.panel_fullscreen.is_none()
            && self.scene_library.view == crate::scenes::library::GridView::Live;
        let master_visible =
            large || (editor_visible && self.studio.session.mixer_previews_visible());
        if std::mem::take(&mut self.output.settings_open) {
            self.show_output_properties(ctx, OutputPanel::Display);
        }
        let fps = fps.max(self.output.target_fps());
        self.output.previewing = master_visible && self.output.follow;
        self.output.preview_fps = fps;
        self.output.preview_size = self.output.take_preview_size(aspect, large);

        // All display paths use the same current settings. Build the macro
        // bank once, before rendering; mirrors never evaluate it separately.
        for &i in &ids {
            self.panes[i].background = self.background;
            self.panes[i].set_scene_macros(&self.scene_macros);
        }
        self.render_export(
            ctx,
            &ids,
            frame,
            editor_visible
                && self.output_properties_visible(ctx)
                && self.studio.output_panel == Some(OutputPanel::Export),
            live,
            fps,
        );
        let master_movie = self
            .recording
            .preview()
            .filter(|_| self.recording.source.is_none());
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
                master_movie,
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
            if self.output.follow || index.is_some() {
                let (stack, single) = self.program_sources(&ids, self.output.follow, index);
                // A pinned audience and a standalone pane recording have different
                // finishing stages. Only share an actual Master composition.
                let shared = master_movie.filter(|_| {
                    self.output.follow
                        && single.is_none()
                        && (!self.output.is_open()
                            || self.output.canvas() == self.recording.canvas())
                });
                let mut scene = Scene {
                    panes: &mut self.panes,
                    single,
                    master: self.scene_macros.master,
                    layers: &stack,
                    background: self.background,
                };
                self.output.render(
                    &mut scene,
                    frame,
                    &self.automatic_theme,
                    live,
                    shared,
                    ui_frame,
                );
                if shared.is_some() {
                    self.output
                        .set_recording_metrics(self.recording.preview_metrics());
                }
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

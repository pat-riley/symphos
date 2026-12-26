//! A monitor sits alongside the scene tree, never inside it. In particular,
//! it cannot become a layer, audio target, recorded input or persisted sketch.
use super::*;

fn split(rect: Rect, edge: Edge, fraction: f32, gaps: bool) -> (Rect, Rect, workspace::Divider) {
    let axis = if matches!(edge, Edge::Top | Edge::Bottom) {
        Axis::Vertical
    } else {
        Axis::Horizontal
    };
    let tree = Tile::split(axis, fraction, Tile::Pane(0), Tile::Pane(1));
    let (leaves, mut dividers) = tree.geometry_with_gaps(rect, gaps);
    let master = usize::from(!matches!(edge, Edge::Left | Edge::Top));
    (leaves[1 - master].1, leaves[master].1, dividers.remove(0))
}

impl SymphosApp {
    pub(super) fn studio_canvas(&mut self, ui: &mut egui::Ui, rect: Rect, frame: &AnalysisFrame) {
        self.scene_library.canvas = Some(rect);
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::new("test-studio-canvas"), rect));
        if self.tiles.is_none() && self.studio.master_pane.is_none() {
            self.dashboard(ui, rect, frame);
            return;
        }
        // Pane drop targets consume egui's payload on release even when its
        // type differs. Remember a monitor drag before visiting those targets.
        let dragging_master = egui::DragAndDrop::payload::<workspace_ui::DragPayload>(ui.ctx())
            .is_some_and(|payload| matches!(*payload, workspace_ui::DragPayload::Mixer(None)));
        if self.studio.master_view {
            let preview = self
                .studio
                .master_preview
                .as_mut()
                .unwrap_or(&mut self.output);
            preview.note_preview(rect, ui.ctx().pixels_per_point(), self.recording.canvas());
            preview.monitor(ui, rect);
            let control =
                Rect::from_min_size(rect.right_top() + Vec2::new(-36.0, 8.0), Vec2::splat(28.0));
            let mut chrome = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("master-view-restore")
                    .max_rect(control),
            );
            chrome.set_clip_rect(rect.intersect(ui.clip_rect()));
            let response = icons::sized_button(
                &mut chrome,
                Icon::Restore,
                false,
                26.0,
                "Return to the pane layout · Esc",
            );
            #[cfg(test)]
            ui.data_mut(|d| {
                d.insert_temp(egui::Id::new("test-master-view-restore"), response.rect)
            });
            if response.clicked() {
                self.studio.master_view = false;
            } else if ui.rect_contains_pointer(rect) && ui.input(|i| i.pointer.any_click()) {
                self.inspect_mix(None);
            }
            if let Some(payload) = egui::DragAndDrop::payload::<workspace_ui::DragPayload>(ui.ctx())
                && let workspace_ui::DragPayload::Mixer(Some(source)) = *payload
                && ui.rect_contains_pointer(rect)
            {
                workspace_ui::drop_hint(
                    ui,
                    rect.shrink(4.),
                    "Return to channel panes",
                    self.theme.accent,
                );
                if ui.input(|i| i.pointer.any_released()) {
                    self.reveal_pane(source);
                    self.apply_pane_content(source, pane_menu::PaneContent::Visualizer(source));
                    egui::DragAndDrop::clear_payload(ui.ctx());
                }
            }
        } else if self.studio.master_pane.is_some() && self.canvas_layout().is_none() {
            // Hidden instruments still feed Master. Preserve the dock position
            // and split ratio for when a track is shown again.
            self.monitor_pane(ui, rect);
            if !dragging_master {
                self.empty_canvas_drop(ui, rect);
            }
        } else if let Some(edge) = self.studio.master_pane {
            let (panes, monitor, divider) = split(
                rect,
                edge,
                self.studio.master_fraction,
                self.appearance.show_panel_gaps,
            );
            self.scene_library.canvas = Some(panes);
            let selected = self.dashboard(ui, panes, frame);
            self.monitor_pane(ui, monitor);
            let r = ui
                .interact(
                    divider.interaction_rect(),
                    ui.id().with("master-divider"),
                    Sense::click_and_drag(),
                )
                .on_hover_and_drag_cursor(if divider.axis == Axis::Horizontal {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::ResizeVertical
                })
                .on_hover_text("Drag to resize the preview. Double-click for an even split.");
            if r.double_clicked() {
                self.studio.master_fraction = 0.5;
            } else if r.dragged() {
                self.studio.master_fraction =
                    divider.dragged_fraction(r.drag_delta()).clamp(0.1, 0.9);
            }
            if r.hovered() || r.dragged() {
                paint_resize_divider(ui, divider.handle, divider.axis, self.theme.accent);
            } else if !self.appearance.show_panel_gaps {
                paint_pane_divider(ui, &divider, selected, &self.theme);
            }
        } else {
            self.dashboard(ui, rect, frame);
        }

        if dragging_master
            && let Some(pos) = ui
                .ctx()
                .pointer_interact_pos()
                .filter(|p| rect.contains(*p))
        {
            let edge = workspace::drop_zone(rect, pos).0;
            let target = if edge == Edge::Center && !self.studio.master_view {
                self.canvas_layout().and_then(|tree| {
                    let (leaves, _) = tree.geometry_with_gaps(
                        self.scene_library.canvas.unwrap_or(rect),
                        self.appearance.show_panel_gaps,
                    );
                    leaves.into_iter().find(|(_, cell)| cell.contains(pos))
                })
            } else {
                None
            };
            let dock_edge = if edge == Edge::Center {
                Edge::Right
            } else {
                edge
            };
            if let Some((_, cell)) = target {
                workspace_ui::drop_hint(ui, cell.shrink(4.), "Show Master here", self.theme.accent);
            } else if self.canvas_layout().is_none() {
                workspace_ui::drop_hint(ui, rect.shrink(4.), "Show Master here", self.theme.accent);
            } else {
                let (_, preview, _) = split(rect, dock_edge, 0.5, self.appearance.show_panel_gaps);
                workspace_ui::drop_hint(ui, preview, "Dock Master", self.theme.accent);
            }
            if ui.input(|i| i.pointer.any_released()) {
                egui::DragAndDrop::clear_payload(ui.ctx());
                self.studio.master_view = false;
                if let Some((target, _)) = target {
                    self.apply_pane_content(target, pane_menu::PaneContent::Master);
                } else {
                    self.studio.master_pane = Some(dock_edge);
                    self.studio.master_fraction = 0.5;
                }
                self.inspect_mix(None);
            }
        }
    }

    fn monitor_pane(&mut self, ui: &mut egui::Ui, rect: Rect) {
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::new("test-master-monitor"), rect));
        let focus = ui.interact(
            rect,
            egui::Id::new("master-preview-focus"),
            Sense::focusable_noninteractive(),
        );
        if ui.rect_contains_pointer(rect) && ui.input(|i| i.pointer.primary_clicked()) {
            focus.request_focus();
        }
        if ui.rect_contains_pointer(rect)
            && ui.input(|i| {
                i.pointer.any_click()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| p.y > rect.top() + 40.)
            })
        {
            self.inspect_mix(None);
        }
        let preview = self
            .studio
            .master_preview
            .as_mut()
            .unwrap_or(&mut self.output);
        preview.note_preview(rect, ui.ctx().pixels_per_point(), self.recording.canvas());
        preview.monitor(ui, rect);
        if self.appearance.show_panel_gaps {
            workspace_ui::rounded_content_corners(ui, rect, 7.0, self.theme.background);
            ui.painter_at(rect).rect_stroke(
                rect,
                7.0,
                Stroke::new(1.0, pane_border_color(&self.theme, focus.has_focus())),
                egui::StrokeKind::Inside,
            );
        }
        if self.appearance.pane_headers_on_hover
            && !ui.rect_contains_pointer(rect)
            && !ui.input(|i| {
                i.pointer.any_down() && i.pointer.press_origin().is_some_and(|p| rect.contains(p))
            })
        {
            return;
        }
        let header = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 40.));
        if rect.height() < 40. || rect.width() < 40. {
            return;
        }
        let mut bar = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("master-monitor")
                .max_rect(header.shrink(8.))
                .layout(Layout::right_to_left(Align::Center)),
        );
        bar.set_clip_rect(header.intersect(ui.clip_rect()));
        bar.spacing_mut().item_spacing.x = 6.;
        let close = icons::sized_button(
            &mut bar,
            Icon::Close,
            false,
            24.,
            "Close preview and keep the mix live",
        );
        #[cfg(test)]
        bar.data_mut(|d| d.insert_temp(egui::Id::new("test-close-master-pane"), close.rect));
        if close.clicked() {
            self.studio.master_pane = None;
        }
        if bar.available_width() > 26.
            && icons::sized_button(
                &mut bar,
                Icon::Fullscreen,
                false,
                24.,
                "Expand preview. Use Restore or Esc to return.",
            )
            .clicked()
        {
            self.studio.master_view = true;
        }
        let drag = bar.available_rect_before_wrap();
        if drag.width() > 12. {
            let r = bar.interact(drag, bar.id().with("move-monitor"), Sense::click_and_drag());
            r.dnd_set_drag_payload(workspace_ui::DragPayload::Mixer(None));
            if r.clicked() {
                self.inspect_mix(None);
            }
            r.on_hover_and_drag_cursor(egui::CursorIcon::Grab)
                .on_hover_text("Drag to a canvas edge to move the preview or to Scenes to save the full layout");
            let tag = Rect::from_min_size(drag.min, Vec2::new(drag.width().min(66.), 24.));
            bar.painter()
                .rect_filled(tag, 4., Color32::from_black_alpha(175));
            workspace_ui::strip_title(
                &bar,
                tag.shrink2(Vec2::new(8., 0.)),
                "Master".into(),
                Color32::WHITE,
            );
        }
    }
}

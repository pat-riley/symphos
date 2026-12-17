//! A monitor sits alongside the scene tree, never inside it. In particular,
//! it cannot become a layer, audio target, recorded input or persisted sketch.
use super::*;

struct MasterDrag;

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

fn draggable(r: egui::Response) -> egui::Response {
    r.dnd_set_drag_payload(MasterDrag);
    r.on_hover_and_drag_cursor(egui::CursorIcon::Grab)
        .on_hover_text("Click to toggle the Master pane or drag to a canvas edge")
}

impl SymphosApp {
    pub(super) fn master_pane_button(&mut self, ui: &mut egui::Ui) {
        let visible = self.studio.master_pane.is_some() && !self.studio.master_view;
        let response = ui.add_enabled(
            self.tiles.is_some(),
            egui::Button::selectable(visible, "Master pane").sense(Sense::click_and_drag()),
        );
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::new("test-master-pane"), response.rect));
        if draggable(response).clicked() {
            self.toggle_master_pane();
        }
    }

    fn toggle_master_pane(&mut self) {
        if self.studio.master_pane.is_some() && !self.studio.master_view {
            self.studio.master_pane = None;
        } else {
            self.studio.master_pane.get_or_insert(Edge::Right);
            self.studio.master_view = false;
        }
    }

    pub(super) fn mixer_monitor(&mut self, ui: &mut egui::Ui, height: f32) {
        let (rect, r) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), height),
            Sense::click_and_drag(),
        );
        self.output.monitor(ui, rect);
        if draggable(r).clicked() {
            self.toggle_master_pane();
        }
    }

    pub(super) fn studio_canvas(&mut self, ui: &mut egui::Ui, rect: Rect, frame: &AnalysisFrame) {
        self.scene_library.canvas = Some(rect);
        if self.tiles.is_none() {
            self.dashboard(ui, rect, frame);
            return;
        }
        // Pane drop targets consume egui's payload on release even when its
        // type differs. Remember a monitor drag before visiting those targets.
        let dragging_master = egui::DragAndDrop::has_payload_of_type::<MasterDrag>(ui.ctx());
        if self.studio.master_view {
            self.output.monitor(ui, rect);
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
            let edge = match workspace::drop_zone(rect, pos).0 {
                Edge::Center => Edge::Right,
                edge => edge,
            };
            let (_, preview, _) = split(rect, edge, 0.5, self.appearance.show_panel_gaps);
            workspace_ui::drop_hint(ui, preview, "Dock Master", self.theme.accent);
            if ui.input(|i| i.pointer.any_released()) {
                egui::DragAndDrop::clear_payload(ui.ctx());
                self.studio.master_view = false;
                self.studio.master_pane = Some(edge);
                self.studio.master_fraction = 0.5;
            }
        }
    }

    fn monitor_pane(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.output.monitor(ui, rect);
        if self.appearance.show_panel_gaps {
            ui.painter_at(rect).rect_stroke(
                rect,
                7.0,
                Stroke::new(1.0, pane_border_color(&self.theme, false)),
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
                "Expand preview. Choose Panes to return.",
            )
            .clicked()
        {
            self.studio.master_view = true;
        }
        let drag = bar.available_rect_before_wrap();
        if drag.width() > 12. {
            let r = bar.interact(drag, bar.id().with("move-monitor"), Sense::drag());
            r.dnd_set_drag_payload(MasterDrag);
            r.on_hover_and_drag_cursor(egui::CursorIcon::Grab)
                .on_hover_text("Drag to a canvas edge to move the preview");
            let tag = Rect::from_min_size(drag.min, Vec2::new(drag.width().min(66.), 24.));
            bar.painter()
                .rect_filled(tag, 4., Color32::from_black_alpha(175));
            workspace_ui::strip_title(
                &bar,
                tag.shrink2(Vec2::new(8., 0.)),
                if self.output.follow {
                    "Master"
                } else {
                    "Pinned"
                }
                .into(),
                Color32::WHITE,
            );
        }
    }
}

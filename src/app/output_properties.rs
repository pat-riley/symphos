//! Recording transport and output settings are independent of the performance dock.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum OutputPanel {
    Export,
    Display,
}

fn settings_button(
    ui: &mut egui::Ui,
    panel: OutputPanel,
    response: egui::Response,
    selected: bool,
    theme: &AppTheme,
) -> bool {
    let title = match panel {
        OutputPanel::Export => "Export settings",
        OutputPanel::Display => "External display",
    };
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, title)
    });
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(egui::Id::new(("output-properties", panel)), response.rect));
    if selected {
        ui.painter().hline(
            response.rect.x_range(),
            response.rect.bottom(),
            Stroke::new(1.5, theme.accent),
        );
    }
    response.clicked()
}

pub(super) fn recording_controls(
    ui: &mut egui::Ui,
    recorder: &mut crate::recording::Recorder,
    theme: &AppTheme,
    rate: u32,
    has_source: bool,
    selected: bool,
    export_label: &str,
) -> bool {
    let active = recorder.active();
    let busy = recorder.busy();
    let enabled = active || (!busy && has_source && recorder.ready());
    let red = Color32::from_rgb(248, 75, 83);
    let (label, hint) = if active {
        if recorder.armed() {
            ("Stop recording", "Stop and save · Ctrl+Shift+R")
        } else {
            ("Cancel recording", "Cancel recording · Ctrl+Shift+R")
        }
    } else if busy {
        ("Saving", "Finishing recording")
    } else if !has_source {
        ("Record", "Add a visualizer to record")
    } else if !enabled {
        ("Record", "Check the recording settings in Export")
    } else {
        ("Record", "Start recording · Ctrl+Shift+R")
    };
    let (rect, response) = ui.allocate_exact_size(
        Vec2::splat(workspace_ui::NAV_CONTROL_HEIGHT),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if active || (enabled && response.hovered()) {
        ui.painter()
            .rect_filled(rect.shrink(1.), 3., red.gamma_multiply(0.18));
    }
    if active {
        ui.painter().rect_filled(
            Rect::from_center_size(rect.center(), Vec2::splat(11.)),
            1.,
            red,
        );
    } else {
        ui.painter()
            .circle_filled(rect.center(), 6., if enabled { red } else { theme.muted });
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(egui::Id::new("test-export-transport"), rect));
    if response
        .on_hover_text(crate::shortcuts::platform_label(hint))
        .clicked()
        && enabled
    {
        recorder.toggle_capture(rate);
    }
    let config = ui
        .button(export_label)
        .help_text("Preview the recording and choose its source, format and destination");
    let open = settings_button(ui, OutputPanel::Export, config, selected, theme);
    let status = recorder
        .badge()
        .or_else(|| recorder.completion_badge(theme));
    let mut details = false;
    if let Some((text, color)) = status {
        ui.add_space(6.);
        let text = if ui.available_width() < 200. {
            text.trim_start_matches("REC ")
        } else {
            &text
        };
        details = ui
            .add(egui::Button::new(RichText::new(text).monospace().color(color)).frame(false))
            .help_text("Show recording details")
            .clicked();
    }
    open || (details && !selected)
}

impl SymphosApp {
    pub(super) fn show_output_properties(&mut self, ctx: &egui::Context, tab: OutputPanel) {
        self.studio.output_panel = Some(tab);
        self.panel_fullscreen = None;
        self.sidebar_open = true;
        if ctx.content_rect().width() < 856. {
            self.manager.library_open = false;
        }
    }

    pub(super) fn output_properties_visible(&self, ctx: &egui::Context) -> bool {
        self.studio.output_panel.is_some()
            && self.sidebar_open
            && self.panel_fullscreen.is_none()
            && (!self.manager.library_open || ctx.content_rect().width() >= 856.)
    }

    pub(super) fn toggle_output_properties(&mut self, ctx: &egui::Context, panel: OutputPanel) {
        if self.output_properties_visible(ctx) && self.studio.output_panel == Some(panel) {
            self.sidebar_open = false;
        } else {
            self.show_output_properties(ctx, panel);
        }
    }

    pub(super) fn display_button(&mut self, ui: &mut egui::Ui, label: bool) {
        let selected = self.output_properties_visible(ui.ctx())
            && self.studio.output_panel == Some(OutputPanel::Display);
        let size = workspace_ui::NAV_CONTROL_HEIGHT;
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(if label { 72. } else { size }, size),
            egui::Sense::click(),
        );
        let response = response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .help_text("External display · Source, resolution and fullscreen");
        let tint = if selected || response.hovered() {
            self.theme.foreground
        } else {
            self.theme.muted
        };
        icons::paint(
            ui,
            Rect::from_min_size(rect.min, Vec2::splat(size)),
            Icon::Monitor,
            tint,
        );
        if label {
            ui.painter().text(
                rect.left_center() + Vec2::X * size,
                egui::Align2::LEFT_CENTER,
                "Output",
                egui::FontId::proportional(12.),
                tint,
            );
        }
        if self.output.is_open() {
            ui.painter().circle_filled(
                response.rect.right_top() + Vec2::new(-2., 3.),
                2.5,
                self.theme.accent_alt,
            );
        }
        if settings_button(ui, OutputPanel::Display, response, selected, &self.theme) {
            self.toggle_output_properties(ui.ctx(), OutputPanel::Display);
        }
    }

    pub(super) fn output_inspector(
        &mut self,
        ui: &mut egui::Ui,
        tab: OutputPanel,
        frame: &AnalysisFrame,
    ) {
        workspace_ui::inspector_style(ui, &self.theme);
        let ids = self.open_panes();
        let (icon, title, subtitle) = match tab {
            OutputPanel::Export => (
                Icon::Export,
                "Export settings",
                self.recording.format_label(),
            ),
            OutputPanel::Display => (
                Icon::Monitor,
                "External display",
                if self.output.is_open() {
                    "Output window open".into()
                } else {
                    "Output window closed".into()
                },
            ),
        };
        if workspace_ui::sidebar_header(ui, icon, title, &subtitle, "", "Hide properties").clicked()
        {
            self.sidebar_open = false;
        }
        let recording = tab == OutputPanel::Export && self.recording.busy();
        let notice = tab == OutputPanel::Export && self.recording.has_notice();
        workspace_ui::inspector_scroll(ui, ("output", tab, recording, notice), |ui| match tab {
            OutputPanel::Export => {
                let peak = matches!(self.status, AudioStatus::Streaming)
                    .then(|| frame.peak[0].max(frame.peak[1]));
                self.recording
                    .controls(ui, &self.panes, &ids, &self.theme, peak);
            }
            OutputPanel::Display => {
                self.output_window_toggle(ui);
                ui.weak("Move the output window to your display. Press F for fullscreen or Esc to exit.");
                crate::modules::settings_group(ui, "Source", |ui| {
                    self.output.routing(
                        ui,
                        &self.panes,
                        &ids,
                        self.selected_pane,
                        self.recording.active(),
                    );
                });
                crate::modules::settings_group(ui, "Display format", |ui| {
                    self.output.format_controls(ui, self.recording.active());
                });
            }
        });
    }
}

//! Application preferences: a draggable, categorized dialog with shared control styling.
use super::*;
use crate::analysis::{FFT_SIZES, WindowFunction};
use crate::theme::ThemeChoice;
use crate::workspace_ui::{preference_row as row, preference_section as section};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Category {
    Display,
    #[default]
    Theme,
    Audio,
    Midi,
    Controller,
    Analysis,
    Help,
}
impl Category {
    const ALL: [Self; 7] = [
        Self::Display,
        Self::Theme,
        Self::Audio,
        Self::Midi,
        Self::Controller,
        Self::Analysis,
        Self::Help,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Display => "Display & Layout",
            Self::Theme => "Theme & Colors",
            Self::Audio => "Audio",
            Self::Midi => "MIDI",
            Self::Controller => "Controller",
            Self::Analysis => "Analysis & Meters",
            Self::Help => "Help & About",
        }
    }
}
#[derive(Default)]
pub(super) struct SettingsWindow {
    pub open: bool,
    pub category: Category,
    position: Option<Pos2>,
}
impl SettingsWindow {
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &AppTheme,
        mut content: impl FnMut(&mut egui::Ui, Category),
    ) -> Rect {
        let screen = ctx.content_rect();
        let viewport = screen.shrink(10.0);
        let size = Vec2::new(
            820.0_f32.min((viewport.width() - 4.0).max(1.0)),
            660.0_f32.min((viewport.height() - 4.0).max(1.0)),
        );
        let mut position = self.position.unwrap_or(screen.center() - size * 0.5);
        position.x = position.x.clamp(
            viewport.left(),
            (viewport.right() - size.x - 2.0).max(viewport.left()),
        );
        position.y = position.y.clamp(
            viewport.top(),
            (viewport.bottom() - size.y - 2.0).max(viewport.top()),
        );
        let mut close = false;
        let response = egui::Modal::new(egui::Id::new("application-settings"))
            .area(
                egui::Area::new(egui::Id::new("application-settings"))
                    .kind(egui::UiKind::Modal)
                    .order(egui::Order::Foreground)
                    .fixed_pos(position)
                    .sense(Sense::hover()),
            )
            .frame(
                egui::Frame::new()
                    .fill(theme.navigation)
                    .corner_radius(8)
                    .stroke(Stroke::new(1.0, theme.foreground.gamma_multiply(0.18)))
                    .inner_margin(0),
            )
            .backdrop_color(Color32::from_black_alpha(80))
            .show(ctx, |ui| {
                ui.set_min_size(size);
                ui.set_max_size(size);
                workspace_ui::inspector_controls_style(ui, theme);
                let divider = ui.visuals().widgets.noninteractive.bg_stroke;
                let rect = Rect::from_min_size(ui.cursor().min, size);
                let header = Rect::from_min_size(rect.min, Vec2::new(size.x, 40.0));
                ui.painter().rect_filled(
                    header,
                    egui::CornerRadius {
                        nw: 8,
                        ne: 8,
                        sw: 0,
                        se: 0,
                    },
                    theme.navigation,
                );
                let drag_rect = Rect::from_min_max(
                    header.min,
                    Pos2::new(header.right() - 42.0, header.bottom()),
                );
                let drag = workspace_ui::drag_cursor(ui.interact(
                    drag_rect,
                    ui.id().with("settings-title-drag"),
                    Sense::drag(),
                ));
                if drag.dragged() {
                    position += drag.drag_delta();
                }
                ui.painter().text(
                    header.left_center() + Vec2::new(16.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    "Settings",
                    FontId::proportional(14.0),
                    theme.foreground,
                );
                ui.painter()
                    .hline(header.x_range(), header.bottom(), divider);
                let close_rect = Rect::from_center_size(
                    header.right_center() - Vec2::new(22.0, 0.0),
                    Vec2::splat(26.0),
                );
                let mut close_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("settings-close")
                        .max_rect(close_rect),
                );
                close_ui.visuals_mut().button_frame = false;
                if icons::sized_button(
                    &mut close_ui,
                    Icon::Close,
                    false,
                    26.0,
                    "Close Settings · Escape",
                )
                .clicked()
                {
                    close = true;
                }
                let body = Rect::from_min_max(
                    header.left_bottom(),
                    rect.right_bottom() - Vec2::new(0.0, 28.0),
                );
                let nav_width = (size.x * 0.23).clamp(125.0, 184.0);
                let nav =
                    Rect::from_min_max(body.min, Pos2::new(body.left() + nav_width, body.bottom()));
                ui.painter().rect_filled(nav, 0.0, theme.navigation);
                ui.painter().vline(nav.right(), nav.y_range(), divider);
                let mut nav_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("settings-categories")
                        .max_rect(nav.shrink2(Vec2::new(6.0, 12.0))),
                );
                nav_ui.set_clip_rect(nav.intersect(ui.clip_rect()));
                nav_ui.spacing_mut().item_spacing.y = 3.0;
                egui::ScrollArea::vertical()
                    .id_salt("settings-category-list")
                    .auto_shrink([false, false])
                    .show(&mut nav_ui, |nav_ui| {
                        for category in Category::ALL {
                            let (rect, response) = nav_ui.allocate_exact_size(
                                Vec2::new(nav_ui.available_width(), 32.0),
                                Sense::click(),
                            );
                            let selected = self.category == category;
                            if selected || response.hovered() {
                                nav_ui.painter().rect_filled(
                                    rect,
                                    1.0,
                                    if selected {
                                        theme.selection
                                    } else {
                                        theme.card
                                    },
                                );
                            }
                            if selected {
                                nav_ui.painter().vline(
                                    rect.left(),
                                    rect.y_range().shrink(6.0),
                                    Stroke::new(2.0, theme.accent),
                                );
                            }
                            let ink = if selected || response.hovered() {
                                theme.foreground
                            } else {
                                theme.muted
                            };
                            let mut job = egui::text::LayoutJob::simple(
                                category.label().into(),
                                FontId::proportional(12.0),
                                ink,
                                (rect.width() - 20.).max(1.),
                            );
                            job.wrap.max_rows = 1;
                            let text = nav_ui.painter().layout_job(job);
                            nav_ui.painter().galley(
                                rect.left_center() + Vec2::new(10., -text.size().y * 0.5),
                                text,
                                ink,
                            );
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::SelectableLabel,
                                    true,
                                    selected,
                                    category.label(),
                                )
                            });
                            if response
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.category = category;
                            }
                        }
                    });
                // Leave the one-pixel rail divider visible between both surfaces.
                let content_surface =
                    Rect::from_min_max(nav.right_top() + Vec2::X, body.right_bottom());
                ui.painter().rect_filled(content_surface, 0.0, theme.panel);
                let title_rect = Rect::from_min_size(
                    content_surface.min,
                    Vec2::new(content_surface.width(), 44.0),
                );
                let mut title_job = egui::text::LayoutJob::simple(
                    self.category.label().into(),
                    FontId::proportional(16.0),
                    theme.foreground,
                    (title_rect.width() - 40.0).max(1.0),
                );
                title_job.wrap.max_rows = 1;
                let title = ui.painter().layout_job(title_job);
                ui.painter().galley(
                    title_rect.left_center() + Vec2::new(20.0, -title.size().y * 0.5),
                    title,
                    theme.foreground,
                );
                ui.painter()
                    .hline(title_rect.x_range(), title_rect.bottom(), divider);
                let panel = Rect::from_min_max(
                    Pos2::new(content_surface.left() + 20.0, title_rect.bottom() + 12.0),
                    body.max - Vec2::new(20.0, 12.0),
                );
                let mut panel_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("settings-content")
                        .max_rect(panel),
                );
                panel_ui.set_clip_rect(panel.intersect(ui.clip_rect()));
                panel_ui.visuals_mut().panel_fill = theme.panel;
                panel_ui.spacing_mut().interact_size.y = 24.0;
                panel_ui.spacing_mut().slider_width = 110.0_f32.min(panel.width() * 0.26);
                panel_ui.spacing_mut().item_spacing = Vec2::new(10.0, 4.0);
                egui::ScrollArea::vertical()
                    .id_salt(("settings-category-scroll", self.category))
                    .auto_shrink([false, false])
                    .max_height(panel.height())
                    .show(&mut panel_ui, |ui| {
                        ui.set_width(panel.width());
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                        content(ui, self.category);
                    });
                ui.painter().hline(rect.x_range(), body.bottom(), divider);
                ui.painter().text(
                    rect.right_bottom() - Vec2::new(16.0, 8.0),
                    egui::Align2::RIGHT_BOTTOM,
                    "Changes apply immediately",
                    FontId::proportional(11.0),
                    theme.muted,
                );
            });
        if close || response.should_close() {
            self.open = false;
        }
        self.position = Some(position);
        response.response.rect
    }
}
impl SymphosApp {
    pub(super) fn show_settings(&mut self, ctx: &egui::Context, frame: &AnalysisFrame) {
        if !self.settings_window.open {
            return;
        }
        let mut dialog = std::mem::take(&mut self.settings_window);
        let theme = self.theme.clone();
        let mut dismiss = false;
        dialog.show(ctx, &theme, |ui, category| {
            dismiss |= self.settings_content(ui, category, frame);
        });
        if dismiss {
            dialog.open = false;
        }
        self.settings_window = dialog;
        self.apply_appearance(ctx);
    }
    fn settings_content(
        &mut self,
        ui: &mut egui::Ui,
        category: Category,
        frame: &AnalysisFrame,
    ) -> bool {
        let mut dismiss = false;
        match category {
            Category::Theme => {
                section(ui, "Interface appearance");
                row(ui, "Theme", |ui| {
                    crate::dropdown::ComboBox::from_id_salt("settings-theme")
                        .width(ui.available_width())
                        .truncate()
                        .selected_text(self.appearance.theme.label())
                        .show_ui(ui, |ui| {
                            for choice in ThemeChoice::ALL {
                                ui.selectable_value(
                                    &mut self.appearance.theme,
                                    choice,
                                    choice.label(),
                                )
                                .on_hover_text(choice.description());
                            }
                        });
                });
                row(ui, "Theme preview", |ui| {
                    let preview = self.appearance.theme.resolve(&self.automatic_theme);
                    let (rect, _) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
                    let colors = [
                        preview.background,
                        preview.panel,
                        preview.navigation,
                        preview.foreground,
                        preview.accent,
                        preview.accent_alt,
                    ];
                    let width = rect.width() / colors.len() as f32;
                    for (i, color) in colors.into_iter().enumerate() {
                        let swatch = Rect::from_min_size(
                            rect.min + Vec2::X * (i as f32 * width),
                            Vec2::new(width, rect.height()),
                        );
                        ui.painter().rect_filled(swatch, 0., color);
                    }
                    ui.painter().rect_stroke(
                        rect,
                        1.,
                        ui.visuals().widgets.inactive.bg_stroke,
                        egui::StrokeKind::Inside,
                    );
                });
                ui.weak("The interface theme is independent of your visualizers’ colors.");
                section(ui, "Default visualizer colors");
                ui.weak("Default colors uses each sketch’s own palette. Choose another starting palette for new visualizers.");
                ui.push_id("default-visualizer-palette", |ui| {
                    self.appearance.default_palette.controls(ui);
                });
                row(ui, "Selected visualizer", |ui| {
                    if ui
                        .add_enabled(self.tiles.is_some(), egui::Button::new("Edit colors"))
                        .clicked()
                    {
                        self.inspect_panel(self.selected_pane);
                        self.panes[self.selected_pane]
                            .select_inspector_section(crate::modules::SettingsSection::Appearance);
                        dismiss = true;
                    }
                });
            }
            Category::Display => {
                section(ui, "Display");
                row(ui, "Target frame rate", |ui| {
                    crate::dropdown::ComboBox::from_id_salt("display-fps").width(ui.available_width()).truncate().selected_text(format!("{} FPS", self.render_fps)).show_ui(ui, |ui| {
                        for rate in [30, 60, 90, 120] { ui.selectable_value(&mut self.render_fps, rate, format!("{rate} FPS")); }
                    }).response.help_text("Global display target, saved on this computer. Does not change audio analysis or project settings. Actual FPS depends on GPU load and display refresh rate.");
                });

                row(ui, "Keep awake during playback", |ui| {
                    ui.add_enabled_ui(crate::power::KeepAwake::supported(), |ui| {
                    ui.checkbox(&mut self.appearance.keep_awake,"Enabled")
                        .help_text("Prevent automatic idle sleep while any pane is playing or recording. Releases when all panes are paused, when disabled, or on quit. Saved on this computer. Closing the laptop lid and choosing Sleep still follow macOS rules.");
                    });
                });
                row(ui, "Sleep prevention", |ui| {
                    ui.add(
                        egui::Label::new(if crate::power::KeepAwake::supported() {
                            self.power.status()
                        } else {
                            "macOS only"
                        })
                        .truncate(),
                    )
                    .on_hover_text(self.power.status());
                });
                section(ui, "Interface");
                let mut zoom = self
                    .pending_zoom
                    .unwrap_or_else(|| self.appearance.ui_scale.unwrap_or(self.automatic_scale))
                    * 100.0;
                let mut commit = false;
                row(ui, "Interface zoom", |ui| {
                    let response = ui.add(
                        egui::Slider::new(&mut zoom, 60.0..=200.0)
                            .step_by(5.0)
                            .suffix("%"),
                    );
                    if response.changed() {
                        self.pending_zoom = Some(zoom / 100.0);
                    }
                    commit = !response.dragged() && self.pending_zoom.is_some();
                });
                if commit {
                    self.appearance.ui_scale = self.pending_zoom.take();
                }
                row(ui, "Zoom default", |ui| {
                    if ui.button("Reset zoom").clicked() {
                        self.appearance.ui_scale = None;
                        self.pending_zoom = None;
                    }
                });
                row(ui, "Application fullscreen", |ui| {
                    if ui
                        .button(if self.fullscreen {
                            "Exit fullscreen"
                        } else {
                            "Enter fullscreen"
                        })
                        .clicked()
                    {
                        self.toggle_fullscreen(ui.ctx());
                    }
                });
                section(ui, "Workspace");
                row(ui, "Panel gaps", |ui| {
                    ui.checkbox(&mut self.appearance.show_panel_gaps, "Show gaps");
                });
                row(ui, "Pane titles and controls", |ui| {
                    ui.checkbox(&mut self.appearance.pane_headers_on_hover, "Show only on hover")
                        .help_text("Reveal each pane's title, drag handle and actions while the pointer is over it. Turn off to keep them visible. Saved on this computer.");
                });
                row(ui, "Component inspector", |ui| {
                    ui.checkbox(&mut self.sidebar_open, "Show");
                });
                row(ui, "Info View / hover help", |ui| {
                    ui.checkbox(&mut self.help_open, "Show");
                });
                row(ui, "Pane sizes", |ui| {
                    if ui
                        .add_enabled(self.tiles.is_some(), egui::Button::new("Balance panes"))
                        .clicked()
                        && let Some(tree) = &mut self.tiles
                    {
                        equalize_splits(tree);
                    }
                });
                section(ui, "Diagnostics");
                row(ui, "Performance", |ui| {
                    if ui.button("Open diagnostics").clicked() {
                        self.performance.open = true;
                        dismiss = true;
                    }
                });
            }
            Category::Audio => {
                section(ui, "Audio source");
                #[cfg(feature = "development")]
                if let Some(dev) = &self.development {
                    let demo = dev.demo;
                    let action = if demo {
                        "Use system audio"
                    } else {
                        "Use demo audio"
                    };
                    let mut switch = false;
                    row(ui, "Development audio", |ui| {
                        switch = ui
                            .add_enabled(!self.recording.active(), egui::Button::new(action))
                            .clicked();
                    });
                    if switch {
                        let analysis = self
                            .engine
                            .analysis()
                            .settings
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .clone();
                        self.engine = AudioEngine::development_mode(!demo);
                        *self
                            .engine
                            .analysis()
                            .settings
                            .lock()
                            .unwrap_or_else(|e| e.into_inner()) = analysis;
                        if let Some(dev) = &mut self.development {
                            dev.demo = !demo;
                        }
                        self.sources.clear();
                        self.selected_node = None;
                        self.source_manually_selected = false;
                        self.status = AudioStatus::Connecting;
                        self.reset_capture();
                        self.engine.refresh_sources();
                    }
                }
                row(ui, "Capture source", |ui| {
                    self.source_selector(ui);
                });
                row(ui, "Capture status", |ui| {
                    ui.add(egui::Label::new(self.status.label()).truncate())
                        .on_hover_text(self.status.label());
                });
                row(ui, "Format", |ui| {
                    ui.label(format!(
                        "{:.1} kHz · {} channels",
                        frame.sample_rate as f32 / 1000.0,
                        frame.channels
                    ));
                });
                row(ui, "Captured signal", |ui| {
                    ui.label(format!(
                        "RMS {:.1} dBFS",
                        20.0 * frame.mix_rms.max(1e-9).log10()
                    ));
                });
                if matches!(self.status, AudioStatus::Streaming) && frame.silent_input() {
                    ui.weak("Both channels are receiving silence. If playback is audible, retry capture and check audio permissions. Reopen Symphos if it was updated while running.");
                }
                let mut retry = false;
                row(ui, "Connection", |ui| {
                    retry = ui
                        .add_enabled(
                            self.selected_node.is_some(),
                            egui::Button::new("Retry capture"),
                        )
                        .clicked();
                });
                if retry
                    && let Some(source) = self
                        .sources
                        .iter()
                        .find(|s| Some(s.node_name.as_str()) == self.selected_node.as_deref())
                        .cloned()
                {
                    self.engine.select_source(source);
                    self.status = AudioStatus::Connecting;
                    self.reset_capture();
                }
                #[cfg(target_os = "macos")]
                {
                    section(ui, "Audio interfaces");
                    ui.weak("For simultaneous hardware inputs, create an audio source in Signals and select an interface and its channels. macOS may request microphone access.");
                    section(ui, "macOS permissions");
                    ui.weak("In System Settings, open Privacy & Security, then Screen & System Audio Recording. Allow Symphos and retry capture.");
                }
                #[cfg(target_os = "linux")]
                {
                    section(ui, "Linux capture");
                    ui.weak("PipeWire provides system output and microphone sources. Choose the output monitor for computer playback.");
                }
            }
            Category::Controller => {
                section(ui, "Gamepad");
                let pane = self
                    .tiles
                    .is_some()
                    .then(|| &mut self.panes[self.selected_pane]);
                if let Some(index) = self.controller.show(ui, pane) {
                    self.begin_edit(true);
                    self.panes[self.selected_pane].gamepad.remove(index);
                    self.finish_edit();
                }
            }
            Category::Midi => {
                if let Some(midi) = &mut self.midi_runtime {
                    midi.settings(ui);
                } else {
                    section(ui, "MIDI inputs");
                    ui.weak("MIDI input is unavailable.");
                }
                section(ui, "Controller mappings");
                self.mapping_settings(ui);
                let pane = &self.panes[self.selected_pane];
                let (slots, label) = if self.studio.instrument_macros {
                    (
                        self.scene_macros.slots_for(&pane.target_context()),
                        pane.display_name(),
                    )
                } else {
                    (&*self.scene_macros.project, "Project".into())
                };
                ui.label(format!("Macro controllers · {label}"));
                ui.weak("Right-click a parameter or assigned macro and choose Learn MIDI controller, then move a hardware control.");
                if self.scene_macros.midi.is_empty() && slots.iter().all(|s| s.controller.is_none())
                {
                    ui.weak("No direct controller mappings in this scene.");
                }
                let snapshot = self.midi_runtime.as_ref().map(|m| m.snapshot.load_full());
                for (index, slot) in slots.iter().enumerate() {
                    let Some(binding) = &slot.controller else {
                        continue;
                    };
                    ui.push_id(("macro-midi", index), |ui| {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.strong(format!(
                                    "Macro {} · {}",
                                    index + 1,
                                    slot.name
                                        .as_deref()
                                        .or_else(|| slot
                                            .parameter
                                            .as_ref()
                                            .map(|p| p.label.as_str()))
                                        .unwrap_or("")
                                ));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Remove").clicked() {
                                            crate::midi::mapping::remove_macro(ui.ctx(), index);
                                        }
                                    },
                                );
                            });
                            let port = snapshot
                                .as_ref()
                                .and_then(|s| s.ports.iter().find(|p| Some(p.id) == binding.port))
                                .map_or("Input unavailable", |p| &p.name);
                            ui.weak(format!(
                                "{port} · Ch {} · {} {}",
                                binding.channel.unwrap_or(1),
                                binding.message.label(),
                                binding.number.map_or(String::new(), |n| n.to_string())
                            ));
                        })
                    });
                }
                for (index, mapping) in self.scene_macros.midi.iter_mut().enumerate() {
                    ui.push_id(("midi-mapping", index), |ui| {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.strong(&mapping.parameter.label);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Remove").clicked() {
                                            crate::midi::mapping::remove(ui.ctx(), mapping);
                                        }
                                    },
                                );
                            });
                            let pane = self
                                .panes
                                .iter()
                                .position(|p| p.instance_id() == mapping.target.pane);
                            ui.label(format!(
                                "{} · {}",
                                pane.map_or_else(
                                    || "Missing component".into(),
                                    |i| format!("Component {}", i + 1)
                                ),
                                mapping.target.kind.label()
                            ));
                            let port = snapshot
                                .as_ref()
                                .and_then(|s| {
                                    s.ports.iter().find(|p| Some(p.id) == mapping.input.port)
                                })
                                .map(|p| p.name.as_str())
                                .unwrap_or("Input unavailable");
                            ui.weak(format!(
                                "{port} · Ch {} · {} {}",
                                mapping.input.channel.unwrap_or(1),
                                mapping.input.message.label(),
                                mapping
                                    .input
                                    .number
                                    .map_or(String::new(), |n| n.to_string())
                            ));
                            ui.horizontal(|ui| {
                                ui.weak("Min / Max");
                                let mut range = mapping.range;
                                for value in [&mut range.start, &mut range.end] {
                                    ui.add(
                                        egui::DragValue::new(value)
                                            .range(0.0..=1.)
                                            .speed(0.01)
                                            .fixed_decimals(2),
                                    );
                                }
                                if ui.small_button("Reverse").clicked() {
                                    std::mem::swap(&mut range.start, &mut range.end);
                                }
                                if range.valid() {
                                    mapping.range = range;
                                }
                            });
                            ui.small(format!(
                                "{}–{} · {}",
                                mapping.parameter.value(mapping.range.start),
                                mapping.parameter.value(mapping.range.end),
                                if snapshot
                                    .as_ref()
                                    .is_some_and(|s| s.available(&mapping.input))
                                {
                                    "Ready"
                                } else {
                                    "Input disconnected or disabled"
                                }
                            ));
                        });
                    });
                }
            }
            Category::Analysis => {
                let mut settings = self
                    .engine
                    .analysis()
                    .settings
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                let before = (settings.fft_size, settings.window, settings.channel_mode);
                section(ui, "Frequency analysis");
                row(ui, "FFT size", |ui| {
                    crate::dropdown::ComboBox::from_id_salt("settings-fft")
                        .width(ui.available_width())
                        .truncate()
                        .selected_text(settings.fft_size.to_string())
                        .show_ui(ui, |ui| {
                            for size in FFT_SIZES {
                                ui.selectable_value(&mut settings.fft_size, size, size.to_string());
                            }
                        });
                });
                row(ui, "FFT window", |ui| {
                    crate::dropdown::ComboBox::from_id_salt("settings-window")
                        .width(ui.available_width())
                        .truncate()
                        .selected_text(settings.window.label())
                        .show_ui(ui, |ui| {
                            for w in WindowFunction::ALL {
                                ui.selectable_value(&mut settings.window, w, w.label());
                            }
                        });
                });
                row(ui, "Analysis channel", |ui| {
                    crate::global_bar::channel_selector(
                        ui,
                        "settings-analysis-channel",
                        &mut settings.channel_mode,
                    );
                });
                row(ui, "Analysis rate", |ui| {
                    crate::dropdown::ComboBox::from_id_salt("settings-rate")
                        .width(ui.available_width())
                        .truncate()
                        .selected_text(format!("{} Hz", settings.analysis_fps))
                        .show_ui(ui, |ui| {
                            for rate in [30, 60, 90, 120] {
                                ui.selectable_value(
                                    &mut settings.analysis_fps,
                                    rate,
                                    format!("{rate} Hz"),
                                );
                            }
                        });
                });
                ui.weak("FFT size trades time resolution for frequency detail. Changing size, window, or channel clears captured histories.");
                *self
                    .engine
                    .analysis()
                    .settings
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = settings.clone();
                if before != (settings.fft_size, settings.window, settings.channel_mode) {
                    self.reset_modules();
                }
                section(ui, "Footer meters");
                row(ui, "Meter layout", |ui| {
                    ui.checkbox(&mut self.global_bar.stereo, "Stereo L/R");
                });
                row(ui, "Single-meter channel", |ui| {
                    crate::global_bar::channel_selector(
                        ui,
                        "settings-meter-channel",
                        &mut self.global_bar.channel,
                    );
                });
                row(ui, "Peak / clip hold", |ui| {
                    if ui.button("Reset meters").clicked() {
                        self.global_bar.reset_meter_hold();
                    }
                });
                row(ui, "Dropped samples", |ui| {
                    ui.label(frame.dropped_samples.to_string());
                });
                row(ui, "FFT diagnostics", |ui| {
                    if ui
                        .button(if self.show_inspector {
                            "Close FFT diagnostics"
                        } else {
                            "Open FFT diagnostics"
                        })
                        .clicked()
                    {
                        self.show_inspector = !self.show_inspector;
                        dismiss = self.show_inspector;
                    }
                });
            }
            Category::Help => {
                section(ui, "Help");
                row(ui, "Keyboard shortcuts", |ui| {
                    if ui
                        .button(crate::shortcuts::platform_label("View · Ctrl+K"))
                        .clicked()
                    {
                        self.show_shortcuts = true;
                        dismiss = true;
                    }
                });
                row(ui, "Issue log", |ui| {
                    if ui
                        .button(format!("View issues ({})", crate::issues::count()))
                        .clicked()
                    {
                        self.show_issues = true;
                        dismiss = true;
                    }
                });
                section(ui, "About Symphos");
                row(ui, "Version", |ui| {
                    ui.label(env!("CARGO_PKG_VERSION"));
                });
                row(ui, "Build", |ui| {
                    ui.add(egui::Label::new(env!("SYMPHOS_BUILD_ID")).truncate())
                        .on_hover_text(env!("SYMPHOS_BUILD_ID"));
                });
                row(ui, "Platform", |ui| {
                    ui.label(format!(
                        "{} / {}",
                        std::env::consts::OS,
                        std::env::consts::ARCH
                    ));
                });
                row(ui, "Current theme", |ui| {
                    ui.label(&self.theme.name);
                });
                row(ui, "Build information", |ui| {
                    if ui.button("Copy build info").clicked() {
                        ui.ctx().copy_text(format!(
                            "Symphos {} · build {} · {}/{}",
                            env!("CARGO_PKG_VERSION"),
                            env!("SYMPHOS_BUILD_ID"),
                            std::env::consts::OS,
                            std::env::consts::ARCH
                        ));
                    }
                });
            }
        }
        dismiss
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn render(dialog: &mut SettingsWindow, ctx: &egui::Context, events: Vec<egui::Event>) -> Rect {
        let mut rect = Rect::NOTHING;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
                events,
                ..Default::default()
            },
            |ui| {
                rect = dialog.show(ui.ctx(), &AppTheme::default(), |ui, _| {
                    ui.label("Test settings");
                });
            },
        );
        output.textures_delta.clear();
        rect
    }
    fn pointer(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        }
    }
    #[test]
    fn taller_settings_fit_the_viewport_and_keep_a_scrollable_content_area() {
        for size in [Vec2::new(1200.0, 900.0), Vec2::new(800.0, 600.0)] {
            let ctx = egui::Context::default();
            let mut dialog = SettingsWindow {
                open: true,
                ..Default::default()
            };
            let mut actual = Rect::NOTHING;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| {
                    actual = dialog.show(ui.ctx(), &AppTheme::default(), |ui, _| {
                        for i in 0..100 {
                            ui.label(format!("Preference {i}"));
                        }
                    });
                },
            );
            out.textures_delta.clear();
            assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(actual));
            // The returned outer rectangle includes the one-point frame.
            assert!((actual.height() - 660.0_f32.min(size.y - 24.0)).abs() <= 2.0);
        }
    }
    #[test]
    fn settings_drag_only_moves_from_title_bar_and_escape_closes() {
        let ctx = egui::Context::default();
        let mut dialog = SettingsWindow {
            open: true,
            ..Default::default()
        };
        render(&mut dialog, &ctx, vec![]);
        let rect = render(&mut dialog, &ctx, vec![]);
        let start = rect.left_top() + Vec2::new(220.0, 20.0);
        render(
            &mut dialog,
            &ctx,
            vec![egui::Event::PointerMoved(start), pointer(start, true)],
        );
        let end = start + Vec2::new(85.0, 45.0);
        render(&mut dialog, &ctx, vec![egui::Event::PointerMoved(end)]);
        let moved = render(&mut dialog, &ctx, vec![pointer(end, false)]);
        assert!(
            (moved.min - rect.min - Vec2::new(85.0, 45.0)).length() < 2.0,
            "{rect:?} -> {moved:?}"
        );
        let body = moved.min + Vec2::new(230.0, 330.0);
        render(
            &mut dialog,
            &ctx,
            vec![egui::Event::PointerMoved(body), pointer(body, true)],
        );
        let end = body + Vec2::new(20.0, 20.0);
        render(&mut dialog, &ctx, vec![egui::Event::PointerMoved(end)]);
        let still = render(&mut dialog, &ctx, vec![pointer(end, false)]);
        assert!((still.min - moved.min).length() < 2.0);
        assert!(dialog.open);
        render(
            &mut dialog,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(!dialog.open);
    }
    #[test]
    fn settings_categories_remain_selected_after_reopening() {
        let ctx = egui::Context::default();
        let mut dialog = SettingsWindow {
            open: true,
            ..Default::default()
        };
        render(&mut dialog, &ctx, vec![]);
        let rect = render(&mut dialog, &ctx, vec![]);
        let audio = rect.min + Vec2::new(80.0, 40.0 + 12.0 + 35.0 * 2.0 + 16.0);
        render(
            &mut dialog,
            &ctx,
            vec![egui::Event::PointerMoved(audio), pointer(audio, true)],
        );
        render(&mut dialog, &ctx, vec![pointer(audio, false)]);
        assert_eq!(dialog.category, Category::Audio);
        dialog.open = false;
        dialog.open = true;
        render(&mut dialog, &ctx, vec![]);
        assert_eq!(dialog.category, Category::Audio);
    }
}

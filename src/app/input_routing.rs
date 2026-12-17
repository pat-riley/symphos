use super::*;
use crate::signals::ui::audio_channel;
use crate::signals::{
    Bank, Input,
    audio::{self, Channels, Connection},
    inserts::Effect,
};

// These create ordinary, editable scene sources. Choosing the same source
// on another strip reuses its processed frame and never adds another filter.
pub(super) fn add_route(bank: &mut Bank, name: &str, effect: Effect) -> Option<Connection> {
    let id = bank.add_source(Input::System)?;
    let source = bank.channels.last_mut().unwrap();
    source.name = name.to_owned();
    source
        .inserts
        .as_mut()
        .unwrap()
        .add(Input::System, 0, effect);
    bank.sync_audio_channels();
    Some(Connection::Input(id))
}

fn route_picker(ui: &mut egui::Ui, route: &mut Connection, bank: &mut Bank) -> egui::Response {
    let mut add = None;
    let response = audio::connection_menu(ui, route, &bank.audio_inputs, |ui| {
        let options = [
            ("Bass", Effect::LowPass { hz: 180. }),
            (
                "Mids",
                Effect::Filter {
                    low: 180.,
                    high: 4000.,
                },
            ),
            ("Highs", Effect::HighPass { hz: 4000. }),
            (
                "Left",
                Effect::Channels {
                    channels: Channels::Left,
                },
            ),
            (
                "Right",
                Effect::Channels {
                    channels: Channels::Right,
                },
            ),
        ];
        let mut header = false;
        for (name, effect) in options {
            if bank.audio_inputs.iter().any(|b| b.name == name) {
                continue;
            }
            if !header {
                ui.separator();
                ui.weak("Create from input");
                header = true;
            }
            if ui
                .add_enabled(
                    bank.slots.len() < crate::signals::MAX_SIGNALS,
                    egui::Button::selectable(false, name),
                )
                .on_hover_text("Add an editable audio source to this scene and connect it here.")
                .clicked()
            {
                add = Some((name, effect));
                ui.close();
            }
        }
    });
    if let Some((name, effect)) = add
        && let Some(input) = add_route(bank, name, effect)
    {
        *route = input;
    }
    response
}

fn input_meter(
    ui: &mut egui::Ui,
    route: Connection,
    frame: &AnalysisFrame,
    color: Color32,
) -> bool {
    let feed = route.feed(frame);
    let h = (ui.available_height() - 32.).max(20.);
    let (plot, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
    ui.painter()
        .rect_filled(plot, 4., ui.visuals().extreme_bg_color);
    if feed.is_some() {
        audio_channel::spectrum_bars(ui, plot.shrink(4.), feed, color);
    } else {
        ui.painter().text(
            plot.center(),
            egui::Align2::CENTER_CENTER,
            if route == Connection::Off {
                "No audio"
            } else {
                "Waiting for audio"
            },
            FontId::proportional(11.),
            ui.visuals().weak_text_color(),
        );
    }
    ui.horizontal(|ui| {
        let edit = ui
            .add_enabled(route != Connection::Off, egui::Button::new("Edit source"))
            .on_hover_text("Inspect this input. Changes apply to every pane using it.")
            .clicked();
        if let Some(f) = feed {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let peak = f.peak[0].max(f.peak[1]);
                let label = if peak > 0.00001 {
                    format!("{:.1} dB", 20. * peak.log10())
                } else {
                    "−∞ dB".into()
                };
                ui.monospace(label)
                    .on_hover_text("Peak input level in dBFS");
            });
        }
        edit
    })
    .inner
}

impl SymphosApp {
    pub(super) fn signals_dock(&mut self, ui: &mut egui::Ui, rect: Rect, frame: &AnalysisFrame) {
        let show_gaps = self.appearance.show_panel_gaps;
        let rect = rect.shrink2(Vec2::new(0.0, workspace_ui::dock_inset(show_gaps)));
        ui.painter().rect_filled(
            rect,
            if show_gaps { 7.0 } else { 0.0 },
            self.theme.navigation,
        );
        let ids = self.open_panes();
        let body = rect.shrink(8.0);
        if !body.is_positive() {
            return;
        }
        let source_width = if ids.is_empty() {
            body.width()
        } else {
            (body.width() * 0.32).clamp(148.0, 224.0)
        };
        let sources = Rect::from_min_size(body.min, Vec2::new(source_width, body.height()));
        let mut source_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("audio-sources")
                .max_rect(sources),
        );
        source_ui.set_clip_rect(sources.intersect(ui.clip_rect()));
        workspace_ui::sidebar_style(&mut source_ui, &self.theme);
        self.signal_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .audio_sources(&mut source_ui);
        if !ids.is_empty() {
            let routes =
                Rect::from_min_max(Pos2::new(sources.right() + 12.0, body.top()), body.max);
            self.pane_audio(ui, routes, frame, &ids);
        }
        self.consume_signal_inspector_requests();
    }

    pub(super) fn modulation_dock(&mut self, ui: &mut egui::Ui, rect: Rect, frame: &AnalysisFrame) {
        self.signal_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .modulation_dock(
                ui,
                rect,
                frame,
                &self.theme,
                self.appearance.show_panel_gaps,
            );
        self.consume_signal_inspector_requests();
    }

    fn consume_signal_inspector_requests(&mut self) {
        let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
        if std::mem::take(&mut panel.master_settings_requested) {
            self.settings_window.open = true;
            self.settings_window.category = settings::Category::Audio;
        }
        if std::mem::take(&mut panel.inspect_requested) {
            self.inspecting_signal = true;
            self.inspecting_macro = None;
            self.sidebar_open = true;
        }
    }

    fn pane_audio(&mut self, ui: &mut egui::Ui, rect: Rect, frame: &AnalysisFrame, ids: &[usize]) {
        if !rect.is_positive() {
            return;
        }
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("pane-audio").max_rect(rect));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        workspace_ui::dock_style(&mut child);
        child.style_mut().override_font_id = Some(FontId::proportional(12.));
        child.spacing_mut().item_spacing = Vec2::new(0., 5.);
        child.spacing_mut().interact_size.y = 22.;
        child.spacing_mut().button_padding = Vec2::new(6., 3.);
        child
            .painter()
            .rect_filled(rect, 0.0, child.visuals().extreme_bg_color);
        let width = (rect.width() / ids.len() as f32).clamp(168., 212.);
        let height = rect.height().max(154.);
        let mut inspect = None;
        let mut edit = None;
        let stack = crate::layers::stack(&self.panes, ids);
        let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
        egui::ScrollArea::both()
            .id_salt("pane-routes")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.horizontal_top(|ui| {
                    for (n, &i) in ids.iter().enumerate() {
                        let (area, _) =
                            ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
                        if !ui.is_rect_visible(area) {
                            continue;
                        }
                        let pane = &mut self.panes[i];
                        let index = stack.iter().position(|&idx| idx == i).unwrap_or(n);
                        let color = mixer::channel_color(&self.theme, index);
                        let header = Rect::from_min_size(area.min, Vec2::new(width, 28.));
                        workspace_ui::strip_surface(ui, area, color, self.selected_pane == i);
                        let text = contrasting_color(color, Color32::WHITE, Color32::BLACK);
                        workspace_ui::strip_title(
                            ui,
                            header.shrink2(Vec2::new(8., 0.)),
                            format!("{}  {}", n + 1, pane.display_name()),
                            text,
                        );
                        if ui
                            .interact(header, ui.id().with(("inspect-pane", i)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Inspect this pane")
                            .clicked()
                        {
                            inspect = Some(i);
                        }
                        let mut body = area.shrink(8.);
                        body.min.y = header.bottom() + 8.;
                        let mut strip = ui.new_child(
                            egui::UiBuilder::new()
                                .id_salt(("route", pane.instance_id()))
                                .max_rect(body)
                                .layout(Layout::top_down(Align::Min)),
                        );
                        strip.set_clip_rect(body.intersect(ui.clip_rect()));
                        let response =
                            route_picker(&mut strip, &mut pane.audio_input, &mut panel.bank);
                        #[cfg(test)]
                        strip.data_mut(|d| {
                            d.insert_temp(egui::Id::new(("test-pane-route", i)), response.rect)
                        });
                        response.on_hover_text("Audio source for this pane");
                        pane.response_controls(&mut strip);
                        if input_meter(&mut strip, pane.audio_input, frame, color) {
                            edit = Some(i);
                        }
                    }
                });
            });
        drop(panel);
        if let Some(i) = inspect {
            self.inspect_panel(i);
        }
        if let Some(i) = edit {
            self.inspect_audio_signal(i);
        }
    }

    /// Jump to the existing source, without creating or substituting channels.
    pub(super) fn inspect_audio_signal(&mut self, index: usize) {
        let id = match self.panes[index].audio_input {
            Connection::Main => crate::signals::ui::MASTER_ID,
            Connection::Input(id) if id != crate::signals::ui::MASTER_ID => id,
            _ => return,
        };
        let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
        if id != crate::signals::ui::MASTER_ID
            && !panel.bank.audio_inputs.iter().any(|bus| bus.id == id)
        {
            return;
        }
        panel.selected = Some(id);
        panel.selected_insert = None;
        self.studio.mixer = false;
        self.recording.open = false;
        self.studio.modulation = false;
        panel.show_signals = true;
        self.scene_macros.open = false;
        self.inspecting_signal = true;
        self.inspecting_macro = None;
        self.sidebar_open = true;
    }

    pub(super) fn signal_inspector(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        frame: &AnalysisFrame,
    ) {
        let (selected, bank) = {
            let panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
            (panel.selected, panel.bank.clone())
        };
        let bus = selected
            .and_then(|id| bank.audio_inputs.iter().find(|b| b.id == id))
            .cloned();
        let Some(mut bus) = bus else {
            let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
            panel.show_inspector(ui, rect, frame, &self.theme);
            if std::mem::take(&mut panel.master_settings_requested) {
                self.settings_window.open = true;
                self.settings_window.category = settings::Category::Audio;
            }
            if std::mem::take(&mut panel.close_inspector) {
                self.sidebar_open = false;
            }
            return;
        };
        let insert_title = self
            .signal_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert_title(bus.id);
        let chained = self
            .signal_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .has_insert_channel(bus.id);
        let original = bus.clone();
        let mut editor = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("audio-signal-inspector", selected))
                .max_rect(rect),
        );
        editor.set_clip_rect(rect);
        workspace_ui::inspector_style(&mut editor, &self.theme);
        if workspace_ui::sidebar_header(
            &mut editor,
            Icon::AudioMappings,
            insert_title.as_deref().unwrap_or(&bus.name),
            if insert_title.is_some() {
                "Audio channel · Insert"
            } else {
                "Audio input"
            },
            &format!("System audio · {} kHz", frame.sample_rate / 1000),
            "Close audio inspector",
        )
        .clicked()
        {
            self.sidebar_open = false;
        }
        workspace_ui::inspector_scroll(
            &mut editor,
            ("audio-signal-properties", selected, insert_title.is_some()),
            |ui| {
                if chained {
                    self.signal_ui
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .chain_contents(ui, bus.id);
                } else {
                    audio_channel::controls(ui, &mut bus);
                }
                if insert_title.is_some() {
                    return;
                }
                if !chained {
                    audio_channel::inspector_group(ui, "Live spectrum", |ui| {
                        let output = frame
                            .signals
                            .as_ref()
                            .and_then(|s| s.audio.get(&bus.id))
                            .map(|f| f.frame.as_ref());
                        let (plot, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 100.0),
                            Sense::hover(),
                        );
                        let [r, g, b] = bus.color_rgb();
                        audio_channel::spectrum(ui, plot, output, Color32::from_rgb(r, g, b));
                    });
                }
                audio_channel::inspector_group(ui, "Connected sketches", |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("Choose where this audio is sent.")
                                .weak()
                                .size(11.0),
                        )
                        .wrap(),
                    );
                    for id in self.open_panes() {
                        ui.push_id(id, |ui| {
                                let pane = &mut self.panes[id];
                                let mut connected = pane.audio_input == Connection::Input(bus.id);
                                if ui.checkbox(&mut connected, format!("{} · {}", id + 1, pane.kind.label()))
                                    .help_text("Feed this channel's waveform, spectrum and measurements to the sketch. Uncheck to disconnect; no replacement source is created.").changed() {
                                    pane.audio_input = if connected { Connection::Input(bus.id) } else { Connection::Off };
                                }
                                if connected {
                                    egui::CollapsingHeader::new("Sketch response").show(ui, |ui| {
                                        let routed = pane.routed_frame(frame);
                                        pane.input_controls(ui, &routed);
                                    });
                                }
                            });
                    }
                    if self.open_panes().is_empty() {
                        ui.weak("Add a visualizer to connect this audio signal.");
                    }
                });
            },
        );
        if !chained
            && bus != original
            && let Some(destination) = self
                .signal_ui
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .bank
                .audio_inputs
                .iter_mut()
                .find(|b| b.id == bus.id)
        {
            *destination = bus;
        }
    }
}

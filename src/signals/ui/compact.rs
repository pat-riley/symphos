//! Source management for the audio routing and modulation docks.
use super::*;

impl Panel {
    pub(crate) fn audio_sources(&mut self, ui: &mut egui::Ui) {
        self.bank.sync_slots();
        ui.horizontal_wrapped(|ui| {
            ui.strong("Audio sources");
            if ui
                .add_enabled(
                    self.bank.slots.len() < MAX_SIGNALS,
                    egui::Button::new("+ Audio"),
                )
                .on_hover_text("Create a source you can assign to any pane")
                .clicked()
            {
                self.act(StripAction::AddAudioAt(self.bank.slots.len()));
                self.selected_insert = None;
                self.reveal_selected = true;
            }
        });
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            if ui
                .selectable_label(
                    self.selected == Some(MASTER_ID),
                    audio::default_source_label(ui.ctx()),
                )
                .clicked()
            {
                self.act(StripAction::Select(MASTER_ID));
            }
            if ui.small_button("Settings").clicked() {
                self.master_settings_requested = true;
            }
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("audio-sources")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut action = None;
                let slots = self.bank.slots.clone();
                for (slot, id) in slots.into_iter().enumerate() {
                    let Some(bus) =
                        id.and_then(|id| self.bank.audio_inputs.iter().find(|b| b.id == id))
                    else {
                        continue;
                    };
                    let id = bus.id;
                    let name = bus.name.clone();
                    let [r, g, b] = bus.color_rgb();
                    let color = egui::Color32::from_rgb(r, g, b);
                    let definition = self.bank.channels.iter().find(|d| d.id == id);
                    let bound = self.audio_consumers.get(&id).map_or(0, Vec::len);
                    let row = ui
                        .push_id(id, |ui| {
                            ui.horizontal(|ui| {
                                let (dot, _) = ui
                                    .allocate_exact_size(egui::vec2(7., 7.), egui::Sense::hover());
                                ui.painter().circle_filled(dot.center(), 3.0, color);
                                let button =
                                    egui::Button::selectable(self.selected == Some(id), &name)
                                        .truncate();
                                let selected = ui.add_sized(
                                    [(ui.available_width() - 37.).max(24.), 22.],
                                    button,
                                );
                                #[cfg(test)]
                                ui.data_mut(|d| {
                                    d.insert_temp(
                                        egui::Id::new(("test-audio-source", id)),
                                        selected.rect,
                                    )
                                });
                                if selected
                                    .on_hover_text(format!("{name} · {bound} connected panes"))
                                    .clicked()
                                {
                                    action = Some(StripAction::Select(id));
                                }
                                ui.menu_button("•••", |ui| {
                                    if let Some(d) = definition {
                                        action = channel_menu(
                                            ui,
                                            Some(d),
                                            slot,
                                            self.can_paste(),
                                            self.bank.slots.len() < MAX_SIGNALS,
                                            self.deleted.is_some() || self.deleted_audio.is_some(),
                                            None,
                                        );
                                    } else {
                                        action = audio_channel::menu(
                                            ui,
                                            bus,
                                            slot,
                                            self.bank.slots.len() < MAX_SIGNALS,
                                        );
                                    }
                                });
                            })
                        })
                        .inner;
                    self.rename_field(ui, row.response.rect.shrink2(egui::vec2(12.0, 0.0)), id);
                    if self.reveal_selected && self.selected == Some(id) {
                        row.response.scroll_to_me(None);
                    }
                }
                if let Some(action) = action {
                    self.act(action);
                }
            });
        self.reveal_selected = false;
    }

    pub(crate) fn modulation_dock(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        frame: &AnalysisFrame,
        theme: &AppTheme,
        show_gaps: bool,
    ) {
        let rect = rect.shrink2(egui::vec2(0.0, workspace_ui::dock_inset(show_gaps)));
        ui.painter()
            .rect_filled(rect, if show_gaps { 7.0 } else { 0.0 }, theme.navigation);
        let bounds = rect.shrink(8.0);
        let mut page = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("modulation")
                .max_rect(bounds),
        );
        page.set_clip_rect(bounds.intersect(ui.clip_rect()));
        workspace_ui::sidebar_style(&mut page, theme);
        page.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(self.bank.slots.len() < MAX_SIGNALS, |ui| {
                if ui.button("+ LFO").clicked()
                    && let Some(id) = self.bank.add_source(Input::Lfo)
                {
                    self.act(StripAction::Select(id));
                    self.reveal_selected = true;
                }
                ui.menu_button("+ Audio response", |ui| {
                    for kind in crate::signals::guided::Kind::ALL
                        .into_iter()
                        .filter(|k| *k != crate::signals::guided::Kind::Audio)
                    {
                        if ui
                            .button(kind.label())
                            .on_hover_text(kind.description())
                            .clicked()
                        {
                            self.act(StripAction::AddGuided(kind, self.bank.slots.len()));
                            self.reveal_selected = true;
                            ui.close();
                        }
                    }
                });
                if ui.button("+ MIDI").clicked()
                    && let Some(id) = self.bank.add_source(Input::Midi)
                {
                    self.act(StripAction::Select(id));
                    self.reveal_selected = true;
                }
            });
        });
        page.separator();
        let area = page.available_rect_before_wrap();
        self.refresh_previews();
        self.show_mixer(&mut page, area, frame, false, theme, false, true);
    }
}

//! The dock is a quick source list. The mixer and inspector edit the very same bank.
use super::*;

impl Panel {
    pub(crate) fn dock(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        frame: &AnalysisFrame,
        theme: &AppTheme,
    ) {
        self.close_inspector = false;
        let bounds = rect.shrink(8.);
        let mut page = ui.new_child(egui::UiBuilder::new().id_salt("sources").max_rect(bounds));
        page.set_clip_rect(bounds.intersect(ui.clip_rect()));
        workspace_ui::sidebar_style(&mut page, theme);
        let ui = &mut page;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Signals");
            ui.add_enabled_ui(self.bank.channels.len() < MAX_SIGNALS, |ui| {
                if ui.button("+ LFO").clicked()
                    && let Some(id) = self.bank.add_source(Input::Lfo)
                {
                    self.selected = Some(id);
                }
                ui.menu_button("+ Audio", |ui| {
                    for kind in crate::signals::guided::Kind::ALL {
                        if ui
                            .button(kind.label())
                            .on_hover_text(kind.description())
                            .clicked()
                        {
                            self.act(StripAction::AddGuided(kind, self.bank.slots.len()));
                            ui.close();
                        }
                    }
                });
                if ui.button("+ MIDI").clicked()
                    && let Some(id) = self.bank.add_source(Input::Midi)
                {
                    self.act(StripAction::Select(id));
                }
            });
            if ui
                .selectable_label(
                    self.advanced,
                    if self.advanced { "Simple" } else { "Advanced" },
                )
                .clicked()
            {
                self.advanced = !self.advanced;
            }
        });
        ui.separator();
        if self.advanced {
            let area = ui.available_rect_before_wrap();
            self.show(ui, area, frame, false, theme);
            return;
        }
        self.refresh_previews();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| self.source_list(ui, frame, theme));
        self.bank.sync_audio_channels();
    }
    fn source_list(&mut self, ui: &mut egui::Ui, frame: &AnalysisFrame, theme: &AppTheme) {
        let reveal = std::mem::take(&mut self.reveal_selected);
        let master = ui.horizontal_wrapped(|ui| {
            if ui
                .button(audio::default_source_label(ui.ctx()))
                .on_hover_text("Inspect the main input")
                .clicked()
            {
                self.act(StripAction::Select(MASTER_ID));
            }
            let width = (ui.available_width() - 116.).clamp(64., 220.);
            let (area, _) = ui.allocate_exact_size(egui::vec2(width, 34.), egui::Sense::hover());
            audio_channel::spectrum(ui, area, Some(frame), theme.accent);
            if ui.button("Audio settings").clicked() {
                self.master_settings_requested = true;
            }
        });
        if reveal && self.selected == Some(MASTER_ID) {
            master.response.scroll_to_me(None);
        }
        if self.bank.channels.is_empty() {
            ui.weak("Sketches already respond to audio. Add a signal to drive a macro or customize a source.");
        }
        let mut action = None;
        for (i, d) in self.bank.channels.iter_mut().enumerate() {
            let value = if d.has_control_output() {
                self.snapshot.values.get(&d.id).map_or(0., |v| v.value)
            } else {
                self.snapshot
                    .audio
                    .get(&d.id)
                    .map_or(0., |f| f.frame.mix_rms.sqrt())
            };
            let row = ui.push_id(d.id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut d.enabled, "")
                        .on_hover_text("Enable signal");
                    let name = if d.input == Input::Lfo && d.name.starts_with("LFO ") {
                        d.name.clone()
                    } else {
                        format!("{} {}", i + 1, d.name)
                    };
                    let select =
                        egui::Button::selectable(self.selected == Some(d.id), name).truncate();
                    if ui
                        .add_sized([ui.available_width().min(154.), 24.], select)
                        .on_hover_text("Edit signal")
                        .clicked()
                    {
                        action = Some(StripAction::Select(d.id));
                    }
                    output_meter(ui, theme, d, value);
                    if d.input == Input::Lfo {
                        ui.add(
                            egui::DragValue::new(&mut d.lfo.rate)
                                .speed(0.01)
                                .range(0.01..=20.)
                                .suffix(" Hz"),
                        );
                        ui.add(
                            egui::DragValue::new(&mut d.lfo.depth)
                                .speed(0.01)
                                .range(0.0..=1.)
                                .prefix("Depth "),
                        );
                    }
                    ui.menu_button("•••", |ui| {
                        for (label, cmd) in [
                            ("Edit", StripAction::Select(d.id)),
                            ("Delete", StripAction::Delete(d.id)),
                        ] {
                            if ui.button(label).clicked() {
                                action = Some(cmd);
                                ui.close();
                            }
                        }
                    });
                });
            });
            if reveal && self.selected == Some(d.id) {
                row.response.scroll_to_me(None);
            }
        }
        if let Some(cmd) = action {
            self.act(cmd);
        }
    }
}

fn output_meter(ui: &mut egui::Ui, theme: &AppTheme, d: &Definition, value: f32) {
    let (meter, _) = ui.allocate_exact_size(egui::vec2(88., 5.), egui::Sense::hover());
    ui.painter().rect_filled(meter, 2., theme.card);
    let mut fill = meter;
    if d.input == Input::Lfo && d.lfo.bipolar {
        let x = meter.center().x + value.clamp(-1., 1.) * meter.width() * 0.5;
        fill.min.x = meter.center().x.min(x);
        fill.max.x = meter.center().x.max(x);
    } else {
        fill.max.x = fill.min.x + meter.width() * value.abs().min(1.);
    }
    ui.painter().rect_filled(fill, 2., channel_color(d));
}

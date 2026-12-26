use super::*;
use crate::modules::{property_row, settings_group};
use crate::workspace_ui::{preference_row as row, preference_section as section};
use egui::{self, RichText};

impl Runtime {
    pub fn settings(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.snapshot.load_full();
        section(ui, "MIDI inputs");
        ui.weak("Signals feeds modulation. Sync accepts MIDI Clock. Remote enables mapping and launch pads.");
        if let Some(error) = &snapshot.error {
            ui.colored_label(ui.visuals().warn_fg_color, error);
        }
        let mut changed = false;
        let prefs = &mut self.preferences_value;
        for port in &snapshot.ports {
            ui.push_id(port.id, |ui| {
                row(ui, &port.name, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let enabled = prefs.enabled.contains(&port.id);
                        let mut roles = [
                            ("Signals", &mut prefs.no_signal),
                            ("Sync", &mut prefs.no_sync),
                            ("Remote", &mut prefs.no_remote),
                        ].map(|(name, excluded)| (name, enabled && !excluded.contains(&port.id), excluded));
                        let mut touched = false;
                        for (name, on, _) in &mut roles {
                            touched |= ui.checkbox(on, *name).changed();
                        }
                        if touched {
                            if roles.iter().any(|(_, on, _)| *on) {
                                prefs.enabled.insert(port.id);
                            } else {
                                prefs.enabled.remove(&port.id);
                            }
                            for (_, on, excluded) in roles {
                                if on {
                                    excluded.remove(&port.id);
                                } else {
                                    excluded.insert(port.id);
                                }
                            }
                            changed = true;
                        }
                    });
                });
                if prefs.enabled.contains(&port.id) && !prefs.no_remote.contains(&port.id) {
                    row(ui, "Pad LED output", |ui| {
                        let mut selected = prefs.feedback.get(&port.id).copied();
                        let previous = selected;
                        let label = selected.map_or("Off", |id| {
                            snapshot.outputs.iter().find(|p| p.id == id)
                                .map_or("Disconnected", |p| p.name.as_str())
                        });
                        let output = crate::dropdown::ComboBox::from_id_salt("led-out")
                            .selected_text(label).truncate().width(ui.available_width())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut selected, None, "Off");
                                for out in &snapshot.outputs {
                                    ui.selectable_value(&mut selected, Some(out.id), &out.name);
                                }
                            });
                        output.response.help_text("Send pad feedback to a compatible controller. Avoid routing this output back into a MIDI input.");
                        if previous != selected {
                            if let Some(id) = selected {
                                prefs.feedback.insert(port.id, id);
                            } else {
                                prefs.feedback.remove(&port.id);
                            }
                            changed = true;
                        }
                    });
                }
            });
        }
        row(ui, "Takeover", |ui| {
            changed |= ui
                .checkbox(&mut prefs.pickup, "Pickup")
                .help_text("Wait for the knob to cross the current value after switching clips.")
                .changed();
        });
        for id in self.preferences_value.enabled.clone() {
            if !snapshot.ports.iter().any(|p| p.id == id) {
                row(ui, &format!("Input {id} · disconnected"), |ui| {
                    if ui.small_button("Forget").clicked() {
                        self.preferences_value.enabled.remove(&id);
                        self.preferences_value.feedback.remove(&id);
                        self.preferences_value.no_remote.remove(&id);
                        self.preferences_value.no_signal.remove(&id);
                        self.preferences_value.no_sync.remove(&id);
                        changed = true;
                    }
                });
            }
        }
        if snapshot.ports.iter().all(|p| p.id == VIRTUAL_PORT) {
            ui.small("No hardware inputs found. Connect a USB MIDI device or enable a virtual MIDI bus; the list updates automatically.");
        }
        if changed {
            self.save_preferences();
        }
        if let Some(error) = &self.save_error {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("Could not save MIDI preferences: {error}"),
            );
        }
        section(ui, "Incoming activity");
        let signals = self.signals.load();
        if let Some(event) = snapshot
            .events
            .back()
            .into_iter()
            .chain(signals.events.back())
            .max_by_key(|e| e.serial)
        {
            row(ui, "Input", |ui| {
                ui.add(egui::Label::new(snapshot.port_name(event.port)).truncate());
            });
            row(ui, "Last message", |ui| {
                ui.add(egui::Label::new(RichText::new(event.label()).monospace()).truncate());
            });
        } else {
            ui.weak("Move a control or play a note on an enabled input.");
        }
        row(ui, "Held MIDI values", |ui| {
            if ui.button("Reset values").help_text("Clear held notes, controller values and sustain if a device stops without sending note-off. Inputs stay connected; the next message resumes control.").clicked() { self.panic.store(true,Ordering::Relaxed); }
        });
        if snapshot.dropped > 0 {
            ui.colored_label(ui.visuals().warn_fg_color,format!("{} packets dropped during overload. Held values were cleared to avoid stuck notes.", snapshot.dropped));
        }
        section(ui, "From a DAW");
        ui.weak("Send a MIDI track to “Symphos Input” on channel 1–16. In Signals, select that input and channel, then learn a note or controller. Supports CC, notes, pitch bend and aftertouch.");
    }
}

pub fn binding_editor(
    ui: &mut egui::Ui,
    binding: &mut Binding,
    snapshot: &Snapshot,
    learn: &mut Option<u64>,
) {
    // Learn ignores history already present when armed, and ignores note-offs,
    // clocks and system traffic. Learn the first subsequent supported event.
    if let Some(after) = *learn
        && let Some(event) = snapshot.events.iter().find(|e| e.serial > after)
    {
        binding.port = Some(event.port);
        binding.channel = Some(event.channel);
        binding.message =
            if binding.message == Message::NoteGate && event.message == Message::NoteVelocity {
                Message::NoteGate
            } else {
                event.message
            };
        binding.number = event.number;
        *learn = None;
    }
    settings_group(ui, "MIDI mapping", |ui| {
        property_row(ui, "MIDI input", |ui| {
            crate::dropdown::ComboBox::from_id_salt("midi-port").width(ui.available_width()).truncate()
                .selected_text(binding.port.map_or("All enabled inputs".into(),|id|snapshot.port_name(id)))
                .show_ui(ui,|ui| {
                    ui.selectable_value(&mut binding.port,None,"All enabled inputs");
                    for port in &snapshot.ports {
                        ui.add_enabled_ui(snapshot.enabled.contains(&port.id),|ui| {
                            ui.selectable_value(&mut binding.port,Some(port.id),&port.name);
                        });
                    }
                }).response.help_text("Filter this signal to one enabled MIDI input or listen to all enabled inputs. Configure input availability in Settings → MIDI.");
        });
        property_row(ui, "MIDI channel", |ui| {
            crate::dropdown::ComboBox::from_id_salt("midi-channel")
                .width(ui.available_width())
                .selected_text(
                    binding
                        .channel
                        .map_or("All channels".into(), |c| format!("Channel {c}")),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut binding.channel, None, "All channels");
                    for c in 1..=16 {
                        ui.selectable_value(&mut binding.channel, Some(c), format!("Channel {c}"));
                    }
                });
        });
        property_row(ui, "Message", |ui| {
            message_picker(ui, &mut binding.message);
        });
        if binding.message.numbered() {
            let notes = binding.message != Message::ControlChange;
            property_row(ui, if notes { "Note" } else { "CC number" }, |ui| {
                if notes {
                    let mut any = binding.number.is_none();
                    if ui.checkbox(&mut any, "Any").changed() {
                        binding.number = if any { None } else { Some(60) };
                    }
                }
                if let Some(number) = &mut binding.number {
                    ui.add(egui::DragValue::new(number).range(0..=127));
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.add(egui::Button::selectable(learn.is_some(),if learn.is_some(){"Cancel Learn"}else{"Learn MIDI"})).help_text("Click Learn, then move a hardware control or play a note. Captures the input port, MIDI channel, message type and controller/note number. No new signal channels are created.").clicked() {
                *learn = if learn.is_some(){None}else{Some(snapshot.serial)};
            }
            if learn.is_some() { ui.label(RichText::new("Listening…").color(ui.visuals().selection.stroke.color)); }
        });
        ui.small(binding.message.description());
        if !snapshot.available(binding) {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Input unavailable. Enable or reconnect it in Settings → MIDI.",
            );
        }
        let value = snapshot.value(binding);
        property_row(ui, "MIDI value", |ui| {
            ui.monospace(format!("{value:.3}"));
        });
        if let Some(event) = snapshot.events.back() {
            ui.small(format!("Last received: {}", event.label()));
        }
    });
    binding.sanitize();
}
pub fn message_picker(ui: &mut egui::Ui, message: &mut Message) {
    crate::dropdown::ComboBox::from_id_salt("midi-message")
        .width(ui.available_width())
        .truncate()
        .selected_text(message.label())
        .show_ui(ui, |ui| {
            for kind in Message::ALL {
                ui.selectable_value(message, kind, kind.label())
                    .help_text(kind.description());
            }
        })
        .response
        .help_text(message.description());
}

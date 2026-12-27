//! Logic-style insert slots and visual editors for typed, built-in processors.
use super::*;
use crate::signals::inserts::{BeatOutput, Data, Detector, Effect, Monitor};
#[derive(Clone, Copy)]
struct InsertDrag {
    channel: u64,
    insert: u64,
}

fn insert_menu(ui: &mut egui::Ui, d: &Definition, index: usize) -> Option<StripAction> {
    let mut action = None;
    let chain = d.inserts.as_ref().unwrap();
    let data = chain.data_at(d.input, index);
    ui.add_enabled_ui(chain.stages.len() < crate::signals::inserts::MAX_INSERTS, |ui| {
        let button = insert_button(ui, "+ Insert", false, egui::Sense::click()).help_text("Add a processor at this position. Only inserts compatible with the incoming data type are offered. Audio detectors convert audio to control values; the audio feed remains available to sketches.");
        crate::dropdown::context_popup(ui, egui::Popup::menu(&button))
            .gap(5.0)
            .width(180.0)
            .show(|ui| {
                ui.small(if data == Data::Audio { "Audio effects & detectors" } else { "Control processors" });
                crate::dropdown::menu_separator(ui);
                for effect in Effect::choices(data) {
                    let mut candidate = chain.clone();
                    let compatible = candidate.add(d.input, index, effect.clone()).is_some();
                    if ui.add_enabled(compatible, egui::Button::new(effect.label())).help_text(effect.description()).clicked() {
                        action = Some(StripAction::AddEffect(d.id, index, effect));
                        ui.close();
                    }
                }
            });
    });
    action
}

const INSERT_HEIGHT: f32 = 22.0;

fn insert_button(
    ui: &mut egui::Ui,
    label: impl Into<String>,
    selected: bool,
    sense: egui::Sense,
) -> egui::Response {
    ui.scope(|ui| {
        let text = ui.visuals().text_color();
        let accent = ui.visuals().selection.bg_fill;
        let widgets = &mut ui.visuals_mut().widgets;
        for (widget, tint, border) in [
            (
                &mut widgets.inactive,
                if selected { 0.04 } else { 0.0 },
                0.28,
            ),
            (&mut widgets.hovered, 0.07, 0.45),
            (&mut widgets.open, 0.07, 0.45),
            (&mut widgets.active, 0.11, 0.55),
        ] {
            widget.weak_bg_fill = text.gamma_multiply(tint);
            widget.bg_fill = widget.weak_bg_fill;
            widget.bg_stroke = egui::Stroke::new(
                1.0,
                if selected {
                    accent
                } else {
                    text.gamma_multiply(border)
                },
            );
            widget.fg_stroke.color = text;
            widget.expansion = 0.0;
        }
        ui.add_sized(
            [ui.available_width(), INSERT_HEIGHT],
            egui::Button::new(egui::RichText::new(label.into()).size(11.0))
                .corner_radius(3.0)
                .sense(sense),
        )
    })
    .inner
}

pub(super) struct StripOutput {
    pub action: Option<StripAction>,
    pub over_inserts: bool,
}
fn slot_list(
    ui: &mut egui::Ui,
    d: &Definition,
    selected: Option<(u64, u64)>,
    append: bool,
) -> Option<StripAction> {
    let mut action = None;
    let chain = d.inserts.as_ref().unwrap();
    for (i, insert) in chain.stages.iter().enumerate() {
        let label = if insert.enabled {
            insert.effect.label().to_owned()
        } else {
            format!("{} · off", insert.effect.label())
        };
        let color = channel_color(d);
        let response = workspace_ui::drag_cursor(insert_button(
            ui,
            label,
            selected == Some((d.id, insert.id)),
            egui::Sense::click_and_drag(),
        ))
        .help_text(insert.effect.description());
        if response.clicked() || response.secondary_clicked() {
            action = Some(StripAction::InspectEffect(d.id, insert.id));
        }
        if response.drag_started() {
            response.dnd_set_drag_payload(InsertDrag {
                channel: d.id,
                insert: insert.id,
            });
        }
        if let Some(payload) = response.dnd_hover_payload::<InsertDrag>()
            && payload.channel == d.id
        {
            let boundary = i + usize::from(
                ui.ctx()
                    .pointer_interact_pos()
                    .is_some_and(|p| p.y > response.rect.center().y),
            );
            let mut check = chain.clone();
            let valid = check.move_to(d.input, payload.insert, boundary);
            ui.painter().hline(
                response.rect.x_range(),
                if boundary == i {
                    response.rect.top()
                } else {
                    response.rect.bottom()
                },
                egui::Stroke::new(
                    1.5,
                    if valid {
                        color
                    } else {
                        ui.visuals().error_fg_color
                    },
                ),
            );
            if ui.input(|i| i.pointer.any_released()) && valid {
                action = Some(StripAction::MoveEffect(d.id, payload.insert, boundary));
                egui::DragAndDrop::take_payload::<InsertDrag>(ui.ctx());
            }
        }
        crate::dropdown::context_popup(ui, egui::Popup::context_menu(&response)).show(|ui| {
            if ui
                .button(if insert.enabled { "Bypass" } else { "Enable" })
                .clicked()
            {
                action = Some(StripAction::BypassEffect(d.id, insert.id));
                ui.close();
            }
            for (label, boundary) in [
                ("Move earlier", i.saturating_sub(1)),
                ("Move later", (i + 2).min(chain.stages.len())),
            ] {
                let mut candidate = chain.clone();
                if ui
                    .add_enabled(
                        candidate.move_to(d.input, insert.id, boundary) && candidate != *chain,
                        egui::Button::new(label),
                    )
                    .clicked()
                {
                    action = Some(StripAction::MoveEffect(d.id, insert.id, boundary));
                    ui.close();
                }
            }
            if ui
                .button(if insert.effect.input() != insert.effect.output() {
                    "Remove detector + following controls"
                } else {
                    "Remove insert"
                })
                .clicked()
            {
                action = Some(StripAction::RemoveEffect(d.id, insert.id));
                ui.close();
            }
        });
    }
    if append && let Some(a) = insert_menu(ui, d, chain.stages.len()) {
        action = Some(a);
    }
    action
}

#[allow(clippy::too_many_arguments)]
pub(super) fn strip(
    ui: &mut egui::Ui,
    rect: Rect,
    slot: usize,
    d: &mut Definition,
    mut bus: Option<&mut audio::InputBus>,
    snapshot: &Snapshot,
    selected: bool,
    history: Option<&history::History>,
    panes: &mut [crate::modules::ModulePane],
    pane_ids: &[usize],
) -> StripOutput {
    let color = channel_color(d);
    let [r, g, b] = d.color_rgb();
    let ink = if 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * (b as f32) < 110.0 {
        egui::Color32::WHITE
    } else {
        egui::Color32::from_rgb(12, 18, 26)
    };
    workspace_ui::strip_surface(ui, rect, color, selected);
    let title = Rect::from_min_max(rect.min, egui::pos2(rect.right() - 24.0, rect.top() + 28.0));
    workspace_ui::strip_title(
        ui,
        title.shrink2(egui::vec2(8.0, 0.0)),
        format!("{} {}", slot + 1, d.name),
        ink,
    );
    let response=workspace_ui::drag_cursor(ui.interact(title,ui.id().with("insert-channel-title"),egui::Sense::click_and_drag())).help_text("Select channel · double-click to rename · drag to reorder · right-click for channel actions");
    #[cfg(test)]
    ui.data_mut(|data| data.insert_temp(egui::Id::new(("test-audio-source", d.id)), response.rect));
    let mut action = if response.double_clicked() {
        Some(StripAction::Rename(d.id))
    } else {
        response.clicked().then_some(StripAction::Select(d.id))
    };
    if response.drag_started() {
        response.dnd_set_drag_payload(ChannelDrag(d.id));
    }
    let close = Rect::from_min_size(
        egui::pos2(rect.right() - 23.0, rect.top() + 2.0),
        egui::vec2(21.0, 24.0),
    );
    icons::paint(ui, close.shrink(5.0), Icon::Close, ink);
    if ui
        .interact(
            close,
            ui.id().with("delete-insert-channel"),
            egui::Sense::click(),
        )
        .clicked()
    {
        action = Some(StripAction::Delete(d.id));
    }
    #[cfg(test)]
    let bottom = rect.bottom() - outputs::footer_height(rect.height());
    let audio_source = d.input == Input::System;
    let audio_only = audio_source && !d.has_control_output();
    let row = outputs::top_controls(rect);
    let mut controls = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("signal-source")
            .max_rect(row)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    controls.set_clip_rect(row.intersect(ui.clip_rect()));
    controls.style_mut().override_font_id = Some(egui::FontId::proportional(11.0));
    controls.spacing_mut().interact_size.y = 22.;
    controls.spacing_mut().item_spacing.y = 2.;
    if audio_source {
        if let Some(bus) = bus.as_deref_mut() {
            audio::hardware_picker(&mut controls, &mut bus.hardware, Some(&mut d.audio_input));
        } else {
            controls.label(audio::default_source_label(controls.ctx()));
        }
        super::guided::part_picker(&mut controls, d);
        if audio_only {
            super::compact::response_picker(&mut controls, d);
        } else {
            super::guided::type_picker(&mut controls, d);
        }
        super::compact::destinations(
            &mut controls,
            panes,
            pane_ids,
            audio::Connection::Input(d.id),
        );
    } else if controls
        .add_sized(
            [row.width(), 22.],
            egui::Button::new(if d.input == Input::Lfo {
                "Edit LFO…"
            } else {
                "Edit MIDI…"
            }),
        )
        .clicked()
    {
        action = Some(StripAction::Processor(d.id));
    }
    let graph = outputs::graph(rect, controls.min_rect().bottom());
    let frame = snapshot.audio.get(&d.id).map(|f| f.frame.as_ref());
    let (audio_rect, modulation_rect) = if audio_only {
        (graph, Rect::NOTHING)
    } else if audio_source {
        outputs::layout(graph, true, true)
    } else {
        (Rect::NOTHING, graph)
    };
    #[cfg(test)]
    ui.data_mut(|data| {
        data.insert_temp(egui::Id::new(("signal-audio-output", d.id)), audio_rect);
        data.insert_temp(
            egui::Id::new(("signal-modulation-output", d.id)),
            modulation_rect,
        );
        data.insert_temp(
            egui::Id::new(("signal-output-footer", d.id)),
            Rect::from_min_max(egui::pos2(rect.left(), bottom), rect.max),
        );
    });
    if audio_source {
        outputs::audio(ui, audio_rect, frame, color, true);
    }
    if !audio_only {
        outputs::modulation(
            ui,
            modulation_rect,
            d,
            &snapshot.values.get(&d.id).cloned().unwrap_or_default(),
            history,
            color,
        );
    }
    if audio_only && let Some(bus) = bus {
        bus.enabled = d.enabled;
        bus.solo = d.solo;
        audio_channel::footer(ui, rect, bus, frame, color, ink, true);
        d.enabled = bus.enabled;
        d.solo = bus.solo;
    } else {
        channel_footer_impl(
            ui,
            rect,
            d,
            &snapshot.values.get(&d.id).cloned().unwrap_or_default(),
            color,
            ink,
            true,
        );
    }
    StripOutput {
        action,
        over_inserts: false,
    }
}

impl Panel {
    pub(crate) fn insert_title(&self, id: u64) -> Option<String> {
        self.selected_insert
            .filter(|(channel, _)| *channel == id)
            .and_then(|(_, insert)| {
                self.bank
                    .channels
                    .iter()
                    .find(|d| d.id == id)?
                    .inserts
                    .as_ref()?
                    .stages
                    .iter()
                    .find(|s| s.id == insert)
                    .map(|s| s.effect.label().to_owned())
            })
    }
    pub(crate) fn has_insert_channel(&self, id: u64) -> bool {
        self.bank
            .channels
            .iter()
            .any(|d| d.id == id && d.inserts.is_some())
    }
    pub(crate) fn chain_contents(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(mut d) = self.bank.channels.iter().find(|d| d.id == id).cloned() else {
            return;
        };
        if d.inserts.is_none() {
            return;
        }
        let mut action = None;
        if let Some((_, insert_id)) = self.selected_insert.filter(|(channel, _)| *channel == id) {
            if ui.small_button("Back to signal").clicked() {
                self.selected_insert = None;
            }
            if let Some(insert) = d
                .inserts
                .as_mut()
                .unwrap()
                .stages
                .iter_mut()
                .find(|s| s.id == insert_id)
            {
                ui.add_space(8.0);
                ui.checkbox(&mut insert.enabled,"Insert enabled").help_text("Bypassed effects pass their input through. A bypassed detector silences the control branch while preserving audio.");
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(insert.effect.description())
                            .weak()
                            .size(11.0),
                    )
                    .wrap(),
                );
                let monitor = self
                    .snapshot
                    .inserts
                    .get(&id)
                    .and_then(|m| m.iter().find(|m| m.id == insert.id));
                audio_channel::inspector_group(ui, "Live monitor", |ui| {
                    scope(
                        ui,
                        monitor,
                        channel_color_from_rgb(
                            d.color
                                .unwrap_or(CHANNEL_COLORS[(id.saturating_sub(1) % 8) as usize]),
                        ),
                    );
                    if insert.effect.input() == Data::Audio {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 82.0),
                            egui::Sense::hover(),
                        );
                        audio_channel::spectrum(
                            ui,
                            rect,
                            self.snapshot.audio.get(&id).map(|f| f.frame.as_ref()),
                            channel_color_from_rgb(
                                d.color
                                    .unwrap_or(CHANNEL_COLORS[(id.saturating_sub(1) % 8) as usize]),
                            ),
                        );
                    }
                });
                audio_channel::inspector_group(ui, "Controls", |ui| {
                    effect_controls(ui, &mut insert.effect, monitor);
                });
                if ui
                    .small_button(if insert.effect.input() != insert.effect.output() {
                        "Remove detector + following controls"
                    } else {
                        "Remove insert"
                    })
                    .clicked()
                {
                    action = Some(StripAction::RemoveEffect(id, insert_id));
                }
            } else {
                self.selected_insert = None;
            }
        } else {
            audio_channel::inspector_group(ui, "Source", |ui| {
                property_row(ui, "Name", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut d.name)
                            .char_limit(80)
                            .desired_width(ui.available_width()),
                    );
                });
                property_row(ui, "Type", |ui| {
                    ui.label(match d.input {
                        Input::System => "Audio",
                        Input::Lfo => "LFO",
                        _ => "MIDI",
                    });
                });
                property_row(ui, "Enabled", |ui| {
                    ui.checkbox(&mut d.enabled, "");
                });
                if d.input == Input::System {
                    property_row(ui, "Capture", |ui| {
                        if let Some(bus) =
                            self.bank.audio_inputs.iter_mut().find(|bus| bus.id == id)
                        {
                            audio::hardware_picker(ui, &mut bus.hardware, Some(&mut d.audio_input));
                        }
                    });
                    super::guided::part_controls(ui, &mut d);
                    property_row(ui, "Filter", |ui| {
                        super::compact::response_picker(ui, &mut d)
                    });
                    if self
                        .bank
                        .audio_inputs
                        .iter()
                        .any(|bus| bus.id == id && bus.hardware.is_none())
                    {
                        property_row(ui, "Upstream", |ui| {
                            let buses: Vec<_> = self
                                .bank
                                .audio_inputs
                                .iter()
                                .filter(|bus| bus.id != id)
                                .cloned()
                                .collect();
                            audio::connection_picker(ui, &mut d.audio_input, &buses);
                        });
                    }
                }
                if d.input == Input::Lfo {
                    lfo_editor(ui, d.id, &mut d.lfo);
                }
                if d.input == Input::Midi {
                    let mut learn = self
                        .midi_learning
                        .filter(|(channel, _)| *channel == id)
                        .map(|(_, serial)| serial);
                    crate::midi::ui::binding_editor(
                        ui,
                        &mut d.midi,
                        &self.midi_snapshot,
                        &mut learn,
                    );
                    self.midi_learning = learn.map(|serial| (id, serial));
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 112.0),
                        egui::Sense::hover(),
                    );
                    midi_preview::draw(
                        ui,
                        rect,
                        &d.midi,
                        &self.midi_snapshot,
                        self.midi_history.get(&id),
                        self.snapshot.time,
                        channel_color(&d),
                    );
                }
            });
            super::guided::response_controls(ui, &mut d, &self.snapshot);
            self.audio_output_preview(ui, &d);
            if d.has_control_output() {
                self.guided_preview(ui, &d);
            } else {
                audio_channel::inspector_group(ui, "Modulation output", |ui| {
                    ui.weak("No detector selected. Choose a signal type above to drive macros and parameters. The audio output remains available.");
                });
            }
            egui::CollapsingHeader::new("Advanced · Insert chain")
                .id_salt(("signal-advanced", id)).default_open(false).show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new("Audio effects feed visualizers and the detector. After detection, control processors only shape modulation. Audio remains available.").weak()).wrap());
                if let Some(a) = slot_list(ui, &d, self.selected_insert, true) { action = Some(a); }
            });
        }
        d.sanitize();
        if let Some(dest) = self.bank.channels.iter_mut().find(|s| s.id == id) {
            *dest = d;
        }
        self.bank.sync_audio_channels();
        if let Some(a) = action {
            self.act(a);
        }
    }
    pub(super) fn chain_inspector(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        theme: &AppTheme,
        id: u64,
    ) {
        let d = self.bank.channels.iter().find(|d| d.id == id).unwrap();
        let title = self.insert_title(id).unwrap_or_else(|| d.name.clone());
        let subtitle = if self
            .selected_insert
            .is_some_and(|(channel, _)| channel == id)
        {
            format!("{} · Insert", d.name)
        } else {
            match d.input {
                Input::Lfo => "LFO channel",
                Input::Midi => "MIDI channel",
                _ => "Audio channel",
            }
            .into()
        };
        let mut editor = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("chain-inspector", id))
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        editor.set_clip_rect(rect.intersect(ui.clip_rect()));
        workspace_ui::inspector_style(&mut editor, theme);
        self.close_inspector = workspace_ui::sidebar_header(
            &mut editor,
            Icon::AudioMappings,
            &title,
            &subtitle,
            "Separate audio and modulation outputs",
            "Close signal inspector",
        )
        .clicked();
        workspace_ui::inspector_scroll(
            &mut editor,
            ("chain-properties", id, self.selected_insert),
            |ui| {
                self.chain_contents(ui, id);
            },
        );
    }
}
fn channel_color_from_rgb([r, g, b]: [u8; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(r, g, b)
}
fn scope(ui: &mut egui::Ui, monitor: Option<&Monitor>, color: egui::Color32) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 145.0),
        egui::Sense::hover(),
    );
    response.help_text("Live input and output of this insert over two seconds. Gray is input; color is output. Audio stages show RMS activity; detector and control stages show the control curve. Both traces use the same scale.");
    ui.painter()
        .rect_filled(rect, 5.0, ui.visuals().extreme_bg_color);
    let plot = rect.shrink2(egui::vec2(8.0, 17.0));
    let history = monitor.map(|m| m.history.as_ref()).unwrap_or(&[]);
    let high = history
        .iter()
        .map(|p| p.input.abs().max(p.output.abs()))
        .fold(1.0_f32, f32::max);
    let low = if history.iter().any(|p| p.input < 0.0 || p.output < 0.0) {
        -high
    } else {
        0.0
    };
    let now = history.last().map_or(0.0, |p| p.time);
    for t in [0.0, 0.5, 1.0] {
        ui.painter().hline(
            plot.x_range(),
            plot.top() + plot.height() * t,
            egui::Stroke::new(0.5, ui.visuals().weak_text_color().gamma_multiply(0.18)),
        );
    }
    for (output, tint, width) in [
        (false, ui.visuals().weak_text_color(), 1.0),
        (true, color, 1.8),
    ] {
        let points: Vec<_> = history
            .iter()
            .map(|p| {
                egui::pos2(
                    plot.right() + (p.time - now) as f32 * plot.width() / 2.0,
                    plot.bottom()
                        - ((if output { p.output } else { p.input }) - low) / (high - low)
                            * plot.height(),
                )
            })
            .collect();
        if points.len() > 1 {
            ui.painter_at(plot)
                .add(egui::Shape::line(points, egui::Stroke::new(width, tint)));
        }
    }
    ui.painter().text(
        rect.left_top() + egui::vec2(7.0, 3.0),
        egui::Align2::LEFT_TOP,
        "INPUT / OUTPUT · 2s",
        egui::FontId::monospace(9.0),
        ui.visuals().weak_text_color(),
    );
    if let Some(m) = monitor {
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!("In {:.3}", m.input));
            ui.colored_label(color, format!("Out {:.3}", m.output));
            if m.bpm > 0.0 {
                ui.label(format!(
                    "{:.1} BPM · {:.0}% confidence",
                    m.bpm,
                    m.confidence * 100.0
                ));
            }
        });
    }
}
pub(super) fn number(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
) {
    property_row(ui, label, |ui| {
        let response = ui.add_sized(
            egui::vec2(ui.available_width(), 22.0),
            egui::DragValue::new(value)
                .range(range)
                .speed(if suffix.is_empty() { 0.001 } else { 0.1 })
                .max_decimals(if suffix.is_empty() { 4 } else { 2 })
                .suffix(suffix),
        );
        if label == "Final smoothing" {
            response.help_text("An extra time-based filter after the prepared control signal. Zero follows the detector and insert output directly. High values soften changes and can make a fast attack feel slow. This is the same output smoothing shown in Advanced, not another filter.");
        }
    });
}
pub(super) fn effect_controls(ui: &mut egui::Ui, effect: &mut Effect, monitor: Option<&Monitor>) {
    match effect {
        Effect::AudioGain { db } => number(ui, "Gain", db, -48.0..=36.0, " dB"),
        Effect::Filter { low, high } => {
            number(ui, "Low cutoff", low, 20.0..=(*high - 1.0), " Hz");
            number(ui, "High cutoff", high, (*low + 1.0)..=20000.0, " Hz");
        }
        Effect::HighPass { hz } | Effect::LowPass { hz } => {
            number(ui, "Cutoff", hz, 20.0..=20000.0, " Hz")
        }
        Effect::AudioGate { db } => number(ui, "Threshold", db, -100.0..=0.0, " dBFS"),
        Effect::Channels { channels } => property_row(ui, "Channels", |ui| {
            crate::dropdown::ComboBox::from_id_salt("insert-audio-channels")
                .width(ui.available_width())
                .selected_text(channels.label())
                .show_ui(ui, |ui| {
                    for c in audio::Channels::ALL {
                        ui.selectable_value(channels, c, c.label());
                    }
                });
        }),
        Effect::Detect(d) => {
            if matches!(
                d.detector,
                Detector::Band
                    | Detector::Bass
                    | Detector::SubBass
                    | Detector::Mid
                    | Detector::High
                    | Detector::Hits
            ) {
                number(
                    ui,
                    "Low frequency",
                    &mut d.response.low,
                    20.0..=(d.response.high / 1.001),
                    " Hz",
                );
                number(
                    ui,
                    "High frequency",
                    &mut d.response.high,
                    (d.response.low * 1.001)..=20000.0,
                    " Hz",
                );
            }
            number(
                ui,
                "Sensitivity",
                &mut d.response.gain_db,
                -24.0..=24.0,
                " dB",
            );
            number(
                ui,
                "Noise floor",
                &mut d.response.floor_db,
                -90.0..=-12.0,
                " dB",
            );
            number(
                ui,
                "Attack",
                &mut d.response.envelope.attack,
                1.0..=2000.0,
                " ms",
            );
            number(
                ui,
                "Release",
                &mut d.response.envelope.release,
                1.0..=5000.0,
                " ms",
            );
            if d.response.response != crate::modulation::Response::Follow {
                number(
                    ui,
                    "Decay",
                    &mut d.response.envelope.decay,
                    1.0..=3000.0,
                    " ms",
                );
                number(
                    ui,
                    "Sustain",
                    &mut d.response.envelope.sustain,
                    0.0..=1.0,
                    "",
                );
            }
            property_row(ui, "Auto sensitivity", |ui| {
                if ui
                    .checkbox(&mut d.adaptive, "")
                    .help_text("Adapt to recent signal strength. Disable for fixed sensitivity.")
                    .changed()
                {
                    d.response.adaptive_response = true;
                }
            });
            if matches!(d.detector, Detector::Hits | Detector::Attacks) {
                number(
                    ui,
                    "Hit threshold",
                    &mut d.response.threshold,
                    0.01..=0.99,
                    "",
                );
                number(
                    ui,
                    "Retrigger",
                    &mut d.response.hold_ms,
                    20.0..=2000.0,
                    " ms",
                );
            }
        }
        Effect::Beat {
            sensitivity,
            manual,
            bpm,
            output,
            adaptive,
        } => {
            property_row(ui, "Timing", |ui| {
                crate::dropdown::ComboBox::from_id_salt("beat-timing")
                    .selected_text(if *manual {
                        "Manual BPM"
                    } else {
                        "Detect beats"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(manual, false, "Detect beats");
                        ui.selectable_value(manual, true, "Manual BPM");
                    });
            });
            if *manual {
                number(ui, "Tempo", bpm, 40.0..=240.0, " BPM");
            } else {
                property_row(ui, "Auto sensitivity", |ui| {
                    ui.checkbox(adaptive, "").help_text("Detect relative bass transients across quiet and loud sources. Uses a noise floor to reject silence.");
                });
                number(ui, "Sensitivity", sensitivity, 0.5..=4.0, " ×");
            }
            property_row(ui, "Output", |ui| {
                crate::dropdown::ComboBox::from_id_salt("beat-output")
                    .selected_text(if *output == BeatOutput::Pulse {
                        "Beat pulse"
                    } else {
                        "Beat phase"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(output, BeatOutput::Pulse, "Beat pulse");
                        ui.selectable_value(output, BeatOutput::Phase, "Beat phase · 0–1");
                    });
            });
            let phase = monitor.map_or(0.0, |m| m.phase);
            ui.add(egui::ProgressBar::new(phase).text("Beat phase"));
        }
        Effect::Gain { gain } => number(ui, "Gain", gain, 0.0..=8.0, " ×"),
        Effect::Normalize {
            low,
            high,
            automatic,
        } => {
            property_row(ui, "Auto range", |ui| {
                ui.checkbox(automatic, "");
            });
            ui.add_enabled_ui(!*automatic, |ui| {
                number(ui, "Input minimum", low, -8.0..=(*high - 0.0001), "");
                number(ui, "Input maximum", high, (*low + 0.0001)..=8.0, "");
            });
            let observed = monitor.and_then(|m| {
                let low = m
                    .history
                    .iter()
                    .map(|p| p.input)
                    .fold(f32::INFINITY, f32::min)
                    .clamp(-8.0, 8.0);
                let high = m
                    .history
                    .iter()
                    .map(|p| p.input)
                    .fold(f32::NEG_INFINITY, f32::max)
                    .clamp(-8.0, 8.0);
                (high - low >= 0.0001).then_some((low, high))
            });
            if ui.add_enabled(observed.is_some(), egui::Button::new("Use recent input range"))
                .help_text("Use the lowest and highest input observed in this insert's last two seconds, then map them to 0–1. A constant input cannot define a usable range.").clicked()
                && let Some((a,b)) = observed { *low = a; *high = b; *automatic = false; }
            ui.weak("Output range · 0 to 1");
        }
        Effect::Smooth { ms } => number(ui, "Smoothing", ms, 0.0..=5000.0, " ms"),
        Effect::Envelope { attack, release } => {
            number(ui, "Attack", attack, 1.0..=2000.0, " ms");
            number(ui, "Release", release, 1.0..=5000.0, " ms");
        }
        Effect::Threshold {
            threshold,
            hysteresis,
        } => {
            number(ui, "Threshold", threshold, -1.0..=1.0, "");
            number(ui, "Hysteresis", hysteresis, 0.0..=0.5, "");
        }
        Effect::Shape(s) => {
            number(ui, "Curve", &mut s.exponent, 0.1..=8.0, "");
            number(ui, "Dead zone", &mut s.dead_zone, 0.0..=0.95, "");
            property_row(ui, "Invert", |ui| {
                ui.checkbox(&mut s.invert, "");
            });
        }
        Effect::Invert => {
            ui.weak("Reverses the control curve; audio passes unchanged.");
        }
        Effect::Quantize { steps } => property_row(ui, "Levels", |ui| {
            ui.add(egui::DragValue::new(steps).range(2..=128));
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn insert_context_delete_never_opens_channel_menu_or_deletes_channel() {
        let ctx = egui::Context::default();
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            ctx.style_mut_of(theme, |s| s.animation_time = 0.0);
        }
        let mut panel = Panel::default();
        let id = panel.bank.add_source(Input::Lfo).unwrap();
        panel.act(StripAction::AddEffect(id, 0, Effect::Invert));
        panel.act(StripAction::AddEffect(id, 1, Effect::Smooth { ms: 100.0 }));
        let render = |panel: &mut Panel, events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(700.0, 1200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    panel.chain_contents(ui, id);
                },
            );
            out.textures_delta.clear();
            out
        };
        let position = |out: &egui::FullOutput, label: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        let click = |panel: &mut Panel, pos, button| {
            render(panel, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                render(
                    panel,
                    vec![egui::Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
            }
            render(panel, vec![])
        };
        render(&mut panel, vec![]);
        panel.selected_insert = None;
        let out = render(&mut panel, vec![]);
        let out = click(
            &mut panel,
            position(&out, "Advanced · Insert chain"),
            egui::PointerButton::Primary,
        );
        let out = click(
            &mut panel,
            position(&out, "Invert"),
            egui::PointerButton::Secondary,
        );
        assert!(!out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Delete channel" || t.galley.job.text == "Channel color")));
        click(
            &mut panel,
            position(&out, "Remove insert"),
            egui::PointerButton::Primary,
        );
        assert_eq!(panel.bank.channels.len(), 1);
        assert_eq!(
            panel.bank.channels[0]
                .inserts
                .as_ref()
                .unwrap()
                .stages
                .len(),
            1
        );
        // Returning to the signal and selecting its remaining insert keeps deletion scoped.
        panel.selected_insert = None;
        let out = render(&mut panel, vec![]);
        click(
            &mut panel,
            position(&out, "Smooth"),
            egui::PointerButton::Primary,
        );
        assert!(panel.selected_insert.is_some());
        let out = render(&mut panel, vec![]);
        click(
            &mut panel,
            position(&out, "Back to signal"),
            egui::PointerButton::Primary,
        );
        assert!(panel.selected_insert.is_none());
        panel.delete_selection();
        assert!(panel.bank.channels.is_empty());
    }

    #[test]
    fn audio_insert_menu_creates_a_detector_and_control_menu_filters_audio_effects() {
        let ctx = egui::Context::default();
        let mut panel = Panel::default();
        let id = panel.bank.add_source(Input::System).unwrap();
        let render = |panel: &mut Panel, events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(600.0, 700.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let d = panel.bank.channels.iter().find(|d| d.id == id).unwrap();
                    if let Some(a) = slot_list(ui, d, panel.selected_insert, true) {
                        panel.act(a);
                    }
                },
            );
            out.textures_delta.clear();
            out
        };
        let position = |out: &egui::FullOutput, label: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        let click = |panel: &mut Panel, pos| {
            render(panel, vec![egui::Event::PointerMoved(pos)]);
            let mut out = None;
            for pressed in [true, false] {
                out = Some(render(
                    panel,
                    vec![egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }],
                ));
            }
            let _ = out;
            render(panel, vec![])
        };
        render(&mut panel, vec![]);
        let out = render(&mut panel, vec![]);
        let out = click(&mut panel, position(&out, "+ Insert"));
        click(&mut panel, position(&out, "Bass energy"));
        assert!(panel.bank.channels[0].has_control_output());
        assert!(panel.selected_insert.is_some());
        let out = render(&mut panel, vec![]);
        let out = click(&mut panel, position(&out, "+ Insert"));
        position(&out, "Smooth");
        position(&out, "Normalize");
        assert!(!out.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="Frequency filter"||t.galley.job.text=="Bass hits")));
        assert_eq!(panel.bank.slots.len(), 1);
        assert_eq!(panel.bank.channels.len(), 1);
        assert!(panel.bank.valid());
    }
    #[test]
    fn new_channel_strips_and_insert_editors_fit_resized_docks_and_compact_inspectors() {
        for height in [180.0, 320.0, 450.0, 800.0] {
            let ctx = egui::Context::default();
            let mut panel = Panel::default();
            let id = panel.bank.add_source(Input::System).unwrap();
            panel.act(StripAction::AddEffect(
                id,
                0,
                Effect::Detect(crate::signals::inserts::Detection::new(Detector::Bass)),
            ));
            panel.act(StripAction::AddEffect(id, 1, Effect::Smooth { ms: 100.0 }));
            panel.bank.add_source(Input::Lfo);
            panel.bank.add_source(Input::Midi);
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(900.0, height + 20.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    panel.show(
                        ui,
                        ui.available_rect_before_wrap(),
                        &AnalysisFrame::default(),
                        false,
                        &AppTheme::default(),
                        true,
                    );
                },
            );
            out.textures_delta.clear();
            for label in [
                "1 System audio",
                "Bass Energy",
                "Audio output",
                "Modulation output",
            ] {
                assert!(
                    (height < 320.0 && label == "Modulation output")
                        || out.shapes.iter().any(
                            |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text==label)
                        ),
                    "missing {label} at {height}"
                );
            }
            let audio_rect = ctx
                .data(|data| data.get_temp::<Rect>(egui::Id::new(("signal-audio-output", id))))
                .unwrap();
            let modulation_rect = ctx
                .data(|data| data.get_temp::<Rect>(egui::Id::new(("signal-modulation-output", id))))
                .unwrap();
            let footer = ctx
                .data(|data| data.get_temp::<Rect>(egui::Id::new(("signal-output-footer", id))))
                .unwrap();
            assert!(
                audio_rect.height() >= 22.0 && modulation_rect.height() >= 22.0,
                "at {height}: audio={audio_rect:?}, modulation={modulation_rect:?}"
            );
            assert!(audio_rect.bottom() + 5.0 <= modulation_rect.top());
            assert!(modulation_rect.bottom() + 6.0 <= footer.top());
            assert!(footer.height() >= 68.0, "footer has its own controls");
            assert!(
                modulation_rect.bottom() - footer.top() > -11.0,
                "footer should be anchored to the dock's bottom"
            );
            let master_footer = ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new(("signal-output-footer", MASTER_ID))))
                .unwrap();
            if height >= 320.0 {
                assert!(
                    (master_footer.top() - footer.top()).abs() <= 14.0,
                    "system audio and signal footers align; {master_footer:?} {footer:?}"
                );
            }
            if height >= 800.0 {
                assert!(
                    audio_rect.height() > 250.0,
                    "tall docks use the space they are given: {audio_rect:?}"
                );
            }
            // A short dock scrolls the intact strip instead of crushing graphs into the footer.
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(900.0, height + 20.0),
                    )),
                    events: vec![
                        egui::Event::PointerMoved(egui::pos2(270.0, 100.0)),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -600.0),
                            phase: egui::TouchPhase::Move,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ui| {
                    panel.show(
                        ui,
                        ui.available_rect_before_wrap(),
                        &AnalysisFrame::default(),
                        false,
                        &AppTheme::default(),
                        true,
                    )
                },
            );
            out.textures_delta.clear();
            // Let the smooth wheel scroll settle before checking footer visibility.
            for _ in 0..30 {
                out = ctx.run_ui(
                    egui::RawInput {
                        time: Some(ctx.input(|i| i.time) + 1.0 / 30.0),
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(900.0, height + 20.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        panel.show(
                            ui,
                            ui.available_rect_before_wrap(),
                            &AnalysisFrame::default(),
                            false,
                            &AppTheme::default(),
                            true,
                        )
                    },
                );
                out.textures_delta.clear();
            }
            for label in ["M", "S", "Modulation amount"] {
                assert!(
                    out.shapes.iter().any(
                        |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text==label)
                    ),
                    "missing scrollable {label} at {height}"
                );
            }
            for effect in Effect::choices(Data::Audio)
                .into_iter()
                .chain(Effect::choices(Data::Control))
            {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(236.0, 1200.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        workspace_ui::sidebar_style(ui, &AppTheme::default());
                        effect_controls(ui, &mut effect.clone(), None);
                        assert!(
                            ui.min_rect().right() <= 236.0,
                            "{} overflows",
                            effect.label()
                        );
                    },
                );
                out.textures_delta.clear();
            }
        }
    }
}

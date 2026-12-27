//! Purpose-first controls backed by the same saved detector and insert chain.
use super::*;
use crate::signals::guided::{Feel, Kind};

pub(super) fn part_picker(ui: &mut egui::Ui, d: &mut Definition) {
    let title = match d.part {
        None => "Audio · Full input".to_string(),
        Some(p) if d.full_audio => format!("Full audio · {} mod", p.label()),
        Some(p) => format!("Audio · {}", p.label()),
    };
    crate::dropdown::ComboBox::from_id_salt(("audio-part", d.id))
        .width(ui.available_width())
        .selected_text(title)
        .show_ui(ui, |ui| {
            if ui.selectable_label(d.part.is_none(), "Full input").clicked() {
                d.set_part(None);
                ui.close();
            }
            crate::dropdown::menu_separator(ui);
            ui.weak("Estimated parts");
            for p in Part::ALL {
                if ui.selectable_label(d.part == Some(p), p.label()).help_text(p.hint()).clicked() {
                    d.set_part(Some(p));
                    ui.close();
                }
            }
            if d.part.is_some() {
                crate::dropdown::menu_separator(ui);
                if ui.checkbox(&mut d.full_audio, "Full input to visuals")
                    .help_text("Send the original waveform to visualizers. Keep the part and its filters for modulation.").changed() {
                    ui.close();
                }
            }
        }).response.help_text("Extract an estimated part before filtering and detection. Overlapping instruments may bleed through. Use a dedicated input for isolation.");
}

pub(super) fn part_controls(ui: &mut egui::Ui, d: &mut Definition) {
    property_row(ui, "Analyze", |ui| part_picker(ui, d));
    if let Some(part) = d.part {
        property_row(ui, "To visualizers", |ui| {
            crate::dropdown::ComboBox::from_id_salt(("visual-feed", d.id))
                .width(ui.available_width())
                .selected_text(if d.full_audio {
                    "Full input"
                } else {
                    part.label()
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut d.full_audio,
                        false,
                        format!("{} · processed", part.label()),
                    );
                    ui.selectable_value(&mut d.full_audio, true, "Full input");
                });
        });
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!(
                    "{} estimate · {}. Other sounds may bleed through.",
                    part.label(),
                    part.hint()
                ))
                .weak()
                .size(11.),
            )
            .wrap(),
        );
    }
}

pub(super) fn type_picker(ui: &mut egui::Ui, d: &mut Definition) {
    let current = if d.detector_enabled() {
        d.signal_kind()
    } else {
        Kind::Audio
    };
    crate::dropdown::ComboBox::from_id_salt(("signal-type", d.id))
        .width(ui.available_width())
        .height(320.)
        .selected_text(current.label())
        .show_ui(ui, |ui| {
            ui.weak("Modulation detector");
            for kind in std::iter::once(Kind::Audio)
                .chain(Kind::ALL.into_iter().filter(|k| *k != Kind::Audio))
            {
                let enabled = kind == Kind::Audio
                    || d.detection_index().is_some()
                    || d.inserts
                        .as_ref()
                        .is_some_and(|c| c.stages.len() < crate::signals::inserts::MAX_INSERTS);
                let response = ui.add_enabled(
                    enabled,
                    egui::Button::selectable(current == kind, kind.label()),
                );
                if response.clicked() {
                    if kind != Kind::Audio {
                        d.set_signal_kind(kind);
                    }
                    if let Some(index) = d.detection_index() {
                        d.inserts.as_mut().unwrap().stages[index].enabled = kind != Kind::Audio;
                    }
                    ui.close();
                }
                response.help_text(if kind == Kind::Audio {
                    "Bypass modulation and keep all settings. Choose a detector to resume."
                } else {
                    kind.description()
                });
            }
        })
        .response
        .help_text(
            "Modulation for macros and parameters. The detector leaves the audio output unchanged.",
        );
}

pub(super) fn response_controls(ui: &mut egui::Ui, d: &mut Definition, snapshot: &Snapshot) {
    if d.input != Input::System {
        return;
    }
    audio_channel::inspector_group(ui, "Detect", |ui| {
        type_picker(ui, d);
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    if d.detector_enabled() {
                        d.signal_kind()
                    } else {
                        Kind::Audio
                    }
                    .description(),
                )
                .weak()
                .size(11.0),
            )
            .wrap(),
        );
    });
    if let Some(index) = d.detection_index() {
        let stage = &mut d.inserts.as_mut().unwrap().stages[index];
        let monitor = snapshot
            .inserts
            .get(&d.id)
            .and_then(|m| m.iter().find(|m| m.id == stage.id));
        audio_channel::inspector_group(ui, "Response", |ui| {
            ui.checkbox(&mut stage.enabled, "Detection enabled");
            if let crate::signals::inserts::Effect::Detect(config) = &mut stage.effect {
                property_row(ui, "Response feel", |ui| {
                    let current = Feel::current(config);
                    crate::dropdown::ComboBox::from_id_salt(("response-feel",d.id))
                        .selected_text(current.map_or("Custom",Feel::label)).show_ui(ui,|ui| {
                            for feel in Feel::ALL {if ui.selectable_label(current==Some(feel),feel.label()).clicked() {feel.apply(config);}}
                        }).response.help_text("Snappy and Punchy follow short attacks; Balanced and Fluid smooth movement; Swell and Ambient build and fade slowly. Changes only detector envelope timing. Final smoothing and Advanced processors still apply.");
                });
            }
            super::inserts::effect_controls(ui, &mut stage.effect, monitor);
            super::inserts::number(
                ui,
                "Final smoothing",
                &mut d.smoothing_ms,
                0.0..=5000.0,
                " ms",
            );
        });
    }
}

fn preview_bounds(
    kind: OutputKind,
    output: Option<&history::History>,
    detected: Option<&history::History>,
) -> (f32, f32) {
    let mut high = 1.0_f32;
    let mut signed = kind == OutputKind::Bipolar;
    for [_, value] in output.into_iter().chain(detected).flat_map(|h| h.points()) {
        high = high.max(value.abs());
        signed |= value < 0.0;
    }
    (if signed { -high } else { 0.0 }, high)
}

impl Panel {
    pub(super) fn audio_output_preview(&self, ui: &mut egui::Ui, d: &Definition) {
        audio_channel::inspector_group(ui, "Audio output", |ui| {
            if d.input != Input::System {
                ui.weak("No audio output. This source produces modulation only.");
                return;
            }
            let description = match d.part {
                Some(_) if d.full_audio => "Original waveform and spectrum. Part extraction and filters affect modulation only.".to_owned(),
                Some(p) => format!("{} estimate after audio filters. Visualizers receive this waveform and spectrum.", p.label()),
                None => "Input waveform and spectrum after audio filters. Detection affects modulation only.".to_owned(),
            };
            ui.add(egui::Label::new(description).wrap());
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), 112.0),
                egui::Sense::hover(),
            );
            outputs::audio(
                ui,
                rect,
                self.snapshot.audio.get(&d.id).map(|f| f.frame.as_ref()),
                channel_color(d),
                true,
            );
            if let Some(users) = self
                .audio_consumers
                .get(&d.id)
                .filter(|users| !users.is_empty())
            {
                for user in users {
                    ui.label(user);
                }
            } else {
                ui.add(egui::Label::new(egui::RichText::new("No visualizers connected. Select this channel under a visualizer's Driven by menu.").weak()).wrap());
            }
        });
    }

    pub(super) fn guided_preview(&self, ui: &mut egui::Ui, d: &Definition) {
        audio_channel::inspector_group(ui, "Modulation output", |ui| {
            if d.input == Input::System && !d.detector_enabled() {
                ui.weak("Detection off · audio continues");
            } else if let Some(p) = d.part {
                ui.weak(format!(
                    "{} → {} → macros & parameters",
                    p.label(),
                    d.signal_kind().label()
                ));
            } else {
                ui.weak("Control value for macros & parameter mappings");
            }
            let output = self.snapshot.values.get(&d.id).cloned().unwrap_or_default();
            let color = channel_color(d);
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), 112.0),
                egui::Sense::hover(),
            );
            response.help_text("Two seconds of detected signal (gray) and final modulation output (color). Output includes Advanced control processing and Modulation amount. These control stages do not change the audio output to visualizers.");
            ui.painter()
                .rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
            let plot = rect.shrink(7.0);
            let (low, high) = preview_bounds(
                d.kind(),
                self.history.get(&d.id),
                self.raw_history.get(&d.id),
            );
            for level in [0.0, 0.5, 1.0] {
                ui.painter().hline(
                    plot.x_range(),
                    egui::lerp(plot.top()..=plot.bottom(), level),
                    egui::Stroke::new(0.5, ui.visuals().weak_text_color().gamma_multiply(0.2)),
                );
            }
            for (history, tint, width) in [
                (
                    self.raw_history.get(&d.id),
                    ui.visuals().weak_text_color(),
                    1.0,
                ),
                (self.history.get(&d.id), color, 1.8),
            ] {
                let points: Vec<_> = history
                    .into_iter()
                    .flat_map(|h| h.points())
                    .map(|[x, y]| {
                        egui::pos2(
                            plot.left() + x * plot.width(),
                            plot.bottom()
                                - ((y - low) / (high - low)).clamp(0.0, 1.0) * plot.height(),
                        )
                    })
                    .collect();
                if points.len() > 1 {
                    ui.painter_at(plot)
                        .add(egui::Shape::line(points, egui::Stroke::new(width, tint)));
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.weak(format!("Detected {:.0}%", output.raw * 100.0));
                ui.colored_label(color, format!("Output {:.0}%", output.value * 100.0));
                ui.weak(output.status.label());
                if output.event.id > 0
                    && (0.0..=0.12).contains(&(self.snapshot.time - output.event.time))
                {
                    ui.colored_label(color, "● Hit");
                }
            });
            if let Some(stage) = d
                .detection_index()
                .and_then(|i| d.inserts.as_ref().map(|c| &c.stages[i]))
                && let Some(m) = self
                    .snapshot
                    .inserts
                    .get(&d.id)
                    .and_then(|m| m.iter().find(|m| m.id == stage.id))
                && m.bpm > 0.0
            {
                ui.label(format!(
                    "{:.1} BPM · {:.0}% confidence",
                    m.bpm,
                    m.confidence * 100.0
                ));
            }
        });
        audio_channel::inspector_group(ui, "Mapped parameters", |ui| {
            if let Some(users) = self.consumers.get(&d.id).filter(|users| !users.is_empty()) {
                for user in users {
                    ui.label(user);
                }
            } else {
                ui.add(egui::Label::new(egui::RichText::new("No parameters mapped. Choose this signal as a macro's modulation source to drive a visual parameter.").weak()).wrap());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signals::inserts::Effect;
    fn render(
        panel: &mut Panel,
        ctx: &egui::Context,
        id: u64,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(500.0, 1800.0),
                )),
                events,
                ..Default::default()
            },
            |ui| panel.chain_contents(ui, id),
        );
        out.textures_delta.clear();
        out
    }
    fn position(out: &egui::FullOutput, label: &str) -> egui::Pos2 {
        out.shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == label => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {label}"))
    }
    fn click(panel: &mut Panel, ctx: &egui::Context, id: u64, pos: egui::Pos2) -> egui::FullOutput {
        render(panel, ctx, id, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            render(
                panel,
                ctx,
                id,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
        render(panel, ctx, id, vec![])
    }
    #[test]
    fn shared_plot_preserves_negative_detection_and_both_trace_peaks() {
        let mut detected = history::History::default();
        detected.push(0.0, -1.5);
        let mut output = history::History::default();
        output.push(0.0, 0.2);
        assert_eq!(
            preview_bounds(OutputKind::Unipolar, Some(&output), Some(&detected)),
            (-1.5, 1.5)
        );
        output.push(1.0, 2.0);
        assert_eq!(
            preview_bounds(OutputKind::Unipolar, Some(&output), Some(&detected)),
            (-2.0, 2.0)
        );
    }
    #[test]
    fn response_shortcut_ui_changes_only_the_selected_envelope() {
        let ctx = egui::Context::default();
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            ctx.style_mut_of(theme, |s| s.animation_time = 0.0);
        }
        let mut panel = Panel::default();
        panel.act(StripAction::AddGuided(Kind::Hits, 0));
        let id = panel.selected.unwrap();
        panel.bank.channels[0]
            .inserts
            .as_mut()
            .unwrap()
            .add(Input::System, 1, Effect::Invert);
        let before = panel.bank.clone();
        render(&mut panel, &ctx, id, vec![]);
        let out = render(&mut panel, &ctx, id, vec![]);
        for label in ["Response feel", "Final smoothing", "Decay", "Sustain"] {
            position(&out, label);
        }
        let out = click(&mut panel, &ctx, id, position(&out, "Punchy"));
        click(&mut panel, &ctx, id, position(&out, "Snappy"));
        let mut expected = before;
        let Effect::Detect(config) =
            &mut expected.channels[0].inserts.as_mut().unwrap().stages[0].effect
        else {
            panic!()
        };
        Feel::Snappy.apply(config);
        assert_eq!(
            panel.bank, expected,
            "shortcut preserves IDs, downstream processors, calibration and routing"
        );
    }
    #[test]
    fn guided_inspector_keeps_custom_processing_hidden_and_lossless_until_opened() {
        let ctx = egui::Context::default();
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            ctx.style_mut_of(theme, |s| s.animation_time = 0.0);
        }
        let mut panel = Panel::default();
        panel.act(StripAction::AddGuided(Kind::Hits, 0));
        let id = panel.selected.unwrap();
        let d = &mut panel.bank.channels[0];
        d.name = "My kick".into();
        d.inserts
            .as_mut()
            .unwrap()
            .add(Input::System, 1, Effect::Invert);
        panel.bank.sync_audio_channels();
        let before = panel.bank.clone();
        render(&mut panel, &ctx, id, vec![]);
        let out = render(&mut panel, &ctx, id, vec![]);
        for label in [
            "Detect",
            "Response",
            "Sensitivity",
            "Attack",
            "Release",
            "Modulation output",
            "Mapped parameters",
            "Advanced · Insert chain",
        ] {
            position(&out, label);
        }
        assert!(!out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Invert" || t.galley.job.text == "+ Insert")));
        assert_eq!(
            panel.bank, before,
            "viewing a saved custom signal must not change it"
        );
        let out = click(
            &mut panel,
            &ctx,
            id,
            position(&out, "Advanced · Insert chain"),
        );
        let out = click(&mut panel, &ctx, id, position(&out, "Invert"));
        assert!(panel.selected_insert.is_some());
        position(&out, "Back to signal");
        assert_eq!(panel.bank, before);
        click(&mut panel, &ctx, id, position(&out, "Back to signal"));
        assert!(panel.selected_insert.is_none());
    }

    #[test]
    fn inspector_lists_audio_receivers_separately_from_modulation_destinations() {
        let ctx = egui::Context::default();
        let mut panel = Panel::default();
        panel.act(StripAction::AddGuided(Kind::Balance, 0));
        let id = panel.selected.unwrap();
        panel
            .audio_consumers
            .insert(id, vec!["3D Cylinder · Pane 2".into()]);
        panel
            .consumers
            .insert(id, vec!["Macro 1 · Brightness".into()]);
        let before = panel.bank.clone();
        let out = render(&mut panel, &ctx, id, vec![]);
        let audio = position(&out, "Audio output");
        let receiver = position(&out, "3D Cylinder · Pane 2");
        let modulation = position(&out, "Modulation output");
        let mapping = position(&out, "Macro 1 · Brightness");
        assert!(audio.y < receiver.y && receiver.y < modulation.y && modulation.y < mapping.y);
        assert_eq!(panel.bank, before);
    }
    #[test]
    fn choose_part_and_bypass_detection_without_losing_settings() {
        let ctx = egui::Context::default();
        let mut panel = Panel::default();
        panel.act(StripAction::AddAudioAt(0));
        let id = panel.selected.unwrap();
        render(&mut panel, &ctx, id, vec![]);
        let out = render(&mut panel, &ctx, id, vec![]);
        let out = click(&mut panel, &ctx, id, position(&out, "Audio · Full input"));
        let out = click(&mut panel, &ctx, id, position(&out, "Snare"));
        assert_eq!(panel.bank.channels[0].part, Some(Part::Snare));
        let out = click(&mut panel, &ctx, id, position(&out, "Audio · Snare"));
        let out = click(
            &mut panel,
            &ctx,
            id,
            position(&out, "Full input to visuals"),
        );
        assert!(panel.bank.channels[0].full_audio);
        let saved = panel.bank.channels[0].clone();
        let out = click(&mut panel, &ctx, id, position(&out, "Percussive Attacks"));
        let out = click(&mut panel, &ctx, id, position(&out, "Audio only"));
        assert!(!panel.bank.channels[0].detector_enabled());
        let out = click(&mut panel, &ctx, id, position(&out, "Audio only"));
        click(&mut panel, &ctx, id, position(&out, "Percussive Attacks"));
        assert_eq!(panel.bank.channels[0], saved);
    }

    #[test]
    fn guided_type_picker_changes_detector_without_discarding_mappings_or_extra_controls() {
        let ctx = egui::Context::default();
        let mut panel = Panel::default();
        panel.act(StripAction::AddGuided(Kind::Loudness, 0));
        let id = panel.selected.unwrap();
        panel.bank.channels[0].name = "Brightness".into();
        panel.bank.channels[0]
            .inserts
            .as_mut()
            .unwrap()
            .add(Input::System, 1, Effect::Invert);
        let effect_id = panel.bank.channels[0].inserts.as_ref().unwrap().stages[0].id;
        render(&mut panel, &ctx, id, vec![]);
        let out = render(&mut panel, &ctx, id, vec![]);
        let out = click(&mut panel, &ctx, id, position(&out, "Loudness"));
        click(&mut panel, &ctx, id, position(&out, "Bass Hits"));
        let d = &panel.bank.channels[0];
        assert_eq!(d.signal_kind(), Kind::Hits);
        assert_eq!(d.name, "Brightness");
        assert_eq!(d.id, id);
        assert_eq!(d.inserts.as_ref().unwrap().stages[0].id, effect_id);
        assert_eq!(d.inserts.as_ref().unwrap().stages[1].effect, Effect::Invert);
        assert!(panel.bank.valid());
    }
}

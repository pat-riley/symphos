//! Shared audio routing and response controls for the Signals dock.
use super::*;
use crate::modules::ModulePane;
use crate::signals::inserts::Effect;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AudioResponse {
    Full,
    SubBass,
    Bass,
    Mids,
    Highs,
    Left,
    Right,
    Mid,
    Side,
}
impl AudioResponse {
    const ALL: [Self; 9] = [
        Self::Full,
        Self::SubBass,
        Self::Bass,
        Self::Mids,
        Self::Highs,
        Self::Left,
        Self::Right,
        Self::Mid,
        Self::Side,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Full => "Full spectrum",
            Self::SubBass => "Sub-bass",
            Self::Bass => "Bass",
            Self::Mids => "Mids",
            Self::Highs => "Highs",
            Self::Left => "Left channel",
            Self::Right => "Right channel",
            Self::Mid => "Mid (L+R)",
            Self::Side => "Side (L−R)",
        }
    }

    fn effect(self) -> Option<Effect> {
        Some(match self {
            Self::Full => return None,
            Self::SubBass => Effect::Filter {
                low: 20.0,
                high: 70.0,
            },
            Self::Bass => Effect::LowPass { hz: 180.0 },
            Self::Mids => Effect::Filter {
                low: 180.0,
                high: 4000.0,
            },
            Self::Highs => Effect::HighPass { hz: 4000.0 },
            Self::Left => Effect::Channels {
                channels: audio::Channels::Left,
            },
            Self::Right => Effect::Channels {
                channels: audio::Channels::Right,
            },
            Self::Mid => Effect::Channels {
                channels: audio::Channels::Mid,
            },
            Self::Side => Effect::Channels {
                channels: audio::Channels::Side,
            },
        })
    }

    fn is_filter(effect: &Effect) -> bool {
        matches!(
            effect,
            Effect::LowPass { .. }
                | Effect::HighPass { .. }
                | Effect::Filter { .. }
                | Effect::Channels { .. }
        )
    }

    fn current(chain: &crate::signals::inserts::Chain) -> Option<Self> {
        let mut filters = chain
            .stages
            .iter()
            .filter(|stage| Self::is_filter(&stage.effect));
        let Some(first) = filters.next() else {
            return Some(Self::Full);
        };
        if filters.next().is_some() || !first.enabled {
            return None;
        }
        Self::ALL
            .into_iter()
            .find(|response| response.effect().as_ref() == Some(&first.effect))
    }

    fn apply(self, channel: &mut Definition) {
        let Some(chain) = channel.inserts.as_mut() else {
            return;
        };
        // Preserve gain, gates, the detector and downstream modulation stages.
        let mut edited = chain.clone();
        let position = edited
            .stages
            .iter()
            .position(|stage| Self::is_filter(&stage.effect))
            .unwrap_or(0);
        edited
            .stages
            .retain(|stage| !Self::is_filter(&stage.effect));
        if let Some(effect) = self.effect()
            && edited.add(channel.input, position, effect).is_none()
        {
            return;
        }
        if edited.valid(channel.input) {
            *chain = edited;
        }
    }
}

pub(super) fn response_picker(ui: &mut egui::Ui, definition: &mut Definition) {
    let current = definition.inserts.as_ref().and_then(AudioResponse::current);
    let response = crate::dropdown::ComboBox::from_id_salt("audio-response")
        .width(ui.available_width())
        .selected_text(current.map_or("Custom", AudioResponse::label))
        .show_ui(ui, |ui| {
            for response in AudioResponse::ALL {
                if ui
                    .selectable_label(current == Some(response), response.label())
                    .clicked()
                    && current != Some(response)
                {
                    response.apply(definition);
                    ui.close();
                }
            }
            if !definition.has_control_output() {
                crate::dropdown::menu_separator(ui);
                ui.weak("Modulation response");
                for kind in crate::signals::guided::Kind::ALL
                    .into_iter()
                    .filter(|kind| *kind != crate::signals::guided::Kind::Audio)
                {
                    if ui
                        .button(kind.label())
                        .help_text(kind.description())
                        .clicked()
                    {
                        definition.set_signal_kind(kind);
                        ui.close();
                    }
                }
            }
        })
        .response;
    #[cfg(test)]
    ui.data_mut(|d| {
        d.insert_temp(
            egui::Id::new(("test-source-response", definition.id)),
            response.rect,
        )
    });
    response.help_text(if definition.full_audio {
        "Filter the detector input. Visualizers receive the full input."
    } else {
        "Filter the waveform sent to visualizers and the detector. Gain and modulation settings are retained."
    });
}

pub(super) fn destinations(
    ui: &mut egui::Ui,
    panes: &mut [ModulePane],
    ids: &[usize],
    source: audio::Connection,
) {
    let count = ids
        .iter()
        .filter(|&&i| panes[i].audio_input == source)
        .count();
    let response = crate::dropdown::ComboBox::from_id_salt("destinations")
        .width(ui.available_width())
        .selected_text(if count == 0 {
            "Route audio to…".to_owned()
        } else {
            format!("Audio · {} connected", count)
        })
        .show_ui(ui, |ui| {
            if ids.is_empty() {
                ui.weak("Add a visualizer to the scene");
            }
            for &i in ids {
                ui.push_id(i, |ui| {
                    let pane = &mut panes[i];
                    let mut connected = pane.audio_input == source;
                    let response = ui.checkbox(
                        &mut connected,
                        format!("{} · {}", i + 1, pane.display_name()),
                    );
                    #[cfg(test)]
                    ui.data_mut(|d| {
                        d.insert_temp(
                            egui::Id::new(("test-source-destination", source_id(source), i)),
                            response.rect,
                        )
                    });
                    if response.changed() {
                        pane.audio_input = if connected {
                            source
                        } else {
                            audio::Connection::Off
                        };
                    }
                    if connected {
                        ui.indent("sketch-response", |ui| pane.response_controls(ui));
                    }
                });
            }
        })
        .response;
    #[cfg(test)]
    ui.data_mut(|d| {
        d.insert_temp(
            egui::Id::new(("test-source-routes", source_id(source))),
            response.rect,
        )
    });
    response.help_text("Choose the visualizers fed by this audio source and adjust their individual visual response.");
}

#[cfg(test)]
fn source_id(source: audio::Connection) -> u64 {
    match source {
        audio::Connection::Input(id) => id,
        _ => MASTER_ID,
    }
}

impl Panel {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn signals_dock(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        frame: &AnalysisFrame,
        panes: &mut [ModulePane],
        ids: &[usize],
        theme: &AppTheme,
        show_gaps: bool,
    ) {
        let mut page = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("signals-page")
                .max_rect(rect),
        );
        page.set_clip_rect(rect.intersect(ui.clip_rect()));
        workspace_ui::sidebar_style(&mut page, theme);
        workspace_ui::dock_style(&mut page);
        self.refresh_previews();
        self.show_mixer(&mut page, rect, frame, false, theme, show_gaps, panes, ids);
    }
}

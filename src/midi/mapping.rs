//! Direct controller mappings are scene data, independent from signal channels.
use super::{Binding, Message, Snapshot};
use crate::macros::Slot;
use crate::{
    modules::ModulePane,
    parameter::schema::{ParameterContext, ParameterSpec},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const COMMAND: &str = "midi-parameter-command";
const MAPPED: &str = "midi-parameter-bindings";
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mapping {
    pub target: ParameterContext,
    pub parameter: ParameterSpec,
    pub input: Binding,
}
#[derive(Clone)]
enum Command {
    Learn(ParameterContext, ParameterSpec),
    Remove(ParameterContext, String),
    LearnMacro(usize, ParameterContext, String),
    RemoveMacro(usize),
}
#[derive(Default)]
pub struct Controller {
    learning: Option<(Command, u64)>,
    serial: u64,
    initialized: bool,
    published: Arc<Vec<Mapping>>,
}
pub fn mapped(ctx: &egui::Context, target: &ParameterContext, field: &str) -> bool {
    ctx.data(|d| d.get_temp::<Arc<Vec<Mapping>>>(egui::Id::new(MAPPED)))
        .is_some_and(|mappings| {
            mappings
                .iter()
                .any(|m| m.target == *target && m.parameter.field == field)
        })
}
pub fn remove(ctx: &egui::Context, mapping: &Mapping) {
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::new(COMMAND),
            Command::Remove(mapping.target.clone(), mapping.parameter.field.clone()),
        )
    });
}
pub fn menu(ui: &mut egui::Ui, target: &ParameterContext, parameter: &ParameterSpec) {
    let existing = ui
        .data(|d| d.get_temp::<Arc<Vec<Mapping>>>(egui::Id::new(MAPPED)))
        .unwrap_or_default();
    let mapped = existing
        .iter()
        .find(|m| m.target == *target && m.parameter.field == parameter.field);
    if ui
        .button(if mapped.is_some() {
            "Relearn MIDI controller…"
        } else {
            "Learn MIDI controller…"
        })
        .clicked()
    {
        ui.data_mut(|d| {
            d.insert_temp(
                egui::Id::new(COMMAND),
                Command::Learn(target.clone(), parameter.clone()),
            )
        });
        ui.close();
    }
    if let Some(mapping) = mapped {
        ui.weak(format!(
            "{} · Ch {} · {}",
            mapping.input.message.label(),
            mapping.input.channel.unwrap_or(1),
            mapping
                .input
                .number
                .map_or(String::new(), |n| n.to_string())
        ));
        if ui.button("Remove MIDI mapping").clicked() {
            remove(ui.ctx(), mapping);
            ui.close();
        }
    }
}
pub(crate) fn remove_macro(ctx: &egui::Context, index: usize) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(COMMAND), Command::RemoveMacro(index)));
}
pub(crate) fn macro_menu(ui: &mut egui::Ui, index: usize, slot: &Slot) {
    let (Some(target), Some(p)) = (&slot.target, &slot.parameter) else {
        return;
    };
    if ui
        .button(if slot.controller.is_some() {
            "Relearn MIDI controller…"
        } else {
            "Learn MIDI controller…"
        })
        .on_hover_text("Move every destination through its assigned macro range.")
        .clicked()
    {
        ui.data_mut(|d| {
            d.insert_temp(
                egui::Id::new(COMMAND),
                Command::LearnMacro(index, target.clone(), p.field.clone()),
            )
        });
        ui.close();
    }
    if let Some(binding) = &slot.controller {
        ui.weak(format!(
            "{} · Ch {} · {}",
            binding.message.label(),
            binding.channel.unwrap_or(1),
            binding.number.map_or(String::new(), |n| n.to_string())
        ));
        if ui.button("Remove MIDI mapping").clicked() {
            remove_macro(ui.ctx(), index);
            ui.close();
        }
    }
}
fn normalized(snapshot: &Snapshot, input: &Binding) -> f32 {
    let raw = snapshot.value(input);
    (if input.message == Message::PitchBend {
        (raw + 1.) * 0.5
    } else {
        raw
    })
    .clamp(0., 1.)
}

impl Controller {
    pub fn pending_change(&self, ctx: &egui::Context, snapshot: &Snapshot) -> bool {
        ctx.data(|d| d.get_temp::<Command>(egui::Id::new(COMMAND)))
            .is_some()
            || self.learning.as_ref().is_some_and(|(_, after)| {
                snapshot
                    .events
                    .iter()
                    .any(|e| e.serial > *after && snapshot.enabled.contains(&e.port))
            })
    }

    pub fn reset(&mut self, snapshot: &Snapshot) {
        self.serial = snapshot.serial;
        self.initialized = true;
        self.learning = None;
    }
    /// Returns true only for a learned/removed binding, not performance motion.
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        snapshot: &Snapshot,
        mappings: &mut Vec<Mapping>,
        slots: &mut [Slot],
        panes: &mut [ModulePane],
    ) -> bool {
        if !self.initialized || snapshot.serial < self.serial {
            self.reset(snapshot);
        }
        let mut changed = false;
        if let Some(command) = ctx.data_mut(|d| {
            let id = egui::Id::new(COMMAND);
            let command = d.get_temp::<Command>(id);
            d.remove::<Command>(id);
            command
        }) {
            match command {
                Command::Learn(..) | Command::LearnMacro(..) => {
                    self.learning = Some((command, snapshot.serial));
                }
                Command::RemoveMacro(index) => {
                    changed = slots
                        .get_mut(index)
                        .and_then(|s| s.controller.take())
                        .is_some();
                }
                Command::Remove(target, field) => {
                    let before = mappings.len();
                    mappings.retain(|m| m.target != target || m.parameter.field != field);
                    changed = before != mappings.len();
                }
            }
        }
        if let Some((command, after)) = &self.learning
            && let Some(event) = snapshot
                .events
                .iter()
                .find(|e| e.serial > *after && snapshot.enabled.contains(&e.port))
        {
            let input = Binding {
                port: Some(event.port),
                channel: Some(event.channel),
                message: event.message,
                number: event.number,
            };
            match command {
                Command::Learn(target, parameter) => {
                    mappings
                        .retain(|m| &m.target != target || m.parameter.field != parameter.field);
                    if mappings.len() < 256 {
                        mappings.push(Mapping {
                            target: target.clone(),
                            parameter: parameter.clone(),
                            input,
                        });
                        changed = true;
                    }
                }
                Command::LearnMacro(index, target, field) => {
                    if let Some(slot) = slots.get_mut(*index).filter(|s| s.contains(target, field))
                    {
                        slot.controller = Some(input);
                        changed = true;
                    }
                }
                _ => unreachable!(),
            }
            self.learning = None;
        }
        for pane in panes {
            let mut changes: Vec<_> = mappings
                .iter()
                .filter(|m| {
                    m.target.pane == pane.instance_id()
                        && m.target.kind == pane.kind
                        && m.target.external_id == pane.external.active
                        && (pane.kind != crate::modules::ModuleKind::External
                            || pane
                                .external
                                .active_record()
                                .is_some_and(|r| r.package().is_some()))
                        && snapshot.available(&m.input)
                })
                .filter(|m| snapshot.changed_since(&m.input, self.serial))
                .map(|m| {
                    let normalized = normalized(snapshot, &m.input);
                    (
                        m.parameter.field.clone(),
                        m.parameter.value(normalized) * m.parameter.scale,
                    )
                })
                .collect();
            for slot in slots.iter() {
                let Some(input) = slot
                    .controller
                    .as_ref()
                    .filter(|b| snapshot.available(b) && snapshot.changed_since(b, self.serial))
                else {
                    continue;
                };
                let position = normalized(snapshot, input);
                for (target, p, range) in slot.routes() {
                    if target.pane == pane.instance_id()
                        && target.kind == pane.kind
                        && target.external_id == pane.external.active
                    {
                        changes.push((p.field.clone(), range.value(p, position)));
                    }
                }
            }
            if changes.is_empty() {
                continue;
            }
            let mut settings = pane.copy_settings();
            if crate::macros::set_many(&mut settings, &changes) {
                pane.paste_settings(&settings);
            }
        }
        self.serial = snapshot.serial;
        if self.published.as_ref() != mappings {
            self.published = Arc::new(mappings.clone());
        }
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(MAPPED), self.published.clone()));
        if let Some((command, _)) = &self.learning {
            let label = match command {
                Command::Learn(_, spec) => spec.label.clone(),
                Command::LearnMacro(i, ..) => format!("Macro {} · all destinations", i + 1),
                _ => unreachable!(),
            };
            let mut cancel = false;
            egui::Window::new("Learn MIDI controller").collapsible(false).resizable(false).show(ctx,|ui|{
                ui.strong(label);ui.label("Move a knob, fader, or pad on an enabled MIDI input.");
                ui.weak("Absolute controllers only. The next message creates a scene mapping; no signal channel is created.");
                cancel=ui.button("Cancel").clicked() || ui.input(|i|i.key_pressed(egui::Key::Escape));
            });
            if cancel {
                self.learning = None;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::ModuleKind;
    fn setup() -> (super::super::Engine, Vec<ModulePane>, Mapping) {
        let mut engine = super::super::Engine::default();
        engine.snapshot.enabled.insert(7);
        engine.snapshot.ports.push(super::super::Port {
            id: 7,
            name: "Test controller".into(),
        });
        let panes = vec![ModulePane::new(ModuleKind::Waterfall)];
        let mapping = Mapping {
            target: ParameterContext {
                external_id: None,
                pane: panes[0].instance_id().into(),
                kind: ModuleKind::Waterfall,
            },
            parameter: ParameterSpec {
                field: "height".into(),
                label: "Height".into(),
                min: 0.0,
                max: 2.0,
                safe_min: 0.0,
                safe_max: 2.0,
                default: 0.85,
                integer: false,
                logarithmic: false,
                scale: 1.0,
            },
            input: Binding {
                port: Some(7),
                channel: Some(1),
                message: Message::ControlChange,
                number: Some(1),
            },
        };
        (engine, panes, mapping)
    }
    #[test]
    fn learned_macro_follows_reordering_drives_reversed_links_and_accepts_live_modulation() {
        let (mut engine, _, _) = setup();
        let mut panes = vec![
            ModulePane::new(ModuleKind::ParticleWaves),
            ModulePane::new(ModuleKind::Filament),
        ];
        let mut bank = crate::macros::scene::SceneMacros::default();
        bank.add_starters(&panes, 0);
        bank.add_starters(&panes, 1);
        let ctx = egui::Context::default();
        let mut controller = Controller::default();
        engine.bytes(7, &[0xb0, 1, 127]);
        ctx.data_mut(|d| {
            d.insert_temp(
                egui::Id::new(COMMAND),
                Command::LearnMacro(0, panes[0].target_context(), "audio_scatter".into()),
            )
        });
        let mut out = ctx.run_ui(Default::default(), |_| {
            controller.update(
                &ctx,
                &engine.snapshot,
                &mut bank.midi,
                &mut bank.slots,
                &mut panes,
            );
        });
        out.textures_delta.clear();
        assert!(bank.slots[0].controller.is_none());
        engine.bytes(7, &[0xb0, 1, 30]);
        assert!(controller.update(
            &ctx,
            &engine.snapshot,
            &mut bank.midi,
            &mut bank.slots,
            &mut panes
        ));
        assert!(bank.midi.is_empty());
        assert!(bank.slots[0].controller.is_some());
        bank.slots.swap(0, 2);
        let mut bank: crate::macros::scene::SceneMacros =
            serde_json::from_slice(&serde_json::to_vec(&bank).unwrap()).unwrap();
        let read = |panes: &[ModulePane]| {
            let settings = panes[0].copy_settings();
            (
                crate::macros::get(&settings, "audio_scatter").unwrap(),
                crate::macros::get(&settings, "return_strength").unwrap(),
                crate::macros::get(&panes[1].copy_settings(), "spectrum_reach").unwrap(),
            )
        };
        let low = read(&panes);
        engine.bytes(7, &[0xb0, 1, 75]);
        assert!(!controller.update(
            &ctx,
            &engine.snapshot,
            &mut bank.midi,
            &mut bank.slots,
            &mut panes
        ));
        let high = read(&panes);
        assert!(high.0 > low.0 && high.1 < low.1 && high.2 == low.2);
        bank.slots[2].signal = Some(1);
        let state = crate::macros::scene::state_for(&bank.slots, &panes[0].target_context());
        let mut snapshot = crate::signals::Snapshot::default();
        snapshot.values.insert(
            1,
            crate::signals::Sample {
                value: 0.5,
                availability: 1.,
                ..Default::default()
            },
        );
        let live = state.effective(panes[0].kind, &panes[0].copy_settings(), Some(&snapshot));
        assert!(live[0].1 > high.0 && live[1].1 < high.1);
        assert_eq!(read(&panes), high);
        // The same hardware CC can play the other bank without changing the first.
        let binding = bank.slots[2].controller.clone();
        let (direct, selected) = bank.midi_and_slots(&panes[1].target_context());
        selected[0].controller = binding;
        engine.bytes(7, &[0xb0, 1, 115]);
        assert!(!controller.update(&ctx, &engine.snapshot, direct, selected, &mut panes));
        let switched = read(&panes);
        assert_eq!((switched.0, switched.1), (high.0, high.1));
        assert!(switched.2 > high.2);
        remove_macro(&ctx, 2);
        assert!(controller.update(
            &ctx,
            &engine.snapshot,
            &mut bank.midi,
            &mut bank.slots,
            &mut panes
        ));
        assert!(bank.slots[2].controller.is_none());
    }
    #[test]
    fn learns_new_message_and_ignores_old_or_unrelated_controls() {
        let (mut engine, mut panes, mapping) = setup();
        let ctx = egui::Context::default();
        let mut controller = Controller::default();
        let mut mappings = vec![];
        engine.bytes(7, &[0xb0, 1, 127]);
        ctx.data_mut(|d| {
            d.insert_temp(
                egui::Id::new(COMMAND),
                Command::Learn(mapping.target.clone(), mapping.parameter.clone()),
            )
        });
        let mut output = ctx.run_ui(Default::default(), |_| {
            controller.update(&ctx, &engine.snapshot, &mut mappings, &mut [], &mut panes);
        });
        output.textures_delta.clear();
        assert!(mappings.is_empty());
        engine.bytes(7, &[0xb0, 1, 64]);
        let mut output = ctx.run_ui(Default::default(), |_| {
            assert!(controller.update(&ctx, &engine.snapshot, &mut mappings, &mut [], &mut panes));
        });
        output.textures_delta.clear();
        assert_eq!(mappings.len(), 1);
        let value = crate::macros::get(&panes[0].copy_settings(), "height").unwrap();
        assert!((value - 128.0 / 127.0).abs() < 1e-6);
        engine.bytes(7, &[0xb0, 2, 127]);
        controller.update(&ctx, &engine.snapshot, &mut mappings, &mut [], &mut panes);
        assert_eq!(
            crate::macros::get(&panes[0].copy_settings(), "height").unwrap(),
            value
        );
    }
    #[test]
    fn note_release_returns_parameter_to_minimum_and_bend_maps_center() {
        let (mut engine, mut panes, mut mapping) = setup();
        let ctx = egui::Context::default();
        let mut controller = Controller::default();
        controller.reset(&engine.snapshot);
        mapping.input.message = Message::NoteVelocity;
        mapping.input.number = Some(60);
        let mut mappings = vec![mapping];
        for (bytes, expected) in [([0x90, 60, 127], 2.0), ([0x80, 60, 0], 0.0)] {
            engine.bytes(7, &bytes);
            controller.update(&ctx, &engine.snapshot, &mut mappings, &mut [], &mut panes);
            assert_eq!(
                crate::macros::get(&panes[0].copy_settings(), "height"),
                Some(expected)
            );
        }
        mappings[0].input.message = Message::PitchBend;
        mappings[0].input.number = None;
        engine.bytes(7, &[0xe0, 0, 64]);
        controller.update(&ctx, &engine.snapshot, &mut mappings, &mut [], &mut panes);
        assert_eq!(
            crate::macros::get(&panes[0].copy_settings(), "height"),
            Some(1.0)
        );
        let encoded = serde_json::to_string(&mappings).unwrap();
        assert_eq!(
            serde_json::from_str::<Vec<Mapping>>(&encoded).unwrap(),
            mappings
        );
    }
}

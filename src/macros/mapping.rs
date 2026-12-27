//! Click-to-map consumes the same validated parameter contract as drag and MIDI.
use super::{ParameterDrag, Slot, slot_title};
use crate::{help::HoverHelp, modules::ModulePane};
use egui::{Context, Id, Ui};
use std::sync::Arc;

const STATE: &str = "scene-macro-mapping-state";
const REQUEST: &str = "scene-macro-mapping-request";

#[derive(Clone)]
struct MappingState {
    scene: (u64, u64),
    armed: Option<usize>,
    slots: Arc<[Slot; 12]>,
}

#[derive(Clone)]
enum Request {
    Arm(usize),
    Assign(usize, ParameterDrag),
    Reveal(usize),
    Cancel,
}

#[derive(Clone)]
struct Message {
    scene: (u64, u64),
    request: Request,
}

pub(crate) enum MappingOutcome {
    Armed,
    Assigned(usize),
    Reveal(usize),
    Cancelled,
}

fn context(ctx: &Context) -> Option<MappingState> {
    ctx.data(|d| d.get_temp(Id::new(STATE)))
}

pub(crate) fn publish_mapping(ctx: &Context, scene: (u64, u64), slots: &[Slot; 12]) {
    let mut state = context(ctx)
        .filter(|s| s.scene == scene)
        .unwrap_or_else(|| MappingState {
            scene,
            armed: None,
            slots: Arc::new(slots.clone()),
        });
    if state.slots.as_ref() != slots {
        if state
            .armed
            .is_some_and(|index| state.slots[index] != slots[index])
        {
            state.armed = None;
        }
        state.slots = Arc::new(slots.clone());
    }
    ctx.data_mut(|d| d.insert_temp(Id::new(STATE), state));
}

fn request(ctx: &Context, command: Request) {
    if let Some(state) = context(ctx) {
        ctx.data_mut(|d| {
            d.insert_temp(
                Id::new(REQUEST),
                Message {
                    scene: state.scene,
                    request: command,
                },
            )
        });
    }
}

pub(super) fn available(ctx: &Context) -> bool {
    context(ctx).is_some()
}

pub(super) fn arm(ctx: &Context, index: usize) {
    request(ctx, Request::Arm(index));
}

pub(crate) fn armed_slot(ctx: &Context) -> Option<usize> {
    context(ctx)?.armed
}

pub(crate) fn map_clicked_parameter(ctx: &Context, payload: ParameterDrag) {
    if let Some(index) = armed_slot(ctx) {
        request(ctx, Request::Assign(index, payload));
    }
}

pub(crate) fn mapping_banner(ui: &mut Ui) {
    let Some(index) = armed_slot(ui.ctx()) else {
        return;
    };
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("Mapping Macro {}", index + 1))
                        .color(ui.visuals().selection.bg_fill)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::icons::sized_button(
                        ui,
                        crate::icons::Icon::Close,
                        false,
                        22.,
                        "Cancel mapping",
                    )
                    .clicked()
                    {
                        request(ui.ctx(), Request::Cancel);
                    }
                });
            });
            ui.weak("Click a parameter label to assign it.");
        });
}

pub(crate) fn mapped_slot(
    ui: &Ui,
    target: &super::ParameterContext,
    field: &str,
) -> Option<(usize, egui::Color32)> {
    use crate::signals::ui::{CONTEXT_KEY, Shared};
    let state = context(ui.ctx())?;
    let (index, slot) = state
        .slots
        .iter()
        .enumerate()
        .find(|(_, slot)| slot.contains(target, field))?;
    let fallback = slot.channel_tint(ui, ui.visuals().hyperlink_color);
    let shared = slot
        .signal
        .and_then(|_| ui.data(|d| d.get_temp::<Shared>(Id::new(CONTEXT_KEY))));
    let panel = shared
        .as_ref()
        .map(|shared| shared.lock().unwrap_or_else(|e| e.into_inner()));
    let source = panel.as_ref().and_then(|p| {
        p.bank
            .channels
            .iter()
            .find(|channel| Some(channel.id) == slot.signal)
    });
    Some((index, slot.display_color(source, fallback)))
}

/// Called by every numeric inspector context menu. An opening click never edits a slot.
pub(crate) fn parameter_menu(ui: &mut Ui, payload: &ParameterDrag) {
    let Some(state) = context(ui.ctx()) else {
        return;
    };
    let mapped = state
        .slots
        .iter()
        .position(|slot| slot.contains(&payload.context, &payload.spec.field));
    if let Some(index) = mapped
        && ui.button(format!("Show Macro {}", index + 1)).clicked()
    {
        request(ui.ctx(), Request::Reveal(index));
        ui.close();
    }
    if let Some(index) = state.slots.iter().position(|slot| slot.parameter.is_none())
        && ui
            .button(format!("Map to Macro {}", index + 1))
            .help_text("Assign this parameter to the first empty macro.")
            .clicked()
    {
        request(ui.ctx(), Request::Assign(index, payload.clone()));
        ui.close();
    }
    ui.menu_button("Choose macro…", |ui| {
        ui.set_min_width(190.0);
        for (index, slot) in state.slots.iter().enumerate() {
            let title = if slot.parameter.is_some() {
                format!("{} · {}", index + 1, slot_title(slot, index))
            } else {
                format!("{} · Empty", index + 1)
            };
            if ui
                .add_enabled(
                    !slot.full() && !slot.contains(&payload.context, &payload.spec.field),
                    egui::Button::selectable(
                        slot.contains(&payload.context, &payload.spec.field),
                        title,
                    ),
                )
                .help_text(if slot.parameter.is_some() {
                    "Add this destination to the macro and share its modulation source."
                } else {
                    "Assign to this slot."
                })
                .clicked()
            {
                request(ui.ctx(), Request::Assign(index, payload.clone()));
                ui.close();
            }
        }
    });
    crate::dropdown::menu_separator(ui);
}

pub(crate) fn cancel_mapping_shortcut(ctx: &Context) -> bool {
    if armed_slot(ctx).is_some()
        && !crate::shortcuts::editing_text(ctx)
        && !egui::Popup::is_any_open(ctx)
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        request(ctx, Request::Cancel);
        true
    } else {
        false
    }
}

pub(crate) fn process_mapping_request(
    ctx: &Context,
    scene: (u64, u64),
    slots: &mut [Slot; 12],
    panes: &[ModulePane],
) -> Option<MappingOutcome> {
    let message = ctx.data_mut(|d| {
        let message = d.get_temp::<Message>(Id::new(REQUEST));
        d.remove::<Message>(Id::new(REQUEST));
        message
    });
    let mut state = context(ctx)?;
    if scene != state.scene {
        return None;
    }
    let command = message.filter(|m| m.scene == scene)?.request;
    let result = match command {
        Request::Arm(index) if index < slots.len() => {
            if state.armed == Some(index) {
                state.armed = None;
                MappingOutcome::Cancelled
            } else {
                state.armed = Some(index);
                MappingOutcome::Armed
            }
        }
        Request::Assign(index, payload) if index < slots.len() => {
            let pane = panes
                .iter()
                .find(|pane| pane.target_context() == payload.context)?;
            let settings = pane.target_settings(&payload.context)?;
            if !payload.spec.valid() || super::get(&settings, &payload.spec.field).is_none() {
                return None;
            }
            let slot = &mut slots[index];
            if slot.full() {
                return None;
            }
            let travel = slot.initial_travel(&payload, |target, spec| {
                let settings = panes
                    .iter()
                    .find(|p| p.instance_id() == target.pane)?
                    .target_settings(target)?;
                super::get(&settings, &spec.field)
            });
            slot.add_destination(&payload, travel);
            state.armed = None;
            state.slots = Arc::new(slots.clone());
            MappingOutcome::Assigned(index)
        }
        Request::Reveal(index) if index < slots.len() => {
            state.armed = None;
            MappingOutcome::Reveal(index)
        }
        Request::Cancel => {
            state.armed = None;
            MappingOutcome::Cancelled
        }
        _ => return None,
    };
    ctx.data_mut(|d| d.insert_temp(Id::new(STATE), state));
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{macros::ParameterSpec, modules::ModuleKind};
    #[test]
    fn stale_mapping_requests_never_change_a_new_scene_and_cancel_keeps_slot() {
        let ctx = Context::default();
        let mut macros = crate::macros::scene::SceneMacros::default();
        let pane = ModulePane::new(ModuleKind::Waterfall);
        let payload = ParameterDrag {
            context: pane.target_context(),
            spec: ParameterSpec {
                field: "height".into(),
                label: "Height".into(),
                min: 0.,
                max: 3.,
                safe_min: 0.,
                safe_max: 10.,
                default: 0.85,
                integer: false,
                logarithmic: false,
                scale: 1.,
            },
        };
        macros.slots[0].signal = Some(42);
        macros.slots[0].depth = -0.7;
        publish_mapping(&ctx, (1, 1), &macros.slots);
        arm(&ctx, 0);
        assert!(matches!(
            process_mapping_request(&ctx, (1, 1), &mut macros.slots, std::slice::from_ref(&pane)),
            Some(MappingOutcome::Armed)
        ));
        map_clicked_parameter(&ctx, payload.clone());
        publish_mapping(&ctx, (1, 2), &macros.slots);
        assert!(
            process_mapping_request(&ctx, (1, 2), &mut macros.slots, std::slice::from_ref(&pane))
                .is_none()
        );
        assert!(macros.slots[0].parameter.is_none());
        arm(&ctx, 0);
        process_mapping_request(&ctx, (1, 2), &mut macros.slots, std::slice::from_ref(&pane));
        request(&ctx, Request::Cancel);
        assert!(matches!(
            process_mapping_request(&ctx, (1, 2), &mut macros.slots, std::slice::from_ref(&pane)),
            Some(MappingOutcome::Cancelled)
        ));
        assert!(armed_slot(&ctx).is_none());
        request(&ctx, Request::Assign(0, payload));
        assert!(matches!(
            process_mapping_request(&ctx, (1, 2), &mut macros.slots, std::slice::from_ref(&pane)),
            Some(MappingOutcome::Assigned(0))
        ));
        assert_eq!(macros.slots[0].signal, Some(42));
        assert_eq!(macros.slots[0].depth, -0.7);
        assert!(macros.valid(&[pane.snapshot()]));
    }
}

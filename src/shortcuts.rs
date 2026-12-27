use eframe::egui::{self, Key, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    CopySettings,
    PasteSettings,
    Pause,
    PauseAll,
    Browser,
    Sidebar,
    MidiMap,
    Performance,
    Inspect,
    PanelFullscreen,
    Fullscreen,
    Restore,
    Help,
    Bindings,
    Settings,
    Pane(usize),
}
struct Binding {
    action: Action,
    key: Key,
    modifiers: Modifiers,
    label: &'static str,
    description: &'static str,
}
const BINDINGS: &[Binding] = &[
    Binding {
        action: Action::Settings,
        key: Key::Comma,
        modifiers: Modifiers::COMMAND,
        label: "Ctrl + ,",
        description: "Open application Settings",
    },
    Binding {
        action: Action::Browser,
        key: Key::B,
        modifiers: Modifiers::COMMAND,
        label: "Ctrl + B",
        description: "Show / hide browser",
    },
    Binding {
        action: Action::Sidebar,
        key: Key::P,
        modifiers: Modifiers::COMMAND,
        label: "Ctrl + P",
        description: "Show / hide properties",
    },
    Binding {
        action: Action::MidiMap,
        key: Key::M,
        modifiers: Modifiers::COMMAND,
        label: "Ctrl + M",
        description: "MIDI Map Mode",
    },
    Binding {
        action: Action::Performance,
        key: Key::M,
        modifiers: Modifiers::COMMAND.plus(Modifiers::SHIFT),
        label: "Ctrl + Shift + M",
        description: "Show / hide instrument macros",
    },
    Binding {
        action: Action::CopySettings,
        key: Key::C,
        modifiers: Modifiers::COMMAND.plus(Modifiers::SHIFT),
        label: "Ctrl + Shift + C",
        description: "Copy selected module settings",
    },
    Binding {
        action: Action::PasteSettings,
        key: Key::V,
        modifiers: Modifiers::COMMAND.plus(Modifiers::SHIFT),
        label: "Ctrl + Shift + V",
        description: "Paste settings into a matching module",
    },
    Binding {
        action: Action::PauseAll,
        key: Key::Space,
        modifiers: Modifiers::SHIFT,
        label: "Shift + Space",
        description: "Pause all panes; resume when all are paused",
    },
    Binding {
        action: Action::Pause,
        key: Key::Space,
        modifiers: Modifiers::NONE,
        label: "Space",
        description: "Pause / resume selected pane",
    },
    Binding {
        action: Action::Sidebar,
        key: Key::N,
        modifiers: Modifiers::NONE,
        label: "N",
        description: "Show / hide inspector",
    },
    Binding {
        action: Action::Inspect,
        key: Key::I,
        modifiers: Modifiers::NONE,
        label: "I",
        description: "Inspect selected panel",
    },
    Binding {
        action: Action::PanelFullscreen,
        key: Key::F,
        modifiers: Modifiers::NONE,
        label: "F",
        description: "Toggle selected panel fullscreen",
    },
    Binding {
        action: Action::Fullscreen,
        key: Key::F11,
        modifiers: Modifiers::NONE,
        label: "F11",
        description: "Toggle application fullscreen",
    },
    Binding {
        action: Action::Restore,
        key: Key::Escape,
        modifiers: Modifiers::NONE,
        label: "Escape",
        description: "Exit panel fullscreen or dismiss an active modal/menu",
    },
    Binding {
        action: Action::Help,
        key: Key::F1,
        modifiers: Modifiers::NONE,
        label: "F1",
        description: "Show / hide Info View",
    },
    Binding {
        action: Action::Bindings,
        key: Key::K,
        modifiers: Modifiers::COMMAND,
        label: "Ctrl + K",
        description: "Open keyboard shortcuts",
    },
    Binding {
        action: Action::Pane(0),
        key: Key::Num1,
        modifiers: Modifiers::NONE,
        label: "1",
        description: "Select pane 1",
    },
    Binding {
        action: Action::Pane(1),
        key: Key::Num2,
        modifiers: Modifiers::NONE,
        label: "2",
        description: "Select pane 2",
    },
    Binding {
        action: Action::Pane(2),
        key: Key::Num3,
        modifiers: Modifiers::NONE,
        label: "3",
        description: "Select pane 3",
    },
    Binding {
        action: Action::Pane(3),
        key: Key::Num4,
        modifiers: Modifiers::NONE,
        label: "4",
        description: "Select pane 4",
    },
];

pub(crate) fn editing_text(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| {
        egui::text_edit::TextEditState::load(ctx, id).is_some()
            || ctx.data(|data| data.get_temp::<String>(id).is_some())
    })
}

pub fn take_action(ctx: &egui::Context, modal_open: bool) -> Option<Action> {
    if modal_open || editing_text(ctx) || egui::Popup::is_any_open(ctx) {
        return None;
    }
    ctx.input_mut(|input| {
        if !input.focused { return None; }
        let binding = BINDINGS.iter().find(|binding| input.events.iter().any(|event| matches!(event,
            egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. }
            if *key == binding.key && modifiers.shift == binding.modifiers.shift
                && modifiers.alt == binding.modifiers.alt && modifiers.matches_logically(binding.modifiers))));
        if let Some(binding) = binding {
            input.consume_key(binding.modifiers, binding.key);
            Some(binding.action)
        } else { None }
    })
}

pub fn platform_label(label: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(target_os = "macos") {
        std::borrow::Cow::Owned(label.replace("Ctrl", "Cmd"))
    } else {
        std::borrow::Cow::Borrowed(label)
    }
}

pub fn show(ctx: &egui::Context, open: &mut bool) {
    if !*open {
        return;
    }
    let modal = crate::workspace_ui::modal(ctx,egui::Id::new("keybindings")).show(ctx, |ui| {
        ui.set_width(490.0_f32.min(ctx.content_rect().width() - 48.0));
        ui.heading("Keyboard shortcuts");
        ui.label("Application shortcuts are disabled while typing or using a modal/menu. Bindings are currently fixed.");
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            egui::Grid::new("bindings-list").striped(true).spacing([18.0, 8.0]).show(ui, |ui| {
                for command in crate::project_menu::commands().filter(|c| !c.key.is_empty()) {
                    ui.monospace(crate::project_menu::shortcut_label(command));
                    ui.label(command.title.trim_end_matches('…'));
                    ui.end_row();
                }
                // Selection and inspector-focus shortcuts are not menu commands.
                for binding in BINDINGS.iter().filter(|b| matches!(b.action,
                    Action::Inspect | Action::Restore | Action::Pane(_))) {
                    ui.monospace(platform_label(binding.label)); ui.label(binding.description); ui.end_row();
                }
            });
            ui.separator();
            ui.strong("Browser and panes");
            ui.label(platform_label("Ctrl+F to search · ↑ ↓ to move · ← → to collapse or expand\nEnter to load · Escape to return · 1–7 to toggle a collection\nF2 or Ctrl+R to rename a collection or personal preset\nClick a pane, then press Delete or Backspace to close it"));
            ui.separator();
            ui.strong("Scene clips");
            ui.label(platform_label("Arrows to browse · Enter or Space to launch · Ctrl+arrows to reorder\nF2 or Ctrl+R to rename · Ctrl+D to duplicate · Delete to remove\nCtrl+X / C / V to cut, copy or paste a scene in this project\nDrag a pane grip to save a clip or drag a clip to the canvas to recall it."));
            ui.strong("Master rows");
            ui.label(platform_label("↑ ↓ to select · Page Up / Down to jump eight rows · Enter to launch\nShift for a range · Ctrl-click to toggle · Ctrl+A to select all\nDrag to reorder · Option/Alt-drag to copy · Escape to cancel\nCtrl+D to duplicate and launch · Ctrl+↑ ↓ to move rows\nCtrl+I to insert a blank row · Ctrl+Shift+I to capture the live mix\nCtrl+X / C / V to cut, copy or insert below · Delete to remove"));
            ui.separator();
            ui.strong("Macros & signals");
            ui.label("Select a channel, then use Left/Up or Right/Down to navigate.\nDouble-click a title to rename · Delete/Backspace: remove selection\nArrow keys keep their usual behavior in focused fields and open menus.");
            ui.separator();
            ui.strong("Parameter editing");
            ui.label("Click number: exact entry · Enter: apply · Escape: cancel\nDrag field: adjust · Shift-drag: fine adjustment\nDouble-click beside number: reset · Left/right arrows: adjust focused field");
            ui.label("Right-click: reset or learn an absolute MIDI controller\nDrag an inspector label onto a macro to assign it");
            ui.separator();
            ui.strong("Waterfall camera");
            ui.label("Left-drag: orbit · Right/middle-drag or Shift-left-drag: pan\nScroll: zoom · Double-click viewport: reset camera\nClick axis: align / flip · Drag axis navigator: orbit");
        });
        if ui.button("Close").clicked() { *open = false; }
    });
    if modal.should_close() {
        *open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(key: Key, modifiers: Modifiers, repeat: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers,
        }
    }
    #[test]
    fn shortcuts_distinguish_modifiers_ignore_repeats_and_respect_modals() {
        for (events, modal, expected) in [
            (
                vec![event(Key::Comma, Modifiers::COMMAND, false)],
                false,
                Some(Action::Settings),
            ),
            (
                vec![event(Key::Space, Modifiers::NONE, false)],
                false,
                Some(Action::Pause),
            ),
            (
                vec![event(Key::Space, Modifiers::SHIFT, false)],
                false,
                Some(Action::PauseAll),
            ),
            (
                vec![event(Key::B, Modifiers::COMMAND, false)],
                false,
                Some(Action::Browser),
            ),
            (
                vec![event(Key::P, Modifiers::COMMAND, false)],
                false,
                Some(Action::Sidebar),
            ),
            (
                vec![event(Key::M, Modifiers::COMMAND | Modifiers::SHIFT, false)],
                false,
                Some(Action::Performance),
            ),
            (vec![event(Key::B, Modifiers::NONE, false)], false, None),
            (vec![event(Key::B, Modifiers::COMMAND, true)], false, None),
            (vec![event(Key::Space, Modifiers::NONE, true)], false, None),
            (vec![event(Key::F11, Modifiers::NONE, false)], true, None),
        ] {
            let ctx = egui::Context::default();
            if events
                .iter()
                .any(|event| matches!(event, egui::Event::Key { repeat: true, .. }))
            {
                let mut warmup = ctx.run_ui(
                    egui::RawInput {
                        events: events
                            .iter()
                            .map(|e| match e {
                                egui::Event::Key { key, modifiers, .. } => {
                                    event(*key, *modifiers, false)
                                }
                                _ => e.clone(),
                            })
                            .collect(),
                        ..Default::default()
                    },
                    |_| {},
                );
                warmup.textures_delta.clear();
            }
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| assert_eq!(take_action(ui.ctx(), modal), expected),
            );
            output.textures_delta.clear();
        }
    }
    #[test]
    fn shortcuts_do_not_fire_in_text_fields() {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            ui.text_edit_singleline(&mut text).request_focus();
        });
        output.textures_delta.clear();
        let mut output = ctx.run_ui(
            egui::RawInput {
                events: vec![event(Key::Space, Modifiers::NONE, false)],
                ..Default::default()
            },
            |ui| {
                assert_eq!(take_action(ui.ctx(), false), None);
                ui.text_edit_singleline(&mut text);
            },
        );
        output.textures_delta.clear();
    }

    #[test]
    fn pending_numeric_entry_blocks_shortcuts_before_its_first_text_edit_frame() {
        let ctx = egui::Context::default();
        let id = egui::Id::new("pending-parameter");
        ctx.data_mut(|d| d.insert_temp(id, "12".to_string()));
        ctx.memory_mut(|m| m.request_focus(id));
        let mut output = ctx.run_ui(
            egui::RawInput {
                events: vec![event(Key::Num1, Modifiers::NONE, false)],
                ..Default::default()
            },
            |ui| {
                assert_eq!(take_action(ui.ctx(), false), None);
            },
        );
        output.textures_delta.clear();
    }
}

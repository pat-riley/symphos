//! Pane actions share the tiled workspace, settings schema, and creative undo.
use super::*;
use crate::{macros::scene::SceneMacros, modules::PaneState};

#[derive(Clone)]
pub(super) struct Clipboard {
    pub(super) state: PaneState,
    pub(super) macros: SceneMacros,
    signals: Vec<crate::signals::Definition>,
    inputs: Vec<crate::signals::audio::InputBus>,
}
#[derive(Clone, Copy)]
pub(super) enum Action {
    Inspect,
    Rename,
    Layer,
    Copy,
    Paste,
    Duplicate,
    PasteNew(Edge),
    Close,
    Freeze,
    Fullscreen,
    Reset,
    Position(Edge),
    Swap(usize),
    Balance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PaneContent {
    Visualizer(usize),
    Master,
}

pub(super) fn pane_title_button(ui: &mut egui::Ui, name: &str) -> egui::Response {
    pane_title_with_type(ui, name, None)
}

fn pane_title_with_type(ui: &mut egui::Ui, name: &str, visualizer: Option<&str>) -> egui::Response {
    let width = (ui.available_width() - 72.0 - 3.0 * ui.spacing().item_spacing.x).clamp(0.0, 192.0);
    let title = egui::WidgetText::from(name).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        (width - 16.0).max(0.0),
        egui::TextStyle::Button,
    );
    let color = ui.visuals().text_color();
    let subtitle = visualizer.map(|kind| {
        egui::WidgetText::from(
            RichText::new(kind)
                .size(10.0)
                .color(color.gamma_multiply(0.8)),
        )
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            (width - 16.0).max(0.0),
            FontId::proportional(10.0),
        )
    });
    let text_width = subtitle
        .as_ref()
        .map_or(title.size().x, |s| title.size().x.max(s.size().x));
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new((text_width + 16.0).min(width), 24.0),
        Sense::click(),
    );
    let painter = ui.painter_at(rect);
    if let Some(subtitle) = subtitle {
        let combined_height = title.size().y + subtitle.size().y;
        let top = rect.center().y - combined_height * 0.5;
        let name_height = title.size().y;
        painter.galley(Pos2::new(rect.left(), top), title, color);
        painter.galley(
            Pos2::new(rect.left(), top + name_height),
            subtitle,
            color.gamma_multiply(0.8),
        );
    } else {
        painter.galley(
            Pos2::new(rect.left(), rect.center().y - title.size().y / 2.0),
            title,
            color,
        );
    }
    let arrow = rect.right_center() - Vec2::new(6.0, 0.0);
    painter.add(egui::Shape::line(
        vec![
            arrow + Vec2::new(-3., -1.),
            arrow + Vec2::new(0., 2.),
            arrow + Vec2::new(3., -1.),
        ],
        Stroke::new(1.0, color),
    ));
    let description = visualizer.map_or_else(|| name.to_owned(), |kind| format!("{name} · {kind}"));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!("Choose content for {description}"),
        )
    });
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{description}\nChoose what this pane shows"))
}

impl SymphosApp {
    pub(super) fn begin_channel_rename(&mut self, index: usize) {
        let pane = &self.panes[index];
        if self.studio.session.open
            && self.panel_fullscreen.is_none()
            && self
                .scenes
                .launcher
                .as_ref()
                .is_some_and(|g| g.column(pane.instance_id()).is_some())
        {
            self.scene_action(crate::scenes::Action::EditTrackName(index));
            return;
        }
        self.studio.rename_channel = Some((
            pane.instance_id().to_owned(),
            pane.channel_name().to_owned(),
            true,
        ));
    }

    pub(super) fn channel_rename_dialog(&mut self, ctx: &egui::Context) {
        let Some((id, draft, focus)) = &mut self.studio.rename_channel else {
            return;
        };
        let Some(index) = self
            .tiles
            .as_ref()
            .into_iter()
            .flat_map(Tile::ids)
            .find(|&i| self.panes[i].instance_id() == id)
        else {
            self.studio.rename_channel = None;
            return;
        };
        let kind = self.panes[index].visualizer_name();
        let mut save = false;
        let mut cancel = false;
        let modal = crate::workspace_ui::modal(ctx, egui::Id::new("rename-visualizer-channel"))
            .show(ctx, |ui| {
                ui.set_width(320.);
                ui.heading("Rename channel");
                ui.label(&*kind);
                let field = ui.add(
                    egui::TextEdit::singleline(draft)
                        .hint_text(kind.as_ref())
                        .char_limit(80)
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(focus) {
                    field.request_focus();
                }
                #[cfg(test)]
                ui.data_mut(|d| {
                    d.insert_temp(egui::Id::new("test-channel-name-input"), field.rect)
                });
                let valid = draft.trim().is_empty() || workspace::valid_name(draft.trim());
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                cancel |= ui.input(|i| i.key_pressed(egui::Key::Escape));
                ui.horizontal(|ui| {
                    save = valid
                        && (ui.add_enabled(valid, egui::Button::new("Rename")).clicked() || enter);
                    if ui.button("Use default name").clicked() {
                        draft.clear();
                        save = true;
                    }
                    cancel |= ui.button("Cancel").clicked();
                });
            });
        if save && !cancel {
            let name = draft.clone();
            self.studio.rename_channel = None;
            self.begin_edit(true);
            self.panes[index].rename_channel(&name);
            self.finish_edit();
        } else if cancel || modal.should_close() {
            self.studio.rename_channel = None;
        }
    }

    pub(super) fn pane_focus_id(&self, index: usize) -> egui::Id {
        egui::Id::new((
            "pane-keyboard",
            self.scenes.active_scene,
            self.panes[index].instance_id(),
        ))
    }

    // A selected instrument remains the inspector target after focus moves.
    // Delete must only act on the pane that still owns keyboard focus.
    pub(super) fn delete_focused_pane(&mut self, ctx: &egui::Context) -> bool {
        let Some(focus) = ctx.memory(|m| m.focused()) else {
            return false;
        };
        let delete = ctx.input(|i| {
            i.focused
                && i.events.iter().any(|e| {
                    matches!(e,
                        egui::Event::Key {
                            key: egui::Key::Delete | egui::Key::Backspace,
                            pressed: true, repeat: false, modifiers, ..
                        } if !modifiers.any()
                    )
                })
        });
        if self.studio.master_view || !delete {
            return false;
        }
        if focus == master_pane::monitor_focus() && self.studio.master_pane.is_some() {
            self.studio.master_pane = None;
        } else if let Some(index) = self
            .canvas_layout()
            .into_iter()
            .flat_map(|tree| tree.ids())
            .find(|&slot| self.pane_focus_id(slot) == focus)
        {
            if self.panel_fullscreen.is_some_and(|slot| slot != index) {
                return false;
            }
            // Match the header X. A mirrored channel or master only occupies
            // a view, so reveal its original channel without deleting either.
            if self.pane_content(index) == PaneContent::Visualizer(index) {
                if self.selected_pane != index {
                    return false;
                }
                self.begin_edit(true);
                self.close_pane(index);
                self.finish_edit();
            } else {
                self.apply_pane_content(index, PaneContent::Visualizer(index));
            }
        } else {
            return false;
        }
        ctx.memory_mut(|m| m.surrender_focus(focus));
        ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::Delete);
            i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace);
        });
        true
    }

    pub(super) fn pane_content(&self, index: usize) -> PaneContent {
        self.studio
            .pane_views
            .get(&index)
            .copied()
            .unwrap_or(PaneContent::Visualizer(index))
    }

    pub(super) fn pane_content_picker(
        &self,
        ui: &mut egui::Ui,
        index: usize,
        picker_id: egui::Id,
    ) -> Option<PaneContent> {
        let current = self.pane_content(index);
        let button = match current {
            PaneContent::Visualizer(source) => {
                let pane = &self.panes[source];
                let kind = pane.visualizer_name();
                if pane.channel_name().is_empty() || pane.channel_name() == kind {
                    pane_title_button(ui, &kind)
                } else {
                    pane_title_with_type(ui, pane.channel_name(), Some(&kind))
                }
            }
            PaneContent::Master => pane_title_button(ui, "Master"),
        };
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::new(("pane-content-picker", index)), button.rect));
        let mut choice = None;
        let menu = egui::Popup::menu(&button).id(picker_id);
        crate::dropdown::context_popup(ui, menu).show(|ui| {
            ui.set_min_width(190.0);
            for (position, source) in self.open_panes().into_iter().enumerate() {
                let content = PaneContent::Visualizer(source);
                if ui
                    .selectable_label(
                        current == content,
                        format!("{} · {}", position + 1, self.panes[source].display_name()),
                    )
                    .clicked()
                {
                    choice = Some(content);
                    ui.close();
                }
            }
            crate::dropdown::menu_separator(ui);
            if ui
                .selectable_label(current == PaneContent::Master, "Master")
                .clicked()
            {
                choice = Some(PaneContent::Master);
                ui.close();
            }
        });
        choice
    }

    pub(super) fn apply_pane_content(&mut self, index: usize, choice: PaneContent) {
        match choice {
            PaneContent::Master => self.inspect_mix(None),
            PaneContent::Visualizer(source) => {
                self.selected_pane = source;
                self.studio.inspecting_mix = false;
                self.inspecting_macro = None;
                self.inspecting_signal = false;
            }
        }
        if choice == PaneContent::Visualizer(index) {
            self.studio.pane_views.remove(&index);
        } else {
            self.studio.pane_views.insert(index, choice);
        }
    }

    pub(super) fn pane_context_menu(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        rect: Rect,
        frame: &AnalysisFrame,
        live: bool,
    ) {
        // Observe completed secondary clicks instead of adding an input overlay:
        // cameras retain right-drag, scroll, primary drag and double-click.
        let requested = ui.rect_contains_pointer(rect)
            && ui.input(|i| {
                i.pointer.button_clicked(egui::PointerButton::Secondary)
                    && i.pointer.interact_pos().is_some_and(|p| rect.contains(p))
            });
        if requested {
            self.selected_pane = index;
            self.pane_highlighted = true;
            self.studio.inspecting_mix = false;
            self.inspecting_signal = false;
            self.inspecting_macro = None;
        }
        let popup_id = ui.id().with(("pane-menu", self.panes[index].instance_id()));
        if !requested && !egui::Popup::is_id_open(ui.ctx(), popup_id) {
            return;
        }
        let mut action = None;
        crate::dropdown::context_popup(
            ui,
            egui::Popup::new(popup_id, ui.ctx().clone(), rect, ui.layer_id())
                .at_pointer_fixed()
                .open_memory(requested.then_some(egui::SetOpenCommand::Bool(true)))
                .kind(egui::PopupKind::Menu)
                .layout(Layout::top_down_justified(Align::LEFT)),
        )
        .show(|ui| {
            ui.set_min_width(190.0);
            let mut item = |ui: &mut egui::Ui, label: &str, enabled: bool, command: Action| {
                if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                    action = Some(command);
                    ui.close();
                }
            };
            item(ui, "Inspect", true, Action::Inspect);
            item(ui, "Rename channel…", true, Action::Rename);
            let visible = self.panes[index].layer.is_some_and(|layer| layer.visible);
            item(
                ui,
                if visible {
                    "Mute in Master"
                } else {
                    "Unmute in Master"
                },
                true,
                Action::Layer,
            );
            item(ui, "Copy pane", true, Action::Copy);
            item(
                ui,
                "Paste pane",
                self.pane_clipboard.is_some(),
                Action::Paste,
            );
            let can_add = self.open_panes().len() < MAX_PANES;
            item(ui, "Duplicate pane", can_add, Action::Duplicate);
            ui.add_enabled_ui(can_add && self.pane_clipboard.is_some(), |ui| {
                ui.menu_button("Paste as new pane", |ui| {
                    for (edge, label) in EDGES {
                        item(ui, label, true, Action::PasteNew(edge));
                    }
                });
            });
            crate::dropdown::menu_separator(ui);
            let frozen = self.panes[index].is_frozen();
            item(
                ui,
                if frozen { "Resume pane" } else { "Freeze pane" },
                live || frozen,
                Action::Freeze,
            );
            item(
                ui,
                if self.panel_fullscreen.is_some() {
                    "Exit fullscreen"
                } else {
                    "Fullscreen pane"
                },
                true,
                Action::Fullscreen,
            );
            ui.add_enabled_ui(
                self.open_panes().len() > 1 && self.panel_fullscreen.is_none(),
                |ui| {
                    ui.menu_button("Position", |ui| {
                        for (edge, label) in EDGES {
                            item(ui, label, true, Action::Position(edge));
                        }
                    });
                    ui.menu_button("Swap with", |ui| {
                        for other in self.open_panes().into_iter().filter(|id| *id != index) {
                            item(
                                ui,
                                &format!("{} · {}", other + 1, self.panes[other].display_name()),
                                true,
                                Action::Swap(other),
                            );
                        }
                    });
                    item(ui, "Balance pane sizes", true, Action::Balance);
                },
            );
            crate::dropdown::menu_separator(ui);
            item(ui, "Reset pane settings", true, Action::Reset);
            item(ui, "Close pane", true, Action::Close);
        });
        if let Some(action) = action {
            egui::Popup::close_all(ui.ctx());
            self.pane_action(index, action, frame);
        }
    }

    pub(super) fn copy_pane(&self, index: usize) -> Clipboard {
        let mut state = self.panes[index].snapshot();
        // MilkDrop exports its active preset text, including unsaved edits.
        let exported = self.panes[index].export_settings();
        if let Some(settings) = state.settings.iter_mut().find(|s| s.kind() == state.kind) {
            *settings = exported;
        }
        let bank = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
        Clipboard {
            macros: self.scene_macros.for_panes(std::slice::from_ref(&state)),
            state,
            signals: bank.bank.channels.clone(),
            inputs: bank.bank.audio_inputs.clone(),
        }
    }

    fn paste_pane(&mut self, target: usize, clipboard: &Clipboard, edge: Edge) {
        if edge != Edge::Center && self.open_panes().len() >= MAX_PANES {
            return;
        }
        let mut content = PresetContent::View {
            background: Default::default(),
            layout: Tile::Pane(0),
            panes: vec![clipboard.state.clone()],
            macros: Some(Box::new(clipboard.macros.clone())),
        };
        {
            let bank = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
            let mut definitions = clipboard.signals.clone();
            crate::project::bind_preset_inputs(
                &mut content,
                &mut definitions,
                &clipboard.inputs,
                &bank.bank,
            );
            crate::project::bind_preset_sources(&mut content, &definitions, &bank.bank);
        }
        let PresetContent::View {
            mut panes, macros, ..
        } = content
        else {
            unreachable!()
        };
        let mut state = panes.remove(0);
        let original_id = state.instance_id.clone();
        let id = if edge == Edge::Center {
            target
        } else {
            let Some(id) = self.available_slot(state.kind) else {
                return;
            };
            if !self
                .tiles
                .as_mut()
                .is_some_and(|tree| tree.insert(target, id, edge))
            {
                return;
            }
            self.studio.solo_clip = None;
            id
        };
        // Copies always have a distinct identity; replacement retains its destination
        // identity so Undo, MIDI targets, and other panes never alias the source.
        let destination_id = self.panes[id].instance_id().to_owned();
        self.scene_macros.remove_component(&destination_id);
        state.instance_id = destination_id.clone();
        if edge == Edge::Center {
            state.channel_name = self.panes[id].channel_name().to_owned();
        }
        state.layer = self.panes[id].layer;
        state.layer_image.clone_from(&self.panes[id].layer_image);
        state.featured = self.panes[id].featured;
        if let Some(macros) = &mut state.macros {
            for slot in macros.banks.iter_mut().flatten() {
                if let Some(target) = &mut slot.target
                    && target.pane == original_id
                {
                    target.pane = destination_id.clone();
                }
            }
        }
        for record in state.external.records.values_mut() {
            if let Some(slots) = record.bank.as_mut().and_then(|b| b.as_array_mut()) {
                for slot in slots {
                    if let Some(pane) = slot.pointer_mut("/target/pane")
                        && pane.as_str() == Some(&original_id)
                    {
                        *pane = serde_json::json!(destination_id);
                    }
                }
            }
        }
        let mut replacement = ModulePane::new(state.kind);
        replacement.restore(&state);
        self.panes[id] = replacement;
        if edge != Edge::Center
            && (self.studio.session.mixer_visible()
                || self.panes.iter().any(|pane| pane.layer.is_some()))
        {
            self.ensure_mix_layers();
            self.panes[id].layer.as_mut().unwrap().visible = true;
        }
        let mut skipped = 0;
        if let Some(macros) = macros {
            let mut macros = macros;
            let mappings = std::mem::take(&mut macros.midi);
            self.scene_macros
                .paste_instruments(*macros, &destination_id);
            for mut mapping in mappings
                .into_iter()
                .filter(|m| m.target.pane == original_id)
            {
                if self.scene_macros.midi.len() < 256 {
                    mapping.target.pane = destination_id.clone();
                    self.scene_macros.midi.push(mapping);
                } else {
                    skipped += 1;
                }
            }
        }
        if skipped > 0 {
            self.storage.notice = Some(format!(
                "Pane pasted. {skipped} modulation/MIDI assignments could not be copied because the scene has no free mapping slots."
            ));
        }
        self.panel_fullscreen = None;
        self.selected_pane = id;
        self.pane_highlighted = true;
        self.inspecting_signal = false;
        self.inspecting_macro = None;
    }

    pub(super) fn pane_action(&mut self, index: usize, action: Action, frame: &AnalysisFrame) {
        match action {
            Action::Rename => {
                self.begin_channel_rename(index);
                return;
            }
            Action::Inspect => {
                self.inspect_panel(index);
                return;
            }
            Action::Copy => {
                self.settings_clipboard = Some(self.panes[index].export_settings());
                self.pane_clipboard = Some(self.copy_pane(index));
                return;
            }
            Action::Freeze => {
                self.panes[index].toggle_freeze(frame, Instant::now());
                return;
            }
            Action::Fullscreen => {
                self.toggle_panel_fullscreen(index, Instant::now());
                return;
            }
            _ => {}
        }
        self.begin_edit(true);
        match action {
            Action::Paste | Action::PasteNew(_) => {
                if let Some(clipboard) = self.pane_clipboard.clone() {
                    self.paste_pane(
                        index,
                        &clipboard,
                        if let Action::PasteNew(edge) = action {
                            edge
                        } else {
                            Edge::Center
                        },
                    );
                }
            }
            Action::Duplicate => {
                let clipboard = self.copy_pane(index);
                self.paste_pane(index, &clipboard, Edge::Right);
            }
            Action::Layer => {
                let absent = self.panes[index].layer.is_none();
                self.ensure_mix_layers();
                if absent {
                    self.panes[index].layer.as_mut().unwrap().visible = true;
                } else {
                    self.toggle_layer(index);
                }
            }
            Action::Close => self.close_pane(index),
            Action::Reset => self.panes[index].reset_settings(),
            Action::Position(edge) => {
                if let Some(tree) = self.tiles.take() {
                    self.tiles = if let Some(remaining) = tree.clone().remove(index) {
                        let (axis, first) = match edge {
                            Edge::Left => (Axis::Horizontal, true),
                            Edge::Right => (Axis::Horizontal, false),
                            Edge::Top => (Axis::Vertical, true),
                            _ => (Axis::Vertical, false),
                        };
                        Some(if first {
                            Tile::split(axis, 0.5, Tile::Pane(index), remaining)
                        } else {
                            Tile::split(axis, 0.5, remaining, Tile::Pane(index))
                        })
                    } else {
                        Some(tree)
                    };
                }
            }
            Action::Swap(other) => {
                if let Some(tree) = &mut self.tiles {
                    tree.move_pane(index, other, Edge::Center);
                }
            }
            Action::Balance => {
                if let Some(tree) = &mut self.tiles {
                    equalize_splits(tree);
                }
            }
            _ => {}
        }
        self.finish_edit();
    }
}
const EDGES: [(Edge, &str); 4] = [
    (Edge::Left, "Left"),
    (Edge::Right, "Right"),
    (Edge::Top, "Above"),
    (Edge::Bottom, "Below"),
];

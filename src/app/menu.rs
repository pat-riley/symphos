//! Menu commands reuse the same scene, dock, inspector and component operations
//! as the workspace. Availability is also checked at dispatch, so stale native
//! menu state cannot act on a deleted selection or a newly opened modal.
use super::*;
use crate::project_menu::{Action, ItemState};

impl SymphosApp {
    pub(super) fn workspace_menu_blocked(&self, ctx: &egui::Context) -> bool {
        self.settings_window.open
            || self.studio.rename_channel.is_some()
            || crate::color_picker::is_open(ctx)
            || self.project_dialog.open
            || self.project_dialog.pending.is_some()
            || self.project_browser.open
            || self.show_shortcuts
            || self.show_issues
            || self.show_inspector
            || self.manager.modal_open()
            || self.scene_browser.dialog_open()
            || self.scene_library.busy()
            || ctx.memory(|m| m.top_modal_layer().is_some())
    }
    pub(super) fn menu_item_state(&self, ctx: &egui::Context, action: Action) -> ItemState {
        use Action::*;
        let editing = crate::shortcuts::editing_text(ctx);
        let blocked = self.workspace_menu_blocked(ctx);
        let recent_available = match action {
            OpenRecent(index) => self
                .project_browser
                .recent_menu()
                .get(index)
                .is_some_and(|project| project.available),
            RecoverRecent(index) => self
                .project_browser
                .recent_menu()
                .get(index)
                .is_some_and(|project| project.recoverable),
            ClearRecent => !self.project_browser.recent_menu().is_empty(),
            NoRecent | NoRecovery => false,
            _ => true,
        };
        if !recent_available {
            return ItemState::enabled(false);
        }
        if matches!(
            action,
            Projects
                | New
                | NewFromTemplate
                | Open
                | OpenRecent(_)
                | RecoverRecent(_)
                | ClearRecent
        ) {
            let available = if self.project_browser.open {
                self.project_dialog.pending.is_none()
                    && !self.project_dialog.open
                    && !self.settings_window.open
                    && ctx.memory(|m| m.top_modal_layer().is_none())
            } else {
                !blocked
            };
            return ItemState::enabled(available && !editing);
        }
        if matches!(action, Undo | Redo) {
            return ItemState::enabled(
                editing
                    || (!blocked
                        && if action == Undo {
                            self.history.can_undo()
                        } else {
                            self.history.can_redo()
                        }),
            );
        }
        if matches!(action, Cut | Copy | Paste | SelectAll) {
            if self.focused_row(ctx).is_some() {
                return ItemState::enabled(
                    !blocked
                        && match action {
                            Cut | Copy | SelectAll => true,
                            Paste => self.scene_library.row_clipboard.is_some(),
                            _ => false,
                        },
                );
            }
            return ItemState::enabled(
                editing
                    || (!blocked
                        && (self.focused_clip(ctx).is_some()
                            || (matches!(action, Paste | SelectAll)
                                && self.focused_slot(ctx).is_some()))
                        && match action {
                            Copy | SelectAll => true,
                            Cut => self.focused_clip(ctx).is_some(),
                            Paste => self
                                .scenes
                                .launcher
                                .as_ref()
                                .is_some_and(|g| self.scene_library.can_paste(g)),
                            _ => false,
                        }),
            );
        }
        // Settings categories can be switched from the app menu while Settings
        // is already open, but must not replace an unrelated confirmation.
        if matches!(
            action,
            Settings
                | DisplaySettings
                | ThemeSettings
                | AudioSettings
                | MidiSettings
                | ControllerSettings
                | AnalysisSettings
                | About
        ) {
            return ItemState::enabled(!blocked || self.settings_window.open);
        }
        let ids = self.open_panes();
        let selected = ids.contains(&self.selected_pane);
        let pane = &self.panes[self.selected_pane];
        let panel_fullscreen = self.panel_fullscreen.is_some();
        let signal_panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
        let signals_open = signal_panel.show_signals && !panel_fullscreen;
        let mut checked = false;
        let available = match action {
            Output => {
                checked = self.output.is_open();
                selected || checked
            }
            OutputSettings => true,
            Recording => {
                checked = self.recording.open && !panel_fullscreen;
                true
            }
            ToggleRecording => {
                checked = self.recording.active();
                checked
                    || (!self.recording.busy() && !ids.is_empty() && self.recording.valid_canvas())
            }
            CopySettings | ResetComponent => selected,
            CloseComponent => selected && !self.pane_hidden(self.selected_pane),
            PasteSettings => {
                selected
                    && self
                        .settings_clipboard
                        .as_ref()
                        .is_some_and(|s| s.kind() == pane.kind)
            }
            Add(_) => ids.len() < MAX_PANES && !panel_fullscreen,
            Signal(_) => {
                signal_panel.bank.channels.len() < crate::signals::MAX_SIGNALS && !panel_fullscreen
            }
            NewScene | DuplicateScene if self.focused_row(ctx).is_some() => self
                .scenes
                .launcher
                .as_ref()
                .is_some_and(|g| g.display_rows() < crate::scenes::launcher::ROWS),
            NewScene => self.scenes.scenes.len() < crate::scenes::MAX_SCENES,
            DuplicateScene if self.focused_slot(ctx).is_some() => self.focused_clip(ctx).is_some(),
            DuplicateScene => self.scenes.scenes.len() < crate::scenes::MAX_SCENES,
            RenameScene if self.studio.scenes => self.launcher_rename_action().is_some(),
            RenameScene => self.scenes.current().is_some(),
            DeleteScene if self.focused_row(ctx).is_some() => true,
            DeleteScene => {
                if self.focused_slot(ctx).is_some() {
                    self.focused_clip(ctx).is_some()
                } else {
                    self.scenes.scenes.len() > 1
                }
            }
            PreviousScene | NextScene => self.scenes.scenes.len() > 1,
            Components => {
                checked = self.manager.library_open && !panel_fullscreen;
                !panel_fullscreen
            }
            Inspector => {
                checked = self.sidebar_open && !panel_fullscreen;
                !panel_fullscreen
                    && (selected
                        || signals_open
                        || self.inspecting_macro.is_some()
                        || self.scene_inspected())
            }
            MidiMap => {
                checked = self.studio.remote.active;
                true
            }
            Macros => {
                checked = if panel_fullscreen {
                    self.fullscreen_macros
                } else {
                    self.scene_macros.open && !self.studio.mixer && !signals_open
                };
                true
            }
            Layouts => !panel_fullscreen,
            SceneLauncher => {
                checked = self.studio.scenes;
                !panel_fullscreen
            }
            Signals => {
                checked = signals_open;
                !panel_fullscreen
            }
            Info => {
                checked = self.help_open && !panel_fullscreen;
                !panel_fullscreen
            }
            PanelFullscreen => {
                checked = panel_fullscreen || self.studio.master_view;
                selected || self.studio.master_pane.is_some() || self.studio.master_view
            }
            Fullscreen => {
                checked = self.fullscreen;
                true
            }
            PanelGaps => {
                checked = self.appearance.show_panel_gaps;
                !panel_fullscreen
            }
            PaneHeadersOnHover => {
                checked = self.appearance.pane_headers_on_hover;
                !panel_fullscreen
            }
            Balance => ids.len() > 1 && !panel_fullscreen,
            ZoomIn => ctx.zoom_factor() < 2.0,
            ZoomOut => ctx.zoom_factor() > 0.6,
            ActualSize => (ctx.zoom_factor() - 1.0).abs() > 0.001,
            Pause | PauseAll => {
                checked = if action == Pause {
                    selected && pane.is_frozen()
                } else {
                    !ids.is_empty() && ids.iter().all(|id| self.panes[*id].is_frozen())
                };
                let frame = self.engine.analysis().snapshot.load();
                let live = matches!(self.status, AudioStatus::Streaming)
                    && self.selected_node.is_some()
                    && frame.sequence > 0
                    && self.engine.analysis().is_current(&frame);
                selected
                    && (live
                        || if action == Pause {
                            pane.is_frozen() || pane.is_media()
                        } else {
                            ids.iter()
                                .any(|id| self.panes[*id].is_frozen() || self.panes[*id].is_media())
                        })
            }
            FftDiagnostics => {
                checked = self.show_inspector;
                true
            }
            _ => true,
        };
        // Bare-letter shortcuts must keep working as text inside editable fields.
        // Explicit menu commands also avoid mutating a component mid-entry.
        ItemState {
            enabled: available && !blocked && !editing,
            checked,
        }
    }

    pub(super) fn toggle_scenes(&mut self) {
        self.recording.open = false;
        self.studio.mixer = false;
        self.studio.inspecting_scene = false;
        self.studio.scenes = !self.studio.scenes;
        if self.studio.scenes {
            self.panel_fullscreen = None;
            self.scene_macros.open = false;
            self.signal_ui
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .show_signals = false;
            self.inspecting_signal = false;
        }
    }
    pub(super) fn toggle_export(&mut self) {
        self.studio.scenes = false;
        self.studio.mixer = false;
        self.recording.open = !self.recording.open;
        if self.recording.open {
            self.panel_fullscreen = None;
            self.scene_macros.open = false;
            self.signal_ui
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .show_signals = false;
            self.inspecting_signal = false;
        }
    }
    pub(super) fn toggle_macros(&mut self) {
        self.studio.inspecting_mix = false;
        let switching_docks = self.studio.scenes || self.studio.mixer || self.recording.open;
        self.studio.scenes = false;
        self.studio.mixer = false;
        self.recording.open = false;
        if self.panel_fullscreen.is_some() {
            self.fullscreen_macros = !self.fullscreen_macros;
            if self.fullscreen_macros {
                self.scene_macros.open = true;
            }
        } else {
            let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
            if panel.show_signals || switching_docks {
                panel.show_signals = false;
                self.scene_macros.open = true;
            } else {
                self.scene_macros.open = !self.scene_macros.open;
            }
            self.inspecting_signal = false;
        }
    }
    pub(super) fn toggle_signals(&mut self) {
        self.studio.inspecting_mix = false;
        self.studio.scenes = false;
        self.studio.mixer = false;
        self.recording.open = false;
        let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
        panel.show_signals = !panel.show_signals;
        if panel.show_signals {
            self.scene_macros.open = false;
            self.inspecting_signal = self.tiles.is_none();
            self.inspecting_macro = None;
        } else {
            self.inspecting_signal = false;
        }
    }
    pub(super) fn menu_action(&mut self, ctx: &egui::Context, action: Action) {
        if !self.menu_item_state(ctx, action).enabled {
            return;
        }
        use Action::*;
        if action == RenameScene && self.studio.scenes {
            if let Some(rename) = self.launcher_rename_action() {
                self.scene_action(rename);
            }
            return;
        }
        if let Some(row) = self.focused_row(ctx) {
            use crate::scenes::{Action as Scene, RowCommand as Row};
            let edit = match action {
                DuplicateScene => Some(Scene::EditRow(row, Row::Duplicate)),
                NewScene => Some(Scene::EditRow(row, Row::Insert)),
                SelectAll => Some(Scene::EditRow(row, Row::SelectAll)),
                Copy => Some(Scene::EditRow(row, Row::Copy)),
                Cut => Some(Scene::EditRow(row, Row::Cut)),
                Paste => Some(Scene::EditRow(row, Row::Paste)),
                DeleteScene => Some(Scene::DeleteRow(row)),
                Pause => Some(Scene::Row(row)),
                _ => None,
            };
            if let Some(edit) = edit {
                self.scene_action(edit);
                return;
            }
        }
        if action == SelectAll && self.focused_slot(ctx).is_some() {
            if let Some(grid) = &self.scenes.launcher {
                self.scene_library.clips.all(grid);
            }
            return;
        }
        if let Some(slot) = self.focused_slot(ctx) {
            let focused = self.scenes.launcher.as_ref().and_then(|g| g.at_slot(slot));
            if action == Pause {
                if let Some(scene) = focused {
                    self.scene_action(crate::scenes::Action::Launch(scene.id));
                }
                return;
            }
            if action == Paste && focused.is_none() {
                self.scene_action(crate::scenes::Action::PasteAt(slot));
                return;
            }
        }
        if let Some(id) = self.focused_clip(ctx) {
            use crate::scenes::ClipCommand as Cmd;
            let command = match action {
                Cut => Some(Cmd::Cut),
                Copy => Some(Cmd::Copy),
                Paste => Some(Cmd::Paste),
                DuplicateScene => Some(Cmd::Duplicate),
                DeleteScene => Some(Cmd::Delete),
                _ => None,
            };
            if let Some(command) = command {
                self.scene_action(crate::scenes::Action::Clip(id, command));
                return;
            }
        }
        let category = match action {
            DisplaySettings => Some(settings::Category::Display),
            ThemeSettings => Some(settings::Category::Theme),
            AudioSettings => Some(settings::Category::Audio),
            MidiSettings => Some(settings::Category::Midi),
            ControllerSettings => Some(settings::Category::Controller),
            AnalysisSettings => Some(settings::Category::Analysis),
            About => Some(settings::Category::Help),
            _ => None,
        };
        if let Some(category) = category {
            self.settings_window.category = category;
            self.settings_window.open = true;
            return;
        }
        match action {
            Undo | Redo if crate::shortcuts::editing_text(ctx) => {
                ctx.input_mut(|i| action.append_text_events(&mut i.events));
            }
            Undo => self.undo_edit(false),
            Redo => self.undo_edit(true),
            Performance => self.performance.open = true,
            Recording => {
                self.studio.scenes = false;
                self.studio.mixer = false;
                self.recording.open = false;
                self.toggle_export();
            }
            ToggleRecording => {
                let rate = self.engine.analysis().snapshot.load().sample_rate;
                self.recording.toggle_capture(rate);
            }
            OutputSettings => self.inspect_mix(None),
            Output => self.output.toggle(&self.panes[self.selected_pane]),
            DesignSystem => {
                #[cfg(feature = "development")]
                {
                    if self.development.is_some() {
                        self.design_system.open = true;
                    }
                }
            }
            Projects => {
                self.open_project_browser(false);
            }
            NewFromTemplate => self.open_project_browser(true),
            OpenRecent(index) | RecoverRecent(index) => {
                if let Some(path) = self.project_browser.recent_path(index) {
                    let replacement = if matches!(action, RecoverRecent(_)) {
                        crate::project::Replacement::Previous(path)
                    } else {
                        crate::project::Replacement::Open(path)
                    };
                    self.request_project_replacement(ctx, replacement);
                }
            }
            ClearRecent => self.project_browser.clear_recent(&self.storage.dir),
            NoRecent | NoRecovery => {}
            New | Open | Save | SaveAs | Settings => self.project_action(ctx, action),
            Cut => ctx.send_viewport_cmd(egui::ViewportCommand::RequestCut),
            Copy => ctx.send_viewport_cmd(egui::ViewportCommand::RequestCopy),
            Paste => ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste),
            SelectAll => {
                ctx.input_mut(|i| action.append_text_events(&mut i.events));
            }
            CopySettings => {
                self.settings_clipboard = Some(self.panes[self.selected_pane].export_settings())
            }
            PasteSettings => self.paste_module_settings(),
            ResetComponent => self.panes[self.selected_pane].reset_settings(),
            CloseComponent => self.close_pane(self.selected_pane),
            Components => self.manager.toggle_library(ctx),
            Inspector => {
                let compact = self.manager.library_open && ctx.content_rect().width() < 856.;
                if compact {
                    self.manager.library_open = false;
                }
                self.sidebar_open = compact || !self.sidebar_open;
            }
            SceneLauncher => self.toggle_scenes(),
            Layouts => self.manager.open_presets(Scope::Layout),
            MidiMap => self.toggle_midi_map(ctx),
            Macros => self.toggle_macros(),
            Signals => self.toggle_signals(),
            Info => self.help_open = !self.help_open,
            PanelFullscreen => self.toggle_focused_panel_fullscreen(ctx, Instant::now()),
            Fullscreen => self.toggle_fullscreen(ctx),
            PanelGaps => self.appearance.show_panel_gaps = !self.appearance.show_panel_gaps,
            PaneHeadersOnHover => {
                self.appearance.pane_headers_on_hover = !self.appearance.pane_headers_on_hover;
            }
            Balance => {
                if let Some(tree) = &mut self.tiles {
                    equalize_splits(tree);
                }
            }
            ZoomIn | ZoomOut | ActualSize => {
                let zoom = match action {
                    ZoomIn => (ctx.zoom_factor() + 0.1).min(2.0),
                    ZoomOut => (ctx.zoom_factor() - 0.1).max(0.6),
                    _ => 1.0,
                };
                self.pending_zoom = None;
                self.appearance.ui_scale = Some(zoom);
                self.apply_appearance(ctx);
            }
            Pause | PauseAll => {
                let frame = self.engine.analysis().snapshot.load_full();
                let now = Instant::now();
                if action == Pause {
                    self.panes[self.selected_pane].toggle_freeze(&frame, now);
                } else {
                    let ids = self.open_panes();
                    let pause = ids.iter().any(|id| !self.panes[*id].is_frozen());
                    for id in ids {
                        if self.panes[id].is_frozen() != pause {
                            self.panes[id].toggle_freeze(&frame, now);
                        }
                    }
                }
            }
            ClearHistory => self.reset_capture(),
            ResetMeters => self.global_bar.reset_meter_hold(),
            NewScene => self.scene_action(crate::scenes::Action::New),
            DuplicateScene => self.scene_action(crate::scenes::Action::Duplicate),
            RenameScene => self.scene_browser.rename_current(&self.scenes),
            DeleteScene => {
                self.scene_action(crate::scenes::Action::Delete(self.scenes.active_scene))
            }
            PreviousScene | NextScene => self.scene_action(crate::scenes::Action::Switch(
                self.scenes
                    .cycle(if action == PreviousScene { -1 } else { 1 }),
            )),
            Presets => self.scene_action(crate::scenes::Action::Library),
            Add(kind) => self.add_component(kind, self.selected_pane, Edge::Right),
            Signal(method) => {
                let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(id) = panel.bank.add_source(match method {
                    crate::signals::Method::Lfo => crate::signals::Input::Lfo,
                    crate::signals::Method::Midi => crate::signals::Input::Midi,
                    _ => crate::signals::Input::System,
                }) {
                    panel.bank.sync_slots();
                    panel.selected = Some(id);
                    self.studio.scenes = false;
                    self.studio.mixer = false;
                    self.recording.open = false;
                    panel.show_signals = true;
                    panel.inspect_requested = true;
                    self.scene_macros.open = false;
                    self.inspecting_macro = None;
                    self.inspecting_signal = true;
                    self.sidebar_open = true;
                }
            }
            Shortcuts => self.show_shortcuts = true,
            Issues => self.show_issues = true,
            FftDiagnostics => self.show_inspector = true,
            _ => {}
        }
        ctx.request_repaint();
    }
}

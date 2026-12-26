//! Project-local performance clips. Editor selection and the clipboard never enter a project.
use super::*;
use crate::scenes::{
    Action, ClipCommand as Cmd, RowCommand,
    launcher::{COLS, Launcher, ROWS, cell, col, default_name, row},
    library::{CapturePurpose, Selection},
};

impl SymphosApp {
    pub(super) fn scene_fade(&self) -> f32 {
        self.scenes
            .current()
            .and_then(|s| s.fade_seconds)
            .unwrap_or(self.output.fade_seconds)
    }
    pub(super) fn reset_clip_editor(&mut self) {
        self.studio.transport.cancel();
        self.studio.inspecting_scene = false;
        self.scene_library.cancel_name_edit();
        self.scene_library.clipboard.clear();
        self.scene_library.row_clipboard = None;
        self.scene_library.clips = Default::default();
        self.scene_library.focus = None;
        self.scene_library.track_focus = None;
        self.scene_library.clear_rows();
        self.scene_library.reveal = None;
        self.scene_library.images.clear();
        self.scene_library.visible.clear();
        self.scene_library.hovered = None;
        self.studio.clips = Default::default();
    }
    pub(super) fn scene_inspected(&self) -> bool {
        self.studio.scenes && self.studio.inspecting_scene
    }
    pub(super) fn inspect_scene(&mut self) {
        // A launch changes what the inspector shows, never the drawer's visibility.
        self.inspecting_macro = None;
        self.inspecting_signal = false;
        self.studio.inspecting_mix = false;
        self.studio.inspecting_scene = true;
    }
    pub(super) fn scene_drop(&mut self, ui: &egui::Ui, canvas: Rect) -> bool {
        let Some(payload) = egui::DragAndDrop::payload::<Selection>(ui.ctx()) else {
            return false;
        };
        let Selection::Scene(id) = *payload else {
            return false;
        };
        if !self.studio.scenes
            || !ui.input(|i| i.pointer.interact_pos().is_some_and(|p| canvas.contains(p)))
        {
            return false;
        }
        if ui.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(ui.ctx());
            self.pending_scene = Some(Action::Launch(id));
            return false;
        }
        true
    }
    /// Keep a legacy split in the document, but play only the clip's instrument.
    pub(super) fn show_clip(&mut self) {
        self.studio.master_view = false;
        self.studio.master_pane = None;
        self.studio.pane_views.clear();
        self.panel_fullscreen = None;
        self.studio.solo_clip = None;
        if matches!(self.tiles, Some(Tile::Split { .. }))
            && let Some(scene) = self.scenes.current()
        {
            let index = scene.clip_index();
            self.studio.solo_clip = Some(index);
            self.selected_pane = index;
        }
    }

    pub(super) fn ensure_launcher(&mut self) {
        if self.scenes.launcher.is_none() {
            let state = self.capture_scene();
            self.scenes.launcher = Some(Launcher::from_book(&self.scenes, &state));
            return;
        }
        // Also pick up instruments added directly on the canvas after opening Scenes.
        let mut snapshot = None;
        for i in self.open_panes() {
            let pane = &self.panes[i];
            let grid = self.scenes.launcher.as_ref().unwrap();
            if grid.column(pane.instance_id()).is_some() || grid.tracks.len() == COLS {
                continue;
            }
            let state = snapshot.get_or_insert_with(|| self.capture_scene());
            let grid = self.scenes.launcher.as_mut().unwrap();
            if let Some(c) = grid.link(pane.instance_id()) {
                let clip = Launcher::capture(state, i, default_name(0));
                grid.tracks[c].playing = grid.put(cell(c, 0), clip);
            }
        }
    }

    pub(super) fn sync_playing_clips(&mut self) {
        if let Some(grid) = &mut self.scenes.launcher {
            grid.sync_playing(&self.panes, &self.scene_macros, |id| {
                self.studio.clips.previews.remove(&id);
                self.scene_library.invalidate(Selection::Scene(id));
            });
        }
    }

    pub(super) fn track_blank(&self, source: usize) -> bool {
        self.scenes.launcher.as_ref().is_some_and(|grid| {
            grid.tracks
                .iter()
                .any(|track| track.blank && track.pane == self.panes[source].instance_id())
        })
    }

    pub(super) fn move_launcher_track(&mut self, from: usize, boundary: usize) {
        let Some(grid) = &self.scenes.launcher else {
            return;
        };
        let mut order: Vec<_> = (0..grid.tracks.len()).collect();
        if from >= order.len() || boundary > order.len() || (from..=from + 1).contains(&boundary) {
            return;
        }
        order.remove(from);
        order.insert(boundary - usize::from(from < boundary), from);
        self.begin_edit(true);
        self.ensure_mix_layers();
        let stack: Vec<_> = order.iter().filter_map(|&c| self.track_pane(c)).collect();
        self.apply_track_order(&order);
        self.order_layers(&stack);
        self.finish_edit();
    }

    /// Both docks order instruments by identity. The canvas tree and pane
    /// indices stay fixed so routing and controller bindings follow the track.
    fn apply_track_order(&mut self, order: &[usize]) {
        let Some(grid) = self.scenes.launcher.as_mut() else {
            return;
        };
        let destination = grid.order_tracks(order);
        self.scene_library.remap_columns(&destination);
    }

    pub(super) fn apply_mixer_order(&mut self, stack: &[usize]) {
        if self.scenes.launcher.is_none() {
            self.order_layers(stack);
            return;
        }
        self.ensure_launcher();
        let grid = self.scenes.launcher.as_ref().unwrap();
        let mut linked = stack
            .iter()
            .filter_map(|&i| grid.column(self.panes[i].instance_id()));
        // Legacy columns without a live pane keep their position.
        let order: Vec<_> = (0..grid.tracks.len())
            .map(|c| {
                if self.track_pane(c).is_some() {
                    linked.next().unwrap_or(c)
                } else {
                    c
                }
            })
            .collect();
        if !order.iter().copied().eq(0..order.len()) {
            self.apply_track_order(&order);
        }
        self.order_layers(stack);
    }

    pub(super) fn track_pane(&self, column: usize) -> Option<usize> {
        let track = self.scenes.launcher.as_ref()?.tracks.get(column)?;
        self.open_panes()
            .into_iter()
            .find(|&i| self.panes[i].instance_id() == track.pane)
    }

    pub(super) fn clip_track_color(
        &self,
        track: &crate::scenes::launcher::Track,
        pane: Option<usize>,
    ) -> egui::Color32 {
        match track.color {
            Some([r, g, b]) => egui::Color32::from_rgb(r, g, b),
            None => pane.map_or(self.theme.muted, |i| self.mixer_color(Some(i))),
        }
    }

    fn clip_rect(&self, index: usize) -> Option<Rect> {
        self.canvas_layout()?
            .geometry_with_gaps(self.scene_library.canvas?, self.appearance.show_panel_gaps)
            .0
            .into_iter()
            .find(|(i, _)| *i == index)
            .map(|(_, r)| r)
    }

    pub(super) fn capture_clip(&mut self, slot: Option<usize>, position: usize) {
        self.ensure_launcher();
        let source = if let Some(index) = slot {
            let pane_menu::PaneContent::Visualizer(source) = self.pane_content(index) else {
                return;
            };
            source
        } else {
            let Some(i) = self.track_pane(col(position)) else {
                return;
            };
            i
        };
        if !self.open_panes().contains(&source) {
            return;
        }
        let pane = &self.panes[source];
        let name = default_name(position);
        let Some(column) = self
            .scenes
            .launcher
            .as_mut()
            .unwrap()
            .link(pane.instance_id())
        else {
            return;
        };
        let rect = self.clip_rect(slot.unwrap_or(source));
        let mut clip = Launcher::capture(&self.capture_scene(), source, name);
        let snapshot = self.copy_pane(source);
        clip.state.panes[0] = snapshot.state;
        clip.state.macros = Some(snapshot.macros);
        self.save_clip(cell(column, row(position)), clip, rect, true);
    }

    /// Prepare a preset before changing any live pane or clearing a track.
    pub(super) fn instrument_clip(
        &mut self,
        kind: ModuleKind,
        preset: Option<workspace::Preset>,
        position: usize,
    ) {
        self.ensure_launcher();
        if !crate::visualizer_catalog::season::creatable(kind) {
            return;
        }
        let mut pane = ModulePane::new_with_palette(kind, self.appearance.default_palette);
        let mut macros = crate::macros::scene::SceneMacros::default();
        macros.add_starters(std::slice::from_ref(&pane), 0);
        let name = if let Some(preset) = preset {
            let PresetContent::Component(settings) = preset.content else {
                return;
            };
            if !pane.paste_settings(&settings) {
                return;
            }
            if let Some(bank) = preset.performance {
                bank.apply(&mut macros, &pane);
            }
            preset.name
        } else {
            default_name(position)
        };
        let mut snapshot = pane.snapshot();
        if let Some(settings) = snapshot.settings.iter_mut().find(|s| s.kind() == kind) {
            *settings = pane.export_settings();
        }
        let state = crate::project::SceneState {
            background: self.background,
            panes: vec![snapshot],
            layout: Some(Tile::Pane(0)),
            selected_pane: 0,
            macros: Some(macros),
            signals: self
                .signal_ui
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .bank
                .clone(),
            analysis: self
                .engine
                .analysis()
                .settings
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
        };
        let clip = Launcher::capture(&state, 0, name);
        let column = col(position);
        let grid = self.scenes.launcher.as_ref().unwrap();
        let existing = grid.tracks.get(column).is_some();
        let replace = existing
            && (grid.kind(column).is_some_and(|k| k != kind)
                || self
                    .track_pane(column)
                    .is_some_and(|i| self.panes[i].kind != kind));
        let start =
            !existing || replace || grid.at_slot(position).is_some_and(|s| grid.playing(s.id));
        if !existing {
            if self.open_panes().len() >= MAX_PANES || column != grid.tracks.len() {
                self.storage.notice =
                    Some("All panes are in use. Replace or delete a track.".into());
                return;
            }
            let before = self.open_panes().len();
            self.add_component(kind, self.selected_pane, Edge::Right);
            if self.open_panes().len() <= before {
                return;
            }
            self.ensure_mix_layers();
            let pane = self.panes[self.selected_pane].instance_id();
            self.scenes.launcher.as_mut().unwrap().link(pane);
        }
        if replace {
            self.clear_track_clips(column);
        }
        self.save_clip(position, clip, None, false);
        if start {
            self.launch_slot(position, true, Instant::now());
        }
    }

    pub(super) fn focus_launcher_row(&mut self, row: usize) {
        self.scene_library.reveal_row = Some(row);
        self.scene_library.focus = None;
        self.scene_library.track_focus = None;
        self.scene_library.clips = Default::default();
        self.scene_library.reveal = None;
        self.inspect_scene();
    }

    pub(super) fn edit_launcher_row(&mut self, row: usize, command: RowCommand) {
        use RowCommand::*;
        let Some(grid) = &self.scenes.launcher else {
            return;
        };
        let count = grid.display_rows();
        let rows = self.scene_library.row_selection.targets(row);
        let last = *rows.last().unwrap();
        if last >= count {
            return;
        }
        let index = rows.binary_search(&row).unwrap();
        match command {
            SelectAll => {
                self.scene_library
                    .row_selection
                    .set((0..count).collect(), row);
                return;
            }
            Copy | Cut => {
                self.scene_library.clipboard.clear();
                self.scene_library.row_clipboard =
                    Some(rows.iter().map(|&r| grid.copy_row(r)).collect());
                if command == Cut {
                    self.delete_launcher_row(row);
                }
                return;
            }
            MoveUp if rows[0] == 0 => return,
            MoveDown if last + 1 >= count => return,
            Drop { boundary, .. } if boundary > count => return,
            Paste if self.scene_library.row_clipboard.is_none() => return,
            _ => {}
        }
        self.begin_edit(true);
        let grid = self.scenes.launcher.as_mut().unwrap();
        let (selection, focus) = match command {
            MoveUp | MoveDown => {
                let step = if command == MoveUp { -1 } else { 1 };
                // Start at the leading edge so adjacent rows never swap with each other.
                for i in 0..rows.len() {
                    let r = rows[if step < 0 { i } else { rows.len() - 1 - i }];
                    grid.swap_rows(r, r.saturating_add_signed(step));
                }
                (
                    rows.into_iter()
                        .map(|r| r.saturating_add_signed(step))
                        .collect(),
                    row.saturating_add_signed(step),
                )
            }
            Drop {
                boundary,
                copy: false,
            } => {
                let start = grid.move_rows(&rows, boundary);
                ((start..start + rows.len()).collect(), start + index)
            }
            _ => {
                let start = match command {
                    Drop { boundary, .. } => boundary,
                    _ => last + 1,
                };
                let copies = match command {
                    Duplicate | Drop { .. } => rows.iter().map(|&r| grid.copy_row(r)).collect(),
                    Insert => vec![Default::default()],
                    Capture => vec![grid.capture_playing()],
                    Paste => self.scene_library.row_clipboard.clone().unwrap(),
                    _ => unreachable!(),
                };
                let n = copies.len();
                if let Err(message) = grid.insert_rows(start, copies) {
                    self.storage.notice = Some(message);
                    self.finish_edit();
                    return;
                }
                let focus = if matches!(command, Duplicate | Drop { .. }) {
                    start + index
                } else {
                    start
                };
                if matches!(command, Duplicate | Capture) {
                    self.launch_clips(None, focus);
                }
                ((start..start + n).collect(), focus)
            }
        };
        self.scene_library.row_selection.set(selection, focus);
        self.focus_launcher_row(focus);
        self.finish_edit();
    }

    pub(super) fn delete_launcher_row(&mut self, row: usize) {
        let rows = self.scene_library.row_selection.targets(row);
        if self
            .scenes
            .launcher
            .as_ref()
            .is_none_or(|grid| *rows.last().unwrap() >= grid.display_rows())
        {
            return;
        }
        self.begin_edit(true);
        let grid = self.scenes.launcher.as_mut().unwrap();
        for clip in rows.iter().rev().flat_map(|&r| grid.delete_row(r)) {
            crate::media::preserve_scene(&mut self.scenes.media, &clip.state);
            self.scene_library.invalidate(Selection::Scene(clip.id));
            if self.scene_library.capture.as_ref().is_some_and(|c| {
                c.scene == clip.id && matches!(c.purpose, CapturePurpose::Thumbnail)
            }) {
                self.scene_library.capture = None;
            }
        }
        self.studio.clips.invalidate = true;
        let target = rows[0].min(grid.display_rows() - 1);
        self.scene_library.row_selection.set(vec![target], target);
        self.focus_launcher_row(target);
        self.finish_edit();
    }

    pub(super) fn clear_track_clips(&mut self, column: usize) {
        let grid = self.scenes.launcher.as_mut().unwrap();
        for r in 0..ROWS {
            if let Some(clip) = grid.at_slot(cell(column, r)) {
                crate::media::preserve_scene(&mut self.scenes.media, &clip.state);
            }
        }
        grid.clear(column);
        self.studio.clips.invalidate = true;
    }

    fn save_clip(
        &mut self,
        position: usize,
        mut clip: crate::scenes::Scene,
        rect: Option<Rect>,
        captured: bool,
    ) {
        clip.name.truncate(clip.name.floor_char_boundary(120));
        let column = col(position);
        if captured
            && self
                .scenes
                .launcher
                .as_ref()
                .unwrap()
                .kind(column)
                .is_some_and(|k| k != clip.state.panes[0].kind)
        {
            self.clear_track_clips(column);
        }
        let grid = self.scenes.launcher.as_mut().unwrap();
        if let Some(old) = grid.at_slot(position) {
            crate::media::preserve_scene(&mut self.scenes.media, &old.state);
        }
        let Some(id) = grid.put(position, clip) else {
            return;
        };
        if captured {
            grid.tracks[column].play(id);
        }
        if self
            .scene_library
            .capture
            .as_ref()
            .is_some_and(|c| c.scene == id && matches!(c.purpose, CapturePurpose::Thumbnail))
        {
            self.scene_library.capture = None;
        }
        self.scene_library.clear_rows();
        self.scene_library.clips.single(grid, position);
        self.scene_library.reveal = Some(position);
        self.scene_library.invalidate(Selection::Scene(id));
        self.studio.clips.invalidate = true;
        if let Some(rect) = rect {
            self.capture_scene_image(id, rect, CapturePurpose::Thumbnail);
        }
    }

    /// Apply only the instrument's visual settings to its live instance.
    /// Audio, mixer, hardware bindings and the rest of the canvas stay in place.
    pub(super) fn launch_slot(
        &mut self,
        position: usize,
        select: bool,
        start: Instant,
    ) -> Option<()> {
        let column = col(position);
        let clip = self.scenes.launcher.as_ref()?.at_slot(position)?;
        let saved = &clip.state.panes[0];
        let kind = saved.kind;
        let id = clip.id;
        let fade = if clip.launch.animation.is_some() {
            0.
        } else {
            clip.fade_seconds.unwrap_or(self.output.fade_seconds)
        };
        let i = if let Some(i) = self.track_pane(column) {
            i
        } else {
            if self.open_panes().len() >= MAX_PANES {
                self.storage.notice = Some("Delete an unused track to launch another one.".into());
                return None;
            }
            let before = self.open_panes().len();
            self.add_component(kind, self.selected_pane, Edge::Right);
            if self.open_panes().len() <= before {
                return None;
            }
            let i = self.selected_pane;
            self.scenes.launcher.as_mut()?.tracks[column].pane =
                self.panes[i].instance_id().to_owned();
            i
        };
        if select {
            self.reveal_pane(i);
        }
        let grid = self.scenes.launcher.as_mut()?;
        let clip = grid.at_slot(position)?;
        let pane = &mut self.panes[i];
        let saved = &clip.state.panes[0];
        if pane.is_frozen() {
            pane.toggle_freeze(&self.engine.analysis().snapshot.load(), Instant::now());
        }
        let target = pane.instance_id();
        self.output.transition_pane(target, fade);
        self.recording.transition_pane(target, fade);
        if let Some(master) = &mut self.studio.master_preview {
            master.transition_pane(target, fade);
        }
        if let Some(preview) = self.studio.pane_previews.get_mut(&i) {
            preview.transition_pane(target, fade);
        }
        pane.transition_clip(
            saved,
            clip.launch.animation,
            self.studio.transport.bpm(),
            start,
        );
        self.scene_macros.ensure_instrument(&self.panes, i);
        if let Some(bank) = &clip.state.macros {
            let target = self.panes[i].target_context();
            let mut source = target.clone();
            source.pane = saved.instance_id.clone();
            let slots = bank.slots_for(&source);
            if slots.iter().any(|s| s.parameter.is_some()) {
                for (current, saved) in self
                    .scene_macros
                    .slots_for_mut(&target)
                    .iter_mut()
                    .zip(slots)
                {
                    let mut next = saved.clone();
                    for t in next
                        .target
                        .iter_mut()
                        .chain(next.destinations.iter_mut().map(|d| &mut d.target))
                    {
                        *t = target.clone();
                    }
                    next.controller = current.controller.take();
                    next.signal = current.signal;
                    *current = next;
                }
            }
        }
        grid.tracks[column].play(id);
        self.studio.transport.arm_clip(grid, position);
        if select {
            self.selected_pane = i;
            self.pane_highlighted = true;
            self.scene_library.clear_rows();
            self.scene_library.clips.single(grid, position);
            self.inspect_scene();
        }
        Some(())
    }

    pub(super) fn launch_clips(&mut self, id: Option<u64>, r: usize) {
        self.ensure_launcher();
        let grid = self.scenes.launcher.as_ref().unwrap();
        if let Some(id) = id {
            let Some(slot) = grid.slot_of(id) else { return };
            if self.launch_slot(slot, true, Instant::now()).is_none() {
                return;
            }
        } else {
            if r >= ROWS || grid.tracks.is_empty() {
                return;
            }
            let start = Instant::now();
            for column in 0..grid.tracks.len() {
                let slot = cell(column, r);
                let grid = self.scenes.launcher.as_mut().unwrap();
                if grid.at_slot(slot).is_none() {
                    grid.launch_empty(slot);
                } else {
                    self.launch_slot(slot, false, start);
                }
            }
            self.studio
                .transport
                .arm_row(self.scenes.launcher.as_ref().unwrap(), r);
        }
        self.studio.solo_clip = None;
        self.ensure_mix_layers();
    }

    pub(super) fn copy_clip_to(&mut self, id: u64, slot: usize) {
        let Some(grid) = self.scenes.launcher.as_ref() else {
            return;
        };
        let Some(from) = grid.slot_of(id) else { return };
        if slot == from || col(slot) >= grid.tracks.len() {
            return;
        }
        let mut copy = grid.clip(id).unwrap().clone();
        let kind = copy.state.panes[0].kind;
        if grid
            .kind(col(slot))
            .or_else(|| self.track_pane(col(slot)).map(|i| self.panes[i].kind))
            .is_some_and(|k| k != kind)
        {
            return;
        }
        if copy.name == default_name(from) {
            copy.name = default_name(slot);
        }
        if let Some(old) = grid.at_slot(slot) {
            crate::media::preserve_scene(&mut self.scenes.media, &old.state);
        }
        let grid = self.scenes.launcher.as_mut().unwrap();
        let (color, fade, launch) = (copy.color, copy.fade_seconds, copy.launch);
        if let Some(new) = grid.put(slot, copy) {
            let clip = grid.clip_mut(new).unwrap();
            clip.color = color;
            clip.fade_seconds = fade;
            clip.launch = launch;
            self.scene_library.reveal = Some(slot);
            self.studio.clips.invalidate = true;
            self.launch_slot(slot, true, Instant::now());
        }
    }

    pub(super) fn paste_clips(&mut self, start: usize) {
        let copies = self.scene_library.clipboard.clone();
        self.insert_copies(copies, Some(start));
    }
    fn insert_copies(&mut self, copies: Vec<(usize, crate::scenes::Scene)>, target: Option<usize>) {
        let Some((origin, _)) = copies.iter().min_by_key(|(slot, _)| *slot) else {
            return;
        };
        let kinds: Vec<_> = (0..self.scenes.launcher.as_ref().unwrap().tracks.len())
            .map(|c| self.track_pane(c).map(|p| self.panes[p].kind))
            .collect();
        let grid = self.scenes.launcher.as_mut().unwrap();
        let mut destinations = Vec::new();
        for (s, clip) in &copies {
            let column = if let Some(dest) = target {
                let Some(c) = (col(dest) + col(*s)).checked_sub(col(*origin)) else {
                    return;
                };
                c
            } else {
                col(*s)
            };
            if column >= grid.tracks.len()
                || grid
                    .kind(column)
                    .or(kinds[column])
                    .is_some_and(|k| k != clip.state.panes[0].kind)
            {
                return;
            }
            let start = target.map_or(row(*s) + 1, |dest| row(dest) + row(*s) - row(*origin));
            let Some(slot) = (0..ROWS)
                .map(|n| cell(column, (start + n) % ROWS))
                .find(|s| grid.at_slot(*s).is_none() && !destinations.contains(s))
            else {
                return;
            };
            destinations.push(slot);
        }
        for (n, ((_, copy), slot)) in copies.into_iter().zip(destinations).enumerate() {
            if let Some(id) = grid.put(slot, copy) {
                if n == 0 {
                    self.scene_library.clips.single(grid, slot);
                    self.scene_library.reveal = Some(slot);
                } else {
                    self.scene_library.clips.ids.push(id);
                }
            }
        }
    }
    pub(super) fn clip_command(&mut self, id: u64, command: Cmd) {
        let Some(grid) = self.scenes.launcher.as_mut() else {
            return;
        };
        let Some(slot) = grid.slot_of(id) else { return };
        let ids = self.scene_library.clips.targets(grid, id);
        match command {
            Cmd::Rename if ids.len() == 1 => self.scene_library.rename_clip(grid.clip(id).unwrap()),
            Cmd::Rename => (),
            Cmd::Color(color) => {
                for clip in &mut grid.clips {
                    if ids.contains(&clip.id) {
                        std::sync::Arc::make_mut(clip).color = color;
                    }
                }
            }
            Cmd::Paste => self.paste_clips(cell(col(slot), (row(slot) + 1) % ROWS)),
            Cmd::Delete | Cmd::Copy | Cmd::Cut | Cmd::Duplicate => {
                if !matches!(command, Cmd::Delete) {
                    let mut copies: Vec<_> = ids
                        .iter()
                        .filter_map(|&id| Some((grid.slot_of(id)?, grid.clip(id)?.clone())))
                        .collect();
                    if matches!(command, Cmd::Duplicate) {
                        if let [(from, _)] = copies.as_slice() {
                            if let Some(to) = grid.free(col(*from), row(*from) + 1) {
                                self.copy_clip_to(id, to);
                            }
                            return;
                        }
                        for (_, copy) in &mut copies {
                            copy.name.truncate(copy.name.floor_char_boundary(115));
                            copy.name.push_str(" copy");
                        }
                        self.insert_copies(copies, None);
                        return;
                    }
                    self.scene_library.row_clipboard = None;
                    self.scene_library.clipboard = copies;
                }
                if matches!(command, Cmd::Delete | Cmd::Cut) {
                    for id in ids {
                        if let Some(clip) = grid.remove(id) {
                            crate::media::preserve_scene(&mut self.scenes.media, &clip.state);
                        }
                    }
                    self.scene_library.clips = Default::default();
                    self.scene_library.reveal = Some(slot);
                    self.studio.inspecting_scene = false;
                }
            }
        }
    }
    pub(super) fn focused_clip(&self, ctx: &egui::Context) -> Option<u64> {
        self.focused_slot(ctx)?;
        self.scene_library.clips.ids.last().copied().filter(|&id| {
            self.scenes
                .launcher
                .as_ref()
                .is_some_and(|g| g.slot_of(id).is_some())
        })
    }
    pub(super) fn focused_row(&self, ctx: &egui::Context) -> Option<usize> {
        let (row, widget) = self.scene_library.row_focus?;
        (self.studio.scenes
            && row < self.scenes.launcher.as_ref()?.display_rows()
            && self.panel_fullscreen.is_none()
            && ctx.memory(|m| m.has_focus(widget))
            && !crate::shortcuts::editing_text(ctx))
        .then_some(row)
    }
    pub(super) fn focused_slot(&self, ctx: &egui::Context) -> Option<usize> {
        let (id, widget) = self.scene_library.focus?;
        (self.studio.scenes
            && self.panel_fullscreen.is_none()
            && ctx.memory(|m| m.has_focus(widget))
            && !crate::shortcuts::editing_text(ctx))
        .then_some(id)
    }
    // The native menu may take keyboard focus while the launcher selection stays put.
    pub(super) fn launcher_rename_action(&self) -> Option<Action> {
        if self.panel_fullscreen.is_some() || self.scene_library.editing_name() {
            return None;
        }
        if let [id] = self.scene_library.clips.ids.as_slice() {
            return Some(Action::Clip(*id, Cmd::Rename));
        }
        if let Some((row, _)) = self.scene_library.row_focus {
            return Some(Action::EditRowName(row));
        }
        let (pane, _) = self.scene_library.track_focus.as_ref()?;
        let column = self.scenes.launcher.as_ref()?.column(pane)?;
        self.track_pane(column).map(Action::EditTrackName)
    }

    fn focused_track(&self, ctx: &egui::Context) -> Option<(usize, egui::Id)> {
        let (pane, widget) = self.scene_library.track_focus.as_ref()?;
        if !self.studio.scenes
            || self.panel_fullscreen.is_some()
            || !ctx.memory(|m| m.has_focus(*widget))
        {
            return None;
        }
        Some((self.scenes.launcher.as_ref()?.column(pane)?, *widget))
    }
    pub(super) fn scene_shortcut(&mut self, ctx: &egui::Context) -> bool {
        use egui::{Key, Modifiers};
        let rename = || {
            ctx.input_mut(|i| {
                i.focused
                    && (i.consume_key(Modifiers::COMMAND, Key::R)
                        || i.consume_key(Modifiers::NONE, Key::F2))
            })
        };
        if let Some(row) = self.focused_row(ctx) {
            if rename() {
                self.scene_action(Action::EditRowName(row));
                return true;
            }
            let last = self.scenes.launcher.as_ref().unwrap().display_rows() - 1;
            let mut destination = None;
            let action = ctx.input_mut(|i| {
                if !i.focused {
                    return None;
                }
                let cmd = Modifiers::COMMAND;
                let plain = Modifiers::NONE;
                if i.consume_key(plain, Key::Delete) || i.consume_key(plain, Key::Backspace) {
                    return Some(Action::DeleteRow(row));
                }
                if i.consume_key(plain, Key::Enter) || i.consume_key(plain, Key::Space) {
                    return Some(Action::Row(row));
                }
                for (key, step, movement) in [
                    (Key::ArrowUp, -1, Some(RowCommand::MoveUp)),
                    (Key::ArrowDown, 1, Some(RowCommand::MoveDown)),
                    (Key::PageUp, -8, None),
                    (Key::PageDown, 8, None),
                ] {
                    if let Some(op) = movement
                        && i.consume_key(cmd, key)
                    {
                        return Some(Action::EditRow(row, op));
                    }
                    let extend = i.consume_key(Modifiers::SHIFT, key);
                    if extend || i.consume_key(plain, key) {
                        destination = Some((row.saturating_add_signed(step).min(last), extend));
                        return None;
                    }
                }
                let op = if i.consume_key(cmd, Key::A) {
                    RowCommand::SelectAll
                } else if i.consume_key(cmd, Key::D) {
                    RowCommand::Duplicate
                } else if i.consume_key(cmd | Modifiers::SHIFT, Key::I) {
                    RowCommand::Capture
                } else if i.consume_key(cmd, Key::I) {
                    RowCommand::Insert
                } else if i.consume_key(cmd, Key::C) || i.events.contains(&egui::Event::Copy) {
                    RowCommand::Copy
                } else if i.consume_key(cmd, Key::X) || i.events.contains(&egui::Event::Cut) {
                    RowCommand::Cut
                } else if i.consume_key(cmd, Key::V)
                    || i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))
                {
                    RowCommand::Paste
                } else {
                    return None;
                };
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)
                    )
                });
                Some(Action::EditRow(row, op))
            });
            if let Some((target, extend)) = destination {
                if extend {
                    self.scene_library.row_selection.extend(row, target);
                } else {
                    self.scene_library.row_selection.set(vec![target], target);
                }
                self.focus_launcher_row(target);
            }
            if destination.is_some() || action.is_some() {
                ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                if let Some(action) = action {
                    self.scene_action(action);
                }
                return true;
            }
        }
        if let Some((column, widget)) = self.focused_track(ctx) {
            if let Some(index) = self.track_pane(column)
                && rename()
            {
                self.scene_action(Action::EditTrackName(index));
                return true;
            }
            if ctx.input_mut(|i| {
                i.focused
                    && (i.consume_key(Modifiers::NONE, Key::Delete)
                        || i.consume_key(Modifiers::NONE, Key::Backspace))
            }) {
                self.begin_edit(true);
                self.scene_action(Action::DeleteTrack(column));
                self.finish_edit();
                ctx.memory_mut(|m| m.surrender_focus(widget));
                return true;
            }
        }
        let Some(index) = self.focused_slot(ctx) else {
            return false;
        };
        if let Some(command) = ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::I) {
                Some(RowCommand::Capture)
            } else if i.consume_key(Modifiers::COMMAND, Key::I) {
                Some(RowCommand::Insert)
            } else {
                None
            }
        }) {
            self.scene_action(Action::EditRow(row(index), command));
            return true;
        }
        let Some(grid) = self.scenes.launcher.as_ref() else {
            return false;
        };
        let id = grid.at_slot(index).map(|s| s.id);
        let target = self.focused_clip(ctx);
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::A)) {
            self.scene_library.clips.all(grid);
            self.inspect_scene();
            return true;
        }
        let cols = COLS as isize;
        let action = ctx.input_mut(|i| {
            let cmd = Modifiers::COMMAND;
            let plain = Modifiers::NONE;
            for (key, delta) in [
                (Key::ArrowLeft, -1),
                (Key::ArrowRight, 1),
                (Key::ArrowUp, -cols),
                (Key::ArrowDown, cols),
            ] {
                let next = if delta.abs() == 1 {
                    cell(
                        (col(index) as isize + delta)
                            .clamp(0, grid.tracks.len().saturating_sub(1) as isize)
                            as usize,
                        row(index),
                    )
                } else {
                    cell(
                        col(index),
                        (row(index) as isize + delta / cols).clamp(0, ROWS as isize - 1) as usize,
                    )
                };
                if i.consume_key(cmd, key) {
                    return id.map(|id| Action::Move(id, next));
                }
                if i.consume_key(Modifiers::SHIFT, key) {
                    self.scene_library.clips.range(grid, next, false);
                    self.scene_library.reveal = Some(next);
                    return None;
                }
                if i.consume_key(plain, key) {
                    self.scene_library.clips.single(grid, next);
                    self.scene_library.reveal = Some(next);
                    return None;
                }
            }
            if i.consume_key(plain, Key::Enter) {
                return Some(id.map_or(Action::NewAt(index), Action::Launch));
            }
            if i.consume_key(plain, Key::Space) {
                return Some(id.map_or(Action::LaunchEmpty(index), Action::Launch));
            }
            if i.consume_key(cmd, Key::V)
                || i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))
            {
                i.events.retain(|e| !matches!(e, egui::Event::Paste(_)));
                return Some(id.map_or(Action::PasteAt(index), |id| Action::Clip(id, Cmd::Paste)));
            }
            let Some(id) = target else {
                i.consume_key(plain, Key::Delete);
                i.consume_key(plain, Key::Backspace);
                return None;
            };
            let op = if i.consume_key(cmd, Key::R) || i.consume_key(plain, Key::F2) {
                Cmd::Rename
            } else if i.consume_key(plain, Key::Delete) || i.consume_key(plain, Key::Backspace) {
                Cmd::Delete
            } else if i.consume_key(cmd, Key::D) {
                Cmd::Duplicate
            } else if i.consume_key(cmd, Key::C) || i.events.contains(&egui::Event::Copy) {
                Cmd::Copy
            } else if i.consume_key(cmd, Key::X) || i.events.contains(&egui::Event::Cut) {
                Cmd::Cut
            } else {
                return None;
            };
            i.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)
                )
            });
            Some(Action::Clip(id, op))
        });
        if self.scene_library.reveal.is_some() || matches!(action, Some(Action::Move(..))) {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        if let Some(action) = action {
            self.begin_edit(true);
            self.scene_action(action);
            self.finish_edit();
            return true;
        }
        if self.scene_library.reveal.is_some() && !self.scene_library.clips.ids.is_empty() {
            self.inspect_scene();
        }
        self.scene_library.reveal.is_some()
    }

    pub(super) fn scene_inspector(&mut self, ui: &mut egui::Ui) {
        use crate::modules::{property_row, settings_group};
        workspace_ui::inspector_style(ui, &self.theme);
        let Some(grid) = self.scenes.launcher.as_ref() else {
            return;
        };
        if let Some((row, _)) = self.scene_library.row_focus {
            let cue = grid.master_row(row);
            let rows = self.scene_library.row_selection.targets(row);
            let multiple = rows.len() > 1;
            let title = if multiple {
                format!("{} Master rows", rows.len())
            } else {
                format!("Master row {:02}", row + 1)
            };
            let name = cue
                .filter(|_| !multiple)
                .map(|cue| cue.name.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(&title);
            let color = cue.and_then(|cue| cue.color).map_or_else(
                || self.mixer_color(None),
                |[r, g, b]| Color32::from_rgb(r, g, b),
            );
            let ids: Vec<_> = rows
                .iter()
                .flat_map(|&r| {
                    (0..grid.tracks.len())
                        .filter_map(move |c| grid.at_slot(cell(c, r)).map(|s| s.id))
                })
                .collect();
            let count = ids.len();
            let info = match count {
                0 if multiple => "Empty rows".to_owned(),
                0 => "Empty row".to_owned(),
                1 => "1 clip".to_owned(),
                n => format!("{n} clips"),
            };
            if workspace_ui::sidebar_header(
                ui,
                Icon::GridView,
                name,
                &format!("Master · Row {:02}", row + 1),
                &info,
                "Close scene properties",
            )
            .clicked()
            {
                self.sidebar_open = false;
            }
            workspace_ui::inspector_scroll(ui, ("master-row", row), |ui| {
                self.launch_controls(ui, &ids, true);
                self.follow_controls(ui, &rows, &[]);
                settings_group(ui, "Scene", |ui| {
                    if !multiple {
                        property_row(ui, "Name", |ui| {
                            if ui.button("Rename").clicked() {
                                self.pending_scene = Some(Action::EditRowName(row));
                            }
                        });
                    }
                    property_row(ui, "Color", |ui| {
                        crate::dropdown::menu_button(
                            ui,
                            RichText::new("■  Choose…").color(color),
                            |ui| {
                                if let Some(value) = crate::signals::ui::color_palette(ui, color) {
                                    self.pending_scene = Some(Action::RowColor(row, Some(value)));
                                }
                                if ui.button("Automatic").clicked() {
                                    self.pending_scene = Some(Action::RowColor(row, None));
                                    ui.close();
                                }
                            },
                        );
                    });
                });
            });
            return;
        }
        let Some(id) = self
            .scene_library
            .clips
            .ids
            .last()
            .copied()
            .or_else(|| grid.tracks.iter().find_map(|t| t.playing))
        else {
            return;
        };
        let Some(slot) = grid.slot_of(id) else { return };
        let rect = self
            .track_pane(col(slot))
            .and_then(|i| self.clip_rect(i))
            .filter(|_| grid.playing(id));
        let color = self.clip_track_color(&grid.tracks[col(slot)], self.track_pane(col(slot)));
        let scene = grid.clip(id).unwrap();
        let ids = self.scene_library.clips.targets(grid, id);
        let queued = self.studio.transport.queued(grid).contains(&slot);
        let status = if queued {
            "Queued"
        } else if grid.playing(id) {
            "Playing"
        } else {
            "Selected"
        };
        let title = if ids.len() > 1 {
            format!("{} clips", ids.len())
        } else {
            scene.name.clone()
        };
        if workspace_ui::sidebar_header(
            ui,
            Icon::GridView,
            &title,
            &format!("{} · {status}", scene.state.panes[0].kind.label()),
            &format!("Track {} · Row {:02}", col(slot) + 1, row(slot) + 1),
            "Close scene properties",
        )
        .clicked()
        {
            self.sidebar_open = false;
        }
        let mut refresh = false;
        workspace_ui::inspector_scroll(ui, ("scene-properties", id), |ui| {
            self.launch_controls(ui, &ids, false);
            self.follow_controls(ui, &[], &ids);
            if ids.len() > 1 {
                return;
            }
            let grid = self.scenes.launcher.as_mut().unwrap();
            let scene = grid.clip(id).unwrap();
            let mut chosen = scene.color;
            let mut note = scene.note.clone();
            settings_group(ui, "Clip", |ui| {
                property_row(ui, "Name", |ui| {
                    if ui.button("Rename").clicked() {
                        self.scene_library.rename_clip(scene);
                    }
                });
                property_row(ui, "Color", |ui| {
                    let color = scene.clip_color(color);
                    crate::dropdown::menu_button(
                        ui,
                        RichText::new("■  Choose…").color(color),
                        |ui| {
                            if let Some(value) = crate::signals::ui::color_palette(ui, color) {
                                chosen = Some(value)
                            }
                            if ui.button("Automatic").clicked() {
                                chosen = None;
                                ui.close();
                            }
                        },
                    );
                });
                property_row(ui, "Thumbnail", |ui| {
                    refresh = ui
                        .add_enabled(rect.is_some(), egui::Button::new("Update"))
                        .clicked();
                });
            });
            settings_group(ui, "Notes", |ui| {
                crate::scenes::note_field(ui, &mut note);
            });
            if scene.note != note || scene.color != chosen {
                let scene = grid.clip_mut(id).unwrap();
                scene.note = note;
                scene.color = chosen;
            }
        });
        if refresh && let Some(rect) = rect {
            self.capture_scene_image(id, rect, CapturePurpose::Thumbnail);
        }
    }
}

#[derive(Default)]
pub(super) struct LiveClips {
    pub invalidate: bool,
    previews: std::collections::HashMap<u64, ClipPreview>,
}
struct ClipPreview {
    panes: Vec<ModulePane>,
    output: crate::output::Window,
    processor: crate::signals::Processor,
    next: f64,
}

impl SymphosApp {
    // Keep the live grid independent of audience routing, recording and the active scene's DSP.
    pub(super) fn render_clips(
        &mut self,
        ctx: &egui::Context,
        frame: &AnalysisFrame,
        enabled: bool,
        live: bool,
    ) {
        let grid = &mut self.scene_library;
        grid.images.clear();
        let cache = &mut self.studio.clips;
        if !enabled || cache.invalidate {
            cache.previews.clear();
            cache.invalidate = false;
            if !enabled {
                return;
            }
        }
        let Some(launcher) = self.scenes.launcher.as_ref() else {
            return;
        };
        let mut wanted = grid.visible.clone();
        wanted.sort_by_key(|&id| Some(id) != grid.hovered);
        wanted.truncate(5);
        cache.previews.retain(|id, _| wanted.contains(id));
        let now = ctx.input(|i| i.time);
        // Stagger cold starts so scrolling a new row doesn't compile every shader in one frame.
        let mut started = false;
        for id in wanted {
            let Some(scene) = launcher.clip(id) else {
                continue;
            };
            let state = &scene.state;
            if state.layout.is_none() {
                continue;
            }
            let index = scene.clip_index();
            if started && !cache.previews.contains_key(&id) {
                continue;
            }
            let preview = cache.previews.entry(id).or_insert_with(|| {
                started = true;
                let mut output = self.output.new_preview();
                output.preview_size = [192, 108];
                output.preview_fps = 12;
                output.full_resolution_shaders = false;
                let saved = &state.panes[index];
                let mut pane = ModulePane::new(saved.kind);
                pane.restore(saved);
                pane.background = state.background;
                if let Some(macros) = &state.macros {
                    pane.set_scene_macros(macros);
                }
                ClipPreview {
                    panes: vec![pane],
                    output,
                    processor: Default::default(),
                    next: 0.,
                }
            });
            if now >= preview.next {
                preview.next = now + 1. / 12.;
                let ids = [0];
                let mut input = frame.clone();
                input.signals = None;
                let midi = self
                    .midi_runtime
                    .as_ref()
                    .map(|r| r.signals.load_full())
                    .unwrap_or_default();
                // Only subscribe to already-running inputs. Previewing never opens devices.
                let hardware = self
                    .engine
                    .hardware_streams()
                    .iter()
                    .filter_map(|(id, stream)| {
                        let snapshot = stream.load_full();
                        (snapshot.sequence > 0).then(|| (id.clone(), snapshot))
                    })
                    .collect();
                input.signals = Some(
                    preview
                        .processor
                        .step_with_sources(&state.signals, &input, now, live, &midi, &hardware)
                        .into(),
                );
                preview.panes[0].ingest_input(&[], &input);
                let stack = crate::layers::stack(&preview.panes, &ids);
                let single = if stack.is_empty() { Some(0) } else { None };
                preview.output.render(
                    &mut crate::recording::render::Scene {
                        background: state.background,
                        panes: &mut preview.panes,
                        layers: &stack,
                        master: state.macros.as_ref().map(|m| m.master).unwrap_or_default(),
                        single,
                    },
                    &input,
                    &self.automatic_theme,
                    live,
                    None,
                    ctx.cumulative_frame_nr(),
                );
            }
            if let Some(image) = preview.output.preview_image() {
                grid.images.insert(id, image);
            }
        }
    }
}

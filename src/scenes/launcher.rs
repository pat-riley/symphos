//! Independent vertical banks. Slots use a fixed stride so adding a column
//! never changes a row's address or an existing selection.
use super::*;
use crate::{
    modules::{ModuleKind, ModulePane},
    workspace::{MAX_PANES, Tile},
};
use std::sync::Arc;

pub const COLS: usize = MAX_PANES;
pub const ROWS: usize = MAX_SCENES;
pub const CELLS: usize = ROWS * COLS;
pub fn cell(col: usize, row: usize) -> usize {
    row * COLS + col
}
pub fn default_name(slot: usize) -> String {
    format!("Scene {}", row(slot) + 1)
}
pub fn col(slot: usize) -> usize {
    slot % COLS
}
pub fn row(slot: usize) -> usize {
    slot / COLS
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub pane: String,
    pub playing: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pane_hidden: bool,
    // An empty launch silences the track. Deleting a clip leaves its instrument live.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blank: bool,
}
impl Track {
    pub fn play(&mut self, id: u64) {
        self.playing = Some(id);
        self.blank = false;
    }
}
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MasterRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow: Option<launch::Follow>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

impl MasterRow {
    fn is_empty(&self) -> bool {
        self.name.is_empty() && self.color.is_none() && self.follow.is_none()
    }
}

/// Project-local copies follow instrument IDs through track reordering.
#[derive(Clone, Default)]
pub(crate) struct RowCopy {
    cue: MasterRow,
    clips: Vec<(String, Scene)>,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Launcher {
    // Row cues belong to fixed grid positions, independent of tracks and clips.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    master_rows: Vec<MasterRow>,
    // Older projects inferred their length from the last occupied slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    row_count: Option<usize>,
    pub tracks: Vec<Track>,
    pub clips: Vec<Arc<Scene>>,
    slots: Vec<usize>,
    next: u64,
}

impl Launcher {
    pub fn master_row(&self, index: usize) -> Option<&MasterRow> {
        self.master_rows.get(index).filter(|cue| !cue.is_empty())
    }
    pub fn edit_row(&mut self, index: usize, edit: impl FnOnce(&mut MasterRow)) {
        if index >= ROWS {
            return;
        }
        let mut cue = self.master_row(index).cloned().unwrap_or_default();
        edit(&mut cue);
        if !cue.name.is_empty() && !valid_name(&cue.name) {
            return;
        }
        if index >= self.master_rows.len() {
            self.master_rows.resize_with(index + 1, MasterRow::default);
        }
        self.master_rows[index] = cue;
        self.trim_rows();
    }
    fn trim_rows(&mut self) {
        while self.master_rows.last().is_some_and(MasterRow::is_empty) {
            self.master_rows.pop();
        }
    }
    pub fn display_rows(&self) -> usize {
        let occupied = self.slots.last().map_or(0, |&s| row(s) + 1);
        self.row_count
            .unwrap_or_else(|| (occupied + 1).clamp(8, ROWS))
            .max(occupied)
            .max(self.master_rows.len())
    }
    pub fn add_row(&mut self) {
        let count = self.display_rows();
        if count < ROWS {
            self.row_count = Some(count + 1);
        }
    }
    pub(crate) fn copy_row(&self, index: usize) -> RowCopy {
        RowCopy {
            cue: self.master_row(index).cloned().unwrap_or_default(),
            clips: self
                .tracks
                .iter()
                .enumerate()
                .filter_map(|(c, track)| {
                    Some((track.pane.clone(), self.at_slot(cell(c, index))?.clone()))
                })
                .collect(),
        }
    }
    pub(crate) fn capture_playing(&self) -> RowCopy {
        RowCopy {
            cue: MasterRow::default(),
            clips: self
                .tracks
                .iter()
                .filter_map(|track| Some((track.pane.clone(), self.clip(track.playing?)?.clone())))
                .collect(),
        }
    }
    pub(crate) fn insert_rows(&mut self, index: usize, copies: Vec<RowCopy>) -> Result<(), String> {
        let count = self.display_rows();
        let n = copies.len();
        if index > count || n == 0 {
            return Err("Choose a valid row to insert here.".into());
        }
        if count + n > ROWS {
            return Err(format!(
                "The launcher is limited to {ROWS} rows. Free {} more before inserting. No clips were changed.",
                count + n - ROWS
            ));
        }
        // Resolve every instrument before shifting any slots, including on paste after a track edit.
        let mut clips = Vec::new();
        let mut cues = Vec::with_capacity(n);
        for (i, copy) in copies.into_iter().enumerate() {
            cues.push(copy.cue);
            for (pane, clip) in copy.clips {
                let Some(c) = self.column(&pane).filter(|&c| {
                    self.kind(c)
                        .is_none_or(|kind| kind == clip.state.panes[0].kind)
                }) else {
                    return Err(
                        "A copied instrument was removed or replaced. Copy the rows again.".into(),
                    );
                };
                clips.push((cell(c, index + i), clip));
            }
        }
        clips.sort_unstable_by_key(|(slot, _)| *slot);
        self.next
            .checked_add(clips.len() as u64)
            .ok_or("No clip IDs available")?;
        let start = self.slots.partition_point(|&slot| row(slot) < index);
        for slot in &mut self.slots[start..] {
            *slot += COLS * n;
        }
        self.slots
            .splice(start..start, clips.iter().map(|(slot, _)| *slot));
        self.clips.splice(
            start..start,
            clips.into_iter().map(|(_, mut clip)| {
                self.next += 1;
                clip.id = self.next;
                Arc::new(clip)
            }),
        );
        self.master_rows.resize_with(count, MasterRow::default);
        self.master_rows.splice(index..index, cues);
        self.trim_rows();
        self.row_count = Some(count + n);
        Ok(())
    }

    /// The drop boundary is measured before removing the sorted selection.
    /// Only slot addresses change, so playing clips stay linked to their tracks.
    pub(crate) fn move_rows(&mut self, selected: &[usize], boundary: usize) -> usize {
        let count = self.display_rows();
        let start = boundary - selected.partition_point(|&r| r < boundary);
        let mut order: Vec<_> = (0..count).filter(|r| !selected.contains(r)).collect();
        order.splice(start..start, selected.iter().copied());
        if order.iter().copied().eq(0..count) {
            return start;
        }
        let mut destination = [0; ROWS];
        for (new, &old) in order.iter().enumerate() {
            destination[old] = new;
        }
        self.master_rows = order
            .iter()
            .map(|&r| self.master_row(r).cloned().unwrap_or_default())
            .collect();
        self.trim_rows();
        self.remap_slots(|slot| cell(col(slot), destination[row(slot)]));
        self.row_count = Some(count);
        start
    }
    pub(crate) fn swap_rows(&mut self, a: usize, b: usize) {
        let count = self.display_rows();
        if a == b || a.max(b) >= count {
            return;
        }
        self.row_count = Some(count);
        for c in 0..self.tracks.len() {
            let (from, to) = (cell(c, a), cell(c, b));
            if let Some(clip) = self.at_slot(from) {
                self.move_to(clip.id, to);
            } else if let Some(clip) = self.at_slot(to) {
                self.move_to(clip.id, from);
            }
        }
        let first = self.master_row(a).cloned().unwrap_or_default();
        let second = self.master_row(b).cloned().unwrap_or_default();
        self.edit_row(a, |cue| *cue = second);
        self.edit_row(b, |cue| *cue = first);
        self.row_count = Some(count);
    }
    fn grow_for_slot(&mut self, slot: usize) {
        let count = self.display_rows();
        if row(slot) + 1 >= count {
            self.row_count = Some((row(slot) + 2).min(ROWS));
        }
    }
    pub fn launch_empty(&mut self, slot: usize) {
        if slot < CELLS
            && self.at_slot(slot).is_none()
            && let Some(track) = self.tracks.get_mut(col(slot))
        {
            track.playing = None;
            track.blank = true;
        }
    }
    pub fn column(&self, pane: &str) -> Option<usize> {
        self.tracks.iter().position(|t| t.pane == pane)
    }
    pub fn link(&mut self, pane: &str) -> Option<usize> {
        if let Some(i) = self.column(pane) {
            return Some(i);
        }
        let i = self.tracks.len();
        if i >= COLS {
            return None;
        }
        self.tracks.push(Track {
            pane: pane.into(),
            ..Track::default()
        });
        Some(i)
    }
    pub fn slot_of(&self, id: u64) -> Option<usize> {
        self.clips
            .iter()
            .position(|s| s.id == id)
            .map(|i| self.slots[i])
    }
    pub fn at_slot(&self, slot: usize) -> Option<&Scene> {
        self.slots
            .binary_search(&slot)
            .ok()
            .map(|i| self.clips[i].as_ref())
    }
    pub fn clip(&self, id: u64) -> Option<&Scene> {
        self.clips.iter().find(|s| s.id == id).map(Arc::as_ref)
    }
    pub fn clip_mut(&mut self, id: u64) -> Option<&mut Scene> {
        self.clips
            .iter_mut()
            .find(|s| s.id == id)
            .map(Arc::make_mut)
    }
    pub fn playing(&self, id: u64) -> bool {
        self.tracks.iter().any(|t| t.playing == Some(id))
    }
    pub fn first(&self, column: usize) -> Option<&Scene> {
        self.slots
            .iter()
            .position(|&s| col(s) == column)
            .map(|i| self.clips[i].as_ref())
    }
    pub fn kind(&self, column: usize) -> Option<ModuleKind> {
        self.first(column).map(|s| s.state.panes[0].kind)
    }
    pub fn free(&self, column: usize, start: usize) -> Option<usize> {
        (0..ROWS)
            .map(|n| cell(column, (start + n) % ROWS))
            .find(|&s| self.at_slot(s).is_none())
    }
    pub fn put(&mut self, slot: usize, mut clip: Scene) -> Option<u64> {
        if clip.state.panes.len() != 1
            || slot >= CELLS
            || col(slot) >= self.tracks.len()
            || !valid_name(&clip.name)
            || self
                .kind(col(slot))
                .is_some_and(|kind| kind != clip.state.panes[0].kind)
        {
            return None;
        }
        match self.slots.binary_search(&slot) {
            Ok(i) => {
                let old = &self.clips[i];
                clip.id = old.id;
                clip.color = old.color;
                clip.fade_seconds = old.fade_seconds;
                clip.launch = old.launch;
                self.clips[i] = Arc::new(clip);
                Some(self.clips[i].id)
            }
            Err(i) => {
                self.next = self.next.checked_add(1)?;
                self.grow_for_slot(slot);
                clip.id = self.next;
                self.clips.insert(i, Arc::new(clip));
                self.slots.insert(i, slot);
                Some(self.next)
            }
        }
    }
    pub fn remove(&mut self, id: u64) -> Option<Scene> {
        let i = self.clips.iter().position(|s| s.id == id)?;
        let track = &mut self.tracks[col(self.slots.remove(i))];
        if track.playing == Some(id) {
            track.playing = None
        }
        Some(Arc::unwrap_or_clone(self.clips.remove(i)))
    }
    pub fn clear(&mut self, column: usize) {
        for r in 0..ROWS {
            if let Some(s) = self.at_slot(cell(column, r)) {
                self.remove(s.id);
            }
        }
    }
    pub fn delete_row(&mut self, index: usize) -> Vec<Scene> {
        let count = self.display_rows();
        if index >= count {
            return Vec::new();
        }
        self.row_count = Some(count.saturating_sub(1).max(1));
        let mut removed = Vec::new();
        for column in 0..self.tracks.len() {
            if let Some(id) = self.at_slot(cell(column, index)).map(|s| s.id)
                && let Some(clip) = self.remove(id)
            {
                removed.push(clip);
            }
        }
        for slot in &mut self.slots {
            if row(*slot) > index {
                *slot -= COLS;
            }
        }
        if index < self.master_rows.len() {
            self.master_rows.remove(index);
            self.trim_rows();
        }
        removed
    }
    /// A permutation of the old columns, in their new left-to-right order.
    /// Keep the sparse slot index sorted and paired with its clip.
    pub fn order_tracks(&mut self, order: &[usize]) -> [usize; COLS] {
        debug_assert_eq!(self.tracks.len(), order.len());
        let mut destination = std::array::from_fn(|i| i);
        for (new, &old) in order.iter().enumerate() {
            destination[old] = new;
        }
        self.tracks = order.iter().map(|&i| self.tracks[i].clone()).collect();
        self.remap_slots(|slot| cell(destination[col(slot)], row(slot)));
        destination
    }
    fn remap_slots(&mut self, map: impl Fn(usize) -> usize) {
        let mut entries: Vec<_> = self
            .slots
            .drain(..)
            .zip(self.clips.drain(..))
            .map(|(slot, clip)| (map(slot), clip))
            .collect();
        entries.sort_unstable_by_key(|(slot, _)| *slot);
        self.slots.extend(entries.iter().map(|(slot, _)| *slot));
        self.clips.extend(entries.into_iter().map(|(_, clip)| clip));
    }
    pub fn unlink(&mut self, column: usize) {
        debug_assert!(self.first(column).is_none());
        self.tracks.remove(column);
        for slot in &mut self.slots {
            if col(*slot) > column {
                *slot -= 1
            }
        }
    }
    pub fn move_to(&mut self, id: u64, target: usize) -> bool {
        let Some(from) = self.slot_of(id) else {
            return false;
        };
        if target >= CELLS || col(from) != col(target) {
            return false;
        }
        let i = self.slots.binary_search(&from).unwrap();
        match self.slots.binary_search(&target) {
            Ok(j) => self.clips.swap(i, j),
            Err(j) => {
                self.grow_for_slot(target);
                let clip = self.clips.remove(i);
                self.slots.remove(i);
                let dest = j - usize::from(j > i);
                self.slots.insert(dest, target);
                self.clips.insert(dest, clip);
            }
        }
        true
    }
    pub(super) fn valid(&self) -> bool {
        let mut ids = std::collections::HashSet::new();
        self.tracks.len() <= COLS
            && self.row_count.is_none_or(|n| (1..=ROWS).contains(&n))
            && self.master_rows.len() <= ROWS
            && self.master_rows.iter().all(|cue| {
                (cue.name.is_empty() || valid_name(&cue.name))
                    && cue.follow.is_none_or(launch::Follow::valid)
            })
            && self.clips.len() <= CELLS
            && self.slots.len() == self.clips.len()
            && self.slots.windows(2).all(|s| s[0] < s[1])
            && self.tracks.iter().enumerate().all(|(i, t)| {
                !t.pane.is_empty()
                    && self.column(&t.pane) == Some(i)
                    && !(t.blank && t.playing.is_some())
                    && t.playing
                        .is_none_or(|id| self.slot_of(id).is_some_and(|s| col(s) == i))
            })
            && self.clips.iter().zip(&self.slots).all(|(s, &slot)| {
                slot < CELLS
                    && col(slot) < self.tracks.len()
                    && s.id > 0
                    && s.id <= self.next
                    && ids.insert(s.id)
                    && valid_name(&s.name)
                    && valid_note(&s.note)
                    && s.launch.valid()
                    && s.fade_seconds.is_none_or(|v| (0.0..=2.0).contains(&v))
                    && s.preview.as_ref().is_none_or(library::Preview::valid)
                    && s.state.panes.len() == 1
                    && s.state.layout == Some(Tile::Pane(0))
                    && s.state.validate()
                    && self.kind(col(slot)) == Some(s.state.panes[0].kind)
            })
    }
    pub fn capture(state: &SceneState, index: usize, name: String) -> Scene {
        let panes = vec![state.panes[index].clone()];
        Scene {
            id: 0,
            name,
            note: String::new(),
            color: None,
            fade_seconds: None,
            launch: Default::default(),
            preset: None,
            preview: None,
            clip_pane: None,
            state: SceneState {
                background: state.background,
                macros: state.macros.as_ref().map(|m| m.for_panes(&panes)),
                panes,
                selected_pane: 0,
                layout: Some(Tile::Pane(0)),
                signals: state.signals.clone(),
                analysis: state.analysis.clone(),
            },
        }
    }
    /// Flush the edited instrument before switching, copying or writing the project.
    /// Retain the clip's identity and never copy mixer/routing state into playback.
    pub fn sync_playing(
        &mut self,
        panes: &[ModulePane],
        macros: &crate::macros::scene::SceneMacros,
        mut changed: impl FnMut(u64),
    ) {
        for track in &self.tracks {
            let Some(id) = track.playing else { continue };
            let Some(pane) = panes.iter().find(|p| p.instance_id() == track.pane) else {
                continue;
            };
            let Some(clip) = self.clips.iter_mut().find(|s| s.id == id) else {
                continue;
            };
            // History and save workers share complete clips. Do not detach a
            // playing clip until a visual setting or a macro actually changed.
            let saved = &clip.state.panes[0];
            if saved.kind != pane.kind {
                continue;
            }
            let settings = pane.changed_clip_settings(saved);
            let target = pane.target_context();
            let mut source = target.clone();
            source.pane.clone_from(&saved.instance_id);
            let mut updates = Vec::new();
            if let Some(bank) = &clip.state.macros {
                let current = macros.slots_for(&target);
                for (i, (prior, live)) in bank.slots_for(&source).iter().zip(current).enumerate() {
                    if prior == live {
                        continue;
                    }
                    let mut next = live.clone();
                    for t in next
                        .target
                        .iter_mut()
                        .chain(next.destinations.iter_mut().map(|d| &mut d.target))
                    {
                        t.pane.clone_from(&source.pane);
                    }
                    next.controller.clone_from(&prior.controller);
                    next.signal = prior.signal;
                    if *prior != next {
                        updates.push((i, next));
                    }
                }
            }
            if settings.is_none() && updates.is_empty() {
                continue;
            }
            let clip = Arc::make_mut(clip);
            if let Some(settings) = settings {
                pane.store_clip_settings(&mut clip.state.panes[0], settings);
            }
            if !updates.is_empty()
                && let Some(bank) = &mut clip.state.macros
            {
                let slots = bank.slots_for_mut(&source);
                for (i, slot) in updates {
                    slots[i] = slot;
                }
            }
            clip.preview = None;
            changed(id);
        }
    }
    pub fn from_book(book: &Book, state: &SceneState) -> Self {
        let mut grid = Self::default();
        let mut open = state.layout.as_ref().map(Tile::ids).unwrap_or_default();
        open.sort_by_key(|&i| state.panes[i].layer.map_or(usize::MAX, |l| l.order));
        for &i in &open {
            let p = &state.panes[i];
            let column = grid.link(&p.instance_id).unwrap();
            let mut clip = Self::capture(state, i, default_name(0));
            let mut r = 0;
            if let Some(active) = book.current().filter(|s| s.clip_index() == i) {
                clip.name = active.name.clone();
                clip.note = active.note.clone();
                clip.color = active.color;
                clip.fade_seconds = active.fade_seconds;
                clip.launch = active.launch;
                if open.len() == 1 {
                    clip.preview = active.preview.clone()
                }
                r = book.slot_of(active.id).unwrap_or(0);
            }
            grid.tracks[column].playing = grid.put(cell(column, r), clip);
        }
        // Keep original full layouts in the project manager. Old single clips
        // sharing an instrument can be played as variations of the same track.
        for old in book
            .scenes
            .iter()
            .filter(|s| s.id != book.active_scene && s.state.layout.is_some())
        {
            let clip = old.as_clip();
            let p = &clip.state.panes[0];
            let column = grid
                .column(&p.instance_id)
                .filter(|&i| grid.kind(i) == Some(p.kind))
                .or_else(|| (0..grid.tracks.len()).find(|&i| grid.kind(i) == Some(p.kind)))
                .or_else(|| grid.link(&format!("legacy-{}", old.id)));
            if let Some(c) = column
                && let Some(slot) = grid.free(c, book.slot_of(old.id).unwrap_or(0))
            {
                grid.put(slot, clip);
            }
        }
        grid
    }
}

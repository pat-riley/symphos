//! Project scene snapshots and the shared scene selector. No audio/device runtime is serialized.

use crate::project::SceneState;
use serde::{Deserialize, Serialize};
mod fingerprint;
pub mod launch;
pub mod launcher;
pub mod library;
mod names;
pub mod packs;
pub(crate) use names::suggest_from as suggest_preset_name;

pub const MAX_SCENES: usize = 64;
pub const MAX_DOCUMENT_BYTES: usize = 64_000_000;
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: u64,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_seconds: Option<f32>,
    #[serde(default, skip_serializing_if = "launch::Launch::is_default")]
    pub launch: launch::Launch,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<PresetLink>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<library::Preview>,
    /// A grid clip keeps its instrument when the editor adds other panes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip_pane: Option<String>,
    #[serde(flatten)]
    pub state: SceneState,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetLink {
    pub id: u64,
    #[serde(with = "fingerprint")]
    pub baseline: u64,
    pub edited: bool,
}
impl Scene {
    pub fn clip_index(&self) -> usize {
        self.clip_pane
            .as_ref()
            .and_then(|id| self.state.panes.iter().position(|p| &p.instance_id == id))
            .unwrap_or(self.state.selected_pane)
    }

    fn binding_for(&self, state: &SceneState) -> Option<String> {
        let layout @ crate::workspace::Tile::Split { .. } = state.layout.as_ref()? else {
            return None;
        };
        self.state.layout.as_ref()?;
        let previous = &self.state.panes.get(self.clip_index())?.instance_id;
        if &state.panes.get(state.selected_pane)?.instance_id == previous {
            return None;
        }
        layout
            .ids()
            .into_iter()
            .any(|i| {
                state
                    .panes
                    .get(i)
                    .is_some_and(|p| &p.instance_id == previous)
            })
            .then(|| previous.clone())
    }

    pub fn as_clip(&self) -> Self {
        let mut clip = self.clone();
        if clip.state.layout.is_some() {
            let index = self.clip_index();
            if matches!(
                self.state.layout,
                Some(crate::workspace::Tile::Split { .. })
            ) {
                clip.preview = None;
                clip.preset = None;
            }
            clip.state.panes = vec![self.state.panes[index].clone()];
            clip.state.layout = Some(crate::workspace::Tile::Pane(0));
            clip.state.selected_pane = 0;
            clip.state.macros = self
                .state
                .macros
                .as_ref()
                .map(|m| m.for_panes(&clip.state.panes));
            clip.clip_pane = None;
        }
        clip
    }

    pub fn display_name(&self) -> String {
        format!(
            "{}{}",
            self.name,
            if self.preset.as_ref().is_some_and(|p| p.edited) {
                " (edited)"
            } else {
                ""
            }
        )
    }
}
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Book {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remote: Vec<crate::midi::remote::Assignment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launcher: Option<launcher::Launcher>,
    pub scenes: Vec<Scene>,
    /// Sorted occupied grid positions, parallel to scenes. Legacy books are dense.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    slots: Vec<usize>,
    pub active_scene: u64,
    /// Restore a launched clip without discarding a saved split layout.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub active_clip_only: bool,
    pub next_scene_id: u64,
    /// Imported media not currently referenced by saved scene settings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<crate::media::Resource>,
}
impl Book {
    pub fn new(state: SceneState) -> Self {
        Self {
            remote: vec![],
            launcher: None,
            scenes: vec![Scene {
                id: 1,
                name: "Scene 1".into(),
                note: String::new(),
                color: None,
                fade_seconds: None,
                launch: Default::default(),
                preset: None,
                preview: None,
                clip_pane: None,
                state,
            }],
            slots: Vec::new(),
            active_scene: 1,
            active_clip_only: false,
            next_scene_id: 2,
            media: Vec::new(),
        }
    }
    pub fn all_scenes(&self) -> impl Iterator<Item = &Scene> {
        self.scenes.iter().chain(
            self.launcher
                .iter()
                .flat_map(|l| &l.clips)
                .map(std::sync::Arc::as_ref),
        )
    }
    pub fn current(&self) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == self.active_scene)
    }
    pub fn current_mut(&mut self) -> Option<&mut Scene> {
        self.scenes.iter_mut().find(|s| s.id == self.active_scene)
    }
    pub fn store(&mut self, state: SceneState) {
        // Archive only resources no longer referenced by the new scene book.
        let previous = self.current().map(|scene| scene.state.clone());
        if let Some(scene) = self.scenes.iter_mut().find(|s| s.id == self.active_scene) {
            // A full layout is still available to the project and layout editor.
            // Only a split needs an explicit clip binding.
            scene.clip_pane = scene.binding_for(&state);
            scene.state = state;
        } else if self.scenes.is_empty() {
            let media = std::mem::take(&mut self.media);
            *self = Self::new(state);
            self.media = media;
        }
        if let Some(previous) = previous {
            for asset in crate::media::files::scene_assets(&previous) {
                crate::media::remember_asset(&mut self.media, asset.clone());
            }
            for image in crate::media::scene_images(&previous) {
                if !self
                    .scenes
                    .iter()
                    .any(|scene| crate::media::scene_images(&scene.state).any(|used| used == image))
                {
                    crate::media::remember(&mut self.media, image.clone());
                }
            }
            for (name, data) in crate::media::scene_files(&previous) {
                if !self.scenes.iter().any(|scene| {
                    crate::media::scene_files(&scene.state).any(|used| used == (name, data))
                }) {
                    crate::media::remember_file(&mut self.media, name, data);
                }
            }
        }
        self.media.retain(|resource| match resource {
            crate::media::Resource::Disk(_) => true,
            crate::media::Resource::Image(image) => !self
                .scenes
                .iter()
                .any(|scene| crate::media::scene_images(&scene.state).any(|used| used == image)),
            crate::media::Resource::File(file) => !self.scenes.iter().any(|scene| {
                crate::media::scene_files(&scene.state)
                    .any(|(name, data)| name == file.name && data == file.data)
            }),
        });
    }
    pub fn switch(&mut self, id: u64) -> Option<SceneState> {
        let state = self.scenes.iter().find(|s| s.id == id)?.state.clone();
        self.active_scene = id;
        Some(state)
    }
    pub fn slot_at(&self, index: usize) -> usize {
        self.slots.get(index).copied().unwrap_or(index)
    }
    pub fn slot_of(&self, id: u64) -> Option<usize> {
        self.scenes
            .iter()
            .position(|s| s.id == id)
            .map(|i| self.slot_at(i))
    }
    fn slot_index(&self, slot: usize) -> Result<usize, usize> {
        if self.slots.is_empty() {
            if slot < self.scenes.len() {
                Ok(slot)
            } else {
                Err(self.scenes.len())
            }
        } else {
            self.slots.binary_search(&slot)
        }
    }
    pub fn at_slot(&self, slot: usize) -> Option<&Scene> {
        self.scenes.get(self.slot_index(slot).ok()?)
    }
    pub fn free_slot(&self, start: usize) -> Option<usize> {
        (start..MAX_SCENES)
            .chain(0..start.min(MAX_SCENES))
            .find(|&slot| self.at_slot(slot).is_none())
    }
    fn materialize_slots(&mut self) {
        if self.slots.is_empty() {
            self.slots.extend(0..self.scenes.len());
        }
    }
    pub fn insert(&mut self, name: String, state: SceneState) -> Option<u64> {
        let slot = self.free_slot(0)?;
        self.insert_at(slot, name, state)
    }
    pub fn insert_at(&mut self, slot: usize, name: String, state: SceneState) -> Option<u64> {
        if slot >= MAX_SCENES || self.scenes.len() >= MAX_SCENES || !valid_name(&name) {
            return None;
        }
        let position = self.slot_index(slot).err()?;
        let next = self.next_scene_id.checked_add(1)?;
        let id = self.next_scene_id;
        self.next_scene_id = next;
        self.materialize_slots();
        self.slots.insert(position, slot);
        self.scenes.insert(
            position,
            Scene {
                id,
                name: name.trim().into(),
                note: String::new(),
                color: None,
                fade_seconds: None,
                launch: Default::default(),
                preset: None,
                preview: None,
                clip_pane: None,
                state,
            },
        );
        self.active_scene = id;
        Some(id)
    }
    pub fn rename(&mut self, id: u64, name: &str) {
        if valid_name(name)
            && let Some(scene) = self.scenes.iter_mut().find(|s| s.id == id)
        {
            scene.name = name.trim().into();
            scene.preset = None;
        }
    }
    pub fn remove(&mut self, id: u64) -> Option<SceneState> {
        if self.scenes.len() <= 1 {
            return None;
        }
        let i = self.scenes.iter().position(|s| s.id == id)?;
        self.materialize_slots();
        self.slots.remove(i);
        let removed = self.scenes.remove(i);
        crate::media::preserve_scene(&mut self.media, &removed.state);
        if self.active_scene == id {
            self.active_scene = self.scenes[i.min(self.scenes.len() - 1)].id;
            return self.current().map(|s| s.state.clone());
        }
        None
    }
    pub fn cycle(&self, step: isize) -> u64 {
        if self.scenes.is_empty() {
            return self.active_scene;
        }
        let i = self
            .scenes
            .iter()
            .position(|s| s.id == self.active_scene)
            .unwrap_or(0);
        self.scenes[(i as isize + step).rem_euclid(self.scenes.len() as isize) as usize].id
    }
    pub fn valid(&self) -> bool {
        let mut ids = std::collections::HashSet::new();
        !self.scenes.is_empty()
            && crate::midi::remote::valid(&self.remote)
            && self.launcher.as_ref().is_none_or(launcher::Launcher::valid)
            && self.media.len() <= crate::media::MAX_ASSETS
            && self.media.iter().all(crate::media::Resource::valid)
            && crate::media::files::valid_book(self)
            && self.scenes.len() <= MAX_SCENES
            && (self.slots.is_empty()
                || (self.slots.len() == self.scenes.len()
                    && self.slots.windows(2).all(|pair| pair[0] < pair[1])
                    && self.slots.last().is_some_and(|slot| *slot < MAX_SCENES)))
            && self.current().is_some()
            && self.scenes.iter().all(|s| {
                s.id > 0
                    && s.id < self.next_scene_id
                    && ids.insert(s.id)
                    && valid_name(&s.name)
                    && s.launch.valid()
                    && s.fade_seconds.is_none_or(|v| (0.0..=2.0).contains(&v))
                    && valid_note(&s.note)
                    && s.preset.as_ref().is_none_or(|p| p.id > 0)
                    && s.state.validate()
                    && s.clip_pane.as_ref().is_none_or(|id| {
                        s.state.layout.as_ref().is_some_and(|layout| {
                            layout
                                .ids()
                                .iter()
                                .any(|&i| &s.state.panes[i].instance_id == id)
                        })
                    })
                    && s.preview.as_ref().is_none_or(library::Preview::valid)
            })
    }
}
fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= 120 && !name.chars().any(char::is_control)
}
pub(crate) const MAX_NOTE_CHARS: usize = 2000;
pub(crate) fn valid_note(note: &str) -> bool {
    note.chars().count() <= MAX_NOTE_CHARS
        && !note
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
}
pub(crate) fn note_field(ui: &mut egui::Ui, note: &mut String) -> egui::Response {
    ui.label("Note (optional)");
    let response = ui.add(
        egui::TextEdit::multiline(note)
            .hint_text("Song title, artist, or a reminder…")
            .char_limit(MAX_NOTE_CHARS)
            .desired_rows(3)
            .desired_width(f32::INFINITY),
    );
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(egui::Id::new("preset-note-editor"), response.id));
    response
}

#[derive(Clone, Copy)]
pub enum ClipCommand {
    Rename,
    Delete,
    Copy,
    Cut,
    Duplicate,
    Paste,
    Color(Option<[u8; 3]>),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RowCommand {
    Drop { boundary: usize, copy: bool },
    SelectAll,
    Duplicate,
    Insert,
    Capture,
    Copy,
    Cut,
    Paste,
    MoveUp,
    MoveDown,
}
pub enum Action {
    Clip(u64, ClipCommand),
    Capture(Option<usize>, usize),
    Instrument(crate::modules::ModuleKind, usize),
    InstrumentPreset(String, usize),
    Launch(u64),
    Row(usize),
    EditRow(usize, RowCommand),
    SelectRow,
    AddRow,
    DeleteRow(usize),
    EditRowName(usize),
    RenameRow(usize, String),
    RowColor(usize, Option<[u8; 3]>),
    SelectTrack(usize),
    SetTrackPaneVisible(usize, bool),
    EditTrackName(usize),
    RenameTrack(String, String),
    TrackColor(usize, Option<[u8; 3]>),
    MoveTrack(usize, usize),
    DeleteTrack(usize),
    LaunchEmpty(usize),
    CopyTo(u64, usize),
    Master,
    Switch(u64),
    New,
    Duplicate,
    Rename(u64, String),
    RenameClip(u64, String),
    Move(u64, usize),
    NewAt(usize),
    PasteAt(usize),
    Delete(u64),

    Library,
    SavePreset,
}
#[derive(Default)]
pub struct Browser {
    rename: Option<(u64, String)>,
    focus_name: bool,
    last_change_check: Option<std::time::Instant>,
}
impl Browser {
    pub fn check_edits_due(&mut self) -> bool {
        let now = std::time::Instant::now();
        if self
            .last_change_check
            .is_some_and(|last| now.duration_since(last).as_millis() < 100)
        {
            return false;
        }
        self.last_change_check = Some(now);
        true
    }
    pub fn rename_current(&mut self, book: &Book) {
        if let Some(scene) = book.current() {
            self.rename = Some((scene.id, scene.name.clone()));
            self.focus_name = true;
        }
    }
    pub fn dialog_open(&self) -> bool {
        self.rename.is_some()
    }

    pub fn dialogs(&mut self, ctx: &egui::Context) -> Option<Action> {
        let mut action = None;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.rename = None;
            return None;
        }
        let mut close = false;
        if let Some((id, name)) = &mut self.rename {
            egui::Window::new("Rename scene")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    let mut output = egui::TextEdit::singleline(name).show(ui);
                    let field = output.response;
                    if std::mem::take(&mut self.focus_name) {
                        field.request_focus();
                        output
                            .state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(name.chars().count()),
                            )));
                        output.state.store(ui.ctx(), field.id);
                    }
                    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        if (ui
                            .add_enabled(valid_name(name), egui::Button::new("Rename"))
                            .clicked()
                            || enter)
                            && valid_name(name)
                        {
                            action = Some(Action::Rename(*id, name.clone()));
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
        }
        if close {
            self.rename = None;
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        modules::{ModuleKind, ModulePane},
        project::Project,
        workspace::Tile,
    };
    fn state() -> SceneState {
        SceneState {
            background: Default::default(),
            macros: None,
            signals: Default::default(),
            panes: vec![ModulePane::new(ModuleKind::Flux).snapshot()],
            layout: Some(Tile::Pane(0)),
            selected_pane: 0,
            analysis: Default::default(),
        }
    }
    fn json(value: &impl Serialize) -> serde_json::Value {
        serde_json::to_value(value).unwrap()
    }
    #[test]
    fn scene_changes_are_independent_and_duplicate_keeps_mappings() {
        let mut first = state();
        let id = first.signals.add(crate::signals::Method::Lfo).unwrap();
        let bank = &mut first.panes[0].macros.as_mut().unwrap().banks[ModuleKind::Flux as usize];
        bank[0].signal = Some(id);
        bank[0].depth = 0.42;
        let mut book = Book::new(first.clone());
        let second = book.insert("Drop".into(), first.clone()).unwrap();
        let mut edit = book.current().unwrap().state.clone();
        edit.signals.channels[0].name = "Drop LFO".into();
        edit.signals.channels[0].smoothing_ms = 250.0;
        edit.panes[0].macros.as_mut().unwrap().banks[ModuleKind::Flux as usize][0].depth = -0.8;
        book.store(edit.clone());
        assert_eq!(json(&book.switch(1).unwrap()), json(&first));
        assert_eq!(json(&book.switch(second).unwrap()), json(&edit));
        assert_eq!(book.current().unwrap().state.signals.channels.len(), 1);
    }
    #[test]
    fn reordering_and_deleting_keep_active_identity_and_last_scene() {
        let mut book = Book::new(state());
        let second = book.insert("Build".into(), state()).unwrap();
        let third = book.insert("Drop".into(), state()).unwrap();
        library::reorder(&mut book.scenes, third, 0);
        assert_eq!(book.active_scene, third);
        assert_eq!(
            book.scenes.iter().map(|s| s.id).collect::<Vec<_>>(),
            vec![third, 1, second]
        );
        assert_eq!(book.cycle(-1), second);
        assert!(book.remove(second).is_none());
        assert_eq!(book.active_scene, third);
        assert!(book.remove(third).is_some());
        assert_eq!(book.active_scene, 1);
        assert!(book.remove(1).is_none());
        assert!(book.valid());
        book.rename(1, "");
        assert_eq!(book.current().unwrap().name, "Scene 1");
    }
    #[test]
    fn v1_project_migrates_to_one_scene_and_v2_keeps_all_scenes() {
        let mut old = json(&state());
        old["format"] = "symphos-project".into();
        old["version"] = 1.into();
        let mut project = Project::decode(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(project.scenes.scenes.len(), 1);
        assert_eq!(json(&project.scenes.current().unwrap().state), {
            let mut v = old.clone();
            v.as_object_mut().unwrap().remove("format");
            v.as_object_mut().unwrap().remove("version");
            v
        });
        let id = project.scenes.insert("Finale".into(), state()).unwrap();
        let path = std::env::temp_dir().join(format!("symphos-scenes-{}.json", std::process::id()));
        project.save(&path).unwrap();
        let loaded = Project::open(&path).unwrap();
        assert_eq!(json(&loaded), json(&project));
        assert_eq!(loaded.scenes.active_scene, id);
        let _ = std::fs::remove_file(path);
    }
    #[test]
    fn sparse_slots_survive_save_load_and_legacy_books_keep_their_order() {
        let mut book = Book::new(state());
        book.insert("Second".into(), state()).unwrap();
        book.insert("Third".into(), state()).unwrap();
        let mut legacy = json(&book);
        legacy.as_object_mut().unwrap().remove("slots");
        let mut book: Book = serde_json::from_value(legacy).unwrap();
        assert!(book.valid());
        assert_eq!(book.slot_of(3), Some(2));
        book.remove(2);
        assert!(book.at_slot(1).is_none());
        assert_eq!(book.slot_of(3), Some(2));
        book.slots[1] = 63; // A sparse legacy project with its third scene on the final pad.
        book.insert_at(27, "Middle".into(), state()).unwrap();
        assert_eq!(book.slot_of(3), Some(63));
        assert!(book.insert_at(27, "Collision".into(), state()).is_none());
        let project = Project {
            format: "symphos-project".into(),
            version: 2,
            scenes: book,
        };
        let loaded = Project::decode(&serde_json::to_vec(&project).unwrap()).unwrap();
        assert_eq!(loaded.scenes.slot_of(3), Some(63));
        assert_eq!(loaded.scenes.slot_of(4), Some(27));
        assert!(loaded.scenes.at_slot(1).is_none());
        assert_eq!(loaded.scenes.cycle(1), 3);
        for slots in [vec![0, 1], vec![0, 1, 1], vec![0, 5, 4], vec![0, 1, 64]] {
            let mut malformed = loaded.scenes.clone();
            malformed.slots = slots;
            assert!(!malformed.valid());
        }
    }

    #[test]
    fn invalid_scene_sets_are_rejected_without_accepting_partial_projects() {
        let base = Project {
            format: "symphos-project".into(),
            version: 2,
            scenes: Book::new(state()),
        };
        for mutation in 0..6 {
            let mut p = base.clone();
            match mutation {
                0 => p.scenes.scenes.clear(),
                1 => p.scenes.active_scene = 999,
                2 => p.scenes.scenes.push(p.scenes.scenes[0].clone()),
                3 => p.scenes.next_scene_id = 1,
                4 => p.scenes.scenes[0].name = "\n".into(),
                _ => p.scenes.scenes[0].state.panes.clear(),
            }
            assert!(Project::decode(&serde_json::to_vec(&p).unwrap()).is_err());
        }
        let mut unknown = json(&base);
        unknown["version"] = 999.into();
        assert!(Project::decode(&serde_json::to_vec(&unknown).unwrap()).is_err());
    }
    #[test]
    fn scene_limit_and_invalid_names_leave_the_book_unchanged() {
        let mut book = Book::new(state());
        assert!(book.insert(" ".into(), state()).is_none());
        for i in 1..MAX_SCENES {
            assert!(book.insert(format!("Scene {i}"), state()).is_some());
        }
        let before = json(&book);
        assert!(book.insert("One more".into(), state()).is_none());
        assert_eq!(json(&book), before);
        assert!(book.valid());
    }
}

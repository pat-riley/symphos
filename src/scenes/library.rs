//! Full-scene presets and their management view. Device and GUI preferences stay local.
use super::{Book, Scene, valid_name};
use crate::{help::HoverHelp, project::SceneState};
use egui::{Rect, Vec2};
mod view;
use super::launcher::{Launcher, col, row};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};
pub(crate) use view::{TrackColumns, TrackHeader};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Preview {
    width: usize,
    height: usize,
    rgb: std::sync::Arc<[u8]>,
}
impl Preview {
    pub fn valid(&self) -> bool {
        self.width > 0
            && self.width <= 240
            && self.height > 0
            && self.height <= 135
            && self.rgb.len() == self.width * self.height * 3
    }
    pub fn capture(image: &egui::ColorImage, rect: Rect, scale: f32) -> Option<Self> {
        let min = (rect.min.to_vec2() * scale).max(Vec2::ZERO);
        let max = (rect.max.to_vec2() * scale)
            .min(egui::vec2(image.size[0] as f32, image.size[1] as f32));
        let size = max - min;
        if size.x < 1.0 || size.y < 1.0 {
            return None;
        }
        let factor = (240.0 / size.x).min(135.0 / size.y).min(1.0);
        let width = (size.x * factor).round().max(1.0) as usize;
        let height = (size.y * factor).round().max(1.0) as usize;
        let mut rgb = Vec::with_capacity(width * height * 3);
        for y in 0..height {
            for x in 0..width {
                let px = (min.x + (x as f32 + 0.5) * size.x / width as f32) as usize;
                let py = (min.y + (y as f32 + 0.5) * size.y / height as f32) as usize;
                let c = image[(px.min(image.size[0] - 1), py.min(image.size[1] - 1))];
                rgb.extend_from_slice(&[c.r(), c.g(), c.b()]);
            }
        }
        Some(Self {
            width,
            height,
            rgb: rgb.into(),
        })
    }
    pub(crate) fn image(&self) -> egui::ColorImage {
        egui::ColorImage::from_rgb([self.width, self.height], &self.rgb)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Presets {
    version: u32,
    pub entries: Vec<Scene>,
    next_id: u64,
}
impl Default for Presets {
    fn default() -> Self {
        Self {
            version: 1,
            entries: Vec::new(),
            next_id: 1,
        }
    }
}
impl Presets {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let path = dir.join("scene-presets.json");
        if !path.exists() {
            return Ok(Self::default());
        }
        if std::fs::metadata(&path).map_err(|e| e.to_string())?.len()
            > super::MAX_DOCUMENT_BYTES as u64
        {
            return Err(
                "Scene preset library exceeds the 64 MB limit. Original file preserved.".into(),
            );
        }
        let library: Self =
            serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if !library.valid() {
            return Err("Invalid scene preset library. Original file preserved.".into());
        }
        Ok(library)
    }
    fn valid(&self) -> bool {
        let mut ids = std::collections::HashSet::new();
        self.version == 1
            && self.entries.len() <= 256
            && self.next_id > 0
            && self.entries.iter().all(|s| {
                s.id > 0
                    && s.id < self.next_id
                    && ids.insert(s.id)
                    && valid_name(&s.name)
                    && s.launch.valid()
                    && s.fade_seconds.is_none_or(|v| (0.0..=2.0).contains(&v))
                    && super::valid_note(&s.note)
                    && s.state.validate()
                    && s.preview.as_ref().is_none_or(Preview::valid)
            })
    }
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        if !self.valid() {
            return Err("Invalid scene preset; no file was changed.".into());
        }
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        if bytes.len() > super::MAX_DOCUMENT_BYTES {
            return Err("Scene preset library exceeds the 64 MB limit.".into());
        }
        crate::workspace::atomic_write(&dir.join("scene-presets.json"), &bytes)
            .map_err(|e| e.to_string())
    }
    pub fn insert(
        &mut self,
        name: String,
        state: SceneState,
        preview: Option<Preview>,
    ) -> Result<u64, String> {
        if !valid_name(&name) || self.entries.len() >= 256 {
            return Err("Enter a short name. The library supports up to 256 presets.".into());
        }
        let next = self
            .next_id
            .checked_add(1)
            .ok_or("Preset ID limit reached")?;
        let id = self.next_id;
        self.next_id = next;
        self.entries.push(Scene {
            id,
            name: name.trim().into(),
            note: String::new(),
            color: None,
            fade_seconds: None,
            launch: Default::default(),
            preset: None,
            clip_pane: None,
            state,
            preview,
        });
        Ok(id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Selection {
    Scene(u64),
    Preset(u64),
}
#[derive(Clone, Copy)]
pub enum CapturePurpose {
    Thumbnail,
    Open,
    Save,
    Refresh,
}
pub struct Capture {
    pub purpose: CapturePurpose,
    pub scene: u64,
    pub rect: Rect,
    pub scale: f32,
    pub started: std::time::Instant,
}
pub enum Command {
    Factory(usize),
    New,
    Load(Selection),
    Duplicate(Selection),
    Rename(Selection, String),
    Delete(Selection),
    Reorder(Selection, usize),
    Save(String, String),
    Refresh,
}
#[derive(Default, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub(crate) enum GridView {
    #[default]
    Text,
    Thumbnails,
    Live,
}
impl Scene {
    pub(crate) fn clip_color(&self, track: egui::Color32) -> egui::Color32 {
        self.color
            .map_or(track, |[r, g, b]| egui::Color32::from_rgb(r, g, b))
    }
}
enum Dialog {
    Save(String, String),
    Rename(Selection, String),
    Delete(Selection, String),
}
/// Independent of the playing scene. IDs survive moves, the range anchor is a grid slot.
#[derive(Default)]
pub(crate) struct ClipSelection {
    pub ids: Vec<u64>,
    anchor: Option<usize>,
}
impl ClipSelection {
    pub fn single(&mut self, book: &Launcher, slot: usize) {
        self.anchor = Some(slot);
        self.ids.clear();
        if let Some(scene) = book.at_slot(slot) {
            self.ids.push(scene.id);
        }
    }
    pub fn toggle(&mut self, book: &Launcher, slot: usize) {
        if let Some(scene) = book.at_slot(slot) {
            self.anchor = Some(slot);
            if self.ids.contains(&scene.id) {
                self.ids.retain(|&id| id != scene.id);
            } else {
                self.ids.push(scene.id);
            }
        }
    }
    pub fn range(&mut self, book: &Launcher, slot: usize, add: bool) {
        let start = *self.anchor.get_or_insert(slot);
        if !add {
            self.ids.clear();
        }
        for pos in start.min(slot)..=start.max(slot) {
            if (col(start).min(col(slot))..=col(start).max(col(slot))).contains(&col(pos))
                && (row(start).min(row(slot))..=row(start).max(row(slot))).contains(&row(pos))
                && let Some(scene) = book.at_slot(pos)
                && !self.ids.contains(&scene.id)
            {
                self.ids.push(scene.id);
            }
        }
    }
    pub fn all(&mut self, book: &Launcher) {
        self.ids = book.clips.iter().map(|s| s.id).collect();
        self.anchor = Some(0);
    }
    pub fn targets(&self, book: &Launcher, id: u64) -> Vec<u64> {
        if !self.ids.contains(&id) {
            return vec![id];
        }
        book.clips
            .iter()
            .filter(|s| self.ids.contains(&s.id))
            .map(|s| s.id)
            .collect()
    }
}
#[derive(Debug, PartialEq, Eq, Hash)]
enum NameTarget {
    Clip(u64),
    Row(usize),
    Track(String),
}
struct NameEdit {
    target: NameTarget,
    draft: String,
    focus: bool,
}
/// Sorted Master row indices, independent of the currently playing clips.
#[derive(Clone, Default)]
pub(crate) struct RowSelection {
    pub rows: Vec<usize>,
    anchor: Option<usize>,
}
impl RowSelection {
    pub fn set(&mut self, rows: Vec<usize>, focus: usize) {
        self.rows = rows;
        self.anchor = Some(focus);
    }
    pub fn extend(&mut self, from: usize, to: usize) {
        let anchor = *self.anchor.get_or_insert(from);
        self.rows = (anchor.min(to)..=anchor.max(to)).collect();
    }
    fn toggle(&mut self, r: usize) -> Option<usize> {
        let focus = match self.rows.binary_search(&r) {
            Ok(i) => {
                self.rows.remove(i);
                self.rows.get(i).or_else(|| self.rows.last()).copied()
            }
            Err(i) => {
                self.rows.insert(i, r);
                Some(r)
            }
        };
        self.anchor = focus;
        focus
    }
    pub fn targets(&self, row: usize) -> Vec<usize> {
        if self.rows.contains(&row) {
            self.rows.clone()
        } else {
            vec![row]
        }
    }
}

#[derive(Default)]
pub struct Library {
    pub(crate) queued: Vec<usize>,
    pub(crate) queued_row: Option<usize>,
    name_edit: Option<NameEdit>,
    pub(crate) view: GridView,
    pub(crate) focus: Option<(usize, egui::Id)>,
    pub(crate) row_focus: Option<(usize, egui::Id)>,
    pub(crate) reveal_row: Option<usize>,
    pub(crate) row_selection: RowSelection,
    pub(crate) row_clipboard: Option<Vec<super::launcher::RowCopy>>,
    pub(crate) track_focus: Option<(String, egui::Id)>,
    pub(crate) reveal: Option<usize>,
    pub(crate) dragged_kind: Option<crate::modules::ModuleKind>,
    pub(crate) clipboard: Vec<(usize, Scene)>,
    pub(crate) clips: ClipSelection,
    pub(crate) visible: Vec<u64>,
    pub(crate) hovered: Option<u64>,
    pub(crate) images: HashMap<u64, (egui::TextureId, [u32; 2])>,
    pub open: bool,
    pub presets: Presets,
    pub selection: Option<Selection>,
    pub capture: Option<Capture>,
    pub canvas: Option<Rect>,
    pub notice: Option<String>,
    pub load_failed: bool,
    loaded: bool,
    preset_tab: bool,
    factory_tab: bool,
    list_view: bool,
    view_path: Option<std::path::PathBuf>,
    query: String,
    dialog: Option<Dialog>,
    focus_dialog: bool,
    last_suggested_name: Option<String>,
    textures: HashMap<Selection, PreviewTexture>,
}
struct PreviewTexture {
    rgb: std::sync::Arc<[u8]>,
    width: usize,
    height: usize,
    handle: egui::TextureHandle,
}
impl PreviewTexture {
    fn matches(&self, preview: &Preview) -> bool {
        self.width == preview.width
            && self.height == preview.height
            && std::sync::Arc::ptr_eq(&self.rgb, &preview.rgb)
    }
}
impl Library {
    pub(crate) fn clear_rows(&mut self) {
        self.row_focus = None;
        self.reveal_row = None;
        self.row_selection = Default::default();
    }
    pub fn select_saved(&mut self, id: u64) {
        self.factory_tab = false;
        self.preset_tab = true;
        self.query.clear();
        self.selection = Some(Selection::Preset(id));
    }
    pub fn ensure_loaded(&mut self, dir: &Path) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Ok(bytes) = std::fs::read(dir.join("launcher-view.json"))
            && let Ok(view) = serde_json::from_slice(&bytes)
        {
            self.view = view;
        }
        self.view_path = Some(dir.join("scene-library-view.json"));
        self.list_view = self
            .view_path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<bool>(&b).ok())
            .unwrap_or(false);
        match Presets::load(dir) {
            Ok(p) => self.presets = p,
            Err(e) => {
                self.notice = Some(e);
                self.load_failed = true;
            }
        }
    }
    pub(crate) fn can_paste(&self, book: &Launcher) -> bool {
        !self.clipboard.is_empty()
            && book.clips.len() + self.clipboard.len() <= super::launcher::CELLS
    }
    pub fn busy(&self) -> bool {
        self.open
            || self.dialog.is_some()
            || self
                .capture
                .as_ref()
                .is_some_and(|c| !matches!(c.purpose, CapturePurpose::Thumbnail))
    }
    fn prune_textures(&mut self, book: &Book) {
        self.textures.retain(|key, _| match key {
            Selection::Scene(id) => book
                .scenes
                .iter()
                .any(|s| s.id == *id && s.preview.is_some()),
            Selection::Preset(id) => self
                .presets
                .entries
                .iter()
                .any(|s| s.id == *id && s.preview.is_some()),
        });
    }
    pub fn invalidate(&mut self, item: Selection) {
        self.textures.remove(&item);
    }
    pub fn open(&mut self, book: &Book) {
        self.open = true;
        self.query.clear();
        let preset = book.current().and_then(|s| {
            s.preset.as_ref().and_then(|link| {
                self.presets
                    .entries
                    .iter()
                    .find(|p| p.id == link.id && p.name == s.name)
            })
        });
        self.factory_tab = false;
        self.preset_tab = preset.is_some();
        self.selection = Some(preset.map_or(Selection::Scene(book.active_scene), |p| {
            Selection::Preset(p.id)
        }));
    }
    pub fn save_dialog(&mut self, book: &Book) {
        let name = super::names::suggest(book, &self.presets, self.last_suggested_name.as_deref());
        self.last_suggested_name = Some(name.clone());
        self.dialog = Some(Dialog::Save(
            name,
            book.current().map_or_else(String::new, |s| s.note.clone()),
        ));
        self.focus_dialog = true;
    }
    pub fn finish_dialog(&mut self) {
        self.dialog = None;
    }
    pub(crate) fn remap_columns(&mut self, destination: &[usize; super::launcher::COLS]) {
        let remap = |slot| super::launcher::cell(destination[col(slot)], row(slot));
        self.clips.anchor = self.clips.anchor.map(remap);
        self.reveal = self.reveal.map(remap);
        // Widget IDs for slots are positional. A stale focus could delete the
        // clip now occupying the source slot.
        self.focus = None;
        self.track_focus = None;
    }
    pub(crate) fn rename_clip(&mut self, scene: &Scene) {
        self.name_edit = Some(NameEdit {
            target: NameTarget::Clip(scene.id),
            draft: scene.name.clone(),
            focus: true,
        });
    }
    pub(crate) fn rename_row(&mut self, row: usize, name: &str) {
        self.name_edit = Some(NameEdit {
            target: NameTarget::Row(row),
            draft: name.into(),
            focus: true,
        });
    }
    pub(crate) fn rename_track(&mut self, pane: &str, name: &str) {
        self.name_edit = Some(NameEdit {
            target: NameTarget::Track(pane.into()),
            draft: name.into(),
            focus: true,
        });
    }
    pub(crate) fn editing_name(&self) -> bool {
        self.name_edit.is_some()
    }
    pub(crate) fn cancel_name_edit(&mut self) {
        self.name_edit = None;
    }
    pub fn reset_project(&mut self) {
        self.cancel_name_edit();
        self.reveal_row = None;
        self.row_clipboard = None;
        self.clear_rows();
        self.open = false;
        self.selection = None;
        self.capture = None;
        self.dialog = None;
        self.textures
            .retain(|k, _| matches!(k, Selection::Preset(_)));
    }
    pub fn dialogs(&mut self, ctx: &egui::Context) -> Option<Command> {
        let mut command = None;
        let mut cancel = false;
        let Some(dialog) = &mut self.dialog else {
            return None;
        };
        let can_save =
            matches!(dialog, Dialog::Rename(Selection::Scene(_), _)) || !self.load_failed;
        let title = if matches!(dialog, Dialog::Save(_, _)) {
            "Save scene preset"
        } else {
            "Rename scene"
        };
        crate::workspace_ui::modal(ctx, egui::Id::new("scene-library-dialog")).show(ctx, |ui| {
            ui.set_width(340.0);
            match dialog {
                Dialog::Save(_, _) | Dialog::Rename(_, _) => {
                    ui.heading(title);
                    if matches!(dialog, Dialog::Save(_, _)) {
                        ui.small("Creates a new preset. Earlier saves stay in Saved scenes.");
                    }
                    let name = match dialog {
                        Dialog::Save(name, _) | Dialog::Rename(_, name) => name,
                        _ => unreachable!(),
                    };
                    ui.label("Name");
                    let field =
                        ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY));
                    if self.focus_dialog {
                        field.request_focus();
                        self.focus_dialog = false;
                    }
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let valid = valid_name(name);
                    if !valid {
                        ui.small("Enter a short name, without line breaks.");
                    }
                    let (note_valid, editing_note) = match dialog {
                        Dialog::Save(_, note) => {
                            let response = super::note_field(ui, note);
                            (super::valid_note(note), response.has_focus())
                        }
                        _ => (true, false),
                    };
                    let valid = valid && note_valid;
                    let enter = enter && !editing_note;
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(valid && can_save, egui::Button::new("Save"))
                            .clicked()
                            || (enter && valid && can_save)
                        {
                            command = Some(match dialog {
                                Dialog::Save(name, note) => {
                                    Command::Save(name.clone(), note.trim().into())
                                }
                                Dialog::Rename(key, name) => Command::Rename(*key, name.clone()),
                                _ => unreachable!(),
                            });
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                }
                Dialog::Delete(key, name) => {
                    ui.heading("Delete this scene preset?");
                    ui.label(format!("Remove “{name}” from your preset library?"));
                    ui.horizontal(|ui| {
                        if ui.button("Delete").clicked() {
                            command = Some(Command::Delete(*key));
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                }
            }
            if let Some(notice) = &self.notice {
                ui.label(notice);
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                cancel = true;
            }
        });
        if cancel {
            self.dialog = None;
        }
        command
    }
}

pub fn reorder(entries: &mut Vec<Scene>, id: u64, insertion: usize) {
    if let Some(from) = entries.iter().position(|s| s.id == id) {
        let insertion = insertion.min(entries.len());
        let to = insertion.saturating_sub(usize::from(from < insertion));
        let entry = entries.remove(from);
        entries.insert(to, entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;
    fn state() -> SceneState {
        SceneState {
            background: Default::default(),
            macros: Some(Default::default()),
            signals: Default::default(),
            panes: vec![
                crate::modules::ModulePane::new(crate::modules::ModuleKind::Flux).snapshot(),
            ],
            layout: Some(crate::workspace::Tile::Pane(0)),
            selected_pane: 0,
            analysis: Default::default(),
        }
    }

    #[test]
    fn save_dialog_prefills_three_words_regenerates_and_accepts_enter() {
        let book = Book::new(state());
        let mut library = Library::default();
        library.save_dialog(&book);
        let first = match &library.dialog {
            Some(Dialog::Save(name, _)) => name.clone(),
            _ => panic!(),
        };
        assert_eq!(first.split_whitespace().count(), 3);
        library
            .presets
            .insert(first.clone(), state(), None)
            .unwrap();
        library.finish_dialog();
        library.save_dialog(&book);
        let second = match &library.dialog {
            Some(Dialog::Save(name, _)) => name.clone(),
            _ => panic!(),
        };
        assert_ne!(first, second);
        assert_eq!(second.split_whitespace().count(), 3);
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            library.dialogs(ui.ctx());
        });
        out.textures_delta.clear();
        let mut command = None;
        let mut out = ctx.run_ui(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| {
                command = library.dialogs(ui.ctx());
            },
        );
        out.textures_delta.clear();
        assert!(matches!(command, Some(Command::Save(name, _)) if name == second));
    }
    #[test]
    fn save_dialog_carries_optional_song_note_and_notes_remain_backward_compatible() {
        let mut book = Book::new(state());
        book.current_mut().unwrap().note = "Artist — Song title\nSecond verse".into();
        let mut library = Library::default();
        library.save_dialog(&book);
        assert!(
            matches!(&library.dialog, Some(Dialog::Save(_, note)) if note == "Artist — Song title\nSecond verse")
        );
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            library.dialogs(ui.ctx());
        });
        out.textures_delta.clear();
        let mut command = None;
        let mut out = ctx.run_ui(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| {
                command = library.dialogs(ui.ctx());
            },
        );
        out.textures_delta.clear();
        assert!(
            matches!(command, Some(Command::Save(_, note)) if note == "Artist — Song title\nSecond verse")
        );
        let mut legacy = serde_json::to_value(&book).unwrap();
        legacy["scenes"][0].as_object_mut().unwrap().remove("note");
        let loaded: Book = serde_json::from_value(legacy).unwrap();
        assert!(loaded.current().unwrap().note.is_empty());
        assert!(loaded.valid());
        assert!(super::super::valid_note("Track one\nTrack two"));
        assert!(!super::super::valid_note("Invalid\0note"));
        assert!(!super::super::valid_note(
            &"a".repeat(super::super::MAX_NOTE_CHARS + 1)
        ));
    }

    #[test]
    fn enter_in_optional_note_adds_a_line_instead_of_saving_the_scene() {
        let book = Book::new(state());
        let mut library = Library::default();
        library.save_dialog(&book);
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            library.dialogs(ui.ctx());
        });
        out.textures_delta.clear();
        let note_id = ctx
            .data(|d| d.get_temp::<egui::Id>(egui::Id::new("preset-note-editor")))
            .unwrap();
        ctx.memory_mut(|m| m.request_focus(note_id));
        let mut command = None;
        let mut out = ctx.run_ui(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| {
                command = library.dialogs(ui.ctx());
            },
        );
        out.textures_delta.clear();
        assert!(command.is_none());
        assert!(matches!(&library.dialog, Some(Dialog::Save(_, note)) if note.contains('\n')));
    }

    #[test]
    fn presets_roundtrip_complete_scene_and_reject_corrupt_library_without_rewriting() {
        let dir =
            std::env::temp_dir().join(format!("symphos-scene-presets-{}", std::process::id()));
        let mut state = state();
        state.signals.add(crate::signals::Method::Lfo).unwrap();
        let mut library = Presets::default();
        let image = egui::ColorImage::filled([10, 10], Color32::RED);
        let preview = Preview::capture(
            &image,
            Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(10.0, 10.0)),
            1.0,
        )
        .unwrap();
        library
            .insert("Full setup".into(), state.clone(), Some(preview))
            .unwrap();
        library.save(&dir).unwrap();
        let restored = Presets::load(&dir).unwrap();
        assert_eq!(
            serde_json::to_value(&restored.entries[0].state).unwrap(),
            serde_json::to_value(state).unwrap()
        );
        assert_eq!(
            restored.entries[0].preview.as_ref().unwrap().rgb[0..3],
            [255, 0, 0]
        );
        std::fs::write(dir.join("scene-presets.json"), b"broken").unwrap();
        assert!(Presets::load(&dir).is_err());
        assert_eq!(
            std::fs::read(dir.join("scene-presets.json")).unwrap(),
            b"broken"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn preview_crop_excludes_chrome_and_preserves_aspect_ratio() {
        let mut image = egui::ColorImage::filled([800, 600], Color32::RED);
        for y in 100..500 {
            for x in 100..700 {
                image[(x, y)] = Color32::BLUE;
            }
        }
        let preview = Preview::capture(
            &image,
            Rect::from_min_max(egui::pos2(50.0, 50.0), egui::pos2(350.0, 250.0)),
            2.0,
        )
        .unwrap();
        assert!(preview.valid());
        assert_eq!((preview.width, preview.height), (203, 135));
        assert!(
            preview
                .rgb
                .as_chunks::<3>()
                .0
                .iter()
                .all(|c| *c == [0, 0, 255])
        );
        assert!(Preview::capture(&image, Rect::NOTHING, 1.0).is_none());
    }
    #[test]
    fn scene_preview_cache_refreshes_changed_previews_and_releases_removed_ones() {
        let mut book = Book::new(state());
        let scene = book.active_scene;
        let key = Selection::Scene(scene);
        let preview = |color| {
            Preview::capture(
                &egui::ColorImage::filled([10, 10], color),
                Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(10.0, 10.0)),
                1.0,
            )
            .unwrap()
        };
        let original = preview(Color32::RED);
        book.current_mut().unwrap().preview = Some(original.clone());
        let ctx = egui::Context::default();
        let mut library = Library {
            view: GridView::Thumbnails,
            ..Default::default()
        };
        let render = |library: &mut Library, book: &Book| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 300.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let grid = Launcher::from_book(book, &book.current().unwrap().state);
                    let h = TrackHeader {
                        visible: true,
                        pane: Some(0),
                        frozen: false,
                        name: "Lead".into(),
                        color: Color32::WHITE,
                    };
                    library.launch_grid(ui, &grid, &[h], Color32::GRAY, true);
                },
            );
            output.textures_delta.clear();
        };
        render(&mut library, &book);
        assert!(library.textures[&key].matches(&original));
        let first = library.textures[&key].handle.id();
        render(&mut library, &book);
        assert_eq!(library.textures[&key].handle.id(), first);

        let replacement = preview(Color32::GREEN);
        book.current_mut().unwrap().preview = Some(replacement.clone());
        render(&mut library, &book);
        assert!(library.textures[&key].matches(&replacement));
        assert_ne!(library.textures[&key].handle.id(), first);

        book.current_mut().unwrap().preview = None;
        render(&mut library, &book);
        assert!(!library.textures.contains_key(&key));
    }
    #[test]
    fn card_click_selects_without_loading_and_drag_emits_insertion() {
        let mut book = Book::new(state());
        let second = book.insert("Second".into(), state()).unwrap();
        book.insert("Third".into(), state()).unwrap();
        let active = book.active_scene;
        let mut library = Library::default();
        library.open(&book);
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let mut render = |library: &mut Library, events: Vec<egui::Event>| {
            time += 0.05;
            let mut result = None;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 700.0),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    result = library.show(ui, ui.max_rect(), &book);
                },
            );
            output.textures_delta.clear();
            result
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        render(&mut library, vec![]);
        let second_pos = item_rect(&ctx, Selection::Scene(second)).center();
        render(
            &mut library,
            vec![
                egui::Event::PointerMoved(second_pos),
                button(second_pos, true),
            ],
        );
        assert!(render(&mut library, vec![button(second_pos, false)]).is_none());
        assert!(library.selection == Some(Selection::Scene(second)));
        assert_eq!(book.active_scene, active);
        let from = item_rect(&ctx, Selection::Scene(1)).center();
        let third = item_rect(&ctx, Selection::Scene(3));
        let to = third.left_center() + egui::vec2(20.0, 0.0);
        render(
            &mut library,
            vec![egui::Event::PointerMoved(from), button(from, true)],
        );
        render(
            &mut library,
            vec![egui::Event::PointerMoved(from + egui::vec2(20.0, 0.0))],
        );
        assert!(egui::DragAndDrop::has_payload_of_type::<Selection>(&ctx));
        render(&mut library, vec![egui::Event::PointerMoved(to)]);
        assert!(matches!(
            render(&mut library, vec![button(to, false)]),
            Some(Command::Reorder(Selection::Scene(1), 2))
        ));
    }

    fn item_rect(ctx: &egui::Context, key: Selection) -> Rect {
        ctx.data(|d| {
            d.get_temp::<Rect>(egui::Id::new(("library-item-rect", key)))
                .unwrap()
        })
    }
    #[test]
    fn both_views_select_then_double_click_load_and_list_drag_uses_vertical_order() {
        for list in [false, true] {
            let mut book = Book::new(state());
            let second = book.insert("Second".into(), state()).unwrap();
            book.insert("Third".into(), state()).unwrap();
            let mut library = Library {
                list_view: list,
                ..Default::default()
            };
            library.open(&book);
            let ctx = egui::Context::default();
            let mut time = 0.0;
            let mut render = |library: &mut Library, events: Vec<egui::Event>| {
                time += 0.05;
                let mut result = None;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1000.0, 700.0),
                        )),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        result = library.show(ui, ui.max_rect(), &book);
                    },
                );
                output.textures_delta.clear();
                result
            };
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            render(&mut library, vec![]);
            let pos = item_rect(&ctx, Selection::Scene(second)).center();
            render(
                &mut library,
                vec![egui::Event::PointerMoved(pos), button(pos, true)],
            );
            assert!(render(&mut library, vec![button(pos, false)]).is_none());
            assert!(library.selection == Some(Selection::Scene(second)));
            render(&mut library, vec![button(pos, true)]);
            assert!(
                matches!(render(&mut library,vec![button(pos,false)]),Some(Command::Load(Selection::Scene(id))) if id == second)
            );
            if list {
                for _ in 0..10 {
                    render(&mut library, vec![]);
                }
                let from = item_rect(&ctx, Selection::Scene(1)).center();
                let to = item_rect(&ctx, Selection::Scene(3)).center() - egui::vec2(0.0, 12.0);
                render(
                    &mut library,
                    vec![egui::Event::PointerMoved(from), button(from, true)],
                );
                render(
                    &mut library,
                    vec![egui::Event::PointerMoved(from + egui::vec2(0.0, 15.0))],
                );
                assert!(egui::DragAndDrop::has_payload_of_type::<Selection>(&ctx));
                render(&mut library, vec![egui::Event::PointerMoved(to)]);
                assert!(matches!(
                    render(&mut library, vec![button(to, false)]),
                    Some(Command::Reorder(Selection::Scene(1), 2))
                ));
            }
        }
    }

    #[test]
    fn list_view_preference_is_local_and_survives_reopening() {
        let dir = std::env::temp_dir().join(format!("symphos-library-view-{}", std::process::id()));
        crate::workspace::atomic_write(&dir.join("scene-library-view.json"), b"true").unwrap();
        let mut library = Library::default();
        library.ensure_loaded(&dir);
        assert!(library.list_view);
        library.open(&Book::new(state()));
        assert!(library.list_view);
        assert!(
            !serde_json::to_string(&Book::new(state()))
                .unwrap()
                .contains("list_view")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn drag_insertion_boundaries_keep_scene_identity() {
        let mut book = Book::new(state());
        let b = book.insert("B".into(), state()).unwrap();
        let c = book.insert("C".into(), state()).unwrap();
        reorder(&mut book.scenes, 1, 3);
        assert_eq!(
            book.scenes.iter().map(|s| s.id).collect::<Vec<_>>(),
            vec![b, c, 1]
        );
        reorder(&mut book.scenes, 1, 0);
        assert_eq!(
            book.scenes.iter().map(|s| s.id).collect::<Vec<_>>(),
            vec![1, b, c]
        );
        reorder(&mut book.scenes, b, 2);
        assert_eq!(
            book.scenes.iter().map(|s| s.id).collect::<Vec<_>>(),
            vec![1, b, c]
        );
        assert_eq!(book.active_scene, c);
        assert!(book.valid());
    }
}

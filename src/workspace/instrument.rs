//! Single-instrument presets are data. They may only address the receiving
//! instrument, never other channels, MIDI devices, signal IDs or files.
use super::*;
use crate::macros::{Slot, scene::SceneMacros};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Performance([Slot; 12]);

impl Performance {
    pub fn capture(scene: &SceneMacros, pane: &ModulePane) -> Box<Self> {
        let context = pane.target_context();
        let mut bank = Box::new(Self(scene.slots_for(&context).clone()));
        for slot in &mut bank.0 {
            slot.retain_targets(|t| t == &context);
            slot.signal = None;
            slot.controller = None;
            for t in slot
                .target
                .iter_mut()
                .chain(slot.destinations.iter_mut().map(|d| &mut d.target))
            {
                t.pane = "self".into();
            }
        }
        bank
    }
    pub fn apply(self, scene: &mut SceneMacros, pane: &ModulePane) {
        let target = pane.target_context();
        for (current, mut next) in scene.slots_for_mut(&target).iter_mut().zip(self.0) {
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

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shared {
    format: String,
    version: u32,
    visualizer: String,
    settings_version: u32,
    name: String,
    note: String,
    settings: serde_json::Value,
    performance: Option<Box<Performance>>,
}

fn shareable(kind: ModuleKind) -> bool {
    crate::visualizer_catalog::season::creatable(kind)
        && !matches!(
            kind,
            ModuleKind::Milkdrop | ModuleKind::Image | ModuleKind::Video | ModuleKind::External
        )
}
const LIMIT: u64 = 512 * 1024;
impl Preset {
    pub(super) fn performance_valid(&self) -> bool {
        let Some(bank) = &self.performance else {
            return true;
        };
        let PresetContent::Component(settings) = &self.content else {
            return false;
        };
        bank.0.iter().all(|slot| slot.valid_for_preset(settings))
    }
    pub fn shareable(&self) -> bool {
        matches!(&self.content,PresetContent::Component(s) if shareable(s.kind()) && !matches!(s.as_ref(),ModuleSettings::Waterfall(w) if w.imported_image().is_some()))
    }
    pub fn export_instrument(&self, path: &Path) -> Result<(), String> {
        let PresetContent::Component(s) = &self.content else {
            return Err("Choose an instrument preset".into());
        };
        if !self.shareable() {
            return Err("This preset depends on local assets".into());
        }
        let desc = crate::visualizer_catalog::builtin().descriptor(s.kind());
        let mut content = self.content.clone();
        crate::project::bind_preset_sources(&mut content, &[], &Default::default());
        let PresetContent::Component(settings) = content else {
            unreachable!()
        };
        let payload = Shared {
            format: "symphos.instrument".into(),
            version: 1,
            visualizer: desc.id.clone(),
            settings_version: desc.settings_version,
            name: self.name.clone(),
            note: self.note.clone(),
            settings: serde_json::to_value(settings).map_err(|e| e.to_string())?,
            performance: self.performance.clone(),
        };
        let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT {
            return Err("Preset exceeds 512 KB".into());
        }
        atomic_write(path, &bytes).map_err(|e| e.to_string())
    }
}
impl Storage {
    pub fn import_instrument(&mut self, path: &Path) -> Result<ModuleKind, String> {
        use std::io::Read;
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        file.take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT {
            return Err("Preset exceeds 512 KB".into());
        }
        let shared: Shared =
            serde_json::from_slice(&bytes).map_err(|_| "Choose a Symphos instrument preset")?;
        if shared.format != "symphos.instrument" || shared.version != 1 {
            return Err("Unsupported preset format".into());
        }
        let registry = crate::visualizer_catalog::builtin();
        let kind = registry
            .resolve(&shared.visualizer)
            .filter(|k| shareable(*k))
            .ok_or("This visualizer is unavailable or needs local assets")?;
        if registry.descriptor(kind).settings_version != shared.settings_version {
            return Err("This preset needs a different visualizer version".into());
        }
        // Check the variant before deserializing any typed asset or script fields.
        let sample = serde_json::to_value(ModulePane::new(kind).copy_settings())
            .map_err(|e| e.to_string())?;
        let key = sample
            .as_object()
            .and_then(|o| o.keys().next())
            .ok_or("Missing instrument type")?;
        if !shared
            .settings
            .as_object()
            .is_some_and(|v| v.len() == 1 && v.contains_key(key))
        {
            return Err("Preset type does not match its visualizer".into());
        }
        if kind == ModuleKind::Waterfall
            && shared.settings[key]
                .get("image")
                .is_some_and(|v| !v.is_null())
        {
            return Err("Shared presets cannot contain embedded images".into());
        }
        let settings: ModuleSettings =
            serde_json::from_value(shared.settings).map_err(|e| e.to_string())?;
        let mut preset = Preset {
            performance: shared.performance,
            signals: vec![],
            audio_inputs: vec![],
            name: shared.name,
            note: shared.note,
            id: format!(
                "user:{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ),
            content: PresetContent::Component(Box::new(settings)),
        };
        if !preset.shareable() {
            return Err("Shared presets cannot load local media".into());
        }
        crate::project::bind_preset_sources(&mut preset.content, &[], &Default::default());
        if !valid_name(&preset.name) {
            return Err("Invalid preset name".into());
        }
        let base: String = preset.name.chars().take(73).collect();
        let mut n = 2;
        while self.presets.iter().any(|p| {
            matches!(p.content, PresetContent::Component(_))
                && p.name.eq_ignore_ascii_case(&preset.name)
        }) {
            preset.name = format!("{base} ({n})");
            n += 1;
        }
        let active = self.active.clone();
        let modified = self.modified;
        self.insert_preset(preset)?;
        self.active = active;
        self.modified = modified;
        self.notice = Some("Preset added to User Library.".into());
        Ok(kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portable_bank_retargets_each_starter_and_leaves_local_routing_alone() {
        for kind in ModuleKind::ALL.into_iter().filter(|k| shareable(*k)) {
            let panes = [ModulePane::new(kind), ModulePane::new(kind)];
            let mut scene = SceneMacros::default();
            scene.add_starters(&panes, 0);
            let first = panes[0].target_context();
            let second = panes[1].target_context();
            let source = &mut scene.slots_for_mut(&first)[0];
            source.name = Some("Perform".into());
            source.controller = Some(Default::default());
            source.signal = Some(721);
            let bank = Performance::capture(&scene, &panes[0]);
            assert!(bank.0[0].signal.is_none() && bank.0[0].controller.is_none());
            for slot in &bank.0 {
                assert!(
                    slot.valid_for_preset(&panes[0].copy_settings()),
                    "{kind:?} {slot:?}"
                );
            }
            scene.slots_for_mut(&second)[0].signal = Some(52);
            bank.apply(&mut scene, &panes[1]);
            let copied = &scene.slots_for(&second)[0];
            assert_eq!(copied.name.as_deref(), Some("Perform"));
            assert_eq!(copied.signal, Some(52));
            assert_eq!(scene.slots_for(&first)[0].signal, Some(721));
            assert!(
                scene
                    .slots_for(&second)
                    .iter()
                    .flat_map(Slot::routes)
                    .all(|(target, _, _)| target == &second)
            );
        }
    }
    #[test]
    fn shared_preset_roundtrip_and_library_index_are_independent_of_project() {
        let dir = std::env::temp_dir().join(format!("symphos-share-{}", std::process::id()));
        let path = dir.join("example.symphos-preset.json");
        let mut storage = Storage::new(dir.clone());
        let preset = storage.instrument_presets(ModuleKind::Filament, None)[0].clone();
        preset.export_instrument(&path).unwrap();
        let original = std::fs::read(&path).unwrap();
        let mut doc: serde_json::Value = serde_json::from_slice(&original).unwrap();
        assert!(doc.get("audio_inputs").is_none() && doc.get("signals").is_none());
        assert_eq!(
            storage.import_instrument(&path).unwrap(),
            ModuleKind::Filament
        );
        let id = storage.presets.last().unwrap().id.clone();
        let saved = storage.presets.last().unwrap();
        assert_ne!(saved.name, preset.name);
        assert!(saved.content == preset.content);
        storage.tag(&id, 0);
        storage.tag(&id, 3);
        storage.browser.names[3] = "Set A".into();
        let file = crate::media::files::AssetRef {
            id: "d".repeat(32),
            kind: crate::media::files::Kind::Audio,
            name: "Kick.wav".into(),
            bytes: 256,
        };
        storage.keep_media(file.clone());
        storage.keep_media(file.clone());
        let reopened = Storage::new(dir.clone());
        assert!(reopened.favorites.contains(&id));
        assert_eq!(reopened.browser.colors[&id], 8);
        assert_eq!(reopened.browser.names[3], "Set A");
        assert_eq!(reopened.browser.media, vec![file]);
        doc["settings_version"] = 999.into();
        std::fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
        assert!(storage.import_instrument(&path).is_err());
        assert_eq!(storage.presets.len(), reopened.presets.len());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

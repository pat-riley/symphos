//! On-disk v3 adapter. Workspace undo, legacy presets and creative fingerprints
//! still use their original schemas. Translate only documented address fields.
use super::Project;
use crate::{modules::ModuleKind, visualizer_catalog};
use serde_json::{Map, Value, json};

#[derive(Clone, Copy)]
enum Direction {
    Save,
    Open,
}
use Direction::{Open, Save};

impl Direction {
    fn kind(self, value: &Value) -> Result<ModuleKind, String> {
        match self {
            Save => serde_json::from_value(value.clone()).map_err(|e| e.to_string()),
            Open => {
                let id = value.as_str().ok_or("Expected a visualizer ID")?;
                visualizer_catalog::builtin().resolve(id).ok_or_else(|| {
                    format!(
                        "This build cannot read visualizer {id}. The project has been left intact."
                    )
                })
            }
        }
    }
    fn address(self, kind: ModuleKind) -> Value {
        match self {
            Save => json!(visualizer_catalog::builtin().descriptor(kind).id),
            Open => json!(kind),
        }
    }
    fn rename_address(self, object: &mut Value) -> Result<(), String> {
        let (from, to) = match self {
            Save => ("kind", "visualizer_id"),
            Open => ("visualizer_id", "kind"),
        };
        let kind = self.kind(&object[from])?;
        let fields = object.as_object_mut().ok_or("Expected an address")?;
        if fields.contains_key(to) {
            return Err("Conflicting visualizer identities".into());
        }
        fields.remove(from);
        fields.insert(to.into(), self.address(kind));
        Ok(())
    }
    fn target(self, value: &mut Value) -> Result<(), String> {
        if let Some(routes) = value.get_mut("destinations").and_then(Value::as_array_mut) {
            for route in routes {
                self.route_address(route)?;
            }
        }
        self.route_address(value)
    }
    fn route_address(self, value: &mut Value) -> Result<(), String> {
        if let Some(target) = value.get_mut("target").filter(|t| !t.is_null()) {
            match self {
                Open if target.get("external_id").is_some() || target.get("kind").is_some() => {
                    return Err("Conflicting target identity".into());
                }
                Open if target["visualizer_id"]
                    .as_str()
                    .is_some_and(|id| visualizer_catalog::builtin().resolve(id).is_none()) =>
                {
                    let id = target
                        .as_object_mut()
                        .unwrap()
                        .remove("visualizer_id")
                        .unwrap();
                    if !id.as_str().is_some_and(symphos_visualizer_sdk::valid_id) {
                        return Err("Invalid visualizer ID".into());
                    }
                    target["kind"] = json!(ModuleKind::External);
                    target["external_id"] = id;
                }
                Save if target["kind"] == json!(ModuleKind::External) => {
                    let map = target.as_object_mut().unwrap();
                    map.remove("kind");
                    let id = map.remove("external_id").ok_or("Missing target ID")?;
                    map.insert("visualizer_id".into(), id);
                }
                _ => self.rename_address(target)?,
            }
        }
        Ok(())
    }
    fn bank(self, field: &mut Value) -> Result<(), String> {
        let catalog = visualizer_catalog::builtin();
        *field = match self {
            Save => {
                let mut map = Map::new();
                let array = field.as_array_mut().ok_or("Invalid component bank")?;
                if array.len() != ModuleKind::ALL.len() {
                    return Err("Incomplete component bank".into());
                }
                for (kind, v) in ModuleKind::ALL.into_iter().zip(array) {
                    map.insert(catalog.descriptor(kind).id.clone(), v.take());
                }
                Value::Object(map)
            }
            Open => {
                let map = field
                    .as_object_mut()
                    .ok_or("Expected a bank keyed by visualizer ID")?;
                let array = ModuleKind::ALL
                    .into_iter()
                    .map(|k| {
                        let id = &catalog.descriptor(k).id;
                        map.remove(id)
                            .ok_or_else(|| format!("Missing component bank for {id}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if !map.is_empty() {
                    return Err("Unsupported visualizer in component bank".into());
                }
                Value::Array(array)
            }
        };
        Ok(())
    }
    fn pane(self, pane: &mut Value) -> Result<(), String> {
        let external = match self {
            Open => super::opaque::extract(pane)?,
            Save => pane
                .as_object_mut()
                .and_then(|p| p.remove("external"))
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| e.to_string())?
                .unwrap_or_default(),
        };
        if matches!(self, Open) {
            complete_older_catalog(pane, external.active.is_some())?;
        }
        if external.active.is_some() {
            let fields = pane.as_object_mut().ok_or("Invalid pane")?;
            match self {
                Open => {
                    fields.remove("visualizer_id");
                    fields.insert("kind".into(), json!(ModuleKind::External));
                }
                Save => {
                    fields.remove("kind");
                }
            }
        } else {
            self.rename_address(pane)?;
        }
        self.bank(pane.get_mut("sections").ok_or("Missing sections")?)?;
        if let Some(banks) = pane.get_mut("macros").and_then(|m| m.get_mut("banks")) {
            if matches!(self, Open) {
                self.bank(banks)?;
            }
            for bank in banks.as_array_mut().ok_or("Invalid macro bank")? {
                for slot in bank.as_array_mut().ok_or("Invalid macro slots")? {
                    self.target(slot)?;
                }
            }
            if matches!(self, Save) {
                self.bank(banks)?;
            }
        }
        let settings = pane
            .get_mut("settings")
            .and_then(Value::as_array_mut)
            .ok_or("Missing settings")?;
        if settings.len() != ModuleKind::ALL.len() {
            return Err("Incomplete visualizer settings".into());
        }
        for entry in settings {
            *entry = match self {
                Save => {
                    let map = entry.as_object_mut().ok_or("Invalid settings")?;
                    let name = map.keys().next().ok_or("Empty settings")?.clone();
                    let kind = self.kind(&Value::String(name.clone()))?;
                    let d = visualizer_catalog::builtin().descriptor(kind);
                    json!(symphos_visualizer_sdk::SettingsEnvelope {
                        visualizer_id: d.id.clone(),
                        settings_version: d.settings_version,
                        settings: map.remove(&name).ok_or("Missing visualizer settings")?,
                    })
                }
                Open => {
                    let envelope: symphos_visualizer_sdk::SettingsEnvelope =
                        serde_json::from_value(entry.take()).map_err(|e| e.to_string())?;
                    let kind = self.kind(&Value::String(envelope.visualizer_id))?;
                    let d = visualizer_catalog::builtin().descriptor(kind);
                    if envelope.settings_version != d.settings_version {
                        return Err(format!("Unsupported settings version for {}", d.name));
                    }
                    json!({(d.entrypoint.clone()):envelope.settings})
                }
            };
        }
        match self {
            Save => super::opaque::join(pane, external)?,
            Open if !external.is_empty() => pane["external"] = json!(external),
            Open => {}
        }
        Ok(())
    }
    fn project(self, doc: &mut Value) -> Result<(), String> {
        let scenes = doc
            .get_mut("scenes")
            .and_then(Value::as_array_mut)
            .ok_or("Missing scenes")?;
        if scenes.len() > crate::scenes::MAX_SCENES {
            return Err("Too many project scenes".into());
        }
        for scene in scenes {
            self.scene(scene)?;
        }
        if let Some(clips) = doc
            .pointer_mut("/launcher/clips")
            .and_then(Value::as_array_mut)
        {
            if clips.len() > crate::scenes::launcher::CELLS {
                return Err("Too many launcher clips".into());
            }
            for clip in clips {
                self.scene(clip)?;
            }
        }
        doc["version"] = json!(match self {
            Save => 3,
            Open => 2,
        });
        Ok(())
    }
    fn scene(self, scene: &mut Value) -> Result<(), String> {
        let panes = scene
            .get_mut("panes")
            .and_then(Value::as_array_mut)
            .ok_or("Missing panes")?;
        if panes.len() > crate::workspace::MAX_PANES {
            return Err("Too many scene panes".into());
        }
        for pane in panes {
            self.pane(pane)?;
        }
        if let Some(macros) = scene.get_mut("macros") {
            self.target(macros)?;
            if let Some(banks) = macros.get_mut("instruments").and_then(Value::as_array_mut) {
                for bank in banks {
                    self.target(bank)?;
                    if let Some(slots) = bank.get_mut("slots").and_then(Value::as_array_mut) {
                        for slot in slots {
                            self.target(slot)?;
                        }
                    }
                }
            }
            for key in ["slots", "midi"] {
                if let Some(items) = macros.get_mut(key).and_then(Value::as_array_mut) {
                    for item in items {
                        self.target(item)?;
                    }
                }
            }
            if let Some(looks) = macros
                .pointer_mut("/snapshots/looks")
                .and_then(Value::as_array_mut)
            {
                for look in looks {
                    if let Some(items) = look.get_mut("values").and_then(Value::as_array_mut) {
                        for item in items {
                            self.target(item)?;
                        }
                    }
                }
            }
        }

        Ok(())
    }
}

// An older v3 file can predate a built-in. Upgrade only when the ID is absent
// across all banks. A partial record must not silently discard an existing edit.
fn complete_older_catalog(pane: &mut Value, active_external: bool) -> Result<(), String> {
    use std::collections::HashSet;
    let catalog = visualizer_catalog::builtin();
    let settings = pane["settings"].as_array().ok_or("Missing settings")?;
    let mut present = HashSet::new();
    for entry in settings {
        let id = entry["visualizer_id"]
            .as_str()
            .ok_or("Missing visualizer ID")?;
        if !present.insert(id) {
            return Err(format!("Duplicate settings for {id}"));
        }
        Open.kind(&entry["visualizer_id"])?;
    }
    if !active_external
        && !pane["visualizer_id"]
            .as_str()
            .is_some_and(|id| present.contains(id))
    {
        return Err("Missing active visualizer settings".into());
    }
    for bank in [Some(&pane["sections"]), pane.pointer("/macros/banks")]
        .into_iter()
        .flatten()
    {
        let bank = bank.as_object().ok_or("Invalid component bank")?;
        if bank.len() != present.len() || !bank.keys().all(|id| present.contains(id.as_str())) {
            return Err("Component bank IDs do not match the saved settings".into());
        }
    }
    if present.len() == ModuleKind::ALL.len() {
        return Ok(());
    }
    let missing: Vec<_> = ModuleKind::ALL
        .into_iter()
        .filter(|k| !present.contains(catalog.descriptor(*k).id.as_str()))
        .collect();
    let defaults = crate::modules::ModulePane::new(ModuleKind::Spectrum);
    for kind in missing {
        let d = catalog.descriptor(kind);
        let mut setting =
            serde_json::to_value(defaults.settings_for(kind)).map_err(|e| e.to_string())?;
        let payload = setting
            .as_object_mut()
            .and_then(|m| m.remove(&d.entrypoint))
            .ok_or("Missing default settings")?;
        pane["settings"]
            .as_array_mut()
            .ok_or("Missing settings")?
            .push(json!(symphos_visualizer_sdk::SettingsEnvelope {
                visualizer_id: d.id.clone(),
                settings_version: d.settings_version,
                settings: payload
            }));
        pane["sections"][&d.id] = json!(0);
        if let Some(banks) = pane.pointer_mut("/macros/banks") {
            banks[&d.id] = json!(vec![crate::macros::Slot::default(); 12]);
        }
    }
    Ok(())
}

pub(super) fn encode(project: &Project) -> Result<Vec<u8>, String> {
    let mut doc = serde_json::to_value(project).map_err(|e| e.to_string())?;
    Save.project(&mut doc)?;
    serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())
}
pub(super) fn decode(mut doc: Value) -> Result<Project, String> {
    Open.project(&mut doc)?;
    serde_json::from_value(doc).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retired_cathedral_projects_keep_their_settings() {
        let mut project = Project::decode(include_bytes!(
            "../../tests/fixtures/undertow-v2.symphos.json"
        ))
        .unwrap();
        let scene = project.scenes.current_mut().unwrap();
        scene.state.panes[0].kind = ModuleKind::Cathedral;
        let expected = scene.state.panes[0].clone();
        let reopened = Project::decode(&encode(&project).unwrap()).unwrap();
        assert_eq!(reopened.scenes.current().unwrap().state.panes[0], expected);
        assert!(!visualizer_catalog::season::creatable(
            ModuleKind::Cathedral
        ));
        assert!(visualizer_catalog::season::available(ModuleKind::Cathedral));
    }
    #[test]
    fn v3_opens_after_the_catalog_grows_and_rejects_partial_banks() {
        let old = Project::decode(include_bytes!(
            "../../tests/fixtures/undertow-v2.symphos.json"
        ))
        .unwrap();
        let mut doc: Value = serde_json::from_slice(&encode(&old).unwrap()).unwrap();
        let id = &visualizer_catalog::builtin()
            .descriptor(ModuleKind::Filament)
            .id;
        let pane = &mut doc["scenes"][0]["panes"][0];
        pane["settings"]
            .as_array_mut()
            .unwrap()
            .retain(|entry| entry["visualizer_id"] != id.as_str());
        pane["sections"].as_object_mut().unwrap().remove(id);
        assert!(decode(doc.clone()).is_err());
        doc["scenes"][0]["panes"][0]["macros"]["banks"]
            .as_object_mut()
            .unwrap()
            .remove(id);
        let reopened = decode(doc).unwrap();
        let scene = &reopened.scenes.current().unwrap().state;
        assert_eq!(scene.panes[0].settings.len(), ModuleKind::ALL.len());
        assert_eq!(scene.macros, old.scenes.current().unwrap().state.macros);
    }

    #[test]
    fn v3_addresses_survive_settings_reordering_and_validate_before_restore() {
        let mut old = Project::decode(include_bytes!(
            "../../tests/fixtures/undertow-v2.symphos.json"
        ))
        .unwrap();
        let macros = old
            .scenes
            .current_mut()
            .unwrap()
            .state
            .macros
            .as_mut()
            .unwrap();
        let mut parameter = macros.slots[0].parameter.clone().unwrap();
        parameter.field = if parameter.field == "twist" {
            "glow"
        } else {
            "twist"
        }
        .into();
        let target = macros.slots[0].target.clone().unwrap();
        macros.slots[0]
            .destinations
            .push(crate::macros::Destination {
                target,
                parameter,
                travel: crate::macros::Travel {
                    start: 0.8,
                    end: 0.2,
                },
            });
        macros.midi.push(crate::midi::mapping::Mapping {
            range: Default::default(),
            target: macros.slots[0].target.clone().unwrap(),
            parameter: macros.slots[0].parameter.clone().unwrap(),
            input: Default::default(),
        });
        let mut doc: Value = serde_json::from_slice(&encode(&old).unwrap()).unwrap();
        let id = "io.symphos.season-one.undertow";
        assert_eq!(doc["version"], 3);
        let scene = &mut doc["scenes"][0];
        assert_eq!(scene["macros"]["slots"][0]["target"]["visualizer_id"], id);
        assert_eq!(
            scene["macros"]["snapshots"]["looks"][0]["values"][0]["target"]["visualizer_id"],
            id
        );
        assert_eq!(
            scene["macros"]["slots"][0]["destinations"][0]["target"]["visualizer_id"],
            id
        );
        assert_eq!(scene["macros"]["midi"][0]["target"]["visualizer_id"], id);
        let pane = &mut scene["panes"][0];
        assert_eq!(pane["visualizer_id"], id);
        assert!(pane["sections"].get(id).is_some());
        assert_eq!(
            pane["macros"]["banks"][id][0]["target"]["visualizer_id"],
            id
        );
        pane["settings"].as_array_mut().unwrap().reverse();
        let mut loaded = Project::decode(&serde_json::to_vec(&doc).unwrap()).unwrap();
        // The order of serialized settings is immaterial to runtime dispatch.
        let mut runtime = crate::modules::ModulePane::new(ModuleKind::Spectrum);
        let scene = &mut loaded.scenes.current_mut().unwrap().state;
        runtime.restore(&scene.panes[0]);
        let expected = old.scenes.current().unwrap();
        assert_eq!(
            runtime.copy_settings(),
            *expected.state.panes[0]
                .settings
                .iter()
                .find(|s| s.kind() == ModuleKind::Undertow)
                .unwrap()
        );
        assert_eq!(scene.macros, expected.state.macros);
        doc["scenes"][0]["panes"][0]["settings"][0]["settings_version"] = json!(999);
        assert!(decode(doc.clone()).is_err());
        doc["scenes"][0] = json!(5);
        assert!(decode(doc).is_err());
    }
}

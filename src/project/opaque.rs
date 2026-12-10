//! Split package-owned records from the fixed legacy editor banks, then join
//! them again by ID. The untouched JSON can contain inline media or new fields.
use crate::modules::{
    ModuleKind,
    external::{ExternalPanes, Record},
};
use crate::visualizer_catalog::builtin;
use serde_json::{Value, json};

pub(super) fn extract(pane: &mut Value) -> Result<ExternalPanes, String> {
    if pane.get("external").is_some() {
        return Err("Unexpected internal project field".into());
    }
    let active = pane["visualizer_id"]
        .as_str()
        .ok_or("Missing active visualizer")?
        .to_owned();
    let mut external = ExternalPanes::default();
    let entries = pane
        .get_mut("settings")
        .and_then(Value::as_array_mut)
        .ok_or("Missing settings")?;
    let mut retained = Vec::new();
    let mut unknown = Vec::new();
    for entry in std::mem::take(entries) {
        let id = entry["visualizer_id"]
            .as_str()
            .ok_or("Invalid visualizer ID")?;
        if builtin().resolve(id).is_some() {
            retained.push(entry);
        } else {
            unknown.push(entry);
        }
    }
    *entries = retained;
    for entry in unknown {
        let id = entry["visualizer_id"].as_str().unwrap().to_owned();
        let section = pane["sections"]
            .as_object_mut()
            .and_then(|b| b.remove(&id))
            .ok_or("Missing visualizer section")?;
        let bank = pane
            .pointer_mut("/macros/banks")
            .map(|b| {
                b.as_object_mut()
                    .and_then(|b| b.remove(&id))
                    .ok_or("Missing visualizer macro bank")
            })
            .transpose()?;
        let record = Record {
            envelope: entry.into(),
            section,
            bank,
        };
        if external.records.insert(id, record).is_some() {
            return Err("Duplicate package settings".into());
        }
    }
    if external.records.contains_key(&active) {
        external.active = Some(active);
    }
    let kind = if external.active.is_some() {
        ModuleKind::External
    } else {
        ModuleKind::Spectrum
    };
    if !external.valid(kind) {
        return Err("Invalid package visualizer record".into());
    }
    Ok(external)
}

pub(super) fn join(pane: &mut Value, external: ExternalPanes) -> Result<(), String> {
    if let Some(id) = external.active {
        pane["visualizer_id"] = json!(id);
    }
    for (id, r) in external.records {
        pane["settings"]
            .as_array_mut()
            .ok_or("Missing settings")?
            .push(std::sync::Arc::unwrap_or_clone(r.envelope));
        pane["sections"][&id] = r.section;
        if let Some(banks) = pane.pointer_mut("/macros/banks") {
            banks[&id] = r
                .bank
                .unwrap_or_else(|| json!(vec![crate::macros::Slot::default(); 12]));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Project;
    const PROJECT: &[u8] =
        include_bytes!("../../examples/visualizers/tide-lace/tide-lace.symphos.json");

    #[test]
    fn missing_scene_bank_recovers_the_pane_assignment() {
        let mut doc: Value = serde_json::from_slice(PROJECT).unwrap();
        doc["scenes"][0].as_object_mut().unwrap().remove("macros");
        let project = Project::decode(&serde_json::to_vec(&doc).unwrap()).unwrap();
        let scene = &project.scenes.current().unwrap().state;
        let bank = crate::macros::scene::SceneMacros::from_legacy(&scene.panes, 0);
        assert_eq!(bank.slots[0].name.as_deref(), Some("Swell"));
        assert_eq!(
            bank.slots[0]
                .target
                .as_ref()
                .unwrap()
                .external_id
                .as_deref(),
            Some("org.example.tide-lace")
        );
        assert!(bank.valid(&scene.panes));
    }

    #[test]
    fn two_unseen_ids_with_identical_field_names_survive_in_one_pane() {
        let mut doc: Value = serde_json::from_slice(PROJECT).unwrap();
        let a = "org.example.tide-lace";
        let b = "org.example.next-season";
        let scene = &mut doc["scenes"][0];
        let pane = &mut scene["panes"][0];
        let mut other = pane["settings"][0].clone();
        other["visualizer_id"] = json!(b);
        other["settings_version"] = json!(37);
        other["settings"] = json!([{"media":{"texture":"embedded"},"unrecognized":[12,1.5]}]);
        pane["settings"].as_array_mut().unwrap().push(other.clone());
        pane["sections"][b] = json!(4);
        pane["macros"]["banks"][b] = json!(vec![Value::Null; 12]);
        // Two independent targets can have exactly the same parameter path.
        for key in ["slots", "midi"] {
            let mut mapped = scene["macros"][key][0].clone();
            mapped["target"]["visualizer_id"] = json!(b);
            if key == "slots" {
                scene["macros"][key][1] = mapped;
            } else {
                scene["macros"][key].as_array_mut().unwrap().push(mapped);
            }
        }
        for look in scene["macros"]["snapshots"]["looks"]
            .as_array_mut()
            .unwrap()
        {
            let mut value = look["values"][0].clone();
            value["target"]["visualizer_id"] = json!(b);
            look["values"].as_array_mut().unwrap().push(value);
        }
        let project = Project::decode(&serde_json::to_vec(&doc).unwrap()).unwrap();
        assert!(project.validate());
        let disk: Value =
            serde_json::from_slice(&super::super::portable::encode(&project).unwrap()).unwrap();
        let pane = &disk["scenes"][0]["panes"][0];
        assert_eq!(pane["visualizer_id"], a);
        assert!(pane["settings"].as_array().unwrap().contains(&other));
        assert_eq!(pane["macros"]["banks"][b], json!(vec![Value::Null; 12]));
        let loaded = Project::decode(&serde_json::to_vec(&disk).unwrap()).unwrap();
        assert!(loaded.scenes.current().unwrap().state == project.scenes.current().unwrap().state);
    }
}

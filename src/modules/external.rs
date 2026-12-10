//! Project-owned data for visualizers identified at runtime. The disk adapter
//! keeps the complete envelope, including fields a newer authoring host added.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExternalPanes {
    pub active: Option<String>,
    pub records: BTreeMap<String, Record>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub envelope: Arc<Value>,
    pub section: Value,
    pub bank: Option<Value>,
}

impl Record {
    pub fn version(&self) -> Option<u32> {
        self.envelope["settings_version"].as_u64()?.try_into().ok()
    }
    pub fn package(&self) -> Option<Arc<crate::visualizer_catalog::contours::Package>> {
        crate::visualizer_catalog::contours::find(
            self.envelope["visualizer_id"].as_str()?,
            self.version()?,
        )
        .filter(|p| p.compatible(&self.envelope["settings"]))
    }
}

impl ExternalPanes {
    pub fn is_empty(&self) -> bool {
        self.active.is_none() && self.records.is_empty()
    }
    pub fn valid(&self, kind: super::ModuleKind) -> bool {
        (kind == super::ModuleKind::External) == self.active.is_some()
            && self
                .active
                .as_ref()
                .is_none_or(|id| self.records.contains_key(id))
            && self.records.iter().all(|(id, r)| {
                symphos_visualizer_sdk::valid_id(id)
                    && crate::visualizer_catalog::builtin().resolve(id).is_none()
                    && r.envelope["visualizer_id"].as_str() == Some(id)
                    && r.version().is_some_and(|v| v > 0)
                    && r.envelope.get("settings").is_some()
                    && r.section.as_u64().is_some()
                    && r.bank
                        .as_ref()
                        .is_none_or(|b| b.as_array().is_some_and(|slots| slots.len() == 12))
            })
    }
    pub fn active_record(&self) -> Option<&Record> {
        self.records.get(self.active.as_ref()?)
    }
    pub fn apply(&mut self, id: &str, settings: &Value) -> bool {
        let Some(record) = self.records.get_mut(id) else {
            return false;
        };
        let Some(package) = record.package() else {
            return false;
        };
        package.apply(
            &mut Arc::make_mut(&mut record.envelope)["settings"],
            settings,
        );
        true
    }
    pub fn editable(&self, id: &str) -> Option<super::ModuleSettings> {
        let record = self.records.get(id)?;
        let package = record.package()?;
        Some(super::ModuleSettings::External {
            id: id.to_owned(),
            settings: Arc::new(package.parameters(&record.envelope["settings"])),
        })
    }
}

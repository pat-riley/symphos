//! Experimental package contract, independent of the Symphos desktop binary.
//! This is a source-level Rust API and a JSON data contract, not a native ABI or
//! permission to execute downloaded code. See docs/visualizer-authoring.md.
mod parameter;
pub use parameter::ParameterSpec;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const SCHEMA_VERSION: u32 = 1;
pub const HOST_API_VERSION: u32 = 1;
pub const MAX_MANIFEST_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Collection {
    Core,
    Collection,
    Season,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    Free,
    Paid,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Runtime {
    BundledNative,
    Wgsl,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Primitives,
    ThreeDimensional,
    Particles,
    Surfaces,
    ImaginedWorlds,
    Shaders,
    Media,
}
impl Category {
    pub const ALL: [Self; 7] = [
        Self::Primitives,
        Self::ThreeDimensional,
        Self::Particles,
        Self::Surfaces,
        Self::ImaginedWorlds,
        Self::Shaders,
        Self::Media,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Primitives => "Primitives",
            Self::ThreeDimensional => "3D Visualizations",
            Self::Particles => "Particles & Flow",
            Self::Surfaces => "Surfaces & Patterns",
            Self::ImaginedWorlds => "Imagined Worlds",
            Self::Shaders => "Shader Visuals",
            Self::Media => "Media",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualizerDescriptor {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub category: Category,
    pub settings_version: u32,
    /// For bundled native code this names a reviewed compile-time factory.
    /// WGSL entrypoints are reserved metadata; the desktop has no WGSL loader yet.
    pub entrypoint: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageManifest {
    pub schema_version: u32,
    pub host_api: u32,
    pub id: String,
    pub name: String,
    /// Initial format: a numeric major.minor.patch triplet.
    pub version: String,
    pub author: String,
    pub license: String,
    pub collection: Collection,
    /// Catalog information only. A downloaded manifest cannot grant entitlement.
    pub access: Access,
    pub runtime: Runtime,
    pub visualizers: Vec<VisualizerDescriptor>,
}

fn short_text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.len() <= max && !value.chars().any(char::is_control)
}
pub fn valid_id(value: &str) -> bool {
    value.len() <= 160
        && value.split('.').count() >= 3
        && value.split('.').all(|segment| {
            !segment.is_empty()
                && segment.as_bytes()[0].is_ascii_lowercase()
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                && !segment.ends_with('-')
        })
}
impl PackageManifest {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err("Manifest exceeds 1 MiB".into());
        }
        let manifest: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        manifest.validate()?;
        Ok(manifest)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SCHEMA_VERSION || self.host_api != HOST_API_VERSION {
            return Err("Unsupported package schema or host API; no code was loaded".into());
        }
        let version: Vec<_> = self.version.split('.').collect();
        if version.len() != 3
            || version.iter().any(|p| {
                p.is_empty()
                    || !p.bytes().all(|b| b.is_ascii_digit())
                    || (p.len() > 1 && p.starts_with('0'))
                    || p.parse::<u32>().is_err()
            })
        {
            return Err("Version must be a numeric major.minor.patch triplet".into());
        }
        if !valid_id(&self.id)
            || !short_text(&self.name, 120)
            || !short_text(&self.author, 120)
            || !short_text(&self.license, 120)
        {
            return Err("Invalid package identity or display metadata".into());
        }
        if self.visualizers.is_empty() || self.visualizers.len() > 128 {
            return Err("A package needs 1–128 visualizers".into());
        }
        let mut ids = BTreeSet::new();
        let mut factories = BTreeSet::new();
        for v in &self.visualizers {
            if !valid_id(&v.id) || !v.id.starts_with(&format!("{}.", self.id)) || !ids.insert(&v.id)
            {
                return Err(format!("Duplicate or invalid visualizer ID: {}", v.id));
            }
            if !short_text(&v.name, 120)
                || !short_text(&v.summary, 500)
                || v.settings_version == 0
                || !short_text(&v.entrypoint, 120)
                || !factories.insert(&v.entrypoint)
            {
                return Err(format!(
                    "Invalid descriptor or repeated entrypoint: {}",
                    v.id
                ));
            }
            // Entrypoints are logical keys, never paths/commands/URLs.
            if !v
                .entrypoint
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return Err("Entrypoint must be a logical factory key".into());
            }
        }
        Ok(())
    }
}

/// Opaque settings survive missing packages and future versions. Hosts must not
/// discard this document or substitute a different visualizer when unresolved.
/// Portable v3 projects store one envelope per retained visualizer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SettingsEnvelope {
    pub visualizer_id: String,
    pub settings_version: u32,
    pub settings: serde_json::Value,
}

/// Checks cross-package namespace/version collisions without touching the GPU,
/// filesystem, network or a user's purchase state.
pub fn validate_catalog(packages: &[PackageManifest]) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    let mut visualizers = BTreeSet::new();
    for p in packages {
        p.validate()?;
        if !ids.insert(&p.id) {
            return Err(format!("Duplicate package ID: {}", p.id));
        }
        for v in &p.visualizers {
            if !visualizers.insert(&v.id) {
                return Err(format!("Duplicate visualizer ID: {}", v.id));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> PackageManifest {
        PackageManifest::parse(include_bytes!("../examples/manifest.json")).unwrap()
    }
    #[test]
    fn packages_reject_collisions_versions_and_command_entrypoints() {
        let p = example();
        assert!(validate_catalog(&[p.clone(), p.clone()]).is_err());
        let mut bad = p.clone();
        bad.visualizers.push(bad.visualizers[0].clone());
        assert!(bad.validate().is_err());
        let mut bad = p.clone();
        bad.host_api += 1;
        assert!(bad.validate().is_err());
        let mut bad = p.clone();
        bad.visualizers[0].id = "org.someone.else".into();
        assert!(bad.validate().is_err());
        let mut bad = p.clone();
        bad.visualizers[0].entrypoint = "../shader.wgsl".into();
        assert!(bad.validate().is_err());
        for version in ["1.2", "01.2.3", "+1.2.3", "1.2.-3", "1.2.4294967296"] {
            let mut bad = p.clone();
            bad.version = version.into();
            assert!(bad.validate().is_err());
        }
        assert!(PackageManifest::parse(&vec![b' '; MAX_MANIFEST_BYTES + 1]).is_err());
    }
    #[test]
    fn unresolved_future_settings_survive_roundtrip() {
        let raw = r#"{"visualizer_id":"org.artist.season.unknown","settings_version":37,"settings":{"future":{"seed":42,"gradient":[1,2,3]}}}"#;
        let saved: SettingsEnvelope = serde_json::from_str(raw).unwrap();
        assert_eq!(
            serde_json::from_str::<SettingsEnvelope>(&serde_json::to_string(&saved).unwrap())
                .unwrap(),
            saved
        );
    }
    #[test]
    fn numeric_contract_retains_log_and_integer_behavior() {
        let mut spec = ParameterSpec {
            field: "frequency".into(),
            label: "Frequency".into(),
            min: 20.,
            max: 20000.,
            safe_min: 20.,
            safe_max: 20000.,
            default: 200.,
            integer: false,
            logarithmic: true,
            scale: 1.,
        };
        assert!(spec.valid());
        let middle = spec.value(0.5);
        assert!((spec.normalized(middle) - 0.5).abs() < 1e-6);
        spec.logarithmic = false;
        spec.integer = true;
        assert_eq!(spec.value(0.333), spec.value(0.333).round());
        spec.scale = f64::NAN;
        assert!(!spec.valid());
    }
}

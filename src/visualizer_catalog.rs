//! The install/catalog boundary. The current host only resolves reviewed,
//! compiled factories. Parsing metadata never makes downloaded code executable.
pub mod contours;
pub mod season;
use crate::modules::{
    ModuleKind,
    registered::{FACTORIES, Registration},
};
use std::sync::OnceLock;
use symphos_visualizer_sdk::{Category, PackageManifest, Runtime, VisualizerDescriptor};

pub struct Registry {
    pub packages: Vec<PackageManifest>,
    pub groups: Vec<(String, Vec<ModuleKind>)>,
    pub(crate) factories: Vec<&'static Registration>,
    entries: Vec<(ModuleKind, usize, usize)>,
    // Cathedral's original address remains readable in existing projects.
    retired_cathedral: VisualizerDescriptor,
}
const CATHEDRAL_ID: &str = "io.symphos.season-one.cathedral";
const SEASON_ONE_ID: &str = "io.symphos.season-one";

impl Registry {
    fn new(packages: Vec<PackageManifest>) -> Result<Self, String> {
        symphos_visualizer_sdk::validate_catalog(&packages)?;
        let mut entries = Vec::new();
        for (p, package) in packages.iter().enumerate() {
            if package.runtime != Runtime::BundledNative {
                return Err("This host only resolves bundled native factories".into());
            }
            for (v, descriptor) in package.visualizers.iter().enumerate() {
                let kind: ModuleKind = serde_json::from_value(serde_json::Value::String(
                    descriptor.entrypoint.clone(),
                ))
                .map_err(|_| format!("Unregistered native factory: {}", descriptor.entrypoint))?;
                if kind == ModuleKind::Cathedral {
                    return Err("Cathedral has been retired from the catalog".into());
                }
                if entries.iter().any(|(existing, _, _)| *existing == kind) {
                    return Err(format!(
                        "Factory registered twice: {}",
                        descriptor.entrypoint
                    ));
                }
                entries.push((kind, p, v));
            }
        }
        if entries.len() != ModuleKind::ALL.len() - 1 {
            return Err("Bundled catalog must account for every compiled factory".into());
        }
        // Bind the published ID and the legacy enum address together at startup.
        // A rename or accidental rebind must never load a different renderer.
        let mut factories = Vec::new();
        for &factory in FACTORIES {
            let matches = entries.iter().any(|(kind, p, v)| {
                *kind == factory.kind && packages[*p].visualizers[*v].id == factory.id
            });
            if !matches
                || factories
                    .iter()
                    .any(|f: &&Registration| f.kind == factory.kind)
            {
                return Err(format!("Invalid instance registration for {}", factory.id));
            }
            factories.push(factory);
        }
        let groups = Category::ALL
            .into_iter()
            .filter_map(|category| {
                let kinds: Vec<_> = entries
                    .iter()
                    .filter(|(_, p, v)| packages[*p].visualizers[*v].category == category)
                    .map(|(kind, _, _)| *kind)
                    .collect();
                (!kinds.is_empty()).then(|| (category.label().into(), kinds))
            })
            .collect();
        Ok(Self {
            packages,
            groups,
            factories,
            entries,
            retired_cathedral: VisualizerDescriptor {
                id: CATHEDRAL_ID.into(),
                name: "Cathedral".into(),
                summary: "Resonant architecture of light".into(),
                category: Category::ImaginedWorlds,
                settings_version: 1,
                entrypoint: "Cathedral".into(),
            },
        })
    }
    pub(crate) fn factory(&self, kind: ModuleKind) -> &'static Registration {
        self.factories
            .iter()
            .copied()
            .find(|f| f.kind == kind)
            .expect("registered native factory")
    }
    pub(crate) fn package(&self, kind: ModuleKind) -> &PackageManifest {
        if kind == ModuleKind::Cathedral {
            return self
                .packages
                .iter()
                .find(|p| p.id == SEASON_ONE_ID)
                .expect("Season 1 package");
        }
        let (_, p, _) = self
            .entries
            .iter()
            .find(|(k, _, _)| *k == kind)
            .expect("catalog kind");
        &self.packages[*p]
    }
    pub fn descriptor(&self, kind: ModuleKind) -> &VisualizerDescriptor {
        if kind == ModuleKind::Cathedral {
            return &self.retired_cathedral;
        }
        let (_, p, v) = self
            .entries
            .iter()
            .find(|(candidate, _, _)| *candidate == kind)
            .expect("compiled visualizer registered");
        &self.packages[*p].visualizers[*v]
    }
    pub(crate) fn resolve(&self, id: &str) -> Option<ModuleKind> {
        if id == CATHEDRAL_ID {
            return Some(ModuleKind::Cathedral);
        }
        self.entries
            .iter()
            .find(|(_, p, v)| self.packages[*p].visualizers[*v].id == id)
            .map(|(kind, _, _)| *kind)
    }
}
pub fn builtin() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let packages = [
            include_bytes!("../visualizers/core/manifest.json").as_slice(),
            include_bytes!("../visualizers/studio/manifest.json").as_slice(),
            include_bytes!("../visualizers/season-01/manifest.json").as_slice(),
        ]
        .into_iter()
        .map(|bytes| PackageManifest::parse(bytes).expect("valid bundled manifest"))
        .collect();
        Registry::new(packages).expect("complete bundled visualizer catalog")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn core_and_season_identity_are_independent_of_display_names_and_enum_positions() {
        let registry = builtin();
        assert_eq!(registry.packages[0].visualizers.len(), 5);
        assert_eq!(registry.packages[2].visualizers.len(), 2);
        assert!(
            !registry
                .packages
                .iter()
                .flat_map(|p| &p.visualizers)
                .any(|d| d.id == CATHEDRAL_ID)
        );
        for kind in ModuleKind::ALL {
            let d = registry.descriptor(kind);
            assert_eq!(registry.resolve(&d.id), Some(kind));
            assert_eq!(d.name, kind.label());
        }
        assert_eq!(registry.resolve("org.artist.uninstalled.visualizer"), None);
        let mut packages = registry.packages.clone();
        packages[0].visualizers[0].name = "A new display name".into();
        packages.reverse();
        let reordered = Registry::new(packages).unwrap();
        assert_eq!(
            reordered.resolve("io.symphos.core.spectrum"),
            Some(ModuleKind::Spectrum)
        );
        assert_eq!(
            reordered.descriptor(ModuleKind::Spectrum).name,
            "A new display name"
        );
    }
    #[test]
    fn catalog_refuses_unknown_duplicate_and_unimplemented_runtime_factories() {
        let original = builtin().packages.clone();
        let mut bad = original.clone();
        bad[0].visualizers[0].entrypoint = "NotInstalled".into();
        assert!(Registry::new(bad).is_err());
        let mut bad = original.clone();
        bad[1].visualizers[0].entrypoint = "Spectrum".into();
        assert!(Registry::new(bad).is_err());
        let mut bad = original;
        bad[2].runtime = Runtime::Wgsl;
        assert!(Registry::new(bad).is_err());
    }
}

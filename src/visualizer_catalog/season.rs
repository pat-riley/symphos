//! Offline first-party season pilot. Only the reviewed Season 1 shader and
//! descriptor set can be activated by this host version.
use super::builtin;
use crate::modules::ModuleKind;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};
use symphos_visualizer_sdk::PackageManifest;

const ID: &str = "io.symphos.season-one";
const FILE: &str = "io.symphos.season-one.symphos-pack";
const LIMIT: u64 = 256 * 1024;
static PROFILE: OnceLock<Profile> = OnceLock::new();

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    manifest: PackageManifest,
    shader: String,
    looks: BTreeMap<String, StartingLook>,
}

/// Bounded creative content that a season author can revise without shipping
/// code. Existing settings, snapshots and macro values remain project-owned.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StartingLook {
    pub form: usize,
    pub flow: f32,
    pub twist: f32,
    pub glow: f32,
}
impl StartingLook {
    fn valid(&self) -> bool {
        self.form < 3
            && (0.0..=2.0).contains(&self.flow)
            && (-3.0..=3.0).contains(&self.twist)
            && (0.0..=3.0).contains(&self.glow)
    }
}

impl Archive {
    fn bundled() -> Self {
        Self {
            manifest: builtin()
                .packages
                .iter()
                .find(|p| p.id == ID)
                .unwrap()
                .clone(),
            shader: symphos_visuals::dream::BUNDLED_SHADER.into(),
            looks: [
                (
                    "io.symphos.season-one.asterion",
                    StartingLook {
                        form: 0,
                        flow: 0.4,
                        twist: 0.75,
                        glow: 1.05,
                    },
                ),
                (
                    "io.symphos.season-one.undertow",
                    StartingLook {
                        form: 0,
                        flow: 0.82,
                        twist: 1.25,
                        glow: 1.05,
                    },
                ),
            ]
            .into_iter()
            .map(|(id, look)| (id.into(), look))
            .collect(),
        }
    }
    fn read(path: &Path) -> Result<Self, String> {
        if !fs::metadata(path).map_err(|e| e.to_string())?.is_file() {
            return Err("Choose a regular season package file".into());
        }
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        if !file.metadata().map_err(|e| e.to_string())?.is_file() {
            return Err("Choose a regular season package file".into());
        }
        let mut bytes = Vec::new();
        file.take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT {
            return Err("Season package exceeds 256 KiB".into());
        }
        let mut pack: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        pack.manifest.validate()?;
        let mut reviewed = Self::bundled();
        if !pack.manifest.version.starts_with("0.1.") {
            return Err("This build supports Season 1 package versions 0.1.x".into());
        }
        reviewed.manifest.version.clone_from(&pack.manifest.version);
        // Accept previously exported Season 1 bundles while retiring Cathedral
        // from new creations. Its existing project settings remain readable.
        let retired = builtin().descriptor(ModuleKind::Cathedral);
        if let Some(index) = pack.manifest.visualizers.iter().position(|d| d == retired) {
            pack.manifest.visualizers.remove(index);
            pack.looks.remove(&retired.id);
        }
        if pack.shader == symphos_visuals::dream::LEGACY_SHADER {
            pack.shader.clone_from(&reviewed.shader);
        }
        if pack.manifest != reviewed.manifest || pack.shader != reviewed.shader {
            return Err("Unrecognized Season 1 manifest or shader".into());
        }
        if pack.looks.keys().ne(reviewed.looks.keys())
            || !pack.looks.values().all(StartingLook::valid)
        {
            return Err("Invalid Season 1 starting looks".into());
        }
        Ok(pack)
    }
}

struct Profile {
    core: bool,
    installed: Option<Archive>,
}

impl Profile {
    fn load(core: bool, dir: &Path) -> Result<Self, String> {
        let path = dir.join(FILE);
        let installed = match fs::symlink_metadata(&path) {
            Ok(m) if m.is_file() => Some(Archive::read(&path)?),
            Ok(_) => return Err("Invalid installed season file".into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        Ok(Self { core, installed })
    }
    fn available(&self, kind: ModuleKind) -> bool {
        !self.core
            || match builtin().package(kind).collection {
                symphos_visualizer_sdk::Collection::Core => true,
                symphos_visualizer_sdk::Collection::Season => self.installed.is_some(),
                symphos_visualizer_sdk::Collection::Collection => false,
            }
    }
}

pub fn available(kind: ModuleKind) -> bool {
    if kind == ModuleKind::External {
        return false;
    }
    PROFILE.get().is_none_or(|p| p.available(kind))
}
pub fn creatable(kind: ModuleKind) -> bool {
    kind != ModuleKind::Cathedral && available(kind)
}
pub fn starting_look(kind: ModuleKind) -> Option<StartingLook> {
    PROFILE
        .get()?
        .installed
        .as_ref()?
        .looks
        .get(&builtin().descriptor(kind).id)
        .copied()
}
pub fn shader() -> &'static str {
    PROFILE
        .get()
        .and_then(|p| p.installed.as_ref())
        .map_or(symphos_visuals::dream::BUNDLED_SHADER, |p| &p.shader)
}
pub fn initial_kind() -> ModuleKind {
    if available(ModuleKind::Waterfall) {
        ModuleKind::Waterfall
    } else {
        ModuleKind::Oscilloscope
    }
}
pub fn initialize(dir: &Path, core: bool) {
    let profile = Profile::load(core, dir).unwrap_or_else(|error| {
        eprintln!("Could not activate installed season: {error}");
        Profile {
            core,
            installed: None,
        }
    });
    let _ = PROFILE.set(profile);
}

fn install(source: &Path, dir: &Path) -> Result<(), String> {
    let pack = Archive::read(source)?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(FILE);
    let temp = dir.join(format!(".season-{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let result = (|| -> Result<(), String> {
        serde_json::to_writer(&mut file, &pack).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&temp, &path).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub fn command(args: &[String], dir: &Path) -> Option<Result<String, String>> {
    let (i, cmd) = args.iter().enumerate().find(|(_, a)| {
        matches!(
            a.as_str(),
            "--export-season" | "--install-season" | "--uninstall-season"
        )
    })?;
    if cmd == "--uninstall-season" {
        return Some(match fs::remove_file(dir.join(FILE)) {
            Ok(()) => Ok("Uninstalled Season 1".into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                Ok("Season 1 was already absent".into())
            }
            Err(e) => Err(e.to_string()),
        });
    }
    let Some(path) = args
        .get(i + 1)
        .filter(|p| !p.starts_with("--"))
        .map(PathBuf::from)
    else {
        return Some(Err(format!("Supply a package file after {cmd}")));
    };
    Some(if cmd == "--install-season" {
        install(&path, dir).map(|()| "Installed Season 1. Reopen Symphos to activate it.".into())
    } else {
        (|| {
            let bytes =
                serde_json::to_vec_pretty(&Archive::bundled()).map_err(|e| e.to_string())?;
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(|e| e.to_string())?;
            file.write_all(&bytes)
                .and_then(|()| file.sync_all())
                .map_err(|e| e.to_string())?;
            Ok(format!("Exported Season 1 to {}", path.display()))
        })()
    })
}

pub fn active_packages() -> Vec<&'static PackageManifest> {
    builtin()
        .packages
        .iter()
        .filter(|p| {
            p.visualizers
                .first()
                .and_then(|d| builtin().resolve(&d.id))
                .is_some_and(available)
        })
        .map(|p| {
            if p.id == ID {
                PROFILE
                    .get()
                    .and_then(|p| p.installed.as_ref())
                    .map_or(p, |a| &a.manifest)
            } else {
                p
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{macros, modules::ModulePane, project::Project};

    #[test]
    fn core_install_remove_and_restore_keeps_an_offline_project() {
        let root = std::env::temp_dir().join(format!("symphos-season-test-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let package = root.join("season.json");
        let dir = root.join("library");
        let project_file = root.join("show.json");
        let list = |p: &Profile| {
            ModuleKind::ALL
                .into_iter()
                .filter(|k| p.available(*k))
                .count()
        };
        let core = Profile::load(true, &dir).unwrap();
        assert_eq!(list(&core), 5);
        let project = Project::decode(include_bytes!(
            "../../tests/fixtures/undertow-v2.symphos.json"
        ))
        .unwrap();
        project.save(&project_file).unwrap();
        let kind = project.scenes.current().unwrap().state.panes[0].kind;
        assert!(!core.available(kind));
        let mut legacy = Archive::bundled();
        legacy.shader = symphos_visuals::dream::LEGACY_SHADER.into();
        let retired = builtin().descriptor(ModuleKind::Cathedral).clone();
        legacy.looks.insert(
            retired.id.clone(),
            StartingLook {
                form: 1,
                flow: 0.28,
                twist: 0.8,
                glow: 0.9,
            },
        );
        legacy.manifest.visualizers.insert(0, retired);
        fs::write(&package, serde_json::to_vec(&legacy).unwrap()).unwrap();
        install(&package, &dir).unwrap();
        let migrated = Profile::load(true, &dir).unwrap().installed.unwrap();
        assert_eq!(migrated.shader, symphos_visuals::dream::BUNDLED_SHADER);
        assert_eq!(migrated.manifest.visualizers.len(), 2);
        assert_eq!(migrated.looks.len(), 2);
        install(&package, &dir).unwrap(); // retry
        assert_eq!(list(&Profile::load(true, &dir).unwrap()), 8); // Includes legacy Cathedral rendering.
        let mut update = Archive::bundled();
        update.manifest.version = "0.1.1".into();
        update
            .looks
            .get_mut("io.symphos.season-one.undertow")
            .unwrap()
            .flow = 1.8;
        fs::write(&package, serde_json::to_vec(&update).unwrap()).unwrap();
        install(&package, &dir).unwrap();
        let installed = Profile::load(true, &dir).unwrap().installed.unwrap();
        assert_eq!(installed.manifest.version, "0.1.1");
        assert_eq!(installed.looks["io.symphos.season-one.undertow"].flow, 1.8);
        update
            .looks
            .get_mut("io.symphos.season-one.undertow")
            .unwrap()
            .flow = 2.1;
        fs::write(&package, serde_json::to_vec(&update).unwrap()).unwrap();
        assert!(install(&package, &dir).is_err());
        let mut bad = Archive::bundled();
        bad.shader.push_str("invalid shader");
        fs::write(&package, serde_json::to_vec(&bad).unwrap()).unwrap();
        assert!(install(&package, &dir).is_err());
        assert!(Profile::load(true, &dir).unwrap().available(kind));
        fs::remove_file(dir.join(FILE)).unwrap();
        assert!(!Profile::load(true, &dir).unwrap().available(kind));
        let missing = Project::open(&project_file).unwrap();
        missing.save(&project_file).unwrap();
        fs::write(&package, serde_json::to_vec(&Archive::bundled()).unwrap()).unwrap();
        install(&package, &dir).unwrap();
        let reinstalled = Profile::load(true, &dir).unwrap();
        assert!(reinstalled.available(kind));
        let restored = Project::open(&project_file).unwrap();
        let loaded = &restored.scenes.current().unwrap().state;
        let mut pane = ModulePane::new(kind);
        pane.restore(&loaded.panes[0]);
        let mut looks = loaded.macros.as_ref().unwrap().snapshots.clone();
        looks.recall(1, std::slice::from_mut(&mut pane));
        assert!((macros::get(&pane.copy_settings(), "flow").unwrap() - 0.85).abs() < 1e-6);
        assert_eq!(loaded.panes, project.scenes.current().unwrap().state.panes);
        assert_eq!(
            loaded.macros,
            project.scenes.current().unwrap().state.macros
        );
        fs::remove_dir_all(root).unwrap();
    }
}

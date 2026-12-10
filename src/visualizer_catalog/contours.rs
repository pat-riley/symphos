//! Offline data-only packages. One contour layer has a fixed mesh budget and
//! reads one scalar from the project plus the host's current audio level.
use crate::{
    analysis::AnalysisFrame,
    modules::{ModuleSettings, external::Record},
    parameter::schema::ParameterContext,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::Path,
    sync::{Arc, OnceLock, RwLock},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    format: String,
    pub visualizer_id: String,
    pub settings_version: u32,
    pub name: String,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    field: String,
    label: String,
    default: f32,
    lobes: u8,
    radius: f32,
    color: [u8; 3],
}
type Library = BTreeMap<(String, u32), Arc<Package>>;
static LIBRARY: OnceLock<RwLock<Library>> = OnceLock::new();
fn library() -> &'static RwLock<Library> {
    LIBRARY.get_or_init(Default::default)
}
pub fn find(id: &str, version: u32) -> Option<Arc<Package>> {
    library()
        .read()
        .ok()?
        .get(&(id.to_owned(), version))
        .cloned()
}
impl Package {
    fn parse(path: &Path) -> Result<Self, String> {
        let mut data = Vec::new();
        if !fs::metadata(path).map_err(|e| e.to_string())?.is_file() {
            return Err("Choose a regular package file".into());
        }
        let f = fs::File::open(path).map_err(|e| e.to_string())?;
        if !f.metadata().is_ok_and(|m| m.is_file()) {
            return Err("Choose a regular package file".into());
        }
        f.take(65_537)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() > 65_536 {
            return Err("Contour package exceeds 64 KiB".into());
        }
        let p: Self = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        let mut fields = std::collections::HashSet::new();
        if p.format != "symphos-contours-v1"
            || !symphos_visualizer_sdk::valid_id(&p.visualizer_id)
            || super::builtin().resolve(&p.visualizer_id).is_some()
            || p.settings_version == 0
            || !crate::workspace::valid_name(&p.name)
            || !(1..=16).contains(&p.layers.len())
            || !p.layers.iter().all(|l| {
                !l.field.is_empty()
                    && l.field.len() <= 64
                    && l.field
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'_')
                    && fields.insert(&l.field)
                    && crate::workspace::valid_name(&l.label)
                    && (0.0..=1.0).contains(&l.default)
                    && (1..=16).contains(&l.lobes)
                    && (0.05..=1.0).contains(&l.radius)
            })
        {
            return Err("Invalid contour package identity, format or layer definition".into());
        }
        Ok(p)
    }
    fn filename(&self) -> String {
        format!("{}.{}.json", self.visualizer_id, self.settings_version)
    }
    pub fn compatible(&self, settings: &Value) -> bool {
        settings.is_object()
            && self.layers.iter().all(|l| {
                settings
                    .get(&l.field)
                    .is_none_or(|v| v.as_f64().is_some_and(|n| (0.0..=1.0).contains(&n)))
            })
    }
    // Project-owned assets and unrecognized fields never enter the per-frame
    // modulation document. Copy back just the scalar fields owned by this renderer.
    pub fn parameters(&self, settings: &Value) -> Value {
        Value::Object(
            self.layers
                .iter()
                .map(|l| {
                    (
                        l.field.clone(),
                        settings
                            .get(&l.field)
                            .cloned()
                            .unwrap_or_else(|| json!(l.default)),
                    )
                })
                .collect(),
        )
    }
    pub fn apply(&self, settings: &mut Value, changes: &Value) {
        for layer in &self.layers {
            if let Some(n) = changes[&layer.field]
                .as_f64()
                .filter(|n| (0.0..=1.0).contains(n))
            {
                settings[&layer.field] = json!(n);
            }
        }
    }
    pub fn reset(&self, envelope: &mut Value) {
        if let Some(settings) = envelope["settings"].as_object_mut() {
            for layer in &self.layers {
                settings.insert(layer.field.clone(), json!(layer.default));
            }
        }
    }
    pub fn controls(&self, ui: &mut egui::Ui, record: &mut Record, context: ParameterContext) {
        ui.data_mut(|d| d.insert_temp(egui::Id::new(crate::macros::CONTEXT), context));
        for l in &self.layers {
            let mut value = record.envelope["settings"][&l.field]
                .as_f64()
                .unwrap_or(l.default.into());
            if ui
                .add(
                    crate::parameter::Parameter::new(&mut value, 0.0..=1.0, f64::from(l.default))
                        .text(l.label.as_str())
                        .key(&l.field),
                )
                .changed()
            {
                Arc::make_mut(&mut record.envelope)["settings"][&l.field] = json!(value);
            }
        }
        ui.data_mut(|d| d.remove::<ParameterContext>(egui::Id::new(crate::macros::CONTEXT)));
    }
    pub fn draw(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        settings: &ModuleSettings,
        frame: &AnalysisFrame,
        time: f32,
    ) {
        let ModuleSettings::External { settings, .. } = settings else {
            return;
        };
        let painter = ui.painter_at(rect);
        let size = rect.width().min(rect.height()) * 0.37;
        for (i, l) in self.layers.iter().enumerate() {
            let depth = settings[&l.field]
                .as_f64()
                .unwrap_or(l.default.into())
                .clamp(0., 1.) as f32;
            let phase = time * (0.18 + 0.03 * i as f32) + i as f32;
            let points = (0..192)
                .map(|j| {
                    let a = j as f32 * std::f32::consts::TAU / 192.;
                    let wave = (a * f32::from(l.lobes) + phase).sin();
                    let energy = frame.mix_rms.clamp(0., 1.);
                    let r = size * l.radius * (1.0 + depth * (0.22 + energy * 0.5) * wave);
                    rect.center() + egui::vec2(a.cos(), a.sin()) * r
                })
                .collect();
            let [r, g, b] = l.color;
            painter.add(egui::Shape::closed_line(
                points,
                egui::Stroke::new(1.8, egui::Color32::from_rgb(r, g, b)),
            ));
        }
    }
}

pub fn load(dir: &Path) {
    let mut entries = Library::new();
    if let Ok(files) = fs::read_dir(dir.join("contours")) {
        for file in files
            .flatten()
            .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
        {
            if file.path().extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            match Package::parse(&file.path()) {
                Ok(p) if file.file_name().to_str() == Some(&p.filename()) => {
                    entries.insert((p.visualizer_id.clone(), p.settings_version), Arc::new(p));
                }
                _ => eprintln!("Skipping invalid contour package {}", file.path().display()),
            }
        }
    }
    *library().write().unwrap() = entries;
}

pub fn install(path: &Path, dir: &Path, expected: Option<(&str, u32)>) -> Result<String, String> {
    let pack = Package::parse(path)?;
    if expected
        .is_some_and(|(id, version)| id != pack.visualizer_id || version != pack.settings_version)
    {
        return Err(
            "Choose the package matching this pane’s visualizer ID and settings version.".into(),
        );
    }
    let dir = dir.join("contours");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(pack.filename());
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tmp = dir.join(format!(
        ".{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    let write = (|| -> std::io::Result<()> {
        f.write_all(&serde_json::to_vec(&pack)?)?;
        f.sync_all()?;
        fs::rename(&tmp, dest)
    })();
    if let Err(e) = write {
        let _ = fs::remove_file(tmp);
        return Err(e.to_string());
    }
    let name = pack.name.clone();
    library().write().unwrap().insert(
        (pack.visualizer_id.clone(), pack.settings_version),
        Arc::new(pack),
    );
    Ok(format!("Installed {name}"))
}

pub fn choose() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn symphos_contour_choose() -> *mut std::ffi::c_char;
            fn symphos_project_path_free(path: *mut std::ffi::c_char);
        }
        // AppKit main thread, the returned path is owned by the caller.
        unsafe {
            let p = symphos_contour_choose();
            if p.is_null() {
                return None;
            }
            let path = std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
            symphos_project_path_free(p);
            Some(path.into())
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let out = std::process::Command::new("zenity")
            .args([
                "--file-selection",
                "--title=Install visualizer package",
                "--file-filter=Visualizer packages | *.json",
            ])
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim_end().into())
    }
}

//! Project media catalog and browser, including legacy embedded images and disk assets.
//! The catalog retains imports even when no saved scene references them.
pub mod files;
pub mod video;

use crate::{
    modules::{ImageAsset, ModuleKind, ModulePane, ModuleSettings},
    project::SceneState,
};

pub const MAX_ASSETS: usize = 128;
pub const CHOOSE_IMAGE_REQUEST: &str = "choose-project-image";
pub const CHOOSE_MEDIA_REQUEST: &str = "choose-project-media";
pub const PROJECT_SCOPE: &str = "project-media-scope";
const IMPORTS: &str = "project-media-imports";

pub fn register_import(ctx: &egui::Context, scope: u64, image: ImageAsset) {
    ctx.data_mut(|data| {
        let queue = data.get_temp_mut_or_default::<Vec<(u64, ImageAsset)>>(egui::Id::new(IMPORTS));
        if queue.len() < MAX_ASSETS {
            queue.push((scope, image));
        }
    });
    ctx.request_repaint();
}

pub fn take_imports(ctx: &egui::Context, scope: u64) -> Vec<ImageAsset> {
    ctx.data_mut(|data| data.remove_temp::<Vec<(u64, ImageAsset)>>(egui::Id::new(IMPORTS)))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(owner, image)| (owner == scope).then_some(image))
        .collect()
}

pub fn scene_images(state: &SceneState) -> impl Iterator<Item = &ImageAsset> {
    state.panes.iter().flat_map(|pane| {
        pane.layer_image
            .iter()
            .chain(pane.settings.iter().filter_map(|settings| {
                if let ModuleSettings::Waterfall(settings) = settings {
                    settings.imported_image()
                } else {
                    None
                }
            }))
    })
}

/// Generic project resources. Opaque files are cataloged without decoding video
/// frames or changing the media capabilities of an individual visualizer.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Resource {
    Disk(files::AssetRef),
    Image(ImageAsset),
    File(std::sync::Arc<StoredFile>),
}

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StoredFile {
    pub name: String,
    /// Portable file bytes encoded as hex, like existing embedded texture data.
    pub data: String,
}
impl Resource {
    pub fn image(&self) -> Option<&ImageAsset> {
        if let Self::Image(image) = self {
            Some(image)
        } else {
            None
        }
    }
    pub fn valid(&self) -> bool {
        match self {
            Self::Disk(asset) => asset.valid(),
            Self::Image(_) => true, // ImageAsset validates its embedded data on decode.
            Self::File(file) => {
                !file.name.is_empty()
                    && file.name.len() <= 240
                    && !file
                        .name
                        .chars()
                        .any(|c| c.is_control() || matches!(c, '/' | '\\'))
                    && file.data.len() <= 32 * 1024 * 1024 * 2
                    && !file.data.is_empty()
                    && file.data.len().is_multiple_of(2)
                    && file.data.bytes().all(|b| b.is_ascii_hexdigit())
            }
        }
    }
}

pub fn remember_asset(media: &mut Vec<Resource>, asset: files::AssetRef) -> bool {
    if !asset.valid()
        || media.len() >= MAX_ASSETS
        || media
            .iter()
            .any(|resource| matches!(resource, Resource::Disk(existing) if existing == &asset))
    {
        return false;
    }
    media.push(Resource::Disk(asset));
    true
}

pub fn remember(images: &mut Vec<Resource>, image: ImageAsset) -> bool {
    if image == ImageAsset::starter()
        || images
            .iter()
            .any(|resource| resource.image() == Some(&image))
        || images.len() >= MAX_ASSETS
    {
        return false;
    }
    images.push(Resource::Image(image));
    true
}

pub fn remember_file(media: &mut Vec<Resource>, name: &str, data: &str) {
    if media.len() < MAX_ASSETS && !media.iter().any(|resource| {
        matches!(resource, Resource::File(file) if file.name == name && file.data == data)
    }) {
        media.push(Resource::File(std::sync::Arc::new(StoredFile { name: name.into(), data: data.into() })));
    }
}

pub fn scene_files(state: &SceneState) -> impl Iterator<Item = (&str, &str)> {
    state
        .panes
        .iter()
        .flat_map(|pane| &pane.milkdrop_presets)
        .flat_map(|preset| {
            preset
                .textures
                .iter()
                .map(|(name, data)| (name.as_str(), data.as_str()))
        })
}

pub fn preserve_scene(media: &mut Vec<Resource>, state: &SceneState) {
    for asset in files::scene_assets(state) {
        remember_asset(media, asset.clone());
    }
    for image in scene_images(state) {
        remember(media, image.clone());
    }
    for (name, data) in scene_files(state) {
        remember_file(media, name, data);
    }
}

pub struct Entry {
    pub image: ImageAsset,
    pub locations: Vec<String>,
    pub placeholder: bool,
}

pub fn entries(book: &crate::scenes::Book, panes: &[ModulePane]) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut add = |image: &ImageAsset, location: Option<String>| {
        let index = entries
            .iter()
            .position(|entry| entry.image == *image)
            .unwrap_or_else(|| {
                entries.push(Entry {
                    image: image.clone(),
                    locations: Vec::new(),
                    placeholder: false,
                });
                entries.len() - 1
            });
        if let Some(location) = location
            && !entries[index].locations.contains(&location)
        {
            entries[index].locations.push(location);
        }
    };
    for image in book.media.iter().filter_map(Resource::image) {
        add(image, None);
    }
    for scene in book.all_scenes() {
        for image in scene_images(&scene.state) {
            add(
                image,
                (scene.id != book.active_scene).then(|| scene.name.clone()),
            );
        }
    }
    let current_name = book
        .current()
        .map_or("Current scene", |scene| scene.name.as_str());
    for pane in panes {
        for image in pane.imported_image().into_iter().chain(&pane.layer_image) {
            add(image, Some(current_name.to_owned()));
        }
    }
    entries.sort_by_cached_key(|entry| entry.image.name().to_lowercase());
    entries.insert(
        0,
        Entry {
            image: ImageAsset::starter(),
            locations: Vec::new(),
            placeholder: true,
        },
    );
    entries
}

pub struct FileEntry {
    pub name: String,
    pub bytes: usize,
    pub locations: Vec<String>,
    pub kind: &'static str,
}

fn file_kind(name: &str) -> &'static str {
    match std::path::Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "gif" => "GIF",
        "mp4" | "mov" | "m4v" | "webm" | "avi" => "Video",
        "png" | "jpg" | "jpeg" | "bmp" | "webp" => "Image",
        "dds" | "tga" | "ktx" | "ktx2" => "Texture",
        _ => "File",
    }
}

pub struct Catalog {
    pub images: Vec<Entry>,
    pub files: Vec<FileEntry>,
    pub disk: Vec<files::AssetRef>,
}

pub fn catalog(book: &crate::scenes::Book, panes: &[ModulePane]) -> Catalog {
    let mut textures: Vec<(&str, &str, Vec<String>)> = Vec::new();
    let mut add = |name, data, location: Option<&str>| {
        let index = textures
            .iter()
            .position(|(n, d, _)| *n == name && *d == data)
            .unwrap_or_else(|| {
                textures.push((name, data, Vec::new()));
                textures.len() - 1
            });
        if let Some(location) = location
            && !textures[index]
                .2
                .iter()
                .any(|existing| existing == location)
        {
            textures[index].2.push(location.to_owned());
        }
    };
    for scene in book.all_scenes() {
        for (name, data) in scene_files(&scene.state) {
            add(
                name,
                data,
                (scene.id != book.active_scene).then_some(scene.name.as_str()),
            );
        }
    }
    let current_name = book
        .current()
        .map_or("Current scene", |scene| scene.name.as_str());
    for pane in panes {
        for (name, data) in pane.media_textures() {
            add(name, data, Some(current_name));
        }
    }
    for resource in &book.media {
        if let Resource::File(file) = resource {
            add(&file.name, &file.data, None);
        }
    }
    let mut textures: Vec<_> = textures
        .into_iter()
        .map(|(name, data, locations)| FileEntry {
            name: name.to_owned(),
            bytes: data.len() / 2,
            locations,
            kind: file_kind(name),
        })
        .collect();
    textures.sort_by_cached_key(|entry| entry.name.to_lowercase());
    let mut disk: Vec<files::AssetRef> = book
        .media
        .iter()
        .filter_map(|resource| match resource {
            Resource::Disk(asset) => Some(asset.clone()),
            _ => None,
        })
        .collect();
    for state in book.all_scenes().map(|scene| &scene.state) {
        for asset in files::scene_assets(state) {
            if !disk.contains(asset) {
                disk.push(asset.clone());
            }
        }
    }
    for pane in panes {
        for kind in [
            crate::modules::ModuleKind::Image,
            crate::modules::ModuleKind::Video,
        ] {
            if let Some(asset) = pane.settings_for(kind).media_asset()
                && !disk.contains(asset)
            {
                disk.push(asset.clone());
            }
        }
    }
    disk.sort_by_cached_key(|asset| asset.name.to_lowercase());
    Catalog {
        images: entries(book, panes),
        files: textures,
        disk,
    }
}

pub struct Browser {
    pub picking_for: Option<String>,
    pub picking_kind: Option<files::Kind>,
    pending: Option<std::sync::mpsc::Receiver<Result<files::AssetRef, String>>>,
    notice: Option<String>,
    pub scope: u64,
    seen_presets: Vec<std::sync::Weak<crate::milkdrop::preset::Preset>>,
}
impl Default for Browser {
    fn default() -> Self {
        static SCOPE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self {
            picking_for: None,
            picking_kind: None,
            pending: None,
            notice: None,
            scope: SCOPE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            seen_presets: Vec::new(),
        }
    }
}

impl Browser {
    pub fn import_controls(&mut self, ui: &mut egui::Ui) {
        if self.pending.is_some() {
            ui.spinner();
            ui.weak("Importing…");
        } else if ui
            .button("Import media…")
            .on_hover_text("Copy images, videos or audio into the shared User Library")
            .clicked()
        {
            match video::choose() {
                Ok(Some(path)) => self.import(ui.ctx(), path),
                Ok(None) => {}
                Err(error) => self.notice = Some(error),
            }
        }
        if let Some(error) = &self.notice {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    }
    pub fn import(&mut self, ctx: &egui::Context, path: std::path::PathBuf) {
        if self.pending.is_some() {
            self.notice = Some("An import is already running.".into());
            return;
        }
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        self.notice = None;
        self.pending = Some(receive);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(files::import(&path));
            ctx.request_repaint();
        });
    }
    pub fn poll_import(&mut self, ctx: &egui::Context) -> Option<files::AssetRef> {
        if let Some(receiver) = &self.pending {
            match receiver.try_recv() {
                Ok(Ok(asset)) => {
                    self.pending = None;
                    return Some(asset);
                }
                Ok(Err(error)) => {
                    self.pending = None;
                    self.notice = Some(error);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.notice = Some("Import stopped.".into());
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50))
                }
            }
        }
        None
    }
    pub fn retain_uploads(&mut self, media: &mut Vec<Resource>, panes: &[ModulePane]) {
        self.seen_presets.retain(|preset| preset.strong_count() > 0);
        for pane in panes {
            for kind in [ModuleKind::Image, ModuleKind::Video] {
                if let Some(asset) = pane.settings_for(kind).media_asset() {
                    remember_asset(media, asset.clone());
                }
            }
            for image in pane.imported_image().into_iter().chain(&pane.layer_image) {
                remember(media, image.clone());
            }
            for preset in pane
                .media_presets()
                .iter()
                .filter(|preset| !preset.textures.is_empty())
            {
                let weak = std::sync::Arc::downgrade(preset);
                if self.seen_presets.iter().any(|seen| seen.ptr_eq(&weak)) {
                    continue;
                }
                for (name, data) in &preset.textures {
                    remember_file(media, name, data);
                }
                self.seen_presets.push(weak);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn image(name: &str) -> ImageAsset {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::write_buffer_with_format(
            &mut bytes,
            &[255, 0, 0, 255, 0, 255, 0, 255],
            2,
            1,
            image::ExtendedColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .unwrap();
        ImageAsset::from_bytes(name, bytes.get_ref()).unwrap()
    }

    fn scene(pane: &ModulePane) -> SceneState {
        SceneState {
            background: Default::default(),
            macros: Some(Default::default()),
            signals: Default::default(),
            panes: vec![pane.snapshot()],
            layout: Some(crate::workspace::Tile::Pane(0)),
            selected_pane: 0,
            analysis: Default::default(),
        }
    }

    #[test]
    fn catalog_covers_all_scenes_uses_live_active_panes_and_excludes_stock_images() {
        let mut pane = ModulePane::new(crate::modules::ModuleKind::Waterfall);
        let mut book = crate::scenes::Book::new(scene(&pane));
        assert!(entries(&book, &[pane])[0].placeholder);
        pane = ModulePane::new(crate::modules::ModuleKind::Waterfall);
        pane.use_image(image("First.png"));
        book.store(scene(&pane));
        book.insert("Another scene".into(), scene(&pane)).unwrap();
        pane.use_image(image("Second.png"));
        let catalog = entries(&book, &[pane]);
        assert_eq!(catalog.len(), 3);
        assert!(catalog[0].placeholder);
        assert_eq!(catalog[1].image.name(), "First.png");
        assert_eq!(catalog[1].locations, ["Scene 1"]);
        assert_eq!(catalog[2].locations, ["Another scene"]);
        assert!(catalog[1..].iter().all(|entry| entry.locations.len() == 1));
    }

    #[test]
    fn project_roundtrip_preserves_unused_imports_without_duplicating_referenced_images() {
        let used = image("Used.png");
        let unused = image("Unused.png");
        let mut pane = ModulePane::new(crate::modules::ModuleKind::Waterfall);
        pane.use_image(used.clone());
        let mut book = crate::scenes::Book::new(scene(&pane));
        assert!(remember(&mut book.media, used));
        assert!(remember(&mut book.media, unused.clone()));
        assert!(!remember(&mut book.media, unused));
        book.store(scene(&pane));
        assert_eq!(book.media.len(), 1);
        let project = crate::project::Project {
            format: "symphos-project".into(),
            version: 2,
            scenes: book,
        };
        let bytes = serde_json::to_vec(&project).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&bytes).matches("\"png\"").count(),
            2
        );
        let restored = crate::project::Project::decode(&bytes).unwrap();
        assert_eq!(entries(&restored.scenes, &[pane]).len(), 3);
        assert_eq!(
            restored.scenes.media[0].image().unwrap().name(),
            "Unused.png"
        );
    }

    #[test]
    fn replacing_images_and_deleting_scenes_retains_their_imports() {
        let mut pane = ModulePane::new(crate::modules::ModuleKind::Waterfall);
        pane.use_image(image("First.png"));
        let mut book = crate::scenes::Book::new(scene(&pane));
        pane.use_image(image("Second.png"));
        book.store(scene(&pane));
        assert_eq!(book.media[0].image().unwrap().name(), "First.png");
        let original = book.active_scene;
        let fresh = ModulePane::new(crate::modules::ModuleKind::Waterfall);
        book.insert("Empty".into(), scene(&fresh)).unwrap();
        book.remove(original);
        let catalog = entries(&book, &[fresh]);
        assert_eq!(catalog.len(), 3);
        assert!(catalog.iter().all(|entry| entry.locations.is_empty()));
    }

    #[test]
    fn completed_uploads_stay_with_their_original_project() {
        let ctx = egui::Context::default();
        let first = Browser::default();
        let next = Browser::default();
        let uploaded = image("Uploaded.png");
        register_import(&ctx, first.scope, uploaded.clone());
        assert_eq!(
            take_imports(&ctx, first.scope).as_slice(),
            std::slice::from_ref(&uploaded)
        );
        register_import(&ctx, first.scope, uploaded);
        assert!(take_imports(&ctx, next.scope).is_empty());
    }

    #[test]
    fn generic_files_roundtrip_and_the_browser_does_not_name_a_component() {
        let pane = ModulePane::new(crate::modules::ModuleKind::Waterfall);
        let mut book = crate::scenes::Book::new(scene(&pane));
        for name in ["Animation.gif", "Clip.mov", "Surface.dds"] {
            book.media
                .push(Resource::File(std::sync::Arc::new(StoredFile {
                    name: name.into(),
                    data: "00010203".into(),
                })));
        }
        let project = crate::project::Project {
            format: "symphos-project".into(),
            version: 2,
            scenes: book,
        };
        let project =
            crate::project::Project::decode(&serde_json::to_vec(&project).unwrap()).unwrap();
        let catalog = catalog(&project.scenes, &[pane]);
        assert_eq!(
            catalog
                .files
                .iter()
                .map(|file| file.kind)
                .collect::<Vec<_>>(),
            ["GIF", "Video", "Texture"]
        );
        assert!(catalog.images[0].placeholder);
        let unsafe_file = Resource::File(std::sync::Arc::new(StoredFile {
            name: "../escape.mp4".into(),
            data: "00".into(),
        }));
        assert!(!unsafe_file.valid());
    }

    #[test]
    fn milkdrop_textures_are_listed_with_their_project_scene_usage() {
        let mut pane = ModulePane::new(crate::modules::ModuleKind::Milkdrop).snapshot();
        let mut preset = (*pane.milkdrop_presets[0]).clone();
        preset.textures.insert("Imported.dds".into(), "0000".into());
        pane.milkdrop_presets = vec![std::sync::Arc::new(preset)];
        let mut live = ModulePane::new(crate::modules::ModuleKind::Milkdrop);
        live.restore(&pane);
        let mut book = crate::scenes::Book::new(scene(&live));
        let listing = catalog(&book, std::slice::from_ref(&live));
        assert_eq!(listing.files.len(), 1);
        assert_eq!(listing.files[0].name, "Imported.dds");
        assert_eq!(listing.files[0].bytes, 2);
        assert_eq!(listing.files[0].locations, ["Scene 1"]);
        let mut browser = Browser::default();
        browser.retain_uploads(&mut book.media, std::slice::from_ref(&live));
        assert_eq!(book.media.len(), 1);
        book.store(scene(&live));
        assert!(
            book.media.is_empty(),
            "referenced textures are not embedded again in the catalog"
        );
        let fresh = ModulePane::new(crate::modules::ModuleKind::Milkdrop);
        let listing = catalog(&book, std::slice::from_ref(&fresh));
        assert_eq!(
            listing.files.len(),
            1,
            "removed textures stay available before the scene cache refreshes"
        );
        assert!(listing.files[0].locations.is_empty());
        book.store(scene(&fresh));
        assert_eq!(book.media.len(), 1);
        let json = serde_json::to_string(&book).unwrap();
        assert_eq!(json.matches("\"data\":\"0000\"").count(), 1);
    }
}

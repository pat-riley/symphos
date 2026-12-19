//! Immutable, disk-backed project media. Project documents store a relative asset
//! identity; playback uses a local cache so scene switches and Save As are cheap.
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

const ASSETS_FOLDER: &str = "Assets";
const CACHE_FOLDER: &str = "media-assets";
const MAX_NAME_BYTES: usize = 160;
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

// Immutable managed media lets ordinary saves skip rescanning gigabytes of
// unchanged footage. The file's metadata, including its Unix inode and change
// time, invalidates the verification whenever it is edited or replaced.
#[derive(PartialEq, Eq)]
struct Stamp {
    bytes: u64,
    modified: Option<std::time::SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}
impl Stamp {
    fn of(path: &Path) -> io::Result<Self> {
        let metadata = regular(path)?;
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            bytes: metadata.len(),
            modified: metadata.modified().ok(),
            #[cfg(unix)]
            identity: (
                metadata.dev(),
                metadata.ino(),
                metadata.ctime(),
                metadata.ctime_nsec(),
            ),
        })
    }
}
struct Verified {
    id: String,
    stamp: Stamp,
}
fn verified_files() -> &'static Mutex<HashMap<PathBuf, Verified>> {
    static VERIFIED: OnceLock<Mutex<HashMap<PathBuf, Verified>>> = OnceLock::new();
    VERIFIED.get_or_init(Default::default)
}
fn mark_verified(path: &Path, id: &str) -> io::Result<()> {
    let stamp = Stamp::of(path)?;
    if let Ok(mut cache) = verified_files().lock() {
        // Bound metadata even during very long live sessions with many projects.
        if cache.len() >= 2048 {
            cache.clear();
        }
        cache.insert(
            path.to_owned(),
            Verified {
                id: id.into(),
                stamp,
            },
        );
    }
    Ok(())
}
fn verify(path: &Path, asset: &AssetRef) -> io::Result<()> {
    let before = Stamp::of(path)?;
    if before.bytes != asset.bytes {
        return Err(io::Error::other(
            "Asset size does not match the project reference",
        ));
    }
    if verified_files().lock().is_ok_and(|cache| {
        cache
            .get(path)
            .is_some_and(|entry| entry.id == asset.id && entry.stamp == before)
    }) {
        return Ok(());
    }
    let (id, bytes) = stream(source(path)?, io::sink())?;
    if id != asset.id || bytes != asset.bytes || Stamp::of(path)? != before {
        return Err(io::Error::other(
            "Asset content does not match the project reference",
        ));
    }
    mark_verified(path, &asset.id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Image,
    Video,
    Audio,
    Texture,
}
impl Kind {
    pub fn from_name(name: &str) -> Option<Self> {
        match Path::new(name)
            .extension()?
            .to_str()?
            .to_ascii_lowercase()
            .as_str()
        {
            "png" | "jpg" | "jpeg" | "bmp" | "webp" | "tif" | "tiff" | "heic" | "heif" => {
                Some(Self::Image)
            }
            "mov" | "mp4" | "m4v" | "webm" | "avi" | "mkv" | "gif" | "mpg" | "mpeg" => {
                Some(Self::Video)
            }
            "wav" | "aiff" | "aif" | "mp3" | "m4a" | "flac" | "ogg" | "aac" => Some(Self::Audio),
            "dds" | "tga" | "ktx" | "ktx2" => Some(Self::Texture),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetRef {
    #[serde(rename = "asset_id")]
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub bytes: u64,
}
impl AssetRef {
    pub fn valid(&self) -> bool {
        self.id.len() == 32
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && valid_name(&self.name)
            && self.bytes > 0
            && Kind::from_name(&self.name) == Some(self.kind)
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn path(&self) -> PathBuf {
        self.cache_path(&cache_root())
    }
    fn filename(&self) -> String {
        format!("{}-{}", self.id, self.name)
    }
    fn cache_path(&self, cache: &Path) -> PathBuf {
        if self.valid() {
            cache.join(self.filename())
        } else {
            cache.join(".invalid-asset")
        }
    }
    pub fn available(&self) -> bool {
        self.valid()
            && fs::symlink_metadata(cache_root())
                .is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
            && verify(&self.path(), self).is_ok()
    }
}
fn cache_root() -> PathBuf {
    #[cfg(test)]
    let base = std::env::temp_dir().join(format!("symphos-test-media-{}", std::process::id()));
    #[cfg(not(test))]
    let base = crate::workspace::directory();
    base.join(CACHE_FOLDER)
}
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_BYTES
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|ch| {
            ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '<' | '>' | '|' | '"')
        })
}
fn safe_name(name: &str) -> String {
    let mut name: String = name
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '<' | '>' | '|' | '"')
            {
                '_'
            } else {
                ch
            }
        })
        .collect();
    name = name.trim_matches(['.', ' ']).to_owned();
    if name.len() > MAX_NAME_BYTES {
        let extension = Path::new(&name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");
        let suffix = format!(".{extension}");
        let max = MAX_NAME_BYTES.saturating_sub(suffix.len());
        let boundary = name.floor_char_boundary(max);
        name = format!("{}{}", &name[..boundary], suffix);
    }
    name
}
fn regular(path: &Path) -> io::Result<fs::Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(io::Error::other("Expected a regular asset file"));
    }
    Ok(metadata)
}
fn directory(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(io::Error::other(
            "Expected an asset directory, without symbolic links",
        ));
    }
    Ok(())
}
fn source(path: &Path) -> io::Result<File> {
    regular(path)?;
    File::open(path)
}

/// FNV-1a 128-bit, explicitly stable across platform/compiler changes. Existing
/// files are also byte-compared before reusing an ID, so collisions never clobber data.
fn stream(mut reader: impl Read, mut writer: impl Write) -> io::Result<(String, u64)> {
    let mut hash = 0x6c62272e07bb014262b821756295c58du128;
    let mut total = 0u64;
    let mut buffer = vec![0; 256 * 1024];
    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        for b in &buffer[..n] {
            hash = (hash ^ u128::from(*b)).wrapping_mul(0x1000000000000000000013bu128);
        }
        writer.write_all(&buffer[..n])?;
        total += n as u64;
    }
    Ok((format!("{hash:032x}"), total))
}
fn same_bytes(a: &Path, b: &Path) -> io::Result<bool> {
    if regular(a)?.len() != regular(b)?.len() {
        return Ok(false);
    }
    let mut a = BufReader::with_capacity(256 * 1024, source(a)?);
    let mut b = BufReader::with_capacity(256 * 1024, source(b)?);
    let mut aa = vec![0; 256 * 1024];
    let mut bb = vec![0; aa.len()];
    let mut remaining = a.get_ref().metadata()?.len();
    while remaining > 0 {
        let size = remaining.min(aa.len() as u64) as usize;
        a.read_exact(&mut aa[..size])?;
        b.read_exact(&mut bb[..size])?;
        if aa[..size] != bb[..size] {
            return Ok(false);
        }
        remaining -= size as u64;
    }
    Ok(true)
}

struct Temporary(PathBuf);
fn temporary_path(dir: &Path) -> PathBuf {
    dir.join(format!(
        ".asset-{}-{}.tmp",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ))
}
impl Temporary {
    fn new(dir: &Path) -> io::Result<(Self, File)> {
        for _ in 0..100 {
            let path = temporary_path(dir);
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return Ok((Self(path), file)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other(
            "Could not allocate an asset temporary file",
        ))
    }
    /// Publish without replacing existing media. The final name appears only
    /// once the complete file is flushed.
    fn publish(self, target: &Path) -> io::Result<()> {
        match publish_file(&self.0, target) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if same_bytes(&self.0, target)? {
                    Ok(())
                } else {
                    Err(io::Error::other(
                        "An asset ID is already used by different media",
                    ))
                }
            }
            Err(e) => Err(e),
        }
    }
}

#[cfg(target_os = "macos")]
fn clone_verified(from: &Path, to: &Path, asset: &AssetRef) -> io::Result<bool> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    unsafe extern "C" {
        fn clonefile(from: *const std::ffi::c_char, to: *const std::ffi::c_char, flags: u32)
        -> i32;
    }
    const CLONE_NOFOLLOW: u32 = 0x0001;
    const CLONE_NOOWNERCOPY: u32 = 0x0002;
    let before = Stamp::of(from)?;
    verify(from, asset)?;
    let path = temporary_path(
        to.parent()
            .ok_or_else(|| io::Error::other("Missing asset directory"))?,
    );
    let from_c = CString::new(from.as_os_str().as_bytes()).map_err(io::Error::other)?;
    let to_c = CString::new(path.as_os_str().as_bytes()).map_err(io::Error::other)?;
    // The operation creates an independent copy-on-write file. Existing names
    // cannot be overwritten. It falls back to streaming on other volumes.
    if unsafe {
        clonefile(
            from_c.as_ptr(),
            to_c.as_ptr(),
            CLONE_NOFOLLOW | CLONE_NOOWNERCOPY,
        )
    } != 0
    {
        return Ok(false);
    }
    let temporary = Temporary(path);
    if Stamp::of(from)? != before || regular(&temporary.0)?.len() != asset.bytes {
        return Err(io::Error::other("Asset changed during transfer"));
    }
    source(&temporary.0)?.sync_all()?;
    temporary.publish(to)?;
    mark_verified(to, &asset.id)?;
    Ok(true)
}
#[cfg(not(target_os = "macos"))]
fn clone_verified(_: &Path, _: &Path, _: &AssetRef) -> io::Result<bool> {
    Ok(false)
}

#[cfg(target_os = "macos")]
fn publish_file(from: &Path, to: &Path) -> io::Result<()> {
    // renamex_np supports no-clobber atomic rename even on external volumes
    // that don't support hard links, such as exFAT.
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    unsafe extern "C" {
        fn renamex_np(
            from: *const std::ffi::c_char,
            to: *const std::ffi::c_char,
            flags: u32,
        ) -> i32;
    }
    const RENAME_EXCL: u32 = 0x00000004;
    let from = CString::new(from.as_os_str().as_bytes()).map_err(io::Error::other)?;
    let to = CString::new(to.as_os_str().as_bytes()).map_err(io::Error::other)?;
    // Both C strings are live, nul-terminated filesystem paths.
    if unsafe { renamex_np(from.as_ptr(), to.as_ptr(), RENAME_EXCL) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
#[cfg(not(target_os = "macos"))]
fn publish_file(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to)
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn store(name: String, kind: Kind, reader: impl Read, root: &Path) -> io::Result<AssetRef> {
    directory(root)?;
    let (temp, mut file) = Temporary::new(root)?;
    let (id, bytes) = stream(reader, &mut file)?;
    let asset = AssetRef {
        id,
        name,
        kind,
        bytes,
    };
    if !asset.valid() {
        return Err(io::Error::other("Invalid or empty media file"));
    }
    file.sync_all()?;
    drop(file);
    let target = root.join(asset.filename());
    temp.publish(&target)?;
    mark_verified(&target, &asset.id)?;
    Ok(asset)
}
fn stage(source_path: &Path, cache: &Path) -> io::Result<AssetRef> {
    let name = safe_name(
        &source_path
            .file_name()
            .ok_or_else(|| io::Error::other("Invalid media file name"))?
            .to_string_lossy(),
    );
    let kind =
        Kind::from_name(&name).ok_or_else(|| io::Error::other("Unsupported media file type"))?;
    store(name, kind, source(source_path)?, cache)
}
/// Copy an original media file, byte-for-byte, to the current workspace cache.
/// The returned reference survives source-file deletion and can be saved to a project.
pub fn import(path: &Path) -> Result<AssetRef, String> {
    stage(path, &cache_root()).map_err(|e| format!("Could not import media: {e}"))
}

pub(crate) fn import_image(image: &crate::modules::ImageAsset) -> Result<AssetRef, String> {
    let name = embedded_image_name(image);
    let bytes = embedded_hex(image.encoded_png()).map_err(|e| e.to_string())?;
    store(name, Kind::Image, &bytes[..], &cache_root()).map_err(|e| e.to_string())
}

/// Copy a referenced file between immutable stores, checking size and identity.
/// Missing source media remains linked so its metadata and settings survive.
fn transfer(asset: &AssetRef, from: &Path, to: &Path) -> io::Result<()> {
    if !asset.valid() {
        return Err(io::Error::other("Invalid media reference"));
    }
    let path = from.join(asset.filename());
    let input = match source(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if input.metadata()?.len() != asset.bytes {
        return Err(io::Error::other(
            "Asset size does not match the project reference",
        ));
    }
    directory(to)?;
    let target = to.join(asset.filename());
    if target == path {
        return verify(&path, asset);
    }
    // On subsequent saves, check already-present media without creating a new
    // temporary copy. Changed files must be reverified before reuse.
    if target.exists() {
        verify(&path, asset)?;
        verify(&target, asset)?;
        return Ok(());
    }
    if clone_verified(&path, &target, asset)? {
        return Ok(());
    }
    let (temp, mut file) = Temporary::new(to)?;
    let before = Stamp::of(&path)?;
    let (id, bytes) = stream(input, &mut file)?;
    if id != asset.id || bytes != asset.bytes || before != Stamp::of(&path)? {
        return Err(io::Error::other(
            "Asset content does not match the project reference",
        ));
    }
    file.sync_all()?;
    drop(file);
    temp.publish(&target)?;
    mark_verified(&path, &asset.id)?;
    mark_verified(&target, &asset.id)
}

pub fn scene_assets(state: &crate::project::SceneState) -> impl Iterator<Item = &AssetRef> {
    state.panes.iter().flat_map(|pane| {
        pane.settings
            .iter()
            .filter_map(crate::modules::ModuleSettings::media_asset)
    })
}
pub(crate) fn valid_book(book: &crate::scenes::Book) -> bool {
    // A filename maps to one immutable asset. A malformed project cannot
    // assign two conflicting file sizes or kinds to the same managed path.
    let mut files = HashMap::new();
    referenced(book).into_iter().all(|asset| {
        asset.valid()
            && files
                .insert(asset.filename(), asset)
                .is_none_or(|existing| existing == asset)
    })
}
fn referenced(book: &crate::scenes::Book) -> HashSet<&AssetRef> {
    book.media
        .iter()
        .filter_map(|resource| match resource {
            super::Resource::Disk(asset) => Some(asset),
            _ => None,
        })
        .chain(
            book.scenes
                .iter()
                .flat_map(|scene| scene_assets(&scene.state)),
        )
        .collect()
}
fn embedded_hex(data: &str) -> io::Result<Vec<u8>> {
    if !data.len().is_multiple_of(2) {
        return Err(io::Error::other("Invalid embedded media"));
    }
    data.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let digit = |byte: u8| {
                (byte as char)
                    .to_digit(16)
                    .ok_or_else(|| io::Error::other("Invalid embedded media"))
            };
            Ok((digit(pair[0])? * 16 + digit(pair[1])?) as u8)
        })
        .collect()
}
fn embedded_image_name(image: &crate::modules::ImageAsset) -> String {
    let stem = Path::new(image.name())
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Image");
    let stem = safe_name(stem);
    let stem = if stem.is_empty() { "Image" } else { &stem };
    safe_name(&format!("{stem}.png"))
}
fn mirror_image(image: &crate::modules::ImageAsset, assets: &Path) -> io::Result<()> {
    if *image == crate::modules::ImageAsset::starter() {
        return Ok(());
    }
    // Older texture data stores decoded/reduced PNG bytes even for JPG imports.
    let name = embedded_image_name(image);
    let bytes = embedded_hex(image.encoded_png())?;
    store(name, Kind::Image, &bytes[..], assets)?;
    Ok(())
}
fn mirror_file(name: &str, data: &str, assets: &Path) -> io::Result<()> {
    let name = safe_name(name);
    let Some(kind) = Kind::from_name(&name) else {
        // Unknown historical resources remain embedded in the legacy document.
        return Ok(());
    };
    let bytes = embedded_hex(data)?;
    store(name, kind, &bytes[..], assets)?;
    Ok(())
}

pub(crate) fn save_project(book: &crate::scenes::Book, path: &Path) -> Result<(), String> {
    save_project_in(book, path, &cache_root())
        .map_err(|e| format!("Could not save project assets: {e}"))
}
fn save_project_in(book: &crate::scenes::Book, path: &Path, cache: &Path) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing project folder"))?;
    let assets = parent.join(ASSETS_FOLDER);
    let refs = referenced(book);
    let scene_images = || {
        book.scenes
            .iter()
            .flat_map(|s| super::scene_images(&s.state))
    };
    let scene_files = || {
        book.scenes
            .iter()
            .flat_map(|s| super::scene_files(&s.state))
    };
    let folder_project = parent
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|folder| {
            path.file_name().and_then(|n| n.to_str()) == Some(&format!("{folder}.symphos.json"))
        });
    if folder_project
        || !refs.is_empty()
        || !book.media.is_empty()
        || scene_images().next().is_some()
        || scene_files().next().is_some()
    {
        directory(&assets)?;
    }
    if !refs.is_empty() && cache.exists() {
        directory(cache)?;
    }
    for asset in refs {
        transfer(asset, cache, &assets)?;
    }
    // Old projects keep their embedded pixel/texture representation, plus an
    // accessible copy on disk. New imports are disk-backed from the outset.
    for resource in &book.media {
        match resource {
            super::Resource::Image(image) => mirror_image(image, &assets)?,
            super::Resource::File(file) => mirror_file(&file.name, &file.data, &assets)?,
            super::Resource::Disk(_) => {}
        }
    }
    for image in scene_images() {
        mirror_image(image, &assets)?;
    }
    for (name, data) in scene_files() {
        mirror_file(name, data, &assets)?;
    }
    Ok(())
}

fn owns_assets_folder(project: &Path, parent: &Path) -> bool {
    // A renamed project folder still has a single Symphos document. However,
    // the same legacy parent can hold multiple standalone JSON files.
    project
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(".symphos.json"))
        && fs::read_dir(parent).is_ok_and(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| {
                    entry.file_type().is_ok_and(|t| t.is_file())
                        && entry
                            .file_name()
                            .to_str()
                            .is_some_and(|name| name.ends_with(".symphos.json"))
                })
                .take(2)
                .count()
                == 1
        })
}
pub(crate) fn open_project(book: &mut crate::scenes::Book, path: &Path) {
    open_project_in(book, path, &cache_root());
}
fn open_project_in(book: &mut crate::scenes::Book, path: &Path, cache: &Path) {
    let Some(parent) = path.parent() else { return };
    let assets = parent.join(ASSETS_FOLDER);
    if !fs::symlink_metadata(&assets).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink()) {
        return;
    }
    for asset in referenced(book) {
        if let Err(error) = transfer(asset, &assets, cache) {
            // Preserve the document even if an asset was removed, damaged, or replaced.
            log::warn!("Could not load media {}: {error}", asset.name);
        }
    }
    if owns_assets_folder(path, parent) {
        discover_assets(book, &assets, cache);
    }
}

fn is_managed_name(name: &str) -> bool {
    name.split_once('-').is_some_and(|(id, rest)| {
        id.len() == 32
            && id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && !rest.is_empty()
    })
}

/// Users can also copy files directly into the named Assets directory. On open,
/// discover these ordinary names alongside already-referenced managed files.
fn discover_assets(book: &mut crate::scenes::Book, assets: &Path, cache: &Path) {
    let mut known: HashSet<_> = referenced(book).into_iter().cloned().collect();
    let Ok(entries) = fs::read_dir(assets) else {
        return;
    };
    let mut candidates: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.file_type().is_ok_and(|t| t.is_file())
                && entry.file_name().to_str().is_some_and(|name| {
                    valid_name(name) && !is_managed_name(name) && Kind::from_name(name).is_some()
                })
        })
        .map(|entry| entry.path())
        .take(super::MAX_ASSETS * 4)
        .collect();
    candidates.sort_unstable();
    for path in candidates {
        if book.media.len() >= super::MAX_ASSETS {
            break;
        }
        // A manual file may remain alongside its managed copy after Save.
        // Compare it against existing verified identities before staging again.
        let existing = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| {
                known
                    .iter()
                    .find(|asset| asset.name == name && verify(&path, asset).is_ok())
            });
        if let Some(asset) = existing {
            let cached = asset.cache_path(cache);
            if verify(&cached, asset).is_ok() {
                continue;
            }
        }
        match stage(&path, cache) {
            Ok(asset) if known.insert(asset.clone()) => {
                super::remember_asset(&mut book.media, asset);
            }
            Ok(_) => {}
            Err(error) => log::warn!("Could not discover media {}: {error}", path.display()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        modules::{ModuleKind, ModulePane, ModuleSettings},
        project::Project,
    };

    struct TestDirectory(PathBuf);
    impl TestDirectory {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "symphos-media-test-{}-{}",
                std::process::id(),
                NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn project() -> Project {
        Project::decode(include_bytes!(
            "../../tests/fixtures/undertow-v2.symphos.json"
        ))
        .unwrap()
    }
    fn save(project: &Project, path: &Path, cache: &Path) {
        project
            .save_with_assets(path, |book, path| {
                save_project_in(book, path, cache).map_err(|e| e.to_string())
            })
            .unwrap();
    }
    fn open(path: &Path, cache: &Path) -> Project {
        Project::open_with_assets(path, |book, path| open_project_in(book, path, cache)).unwrap()
    }

    #[test]
    fn project_media_round_trip_save_as_and_relocate_without_original_or_cache() {
        let dir = TestDirectory::new();
        let root = &dir.0;
        let source = root.join("original clip.mov");
        // The asset store intentionally preserves original bytes without opening a decoder.
        let original = vec![0x39; 1_048_576];
        fs::write(&source, &original).unwrap();
        let cache = root.join("cache");
        let asset = stage(&source, &cache).unwrap();
        assert_eq!(asset.kind, Kind::Video);
        assert_eq!(stage(&source, &cache).unwrap(), asset);
        fs::remove_file(&source).unwrap();
        let mut document = project();
        let mut pane = ModulePane::new(ModuleKind::Video);
        let mut settings = pane.copy_settings();
        let ModuleSettings::Video(video) = &mut settings else {
            panic!("video settings")
        };
        video.asset = Some(asset.clone());
        pane.paste_settings(&settings);
        // Keep this asset only in an inactive scene's saved pane bank, without
        // catalog registration, to exercise all retained references.
        let mut state = document.scenes.current().unwrap().state.clone();
        state.panes[0] = pane.snapshot();
        state.macros = None;
        let active = document.scenes.active_scene;
        document.scenes.insert("Video scene".into(), state).unwrap();
        document.scenes.switch(active).unwrap();
        assert!(document.validate());
        assert!(document.scenes.media.is_empty());
        let path = Project::normalize_save_path(&root.join("Show.symphos.json"));
        assert_eq!(path, root.join("Show/Show.symphos.json"));
        assert_eq!(Project::normalize_save_path(&path), path);
        save(&document, &path, &cache);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(&asset.id));
        assert!(text.contains("original clip.mov"));
        assert!(!text.contains(&cache.display().to_string()));
        assert!(
            text.len() < original.len() * 2,
            "video bytes must not be embedded"
        );
        let saved = path
            .parent()
            .unwrap()
            .join(ASSETS_FOLDER)
            .join(asset.filename());
        assert_eq!(fs::read(&saved).unwrap(), original);
        fs::remove_dir_all(&cache).unwrap();
        let renamed = root.join("Moved Show");
        fs::rename(path.parent().unwrap(), &renamed).unwrap();
        let loaded = open(&renamed, &cache);
        assert!(document.scenes == loaded.scenes);
        assert_eq!(fs::read(asset.cache_path(&cache)).unwrap(), original);
        let save_as = Project::normalize_save_path(&root.join("Second draft.symphos.json"));
        save(&loaded, &save_as, &cache);
        let copy = save_as
            .parent()
            .unwrap()
            .join(ASSETS_FOLDER)
            .join(asset.filename());
        assert_eq!(fs::read(copy).unwrap(), original);
        fs::remove_dir_all(&cache).unwrap();
        fs::remove_dir_all(save_as.parent().unwrap().join(ASSETS_FOLDER)).unwrap();
        let missing = open(&save_as, &cache);
        assert!(missing.scenes == document.scenes);
        assert!(!asset.cache_path(&cache).exists());
        // Saving a project with a missing clip retains the settings for relinking.
        save(&missing, &save_as, &cache);
        assert!(open(&save_as, &cache).scenes == document.scenes);
    }

    #[test]
    fn same_name_assets_keep_their_bytes_and_invalid_references_are_rejected() {
        let dir = TestDirectory::new();
        let file = dir.0.join("clip.mov");
        let cache = dir.0.join("cache");
        fs::write(&file, [1, 2, 3]).unwrap();
        let a = stage(&file, &cache).unwrap();
        fs::write(&file, [4, 5, 6]).unwrap();
        let b = stage(&file, &cache).unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!(fs::read(a.cache_path(&cache)).unwrap(), [1, 2, 3]);
        assert_eq!(fs::read(b.cache_path(&cache)).unwrap(), [4, 5, 6]);
        let mut invalid = a.clone();
        invalid.name = "../clip.mov".into();
        assert!(!invalid.valid());
        invalid.name = a.name.clone();
        invalid.id = "../../evil".into();
        assert!(!invalid.valid());
        assert!(invalid.cache_path(&cache).starts_with(&cache));
        let mut raw = serde_json::to_value(&a).unwrap();
        raw["bytes"] = serde_json::json!(1_000_000_000_000u64);
        assert!(crate::workspace::valid_settings(&raw));
        raw["opacity"] = serde_json::json!(999_999_999);
        assert!(!crate::workspace::valid_settings(&raw));
    }

    #[test]
    fn cached_verification_detects_same_size_edits_and_never_overwrites_an_asset() {
        let dir = TestDirectory::new();
        let source = dir.0.join("clip.mov");
        fs::write(&source, [1, 2, 3]).unwrap();
        let cache = dir.0.join("cache");
        let asset = stage(&source, &cache).unwrap();
        let assets = dir.0.join(ASSETS_FOLDER);
        transfer(&asset, &cache, &assets).unwrap();
        let destination = assets.join(asset.filename());
        let old = Stamp::of(&destination).unwrap();
        transfer(&asset, &cache, &assets).unwrap();
        assert!(old == Stamp::of(&destination).unwrap());
        fs::write(&destination, [9, 8, 7]).unwrap();
        assert!(transfer(&asset, &cache, &assets).is_err());
        assert_eq!(fs::read(&destination).unwrap(), [9, 8, 7]);
        assert_eq!(fs::read(asset.cache_path(&cache)).unwrap(), [1, 2, 3]);
    }

    #[test]
    fn opening_project_discovers_manually_added_files_without_duplicate_managed_assets() {
        let dir = TestDirectory::new();
        let root = &dir.0;
        let cache = root.join("cache");
        let path = Project::normalize_save_path(&root.join("Show.symphos.json"));
        let document = project();
        save(&document, &path, &cache);
        let assets = path.parent().unwrap().join(ASSETS_FOLDER);
        let manual = assets.join("manual clip.mov");
        fs::write(&manual, [5, 8, 3]).unwrap();
        fs::write(assets.join("unrelated.txt"), "metadata").unwrap();
        fs::write(
            assets.join("0123456789abcdef0123456789abcdef-old.png"),
            [1, 2, 3],
        )
        .unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&manual, assets.join("linked.mov")).unwrap();
        let stored = fs::read(&path).unwrap();
        let loaded = open(&path, &cache);
        assert_eq!(loaded.scenes.media.len(), 1);
        let super::super::Resource::Disk(asset) = &loaded.scenes.media[0] else {
            panic!("disk asset")
        };
        assert_eq!(asset.name, "manual clip.mov");
        assert_eq!(fs::read(asset.cache_path(&cache)).unwrap(), [5, 8, 3]);
        assert_eq!(fs::read(&path).unwrap(), stored);
        save(&loaded, &path, &cache);
        let reloaded = open(&path, &cache);
        assert_eq!(reloaded.scenes.media.len(), 1);
        assert!(loaded.scenes == reloaded.scenes);
    }

    #[test]
    fn old_standalone_documents_do_not_discover_shared_parent_assets() {
        let dir = TestDirectory::new();
        let root = &dir.0;
        let cache = root.join("cache");
        let first = root.join("First.symphos.json");
        let second = root.join("Second.symphos.json");
        let document = project();
        save(&document, &first, &cache);
        save(&document, &second, &cache);
        let shared = root.join(ASSETS_FOLDER);
        fs::create_dir_all(&shared).unwrap();
        fs::write(shared.join("other show.mov"), [1, 2, 3]).unwrap();
        assert!(open(&first, &cache).scenes.media.is_empty());
        assert!(open(&second, &cache).scenes.media.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn linked_asset_paths_never_write_outside_the_project() {
        use std::os::unix::fs::symlink;
        let dir = TestDirectory::new();
        let root = &dir.0;
        let source = root.join("real.mov");
        fs::write(&source, [1, 2, 3]).unwrap();
        let link = root.join("link.mov");
        symlink(&source, &link).unwrap();
        let cache = root.join("cache");
        assert!(stage(&link, &cache).is_err());
        let asset = stage(&source, &cache).unwrap();
        let mut document = project();
        assert!(crate::media::remember_asset(
            &mut document.scenes.media,
            asset.clone()
        ));
        let path = Project::normalize_save_path(&root.join("Show.symphos.json"));
        let parent = path.parent().unwrap();
        fs::create_dir(parent).unwrap();
        let outside = root.join("outside");
        fs::create_dir(&outside).unwrap();
        symlink(&outside, parent.join(ASSETS_FOLDER)).unwrap();
        assert!(save_project_in(&document.scenes, &path, &cache).is_err());
        assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
        fs::remove_file(parent.join(ASSETS_FOLDER)).unwrap();
        fs::create_dir(parent.join(ASSETS_FOLDER)).unwrap();
        let target = parent.join(ASSETS_FOLDER).join(asset.filename());
        symlink(&source, &target).unwrap();
        assert!(save_project_in(&document.scenes, &path, &cache).is_err());
        assert_eq!(fs::read(&source).unwrap(), [1, 2, 3]);
    }

    #[test]
    fn legacy_images_are_mirrored_without_changing_project_representation() {
        let dir = TestDirectory::new();
        let mut document = project();
        let image = crate::modules::ImageAsset::from_bytes(
            "Old picture.jpg",
            include_bytes!("../../assets/waterfall/starter.jpeg"),
        )
        .unwrap();
        assert!(super::super::remember(
            &mut document.scenes.media,
            image.clone()
        ));
        let path = Project::normalize_save_path(&dir.0.join("Legacy.symphos.json"));
        save(&document, &path, &dir.0.join("cache"));
        let assets = path.parent().unwrap().join(ASSETS_FOLDER);
        let files: Vec<_> = fs::read_dir(assets)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1);
        assert!(
            files[0]
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("Old picture.png")
        );
        assert_eq!(
            fs::read(&files[0]).unwrap(),
            embedded_hex(image.encoded_png()).unwrap()
        );
        assert!(open(&path, &dir.0.join("cache")).scenes == document.scenes);
    }
}

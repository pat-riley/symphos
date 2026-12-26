//! Resolve names only at record time. A destination may be on a removable volume.
use super::native;
use std::{
    io,
    path::{Path, PathBuf},
};

pub(super) struct Destination {
    pub folder: PathBuf,
    pub name: String,
}
impl Default for Destination {
    fn default() -> Self {
        Self {
            folder: native::folder(false).unwrap_or_default(),
            name: String::new(),
        }
    }
}

impl Destination {
    pub fn valid_name(&self) -> bool {
        let name = self.name.trim();
        name.is_empty()
            || (!name.starts_with('.') && !name.contains(['/', ':', '\0']) && name.len() <= 230)
    }

    pub fn next_path(&self) -> Result<PathBuf, String> {
        if !self.valid_name() {
            return Err("Use a short filename without a leading dot, slash or colon.".into());
        }
        if !self.folder.is_absolute() || !self.folder.is_dir() {
            return Err("Recording folder unavailable. Choose another folder in Export.".into());
        }
        let mut name = self.name.trim().to_owned();
        if name.is_empty() {
            name = native::default_name();
        }
        if name.to_ascii_lowercase().ends_with(".mp4") {
            name.truncate(name.len() - 4);
        }
        unique_path(
            &self.folder.join(format!("{name}.mp4")),
            |path| match path.symlink_metadata() {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e),
                Ok(_) => Err(io::ErrorKind::AlreadyExists.into()),
            },
        )
        .map_err(|e| format!("Cannot use this recording folder. {e}"))
    }
}

// Check before capture for accurate UI feedback, then publish with an exclusive
// rename. A second instance can create the same name during a long take.
fn unique_path(
    path: &Path,
    mut attempt: impl FnMut(&Path) -> io::Result<()>,
) -> io::Result<PathBuf> {
    let mut candidate = path.to_owned();
    for n in 2.. {
        match attempt(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                let ext = path.extension().unwrap_or_default().to_string_lossy();
                candidate = path.with_file_name(format!("{stem} ({n}).{ext}"));
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

pub(super) fn publish(temp: &Path, path: &Path) -> io::Result<PathBuf> {
    unique_path(path, |candidate| {
        crate::media::files::publish_file(temp, candidate)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn takes_keep_their_directory_and_never_replace_another_recording() {
        let folder = std::env::temp_dir().join(format!("symphos-takes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut dest = Destination {
            folder: folder.clone(),
            name: String::new(),
        };
        let default = dest.next_path().unwrap();
        assert!(default.starts_with(&folder));
        assert!(
            default
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .starts_with("Symphos ")
        );
        for invalid in ["../test", ".secret", "a/b", "/tmp/movie", "a:b"] {
            dest.name = invalid.into();
            assert!(dest.next_path().is_err());
        }
        dest.name = "Concert.MP4".into();
        let first = dest.next_path().unwrap();
        assert_eq!(first, folder.join("Concert.mp4"));
        std::fs::write(&first, b"first").unwrap();
        let temp = folder.join(".temp.mp4");
        std::fs::write(&temp, b"second").unwrap();
        let second = publish(&temp, &first).unwrap();
        assert_eq!(second, folder.join("Concert (2).mp4"));
        assert_eq!(std::fs::read(first).unwrap(), b"first");
        assert_eq!(std::fs::read(second).unwrap(), b"second");
        assert_eq!(dest.next_path().unwrap(), folder.join("Concert (3).mp4"));
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(dest.next_path().is_err());
    }
}

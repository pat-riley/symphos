//! Native disk-backed video decoding. A worker owns the decoder and publishes
//! only its latest image; editor, mixer, and output can share the same handle.
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[cfg(not(target_os = "macos"))]
#[derive(Clone, Debug)]
pub struct Video;

#[cfg(not(target_os = "macos"))]
impl Video {
    pub fn open(_path: &Path) -> Result<Self, String> {
        Err("Video playback currently requires macOS and AVFoundation.".into())
    }
    pub fn duration(&self) -> f64 {
        0.
    }
    pub fn size(&self) -> [usize; 2] {
        [0, 0]
    }
    pub fn frame(
        &self,
        _position: f64,
        _playing: bool,
        _rate: f32,
    ) -> Option<Arc<egui::ColorImage>> {
        None
    }
    pub fn error(&self) -> Option<String> {
        Some("Video playback is unavailable on this platform.".into())
    }
}

#[cfg(not(target_os = "macos"))]
pub fn choose() -> Result<Option<PathBuf>, String> {
    let result = std::process::Command::new("zenity").args(["--file-selection","--title=Import media","--file-filter=Media | *.png *.jpg *.jpeg *.bmp *.mp4 *.mov *.m4v *.gif *.wav *.aiff *.mp3 *.m4a *.flac"]).output().map_err(|_| "Install zenity to choose a media file.".to_owned())?;
    Ok(result
        .status
        .success()
        .then(|| PathBuf::from(String::from_utf8_lossy(&result.stdout).trim())))
}

#[cfg(not(target_os = "macos"))]
pub fn still(_path: &Path) -> Result<Arc<egui::ColorImage>, String> {
    Err("This still image format requires macOS ImageIO.".into())
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use arc_swap::ArcSwapOption;
    use std::{
        ffi::{CStr, CString, c_char, c_void},
        os::unix::ffi::{OsStrExt, OsStringExt},
        sync::{
            atomic::{AtomicU64, Ordering},
            mpsc::{self, Receiver, SyncSender},
        },
        thread,
    };

    unsafe extern "C" {
        fn symphos_media_choose() -> *mut c_char;
        fn symphos_project_path_free(path: *mut c_char);
        fn symphos_media_still(
            path: *const c_char,
            width: *mut usize,
            height: *mut usize,
            error: *mut c_char,
            capacity: usize,
        ) -> *mut u8;
        fn symphos_media_pixels_free(pixels: *mut u8);
        fn symphos_video_open(
            path: *const c_char,
            width: *mut usize,
            height: *mut usize,
            duration: *mut f64,
            error: *mut c_char,
            capacity: usize,
        ) -> *mut c_void;
        fn symphos_video_frame(
            handle: *mut c_void,
            position: f64,
            rgba: *mut u8,
            length: usize,
            error: *mut c_char,
            capacity: usize,
        ) -> i32;
        fn symphos_video_close(handle: *mut c_void);
    }

    pub fn choose() -> Result<Option<PathBuf>, String> {
        let path = unsafe { symphos_media_choose() };
        if path.is_null() {
            return Ok(None);
        }
        let name = unsafe { CStr::from_ptr(path) }.to_bytes().to_vec();
        unsafe { symphos_project_path_free(path) };
        Ok(Some(PathBuf::from(std::ffi::OsString::from_vec(name))))
    }

    fn message(error: &[c_char]) -> String {
        unsafe { CStr::from_ptr(error.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }

    /// Decode HEIC, TIFF, WebP and other formats supported by the native
    /// ImageIO service. Call this on the media worker, preserving caller's
    /// orientation, alpha and a maximum decoded edge of 4096 pixels.
    pub fn still(path: &Path) -> Result<Arc<egui::ColorImage>, String> {
        let path = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| "Invalid image path.".to_owned())?;
        let mut width = 0;
        let mut height = 0;
        let mut error = [0; 1024];
        let pixels = unsafe {
            symphos_media_still(
                path.as_ptr(),
                &mut width,
                &mut height,
                error.as_mut_ptr(),
                error.len(),
            )
        };
        if pixels.is_null() {
            return Err(message(&error));
        }
        // The native allocation is already bounded and dimension-checked.
        struct Buffer(*mut u8);
        impl Drop for Buffer {
            fn drop(&mut self) {
                unsafe { symphos_media_pixels_free(self.0) };
            }
        }
        let buffer = Buffer(pixels);
        let bytes = unsafe { std::slice::from_raw_parts(buffer.0, width * height * 4) };
        Ok(Arc::new(egui::ColorImage::from_rgba_unmultiplied(
            [width, height],
            bytes,
        )))
    }

    struct Decoder {
        handle: *mut c_void,
        duration: f64,
        size: [usize; 2],
    }
    impl Decoder {
        fn open(path: &Path) -> Result<Self, String> {
            let path = CString::new(path.as_os_str().as_bytes())
                .map_err(|_| "Invalid video path.".to_owned())?;
            let mut width = 0;
            let mut height = 0;
            let mut duration = 0.;
            let mut error = [0; 1024];
            let handle = unsafe {
                symphos_video_open(
                    path.as_ptr(),
                    &mut width,
                    &mut height,
                    &mut duration,
                    error.as_mut_ptr(),
                    error.len(),
                )
            };
            if handle.is_null() {
                return Err(message(&error));
            }
            Ok(Self {
                handle,
                duration,
                size: [width, height],
            })
        }
        fn read(&mut self, position: f64, rgba: &mut [u8]) -> Result<bool, String> {
            let mut error = [0; 1024];
            let status = unsafe {
                symphos_video_frame(
                    self.handle,
                    position,
                    rgba.as_mut_ptr(),
                    rgba.len(),
                    error.as_mut_ptr(),
                    error.len(),
                )
            };
            if status < 0 {
                Err(message(&error))
            } else {
                Ok(status > 0)
            }
        }
    }
    impl Drop for Decoder {
        fn drop(&mut self) {
            unsafe { symphos_video_close(self.handle) }
        }
    }

    #[derive(Default)]
    struct Shared {
        position: AtomicU64,
        image: ArcSwapOption<egui::ColorImage>,
        error: ArcSwapOption<String>,
    }
    #[derive(Clone)]
    pub struct Video {
        duration: f64,
        size: [usize; 2],
        shared: Arc<Shared>,
        wake: SyncSender<()>,
    }
    impl std::fmt::Debug for Video {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("Video")
                .field("duration", &self.duration)
                .field("size", &self.size)
                .finish_non_exhaustive()
        }
    }

    // Blocking metadata probe and sample reads occur exclusively in this
    // worker. Coalescing requests avoids a queue of stale frames during seeks
    // or bursts from multiple viewports. Disconnecting the last handle stops
    // the worker after its current decode, with no UI-thread join.
    fn decode(
        path: PathBuf,
        shared: Arc<Shared>,
        wake: Receiver<()>,
        metadata: SyncSender<Result<([usize; 2], f64), String>>,
    ) {
        let mut decoder = match Decoder::open(&path) {
            Ok(decoder) => decoder,
            Err(error) => {
                let _ = metadata.send(Err(error));
                return;
            }
        };
        if metadata.send(Ok((decoder.size, decoder.duration))).is_err() {
            return;
        }
        let mut rgba = vec![0; decoder.size[0] * decoder.size[1] * 4];
        let mut previous = None;
        loop {
            let position = f64::from_bits(shared.position.load(Ordering::Acquire));
            if previous != Some(position) {
                match decoder.read(position, &mut rgba) {
                    Ok(true) => {
                        shared.image.store(Some(Arc::new(
                            egui::ColorImage::from_rgba_unmultiplied(decoder.size, &rgba),
                        )));
                        shared.error.store(None);
                    }
                    Ok(false) => {
                        shared.error.store(None);
                    }
                    Err(error) => {
                        shared.error.store(Some(Arc::new(error)));
                    }
                }
                previous = Some(position);
            }
            if wake.recv().is_err() {
                break;
            }
        }
    }

    impl Video {
        /// Validate a local video and start its decoder. Import and project
        /// restore should call this on a worker since probing may read disk.
        pub fn open(path: &Path) -> Result<Self, String> {
            if !path.is_file() {
                return Err("Video file is missing or is not a regular file.".into());
            }
            let shared = Arc::new(Shared::default());
            let (wake, requests) = mpsc::sync_channel(1);
            let (meta, ready) = mpsc::sync_channel(1);
            let source = path.to_owned();
            let worker = shared.clone();
            thread::Builder::new()
                .name("symphos-video".into())
                .spawn(move || decode(source, worker, requests, meta))
                .map_err(|e| format!("Could not start video decoder: {e}"))?;
            let (size, duration) = ready
                .recv()
                .map_err(|_| "Video decoder stopped unexpectedly.".to_owned())??;
            Ok(Self {
                duration,
                size,
                shared,
                wake,
            })
        }
        pub fn duration(&self) -> f64 {
            self.duration
        }
        pub fn size(&self) -> [usize; 2] {
            self.size
        }

        /// Request a timeline position and immediately return the most recent
        /// completed frame. Position is authoritative for seeks, pause, trim,
        /// loop, speed and reverse playback. The caller computes it once for
        /// all rendering contexts, so sharing a decoder never advances time.
        pub fn frame(
            &self,
            position: f64,
            _playing: bool,
            _rate: f32,
        ) -> Option<Arc<egui::ColorImage>> {
            if position.is_finite() {
                let bits = position.clamp(0., self.duration).to_bits();
                if self.shared.position.swap(bits, Ordering::AcqRel) != bits {
                    let _ = self.wake.try_send(());
                }
            }
            self.shared.image.load_full()
        }
        pub fn error(&self) -> Option<String> {
            self.shared.error.load_full().map(|error| (*error).clone())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::time::{Duration, Instant};

        #[test]
        fn gif_preserves_variable_frame_timing_and_reuses_paused_frame() {
            // Generated two-frame 2×2 GIF with a 250ms red frame and 750ms
            // blue frame. Keep the tiny fixture local to the test, requiring
            // no file downloads, GIF dependency or Apple hardware decoder.
            let gif = [
                0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x02, 0x00, 0x02, 0x00, 0x81, 0x00, 0x00, 0xff,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x21, 0xff, 0x0b,
                0x4e, 0x45, 0x54, 0x53, 0x43, 0x41, 0x50, 0x45, 0x32, 0x2e, 0x30, 0x03, 0x01, 0x00,
                0x00, 0x00, 0x21, 0xf9, 0x04, 0x00, 0x19, 0x00, 0x00, 0x00, 0x2c, 0x00, 0x00, 0x00,
                0x00, 0x02, 0x00, 0x02, 0x00, 0x00, 0x08, 0x06, 0x00, 0x01, 0x08, 0x04, 0x10, 0x10,
                0x00, 0x21, 0xf9, 0x04, 0x01, 0x4b, 0x00, 0x01, 0x00, 0x2c, 0x00, 0x00, 0x00, 0x00,
                0x02, 0x00, 0x02, 0x00, 0x81, 0x00, 0x00, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00, 0x08, 0x06, 0x00, 0x01, 0x08, 0x04, 0x10, 0x10, 0x00, 0x3b,
            ];
            let path =
                std::env::temp_dir().join(format!("symphos-video-gif-{}.gif", std::process::id()));
            std::fs::write(&path, gif).unwrap();
            let video = Video::open(&path).unwrap();
            assert_eq!(video.size(), [2, 2]);
            assert!((video.duration() - 1.).abs() < 0.001);
            let frame_at = |position, color| {
                let deadline = Instant::now() + Duration::from_secs(2);
                loop {
                    if let Some(image) = video.frame(position, false, 1.)
                        && image.pixels[0] == color
                    {
                        return image;
                    }
                    assert!(video.error().is_none(), "{:?}", video.error());
                    assert!(Instant::now() < deadline, "GIF seek timed out");
                    thread::sleep(Duration::from_millis(5));
                }
            };
            let first = frame_at(0., egui::Color32::RED);
            assert!(Arc::ptr_eq(&first, &frame_at(0.24, egui::Color32::RED)));
            let second = frame_at(0.26, egui::Color32::BLUE);
            assert!(!Arc::ptr_eq(&first, &second));
            assert!(Arc::ptr_eq(&second, &frame_at(1., egui::Color32::BLUE)));
            frame_at(0.1, egui::Color32::RED);
            drop(video);
            std::fs::remove_file(path).unwrap();
        }

        #[test]
        #[ignore = "requires native AVFoundation video encoding and decoding"]
        fn decodes_disk_video_and_backward_seek_without_blocking_preview() {
            let path = std::env::temp_dir()
                .join(format!("symphos-video-decoder-{}.mp4", std::process::id()));
            let _ = std::fs::remove_file(&path);
            // The native encoder is the same component we exercise for Export.
            // Two seconds of distinct solid-color frames make seek tests robust
            // to small chroma differences in the hardware codec.
            let mut encoder =
                crate::recording::native::Encoder::open(&path, [96, 64], 30, 48000).unwrap();
            for frame in 0..60 {
                let color = if frame < 30 {
                    [0, 0, 240, 255]
                } else {
                    [240, 0, 0, 255]
                };
                let bytes = color.repeat(96 * 64);
                let deadline = Instant::now() + Duration::from_secs(2);
                while !encoder.video(&bytes, f64::from(frame) / 30.).unwrap() {
                    assert!(Instant::now() < deadline, "encoder remained busy");
                    thread::sleep(Duration::from_millis(2));
                }
            }
            encoder.finish(2.).unwrap();
            let video = Video::open(&path).unwrap();
            assert_eq!(video.size(), [96, 64]);
            assert!((video.duration() - 2.).abs() < 0.05);
            let assert_frame = |position: f64, red: bool| {
                let deadline = Instant::now() + Duration::from_secs(5);
                loop {
                    let start = Instant::now();
                    let image = video.frame(position, false, 1.);
                    assert!(start.elapsed() < Duration::from_millis(30));
                    if let Some(image) = image {
                        let pixel = image.pixels[1000];
                        if (red && pixel.r() > 180 && pixel.b() < 50)
                            || (!red && pixel.b() > 180 && pixel.r() < 50)
                        {
                            return image;
                        }
                    }
                    assert!(video.error().is_none(), "{:?}", video.error());
                    assert!(Instant::now() < deadline, "seek to {position} timed out");
                    thread::sleep(Duration::from_millis(5));
                }
            };
            let first = assert_frame(0., true);
            assert!(Arc::ptr_eq(
                &first,
                &video.clone().frame(0., false, 1.).unwrap()
            ));
            let second = assert_frame(1.5, false);
            assert!(!Arc::ptr_eq(&first, &second));
            // Reverse at a 120 Hz presentation cadence. The decoder should
            // move into preceding video frames even if each request changes
            // by less than one source-frame duration.
            for tick in (100..180).rev() {
                video.frame(f64::from(tick) / 120., true, -1.);
                thread::sleep(Duration::from_millis(8));
            }
            assert_frame(100. / 120., true);
            assert_frame(0.25, true);
            assert_frame(2., false);
            assert_frame(0., true);
            drop(video);
            std::fs::remove_file(path).unwrap();
        }
    }
}

#[cfg(target_os = "macos")]
pub use macos::{Video, choose, still};

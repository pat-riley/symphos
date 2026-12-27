//! Live scene recording. Pixels are rendered at output resolution;
//! raw audio is captured before analysis gain/smoothing. Bounded queues never
//! stall the audio callback or wait for the encoder on the UI thread.
pub mod audio;
mod composite;
mod controls;
#[cfg(target_os = "macos")]
mod destination;
#[cfg(target_os = "macos")]
pub(crate) mod native;
pub(crate) mod render;
mod timeline;
use eframe::egui_wgpu;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::Instant,
};

const REC: egui::Color32 = egui::Color32::from_rgb(247, 77, 79);

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
struct Video {
    pixels: render::Pixels,
    time: f64,
}
#[derive(Default)]
struct Stats {
    frames: AtomicU64,
    missed: AtomicU64,
    cadence_missed: AtomicU64,
    gpu_busy: AtomicU64,
    queue_dropped: AtomicU64,
    encoder_missed: AtomicU64,
    audio_dropped: Arc<AtomicU64>,
    audio_frames: AtomicU64,
    #[cfg(target_os = "macos")]
    samples: Option<SyncSender<timeline::Sample>>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Codec {
    #[default]
    H264,
    Hevc,
}
impl Codec {
    const ALL: [Self; 2] = [Self::H264, Self::Hevc];
    fn label(self) -> &'static str {
        match self {
            Self::H264 => "H.264 · compatible",
            Self::Hevc => "HEVC · efficient",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Quality {
    Compact,
    #[default]
    High,
    Maximum,
    Custom(u16), // tenths of a megabit per second
}
impl Quality {
    const ALL: [Self; 3] = [Self::Compact, Self::High, Self::Maximum];
    fn label(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::High => "High",
            Self::Maximum => "Maximum",
            Self::Custom(_) => "Custom bitrate",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Encoding {
    pub codec: Codec,
    pub quality: Quality,
}
impl Encoding {
    fn video_bitrate(self, size: [u32; 2], fps: u32) -> u64 {
        // Preserve the existing high-quality H.264 target. Efficient HEVC and
        // compact captures use lower rates; Maximum favors tiny, moving details.
        let pixels = u64::from(size[0]) * u64::from(size[1]) * u64::from(fps);
        let (numerator, denominator, minimum) = match (self.codec, self.quality) {
            (_, Quality::Custom(rate)) => return u64::from(rate.clamp(10, 1800)) * 100_000,
            (Codec::H264, Quality::Compact) => (1, 10, 4_000_000),
            (Codec::H264, Quality::High) => (1, 5, 8_000_000),
            (Codec::H264, Quality::Maximum) => (1, 3, 12_000_000),
            (Codec::Hevc, Quality::Compact) => (3, 50, 3_000_000),
            (Codec::Hevc, Quality::High) => (13, 100, 6_000_000),
            (Codec::Hevc, Quality::Maximum) => (1, 4, 10_000_000),
        };
        (pixels * numerator / denominator).clamp(minimum, 180_000_000)
    }
}

#[cfg(test)]
#[test]
fn encoding_quality_changes_bitrate_without_exceeding_supported_ceiling() {
    for codec in Codec::ALL {
        let rates = Quality::ALL
            .map(|quality| Encoding { codec, quality }.video_bitrate([1920, 1080], 120));
        assert!(rates.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(
            Encoding {
                codec,
                quality: Quality::Maximum
            }
            .video_bitrate([3840, 2160], 120)
                <= 180_000_000
        );
    }
    assert_eq!(
        Encoding::default().video_bitrate([1920, 1080], 60),
        24_883_200
    );
}

#[test]
fn export_targets_follow_pixels_unless_bitrate_is_custom() {
    let recorder = Recorder::default();
    assert!(recorder.source.is_none() && recorder.full_resolution());
    let encoding = recorder.encoding;
    assert_eq!(encoding.codec, Codec::Hevc);
    let hd = encoding.video_bitrate([1920, 1080], 60);
    assert_eq!(hd, 16_174_080);
    assert_eq!(encoding.video_bitrate([3840, 2160], 60), 4 * hd);
    for codec in Codec::ALL {
        let manual = Encoding {
            codec,
            quality: Quality::Custom(127),
        };
        assert_eq!(manual.video_bitrate([1234, 678], 30), 12_700_000);
        assert_eq!(manual.video_bitrate([3840, 2160], 60), 12_700_000);
    }
}

fn valid_size(size: [u32; 2]) -> bool {
    size.iter().all(|n| (64..=4096).contains(n) && n % 2 == 0) && size[0] * size[1] <= 4096 * 2160
}

struct Saved {
    path: PathBuf,
    summary: String,
}

struct Session {
    ready: Receiver<()>,
    armed: bool,
    audio_send: SyncSender<audio::Chunk>,
    started: Instant,
    running: Arc<AtomicBool>,
    send: SyncSender<Video>,
    result: Receiver<Result<Saved, String>>,
    stats: Arc<Stats>,
    output: render::Output,
    next_frame: u64,
    last_ui_frame: Option<u64>,
    stopping: bool,
    stop_time: Arc<AtomicU64>,
    worker: Option<std::thread::JoinHandle<()>>,
}

/// Deliver an evenly spaced movie timeline despite small display wakeup
/// variations. Keep the next due slot until the clock is more than a whole
/// frame late, and tolerate an early repaint by less than one frame period.
fn capture_tick(time: f64, fps: u32, next: u64) -> Option<u64> {
    let position = time * f64::from(fps);
    if position + 0.65 < next as f64 {
        return None;
    }
    let missed = (position - next as f64 - 0.65).floor().max(0.) as u64;
    Some(next.saturating_add(missed))
}

#[cfg(test)]
#[test]
fn capture_tick_tolerates_vsync_jitter_without_hiding_real_misses() {
    let mut next = 0;
    // Alternating timing drift around the old half-frame rounding boundary
    // must yield consecutive movie frames with one render per display wake.
    for tick in 0_u64..120 {
        let jitter = if tick.is_multiple_of(2) { 0.40 } else { 0.60 };
        let captured = capture_tick((tick as f64 + jitter) / 60., 60, next);
        assert_eq!(captured, Some(tick));
        next = tick + 1;
    }
    assert_eq!(capture_tick(120.0 / 60., 60, next), Some(120));
    assert_eq!(capture_tick(118.0 / 60., 60, next), None);
    assert_eq!(capture_tick(124.2 / 60., 60, next), Some(123));
}
struct CaptureRate {
    started: Instant,
    sampled: Instant,
    frames: u64,
    fps: f32,
}
impl CaptureRate {
    fn sample(&mut self, now: Instant, frames: u64) {
        let elapsed = now.saturating_duration_since(self.sampled).as_secs_f32();
        if elapsed >= 1. {
            self.fps = frames.saturating_sub(self.frames) as f32 / elapsed;
            self.sampled = now;
            self.frames = frames;
        } else if self.sampled == self.started {
            // During the first second, give a useful estimate from capture start.
            self.fps = frames as f32 / elapsed.max(0.001);
        }
    }
}
pub struct Recorder {
    pub open: bool,
    size: [u32; 2],
    fps: u32,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    state: Option<egui_wgpu::RenderState>,
    session: Option<Session>,
    notice: Option<String>,
    // None records Master. A track is identified by its instance, never its tile position.
    pub(crate) source: Option<String>,
    pub(crate) monitor: Option<Box<crate::output::Window>>,
    native_effects: bool,
    encoding: Encoding,
    capture_rate: Option<CaptureRate>,
    #[cfg(all(feature = "development", target_os = "macos"))]
    last_capture: Option<serde_json::Value>,
    #[cfg(target_os = "macos")]
    destination: destination::Destination,
    file: Option<PathBuf>,
    saved_at: Option<Instant>,
    timeline: timeline::Timeline,
    samples: Option<Receiver<timeline::Sample>>,
}
impl Default for Recorder {
    fn default() -> Self {
        Self {
            open: false,
            size: [1920, 1080],
            fps: 60,
            state: None,
            session: None,
            notice: None,
            source: None,
            monitor: None,
            native_effects: true,
            encoding: Encoding {
                codec: Codec::Hevc,
                quality: Quality::High,
            },
            capture_rate: None,
            #[cfg(all(feature = "development", target_os = "macos"))]
            last_capture: None,
            #[cfg(target_os = "macos")]
            destination: Default::default(),
            file: None,
            saved_at: None,
            timeline: Default::default(),
            samples: None,
        }
    }
}
impl Recorder {
    pub fn new(state: Option<egui_wgpu::RenderState>) -> Self {
        let mut recorder = Self::default();
        recorder.state = state;
        recorder
    }
    pub(crate) fn source_index(
        &self,
        panes: &[crate::modules::ModulePane],
        ids: &[usize],
    ) -> Option<usize> {
        let target = self.source.as_deref()?;
        ids.iter()
            .copied()
            .find(|&i| panes[i].instance_id() == target)
    }

    pub(crate) fn reset_source(&mut self) {
        if self.source.take().is_some() {
            self.stop();
            self.monitor = None;
        }
    }

    pub(crate) fn full_resolution(&self) -> bool {
        self.native_effects
    }

    /// The encoder texture is also the live recording monitor.
    pub fn preview(&self) -> Option<(egui::TextureId, [u32; 2])> {
        self.session
            .as_ref()
            .filter(|s| s.armed && !s.stopping)
            .map(|s| (s.output.id, self.size))
    }
    pub(crate) fn preview_metrics(&mut self) -> Option<([u32; 2], u32, f32, u64)> {
        let Some(session) = self.session.as_ref().filter(|s| s.armed && !s.stopping) else {
            self.capture_rate = None;
            return None;
        };
        let now = Instant::now();
        let rate = self.capture_rate.get_or_insert(CaptureRate {
            started: session.started,
            sampled: session.started,
            frames: 0,
            fps: 0.,
        });
        if rate.started != session.started {
            *rate = CaptureRate {
                started: session.started,
                sampled: session.started,
                frames: 0,
                fps: 0.,
            };
        }
        rate.sample(now, session.stats.frames.load(Ordering::Relaxed));
        Some((
            self.size,
            self.fps,
            rate.fps,
            session.stats.gpu_busy.load(Ordering::Relaxed),
        ))
    }
    pub fn target_fps(&self) -> u32 {
        if self.active() { self.fps } else { 0 }
    }
    pub fn canvas(&self) -> [u32; 2] {
        self.size
    }
    pub(crate) fn master_aspect(&self) -> [u32; 2] {
        if self.source.is_none() {
            self.size
        } else {
            [1920, 1080]
        }
    }
    pub(crate) fn transition_pane(&mut self, id: &str, seconds: f32) {
        if let Some(preview) = &mut self.monitor {
            preview.transition_pane(id, seconds);
        }
        if let Some(s) = self.session.as_mut().filter(|s| s.armed && !s.stopping) {
            s.output.transition_pane(id, seconds);
        }
    }
    pub fn transition(&mut self, seconds: f32) {
        if self.source.is_some() {
            self.reset_source();
            return;
        }
        if let Some(preview) = &mut self.monitor {
            preview.transition(seconds);
        }
        if let Some(s) = self.session.as_mut().filter(|s| s.armed && !s.stopping) {
            s.output.transition(seconds);
        }
    }
    pub fn active(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| !s.stopping && s.running.load(Ordering::Acquire))
    }
    pub fn stop(&mut self) {
        if let Some(s) = &mut self.session {
            s.stop_time
                .compare_exchange(
                    0,
                    s.started.elapsed().as_micros().max(1) as u64,
                    Ordering::AcqRel,
                    Ordering::Relaxed,
                )
                .ok();
            s.stopping = true;
            s.running.store(false, Ordering::Release);
            audio::install(None);
        }
    }
    #[cfg(target_os = "macos")]
    pub(crate) fn start(&mut self, path: PathBuf, rate: u32) -> Result<(), String> {
        if self.session.is_some() {
            return Err("A recording is already active or finishing.".into());
        }
        let state = self.state.clone().ok_or("GPU output is unavailable.")?;
        let size = self.size;
        let fps = self.fps;
        let encoding = self.encoding;
        if !self.valid_canvas() {
            return Err(
                "Choose even dimensions from 64 to 4096 pixels, up to 4096 × 2160 total pixels."
                    .into(),
            );
        }
        let started = Instant::now();
        let running = Arc::new(AtomicBool::new(true));
        let (samples, history) = mpsc::sync_channel(256);
        let stats = Arc::new(Stats {
            samples: Some(samples),
            ..Default::default()
        });
        let (send, video) = mpsc::sync_channel::<Video>(3);
        let (audio_send, audio_rx) = mpsc::sync_channel::<audio::Chunk>(128);
        let (done, result) = mpsc::channel();
        let (ready_send, ready) = mpsc::channel();
        let run = running.clone();
        let counters = stats.clone();
        let stop_time = Arc::new(AtomicU64::new(0));
        let stopped = stop_time.clone();
        let destination = path.clone();
        let worker = std::thread::Builder::new()
            .name("symphos-recording".into())
            .spawn(move || {
                let result = encode_performance(
                    path,
                    size,
                    fps,
                    rate,
                    encoding,
                    started,
                    run,
                    stopped,
                    counters,
                    video,
                    audio_rx,
                    Some(ready_send),
                );
                let _ = done.send(result);
            })
            .map_err(|e| e.to_string())?;
        self.file = Some(destination);
        self.timeline = Default::default();
        self.samples = Some(history);
        let mut output = render::Output::new(state, size, fps);
        output.set_native_effects(self.native_effects);
        self.session = Some(Session {
            ready,
            armed: false,
            audio_send,
            started,
            running,
            send,
            result,
            stats,
            output,
            next_frame: 0,
            last_ui_frame: None,
            stopping: false,
            stop_time,
            worker: Some(worker),
        });
        self.notice = None;
        #[cfg(all(feature = "development", target_os = "macos"))]
        {
            self.last_capture = None;
        }
        Ok(())
    }
    pub fn thumbnail(&self, target: &str) -> Option<egui::TextureId> {
        self.session
            .as_ref()
            .filter(|s| s.armed && !s.stopping)?
            .output
            .thumbnail(target)
    }
    pub(crate) fn has_pane(&self, target: &str) -> bool {
        self.monitor.as_ref().is_some_and(|m| m.has_pane(target))
            || self
                .session
                .as_ref()
                .is_some_and(|s| s.armed && !s.stopping && s.output.has_pane(target))
    }
    pub fn preview_pane(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        target: &str,
        interactive: bool,
        fill: bool,
    ) -> bool {
        if let Some(monitor) = &mut self.monitor {
            monitor.note_preview(rect, ui.ctx().pixels_per_point(), self.size);
            return monitor.preview(ui, rect, target, interactive, fill);
        }
        self.session.as_mut().is_some_and(|s| {
            s.armed && !s.stopping && s.output.preview_pane(ui, rect, target, interactive, fill)
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn render_session(
        s: &mut Session,
        fps: u32,
        ui_frame: u64,
        scene: &mut render::Scene<'_>,
        frame: &crate::analysis::AnalysisFrame,
        theme: &crate::theme::AppTheme,
        live: bool,
    ) {
        if s.last_ui_frame == Some(ui_frame) {
            return;
        }
        s.last_ui_frame = Some(ui_frame);
        if !s.armed {
            if s.ready.try_recv().is_err() {
                return;
            }
            // Compile/lazily allocate the real component output before starting
            // the performance clock or tapping audio. Preview remains available.
            s.output.prepare_mixer();
            s.output
                .draw_scene(scene, frame, theme, live, 0.0, None, &s.stats);
            s.started = Instant::now();
            s.armed = true;
            audio::install(Some(Arc::new(audio::Tap {
                sender: s.audio_send.clone(),
                started: s.started,
                dropped: s.stats.audio_dropped.clone(),
                running: s.running.clone(),
            })));
            // Capture frame zero in this same UI frame. Waiting until the next
            // repaint would skip it whenever UI and recording cadences match.
        }
        let time = s.started.elapsed().as_secs_f64();
        if let Some(tick) = capture_tick(time, fps, s.next_frame) {
            if tick > s.next_frame {
                let missed = tick - s.next_frame;
                s.stats.missed.fetch_add(missed, Ordering::Relaxed);
                s.stats.cadence_missed.fetch_add(missed, Ordering::Relaxed);
            }
            // Timestamp on the requested frame grid. UI wakeup jitter must not
            // turn a 60 FPS recording into irregular 120/40 FPS packet intervals.
            s.output.draw_scene(
                scene,
                frame,
                theme,
                live,
                tick as f64 / f64::from(fps),
                Some(&s.send),
                &s.stats,
            );
            s.next_frame = tick + 1;
        }
    }
    pub fn render(
        &mut self,
        ctx: &egui::Context,
        scene: &mut render::Scene<'_>,
        frame: &crate::analysis::AnalysisFrame,
        theme: &crate::theme::AppTheme,
        live: bool,
    ) {
        if let Some(s) = self
            .session
            .as_mut()
            .filter(|s| !s.stopping && s.running.load(Ordering::Acquire))
        {
            Self::render_session(
                s,
                self.fps,
                ctx.cumulative_frame_nr(),
                scene,
                frame,
                theme,
                live,
            );
        }
    }
    pub fn poll(&mut self) {
        if let Some(session) = &self.session {
            // A stopped/hidden component no longer draws; continue delivering its
            // last GPU readbacks while the encoder drains the bounded queues.
            session.output.poll();
        }
        let completed = self
            .session
            .as_ref()
            .and_then(|s| match s.result.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("The recording worker stopped unexpectedly.".into()))
                }
            });
        if let Some(s) = &self.session
            && s.armed
        {
            let end = s.stop_time.load(Ordering::Acquire);
            self.timeline.elapsed = if end == 0 {
                s.started.elapsed().as_secs_f64()
            } else {
                end as f64 / 1_000_000.
            };
        }
        if let Some(samples) = &self.samples {
            for sample in samples.try_iter() {
                self.timeline.push(sample);
            }
        }
        if let Some(result) = completed {
            #[cfg(all(feature = "development", target_os = "macos"))]
            {
                self.last_capture = Some(self.capture_status());
            }
            // A worker failure must also disarm the audio tap and capture clock.
            // Otherwise a disconnected result channel leaves a permanent
            // "Preparing recorder" or "Recording" state.
            let cancelled = self
                .session
                .as_ref()
                .is_some_and(|s| s.stopping && !s.armed);
            self.stop();
            self.session = None;
            self.samples = None;
            match result {
                Ok(saved) => {
                    self.saved_at = Some(Instant::now());
                    self.file = Some(saved.path);
                    self.notice = Some(saved.summary);
                }
                Err(e) => {
                    self.file = None;
                    self.timeline = Default::default();
                    self.notice = (!cancelled).then(|| format!("Recording failed · {e}"));
                }
            }
        }
    }
    pub fn has_notice(&self) -> bool {
        self.notice.is_some()
    }

    pub fn busy(&self) -> bool {
        self.session.is_some()
    }

    pub fn valid_canvas(&self) -> bool {
        valid_size(self.size)
    }

    pub fn transport(&mut self, ui: &mut egui::Ui, available: bool, rate: u32) {
        let valid = self.valid_canvas();
        let (label, enabled) = match &self.session {
            Some(s) if s.stopping || !s.running.load(Ordering::Acquire) => ("Saving…", false),
            Some(s) if s.armed => ("Stop & save", true),
            Some(_) => ("Cancel", true),
            None => (
                "Record",
                available && valid && self.valid_destination() && cfg!(target_os = "macos"),
            ),
        };
        let color = if self.active() {
            egui::Color32::from_rgb(211, 54, 68)
        } else {
            ui.visuals().selection.bg_fill
        };
        let fg = if self.active() {
            egui::Color32::WHITE
        } else {
            ui.visuals().selection.stroke.color
        };
        let response = ui.add_enabled(
            enabled,
            egui::Button::new(egui::RichText::new(label).color(fg).strong())
                .fill(color)
                .min_size(egui::vec2(95., 25.)),
        );
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::new("test-export-transport"), response.rect));
        if !valid {
            response
                .on_disabled_hover_text("Choose even dimensions up to 4096 × 2160 total pixels.");
            return;
        }
        if response.clicked() {
            self.toggle_capture(rate);
        }
    }
    #[cfg(all(test, feature = "development", target_os = "macos"))]
    pub(crate) fn set_test_size(&mut self, size: [u32; 2]) {
        self.size = size;
    }
    #[cfg(all(test, feature = "development", target_os = "macos"))]
    pub(crate) fn set_test_destination(&mut self, folder: PathBuf, name: String) {
        self.destination = destination::Destination { folder, name };
    }

    pub fn toggle_capture(&mut self, rate: u32) {
        if self.busy() {
            self.stop();
            return;
        }
        #[cfg(target_os = "macos")]
        if let Err(e) = self
            .destination
            .next_path()
            .and_then(|path| self.start(path, rate))
        {
            self.file = None;
            self.timeline = Default::default();
            self.notice = Some(e);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = rate;
    }
    #[cfg(all(feature = "development", target_os = "macos"))]
    pub(crate) fn test_capture(
        &mut self,
        path: PathBuf,
        size: [u32; 2],
        fps: u32,
        encoding: Encoding,
        native_effects: bool,
        rate: u32,
    ) -> Result<(), String> {
        if self.busy() {
            return Err("A recording is already active or finishing.".into());
        }
        if path.exists() {
            return Err("The diagnostic recording destination exists.".into());
        }
        if ![30, 60, 120].contains(&fps) {
            return Err("Invalid recording frame rate.".into());
        }
        self.size = size;
        self.fps = fps;
        self.encoding = encoding;
        self.native_effects = native_effects;
        self.source = None;
        self.start(path, rate)
    }

    #[cfg(all(feature = "development", target_os = "macos"))]
    pub(crate) fn capture_status(&self) -> serde_json::Value {
        let mut status =
            serde_json::json!({"busy":self.busy(), "active":self.active(), "notice":self.notice});
        if let Some(s) = &self.session {
            status["frames"] = s.stats.frames.load(Ordering::Relaxed).into();
            status["missed"] = s.stats.missed.load(Ordering::Relaxed).into();
            status["cadence_missed"] = s.stats.cadence_missed.load(Ordering::Relaxed).into();
            status["gpu_busy"] = s.stats.gpu_busy.load(Ordering::Relaxed).into();
            status["queue_dropped"] = s.stats.queue_dropped.load(Ordering::Relaxed).into();
            status["encoder_missed"] = s.stats.encoder_missed.load(Ordering::Relaxed).into();
            status["audio_frames"] = s.stats.audio_frames.load(Ordering::Relaxed).into();
            status["audio_dropped"] = s.stats.audio_dropped.load(Ordering::Relaxed).into();
            status["armed"] = s.armed.into();
            status["elapsed_seconds"] = if s.stopping {
                (s.stop_time.load(Ordering::Relaxed) as f64 / 1_000_000.).into()
            } else {
                s.started.elapsed().as_secs_f64().into()
            };
        } else if let Some(previous) = &self.last_capture {
            status["completed"] = previous.clone();
        }
        status
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop();
        if let Some(mut session) = self.session.take()
            && let Some(worker) = session.worker.take()
        {
            session.output.finish_readbacks();
            let _ = worker.join();
        }
    }
}

#[cfg(target_os = "macos")]
#[allow(clippy::too_many_arguments)]
fn encode_performance(
    path: PathBuf,
    size: [u32; 2],
    fps: u32,
    rate: u32,
    encoding: Encoding,
    started: Instant,
    run: Arc<AtomicBool>,
    stopped: Arc<AtomicU64>,
    counters: Arc<Stats>,
    video: Receiver<Video>,
    audio_rx: Receiver<audio::Chunk>,
    ready: Option<mpsc::Sender<()>>,
) -> Result<Saved, String> {
    // Finalize beside the destination, then publish without overwriting any take.
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let extension = if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"))
    {
        "mp4"
    } else {
        "mov"
    };
    let temporary = path.with_file_name(format!(".symphos-recording-{unique}.{extension}"));
    let mut finalized = false;
    let result = (|| {
        let mut encoder =
            native::Encoder::open_with_encoding(&temporary, size, fps, rate, encoding)?;
        if let Some(ready) = ready {
            let _ = ready.send(());
        }
        let mut next_image = 0.;
        let mut audio_end: Option<f64> = None;
        let mut stopping_at = None;
        let mut ended_reason = None;
        loop {
            // Bound each drain so an unusually busy audio producer cannot starve video.
            for _ in 0..32 {
                let Ok(chunk) = audio_rx.try_recv() else {
                    break;
                };
                if chunk.rate != rate {
                    // Preserve the performance already captured rather than
                    // discarding it or encoding the new rate at the wrong pitch.
                    ended_reason = Some("Audio sample rate changed; capture stopped");
                    stopped
                        .compare_exchange(
                            0,
                            (chunk.time * 1_000_000.0).max(1.0) as u64,
                            Ordering::AcqRel,
                            Ordering::Relaxed,
                        )
                        .ok();
                    run.store(false, Ordering::Release);
                    break;
                }
                // Sample count, not scheduler jitter, determines consecutive audio
                // timestamps. Keep real gaps after a disconnected source.
                let time = audio_end
                    .filter(|end| chunk.time - *end < 0.1)
                    .unwrap_or(chunk.time);
                if retry_encoder(|| encoder.audio(&chunk.samples, time))? {
                    counters
                        .audio_frames
                        .fetch_add(chunk.samples.len() as u64, Ordering::Relaxed);
                    audio_end = Some(time + chunk.samples.len() as f64 / f64::from(rate));
                    if let Some(tx) = &counters.samples {
                        let block = (rate / 60).max(1) as usize;
                        for (i, samples) in chunk.samples.chunks(block).enumerate() {
                            let peak = samples
                                .iter()
                                .flatten()
                                .fold(0.0_f32, |v, x| v.max(x.abs()));
                            let t = time + (i * block) as f64 / f64::from(rate);
                            let _ = tx.try_send(timeline::Sample::Audio(t, peak));
                        }
                    }
                } else {
                    audio_end = None;
                    counters
                        .audio_dropped
                        .fetch_add(chunk.samples.len() as u64, Ordering::Relaxed);
                }
            }
            match video.recv_timeout(std::time::Duration::from_millis(5)) {
                Ok(frame) => {
                    if frame.pixels.with_bytes(|bytes, stride| {
                        let accepted =
                            retry_encoder(|| encoder.video_strided(bytes, stride, frame.time))?;
                        if accepted
                            && let Some(tx) = &counters.samples
                            && timeline::sample_video(frame.time, &mut next_image)
                        {
                            let _ = tx.try_send(timeline::Sample::Video(
                                frame.time,
                                timeline::thumbnail(bytes, stride, size),
                            ));
                        }
                        Ok(accepted)
                    })? {
                        counters.frames.fetch_add(1, Ordering::Relaxed);
                    } else {
                        counters.missed.fetch_add(1, Ordering::Relaxed);
                        counters.encoder_missed.fetch_add(1, Ordering::Relaxed);
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if !run.load(Ordering::Acquire) {
                let time = stopping_at.get_or_insert_with(Instant::now);
                if time.elapsed().as_millis() > 250 {
                    break;
                }
            }
        }
        if counters.frames.load(Ordering::Relaxed) == 0 {
            return Err("No video frames were captured. The destination was not changed.".into());
        }
        let end = stopped.load(Ordering::Acquire);
        encoder.finish(if end > 0 {
            end as f64 / 1_000_000.0
        } else {
            started.elapsed().as_secs_f64()
        })?;
        finalized = true;
        let path = destination::publish(&temporary, &path).map_err(|e| {
            format!(
                "Could not move finished movie. {e}. Recover it at {}",
                temporary.display()
            )
        })?;
        let audio = if counters.audio_frames.load(Ordering::Relaxed) == 0 {
            "Video only · No audio received".to_owned()
        } else {
            format!(
                "{} dropped audio samples",
                counters.audio_dropped.load(Ordering::Relaxed)
            )
        };
        let count = counters.frames.load(Ordering::Relaxed);
        let missed = counters.missed.load(Ordering::Relaxed);
        let elapsed = if end > 0 {
            end as f64 / 1_000_000.
        } else {
            started.elapsed().as_secs_f64()
        };
        let average = (count as f64 / elapsed.max(0.001)).min(fps as f64);
        let file_size = path
            .metadata()
            .map(|m| format!("{:.1} MB · ", m.len() as f64 / 1e6))
            .unwrap_or_default();
        Ok(Saved {
            path,
            summary: format!(
                "{}{file_size}{count} frames · {average:.1} FPS · {missed} missed · {audio}",
                ended_reason.map_or(String::new(), |reason| format!("{reason}. ")),
            ),
        })
    })();
    if result.is_err() && !finalized {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}
#[cfg(target_os = "macos")]
fn retry_encoder(mut append: impl FnMut() -> Result<bool, String>) -> Result<bool, String> {
    let start = Instant::now();
    loop {
        if append()? {
            return Ok(true);
        }
        if start.elapsed().as_millis() >= 50 {
            return Ok(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires native macOS video/audio encoder"]
    fn capture_without_audio_and_source_rate_changes_preserve_movies() {
        for change_rate in [false, true] {
            let path = std::env::temp_dir().join(format!(
                "symphos-capture-lifecycle-{}-{change_rate}.mov",
                std::process::id()
            ));
            let worker_path = path.clone();
            let (send, video) = mpsc::sync_channel(3);
            let (audio_send, audio_rx) = mpsc::sync_channel(128);
            let (ready_send, ready) = mpsc::channel();
            let running = Arc::new(AtomicBool::new(true));
            let run = running.clone();
            let counters = Arc::new(Stats::default());
            let stats = counters.clone();
            let stopped = Arc::new(AtomicU64::new(0));
            let end = stopped.clone();
            let worker = std::thread::spawn(move || {
                encode_performance(
                    worker_path,
                    [64, 64],
                    60,
                    48000,
                    Encoding::default(),
                    Instant::now(),
                    run,
                    end,
                    stats,
                    video,
                    audio_rx,
                    Some(ready_send),
                )
            });
            ready
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            for i in 0..30 {
                let time = i as f64 / 60.0;
                send.send(Video {
                    pixels: render::Pixels::Packed(vec![128; 64 * 64 * 4]),
                    time,
                })
                .unwrap();
                if change_rate {
                    audio_send
                        .send(audio::Chunk {
                            samples: vec![[0.01, -0.01]; 800],
                            time,
                            rate: 48000,
                        })
                        .unwrap();
                }
            }
            if change_rate {
                audio_send
                    .send(audio::Chunk {
                        samples: vec![[0.0; 2]; 735],
                        time: 0.5,
                        rate: 44100,
                    })
                    .unwrap();
            } else {
                stopped.store(500_000, Ordering::Release);
                running.store(false, Ordering::Release);
            }
            let notice = worker.join().unwrap().unwrap().summary;
            assert!(path.metadata().unwrap().len() > 1000);
            assert_eq!(counters.frames.load(Ordering::Relaxed), 30);
            assert_eq!(notice.contains("sample rate changed"), change_rate);
            assert_eq!(notice.contains("Video only"), !change_rate);
            assert!(!running.load(Ordering::Acquire));
        }
        // Invalid output must never replace an existing destination.
        let path = std::env::temp_dir().join(format!(
            "symphos-recording-preserve-{}.mov",
            std::process::id()
        ));
        std::fs::write(&path, b"existing movie").unwrap();
        let (_v, video) = mpsc::sync_channel(3);
        let (_a, audio) = mpsc::sync_channel(3);
        assert!(
            encode_performance(
                path.clone(),
                [1, 1],
                60,
                48000,
                Encoding::default(),
                Instant::now(),
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicU64::new(0)),
                Arc::new(Stats::default()),
                video,
                audio,
                None
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"existing movie");
    }
}

#[cfg(test)]
#[test]
fn recording_frame_metrics_measure_the_last_second() {
    let started = Instant::now();
    let mut metrics = CaptureRate {
        started,
        sampled: started,
        frames: 0,
        fps: 0.,
    };
    metrics.sample(started + std::time::Duration::from_millis(500), 60);
    assert_eq!(metrics.fps, 120.);
    metrics.sample(started + std::time::Duration::from_secs(1), 110);
    assert_eq!(metrics.fps, 110.);
    metrics.sample(started + std::time::Duration::from_millis(1500), 140);
    assert_eq!(metrics.fps, 110.);
    metrics.sample(started + std::time::Duration::from_secs(2), 165);
    assert_eq!(metrics.fps, 55.);
    metrics.sample(started + std::time::Duration::from_secs(3), 165);
    assert_eq!(metrics.fps, 0.);
}

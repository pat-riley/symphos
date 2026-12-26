//! Live scene recording. Pixels are rendered at output resolution;
//! raw audio is captured before analysis gain/smoothing. Bounded queues never
//! stall the audio callback or wait for the encoder on the UI thread.
pub mod audio;
mod composite;
#[cfg(target_os = "macos")]
pub(crate) mod native;
pub(crate) mod render;
use eframe::egui_wgpu;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::Instant,
};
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
}
impl Quality {
    const ALL: [Self; 3] = [Self::Compact, Self::High, Self::Maximum];
    fn label(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::High => "High",
            Self::Maximum => "Maximum",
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

struct Session {
    ready: Receiver<()>,
    armed: bool,
    audio_send: SyncSender<audio::Chunk>,
    started: Instant,
    running: Arc<AtomicBool>,
    send: SyncSender<Video>,
    result: Receiver<Result<String, String>>,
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
    preset: usize,
    native_effects: bool,
    encoding: Encoding,
    capture_rate: Option<CaptureRate>,
    #[cfg(all(feature = "development", target_os = "macos"))]
    last_capture: Option<serde_json::Value>,
    #[cfg(target_os = "macos")]
    destination: Option<PathBuf>,
}
impl Default for Recorder {
    fn default() -> Self {
        Self {
            open: false,
            size: [1920, 1080],
            fps: 120,
            state: None,
            session: None,
            notice: None,
            preset: 0,
            native_effects: false,
            encoding: Encoding::default(),
            capture_rate: None,
            #[cfg(all(feature = "development", target_os = "macos"))]
            last_capture: None,
            #[cfg(target_os = "macos")]
            destination: None,
        }
    }
}
impl Recorder {
    pub fn new(state: Option<egui_wgpu::RenderState>) -> Self {
        let mut recorder = Self::default();
        recorder.state = state;
        recorder
    }
    /// A live recording and an output window share the same rendered frame.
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
    pub(crate) fn transition_pane(&mut self, id: &str, seconds: f32) {
        if let Some(s) = self.session.as_mut().filter(|s| s.armed && !s.stopping) {
            s.output.transition_pane(id, seconds);
        }
    }
    pub fn transition(&mut self, seconds: f32) {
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
        let stats = Arc::new(Stats::default());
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
        self.destination = Some(destination);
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
        self.session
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
        if let Some(result) = completed {
            #[cfg(all(feature = "development", target_os = "macos"))]
            {
                self.last_capture = Some(self.capture_status());
            }
            // A worker failure must also disarm the audio tap and capture clock.
            // Otherwise a disconnected result channel leaves a permanent
            // "Preparing recorder" or "Recording" state.
            self.stop();
            audio::install(None);
            self.session = None;
            if result.is_err() {
                #[cfg(target_os = "macos")]
                {
                    self.destination = None;
                }
                self.open = true;
            }
            self.notice = Some(result.unwrap_or_else(|e| format!("Recording failed: {e}")));
        }
    }
    pub fn busy(&self) -> bool {
        self.session.is_some()
    }

    pub fn valid_canvas(&self) -> bool {
        self.size
            .iter()
            .all(|n| (64..=4096).contains(n) && n % 2 == 0)
            && self.size[0] * self.size[1] <= 4096 * 2160
    }

    pub fn transport(&mut self, ui: &mut egui::Ui, available: bool, rate: u32) {
        let valid = self.valid_canvas();
        let (label, enabled) = match &self.session {
            Some(s) if s.stopping => ("Saving…", false),
            Some(s) if s.armed => ("Stop & save", true),
            Some(_) => ("Cancel", true),
            None => ("Record…", available && valid && cfg!(target_os = "macos")),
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
    pub fn toggle_capture(&mut self, rate: u32) {
        if self.busy() {
            self.stop();
            return;
        }
        #[cfg(target_os = "macos")]
        if let Some(path) = native::choose()
            && let Err(e) = self.start(path, rate)
        {
            self.destination = None;
            self.notice = Some(e);
            self.open = true;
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
        self.preset = 6;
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

    pub fn controls(&mut self, ui: &mut egui::Ui, available: bool) {
        if let Some(notice) = &self.notice {
            let dismiss = ui
                .horizontal_wrapped(|ui| {
                    #[cfg(target_os = "macos")]
                    if let Some(path) = &self.destination
                        && ui.small_button("Show in Finder").clicked()
                    {
                        let _ = std::process::Command::new("/usr/bin/open")
                            .arg("-R")
                            .arg(path)
                            .status();
                    }
                    if ui.small_button("Dismiss").clicked() {
                        return true;
                    }
                    ui.label(notice);
                    false
                })
                .inner;
            if dismiss {
                self.notice = None;
            }
        }
        let width = (ui.available_width() - 98.).clamp(92., 220.);
        if let Some(session) = &self.session {
            ui.strong(if session.stopping {
                "Finishing recording…"
            } else if !session.armed {
                "Preparing recorder…"
            } else {
                "Recording performance"
            });
            let elapsed = if session.stopping {
                session.stop_time.load(Ordering::Relaxed) as f64 / 1_000_000.
            } else if session.armed {
                session.started.elapsed().as_secs_f64()
            } else {
                0.0
            };
            ui.label(format!(
                "{elapsed:.1} s · {} × {} · {} FPS target",
                self.size[0], self.size[1], self.fps
            ));
            ui.separator();
            egui::Grid::new("recording-counters")
                .num_columns(2)
                .show(ui, |ui| {
                    for (label, count) in [
                        (
                            "Captured frames",
                            session.stats.frames.load(Ordering::Relaxed),
                        ),
                        (
                            "Missed frames",
                            session.stats.missed.load(Ordering::Relaxed),
                        ),
                        (
                            "Dropped audio samples",
                            session.stats.audio_dropped.load(Ordering::Relaxed),
                        ),
                    ] {
                        ui.label(label);
                        ui.monospace(count.to_string());
                        ui.end_row();
                    }
                });
            if session.stats.missed.load(Ordering::Relaxed) > 0 {
                egui::CollapsingHeader::new("Frame delivery").show(ui, |ui| {
                    for (label, count) in [
                        ("Display cadence", &session.stats.cadence_missed),
                        ("GPU readback", &session.stats.gpu_busy),
                        ("Encoder queue", &session.stats.queue_dropped),
                        ("Encoder busy", &session.stats.encoder_missed),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(label);
                            ui.monospace(count.load(Ordering::Relaxed).to_string());
                        });
                    }
                });
            }
            if elapsed > 1. && session.stats.audio_frames.load(Ordering::Relaxed) == 0 {
                ui.weak("Video only · No audio received. Check Settings → Audio.");
            }
            if elapsed > 0.5 && !session.stopping {
                let fps = session.stats.frames.load(Ordering::Relaxed) as f64 / elapsed;
                ui.label(format!("{fps:.1} FPS captured"));
                if elapsed > 2. && fps < self.fps as f64 * 0.94 {
                    ui.weak("Try 720p or a lower frame rate on your next take.");
                }
            }
            ui.weak("Recording continues when Export is hidden.");
        } else {
            if !available {
                ui.weak("Add a visualizer to start recording.");
            }
            let presets = [
                ("Landscape · 1080p", [1920, 1080]),
                ("Portrait · phone", [1080, 1920]),
                ("Square", [1080, 1080]),
                ("Landscape · 4K", [3840, 2160]),
                ("Landscape · 720p", [1280, 720]),
                ("Portrait · 720p", [720, 1280]),
                ("Custom", self.size),
            ];
            egui::Grid::new("recording-options")
                .min_col_width(66.)
                .num_columns(2)
                .spacing([12.0, 5.0])
                .show(ui, |ui| {
                    ui.label("Output size");
                    crate::dropdown::ComboBox::from_id_salt("recording-size")
                        .width(width)
                        .selected_text(presets[self.preset].0)
                        .show_ui(ui, |ui| {
                            for (index, (label, size)) in presets.iter().enumerate() {
                                if ui
                                    .selectable_value(&mut self.preset, index, *label)
                                    .clicked()
                                {
                                    self.size = *size;
                                }
                            }
                        });
                    ui.end_row();
                    if self.preset == presets.len() - 1 {
                        ui.label("Dimensions");
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::DragValue::new(&mut self.size[0])
                                    .range(64..=4096)
                                    .prefix("W "),
                            );
                            ui.add(
                                egui::DragValue::new(&mut self.size[1])
                                    .range(64..=4096)
                                    .prefix("H "),
                            );
                        });
                        ui.end_row();
                    }
                    ui.label("Frame rate");
                    crate::dropdown::ComboBox::from_id_salt("recording-rate")
                        .width(width)
                        .selected_text(format!("{} FPS", self.fps))
                        .show_ui(ui, |ui| {
                            for fps in [30, 60, 120] {
                                ui.selectable_value(&mut self.fps, fps, format!("{fps} FPS"));
                            }
                        });
                    ui.end_row();
                    ui.label("Video codec");
                    crate::dropdown::ComboBox::from_id_salt("recording-codec")
                        .width(width)
                        .selected_text(self.encoding.codec.label())
                        .show_ui(ui, |ui| {
                            for codec in Codec::ALL {
                                ui.selectable_value(&mut self.encoding.codec, codec, codec.label());
                            }
                        });
                    ui.end_row();
                    ui.label("Quality");
                    crate::dropdown::ComboBox::from_id_salt("recording-quality")
                        .width(width)
                        .selected_text(self.encoding.quality.label())
                        .show_ui(ui, |ui| {
                            for quality in Quality::ALL {
                                ui.selectable_value(
                                    &mut self.encoding.quality,
                                    quality,
                                    quality.label(),
                                );
                            }
                        });
                    ui.end_row();
                });
            let estimated = self.encoding.video_bitrate(self.size, self.fps) + 256_000;
            ui.weak(format!(
                "MP4 · Stereo AAC · ~{} MB/min",
                estimated * 60 / 8_000_000
            ));
            if cfg!(target_os = "macos") {
                ui.checkbox(&mut self.native_effects,"Full-resolution shaders")
                    .on_hover_text("Render Spectrum Tunnel, Holographic Knot and Imagined Worlds at the full movie size. Off uses each sketch’s quality setting to favor smooth motion. This can lower captured FPS.");
            }
            if !cfg!(target_os = "macos") {
                ui.weak("Live encoding currently requires macOS.");
            }
        }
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
) -> Result<String, String> {
    // The native save panel confirms replacement. Keep the previous movie intact
    // until the entire replacement has been successfully finalized.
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
    let result = (|| {
        let mut encoder =
            native::Encoder::open_with_encoding(&temporary, size, fps, rate, encoding)?;
        if let Some(ready) = ready {
            let _ = ready.send(());
        }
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
                        retry_encoder(|| encoder.video_strided(bytes, stride, frame.time))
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
        std::fs::rename(&temporary, &path)
            .map_err(|e| format!("Could not finish saving movie: {e}"))?;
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
        Ok(format!(
            "{}Saved {} · {count} frames · {average:.1} FPS · {missed} missed · {audio}",
            ended_reason.map_or(String::new(), |reason| format!("{reason}. ")),
            path.display()
        ))
    })();
    if result.is_err() {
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
            let notice = worker.join().unwrap().unwrap();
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

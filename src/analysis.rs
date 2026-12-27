use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use arc_swap::ArcSwap;
use realfft::num_complex::Complex32;
use realfft::{RealFftPlanner, RealToComplex};
use rtrb::Consumer;

pub type StereoSample = [f32; 2];

pub const FFT_SIZES: [usize; 6] = [512, 1024, 2048, 4096, 8192, 16384];

// Full-rate waveform history is independent of FFT size. Half a second leaves
// trigger-search headroom before the longest (250 ms) visible window.
fn capture_capacity(sample_rate: u32) -> usize {
    (sample_rate.clamp(1, 384_000) as usize / 2).max(FFT_SIZES[FFT_SIZES.len() - 1])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WindowFunction {
    Hann,
    Hamming,
    BlackmanHarris,
    Rectangular,
}

impl WindowFunction {
    pub const ALL: [Self; 4] = [
        Self::Hann,
        Self::Hamming,
        Self::BlackmanHarris,
        Self::Rectangular,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Hann => "Hann",
            Self::Hamming => "Hamming",
            Self::BlackmanHarris => "Blackman-Harris",
            Self::Rectangular => "Rectangular",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ChannelMode {
    StereoMix,
    Left,
    Right,
}

impl ChannelMode {
    pub const ALL: [Self; 3] = [Self::StereoMix, Self::Left, Self::Right];

    pub const fn label(self) -> &'static str {
        match self {
            Self::StereoMix => "Stereo mix",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AnalysisSettings {
    pub fft_size: usize,
    pub window: WindowFunction,
    pub channel_mode: ChannelMode,
    pub smoothing: f32,
    pub gain_db: f32,
    pub min_frequency: f32,
    pub max_frequency: f32,
    pub decay_db_per_second: f32,
    pub analysis_fps: u32,
}

impl Default for AnalysisSettings {
    fn default() -> Self {
        Self {
            fft_size: 4096,
            window: WindowFunction::Hann,
            channel_mode: ChannelMode::StereoMix,
            smoothing: 0.72,
            gain_db: 0.0,
            min_frequency: 20.0,
            max_frequency: 20_000.0,
            decay_db_per_second: 36.0,
            analysis_fps: 60,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct FrequencyBin {
    pub frequency_hz: f32,
    pub magnitude: f32,
    pub dbfs: f32,
}

#[derive(Clone, Debug, Default)]
pub struct SpectrumBand {
    pub center_hz: f32,
    pub dbfs: f32,
}

#[derive(Clone, Debug)]
pub struct AnalysisFrame {
    pub analysis_settings: Arc<AnalysisSettings>,
    pub signals: Option<Arc<crate::signals::Snapshot>>,
    pub features: Option<Arc<crate::modulation::AudioFeatures>>,
    pub capture_epoch: u64,
    pub sequence: u64,
    /// End of the PCM window in capture samples, independent of UI/FFT cadence.
    pub sample_end: u64,
    pub silent_frames: u64,
    pub sample_rate: u32,
    pub channels: u32,
    pub fft_size: usize,
    pub latency_ms: f32,
    // Published buffers are immutable; pane snapshots share them without copying PCM.
    pub waveform_left: Arc<[f32]>,
    pub waveform_right: Arc<[f32]>,
    pub bins: Arc<[FrequencyBin]>,
    pub log_bands: Arc<[SpectrumBand]>,
    pub peak: [f32; 2],
    pub rms: [f32; 2],
    pub mix_peak: f32,
    pub mix_rms: f32,
    pub dominant_frequency_hz: f32,
    pub dominant_note: String,
    pub spectral_centroid_hz: f32,
    pub spectral_rolloff_hz: f32,
    pub spectral_flatness: f32,
    pub zero_crossing_rate: f32,
    pub crest_factor_db: f32,
    pub bpm: f32,
    pub bpm_confidence: f32,
    pub dropped_samples: u64,
}

impl AnalysisFrame {
    /// Detect continuous digital zero on both channels, independent of gain,
    /// downmix cancellation, FFT cadence and the editor's frame rate.
    pub fn silent_input(&self) -> bool {
        self.sample_rate > 0 && self.silent_frames >= 3 * u64::from(self.sample_rate)
    }
}

impl Default for AnalysisFrame {
    fn default() -> Self {
        Self {
            analysis_settings: Arc::new(AnalysisSettings::default()),
            signals: None,
            features: None,
            capture_epoch: 0,
            sequence: 0,
            sample_end: 0,
            silent_frames: 0,
            sample_rate: 48_000,
            channels: 2,
            fft_size: 4096,
            latency_ms: 0.0,
            waveform_left: vec![0.0; 512].into(),
            waveform_right: vec![0.0; 512].into(),
            bins: Arc::from([]),
            log_bands: Arc::from([]),
            peak: [0.0; 2],
            rms: [0.0; 2],
            mix_peak: 0.0,
            mix_rms: 0.0,
            dominant_frequency_hz: 0.0,
            dominant_note: "—".into(),
            spectral_centroid_hz: 0.0,
            spectral_rolloff_hz: 0.0,
            spectral_flatness: 0.0,
            zero_crossing_rate: 0.0,
            crest_factor_db: 0.0,
            bpm: 0.0,
            bpm_confidence: 0.0,
            dropped_samples: 0,
        }
    }
}

pub struct AnalysisRuntime {
    pub snapshot: Arc<ArcSwap<AnalysisFrame>>,
    pub settings: Arc<Mutex<AnalysisSettings>>,
    pub capture_history: Arc<Mutex<crate::capture_history::CaptureHistory>>,
    capture_epoch: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl AnalysisRuntime {
    pub fn start(
        consumer: Consumer<StereoSample>,
        sample_rate: Arc<std::sync::atomic::AtomicU32>,
        channels: Arc<std::sync::atomic::AtomicU32>,
        dropped_samples: Arc<std::sync::atomic::AtomicU64>,
    ) -> Self {
        Self::start_with_settings(
            consumer,
            sample_rate,
            channels,
            dropped_samples,
            Arc::new(Mutex::new(AnalysisSettings::default())),
        )
    }

    // New capture sessions can share controls without reusing old-rate samples.
    pub fn start_with_settings(
        consumer: Consumer<StereoSample>,
        sample_rate: Arc<std::sync::atomic::AtomicU32>,
        channels: Arc<std::sync::atomic::AtomicU32>,
        dropped_samples: Arc<std::sync::atomic::AtomicU64>,
        settings: Arc<Mutex<AnalysisSettings>>,
    ) -> Self {
        Self::start_capture(
            consumer,
            sample_rate,
            channels,
            dropped_samples,
            settings,
            true,
            0,
        )
    }

    /// Interface feeds have independent FFT/history but only the main capture
    /// contributes to the movie audio track.
    #[cfg(target_os = "macos")]
    pub(crate) fn start_interface(
        consumer: Consumer<StereoSample>,
        rate: u32,
        dropped_samples: Arc<AtomicU64>,
        settings: Arc<Mutex<AnalysisSettings>>,
    ) -> Self {
        static NEXT_INTERFACE: AtomicU64 = AtomicU64::new(1);
        Self::start_capture(
            consumer,
            Arc::new(std::sync::atomic::AtomicU32::new(rate)),
            Arc::new(std::sync::atomic::AtomicU32::new(2)),
            dropped_samples,
            settings,
            false,
            NEXT_INTERFACE.fetch_add(1, Ordering::Relaxed) << 32,
        )
    }

    fn start_capture(
        consumer: Consumer<StereoSample>,
        sample_rate: Arc<std::sync::atomic::AtomicU32>,
        channels: Arc<std::sync::atomic::AtomicU32>,
        dropped_samples: Arc<std::sync::atomic::AtomicU64>,
        settings: Arc<Mutex<AnalysisSettings>>,
        record_audio: bool,
        initial_epoch: u64,
    ) -> Self {
        let snapshot = Arc::new(ArcSwap::from_pointee(AnalysisFrame::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let capture_history =
            Arc::new(Mutex::new(crate::capture_history::CaptureHistory::default()));
        let capture_epoch = Arc::new(AtomicU64::new(initial_epoch));
        let worker = {
            let snapshot = snapshot.clone();
            let settings = settings.clone();
            let stop = stop.clone();
            let capture_history = capture_history.clone();
            let capture_epoch = capture_epoch.clone();
            thread::Builder::new()
                .name("symphos-analysis".into())
                .spawn(move || {
                    run_analysis(
                        consumer,
                        snapshot,
                        settings,
                        sample_rate,
                        channels,
                        dropped_samples,
                        stop,
                        capture_history,
                        capture_epoch,
                        record_audio,
                    );
                })
                .expect("failed to start analysis thread")
        };

        Self {
            snapshot,
            settings,
            stop,
            capture_history,
            capture_epoch,
            worker: Some(worker),
        }
    }

    pub fn clear_history(&self) {
        let epoch = self.capture_epoch.fetch_add(1, Ordering::AcqRel) + 1;
        self.capture_history
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .reset(epoch);
    }

    pub fn is_current(&self, frame: &AnalysisFrame) -> bool {
        frame.capture_epoch == self.capture_epoch.load(Ordering::Acquire)
    }
}

impl Drop for AnalysisRuntime {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub(crate) struct Analyzer {
    size: usize,
    fft: Arc<dyn RealToComplex<f32>>,
    input: Vec<f32>,
    output: Vec<Complex32>,
    window: Vec<f32>,
    smoothed_db: Vec<f32>,
    previous_magnitudes: Vec<f32>,
    flux_history: VecDeque<f32>,
    tempo_rate: u32,
    tempo_countdown: u32,
    cached_tempo: (f32, f32),
    last_window: WindowFunction,
}

impl Analyzer {
    pub(crate) fn new(size: usize, window: WindowFunction) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(size);
        let input = fft.make_input_vec();
        let output = fft.make_output_vec();
        let bins = size / 2 + 1;
        Self {
            size,
            fft,
            input,
            output,
            window: build_window(size, window),
            smoothed_db: vec![-120.0; bins],
            previous_magnitudes: vec![0.0; bins],
            flux_history: VecDeque::with_capacity(1024),
            tempo_rate: 0,
            tempo_countdown: 0,
            cached_tempo: (0.0, 0.0),
            last_window: window,
        }
    }

    fn ensure_window(&mut self, window: WindowFunction) {
        if window != self.last_window {
            self.window = build_window(self.size, window);
            self.last_window = window;
        }
    }

    #[allow(clippy::too_many_arguments)] // The capture metadata is kept explicit at this hot boundary.
    pub(crate) fn analyze(
        &mut self,
        ring: &[StereoSample],
        write_cursor: usize,
        sample_rate: u32,
        channels: u32,
        settings: &AnalysisSettings,
        sequence: u64,
        dropped_samples: u64,
    ) -> AnalysisFrame {
        self.ensure_window(settings.window);
        let mut peak = [0.0_f32; 2];
        let mut squares = [0.0_f64; 2];
        let mut mix_peak = 0.0_f32;
        let mut mix_squares = 0.0_f64;
        let short_count = ((sample_rate as usize * 20 / 1000).max(1)).min(self.size);
        let mut short_stereo_squares = 0.0_f64;
        let mut zero_crossings = 0_u32;
        let mut previous = 0.0_f32;
        // Named inputs must retain a complete FFT window even at low sample rates.
        let waveform_count = (sample_rate as usize / 2).max(self.size).min(ring.len());
        let mut waveform_left = Vec::with_capacity(waveform_count);
        let mut waveform_right = Vec::with_capacity(waveform_count);
        for i in 0..waveform_count {
            let sample = ring[(write_cursor + ring.len() - waveform_count + i) % ring.len()];
            waveform_left.push(sample[0]);
            waveform_right.push(sample[1]);
        }

        let mean = (0..self.size)
            .map(|i| {
                let sample = ring[(write_cursor + ring.len() - self.size + i) % ring.len()];
                selected_sample(sample, settings.channel_mode)
            })
            .sum::<f32>()
            / self.size as f32;

        for i in 0..self.size {
            let sample = ring[(write_cursor + ring.len() - self.size + i) % ring.len()];
            peak[0] = peak[0].max(sample[0].abs());
            peak[1] = peak[1].max(sample[1].abs());
            squares[0] += f64::from(sample[0] * sample[0]);
            squares[1] += f64::from(sample[1] * sample[1]);
            if i >= self.size - short_count {
                short_stereo_squares += f64::from(sample[0] * sample[0] + sample[1] * sample[1]);
            }
            let mix = (sample[0] + sample[1]) * 0.5;
            mix_peak = mix_peak.max(mix.abs());
            mix_squares += f64::from(mix) * f64::from(mix);

            let mono = selected_sample(sample, settings.channel_mode) - mean;
            if i > 0 && mono.signum() != previous.signum() {
                zero_crossings += 1;
            }
            previous = mono;
            self.input[i] = mono * self.window[i];
        }

        if self.fft.process(&mut self.input, &mut self.output).is_err() {
            return AnalysisFrame::default();
        }

        let window_sum = self.window.iter().sum::<f32>().max(f32::EPSILON);
        let bin_width = sample_rate as f32 / self.size as f32;
        let attack = 1.0 - settings.smoothing.clamp(0.0, 0.98);
        let release =
            (settings.decay_db_per_second / settings.analysis_fps.max(1) as f32).max(0.05);
        let mut bins = Vec::with_capacity(self.output.len());
        let mut magnitudes = Vec::with_capacity(self.output.len());
        let mut weighted_frequency = 0.0_f32;
        let mut magnitude_sum = 0.0_f32;
        let mut log_sum = 0.0_f32;
        let mut dominant = (0.0_f32, 0.0_f32);

        for (index, value) in self.output.iter().enumerate() {
            let frequency = index as f32 * bin_width;
            let edge_scale = if index == 0 || index + 1 == self.output.len() {
                1.0
            } else {
                2.0
            };
            let magnitude = value.norm() * edge_scale / window_sum;
            let raw_db = 20.0 * magnitude.max(1.0e-7).log10() + settings.gain_db;
            let smoothed = if raw_db >= self.smoothed_db[index] {
                self.smoothed_db[index] + (raw_db - self.smoothed_db[index]) * attack
            } else {
                (self.smoothed_db[index] - release).max(raw_db)
            };
            self.smoothed_db[index] = smoothed.clamp(-120.0, 12.0);
            magnitudes.push(magnitude);
            bins.push(FrequencyBin {
                frequency_hz: frequency,
                magnitude,
                dbfs: self.smoothed_db[index],
            });

            if frequency >= settings.min_frequency && frequency <= settings.max_frequency {
                weighted_frequency += frequency * magnitude;
                magnitude_sum += magnitude;
                log_sum += magnitude.max(1.0e-12).ln();
                if magnitude > dominant.1 {
                    dominant = (frequency, magnitude);
                }
            }
        }

        let spectral_centroid_hz = weighted_frequency / magnitude_sum.max(1.0e-12);
        let spectral_flatness = {
            let active_bins =
                ((settings.max_frequency - settings.min_frequency) / bin_width).max(1.0);
            (log_sum / active_bins).exp() / (magnitude_sum / active_bins).max(1.0e-12)
        }
        .clamp(0.0, 1.0);
        let spectral_rolloff_hz = rolloff_frequency(
            &magnitudes,
            bin_width,
            settings.min_frequency,
            settings.max_frequency,
        );
        let log_bands = make_log_bands(&bins, settings.min_frequency, settings.max_frequency, 96);

        let flux = magnitudes
            .iter()
            .zip(&self.previous_magnitudes)
            .map(|(now, before)| (now - before).max(0.0))
            .sum::<f32>()
            / magnitude_sum.max(1.0e-12);
        self.previous_magnitudes.copy_from_slice(&magnitudes);
        if self.tempo_rate != settings.analysis_fps {
            self.tempo_rate = settings.analysis_fps;
            self.flux_history.clear();
            self.cached_tempo = (0.0, 0.0);
            self.tempo_countdown = 0;
        }
        self.flux_history.push_back(flux);
        let max_flux_samples = (settings.analysis_fps * 10) as usize;
        while self.flux_history.len() > max_flux_samples {
            self.flux_history.pop_front();
        }
        // Keep every onset sample, but run the diagnostic autocorrelation only
        // twice a second rather than once per analysis frame.
        if self.tempo_countdown == 0 {
            self.cached_tempo = estimate_bpm(&self.flux_history, settings.analysis_fps);
            self.tempo_countdown = (settings.analysis_fps / 2).max(1);
        }
        self.tempo_countdown -= 1;
        let (bpm, bpm_confidence) = self.cached_tempo;

        let rms = [
            (squares[0] / self.size as f64).sqrt() as f32,
            (squares[1] / self.size as f64).sqrt() as f32,
        ];
        let mono_peak = peak[0].max(peak[1]);
        let mono_rms = ((rms[0] * rms[0] + rms[1] * rms[1]) * 0.5).sqrt();

        let mix_rms = (mix_squares / self.size as f64).sqrt() as f32;
        let short_rms = (short_stereo_squares / (2 * short_count) as f64).sqrt() as f32;
        let features = Some(Arc::new(
            crate::modulation::AudioFeatures::new(&bins, mix_rms, rms).with_short_rms(short_rms),
        ));
        AnalysisFrame {
            analysis_settings: Arc::new(settings.clone()),
            signals: None,
            features,
            capture_epoch: 0,
            sequence,
            sample_end: 0,
            silent_frames: 0,
            sample_rate,
            channels,
            fft_size: self.size,
            latency_ms: self.size as f32 * 1000.0 / sample_rate.max(1) as f32,
            waveform_left: waveform_left.into(),
            waveform_right: waveform_right.into(),
            bins: bins.into(),
            log_bands: log_bands.into(),
            peak,
            rms,
            mix_peak,
            mix_rms,
            dominant_frequency_hz: dominant.0,
            dominant_note: frequency_to_note(dominant.0),
            spectral_centroid_hz,
            spectral_rolloff_hz,
            spectral_flatness,
            zero_crossing_rate: zero_crossings as f32 / self.size.saturating_sub(1).max(1) as f32,
            crest_factor_db: 20.0 * (mono_peak / mono_rms.max(1.0e-7)).max(1.0).log10(),
            bpm,
            bpm_confidence,
            dropped_samples,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_analysis(
    mut consumer: Consumer<StereoSample>,
    snapshot: Arc<ArcSwap<AnalysisFrame>>,
    settings: Arc<Mutex<AnalysisSettings>>,
    sample_rate: Arc<std::sync::atomic::AtomicU32>,
    channels: Arc<std::sync::atomic::AtomicU32>,
    dropped_samples: Arc<std::sync::atomic::AtomicU64>,
    stop: Arc<AtomicBool>,
    capture_history: Arc<Mutex<crate::capture_history::CaptureHistory>>,
    requested_epoch: Arc<AtomicU64>,
    record_audio: bool,
) {
    let mut capture_rate = sample_rate.load(Ordering::Relaxed).max(1);
    let mut ring = vec![[0.0; 2]; capture_capacity(capture_rate)];
    let mut write_cursor = 0_usize;
    let mut available = 0_usize;
    let mut since_analysis = 0_usize;
    let mut sequence = 0_u64;
    let mut sample_end = 0_u64;
    let mut silent_frames = 0_u64;
    let mut analyzer = Analyzer::new(4096, WindowFunction::Hann);
    let mut capture_epoch = requested_epoch.load(Ordering::Acquire);

    while !stop.load(Ordering::Acquire) {
        let epoch = requested_epoch.load(Ordering::Acquire);
        if epoch != capture_epoch {
            capture_epoch = epoch;
            ring.fill([0.0; 2]);
            write_cursor = 0;
            available = 0;
            since_analysis = 0;
            silent_frames = 0;
            sample_end = 0;
            analyzer = Analyzer::new(analyzer.size, analyzer.last_window);
            // Discard samples queued before the requested source/analysis reset.
            while consumer.pop().is_ok() {}
        }
        let rate = sample_rate.load(Ordering::Relaxed).max(1);
        if rate != capture_rate {
            capture_rate = rate;
            ring = vec![[0.0; 2]; capture_capacity(rate)];
            write_cursor = 0;
            available = 0;
            since_analysis = 0;
            silent_frames = 0;
            sample_end = 0;
            analyzer = Analyzer::new(analyzer.size, analyzer.last_window);
        }
        let mut received = 0_usize;
        let recording = record_audio
            .then(crate::recording::audio::current)
            .flatten();
        let mut recorded = Vec::new();
        while let Ok(sample) = consumer.pop() {
            if recording.is_some() {
                recorded.push(sample);
            }
            silent_frames = if sample == [0.; 2] {
                silent_frames.saturating_add(1)
            } else {
                0
            };
            ring[write_cursor] = sample;
            write_cursor = (write_cursor + 1) % ring.len();
            available = (available + 1).min(ring.len());
            since_analysis += 1;
            received += 1;
        }

        sample_end += received as u64;
        if let Some(tap) = recording {
            tap.submit(recorded, rate);
        }

        let current = settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if analyzer.size != current.fft_size {
            analyzer = Analyzer::new(current.fft_size, current.window);
            since_analysis = current.fft_size;
        }
        let hop = analysis_hop(rate, current.analysis_fps);

        if available >= current.fft_size && since_analysis >= hop {
            since_analysis %= hop;
            sequence += 1;
            let mut frame = analyzer.analyze(
                &ring,
                write_cursor,
                rate,
                channels.load(Ordering::Relaxed),
                &current,
                sequence,
                dropped_samples.load(Ordering::Relaxed),
            );
            frame.capture_epoch = capture_epoch;
            frame.sample_end = sample_end;
            frame.silent_frames = silent_frames;
            if requested_epoch.load(Ordering::Acquire) != capture_epoch {
                continue;
            }
            capture_history
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(&frame, std::time::Instant::now());
            snapshot.store(Arc::new(frame));
        }

        if received == 0 {
            thread::sleep(Duration::from_millis(1));
        }
    }
}

fn selected_sample(sample: StereoSample, mode: ChannelMode) -> f32 {
    match mode {
        ChannelMode::StereoMix => (sample[0] + sample[1]) * 0.5,
        ChannelMode::Left => sample[0],
        ChannelMode::Right => sample[1],
    }
}

fn analysis_hop(sample_rate: u32, target_fps: u32) -> usize {
    // A small FFT must not force extra transforms above the requested rate.
    // The capture ring still receives every sample, even when hop > FFT size.
    (sample_rate / target_fps.max(1)).max(1) as usize
}

fn build_window(size: usize, kind: WindowFunction) -> Vec<f32> {
    let denominator = size.saturating_sub(1).max(1) as f32;
    (0..size)
        .map(|i| {
            let phase = 2.0 * PI * i as f32 / denominator;
            match kind {
                WindowFunction::Hann => 0.5 - 0.5 * phase.cos(),
                WindowFunction::Hamming => 0.54 - 0.46 * phase.cos(),
                WindowFunction::BlackmanHarris => {
                    0.35875 - 0.48829 * phase.cos() + 0.14128 * (2.0 * phase).cos()
                        - 0.01168 * (3.0 * phase).cos()
                }
                WindowFunction::Rectangular => 1.0,
            }
        })
        .collect()
}

fn make_log_bands(
    bins: &[FrequencyBin],
    min_frequency: f32,
    max_frequency: f32,
    count: usize,
) -> Vec<SpectrumBand> {
    if bins.len() < 2 || min_frequency >= max_frequency || count == 0 {
        return Vec::new();
    }
    let ratio = (max_frequency / min_frequency.max(1.0)).powf(1.0 / count as f32);
    let mut cursor = 0;
    (0..count)
        .map(|band| {
            let low = min_frequency * ratio.powf(band as f32);
            let high = min_frequency * ratio.powf((band + 1) as f32);
            let mut db = -120.0_f32;
            // FFT bins are ordered by frequency. Visit each bin once instead
            // of scanning the whole spectrum for every summary band.
            while cursor < bins.len() && bins[cursor].frequency_hz < low {
                cursor += 1;
            }
            while cursor < bins.len() && bins[cursor].frequency_hz < high {
                db = db.max(bins[cursor].dbfs);
                cursor += 1;
            }
            SpectrumBand {
                center_hz: (low * high).sqrt(),
                dbfs: db,
            }
        })
        .collect()
}

fn rolloff_frequency(magnitudes: &[f32], bin_width: f32, min: f32, max: f32) -> f32 {
    let start = (min / bin_width).floor().max(0.0) as usize;
    let end = ((max / bin_width).ceil() as usize).min(magnitudes.len());
    let total = magnitudes[start.min(end)..end].iter().sum::<f32>();
    let target = total * 0.85;
    let mut sum = 0.0;
    for (index, magnitude) in magnitudes.iter().enumerate().take(end).skip(start) {
        sum += magnitude;
        if sum >= target {
            return index as f32 * bin_width;
        }
    }
    0.0
}

fn frequency_to_note(frequency: f32) -> String {
    if !frequency.is_finite() || frequency < 16.0 {
        return "—".into();
    }
    const NOTES: [&str; 12] = [
        "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
    ];
    let midi = (69.0 + 12.0 * (frequency / 440.0).log2()).round() as i32;
    let note = NOTES[midi.rem_euclid(12) as usize];
    let octave = midi.div_euclid(12) - 1;
    format!("{note}{octave}")
}

fn estimate_bpm(flux: &VecDeque<f32>, fps: u32) -> (f32, f32) {
    if flux.len() < (fps * 4) as usize || fps == 0 {
        return (0.0, 0.0);
    }
    let mean = flux.iter().sum::<f32>() / flux.len() as f32;
    let centered: Vec<f32> = flux.iter().map(|v| (v - mean).max(0.0)).collect();
    let mut best = (0_usize, 0.0_f32);
    let mut score_sum = 0.0_f32;
    let min_lag = ((60.0 / 200.0) * fps as f32).round() as usize;
    let max_lag = fps as usize;
    for lag in min_lag.max(1)..=max_lag.min(centered.len() / 2) {
        let score = centered[lag..]
            .iter()
            .zip(&centered[..centered.len() - lag])
            .map(|(a, b)| a * b)
            .sum::<f32>();
        score_sum += score;
        if score > best.1 {
            best = (lag, score);
        }
    }
    if best.0 == 0 || best.1 <= f32::EPSILON {
        return (0.0, 0.0);
    }
    let bpm = 60.0 * fps as f32 / best.0 as f32;
    let candidate_count = max_lag.saturating_sub(min_lag).max(1) as f32;
    let confidence = (best.1 / (score_sum / candidate_count).max(1.0e-12) / 6.0).clamp(0.0, 1.0);
    (bpm, confidence)
}

/// Deterministic PCM through the production FFT, with no device or audio output.
#[cfg(test)]
pub(crate) fn test_audio_frame(tones: &[(f32, f32)]) -> AnalysisFrame {
    let sample_rate = 48_000;
    let size = 8192;
    let ring: Vec<StereoSample> = (0..size)
        .map(|i| {
            let value = tones
                .iter()
                .map(|&(hz, amplitude)| {
                    amplitude * (2.0 * PI * hz * i as f32 / sample_rate as f32).sin()
                })
                .sum();
            [value, value]
        })
        .collect();
    let settings = AnalysisSettings {
        fft_size: size,
        ..Default::default()
    };
    Analyzer::new(size, settings.window).analyze(&ring, 0, sample_rate, 2, &settings, 1, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_clones_share_buffers_and_later_analysis_preserves_old_samples() {
        let settings = AnalysisSettings::default();
        let mut analyzer = Analyzer::new(settings.fft_size, settings.window);
        let ring = vec![[0.25, -0.5]; 24_000];
        let frame = analyzer.analyze(&ring, 0, 48_000, 2, &settings, 1, 0);
        let copy = frame.clone();
        assert!(Arc::ptr_eq(&frame.waveform_left, &copy.waveform_left));
        assert!(Arc::ptr_eq(&frame.waveform_right, &copy.waveform_right));
        assert!(Arc::ptr_eq(&frame.bins, &copy.bins));
        assert!(Arc::ptr_eq(&frame.log_bands, &copy.log_bands));
        let next = analyzer.analyze(&vec![[0.0; 2]; 24_000], 0, 48_000, 2, &settings, 2, 0);
        assert!(copy.waveform_left.iter().all(|value| *value == 0.25));
        assert!(copy.waveform_right.iter().all(|value| *value == -0.5));
        assert!(next.waveform_left.iter().all(|value| *value == 0.0));
        assert!(!Arc::ptr_eq(&frame.bins, &next.bins));
    }

    #[test]
    #[ignore = "manual analysis snapshot clone benchmark"]
    fn benchmark_analysis_snapshot_clones() {
        for rate in [48_000, 192_000] {
            let mut frame = test_audio_frame(&[(440.0, 0.2)]);
            frame.sample_rate = rate;
            frame.waveform_left = (0..rate / 2).map(|i| (i as f32 * 0.01).sin()).collect();
            frame.waveform_right = frame.waveform_left.clone();
            let start = std::time::Instant::now();
            for _ in 0..20_000 {
                std::hint::black_box(frame.clone());
            }
            eprintln!(
                "Snapshot at {rate} Hz: {:.3} microseconds/clone",
                start.elapsed().as_secs_f64() * 1e6 / 20_000.0
            );
            let settings = AnalysisSettings {
                fft_size: 8192,
                ..Default::default()
            };
            let ring: Vec<_> = frame
                .waveform_left
                .iter()
                .zip(frame.waveform_right.iter())
                .map(|(left, right)| [*left, *right])
                .collect();
            let mut analyzer = Analyzer::new(settings.fft_size, settings.window);
            let start = std::time::Instant::now();
            for sequence in 1..=1000 {
                std::hint::black_box(analyzer.analyze(&ring, 0, rate, 2, &settings, sequence, 0));
            }
            eprintln!(
                "Analysis/publish at {rate} Hz: {:.3} microseconds/frame",
                start.elapsed().as_secs_f64() * 1e6 / 1000.0
            );
        }
    }

    #[test]
    fn silent_capture_uses_audio_time_and_recovers_on_either_channel() {
        let (mut producer, consumer) = rtrb::RingBuffer::new(32_768);
        let runtime = AnalysisRuntime::start(
            consumer,
            Arc::new(std::sync::atomic::AtomicU32::new(8_000)),
            Arc::new(std::sync::atomic::AtomicU32::new(2)),
            Arc::new(AtomicU64::new(0)),
        );
        for (sample, silent) in [([0.; 2], true), ([0., 0.00001], false)] {
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            while runtime.snapshot.load().silent_input() != silent {
                assert!(std::time::Instant::now() < deadline);
                for _ in 0..4096 {
                    if producer.push(sample).is_err() {
                        break;
                    }
                }
                thread::sleep(Duration::from_millis(2));
            }
        }
    }

    #[test]
    fn analysis_worker_captures_without_a_renderer_and_rejects_reset_epochs() {
        let (mut producer, consumer) = rtrb::RingBuffer::new(65_536);
        let runtime = AnalysisRuntime::start(
            consumer,
            Arc::new(std::sync::atomic::AtomicU32::new(48_000)),
            Arc::new(std::sync::atomic::AtomicU32::new(2)),
            Arc::new(AtomicU64::new(0)),
        );
        runtime.settings.lock().unwrap().fft_size = 512;
        let first_epoch = runtime.capture_epoch.load(Ordering::Acquire);
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while runtime.capture_history.lock().unwrap().since(0).len() < 3 {
            for i in 0..512 {
                let _ = producer.push([(i as f32 * 0.1).sin() * 0.5; 2]);
            }
            assert!(
                std::time::Instant::now() < deadline,
                "analysis worker did not capture independently"
            );
            thread::sleep(Duration::from_millis(5));
        }
        let before = runtime.snapshot.load_full();
        assert!(runtime.is_current(&before));
        runtime.clear_history();
        assert!(!runtime.is_current(&before));
        assert!(runtime.capture_history.lock().unwrap().since(0).is_empty());
        while !runtime.is_current(&runtime.snapshot.load_full())
            || runtime.capture_history.lock().unwrap().since(0).is_empty()
        {
            for _ in 0..512 {
                let _ = producer.push([0.0; 2]);
            }
            assert!(
                std::time::Instant::now() < deadline,
                "analysis worker did not resume after reset"
            );
            thread::sleep(Duration::from_millis(5));
        }
        let after = runtime.snapshot.load_full();
        assert!(runtime.is_current(&after));
        assert_eq!(after.capture_epoch, first_epoch + 1);
        assert!(after.sequence > before.sequence);
    }

    fn legacy_log_bands(
        bins: &[FrequencyBin],
        min_frequency: f32,
        max_frequency: f32,
        count: usize,
    ) -> Vec<SpectrumBand> {
        if bins.len() < 2 || min_frequency >= max_frequency {
            return Vec::new();
        }
        let ratio = (max_frequency / min_frequency.max(1.0)).powf(1.0 / count as f32);
        (0..count)
            .map(|band| {
                let low = min_frequency * ratio.powf(band as f32);
                let high = min_frequency * ratio.powf((band + 1) as f32);
                let mut db = -120.0_f32;
                for bin in bins {
                    if bin.frequency_hz >= low && bin.frequency_hz < high {
                        db = db.max(bin.dbfs);
                    }
                }
                SpectrumBand {
                    center_hz: (low * high).sqrt(),
                    dbfs: db,
                }
            })
            .collect()
    }

    #[test]
    fn linear_summary_pass_matches_the_original_band_boundaries_and_levels() {
        for rate in [44100.0, 48000.0, 96000.0] {
            for size in [512, 4096, 16384] {
                let bins: Vec<_> = (0..=size / 2)
                    .map(|i| FrequencyBin {
                        frequency_hz: i as f32 * rate / size as f32,
                        magnitude: 0.0,
                        dbfs: -70.0 + (i as f32 * 0.03).sin() * 50.0,
                    })
                    .collect();
                for (low, high) in [(20.0, 20000.0), (500.0, 900.0), (1.0, rate * 0.5)] {
                    let before = legacy_log_bands(&bins, low, high, 96);
                    let after = make_log_bands(&bins, low, high, 96);
                    assert_eq!(before.len(), after.len());
                    for (a, b) in before.iter().zip(after) {
                        assert_eq!(a.center_hz, b.center_hz);
                        assert_eq!(a.dbfs, b.dbfs);
                    }
                }
            }
        }
        assert!(make_log_bands(&[], 20.0, 20000.0, 0).is_empty());
    }

    #[test]
    fn short_stereo_rms_preserves_percussion_and_side_energy_without_changing_the_meter() {
        let mut pcm = vec![[0.0; 2]; 8192];
        let tail = 480; // ten milliseconds at 48 kHz
        for (i, sample) in pcm[8192 - tail..].iter_mut().enumerate() {
            let signal = (i as f32 / 11.).sin() * 0.4;
            *sample = [signal, -signal];
        }
        let settings = AnalysisSettings {
            fft_size: 8192,
            ..Default::default()
        };
        let frame =
            Analyzer::new(8192, settings.window).analyze(&pcm, 0, 48000, 2, &settings, 1, 0);
        let features = frame.features.as_ref().unwrap();
        assert_eq!(
            frame.mix_rms, 0.0,
            "the calibrated mono mix cancels side-only audio"
        );
        assert!(features.stereo_rms > 0.05);
        assert!(features.short_rms > features.stereo_rms * 2.0);
        let scaled = features.scaled(2.0);
        assert!((scaled.short_rms - features.short_rms * 2.0).abs() < 1e-6);
    }

    #[test]
    fn tempo_is_throttled_without_dropping_flux_and_resets_when_rate_changes() {
        let mut analyzer = Analyzer::new(512, WindowFunction::Hann);
        let mut settings = AnalysisSettings {
            fft_size: 512,
            ..Default::default()
        };
        let ring = vec![[0.1; 2]; 512];
        analyzer.analyze(&ring, 0, 48000, 2, &settings, 1, 0);
        assert_eq!(analyzer.tempo_countdown, 29);
        analyzer.cached_tempo = (123.0, 0.7);
        for sequence in 2..=30 {
            let frame = analyzer.analyze(&ring, 0, 48000, 2, &settings, sequence, 0);
            assert_eq!(frame.bpm, 123.0);
        }
        assert_eq!(analyzer.flux_history.len(), 30);
        let frame = analyzer.analyze(&ring, 0, 48000, 2, &settings, 31, 0);
        assert_eq!(frame.bpm, 0.0); // Recomputed, still insufficient audio.
        settings.analysis_fps = 120;
        analyzer.analyze(&ring, 0, 48000, 2, &settings, 32, 0);
        assert_eq!(analyzer.flux_history.len(), 1);
        assert_eq!(analyzer.tempo_countdown, 59);
    }

    #[test]
    fn analysis_hop_obeys_requested_rate_instead_of_small_fft_overlap_limits() {
        assert_eq!(analysis_hop(48000, 60), 800);
        assert_eq!(analysis_hop(48000, 120), 400);
        assert_eq!(analysis_hop(192000, 30), 6400);
        assert_eq!(analysis_hop(0, 0), 1);
    }

    #[test]
    #[ignore = "manual performance measurement; run with --ignored --nocapture"]
    fn benchmark_summary_band_scan() {
        let bins: Vec<_> = (0..=8192)
            .map(|i| FrequencyBin {
                frequency_hz: i as f32 * 48000.0 / 16384.0,
                magnitude: 0.1,
                dbfs: -50.0 + (i as f32 * 0.1).sin() * 30.0,
            })
            .collect();
        let start = std::time::Instant::now();
        for _ in 0..200 {
            std::hint::black_box(legacy_log_bands(
                std::hint::black_box(&bins),
                20.0,
                20000.0,
                96,
            ));
        }
        let legacy = start.elapsed();
        let start = std::time::Instant::now();
        for _ in 0..200 {
            std::hint::black_box(make_log_bands(
                std::hint::black_box(&bins),
                20.0,
                20000.0,
                96,
            ));
        }
        eprintln!(
            "200 summary-band builds (FFT 16384): legacy={legacy:?}, linear={:?}",
            start.elapsed()
        );
    }

    #[test]
    fn waveform_capture_is_full_rate_chronological_and_independent_of_fft() {
        let sample_rate = 48_000;
        let capacity = capture_capacity(sample_rate);
        let ring: Vec<_> = (0..capacity)
            .map(|i| [i as f32 / capacity as f32, -(i as f32) / capacity as f32])
            .collect();
        let cursor = 137;
        for size in [512, 16_384] {
            let settings = AnalysisSettings {
                fft_size: size,
                ..AnalysisSettings::default()
            };
            let frame = Analyzer::new(size, settings.window).analyze(
                &ring,
                cursor,
                sample_rate,
                2,
                &settings,
                1,
                0,
            );
            assert_eq!(frame.waveform_left.len(), 24_000);
            for i in 0..capacity {
                assert_eq!(frame.waveform_left[i], ring[(cursor + i) % capacity][0]);
                assert_eq!(frame.waveform_right[i], ring[(cursor + i) % capacity][1]);
            }
        }
        assert_eq!(capture_capacity(192_000), 96_000);
        assert!(capture_capacity(8_000) >= 16_384);
        assert!(capture_capacity(u32::MAX) <= 192_000);
    }

    #[test]
    fn mix_meters_measure_summed_samples_including_phase_cancellation() {
        let size = 1024;
        let settings = AnalysisSettings {
            fft_size: size,
            ..Default::default()
        };
        let mut analyzer = Analyzer::new(size, settings.window);
        for (sample, expected) in [([0.75, -0.75], 0.0), ([0.6, 0.6], 0.6), ([1.0, 0.0], 0.5)] {
            let frame = analyzer.analyze(&vec![sample; size], 0, 48_000, 2, &settings, 1, 0);
            assert!((frame.mix_rms - expected).abs() < 1.0e-6);
            assert!((frame.mix_peak - expected).abs() < 1.0e-6);
            assert!((frame.rms[0] - sample[0].abs()).abs() < 1.0e-6);
            assert!((frame.rms[1] - sample[1].abs()).abs() < 1.0e-6);
        }
    }

    #[test]
    fn note_conversion_is_correct() {
        assert_eq!(frequency_to_note(440.0), "A4");
        assert_eq!(frequency_to_note(261.63), "C4");
    }

    #[test]
    fn windows_have_expected_shape() {
        let hann = build_window(128, WindowFunction::Hann);
        assert!(hann[0].abs() < 1.0e-5);
        assert!(hann[127].abs() < 1.0e-5);
        assert!(hann[64] > 0.99);
    }

    #[test]
    fn log_bands_cover_requested_count() {
        let bins: Vec<_> = (0..1000)
            .map(|i| FrequencyBin {
                frequency_hz: i as f32 * 24.0,
                magnitude: 0.1,
                dbfs: -20.0,
            })
            .collect();
        let bands = make_log_bands(&bins, 20.0, 20_000.0, 96);
        assert_eq!(bands.len(), 96);
        assert!(bands.windows(2).all(|w| w[0].center_hz < w[1].center_hz));
    }

    #[test]
    fn analyzer_finds_known_sine_and_level() {
        let sample_rate = 48_000_u32;
        let size = 4096_usize;
        let frequency = 440.0_f32;
        let ring: Vec<StereoSample> = (0..size)
            .map(|index| {
                let sample = (2.0 * PI * frequency * index as f32 / sample_rate as f32).sin();
                [sample, sample]
            })
            .collect();
        let settings = AnalysisSettings {
            fft_size: size,
            ..Default::default()
        };
        let mut analyzer = Analyzer::new(size, settings.window);
        let frame = analyzer.analyze(&ring, 0, sample_rate, 2, &settings, 1, 0);
        let bin_width = sample_rate as f32 / size as f32;

        assert!((frame.dominant_frequency_hz - frequency).abs() <= bin_width);
        assert_eq!(frame.dominant_note, "A4");
        assert!((frame.rms[0] - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01);
        assert!(frame.peak[0] > 0.99);
    }

    #[test]
    fn tempo_estimator_tracks_regular_onsets() {
        let fps = 60_u32;
        let flux: VecDeque<f32> = (0..fps * 6)
            .map(|frame| if frame % 30 == 0 { 1.0 } else { 0.0 })
            .collect();
        let (bpm, confidence) = estimate_bpm(&flux, fps);
        assert!((bpm - 120.0).abs() < 0.1);
        assert!(confidence > 0.0);
    }
}

//! Causal stereo part estimates for visual feedback. The shared forward STFT
//! runs once per input hop. Only requested parts pay for synthesis and analysis.
use super::*;
use crate::analysis::{Analyzer, StereoSample};
use crate::capture_history::CaptureHistory;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex, num_complex::Complex32};
use std::sync::{Mutex, atomic::AtomicU64};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Part {
    Kick,
    Snare,
    Hats,
    Bass,
    Vocals,
    Guitar,
    Lead,
}

impl Part {
    pub const ALL: [Self; 7] = [
        Self::Kick,
        Self::Snare,
        Self::Hats,
        Self::Bass,
        Self::Vocals,
        Self::Guitar,
        Self::Lead,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Kick => "Kick",
            Self::Snare => "Snare",
            Self::Hats => "Hi-hats",
            Self::Bass => "Bass",
            Self::Vocals => "Vocals",
            Self::Guitar => "Guitar",
            Self::Lead => "Lead",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Kick => "Low drum impacts and their short decay",
            Self::Snare => "Midrange drum attacks with a noisy crack",
            Self::Hats => "Bright, short bursts of high-frequency noise",
            Self::Bass => "Sustained low notes with kick attacks reduced",
            Self::Vocals => "Centered harmonics with vocal-range overtones",
            Self::Guitar => "Wide or picked midrange harmonics",
            Self::Lead => "Prominent pitched lines and their overtones",
        }
    }
    fn default_effect(self) -> inserts::Effect {
        let mut effect = self.detector().effect().unwrap();
        if self == Part::Hats
            && let inserts::Effect::Detect(d) = &mut effect
        {
            d.response.hold_ms = 35.;
            d.response.envelope.decay = 22.;
            d.response.envelope.release = 35.;
        }
        effect
    }

    pub fn detector(self) -> guided::Kind {
        match self {
            Self::Kick | Self::Snare | Self::Hats => guided::Kind::Attacks,
            _ => guided::Kind::Loudness,
        }
    }
}

impl Definition {
    pub fn set_part(&mut self, part: Option<Part>) {
        if self.part == part || self.input != Input::System || self.inserts.is_none() {
            return;
        }
        let automatic = self.name == "System audio"
            || self.name == self.signal_kind().label()
            || self.part.is_some_and(|p| self.name == p.label())
            || self
                .name
                .strip_prefix("Audio ")
                .is_some_and(|n| n.parse::<usize>().is_ok());
        if let Some(p) = part {
            // Preserve user-configured detectors and mappings when switching the audio.
            let default_response = self.part.is_some_and(|previous| {
                self.detection_index().is_some_and(|i| {
                    previous.default_effect() == self.inserts.as_ref().unwrap().stages[i].effect
                })
            });
            if (self.detection_index().is_none() || default_response)
                && self.set_signal_kind(p.detector())
                && let Some(i) = self.detection_index()
            {
                self.inserts.as_mut().unwrap().stages[i].effect = p.default_effect();
            }
        } else {
            self.full_audio = false;
        }
        self.part = part;
        if automatic {
            self.name = part.map_or(self.signal_kind().label(), Part::label).into();
        }
    }
}

impl Bank {
    pub fn add_part(&mut self, part: Part, source: audio::Connection) -> Option<u64> {
        let id = self.add_source(Input::System)?;
        let d = self.channels.last_mut()?;
        d.audio_input = source;
        d.set_part(Some(part));
        self.sync_audio_channels();
        Some(id)
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    Capture(Option<crate::audio::HardwareInput>),
    Upstream(u64),
    Processed(u64),
}
fn source_key(d: &Definition, buses: &[audio::InputBus]) -> Source {
    match d.audio_input {
        audio::Connection::Input(id) => Source::Upstream(id),
        _ => {
            let bus = buses.iter().find(|b| b.id == d.id);
            if bus.is_some_and(|b| {
                b.channels != audio::Channels::Stereo
                    || b.high_pass
                    || b.low_pass
                    || b.gate
                    || b.gain_db != 0.
            }) {
                Source::Processed(d.id)
            } else {
                Source::Capture(bus.and_then(|b| b.hardware.clone()))
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Splits {
    sources: BTreeMap<Source, Split>,
    requests: BTreeMap<Source, Vec<Part>>,
}
impl Splits {
    pub fn begin(&mut self, bank: &Bank, buses: &[audio::InputBus]) {
        self.requests.clear();
        for d in &bank.channels {
            if let Some(part) = d.part
                && d.enabled
            {
                let parts = self.requests.entry(source_key(d, buses)).or_default();
                if !parts.contains(&part) {
                    parts.push(part);
                }
            }
        }
        for split in self.sources.values_mut() {
            split.used = false;
        }
    }
    pub fn finish(&mut self) {
        self.sources.retain(|_, v| v.used);
    }
    pub fn separate(
        &mut self,
        d: &Definition,
        part: Part,
        input: &audio::Feed,
        buses: &[audio::InputBus],
    ) -> Arc<audio::Feed> {
        let key = source_key(d, buses);
        let requested = self
            .requests
            .get(&key)
            .map_or(std::slice::from_ref(&part), Vec::as_slice);
        let revision = if matches!(key, Source::Capture(_)) {
            0
        } else {
            input.revision
        };
        let frame = &input.frame;
        let split = self
            .sources
            .entry(key)
            .or_insert_with(|| Split::new(frame, revision));
        if !split.used {
            if split.reset_needed(frame, revision) {
                *split = Split::new(frame, revision);
            }
            split.update(frame, requested);
            split.used = true;
        }
        split.outputs[&part].feed.as_ref().unwrap().clone()
    }
}

struct Output {
    sum: Vec<StereoSample>,
    ring: Vec<StereoSample>,
    cursor: usize,
    analyzer: Analyzer,
    feed: Option<Arc<audio::Feed>>,
}

impl Output {
    fn new(frame: &AnalysisFrame, n: usize) -> Self {
        Self {
            sum: vec![[0.; 2]; n],
            ring: vec![[0.; 2]; frame.waveform_left.len().max(frame.fft_size) + n / 4],
            cursor: 0,
            analyzer: Analyzer::new(frame.fft_size, frame.analysis_settings.window),
            feed: None,
        }
    }
    fn publish(&mut self, frame: &AnalysisFrame, n: usize, pending: usize) {
        static REVISION: AtomicU64 = AtomicU64::new(1 << 62);
        let (history, revision) = self.feed.as_ref().map_or_else(
            || {
                let mut history = CaptureHistory::default();
                history.reset(frame.capture_epoch);
                (
                    Arc::new(Mutex::new(history)),
                    REVISION.fetch_add(1, Ordering::Relaxed),
                )
            },
            |old| (old.history.clone(), old.revision),
        );
        // Read behind the completed hop by < one hop to keep a fixed delay
        // even when the capture callback and analysis clocks are incommensurate.
        let delay = n / 4 - pending;
        let cursor = (self.cursor + self.ring.len() - delay) % self.ring.len();
        let mut separated = self.analyzer.analyze(
            &self.ring,
            cursor,
            frame.sample_rate,
            frame.channels,
            &frame.analysis_settings,
            frame.sequence,
            frame.dropped_samples,
        );
        separated.capture_epoch = frame.capture_epoch;
        separated.sample_end = frame.sample_end;
        separated.latency_ms =
            frame.latency_ms + 1000. * n as f32 / frame.sample_rate.max(1) as f32;
        history
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(&separated, Instant::now());
        self.feed = Some(Arc::new(audio::Feed {
            frame: Arc::new(separated),
            history,
            revision,
        }));
    }
}

struct Split {
    used: bool,
    previous: Option<Arc<AnalysisFrame>>,
    revision: u64,
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    scratch: Vec<Complex32>,
    window: Vec<f32>,
    samples: Vec<StereoSample>,
    pending: usize,
    time: Vec<f32>,
    spectrum: [Vec<Complex32>; 2],
    masked: Vec<Complex32>,
    bins: Vec<Bin>,
    drums: [f32; 3],
    outputs: BTreeMap<Part, Output>,
}
impl Split {
    fn new(frame: &AnalysisFrame, revision: u64) -> Self {
        let n = match frame.sample_rate {
            0..=32000 => 512,
            32001..=64000 => 1024,
            64001..=128000 => 2048,
            _ => 4096,
        };
        let mut planner = RealFftPlanner::new();
        let forward = planner.plan_fft_forward(n);
        let inverse = planner.plan_fft_inverse(n);
        let scratch =
            vec![Complex32::default(); forward.get_scratch_len().max(inverse.get_scratch_len())];
        let window = (0..n)
            .map(|i| (std::f32::consts::PI * i as f32 / n as f32).sin())
            .collect();
        Self {
            used: false,
            previous: None,
            revision,
            forward,
            inverse,
            scratch,
            window,
            samples: vec![[0.; 2]; n],
            pending: 0,
            time: vec![0.; n],
            spectrum: std::array::from_fn(|_| vec![Complex32::default(); n / 2 + 1]),
            masked: vec![Complex32::default(); n / 2 + 1],
            bins: vec![Bin::default(); n / 2 + 1],
            drums: [0.; 3],
            outputs: Default::default(),
        }
    }
    fn reset_needed(&self, f: &AnalysisFrame, revision: u64) -> bool {
        self.revision != revision
            || self.previous.as_ref().is_some_and(|p| {
                p.capture_epoch != f.capture_epoch
                    || p.sample_rate != f.sample_rate
                    || p.dropped_samples != f.dropped_samples
                    || p.fft_size != f.fft_size
                    || p.analysis_settings != f.analysis_settings
                    || p.sequence > f.sequence
                    || p.sample_end > f.sample_end
                    || f.sample_end - p.sample_end > f.waveform_left.len() as u64
                    || (p.sequence == f.sequence && !Arc::ptr_eq(&p.bins, &f.bins))
            })
    }
    fn update(&mut self, frame: &Arc<AnalysisFrame>, requested: &[Part]) {
        self.outputs.retain(|k, _| requested.contains(k));
        if self
            .previous
            .as_ref()
            .is_some_and(|p| p.sequence == frame.sequence)
            && requested.iter().all(|p| self.outputs.contains_key(p))
        {
            return;
        }
        let n = self.samples.len();
        let hop = n / 4;
        for &part in requested {
            self.outputs
                .entry(part)
                .or_insert_with(|| Output::new(frame, n));
        }
        let len = frame.waveform_left.len().min(frame.waveform_right.len());
        let count = self
            .previous
            .as_ref()
            .map_or(len.min(frame.fft_size + 12 * n), |p| {
                if frame.sample_end == 0 {
                    len
                } else {
                    (frame.sample_end - p.sample_end) as usize
                }
            })
            .min(len);
        self.previous = Some(frame.clone());
        for i in len - count..len {
            self.samples[n - hop + self.pending] =
                [frame.waveform_left[i], frame.waveform_right[i]]
                    .map(|x| if x.is_finite() { x } else { 0. });
            self.pending += 1;
            if self.pending == hop {
                self.process_hop(frame.sample_rate as f32 / n as f32);
                self.samples.copy_within(hop.., 0);
                self.pending = 0;
            }
        }
        for out in self.outputs.values_mut() {
            out.publish(frame, n, self.pending);
        }
    }
    fn process_hop(&mut self, step: f32) {
        let n = self.samples.len();
        let hop = n / 4;
        for c in 0..2 {
            for (i, t) in self.time.iter_mut().enumerate() {
                *t = self.samples[i][c] * self.window[i];
            }
            self.forward
                .process_with_scratch(&mut self.time, &mut self.spectrum[c], &mut self.scratch)
                .unwrap();
        }
        masks(&mut self.bins, &self.spectrum, &mut self.drums, step);
        for (part, out) in &mut self.outputs {
            for c in 0..2 {
                for (i, x) in self.masked.iter_mut().enumerate() {
                    *x = self.spectrum[c][i] * self.bins[i].weights[*part as usize];
                }
                self.inverse
                    .process_with_scratch(&mut self.masked, &mut self.time, &mut self.scratch)
                    .unwrap();
                // Four overlapping sine windows sum to two after synthesis.
                for (i, v) in out.sum.iter_mut().enumerate() {
                    v[c] += self.time[i] * self.window[i] * (0.5 / n as f32);
                }
            }
            for &v in &out.sum[..hop] {
                out.ring[out.cursor] = v;
                out.cursor = (out.cursor + 1) % out.ring.len();
            }
            out.sum.copy_within(hop.., 0);
            out.sum[n - hop..].fill([0.; 2]);
        }
    }
}

#[derive(Default, Clone)]
struct Bin {
    power: f32,
    slow: f32,
    previous: f32,
    center: f32,
    transient: f32,
    tonal: f32,
    melody: f32,
    weights: [f32; 7],
}

fn band(f: f32, low: f32, hi: f32) -> f32 {
    let edge = |x: f32| (x * 4.).clamp(0., 1.);
    edge(f / low - 0.75) * edge(1.25 - f / hi)
}

// Estimate independent masks rather than forcing all sounds into seven classes.
// Energy can be ambiguous, e.g. mono guitar and voice sharing the same note.
fn masks(bins: &mut [Bin], spectra: &[Vec<Complex32>; 2], drums: &mut [f32; 3], step: f32) {
    let mut energy = [0.; 4];
    let mut novelty = [0.; 4];
    let region = |f: f32| {
        if f < 135. {
            0
        } else if f < 500. {
            1
        } else if f < 5000. {
            2
        } else {
            3
        }
    };
    let eps = 1e-12;
    for (i, b) in bins.iter_mut().enumerate() {
        let l = spectra[0][i];
        let r = spectra[1][i];
        let p = l.norm_sqr() + r.norm_sqr();
        b.power = p;
        b.melody = 0.;
        b.center = (0.5 * (l + r).norm_sqr() / (p + eps)).clamp(0., 1.);
        let rise = (p - 1.6 * b.slow)
            .max(0.)
            .min((p - 1.12 * b.previous).max(0.));
        b.transient = rise / (p + eps);
        b.previous = p;
        b.slow += (p - b.slow) * 0.09;
        if i > 0 {
            let j = region(i as f32 * step);
            energy[j] += p;
            novelty[j] += rise;
        }
    }
    // Local spectral contrast separates narrow ridges from broadband bursts.
    let mut noise = [0.; 4];
    let mut strongest = 0.0f32;
    for i in 1..bins.len() {
        let f = i as f32 * step;
        let lo = i.saturating_sub(4);
        let hi = (i + 5).min(bins.len());
        let p = bins[i].power;
        let neighbors = bins[lo..hi].iter().map(|b| b.power).sum::<f32>() - p;
        let tonal = (p / (p + neighbors * 0.65 + eps) * 1.7).clamp(0., 1.);
        bins[i].tonal = tonal;
        noise[region(f)] += p * (1. - tonal);
        if (150.0..=1800.).contains(&f) {
            strongest = strongest.max(p * tonal);
        }
    }
    // Prevent tiny sidelobes of strong pitched tones from becoming full-scale
    // drum events through the detector's automatic level calibration.
    let floor = 0.003 * energy.iter().sum::<f32>() + eps;
    let rise = |j: usize| novelty[j] / (energy[j] + floor);
    let noisy = |j: usize| (2. * noise[j] / (energy[j] + eps)).min(1.);
    let [low, body, mid, air] = novelty;
    let snare_noise = noisy(2) * mid / (mid + 0.3 * air + 0.08 * low + floor);
    let scores = [
        rise(0) * low / (low + 1.5 * body + 0.4 * mid + floor),
        rise(2) * snare_noise * ((body + mid) / (body + mid + 0.15 * low + eps)),
        rise(3) * noisy(3) * air / (air + mid + 0.15 * body + eps),
    ];
    for (i, score) in scores.into_iter().enumerate() {
        let hit = ((score - 0.09) * 2.4).clamp(0., 1.);
        let level = hit.max(drums[i] * [0.86, 0.87, 0.84][i]);
        drums[i] = if level < 0.025 { 0. } else { level };
    }
    // A lead has a salient fundamental and often several related partials.
    for i in 2..bins.len() / 2 {
        let f = i as f32 * step;
        if !(150.0..=1800.).contains(&f)
            || bins[i].power < bins[i - 1].power
            || bins[i].power < bins[i + 1].power
        {
            continue;
        }
        let strength = (bins[i].power * bins[i].tonal / (strongest + eps)).sqrt();
        if strength < 0.12 {
            continue;
        }
        for h in 1..=7 {
            let k = i * h;
            if k + 1 >= bins.len() {
                break;
            }
            let weight = strength / (h as f32).sqrt();
            for m in &mut bins[k - 1..=k + 1] {
                m.melody = m.melody.max(weight);
            }
        }
    }
    for (i, b) in bins.iter_mut().enumerate() {
        let f = i as f32 * step;
        let tonal = b.tonal;
        let sustained = 1. - b.transient * 0.86;
        let diffuse = 1. - tonal * 0.92;
        let transient = (b.transient * 1.7).min(1.);
        // Don't open a sustained bass or vocal bin just because a
        // neighboring frequency produced an onset.
        let persistence = (b.slow / (b.power + eps)).min(1.);
        let attack = (1. - persistence).max(transient);
        let crack = band(f, 650., 7200.) * diffuse + band(f, 170., 450.) * 0.72;
        let pitched_gate = 1. - 0.94 * drums[1] * attack;
        let drum_gate = 0.12 + 0.88 * attack;
        let pitched = (0.18 + 0.82 * tonal) * sustained * pitched_gate;
        let central = ((b.center - 0.45) / 0.55).clamp(0., 1.);
        let vocal = band(f, 150., 4000.) * (0.25 + 0.75 * band(f, 260., 3100.));
        let pick = (1. - central * 0.92).max(transient * 0.65);
        b.weights = [
            band(f, 35., 118.) * drums[0] * drum_gate,
            crack * drums[1] * drum_gate,
            band(f, 5900., 18000.) * drums[2] * diffuse * (0.55 + 0.45 * transient),
            band(f, 35., 210.) * (1. - drums[0] * 0.92) * (0.25 + 0.75 * tonal),
            vocal * central * pitched,
            band(f, 115., 5200.) * (0.24 + 0.76 * tonal) * pick * pitched_gate,
            band(f, 145., 6700.) * pitched * b.melody,
        ];
    }
}

#[cfg(test)]
mod tests;

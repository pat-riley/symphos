//! Level matching is downstream of capture, routing and macro extraction.
//! Only artistic sketches consume the adjusted frame. Meters stay calibrated.
use super::{AnalysisFrame, Instant, ModuleKind, ModulePane, Palette};
use std::sync::Arc;

impl ModuleKind {
    pub(super) fn studio_palette(self) -> Palette {
        use ModuleKind::*;
        match self {
            Spectrum => Palette::TidalGlass,
            Oscilloscope => Palette::Ice,
            Waveform => Palette::CandySunset,
            Spectrogram => Palette::Inferno,
            Stereometer => Palette::Aurora,
            Waterfall => Palette::Afterglow,
            Cylinder => Palette::Ice,
            Sphere => Palette::Aurora,
            Rings => Palette::CandySunset,
            Flux => Palette::MoonDust,
            Filament => Palette::Porcelain,
            Veroni => Palette::Aurora,
            Strata => Palette::Afterglow,
            Resonance => Palette::TidalGlass,
            Orbital => Palette::Afterglow,
            ParticleWaves => Palette::MoonDust,
            SpectralBloom => Palette::CandySunset,
            Cymatics => Palette::TidalGlass,
            Cathedral => Palette::Porcelain,
            Asterion => Palette::Ultraviolet,
            Undertow => Palette::TidalGlass,
            Tunnel => Palette::Spectrum,
            Hologram => Palette::Iridescence,
            Milkdrop | External | Image | Video => Palette::Theme,
        }
    }
    pub(super) fn has_response(self) -> bool {
        !matches!(
            self,
            Self::Spectrum
                | Self::Stereometer
                | Self::Spectrogram
                | Self::Oscilloscope
                | Self::Waveform
                | Self::External
                | Self::Image
                | Self::Video
        )
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) enum Mode {
    // Missing in older scenes. Keep their original gain.
    #[default]
    Direct,
    Balanced,
    Punch,
    Bass,
    Groove,
    Ambient,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Tuning {
    sensitivity: f32,
    automatic: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    enhanced_response: bool,
    attack_ms: f32,
    release_ms: f32,
}
impl Default for Tuning {
    fn default() -> Self {
        Self {
            sensitivity: 1.,
            automatic: true,
            enhanced_response: false,
            attack_ms: 0.,
            release_ms: 95.,
        }
    }
}
impl Tuning {
    pub(super) fn studio() -> Self {
        Self {
            enhanced_response: true,
            ..Self::default()
        }
    }
    fn for_mode(mode: Mode) -> Self {
        let (attack_ms, release_ms) = match mode {
            Mode::Groove => (8., 180.),
            Mode::Bass => (2., 150.),
            Mode::Ambient => (180., 700.),
            _ => (0., 95.),
        };
        Self {
            attack_ms,
            release_ms,
            ..Self::studio()
        }
    }

    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub(super) fn bounded(self) -> Self {
        Self {
            sensitivity: if self.sensitivity.is_finite() {
                self.sensitivity.clamp(0.05, 4.)
            } else {
                1.
            },
            automatic: self.automatic,
            enhanced_response: self.enhanced_response,
            attack_ms: if self.attack_ms.is_finite() {
                self.attack_ms.clamp(0., 250.)
            } else {
                0.
            },
            release_ms: if self.release_ms.is_finite() {
                self.release_ms.clamp(10., 1500.)
            } else {
                95.
            },
        }
    }
}

#[derive(Default)]
pub(super) struct Follower {
    last: Option<(u64, Instant)>,
    reference: f32,
    accent: f32,
    silence: f32,
    level: f32,
    enhanced: bool,
    automatic: bool,
    bass_reference: f32,
    bass_level: f32,
    bass_accent: f32,
    previous_fast: f32,
    transient_reference: f32,
    groove: f32,
    ambient_level: f32,
    spectrum_motion: f32,
    previous_spectrum: Option<[f32; 96]>,
    trace: std::collections::VecDeque<Sample>,
    scaled_frame: Option<ScaledFrame>,
}
struct ScaledFrame {
    gain: f32,
    kind: ModuleKind,
    input: AnalysisFrame,
    output: AnalysisFrame,
}
impl ScaledFrame {
    fn matches(&self, frame: &AnalysisFrame, gain: f32, kind: ModuleKind) -> bool {
        let original = &self.input;
        self.gain == gain
            && self.kind == kind
            && (
                original.sequence,
                original.capture_epoch,
                original.sample_rate,
                original.fft_size,
            ) == (
                frame.sequence,
                frame.capture_epoch,
                frame.sample_rate,
                frame.fft_size,
            )
            && original.mix_rms == frame.mix_rms
            && original.mix_peak == frame.mix_peak
            && original.rms == frame.rms
            && original.peak == frame.peak
            && Arc::ptr_eq(&original.bins, &frame.bins)
            && Arc::ptr_eq(&original.waveform_left, &frame.waveform_left)
            && Arc::ptr_eq(&original.waveform_right, &frame.waveform_right)
            && Arc::ptr_eq(&original.log_bands, &frame.log_bands)
    }
}
struct Sample {
    at: Instant,
    input: f32,
    gains: [f32; 5],
    onset: f32,
}
impl Follower {
    #[cfg(test)]
    fn update(&mut self, frame: &AnalysisFrame, now: Instant) {
        self.follow(frame, now, Tuning::default());
    }
    pub(super) fn follow(&mut self, frame: &AnalysisFrame, now: Instant, tuning: Tuning) {
        if self.last.is_some_and(|(seq, _)| seq == frame.sequence)
            && self.enhanced == tuning.enhanced_response
            && self.automatic == tuning.automatic
        {
            return;
        }
        let elapsed = self
            .last
            .replace((frame.sequence, now))
            .map_or(0., |(_, time)| {
                now.saturating_duration_since(time).as_secs_f32()
            });
        if self.enhanced != tuning.enhanced_response {
            self.reference = 0.;
            self.bass_reference = 0.;
            self.transient_reference = 0.;
        }
        self.enhanced = tuning.enhanced_response;
        self.automatic = tuning.automatic;
        let onset = if self.enhanced {
            self.detect_enhanced(frame, elapsed, tuning)
        } else {
            self.detect(frame, elapsed, tuning)
        };
        if self.trace.len() >= 512 {
            self.trace.pop_front();
        }
        self.trace.push_back(Sample {
            at: now,
            input: self.level,
            gains: [
                Mode::Punch,
                Mode::Balanced,
                Mode::Bass,
                Mode::Groove,
                Mode::Ambient,
            ]
            .map(|mode| self.gain(mode)),
            onset,
        });
    }
    fn detect(&mut self, frame: &AnalysisFrame, elapsed: f32, tuning: Tuning) -> f32 {
        let level = frame.mix_rms.max(frame.mix_peak * 0.16);
        if !level.is_finite() || level < 0.00025 {
            self.accent = 0.;
            self.silence += elapsed;
            if self.silence > 1. {
                self.reference = 0.;
            }
            self.level = 0.;
            return 0.;
        }
        self.silence = 0.;
        self.level = level;
        if self.reference == 0. || elapsed > 1. {
            self.reference = level;
            self.accent = 0.;
        }
        // Slow gain recovery preserves rests and the difference between kick and tail.
        let dt = elapsed.min(0.25);
        let onset = (level / self.reference - 1.).clamp(0., 1.);
        let ms = if onset > self.accent {
            tuning.attack_ms
        } else {
            tuning.release_ms
        };
        let fraction = if ms == 0. {
            1.
        } else {
            -(-dt * 1000. / ms).exp_m1()
        };
        self.accent += (onset - self.accent) * fraction;
        let tau = if level > self.reference { 0.15 } else { 1.65 };
        self.reference += (level - self.reference) * (1. - (-dt / tau).exp());
        onset
    }
    fn detect_enhanced(&mut self, frame: &AnalysisFrame, elapsed: f32, tuning: Tuning) -> f32 {
        let features = frame.features.as_deref();
        let stereo = ((frame.rms[0].powi(2) + frame.rms[1].powi(2)) * 0.5).sqrt();
        let level = frame.mix_rms.max(stereo).max(frame.mix_peak * 0.16);
        if !level.is_finite() || level < 0.00025 {
            // Never lift room noise or stale detector state during pauses.
            self.silence += elapsed;
            self.level = 0.;
            self.bass_level = 0.;
            self.accent = 0.;
            self.bass_accent = 0.;
            self.groove = 0.;
            self.ambient_level = 0.;
            self.previous_fast = 0.;
            self.spectrum_motion = 0.;
            self.previous_spectrum = None;
            if self.silence > 0.75 {
                self.reference = 0.;
                self.bass_reference = 0.;
                self.transient_reference = 0.;
            }
            return 0.;
        }
        self.silence = 0.;
        self.level = level;
        let fast = features.map_or(level, |f| f.short_rms).max(level * 0.1);
        self.bass_level = features.map_or_else(
            || {
                frame
                    .bins
                    .iter()
                    .filter(|b| (30.0..180.0).contains(&b.frequency_hz))
                    .map(|b| b.magnitude * b.magnitude)
                    .sum::<f32>()
                    .max(0.0)
                    .sqrt()
            },
            |f| f.band(30.0, 180.0),
        );
        if self.reference == 0. || elapsed > 1.0 {
            self.reference = level;
            self.transient_reference = fast;
            self.previous_fast = fast;
            self.bass_reference = self.bass_level;
            self.ambient_level = level;
            self.accent = 0.;
            self.bass_accent = 0.;
            self.groove = 0.;
            self.spectrum_motion = 0.;
            self.previous_spectrum = None;
        }
        let dt = elapsed.min(0.25);
        let chase = |value: &mut f32, target: f32, rise_ms: f32, fall_ms: f32| {
            let ms = if target > *value { rise_ms } else { fall_ms };
            let fraction = if ms == 0. {
                1.
            } else {
                -(-dt * 1000. / ms).exp_m1()
            };
            *value += (target - *value) * fraction;
        };
        let onset = (fast / self.transient_reference.max(0.00025) - 1.).clamp(0., 1.7);
        let derivative = (fast / self.previous_fast.max(0.00025) - 1.).clamp(0., 1.5);
        let bass_onset = (self.bass_level / self.bass_reference.max(0.00025) - 1.).clamp(0., 1.7);
        let spectral_motion = features.map_or(0., |f| {
            let energy = self.previous_spectrum.map_or(0., |old| {
                f.spectrum
                    .iter()
                    .zip(old)
                    .map(|(a, b)| (a - b).max(0.))
                    .sum::<f32>()
                    / 96.0
            });
            self.previous_spectrum = Some(f.spectrum);
            (energy * 10.0).clamp(0., 1.)
        });
        chase(
            &mut self.spectrum_motion,
            spectral_motion,
            tuning.attack_ms,
            tuning.release_ms,
        );
        let accent =
            (onset * 0.65 + derivative * 0.35 + self.spectrum_motion * 0.45 + bass_onset * 0.2)
                .clamp(0., 1.5);
        chase(
            &mut self.accent,
            accent,
            tuning.attack_ms,
            tuning.release_ms,
        );
        chase(
            &mut self.bass_accent,
            bass_onset,
            tuning.attack_ms,
            tuning.release_ms,
        );
        chase(
            &mut self.groove,
            (accent * 0.65 + self.bass_accent * 0.5).clamp(0., 1.0),
            tuning.attack_ms,
            tuning.release_ms,
        );
        chase(
            &mut self.ambient_level,
            level,
            tuning.attack_ms,
            tuning.release_ms,
        );
        // Fast enough to prevent clipping, slow enough not to erase the
        // amplitude contrast of a kick and its decay. Relative and time-based.
        chase(&mut self.reference, level, 180., 1600.);
        chase(&mut self.transient_reference, fast, 240., 500.);
        chase(&mut self.bass_reference, self.bass_level, 170., 1200.);
        self.previous_fast = fast;
        accent.min(1.)
    }
    fn gain(&self, mode: Mode) -> f32 {
        if mode == Mode::Direct {
            return 1.;
        }
        if self.reference == 0. || self.silence > 0. {
            return if self.enhanced && self.level == 0. {
                0.
            } else {
                1.
            };
        }
        if !self.enhanced {
            let target = if mode == Mode::Punch {
                0.15 + 0.11 * self.accent
            } else {
                0.105
            };
            return (target / self.reference)
                .min(0.48 / self.level)
                .clamp(0.25, 24.);
        }
        let base = if self.automatic {
            0.15 / self.reference.max(0.00025)
        } else {
            1.
        };
        let bass_weight = (self.bass_level / self.bass_reference.max(0.00025)).clamp(0., 2.5);
        let shaping = match mode {
            Mode::Punch => 1.0 + self.accent * 1.25,
            Mode::Balanced => 0.82 + self.accent * 0.22,
            Mode::Bass => 0.38 + bass_weight * 0.55 + self.bass_accent * 0.95,
            Mode::Groove => 0.7 + self.groove * 1.65 + self.spectrum_motion * 0.3,
            Mode::Ambient => (self.ambient_level / self.level.max(0.00025)).clamp(0.3, 1.6) * 0.82,
            Mode::Direct => return 1.,
        };
        let noise_gate = ((self.level - 0.00025) / 0.0005).clamp(0., 1.);
        (base * shaping).min(0.52 / self.level).clamp(0., 64.) * noise_gate
    }
}

impl ModulePane {
    pub(crate) fn response_controls(&mut self, ui: &mut egui::Ui) {
        if !self.kind.has_response() {
            return;
        }
        super::property_row(ui, "Response", |ui| {
            let options = [
                (
                    Mode::Punch,
                    "Punch",
                    "Strong transient accents and automatic source level matching. Great for energetic music.",
                ),
                (
                    Mode::Balanced,
                    "Balanced",
                    "Match quiet and loud sources with a gentler response.",
                ),
                (
                    Mode::Bass,
                    "Bass driven",
                    "Emphasize kicks and bass energy in the motion.",
                ),
                (
                    Mode::Groove,
                    "Groove",
                    "Rhythmic movement that follows bass and changing musical textures.",
                ),
                (
                    Mode::Ambient,
                    "Ambient",
                    "Slow dynamic swells with automatic level matching.",
                ),
                (
                    Mode::Direct,
                    "Direct",
                    "Use the original level from the selected input.",
                ),
            ];
            crate::dropdown::ComboBox::from_id_salt("visual-response")
                .selected_text(
                    options
                        .iter()
                        .find(|(m, _, _)| *m == self.response)
                        .unwrap()
                        .1,
                )
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for (mode, label, help) in options {
                        if ui
                            .selectable_label(self.response == mode, label)
                            .on_hover_text(help)
                            .clicked()
                            && self.response != mode
                        {
                            self.response = mode;
                            let sensitivity = self.tuning.sensitivity;
                            let automatic = self.tuning.automatic;
                            self.tuning = Tuning {
                                sensitivity,
                                automatic,
                                ..Tuning::for_mode(mode)
                            };
                            ui.close();
                        }
                    }
                });
        });
    }
    pub(crate) fn tune_response(&mut self, ui: &mut egui::Ui) {
        if !self.kind.has_response() || self.response == Mode::Direct {
            return;
        }
        super::property_row(ui, "Auto sensitivity", |ui| {
            if ui.checkbox(&mut self.tuning.automatic, "").on_hover_text("Match quiet and loud recording levels automatically; disable to keep manual gain.").changed() {
                self.tuning.enhanced_response=true;
            }
        });
        ui.collapsing("Fine-tune response", |ui| {
            let punch = matches!(self.response, Mode::Punch | Mode::Bass | Mode::Groove);
            let gain_index = match self.response {
                Mode::Bass => 2,
                Mode::Groove => 3,
                Mode::Ambient => 4,
                Mode::Balanced => 1,
                _ => 0,
            };
            let cyan = egui::Color32::from_rgb(67, 203, 228);
            let gold = egui::Color32::from_rgb(255, 185, 75);
            ui.horizontal(|ui| {
                ui.weak("Input");
                ui.colored_label(cyan, "Visual drive");
                if punch {
                    ui.colored_label(gold, "Hits");
                }
            });
            let (r, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.), egui::Sense::hover());
            let painter = ui.painter_at(r);
            painter.rect_filled(r, 4., ui.visuals().extreme_bg_color);
            let now = Instant::now();
            let mut prev = None;
            for &Sample {
                at: t,
                input,
                gains,
                onset,
            } in &self.dynamics.trace
            {
                let x = r.right() - now.saturating_duration_since(t).as_secs_f32() * r.width() / 2.;
                if x < r.left() {
                    continue;
                }
                let drive = input * self.tuning.sensitivity * gains[gain_index];
                let point = |v: f32| {
                    egui::pos2(
                        x,
                        r.bottom() - 2. - (r.height() - 5.) * (v / 0.6).clamp(0., 1.).sqrt(),
                    )
                };
                let pair = (point(input), point(drive));
                if let Some((a, b)) = prev {
                    painter.line_segment([a, pair.0], (1., ui.visuals().weak_text_color()));
                    painter.line_segment([b, pair.1], (1.6, cyan));
                }
                if punch && onset > 0.45 {
                    painter.circle_filled(egui::pos2(x, r.top() + 3.), 1.3, gold);
                }
                prev = Some(pair);
            }
            let tuning = &mut self.tuning;
            super::property_row(ui, "Sensitivity", |ui| {
                ui.add(
                    egui::DragValue::new(&mut tuning.sensitivity)
                        .range(0.05..=4.)
                        .speed(0.01)
                        .fixed_decimals(2)
                        .suffix("×"),
                );
            });
            if self.response != Mode::Balanced || tuning.enhanced_response {
                for (name, value, range) in [
                    ("Hit attack", &mut tuning.attack_ms, 0.0..=250.),
                    ("Hit release", &mut tuning.release_ms, 10.0..=1500.),
                ] {
                    super::property_row(ui, name, |ui| {
                        ui.add(
                            egui::DragValue::new(value)
                                .range(range)
                                .speed(1.)
                                .suffix(" ms"),
                        );
                    });
                }
            }
            if ui.small_button("Reset response").clicked() {
                *tuning = Tuning::for_mode(self.response);
            }
        });
    }
    pub(super) fn visual_gain(&self) -> f32 {
        if self.kind.has_response() {
            self.dynamics.gain(self.response)
                * if self.response == Mode::Direct {
                    1.
                } else {
                    self.tuning.sensitivity
                }
        } else {
            1.
        }
    }
    pub(super) fn visual_frame(&mut self, main: &AnalysisFrame) -> AnalysisFrame {
        let mut frame = self.routed_frame(main);
        let gain = self.visual_gain();
        if gain == 1. {
            self.dynamics.scaled_frame = None;
            return frame;
        }
        let gain = gain.max(0.);
        if let Some(cached) = &self.dynamics.scaled_frame
            && cached.matches(&frame, gain, self.kind)
        {
            let mut output = cached.output.clone();
            output.signals = frame.signals;
            return output;
        }
        let mut input = frame.clone();
        input.signals = None;
        frame.mix_peak *= gain;
        frame.mix_rms *= gain;
        frame.rms = frame.rms.map(|x| x * gain);
        frame.peak = frame.peak.map(|x| x * gain);
        let db = 20. * gain.max(1e-9).log10();
        if !matches!(
            self.kind,
            ModuleKind::Orbital | ModuleKind::Rings | ModuleKind::Milkdrop
        ) {
            for bin in Arc::make_mut(&mut frame.bins) {
                bin.magnitude *= gain;
                if bin.magnitude > 0. {
                    bin.dbfs += db;
                }
            }
        }
        // Share one detector scan across the simulation substeps of this frame.
        frame.features = if matches!(
            self.kind,
            ModuleKind::Flux | ModuleKind::Strata | ModuleKind::Veroni
        ) {
            if let Some(features) = &frame.features {
                Some(Arc::new(features.scaled(gain)))
            } else {
                Some(Arc::new(crate::modulation::AudioFeatures::new(
                    &frame.bins,
                    frame.mix_rms,
                    frame.rms,
                )))
            }
        } else {
            None
        };
        if matches!(
            self.kind,
            ModuleKind::Orbital | ModuleKind::Milkdrop | ModuleKind::Rings
        ) {
            for band in Arc::make_mut(&mut frame.log_bands) {
                if band.dbfs > -120. {
                    band.dbfs = (band.dbfs + db).clamp(-140., 48.);
                }
            }
        }
        if matches!(self.kind, ModuleKind::Rings | ModuleKind::Milkdrop) {
            for samples in [&mut frame.waveform_left, &mut frame.waveform_right] {
                for sample in Arc::make_mut(samples) {
                    *sample *= gain;
                }
            }
        }
        // Signal snapshots can change independently of capture (LFO/MIDI). Keep
        // just the scaled audio buffers, never a previous modulation snapshot.
        let mut cached = frame.clone();
        cached.signals = None;
        self.dynamics.scaled_frame = Some(ScaledFrame {
            gain,
            kind: self.kind,
            input,
            output: cached,
        });
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn responsive_defaults_are_relative_bounded_and_legacy_tuning_stays_compatible() {
        let loaded: Tuning =
            serde_json::from_str(r#"{"sensitivity":1.4,"attack_ms":40.0,"release_ms":95.0}"#)
                .unwrap();
        assert!(!loaded.enhanced_response && loaded.automatic);
        let now = Instant::now();
        let mut final_outputs = Vec::new();
        for amplitude in [0.005, 0.02, 0.2] {
            for fps in [30, 60, 120] {
                let mut follower = Follower::default();
                let mut max_drive = 0.0_f32;
                let mut settled = 0.;
                for tick in 0..6 * fps {
                    let gain = if tick < fps * 2 {
                        1.
                    } else if tick < fps * 3 {
                        2.2
                    } else if tick < fps * 5 {
                        1.
                    } else {
                        0.
                    };
                    let level = amplitude * gain;
                    let frame = AnalysisFrame {
                        sequence: tick + 1,
                        mix_rms: level,
                        mix_peak: level * 1.3,
                        rms: [level; 2],
                        ..Default::default()
                    };
                    let time = now + std::time::Duration::from_secs_f64(tick as f64 / fps as f64);
                    follower.follow(&frame, time, Tuning::studio());
                    let drive = level * follower.gain(Mode::Punch);
                    assert!(drive.is_finite() && drive <= 0.521);
                    max_drive = max_drive.max(drive);
                    if tick == fps * 2 - 1 {
                        settled = drive;
                    }
                    if gain == 0. {
                        assert_eq!(drive, 0.);
                    }
                }
                assert!((settled - 0.15).abs() < 0.015);
                assert!(
                    max_drive > settled * 1.5,
                    "transients should pop at {fps} Hz for {amplitude}: {max_drive}"
                );
                final_outputs.push(max_drive);
                assert_eq!(follower.reference, 0.);
            }
        }
        assert!(
            final_outputs
                .iter()
                .all(|v| (*v - final_outputs[0]).abs() < 0.12)
        );
    }

    #[test]
    fn cached_visual_buffers_are_reused_without_retaining_stale_modulation() {
        let mut pane = ModulePane::new(ModuleKind::Flux);
        let mut capture = crate::analysis::test_audio_frame(&[(65., 0.01), (600., 0.012)]);
        pane.ingest_input(&[], &capture);
        let first = pane.visual_frame(&capture);
        let original = capture.bins.clone();
        capture.signals = Some(Arc::new(crate::signals::Snapshot::default()));
        let second = pane.visual_frame(&capture);
        assert!(Arc::ptr_eq(&first.bins, &second.bins));
        assert!(!Arc::ptr_eq(&second.bins, &original));
        assert!(Arc::ptr_eq(
            second.signals.as_ref().unwrap(),
            capture.signals.as_ref().unwrap()
        ));
        assert!(
            pane.dynamics
                .scaled_frame
                .as_ref()
                .unwrap()
                .output
                .signals
                .is_none()
        );
        assert!(
            (second.features.as_ref().unwrap().band(30., 140.)
                - capture.features.as_ref().unwrap().band(30., 140.) * pane.visual_gain())
            .abs()
                < 1e-6
        );
        pane.response = Mode::Direct;
        assert!(Arc::ptr_eq(&pane.visual_frame(&capture).bins, &original));
        assert!(pane.dynamics.scaled_frame.is_none());
    }

    #[test]
    fn follower_limits_gain_and_releases_on_silence() {
        let mut follower = Follower::default();
        let now = Instant::now();
        let mut frame = AnalysisFrame {
            mix_rms: 0.001,
            ..Default::default()
        };
        follower.update(&frame, now);
        assert_eq!(follower.gain(Mode::Punch), 24.);
        frame.sequence += 1;
        frame.mix_rms = 0.8;
        follower.update(&frame, now + std::time::Duration::from_millis(10));
        assert!(follower.gain(Mode::Punch) * frame.mix_rms <= 0.481);
        frame.sequence += 1;
        frame.mix_rms = 0.;
        follower.update(&frame, now + std::time::Duration::from_secs(2));
        assert_eq!(follower.gain(Mode::Punch), 1.);
        assert_eq!(follower.reference, 0.);
    }

    #[test]
    fn transient_timing_sensitivity_and_trace_are_local_and_bounded() {
        let now = Instant::now();
        let mut fast = Follower::default();
        let mut slow = Follower::default();
        let delayed = Tuning {
            attack_ms: 100.,
            release_ms: 1000.,
            ..Tuning::default()
        };
        let mut frame = AnalysisFrame {
            mix_rms: 0.04,
            ..Default::default()
        };
        for i in 0..640 {
            frame.sequence = i;
            frame.mix_rms = if (1..=5).contains(&i) { 0.1 } else { 0.04 };
            let at = now + std::time::Duration::from_millis(i * 10);
            fast.follow(&frame, at, Tuning::default());
            slow.follow(&frame, at, delayed);
            if i == 1 {
                assert!(fast.accent > 0.95 && slow.accent < 0.1);
            }
            if i == 50 {
                assert!(fast.accent < 0.02 && slow.accent > 0.15);
            }
        }
        assert_eq!(fast.trace.len(), 512);
        let mut pane = ModulePane::new(ModuleKind::Tunnel);
        pane.tuning = Tuning {
            sensitivity: 1.5,
            ..delayed
        };
        let mut restored = ModulePane::new(ModuleKind::Tunnel);
        restored.restore(
            &serde_json::from_slice(&serde_json::to_vec(&pane.snapshot()).unwrap()).unwrap(),
        );
        assert_eq!(pane.tuning, restored.tuning);
        restored.ingest_input(&[], &frame);
        assert!((restored.visual_frame(&frame).mix_rms - 0.225).abs() < 0.0001);
        restored.response = Mode::Direct;
        assert_eq!(restored.visual_frame(&frame).mix_rms, frame.mix_rms);
    }
    #[test]
    fn quiet_and_loud_music_match_without_changing_capture_or_meters() {
        let now = Instant::now();
        for level in [0.008, 0.24] {
            let mut pane = ModulePane::new(ModuleKind::Filament);
            let mut frame = AnalysisFrame {
                mix_rms: level,
                ..Default::default()
            };
            pane.ingest_input(&[], &frame);
            assert!((pane.visual_frame(&frame).mix_rms - 0.15).abs() < 1e-5);
            assert_eq!(frame.mix_rms, level);
            pane.kind = ModuleKind::Spectrum;
            assert_eq!(pane.visual_frame(&frame).mix_rms, level);
            pane.kind = ModuleKind::Filament;
            frame.mix_rms *= 2.;
            frame.sequence += 1;
            pane.dynamics.follow(
                &frame,
                now + std::time::Duration::from_millis(20),
                pane.tuning,
            );
            assert!(pane.visual_gain() > pane.dynamics.gain(Mode::Balanced));
            pane.response = Mode::Direct;
            assert_eq!(pane.visual_gain(), 1.);
        }
    }
}

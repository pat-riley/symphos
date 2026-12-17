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
            Milkdrop | External => Palette::Theme,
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
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Tuning {
    sensitivity: f32,
    attack_ms: f32,
    release_ms: f32,
}
impl Default for Tuning {
    fn default() -> Self {
        Self {
            sensitivity: 1.,
            attack_ms: 0.,
            release_ms: 95.,
        }
    }
}
impl Tuning {
    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub(super) fn bounded(self) -> Self {
        Self {
            sensitivity: self.sensitivity.clamp(0.05, 4.),
            attack_ms: self.attack_ms.clamp(0., 250.),
            release_ms: self.release_ms.clamp(10., 1500.),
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
    trace: std::collections::VecDeque<Sample>,
}
struct Sample {
    at: Instant,
    input: f32,
    punch: f32,
    balanced: f32,
    onset: f32,
}
impl Follower {
    #[cfg(test)]
    fn update(&mut self, frame: &AnalysisFrame, now: Instant) {
        self.follow(frame, now, Tuning::default());
    }
    pub(super) fn follow(&mut self, frame: &AnalysisFrame, now: Instant, tuning: Tuning) {
        if self.last.is_some_and(|(seq, _)| seq == frame.sequence) {
            return;
        }
        let elapsed = self
            .last
            .replace((frame.sequence, now))
            .map_or(0., |(_, time)| {
                now.saturating_duration_since(time).as_secs_f32()
            });
        let onset = self.detect(frame, elapsed, tuning);
        if self.trace.len() >= 512 {
            self.trace.pop_front();
        }
        self.trace.push_back(Sample {
            at: now,
            input: self.level,
            punch: self.gain(Mode::Punch),
            balanced: self.gain(Mode::Balanced),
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
    fn gain(&self, mode: Mode) -> f32 {
        if self.reference == 0. || self.silence > 0. || mode == Mode::Direct {
            return 1.;
        }
        let target = if mode == Mode::Punch {
            0.15 + 0.11 * self.accent
        } else {
            0.105
        };
        // Cap the boost when a loud track abruptly follows a very quiet one.
        (target / self.reference)
            .min(0.48 / self.level)
            .clamp(0.25, 24.)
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
                    "Match the source level and accent sudden attacks.",
                ),
                (
                    Mode::Balanced,
                    "Balanced",
                    "Match quiet and loud sources with a gentler response.",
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
                        ui.selectable_value(&mut self.response, mode, label)
                            .on_hover_text(help);
                    }
                });
        });
    }
    pub(crate) fn tune_response(&mut self, ui: &mut egui::Ui) {
        if !self.kind.has_response() || self.response == Mode::Direct {
            return;
        }
        ui.collapsing("Fine-tune response", |ui| {
            let punch = self.response == Mode::Punch;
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
                punch: gain,
                balanced,
                onset,
            } in &self.dynamics.trace
            {
                let x = r.right() - now.saturating_duration_since(t).as_secs_f32() * r.width() / 2.;
                if x < r.left() {
                    continue;
                }
                let drive = input * self.tuning.sensitivity * if punch { gain } else { balanced };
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
            if punch {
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
                *tuning = Tuning::default();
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
            return frame;
        }
        frame.mix_peak *= gain;
        frame.mix_rms *= gain;
        frame.rms = frame.rms.map(|x| x * gain);
        frame.peak = frame.peak.map(|x| x * gain);
        let db = 20. * gain.log10();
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
            Some(Arc::new(crate::modulation::AudioFeatures::new(
                &frame.bins,
                frame.mix_rms,
                frame.rms,
            )))
        } else {
            None
        };
        if matches!(
            self.kind,
            ModuleKind::Orbital | ModuleKind::Milkdrop | ModuleKind::Rings
        ) {
            for band in Arc::make_mut(&mut frame.log_bands) {
                if band.dbfs > -120. {
                    band.dbfs += db;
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
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
            sensitivity: 1.,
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
            pane.dynamics
                .update(&frame, now + std::time::Duration::from_millis(20));
            assert!(pane.visual_gain() > pane.dynamics.gain(Mode::Balanced));
            pane.response = Mode::Direct;
            assert_eq!(pane.visual_gain(), 1.);
        }
    }
}

//! Spectrum display ballistics. All targets come from calibrated FFT magnitudes.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Timing {
    #[default]
    Classic,
    Timed,
    Instant,
}

impl Timing {
    fn label(self) -> &'static str {
        match self {
            Self::Classic => "Peak & decay",
            Self::Timed => "Rise & fall times",
            Self::Instant => "Instant",
        }
    }
}

#[derive(symphos_motion::ClipMotion, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct BandResponse {
    timing: Timing,
    rise_ms: f32,
    fall_ms: f32,
    interpolate: bool,
}

impl Default for BandResponse {
    fn default() -> Self {
        Self {
            timing: Timing::Classic,
            rise_ms: 18.0,
            fall_ms: 180.0,
            interpolate: false,
        }
    }
}

impl BandResponse {
    pub(super) fn smooth() -> Self {
        Self {
            timing: Timing::Timed,
            rise_ms: 42.0,
            fall_ms: 210.0,
            interpolate: true,
        }
    }

    pub(super) fn controls(&mut self, ui: &mut egui::Ui, settings: &mut FrequencySettings) {
        super::super::property_row(ui, "Response", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (label, preset) in [
                    ("Smooth", Self::smooth()),
                    (
                        "Fast",
                        Self {
                            rise_ms: 12.0,
                            fall_ms: 95.0,
                            ..Self::smooth()
                        },
                    ),
                    ("Classic", Self::default()),
                ] {
                    ui.selectable_value(self, preset, label);
                }
            });
        });
        super::super::property_row(ui, "Motion", |ui| {
            super::super::properties_combo("spectrum-timing", ui.available_width(), 3)
                .selected_text(self.timing.label())
                .show_ui(ui, |ui| {
                    for mode in [Timing::Classic, Timing::Timed, Timing::Instant] {
                        ui.selectable_value(&mut self.timing, mode, mode.label());
                    }
                });
        });
        match self.timing {
            Timing::Classic => settings.time_controls(ui),
            Timing::Timed => {
                ui.add(crate::parameter::Parameter::new(&mut self.rise_ms, 0.0..=500.0, 42.0)
                    .key("band_response.rise_ms").bounds(0.0..=2000.0).text("Rise ms"))
                    .help_text("Time constant for rising bar levels. Zero follows the measured FFT level immediately.");
                ui.add(crate::parameter::Parameter::new(&mut self.fall_ms, 0.0..=1500.0, 210.0)
                    .key("band_response.fall_ms").bounds(0.0..=5000.0).text("Fall ms"))
                    .help_text("Time constant for falling bar levels. Longer times retain more of the recent sound.");
            }
            Timing::Instant => {
                ui.small("Follow each FFT update directly.");
            }
        }
        ui.add_enabled_ui(self.timing != Timing::Instant, |ui| {
            super::super::property_row(ui, "Smooth between frames", |ui| {
                ui.checkbox(&mut self.interpolate, "")
                    .help_text("Continue the rise or fall between FFT updates for smoother animation, while using the latest measured target.");
            });
        });
    }

    fn advance(&self, level: f32, target: f32, dt: f32, settings: &FrequencySettings) -> f32 {
        match self.timing {
            Timing::Instant => target,
            Timing::Classic => {
                if target > level {
                    let attack = 1.0 - settings.smoothing.powf(dt * 60.0);
                    level + (target - level) * attack
                } else {
                    (level - settings.decay * dt).max(target)
                }
            }
            Timing::Timed => {
                let ms = if target > level {
                    self.rise_ms
                } else {
                    self.fall_ms
                };
                if ms <= 0.0 {
                    target
                } else {
                    level + (target - level) * -(-dt * 1000.0 / ms).exp_m1()
                }
            }
        }
    }
}

pub(super) fn same_mapping(a: &FrequencySettings, b: &FrequencySettings) -> bool {
    a.logarithmic == b.logarithmic
        && a.min_hz == b.min_hz
        && a.max_hz == b.max_hz
        && a.gain == b.gain
        && a.frequency_smoothing == b.frequency_smoothing
}

pub(super) struct SpectrumData {
    pub settings: FrequencySettings,
    pub levels: Vec<f32>,
    targets: Vec<f32>,
    sequence: Option<u64>,
    last_update: Option<Instant>,
    mapping: Option<(FrequencySettings, BandAggregation, u32, usize)>,
    response: Option<BandResponse>,
}

impl Default for SpectrumData {
    fn default() -> Self {
        Self {
            settings: FrequencySettings::default(),
            levels: vec![-120.0; BANDS],
            targets: vec![-120.0; BANDS],
            sequence: None,
            last_update: None,
            mapping: None,
            response: None,
        }
    }
}

impl SpectrumData {
    pub(super) fn clear(&mut self) {
        self.levels.fill(-120.0);
        self.targets.fill(-120.0);
        self.sequence = None;
        self.last_update = None;
        self.mapping = None;
        self.response = None;
    }

    /// Returns whether the displayed frequency intervals changed, which also
    /// invalidates peak markers. A frozen capture is sampled without ballistics.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn update(
        &mut self,
        frame: &AnalysisFrame,
        now: Instant,
        count: usize,
        aggregation: BandAggregation,
        response: &BandResponse,
        frozen: bool,
        live: bool,
    ) -> bool {
        let count = count.clamp(12, MAX_BANDS);
        let format_changed = self
            .mapping
            .as_ref()
            .is_none_or(|(_, _, rate, fft)| *rate != frame.sample_rate || *fft != frame.fft_size);
        let remapped = self.mapping.as_ref().is_some_and(|(old, method, _, _)| {
            !same_mapping(old, &self.settings)
                || *method != aggregation
                || self.levels.len() != count
        });
        let reset = format_changed || remapped || self.levels.len() != count;
        let timing_changed = self
            .response
            .as_ref()
            .is_some_and(|old| old.timing != response.timing);
        if reset {
            self.clear();
            self.levels.resize(count, -120.0);
            self.targets.resize(count, -120.0);
            self.mapping = Some((
                self.settings.clone(),
                aggregation,
                frame.sample_rate,
                frame.fft_size,
            ));
        }
        if !live || frame.bins.is_empty() {
            self.last_update = None;
            return reset;
        }
        self.response = Some(response.clone());
        let fresh = self.sequence != Some(frame.sequence);
        if fresh {
            sample_bands(
                &self.settings,
                frame.bins.len(),
                |i| frame.bins[i].magnitude,
                frame.sample_rate,
                frame.fft_size,
                frame.sample_rate,
                aggregation,
                &mut self.targets,
            );
            self.sequence = Some(frame.sequence);
        }
        if fresh || timing_changed || (!frozen && response.interpolate) {
            let dt = self
                .last_update
                .map_or(1.0 / 60.0, |last| {
                    now.saturating_duration_since(last).as_secs_f32()
                })
                .min(0.25);
            self.last_update = Some(now);
            if remapped || (frozen && reset) || response.timing == Timing::Instant {
                self.levels.copy_from_slice(&self.targets);
            } else {
                for (level, &target) in self.levels.iter_mut().zip(&self.targets) {
                    *level = response.advance(*level, target, dt, &self.settings);
                }
            }
        }
        reset
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_bars_ease_into_the_measured_target_between_fft_frames() {
        let mut data = SpectrumData::default();
        let response = Spectrum::default().band_response;
        let frame = crate::analysis::test_audio_frame(&[(1500.0, 0.5)]);
        let now = Instant::now();
        let mut prev = -120.0;
        for tick in 0..60 {
            data.update(
                &frame,
                now + Duration::from_millis(tick * 10),
                BANDS,
                BandAggregation::Peak,
                &response,
                false,
                true,
            );
            let level = data.levels.iter().copied().fold(-120.0, f32::max);
            assert!(level >= prev && level - prev < 40.0);
            if tick == 1 {
                assert!(level > prev);
            }
            prev = level;
        }
        assert!((prev + 6.02).abs() < 0.1);
    }

    #[test]
    fn classic_spectrum_matches_legacy_fft_levels_and_ballistics() {
        let mut data = SpectrumData::default();
        let mut legacy = crate::modules::frequency::FrequencyData::default();
        let start = Instant::now();
        for tick in 1..=30 {
            let mut frame = crate::analysis::test_audio_frame(&[(440.0, 0.15), (5000.0, 0.03)]);
            frame.sequence = tick;
            if tick > 15 {
                for bin in std::sync::Arc::make_mut(&mut frame.bins) {
                    bin.magnitude *= 0.1;
                }
            }
            let now = start + Duration::from_millis(tick * 17);
            legacy.update(&frame, now);
            data.update(
                &frame,
                now,
                BANDS,
                BandAggregation::Peak,
                &BandResponse::default(),
                false,
                true,
            );
            assert_eq!(data.levels.as_slice(), &legacy.levels);
        }
    }

    #[test]
    fn resizing_bands_reprocesses_retained_capture_and_preserves_levels() {
        let mut data = SpectrumData::default();
        let mut frame = crate::analysis::test_audio_frame(&[(440.0, 0.3)]);
        frame.sequence = 1;
        data.settings.smoothing = 0.0;
        let start = Instant::now();
        let mut response = BandResponse::default();
        for count in [96, 12, 256, 48] {
            assert!(data.update(
                &frame,
                start,
                count,
                BandAggregation::Peak,
                &response,
                true,
                true
            ));
            assert_eq!(data.levels.len(), count);
            let mut expected = vec![0.0; count];
            sample_bands(
                &data.settings,
                frame.bins.len(),
                |i| frame.bins[i].magnitude,
                frame.sample_rate,
                frame.fft_size,
                frame.sample_rate,
                BandAggregation::Peak,
                &mut expected,
            );
            assert_eq!(data.levels, expected);
        }
        response.timing = Timing::Timed;
        response.interpolate = true;
        frame.sequence += 1;
        for bin in std::sync::Arc::make_mut(&mut frame.bins) {
            bin.magnitude *= 0.1;
        }
        let time = start + Duration::from_millis(10);
        data.update(
            &frame,
            time,
            48,
            BandAggregation::Peak,
            &response,
            false,
            true,
        );
        let previous = data.levels.clone();
        data.update(
            &frame,
            time + Duration::from_millis(20),
            48,
            BandAggregation::Peak,
            &response,
            false,
            true,
        );
        assert_ne!(data.levels, previous);
        let frozen = data.levels.clone();
        data.update(
            &frame,
            time + Duration::from_millis(50),
            48,
            BandAggregation::Peak,
            &response,
            true,
            true,
        );
        assert_eq!(data.levels, frozen);
        response.timing = Timing::Instant;
        data.update(
            &frame,
            time + Duration::from_millis(50),
            48,
            BandAggregation::Peak,
            &response,
            true,
            true,
        );
        assert_eq!(data.levels, data.targets);
    }

    #[test]
    fn timing_modes_follow_measured_targets_and_are_time_based() {
        let settings = FrequencySettings::default();
        let response = BandResponse::default();
        assert!((response.advance(-120.0, -20.0, 1.0 / 60.0, &settings) + 58.0).abs() < 0.001);
        assert!((response.advance(-20.0, -80.0, 0.1, &settings) + 27.8).abs() < 0.001);
        let timed = BandResponse {
            timing: Timing::Timed,
            rise_ms: 80.0,
            fall_ms: 200.0,
            ..Default::default()
        };
        for (start, target) in [(-120.0, -10.0), (-10.0, -120.0)] {
            let single = timed.advance(start, target, 0.2, &settings);
            let steps = (0..12).fold(start, |level, _| {
                timed.advance(level, target, 0.2 / 12.0, &settings)
            });
            assert!((single - steps).abs() < 0.001);
        }
        let instant = BandResponse {
            timing: Timing::Instant,
            ..Default::default()
        };
        assert_eq!(instant.advance(-120.0, -20.0, 0.0, &settings), -20.0);
        assert_eq!(instant.advance(-20.0, -120.0, 0.0, &settings), -120.0);
    }
}

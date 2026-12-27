use std::time::{Duration, Instant};
mod appearance;
mod raster;
mod response;
use appearance::Appearance;
use response::{BandResponse, SpectrumData};

use eframe::egui::{self, Pos2, Rect, Sense, Stroke, Vec2};

use super::{
    ModuleRenderState, Palette, TraceStyle,
    frequency::{BANDS, BandAggregation, FrequencySettings, MAX_BANDS, sample_bands},
    label, mix, settings_panel,
};
use crate::help::HoverHelp;
use crate::{analysis::AnalysisFrame, theme::AppTheme};

pub struct Spectrum {
    data: SpectrumData,
    band_count: usize,
    aggregation: BandAggregation,
    band_response: BandResponse,
    reference: Option<ReferenceSpectrum>,
    pinned: Option<FrequencyPin>,
    peak_hold: bool,
    hold_seconds: f32,
    peak_falloff: f32,
    infinite_hold: bool,
    peaks: Vec<f32>,
    peak_times: Vec<Option<Instant>>,
    last_peak_update: Option<Instant>,
    style: TraceStyle,
    bar_gap: f32,
    thickness: f32,
    fill_opacity: f32,
    palette: Palette,
    contrast: f32,
    grid: bool,
    grid_detail: super::plot_grid::Settings,
    labels: bool,
    appearance: Appearance,
}

struct ReferenceSpectrum {
    magnitudes: Vec<f32>,
    sample_rate: u32,
    fft_size: usize,
    levels: Vec<f32>,
    processed_settings: FrequencySettings,
    aggregation: BandAggregation,
    processed_sample_rate: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FrequencyPin {
    frequency_hz: f32,
    dbfs: f32,
}

module_settings!(Spectrum, SpectrumSettings, {
frequency: super::frequency::FrequencySettings => data.settings,
#[serde(default = "default_band_count")] band_count: usize => band_count,
#[serde(default)] aggregation: BandAggregation => aggregation,
#[serde(default)] band_response: BandResponse => band_response,
peak_hold: bool => peak_hold,
hold_seconds: f32 => hold_seconds,
peak_falloff: f32 => peak_falloff,
infinite_hold: bool => infinite_hold,
style: TraceStyle => style,
bar_gap: f32 => bar_gap,
thickness: f32 => thickness,
fill_opacity: f32 => fill_opacity,
palette: Palette => palette,
contrast: f32 => contrast,
grid: bool => grid,
#[serde(default)] grid_detail: super::plot_grid::Settings => grid_detail,
labels: bool => labels,
#[serde(default)] appearance: Appearance => appearance,
});

fn default_band_count() -> usize {
    BANDS
}

impl Default for Spectrum {
    fn default() -> Self {
        Self {
            data: SpectrumData::default(),
            band_count: BANDS,
            aggregation: BandAggregation::Peak,
            band_response: BandResponse::smooth(),
            reference: None,
            pinned: None,
            peak_hold: false,
            hold_seconds: 1.0,
            peak_falloff: 18.0,
            infinite_hold: false,
            peaks: vec![-120.0; BANDS],
            peak_times: vec![None; BANDS],
            last_peak_update: None,
            style: TraceStyle::Bars,
            bar_gap: 15.0,
            thickness: 1.5,
            fill_opacity: 0.3,
            palette: Palette::Theme,
            contrast: 1.0,
            grid: true,
            grid_detail: Default::default(),
            labels: true,
            appearance: Appearance::default(),
        }
    }
}

impl Spectrum {
    pub fn reset_settings(&mut self) {
        let mut data = std::mem::take(&mut self.data);
        let reference = self.reference.take();
        data.settings = FrequencySettings::default();
        *self = Self {
            data,
            reference,
            ..Self::default()
        };
    }

    fn reset_peaks(&mut self) {
        self.peaks.resize(self.data.levels.len(), -120.0);
        self.peak_times.resize(self.data.levels.len(), None);
        self.peaks.fill(-120.0);
        self.peak_times.fill(None);
        self.last_peak_update = None;
    }

    pub fn clear(&mut self) {
        self.data.clear();
        self.reset_peaks();
        self.pinned = None;
    }

    pub fn clear_cursor(&mut self) {
        self.pinned = None;
    }

    fn capture_reference(&mut self, frame: &AnalysisFrame) {
        if frame.bins.is_empty() {
            return;
        }
        let magnitudes: Vec<_> = frame.bins.iter().map(|bin| bin.magnitude).collect();
        let mut levels = vec![-120.0; self.band_count.clamp(12, MAX_BANDS)];
        sample_bands(
            &self.data.settings,
            magnitudes.len(),
            |i| magnitudes[i],
            frame.sample_rate,
            frame.fft_size,
            frame.sample_rate,
            self.aggregation,
            &mut levels,
        );
        self.reference = Some(ReferenceSpectrum {
            magnitudes,
            sample_rate: frame.sample_rate,
            fft_size: frame.fft_size,
            levels,
            processed_settings: self.data.settings.clone(),
            aggregation: self.aggregation,
            processed_sample_rate: frame.sample_rate,
        });
    }

    fn refresh_reference(&mut self, display_sample_rate: u32) {
        let Some(reference) = &mut self.reference else {
            return;
        };
        let bands = self.band_count.clamp(12, MAX_BANDS);
        if !response::same_mapping(&reference.processed_settings, &self.data.settings)
            || reference.aggregation != self.aggregation
            || reference.levels.len() != bands
            || reference.processed_sample_rate != display_sample_rate
        {
            reference.levels.resize(bands, -120.0);
            sample_bands(
                &self.data.settings,
                reference.magnitudes.len(),
                |i| reference.magnitudes[i],
                reference.sample_rate,
                reference.fft_size,
                display_sample_rate,
                self.aggregation,
                &mut reference.levels,
            );
            reference.processed_settings = self.data.settings.clone();
            reference.aggregation = self.aggregation;
            reference.processed_sample_rate = display_sample_rate;
        }
    }

    fn measurement_at(
        settings: &FrequencySettings,
        levels: &[f32],
        fraction: f32,
        sample_rate: u32,
    ) -> FrequencyPin {
        let fraction = fraction.clamp(0.0, 0.999);
        let index = ((fraction * levels.len() as f32) as usize).min(levels.len() - 1);
        FrequencyPin {
            frequency_hz: settings.frequency(fraction, sample_rate),
            dbfs: levels[index],
        }
    }

    pub fn controls(&mut self, ui: &mut egui::Ui, frame: &AnalysisFrame) {
        settings_panel(ui, "Frequency Range", |ui| {
            self.data.settings.range_controls(ui)
        });
        settings_panel(ui, "Signal Response", |ui| {
            super::settings_group(ui, "Band response", |ui| {
                self.band_response.controls(ui, &mut self.data.settings);
            });
            self.data.settings.frequency_smoothing_controls(ui);
            super::settings_group(ui, "Display level", |ui| {
                self.data.settings.gain_control(ui);
                self.data.settings.level_controls(ui);
            });
        });
        settings_panel(ui, "Appearance", |ui| {
            super::settings_group(ui, "Starting look", |ui| self.look_controls(ui));
            super::settings_group(ui, "Trace", |ui| {
                self.style.controls(ui, true);
                ui.add(crate::parameter::Parameter::new(&mut self.band_count, 12..=MAX_BANDS, BANDS)
                    .key("band_count").text("Frequency bands"))
                    .help_text("Number of measured bands across the visible frequency range. Higher counts reveal narrower detail where the FFT resolution allows.");
                super::property_row(ui, "Band measurement", |ui| {
                    super::properties_combo("spectrum-aggregation", ui.available_width(), BandAggregation::ALL.len())
                        .selected_text(self.aggregation.label()).show_ui(ui, |ui| {
                            for mode in BandAggregation::ALL {
                                ui.selectable_value(&mut self.aggregation, mode, mode.label())
                                    .help_text(match mode {
                                        BandAggregation::Peak => "Highest FFT magnitude in each band. Preserves narrow tonal peaks.",
                                        BandAggregation::MeanPower => "Root mean square of the bin magnitudes within a band, expressed in dBFS.",
                                        BandAggregation::MeanMagnitude => "Arithmetic mean of FFT magnitudes in each band, expressed in dBFS.",
                                    });
                            }
                        });
                });
                if self.style == TraceStyle::Bars {
                    ui.add(
                        crate::parameter::Parameter::new(&mut self.bar_gap, 0.0..=90.0, 15.0)
                            .key("bar_gap")
                            .text("Gap %"),
                    )
                    .help_text(
                        "Space between bars as a percentage of each frequency band's width.",
                    );
                } else {
                    ui.add(
                        crate::parameter::Parameter::new(&mut self.thickness, 0.5..=4.0, 1.5)
                            .key("thickness")
                            .bounds(0.1..=20.0)
                            .text("Line px"),
                    )
                    .help_text("Trace outline thickness in screen pixels.");
                }
                if self.style == TraceStyle::Filled {
                    ui.add(
                        crate::parameter::Parameter::new(&mut self.fill_opacity, 0.05..=1.0, 0.3)
                            .key("fill_opacity")
                            .bounds(0.0..=1.0)
                            .text("Fill opacity"),
                    )
                    .help_text("Opacity of the filled area beneath the spectrum.");
                }
            });
            super::settings_group(ui, "Texture & light", |ui| {
                self.appearance.controls(ui, self.style == TraceStyle::Bars);
            });
            super::settings_group(ui, "Color", |ui| {
                self.palette.controls(ui);
                self.palette.contrast_controls(ui, &mut self.contrast);
            });
            super::settings_group_with_default(ui, "Reference", false, |ui| {
                let capture = if self.reference.is_some() {
                    "Replace live reference"
                } else {
                    "Capture live reference"
                };
                if ui
                    .add_enabled(!frame.bins.is_empty(), egui::Button::new(capture))
                    .help_text("Capture the current spectrum as a fixed comparison while live analysis continues.")
                    .clicked()
                {
                    self.capture_reference(frame);
                }
                if ui
                    .add_enabled(
                        self.reference.is_some(),
                        egui::Button::new("Clear reference"),
                    )
                    .help_text("Remove only the captured comparison trace.")
                    .clicked()
                {
                    self.reference = None;
                }
            });
            super::settings_group_with_default(ui, "Peak behavior", false, |ui| {
                if ui.checkbox(&mut self.peak_hold, "Peak hold")
                .help_text("Track recent maxima above the live trace. Starts a fresh measurement when enabled.").changed() {
                self.reset_peaks();
            }
                ui.add_enabled_ui(self.peak_hold, |ui| {
                crate::modules::toggle_row(ui,&mut self.infinite_hold,"Hold indefinitely")
                    .help_text("Keep each band's highest level until Reset peaks. Disables timed release.");
                ui.add_enabled_ui(!self.infinite_hold, |ui| {
                    ui.add(crate::parameter::Parameter::new(&mut self.hold_seconds, 0.0..=10.0, 1.0).key("hold_seconds").bounds(0.0..=60.0).text("Hold s"))
                        .help_text("Time to retain each peak before it starts falling. Zero begins release immediately.");
                    ui.add(crate::parameter::Parameter::new(&mut self.peak_falloff, 1.0..=96.0, 18.0).key("peak_falloff").bounds(0.0..=240.0).text("Fall dB/s"))
                        .help_text("Peak-marker release speed, independent of the live spectrum's decay.");
                });
                if ui.small_button("Reset peaks").help_text("Clear only the peak markers, without resetting the trace or settings.").clicked() {
                    self.reset_peaks();
                }
            });
            });
            super::settings_group_with_default(ui, "Peak marker style", false, |ui| {
                if self.peak_hold {
                    self.appearance
                        .peak_controls(ui, self.style == TraceStyle::Bars);
                }
            });
            self.data.settings.label_controls(ui);
            super::settings_group(ui, "Guides", |ui| {
                crate::modules::toggle_row(ui, &mut self.grid, "Grid")
                    .help_text("Show frequency and dB reference lines.");
                self.grid_detail
                    .controls(ui, self.grid, "Frequency divisions", "Level divisions");
                crate::modules::toggle_row(ui, &mut self.labels, "Axis labels").help_text(
                    "Show dB and frequency labels. Musical labels can replace Hz with note names.",
                );
                if ui
                    .add_enabled(
                        self.pinned.is_some(),
                        egui::Button::new("Clear pinned measurement"),
                    )
                    .help_text("Remove the pane-local measurement crosshair.")
                    .clicked()
                {
                    self.pinned = None;
                }
            });
        });
    }

    fn update_peaks(&mut self, now: Instant) {
        let previous = self.last_peak_update.unwrap_or(now);
        for i in 0..self.data.levels.len() {
            let level = self.data.levels[i];
            if level >= self.peaks[i] {
                self.peaks[i] = level;
                self.peak_times[i] = Some(now);
            } else if !self.infinite_hold {
                let held_until = self.peak_times[i].unwrap_or(now)
                    + Duration::from_secs_f32(self.hold_seconds.clamp(0.0, 60.0));
                let elapsed = now
                    .saturating_duration_since(previous.max(held_until))
                    .as_secs_f32();
                self.peaks[i] =
                    (self.peaks[i] - elapsed * self.peak_falloff.clamp(0.0, 240.0)).max(level);
            }
        }
        self.last_peak_update = Some(now);
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        frame: &AnalysisFrame,
        theme: &AppTheme,
        now: Instant,
        render_state: ModuleRenderState,
    ) {
        let ModuleRenderState { live, frozen } = render_state;
        if self.data.update(
            frame,
            now,
            self.band_count,
            self.aggregation,
            &self.band_response,
            frozen,
            live,
        ) {
            self.reset_peaks();
        }
        if live && self.peak_hold {
            self.update_peaks(now);
        }
        self.refresh_reference(frame.sample_rate);
        let painter = ui.painter_at(rect);
        if self.appearance.black_background
            && ui
                .data(|d| {
                    d.get_temp::<crate::background::Background>(egui::Id::new(
                        crate::background::CONTEXT,
                    ))
                })
                .is_none()
        {
            painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
        }
        let plot = Rect::from_min_max(
            rect.min + Vec2::new(if self.labels { 36.0 } else { 10.0 }, 12.0),
            rect.max - Vec2::new(12.0, if self.labels { 24.0 } else { 10.0 }),
        );
        if !plot.is_positive() {
            return;
        }
        let settings = &self.data.settings;
        if self.grid {
            self.grid_detail.paint(&painter, plot, theme);
        }
        if self.labels && self.grid_detail.y_labels {
            for t in self.grid_detail.label_ticks(false, plot.height()) {
                super::plot_grid::axis_label(
                    &painter,
                    Pos2::new(plot.left() - 6.0, plot.bottom() - t * plot.height()),
                    egui::Align2::RIGHT_CENTER,
                    format!(
                        "{:.0}",
                        settings.floor + t * (settings.ceiling - settings.floor)
                    ),
                    theme.muted,
                );
            }
        }
        let color = |level, height, frequency| {
            self.appearance
                .color(self.palette, level, height, frequency, self.contrast, theme)
        };
        if self.style == TraceStyle::Bars {
            raster::bars(
                &painter,
                plot,
                &self.data.levels,
                settings,
                &self.appearance,
                self.bar_gap,
                self.palette,
                self.contrast,
                theme,
                live,
            );
        }
        let bands = self.data.levels.len();
        let band_width = plot.width() / bands as f32;
        let mut points = Vec::with_capacity(bands);
        let mut peak_points = Vec::with_capacity(bands);
        for (i, db) in self.data.levels.iter().enumerate() {
            let x = plot.left() + (i as f32 + 0.5) * band_width;
            let width = band_width * (1.0 - self.bar_gap / 100.0);
            let intensity = if live { settings.intensity(*db) } else { 0.0 };
            let point = Pos2::new(x, plot.bottom() - intensity * plot.height());
            points.push(point);
            if self.peak_hold && live {
                let y = plot.bottom() - settings.intensity(self.peaks[i]) * plot.height();
                peak_points.push(Pos2::new(x, y));
                if self.style == TraceStyle::Bars {
                    let tint = if self.appearance.white_peaks {
                        theme.foreground
                    } else {
                        color(
                            settings.intensity(self.peaks[i]),
                            settings.intensity(self.peaks[i]),
                            (i as f32 + 0.5) / bands as f32,
                        )
                    };
                    self.appearance.draw_peak(
                        &painter.with_clip_rect(plot.intersect(painter.clip_rect())),
                        x,
                        y,
                        width,
                        tint,
                    );
                }
            }
        }
        if self.style != TraceStyle::Bars {
            // Per-segment color follows actual dB intensity for every palette.
            for (index, pair) in points.windows(2).enumerate() {
                let intensity = (plot.bottom() - (pair[0].y + pair[1].y) * 0.5) / plot.height();
                let frequency = (index as f32 + 1.0) / bands as f32;
                let tint = color(intensity, intensity, frequency);
                if self.style == TraceStyle::Filled {
                    let mut fill = egui::Mesh::default();
                    let a = ((plot.bottom() - pair[0].y) / plot.height()).clamp(0.0, 1.0);
                    let b = ((plot.bottom() - pair[1].y) / plot.height()).clamp(0.0, 1.0);
                    raster::quad(
                        &mut fill,
                        [
                            pair[0],
                            pair[1],
                            Pos2::new(pair[1].x, plot.bottom()),
                            Pos2::new(pair[0].x, plot.bottom()),
                        ],
                        [
                            color(intensity, a, frequency).gamma_multiply(self.fill_opacity),
                            color(intensity, b, frequency).gamma_multiply(self.fill_opacity),
                            color(intensity, 0.0, frequency).gamma_multiply(self.fill_opacity),
                            color(intensity, 0.0, frequency).gamma_multiply(self.fill_opacity),
                        ],
                    );
                    painter.add(egui::Shape::mesh(fill));
                }
                if self.appearance.glow > 0.0 {
                    painter.line_segment(
                        [pair[0], pair[1]],
                        Stroke::new(
                            self.thickness + 5.0,
                            tint.gamma_multiply(self.appearance.glow.clamp(0.0, 1.0) * 0.16),
                        ),
                    );
                }
                painter.line_segment([pair[0], pair[1]], Stroke::new(self.thickness, tint));
            }
            if peak_points.len() > 1 {
                for (index, pair) in peak_points.windows(2).enumerate() {
                    let height = ((plot.bottom() - (pair[0].y + pair[1].y) * 0.5) / plot.height())
                        .clamp(0.0, 1.0);
                    let tint = if self.appearance.white_peaks {
                        theme.foreground
                    } else {
                        color(height, height, (index as f32 + 1.0) / bands as f32)
                    };
                    painter.line_segment([pair[0], pair[1]], Stroke::new(1.0, tint));
                }
            }
        }
        if let Some(reference) = &self.reference {
            let points: Vec<_> = reference
                .levels
                .iter()
                .enumerate()
                .map(|(index, db)| {
                    Pos2::new(
                        plot.left() + (index as f32 + 0.5) * band_width,
                        plot.bottom() - settings.intensity(*db) * plot.height(),
                    )
                })
                .collect();
            painter.add(egui::Shape::line(
                points,
                Stroke::new(1.5, theme.foreground.gamma_multiply(0.65)),
            ));
        }
        if self.labels && self.grid_detail.x_labels {
            for t in self.grid_detail.label_ticks(true, plot.width()) {
                let align = if t == 0.0 {
                    egui::Align2::LEFT_TOP
                } else if t == 1.0 {
                    egui::Align2::RIGHT_TOP
                } else {
                    egui::Align2::CENTER_TOP
                };
                super::plot_grid::axis_label(
                    &painter,
                    Pos2::new(plot.left() + t * plot.width(), plot.bottom() + 7.0),
                    align,
                    settings.axis_label(t, frame.sample_rate),
                    theme.muted,
                );
            }
        }
        if frozen && let Some(pin) = self.pinned {
            let fraction = settings.fraction_for_frequency(pin.frequency_hz, frame.sample_rate);
            let x = plot.left() + fraction * plot.width();
            let y = plot.bottom() - settings.intensity(pin.dbfs) * plot.height();
            let stroke = Stroke::new(1.0, theme.warning);
            painter.line_segment(
                [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                stroke,
            );
            label(
                &painter,
                Pos2::new(
                    (x + 5.0).min(plot.right() - 80.0),
                    (y - 16.0).max(plot.top()),
                ),
                format!(
                    "{} · {:.1} dBFS",
                    settings.label_frequency(pin.frequency_hz),
                    pin.dbfs
                ),
                theme.warning,
            );
        }
        let response = ui.interact(plot, ui.id().with("spectrum-measure"), Sense::click());
        if frozen
            && response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let fraction = ((pointer.x - plot.left()) / plot.width()).clamp(0.0, 0.999);
            self.pinned = Some(Self::measurement_at(
                settings,
                &self.data.levels,
                fraction,
                frame.sample_rate,
            ));
        }
        if let Some(pointer) = response.hover_pos() {
            let t = ((pointer.x - plot.left()) / plot.width()).clamp(0.0, 0.999);
            let index = ((t * bands as f32) as usize).min(bands - 1);
            let action = if frozen { " · click to pin" } else { "" };
            response.help_text(format!(
                "{} · {:.1} dBFS{action}",
                settings.label_frequency(settings.frequency(t, frame.sample_rate)),
                self.data.levels[index]
            ));
        }
    }
}

module_palette!(Spectrum, palette);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_spectrum_defaults_and_configurable_bands_roundtrip() {
        let mut value = serde_json::to_value(Spectrum::default().settings_snapshot()).unwrap();
        for field in ["band_count", "aggregation", "band_response"] {
            value.as_object_mut().unwrap().remove(field);
        }
        let legacy: SpectrumSettings = serde_json::from_value(value).unwrap();
        assert_eq!(legacy.band_response, BandResponse::default());
        assert_eq!(Spectrum::default().band_response, BandResponse::smooth());
        let spectrum = Spectrum {
            band_count: 192,
            aggregation: BandAggregation::MeanPower,
            ..Default::default()
        };
        let mut saved = serde_json::to_value(spectrum.settings_snapshot()).unwrap();
        saved["band_response"]["timing"] = "Timed".into();
        saved["band_response"]["rise_ms"] = 50.0.into();
        saved["band_response"]["fall_ms"] = 250.0.into();
        saved["band_response"]["interpolate"] = true.into();
        let decoded: SpectrumSettings = serde_json::from_value(saved).unwrap();
        let mut restored = Spectrum::default();
        restored.apply_settings(&decoded);
        assert_eq!(decoded, restored.settings_snapshot());
        let mut frame = crate::analysis::test_audio_frame(&[(440.0, 0.3)]);
        frame.sequence = 1;
        restored.capture_reference(&frame);
        assert_eq!(restored.reference.as_ref().unwrap().levels.len(), 192);
        restored.band_count = 24;
        restored.refresh_reference(frame.sample_rate);
        assert_eq!(restored.reference.as_ref().unwrap().levels.len(), 24);
    }

    #[test]
    fn frozen_spectrum_reprocesses_gain_without_waiting_for_a_new_frame() {
        let context = egui::Context::default();
        let mut spectrum = Spectrum::default();
        let now = Instant::now();
        let frame = AnalysisFrame {
            sequence: 1,
            fft_size: 512,
            bins: vec![
                crate::analysis::FrequencyBin {
                    magnitude: 0.1,
                    ..Default::default()
                };
                257
            ]
            .into(),
            ..AnalysisFrame::default()
        };
        let render = |spectrum: &mut Spectrum| {
            let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                spectrum.draw(
                    ui,
                    Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 300.0)),
                    &frame,
                    &AppTheme::default(),
                    now,
                    ModuleRenderState {
                        live: true,
                        frozen: false,
                    },
                );
            });
            output.textures_delta.clear();
        };
        render(&mut spectrum);
        spectrum.data.settings.gain = 6.0;
        render(&mut spectrum);
        assert!(
            spectrum
                .data
                .levels
                .iter()
                .all(|db| (*db + 14.0).abs() < 0.01)
        );
        spectrum.data.settings.floor = -100.0;
        spectrum.style = TraceStyle::Filled;
        render(&mut spectrum);
        assert!(
            spectrum
                .data
                .levels
                .iter()
                .all(|db| (*db + 14.0).abs() < 0.01)
        );
    }

    #[test]
    fn styles_show_only_relevant_controls_and_guides_can_be_fully_hidden() {
        let context = egui::Context::default();
        for style in [TraceStyle::Bars, TraceStyle::Line, TraceStyle::Filled] {
            let mut spectrum = Spectrum {
                style,
                grid: false,
                labels: false,
                ..Spectrum::default()
            };
            let mut controls = context.run_ui(egui::RawInput::default(), |ui| {
                spectrum.controls(ui, &AnalysisFrame::default())
            });
            controls.textures_delta.clear();
            let labels: Vec<_> = controls
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(labels.contains(&"Gap %"), style == TraceStyle::Bars);
            assert_eq!(labels.contains(&"Line px"), style != TraceStyle::Bars);
            assert_eq!(
                labels.contains(&"Fill opacity"),
                style == TraceStyle::Filled
            );
            let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                spectrum.draw(
                    ui,
                    Rect::from_min_size(Pos2::ZERO, egui::vec2(150.0, 100.0)),
                    &AnalysisFrame::default(),
                    &AppTheme::default(),
                    Instant::now(),
                    ModuleRenderState {
                        live: false,
                        frozen: false,
                    },
                );
            });
            output.textures_delta.clear();
            assert!(
                !output
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.shape, egui::Shape::Text(_)))
            );
            for primitive in context.tessellate(output.shapes, output.pixels_per_point) {
                if let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive {
                    assert!(mesh.vertices.iter().all(|v| v.pos.is_finite()));
                }
            }
        }
    }

    #[test]
    fn peaks_hold_then_release_at_the_requested_rate_and_never_below_trace() {
        let start = Instant::now();
        let mut spectrum = Spectrum {
            hold_seconds: 1.0,
            peak_falloff: 20.0,
            ..Spectrum::default()
        };
        spectrum.data.levels.fill(-10.0);
        spectrum.update_peaks(start);
        spectrum.data.levels.fill(-60.0);
        spectrum.update_peaks(start + Duration::from_millis(500));
        assert_eq!(spectrum.peaks[0], -10.0);
        spectrum.update_peaks(start + Duration::from_millis(1500));
        assert_eq!(spectrum.peaks[0], -20.0);
        spectrum.update_peaks(start + Duration::from_secs(10));
        assert_eq!(spectrum.peaks[0], -60.0);
    }

    #[test]
    fn infinite_hold_and_frozen_clock_do_not_decay_peaks() {
        let now = Instant::now();
        let mut spectrum = Spectrum {
            infinite_hold: true,
            ..Spectrum::default()
        };
        spectrum.data.levels.fill(-5.0);
        spectrum.update_peaks(now);
        spectrum.data.levels.fill(-80.0);
        spectrum.update_peaks(now + Duration::from_secs(60));
        assert_eq!(spectrum.peaks[0], -5.0);
        spectrum.infinite_hold = false;
        spectrum.update_peaks(now + Duration::from_secs(60));
        assert_eq!(spectrum.peaks[0], -5.0);
        spectrum.reset_peaks();
        assert!(spectrum.peaks.iter().all(|p| *p == -120.0));
    }

    #[test]
    fn live_reference_reprocesses_raw_bins_and_is_not_copied_as_a_setting() {
        let frame = AnalysisFrame {
            sequence: 7,
            fft_size: 512,
            bins: vec![
                crate::analysis::FrequencyBin {
                    magnitude: 0.1,
                    ..Default::default()
                };
                257
            ]
            .into(),
            ..AnalysisFrame::default()
        };
        let mut source = Spectrum::default();
        source.capture_reference(&frame);
        assert!(
            source
                .reference
                .as_ref()
                .unwrap()
                .levels
                .iter()
                .all(|level| (*level + 20.0).abs() < 0.01)
        );

        source.data.settings.gain = 6.0;
        source.refresh_reference(frame.sample_rate);
        assert!(
            source
                .reference
                .as_ref()
                .unwrap()
                .levels
                .iter()
                .all(|level| (*level + 14.0).abs() < 0.01)
        );

        let mut target = Spectrum::default();
        target.apply_settings(&source.settings_snapshot());
        assert!(target.reference.is_none());
        source.reset_settings();
        assert!(source.reference.is_some());
    }

    #[test]
    fn pinned_measurement_uses_the_selected_frequency_band_and_clears() {
        let mut spectrum = Spectrum::default();
        spectrum.data.levels[48] = -17.5;
        spectrum.pinned = Some(Spectrum::measurement_at(
            &spectrum.data.settings,
            &spectrum.data.levels,
            0.5,
            48_000,
        ));
        let pin = spectrum.pinned.unwrap();
        assert!((pin.frequency_hz - spectrum.data.settings.frequency(0.5, 48_000)).abs() < 0.01);
        assert_eq!(pin.dbfs, -17.5);
        spectrum.clear_cursor();
        assert!(spectrum.pinned.is_none());
    }
}

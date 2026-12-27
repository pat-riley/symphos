mod appearance;
use appearance::Appearance;

use std::time::Instant;

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

use super::{
    ModuleRenderState, Palette,
    frequency::{
        BANDS, BandAggregation, FrequencySettings, History, MAX_BANDS, advance_bands, sample_bands,
    },
    label, mix, settings_panel,
};
use crate::help::HoverHelp;
use crate::{analysis::AnalysisFrame, theme::AppTheme};

// Only high-detail spectrograms pay for an extra set of FFT bands. Keep
// them aligned with the source deque so the cursor and raster read the same row.
#[derive(Default)]
struct FineRows {
    format: Option<(u32, usize)>,
    settings: FrequencySettings,
    count: usize,
    rows: std::collections::VecDeque<(Instant, u64, Vec<f32>)>,
}
impl FineRows {
    fn sync(&mut self, history: &History, count: usize) {
        let Some((rate, fft)) = history.format.filter(|_| count > BANDS) else {
            self.rows.clear();
            return;
        };
        if self.count != count
            || self.format != history.format
            || !self.settings.same_processing(&history.data.settings)
        {
            self.rows.clear();
            self.count = count;
            self.format = history.format;
            self.settings = history.data.settings.clone();
        }
        while self.rows.front().is_some_and(|(time, seq, _)| {
            history
                .rows
                .front()
                .is_none_or(|r| (r.time, r.sequence) != (*time, *seq))
        }) {
            self.rows.pop_front();
        }
        let mut targets = [0.0; MAX_BANDS];
        for row in history.rows.iter().skip(self.rows.len()) {
            sample_bands(
                &self.settings,
                row.magnitudes.len(),
                |i| row.magnitudes[i],
                rate,
                fft,
                rate,
                BandAggregation::Peak,
                &mut targets[..count],
            );
            let (last, mut levels) = self.rows.back().map_or_else(
                || (None, vec![-120.0; count]),
                |(time, _, values)| (Some(*time), values.clone()),
            );
            advance_bands(
                &self.settings,
                &mut levels,
                &targets[..count],
                last,
                row.time,
            );
            self.rows.push_back((row.time, row.sequence, levels));
        }
    }
}

pub struct Spectrogram {
    fine: FineRows,
    history: History,
    seconds: f32,
    palette: Palette,
    contrast: f32,
    appearance: Appearance,
    vertical: bool,
    smooth: bool,
    time_pixels: usize,
    frequency_pixels: usize,
    grid: bool,
    labels: bool,
    texture: Option<egui::TextureHandle>,
    texture_context: Option<egui::Context>,
    raster_key: Option<RasterKey>,
    pinned: Option<SpectrogramPin>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SpectrogramPin {
    frequency_hz: f32,
    age_seconds: f32,
    dbfs: Option<f32>,
}

#[derive(PartialEq)]
struct RasterKey {
    newest: Option<(u64, Instant)>,
    oldest: Option<Instant>,
    time_cell: u64,
    seconds: f32,
    time_pixels: usize,
    frequency_pixels: usize,
    vertical: bool,
    smooth: bool,
    palette: Palette,
    contrast: f32,
    appearance: Appearance,
    settings: FrequencySettings,
    theme: AppTheme,
    background: Option<crate::background::Background>,
}

module_settings!(Spectrogram, SpectrogramSettings, {
frequency: super::frequency::FrequencySettings => history.data.settings,
seconds: f32 => seconds,
palette: Palette => palette,
contrast: f32 => contrast,
#[serde(default)] appearance: Appearance => appearance,
vertical: bool => vertical,
smooth: bool => smooth,
time_pixels: usize => time_pixels,
frequency_pixels: usize => frequency_pixels,
grid: bool => grid,
labels: bool => labels,
});

impl Default for Spectrogram {
    fn default() -> Self {
        Self {
            fine: FineRows::default(),
            history: History::default(),
            seconds: 8.0,
            palette: Palette::default(),
            contrast: 1.0,
            appearance: Appearance::default(),
            vertical: false,
            smooth: true,
            time_pixels: 240,
            frequency_pixels: BANDS,
            grid: false,
            labels: true,
            texture: None,
            texture_context: None,
            raster_key: None,
            pinned: None,
        }
    }
}

impl Spectrogram {
    pub fn ingest(&mut self, frame: &crate::capture_history::SpectralFrame, now: Instant) {
        self.history.ingest(frame, now);
    }
    #[cfg(test)]
    pub fn history_len(&self) -> usize {
        self.history.rows.len()
    }
    pub fn clear(&mut self) {
        self.history.clear();
        self.fine.rows.clear();
        self.texture = None;
        self.raster_key = None;
        self.pinned = None;
    }

    pub fn clear_cursor(&mut self) {
        self.pinned = None;
    }

    fn sample(&self, now: Instant, age: f32) -> Option<&[f32]> {
        let i = self.history.sample_index(now, age)?;
        if self.frequency_pixels > BANDS {
            self.fine.rows.get(i).map(|(_, _, row)| row.as_slice())
        } else {
            Some(&self.history.rows[i].levels)
        }
    }

    fn measurement_at(&self, x: f32, y: f32, now: Instant, sample_rate: u32) -> SpectrogramPin {
        let x = x.clamp(0.0, 1.0);
        let y = y.clamp(0.0, 1.0);
        let (frequency, time) = if self.vertical { (x, y) } else { (1.0 - y, x) };
        let age_seconds = self.seconds * (1.0 - time);
        let frequency_pixels = self.frequency_pixels.clamp(24, MAX_BANDS);
        let bin = ((frequency * frequency_pixels as f32) as usize).min(frequency_pixels - 1);
        let dbfs = self.sample(now, age_seconds).map(|levels| {
            levels
                [bin * levels.len() / frequency_pixels..(bin + 1) * levels.len() / frequency_pixels]
                .iter()
                .copied()
                .fold(-120.0_f32, f32::max)
        });
        SpectrogramPin {
            frequency_hz: self.history.data.settings.frequency(frequency, sample_rate),
            age_seconds,
            dbfs,
        }
    }

    pub fn reset_settings(&mut self) {
        let mut history = std::mem::take(&mut self.history);
        history.data.settings = Default::default();
        *self = Self {
            history,
            ..Self::default()
        };
    }

    pub fn controls(&mut self, ui: &mut egui::Ui) {
        settings_panel(ui, "Time & History", |ui| {
            super::settings_group(ui, "Duration", |ui| {
                ui.add(crate::parameter::Parameter::new(&mut self.seconds, 0.1..=30.0, 8.0).key("seconds").logarithmic(true).text("History s"))
                .help_text("Visible history duration. Retains up to 30 seconds so changing the view does not discard recent audio.");
            });
        });
        settings_panel(ui, "Frequency Range", |ui| {
            self.history.data.settings.range_controls(ui)
        });
        settings_panel(ui, "Signal Response", |ui| {
            self.history.data.settings.response_controls(ui)
        });
        settings_panel(ui, "Appearance", |ui| {
            self.history.data.settings.label_controls(ui);
            super::settings_group(ui, "Starting look", |ui| {
                if let Some(look) = super::retro::look_controls(ui) {
                    self.apply_look(look);
                }
            });
            super::settings_group(ui, "Texture & light", |ui| {
                self.appearance.controls(ui);
            });
            super::settings_group(ui, "Layout & detail", |ui| {
                super::properties_combo("orientation", 176.0, 2)
                .selected_text(if self.vertical { "Newest at bottom" } else { "Newest at right" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.vertical, false, "Newest at right").help_text("Time runs left to right; frequency runs low to high from bottom to top.");
                    ui.selectable_value(&mut self.vertical, true, "Newest at bottom").help_text("Time runs top to bottom; frequency runs low to high from left to right.");
                }).response.help_text("Change scrolling orientation without clearing captured history.");
                ui.add_enabled(self.appearance.texture.finish == super::retro::Finish::Smooth, egui::Checkbox::new(&mut self.smooth, "Smooth pixels"))
                .help_text("Interpolate between display cells. Turn off for sharp, pixelated cells. Does not change FFT or frequency smoothing.");
                super::property_row(ui, "Resolution", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (name, t, f) in [
                            ("Standard", 240, BANDS),
                            ("High", 480, 192),
                            ("Ultra", 1024, MAX_BANDS),
                        ] {
                            if ui
                                .selectable_label(
                                    (self.time_pixels, self.frequency_pixels) == (t, f),
                                    name,
                                )
                                .help_text(format!("{t} time cells × {f} frequency bands"))
                                .clicked()
                            {
                                self.time_pixels = t;
                                self.frequency_pixels = f;
                            }
                        }
                    });
                });
                ui.add(crate::parameter::Parameter::new(&mut self.time_pixels, 64..=1024, 240).key("time_pixels").text("Time cells"))
                .help_text("Display resolution along time. More cells produce a finer raster, not a higher capture rate; history is sampled up to 30 times per second.");
                ui.add(crate::parameter::Parameter::new(&mut self.frequency_pixels, 24..=MAX_BANDS, BANDS).key("frequency_pixels").text("Freq. cells"))
                .help_text("Above 96 bands, re-analyze the retained FFT bins for finer frequency detail. The source FFT still limits how close two tones can be.");
            });
            super::settings_group(ui, "Color & level", |ui| {
                self.palette.controls(ui);
                self.palette.contrast_controls(ui, &mut self.contrast);
                self.history.data.settings.level_controls(ui);
            });
            super::settings_group(ui, "Guides", |ui| {
                crate::modules::toggle_row(ui, &mut self.grid, "Grid")
                    .help_text("Overlay time and frequency reference divisions.");
                crate::modules::toggle_row(ui,&mut self.labels,"Axis labels").help_text(
                "Show frequency and time labels. Note names are available under Appearance → Musical labels.",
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

    #[cfg(test)]
    fn image(&self, now: Instant, theme: &AppTheme) -> egui::ColorImage {
        self.image_on_canvas(now, theme, None)
    }
    fn image_on_canvas(
        &self,
        now: Instant,
        theme: &AppTheme,
        canvas: Option<crate::background::Background>,
    ) -> egui::ColorImage {
        let times = self.time_pixels.clamp(64, 1024);
        let bands = self.frequency_pixels.clamp(24, MAX_BANDS);
        let [width, height] = if self.vertical {
            [bands, times]
        } else {
            [times, bands]
        };
        let background = if self.appearance.texture.black_background {
            Color32::BLACK
        } else {
            theme.background
        };
        let sample = |x: usize, y: usize| {
            canvas.map_or(background, |c| {
                c.sample([
                    x as f32 / (width - 1) as f32,
                    y as f32 / (height - 1) as f32,
                ])
            })
        };
        let palette = self.palette.color_sampler(self.contrast, theme);
        let mut pixels = if canvas.is_some() {
            (0..width * height)
                .map(|i| sample(i % width, i / width))
                .collect::<Vec<_>>()
        } else {
            vec![background; width * height]
        };
        for time in 0..times {
            let age = self.seconds * (1.0 - time as f32 / (times - 1) as f32);
            if let Some(levels) = self.sample(now, age) {
                for band in 0..bands {
                    let start = band * levels.len() / bands;
                    let end = (band + 1) * levels.len() / bands;
                    let db = levels[start..end]
                        .iter()
                        .copied()
                        .fold(-120.0_f32, f32::max);
                    let (x, y) = if self.vertical {
                        (band, time)
                    } else {
                        (time, bands - band - 1)
                    };
                    let color = self.appearance.color(
                        [
                            self.history.data.settings.intensity(db),
                            band as f32 / (bands - 1) as f32,
                            time as f32 / (times - 1) as f32,
                        ],
                        &palette,
                        pixels[y * width + x],
                    );
                    pixels[y * width + x] = color;
                }
            }
        }
        self.appearance
            .texture(egui::ColorImage::new([width, height], pixels), background)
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
        if self.texture_context.as_ref() != Some(ui.ctx()) {
            self.texture = None;
            self.raster_key = None;
            self.texture_context = Some(ui.ctx().clone());
        }
        let ModuleRenderState { live, frozen } = render_state;
        self.history.update(frame, now, live);
        self.fine
            .sync(&self.history, self.frequency_pixels.clamp(24, MAX_BANDS));
        let canvas = ui.data(|d| {
            d.get_temp::<crate::background::Background>(egui::Id::new(crate::background::CONTEXT))
        });
        let key = RasterKey {
            background: canvas,
            newest: self.history.rows.back().map(|row| (row.sequence, row.time)),
            oldest: self.history.rows.front().map(|row| row.time),
            time_cell: self.history.rows.back().map_or(0, |row| {
                (now.saturating_duration_since(row.time).as_secs_f64()
                    * self.time_pixels.saturating_sub(1) as f64
                    / f64::from(self.seconds)) as u64
            }),
            seconds: self.seconds,
            time_pixels: self.time_pixels,
            frequency_pixels: self.frequency_pixels,
            vertical: self.vertical,
            smooth: self.smooth,
            palette: self.palette,
            contrast: self.contrast,
            appearance: self.appearance.clone(),
            settings: self.history.data.settings.clone(),
            theme: theme.clone(),
        };
        if self.raster_key.as_ref() != Some(&key) {
            let image = self.image_on_canvas(now, theme, canvas);
            let options =
                if self.smooth && self.appearance.texture.finish == super::retro::Finish::Smooth {
                    egui::TextureOptions::LINEAR
                } else {
                    egui::TextureOptions::NEAREST
                };
            match &mut self.texture {
                Some(texture) => texture.set(image, options),
                None => {
                    self.texture = Some(ui.ctx().load_texture(
                        format!("spectrogram-{:?}", ui.id()),
                        image,
                        options,
                    ))
                }
            }
            self.raster_key = Some(key);
        }
        let painter = ui.painter_at(rect);
        if self.appearance.texture.black_background && canvas.is_none() {
            painter.rect_filled(rect, 0.0, Color32::BLACK);
        }
        let plot = Rect::from_min_max(
            rect.min + Vec2::new(if self.labels { 44.0 } else { 10.0 }, 12.0),
            rect.max - Vec2::new(12.0, if self.labels { 24.0 } else { 10.0 }),
        );
        if !plot.is_positive() {
            return;
        }
        if let Some(texture) = &self.texture {
            painter.image(
                texture.id(),
                plot,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        if self.grid {
            let stroke = Stroke::new(0.5, mix(theme.background, theme.foreground, 0.45));
            for t in [0.25, 0.5, 0.75] {
                let x = plot.left() + t * plot.width();
                let y = plot.top() + t * plot.height();
                painter.line_segment(
                    [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
                    stroke,
                );
                painter.line_segment(
                    [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                    stroke,
                );
            }
        }
        if self.labels {
            for step in 0..=2 {
                let t = step as f32 / 2.0;
                let position = if self.vertical {
                    Pos2::new(plot.left() + t * (plot.width() - 25.0), plot.bottom() + 7.0)
                } else {
                    Pos2::new(rect.left() + 3.0, plot.bottom() - t * plot.height() - 5.0)
                };
                label(
                    &painter,
                    position,
                    self.history.data.settings.axis_label(t, frame.sample_rate),
                    theme.muted,
                );
            }
            let (old, newest) = if self.vertical {
                (
                    Pos2::new(rect.left() + 2.0, plot.top()),
                    Pos2::new(rect.left() + 2.0, plot.bottom() - 12.0),
                )
            } else {
                (
                    plot.left_bottom() + Vec2::new(0.0, 7.0),
                    plot.right_bottom() + Vec2::new(-22.0, 7.0),
                )
            };
            label(&painter, old, format!("−{:.1}s", self.seconds), theme.muted);
            label(&painter, newest, "now", theme.muted);
        }
        if frozen && let Some(pin) = self.pinned {
            let frequency = self
                .history
                .data
                .settings
                .fraction_for_frequency(pin.frequency_hz, frame.sample_rate);
            let time = (1.0 - pin.age_seconds / self.seconds.max(0.001)).clamp(0.0, 1.0);
            let (x, y) = if self.vertical {
                (
                    plot.left() + frequency * plot.width(),
                    plot.top() + time * plot.height(),
                )
            } else {
                (
                    plot.left() + time * plot.width(),
                    plot.bottom() - frequency * plot.height(),
                )
            };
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
                    (x + 5.0).min(plot.right() - 105.0),
                    (y - 16.0).max(plot.top()),
                ),
                format!(
                    "{} · −{:.2}s · {}",
                    self.history.data.settings.label_frequency(pin.frequency_hz),
                    pin.age_seconds,
                    pin.dbfs
                        .map_or_else(|| "No audio".into(), |db| format!("{db:.1} dBFS"))
                ),
                theme.warning,
            );
        }
        let response = ui.interact(
            plot,
            ui.id().with("spectrogram-measure"),
            egui::Sense::click(),
        );
        if frozen
            && response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let x = ((pointer.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
            let y = ((pointer.y - plot.top()) / plot.height()).clamp(0.0, 1.0);
            self.pinned = Some(self.measurement_at(x, y, now, frame.sample_rate));
        }
        if let Some(pointer) = response.hover_pos() {
            let x = ((pointer.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
            let y = ((pointer.y - plot.top()) / plot.height()).clamp(0.0, 1.0);
            let measurement = self.measurement_at(x, y, now, frame.sample_rate);
            let action = if frozen { " · click to pin" } else { "" };
            response.help_text(format!(
                "{} · −{:.2} s · {}{action}",
                self.history
                    .data
                    .settings
                    .label_frequency(measurement.frequency_hz),
                measurement.age_seconds,
                measurement
                    .dbfs
                    .map_or_else(|| "No captured audio".into(), |db| format!("{db:.1} dBFS"))
            ));
        }
    }
}

module_palette!(Spectrogram, palette);

#[cfg(test)]
mod tests {
    use super::super::frequency::HistoryRow;
    use super::*;

    #[test]
    fn fine_rows_resolve_peaks_inside_one_standard_cell_and_replay_gain() {
        let now = Instant::now();
        let mut view = Spectrogram::default();
        let settings = &mut view.history.data.settings;
        settings.smoothing = 0.0;
        settings.logarithmic = false;
        settings.min_hz = 20.0;
        settings.max_hz = 19220.0;
        let mut frame = crate::analysis::test_audio_frame(&[(4850.0, 0.5), (5000.0, 0.25)]);
        frame.sequence = 1;
        view.history.update(&frame, now, true);
        view.frequency_pixels = MAX_BANDS;
        view.fine.sync(&view.history, MAX_BANDS);
        let peaks = view.sample(now, 0.0).unwrap();
        // Both tones fall in the standard 4820–5020 Hz cell. The high
        // resolution raster should leave a dark row between them.
        assert!(
            peaks[64] > -10.0 && peaks[66] > -16.0 && peaks[65] < -40.0,
            "{:?}",
            &peaks[64..67]
        );
        let peak = peaks[64];
        let y = 1.0 - 64.5 / MAX_BANDS as f32;
        assert_eq!(view.measurement_at(1.0, y, now, 48000).dbfs, Some(peak));
        view.history.data.settings.gain = 6.0;
        view.history.update(&frame, now, true);
        view.fine.sync(&view.history, MAX_BANDS);
        assert!((view.sample(now, 0.0).unwrap()[64] - peak - 6.0).abs() < 0.01);
        assert_eq!(view.fine.rows.len(), 1);
        view.clear();
        assert!(view.fine.rows.is_empty());
    }

    #[test]
    fn looks_preserve_analysis_history_and_measurements_and_restore_old_projects() {
        let now = Instant::now();
        let mut spectrogram = Spectrogram {
            seconds: 3.2,
            vertical: true,
            ..Default::default()
        };
        spectrogram.history.rows.push_back(HistoryRow {
            time: now,
            levels: [-24.0; BANDS],
            magnitudes: vec![].into(),
            sequence: 7,
        });
        let settings = spectrogram.history.data.settings.clone();
        let pin = spectrogram.measurement_at(0.5, 1.0, now, 48000);
        spectrogram.pinned = Some(pin);
        for look in super::super::retro::Look::ALL {
            spectrogram.apply_look(look);
            assert_eq!(spectrogram.history.rows.len(), 1);
            assert_eq!(spectrogram.history.data.settings, settings);
            assert_eq!(spectrogram.seconds, 3.2);
            assert!(spectrogram.vertical);
            assert_eq!(spectrogram.pinned, Some(pin));
            assert_eq!(spectrogram.measurement_at(0.5, 1.0, now, 48000), pin);
            let snapshot = spectrogram.settings_snapshot();
            let restored: SpectrogramSettings =
                serde_json::from_str(&serde_json::to_string(&snapshot).unwrap()).unwrap();
            assert_eq!(snapshot, restored);
        }
        let mut old = serde_json::to_value(Spectrogram::default().settings_snapshot()).unwrap();
        old.as_object_mut().unwrap().remove("appearance");
        let restored: SpectrogramSettings = serde_json::from_value(old).unwrap();
        assert_eq!(restored.appearance, Appearance::default());
    }

    #[test]
    fn textured_rasters_are_bounded_keep_silence_dark_and_have_visible_gaps() {
        let now = Instant::now();
        let theme = AppTheme::default();
        let mut spectrogram = Spectrogram {
            seconds: 0.1,
            time_pixels: 64,
            frequency_pixels: 24,
            ..Default::default()
        };
        spectrogram.history.rows.push_back(HistoryRow {
            time: now,
            levels: [0.0; BANDS],
            magnitudes: vec![].into(),
            sequence: 1,
        });
        for look in super::super::retro::Look::ALL {
            spectrogram.apply_look(look);
            let image = spectrogram.image(now, &theme);
            let expected =
                if spectrogram.appearance.texture.finish == super::super::retro::Finish::Smooth {
                    [64, 24]
                } else {
                    [256, 96]
                };
            assert_eq!(image.size, expected);
            if expected[0] == 256 {
                let center = image.pixels[2 * 256 + 63 * 4 + 2];
                let corner = image.pixels[63 * 4];
                assert_ne!(center, corner, "{look:?} must show cell edges");
            }
        }
        spectrogram.apply_look(super::super::retro::Look::PixelFire);
        spectrogram.history.rows[0].levels.fill(-120.0);
        assert!(
            spectrogram
                .image(now, &theme)
                .pixels
                .iter()
                .all(|c| *c == Color32::BLACK)
        );
        spectrogram.time_pixels = usize::MAX;
        spectrogram.frequency_pixels = usize::MAX;
        assert_eq!(spectrogram.image(now, &theme).size, [3072, 768]);
        spectrogram.vertical = true;
        assert_eq!(spectrogram.image(now, &theme).size, [768, 3072]);
    }

    #[test]
    fn copying_appearance_leaves_destination_history_intact() {
        let source = Spectrogram {
            seconds: 2.0,
            vertical: true,
            palette: Palette::Heatmap,
            ..Spectrogram::default()
        };
        let mut target = Spectrogram::default();
        target.history.rows.push_back(HistoryRow {
            time: Instant::now(),
            levels: [-25.0; BANDS],
            magnitudes: vec![0.1].into(),
            sequence: 9,
        });
        target.apply_settings(&source.settings_snapshot());
        assert_eq!(target.seconds, 2.0);
        assert!(target.vertical);
        assert_eq!(target.history.rows.len(), 1);
        assert_eq!(target.history.rows[0].sequence, 9);
    }

    #[test]
    fn paused_raster_is_cached_but_style_changes_upload_without_clearing_history() {
        let context = egui::Context::default();
        let mut spectrogram = Spectrogram::default();
        let now = Instant::now();
        spectrogram.history.rows.push_back(HistoryRow {
            time: now,
            levels: [-30.0; BANDS],
            magnitudes: vec![].into(),
            sequence: 1,
        });
        let render = |spectrogram: &mut Spectrogram| {
            let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                spectrogram.draw(
                    ui,
                    Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 300.0)),
                    &AnalysisFrame::default(),
                    &AppTheme::default(),
                    now,
                    ModuleRenderState {
                        live: false,
                        frozen: false,
                    },
                );
            });
            let updates = output.textures_delta.set.len();
            output.textures_delta.clear();
            updates
        };
        assert!(render(&mut spectrogram) > 0);
        assert_eq!(render(&mut spectrogram), 0);
        spectrogram.grid = true;
        spectrogram.labels = false;
        assert_eq!(render(&mut spectrogram), 0);
        spectrogram.vertical = true;
        spectrogram.smooth = false;
        assert_eq!(render(&mut spectrogram), 1);
        assert_eq!(spectrogram.history.rows.len(), 1);
        assert_eq!(render(&mut spectrogram), 0);
        spectrogram.palette = Palette::Heatmap;
        spectrogram.contrast = 3.0;
        assert_eq!(render(&mut spectrogram), 1);
        spectrogram.apply_look(super::super::retro::Look::Phosphor);
        assert_eq!(render(&mut spectrogram), 1);
        assert_eq!(render(&mut spectrogram), 0);
        spectrogram.appearance.texture.cell_gap = 0.5;
        assert_eq!(render(&mut spectrogram), 1);
        spectrogram.appearance.texture.reverse = true;
        assert_eq!(render(&mut spectrogram), 1);
        assert_eq!(spectrogram.history.rows.len(), 1);
    }

    #[test]
    fn orientation_and_resolution_preserve_peak_positions_and_history() {
        let now = Instant::now();
        let theme = AppTheme::default();
        let mut spectrogram = Spectrogram {
            frequency_pixels: 24,
            time_pixels: 64,
            seconds: 0.1,
            ..Spectrogram::default()
        };
        let mut levels = [-90.0; BANDS];
        levels[0] = 0.0;
        spectrogram.history.rows.push_back(HistoryRow {
            time: now,
            levels,
            magnitudes: vec![].into(),
            sequence: 1,
        });
        let horizontal = spectrogram.image(now, &theme);
        assert_eq!(horizontal.size, [64, 24]);
        let loud = spectrogram.palette.color(1.0, &theme);
        assert_eq!(horizontal.pixels[23 * 64 + 63], loud);
        spectrogram.vertical = true;
        let vertical = spectrogram.image(now, &theme);
        assert_eq!(vertical.size, [24, 64]);
        assert_eq!(vertical.pixels[63 * 24], loud);
        assert_ne!(vertical.pixels[63 * 24 + 23], loud);
        assert_eq!(spectrogram.history.rows.len(), 1);
        spectrogram.reset_settings();
        assert_eq!(spectrogram.history.rows.len(), 1);
    }

    #[test]
    fn display_resolution_is_bounded_and_empty_history_has_no_fake_signal() {
        let spectrogram = Spectrogram {
            time_pixels: usize::MAX,
            frequency_pixels: usize::MAX,
            ..Spectrogram::default()
        };
        let theme = AppTheme::default();
        let image = spectrogram.image(Instant::now(), &theme);
        assert_eq!(image.size, [1024, MAX_BANDS]);
        assert!(image.pixels.iter().all(|p| *p == theme.background));
    }

    #[test]
    fn pinned_measurements_map_consistently_in_both_orientations_and_clear() {
        let now = Instant::now();
        let mut spectrogram = Spectrogram::default();
        spectrogram.history.rows.push_back(HistoryRow {
            time: now,
            levels: [-24.0; BANDS],
            magnitudes: vec![].into(),
            sequence: 1,
        });

        let horizontal = spectrogram.measurement_at(1.0, 0.5, now, 48_000);
        spectrogram.vertical = true;
        let vertical = spectrogram.measurement_at(0.5, 1.0, now, 48_000);
        assert!((horizontal.frequency_hz - vertical.frequency_hz).abs() < 0.01);
        assert_eq!(horizontal.age_seconds, 0.0);
        assert_eq!(horizontal.dbfs, Some(-24.0));
        assert_eq!(horizontal, vertical);

        spectrogram.pinned = Some(horizontal);
        spectrogram.clear_cursor();
        assert!(spectrogram.pinned.is_none());
    }
}

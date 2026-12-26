use super::*;
use crate::theme::AppTheme;
use egui::{Color32, Rect, RichText, Ui};

pub(super) const SIZES: [(&str, [u32; 2]); 9] = [
    ("Landscape · 1080p", [1920, 1080]),
    ("Portrait · phone", [1080, 1920]),
    ("Square", [1080, 1080]),
    ("Landscape · 4K", [3840, 2160]),
    ("Landscape · 720p", [1280, 720]),
    ("Portrait · 720p", [720, 1280]),
    ("Landscape · 1440p", [2560, 1440]),
    ("Portrait · 4K", [2160, 3840]),
    ("Square · 2048", [2048, 2048]),
];

fn clock(seconds: f64) -> String {
    let t = seconds as u64;
    if t >= 3600 {
        format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{:02}:{:02}", t / 60, t % 60)
    }
}

impl Recorder {
    pub(super) fn valid_destination(&self) -> bool {
        #[cfg(target_os = "macos")]
        return self.destination.valid_name();
        #[cfg(not(target_os = "macos"))]
        true
    }

    pub(crate) fn tab_badge(&self, theme: &AppTheme) -> Option<(String, Color32)> {
        if self.busy() {
            return self.badge();
        }
        if self.notice.is_some() && self.file.is_none() {
            return Some(("Failed".into(), theme.error));
        }
        if self.file.is_some() && self.saved_at.is_some_and(|t| t.elapsed().as_secs() < 6) {
            return Some(("Saved".into(), theme.accent_alt));
        }
        None
    }

    pub(crate) fn badge(&self) -> Option<(String, Color32)> {
        let s = self.session.as_ref()?;
        Some(if s.stopping || !s.running.load(Ordering::Acquire) {
            ("Saving…".to_owned(), Color32::from_rgb(242, 166, 75))
        } else if !s.armed {
            ("Preparing…".to_owned(), Color32::from_rgb(242, 166, 75))
        } else {
            (format!("REC {}", clock(self.timeline.elapsed)), REC)
        })
    }

    pub(crate) fn timeline(&mut self, ui: &Ui, rect: Rect, theme: &AppTheme) {
        let recording = self.active();
        self.timeline.paint(ui, rect, theme, recording);
    }

    pub(crate) fn header(
        &mut self,
        ui: &mut Ui,
        available: bool,
        rate: u32,
        peak: Option<f32>,
        theme: &AppTheme,
    ) {
        ui.horizontal(|ui| {
            // Keep the transport pinned even when the browser leaves very little space.
            let width = ui.available_width();
            let label = if let Some((status, color)) = self.badge() {
                RichText::new(status).color(color).monospace().strong()
            } else if self.file.is_some() {
                RichText::new(format!("Saved · {}", clock(self.timeline.elapsed)))
                    .color(theme.accent_alt)
                    .strong()
            } else {
                RichText::new("Export").strong()
            };
            if width > 158. {
                ui.add(egui::Label::new(label).truncate());
            }
            if ui.available_width() > 180. {
                let (color, signal) = match peak {
                    Some(v) if v > 0.0001 => {
                        (theme.accent_alt, format!("{:.1} dB", 20. * v.log10()))
                    }
                    _ => (theme.warning, "No signal".to_string()),
                };
                ui.colored_label(color, signal).on_hover_text(
                    "Input peak before processing. Check Settings → Audio if silent.",
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.transport(ui, available, rate);
            });
        });
        ui.separator();
    }

    pub(crate) fn controls(&mut self, ui: &mut Ui, available: bool, theme: &AppTheme) {
        if let Some(session) = &self.session {
            let count = session.stats.frames.load(Ordering::Relaxed);
            let elapsed = self.timeline.elapsed;
            let fps = (count as f64 / elapsed.max(0.001)).min(self.fps as f64);
            let missed = session.stats.missed.load(Ordering::Relaxed);
            let audio = session.stats.audio_frames.load(Ordering::Relaxed);
            let drops = session.stats.audio_dropped.load(Ordering::Relaxed);
            if let Some(file) = &self.file {
                ui.add(
                    egui::Label::new(
                        RichText::new(file.file_name().unwrap_or_default().to_string_lossy())
                            .strong(),
                    )
                    .truncate(),
                )
                .on_hover_text(file.display().to_string());
                if let Some(folder) = file.parent() {
                    path_label(ui, folder);
                }
            }
            ui.weak(format!(
                "{} × {} · {} FPS · MP4",
                self.size[0], self.size[1], self.fps
            ));
            ui.separator();
            if elapsed > 1. && audio == 0 {
                ui.colored_label(
                    theme.warning,
                    "Video only · No samples received. Check Settings → Audio.",
                );
            }
            egui::Grid::new("recording-counters")
                .num_columns(2)
                .show(ui, |ui| {
                    for (label, value) in [
                        ("Captured frames", count.to_string()),
                        (
                            "FPS captured",
                            if elapsed > 0.5 {
                                format!("{fps:.1}")
                            } else {
                                "—".into()
                            },
                        ),
                        ("Missed frames", missed.to_string()),
                        ("Dropped audio samples", drops.to_string()),
                    ] {
                        ui.label(label);
                        ui.monospace(value);
                        ui.end_row();
                    }
                });
            if missed > 0 {
                egui::CollapsingHeader::new("Frame delivery").show(ui, |ui| {
                    for (label, count) in [
                        ("Display cadence", &session.stats.cadence_missed),
                        ("GPU readback", &session.stats.gpu_busy),
                        ("Encoder queue", &session.stats.queue_dropped),
                        ("Encoder busy", &session.stats.encoder_missed),
                    ] {
                        ui.label(format!("{label} · {}", count.load(Ordering::Relaxed)));
                    }
                });
            }
            if elapsed > 2. && fps < self.fps as f64 * 0.94 {
                ui.weak("Try 720p or a lower frame rate on your next take.");
            }
            if self.active() {
                ui.weak("Recording continues while Export is hidden.");
            }
            return;
        }
        if let Some(notice) = &self.notice {
            let mut dismiss = false;
            if let Some(path) = &self.file {
                ui.add(
                    egui::Label::new(
                        RichText::new(path.file_name().unwrap_or_default().to_string_lossy())
                            .strong(),
                    )
                    .truncate(),
                )
                .on_hover_text(path.display().to_string());
                if let Some(folder) = path.parent() {
                    path_label(ui, folder);
                }
                ui.horizontal_wrapped(|ui| {
                    #[cfg(target_os = "macos")]
                    if ui.button("Show in Finder").clicked()
                        && let Err(e) = std::process::Command::new("/usr/bin/open")
                            .arg("-R")
                            .arg(path)
                            .spawn()
                    {
                        crate::issues::record("Show in Finder", &e.to_string());
                    }
                    if ui.button("Copy path").clicked() {
                        ui.ctx().copy_text(path.display().to_string());
                    }
                    dismiss = ui.small_button("Dismiss").clicked();
                });
                ui.small(notice);
            } else {
                ui.colored_label(theme.error, notice);
                dismiss = ui.small_button("Dismiss").clicked();
            }
            if dismiss {
                self.notice = None;
                self.file = None;
                self.timeline = Default::default();
            }
            ui.separator();
        }
        if !available {
            ui.weak("Add a visualizer to start recording.");
        }
        #[cfg(target_os = "macos")]
        self.location(ui, theme);
        if !cfg!(target_os = "macos") {
            ui.weak("Live encoding currently requires macOS.");
        }
        self.options(ui, theme);
    }

    #[cfg(target_os = "macos")]
    fn location(&mut self, ui: &mut Ui, theme: &AppTheme) {
        ui.horizontal(|ui| {
            if ui.button("Choose folder…").clicked()
                && let Some(folder) = native::folder(true)
            {
                self.destination.folder = folder;
            }
            path_label(ui, &self.destination.folder);
        });
        ui.horizontal(|ui| {
            ui.label("File name");
            let edit = ui
                .add(
                    egui::TextEdit::singleline(&mut self.destination.name)
                        .desired_width((ui.available_width() - 42.).max(45.))
                        .hint_text("Symphos + date and time"),
                )
                .on_hover_text(
                    "Leave blank for an automatic timestamp. Existing names get a number.",
                );
            if edit.lost_focus() && self.destination.name.to_ascii_lowercase().ends_with(".mp4") {
                self.destination
                    .name
                    .truncate(self.destination.name.len() - 4);
            }
            ui.weak(".mp4");
        });
        if !self.valid_destination() {
            ui.colored_label(
                theme.warning,
                "Use a short name without a leading dot, slash or colon.",
            );
        }
        ui.separator();
    }

    fn options(&mut self, ui: &mut Ui, theme: &AppTheme) {
        let width = (ui.available_width() - 88.).clamp(95., 250.);
        let custom = ("Custom", self.size);
        egui::Grid::new("recording-options")
            .min_col_width(66.)
            .num_columns(2)
            .spacing([12.0, 5.0])
            .show(ui, |ui| {
                ui.label("Output size");
                crate::dropdown::ComboBox::from_id_salt("recording-size")
                    .width(width)
                    .selected_text(SIZES.get(self.preset).unwrap_or(&custom).0)
                    .show_ui(ui, |ui| {
                        for (index, (label, size)) in SIZES.iter().chain([&custom]).enumerate() {
                            if ui
                                .selectable_value(&mut self.preset, index, *label)
                                .clicked()
                            {
                                self.size = *size;
                            }
                        }
                    });
                ui.end_row();
                if self.preset == SIZES.len() {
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
        if !self.valid_canvas() {
            ui.colored_label(
                theme.warning,
                "Use even sides of 64–4096 px and at most 4096 × 2160 pixels total.",
            );
        }
        if self.fps == 120 {
            ui.colored_label(
                theme.warning,
                "QuickTime may offer slow motion at 120 FPS. Choose 60 FPS for normal playback.",
            );
        }
        let estimated = self.encoding.video_bitrate(self.size, self.fps) + 256_000;
        ui.weak(format!(
            "{} × {} · Stereo AAC · ~{} MB/min",
            self.size[0],
            self.size[1],
            estimated * 60 / 8_000_000
        ));
        if cfg!(target_os = "macos") {
            ui.checkbox(&mut self.native_effects, "Full-resolution shaders")
                    .on_hover_text("Render Spectrum Tunnel, Holographic Knot and Imagined Worlds at the full movie size. Off uses each sketch’s quality setting to favor smooth motion. This can lower captured FPS.");
        }
    }
}

fn path_label(ui: &mut Ui, path: &std::path::Path) {
    let display = path.display().to_string();
    let short = std::env::home_dir()
        .and_then(|home| path.strip_prefix(home).ok())
        .map(|tail| format!("~/{}", tail.display()))
        .unwrap_or_else(|| display.clone());
    ui.add(egui::Label::new(RichText::new(short).weak()).truncate())
        .on_hover_text(display);
}

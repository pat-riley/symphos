use super::*;
use crate::{
    modules::{ModulePane, property_row, settings_group, settings_group_with_default},
    theme::AppTheme,
};
use egui::{Color32, Rect, RichText, Ui};

const SIZES: &[(&str, [u32; 2])] = &[
    ("HD", [1280, 720]),
    ("Full HD", [1920, 1080]),
    ("QHD", [2560, 1440]),
    ("4K UHD", [3840, 2160]),
    ("DCI 2K", [2048, 1080]),
    ("DCI 4K", [4096, 2160]),
    ("Ultrawide", [3440, 1440]),
    ("Portrait HD", [720, 1280]),
    ("Portrait", [1080, 1920]),
    ("Portrait QHD", [1440, 2560]),
    ("Portrait 4K", [2160, 3840]),
    ("Feed 4:5", [1080, 1350]),
    ("Square", [1080, 1080]),
    ("Square", [2048, 2048]),
    ("Square", [2160, 2160]),
];

fn size_label(name: &str, [w, h]: [u32; 2]) -> String {
    format!("{name} · {w} × {h}")
}

fn preset(size: [u32; 2]) -> &'static str {
    SIZES
        .iter()
        .find(|(_, dims)| *dims == size)
        .map_or("Custom", |(name, _)| *name)
}

fn source_label(panes: &[ModulePane], index: Option<usize>) -> String {
    let Some(i) = index else {
        return "Master".into();
    };
    let number = panes[i].layer.map_or(i, |layer| layer.order) + 1;
    format!("{number} · {}", panes[i].display_name())
}

fn pixels(ui: &mut Ui, value: &mut u32, axis: &str) {
    let response = ui.add(
        egui::DragValue::new(value)
            .range(64..=4096)
            .speed(2.)
            .update_while_editing(false),
    );
    if response.dragged() {
        *value = value.next_multiple_of(2);
    }
    response.on_hover_text(format!(
        "{axis} in pixels. Click to type an even number or drag to adjust."
    ));
}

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

    pub(crate) fn completion_badge(&self, theme: &AppTheme) -> Option<(String, Color32)> {
        if self.busy() {
            return None;
        }
        if self.notice.is_some() && self.file.is_none() {
            return Some(("Failed".into(), theme.error));
        }
        if self.file.is_some() && self.saved_at.is_some_and(|t| t.elapsed().as_secs() < 6) {
            return Some((
                "Saved".into(),
                if self.saved_warning {
                    theme.warning
                } else {
                    theme.accent_alt
                },
            ));
        }
        None
    }

    pub(crate) fn armed(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.armed)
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

    pub(crate) fn format_label(&self) -> String {
        format!(
            "{} × {} · {} FPS · MP4",
            self.size[0], self.size[1], self.fps
        )
    }

    fn timeline(&mut self, ui: &Ui, rect: Rect, theme: &AppTheme) {
        let recording = self.active();
        self.timeline.paint(ui, rect, theme, recording);
    }

    fn header(&mut self, ui: &mut Ui, peak: Option<f32>, theme: &AppTheme) {
        ui.horizontal(|ui| {
            let width = ui.available_width();
            let label = if let Some((status, color)) = self.badge() {
                RichText::new(status).color(color).monospace().strong()
            } else {
                RichText::new("Preview").strong()
            };
            if width > 158. {
                ui.add(egui::Label::new(label).truncate());
            }
            if ui.available_width() > 78. {
                let (color, signal) = match peak {
                    Some(v) if v > 0.0001 => {
                        (theme.accent_alt, format!("{:.1} dB", 20. * v.log10()))
                    }
                    _ => (theme.warning, "No signal".to_string()),
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.colored_label(color, signal)
                })
                .inner
                .on_hover_text("Input peak before processing. Check Settings → Audio if silent.");
            }
        });
    }

    fn paint_monitor(&mut self, ui: &mut Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 3., Color32::BLACK);
        if let Some((image, size)) = self.preview() {
            crate::output::paint(ui, image, crate::output::fit(rect, size));
        } else if let Some(monitor) = &mut self.monitor {
            monitor.note_preview(rect, ui.ctx().pixels_per_point(), self.size);
            monitor.paint_preview(ui, rect);
        }
    }

    pub(crate) fn controls(
        &mut self,
        ui: &mut Ui,
        panes: &[ModulePane],
        ids: &[usize],
        theme: &AppTheme,
        peak: Option<f32>,
    ) {
        let width = ui.available_width();
        self.header(ui, peak, theme);
        let (preview, _) = ui.allocate_exact_size(
            egui::vec2(width, (width * 9. / 16.).clamp(96., 224.)),
            egui::Sense::hover(),
        );
        self.paint_monitor(ui, preview);
        if self.busy() {
            let (timeline, _) =
                ui.allocate_exact_size(egui::vec2(width, 94.), egui::Sense::hover());
            self.timeline(ui, timeline, theme);
        }
        let source = source_label(panes, self.source_index(panes, ids));
        if let Some(session) = &self.session {
            ui.add(egui::Label::new(RichText::new(source).strong()).truncate());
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
                crate::modules::inspector_rule(ui);
                ui.horizontal(|ui| {
                    ui.colored_label(
                        theme.accent_alt,
                        format!("Saved · {}", clock(self.timeline.elapsed)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.visuals_mut().button_frame = false;
                        dismiss = crate::icons::sized_button(
                            ui,
                            crate::icons::Icon::Close,
                            false,
                            18.,
                            "Dismiss saved take",
                        )
                        .clicked();
                    });
                });
                ui.add(
                    egui::Label::new(
                        RichText::new(path.file_name().unwrap_or_default().to_string_lossy())
                            .strong(),
                    )
                    .truncate(),
                )
                .on_hover_text(path.display().to_string());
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
                });
                if self.saved_warning {
                    ui.colored_label(theme.warning, notice);
                }
                egui::CollapsingHeader::new("Take details").show_unindented(ui, |ui| {
                    if let Some(folder) = path.parent() {
                        path_label(ui, folder);
                    }
                    if !self.saved_warning {
                        ui.weak(notice);
                    }
                    let (timeline, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 94.),
                        egui::Sense::hover(),
                    );
                    self.timeline.paint(ui, timeline, theme, false);
                });
            } else {
                ui.colored_label(theme.error, notice);
                dismiss = ui.small_button("Dismiss").clicked();
            }
            if dismiss {
                self.notice = None;
                self.file = None;
                self.timeline = Default::default();
            }
        }
        if ids.is_empty() {
            ui.weak("Add a visualizer to start recording.");
        }
        self.options(ui, theme, panes, ids, source);
        #[cfg(target_os = "macos")]
        settings_group(ui, "Destination", |ui| self.location(ui, theme));
        if !cfg!(target_os = "macos") {
            ui.weak("Live encoding currently requires macOS.");
        }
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
        property_row(ui, "File name", |ui| {
            let edit = ui
                .add(
                    egui::TextEdit::singleline(&mut self.destination.name)
                        .desired_width((ui.available_width() - 42.).max(45.))
                        .hint_text("Automatic"),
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
    }

    fn options(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        panes: &[ModulePane],
        ids: &[usize],
        source: String,
    ) {
        settings_group(ui, "Video", |ui| {
            property_row(ui, "Source", |ui| {
                crate::dropdown::ComboBox::from_id_salt("recording-source")
                    .width(ui.available_width())
                    .selected_text(source)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.source, None, "Master")
                            .on_hover_text("All visible Mixer layers and Master effects.");
                        let mut order = ids.to_vec();
                        order.sort_by_key(|&i| panes[i].layer.map_or(i, |layer| layer.order));
                        for i in order {
                            ui.selectable_value(&mut self.source, Some(panes[i].instance_id().to_owned()), source_label(panes, Some(i)))
                                .on_hover_text("Record this pane before Mixer effects. Audio stays on the selected stereo input.");
                        }
                    });
            });
            property_row(ui, "Output size", |ui| {
                crate::dropdown::ComboBox::from_id_salt("recording-size")
                    .width(ui.available_width())
                    .height(360.)
                    .selected_text(preset(self.size))
                    .show_ui(ui, |ui| {
                        for &(name, size) in SIZES {
                            ui.selectable_value(&mut self.size, size, size_label(name, size));
                        }
                    });
            });
            property_row(ui, "Pixels", |ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                ui.spacing_mut().button_padding.x = 2.;
                ui.spacing_mut().interact_size.x = ((ui.available_width() - 38.) / 2.).max(37.);
                pixels(ui, &mut self.size[0], "Width");
                ui.weak("×");
                pixels(ui, &mut self.size[1], "Height");
                if ui
                    .add_sized([20., 20.], egui::Button::new("↔"))
                    .on_hover_text("Swap width and height")
                    .clicked()
                {
                    self.size.swap(0, 1);
                }
            });
            property_row(ui, "Frame rate", |ui| {
                crate::dropdown::ComboBox::from_id_salt("recording-rate")
                    .width(ui.available_width())
                    .selected_text(format!("{} FPS", self.fps))
                    .show_ui(ui, |ui| {
                        for fps in [30, 60, 120] {
                            ui.selectable_value(&mut self.fps, fps, format!("{fps} FPS"));
                        }
                    });
            });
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
        settings_group_with_default(ui, "Encoding", false, |ui| {
            property_row(ui, "Video codec", |ui| {
                crate::dropdown::ComboBox::from_id_salt("recording-codec")
                    .width(ui.available_width())
                    .selected_text(self.encoding.codec.label())
                    .show_ui(ui, |ui| {
                        for codec in Codec::ALL {
                            ui.selectable_value(&mut self.encoding.codec, codec, codec.label());
                        }
                    });
            });
            property_row(ui, "Quality", |ui| {
                crate::dropdown::ComboBox::from_id_salt("recording-quality")
                    .width(ui.available_width())
                    .selected_text(self.encoding.quality.label())
                    .show_ui(ui, |ui| {
                        for quality in Quality::ALL {
                            let mbps = Encoding {
                                quality,
                                ..self.encoding
                            }
                            .video_bitrate(self.size, self.fps)
                                as f64
                                / 1e6;
                            ui.selectable_value(
                                &mut self.encoding.quality,
                                quality,
                                format!("{} · {mbps:.1} Mbps", quality.label()),
                            );
                        }
                        let rate = self.encoding.video_bitrate(self.size, self.fps);
                        ui.selectable_value(
                            &mut self.encoding.quality,
                            Quality::Custom(rate.div_ceil(100_000) as u16),
                            "Custom bitrate",
                        );
                    });
            });
            if let Quality::Custom(rate) = &mut self.encoding.quality {
                property_row(ui, "Video target", |ui| {
                    let mut mbps = f64::from(*rate) / 10.;
                    if ui
                        .add(
                            egui::DragValue::new(&mut mbps)
                                .range(1.0..=180.0)
                                .fixed_decimals(1)
                                .speed(0.1)
                                .suffix(" Mbps")
                                .update_while_editing(false),
                        )
                        .changed()
                    {
                        *rate = (mbps * 10.).round() as u16;
                    }
                });
            }
            let bitrate = self.encoding.video_bitrate(self.size, self.fps);
            let estimate = (bitrate + 256_000) as f64 * 60. / 8e6;
            ui.weak(format!("{:.1} Mbps · AAC · ~{estimate:.0} MB/min", bitrate as f64 / 1e6))
            .on_hover_text("Estimated from the video target and 256 kbps stereo audio. Actual size varies with motion and detail.");
            if cfg!(target_os = "macos") {
                ui.checkbox(&mut self.native_effects, "Full-resolution shaders")
                .on_hover_text("Render supported shaders at the movie dimensions. Turn off to use each visualizer’s quality limit if frames are missed.");
            }
        });
        if !self.native_effects {
            ui.weak("Shader quality limits may soften fine details.");
        }
        if matches!(self.encoding.quality, Quality::Custom(_))
            && self.encoding.video_bitrate(self.size, self.fps)
                < (Encoding {
                    quality: Quality::Compact,
                    ..self.encoding
                })
                .video_bitrate(self.size, self.fps)
        {
            ui.colored_label(
                theme.warning,
                "Low bitrate for this size and frame rate. Fast motion may lose detail.",
            );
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

#[test]
fn export_presets_and_custom_dimensions_match_encoder_limits() {
    for &(name, size) in SIZES {
        assert!(valid_size(size));
        assert_eq!(preset(size), name);
        assert!(valid_size([size[1], size[0]]));
    }
    assert_eq!(preset([3840, 2160]), "4K UHD");
    assert_eq!(preset([4096, 2160]), "DCI 4K");
    assert_eq!(preset([1234, 678]), "Custom");
    assert!(valid_size([1234, 678]));
    for invalid in [[1235, 678], [64, 62], [4096, 2162], [4098, 100]] {
        assert!(!valid_size(invalid));
    }
}

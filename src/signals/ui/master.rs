//! The permanent default capture is a view of Main, not a removable scene bus.
use super::*;

pub(super) fn layout(content: Rect) -> (Rect, Rect) {
    let split = (content.left() + outputs::STRIP_WIDTH).min(content.right());
    (
        Rect::from_min_max(egui::pos2(split, content.top()), content.max),
        Rect::from_min_max(content.min, egui::pos2(split, content.bottom())),
    )
}

fn levels(ui: &mut egui::Ui, frame: &AnalysisFrame, color: egui::Color32) {
    for (index, name) in ["L", "R"].into_iter().enumerate() {
        ui.horizontal(|ui| {
            ui.add_sized(
                [10.0, ui.spacing().interact_size.y],
                egui::Label::new(egui::RichText::new(name).size(10.0)),
            );
            let width = (ui.available_width() - 43.0).max(10.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 5.0), egui::Sense::hover());
            let db = |level: f32| {
                if level.is_finite() {
                    (20.0 * level.max(1e-5).log10()).clamp(-90.0, 0.0)
                } else {
                    -90.0
                }
            };
            let rms = db(frame.rms[index]);
            ui.painter()
                .rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
            let mut fill = rect;
            fill.max.x = rect.left() + rect.width() * (rms + 90.0) / 90.0;
            ui.painter().rect_filled(fill, 2.0, color);
            let peak_x = rect.left() + rect.width() * (db(frame.peak[index]) + 90.0) / 90.0;
            ui.painter()
                .vline(peak_x, rect.y_range(), egui::Stroke::new(1.0, color));
            ui.label(
                egui::RichText::new(format!("{rms:.1}"))
                    .monospace()
                    .size(9.0),
            );
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn strip(
    ui: &mut egui::Ui,
    rect: Rect,
    frame: &AnalysisFrame,
    selected: bool,
    color: egui::Color32,
    panes: &mut [crate::modules::ModulePane],
    ids: &[usize],
    space: usize,
) -> (bool, bool, Option<StripAction>) {
    let mut strip = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("master-audio-strip")
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    strip.set_clip_rect(rect.intersect(ui.clip_rect()));
    let ui = &mut strip;
    workspace_ui::strip_surface(ui, rect, color, selected);
    let ink = if color.r() as f32 * 0.2126 + color.g() as f32 * 0.7152 + color.b() as f32 * 0.0722
        < 110.
    {
        egui::Color32::WHITE
    } else {
        egui::Color32::BLACK
    };
    let header = Rect::from_min_size(rect.min, egui::vec2(rect.width(), 28.0));
    let response = ui.interact(header, ui.id().with("select-master"), egui::Sense::click());
    workspace_ui::strip_title(
        ui,
        header.shrink2(egui::vec2(8.0, 0.0)),
        audio::default_source_label(ui.ctx()),
        ink,
    );
    let row = outputs::top_controls(rect);
    let mut controls = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("master-audio-source")
            .max_rect(row)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    controls.set_clip_rect(row.intersect(ui.clip_rect()));
    controls.style_mut().override_font_id = Some(egui::FontId::proportional(11.0));
    controls.spacing_mut().interact_size.y = 20.0;
    controls.spacing_mut().item_spacing.y = 2.0;
    // Equal-sized source controls and graph cards to the regular strips.
    let settings = controls
        .add_sized([row.width(), 20.0], egui::Button::new("Audio settings…"))
        .help_text("Choose the default system or device input.")
        .clicked();
    controls.add_sized(
        [row.width(), 20.0],
        egui::Label::new(egui::RichText::new("Always available").weak()).truncate(),
    );
    let mut add = None;
    crate::dropdown::ComboBox::from_id_salt("add-audio")
        .width(row.width())
        .selected_text("+ Add channels")
        .show_ui(&mut controls, |ui| {
            ui.add_enabled_ui(space > 0, |ui| {
                if ui.button("New audio source").clicked() {
                    add = Some(StripAction::AddAudioAt(0));
                    ui.close();
                }
                if let Some(action) = super::source_menus(ui, None, 0, space) {
                    add = Some(action);
                }
            });
        });
    super::compact::destinations(&mut controls, panes, ids, audio::Connection::Main);
    let graph = outputs::graph(rect, controls.min_rect().bottom());
    outputs::audio(ui, graph, Some(frame), color, true);
    let compact = outputs::compact(rect.height());
    let footer = Rect::from_min_max(
        egui::pos2(
            rect.left(),
            rect.bottom() - outputs::footer_height(rect.height()),
        ),
        rect.max,
    );
    ui.painter().hline(
        footer.x_range(),
        footer.top(),
        ui.visuals().widgets.noninteractive.bg_stroke,
    );
    let mut meter_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("master-levels")
            .max_rect(footer.shrink2(egui::vec2(8.0, if compact { 4.0 } else { 10.0 })))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    meter_ui.set_clip_rect(footer.intersect(ui.clip_rect()));
    meter_ui.spacing_mut().interact_size.y = if compact { 14.0 } else { 18.0 };
    meter_ui.spacing_mut().item_spacing.y = if compact { 1.0 } else { 5.0 };
    meter_ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Input level").size(11.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("{:.0} kHz", frame.sample_rate as f32 / 1000.))
                        .weak()
                        .size(10.0),
                )
                .truncate(),
            );
        });
    });
    levels(&mut meter_ui, frame, color);
    #[cfg(test)]
    ui.data_mut(|d| {
        d.insert_temp(egui::Id::new(("signal-audio-output", MASTER_ID)), graph);
        d.insert_temp(egui::Id::new(("signal-output-footer", MASTER_ID)), footer);
    });
    (response.clicked() || settings, settings, add)
}

pub(super) fn inspector(
    ui: &mut egui::Ui,
    rect: Rect,
    frame: &AnalysisFrame,
    theme: &AppTheme,
) -> (bool, bool) {
    let mut editor = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("master-audio-inspector")
            .max_rect(rect),
    );
    editor.set_clip_rect(rect.intersect(ui.clip_rect()));
    workspace_ui::inspector_style(&mut editor, theme);
    let close = workspace_ui::sidebar_header(
        &mut editor,
        Icon::AudioMappings,
        &audio::default_source_label(ui.ctx()),
        "Default audio input",
        &format!(
            "Always available · {:.0} kHz",
            frame.sample_rate as f32 / 1000.0
        ),
        "Close audio inspector",
    )
    .clicked();
    let mut settings = false;
    workspace_ui::inspector_scroll(&mut editor, "master-audio-properties", |ui| {
        audio_channel::inspector_group(ui, "Audio source", |ui| {
            ui.label("Uses the default input selected in Settings.");
            settings = ui.button("Audio settings…").clicked();
            ui.add_space(6.0);
            ui.weak("Create an Audio channel in Signals to add inserts or shape a separate modulation output.");
        });
        audio_channel::inspector_group(ui, "Live spectrum", |ui| {
            let color = theme.accent;
            let (plot, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), 120.0),
                egui::Sense::hover(),
            );
            audio_channel::spectrum(ui, plot, Some(frame), color);
            ui.add_space(8.0);
            levels(ui, frame, color);
        });
    });
    (close, settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(
        ctx: &egui::Context,
        panel: &mut Panel,
        width: f32,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 400.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                // Large parent control sizes must not leak into the strip footer.
                ui.spacing_mut().interact_size.y = 48.0;
                ui.spacing_mut().item_spacing.y = 16.0;
                panel.show(
                    ui,
                    Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 400.0)),
                    &AnalysisFrame::default(),
                    false,
                    &AppTheme::default(),
                    true,
                );
            },
        );
        out.textures_delta.clear();
        out
    }
    fn text_rect(out: &egui::FullOutput, label: &str) -> Rect {
        out.shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == label => {
                    Some(Rect::from_min_size(t.pos, t.galley.size()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {label}"))
    }
    fn click(ctx: &egui::Context, panel: &mut Panel, width: f32, pos: egui::Pos2) {
        render(ctx, panel, width, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            render(
                ctx,
                panel,
                width,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
    }
    #[test]
    fn split_from_permanent_input_creates_seven_strips() {
        let ctx = egui::Context::default();
        let mut panel = Panel::default();
        for label in ["+ Add channels", "Split mix", "All 7 parts"] {
            let out = render(&ctx, &mut panel, 1200., vec![]);
            let rect = text_rect(&out, label);
            click(&ctx, &mut panel, 1200., rect.center());
            render(&ctx, &mut panel, 1200., vec![]);
        }
        assert_eq!(panel.bank.channels.len(), 7);
        assert!(panel.bank.valid());
    }

    #[test]
    fn master_is_visible_when_empty_and_pinned_when_tracks_scroll() {
        for width in [400.0, 1200.0] {
            let ctx = egui::Context::default();
            audio::set_default_source_label(&ctx, "Studio capture".into());
            let mut panel = Panel::default();
            let out = render(&ctx, &mut panel, width, vec![]);
            let title = text_rect(&out, "Studio capture");
            assert!(title.left() >= 0. && title.right() <= outputs::STRIP_WIDTH);
            assert!(text_rect(&out, "Always available").left() < outputs::STRIP_WIDTH);
            click(&ctx, &mut panel, width, title.center());
            assert_eq!(panel.selected, Some(MASTER_ID));
            assert!(panel.inspect_requested);
            assert!(panel.bank.channels.is_empty() && panel.bank.slots.is_empty());
            let out = render(&ctx, &mut panel, width, vec![]);
            let settings = text_rect(&out, "Audio settings…");
            assert!(
                settings.bottom() < 392.0,
                "settings must fit inside the strip"
            );
            click(&ctx, &mut panel, width, settings.center());
            assert!(panel.master_settings_requested);
            for _ in 0..MAX_SIGNALS {
                panel.bank.add_source(Input::Lfo).unwrap();
            }
            let out = render(&ctx, &mut panel, width, vec![]);
            let before = text_rect(&out, "Studio capture");
            let track_before = text_rect(&out, "1 LFO");
            render(
                &ctx,
                &mut panel,
                width,
                vec![
                    egui::Event::PointerMoved(egui::pos2(220.0, 180.0)),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(-1200.0, 0.0),
                        phase: egui::TouchPhase::Move,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            let out = render(&ctx, &mut panel, width, vec![]);
            assert_eq!(before, text_rect(&out, "Studio capture"));
            assert!(
                text_rect(&out, "1 LFO").left() < track_before.left(),
                "tracks must actually scroll"
            );
            assert_eq!(panel.bank.channels.len(), MAX_SIGNALS);
            assert!(!panel.bank.slots.contains(&Some(MASTER_ID)));
            assert!(panel.bank.valid());
            // The strip and the blank board use the same panel fill.
            assert!(
                out.shapes
                    .iter()
                    .any(|s| matches!(&s.shape, egui::Shape::Rect(r)
                if r.rect.contains(before.center()) && r.fill == AppTheme::default().navigation))
            );
        }
    }
}

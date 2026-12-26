//! Source faders, Master and inspector controls.
use super::*;
use crate::layers::{self, Blend, EffectKind, Effects, LevelCc};
use crate::midi::remote::{self, Control, Target};

fn default_channel_color(theme: &AppTheme, index: usize) -> Color32 {
    let colors = [
        theme.accent_alt,
        Color32::from_rgb(103, 157, 232),
        Color32::from_rgb(211, 138, 250),
        Color32::from_rgb(69, 204, 155),
        Color32::from_rgb(238, 129, 116),
        Color32::from_rgb(179, 178, 100),
    ];
    colors[index % colors.len()]
}

pub(super) fn blend(ui: &mut egui::Ui, value: &mut Blend, width: f32) {
    crate::dropdown::ComboBox::from_id_salt("blend")
        .width(width)
        .control_height(22.)
        .selected_text(value.label())
        .height(420.)
        .show_ui(ui, |ui| {
            for (index, group) in Blend::GROUPS.iter().enumerate() {
                if index > 0 {
                    crate::dropdown::menu_separator(ui);
                }
                for &mode in *group {
                    if ui.selectable_value(value, mode, mode.label()).clicked() {
                        ui.close();
                    }
                }
            }
        })
        .response
        .help_text("Blend this layer with the accumulated layers to its left");
}

// The fill, label and editable readout share one row even on narrow displays.
pub(super) fn amount(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    reset: f32,
) {
    ui.horizontal(|ui| {
        let (rect, r) = ui.allocate_exact_size(
            Vec2::new((ui.available_width() - 62.).max(64.), 22.),
            Sense::click_and_drag(),
        );
        if (r.clicked() || r.dragged())
            && let Some(pos) = r.interact_pointer_pos()
        {
            *value = egui::remap_clamp(pos.x, rect.x_range(), range.clone());
        }
        if r.double_clicked() {
            *value = reset;
        }
        let color = ui.visuals().selection.bg_fill;
        ui.painter()
            .rect_filled(rect, 2., ui.visuals().extreme_bg_color);
        let mut fill = rect;
        fill.max.x = egui::remap_clamp(*value, range.clone(), rect.x_range());
        ui.painter()
            .rect_filled(fill, 2., color.gamma_multiply(0.23));
        ui.painter()
            .hline(fill.x_range(), rect.bottom() - 1., Stroke::new(1.5, color));
        ui.painter().text(
            rect.left_center() + Vec2::new(6., 0.),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.),
            ui.visuals().text_color(),
        );
        r.on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
            .on_hover_text("Drag to adjust · Double-click to reset");
        if *range.start() < 0. {
            ui.add(
                egui::DragValue::new(value)
                    .range(range)
                    .speed(0.01)
                    .fixed_decimals(2),
            );
        } else {
            let mut pct = *value * 100.;
            if ui
                .add(
                    egui::DragValue::new(&mut pct)
                        .range(0.0..=*range.end() * 100.)
                        .suffix("%")
                        .speed(0.5),
                )
                .changed()
            {
                *value = pct / 100.;
            }
        }
    });
}

fn rack(ui: &mut egui::Ui, fx: &mut Effects, owner: Option<&str>) {
    ui.horizontal(|ui| {
        let (icon, _) = ui.allocate_exact_size(Vec2::splat(18.), Sense::hover());
        icons::paint(ui, icon, Icon::Effects, ui.visuals().text_color());
        ui.strong("Effects");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .small_button("Reset")
                .on_hover_text("Remove all effects")
                .clicked()
            {
                *fx = Effects::default();
            }
            if remote::active(ui) {
                let r = ui.button("Bypass");
                remote::target(
                    ui,
                    r.rect,
                    Target::Mix(owner.map(str::to_owned), Control::Bypass),
                );
            } else {
                ui.toggle_value(&mut fx.bypass, "Bypass")
                    .on_hover_text("Compare with the entire rack bypassed");
            }
        });
    });
    let available = EffectKind::ALL.iter().any(|&effect| !fx.contains(effect));
    let mut added = None;
    ui.add_enabled_ui(available, |ui| {
        let add_menu = crate::dropdown::ComboBox::from_id_salt("add-visual-effect")
            .width(ui.available_width())
            .control_height(26.)
            .selected_text("+ Add effect…")
            .show_ui(ui, |ui| {
                for effect in EffectKind::ALL {
                    if fx.contains(effect) {
                        continue;
                    }
                    let choice = ui
                        .selectable_label(false, effect.label())
                        .on_hover_text(effect.description());
                    #[cfg(test)]
                    ui.data_mut(|data| {
                        data.insert_temp(
                            egui::Id::new(("choose-effect", effect.label())),
                            choice.rect,
                        )
                    });
                    if choice.clicked() {
                        added = Some(effect);
                        ui.close();
                    }
                }
            });
        #[cfg(test)]
        ui.data_mut(|data| data.insert_temp(egui::Id::new("add-effect"), add_menu.response.rect));
        let _ = add_menu;
    });
    if let Some(effect) = added {
        fx.add(effect);
        let id = ui.id().with(("visual-effect", effect.label()));
        let mut state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
        state.set_open(true);
        state.store(ui.ctx());
    }
    for effect in EffectKind::ALL {
        if !fx.contains(effect) {
            continue;
        }
        let id = ui.id().with(("visual-effect", effect.label()));
        let mut removed = false;
        ui.push_id(effect.label(), |ui| {
            ui.separator();
            let mut title_clicked = false;
            let mut enabled = fx.enabled(effect);
            let mut header = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                id,
                true,
            )
            .show_header(ui, |ui| {
                let width = (ui.available_width() - 54.).max(30.);
                let title = ui
                    .add_sized(
                        [width, 20.],
                        egui::Label::new(egui::RichText::new(effect.label()).strong().color(
                            if enabled && !fx.bypass {
                                ui.visuals().text_color()
                            } else {
                                ui.visuals().weak_text_color()
                            },
                        ))
                        .truncate()
                        .halign(Align::LEFT)
                        .sense(Sense::click()),
                    )
                    .on_hover_text(effect.description());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let remove = icons::sized_button(ui, Icon::Close, false, 20., "Remove effect");
                    removed = remove.clicked();
                    let bypass = icons::sized_button(
                        ui,
                        Icon::Eye,
                        enabled,
                        20.,
                        if enabled {
                            "Bypass effect"
                        } else {
                            "Enable effect"
                        },
                    );
                    if remote::active(ui) {
                        remote::target(
                            ui,
                            bypass.rect,
                            Target::Mix(owner.map(str::to_owned), Control::Effect(effect)),
                        );
                    } else if bypass.clicked() {
                        enabled = !enabled;
                    }
                    #[cfg(test)]
                    ui.data_mut(|data| {
                        data.insert_temp(
                            egui::Id::new(("remove-effect", effect.label())),
                            remove.rect,
                        );
                        data.insert_temp(
                            egui::Id::new(("bypass-effect", effect.label())),
                            bypass.rect,
                        );
                    });
                });
                title_clicked = title.clicked();
            });
            // The disclosure glyph and the title both toggle the parameter card.
            if title_clicked {
                header.toggle();
            }
            if enabled != fx.enabled(effect) {
                fx.set_enabled(effect, enabled);
            }
            let before = *fx;
            header.body_unindented(|ui| {
                ui.add_enabled_ui(remote::active(ui) || enabled && !fx.bypass, |ui| {
                    effect_controls(ui, fx, effect, owner)
                });
            });
            if before != *fx {
                fx.retain(effect);
            }
        });
        if removed {
            fx.remove(effect);
        }
    }
}

fn mix_amount(
    ui: &mut egui::Ui,
    owner: Option<&str>,
    control: Control,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    reset: f32,
) {
    if remote::active(ui) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.), Sense::hover());
        ui.painter().text(
            rect.left_center() + Vec2::new(5., 0.),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.),
            ui.visuals().text_color(),
        );
        remote::target(ui, rect, Target::Mix(owner.map(str::to_owned), control));
    } else {
        amount(ui, label, value, range, reset);
    }
}
fn effect_controls(ui: &mut egui::Ui, fx: &mut Effects, effect: EffectKind, owner: Option<&str>) {
    match effect {
        EffectKind::ColorGrade => {
            mix_amount(
                ui,
                owner,
                Control::Exposure,
                "Exposure",
                &mut fx.exposure,
                -2.0..=2.,
                0.,
            );
            mix_amount(
                ui,
                owner,
                Control::Contrast,
                "Contrast",
                &mut fx.contrast,
                0.0..=2.,
                1.,
            );
            mix_amount(
                ui,
                owner,
                Control::Saturation,
                "Saturation",
                &mut fx.saturation,
                0.0..=2.,
                1.,
            );
        }
        EffectKind::Bloom => {
            mix_amount(
                ui,
                owner,
                Control::Bloom,
                "Amount",
                &mut fx.bloom,
                0.0..=1.,
                0.28,
            );
            mix_amount(
                ui,
                owner,
                Control::BloomRadius,
                "Radius",
                &mut fx.bloom_radius,
                0.0..=1.,
                0.45,
            );
            mix_amount(
                ui,
                owner,
                Control::BloomThreshold,
                "Threshold",
                &mut fx.bloom_threshold,
                0.0..=0.95,
                0.38,
            );
        }
        EffectKind::Grain => mix_amount(
            ui,
            owner,
            Control::Grain,
            "Amount",
            &mut fx.grain,
            0.0..=1.,
            0.18,
        ),
        EffectKind::Vignette => mix_amount(
            ui,
            owner,
            Control::Vignette,
            "Amount",
            &mut fx.vignette,
            0.0..=1.,
            0.35,
        ),
        EffectKind::Blur => {
            mix_amount(
                ui,
                owner,
                Control::Blur,
                "Amount",
                &mut fx.blur,
                0.0..=1.,
                0.45,
            );
            mix_amount(
                ui,
                owner,
                Control::BlurRadius,
                "Radius",
                &mut fx.blur_radius,
                0.0..=1.,
                0.35,
            );
        }
        EffectKind::Chromatic => mix_amount(
            ui,
            owner,
            Control::Chromatic,
            "Amount",
            &mut fx.chromatic,
            0.0..=1.,
            0.28,
        ),
        EffectKind::HueShift => {
            mix_amount(
                ui,
                owner,
                Control::HueMix,
                "Amount",
                &mut fx.hue_mix,
                0.0..=1.,
                1.,
            );
            if remote::active(ui) {
                let (v, lo, hi) = Control::HueDegrees.field(fx).unwrap();
                mix_amount(ui, owner, Control::HueDegrees, "Rotation °", v, lo..=hi, lo);
                return;
            }
            crate::modules::property_row(ui, "Rotation °", |ui| {
                ui.add_sized(
                    [ui.available_width(), 22.],
                    egui::DragValue::new(&mut fx.hue_degrees)
                        .range(-180.0..=180.0)
                        .speed(0.7)
                        .suffix("°"),
                );
            });
        }
        EffectKind::Posterize => {
            mix_amount(
                ui,
                owner,
                Control::Posterize,
                "Amount",
                &mut fx.posterize,
                0.0..=1.,
                0.75,
            );
            if remote::active(ui) {
                let (v, lo, hi) = Control::Levels.field(fx).unwrap();
                mix_amount(ui, owner, Control::Levels, "Levels", v, lo..=hi, lo);
                return;
            }
            crate::modules::property_row(ui, "Levels", |ui| {
                if ui
                    .add_sized(
                        [ui.available_width(), 22.],
                        egui::DragValue::new(&mut fx.posterize_levels)
                            .range(2.0..=32.0)
                            .speed(0.15)
                            .fixed_decimals(0),
                    )
                    .changed()
                {
                    fx.posterize_levels = fx.posterize_levels.round();
                }
            });
        }
        EffectKind::Kaleidoscope => {
            mix_amount(
                ui,
                owner,
                Control::Kaleidoscope,
                "Amount",
                &mut fx.kaleidoscope,
                0.0..=1.,
                1.,
            );
            if remote::active(ui) {
                let (v, lo, hi) = Control::Sectors.field(fx).unwrap();
                mix_amount(ui, owner, Control::Sectors, "Sectors", v, lo..=hi, lo);
                return;
            }
            crate::modules::property_row(ui, "Sectors", |ui| {
                if ui
                    .add_sized(
                        [ui.available_width(), 22.],
                        egui::DragValue::new(&mut fx.kaleidoscope_segments)
                            .range(2.0..=16.0)
                            .speed(0.15)
                            .fixed_decimals(0),
                    )
                    .changed()
                {
                    fx.kaleidoscope_segments = fx.kaleidoscope_segments.round();
                }
            });
            if remote::active(ui) {
                let (v, lo, hi) = Control::Rotation.field(fx).unwrap();
                mix_amount(ui, owner, Control::Rotation, "Rotation °", v, lo..=hi, lo);
                return;
            }
            crate::modules::property_row(ui, "Rotation °", |ui| {
                ui.add_sized(
                    [ui.available_width(), 22.],
                    egui::DragValue::new(&mut fx.kaleidoscope_rotation)
                        .range(-180.0..=180.0)
                        .speed(0.7)
                        .suffix("°"),
                );
            });
        }
    }
}

fn fader(ui: &mut egui::Ui, value: &mut f32, height: f32, color: Color32) -> egui::Response {
    let (rect, mut r) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height),
        Sense::click_and_drag(),
    );
    let y = rect.y_range().shrink(7.);
    let range = y.max..=y.min;
    let was = *value;
    if (r.clicked() || r.dragged())
        && let Some(pos) = r.interact_pointer_pos()
    {
        *value = egui::remap_clamp(pos.y, range.clone(), 0.0..=1.);
    }
    if r.double_clicked() {
        *value = 1.;
    }
    if *value != was {
        r.mark_changed();
    }
    let p = ui.painter();
    let x = rect.center().x;
    let top = egui::lerp(range, *value);
    p.vline(x, y, Stroke::new(5., ui.visuals().extreme_bg_color));
    p.vline(x, top..=y.max, Stroke::new(3., color));
    for i in 0..=10 {
        let h = egui::lerp(y, i as f32 * 0.1);
        let span = if i % 5 == 0 { 19. } else { 13. };
        let stroke = Stroke::new(1., ui.visuals().text_color().gamma_multiply(0.28));
        p.hline((x - span)..=(x - 7.), h, stroke);
        p.hline((x + 7.)..=(x + span), h, stroke);
    }
    let cap = Rect::from_center_size(egui::pos2(x, top), Vec2::new(30., 12.));
    p.rect_filled(cap, 2., ui.visuals().text_color());
    p.hline(
        cap.x_range(),
        top,
        Stroke::new(1., ui.visuals().extreme_bg_color),
    );
    r.widget_info(|| egui::WidgetInfo::slider(true, (*value * 100.).into(), "Visual level"));
    r.on_hover_cursor(egui::CursorIcon::ResizeVertical)
        .on_hover_text("Visual level · Double-click for 100% · Right-click for MIDI learn")
}

impl SymphosApp {
    pub(super) fn open_mixer(&mut self) {
        self.studio.scenes = false;
        self.studio.mixer = true;
        self.ensure_mix_layers();
        self.scene_macros.open = false;
        self.recording.open = false;
        self.signal_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .show_signals = false;
        self.inspecting_signal = false;
    }
    pub(super) fn toggle_mixer(&mut self) {
        if self.studio.mixer {
            self.studio.mixer = false;
        } else {
            self.open_mixer();
        }
    }

    pub(super) fn inspect_mix(&mut self, channel: Option<usize>) {
        self.ensure_mix_layers();
        self.studio.fx_target = channel;
        self.studio.inspecting_scene = false;
        self.studio.inspecting_mix = true;
        if let Some(i) = channel {
            self.selected_pane = i;
        }
        self.inspecting_macro = None;
        self.inspecting_signal = false;
        self.sidebar_open = true;
    }

    pub(super) fn mixer_midi(&mut self, s: &crate::midi::Snapshot) {
        let prev = self.studio.serial.replace(s.serial).unwrap_or(s.serial);
        if let Some((target, after)) = self.studio.learn
            && let Some(e) = s.events.iter().find(|e| {
                e.serial > after
                    && s.enabled.contains(&e.port)
                    && e.message == crate::midi::Message::ControlChange
            })
            && let Some(number) = e.number
        {
            self.begin_edit(true);
            let owner = target
                .and_then(|i| self.panes.get(i))
                .map(|p| p.instance_id().to_owned());
            let level = Target::Mix(owner, Control::Level);
            self.scenes.remote.retain(|a| a.target != level);
            let cc = Some(LevelCc {
                port: e.port,
                channel: e.channel,
                number,
            });
            if let Some(i) = target {
                if let Some(l) = self.panes.get_mut(i).and_then(|p| p.layer.as_mut()) {
                    l.cc = cc;
                }
            } else {
                self.scene_macros.master.cc = cc;
            }
            self.studio.learn = None;
            self.finish_edit();
        }
        if prev >= s.serial {
            return;
        }
        let master = &mut self.scene_macros.master;
        if let Some(v) = master.cc.and_then(|cc| cc.value(s, prev)) {
            master.level = v;
        }
        for l in self.panes.iter_mut().filter_map(|p| p.layer.as_mut()) {
            if let Some(v) = l.cc.and_then(|cc| cc.value(s, prev)) {
                l.opacity = v;
            }
        }
    }

    pub(super) fn mixer_color(&self, channel: Option<usize>) -> Color32 {
        let (color, automatic) = match channel {
            Some(i) => (
                self.panes[i].layer.and_then(|layer| layer.color),
                default_channel_color(&self.theme, i),
            ),
            None => (
                self.scene_macros.master.color,
                Color32::from_rgb(238, 173, 80),
            ),
        };
        color.map_or(automatic, |[r, g, b]| Color32::from_rgb(r, g, b))
    }

    fn strip(&mut self, ui: &mut egui::Ui, channel: Option<usize>, h: f32, width: f32) -> Rect {
        let color = self.mixer_color(channel);
        let selected = self.studio.inspecting_mix && channel == self.studio.fx_target;
        let number = channel
            .and_then(|i| self.panes[i].layer)
            .map_or(0, |layer| layer.order + 1);
        let name = channel.map_or_else(
            || "Master".to_string(),
            |i| format!("{}  {}", number, self.panes[i].layer_name()),
        );
        let (area, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
        workspace_ui::strip_surface(ui, area, color, selected);
        let header = Rect::from_min_size(area.min, Vec2::new(width, 28.));
        if let Some(i) = channel
            && let Some((id, draft, focus)) = &mut self.studio.rename_channel
            && self.panes[i].instance_id() == id
        {
            let mut field = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("mix-name", id.as_str()))
                    .max_rect(header)
                    .layout(Layout::top_down(Align::Min)),
            );
            field.set_clip_rect(header.intersect(ui.clip_rect()));
            if *focus {
                ui.scroll_to_rect(header, None);
            }
            if let Some(save) = workspace_ui::inline_name_field(
                &mut field,
                header,
                draft,
                focus,
                color,
                80,
                |name| name.trim().is_empty() || workspace::valid_name(name.trim()),
            ) {
                let name = std::mem::take(draft);
                self.studio.rename_channel = None;
                if save {
                    self.begin_edit(true);
                    self.panes[i].rename_channel(&name);
                    self.finish_edit();
                }
            }
        } else {
            let ink = contrasting_color(color, Color32::WHITE, Color32::BLACK);
            let title = header.shrink2(Vec2::new(8., 0.));
            if let Some(i) = channel.filter(|&i| !self.panes[i].channel_name().is_empty()) {
                let pane = &self.panes[i];
                let top =
                    Rect::from_min_max(title.min, Pos2::new(title.right(), title.top() + 15.));
                workspace_ui::strip_title(
                    ui,
                    top,
                    format!("{}  {}", number, pane.channel_name()),
                    ink,
                );
                let subtitle = egui::WidgetText::from(
                    RichText::new(pane.visualizer_name()).size(10.0).color(ink),
                )
                .into_galley(
                    ui,
                    Some(egui::TextWrapMode::Truncate),
                    title.width(),
                    FontId::proportional(10.),
                );
                ui.painter_at(title).galley(
                    Pos2::new(title.left(), title.bottom() - subtitle.size().y - 1.),
                    subtitle,
                    ink,
                );
            } else {
                workspace_ui::strip_title(ui, title, name.clone(), ink);
            }
            let response = ui
            .interact(header, ui.id().with("mixer-title"), Sense::click_and_drag())
            .on_hover_and_drag_cursor(egui::CursorIcon::Grab)
            .on_hover_text(if channel.is_some() {
                "Drag horizontally to change layer order, or onto the canvas to show this channel."
            } else {
                "Drag Master onto the canvas or click to inspect its output."
            });
            response.dnd_set_drag_payload(workspace_ui::DragPayload::Mixer(channel));
            #[cfg(test)]
            ui.data_mut(|d| {
                d.insert_temp(egui::Id::new(("test-mixer-title", channel)), response.rect)
            });
            if response.clicked() {
                self.inspect_mix(channel);
            }
            if let Some(i) = channel
                && response.double_clicked()
            {
                self.begin_channel_rename(i);
            }
            crate::dropdown::context_popup(ui, egui::Popup::context_menu(&response)).show(|ui| {
                if let Some(i) = channel
                    && ui.button("Rename channel").clicked()
                {
                    self.begin_channel_rename(i);
                    ui.close();
                }
                if ui
                    .button(if channel.is_some() {
                        "Inspect layer…"
                    } else {
                        "Inspect Master…"
                    })
                    .clicked()
                {
                    self.inspect_mix(channel);
                    ui.close();
                }
                crate::dropdown::menu_separator(ui);
                ui.small("Channel color");
                let mut choice = crate::signals::ui::color_palette(ui, color).map(Some);
                if ui.button("Automatic color").clicked() {
                    choice = Some(None);
                    ui.close();
                }
                if let Some(choice) = choice {
                    self.begin_edit(true);
                    if let Some(i) = channel {
                        self.panes[i].layer.as_mut().unwrap().color = choice;
                    } else {
                        self.scene_macros.master.color = choice;
                    }
                    self.finish_edit();
                }
            });
        }
        let body = Rect::from_min_max(area.min + Vec2::new(8., 36.), area.max - Vec2::splat(8.));
        let mut controls = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("mixer-strip")
                .max_rect(body)
                .layout(Layout::top_down(Align::Min)),
        );
        controls.set_clip_rect(body.intersect(ui.clip_rect()));
        let ui = &mut controls;
        // A compact source monitor gives the same visual identity to the strip and its layer.
        if h >= 242. {
            let (preview, preview_response) =
                ui.allocate_exact_size(Vec2::new(body.width(), 50.), Sense::click_and_drag());
            let output = self.studio.master_preview.as_ref().unwrap_or(&self.output);
            ui.painter().rect_filled(preview, 3., Color32::BLACK);
            if let Some(i) = channel {
                let id = self.panes[i].instance_id();
                if let Some(texture) = output
                    .thumbnail(id)
                    .or_else(|| self.recording.thumbnail(id))
                {
                    crate::output::paint(ui, texture, crate::output::fit(preview, output.canvas()));
                } else {
                    icons::paint(
                        ui,
                        Rect::from_center_size(preview.center(), Vec2::splat(24.)),
                        self.panes[i].kind.icon(),
                        self.theme.muted,
                    );
                }
            } else {
                output.monitor(ui, preview);
            }
            preview_response.dnd_set_drag_payload(workspace_ui::DragPayload::Mixer(channel));
            if preview_response.clicked() {
                self.inspect_mix(channel);
            }
        }
        let owner = channel.map(|i| self.panes[i].instance_id().to_owned());
        let master = &mut self.scene_macros.master;
        let (level, cc, fx) = if let Some(i) = channel {
            let layer = self.panes[i].layer.as_mut().unwrap();
            blend(ui, &mut layer.blend, body.width());
            (&mut layer.opacity, &mut layer.cc, layer.fx)
        } else {
            let view = ui.add_sized(
                [body.width(), 22.],
                egui::Button::new(if self.studio.master_view {
                    "Show panes"
                } else {
                    "View Master"
                }),
            );
            #[cfg(test)]
            ui.data_mut(|d| d.insert_temp(egui::Id::new("test-master-view"), view.rect));
            if view.clicked() {
                self.studio.master_view = !self.studio.master_view;
            }
            (&mut master.level, &mut master.cc, master.fx)
        };
        let height = (ui.available_height() - 56.).max(36.);
        let r = if remote::active(ui) {
            let (rect, r) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
            remote::target(ui, rect, Target::Mix(owner.clone(), Control::Level));
            r
        } else {
            fader(ui, level, height, color)
        };
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::new(("mix-fader", channel)), r.rect));
        crate::dropdown::context_popup(ui, egui::Popup::context_menu(&r)).show(|ui| {
            if ui.button("Learn MIDI CC…").clicked() {
                self.studio.learn = Some((channel, self.studio.serial.unwrap_or(0)));
                ui.close();
            }
            if let Some(input) = *cc
                && ui
                    .button(format!("Remove CC {} · Ch {}", input.number, input.channel))
                    .clicked()
            {
                *cc = None;
                ui.close();
            }
        });
        let mut pct = *level * 100.;
        ui.horizontal(|ui| {
            ui.weak(if channel.is_some() {
                "Opacity"
            } else {
                "Level"
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_sized(
                        [66., 22.],
                        egui::DragValue::new(&mut pct).range(0.0..=100.).suffix("%"),
                    )
                    .changed()
                {
                    *level = pct / 100.;
                }
                if let Some(input) = *cc {
                    ui.small(format!("CC {}", input.number));
                }
            });
        });
        let mut inspect = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let button_width = (ui.available_width() - 4.) * 0.5;
            if let Some(i) = channel {
                let layer = self.panes[i].layer.as_mut().unwrap();
                if remote::active(ui) {
                    let r = ui.add_sized([button_width, 22.], egui::Button::new("Visible"));
                    remote::target(ui, r.rect, Target::Mix(owner.clone(), Control::Visible));
                } else if ui
                    .add_sized(
                        [button_width, 22.],
                        egui::Button::selectable(
                            layer.visible,
                            if layer.visible { "Visible" } else { "Hidden" },
                        ),
                    )
                    .on_hover_text("Include this layer in Master")
                    .clicked()
                {
                    layer.visible = !layer.visible;
                }
            } else {
                if ui
                    .add_sized(
                        [button_width, 22.],
                        egui::Button::selectable(
                            self.studio.master_pane.is_some() && !self.studio.master_view,
                            "Dock",
                        ),
                    )
                    .on_hover_text("Show or hide Master alongside the pane layout")
                    .clicked()
                {
                    if self.studio.master_pane.is_some() && !self.studio.master_view {
                        self.studio.master_pane = None;
                    } else {
                        self.studio.master_pane = Some(Edge::Right);
                        self.studio.master_view = false;
                    }
                }
            }
            inspect = ui
                .add_sized(
                    [button_width, 22.],
                    egui::Button::new(if fx.active() != Effects::default() {
                        "FX •"
                    } else if EffectKind::ALL.iter().any(|&effect| fx.contains(effect)) {
                        "FX ◦"
                    } else {
                        "FX"
                    }),
                )
                .on_hover_text("Edit effects in the inspector")
                .clicked();
        });
        if inspect {
            self.inspect_mix(channel);
        }
        area
    }

    pub(super) fn mixer_dock(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.ensure_mix_layers();
        let gaps = self.appearance.show_panel_gaps;
        let rect = rect.shrink2(Vec2::new(0., workspace_ui::dock_inset(gaps)));
        if rect.width() < 32. || rect.height() < 32. {
            return;
        }
        let radius = if gaps { 7. } else { 0. };
        ui.painter()
            .rect_filled(rect, radius, self.theme.navigation);
        let content = rect.shrink(1.);
        let width = 180_f32.min(content.width() * 0.48);
        let master_rect = Rect::from_min_max(
            Pos2::new(content.right() - width, content.top()),
            content.max,
        );
        let tracks =
            Rect::from_min_max(content.min, Pos2::new(master_rect.left(), content.bottom()));
        let mut panel = ui.new_child(egui::UiBuilder::new().max_rect(content).id_salt("mixer"));
        panel.set_clip_rect(content.intersect(ui.clip_rect()));
        workspace_ui::sidebar_style(&mut panel, &self.theme);
        workspace_ui::dock_style(&mut panel);
        panel.spacing_mut().item_spacing = Vec2::new(0., 5.);
        panel.style_mut().override_font_id = Some(FontId::proportional(12.));
        let mut stack = layers::stack(&self.panes, &self.open_panes());
        if self.studio.fx_target.is_some_and(|i| !stack.contains(&i)) {
            self.studio.fx_target = None;
            self.studio.inspecting_mix = false;
        }
        let mut reorder = None;
        let mut board = panel.new_child(
            egui::UiBuilder::new()
                .max_rect(tracks)
                .id_salt("mix-channels")
                .layout(Layout::top_down(Align::Min)),
        );
        board.set_clip_rect(tracks.intersect(panel.clip_rect()));
        board
            .painter()
            .rect_filled(tracks, 0., board.visuals().extreme_bg_color);
        egui::ScrollArea::both()
            .id_salt("mix-scroll")
            .auto_shrink([false, false])
            .show(&mut board, |ui| {
                let h = ui.available_height().max(200.);
                ui.horizontal_top(|ui| {
                    for (n, &i) in stack.iter().enumerate() {
                        let area = ui.push_id(i, |ui| self.strip(ui, Some(i), h, 180.)).inner;
                        if let Some(payload) =
                            egui::DragAndDrop::payload::<workspace_ui::DragPayload>(ui.ctx())
                            && let workspace_ui::DragPayload::Mixer(Some(source)) = *payload
                            && ui.rect_contains_pointer(area)
                            && tracks.contains(ui.ctx().pointer_interact_pos().unwrap_or_default())
                        {
                            let before =
                                ui.ctx().pointer_interact_pos().unwrap().x < area.center().x;
                            let boundary = n + usize::from(!before);
                            let x = if before { area.left() } else { area.right() };
                            ui.painter().vline(
                                x,
                                area.y_range(),
                                Stroke::new(2., self.theme.accent),
                            );
                            if ui.input(|i| i.pointer.any_released()) {
                                reorder = Some((source, boundary));
                            }
                        }
                    }
                    let free = (tracks.right() - ui.next_widget_position().x).max(0.);
                    let (empty, _) = ui.allocate_exact_size(Vec2::new(free, h), Sense::hover());
                    if let Some(payload) =
                        egui::DragAndDrop::payload::<workspace_ui::DragPayload>(ui.ctx())
                        && let workspace_ui::DragPayload::Mixer(Some(source)) = *payload
                        && ui.rect_contains_pointer(empty)
                        && free > 0.
                    {
                        ui.painter().vline(
                            empty.left(),
                            empty.y_range(),
                            Stroke::new(2., self.theme.accent),
                        );
                        if ui.input(|i| i.pointer.any_released()) {
                            reorder = Some((source, stack.len()));
                        }
                    }
                });
            });
        if let Some((source, boundary)) = reorder
            && let Some(from) = stack.iter().position(|&i| i == source)
        {
            stack.remove(from);
            stack.insert(
                boundary
                    .saturating_sub(usize::from(from < boundary))
                    .min(stack.len()),
                source,
            );
            self.begin_edit(true);
            self.apply_mixer_order(&stack);
            self.finish_edit();
            egui::DragAndDrop::clear_payload(ui.ctx());
        }
        let mut master = panel.new_child(
            egui::UiBuilder::new()
                .id_salt("master-strip")
                .max_rect(master_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        master.set_clip_rect(master_rect.intersect(panel.clip_rect()));
        egui::ScrollArea::vertical()
            .id_salt("master-scroll")
            .auto_shrink([false, false])
            .show(&mut master, |ui| {
                let height = ui.available_height().max(200.);
                self.strip(ui, None, height, width);
            });
        if gaps {
            workspace_ui::rounded_content_corners(ui, content, radius - 1., self.theme.navigation);
        }
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1., self.theme.foreground.gamma_multiply(0.22)),
            egui::StrokeKind::Inside,
        );
    }

    pub(super) fn mix_inspector(&mut self, ui: &mut egui::Ui) {
        workspace_ui::inspector_style(ui, &self.theme);
        let target = self
            .studio
            .fx_target
            .filter(|&i| self.open_panes().contains(&i));
        let (title, subtitle, icon) = target.map_or_else(
            || {
                (
                    "Master".to_owned(),
                    "Final composition".to_owned(),
                    Icon::Mixer,
                )
            },
            |i| {
                (
                    self.panes[i].layer_name().into_owned(),
                    self.panes[i].visualizer_name().to_string(),
                    self.panes[i].kind.icon(),
                )
            },
        );
        let metadata = if target.is_none() {
            let [w, h] = self.output.canvas();
            format!(
                "{w} × {h} · {} layers",
                layers::stack(&self.panes, &self.open_panes()).len()
            )
        } else {
            "Layer properties".into()
        };
        if workspace_ui::sidebar_header(
            ui,
            icon,
            &title,
            &subtitle,
            &metadata,
            "Close mixer inspector",
        )
        .clicked()
        {
            self.sidebar_open = false;
        }
        workspace_ui::inspector_scroll(ui, ("mix-properties", target), |ui| {
            if let Some(i) = target {
                ui.strong("Layer");
                self.layer_source(ui, i);
                let id = self.panes[i].instance_id().to_owned();
                if let Some(layer) = &mut self.panes[i].layer {
                    crate::modules::property_row(ui, "Blend", |ui| {
                        blend(ui, &mut layer.blend, ui.available_width())
                    });
                    mix_amount(
                        ui,
                        Some(&id),
                        Control::Level,
                        "Opacity",
                        &mut layer.opacity,
                        0.0..=1.,
                        1.,
                    );
                    ui.checkbox(&mut layer.visible, "Visible in Master");
                    ui.separator();
                    ui.strong("Transform");
                    mix_amount(
                        ui,
                        Some(&id),
                        Control::Scale,
                        "Scale",
                        &mut layer.scale,
                        0.1..=3.,
                        1.,
                    );
                    mix_amount(ui, Some(&id), Control::X, "X", &mut layer.x, -1.0..=1., 0.);
                    mix_amount(ui, Some(&id), Control::Y, "Y", &mut layer.y, -1.0..=1., 0.);
                    ui.separator();
                    rack(ui, &mut layer.fx, Some(&id));
                }
                if ui.button("Visualizer settings…").clicked() {
                    self.inspect_panel(i);
                }
            } else {
                self.output_window_toggle(ui);
                ui.separator();
                ui.strong("Output");
                self.output.format_controls(ui, self.recording.active());
                let ids = self.open_panes();
                self.output.routing(
                    ui,
                    &self.panes,
                    &ids,
                    self.selected_pane,
                    self.recording.active(),
                );
                ui.separator();
                mix_amount(
                    ui,
                    None,
                    Control::Level,
                    "Master level",
                    &mut self.scene_macros.master.level,
                    0.0..=1.,
                    1.,
                );
                ui.separator();
                rack(ui, &mut self.scene_macros.master.fx, None);
                ui.separator();
                self.background.controls(ui);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_chooser_adds_adjustable_cards_and_preserves_bypassed_values() {
        let context = egui::Context::default();
        context.style_mut_of(egui::Theme::Dark, |style| style.animation_time = 0.0);
        let mut effects = Effects::default();
        let render = |effects: &mut Effects, events| {
            let mut out = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(280., 900.))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    workspace_ui::inspector_controls_style(ui, &AppTheme::default());
                    rack(ui, effects, None);
                },
            );
            out.textures_delta.clear();
        };
        let press = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        let click = |effects: &mut Effects, id| {
            let rect: Rect = context.data(|data| data.get_temp(id)).unwrap();
            assert!(
                rect.left() >= 0. && rect.right() <= 280.,
                "Control outside inspector: {rect:?}"
            );
            let pos = rect.center();
            for pressed in [true, false] {
                render(
                    effects,
                    vec![egui::Event::PointerMoved(pos), press(pos, pressed)],
                );
            }
            render(effects, vec![]);
        };
        for _ in 0..2 {
            render(&mut effects, vec![]);
        }
        click(&mut effects, egui::Id::new("add-effect"));
        let name = EffectKind::Chromatic.label();
        click(&mut effects, egui::Id::new(("choose-effect", name)));
        assert!(effects.contains(EffectKind::Chromatic));
        assert_eq!(effects.chromatic, 0.28);
        click(&mut effects, egui::Id::new(("bypass-effect", name)));
        assert_eq!(effects.active().chromatic, 0.);
        assert_eq!(effects.chromatic, 0.28);
        click(&mut effects, egui::Id::new(("bypass-effect", name)));
        assert_eq!(effects.active().chromatic, 0.28);
        click(&mut effects, egui::Id::new(("remove-effect", name)));
        assert_eq!(effects, Effects::default());
    }
}

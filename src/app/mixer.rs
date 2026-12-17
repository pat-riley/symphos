//! Source faders, Master and the currently selected channel's effects rack.
use super::*;
use crate::layers::{self, Blend, Effects, LevelCc};

pub(super) fn channel_color(theme: &AppTheme, index: usize) -> Color32 {
    let colors = [
        theme.accent,
        theme.accent_alt,
        Color32::from_rgb(211, 138, 250),
        Color32::from_rgb(69, 204, 155),
    ];
    colors[index % colors.len()]
}

pub(super) fn blend(ui: &mut egui::Ui, value: &mut Blend, width: f32) {
    crate::dropdown::ComboBox::from_id_salt("blend")
        .width(width)
        .control_height(22.)
        .selected_text(format!("{value:?}"))
        .show_ui(ui, |ui| {
            for b in [Blend::Normal, Blend::Screen, Blend::Add, Blend::Multiply] {
                ui.selectable_value(value, b, format!("{b:?}"));
            }
        });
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

fn rack(ui: &mut egui::Ui, fx: &mut Effects) {
    ui.horizontal(|ui| {
        ui.strong("Effects");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("Reset").clicked() {
                *fx = Effects::default();
            }
            ui.toggle_value(&mut fx.bypass, "Bypass");
        });
    });
    ui.add_enabled_ui(!fx.bypass, |ui| {
        amount(ui, "Exposure", &mut fx.exposure, -2.0..=2., 0.);
        amount(ui, "Contrast", &mut fx.contrast, 0.0..=2., 1.);
        amount(ui, "Saturation", &mut fx.saturation, 0.0..=2., 1.);
        amount(ui, "Bloom", &mut fx.bloom, 0.0..=1., 0.);
        amount(ui, "Grain", &mut fx.grain, 0.0..=1., 0.);
        amount(ui, "Vignette", &mut fx.vignette, 0.0..=1., 0.);
    });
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
        self.studio.mixer = true;
        self.studio.rack_only = false;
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

    fn strip(
        &mut self,
        ui: &mut egui::Ui,
        channel: Option<usize>,
        h: f32,
        width: f32,
        color: Color32,
    ) {
        let selected = channel == self.studio.fx_target;
        let name = channel.map_or_else(
            || "Master".to_string(),
            |i| format!("{}  {}", i + 1, self.panes[i].layer_name()),
        );
        ui.allocate_ui_with_layout(Vec2::new(width, h), Layout::top_down(Align::Min), |ui| {
            let frame = egui::Frame::new()
                .fill(if selected {
                    self.theme.card
                } else {
                    self.theme.panel
                })
                .corner_radius(3)
                .inner_margin(6);
            frame.show(ui, |ui| {
                ui.set_width(width - 12.);
                let left = ui.cursor().min;
                ui.painter().hline(
                    left.x..=left.x + (width - 12.),
                    left.y - 4.,
                    Stroke::new(2., color),
                );
                let response = ui.add_sized(
                    [(width - 12.), 22.],
                    egui::Button::new(RichText::new(&name).strong().size(12.))
                        .selected(selected)
                        .truncate(),
                );
                if response
                    .on_hover_text(format!("{name} · Edit effects"))
                    .clicked()
                {
                    self.studio.fx_target = channel;
                    if let Some(i) = channel {
                        self.selected_pane = i;
                    }
                }
                let master = &mut self.scene_macros.master;
                let (level, cc, fx) = if let Some(i) = channel {
                    let layer = self.panes[i].layer.as_mut().unwrap();
                    blend(ui, &mut layer.blend, width - 12.);
                    (&mut layer.opacity, &mut layer.cc, layer.fx)
                } else {
                    if ui
                        .add_sized(
                            [(width - 12.), 22.],
                            egui::Button::new(if self.studio.master_view {
                                "Show panes"
                            } else {
                                "View Master"
                            }),
                        )
                        .clicked()
                    {
                        self.studio.master_view = !self.studio.master_view;
                    }
                    (&mut master.level, &mut master.cc, master.fx)
                };
                let r = fader(ui, level, (h - 128.).max(64.), color);
                #[cfg(test)]
                ui.data_mut(|d| d.insert_temp(egui::Id::new(("mix-fader", channel)), r.rect));
                r.context_menu(|ui| {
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
                ui.horizontal(|ui| {
                    let mut pct = *level * 100.;
                    if ui
                        .add(egui::DragValue::new(&mut pct).range(0.0..=100.).suffix("%"))
                        .changed()
                    {
                        *level = pct / 100.;
                    }
                    if width < 104. && cc.is_none() {
                        return;
                    }
                    if let Some(input) = *cc {
                        ui.small(format!("CC {}", input.number));
                    } else {
                        ui.small(if channel.is_some() {
                            "Opacity"
                        } else {
                            "Level"
                        });
                    }
                });
                ui.horizontal(|ui| {
                    if let Some(i) = channel {
                        let l = self.panes[i].layer.as_mut().unwrap();
                        ui.toggle_value(&mut l.visible, "On")
                            .on_hover_text("Include in Master");
                    } else {
                        ui.label("Main");
                    }
                    if ui
                        .selectable_label(
                            selected,
                            if fx.active() == Effects::default() {
                                "FX"
                            } else {
                                "FX •"
                            },
                        )
                        .clicked()
                    {
                        self.studio.fx_target = channel;
                        self.studio.rack_only = true;
                    }
                });
            });
        });
    }

    pub(super) fn mixer_dock(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let show_gaps = self.appearance.show_panel_gaps;
        let rect = rect.shrink(workspace_ui::dock_inset(show_gaps));
        if rect.width() < 32. || rect.height() < 32. {
            return;
        }
        ui.painter().rect_filled(
            rect,
            if show_gaps { 7.0 } else { 0.0 },
            self.theme.navigation,
        );
        let mut panel = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink(8.))
                .id_salt("mixer"),
        );
        panel.set_clip_rect(rect.intersect(ui.clip_rect()));
        workspace_ui::inspector_controls_style(&mut panel, &self.theme);
        panel.spacing_mut().item_spacing = Vec2::new(6., 4.);
        panel.visuals_mut().selection.bg_fill = self.theme.accent;
        panel.style_mut().override_font_id = Some(FontId::proportional(12.));
        panel.spacing_mut().interact_size.y = 21.;
        let ids = self.open_panes();
        let stack = layers::stack(&self.panes, &ids);
        if self.studio.fx_target.is_some_and(|i| !stack.contains(&i)) {
            self.studio.fx_target = None;
        }
        if !self.follow_master(&mut panel) {
            return;
        }
        let target = self.studio.fx_target;
        let narrow = panel.available_width() < (1 + stack.len()) as f32 * 116. + 208.;
        let label = target
            .map_or("Master", |i| self.panes[i].layer_name())
            .to_owned();
        panel.horizontal_wrapped(|ui| {
            if ui.button("Layers").clicked() {
                self.manager.library_open = true;
                self.manager.browser_tab = workspace_ui::BrowserTab::Layers;
            }
            self.master_pane_button(ui);
            self.add_layer_menu(ui, &ids, &stack);
            if stack.is_empty() && ids.len() > 1 && ui.button("Mix panes").clicked() {
                for &i in ids.iter().take(layers::MAX_LAYERS) {
                    self.toggle_layer(i);
                }
            }
            if narrow {
                if ui
                    .button(if self.studio.rack_only {
                        "Faders"
                    } else {
                        "Effects"
                    })
                    .clicked()
                {
                    self.studio.rack_only = !self.studio.rack_only;
                }
                ui.weak(label);
            } else {
                ui.weak(format!("Effects  /  {label}"));
            }
            if !narrow && ui.available_width() > 145. {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.mixer_output_controls(ui)
                });
            }
        });
        let h = panel.available_height().max(206.);
        let available = panel.available_width();
        let channels = (1 + stack.len()) as f32;
        let only_fx = narrow && self.studio.rack_only;
        let width = if narrow {
            (available / channels - 6.).clamp(94., 136.)
        } else {
            ((available - 240.) / channels - 6.).clamp(110., 158.)
        };
        let fixed = (width + 6.) * channels;
        let preview = self.studio.master_pane.is_none()
            && !self.studio.master_view
            && available >= fixed + 420.;
        let rack_width = if only_fx {
            available.max(198.)
        } else {
            (available - fixed - if preview { 194. } else { 12. }).clamp(198., 364.)
        };
        egui::ScrollArea::both()
            .id_salt("mix-channels")
            .auto_shrink([false, false])
            .show(&mut panel, |ui| {
                ui.horizontal_top(|ui| {
                    if preview {
                        ui.allocate_ui_with_layout(
                            Vec2::new(180., h),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.strong("Master preview");
                                self.mixer_monitor(ui, (h - 62.).clamp(68., 158.));
                                if ui.button("View Master").clicked() {
                                    self.studio.master_view = true;
                                }
                            },
                        );
                    }
                    if !only_fx {
                        let master = |app: &mut Self, ui: &mut egui::Ui| {
                            ui.push_id("master", |ui| {
                                app.strip(ui, None, h, width, Color32::from_rgb(247, 169, 69))
                            });
                        };
                        if narrow {
                            master(self, ui);
                        }
                        for (n, &i) in stack.iter().enumerate() {
                            let color = channel_color(&self.theme, n);
                            ui.push_id(i, |ui| self.strip(ui, Some(i), h, width, color));
                        }
                        if !narrow {
                            master(self, ui);
                        }
                    }
                    if narrow && !only_fx {
                        return;
                    }
                    ui.allocate_ui_with_layout(
                        Vec2::new(rack_width, h),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(rack_width);
                            let fx = match target {
                                Some(i) => &mut self.panes[i].layer.as_mut().unwrap().fx,
                                None => &mut self.scene_macros.master.fx,
                            };
                            ui.push_id(("fx", target), |ui| rack(ui, fx));
                        },
                    );
                });
            });
    }
}

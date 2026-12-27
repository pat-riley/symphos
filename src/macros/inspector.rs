//! Macro details use the same property rows as component and signal inspectors.
use super::*;
use crate::help::HoverHelp;
use crate::{
    icons::Icon,
    modules::{ModulePane, inspector_section, property_row},
    workspace_ui,
};
use scene::{InspectAction, SceneMacros};

impl SceneMacros {
    pub fn inspector(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        theme: &AppTheme,
        panes: &mut [ModulePane],
        shared: &signals::ui::Shared,
        project: bool,
    ) -> InspectAction {
        let Some(pane) = panes.first() else {
            return InspectAction::None;
        };
        let slots = self.edit_slots_mut(project, &pane.target_context());
        let Some(slot) = slots.get(index) else {
            return InspectAction::None;
        };
        workspace_ui::inspector_style(ui, theme);
        let title = slot_title(slot, index);
        if workspace_ui::sidebar_header(
            ui,
            Icon::AudioMappings,
            &title,
            "Macro inspector",
            &format!(
                "{} · Macro {}",
                if project {
                    "Project".into()
                } else {
                    pane.display_name()
                },
                index + 1
            ),
            "Close the macro inspector",
        )
        .clicked()
        {
            return InspectAction::Close;
        }
        let (bank, snapshot) = {
            let panel = shared.lock().unwrap_or_else(|e| e.into_inner());
            (panel.bank.clone(), panel.snapshot.clone())
        };
        let mut components = scene::components(panes, slots);
        for c in &mut components {
            c.update_effective(slots, Some(&snapshot));
        }
        let position = slot
            .routes()
            .find_map(|(t, p, r)| {
                components
                    .iter()
                    .find(|c| &c.target == t)
                    .and_then(|c| c.base(p))
                    .map(|v| r.position(p, v / p.scale))
            })
            .unwrap_or(0.);
        let mut action = InspectAction::None;
        let slot = &mut slots[index];
        let source = slot
            .signal
            .and_then(|id| bank.channels.iter().find(|d| d.id == id));
        let color = slot.display_color(source, slot.channel_tint(ui, theme.accent));
        workspace_ui::inspector_scroll(ui, ("macro-inspector", index), |ui| {
            inspector_section(ui, "Destinations", |ui| {
                if slot.full() {
                    ui.weak("Destination limit reached.");
                } else if ui
                    .add_sized(
                        [ui.available_width(), 24.],
                        egui::Button::new(if slot.parameter.is_some() {
                            "+ Add destination"
                        } else {
                            "+ Map parameter"
                        }),
                    )
                    .clicked()
                {
                    super::mapping::arm(ui.ctx(), index);
                }
                if slot.parameter.is_none() {
                    ui.weak("Choose a parameter or drop its label on the macro.");
                }
                let mut remove = None;
                let mut edit = None;
                for (i, (target, p, travel)) in slot.routes().enumerate() {
                    ui.push_id((&target.pane, &p.field, i), |ui| {
                        ui.add_space(4.);
                        ui.separator();
                        ui.horizontal(|ui| {
                            if crate::icons::sized_button(
                                ui,
                                Icon::Close,
                                false,
                                19.,
                                "Remove this destination and keep its manual value",
                            )
                            .clicked()
                            {
                                remove = Some(i);
                            }
                            ui.add(
                                egui::Label::new(egui::RichText::new(&p.label).strong()).truncate(),
                            )
                            .on_hover_text(&p.label);
                        });
                        let Some(c) = components.iter_mut().find(|c| &c.target == target) else {
                            ui.weak("Instrument unavailable · mapping retained");
                            return;
                        };
                        ui.add(egui::Label::new(egui::RichText::new(&c.label).weak()).truncate())
                            .on_hover_text(&c.label);
                        let Some(raw) = c.base(p) else {
                            ui.weak("Parameter unavailable");
                            return;
                        };
                        let base = raw / p.scale;
                        let live = c
                            .effective
                            .iter()
                            .find(|(field, _)| field == &p.field)
                            .map_or(base, |(_, v)| *v / p.scale);
                        let mut range = travel;
                        ui.horizontal(|ui| {
                            let width =
                                ((ui.available_width() - 2. * ui.spacing().item_spacing.x - 28.)
                                    / 2.)
                                    .floor();
                            endpoint(ui, p, &mut range.start, "From", width);
                            if reverse_button(ui) {
                                std::mem::swap(&mut range.start, &mut range.end);
                            }
                            endpoint(ui, p, &mut range.end, "To", width);
                        });
                        range_meter(ui, travel, p.normalized(base), p.normalized(live), color);
                        ui.horizontal(|ui| {
                            ui.weak("Live value");
                            let name = if slot.signal.is_some() && !slot.enabled {
                                "Bypassed"
                            } else {
                                source.map_or("Manual", |s| s.name.as_str())
                            };
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.monospace(if p.integer {
                                        format!("{live:.0}")
                                    } else {
                                        format!("{live:.3}")
                                    });
                                    ui.add(
                                        egui::Label::new(egui::RichText::new(name).color(color))
                                            .truncate(),
                                    )
                                    .on_hover_text(source.map_or(name, |s| s.detector_label()));
                                },
                            );
                        });
                        ui.horizontal(|ui| {
                            if ui.button("Reset value").clicked() {
                                set(&mut c.settings, &p.field, p.default * p.scale);
                            }
                            if ui.button("Full range").clicked() {
                                range = Travel::default();
                            }
                        });
                        ui.collapsing("Details", |ui| {
                            property_row(ui, "Manual value", |ui| {
                                let mut value = base;
                                if ui
                                    .add_sized(
                                        [ui.available_width(), 22.],
                                        egui::DragValue::new(&mut value)
                                            .speed((p.max - p.min) / 500.)
                                            .range(p.safe_min..=p.safe_max)
                                            .max_decimals(if p.integer { 0 } else { 3 }),
                                    )
                                    .changed()
                                {
                                    set(&mut c.settings, &p.field, value * p.scale);
                                }
                            });
                            value_row(ui, "Default", &format!("{:.3}", p.default));
                            crate::midi::mapping::menu(ui, target, p);
                            #[cfg(target_os = "macos")]
                            crate::controller::menu(ui, target, p);
                        });
                        if range != travel
                            && range.valid()
                            && p.value(range.start) != p.value(range.end)
                        {
                            set(&mut c.settings, &p.field, range.value(p, position));
                            edit = Some((i, range));
                        }
                    });
                }
                if let Some((i, range)) = edit {
                    slot.starter = None;
                    if i == 0 {
                        slot.travel = range;
                    } else {
                        slot.destinations[i - 1].travel = range;
                    }
                }
                if let Some(i) = remove {
                    slot.remove_destination(i);
                }
            });
            inspector_section(ui, "Modulation", |ui| {
                property_row(ui, "Source", |ui| {
                    let selected = slot
                        .signal
                        .and_then(|id| bank.channels.iter().find(|d| d.id == id))
                        .map_or("None", |d| d.name.as_str());
                    let previous = slot.signal;
                    crate::dropdown::ComboBox::from_id_salt("macro-inspector-source")
                        .width(ui.available_width())
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            let mut panel = shared.lock().unwrap_or_else(|e| e.into_inner());
                            signals::ui::modulation_source_options(
                                ui,
                                &mut panel.bank,
                                &mut slot.signal,
                            );
                        });
                    if slot.signal != previous {
                        slot.enabled = true;
                    }
                });
                if let Some(id) = slot.signal {
                    property_row(ui, "Enabled", |ui| {
                        ui.checkbox(&mut slot.enabled, "");
                    });
                    property_row(ui, "Strength", |ui| {
                        let mut depth = slot.depth * 100.0;
                        if ui
                            .add_sized(
                                egui::vec2(ui.available_width(), 22.0),
                                egui::DragValue::new(&mut depth)
                                    .range(-1200.0..=1200.0)
                                    .speed(0.5)
                                    .suffix("%")
                                    .max_decimals(1),
                            )
                            .changed()
                        {
                            slot.depth = depth / 100.0;
                        }
                    });
                    ui.collapsing("Signal range", |ui| {
                        property_row(ui, "Invert", |ui| {
                            ui.checkbox(&mut slot.invert, "");
                        });
                        property_row(ui, "Range start", |ui| {
                            ui.add_sized(
                                egui::vec2(ui.available_width(), 22.0),
                                egui::DragValue::new(&mut slot.output_min)
                                    .range(0.0..=slot.output_max)
                                    .speed(0.01),
                            );
                        });
                        property_row(ui, "Range end", |ui| {
                            ui.add_sized(
                                egui::vec2(ui.available_width(), 22.0),
                                egui::DragValue::new(&mut slot.output_max)
                                    .range(slot.output_min..=1.0)
                                    .speed(0.01),
                            );
                        });
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Inspect source").clicked() {
                            action = InspectAction::Signal(id);
                        }
                        if let Some(sample) = snapshot.values.get(&id) {
                            ui.weak(format!("{}  {:+.2}", sample.status.label(), sample.value));
                        }
                    });
                } else if bank.channels.is_empty() {
                    ui.weak("Create modulation sources in Signals.");
                }
            });
            inspector_section(ui, "Macro", |ui| {
                property_row(ui, "Name", |ui| {
                    let mut name = slot.name.clone().unwrap_or_default();
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut name)
                                .hint_text("Automatic")
                                .char_limit(80)
                                .desired_width(ui.available_width()),
                        )
                        .changed()
                    {
                        if name.trim().is_empty() {
                            slot.name = None;
                        } else if crate::workspace::valid_name(&name) {
                            slot.name = Some(name);
                        }
                    }
                });
                property_row(ui, "Color mode", |ui| {
                    let mut automatic = slot.color.is_none();
                    if ui.checkbox(&mut automatic, "Auto").changed() {
                        let [r, g, b, _] = color.to_array();
                        slot.color = (!automatic).then_some([r, g, b]);
                    }
                });
                if let Some(color) = &mut slot.color {
                    property_row(ui, "Color", |ui| {
                        crate::color_picker::color_edit_button_srgba(
                            ui,
                            color,
                            &mut slot.color_alpha,
                        );
                    });
                }
            });
        });
        for c in components {
            c.commit(panes);
        }
        action
    }
}

fn value_row(ui: &mut egui::Ui, label: &str, value: &str) {
    property_row(ui, label, |ui| {
        ui.add(egui::Label::new(value).truncate())
            .help_fallback(|| {
                format!(
                    "{label}\n{}\n{value}",
                    crate::help::control_description(label)
                )
            });
    });
}

fn endpoint(ui: &mut egui::Ui, p: &ParameterSpec, n: &mut f32, label: &str, width: f32) {
    let mut value = p.value(*n);
    let speed = if p.logarithmic {
        value * 0.01
    } else {
        (p.max - p.min) / 400.
    };
    if ui
        .add_sized(
            [width, 22.],
            egui::DragValue::new(&mut value)
                .prefix(format!("{label} "))
                .speed(speed)
                .range(p.min..=p.max)
                .max_decimals(if p.integer { 0 } else { 3 }),
        )
        .on_hover_text(format!("{label} · {}\nDrag or type a value", p.label))
        .changed()
    {
        *n = p.normalized(value);
    }
}
fn range_meter(ui: &mut egui::Ui, travel: Travel, base: f32, live: f32, color: egui::Color32) {
    let (r, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.), egui::Sense::hover());
    let r = r.shrink2(Vec2::new(4., 0.));
    let point = |n| egui::pos2(egui::lerp(r.x_range(), n), r.center().y);
    let paint = ui.painter();
    paint.line_segment([point(0.), point(1.)], (3., ui.visuals().extreme_bg_color));
    paint.line_segment(
        [point(travel.start), point(travel.end)],
        (3., color.gamma_multiply(0.65)),
    );
    paint.vline(point(base).x, r.y_range(), (1., ui.visuals().text_color()));
    paint.circle_filled(point(live), 4., color);
    response.on_hover_text("The bar shows the assigned range. The line marks the manual value and the dot tracks live output.");
}

fn reverse_button(ui: &mut egui::Ui) -> bool {
    let response = ui
        .add_sized([28., 22.], egui::Button::new(""))
        .on_hover_text("Reverse this destination");
    let center = response.rect.center();
    let stroke = egui::Stroke::new(1.3, ui.style().interact(&response).fg_stroke.color);
    for sign in [-1., 1.] {
        let tip = center + Vec2::new(6., -2.) * sign;
        ui.painter()
            .line_segment([tip - Vec2::new(12. * sign, 0.), tip], stroke);
        ui.painter()
            .line_segment([tip, tip - Vec2::new(3., 3.) * sign], stroke);
    }
    response.clicked()
}

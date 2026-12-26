use super::*;
use crate::modules::{property_row, settings_group};
use crate::scenes::{
    Scene,
    launch::{Animation, Curve, Grid, Scope as MotionScope},
};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Mixed,
    Default,
    Cut,
    Fade,
    Animate,
}

fn choice<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    property_row(ui, label, |ui| {
        let selected = options
            .iter()
            .find(|(v, _)| v == value)
            .map_or("—", |(_, text)| *text);
        crate::dropdown::ComboBox::from_id_salt(label)
            .width(ui.available_width())
            .selected_text(selected)
            .truncate()
            .show_ui(ui, |ui| {
                for &(v, text) in options {
                    ui.selectable_value(value, v, text);
                }
            });
    });
}

fn curve_preview(ui: &mut egui::Ui, curve: Curve, progress: Option<f32>, color: Color32) {
    let (bounds, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.), Sense::hover());
    let plot = bounds.shrink(6.);
    let painter = ui.painter();
    painter.rect_filled(bounds, 3., ui.visuals().extreme_bg_color);
    let point = |t: f32| {
        egui::pos2(
            plot.left() + plot.width() * t,
            plot.bottom() - plot.height() * curve.sample(t),
        )
    };
    for i in 1..4 {
        painter.vline(
            point(i as f32 / 4.).x,
            plot.y_range(),
            Stroke::new(1., ui.visuals().text_color().gamma_multiply(0.12)),
        );
    }
    painter.add(egui::Shape::line(
        (0..=48).map(|i| point(i as f32 / 48.)).collect(),
        Stroke::new(1.75, color),
    ));
    for t in [0., 1.] {
        painter.circle_filled(point(t), 2.5, color);
    }
    if let Some(t) = progress {
        painter.vline(point(t).x, plot.y_range(), Stroke::new(1., color));
        painter.circle_filled(point(t), 4., ui.visuals().text_color());
        ui.ctx().request_repaint();
    }
}

impl SymphosApp {
    /// Only changed controls propagate to a selection. Opening the inspector or
    /// editing launch timing must never flatten different transition settings.
    pub(super) fn launch_controls(&mut self, ui: &mut egui::Ui, ids: &[u64], master: bool) {
        let Some(grid) = self.scenes.launcher.as_ref() else {
            return;
        };
        let global = self.studio.transport.grid;
        let Some(&id) = ids.last() else {
            if master {
                settings_group(ui, "Launch", |ui| {
                    property_row(ui, "Timing", |ui| {
                        ui.strong(global.label());
                    });
                    ui.weak("Launching an empty row clears the mix.");
                });
            }
            return;
        };
        let Some(clip) = grid.clip(id) else {
            return;
        };
        let clock = &self.studio.transport;
        let bpm = clock.bpm();
        let progress = grid
            .slot_of(id)
            .and_then(|slot| self.track_pane(crate::scenes::launcher::col(slot)))
            .filter(|_| grid.playing(id))
            .and_then(|i| self.panes[i].animation_progress());
        let mut launch = clip.launch;
        let mut fade = clip.fade_seconds;
        let before = (launch, fade);
        let mut mode = mode_for(clip);
        let can_animate = ids.iter().filter_map(|&id| grid.clip(id)).all(|s| {
            !matches!(
                s.state.panes[0].kind,
                ModuleKind::External | ModuleKind::Milkdrop
            )
        });
        let mixed = ids
            .iter()
            .filter_map(|&id| grid.clip(id))
            .any(|s| s.launch.animation != launch.animation || s.fade_seconds != fade);
        let mixed_timing = ids
            .iter()
            .filter_map(|&id| grid.clip(id))
            .any(|c| c.launch.grid != launch.grid);
        let mut timing = (!mixed_timing).then_some(launch.grid);
        if mixed {
            mode = Mode::Mixed;
        }
        settings_group(ui, "Launch", |ui| {
            if master {
                property_row(ui, "Timing", |ui| {
                    ui.strong(global.label());
                });
                ui.weak("All tracks launch together. Empty slots clear their tracks.");
            } else {
                property_row(ui, "Timing", |ui| {
                    let label = format!("Global · {}", global.label());
                    crate::dropdown::ComboBox::from_id_salt("launch-grid")
                        .width(ui.available_width())
                        .selected_text(match timing {
                            Some(Some(grid)) => grid.label().to_owned(),
                            Some(None) => label.clone(),
                            None => "Mixed".to_owned(),
                        })
                        .truncate()
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut timing, Some(None), label);
                            for value in Grid::ALL {
                                ui.selectable_value(&mut timing, Some(Some(value)), value.label());
                            }
                        });
                });
                ui.weak("Individual clip timing. Master uses the global grid.");
            }
        });
        settings_group(ui, "Transition", |ui| {
            if mixed {
                ui.weak("Mixed transitions · edits apply to selected clips");
            }
            let default = if self.output.fade_seconds > 0. {
                format!("Default · {:.2} s", self.output.fade_seconds)
            } else {
                "Default · Cut".into()
            };
            let old = mode;
            let mut modes = vec![
                (Mode::Default, default.as_str()),
                (Mode::Cut, "Cut"),
                (Mode::Fade, "Crossfade"),
            ];
            if can_animate {
                modes.push((Mode::Animate, "Animate"));
            }
            choice(ui, "Mode", &mut mode, &modes);
            if mode != old {
                launch.animation = (mode == Mode::Animate).then(Animation::default);
                fade = match mode {
                    Mode::Cut => Some(0.),
                    Mode::Fade => Some(0.5),
                    _ => None,
                };
            }
            if mode == Mode::Mixed {
                return;
            }
            if let Some(a) = &mut launch.animation {
                choice(
                    ui,
                    "Animate",
                    &mut a.scope,
                    &[
                        (MotionScope::Both, "Both"),
                        (MotionScope::Camera, "Camera"),
                        (MotionScope::Parameters, "Parameters"),
                    ],
                );
                let beats = a.beats;
                choice(
                    ui,
                    "Time base",
                    &mut a.beats,
                    &[(false, "Seconds"), (true, "Beats")],
                );
                if beats != a.beats {
                    a.duration =
                        (a.duration * if a.beats { bpm / 60. } else { 60. / bpm }).clamp(0.05, 32.);
                }
                property_row(ui, "Duration", |ui| {
                    ui.add(
                        egui::DragValue::new(&mut a.duration)
                            .range(0.05..=32.)
                            .speed(if a.beats { 0.125 } else { 0.02 })
                            .fixed_decimals(2)
                            .suffix(if a.beats { " beats" } else { " s" }),
                    );
                });
                choice(
                    ui,
                    "Easing",
                    &mut a.curve,
                    &[
                        (Curve::Smooth, "Smooth"),
                        (Curve::Linear, "Linear"),
                        (Curve::EaseIn, "Ease in"),
                        (Curve::EaseOut, "Ease out"),
                    ],
                );
                curve_preview(ui, a.curve, progress, self.theme.accent);
                ui.weak(match a.scope {
                    MotionScope::Both => "Glide the camera and continuous controls together.",
                    MotionScope::Camera => {
                        "Move to the saved view. Other controls switch immediately."
                    }
                    MotionScope::Parameters => {
                        "Blend continuous controls. The camera switches immediately."
                    }
                });
            } else if let Some(seconds) = &mut fade
                && *seconds > 0.
            {
                property_row(ui, "Duration", |ui| {
                    ui.add(
                        egui::DragValue::new(seconds)
                            .speed(0.01)
                            .range(0.05..=2.)
                            .fixed_decimals(2)
                            .suffix(" s"),
                    );
                });
                curve_preview(ui, Curve::Smooth, None, self.theme.accent);
                ui.weak("Fade from the last frame into this clip.");
            } else {
                ui.weak("This setting applies when you launch into the clip.");
            }
        });
        let change_timing = timing.is_some_and(|t| mixed_timing || before.0.grid != t);
        let change_transition = (mixed && mode != Mode::Mixed)
            || before.0.animation != launch.animation
            || before.1 != fade;
        if !change_timing && !change_transition {
            return;
        }
        let grid = self.scenes.launcher.as_mut().unwrap();
        for &id in ids {
            let Some(clip) = grid.clip_mut(id) else {
                continue;
            };
            if let Some(timing) = timing
                && change_timing
            {
                clip.launch.grid = timing;
            }
            if change_transition {
                clip.launch.animation = launch.animation;
                clip.fade_seconds = fade;
            }
        }
    }
}
fn mode_for(clip: &Scene) -> Mode {
    if clip.launch.animation.is_some() {
        Mode::Animate
    } else {
        match clip.fade_seconds {
            None => Mode::Default,
            Some(0.) => Mode::Cut,
            Some(_) => Mode::Fade,
        }
    }
}

impl SymphosApp {
    pub(super) fn follow_controls(&mut self, ui: &mut egui::Ui, rows: &[usize], ids: &[u64]) {
        use crate::scenes::launch::Step;
        let Some(grid) = self.scenes.launcher.as_mut() else {
            return;
        };
        let mut selected = rows
            .iter()
            .map(|&r| grid.master_row(r).and_then(|m| m.follow))
            .chain(
                ids.iter()
                    .map(|&id| grid.clip(id).and_then(|s| s.launch.follow)),
            );
        let Some(first) = selected.next() else { return };
        let mixed = selected.any(|f| f != first);
        let mut enabled = first.is_some() && !mixed;
        let mut follow = first.unwrap_or_default();
        let mut changed = false;
        settings_group(ui, "Follow Actions", |ui| {
            property_row(ui, if mixed { "Mixed" } else { "Enabled" }, |ui| {
                changed = ui
                    .checkbox(
                        &mut enabled,
                        if rows.is_empty() {
                            "Clip"
                        } else {
                            "Master row"
                        },
                    )
                    .changed();
            });
            if !enabled {
                return;
            }
            property_row(ui, "After", |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut follow.bars)
                            .range(0..=1024)
                            .suffix(" bars"),
                    );
                    ui.add(
                        egui::DragValue::new(&mut follow.beats)
                            .range(0..=6)
                            .suffix(" beats"),
                    );
                });
            });
            if follow.bars == 0 && follow.beats == 0 {
                follow.beats = 1;
            }
            choice(ui, "Action A", &mut follow.a, &Step::OPTIONS);
            choice(ui, "Action B", &mut follow.b, &Step::OPTIONS);
            if [follow.a, follow.b].contains(&Step::Jump) {
                property_row(ui, "Jump to row", |ui| {
                    ui.add(egui::DragValue::new(&mut follow.jump).range(1..=64));
                });
            }
            property_row(ui, "Chance A / B", |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut follow.chance)
                            .range(0..=100)
                            .suffix("%"),
                    );
                    ui.weak(format!("/ {}%", 100 - follow.chance));
                });
            });
            ui.weak(if rows.is_empty() {
                "Launch to start. Next and Previous skip empty slots."
            } else {
                "Launch to start. Row actions take priority over clip actions."
            });
        });
        if !changed && (!enabled || first == Some(follow)) {
            return;
        }
        let next = enabled.then_some(follow);
        for &r in rows {
            grid.edit_row(r, |row| row.follow = next);
        }
        for &id in ids {
            if let Some(clip) = grid.clip_mut(id) {
                clip.launch.follow = next;
            }
        }
    }
}

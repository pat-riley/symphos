//! Live gamepad input and per-pane bindings. Hardware identities are session-local.
mod diagram;
use crate::{
    macros::{ParameterContext, ParameterSpec},
    modules::ModulePane,
};
use egui::{Ui, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(usize)]
pub enum Control {
    LeftX,
    LeftY,
    RightX,
    RightY,
    Cross,
    Circle,
    Square,
    Triangle,
    L1,
    R1,
    L2,
    R2,
    Up,
    Down,
    Left,
    Right,
    L3,
    R3,
    Create,
    Options,
    Home,
    Touchpad,
}
impl Control {
    #[cfg(target_os = "macos")]
    const ALL: [Self; 22] = [
        Self::LeftX,
        Self::LeftY,
        Self::RightX,
        Self::RightY,
        Self::Cross,
        Self::Circle,
        Self::Square,
        Self::Triangle,
        Self::L1,
        Self::R1,
        Self::L2,
        Self::R2,
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::L3,
        Self::R3,
        Self::Create,
        Self::Options,
        Self::Home,
        Self::Touchpad,
    ];
    fn label(self) -> &'static str {
        [
            "Left stick X",
            "Left stick Y",
            "Right stick X",
            "Right stick Y",
            "Cross",
            "Circle",
            "Square",
            "Triangle",
            "L1",
            "R1",
            "L2",
            "R2",
            "D-pad up",
            "D-pad down",
            "D-pad left",
            "D-pad right",
            "L3",
            "R3",
            "Create / Share",
            "Options",
            "PS",
            "Touchpad",
        ][self as usize]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub visualizer_id: String,
    pub control: Control,
    pub parameter: ParameterSpec,
}
impl Binding {
    fn active(&self, pane: &ModulePane) -> bool {
        self.visualizer_id == pane.gamepad_visualizer_id()
    }
}
const ASSIGN: &str = "assign-gamepad-parameter";
#[cfg(target_os = "macos")]
pub fn menu(ui: &mut Ui, target: &ParameterContext, spec: &ParameterSpec) {
    ui.menu_button("Assign gamepad control", |ui| {
        egui::ScrollArea::vertical()
            .max_height(340.0)
            .show(ui, |ui| {
                for control in Control::ALL {
                    if ui.button(control.label()).clicked() {
                        ui.data_mut(|d| {
                            d.insert_temp(
                                egui::Id::new(ASSIGN),
                                Some((target.clone(), spec.clone(), control)),
                            )
                        });
                        ui.close();
                    }
                }
            });
    });
}
pub fn take_assignment(ctx: &egui::Context) -> Option<(ParameterContext, ParameterSpec, Control)> {
    ctx.data_mut(|d| d.remove_temp(egui::Id::new(ASSIGN)))
        .flatten()
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Pad {
    id: u64,
    name: [u8; 128],
    axes: [f32; 4],
    buttons: [f32; 18],
}
impl Pad {
    const EMPTY: Self = Self {
        id: 0,
        name: [0; 128],
        axes: [0.; 4],
        buttons: [0.; 18],
    };
    fn name(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(self.name.split(|b| *b == 0).next().unwrap_or_default())
    }
    fn value(&self, input: Control) -> f32 {
        let i = input as usize;
        if i < 4 {
            self.axes[i]
        } else {
            self.buttons[i - 4]
        }
    }
}

#[derive(Default)]
pub struct Controller {
    pub open: bool,
    midi_view: bool,
    pads: Vec<Pad>,
    chosen: Option<u64>,
    previous: Option<(Pad, String, String)>,
}
fn stick(x: f32, y: f32) -> Vec2 {
    let v = Vec2::new(x, y);
    let len = v.length();
    if len <= 0.14 {
        Vec2::ZERO
    } else {
        v / len * ((len.min(1.) - 0.14) / 0.86)
    }
}
impl Controller {
    pub fn poll(&mut self) {
        #[cfg(target_os = "macos")]
        {
            unsafe extern "C" {
                fn symphos_gamepads(out: *mut Pad, capacity: usize) -> usize;
            }
            let mut devices = [Pad::EMPTY; 8];
            // Native code writes at most capacity repr(C) records, synchronously.
            let count = unsafe { symphos_gamepads(devices.as_mut_ptr(), devices.len()) };
            self.pads.clear();
            self.pads.extend_from_slice(&devices[..count]);
        }
    }
    fn selected(&self) -> Option<&Pad> {
        match self.chosen {
            Some(id) => self.pads.iter().find(|p| p.id == id),
            None => self.pads.first(),
        }
    }
    pub fn apply(&mut self, pane: Option<&mut ModulePane>, dt: f32) {
        let (Some(pane), Some(pad)) = (pane, self.selected().copied()) else {
            self.previous = None;
            return;
        };
        let Some((old, id, kind)) = &mut self.previous else {
            self.previous = Some((
                pad,
                pane.instance_id().to_owned(),
                pane.gamepad_visualizer_id().to_owned(),
            ));
            return;
        };
        if old.id != pad.id || id != pane.instance_id() || kind != pane.gamepad_visualizer_id() {
            self.previous = Some((
                pad,
                pane.instance_id().to_owned(),
                pane.gamepad_visualizer_id().to_owned(),
            ));
            return;
        }
        let left = stick(pad.axes[0], pad.axes[1]);
        let right = stick(pad.axes[2], pad.axes[3]);
        let mut camera = [left.x, left.y, right.x, right.y];
        let mut changes = Vec::new();
        for binding in pane.gamepad.iter().filter(|b| b.active(pane)) {
            let input = binding.control;
            let index = input as usize;
            let mut now = pad.value(input);
            let mut before = old.value(input);
            if index < 4 {
                camera[index] = 0.;
                let normalize = |v: f32| (0.5 + 0.5 * stick(v, 0.).x).clamp(0., 1.);
                now = normalize(now);
                before = normalize(before);
            }
            if now != before {
                changes.push((
                    binding.parameter.field.clone(),
                    binding.parameter.value(now) * binding.parameter.scale,
                ));
            }
        }
        *old = pad;
        if !changes.is_empty() {
            let mut settings = pane.copy_settings();
            if crate::macros::set_many(&mut settings, &changes) {
                pane.paste_settings(&settings);
            }
        }
        let dt = dt.clamp(0., 0.1);
        let orbit = Vec2::new(camera[0], camera[1]) * dt * 1.9;
        let pan = Vec2::new(camera[2], -camera[3]) * dt * 0.65;
        if orbit != Vec2::ZERO || pan != Vec2::ZERO {
            pane.navigate_gamepad(orbit, pan);
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        pane: Option<&mut ModulePane>,
        midi: Option<&mut crate::midi::Runtime>,
    ) -> Option<usize> {
        egui::ScrollArea::vertical()
            .id_salt("controller-scroll")
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.midi_view, false, "Gamepad");
                    ui.selectable_value(&mut self.midi_view, true, "MIDI");
                });
                ui.separator();
                if self.midi_view {
                    if let Some(midi) = midi {
                        midi.settings(ui);
                    } else {
                        ui.label("MIDI unavailable");
                    }
                    return None;
                }

                let selection = match (self.chosen, self.selected()) {
                    (None, _) => "Automatic".to_owned(),
                    (Some(_), Some(pad)) => pad.name().into_owned(),
                    _ => "Disconnected".to_owned(),
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label("Gamepad");
                    crate::dropdown::ComboBox::from_id_salt("controller-device")
                        .selected_text(selection)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.chosen, None, "Automatic");
                            for pad in &self.pads {
                                ui.selectable_value(
                                    &mut self.chosen,
                                    Some(pad.id),
                                    format!("{} · {}", pad.name(), pad.id),
                                );
                            }
                        });
                    if self.chosen.is_none()
                        && let Some(pad) = self.selected()
                    {
                        ui.label(pad.name());
                    }
                });
                if self.selected().is_none() {
                    let message = if cfg!(target_os = "macos") {
                        "Connect a gamepad by USB or pair it in System Settings → Bluetooth."
                    } else {
                        "Gamepad input is available on macOS."
                    };
                    ui.weak(message);
                }
                let pad = self.selected().copied().unwrap_or(Pad::EMPTY);
                if ui.available_width() >= 540.0 {
                    ui.horizontal_top(|ui| {
                        diagram::show(ui, &pad);
                        ui.vertical(|ui| bindings_ui(ui, pane)).inner
                    })
                    .inner
                } else {
                    diagram::show(ui, &pad);
                    bindings_ui(ui, pane)
                }
            })
            .inner
    }
}

fn bindings_ui(ui: &mut Ui, pane: Option<&mut ModulePane>) -> Option<usize> {
    let Some(pane) = pane else {
        ui.weak("Select a visualizer to control.");
        return None;
    };
    ui.strong(format!("Target · {}", pane.display_name()));
    if pane.has_gamepad_camera() {
        ui.label("Left stick orbits · Right stick pans");
    }
    ui.weak("Right-click an inspector parameter and choose Assign gamepad control to override an input for this visualizer.");
    let mut remove = None;
    for (index, binding) in pane
        .gamepad
        .iter()
        .enumerate()
        .filter(|(_, b)| b.active(pane))
    {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} → {}",
                binding.control.label(),
                binding.parameter.label
            ));
            if ui.small_button("Remove").clicked() {
                remove = Some(index);
            }
        });
    }
    remove
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::ModuleKind;
    fn setting(pane: &ModulePane, key: &str) -> f64 {
        crate::macros::get(&pane.copy_settings(), key).unwrap()
    }
    #[test]
    fn selected_camera_dead_zone_motion_and_disconnect() {
        for kind in [
            ModuleKind::Waterfall,
            ModuleKind::Cylinder,
            ModuleKind::Filament,
        ] {
            let mut pane = ModulePane::new(kind);
            let mut controller = Controller::default();
            controller.pads.push(Pad::EMPTY);
            let before = setting(&pane, "yaw");
            controller.apply(Some(&mut pane), 0.02);
            controller.pads[0].axes[0] = 0.08;
            controller.apply(Some(&mut pane), 0.02);
            assert_eq!(before, setting(&pane, "yaw"));
            controller.pads[0].axes[0] = 0.8;
            controller.apply(Some(&mut pane), 0.02);
            let moved = setting(&pane, "yaw");
            assert_ne!(before, moved);
            controller.pads.clear();
            controller.apply(Some(&mut pane), 0.02);
            assert_eq!(moved, setting(&pane, "yaw"));
        }
    }

    #[test]
    fn gamepad_binding_survives_save_and_overrides_one_axis() {
        let mut pane = ModulePane::new(ModuleKind::Waterfall);
        pane.gamepad.push(Binding {
            visualizer_id: pane.gamepad_visualizer_id().to_owned(),
            control: Control::LeftX,
            parameter: ParameterSpec {
                field: "zoom".into(),
                label: "Zoom".into(),
                min: 0.5,
                max: 3.0,
                safe_min: 0.5,
                safe_max: 10.,
                default: 1.,
                integer: false,
                logarithmic: false,
                scale: 1.0,
            },
        });
        let saved = serde_json::to_vec(&pane.snapshot()).unwrap();
        let mut restored = ModulePane::new(ModuleKind::Waterfall);
        restored.restore(&serde_json::from_slice(&saved).unwrap());
        assert_eq!(restored.gamepad, pane.gamepad);
        let yaw = setting(&restored, "yaw");
        let mut controller = Controller::default();
        controller.pads.push(Pad::EMPTY);
        controller.apply(Some(&mut restored), 0.016);
        controller.pads[0].axes[0] = 1.;
        controller.apply(Some(&mut restored), 0.016);
        assert_eq!(setting(&restored, "zoom"), 3.);
        assert_eq!(setting(&restored, "yaw"), yaw);
    }
}

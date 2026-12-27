//! Controller events always use the same timing and blank-slot semantics as clicks.
use super::*;
use crate::midi::{
    Binding, Message, Snapshot,
    remote::{self, Assignment, Control, Learn, Mode, SignalControl, Target},
};
use crate::scenes::{Action, launcher::cell};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Remote {
    pub active: bool,
    selected: Option<Learn>,
    armed: bool,
    serial: Option<u64>,
    held: HashSet<(i32, u8, Option<u8>, Message)>,
    bank: usize,
    status: String,
    pickup: HashMap<Target, f32>,
}
impl Remote {
    pub fn status(&self) -> String {
        if self.status.is_empty() {
            "Select a blue control, then move a knob or press a pad".into()
        } else {
            self.status.clone()
        }
    }
    fn pickup_allows(&mut self, a: &Assignment, s: &Snapshot, pos: f32, current: f32) -> bool {
        !s.pickup
            || a.input.message != Message::ControlChange
            || crate::midi::crossed(self.pickup.insert(a.target.clone(), pos), pos, current)
    }
    fn physical(&self, t: &Target) -> Target {
        match *t {
            Target::Pad(c, r) if r < 8 => Target::Pad(c, r + self.bank),
            Target::Row(r) if r < 8 => Target::Row(r + self.bank),
            _ => t.clone(),
        }
    }
}
impl SymphosApp {
    pub(super) fn toggle_midi_map(&mut self, ctx: &egui::Context) {
        let on = !self.studio.remote.active;
        self.studio.remote.active = on;
        self.studio.remote.selected = None;
        self.studio.remote.status.clear();
        self.studio.remote.armed = false;
        self.studio.remote.pickup.clear();
        self.studio.remote.held.clear();
        self.studio.remote.bank = 0;
        self.studio.learn = None;
        remote::take(ctx);
        if let Some(rt) = &self.midi_runtime {
            let s = rt.snapshot.load();
            self.studio.remote.serial = Some(s.serial);
            self.studio.serial = Some(s.serial);
            self.midi_controller.reset(&s);
        }
        self.publish_map(ctx);
    }
    pub(super) fn publish_map(&self, ctx: &egui::Context) {
        let remote = &self.studio.remote;
        remote::publish(
            ctx,
            remote.active.then(|| {
                let mut bindings: Vec<_> = self
                    .scenes
                    .remote
                    .iter()
                    .map(|a| (Learn::Remote(a.target.clone()), a.input.clone()))
                    .collect();
                bindings.extend(self.scene_macros.midi.iter().map(|m| {
                    (
                        Learn::Parameter(m.target.clone(), m.parameter.clone()),
                        m.input.clone(),
                    )
                }));
                for t in self
                    .scene_macros
                    .owner
                    .iter()
                    .chain(self.scene_macros.instruments.iter().map(|b| &b.target))
                {
                    for (i, s) in self.scene_macros.slots_for(t).iter().enumerate() {
                        if let Some(b) = &s.controller {
                            bindings.push((Learn::Macro(t.clone(), i), b.clone()));
                        }
                    }
                }
                for (i, s) in self.scene_macros.project.iter().enumerate() {
                    if let Some(binding) = &s.controller {
                        bindings.push((Learn::ProjectMacro(i), binding.clone()));
                    }
                }
                Mode {
                    selected: remote.selected.clone(),
                    bindings,
                }
            }),
        );
    }
    pub(super) fn remove_selected_mapping(&mut self) {
        if let Some(choice) = self.studio.remote.selected.clone() {
            self.assign_midi(choice, None);
        }
    }
    fn assign_midi(&mut self, choice: Learn, input: Option<Binding>) {
        self.begin_edit(true);
        let label = choice.label();
        let mut status = input.as_ref().map_or_else(
            || format!("{label} · Unmapped"),
            |b| format!("{label} · {} · Delete to unmap", remote::badge(b)),
        );
        match &choice {
            Learn::Grid { stride, bottom } => {
                if let Some(input) = input {
                    if let Some(block) = remote::grid_assignments(input, *stride, *bottom) {
                        let mut new = self.scenes.remote.clone();
                        new.retain(|old| {
                            !block.iter().any(|a| {
                                old.target == a.target
                                    || old.target.trigger() && old.input == a.input
                            })
                        });
                        new.extend(block);
                        if remote::valid(&new) {
                            self.scenes.remote = new;
                            status = "Mapped 8×8 · Tracks 1–8, rows 1–8".into();
                        } else {
                            status = "Mapping limit reached".into();
                        }
                    } else {
                        status = "Grid exceeds MIDI note 127. Choose a lower starting note.".into();
                    }
                }
                self.studio.remote.selected = None;
            }
            Learn::Remote(target) => {
                if let Target::Mix(owner, Control::Level) = target {
                    if let Some(id) = owner {
                        if let Some(layer) = self
                            .panes
                            .iter_mut()
                            .find(|p| p.instance_id() == id)
                            .and_then(|p| p.layer.as_mut())
                        {
                            layer.cc = None;
                        }
                    } else {
                        self.scene_macros.master.cc = None
                    }
                }
                let list = &mut self.scenes.remote;
                list.retain(|a| a.target != *target);
                if let Some(input) = input {
                    // One pad must never launch two rows. A knob can fan out.
                    if target.trigger() {
                        list.retain(|a| !a.target.trigger() || a.input != input);
                    }
                    if list.len() < 2048 {
                        list.push(Assignment {
                            target: target.clone(),
                            input,
                            min: 0.,
                            max: 1.,
                        });
                    } else {
                        status = "Mapping limit reached".into();
                    }
                }
            }
            Learn::Parameter(target, spec) => {
                self.scene_macros
                    .midi
                    .retain(|m| m.target != *target || m.parameter.field != spec.field);
                if let Some(input) = input {
                    if self.scene_macros.midi.len() < 256 {
                        self.scene_macros.midi.push(crate::midi::mapping::Mapping {
                            target: target.clone(),
                            parameter: spec.clone(),
                            input,
                            range: Default::default(),
                        });
                    } else {
                        status = "Parameter mapping limit reached".into();
                    }
                }
            }
            Learn::ProjectMacro(index) => {
                if let Some(slot) = self.scene_macros.project.get_mut(*index) {
                    slot.controller = input;
                }
            }
            Learn::Macro(target, index) => {
                if let Some(slot) = self.scene_macros.slots_for_mut(target).get_mut(*index) {
                    slot.controller = input;
                }
            }
        }
        self.studio.remote.status = status;
        self.studio.remote.armed = false;
        self.finish_edit();
    }
    pub(super) fn accept_map_click(&mut self, ctx: &egui::Context) {
        let r = &mut self.studio.remote;
        if r.active
            && let Some(choice) = remote::take(ctx)
        {
            r.status = format!("{} · Waiting for MIDI…", choice.label());
            r.selected = Some(choice);
            r.armed = true;
        }
    }
    pub(super) fn remote_input(&mut self, s: &Snapshot) {
        let r = &mut self.studio.remote;
        let prev = r.serial.replace(s.serial).unwrap_or(s.serial);
        if s.events.is_empty() || s.serial < prev {
            r.held.clear();
            r.pickup.clear();
        }
        r.held.retain(|(port, ..)| s.enabled.contains(port));
        if r.active
            && r.armed
            && let Some(choice) = r.selected.clone()
            && let Some(e) = s.events.iter().find(|e| {
                e.serial > prev
                    && s.enabled.contains(&e.port)
                    && (!matches!(choice, Learn::Grid { .. }) || e.message == Message::NoteVelocity)
                    && (!matches!(choice,Learn::Remote(ref t) if t.trigger())
                        || (e.value > 0
                            && matches!(e.message, Message::NoteVelocity | Message::ControlChange)))
            })
        {
            let input = Binding {
                port: Some(e.port),
                channel: Some(e.channel),
                message: e.message,
                number: e.number,
            };
            self.assign_midi(choice, Some(input));
            return;
        }
        if r.bank > 0 {
            r.bank = r.bank.min(
                self.scenes
                    .launcher
                    .as_ref()
                    .map_or(0, |g| g.display_rows().saturating_sub(1) / 8 * 8),
            );
        }
        if r.active || self.scenes.remote.is_empty() {
            return;
        }
        if s.serial > prev {
            let mut fire = vec![];
            for e in s
                .events
                .iter()
                .filter(|e| e.serial > prev && s.enabled.contains(&e.port))
            {
                if e.message == Message::ControlChange {
                    let key = (e.port, e.channel, e.number, e.message);
                    if e.value == 0 {
                        r.held.remove(&key);
                        continue;
                    }
                    if !r.held.insert(key) {
                        continue;
                    }
                }
                for a in &self.scenes.remote {
                    if a.target.trigger() && a.input.matches_event(e) && e.value > 0 {
                        fire.push(a.target.clone());
                    }
                }
            }
            for target in fire {
                self.trigger_remote(self.studio.remote.physical(&target));
            }
            for a in &self.scenes.remote {
                if a.target.trigger() || !s.changed_since(&a.input, prev) {
                    continue;
                }
                let mut value = s.value(&a.input);
                if a.input.message == Message::PitchBend {
                    value = (value + 1.) * 0.5;
                }
                let pos = egui::lerp(a.min..=a.max, value);
                if a.target == Target::Tempo {
                    let current = (self.studio.transport.bpm() - 20.) / 380.;
                    if self.studio.remote.pickup_allows(a, s, pos, current) {
                        self.studio.transport.set_tempo(pos);
                    }
                } else if let Target::Signal(id, c) = a.target {
                    let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
                    let bank = &mut panel.bank;
                    let (field, lo, hi) = if c == SignalControl::Gain {
                        let Some(bus) = bank.audio_inputs.iter_mut().find(|b| b.id == id) else {
                            continue;
                        };
                        (&mut bus.gain_db, -48., 36.)
                    } else {
                        let Some(d) = bank.channels.iter_mut().find(|d| d.id == id) else {
                            continue;
                        };
                        match c {
                            SignalControl::Influence => (&mut d.influence, 0., 2.),
                            SignalControl::Rate => (&mut d.lfo.rate, 0.01, 20.),
                            SignalControl::Phase => (&mut d.lfo.phase, 0., 1.),
                            SignalControl::Depth => (&mut d.lfo.depth, 0., 1.),
                            _ => continue,
                        }
                    };
                    if self
                        .studio
                        .remote
                        .pickup_allows(a, s, pos, (*field - lo) / (hi - lo))
                    {
                        *field = egui::lerp(lo..=hi, pos);
                    }
                } else if let Target::Mix(ref pane, c) = a.target {
                    let (field, lo, hi) = if let Some(id) = pane {
                        let Some(l) = self
                            .panes
                            .iter_mut()
                            .find(|p| p.instance_id() == id)
                            .and_then(|p| p.layer.as_mut())
                        else {
                            continue;
                        };
                        match c {
                            Control::Level => (&mut l.opacity, 0., 1.),
                            Control::Scale => (&mut l.scale, 0.1, 3.),
                            Control::X => (&mut l.x, -1., 1.),
                            Control::Y => (&mut l.y, -1., 1.),
                            _ => {
                                let Some(f) = c.field(&mut l.fx) else {
                                    continue;
                                };
                                f
                            }
                        }
                    } else {
                        let master = &mut self.scene_macros.master;
                        if c == Control::Level {
                            (&mut master.level, 0., 1.)
                        } else {
                            let Some(f) = c.field(&mut master.fx) else {
                                continue;
                            };
                            f
                        }
                    };
                    if !self
                        .studio
                        .remote
                        .pickup_allows(a, s, pos, (*field - lo) / (hi - lo))
                    {
                        continue;
                    }
                    *field = egui::lerp(lo..=hi, pos);
                    if matches!(c, Control::Sectors | Control::Levels) {
                        *field = field.round();
                    }
                }
            }
        }
    }
    fn trigger_remote(&mut self, t: Target) {
        let action = match t {
            Target::Row(r) => {
                if self
                    .scenes
                    .launcher
                    .as_ref()
                    .is_none_or(|g| r >= g.display_rows())
                {
                    return;
                }
                self.scene_library.row_selection.set(vec![r], r);
                self.focus_launcher_row(r);
                Action::Row(r)
            }
            Target::Pad(c, r) => {
                let Some(g) = &self.scenes.launcher else {
                    return;
                };
                if c >= g.tracks.len() || r >= g.display_rows() {
                    return;
                }
                g.at_slot(cell(c, r))
                    .map_or(Action::LaunchEmpty(cell(c, r)), |s| Action::Launch(s.id))
            }
            Target::Select(c) => {
                let Some(i) = self.track_pane(c) else { return };
                Action::SelectTrack(i)
            }
            Target::PreviousBank | Target::NextBank => {
                let end = self
                    .scenes
                    .launcher
                    .as_ref()
                    .map_or(0, |g| g.display_rows().saturating_sub(1) / 8 * 8);
                let r = &mut self.studio.remote;
                r.bank = if t == Target::NextBank {
                    (r.bank + 8).min(end)
                } else {
                    r.bank.saturating_sub(8)
                };
                self.storage.notice = Some(format!("MIDI rows {}–{}", r.bank + 1, r.bank + 8));
                return;
            }
            Target::Signal(id, c) => {
                let mut panel = self.signal_ui.lock().unwrap_or_else(|e| e.into_inner());
                let bank = &mut panel.bank;
                let mut state = None;
                if let Some(d) = bank.channels.iter_mut().find(|d| d.id == id) {
                    let field = if c == SignalControl::Mute {
                        &mut d.enabled
                    } else {
                        &mut d.solo
                    };
                    *field = !*field;
                    state = Some(*field);
                }
                if let Some(bus) = bank.audio_inputs.iter_mut().find(|bus| bus.id == id) {
                    let field = if c == SignalControl::Mute {
                        &mut bus.enabled
                    } else {
                        &mut bus.solo
                    };
                    *field = state.unwrap_or(!*field);
                }
                return;
            }
            Target::Mix(pane, c) => {
                let fx = if let Some(id) = pane {
                    let Some(layer) = self
                        .panes
                        .iter_mut()
                        .find(|p| p.instance_id() == id)
                        .and_then(|p| p.layer.as_mut())
                    else {
                        return;
                    };
                    match c {
                        Control::Mute => {
                            layer.visible = !layer.visible;
                            return;
                        }
                        Control::Solo => {
                            layer.solo = !layer.solo;
                            return;
                        }
                        _ => &mut layer.fx,
                    }
                } else {
                    &mut self.scene_macros.master.fx
                };
                match c {
                    Control::Bypass => fx.bypass = !fx.bypass,
                    Control::Effect(effect) if fx.contains(effect) => {
                        fx.set_enabled(effect, !fx.enabled(effect))
                    }
                    _ => {}
                }
                return;
            }
            _ => {
                self.studio.transport.remote(t);
                return;
            }
        };
        self.scene_action(action);
    }
    pub(super) fn pad_feedback(&self) {
        let Some(rt) = &self.midi_runtime else { return };
        let s = rt.snapshot.load();
        if rt.preferences_value.feedback.is_empty() {
            return;
        }
        if self.scenes.remote.is_empty() || self.scenes.launcher.is_none() {
            if !rt.lights.load().is_empty() {
                rt.lights.store(Default::default());
            }
            return;
        }
        let g = self.scenes.launcher.as_ref().unwrap();
        let queued = self.studio.transport.queued(g);
        let mut lights = remote::Lights::new();
        for a in &self.scenes.remote {
            let (Some(port), Some(ch), Some(note), Message::NoteVelocity) = (
                a.input.port,
                a.input.channel,
                a.input.number,
                a.input.message,
            ) else {
                continue;
            };
            if !s.enabled.contains(&port) || !rt.preferences_value.feedback.contains_key(&port) {
                continue;
            }
            let value = match self.studio.remote.physical(&a.target) {
                Target::Pad(c, r) => {
                    let slot = cell(c, r);
                    if queued.contains(&slot) {
                        13
                    } else if let Some(clip) = g.at_slot(slot) {
                        if g.playing(clip.id) { 21 } else { 45 }
                    } else {
                        0
                    }
                }
                Target::Row(r) => {
                    if self.studio.transport.queued_row() == Some(r) {
                        13
                    } else if !(0..g.tracks.len()).any(|c| g.at_slot(cell(c, r)).is_some()) {
                        0
                    } else if g.tracks.iter().enumerate().all(|(c, t)| {
                        g.at_slot(cell(c, r))
                            .map_or(t.blank, |s| Some(s.id) == t.playing)
                    }) {
                        21
                    } else {
                        45
                    }
                }
                _ => continue,
            };
            lights.insert((port, ch, note), value);
        }
        if **rt.lights.load() != lights {
            rt.lights.store(std::sync::Arc::new(lights));
        }
    }

    pub(super) fn mapping_settings(&mut self, ui: &mut egui::Ui) {
        ui.weak(crate::shortcuts::platform_label("Ctrl+M · Select a blue control and move the controller. Delete removes its mapping.").as_ref());
        let snapshot = self.midi_runtime.as_ref().map(|m| m.snapshot.load_full());
        let mut remove = None;
        let mut clear_grid = false;
        let count = self
            .scenes
            .remote
            .iter()
            .filter(|a| matches!(a.target, Target::Pad(..)))
            .count();
        let mut show_grid = true;
        if count > 8 {
            show_grid = ui
                .collapsing(format!("Grid pads · {count}"), |ui| {
                    clear_grid = ui.small_button("Remove pad mappings").clicked();
                })
                .fully_open();
        }
        for (i, a) in self.scenes.remote.iter_mut().enumerate() {
            if !show_grid && matches!(a.target, Target::Pad(..)) {
                continue;
            }
            ui.push_id(("remote", i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Target::Mix(Some(id), c) = &a.target {
                        let name = self
                            .panes
                            .iter()
                            .find(|p| p.instance_id() == id)
                            .map(|p| p.layer_name().into_owned())
                            .unwrap_or_else(|| "Unavailable".into());
                        ui.strong(format!("{name} · {c:?}"));
                    } else {
                        ui.strong(a.target.label());
                    }
                    if let Some(port) = a.input.port {
                        ui.weak(
                            snapshot
                                .as_ref()
                                .and_then(|s| s.ports.iter().find(|p| p.id == port))
                                .map_or("Offline", |p| &p.name),
                        );
                    }
                    ui.label(remote::badge(&a.input));
                    if !a.target.trigger() {
                        ui.weak("Min / Max");
                        for v in [&mut a.min, &mut a.max] {
                            ui.add(
                                egui::DragValue::new(v)
                                    .range(0.0..=1.)
                                    .speed(0.01)
                                    .fixed_decimals(2),
                            );
                        }
                        if ui.small_button("Reverse").clicked() {
                            std::mem::swap(&mut a.min, &mut a.max);
                        }
                    }
                    if ui.small_button("Remove").clicked() {
                        remove = Some(i);
                    }
                });
            });
        }
        if remove.is_some() || clear_grid {
            self.begin_edit(true);
            if let Some(i) = remove {
                self.scenes.remote.remove(i);
            }
            if clear_grid {
                self.scenes
                    .remote
                    .retain(|a| !matches!(a.target, Target::Pad(..)));
            }
            self.finish_edit();
        }
    }
}

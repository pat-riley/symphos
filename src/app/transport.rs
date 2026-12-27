//! Launch timing lives outside the saved creative state. Resolve clip IDs at
//! the boundary so queued launches cannot accidentally follow a different slot.
use super::*;
use crate::scenes::{
    Action,
    launch::Grid,
    launcher::{Launcher, cell, col, row},
};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Cue {
    clip: Option<u64>,
    row: usize,
    due: u64,
    master: bool,
}
pub(super) struct Transport {
    pub grid: Grid,
    source: Option<i32>,
    internal_bpm: f32,
    external_bpm: Option<f32>,
    running: bool,
    ticks: f64,
    last: Option<Instant>,
    epoch: u64,
    meter: u8,
    last_tap: Option<Instant>,
    taps: Vec<f32>,
    queue: BTreeMap<String, Cue>,
    follows: Vec<Timer>,
    anchor: Option<f64>,
}
impl Default for Transport {
    fn default() -> Self {
        Self {
            grid: Grid::Immediate,
            source: None,
            internal_bpm: 120.,
            external_bpm: None,
            running: true,
            ticks: 0.,
            last: None,
            epoch: 0,
            meter: 4,
            last_tap: None,
            taps: vec![],
            queue: Default::default(),
            follows: vec![],
            anchor: None,
        }
    }
}
impl Transport {
    pub fn bpm(&self) -> f32 {
        self.external_bpm.unwrap_or(self.internal_bpm)
    }
    pub fn cancel(&mut self) {
        self.queue.clear();
        self.follows.clear();
    }
    pub fn cancel_shortcut(&mut self, ctx: &egui::Context) -> bool {
        if !self.queue.is_empty()
            && !crate::shortcuts::editing_text(ctx)
            && ctx
                .input_mut(|i| i.focused && i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.queue.clear();
            return true;
        }
        false
    }

    fn update(&mut self, now: Instant, midi: Option<&crate::midi::Snapshot>) {
        let elapsed = self
            .last
            .replace(now)
            .map_or(0., |last| now.saturating_duration_since(last).as_secs_f64());
        if let Some(port) = self.source {
            let Some(clock) = midi.and_then(|m| m.clocks.get(&port)) else {
                self.running = false;
                self.external_bpm = None;
                self.epoch = 0;
                return;
            };
            if clock.epoch != self.epoch {
                for timer in &mut self.follows {
                    timer.due = (timer.due - self.ticks).max(0.);
                }

                for cue in self.queue.values_mut() {
                    cue.due = 0;
                }
                self.epoch = clock.epoch;
            }
            self.running = clock.running
                && clock
                    .last
                    .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(500));
            self.external_bpm = clock.bpm;
            // The first clock after Start marks beat one.
            self.ticks = clock.ticks.saturating_sub(1) as f64;
        } else if self.running {
            self.ticks += elapsed * f64::from(self.internal_bpm) * 24. / 60.;
        }
    }
    fn due(&self, grid: Grid) -> Option<u64> {
        let unit = grid.ticks(self.meter);
        if unit == 0 {
            return None;
        }
        if !self.running && self.ticks == 0. {
            return Some(0);
        }
        Some((self.ticks as u64 / unit + 1) * unit)
    }
    fn schedule(&mut self, book: &Launcher, action: &Action) -> bool {
        let (r, channel, timing) = match *action {
            Action::Row(r) if r < book.display_rows() => (r, None, self.grid),
            Action::Launch(id) => {
                let Some(slot) = book.slot_of(id) else {
                    return false;
                };
                (
                    row(slot),
                    Some(col(slot)),
                    book.clip(id).unwrap().launch.grid.unwrap_or(self.grid),
                )
            }
            Action::LaunchEmpty(slot)
                if row(slot) < book.display_rows()
                    && col(slot) < book.tracks.len()
                    && book.at_slot(slot).is_none() =>
            {
                (row(slot), Some(col(slot)), self.grid)
            }
            _ => return false,
        };
        let due = self.due(timing);
        if let Some(column) = channel {
            self.follows.retain(|timer| {
                timer
                    .clip
                    .is_some_and(|id| book.slot_of(id).is_some_and(|s| col(s) != column))
            });
        }
        if channel.is_none() {
            self.cancel();
        }
        for (c, track) in book.tracks.iter().enumerate() {
            if channel.is_some_and(|i| i != c) {
                continue;
            }
            if self.queue.remove(&track.pane).is_some_and(|c| c.master) {
                // A manual override turns the remaining row into independent cues.
                for cue in self.queue.values_mut() {
                    cue.master = false;
                }
            }
            if let Some(due) = due {
                let clip = book.at_slot(cell(c, r)).map(|s| s.id);
                self.queue.insert(
                    track.pane.clone(),
                    Cue {
                        clip,
                        row: r,
                        due,
                        master: channel.is_none(),
                    },
                );
            }
        }
        due.is_some()
    }
    pub fn queued_row(&self) -> Option<usize> {
        let first = self.queue.values().next()?;
        self.queue
            .values()
            .all(|c| c.master && c.row == first.row)
            .then_some(first.row)
    }
    pub fn queued(&self, book: &Launcher) -> Vec<usize> {
        self.queue
            .iter()
            .filter_map(|(pane, cue)| cue.position(book, pane))
            .collect()
    }
    fn tap(&mut self, now: Instant) {
        if let Some(last) = self.last_tap {
            let d = now.saturating_duration_since(last).as_secs_f32();
            if (0.15..=3.).contains(&d) {
                if self.taps.len() == 4 {
                    self.taps.remove(0);
                }
                self.taps.push(d);
                self.internal_bpm =
                    (60. * self.taps.len() as f32 / self.taps.iter().sum::<f32>()).clamp(20., 400.);
            } else {
                self.taps.clear();
            }
        }
        self.last_tap = Some(now);
        self.running = true;
    }
}
impl Cue {
    fn position(self, book: &Launcher, pane: &str) -> Option<usize> {
        let c = book.column(pane)?;
        if let Some(id) = self.clip {
            return book.slot_of(id).filter(|&slot| col(slot) == c);
        }
        let slot = cell(c, self.row);
        (self.row < book.display_rows() && book.at_slot(slot).is_none()).then_some(slot)
    }
}
impl SymphosApp {
    pub(super) fn schedule_launch(&mut self, action: &Action) -> bool {
        let Some(grid) = &self.scenes.launcher else {
            return false;
        };
        if !self.studio.transport.schedule(grid, action) {
            return false;
        }
        if let Action::Launch(id) = action
            && let Some(slot) = grid.slot_of(*id)
        {
            self.scene_library.clear_rows();
            self.scene_library.clips.single(grid, slot);
            if let Some(i) = self.track_pane(col(slot)) {
                self.reveal_pane(i);
                self.selected_pane = i;
                self.pane_highlighted = true;
            }
        } else if matches!(action, Action::LaunchEmpty(_)) {
            self.studio.inspecting_scene = false;
            return true;
        }
        self.inspect_scene();
        true
    }
    pub(super) fn advance_transport(&mut self, now: Instant) {
        let midi = self.midi_runtime.as_ref().map(|m| m.snapshot.load_full());
        let transport = &mut self.studio.transport;
        transport.update(now, midi.as_deref());
        let Some(grid) = &self.scenes.launcher else {
            transport.cancel();
            return;
        };
        let master = transport.queued_row();
        let mut ready = vec![];
        transport.queue.retain(|pane, cue| {
            let Some(slot) = cue.position(grid, pane) else {
                return false;
            };
            if transport.running && transport.ticks >= cue.due as f64 {
                ready.push((slot, cue.clip, cue.due));
                false
            } else {
                true
            }
        });
        if ready.is_empty() {
            self.advance_follows();
            return;
        }
        self.sync_playing_clips();
        let start = Instant::now();
        for (slot, id, due) in ready {
            self.studio.transport.anchor = Some(due as f64);
            if id.is_some() {
                self.launch_slot(slot, false, start);
            } else if let Some(grid) = &mut self.scenes.launcher {
                grid.launch_empty(slot);
            }
        }
        if let Some(row) = master {
            self.studio
                .transport
                .arm_row(self.scenes.launcher.as_ref().unwrap(), row);
        }
        self.studio.transport.anchor = None;
        self.studio.solo_clip = None;
        self.ensure_mix_layers();
        self.advance_follows();
    }
    pub(super) fn transport_bar(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        center_x: f32,
        rate: u32,
    ) {
        use crate::dropdown::ComboBox;
        use crate::midi::remote::{self, Target};
        // Reserve the same transport space throughout a take so the stop target
        // stays under the record button, including during preparation and saving.
        const PLAY_SIZE: f32 = 19.;
        let compact = rect.width() < 540.;
        let export_label = if compact { "Export" } else { "Export settings" };
        let width = rect.width() - 45. - if compact { 160. } else { 206. };
        let map = self.studio.remote.active;
        let mut toggle = false;
        let mut export_clicked = false;
        let export_open = self.output_properties_visible(ui.ctx())
            && self.studio.output_panel == Some(OutputPanel::Export);
        let mut bar = workspace_ui::navigation_region(ui, rect, "scene-clock", &self.theme);
        crate::dropdown::transport_style(&mut bar, &self.theme);
        let midi = self.midi_runtime.as_ref().map(|m| m.snapshot.load_full());
        let clock = &mut self.studio.transport;
        let mut source = clock.source;
        let accent = self.theme.accent;
        bar.horizontal_centered(|ui| {
            if width >= 150. {
                if clock_source_menu(ui, &mut source, clock.running, accent, midi.as_deref()) {
                    self.settings_window.category = settings::Category::Midi;
                    self.settings_window.open = true;
                }
                if source != clock.source {
                    clock.cancel();
                    clock.source = source;
                    clock.ticks = 0.;
                    clock.epoch = 0;
                    clock.external_bpm = None;
                    clock.running = source.is_none();
                }
                let external = clock.source.is_some();
                if width >= 245. {
                    let tap = ui
                        .add_enabled(!external, egui::Button::new("Tap"))
                        .help_text("Tap the quarter-note tempo");
                    if map {
                        remote::target(ui, tap.rect, Target::Tap);
                    } else if tap.clicked() {
                        clock.tap(Instant::now());
                    }
                }
                if width >= 185. {
                    if map {
                        let tempo = ui.button(format!("{:.1}", clock.bpm()));
                        remote::target(ui, tempo.rect, Target::Tempo);
                    } else if external {
                        let tempo = clock
                            .external_bpm
                            .map_or_else(|| "—".into(), |v| format!("{v:.1}"));
                        ui.label(tempo).help_text("Incoming MIDI tempo in BPM");
                    } else {
                        ui.add(
                            egui::DragValue::new(&mut clock.internal_bpm)
                                .speed(0.1)
                                .range(20.0..=400.)
                                .fixed_decimals(1),
                        )
                        .help_text("Tempo in BPM · Drag to adjust or click to type");
                    }
                }
                if width >= 215. {
                    ComboBox::from_id_salt("clock-meter")
                        .width(39.)
                        .selected_text(format!("{}/4", clock.meter))
                        .show_in_bar(ui, |ui| {
                            for meter in [2, 3, 4, 5, 6, 7] {
                                if ui
                                    .selectable_value(&mut clock.meter, meter, format!("{meter}/4"))
                                    .changed()
                                {
                                    clock.cancel();
                                }
                            }
                        })
                        .response
                        .help_text("Beats per bar");
                }
                let grid_label = match clock.grid {
                    Grid::Immediate => "Now",
                    grid => grid.label(),
                };
                ComboBox::from_id_salt("launch-grid")
                    .width(53.)
                    .selected_text(grid_label)
                    .show_in_bar(ui, |ui| {
                        for grid in Grid::ALL {
                            if ui
                                .selectable_value(&mut clock.grid, grid, grid.label())
                                .changed()
                            {
                                clock.cancel();
                            }
                        }
                    })
                    .response
                    .help_text(
                        "Launch timing for clips and Master rows · Now launches immediately",
                    );
            }
            let external = clock.source.is_some();
            // Center the three buttons against the window, independent of the
            // asymmetric sidebars and the changing recording status to the right.
            let export_width = egui::WidgetText::from(export_label)
                .into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    egui::TextStyle::Button,
                )
                .size()
                .x
                + 2. * ui.spacing().button_padding.x;
            let controls = PLAY_SIZE
                + workspace_ui::NAV_CONTROL_HEIGHT
                + 2. * ui.spacing().item_spacing.x
                + export_width;
            let show_beat = width >= 315. && (!map || width >= 630.);
            // Keep room for the longest timer, MIDI controls and the beat counter.
            let trailing = if compact { 130. } else { 150. }
                + if show_beat { 60. } else { 0. }
                + if map { 250. } else { 0. };
            let start = (center_x - controls * 0.5).min(rect.right() - trailing - controls);
            ui.add_space((start - ui.next_widget_position().x).max(4.));
            ui.add_enabled_ui(!external || map, |ui| {
                let run = icons::toolbar_toggle(
                    ui,
                    if clock.running {
                        Icon::Pause
                    } else {
                        Icon::Play
                    },
                    clock.running,
                    PLAY_SIZE,
                    "Pause or resume the internal launch clock",
                );
                #[cfg(test)]
                ui.data_mut(|d| d.insert_temp(egui::Id::new("test-clock-play"), run.rect));
                if map {
                    remote::target(ui, run.rect, Target::Run);
                } else if run.clicked() {
                    clock.running = !clock.running;
                }
            });
            export_clicked = output_properties::recording_controls(
                ui,
                &mut self.recording,
                &self.theme,
                rate,
                self.tiles.is_some(),
                export_open,
                export_label,
            );
            ui.add_space(6.);
            if show_beat {
                let beat = clock.ticks as u64 / 24;
                let meter = u64::from(clock.meter);
                let (r, response) = ui.allocate_exact_size(
                    Vec2::new(56., 19.),
                    if external {
                        Sense::hover()
                    } else {
                        Sense::click()
                    },
                );
                ui.painter().text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    format!(
                        "{}.{}.{}",
                        beat / meter + 1,
                        beat % meter + 1,
                        (clock.ticks as u64 / 6) % 4 + 1
                    ),
                    FontId::monospace(11.),
                    self.theme.muted,
                );
                let reset = response.help_text(if external {
                    "Bar · beat · sixteenth from MIDI Clock"
                } else {
                    "Bar · beat · sixteenth. Click to reset and clear queued launches."
                });
                if !external && reset.clicked() {
                    clock.ticks = 0.;
                    clock.cancel();
                }
            }
            let blue = Color32::from_rgb(135, 171, 255);
            toggle = ui
                .add(egui::Button::selectable(
                    map,
                    RichText::new("MIDI").color(if map { blue } else { self.theme.muted }),
                ))
                .help_text("MIDI Map Mode · Cmd/Ctrl+M")
                .clicked();
            if self.saving.is_some() {
                ui.weak("Saving…");
            }
            if map {
                if ui.available_width() > 195. {
                    for (label, target) in [
                        ("‹ 8", Target::PreviousBank),
                        ("8 ›", Target::NextBank),
                        ("Cancel cue", Target::Cancel),
                    ] {
                        let r = ui.button(label);
                        remote::target(ui, r.rect, target);
                    }
                }
                if ui.available_width() > 115. {
                    crate::dropdown::menu_button(ui, "8×8", |ui| {
                        ui.weak("Map the first 8 tracks and 8 rows");
                        for (name, stride, bottom) in [
                            ("Bottom left · 8 notes per row", 8, true),
                            ("Bottom left · 10 notes per row", 10, true),
                            ("Top left · 8 notes per row", 8, false),
                            ("Top left · 10 notes per row", 10, false),
                        ] {
                            if ui.button(name).clicked() {
                                remote::choose(ui.ctx(), remote::Learn::Grid { stride, bottom });
                                ui.close();
                            }
                        }
                        ui.weak("Replaces pad mappings in this block. Undo with Cmd/Ctrl+Z.");
                    });
                }
                if ui.available_width() > 60. && ui.button("Setup…").clicked() {
                    self.settings_window.category = settings::Category::Midi;
                    self.settings_window.open = true;
                }
                if ui.available_width() > 70. {
                    let status = self.studio.remote.status();
                    ui.add(egui::Label::new(RichText::new(&status).color(blue)).truncate())
                        .on_hover_text(status);
                }
            } else if !clock.queue.is_empty()
                && ui.available_width() > 72.
                && ui
                    .button(RichText::new("Cancel cue").color(accent))
                    .help_text("Clear all queued launches · Esc")
                    .clicked()
            {
                clock.queue.clear();
            }
        });
        if export_clicked {
            self.toggle_output_properties(ui.ctx(), OutputPanel::Export);
        }
        if toggle {
            self.toggle_midi_map(ui.ctx());
        }
    }
}

/// Returns true when the user requests MIDI settings.
fn clock_source_menu(
    ui: &mut egui::Ui,
    source: &mut Option<i32>,
    running: bool,
    accent: Color32,
    midi: Option<&crate::midi::Snapshot>,
) -> bool {
    let label = match source {
        None => RichText::new("Sync"),
        Some(_) if running => RichText::new("MIDI").color(accent),
        Some(_) => RichText::new("Wait").color(accent),
    };
    let menu = crate::dropdown::ComboBox::from_id_salt("clock-source")
        .width(47.)
        .selected_text(label)
        .show_in_bar(ui, |ui| {
            ui.selectable_value(source, None, "Internal");
            let mut available = false;
            if let Some(m) = midi {
                for port in m.ports.iter().filter(|p| m.sync_ports.contains(&p.id)) {
                    available = true;
                    ui.selectable_value(source, Some(port.id), format!("MIDI · {}", port.name));
                }
                if let Some(error) = &m.error {
                    ui.weak(error);
                }
            }
            !available && ui.button("MIDI settings…").clicked()
        });
    menu.response.help_text_with(|| match *source {
        None => "Internal clock · Choose a MIDI Clock input".into(),
        Some(id) => {
            let port = midi.map_or_else(|| "Disconnected".into(), |m| m.port_name(id));
            if running {
                format!("MIDI Clock · {port}")
            } else {
                format!("Waiting for MIDI Clock and transport · {port}")
            }
        }
    });
    menu.inner.unwrap_or(false)
}

mod follow;
use follow::Timer;
impl Transport {
    pub(super) fn set_tempo(&mut self, fraction: f32) {
        if self.source.is_none() {
            self.internal_bpm = egui::lerp(20.0..=400., fraction);
        }
    }
    pub(super) fn remote(&mut self, target: crate::midi::remote::Target) {
        use crate::midi::remote::Target;
        match target {
            Target::Tap if self.source.is_none() => self.tap(Instant::now()),
            Target::Run if self.source.is_none() => self.running = !self.running,
            Target::Cancel => self.queue.clear(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi::{VIRTUAL_PORT, test_snapshot};
    #[test]
    fn midi_start_waits_for_downbeat_and_loss_holds_position() {
        let mut clock = Transport {
            source: Some(VIRTUAL_PORT),
            ..Default::default()
        };
        let now = Instant::now();
        clock.update(now, None);
        assert!(!clock.running);
        let mut snapshot = test_snapshot(&[0xfa]);
        clock.update(now, Some(&snapshot));
        assert!(!clock.running);
        let mut ticks = vec![0xfa];
        ticks.extend([0xf8; 96]);
        snapshot = test_snapshot(&ticks);
        let last = snapshot.clocks[&VIRTUAL_PORT].last.unwrap();
        clock.update(last, Some(&snapshot));
        assert!(clock.running);
        assert_eq!(clock.ticks, 95.);
        assert_eq!(clock.due(Grid::Bar), Some(96));
        clock.update(last + Duration::from_secs(1), Some(&snapshot));
        assert!(!clock.running);
        assert_eq!(clock.ticks, 95.);
        ticks.push(0xf8);
        clock.update(last, Some(&test_snapshot(&ticks)));
        assert!(clock.running);
        assert_eq!(clock.ticks, 96.);
        ticks.push(0xfc);
        clock.update(last, Some(&test_snapshot(&ticks)));
        assert!(!clock.running);
    }
}

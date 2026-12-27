//! Persistent per-component performance bindings. No audio/runtime data is saved.
use crate::help::HoverHelp;
use crate::{
    modules::{ModuleKind, ModuleSettings},
    signals,
    theme::AppTheme,
};
use egui::{self, Rect, Vec2};
use serde::{Deserialize, Serialize};
mod banks;
mod destinations;
pub(crate) mod starters;
pub(crate) use destinations::{Destination, Travel};
mod inspector;
mod mapping;
mod menu;
pub(crate) use mapping::{
    MappingOutcome, armed_slot, cancel_mapping_shortcut, map_clicked_parameter, mapped_slot,
    mapping_banner, parameter_menu, process_mapping_request, publish_mapping,
};
pub mod scene;
pub mod snapshots;
pub const INSPECT_REQUEST: &str = "macro-inspect-request";
pub const INSPECT_SELECTION: &str = "macro-inspect-selection";
pub(crate) const REVEAL_SELECTION: &str = "macro-reveal-selection";
use menu::*;
pub(crate) fn delete_scene_slot(
    ctx: &egui::Context,
    scope: &str,
    slots: &mut [Slot; 12],
    index: usize,
) {
    menu::delete_scene_slot(ctx, scope, slots, index);
}
pub(crate) fn clear_clipboard(ctx: &egui::Context) {
    menu::clear_clipboard(ctx);
}
pub const CONTEXT: &str = "macro-parameter-context";
pub use crate::parameter::schema::{ParameterContext, ParameterSpec};
#[derive(Clone)]
pub struct ParameterDrag {
    pub context: ParameterContext,
    pub spec: ParameterSpec,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slot {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starter: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub controller: Option<crate::midi::Binding>,
    pub parameter: Option<ParameterSpec>,
    pub target: Option<ParameterContext>,
    #[serde(skip_serializing_if = "Travel::is_default")]
    pub travel: Travel,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub destinations: Vec<Destination>,
    pub name: Option<String>,
    pub color: Option<[u8; 3]>,
    pub color_alpha: u8,
    pub signal: Option<u64>,
    pub depth: f32,
    pub enabled: bool,
    pub invert: bool,
    pub output_min: f32,
    pub output_max: f32,
}
impl Default for Slot {
    fn default() -> Self {
        Self {
            starter: None,
            controller: None,
            parameter: None,
            target: None,
            travel: Travel::default(),
            destinations: Vec::new(),
            name: None,
            color: None,
            color_alpha: 255,
            signal: None,
            depth: 0.35,
            enabled: true,
            invert: false,
            output_min: 0.0,
            output_max: 1.0,
        }
    }
}

impl Slot {
    fn channel_tint(&self, ui: &egui::Ui, fallback: egui::Color32) -> egui::Color32 {
        self.target
            .as_ref()
            .and_then(|target| {
                ui.data(|d| d.get_temp(egui::Id::new(("macro-channel", &target.pane))))
            })
            .unwrap_or(fallback)
    }
    fn display_color(
        &self,
        source: Option<&signals::Definition>,
        fallback: egui::Color32,
    ) -> egui::Color32 {
        self.color.map_or_else(
            || source.map_or(fallback, signals::ui::channel_color),
            |[r, g, b]| egui::Color32::from_rgba_unmultiplied(r, g, b, self.color_alpha),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub open: bool,
    #[serde(
        serialize_with = "crate::modules::serialize_bank",
        deserialize_with = "decode_banks"
    )]
    pub banks: Banks,
    #[serde(skip)]
    pub(crate) project: Option<Box<[Slot; 12]>>,
}
// Keep the growing catalog off the stack when loading and copying panes.
// The on-disk array and stable per-visualizer bank indices stay unchanged.
type Banks = Box<[[Slot; 12]; ModuleKind::ALL.len()]>;
fn complete_banks(mut banks: Vec<[Slot; 12]>) -> Banks {
    banks.resize_with(ModuleKind::ALL.len(), || {
        std::array::from_fn(|_| Slot::default())
    });
    banks
        .into_boxed_slice()
        .try_into()
        .expect("exact bank count")
}

// Preserve older component banks when adding new primitives.
fn decode_banks<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Banks, D::Error> {
    let banks = Vec::<[Slot; 12]>::deserialize(d)?;
    if !(9..=ModuleKind::ALL.len()).contains(&banks.len()) {
        return Err(serde::de::Error::custom(
            "expected a supported number of macro banks",
        ));
    }
    Ok(complete_banks(banks))
}
impl Default for State {
    fn default() -> Self {
        Self {
            open: true,
            banks: complete_banks(Vec::new()),
            project: None,
        }
    }
}
// Scene adapters are temporary, one-target banks for UI and performance.
fn bank_index(kind: ModuleKind) -> usize {
    if kind == ModuleKind::External {
        0
    } else {
        kind as usize
    }
}
impl Slot {
    pub(crate) fn valid_for_preset(&self, settings: &ModuleSettings) -> bool {
        let mut seen = std::collections::HashSet::new();
        self.controller.is_none()
            && self.signal.is_none()
            && self.controls_valid()
            && self.parameter.is_some() == self.target.is_some()
            && (self.parameter.is_some() || self.destinations.is_empty())
            && self.destinations.len() < destinations::LIMIT
            && self.routes().all(|(t, p, travel)| {
                t.pane == "self"
                    && t.kind == settings.kind()
                    && t.external_id.is_none()
                    && travel.valid()
                    && p.valid()
                    && seen.insert(&p.field)
                    && get(settings, &p.field).is_some()
            })
    }
    fn controls_valid(&self) -> bool {
        self.starter.is_none_or(|role| role < 6)
            && self
                .controller
                .as_ref()
                .is_none_or(crate::midi::Binding::valid)
            && self.travel.valid()
            && self
                .name
                .as_ref()
                .is_none_or(|name| crate::workspace::valid_name(name))
            && self.depth.is_finite()
            && (-12.0..=12.0).contains(&self.depth)
            && self.output_min.is_finite()
            && self.output_max.is_finite()
            && (0.0..=1.0).contains(&self.output_min)
            && (self.output_min..=1.0).contains(&self.output_max)
            && self.signal.is_none_or(|id| id > 0)
    }
}
impl State {
    pub fn valid(&self, settings: &[ModuleSettings]) -> bool {
        self.banks.iter().enumerate().all(|(i, bank)| {
            bank.iter().all(|slot| {
                slot.controls_valid()
                    && slot.destinations.is_empty()
                    && slot.parameter.as_ref().is_none_or(|p| {
                        p.valid()
                            && settings
                                .iter()
                                .find(|s| s.kind() == ModuleKind::ALL[i])
                                .and_then(|s| get(s, &p.field))
                                .is_some()
                    })
            })
        })
    }
    pub fn assign(&mut self, kind: ModuleKind, index: usize, spec: ParameterSpec) {
        self.banks[bank_index(kind)][index].parameter = Some(spec); // Keep this slot's modulation connection.
    }
    pub fn reconcile(&mut self, bank: &signals::Bank) {
        for slot in self.banks.iter_mut().flatten() {
            if slot
                .signal
                .is_some_and(|id| bank.channels.iter().all(|d| d.id != id))
            {
                slot.signal = None;
            }
        }
    }
    fn active_slots(&self, kind: ModuleKind) -> impl Iterator<Item = (usize, &Slot)> {
        self.banks[bank_index(kind)]
            .iter()
            .enumerate()
            .chain(self.project.iter().flat_map(|bank| bank.iter().enumerate()))
    }
    pub fn has_modulation(&self, kind: ModuleKind, snapshot: Option<&signals::Snapshot>) -> bool {
        snapshot.is_some_and(|snapshot| {
            self.active_slots(kind).any(|(_, slot)| {
                slot.enabled
                    && slot.parameter.is_some()
                    && slot
                        .signal
                        .is_some_and(|id| snapshot.values.contains_key(&id))
            })
        })
    }
    pub fn effective(
        &self,
        kind: ModuleKind,
        settings: &ModuleSettings,
        snapshot: Option<&signals::Snapshot>,
    ) -> Vec<(String, f64)> {
        if !self.has_modulation(kind, snapshot) {
            return Vec::new();
        }
        let document = settings.parameter_document().ok().unwrap_or_default();
        self.effective_document(kind, &document, snapshot)
    }
    // Apply all live values in one settings round-trip and return only the
    // affected manual fields. Restoring those fields preserves camera gestures.
    pub fn apply(
        &self,
        kind: ModuleKind,
        settings: &mut ModuleSettings,
        snapshot: Option<&signals::Snapshot>,
    ) -> Vec<(String, f64)> {
        if !self.has_modulation(kind, snapshot) {
            return Vec::new();
        }
        let Ok(mut document) = settings.parameter_document() else {
            return Vec::new();
        };
        let changes = self.effective_document(kind, &document, snapshot);
        let mut restore = Vec::with_capacity(changes.len());
        for (path, value) in changes {
            if let Some(base) = field(&document, &path).and_then(serde_json::Value::as_f64)
                && edit_field(&mut document, &path, value)
            {
                restore.push((path, base));
            }
        }
        if !restore.is_empty() {
            let Ok(updated) = settings.updated_parameters(document) else {
                return Vec::new();
            };
            *settings = updated;
        }
        restore
    }
    fn effective_document(
        &self,
        kind: ModuleKind,
        document: &serde_json::Value,
        snapshot: Option<&signals::Snapshot>,
    ) -> Vec<(String, f64)> {
        // Duplicate controls share a manual value; active modulation depths add.
        // Resolve each destination once so the live apply/restore pair stays exact.
        let mut destinations: std::collections::BTreeMap<&str, (&ParameterSpec, f64)> =
            Default::default();
        for (_, slot) in self.active_slots(kind) {
            if !slot.enabled {
                continue;
            }
            let Some(sample) = snapshot.and_then(|s| slot.signal.and_then(|id| s.values.get(&id)))
            else {
                continue;
            };
            let input = if slot.invert {
                -sample.value
            } else {
                sample.value
            };
            let modulation = (slot.output_min * sample.availability
                + input * (slot.output_max - slot.output_min))
                * slot.depth;
            for (p, travel) in slot.bindings() {
                let mut delta = modulation * travel.span();
                // Preserve the original safe overshoot on full-range mappings.
                if travel.span().abs() < 1.0
                    && let Some(raw) = field(document, &p.field).and_then(|v| v.as_f64())
                {
                    let base = p.normalized(raw / p.scale);
                    let low = travel.start.min(travel.end).min(base);
                    let high = travel.start.max(travel.end).max(base);
                    delta = delta.clamp(low - base, high - base);
                }
                destinations.entry(&p.field).or_insert((p, 0.0)).1 += f64::from(delta);
            }
        }
        destinations
            .into_iter()
            .filter_map(|(path, (p, modulation))| {
                let base = field(document, path)?.as_f64()? / p.scale;
                let value = if p.logarithmic {
                    p.min * (p.max / p.min).powf(f64::from(p.normalized(base)) + modulation)
                } else {
                    base + modulation * (p.max - p.min)
                };
                let value = value.clamp(p.safe_min, p.safe_max);
                Some((
                    path.to_owned(),
                    if p.integer {
                        value.round() * p.scale
                    } else {
                        value * p.scale
                    },
                ))
            })
            .collect()
    }
}
pub const INDICATORS: &str = "inspector-macro-indicators";
#[derive(Clone)]
pub struct InspectorIndicator {
    pub macro_index: usize,
    pub source: String,
    pub color: egui::Color32,
    pub enabled: bool,
    pub current: f64,
    pub depth: f32,
}
#[derive(Clone)]
pub struct InspectorIndicators {
    pub pane: String,
    pub kind: ModuleKind,
    pub values: std::collections::HashMap<String, InspectorIndicator>,
}
pub fn inspector_indicators(
    ui: &egui::Ui,
    pane: &str,
    kind: ModuleKind,
    state: &State,
    settings: &ModuleSettings,
) -> InspectorIndicators {
    let shared =
        ui.data(|d| d.get_temp::<signals::ui::Shared>(egui::Id::new(signals::ui::CONTEXT_KEY)));
    let panel = shared
        .as_ref()
        .map(|s| s.lock().unwrap_or_else(|e| e.into_inner()));
    let effective = state.effective(kind, settings, panel.as_ref().map(|s| s.snapshot.as_ref()));
    let document = settings.parameter_document().ok().unwrap_or_default();
    let values = state
        .active_slots(kind)
        .flat_map(|(i, slot)| slot.bindings().map(move |(p, travel)| (i, slot, p, travel)))
        .filter_map(|(i, slot, p, travel)| {
            let id = slot.signal?;
            let source = panel
                .as_ref()
                .and_then(|s| s.bank.channels.iter().find(|d| d.id == id));
            let base = field(&document, &p.field)?.as_f64()?;
            Some((
                p.field.clone(),
                InspectorIndicator {
                    macro_index: i + 1,
                    source: source.map_or_else(|| "Unavailable source".into(), |d| d.name.clone()),
                    color: slot
                        .display_color(source, slot.channel_tint(ui, ui.visuals().hyperlink_color)),
                    enabled: slot.enabled,
                    current: effective
                        .iter()
                        .find(|(key, _)| key == &p.field)
                        .map_or(base, |(_, v)| *v)
                        / p.scale,
                    depth: slot.depth * travel.span(),
                },
            ))
        })
        .collect();
    InspectorIndicators {
        pane: pane.into(),
        kind,
        values,
    }
}
fn field<'a>(value: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    let mut value = value.as_object()?.values().next()?;
    for key in path.split('.') {
        value = if value.is_array() {
            value.get(key.parse::<usize>().ok()?)?
        } else {
            value.get(key)?
        };
    }
    Some(value)
}
pub fn get(settings: &ModuleSettings, path: &str) -> Option<f64> {
    field(&settings.parameter_document().ok()?, path)?.as_f64()
}
pub fn set(settings: &mut ModuleSettings, path: &str, value: f64) -> bool {
    set_many(settings, &[(path.to_owned(), value)])
}
pub fn set_many(settings: &mut ModuleSettings, changes: &[(String, f64)]) -> bool {
    if changes.is_empty() {
        return false;
    }
    let Ok(mut document) = settings.parameter_document() else {
        return false;
    };
    let mut changed = false;
    for (path, value) in changes {
        changed |= edit_field(&mut document, path, *value);
    }
    if !changed {
        return false;
    }
    let Ok(updated) = settings.updated_parameters(document) else {
        return false;
    };
    *settings = updated;
    true
}
fn edit_field(document: &mut serde_json::Value, path: &str, value: f64) -> bool {
    if !value.is_finite() {
        return false;
    }
    let Some(mut node) = document.as_object_mut().and_then(|m| m.values_mut().next()) else {
        return false;
    };
    for key in path.split('.') {
        let next = if node.is_array() {
            key.parse::<usize>().ok().and_then(|i| node.get_mut(i))
        } else {
            node.get_mut(key)
        };
        let Some(next) = next else {
            return false;
        };
        node = next;
    }
    let Some(number) = node.as_number() else {
        return false;
    };
    let new = if number.is_u64() {
        if value < 0.0 {
            return false;
        }
        serde_json::Value::from(value.round() as u64)
    } else if number.is_i64() {
        serde_json::Value::from(value.round() as i64)
    } else {
        serde_json::Value::from(value)
    };
    if *node == new {
        return false;
    }
    *node = new;
    true
}

#[cfg(test)]
pub fn bar(
    ui: &mut egui::Ui,
    rect: Rect,
    theme: &AppTheme,
    pane: &str,
    kind: ModuleKind,
    state: &mut State,
    settings: &mut ModuleSettings,
) -> (bool, bool) {
    bar_impl(
        ui, rect, theme, pane, kind, state, settings, None, true, false,
    )
}

#[allow(clippy::too_many_arguments)]
fn bar_impl(
    ui: &mut egui::Ui,
    rect: Rect,
    theme: &AppTheme,
    pane: &str,
    kind: ModuleKind,
    state: &mut State,
    settings: &mut ModuleSettings,
    mut scene: Option<&mut [scene::Component]>,
    show_gaps: bool,
    project: bool,
) -> (bool, bool) {
    let rect = rect.shrink2(Vec2::new(0.0, crate::workspace_ui::dock_inset(show_gaps)));
    let radius = if show_gaps { 7.0 } else { 0.0 };
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("assignable-macros", pane, kind as usize))
            .max_rect(rect.shrink(1.0)),
    );
    child.set_clip_rect(rect.shrink(1.0).intersect(ui.clip_rect()));
    crate::workspace_ui::dock_style(&mut child);
    ui.painter()
        .rect_filled(rect, radius, child.visuals().extreme_bg_color);
    child.style_mut().override_font_id = Some(egui::FontId::proportional(11.0));
    child.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
    child.spacing_mut().interact_size.y = 24.0;
    let ui_key = egui::Id::new(("macro-menu-ui", pane, kind as usize));
    let mut menu_state = ui
        .data(|d| d.get_temp::<MacroMenuState>(ui_key))
        .unwrap_or_default();
    menu_state.sync(&state.banks[bank_index(kind)]);
    let mut action = None;
    let reveal = ui.data_mut(|data| data.remove_temp::<usize>(egui::Id::new(REVEAL_SELECTION)));
    let shared =
        ui.data(|d| d.get_temp::<signals::ui::Shared>(egui::Id::new(signals::ui::CONTEXT_KEY)));
    let snapshot = shared
        .as_ref()
        .map(|s| s.lock().unwrap_or_else(|e| e.into_inner()).snapshot.clone());
    let (document, effective) = if let Some(components) = scene.as_deref_mut() {
        for component in components {
            component.update_effective(&state.banks[bank_index(kind)], snapshot.as_deref());
        }
        (None, Vec::new())
    } else {
        let document = state.banks[bank_index(kind)]
            .iter()
            .any(|s| s.parameter.is_some())
            .then(|| settings.parameter_document().ok().unwrap_or_default());
        (
            document,
            state.effective(kind, settings, snapshot.as_deref()),
        )
    };
    // Larger docks should open up the controls rather than add only empty space.
    let expansion = ((child.available_height() - 220.0) / 200.0).clamp(0.0, 1.0);
    let padding_x = (8.0 + expansion * 4.0).round() as i8;
    let padding_y = (3.0 + expansion * 8.0).round() as i8;
    let mut width = ((child.available_width() - 1.0) / 12.0).max(116.0 + expansion * 32.0);
    // Fit the whole starter row in the performance dock when there is room.
    if state.banks[bank_index(kind)][..6]
        .iter()
        .all(|s| s.starter.is_some())
    {
        let six = (child.available_width() - 1.) / 6.;
        if six >= 92. {
            width = width.min(six);
        }
    }
    let row_bounds = Rect::from_min_max(
        child.available_rect_before_wrap().min,
        rect.max - Vec2::splat(1.0),
    );
    let mut row = child.new_child(
        egui::UiBuilder::new()
            .id_salt("macro-strips")
            .max_rect(row_bounds),
    );
    row.set_clip_rect(row_bounds.intersect(child.clip_rect()));
    let mut scroll = egui::ScrollArea::horizontal()
        .id_salt("assignable-macro-row")
        .auto_shrink([false, false]);
    if let Some(index) = reveal {
        scroll = scroll.horizontal_scroll_offset(crate::workspace_ui::scroll_offset_for_strip(
            &row,
            "assignable-macro-row",
            index,
            width,
        ));
    }
    let first_empty = state.banks[bank_index(kind)]
        .iter()
        .position(|s| s.parameter.is_none());
    scroll.show(&mut row, |ui| {
            let row_height = ui.available_height();
            let mut insertion = None;
            ui.horizontal_top(|ui| {
                for i in 0..12 {
                    ui.push_id(i, |ui| {
                        let start = ui.next_widget_position();
                        let slot = &mut state.banks[bank_index(kind)][i];
                        let strip = Rect::from_min_size(start, Vec2::new(width, row_height));
                        let default_color = if slot.parameter.is_some() {
                            slot.channel_tint(ui,theme.accent)
                        } else {
                            theme.card
                        };
                        let header_color = if let Some(shared) = &shared {
                            let panel = shared.lock().unwrap_or_else(|e| e.into_inner());
                            let source = slot.signal.and_then(|id| {
                                panel.bank.channels.iter().find(|channel| channel.id == id)
                            });
                            slot.display_color(source, default_color)
                        } else {
                            slot.display_color(None, default_color)
                        };
                        crate::workspace_ui::strip_surface(
                            ui,
                            strip,
                            header_color,
                            ui.data(|d| d.get_temp::<usize>(egui::Id::new(INSPECT_SELECTION)))
                                == Some(i),
                        );
                        let luma = 0.2126 * f32::from(header_color.r())
                            + 0.7152 * f32::from(header_color.g())
                            + 0.0722 * f32::from(header_color.b());
                        let title_color = if luma < 110.0 {
                            egui::Color32::from_gray(245)
                        } else {
                            egui::Color32::from_rgb(12, 18, 26)
                        };
                        let column = ui.vertical(|ui| {
                            ui.set_width(width);
                            ui.set_min_height(row_height);
                            let (header, _) = ui
                                .allocate_exact_size(Vec2::new(width, 28.0), egui::Sense::hover());
                            let title = slot_title(slot, i);
                            let drag = crate::workspace_ui::drag_cursor(ui
                                .interact(
                                    header,
                                    ui.id().with("macro-header"),
                                    egui::Sense::click_and_drag(),
                                ))
                                .help_text(
                                    "Click to inspect · drag to reorder · double-click to rename",
                                );
                            if drag.drag_started() {
                                drag.dnd_set_drag_payload(MacroDrag {
                                    pane: pane.to_owned(),
                                    kind,
                                    index: i,
                                });
                            }
                            if drag.double_clicked() {
                                action = Some(MacroAction::Rename(i));
                            }
                            if slot.parameter.is_some() {
                                ui.painter().text(
                                    header.left_center() + Vec2::new(7.0, 0.0),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{}", i + 1),
                                    egui::FontId::proportional(11.0),
                                    title_color,
                                );
                            }
                            let header = Rect::from_min_max(
                                header.min
                                    + Vec2::new(
                                        if slot.parameter.is_some() { 24.0 } else { 8.0 },
                                        0.0,
                                    ),
                                header.max - Vec2::new(6.0, 0.0),
                            );
                            crate::workspace_ui::strip_title(ui, header, title, title_color);
                            if let Some(rename) = macro_rename_field(ui, header, i, header_color, &mut menu_state) {
                                action = Some(rename);
                            }
                            egui::Frame::new()
                                .inner_margin(egui::Margin::symmetric(padding_x, padding_y))
                                .show(ui, |ui| {
                                    let width = width - 2.0 * f32::from(padding_x);
                                    ui.set_width(width);
                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0 + expansion * 4.0);
                                    if let Some(mut p) = slot.parameter.clone() {
                                        // If an extension is unavailable, read back the knob from
                                        // the first destination whose parameter is installed.
                                        let mut travel = slot.travel;
                                        let mut fallback = None;
                                        let component = scene.as_deref().and_then(|components| {
                                            slot.routes().find_map(|(target, spec, range)| {
                                                let c = components.iter().find(|c| &c.target == target)?;
                                                c.base(spec)?;
                                                travel = range;
                                                if slot.target.as_ref() != Some(target) {
                                                    fallback = Some(target.clone());
                                                    p.clone_from(spec);
                                                }
                                                Some(c)
                                            })
                                        });
                                        let owner = if let Some(c) = component {
                                            c.label.clone()
                                        } else if scene.is_some() {
                                            "Component unavailable".into()
                                        } else {
                                            kind.label().to_owned()
                                        };
                                        if scene.is_some(){
                                            let label=if slot.destinations.is_empty(){owner.clone()}else{format!("{} +{}",owner,slot.destinations.len())};
                                            ui.add_sized([width,16.],egui::Label::new(egui::RichText::new(label).size(11.).color(theme.foreground)).truncate()).help_text(format!("{owner} · {}\nClick the header to edit destinations",p.label));
                                        }
                                        ui.add_space(expansion * 8.0);
                                        let base = component
                                            .map(|c| &c.document)
                                            .or(document.as_ref())
                                            .and_then(|d| field(d, &p.field))
                                            .and_then(serde_json::Value::as_f64)
                                            .unwrap_or(p.default * p.scale)
                                            / p.scale;
                                        let normalized = travel.position(&p, base);
                                        let current = component
                                            .map_or(&effective, |c| &c.effective)
                                            .iter()
                                            .find(|(key, _)| key == &p.field)
                                            .map_or(base, |(_, v)| *v / p.scale);
                                        let mut value = normalized;
                                        let (source, range) = shared.as_ref().map_or(
                                            ("Connect…".to_owned(), (0.0, 1.0)),
                                            |shared| {
                                                let panel = shared
                                                    .lock()
                                                    .unwrap_or_else(|e| e.into_inner());
                                                slot.signal
                                                    .and_then(|id| {
                                                        panel
                                                            .bank
                                                            .channels
                                                            .iter()
                                                            .find(|d| d.id == id)
                                                    })
                                                    .map_or(
                                                        ("Connect…".to_owned(), (0.0, 1.0)),
                                                        |d| {
                                                            let peak = d.influence
                                                                * if d.input == signals::Input::Lfo
                                                                    && !d.normalization.enabled
                                                                {
                                                                    d.lfo.depth
                                                                } else {
                                                                    1.0
                                                                };
                                                            let low = if d.kind()
                                                                == signals::OutputKind::Bipolar
                                                            {
                                                                -peak
                                                            } else {
                                                                0.0
                                                            };
                                                            (d.name.clone(), (low, peak))
                                                        },
                                                    )
                                            },
                                        );
                                        let color = header_color;
                                        let map = |v: f32| {
                                            slot.output_min
                                                + (if slot.invert { -v } else { v })
                                                    * (slot.output_max - slot.output_min)
                                        };
                                        let range = (map(range.0), map(range.1));
                                        let mapping=crate::midi::remote::active(ui);
                                        let knob=ui.add_enabled_ui(!mapping,|ui|crate::modules::performance::knob(
                                            ui,
                                            "",
                                            &mut value,
                                            travel.position(&p, p.default),
                                            travel.position(&p, current),
                                            &mut slot.depth,
                                            if slot.enabled && slot.signal.is_some() {
                                                1.0
                                            } else {
                                                0.0
                                            },
                                            width,
                                            theme,
                                            color,
                                            range,
                                        ));
                                        if mapping && let Some(component)=scene.as_deref().and_then(|s|s.first()){
                                            crate::midi::remote::paint(ui,knob.response.rect,if project {crate::midi::remote::Learn::ProjectMacro(i)}else{crate::midi::remote::Learn::Macro(component.target.clone(),i)});
                                        }
                                        if knob.inner.changed()
                                        {
                                            if let Some(components) = scene.as_deref_mut() {
                                                scene::move_knob(slot, components, value);
                                            } else {
                                                set(settings, &p.field, p.value(value) * p.scale);
                                            }
                                        }
                                        // A macro's user-assigned title may differ from its target.
                                        // Keep the actual parameter explicit beneath the knob/value.
                                        ui.vertical_centered(|ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            if slot.name.is_some() || scene.is_none() {
                                                ui.add_sized([width, 16.0], egui::Label::new(
                                                    egui::RichText::new(&p.label).size(12.0).strong()
                                                ).truncate()).help_text(format!("{} · {}", owner, p.label));
                                            }
                                        });
                                        ui.add_space(expansion * 10.0);
                                        if row_height >= 320.0 {
                                            ui.add_sized([width, 14.0], egui::Label::new(
                                                egui::RichText::new("Modulation source").size(10.0).color(theme.muted)
                                            ).truncate());
                                        }
                                        let badge = ui.add_sized(
                                            [width, 24.0 + expansion * 2.0],
                                            egui::Button::new(
                                                egui::RichText::new(source).color(color),
                                            )
                                            .truncate(),
                                        );
                                        crate::dropdown::editor_popup(ui,egui::Popup::menu(&badge).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),theme).show(|ui| {
                                            crate::workspace_ui::inspector_controls_style(ui,theme);
                                            ui.set_min_width(235.0);
                                            ui.strong(&p.label);
                                            if let Some(shared)=&shared {
                                                let mut panel=shared.lock().unwrap_or_else(|e| e.into_inner());
                                                let mut signal=slot.signal;
                                                ui.weak("Modulation source");
                                                signals::ui::modulation_source_options(ui,&mut panel.bank,&mut signal);
                                                if signal!=slot.signal {
                                                    slot.signal=signal;
                                                    slot.enabled=true;
                                                    ui.close();
                                                }
                                            }
                                            if let Some(_target) = fallback.as_ref().or(slot.target.as_ref()) {
                                                crate::dropdown::menu_separator(ui);
                                                crate::midi::mapping::macro_menu(ui,i,slot);
                                                #[cfg(target_os="macos")]
                                                crate::controller::menu(ui,_target,&p);
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().interact_size.y = 20.0 + expansion * 4.0;
                                            if slot.signal.is_some() {
                                                ui.checkbox(&mut slot.enabled, "Mod");
                                                let mut depth = slot.depth * 100.0;
                                                if ui
                                                    .add_sized(
                                                        [ui.available_width().max(1.0), 20.0 + expansion * 4.0],
                                                        egui::DragValue::new(&mut depth)
                                                            .range(-1200.0..=1200.0)
                                                            .speed(1.0)
                                                            .fixed_decimals(0)
                                                            .custom_formatter(|v, _| {
                                                                format!("{v:+.0}")
                                                            })
                                                            .suffix("%"),
                                                    )
                                                    .changed()
                                                {
                                                    slot.depth = depth / 100.0;
                                                }
                                            } else if let Some((kind, label)) = slot.suggested_response()
                                                && let Some(shared) = &shared
                                            {
                                                let add = ui.add_sized(
                                                    [width, 20.0],
                                                    egui::Button::new(format!("+ {label}")).frame(false),
                                                ).help_text(format!("Connect {} from Signals or create it on system audio. {}", kind.label(), kind.description()));
                                                if add.clicked() {
                                                    let mut panel = shared.lock().unwrap_or_else(|e| e.into_inner());
                                                    slot.connect_suggestion(&mut panel.bank);
                                                }
                                            } else {
                                                ui.weak("No modulation");
                                            }
                                        });
                                    } else {
                                        if scene.is_some() && mapping::available(ui.ctx()) {
                                            let armed = mapping::armed_slot(ui.ctx()) == Some(i);
                                            ui.add_space(((row_height - 100.0) * 0.5).max(1.0));
                                            let visible=armed||first_empty==Some(i)||ui.rect_contains_pointer(strip);
                                            let caption=if armed {"Mapping…"}else if visible{"+ Map parameter"}else{"+"};
                                            if ui.add_sized([width, 26.0],egui::Button::new(egui::RichText::new(caption).size(if visible{10.}else{16.})).frame(visible).selected(armed).truncate())
                                                .help_text("Click, then choose a numeric parameter in a component inspector. You can also drag a parameter label here.").clicked() {
                                                mapping::arm(ui.ctx(),i);
                                            }
                                        } else {
                                            let (area, _) = ui.allocate_exact_size(Vec2::new(width,(row_height-38.0).max(30.0)),egui::Sense::hover());
                                            ui.painter().text(area.center(),egui::Align2::CENTER_CENTER,"Drop parameter",egui::FontId::proportional(10.0),theme.muted);
                                        }
                                    }
                                });
                        });
                        let area = column.response.rect.union(strip);
                        if ui.rect_contains_pointer(area)
                            && ui.input(|input| input.pointer.primary_clicked())
                        {
                            ui.data_mut(|d| d.insert_temp(egui::Id::new(INSPECT_REQUEST), i));
                        }
                        let response =
                            ui.interact(area, ui.id().with("macro-drop"), egui::Sense::hover());
                        response.clone().help_fallback(|| {
                            let slot = &state.banks[bank_index(kind)][i];
                            if let Some(parameter) = &slot.parameter {
                                format!("{}\nMacro {} controls {}. Drop another label to link it. Click to edit destinations and ranges, drag the knob vertically to adjust its manual value. Drag the outer ring for modulation strength, or Shift-drag for fine control. Use the source button to connect a signal. Drag the header to reorder; right-click for names, colors and editing.", slot_title(slot, i), i + 1, parameter.label)
                            } else {
                                format!("Macro {} · empty\nDrag a numeric parameter label from Properties onto this slot. Drop more labels to link parameters. Click to inspect; right-click for editing and color.", i + 1)
                            }
                        });
                        // The knob, value and source badge own their input responses.
                        // Observe a secondary click across the slot without stealing
                        // their primary drags/clicks from the children.
                        let right_click = ui.rect_contains_pointer(area)
                            && ui.input(|input| input.pointer.secondary_clicked());
                        crate::dropdown::context_popup(ui, egui::Popup::menu(&response))
                            .open_memory(right_click.then_some(egui::SetOpenCommand::Bool(true)))
                            .at_pointer_fixed()
                            .show(|ui| {
                                if let Some(a) = macro_menu(
                                    ui,
                                    i,
                                    &state.banks[bank_index(kind)],
                                    pane,
                                    kind,
                                    header_color,
                                    menu_state.undo_available(),
                                ) {
                                    action = Some(a);
                                }
                            });
                        if ui.rect_contains_pointer(area)
                            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
                        {
                            let (boundary, x) = if pos.x < strip.center().x {
                                (i, strip.left())
                            } else {
                                (i + 1, strip.right())
                            };
                            insertion = Some((
                                boundary,
                                egui::pos2(x, strip.top()),
                                egui::pos2(x, strip.bottom()),
                            ));
                        }
                        if ui.rect_contains_pointer(area)
                            && let Some(payload) =
                                egui::DragAndDrop::payload::<ParameterDrag>(ui.ctx())
                        {
                            let slot = &mut state.banks[bank_index(kind)][i];
                            let accepted = payload.spec.valid()
                                && if let Some(components) = scene.as_deref() {
                                    !slot.full()
                                        && !slot.contains(&payload.context, &payload.spec.field)
                                        && components.iter().any(|c| {
                                            c.target == payload.context && c.base(&payload.spec).is_some()
                                        })
                                } else {
                                    payload.context.pane == pane
                                        && payload.context.kind == kind
                                        && get(settings, &payload.spec.field).is_some()
                                };
                            ui.painter().rect_stroke(
                                area,
                                4.0,
                                egui::Stroke::new(
                                    2.0,
                                    if accepted {
                                        theme.accent
                                    } else {
                                        ui.visuals().warn_fg_color
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            if accepted && ui.input(|input| input.pointer.any_released()) {
                                if let Some(components) = scene.as_deref() {
                                    let travel = slot.initial_travel(&payload, |t, p| {
                                        components.iter().find(|c| &c.target == t)?.base(p)
                                    });
                                    slot.add_destination(&payload, travel);
                                } else {
                                    state.assign(kind, i, payload.spec.clone());
                                }
                                egui::DragAndDrop::take_payload::<ParameterDrag>(ui.ctx());
                            }
                        }
                    });
                }
            });
            if let Some((boundary, top, bottom)) = insertion
                && let Some(payload) = egui::DragAndDrop::payload::<MacroDrag>(ui.ctx())
                && payload.pane == pane
                && payload.kind == kind
            {
                ui.painter().line_segment(
                    [top, bottom],
                    egui::Stroke::new(1.5, ui.visuals().text_color()),
                );
                if ui.input(|i| i.pointer.any_released()) {
                    action = Some(MacroAction::Move(payload.index, boundary));
                    egui::DragAndDrop::take_payload::<MacroDrag>(ui.ctx());
                }
            }
        });
    if let Some(action) = action {
        apply_macro_action(ui, pane, kind, state, action, &mut menu_state);
    }
    menu_state.remember(&state.banks[bank_index(kind)]);
    ui.data_mut(|d| d.insert_temp(ui_key, menu_state));
    if show_gaps {
        crate::workspace_ui::rounded_content_corners(
            &child,
            rect.shrink(1.0),
            radius - 1.0,
            child.visuals().extreme_bg_color,
        );
    }
    ui.painter().rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, child.visuals().text_color().gamma_multiply(0.22)),
        egui::StrokeKind::Inside,
    );
    (false, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::ModulePane;
    fn spec(field: &str, label: &str) -> ParameterSpec {
        ParameterSpec {
            field: field.into(),
            label: label.into(),
            min: 0.0,
            max: 10.0,
            safe_min: 0.0,
            safe_max: 10.0,
            default: 1.0,
            integer: false,
            logarithmic: false,
            scale: 1.0,
        }
    }
    fn twelve_bindings() -> (State, ModuleSettings, signals::Snapshot) {
        let mut state = State::default();
        let settings = ModulePane::new(ModuleKind::Sphere).copy_settings();
        for (i, field) in [
            "radius",
            "displacement",
            "stretch_x",
            "stretch_y",
            "stretch_z",
            "seconds",
            "brightness",
            "contrast",
            "opacity",
            "rear_opacity",
            "idle_brightness",
            "line_width",
        ]
        .into_iter()
        .enumerate()
        {
            state.assign(ModuleKind::Sphere, i, spec(field, field));
            state.banks[ModuleKind::Sphere as usize][i].signal = Some(1);
            state.banks[ModuleKind::Sphere as usize][i].depth = 0.05;
        }
        let snapshot = signals::Snapshot {
            values: [(
                1,
                signals::Sample {
                    value: 0.7,
                    availability: 1.0,
                    ..Default::default()
                },
            )]
            .into(),
            ..Default::default()
        };
        (state, settings, snapshot)
    }
    #[test]
    fn batched_modulation_matches_individual_updates_and_restores_only_bound_fields() {
        let (state, base, snapshot) = twelve_bindings();
        let mut expected = base.clone();
        for (path, value) in state.effective(ModuleKind::Sphere, &base, Some(&snapshot)) {
            set(&mut expected, &path, value);
        }
        let mut settings = base.clone();
        let restore = state.apply(ModuleKind::Sphere, &mut settings, Some(&snapshot));
        assert_eq!(settings, expected);
        assert_eq!(restore.len(), 12);
        assert!(set(&mut settings, "yaw", 0.75));
        assert!(set_many(&mut settings, &restore));
        let mut expected = base.clone();
        set(&mut expected, "yaw", 0.75);
        assert_eq!(settings, expected);
        assert!(
            state
                .apply(ModuleKind::Sphere, &mut settings, None)
                .is_empty()
        );
        assert_eq!(settings, expected);
        let missing = signals::Snapshot::default();
        assert!(!state.has_modulation(ModuleKind::Sphere, Some(&missing)));
        assert!(
            state
                .apply(ModuleKind::Sphere, &mut settings, Some(&missing))
                .is_empty()
        );
        let mut bypassed = state.clone();
        for slot in &mut bypassed.banks[ModuleKind::Sphere as usize] {
            slot.enabled = false;
        }
        assert!(!bypassed.has_modulation(ModuleKind::Sphere, Some(&snapshot)));
    }
    #[test]
    fn batched_numeric_edits_preserve_nested_integer_and_invalid_field_behavior() {
        let mut settings = ModulePane::new(ModuleKind::Sphere).copy_settings();
        let before = settings.clone();
        assert!(!set_many(
            &mut settings,
            &[
                ("radius".into(), f64::NAN),
                ("missing".into(), 1.0),
                ("surface_mesh".into(), 1.0),
                ("latitudes".into(), -1.0)
            ]
        ));
        assert_eq!(settings, before);
        let changes: [(String, f64); 4] = [
            ("latitudes".into(), 30.8),
            ("frequency.gain".into(), 5.0),
            ("missing".into(), 1.0),
            ("radius".into(), 2.0),
        ];
        let mut expected = before;
        for (path, value) in &changes {
            set(&mut expected, path, *value);
        }
        assert!(set_many(&mut settings, &changes));
        assert_eq!(settings, expected);
        assert_eq!(get(&settings, "latitudes"), Some(31.0));
    }
    #[test]
    #[ignore = "manual macro CPU timing, not a frame-rate test"]
    fn benchmark_macro_updates() {
        let (state, base, snapshot) = twelve_bindings();
        for batched in [false, true] {
            let start = std::time::Instant::now();
            for _ in 0..5000 {
                let mut settings = base.clone();
                if batched {
                    let restore = state.apply(ModuleKind::Sphere, &mut settings, Some(&snapshot));
                    set_many(&mut settings, &restore);
                } else {
                    let changes = state.effective(ModuleKind::Sphere, &base, Some(&snapshot));
                    for (path, value) in &changes {
                        set(&mut settings, path, *value);
                    }
                    for (path, _) in &changes {
                        set(&mut settings, path, get(&base, path).unwrap());
                    }
                }
                std::hint::black_box(settings);
            }
            eprintln!(
                "12 macros apply/restore {}: {:.3} ms/frame",
                if batched { "batched" } else { "individual" },
                start.elapsed().as_secs_f64() * 1000.0 / 5000.0
            );
        }
    }
    #[test]
    fn inspector_label_drag_assigns_and_replaces_a_real_macro_without_changing_the_parameter() {
        let ctx = egui::Context::default();
        let theme = AppTheme::default();
        let mut pane = ModulePane::new(ModuleKind::Waterfall);
        pane.macros
            .assign(ModuleKind::Waterfall, 0, spec("length_x", "Length X"));
        pane.macros.banks[0][0].signal = Some(1);
        pane.macros.banks[0][0].depth = -0.6;
        let base = pane.copy_settings();
        let shared = std::sync::Arc::new(std::sync::Mutex::new(signals::ui::Panel::default()));
        shared
            .lock()
            .unwrap()
            .replace_bank(signals::Bank::test_sources());
        let source_bank = shared.lock().unwrap().bank.clone();
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(signals::ui::CONTEXT_KEY), shared.clone()));
        let mut render = |events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1400.0, 900.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    pane.performance_bar(
                        ui,
                        Rect::from_min_size(egui::pos2(0.0, 650.0), egui::vec2(1400.0, 220.0)),
                        &theme,
                        0,
                    );
                    let bounds =
                        Rect::from_min_size(egui::pos2(1040.0, 0.0), egui::vec2(360.0, 640.0));
                    let mut inspector = ui.new_child(egui::UiBuilder::new().max_rect(bounds));
                    inspector.set_clip_rect(bounds);
                    inspector
                        .data_mut(|d| d.insert_temp(egui::Id::new("inspector-bounds"), bounds));
                    pane.inspector_controls(
                        &mut inspector,
                        &crate::analysis::AnalysisFrame::default(),
                    );
                    ui.data_mut(|d| {
                        d.remove::<Rect>(egui::Id::new("inspector-bounds"));
                        d.remove::<ParameterContext>(egui::Id::new(CONTEXT));
                    });
                },
            );
            out.textures_delta.clear();
            out
        };
        let out = render(vec![]);
        let origin = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == "Height" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("height inspector label missing");
        let target = egui::pos2(55.0, 720.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        render(vec![egui::Event::PointerMoved(origin)]);
        render(vec![button(origin, true)]);
        render(vec![egui::Event::PointerMoved(
            origin + egui::vec2(-16.0, 0.0),
        )]);
        assert_eq!(
            egui::DragAndDrop::payload::<ParameterDrag>(&ctx)
                .unwrap()
                .spec
                .field,
            "height"
        );
        render(vec![egui::Event::PointerMoved(target)]);
        render(vec![button(target, false)]);
        render(vec![]);
        let slot = &pane.macros.banks[0][0];
        assert_eq!(slot.parameter.as_ref().unwrap().field, "height");
        assert_eq!(slot.signal, Some(1));
        assert_eq!(slot.depth, -0.6);
        assert_eq!(pane.copy_settings(), base);
        assert_eq!(shared.lock().unwrap().bank, source_bank);
    }
    #[test]
    fn header_drag_shows_insertion_and_context_menu_uses_the_signal_palette() {
        use super::source_picker_tests::position;
        let ctx = egui::Context::default();
        ctx.style_mut_of(egui::Theme::Dark, |s| s.animation_time = 0.0);
        ctx.style_mut_of(egui::Theme::Light, |s| s.animation_time = 0.0);
        let kind = ModuleKind::Waterfall;
        let mut pane = ModulePane::new(kind);
        pane.macros.assign(kind, 0, spec("height", "Height"));
        pane.macros.assign(kind, 1, spec("length_x", "Width"));
        pane.macros.banks[0][0].signal = Some(42);
        let saved = pane.copy_settings();
        let render = |pane: &mut ModulePane, events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1500.0, 700.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    pane.performance_bar(
                        ui,
                        Rect::from_min_size(egui::pos2(0.0, 450.0), egui::vec2(1450.0, 220.0)),
                        &AppTheme::default(),
                        0,
                    );
                },
            );
            out.textures_delta.clear();
            out
        };
        let button = |pos, pressed, button| egui::Event::PointerButton {
            pos,
            pressed,
            button,
            modifiers: egui::Modifiers::NONE,
        };
        render(&mut pane, vec![]);
        let out = render(&mut pane, vec![]);
        let start = position(&out, "Height");
        let end = egui::pos2(350.0, start.y);
        render(
            &mut pane,
            vec![
                egui::Event::PointerMoved(start),
                button(start, true, egui::PointerButton::Primary),
            ],
        );
        let guide = render(&mut pane, vec![egui::Event::PointerMoved(end)]);
        assert!(guide.shapes.iter().any(|s|matches!(&s.shape, egui::Shape::LineSegment{points,stroke} if stroke.width == 1.5 && points[0].x == points[1].x && points[1].y - points[0].y > 150.0)));
        render(
            &mut pane,
            vec![button(end, false, egui::PointerButton::Primary)],
        );
        assert_eq!(
            pane.macros.banks[0][2].parameter.as_ref().unwrap().field,
            "height"
        );
        assert_eq!(pane.macros.banks[0][2].signal, Some(42));
        let out = render(&mut pane, vec![]);
        let pos = position(&out, "Height");
        for pressed in [true, false] {
            render(
                &mut pane,
                vec![
                    egui::Event::PointerMoved(pos),
                    button(pos, pressed, egui::PointerButton::Secondary),
                ],
            );
        }
        let out = render(&mut pane, vec![]);
        for label in [
            "Cut",
            "Copy",
            "Paste",
            "Duplicate",
            "Delete",
            "Rename",
            "Insert empty macro",
            "Macro color",
        ] {
            position(&out, label);
        }
        let swatch = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r)
                    if r.fill == egui::Color32::from_rgb(255, 148, 166)
                        && r.rect.size() == egui::vec2(16.0, 16.0) =>
                {
                    Some(r.rect.center())
                }
                _ => None,
            })
            .expect("same first swatch as Signals");
        for pressed in [true, false] {
            render(
                &mut pane,
                vec![
                    egui::Event::PointerMoved(swatch),
                    button(swatch, pressed, egui::PointerButton::Primary),
                ],
            );
        }
        assert_eq!(pane.macros.banks[0][2].color, Some([255, 148, 166]));
        assert_eq!(pane.copy_settings(), saved);
    }

    #[test]
    fn right_click_removes_macros_over_knob_value_source_and_modulation_row() {
        use super::source_picker_tests::position;
        for target in 0..5 {
            let ctx = egui::Context::default();
            let mut pane = ModulePane::new(ModuleKind::Waterfall);
            pane.macros
                .assign(ModuleKind::Waterfall, 0, spec("height", "Assigned"));
            pane.macros.banks[0][0].signal = Some(1);
            let before = pane.copy_settings();
            let mut render = |events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1400.0, 900.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        pane.performance_bar(
                            ui,
                            Rect::from_min_size(egui::pos2(0.0, 650.0), egui::vec2(1400.0, 220.0)),
                            &AppTheme::default(),
                            0,
                        );
                    },
                );
                out.textures_delta.clear();
                out
            };
            render(vec![]);
            let out = render(vec![]);
            let label = position(&out, "Assigned");
            let point = match target {
                0 => label,
                1 => label + egui::vec2(0.0, 40.0),
                2 => label + egui::vec2(0.0, 94.0),
                3 => position(&out, "Connect…"),
                _ => position(&out, "Mod"),
            };
            render(vec![egui::Event::PointerMoved(point)]);
            for pressed in [true, false] {
                render(vec![egui::Event::PointerButton {
                    pos: point,
                    pressed,
                    button: egui::PointerButton::Secondary,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            let out = render(vec![]);
            let remove = position(&out, "Delete");
            render(vec![egui::Event::PointerMoved(remove)]);
            for pressed in [true, false] {
                render(vec![egui::Event::PointerButton {
                    pos: remove,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            render(vec![]);
            assert_eq!(pane.macros.banks[0][0], Slot::default(), "target {target}");
            assert_eq!(pane.copy_settings(), before);
        }
    }
    #[test]
    fn inspector_indicator_tracks_live_source_and_manual_base_without_editing_it() {
        let ctx = egui::Context::default();
        let shared = std::sync::Arc::new(std::sync::Mutex::new(signals::ui::Panel::default()));
        let id = shared
            .lock()
            .unwrap()
            .bank
            .add(signals::Method::Band)
            .unwrap();
        shared.lock().unwrap().snapshot = std::sync::Arc::new(signals::Snapshot {
            values: [(
                id,
                signals::Sample {
                    value: 0.5,
                    availability: 1.0,
                    ..Default::default()
                },
            )]
            .into(),
            ..Default::default()
        });
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(signals::ui::CONTEXT_KEY), shared));
        let mut pane = ModulePane::new(ModuleKind::Waterfall);
        pane.macros
            .assign(ModuleKind::Waterfall, 0, spec("height", "Height"));
        pane.macros.banks[0][0].signal = Some(id);
        let settings = pane.copy_settings();
        let base = get(&settings, "height").unwrap();
        let mut indicators = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            indicators = Some(inspector_indicators(
                ui,
                "pane",
                ModuleKind::Waterfall,
                &pane.macros,
                &settings,
            ));
        });
        out.textures_delta.clear();
        let m = &indicators.as_ref().unwrap().values["height"];
        assert_eq!(m.macro_index, 1);
        assert_eq!(m.source, "Band energy");
        assert!((m.current - base - 1.75).abs() < 1e-5);
        assert_eq!(pane.copy_settings(), settings);
        pane.macros.banks[0][0] = Slot::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            assert!(
                inspector_indicators(ui, "pane", ModuleKind::Waterfall, &pane.macros, &settings)
                    .values
                    .is_empty()
            );
        });
        out.textures_delta.clear();
    }
    #[test]
    fn numeric_parameters_across_all_components_modulate_without_overwriting_saved_manual_values() {
        let fields = [
            "height",
            "thickness",
            "amplitude",
            "contrast",
            "intensity",
            "thickness",
            "brightness",
            "height",
            "speed",
            "radius",
            "cylinder.height",
            "amplitude",
        ];
        for (kind, field) in ModuleKind::ALL.into_iter().zip(fields) {
            let mut pane = ModulePane::new(kind);
            pane.macros.assign(kind, 0, spec(field, "Parameter"));
            pane.macros.banks[bank_index(kind)][0].signal = Some(1);
            pane.macros.banks[bank_index(kind)][0].depth = 0.1;
            let before = pane.copy_settings();
            let base = get(&before, field).unwrap();
            let snapshot = signals::Snapshot {
                values: [(
                    1,
                    signals::Sample {
                        value: 0.5,
                        availability: 1.0,
                        ..Default::default()
                    },
                )]
                .into(),
                ..Default::default()
            };
            let effective = pane.macros.effective(kind, &before, Some(&snapshot));
            assert!((effective[0].1 - base - 0.5).abs() < 1e-6);
            let frame = crate::analysis::AnalysisFrame {
                signals: Some(std::sync::Arc::new(snapshot)),
                ..Default::default()
            };
            let ctx = egui::Context::default();
            let mut out = ctx.run_ui(Default::default(), |ui| {
                pane.draw(
                    ui,
                    Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0)),
                    &frame,
                    &AppTheme::default(),
                    false,
                )
            });
            out.textures_delta.clear();
            assert_eq!(get(&pane.copy_settings(), field), Some(base));
            let saved = pane.snapshot();
            assert!(saved.macros.as_ref().unwrap().valid(&saved.settings));
            let encoded = serde_json::to_vec(&saved).unwrap();
            let restored: crate::modules::PaneState = serde_json::from_slice(&encoded).unwrap();
            let mut other = ModulePane::new(kind);
            other.restore(&restored);
            assert_eq!(other.macros, pane.macros);
            assert_eq!(get(&other.copy_settings(), field), Some(base));
        }
    }
    #[test]
    fn missing_sources_unmap_without_clearing_the_parameter_or_rebinding() {
        let mut state = State::default();
        state.assign(ModuleKind::Flux, 0, spec("brightness", "Brightness"));
        let mut bank = signals::Bank::default();
        let id = bank.add(signals::Method::Band).unwrap();
        state.banks[ModuleKind::Flux as usize][0].signal = Some(id);
        bank.remove_channel(id);
        state.reconcile(&bank);
        let slot = &state.banks[ModuleKind::Flux as usize][0];
        assert!(slot.parameter.is_some());
        assert!(slot.signal.is_none());
        bank.add(signals::Method::Band);
        state.reconcile(&bank);
        assert!(state.banks[ModuleKind::Flux as usize][0].signal.is_none());
    }
}

#[cfg(test)]
mod source_picker_tests {
    use super::*;
    use crate::modules::ModulePane;
    pub(super) fn position(out: &egui::FullOutput, label: &str) -> egui::Pos2 {
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == label => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap_or_else(|| panic!("missing {label}"))
    }
    #[test]
    fn generic_macro_picker_connects_existing_audio_and_lfo_and_disconnects_without_editing_sources()
     {
        exercise_macro_picker(false);
        exercise_macro_picker(true);
    }

    fn exercise_macro_picker(audio_only: bool) {
        let ctx = egui::Context::default();
        let mut pane = ModulePane::new(ModuleKind::Waterfall);
        pane.macros.assign(
            ModuleKind::Waterfall,
            0,
            ParameterSpec {
                field: "height".into(),
                label: "Height".into(),
                min: 0.0,
                max: 2.0,
                safe_min: 0.0,
                safe_max: 10.0,
                default: 0.85,
                integer: false,
                logarithmic: false,
                scale: 1.0,
            },
        );
        let shared = std::sync::Arc::new(std::sync::Mutex::new(signals::ui::Panel::default()));
        let audio = shared
            .lock()
            .unwrap()
            .bank
            .add(signals::Method::Band)
            .unwrap();
        let lfo = shared
            .lock()
            .unwrap()
            .bank
            .add(signals::Method::Lfo)
            .unwrap();
        if audio_only {
            let mut panel = shared.lock().unwrap();
            let source = panel
                .bank
                .channels
                .iter_mut()
                .find(|d| d.id == audio)
                .unwrap();
            source.name = "brightness-beat".into();
            source.inserts = Some(Default::default());
            panel.bank.sync_audio_channels();
        }
        let original = shared.lock().unwrap().bank.clone();
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(signals::ui::CONTEXT_KEY), shared.clone()));
        let manual = pane.copy_settings();
        let mut render = |events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1400.0, 900.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    pane.performance_bar(
                        ui,
                        Rect::from_min_size(egui::pos2(0.0, 650.0), egui::vec2(1400.0, 220.0)),
                        &AppTheme::default(),
                        0,
                    );
                },
            );
            out.textures_delta.clear();
            out
        };
        let mut click = |pos| {
            render(vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                render(vec![egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            render(vec![])
        };
        let out = click(egui::pos2(30.0, 10.0));
        let out = click(position(&out, "Connect…"));
        assert_eq!(
            shared.lock().unwrap().bank,
            original,
            "opening the picker must not edit sources"
        );
        let audio_label = if audio_only {
            "brightness-beat · add Overall intensity"
        } else {
            "Band energy"
        };
        let out = click(position(&out, audio_label));
        let source_name = if audio_only {
            "brightness-beat"
        } else {
            "Band energy"
        };
        let out = click(position(&out, source_name));
        let out = click(position(&out, "LFO"));
        let out = click(position(&out, "LFO"));
        click(position(&out, "No modulation"));
        assert_eq!(pane.macros.banks[0][0].signal, None);
        assert!(pane.macros.banks[0][0].parameter.is_some());
        assert_eq!(pane.macros.banks[0][0].depth, 0.35);
        assert_eq!(pane.copy_settings(), manual);
        assert_ne!(audio, lfo);
        let mut expected = original;
        if audio_only {
            let source = expected
                .channels
                .iter_mut()
                .find(|d| d.id == audio)
                .unwrap();
            source
                .inserts
                .as_mut()
                .unwrap()
                .add(
                    source.input,
                    0,
                    signals::inserts::Effect::Detect(signals::inserts::Detection::new(
                        signals::inserts::Detector::Level,
                    )),
                )
                .unwrap();
            assert!(shared.lock().unwrap().bank.valid());
        }
        assert_eq!(shared.lock().unwrap().bank, expected);
    }
}

#[cfg(test)]
mod inline_title_tests {
    use super::*;
    fn render(
        ctx: &egui::Context,
        state: &mut State,
        settings: &mut ModuleSettings,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1400.0, 700.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                bar(
                    ui,
                    Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1400.0, 320.0)),
                    &AppTheme::default(),
                    "inline-test",
                    ModuleKind::Waterfall,
                    state,
                    settings,
                );
            },
        );
        out.textures_delta.clear();
        out
    }
    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }
    #[test]
    fn double_click_edits_macro_in_its_header_with_replace_cancel_and_click_away() {
        for ending in [Some(egui::Key::Enter), Some(egui::Key::Escape), None] {
            let ctx = egui::Context::default();
            let mut state = State::default();
            state.banks[0][0].name = Some("Original".into());
            state.banks[0][0].color = Some([85, 170, 230]);
            let mut settings =
                crate::modules::ModulePane::new(ModuleKind::Waterfall).copy_settings();
            let original_settings = settings.clone();
            let out = render(&ctx, &mut state, &mut settings, vec![]);
            let pos = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == "Original" => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap();
            for _ in 0..2 {
                render(
                    &ctx,
                    &mut state,
                    &mut settings,
                    vec![egui::Event::PointerMoved(pos)],
                );
                for pressed in [true, false] {
                    render(
                        &ctx,
                        &mut state,
                        &mut settings,
                        vec![egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        }],
                    );
                }
            }
            let out = render(&ctx, &mut state, &mut settings, vec![]);
            assert!(crate::shortcuts::editing_text(&ctx));
            assert!(!out.shapes.iter().any(
                |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Rename macro")
            ));
            // Delete edits the selected title text; it must not remove the macro.
            render(
                &ctx,
                &mut state,
                &mut settings,
                vec![key(egui::Key::Delete)],
            );
            assert_eq!(state.banks[0][0].name.as_deref(), Some("Original"));
            // Typing replaces the selected original name without a separate dialog.
            render(
                &ctx,
                &mut state,
                &mut settings,
                vec![egui::Event::Text("  Northern lights  ".into())],
            );
            if let Some(keycode) = ending {
                render(&ctx, &mut state, &mut settings, vec![key(keycode)]);
            } else {
                let pos = egui::pos2(1100.0, 550.0);
                for pressed in [true, false] {
                    render(
                        &ctx,
                        &mut state,
                        &mut settings,
                        vec![
                            egui::Event::PointerMoved(pos),
                            egui::Event::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed,
                                modifiers: egui::Modifiers::NONE,
                            },
                        ],
                    );
                }
                render(&ctx, &mut state, &mut settings, vec![]);
            }
            assert_eq!(
                state.banks[0][0].name.as_deref(),
                Some(if ending == Some(egui::Key::Escape) {
                    "Original"
                } else {
                    "Northern lights"
                })
            );
            assert_eq!(settings, original_settings);
            // Stored edits remain normal serialized macro names.
            let saved: State =
                serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
            assert_eq!(saved, state);
        }
    }
}

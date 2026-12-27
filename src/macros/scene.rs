//! Scene mix and instrument performance banks. Targets use stable component IDs.
use super::*;
use crate::modules::{ModulePane, PaneState};

pub enum InspectAction {
    None,
    Close,
    Signal(u64),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneMacros {
    pub open: bool,
    #[serde(skip_serializing_if = "crate::layers::Master::is_default")]
    pub master: crate::layers::Master,
    // Cross-track mappings belong to the project, never to a launcher clip.
    #[serde(skip_serializing_if = "empty_project_bank")]
    pub project: Box<[Slot; 12]>,
    pub snapshots: super::snapshots::Snapshots,
    // Keep the first bank inline for compatibility with older project files.
    #[serde(rename = "target", skip_serializing_if = "Option::is_none")]
    pub owner: Option<ParameterContext>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub instruments: Vec<banks::InstrumentBank>,
    pub slots: [Slot; 12],
    pub midi: Vec<crate::midi::mapping::Mapping>,
}
fn empty_project_bank(bank: &[Slot; 12]) -> bool {
    bank.iter().all(|s| s == &Slot::default())
}
impl Default for SceneMacros {
    fn default() -> Self {
        Self {
            open: true,
            master: Default::default(),
            snapshots: Default::default(),
            project: Box::default(),
            owner: None,
            instruments: Vec::new(),
            slots: std::array::from_fn(|_| Slot::default()),
            midi: Vec::new(),
        }
    }
}
impl SceneMacros {
    pub fn capture_mix(&mut self, index: usize, panes: &[ModulePane]) {
        if self.all_slots().all(|s| s.parameter.is_none())
            && panes.iter().all(|p| p.layer.is_none())
        {
            self.snapshots.looks[index] = None;
        }
        self.snapshots.capture(
            index,
            self.slots
                .iter()
                .chain(self.instruments.iter().flat_map(|b| b.slots.iter()))
                .chain(self.project.iter()),
            panes,
        );
        let look = self.snapshots.looks[index].get_or_insert_with(|| super::snapshots::Look {
            master: None,
            values: Vec::new(),
            layers: Vec::new(),
        });
        look.master = Some(crate::layers::Master {
            color: None,
            cc: None,
            ..self.master
        });
        self.snapshots.position = index as f32;
    }
    pub fn recall_mix(&mut self, index: usize, panes: &mut [ModulePane]) {
        if let Some(master) = self.snapshots.looks[index].as_ref().and_then(|l| l.master) {
            self.master = crate::layers::Master {
                color: self.master.color,
                cc: self.master.cc,
                ..master
            };
        }
        self.snapshots.recall(index, panes);
    }
    pub fn morph_mix(&mut self, t: f32, panes: &mut [ModulePane]) {
        if !t.is_finite() {
            return;
        }
        let t = t.clamp(0., 1.);
        if let [Some(a), Some(b)] = self
            .snapshots
            .looks
            .each_ref()
            .map(|l| l.as_ref().and_then(|l| l.master))
        {
            self.master.level = egui::lerp(a.level..=b.level, t);
            self.master.fx = a.fx.morph(b.fx, t);
        }
        self.snapshots.morph(t, panes);
    }
    pub fn from_legacy(panes: &[PaneState], selected: usize) -> Self {
        // Normalize older named artistic routes before importing their macro bank.
        let normalized: Vec<_> = panes
            .iter()
            .map(|saved| {
                let mut pane = ModulePane::new(saved.kind);
                pane.restore(saved);
                pane.import_legacy_macros();
                pane.snapshot()
            })
            .collect();
        let panes = normalized.as_slice();
        let mut result = Self::default();
        if let Some(macros) = panes.get(selected).and_then(|p| p.macros.as_ref()) {
            result.open = macros.open;
        }
        // Import every column at its original index, including inactive kinds.
        // Legacy files have no scene-wide limit on the number of assignments.
        for pane in panes {
            if let Some(macros) = &pane.macros {
                for kind in ModuleKind::ALL {
                    let source = &macros.banks[kind as usize];
                    if source.iter().all(|s| s == &Slot::default()) {
                        continue;
                    }
                    let target = ParameterContext {
                        pane: pane.instance_id.clone(),
                        kind,
                        external_id: None,
                    };
                    let slots = result.slots_for_mut(&target);
                    slots.clone_from(source);
                    for slot in slots.iter_mut().filter(|s| s.parameter.is_some()) {
                        slot.target = Some(target.clone());
                    }
                }
            }
            for (id, record) in &pane.external.records {
                let Some(slots) = record.bank.as_ref().and_then(|b| b.as_array()) else {
                    continue;
                };
                let target = ParameterContext {
                    pane: pane.instance_id.clone(),
                    kind: ModuleKind::External,
                    external_id: Some(id.clone()),
                };
                for (column, value) in slots.iter().take(12).enumerate() {
                    let mut value = value.clone();
                    if let Some(fields) = value.as_object_mut() {
                        fields.remove("target");
                    }
                    let Ok(mut slot) = serde_json::from_value::<Slot>(value) else {
                        continue;
                    };
                    if slot.parameter.is_some() {
                        slot.target = Some(target.clone());
                        result.slots_for_mut(&target)[column] = slot;
                    }
                }
            }
        }
        result
    }
    pub fn valid(&self, panes: &[PaneState]) -> bool {
        let mut targets = std::collections::HashSet::new();
        self.master.valid()
            && self.snapshots.valid(panes)
            && self.midi.len() <= 256
            && self.midi.iter().all(|m| {
                targets.insert((
                    &m.target.pane,
                    m.target.kind as usize,
                    &m.target.external_id,
                    &m.parameter.field,
                )) && m.input.valid()
                    && m.range.valid()
                    && m.parameter.valid()
                    && panes.iter().any(|p| {
                        p.instance_id == m.target.pane
                            && (p.external_target(&m.target)
                                || p.settings.iter().any(|s| {
                                    s.kind() == m.target.kind
                                        && crate::macros::get(s, &m.parameter.field).is_some()
                                }))
                    })
            })
            && self.valid_owners(panes)
            && self.all_slots().all(|slot| {
                let mut seen = std::collections::HashSet::new();
                slot.controls_valid()
                    && slot.parameter.is_some() == slot.target.is_some()
                    && (slot.parameter.is_some() || slot.destinations.is_empty())
                    && slot.destinations.len() < destinations::LIMIT
                    && slot.routes().all(|(t, p, travel)| {
                        travel.valid()
                            && p.valid()
                            && seen.insert((&t.pane, t.kind as usize, &t.external_id, &p.field))
                            && panes.iter().any(|pane| {
                                pane.instance_id == t.pane
                                    && if t.kind == ModuleKind::External {
                                        pane.external_target(t)
                                    } else {
                                        t.external_id.is_none()
                                            && pane.settings.iter().any(|s| {
                                                s.kind() == t.kind && get(s, &p.field).is_some()
                                            })
                                    }
                            })
                    })
            })
    }
    pub fn reconcile(&mut self, panes: &[ModulePane], bank: &signals::Bank) {
        self.snapshots
            .retain(&panes.iter().map(|p| p.instance_id()).collect::<Vec<_>>());
        self.midi
            .retain(|m| panes.iter().any(|p| p.instance_id() == m.target.pane));
        self.retain_banks(|id| panes.iter().any(|p| p.instance_id() == id));
        for slot in self.all_slots_mut() {
            if slot
                .signal
                .is_some_and(|id| bank.channels.iter().all(|s| s.id != id))
            {
                slot.signal = None;
            }
            slot.retain_targets(|t| panes.iter().any(|p| p.instance_id() == t.pane));
        }
    }
    pub fn for_panes(&self, panes: &[PaneState]) -> Self {
        let mut macros = self.clone();
        macros.project = Box::default();
        macros.snapshots.retain(
            &panes
                .iter()
                .map(|p| p.instance_id.as_str())
                .collect::<Vec<_>>(),
        );
        macros
            .midi
            .retain(|m| panes.iter().any(|p| p.instance_id == m.target.pane));
        macros.retain_banks(|id| panes.iter().any(|p| p.instance_id == id));
        for slot in macros.all_slots_mut() {
            slot.retain_targets(|t| panes.iter().any(|p| p.instance_id == t.pane));
        }
        macros
    }
    pub fn remove_component(&mut self, id: &str) {
        for look in &mut self.snapshots.looks {
            if let Some(saved) = look {
                saved.values.retain(|v| v.target.pane != id);
                saved.layers.retain(|l| l.pane != id);
                if saved.master.is_none() && saved.values.is_empty() && saved.layers.is_empty() {
                    *look = None;
                }
            }
        }
        self.midi.retain(|m| m.target.pane != id);
        self.retain_banks(|pane| pane != id);
        for slot in self.all_slots_mut() {
            slot.retain_targets(|t| t.pane != id);
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn bar(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        theme: &AppTheme,
        scope: &str,
        panes: &mut [ModulePane],
        show_gaps: bool,
        project: bool,
    ) {
        let Some(pane) = panes.first() else { return };
        let slots = self.edit_slots_mut(project, &pane.target_context());
        let mut components = components(panes, slots);
        if let Some(payload) = egui::DragAndDrop::payload::<ParameterDrag>(ui.ctx())
            && !components.iter().any(|c| c.target == payload.context)
            && let Some((index, pane)) = panes
                .iter()
                .enumerate()
                .find(|(_, p)| p.target_context() == payload.context)
            && let Some(settings) = pane.target_settings(&payload.context)
        {
            components.push(Component::new(
                index,
                payload.context.clone(),
                settings,
                pane.display_name().into_owned(),
            ));
        }
        let mut adapter = State::default();
        adapter.banks[0] = std::mem::take(slots);
        let mut placeholder = panes[0].copy_settings();
        super::bar_impl(
            ui,
            rect,
            theme,
            scope,
            ModuleKind::Waterfall,
            &mut adapter,
            &mut placeholder,
            Some(&mut components),
            show_gaps,
            project,
        );
        *slots = std::mem::take(&mut adapter.banks[0]);
        for component in components {
            component.commit(panes);
        }
    }
}
// Only materialize documents for mapped destinations or the current drag.
pub(super) fn components(panes: &[ModulePane], slots: &[Slot; 12]) -> Vec<Component> {
    panes
        .iter()
        .enumerate()
        .filter_map(|(index, pane)| {
            let target = pane.target_context();
            if !slots
                .iter()
                .any(|s| s.routes().any(|(t, _, _)| t == &target))
            {
                return None;
            }
            Some(Component::new(
                index,
                target.clone(),
                pane.target_settings(&target)?,
                pane.display_name().into_owned(),
            ))
        })
        .collect()
}
pub(super) struct Component {
    index: usize,
    pub target: ParameterContext,
    pub settings: ModuleSettings,
    original: ModuleSettings,
    pub document: serde_json::Value,
    pub effective: Vec<(String, f64)>,
    pub label: String,
}
impl Component {
    pub(super) fn base(&self, p: &ParameterSpec) -> Option<f64> {
        field(&self.document, &p.field)?.as_f64()
    }
    pub(super) fn update_effective(
        &mut self,
        slots: &[Slot; 12],
        snapshot: Option<&signals::Snapshot>,
    ) {
        if snapshot.is_some()
            && slots.iter().any(|s| {
                s.enabled && s.signal.is_some() && s.routes().any(|(t, _, _)| t == &self.target)
            })
        {
            self.effective = state_for(slots, &self.target).effective_document(
                self.target.kind,
                &self.document,
                snapshot,
            );
        }
    }
    pub(super) fn commit(self, panes: &mut [ModulePane]) {
        if self.settings != self.original {
            panes[self.index].apply_macro_settings(&self.settings);
        }
    }
    pub(super) fn new(
        index: usize,
        target: ParameterContext,
        settings: ModuleSettings,
        label: String,
    ) -> Self {
        Self {
            document: settings.parameter_document().unwrap_or_default(),
            original: settings.clone(),
            settings,
            target,
            index,
            effective: Vec::new(),
            label,
        }
    }
}
pub(super) fn move_knob(slot: &Slot, components: &mut [Component], position: f32) {
    for c in components {
        let changes: Vec<_> = slot
            .routes()
            .filter(|(t, _, _)| *t == &c.target)
            .map(|(_, p, r)| (p.field.clone(), r.value(p, position)))
            .collect();
        set_many(&mut c.settings, &changes);
    }
}
pub(crate) fn state_for(slots: &[Slot; 12], target: &ParameterContext) -> State {
    let mut state = State::default();
    for (index, slot) in slots.iter().enumerate() {
        slot.project_into(
            &mut state.banks[super::bank_index(target.kind)][index],
            |t| t == target,
        );
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parameter() -> ParameterSpec {
        ParameterSpec {
            field: "height".into(),
            label: "Height".into(),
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
    #[test]
    fn project_bank_survives_localization_and_projects_routes_without_copying_into_clips() {
        let mut panes = [
            ModulePane::new(ModuleKind::Waterfall),
            ModulePane::new(ModuleKind::Waterfall),
        ];
        let mut macros = SceneMacros::default();
        for pane in &panes {
            macros.project[0].add_destination(
                &ParameterDrag {
                    context: pane.target_context(),
                    spec: parameter(),
                },
                Travel::default(),
            );
        }
        macros.project[0].signal = Some(13);
        macros.project[0].depth = 0.2;
        macros.project[0].controller = Some(Default::default());
        macros.localize(&panes, &[0, 1]);
        let saved = panes.each_ref().map(|p| p.snapshot());
        assert!(macros.valid(&saved));
        let mut loaded: SceneMacros =
            serde_json::from_slice(&serde_json::to_vec(&macros).unwrap()).unwrap();
        assert_eq!(loaded, macros);
        let clip = loaded.for_panes(&saved[..1]);
        assert!(
            serde_json::to_value(&clip)
                .unwrap()
                .get("project")
                .is_none()
        );
        let mut mapped = components(&panes, &loaded.project);
        move_knob(&loaded.project[0], &mut mapped, 0.5);
        for component in mapped {
            component.commit(&mut panes);
        }
        let mut snapshot = signals::Snapshot::default();
        snapshot.values.insert(
            13,
            signals::Sample {
                value: 0.5,
                availability: 1.,
                ..Default::default()
            },
        );
        for pane in &mut panes {
            pane.set_scene_macros(&loaded);
            assert_eq!(get(&pane.copy_settings(), "height"), Some(5.));
            let values = pane.performance_state().effective(
                pane.kind,
                &pane.copy_settings(),
                Some(&snapshot),
            );
            assert!((values[0].1 - 6.).abs() < 1e-5);
        }
        loaded.remove_component(panes[0].instance_id());
        assert_eq!(loaded.project[0].routes().count(), 1);
        assert!(loaded.project[0].contains(&panes[1].target_context(), "height"));
    }
    #[test]
    fn linked_knob_routes_same_and_cross_pane_and_recalls_independent_ranges() {
        let mut panes = [
            ModulePane::new(ModuleKind::Waterfall),
            ModulePane::new(ModuleKind::Waterfall),
        ];
        let mut macros = SceneMacros::default();
        let slot = &mut macros.slots[2];
        slot.signal = Some(9);
        slot.depth = 0.2;
        let mut components: Vec<_> = panes
            .iter()
            .enumerate()
            .map(|(i, p)| Component::new(i, p.target_context(), p.copy_settings(), String::new()))
            .collect();
        let height = ParameterDrag {
            context: panes[0].target_context(),
            spec: parameter(),
        };
        let zoom = ParameterDrag {
            context: height.context.clone(),
            spec: ParameterSpec {
                field: "zoom".into(),
                min: 0.1,
                logarithmic: true,
                ..parameter()
            },
        };
        let other = ParameterDrag {
            context: panes[1].target_context(),
            spec: parameter(),
        };
        let reverse = Travel {
            start: 0.6,
            end: 0.2,
        };
        slot.add_destination(&height, Travel::default());
        slot.add_destination(&zoom, Travel::default());
        slot.add_destination(&other, reverse);
        slot.add_destination(&height, reverse);
        assert_eq!(slot.routes().count(), 3);
        move_knob(slot, &mut components, 0.5);
        for c in components {
            c.commit(&mut panes);
        }
        assert_eq!(get(&panes[0].copy_settings(), "height"), Some(5.));
        assert_eq!(get(&panes[0].copy_settings(), "zoom"), Some(1.));
        assert_eq!(get(&panes[1].copy_settings(), "height"), Some(4.));
        macros.capture_mix(0, &panes);
        assert_eq!(macros.snapshots.looks[0].as_ref().unwrap().values.len(), 3);
        let saved = panes.each_ref().map(|p| p.snapshot());
        assert!(macros.valid(&saved));
        let mut snapshot = signals::Snapshot::default();
        snapshot.values.insert(
            9,
            signals::Sample {
                value: 0.5,
                availability: 1.,
                ..Default::default()
            },
        );
        for (i, expected) in [(0, 6.), (1, 3.6)] {
            let target = panes[i].target_context();
            let state = state_for(&macros.slots, &target);
            let settings = panes[i].copy_settings();
            let live = state.effective(target.kind, &settings, Some(&snapshot));
            assert_eq!(live.len(), 2 - i);
            assert!((live[0].1 - expected).abs() < 1e-5);
            if i == 0 {
                assert!((live[1].1 - 10_f64.powf(0.2)).abs() < 1e-5);
            }
            assert_eq!(settings, panes[i].copy_settings());
        }
        let mut loaded: SceneMacros =
            serde_json::from_slice(&serde_json::to_vec(&macros).unwrap()).unwrap();
        assert_eq!(loaded, macros);
        loaded.slots[2].destinations[0].travel.end = 0.;
        assert!(!loaded.valid(&saved));
        loaded = macros.clone();
        loaded.slots[2].destinations[0].target.pane = "lost".into();
        assert!(!loaded.valid(&saved));
        let mut settings = panes[1].copy_settings();
        set(&mut settings, "height", 0.5);
        panes[1].apply_macro_settings(&settings);
        macros.recall_mix(0, &mut panes);
        assert_eq!(get(&panes[1].copy_settings(), "height"), Some(4.));
        // A scene written before instrument banks existed can link two panes
        // in one column. Migration preserves the individual travel and source.
        macros.localize(&panes, &[0, 1]);
        assert!(macros.valid(&saved));
        assert_eq!(
            macros.slots_for(&panes[0].target_context())[2]
                .routes()
                .count(),
            2
        );
        let second = &macros.slots_for(&panes[1].target_context())[2];
        assert_eq!(second.routes().count(), 1);
        assert_eq!(second.signal, Some(9));
        assert_eq!(second.travel, reverse);
        macros.remove_component(panes[0].instance_id());
        assert_eq!(macros.slots[2].target.as_ref(), Some(&other.context));
        assert_eq!(macros.slots[2].travel, reverse);
        assert_eq!(macros.slots[2].signal, Some(9));
        assert!(macros.valid(&saved[1..]));
    }

    #[test]
    fn default_slots_keep_the_legacy_shape_and_travel_maps_native_units() {
        let legacy = serde_json::to_value(Slot::default()).unwrap();
        assert!(legacy.get("destinations").is_none() && legacy.get("travel").is_none());
        let p = ParameterSpec {
            integer: true,
            scale: 2.,
            ..parameter()
        };
        let range = Travel::through(0.5, 0.2);
        assert_eq!(range.value(&p, 0.5), 4.);
        assert_eq!(range.value(&p, 0.95), 8.);
        assert!((range.position(&p, 2.) - 0.5).abs() < 1e-5);
    }
    #[test]
    fn legacy_banks_keep_their_columns_and_targets_isolate_identical_component_parameters() {
        let mut a = ModulePane::new(ModuleKind::Waterfall);
        let mut b = ModulePane::new(ModuleKind::Waterfall);
        a.macros.assign(ModuleKind::Waterfall, 0, parameter());
        b.macros.assign(ModuleKind::Waterfall, 0, parameter());
        a.macros.banks[0][0].signal = Some(1);
        b.macros.banks[0][0].signal = Some(1);
        a.macros.banks[0][0].depth = 0.1;
        b.macros.banks[0][0].depth = -0.2;
        let panes = vec![a.snapshot(), b.snapshot()];
        let mut macros = SceneMacros::from_legacy(&panes, 0);
        assert_eq!(
            macros.slots[0].target.as_ref().unwrap().pane,
            a.instance_id()
        );
        assert_eq!(
            macros.slots_for(&b.target_context())[0]
                .target
                .as_ref()
                .unwrap()
                .pane,
            b.instance_id()
        );
        assert!(macros.valid(&panes));
        let mut snapshot = signals::Snapshot::default();
        snapshot.values.insert(
            1,
            signals::Sample {
                value: 0.5,
                availability: 1.0,
                ..Default::default()
            },
        );
        for (index, expected) in [(0, 0.5), (1, -1.0)] {
            let target = &[a.target_context(), b.target_context()][index];
            let settings = if index == 0 {
                a.copy_settings()
            } else {
                b.copy_settings()
            };
            let base = get(&settings, "height").unwrap();
            let values = state_for(macros.slots_for(target), target).effective(
                target.kind,
                &settings,
                Some(&snapshot),
            );
            assert_eq!(values.len(), 1);
            assert!((values[0].1 - (base + expected).clamp(0.0, 10.0)).abs() < 1e-5);
        }
        let loaded: SceneMacros =
            serde_json::from_slice(&serde_json::to_vec(&macros).unwrap()).unwrap();
        assert_eq!(loaded, macros);
        macros.remove_component(a.instance_id());
        assert!(macros.slots_for(&a.target_context())[0].parameter.is_none());
        assert!(macros.slots[0].parameter.is_some());
        let mut bank = signals::Bank::default();
        bank.add(signals::Method::Band);
        macros.reconcile(&[a, b], &bank);
        assert_eq!(macros.slots[0].signal, Some(1));
        bank.remove_channel(1);
        let mut a = ModulePane::new(ModuleKind::Waterfall);
        a.restore(&panes[1]);
        macros.reconcile(&[a], &bank);
        assert!(macros.slots[0].signal.is_none());
        assert!(macros.slots[0].parameter.is_some());
        macros.slots[0].target.as_mut().unwrap().pane = "missing".into();
        assert!(!macros.valid(&panes));
    }
}

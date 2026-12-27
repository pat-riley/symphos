//! A bank belongs to one pane and one instrument, even when several panes
//! display the same kind. Selection only changes which bank the editor sees.
use super::*;
use crate::modules::{ModulePane, PaneState};
use scene::SceneMacros;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InstrumentBank {
    pub target: ParameterContext,
    pub slots: Box<[Slot; 12]>,
}

impl SceneMacros {
    pub fn all_slots(&self) -> impl Iterator<Item = &Slot> {
        self.slots
            .iter()
            .chain(self.instruments.iter().flat_map(|b| b.slots.iter()))
            .chain(self.project.iter())
    }

    pub fn all_slots_mut(&mut self) -> impl Iterator<Item = &mut Slot> {
        self.slots
            .iter_mut()
            .chain(self.instruments.iter_mut().flat_map(|b| b.slots.iter_mut()))
            .chain(self.project.iter_mut())
    }

    pub fn edit_slots_mut(&mut self, project: bool, target: &ParameterContext) -> &mut [Slot; 12] {
        if project {
            &mut self.project
        } else {
            self.slots_for_mut(target)
        }
    }

    pub fn slots_for(&self, target: &ParameterContext) -> &[Slot; 12] {
        static EMPTY: std::sync::LazyLock<[Slot; 12]> = std::sync::LazyLock::new(Default::default);
        if self.owner.as_ref().is_none_or(|t| t == target) {
            return &self.slots;
        }
        self.instruments
            .iter()
            .find(|b| &b.target == target)
            .map_or(&EMPTY, |b| &*b.slots)
    }

    pub fn midi_and_slots(
        &mut self,
        target: &ParameterContext,
    ) -> (&mut Vec<crate::midi::mapping::Mapping>, &mut [Slot; 12]) {
        // A legacy inline bank can still be present during paste or undo.
        if self.owner.is_none() {
            self.owner = self.slots.iter().find_map(|s| s.target.clone());
        }
        if self.owner.get_or_insert_with(|| target.clone()) == target {
            return (&mut self.midi, &mut self.slots);
        }
        let i = self
            .instruments
            .iter()
            .position(|b| &b.target == target)
            .unwrap_or_else(|| {
                self.instruments.push(InstrumentBank {
                    target: target.clone(),
                    slots: Box::default(),
                });
                self.instruments.len() - 1
            });
        (&mut self.midi, &mut self.instruments[i].slots)
    }

    pub fn slots_for_mut(&mut self, target: &ParameterContext) -> &mut [Slot; 12] {
        self.midi_and_slots(target).1
    }

    pub(super) fn valid_owners(&self, panes: &[PaneState]) -> bool {
        let Some(first) = &self.owner else {
            return self.instruments.is_empty();
        };
        let mut seen = std::collections::HashSet::new();
        std::iter::once((first, &self.slots))
            .chain(self.instruments.iter().map(|b| (&b.target, &*b.slots)))
            .all(|(t, slots)| {
                seen.insert((&t.pane, t.kind as usize, &t.external_id))
                    && panes.iter().any(|p| {
                        p.instance_id == t.pane
                            && (p.external_target(t)
                                || (t.external_id.is_none()
                                    && p.settings.iter().any(|s| s.kind() == t.kind)))
                    })
                    && slots
                        .iter()
                        .flat_map(Slot::routes)
                        .all(|(dest, _, _)| dest == t)
            })
    }

    pub(super) fn retain_banks(&mut self, keep: impl Fn(&str) -> bool) {
        self.instruments.retain(|b| keep(&b.target.pane));
        if self.owner.as_ref().is_some_and(|t| !keep(&t.pane)) {
            if self.instruments.is_empty() {
                self.owner = None;
                self.slots = Default::default();
            } else {
                let bank = self.instruments.remove(0);
                self.owner = Some(bank.target);
                self.slots = *bank.slots;
            }
        }
    }

    // Old scene-wide knobs may contain several instruments. Preserve their
    // column, ranges and modulation while splitting them into local controls.
    pub fn localize(&mut self, panes: &[ModulePane], open: &[usize]) {
        if self.owner.is_none() && self.slots.iter().any(|s| s.target.is_some()) {
            let old = std::mem::take(&mut self.slots);
            for (i, slot) in old.iter().enumerate() {
                for (target, _, _) in slot.routes() {
                    let dest = &mut self.slots_for_mut(target)[i];
                    if dest.target.is_some() {
                        continue;
                    }
                    *dest = slot.clone();
                    dest.retain_targets(|t| t == target);
                    starters::rename_legacy(dest, target.kind);
                }
            }
            for (i, slot) in old.into_iter().enumerate() {
                if slot.target.is_none() {
                    self.slots[i] = slot;
                }
            }
        }
        for &i in open {
            self.ensure_instrument(panes, i);
        }
    }

    pub fn ensure_instrument(&mut self, panes: &[ModulePane], i: usize) {
        let t = panes[i].target_context();
        if self.owner.as_ref() != Some(&t) && !self.instruments.iter().any(|b| b.target == t) {
            self.add_starters(panes, i);
        }
    }

    pub fn paste_instruments(&mut self, mut copied: Self, id: &str) {
        for t in copied
            .owner
            .iter_mut()
            .chain(copied.instruments.iter_mut().map(|b| &mut b.target))
        {
            t.pane = id.to_owned();
        }
        for slot in copied.all_slots_mut() {
            if let Some(t) = &mut slot.target {
                t.pane = id.to_owned();
            }
            for d in &mut slot.destinations {
                d.target.pane = id.to_owned();
            }
        }
        if let Some(target) = copied.owner {
            *self.slots_for_mut(&target) = copied.slots;
            self.instruments.extend(copied.instruments);
        } else {
            for (i, slot) in copied.slots.into_iter().enumerate() {
                if let Some(t) = slot.target.clone() {
                    self.slots_for_mut(&t)[i] = slot;
                }
            }
        }
    }
}

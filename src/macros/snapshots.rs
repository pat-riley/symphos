//! Two persistent performance looks, addressed by stable component/parameter IDs.
//! Mapped controls and layer transforms are captured. Audio routes, media, modes and
//! simulation history remain live. A morph always reads its immutable endpoints.
use super::{ParameterContext, ParameterSpec, Slot};
use crate::modules::{ModulePane, PaneState};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshots {
    pub looks: [Option<Look>; 2],
    pub position: f32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<crate::layers::Master>,
    pub values: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<LayerLook>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerLook {
    pub pane: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fx: Option<crate::layers::Effects>,
    opacity: f32,
    scale: f32,
    x: f32,
    y: f32,
}
impl LayerLook {
    fn apply(&self, other: &Self, t: f32, panes: &mut [ModulePane]) {
        if let Some(layer) = panes
            .iter_mut()
            .find(|p| p.instance_id() == self.pane)
            .and_then(|p| p.layer.as_mut())
        {
            let mix = |a: f32, b: f32| egui::lerp(a..=b, t);
            if let (Some(a), Some(b)) = (self.fx, other.fx) {
                layer.fx = a.morph(b, t);
            }
            layer.opacity = mix(self.opacity, other.opacity);
            layer.scale = mix(self.scale, other.scale);
            layer.x = mix(self.x, other.x);
            layer.y = mix(self.y, other.y);
        }
    }
    fn valid(&self) -> bool {
        self.fx.is_none_or(|fx| fx == fx.bounded())
            && (0.0..=1.).contains(&self.opacity)
            && (0.1..=3.).contains(&self.scale)
            && (-1.0..=1.).contains(&self.x)
            && (-1.0..=1.).contains(&self.y)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Value {
    pub target: ParameterContext,
    pub parameter: ParameterSpec,
    pub value: f64,
}
impl Snapshots {
    pub fn capture<'a>(
        &mut self,
        index: usize,
        slots: impl IntoIterator<Item = &'a Slot>,
        panes: &[ModulePane],
    ) {
        let mut values = Vec::new();
        for (target, spec, _) in slots.into_iter().flat_map(Slot::routes) {
            if values
                .iter()
                .any(|v: &Value| &v.target == target && v.parameter.field == spec.field)
            {
                continue;
            }
            let Some(pane) = panes.iter().find(|p| p.instance_id() == target.pane) else {
                continue;
            };
            let Some(settings) = pane.target_settings(target) else {
                // Recapturing a mixed look while a package is missing must
                // keep the last value for each still-assigned missing control.
                if let Some(previous) = self.looks[index].as_ref().and_then(|look| {
                    look.values
                        .iter()
                        .find(|v| &v.target == target && &v.parameter == spec)
                }) {
                    values.push(previous.clone());
                }
                continue;
            };
            if let Some(value) = super::get(&settings, &spec.field)
                && spec.valid()
                && value.is_finite()
                && (spec.safe_min..=spec.safe_max).contains(&value)
            {
                values.push(Value {
                    target: target.clone(),
                    parameter: spec.clone(),
                    value,
                });
            }
        }
        let layers: Vec<_> = panes
            .iter()
            .filter_map(|p| {
                let l = p.layer?;
                Some(LayerLook {
                    pane: p.instance_id().into(),
                    fx: Some(l.fx),
                    opacity: l.opacity,
                    scale: l.scale,
                    x: l.x,
                    y: l.y,
                })
            })
            .collect();
        if !values.is_empty() || !layers.is_empty() {
            self.looks[index] = Some(Look {
                values,
                layers,
                master: None,
            });
            self.position = index as f32;
        }
    }
    pub fn valid(&self, panes: &[PaneState]) -> bool {
        self.position.is_finite()
            && (0.0..=1.0).contains(&self.position)
            && self.looks.iter().flatten().all(|look| {
                let mut keys = std::collections::HashSet::new();
                let mut layer_ids = std::collections::HashSet::new();
                (look.master.is_some() || !look.values.is_empty() || !look.layers.is_empty())
                    && look.master.is_none_or(crate::layers::Master::valid)
                    && look.layers.len() <= crate::layers::MAX_LAYERS
                    && look.layers.iter().all(|l| {
                        l.valid()
                            && layer_ids.insert(&l.pane)
                            && panes.iter().any(|p| p.instance_id == l.pane)
                    })
                    && look.values.len()
                        <= crate::workspace::MAX_PANES * 12 * super::destinations::LIMIT
                    && look.values.iter().all(|v| {
                        v.parameter.valid()
                            && v.value.is_finite()
                            && (v.parameter.safe_min..=v.parameter.safe_max).contains(&v.value)
                            && keys.insert((
                                &v.target.pane,
                                v.target.kind as usize,
                                &v.target.external_id,
                                &v.parameter.field,
                            ))
                            && panes.iter().any(|p| {
                                p.instance_id == v.target.pane
                                    && (p.external_target(&v.target)
                                        || p.settings.iter().any(|s| {
                                            s.kind() == v.target.kind
                                                && super::get(s, &v.parameter.field).is_some()
                                        }))
                            })
                    })
            })
    }
    pub fn retain(&mut self, ids: &[&str]) {
        for look in &mut self.looks {
            if let Some(saved) = look {
                saved
                    .values
                    .retain(|v| ids.contains(&v.target.pane.as_str()));
                saved.layers.retain(|l| ids.contains(&l.pane.as_str()));
                if saved.master.is_none() && saved.values.is_empty() && saved.layers.is_empty() {
                    *look = None;
                }
            }
        }
    }
    pub fn matched(&self) -> usize {
        let (Some(a), Some(b)) = (&self.looks[0], &self.looks[1]) else {
            return 0;
        };
        usize::from(a.master.is_some() && b.master.is_some())
            + a.values
                .iter()
                .filter(|v| b.values.iter().any(|w| compatible(v, w)))
                .count()
            + a.layers
                .iter()
                .filter(|l| b.layers.iter().any(|w| w.pane == l.pane))
                .count()
    }
    pub fn recall(&mut self, index: usize, panes: &mut [ModulePane]) {
        if let Some(look) = &self.looks[index] {
            for l in &look.layers {
                l.apply(l, 0., panes);
            }
            apply(
                &look.values.iter().map(|v| (v, v.value)).collect::<Vec<_>>(),
                panes,
            );
            self.position = index as f32;
        }
    }
    pub fn morph(&mut self, position: f32, panes: &mut [ModulePane]) {
        if !position.is_finite() {
            return;
        }
        let (Some(a), Some(b)) = (&self.looks[0], &self.looks[1]) else {
            return;
        };
        self.position = position.clamp(0.0, 1.0);
        for l in &a.layers {
            if let Some(other) = b.layers.iter().find(|w| w.pane == l.pane) {
                l.apply(other, self.position, panes);
            }
        }
        let t = f64::from(self.position);
        let values = a
            .values
            .iter()
            .filter_map(|v| {
                let w = b.values.iter().find(|w| compatible(v, w))?;
                let x = if v.parameter.logarithmic && v.value > 0.0 && w.value > 0.0 {
                    (v.value.ln() + (w.value.ln() - v.value.ln()) * t).exp()
                } else {
                    v.value + (w.value - v.value) * t
                };
                Some((v, x.clamp(v.parameter.safe_min, v.parameter.safe_max)))
            })
            .collect::<Vec<_>>();
        apply(&values, panes);
    }
}
fn compatible(a: &Value, b: &Value) -> bool {
    a.target == b.target && a.parameter == b.parameter
}
fn apply(values: &[(&Value, f64)], panes: &mut [ModulePane]) {
    for pane in panes {
        for &(v, x) in values {
            if v.target.kind == crate::modules::ModuleKind::External
                && v.target.pane == pane.instance_id()
                && let Some(mut settings) = pane.target_settings(&v.target)
                && super::set(&mut settings, &v.parameter.field, x)
            {
                pane.apply_macro_settings(&settings);
            }
        }
        // There are at most twelve values. Group updates by kind so the live
        // settings document is rebuilt once per affected component, not per knob.
        for kind in crate::modules::ModuleKind::ALL {
            let changes = values
                .iter()
                .filter(|(v, _)| v.target.pane == pane.instance_id() && v.target.kind == kind)
                .map(|(v, x)| (v.parameter.field.clone(), *x))
                .collect::<Vec<_>>();
            if changes.is_empty() {
                continue;
            }
            let mut settings = pane.settings_for(kind);
            if super::set_many(&mut settings, &changes) {
                pane.apply_macro_settings(&settings);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::ModuleKind;
    fn setup() -> (Vec<ModulePane>, [Slot; 12]) {
        let panes = vec![ModulePane::new(ModuleKind::Waterfall)];
        let mut slots = std::array::from_fn(|_| Slot::default());
        slots[0].target = Some(ParameterContext {
            external_id: None,
            pane: panes[0].instance_id().into(),
            kind: ModuleKind::Waterfall,
        });
        slots[0].parameter = Some(ParameterSpec {
            field: "height".into(),
            label: "Height".into(),
            min: 0.1,
            max: 3.0,
            safe_min: 0.1,
            safe_max: 3.0,
            default: 1.0,
            integer: false,
            logarithmic: false,
            scale: 1.0,
        });
        (panes, slots)
    }
    fn height(panes: &[ModulePane]) -> f64 {
        super::super::get(&panes[0].copy_settings(), "height").unwrap()
    }
    fn set(panes: &mut [ModulePane], v: f64) {
        let mut s = panes[0].copy_settings();
        super::super::set(&mut s, "height", v);
        panes[0].apply_macro_settings(&s);
    }
    #[test]
    fn immutable_endpoints_recall_morph_and_round_trip() {
        let (mut panes, slots) = setup();
        let mut s = Snapshots::default();
        set(&mut panes, 0.5);
        s.capture(0, &slots, &panes);
        set(&mut panes, 2.5);
        s.capture(1, &slots, &panes);
        for _ in 0..100 {
            s.morph(0.25, &mut panes);
            assert!((height(&panes) - 1.0).abs() < 1e-6);
        }
        s.morph(2.0, &mut panes);
        assert_eq!(height(&panes), 2.5);
        s.morph(f32::NAN, &mut panes);
        assert_eq!(height(&panes), 2.5);
        s.recall(0, &mut panes);
        assert_eq!(height(&panes), 0.5);
        assert_eq!(s.matched(), 1);
        assert!(s.valid(&panes.iter().map(|p| p.snapshot()).collect::<Vec<_>>()));
        let saved = serde_json::to_vec(&s).unwrap();
        let loaded: Snapshots = serde_json::from_slice(&saved).unwrap();
        assert_eq!(s, loaded);
    }
    #[test]
    fn missing_components_and_changed_bindings_are_safe() {
        let (mut panes, slots) = setup();
        let mut s = Snapshots::default();
        s.capture(0, &slots, &panes);
        s.capture(1, &slots, &panes);
        let before = height(&panes);
        s.looks[1].as_mut().unwrap().values[0].parameter.label = "Changed contract".into();
        assert_eq!(s.matched(), 0);
        s.morph(0.5, &mut panes);
        assert_eq!(height(&panes), before);
        s.retain(&[]);
        assert_eq!(s.looks, [None, None]);
    }
    #[test]
    fn layer_only_looks_morph_by_identity_without_overwriting_blend_or_order() {
        use crate::layers::{Blend, Layer};
        let mut panes = [
            ModulePane::new(ModuleKind::Tunnel),
            ModulePane::new(ModuleKind::Hologram),
        ];
        let slots: [Slot; 12] = std::array::from_fn(|_| Slot::default());
        panes[0].layer = Some(Layer::default());
        let mut looks = Snapshots::default();
        looks.capture(0, &slots, &panes);
        panes[0].layer = Some(Layer {
            opacity: 0.,
            scale: 2.,
            x: -0.5,
            blend: Blend::Normal,
            ..Default::default()
        });
        looks.capture(1, &slots, &panes);
        assert_eq!(looks.matched(), 1);
        assert!(looks.valid(&panes.each_ref().map(ModulePane::snapshot)));
        panes.swap(0, 1);
        looks.morph(0.5, &mut panes);
        let layer = panes[1].layer.unwrap();
        assert_eq!(
            (layer.opacity, layer.scale, layer.x, layer.blend),
            (0.5, 1.5, -0.25, Blend::Normal)
        );
        looks.recall(0, &mut panes);
        assert_eq!(panes[1].layer.unwrap().opacity, 1.);
        panes[1].layer = None;
        looks.recall(1, &mut panes);
        assert!(panes[1].layer.is_none());
        looks.retain(&[panes[0].instance_id()]);
        assert_eq!(looks.looks, [None, None]);
    }

    #[test]
    fn old_scene_macro_documents_default_to_empty_snapshots() {
        let bank: super::super::scene::SceneMacros = serde_json::from_str("{}").unwrap();
        assert_eq!(bank.snapshots, Snapshots::default());
    }
}

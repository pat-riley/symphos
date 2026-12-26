//! The first address stays in the original slot fields for single-target projects.
use super::*;

pub(crate) const LIMIT: usize = 2 * crate::workspace::MAX_PANES;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Travel {
    pub start: f32,
    pub end: f32,
}
impl Default for Travel {
    fn default() -> Self {
        Self { start: 0., end: 1. }
    }
}
impl Travel {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn valid(self) -> bool {
        (0.0..=1.0).contains(&self.start)
            && (0.0..=1.0).contains(&self.end)
            && self.span().abs() >= 1e-6
    }
    pub fn span(self) -> f32 {
        self.end - self.start
    }
    pub fn position(self, spec: &ParameterSpec, value: f64) -> f32 {
        ((spec.normalized(value) - self.start) / self.span()).clamp(0., 1.)
    }
    pub fn value(self, spec: &ParameterSpec, position: f32) -> f64 {
        spec.value(egui::lerp(self.start..=self.end, position)) * spec.scale
    }
    // Keep the new parameter at its original value when the knob first moves.
    pub fn through(position: f32, current: f32) -> Self {
        let width = (current / position.max(1e-6))
            .min((1. - current) / (1. - position).max(1e-6))
            .min(1.);
        if width < 0.001 {
            return Self::default();
        }
        let start = (current - position * width).max(0.);
        Self {
            start,
            end: (start + width).min(1.),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Destination {
    pub target: ParameterContext,
    pub parameter: ParameterSpec,
    #[serde(default, skip_serializing_if = "Travel::is_default")]
    pub travel: Travel,
}

impl Slot {
    pub(crate) fn routes(
        &self,
    ) -> impl Iterator<Item = (&ParameterContext, &ParameterSpec, Travel)> {
        self.target
            .as_ref()
            .zip(self.parameter.as_ref())
            .into_iter()
            .map(|(t, p)| (t, p, self.travel))
            .chain(
                self.destinations
                    .iter()
                    .map(|d| (&d.target, &d.parameter, d.travel)),
            )
    }
    // Legacy per-instrument banks can have a primary parameter without a target.
    pub(crate) fn bindings(&self) -> impl Iterator<Item = (&ParameterSpec, Travel)> {
        self.parameter
            .iter()
            .map(|p| (p, self.travel))
            .chain(self.destinations.iter().map(|d| (&d.parameter, d.travel)))
    }
    pub(crate) fn contains(&self, target: &ParameterContext, field: &str) -> bool {
        self.routes()
            .any(|(t, p, _)| t == target && p.field == field)
    }
    pub(crate) fn full(&self) -> bool {
        self.destinations.len() >= LIMIT - 1
    }
    pub(crate) fn initial_travel(
        &self,
        payload: &ParameterDrag,
        read: impl Fn(&ParameterContext, &ParameterSpec) -> Option<f64>,
    ) -> Travel {
        if let Some((t, p, range)) = self.routes().next()
            && let Some(base) = read(t, p)
            && let Some(value) = read(&payload.context, &payload.spec)
        {
            let travel = Travel::through(
                range.position(p, base / p.scale),
                payload.spec.normalized(value / payload.spec.scale),
            );
            if payload.spec.value(travel.start) != payload.spec.value(travel.end) {
                return travel;
            }
        }
        Travel::default()
    }
    pub(crate) fn add_destination(&mut self, payload: &ParameterDrag, travel: Travel) {
        if self.full() || self.contains(&payload.context, &payload.spec.field) {
            return;
        }
        self.starter = None;
        if self.parameter.is_none() {
            self.target = Some(payload.context.clone());
            self.parameter = Some(payload.spec.clone());
            self.travel = Travel::default();
        } else {
            self.destinations.push(Destination {
                target: payload.context.clone(),
                parameter: payload.spec.clone(),
                travel,
            });
        }
    }
    pub(crate) fn remove_destination(&mut self, index: usize) {
        self.starter = None;
        if index > 0 {
            self.destinations.remove(index - 1);
        } else if self.destinations.is_empty() {
            self.controller = None;
            self.parameter = None;
            self.target = None;
            self.travel = Travel::default();
        } else {
            let next = self.destinations.remove(0);
            self.target = Some(next.target);
            self.parameter = Some(next.parameter);
            self.travel = next.travel;
        }
    }
    pub(crate) fn retain_targets(&mut self, keep: impl Fn(&ParameterContext) -> bool) {
        self.destinations.retain(|d| keep(&d.target));
        if self.target.as_ref().is_some_and(|t| !keep(t)) {
            let starter = self.starter;
            self.remove_destination(0);
            if starter.is_some() && self.parameter.is_none() {
                *self = Slot::default();
            } else {
                self.starter = starter;
            }
        }
    }
    // Keep the macro index stable for inspector indicators. No copies on unchanged frames.
    pub(crate) fn project_into(&self, out: &mut Slot, matches: impl Fn(&ParameterContext) -> bool) {
        let mut selected = self.routes().filter(|(t, _, _)| matches(t)).peekable();
        if selected.peek().is_none() {
            if out.parameter.is_some() || out.target.is_some() {
                *out = Slot::default();
            }
            return;
        }
        if self.destinations.is_empty() {
            if out != self {
                out.clone_from(self);
            }
        } else if !selected.eq(out.routes()) || !self.same_controls(out) {
            out.clone_from(self);
            out.retain_targets(matches);
        }
    }
    fn same_controls(&self, other: &Slot) -> bool {
        self.name == other.name
            && self.color == other.color
            && self.color_alpha == other.color_alpha
            && self.signal == other.signal
            && self.depth == other.depth
            && self.enabled == other.enabled
            && self.invert == other.invert
            && self.output_min == other.output_min
            && self.output_max == other.output_max
    }
}

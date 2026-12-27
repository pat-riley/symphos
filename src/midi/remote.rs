//! Physical grid pads address fixed slots. Mixer bindings address the instrument
//! instance, even if its channel moves. No device identity is inferred by name.
use super::*;
use crate::parameter::schema::{ParameterContext, ParameterSpec};
use crate::scenes::launcher::{COLS, ROWS};
use egui::{Color32, Rect, Ui};

pub type Lights = BTreeMap<(i32, u8, u8), u8>;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Target {
    Pad(usize, usize),
    Row(usize),
    Select(usize),
    Tap,
    Tempo,
    Run,
    Cancel,
    NextBank,
    PreviousBank,
    Mix(Option<String>, Control),
    Signal(u64, SignalControl),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignalControl {
    Gain,
    Mute,
    Solo,
    Influence,
    Rate,
    Phase,
    Depth,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Control {
    Effect(crate::layers::EffectKind),
    Level,
    // Preserve the original wire name for saved toggle assignments.
    #[serde(rename = "Visible", alias = "Mute")]
    Mute,
    Solo,
    Scale,
    X,
    Y,
    Bypass,
    Exposure,
    Contrast,
    Saturation,
    Bloom,
    BloomRadius,
    BloomThreshold,
    Grain,
    Vignette,
    Blur,
    BlurRadius,
    Chromatic,
    HueMix,
    HueDegrees,
    Posterize,
    Levels,
    Kaleidoscope,
    Sectors,
    Rotation,
}
impl Control {
    pub fn field(self, fx: &mut crate::layers::Effects) -> Option<(&mut f32, f32, f32)> {
        use Control::*;
        Some(match self {
            Exposure => (&mut fx.exposure, -2., 2.),
            Contrast => (&mut fx.contrast, 0., 2.),
            Saturation => (&mut fx.saturation, 0., 2.),
            Bloom => (&mut fx.bloom, 0., 1.),
            BloomRadius => (&mut fx.bloom_radius, 0., 1.),
            BloomThreshold => (&mut fx.bloom_threshold, 0., 0.95),
            Grain => (&mut fx.grain, 0., 1.),
            Vignette => (&mut fx.vignette, 0., 1.),
            Blur => (&mut fx.blur, 0., 1.),
            BlurRadius => (&mut fx.blur_radius, 0., 1.),
            Chromatic => (&mut fx.chromatic, 0., 1.),
            HueMix => (&mut fx.hue_mix, 0., 1.),
            HueDegrees => (&mut fx.hue_degrees, -180., 180.),
            Posterize => (&mut fx.posterize, 0., 1.),
            Levels => (&mut fx.posterize_levels, 2., 32.),
            Kaleidoscope => (&mut fx.kaleidoscope, 0., 1.),
            Sectors => (&mut fx.kaleidoscope_segments, 2., 16.),
            Rotation => (&mut fx.kaleidoscope_rotation, -180., 180.),
            _ => return None,
        })
    }
}
impl Target {
    pub fn label(&self) -> String {
        match self {
            Self::Pad(c, r) => format!("Track {} · Slot {}", c + 1, r + 1),
            Self::Row(r) => format!("Master row {}", r + 1),
            Self::Select(c) => format!("Select track {}", c + 1),
            Self::Signal(id, c) => format!("Signal {id} · {c:?}"),
            Self::Mix(p, c) => format!("{} · {c:?}", p.as_deref().unwrap_or("Master")),
            Self::Run => "Play / Pause".into(),
            Self::Tap => "Tap tempo".into(),
            Self::Cancel => "Cancel cue".into(),
            Self::Tempo => "Tempo".into(),
            Self::NextBank => "Next 8 rows".into(),
            Self::PreviousBank => "Previous 8 rows".into(),
        }
    }
    pub fn trigger(&self) -> bool {
        match self {
            Self::Tempo => false,
            Self::Signal(_, c) => matches!(c, SignalControl::Mute | SignalControl::Solo),
            Self::Mix(_, c) => matches!(
                c,
                Control::Mute | Control::Solo | Control::Bypass | Control::Effect(_)
            ),
            _ => true,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Assignment {
    pub target: Target,
    pub input: Binding,
    pub min: f32,
    pub max: f32,
}
pub fn valid(mappings: &[Assignment]) -> bool {
    let mut seen = std::collections::HashSet::new();
    mappings.len() <= 2048
        && mappings.iter().all(|m| {
            m.input.valid()
                && seen.insert(&m.target)
                && (0.0..=1.).contains(&m.min)
                && (0.0..=1.).contains(&m.max)
                && match &m.target {
                    Target::Pad(c, r) => *c < COLS && *r < ROWS,
                    Target::Select(c) => *c < COLS,
                    Target::Row(r) => *r < ROWS,
                    Target::Mix(Some(p), _) => !p.is_empty() && p.len() <= 256,
                    _ => true,
                }
        })
}
#[derive(Clone, Debug, PartialEq)]
pub enum Learn {
    Grid { stride: u8, bottom: bool },
    Remote(Target),
    Parameter(ParameterContext, ParameterSpec),
    Macro(ParameterContext, usize),
    ProjectMacro(usize),
}
impl Learn {
    pub fn label(&self) -> String {
        match self {
            Self::Grid { bottom, .. } => {
                if *bottom {
                    "Press bottom-left pad".into()
                } else {
                    "Press top-left pad".into()
                }
            }
            Self::Remote(t) => t.label(),
            Self::Parameter(_, p) => p.label.clone(),
            Self::ProjectMacro(i) => format!("Project macro {}", i + 1),
            Self::Macro(_, i) => format!("Macro {}", i + 1),
        }
    }
}
#[derive(Clone, Default)]
pub struct Mode {
    pub selected: Option<Learn>,
    pub bindings: Vec<(Learn, Binding)>,
}
const MODE: &str = "midi-map-mode";
const CLICK: &str = "midi-map-choice";
pub fn publish(ctx: &egui::Context, mode: Option<Mode>) {
    ctx.data_mut(|d| {
        let id = egui::Id::new(MODE);
        if let Some(m) = mode {
            d.insert_temp(id, Arc::new(m));
        } else {
            d.remove::<Arc<Mode>>(id);
        }
    });
}
pub fn active(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp::<Arc<Mode>>(egui::Id::new(MODE)).is_some())
}
pub fn take(ctx: &egui::Context) -> Option<Learn> {
    ctx.data_mut(|d| {
        let id = egui::Id::new(CLICK);
        let v = d.get_temp::<Learn>(id);
        d.remove::<Learn>(id);
        v
    })
}
pub fn badge(input: &Binding) -> String {
    let kind = match input.message {
        Message::ControlChange => "CC",
        Message::NoteVelocity | Message::NoteGate => "N",
        Message::PitchBend => "PB",
        Message::ChannelPressure => "AT",
        Message::PolyPressure => "PA",
    };
    format!(
        "{}·{kind}{}",
        input.channel.unwrap_or(1),
        input.number.map_or(String::new(), |n| n.to_string())
    )
}
pub fn paint(ui: &Ui, rect: Rect, choice: Learn) {
    let Some(mode) = ui.data(|d| d.get_temp::<Arc<Mode>>(egui::Id::new(MODE))) else {
        return;
    };
    if !ui.is_rect_visible(rect) || !ui.is_enabled() {
        return;
    }
    let hit = ui.rect_contains_pointer(rect);
    let armed = mode.selected.as_ref() == Some(&choice);
    let input = mode
        .bindings
        .iter()
        .find(|(t, _)| t == &choice)
        .map(|(_, b)| b);
    let color = Color32::from_rgb(122, 157, 255);
    let p = ui.painter();
    p.rect_filled(
        rect,
        2.,
        color.gamma_multiply(if armed || hit { 0.52 } else { 0.29 }),
    );
    p.rect_stroke(
        rect.shrink(0.5),
        2.,
        egui::Stroke::new(
            if armed { 2. } else { 1. },
            if armed { Color32::WHITE } else { color },
        ),
        egui::StrokeKind::Inside,
    );
    if let Some(b) = input {
        let text = badge(b);
        let font = egui::FontId::monospace(10.);
        let w = (text.len() as f32 * 6.2 + 4.).min(rect.width());
        let r = Rect::from_min_size(
            egui::pos2(rect.right() - w, rect.top()),
            egui::vec2(w, rect.height().min(15.)),
        );
        p.rect_filled(r, 1., Color32::from_rgb(37, 55, 119));
        p.with_clip_rect(r.intersect(ui.clip_rect())).text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            text,
            font,
            Color32::WHITE,
        );
    }
    if hit {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        if ui.input(|i| i.pointer.primary_clicked()) {
            choose(ui.ctx(), choice);
        }
    }
}
pub fn target(ui: &Ui, rect: Rect, t: Target) {
    paint(ui, rect, Learn::Remote(t));
}

/// Linear note grids and decimal Launchpad-style layouts. Select the corner
/// that sends the lowest note. Validate the entire block before replacing it.
pub fn grid_assignments(base: Binding, stride: u8, bottom: bool) -> Option<Vec<Assignment>> {
    if base.message != Message::NoteVelocity || !matches!(stride, 8 | 10) {
        return None;
    }
    let first = base.number?;
    if first > 127 - 7 * stride - 7 {
        return None;
    }
    let mut block = Vec::with_capacity(64);
    for r in 0..8 {
        for c in 0..8 {
            let note = first + stride * if bottom { 7 - r } else { r } + c;
            block.push(Assignment {
                target: Target::Pad(c.into(), r.into()),
                input: Binding {
                    number: Some(note),
                    ..base.clone()
                },
                min: 0.,
                max: 1.,
            });
        }
    }
    Some(block)
}
pub fn choose(ctx: &egui::Context, choice: Learn) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(CLICK), choice));
}

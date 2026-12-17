//! Per-pane output settings travel with the pane through scene edits and project saves.
use crate::modules::ModulePane;
use serde::{Deserialize, Serialize};

pub const MAX_LAYERS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blend {
    Normal,
    Add,
    #[default]
    Screen,
    Multiply,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<LevelCc>,
    #[serde(skip_serializing_if = "Effects::is_default")]
    pub fx: Effects,
    pub order: usize,
    pub visible: bool,
    pub opacity: f32,
    pub blend: Blend,
    pub scale: f32,
    pub x: f32,
    pub y: f32,
}
impl Default for Layer {
    fn default() -> Self {
        Self {
            cc: None,
            fx: Default::default(),
            order: 0,
            visible: true,
            opacity: 1.,
            blend: Blend::Screen,
            scale: 1.,
            x: 0.,
            y: 0.,
        }
    }
}
impl Layer {
    pub fn bounded(mut self) -> Self {
        self.cc = self.cc.filter(|cc| cc.valid());
        self.fx = self.fx.bounded();
        self.order = self.order.min(MAX_LAYERS - 1);
        self.opacity = self.opacity.clamp(0., 1.);
        self.scale = self.scale.clamp(0.1, 3.);
        self.x = self.x.clamp(-1., 1.);
        self.y = self.y.clamp(-1., 1.);
        self
    }
}

pub fn stack(panes: &[ModulePane], ids: &[usize]) -> Vec<usize> {
    let mut layers: Vec<_> = ids
        .iter()
        .copied()
        .filter(|&i| panes[i].layer.is_some())
        .collect();
    layers.sort_by_key(|&i| panes[i].layer.unwrap().order);
    layers.truncate(MAX_LAYERS);
    layers
}

pub fn source(panes: &[ModulePane], ids: &[usize], selected: usize) -> Option<usize> {
    ids.iter()
        .copied()
        .find(|&i| panes[i].featured)
        .or_else(|| ids.contains(&selected).then_some(selected))
        .or_else(|| ids.first().copied())
}

pub fn feature(panes: &mut [ModulePane], index: usize) {
    for (i, pane) in panes.iter_mut().enumerate() {
        pane.featured = i == index;
    }
}

/// The same grading controls run on a transparent source or the final frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub bypass: bool,
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub bloom: f32,
    pub grain: f32,
    pub vignette: f32,
}
impl Default for Effects {
    fn default() -> Self {
        Self {
            bypass: false,
            exposure: 0.,
            contrast: 1.,
            saturation: 1.,
            bloom: 0.,
            grain: 0.,
            vignette: 0.,
        }
    }
}
impl Effects {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn bounded(self) -> Self {
        Self {
            bypass: self.bypass,
            exposure: self.exposure.clamp(-2., 2.),
            contrast: self.contrast.clamp(0., 2.),
            saturation: self.saturation.clamp(0., 2.),
            bloom: self.bloom.clamp(0., 1.),
            grain: self.grain.clamp(0., 1.),
            vignette: self.vignette.clamp(0., 1.),
        }
    }
    pub fn active(self) -> Self {
        if self.bypass {
            Self::default()
        } else {
            self.bounded()
        }
    }
    pub fn morph(self, other: Self, t: f32) -> Self {
        if t <= 0. {
            return self;
        }
        if t >= 1. {
            return other;
        }
        let a = self.active();
        let b = other.active();
        Self {
            bypass: false,
            exposure: egui::lerp(a.exposure..=b.exposure, t),
            contrast: egui::lerp(a.contrast..=b.contrast, t),
            saturation: egui::lerp(a.saturation..=b.saturation, t),
            bloom: egui::lerp(a.bloom..=b.bloom, t),
            grain: egui::lerp(a.grain..=b.grain, t),
            vignette: egui::lerp(a.vignette..=b.vignette, t),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Master {
    pub level: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<LevelCc>,
    #[serde(skip_serializing_if = "Effects::is_default")]
    pub fx: Effects,
}
impl Default for Master {
    fn default() -> Self {
        Self {
            cc: None,
            level: 1.,
            fx: Default::default(),
        }
    }
}
impl Master {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn valid(self) -> bool {
        self.cc.is_none_or(LevelCc::valid)
            && (0.0..=1.).contains(&self.level)
            && self.fx == self.fx.bounded()
    }
    pub fn enabled(self) -> bool {
        self.level != 1. || self.fx.active() != Effects::default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelCc {
    pub port: i32,
    pub channel: u8,
    pub number: u8,
}
impl LevelCc {
    fn valid(self) -> bool {
        (1..=16).contains(&self.channel) && self.number < 128
    }
    pub fn value(self, snapshot: &crate::midi::Snapshot, after: u64) -> Option<f32> {
        let binding = crate::midi::Binding {
            port: Some(self.port),
            channel: Some(self.channel),
            message: crate::midi::Message::ControlChange,
            number: Some(self.number),
        };
        (snapshot.available(&binding) && snapshot.changed_since(&binding, after))
            .then(|| snapshot.value(&binding))
    }
}

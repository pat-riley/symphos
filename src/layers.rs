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
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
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

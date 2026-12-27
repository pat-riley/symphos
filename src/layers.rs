//! Per-pane output settings travel with the pane through scene edits and project saves.
use crate::modules::ModulePane;
use serde::{Deserialize, Serialize};

pub const MAX_LAYERS: usize = crate::workspace::MAX_PANES;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blend {
    Normal,
    Add,
    #[default]
    Screen,
    Multiply,
    Darken,
    ColorBurn,
    LinearBurn,
    Lighten,
    ColorDodge,
    Overlay,
    SoftLight,
    HardLight,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Difference,
    Exclusion,
    Subtract,
    Divide,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

impl Blend {
    pub const GROUPS: &[&[Self]] = &[
        &[Self::Normal],
        &[
            Self::Darken,
            Self::Multiply,
            Self::ColorBurn,
            Self::LinearBurn,
        ],
        &[Self::Lighten, Self::Screen, Self::ColorDodge, Self::Add],
        &[
            Self::Overlay,
            Self::SoftLight,
            Self::HardLight,
            Self::VividLight,
            Self::LinearLight,
            Self::PinLight,
            Self::HardMix,
        ],
        &[
            Self::Difference,
            Self::Exclusion,
            Self::Subtract,
            Self::Divide,
        ],
        &[Self::Hue, Self::Saturation, Self::Color, Self::Luminosity],
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::ColorBurn => "Color burn",
            Self::LinearBurn => "Linear burn",
            Self::ColorDodge => "Color dodge",
            Self::SoftLight => "Soft light",
            Self::HardLight => "Hard light",
            Self::VividLight => "Vivid light",
            Self::LinearLight => "Linear light",
            Self::PinLight => "Pin light",
            Self::HardMix => "Hard mix",
            Self::Normal => "Normal",
            Self::Add => "Add",
            Self::Screen => "Screen",
            Self::Multiply => "Multiply",
            Self::Darken => "Darken",
            Self::Lighten => "Lighten",
            Self::Overlay => "Overlay",
            Self::Difference => "Difference",
            Self::Exclusion => "Exclusion",
            Self::Subtract => "Subtract",
            Self::Divide => "Divide",
            Self::Hue => "Hue",
            Self::Saturation => "Saturation",
            Self::Color => "Color",
            Self::Luminosity => "Luminosity",
        }
    }
    pub fn advanced(self) -> bool {
        !matches!(
            self,
            Self::Normal | Self::Add | Self::Screen | Self::Multiply
        )
    }
    pub(crate) fn shader_index(self) -> u32 {
        match self {
            Self::Normal => 0,
            Self::Add => 1,
            Self::Screen => 2,
            Self::Multiply => 3,
            Self::Darken => 4,
            Self::ColorBurn => 5,
            Self::LinearBurn => 6,
            Self::Lighten => 7,
            Self::ColorDodge => 8,
            Self::Overlay => 9,
            Self::SoftLight => 10,
            Self::HardLight => 11,
            Self::VividLight => 12,
            Self::LinearLight => 13,
            Self::PinLight => 14,
            Self::HardMix => 15,
            Self::Difference => 16,
            Self::Exclusion => 17,
            Self::Subtract => 18,
            Self::Divide => 19,
            Self::Hue => 20,
            Self::Saturation => 21,
            Self::Color => 22,
            Self::Luminosity => 23,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<LevelCc>,
    #[serde(skip_serializing_if = "Effects::is_default")]
    pub fx: Effects,
    pub order: usize,
    pub visible: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub solo: bool,
    pub opacity: f32,
    pub blend: Blend,
    pub scale: f32,
    pub x: f32,
    pub y: f32,
}
impl Default for Layer {
    fn default() -> Self {
        Self {
            color: None,
            cc: None,
            fx: Default::default(),
            order: 0,
            visible: true,
            solo: false,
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

#[cfg(test)]
pub fn feature(panes: &mut [ModulePane], index: usize) {
    for (i, pane) in panes.iter_mut().enumerate() {
        pane.featured = i == index;
    }
}

/// Effects execute in a fixed order. Grouping effects by their sampling and
/// finishing stages allows the compositor to process them together on the GPU.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum EffectKind {
    Kaleidoscope,
    Blur,
    Chromatic,
    ColorGrade,
    Bloom,
    HueShift,
    Posterize,
    Grain,
    Vignette,
}
impl EffectKind {
    pub const ALL: [Self; 9] = [
        Self::Kaleidoscope,
        Self::Blur,
        Self::Chromatic,
        Self::ColorGrade,
        Self::Bloom,
        Self::HueShift,
        Self::Posterize,
        Self::Grain,
        Self::Vignette,
    ];
    // Explicit, stable bits. Enum declaration order can change independently
    // of persistence, and UI order follows the actual GPU processing order.
    const fn bit(self) -> u16 {
        match self {
            Self::ColorGrade => 1 << 0,
            Self::Bloom => 1 << 1,
            Self::Grain => 1 << 2,
            Self::Vignette => 1 << 3,
            Self::Blur => 1 << 4,
            Self::Chromatic => 1 << 5,
            Self::HueShift => 1 << 6,
            Self::Posterize => 1 << 7,
            Self::Kaleidoscope => 1 << 8,
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Kaleidoscope => "Kaleidoscope",
            Self::Blur => "Soft focus",
            Self::Chromatic => "Chromatic aberration",
            Self::ColorGrade => "Color grade",
            Self::Bloom => "Bloom",
            Self::HueShift => "Hue shift",
            Self::Posterize => "Posterize",
            Self::Grain => "Grain",
            Self::Vignette => "Vignette",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Kaleidoscope => "Reflect the image around its center into radial sectors.",
            Self::Blur => "Diffuse fine details while retaining a sharp base at lower amounts.",
            Self::Chromatic => "Separate color channels toward the edges of the frame.",
            Self::ColorGrade => "Adjust exposure, contrast and color saturation.",
            Self::Bloom => "Spread the bright parts of the image into a soft halo.",
            Self::HueShift => "Rotate the color palette while retaining its luminance.",
            Self::Posterize => "Reduce smooth tones to graphic color steps.",
            Self::Grain => "Add fine animated film texture.",
            Self::Vignette => "Darken the frame toward its edges.",
        }
    }
}

/// The same effect rack runs on a transparent source or the evolving Master.
/// Legacy grading fields are retained; missing rack metadata is inferred from
/// their values so existing projects and A/B captures load without migration.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub bypass: bool,
    #[serde(skip_serializing_if = "zero_bits")]
    installed: u16,
    #[serde(skip_serializing_if = "zero_bits")]
    disabled: u16,
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub bloom: f32,
    #[serde(skip_serializing_if = "default_bloom_radius")]
    pub bloom_radius: f32,
    #[serde(skip_serializing_if = "default_bloom_threshold")]
    pub bloom_threshold: f32,
    pub grain: f32,
    pub vignette: f32,
    #[serde(skip_serializing_if = "zero_amount")]
    pub blur: f32,
    #[serde(skip_serializing_if = "default_blur_radius")]
    pub blur_radius: f32,
    #[serde(skip_serializing_if = "zero_amount")]
    pub chromatic: f32,
    #[serde(skip_serializing_if = "zero_amount")]
    pub hue_mix: f32,
    #[serde(skip_serializing_if = "default_hue_degrees")]
    pub hue_degrees: f32,
    #[serde(skip_serializing_if = "zero_amount")]
    pub posterize: f32,
    #[serde(skip_serializing_if = "default_posterize_levels")]
    pub posterize_levels: f32,
    #[serde(skip_serializing_if = "zero_amount")]
    pub kaleidoscope: f32,
    #[serde(skip_serializing_if = "default_kaleidoscope_segments")]
    pub kaleidoscope_segments: f32,
    #[serde(skip_serializing_if = "zero_amount")]
    pub kaleidoscope_rotation: f32,
}
fn zero_bits(bits: &u16) -> bool {
    *bits == 0
}
// Keep the exact legacy grading document when the new controls have their
// defaults. Existing linked scene fingerprints are stable after reopening.
fn zero_amount(value: &f32) -> bool {
    *value == 0.
}
fn default_bloom_radius(value: &f32) -> bool {
    *value == 0.45
}
fn default_bloom_threshold(value: &f32) -> bool {
    *value == 0.38
}
fn default_blur_radius(value: &f32) -> bool {
    *value == 0.35
}
fn default_hue_degrees(value: &f32) -> bool {
    *value == 60.
}
fn default_posterize_levels(value: &f32) -> bool {
    *value == 8.
}
fn default_kaleidoscope_segments(value: &f32) -> bool {
    *value == 6.
}
impl Default for Effects {
    fn default() -> Self {
        Self {
            bypass: false,
            installed: 0,
            disabled: 0,
            exposure: 0.,
            contrast: 1.,
            saturation: 1.,
            bloom: 0.,
            bloom_radius: 0.45,
            bloom_threshold: 0.38,
            grain: 0.,
            vignette: 0.,
            blur: 0.,
            blur_radius: 0.35,
            chromatic: 0.,
            hue_mix: 0.,
            hue_degrees: 60.,
            posterize: 0.,
            posterize_levels: 8.,
            kaleidoscope: 0.,
            kaleidoscope_segments: 6.,
            kaleidoscope_rotation: 0.,
        }
    }
}
impl Effects {
    const ALL_BITS: u16 = (1 << EffectKind::ALL.len()) - 1;
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    fn has_processing(self, effect: EffectKind) -> bool {
        match effect {
            EffectKind::ColorGrade => {
                self.exposure != 0. || self.contrast != 1. || self.saturation != 1.
            }
            EffectKind::Bloom => self.bloom > 0.,
            EffectKind::Grain => self.grain > 0.,
            EffectKind::Vignette => self.vignette > 0.,
            EffectKind::Blur => self.blur > 0. && self.blur_radius > 0.,
            EffectKind::Chromatic => self.chromatic > 0.,
            EffectKind::HueShift => self.hue_mix > 0. && self.hue_degrees != 0.,
            EffectKind::Posterize => self.posterize > 0.,
            EffectKind::Kaleidoscope => self.kaleidoscope > 0.,
        }
    }
    /// Existing values imply membership when older saved scenes have no rack
    /// metadata. Explicit membership keeps neutral and bypassed cards editable.
    pub fn contains(self, effect: EffectKind) -> bool {
        self.installed & effect.bit() != 0 || self.has_processing(effect)
    }
    pub fn retain(&mut self, effect: EffectKind) {
        self.installed |= effect.bit();
    }
    pub fn enabled(self, effect: EffectKind) -> bool {
        self.disabled & effect.bit() == 0
    }
    pub fn set_enabled(&mut self, effect: EffectKind, enabled: bool) {
        if self.contains(effect) {
            self.installed |= effect.bit();
            self.disabled &= !effect.bit();
            if !enabled {
                self.disabled |= effect.bit();
            }
        }
    }
    pub fn add(&mut self, effect: EffectKind) {
        if self.contains(effect) {
            self.set_enabled(effect, true);
            return;
        }
        self.installed |= effect.bit();
        match effect {
            EffectKind::ColorGrade => {}
            EffectKind::Bloom => self.bloom = 0.28,
            EffectKind::Grain => self.grain = 0.18,
            EffectKind::Vignette => self.vignette = 0.35,
            EffectKind::Blur => self.blur = 0.45,
            EffectKind::Chromatic => self.chromatic = 0.28,
            EffectKind::HueShift => self.hue_mix = 1.,
            EffectKind::Posterize => self.posterize = 0.75,
            EffectKind::Kaleidoscope => self.kaleidoscope = 1.,
        }
    }
    fn reset_values(&mut self, effect: EffectKind) {
        let default = Self::default();
        match effect {
            EffectKind::ColorGrade => {
                self.exposure = default.exposure;
                self.contrast = default.contrast;
                self.saturation = default.saturation;
            }
            EffectKind::Bloom => {
                self.bloom = default.bloom;
                self.bloom_radius = default.bloom_radius;
                self.bloom_threshold = default.bloom_threshold;
            }
            EffectKind::Grain => self.grain = default.grain,
            EffectKind::Vignette => self.vignette = default.vignette,
            EffectKind::Blur => {
                self.blur = default.blur;
                self.blur_radius = default.blur_radius;
            }
            EffectKind::Chromatic => self.chromatic = default.chromatic,
            EffectKind::HueShift => {
                self.hue_mix = default.hue_mix;
                self.hue_degrees = default.hue_degrees;
            }
            EffectKind::Posterize => {
                self.posterize = default.posterize;
                self.posterize_levels = default.posterize_levels;
            }
            EffectKind::Kaleidoscope => {
                self.kaleidoscope = default.kaleidoscope;
                self.kaleidoscope_segments = default.kaleidoscope_segments;
                self.kaleidoscope_rotation = default.kaleidoscope_rotation;
            }
        }
    }
    pub fn remove(&mut self, effect: EffectKind) {
        self.reset_values(effect);
        self.installed &= !effect.bit();
        self.disabled &= !effect.bit();
    }
    pub fn bounded(self) -> Self {
        Self {
            bypass: self.bypass,
            installed: self.installed & Self::ALL_BITS,
            disabled: self.disabled & self.installed & Self::ALL_BITS,
            exposure: self.exposure.clamp(-2., 2.),
            contrast: self.contrast.clamp(0., 2.),
            saturation: self.saturation.clamp(0., 2.),
            bloom: self.bloom.clamp(0., 1.),
            bloom_radius: self.bloom_radius.clamp(0., 1.),
            bloom_threshold: self.bloom_threshold.clamp(0., 0.95),
            grain: self.grain.clamp(0., 1.),
            vignette: self.vignette.clamp(0., 1.),
            blur: self.blur.clamp(0., 1.),
            blur_radius: self.blur_radius.clamp(0., 1.),
            chromatic: self.chromatic.clamp(0., 1.),
            hue_mix: self.hue_mix.clamp(0., 1.),
            hue_degrees: self.hue_degrees.clamp(-180., 180.),
            posterize: self.posterize.clamp(0., 1.),
            posterize_levels: self.posterize_levels.clamp(2., 32.),
            kaleidoscope: self.kaleidoscope.clamp(0., 1.),
            kaleidoscope_segments: self.kaleidoscope_segments.clamp(2., 16.),
            kaleidoscope_rotation: self.kaleidoscope_rotation.clamp(-180., 180.),
        }
    }
    /// The GPU receives only active controls, so a neutral or bypassed rack
    /// uses the same single-pass rendering path as an empty rack.
    pub fn active(self) -> Self {
        if self.bypass {
            return Self::default();
        }
        let mut active = self.bounded();
        for effect in EffectKind::ALL {
            if !active.enabled(effect) || !active.has_processing(effect) {
                active.reset_values(effect);
            }
        }
        active.installed = 0;
        active.disabled = 0;
        active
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
        let mix = |x, y| egui::lerp(x..=y, t);
        let mut installed = 0;
        for effect in EffectKind::ALL {
            if self.contains(effect) || other.contains(effect) {
                installed |= effect.bit();
            }
        }
        // Interpolate strengths with bypass treated as zero. Secondary values
        // stay at the present endpoint when the other endpoint lacks an effect.
        let parameter = |effect, x, y| match (a.has_processing(effect), b.has_processing(effect)) {
            (true, false) => x,
            (false, true) => y,
            _ => mix(x, y),
        };
        Self {
            bypass: false,
            installed,
            disabled: 0,
            exposure: mix(a.exposure, b.exposure),
            contrast: mix(a.contrast, b.contrast),
            saturation: mix(a.saturation, b.saturation),
            bloom: mix(a.bloom, b.bloom),
            bloom_radius: parameter(EffectKind::Bloom, a.bloom_radius, b.bloom_radius),
            bloom_threshold: parameter(EffectKind::Bloom, a.bloom_threshold, b.bloom_threshold),
            grain: mix(a.grain, b.grain),
            vignette: mix(a.vignette, b.vignette),
            blur: mix(a.blur, b.blur),
            blur_radius: parameter(EffectKind::Blur, a.blur_radius, b.blur_radius),
            chromatic: mix(a.chromatic, b.chromatic),
            hue_mix: mix(a.hue_mix, b.hue_mix),
            hue_degrees: parameter(EffectKind::HueShift, a.hue_degrees, b.hue_degrees),
            posterize: mix(a.posterize, b.posterize),
            posterize_levels: parameter(
                EffectKind::Posterize,
                a.posterize_levels,
                b.posterize_levels,
            ),
            kaleidoscope: mix(a.kaleidoscope, b.kaleidoscope),
            kaleidoscope_segments: parameter(
                EffectKind::Kaleidoscope,
                a.kaleidoscope_segments,
                b.kaleidoscope_segments,
            ),
            kaleidoscope_rotation: parameter(
                EffectKind::Kaleidoscope,
                a.kaleidoscope_rotation,
                b.kaleidoscope_rotation,
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Master {
    pub level: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<LevelCc>,
    #[serde(skip_serializing_if = "Effects::is_default")]
    pub fx: Effects,
}
impl Default for Master {
    fn default() -> Self {
        Self {
            color: None,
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

#[cfg(test)]
mod effect_tests {
    use super::*;

    #[test]
    fn effect_rack_restores_legacy_and_modern_values_through_bypass_and_morph() {
        let mut old: Effects =
            serde_json::from_str(r#"{"exposure":0.5,"bloom":0.6,"saturation":0.2}"#).unwrap();
        assert!(old.contains(EffectKind::Bloom));
        assert!(old.contains(EffectKind::ColorGrade));
        assert!(!old.contains(EffectKind::Blur));
        assert_eq!(old.active().bloom, 0.6);
        assert_eq!(
            serde_json::to_value(old).unwrap(),
            serde_json::json!({
                "bypass": false, "exposure": 0.5, "contrast": 1.0, "saturation": 0.2_f32,
                "bloom": 0.6_f32, "grain": 0.0,"vignette": 0.0,
            })
        );
        old.set_enabled(EffectKind::Bloom, false);
        assert_eq!(old.active().bloom, 0.);
        assert_eq!(old.bloom, 0.6);
        let reopened: Effects = serde_json::from_value(serde_json::to_value(old).unwrap()).unwrap();
        assert_eq!(reopened, old);
        old.set_enabled(EffectKind::Bloom, true);
        for kind in EffectKind::ALL {
            old.add(kind);
            assert!(old.contains(kind));
        }
        old.posterize_levels = 4.;
        old.hue_degrees = 120.;
        let halfway = Effects::default().morph(old, 0.5);
        assert_eq!(halfway.bloom, 0.3);
        assert_eq!(halfway.posterize_levels, 4.);
        assert_eq!(halfway.hue_degrees, 120.);
        assert_eq!(halfway.blur, old.blur * 0.5);
        assert_eq!(old, Effects::default().morph(old, 1.));
        assert_eq!(old, old.morph(Effects::default(), 0.));
        assert_eq!(old, old.bounded());
        old.bypass = true;
        assert_eq!(old.active(), Effects::default());
        old.bypass = false;
        for kind in EffectKind::ALL {
            old.remove(kind);
        }
        assert_eq!(old, Effects::default());
    }
}

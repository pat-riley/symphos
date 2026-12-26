//! Per-clip launch choices. Absent settings keep older projects instantaneous.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grid {
    #[default]
    Immediate,
    HalfBeat,
    Beat,
    HalfBar,
    Bar,
    TwoBars,
    FourBars,
}
impl Grid {
    pub const ALL: [Self; 7] = [
        Self::Immediate,
        Self::HalfBeat,
        Self::Beat,
        Self::HalfBar,
        Self::Bar,
        Self::TwoBars,
        Self::FourBars,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Immediate => "Immediate",
            Self::HalfBeat => "½ beat",
            Self::Beat => "1 beat",
            Self::HalfBar => "½ bar",
            Self::Bar => "1 bar",
            Self::TwoBars => "2 bars",
            Self::FourBars => "4 bars",
        }
    }
    pub fn ticks(self, meter: u8) -> u64 {
        let bar = u64::from(meter) * 24;
        match self {
            Self::Immediate => 0,
            Self::HalfBeat => 12,
            Self::Beat => 24,
            Self::HalfBar => bar / 2,
            Self::Bar => bar,
            Self::TwoBars => bar * 2,
            Self::FourBars => bar * 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scope {
    #[default]
    Both,
    Camera,
    Parameters,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Curve {
    #[default]
    Smooth,
    Linear,
    EaseIn,
    EaseOut,
}
impl Curve {
    pub fn sample(self, t: f32) -> f32 {
        match self {
            Self::Smooth => t * t * (3. - 2. * t),
            Self::Linear => t,
            Self::EaseIn => t * t,
            Self::EaseOut => t * (2. - t),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Animation {
    pub scope: Scope,
    pub curve: Curve,
    pub duration: f32,
    pub beats: bool,
}
impl Default for Animation {
    fn default() -> Self {
        Self {
            scope: Scope::Both,
            curve: Curve::Smooth,
            duration: 1.,
            beats: false,
        }
    }
}
impl Animation {
    pub fn seconds(self, bpm: f32) -> f32 {
        if self.beats {
            self.duration * 60. / bpm.clamp(20., 400.)
        } else {
            self.duration
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Launch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follow: Option<Follow>,
    pub grid: Option<Grid>,
    pub animation: Option<Animation>,
}
impl Launch {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn valid(&self) -> bool {
        self.follow.is_none_or(Follow::valid)
            && self
                .animation
                .is_none_or(|a| (0.05..=32.).contains(&a.duration))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    Hold,
    Stop,
    Repeat,
    Next,
    Previous,
    First,
    Last,
    Random,
    Other,
    Jump,
}
impl Step {
    pub const OPTIONS: [(Self, &'static str); 10] = [
        (Self::Hold, "Hold"),
        (Self::Stop, "Stop"),
        (Self::Repeat, "Repeat"),
        (Self::Next, "Next"),
        (Self::Previous, "Previous"),
        (Self::First, "First"),
        (Self::Last, "Last"),
        (Self::Random, "Random"),
        (Self::Other, "Other"),
        (Self::Jump, "Jump"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Follow {
    pub bars: u16,
    pub beats: u8,
    pub a: Step,
    pub b: Step,
    pub chance: u8,
    pub jump: u8,
}
impl Default for Follow {
    fn default() -> Self {
        Self {
            bars: 4,
            beats: 0,
            a: Step::Next,
            b: Step::Hold,
            chance: 100,
            jump: 1,
        }
    }
}
impl Follow {
    pub fn valid(self) -> bool {
        self.bars <= 1024
            && self.beats <= 6
            && (self.beats > 0 || self.bars > 0)
            && self.chance <= 100
            && (1..=super::launcher::ROWS as u8).contains(&self.jump)
    }
    pub fn ticks(self, meter: u8) -> u64 {
        24 * (u64::from(self.bars) * u64::from(meter) + u64::from(self.beats))
    }
}

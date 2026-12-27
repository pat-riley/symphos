//! Guided editing is a view of existing chains, never a second processing model.
use super::{
    Definition, Input,
    inserts::{Detection, Detector, Effect},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Audio,
    Loudness,
    Bass,
    SubBass,
    Mid,
    High,
    Band,
    Attacks,
    Hits,
    Change,
    Balance,
    Beat,
    BeatPhase,
}
impl Kind {
    pub const ALL: [Self; 13] = [
        Self::Loudness,
        Self::Bass,
        Self::SubBass,
        Self::Mid,
        Self::High,
        Self::Band,
        Self::Attacks,
        Self::Hits,
        Self::Change,
        Self::Balance,
        Self::Beat,
        Self::BeatPhase,
        Self::Audio,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Audio => "Audio only",
            Self::Loudness => "Loudness",
            Self::Bass => "Bass Energy",
            Self::SubBass => "Sub-bass Energy",
            Self::Mid => "Mid Energy",
            Self::High => "Treble Energy",
            Self::Attacks => "Percussive Attacks",
            Self::Band => "Band Energy",
            Self::Hits => "Bass Hits",
            Self::Change => "Spectral Change",
            Self::Balance => "Stereo Balance",
            Self::Beat => "Beat",
            Self::BeatPhase => "Beat Phase",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Audio => {
                "Waveform and spectrum for visualizers. Choose a detection type to also drive a macro or visual parameter."
            }
            Self::Loudness => {
                "Follows the overall strength of the music. Useful for brightness, size and gentle movement. This is an RMS-based visual control, not a LUFS measurement."
            }
            Self::Bass => {
                "Follows sustained low-frequency energy. A held bass note stays active instead of producing repeated hits."
            }
            Self::SubBass => {
                "Low rumble and deep bass (20–70 Hz). Useful for expanding whole objects on low-frequency music."
            }
            Self::Mid => {
                "Voices, chords and melodic instruments (180 Hz–4 kHz). Use for broader musical motion."
            }
            Self::High => {
                "Treble and cymbals (4–20 kHz). Use for sparkle, fine detail or fast ripples."
            }
            Self::Attacks => {
                "Short-window energy rises across stereo audio. Great for percussion and accents without requiring strong bass."
            }
            Self::Band => {
                "Follows energy within a frequency range you choose. Useful for giving different parts of the music their own movement."
            }
            Self::Hits => {
                "Produces pulses when bass energy rises suddenly. Useful for kicks and accents; it does not isolate a drum from a mix."
            }
            Self::Change => {
                "Follows new spectral activity. Attacks and changing textures respond strongly; steady sounds settle down."
            }
            Self::Balance => {
                "Follows the stereo balance: left is negative, center is zero, and right is positive."
            }
            Self::BeatPhase => {
                "A rising 0–1 ramp over each confidently detected beat. Use for cyclic motion, wipes, or synchronizing patterns. Manual tempo is available."
            }
            Self::Beat => {
                "Estimates rhythmic hits or beat phase. Use manual tempo when the music has no clear pulse; confidence shows how stable the estimate is."
            }
        }
    }
    pub fn effect(self) -> Option<Effect> {
        let detector = match self {
            Self::Audio => return None,
            Self::Beat | Self::BeatPhase => {
                return Some(Effect::Beat {
                    sensitivity: 1.5,
                    manual: false,
                    bpm: 120.0,
                    output: if self == Self::BeatPhase {
                        super::inserts::BeatOutput::Phase
                    } else {
                        super::inserts::BeatOutput::Pulse
                    },
                    adaptive: true,
                });
            }
            Self::Loudness => Detector::Level,
            Self::Bass => Detector::Bass,
            Self::SubBass => Detector::SubBass,
            Self::Mid => Detector::Mid,
            Self::High => Detector::High,
            Self::Attacks => Detector::Attacks,
            Self::Band => Detector::Band,
            Self::Hits => Detector::Hits,
            Self::Change => Detector::Change,
            Self::Balance => Detector::Balance,
        };
        Some(Effect::Detect(Detection::new(detector)))
    }
    pub fn from_effect(effect: &Effect) -> Option<Self> {
        match effect {
            Effect::Detect(d) => Some(match d.detector {
                Detector::Level => Self::Loudness,
                Detector::Bass => Self::Bass,
                Detector::SubBass => Self::SubBass,
                Detector::Mid => Self::Mid,
                Detector::High => Self::High,
                Detector::Attacks => Self::Attacks,
                Detector::Band => Self::Band,
                Detector::Hits => Self::Hits,
                Detector::Change => Self::Change,
                Detector::Balance => Self::Balance,
                Detector::Beat => Self::Beat,
            }),
            Effect::Beat { output, .. } => Some(if *output == super::inserts::BeatOutput::Phase {
                Self::BeatPhase
            } else {
                Self::Beat
            }),
            _ => None,
        }
    }
}
/// Response shortcuts edit the existing envelope; no extra processor or saved state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feel {
    Snappy,
    Punchy,
    Balanced,
    Fluid,
    Swell,
    Ambient,
}
impl Feel {
    pub const ALL: [Self; 6] = [
        Self::Snappy,
        Self::Punchy,
        Self::Balanced,
        Self::Fluid,
        Self::Swell,
        Self::Ambient,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Snappy => "Snappy",
            Self::Punchy => "Punchy",
            Self::Fluid => "Fluid",
            Self::Ambient => "Ambient",
            Self::Balanced => "Balanced",
            Self::Swell => "Swell",
        }
    }
    fn times(self) -> [f32; 3] {
        match self {
            Self::Snappy => [2.0, 65.0, 90.0],
            Self::Punchy => [2.0, 85.0, 110.0],
            Self::Fluid => [55.0, 250.0, 450.0],
            Self::Ambient => [280.0, 1000.0, 1600.0],
            Self::Balanced => [15.0, 180.0, 250.0],
            Self::Swell => [120.0, 500.0, 900.0],
        }
    }
    pub fn current(d: &Detection) -> Option<Self> {
        Self::ALL.into_iter().find(|feel| {
            let [attack, decay, release] = feel.times();
            d.response.envelope.attack == attack
                && d.response.envelope.release == release
                && (d.response.response == crate::modulation::Response::Follow
                    || d.response.envelope.decay == decay)
        })
    }
    pub fn apply(self, d: &mut Detection) {
        let [attack, decay, release] = self.times();
        d.response.envelope.attack = attack;
        d.response.envelope.release = release;
        if d.response.response != crate::modulation::Response::Follow {
            d.response.envelope.decay = decay;
        }
    }
}
impl Definition {
    pub fn detection_index(&self) -> Option<usize> {
        self.inserts
            .as_ref()?
            .stages
            .iter()
            .position(|s| Kind::from_effect(&s.effect).is_some())
    }
    pub fn signal_kind(&self) -> Kind {
        self.detection_index()
            .and_then(|i| Kind::from_effect(&self.inserts.as_ref()?.stages[i].effect))
            .unwrap_or(Kind::Audio)
    }
    pub fn detector_enabled(&self) -> bool {
        self.detection_index()
            .is_some_and(|i| self.inserts.as_ref().unwrap().stages[i].enabled)
    }

    /// Change only the detector; retain IDs, audio preprocessing and downstream controls.
    /// Audio-only conversion is deliberately handled by Advanced's explicit removal action.
    pub fn set_signal_kind(&mut self, kind: Kind) -> bool {
        if self.input != Input::System {
            return false;
        }
        let previous = self.signal_kind();
        if previous == kind {
            return true;
        }
        let index = self.detection_index();
        let Some(effect) = kind.effect() else {
            return false;
        };
        let Some(chain) = &mut self.inserts else {
            return false;
        };
        if let Some(index) = index {
            chain.stages[index].effect = effect;
        } else if chain.add(self.input, chain.stages.len(), effect).is_none() {
            return false;
        }
        if self.name == previous.label() || self.name == "System audio" {
            self.name = kind.label().into();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signals::{Bank, inserts::Chain};
    #[test]
    fn guided_types_use_valid_existing_processors_and_preserve_serialization() {
        for kind in Kind::ALL {
            let mut bank = Bank::default();
            let id = bank.add_source(Input::System).unwrap();
            let d = bank.channels.iter_mut().find(|d| d.id == id).unwrap();
            assert!(d.set_signal_kind(kind));
            assert_eq!(d.signal_kind(), kind);
            assert_eq!(d.has_control_output(), kind != Kind::Audio);
            bank.sync_audio_channels();
            assert!(bank.valid());
            let bytes = serde_json::to_vec(&bank).unwrap();
            let restored: Bank = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(restored, bank);
        }
    }
    #[test]
    fn changing_type_keeps_custom_chain_identity_name_routing_and_controls() {
        let mut d = Definition::recipe(42, super::super::Method::Intensity);
        d.name = "My kick".into();
        d.inserts = Some(Chain::default());
        let chain = d.inserts.as_mut().unwrap();
        chain.add(Input::System, 0, Effect::HighPass { hz: 50.0 });
        assert!(d.set_signal_kind(Kind::Bass));
        d.inserts
            .as_mut()
            .unwrap()
            .add(Input::System, 2, Effect::Invert);
        let before = d.clone();
        assert!(d.set_signal_kind(Kind::Hits));
        assert_eq!(d.id, before.id);
        assert_eq!(d.name, before.name);
        assert_eq!(d.audio_input, before.audio_input);
        let chain = d.inserts.as_ref().unwrap();
        assert_eq!(chain.stages[0], before.inserts.as_ref().unwrap().stages[0]);
        assert_eq!(
            chain.stages[1].id,
            before.inserts.as_ref().unwrap().stages[1].id
        );
        assert_eq!(chain.stages[2], before.inserts.as_ref().unwrap().stages[2]);
        assert!(chain.valid(Input::System));
        let before = d.clone();
        assert!(!d.set_signal_kind(Kind::Audio));
        assert_eq!(d, before, "never discard dependent processors implicitly");
    }
    #[test]
    fn selecting_current_type_and_inspecting_custom_chains_are_lossless() {
        let mut bank = Bank::default();
        let id = bank.add_source(Input::System).unwrap();
        let d = bank.channels.iter_mut().find(|d| d.id == id).unwrap();
        d.set_signal_kind(Kind::Loudness);
        if let Effect::Detect(config) = &mut d.inserts.as_mut().unwrap().stages[0].effect {
            config.response.envelope.attack = 333.0;
            config.adaptive = false;
        }
        let before = d.clone();
        assert!(d.set_signal_kind(Kind::Loudness));
        assert_eq!(d, &before);
        assert_eq!(d.signal_kind(), Kind::Loudness);
        assert_eq!(d, &before);
    }
}

#[cfg(test)]
mod feel_tests {
    use super::*;
    #[test]
    fn response_shortcuts_preserve_detection_calibration_and_custom_stages() {
        let mut d = Definition::recipe(17, super::super::Method::BassHits);
        d.inserts = Some(super::super::inserts::Chain::default());
        d.set_signal_kind(Kind::Hits);
        let before = d.clone();
        let stage = &mut d.inserts.as_mut().unwrap().stages[0];
        let Effect::Detect(config) = &mut stage.effect else {
            panic!()
        };
        let saved = config.clone();
        Feel::Snappy.apply(config);
        assert_eq!(Feel::current(config), Some(Feel::Snappy));
        let mut expected = saved;
        expected.response.envelope.attack = 2.0;
        expected.response.envelope.decay = 65.0;
        expected.response.envelope.release = 90.0;
        assert_eq!(config, &expected);
        assert_eq!(d.id, before.id);
        assert_eq!(d.normalization, before.normalization);
        assert_eq!(
            d.inserts.as_ref().unwrap().stages[0].id,
            before.inserts.as_ref().unwrap().stages[0].id
        );
    }
    #[test]
    fn snappy_follows_attacks_and_releases_faster_across_update_rates() {
        for rate in [60, 120, 240] {
            let mut fast = Detection::new(Detector::Level);
            let mut slow = fast.clone();
            Feel::Snappy.apply(&mut fast);
            Feel::Swell.apply(&mut slow);
            let (mut a, mut b) = (
                crate::modulation::Voice::default(),
                crate::modulation::Voice::default(),
            );
            let dt = 1.0 / rate as f32;
            for _ in 0..rate / 10 {
                a.advance(1.0, 1.0, &fast.response, false, dt);
                b.advance(1.0, 1.0, &slow.response, false, dt);
            }
            assert!(a.output > b.output + 0.15);
            for _ in 0..rate / 4 {
                a.advance(0.0, 1.0, &fast.response, false, dt);
                b.advance(0.0, 1.0, &slow.response, false, dt);
            }
            assert!(a.output < b.output * 0.5);
        }
    }
}

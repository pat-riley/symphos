//! Platform capture adapters feeding the shared analyzer.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    // The main macOS capture is system playback; scene interface inputs use HardwareInput.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Input,
    SystemOutput,
}

impl SourceKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Input => "Input",
            Self::SystemOutput => "System output",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioSource {
    pub global_id: u32,
    pub node_name: String,
    pub display_name: String,
    pub kind: SourceKind,
}

/// Stable device identity and the zero-based input channels to capture.
/// Equal channel indices select a mono input and duplicate it into stereo.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct HardwareInput {
    pub device: String,
    pub left: u32,
    pub right: u32,
}

impl HardwareInput {
    pub fn valid(&self) -> bool {
        !self.device.is_empty()
            && self.device.len() <= 1024
            && !self.device.contains('\0')
            && self.left < 1024
            && self.right < 1024
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HardwareDevice {
    pub uid: String,
    pub name: String,
    pub channels: u32,
}

pub type HardwareStreams = std::collections::BTreeMap<
    HardwareInput,
    std::sync::Arc<arc_swap::ArcSwap<crate::analysis::AnalysisFrame>>,
>;

#[derive(Clone, Debug)]
pub enum AudioStatus {
    Idle,
    Connecting,
    Paused,
    Streaming,
    Error(String),
}

impl AudioStatus {
    pub fn label(&self) -> &str {
        match self {
            Self::Idle => "Select a source",
            Self::Connecting => "Connecting",
            Self::Paused => "Ready — waiting for audio",
            Self::Streaming => "Live",
            Self::Error(message) => message,
        }
    }
}

#[derive(Clone, Debug)]
pub enum AudioEvent {
    Sources(Vec<AudioSource>),
    Status(AudioStatus),
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::AudioEngine as NativeAudioEngine;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos::AudioEngine as NativeAudioEngine;

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
compile_error!("Symphos currently supports Linux and macOS; Windows capture is planned.");

#[cfg(feature = "development")]
mod demo;

pub enum AudioEngine {
    Native(NativeAudioEngine),
    #[cfg(feature = "development")]
    Demo(demo::DemoEngine),
}
impl AudioEngine {
    pub fn hardware_devices(&self) -> Vec<HardwareDevice> {
        match self {
            #[cfg(target_os = "macos")]
            Self::Native(engine) => engine.hardware_devices(),
            #[cfg(target_os = "linux")]
            Self::Native(_) => Vec::new(),
            #[cfg(feature = "development")]
            Self::Demo(_) => Vec::new(),
        }
    }

    pub fn hardware_streams(&self) -> std::sync::Arc<HardwareStreams> {
        match self {
            #[cfg(target_os = "macos")]
            Self::Native(engine) => engine.hardware_streams(),
            #[cfg(target_os = "linux")]
            Self::Native(_) => Default::default(),
            #[cfg(feature = "development")]
            Self::Demo(_) => Default::default(),
        }
    }

    pub fn sync_hardware(&mut self, bank: &crate::signals::Bank) {
        match self {
            #[cfg(target_os = "macos")]
            Self::Native(engine) => engine.sync_hardware(bank),
            #[cfg(target_os = "linux")]
            Self::Native(_) => {
                let _ = bank;
            }
            #[cfg(feature = "development")]
            Self::Demo(_) => {
                let _ = bank;
            }
        }
    }
    pub fn start() -> Self {
        #[cfg(feature = "development")]
        if let Some(options) = crate::development::options() {
            return Self::development_mode(options.demo);
        }
        Self::Native(NativeAudioEngine::start())
    }
    #[cfg(feature = "development")]
    pub fn development_mode(demo: bool) -> Self {
        if demo {
            Self::Demo(self::demo::DemoEngine::start())
        } else {
            Self::Native(NativeAudioEngine::start())
        }
    }
    pub fn analysis(&self) -> &crate::analysis::AnalysisRuntime {
        match self {
            Self::Native(engine) => &engine.analysis,
            #[cfg(feature = "development")]
            Self::Demo(engine) => &engine.analysis,
        }
    }
    pub fn refresh_sources(&self) {
        match self {
            Self::Native(engine) => engine.refresh_sources(),
            #[cfg(feature = "development")]
            Self::Demo(engine) => engine.refresh_sources(),
        }
    }
    pub fn select_source(&self, source: AudioSource) {
        match self {
            Self::Native(engine) => engine.select_source(source),
            #[cfg(feature = "development")]
            Self::Demo(engine) => engine.select_source(),
        }
    }
    pub fn drain_events(&mut self) -> std::vec::IntoIter<AudioEvent> {
        match self {
            Self::Native(engine) => engine.drain_events().collect::<Vec<_>>().into_iter(),
            #[cfg(feature = "development")]
            Self::Demo(engine) => engine.drain_events(),
        }
    }
}

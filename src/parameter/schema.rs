//! Stable parameter addresses and numeric behavior shared by inspectors, macros and MIDI.
use crate::modules::ModuleKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParameterContext {
    pub pane: String,
    pub kind: ModuleKind,
}
pub use symphos_visualizer_sdk::ParameterSpec;

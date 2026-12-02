//! Types of the link core: the keyframe clock and the description of the dock's panel.

use crate::protocol::edid::EdidMode;

/// Decides which frames must be keyframes: the first one, then one every `interval` frames.
/// The encoder only produces a keyframe when asked, so the interval can change while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyframeClock {
    pub(super) interval: u32,
    pub(super) until_key: u32,
}

/// Where the dock's identity data in a [`DisplayInfo`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayInfoSource {
    /// The EDID the dock sent during this run.
    Dock,
    /// The EDID stored by an earlier run.
    Cache,
    /// The configured picture size; the dock sent no EDID or the config asks for none.
    Config,
}

/// What is known about the dock's panel: a name, the native mode and the mode list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayInfo {
    pub source: DisplayInfoSource,
    pub name: String,
    pub native: EdidMode,
    pub modes: Vec<EdidMode>,
}

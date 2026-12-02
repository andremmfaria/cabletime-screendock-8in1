//! Types of the core: the keyframe clock and the display policy decision types.

use thiserror::Error;

pub use crate::ports::display::{ExtendBackend, X11Tier};
pub use crate::ports::frame_source::DEFAULT_MONITOR_NAME;
use crate::protocol::edid::EdidMode;

/// Decides which frames must be keyframes: the first one, then one every `interval` frames.
/// The encoder only produces a keyframe when asked, so the interval can change while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyframeClock {
    pub(super) interval: u32,
    pub(super) until_key: u32,
}

/// What the dock shows: a copy of a screen, or a virtual monitor of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayDecision {
    /// Capture an existing screen. The reason says why no monitor is created.
    Mirror { reason: String },
    /// Create a virtual monitor through the backend.
    Extend(ExtendBackend),
}

/// Whether a mechanism can work in the environment the facts describe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VirtualSupport {
    Supported,
    /// Cannot work, with the reason.
    Unsupported(String),
    /// The facts do not say; trying is the only test.
    Unknown,
}

/// Errors from the display policy.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DisplayPolicyError {
    /// Extend mode was requested, no mechanism applies and the fallback is `fail`.
    #[error("no virtual monitor mechanism is available: {0}")]
    NoVirtualDisplay(String),
    /// The anchor names no output.
    #[error("anchor output {0:?} was not found")]
    UnknownAnchor(String),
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

/// Bit of the portal's `AvailableSourceTypes` that marks a virtual source.
pub(super) const PORTAL_SOURCE_VIRTUAL: u32 = 4;

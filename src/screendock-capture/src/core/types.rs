//! Types of the daemon's core: the display policy decision types.

use thiserror::Error;

pub use crate::ports::display::{ExtendBackend, X11Tier};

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

/// Bit of the portal's `AvailableSourceTypes` that marks a virtual source.
pub(super) const PORTAL_SOURCE_VIRTUAL: u32 = 4;

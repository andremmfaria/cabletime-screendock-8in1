//! `screendockd` - userspace Linux driver for the CABLETIME ScreenDock (CB09W).
//!
//! Exposed as a library (in addition to the `screendockd` binary) so integration tests under
//! `tests/` can exercise individual modules directly. See `docs/project/reference/architecture/architecture.md` for the
//! overall architecture; this crate holds the command line, the hardware validation routines
//! and the config file loading, and composes `screendock-link` (the dock side) with
//! `screendock-capture` (the screen side) into the daemon.

pub mod cli;
#[cfg(feature = "tools")]
pub mod tools;
pub mod utils;

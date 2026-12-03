//! `screendock-link` - the dock side of the ScreenDock driver: the wire protocol, the dock
//! session, the hidraw transport, the encoders, the control socket protocol and the video
//! pipeline that reads frames from a frame source and writes them to the dock.
//!
//! The crate holds nothing that only builds on Linux apart from `libc` under `cfg(unix)`, so a
//! program that draws its own frames can use it without a screen capture stack. See
//! `docs/project/reference/architecture/architecture.md` for the layers.

pub mod adapters;
pub mod core;
pub mod pipeline;
pub mod ports;
pub mod protocol;
pub mod utils;

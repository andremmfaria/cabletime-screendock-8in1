//! `screendock-capture` - the screen side of the ScreenDock driver: capture backends, virtual
//! monitors, the display policy, the live settings model and the supervisor that applies
//! changes to a running pipeline.
//!
//! The crate builds on Linux only. It depends on `screendock-link` for the frame source port, the
//! encoder pipeline and the config sections the dock side shares; the link crate never names it.
//! See `docs/project/reference/architecture/architecture.md` for the layers.

pub mod adapters;
pub mod app;
pub mod core;
pub mod ports;
pub mod utils;

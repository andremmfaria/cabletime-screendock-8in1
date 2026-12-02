//! Shared display helpers for the integration tests: the helpers of the testkit crate plus the
//! compositor helpers that still need daemon modules.
#![allow(dead_code)]

#[cfg(feature = "capture-wayland")]
mod mutter;
mod sway;

#[cfg(feature = "capture-wayland")]
#[allow(unused_imports)]
pub use mutter::{require_mutter, MutterHeadless};
pub(crate) use screendock_testkit::display::COMPOSITOR;
#[allow(unused_imports)]
pub use screendock_testkit::display::{
    require_xorg, require_xvfb, xrandr, Painter, XorgDummy, Xvfb, HEIGHT, WIDTH,
};
#[allow(unused_imports)]
pub use sway::{require_sway, SwayHeadless};

use screendock_link::utils::config::DisplayConfig;
use screendockd::core::reconfig::{LiveSettings, LiveSources};

/// The live settings of the shipped config file, built from the sources it states.
pub fn shipped_settings() -> LiveSettings {
    LiveSettings::from_sources(include!("../fixtures/shipped_sources.expr")).unwrap()
}

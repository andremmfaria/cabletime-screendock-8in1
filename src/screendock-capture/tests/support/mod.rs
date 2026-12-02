//! Shared display helpers for the integration tests: the helpers of the testkit crate.
#![allow(dead_code)]

#[allow(unused_imports)]
pub use screendock_testkit::display::{
    require_mutter, require_sway, require_xorg, require_xvfb, xrandr, MutterHeadless, Painter,
    SwayHeadless, XorgDummy, Xvfb, HEIGHT, WIDTH,
};

use screendock_capture::core::reconfig::{LiveSettings, LiveSources};
use screendock_link::utils::config::DisplayConfig;

/// The live settings of the shipped config file, built from the sources it states.
pub fn shipped_settings() -> LiveSettings {
    LiveSettings::from_sources(include!("../fixtures/shipped_sources.expr")).unwrap()
}

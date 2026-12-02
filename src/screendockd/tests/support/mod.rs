//! Shared display helpers for the integration tests: the helpers of the testkit crate.
#![allow(dead_code)]

#[allow(unused_imports)]
pub use screendock_testkit::display::{
    require_sway, require_xorg, require_xvfb, xrandr, Painter, SwayHeadless, XorgDummy, Xvfb,
    HEIGHT, WIDTH,
};

//! Display helpers for the integration tests: an Xvfb server with a painter, a rootless Xorg
//! server with the dummy driver, and the lock that serializes compositor tests.

mod types;
mod xorg;
mod xvfb;

pub use types::{Painter, XorgDummy, Xvfb, COMPOSITOR, HEIGHT, WIDTH};
pub use xorg::{require_xorg, xrandr};
pub use xvfb::require_xvfb;

//! Display helpers for the integration tests: an Xvfb server with a painter, a rootless Xorg
//! server with the dummy driver, and the lock that serializes compositor tests. With the
//! `linux-display` feature it also starts a headless sway and a headless GNOME Shell.

#[cfg(feature = "linux-display")]
mod mutter;
#[cfg(feature = "linux-display")]
mod sway;
mod types;
mod xorg;
mod xvfb;

#[cfg(feature = "linux-display")]
pub use mutter::{require_mutter, MutterHeadless};
#[cfg(feature = "linux-display")]
pub use sway::{require_sway, SwayHeadless};
pub use types::{Painter, XorgDummy, Xvfb, COMPOSITOR, HEIGHT, WIDTH};
pub use xorg::{require_xorg, xrandr};
pub use xvfb::require_xvfb;

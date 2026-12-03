//! The hidapi-style transport adapter (feature `transport-hidapi`): [`handle::HidapiHandle`]
//! implements `DockTransport` over a [`types::HidDevice`] seam rather than a hidraw node, with
//! the enumeration filter (`enumerate`) that matches the dock's VID/PID against a HID device
//! list. The real Windows device (`device_windows`, `cfg(windows)`) is the only
//! platform-specific piece; everything else is exercised in tests with a mock device, so
//! `cargo test -p screendock-link --features transport-hidapi` needs no Windows host and no
//! hidapi hardware.

pub mod discovery_macos;
pub mod discovery_windows;
pub mod enumerate;
pub mod handle;
pub mod types;

#[cfg(target_os = "macos")]
pub mod device_macos;
#[cfg(windows)]
pub mod device_windows;

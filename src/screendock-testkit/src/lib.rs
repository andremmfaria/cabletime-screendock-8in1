//! Test support shared by the workspace crates: a simulated dock, a locator for the binaries of
//! other packages and, on Linux, the display helpers (Xvfb, a dummy Xorg server and a painter).
//! Never part of a shipped build.

pub mod binaries;
#[cfg(target_os = "linux")]
pub mod display;
// fake_dock itself is unix-or-windows: cfg(unix) always builds it (a Unix datagram socket
// pair), cfg(windows) only builds it with the transport-hidapi feature on, since the Windows
// backend is written against screendock-link's hidapi-style transport seam, which lives
// behind that feature; see fake_dock/mod.rs for the per-backend gating.
#[cfg(any(unix, all(windows, feature = "transport-hidapi")))]
pub mod fake_dock;

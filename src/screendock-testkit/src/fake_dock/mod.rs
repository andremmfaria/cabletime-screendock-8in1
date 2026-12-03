//! A simulated dock for tests and dry runs. The scripted protocol behaviour (`common.rs`) is
//! platform neutral; `unix.rs` and `windows.rs` each supply the loopback transport it drives
//! (a Unix datagram socket pair, or an in-memory duplex over `std::sync::mpsc`).

mod common;
pub mod types;
#[cfg(unix)]
mod unix;
#[cfg(all(windows, feature = "transport-hidapi"))]
mod windows;

pub use types::{FakeDock, FakeDockConfig, StartedReply, VideoStats};
// InMemoryOpener is the generic parameter of the HidapiHandle<InMemoryOpener> that
// FakeDock::spawn/spawn_with_video hand back on Windows; InMemoryHidDevice is its associated
// HidDeviceOpener::Device. Both need a public path for that trait impl and return type to be
// nameable at all, even though nothing outside this crate ever builds either directly.
#[cfg(all(windows, feature = "transport-hidapi"))]
pub use windows::{InMemoryHidDevice, InMemoryOpener};

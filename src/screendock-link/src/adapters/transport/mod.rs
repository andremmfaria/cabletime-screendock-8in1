//! Transport adapters: the hidraw node implementation of the transport port and the sysfs
//! discovery that finds the nodes.

pub mod discovery;
#[cfg(any(unix, windows))]
pub mod edid_cache;
#[cfg(feature = "transport-hidapi")]
pub mod hidapi;
// hidraw.rs itself is plain POSIX (open, flock, poll, read/write), so it stays cfg(unix): macOS
// has no real /dev/hidrawN nodes, but screendock-testkit's FakeDock wraps an ordinary Unix
// socket pair in a HidrawHandle on every Unix target, including macOS, as a transport-agnostic
// test double, and that usage has nothing sysfs- or Linux-specific about it. Only the sysfs
// walk in discovery.rs's discover_configured (the real-hardware path this type of module is
// never used for on macOS) is actually Linux-only; see docs/project/decisions.md D-021.
#[cfg(unix)]
pub mod hidraw;
pub mod types;

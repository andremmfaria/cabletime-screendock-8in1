//! Transport adapters: the hidraw node implementation of the transport port and the sysfs
//! discovery that finds the nodes.

pub mod discovery;
#[cfg(any(unix, windows))]
pub mod edid_cache;
#[cfg(feature = "transport-hidapi")]
pub mod hidapi;
#[cfg(unix)]
pub mod hidraw;
pub mod types;

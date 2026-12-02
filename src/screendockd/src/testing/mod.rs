//! Test support compiled for unit tests and under the `testing` feature; never part of a
//! shipped build.

#[cfg(unix)]
pub mod fake_dock;
pub mod types;

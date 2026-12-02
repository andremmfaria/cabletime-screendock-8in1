//! Locates the binary of another package of the workspace for a test.
//!
//! `CARGO_BIN_EXE_<name>` exists only for the binaries of the package a test belongs to, so a
//! test that runs a binary of another package asks for it here.

mod locate;
mod types;

pub use locate::locate;

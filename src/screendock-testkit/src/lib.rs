//! Test support shared by the workspace crates: a simulated dock and, on Linux, the display
//! helpers (Xvfb, a dummy Xorg server and a painter). Never part of a shipped build.

#[cfg(target_os = "linux")]
pub mod display;
#[cfg(unix)]
pub mod fake_dock;

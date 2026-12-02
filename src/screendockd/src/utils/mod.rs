//! Cross-cutting base layer: configuration loading and logging setup. Nothing here carries domain
//! logic, and it imports no other module of the crate.

pub mod config;
pub mod host;
pub mod logging;
pub mod types;

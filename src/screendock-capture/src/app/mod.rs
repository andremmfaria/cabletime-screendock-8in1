//! The application layer: the supervisor that owns the live settings and hands changes to the
//! video loop, and the pipeline handles it drives.

pub mod monitor;
pub mod pipeline;
pub mod supervisor;
pub mod types;

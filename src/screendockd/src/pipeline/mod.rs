//! The video pipeline: the loop that reads frames from a frame source, encodes them and writes
//! them to the dock, and the state through which live settings reach that loop.

pub mod dock;
pub mod state;
pub mod types;

pub use self::state::probe_build;
pub use self::types::{
    EncoderBuilder, PipelineError, PipelineKnobs, PipelineParams, PipelineReport, PipelineState,
    DEFAULT_MAX_CONSECUTIVE_ERRORS,
};

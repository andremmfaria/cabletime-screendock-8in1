//! Control port: the call the control server hands to its sink, and the client interface
//! `screendockd ctl` uses.

pub use super::types::{ControlCall, ControlClient, ControlError, ControlSink};

impl From<crate::protocol::control::ControlWireError> for ControlError {
    fn from(e: crate::protocol::control::ControlWireError) -> Self {
        Self::Wire(e.to_string())
    }
}

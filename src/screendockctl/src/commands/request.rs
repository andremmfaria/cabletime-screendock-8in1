//! From the parsed action to the control request, and from the response to the exit code.

use screendock_link::protocol::control::{ControlRequest, ControlResponse};

use super::types::{CtlAction, EXIT_INVALID, EXIT_REJECTED};

pub(super) fn request_for(action: &CtlAction) -> ControlRequest {
    match action {
        CtlAction::Status => ControlRequest::Status {},
        CtlAction::Get { key } => ControlRequest::Get { key: key.clone() },
        CtlAction::Set { key, value } => ControlRequest::Set {
            key: key.clone(),
            value: value.clone(),
        },
        CtlAction::Reload => ControlRequest::Reload {},
    }
}

/// The exit code a response maps to.
pub(super) fn exit_code(response: &ControlResponse) -> u8 {
    match response {
        ControlResponse::Status { .. }
        | ControlResponse::Values { .. }
        | ControlResponse::Applied { .. } => 0,
        ControlResponse::Rejected { .. } => EXIT_REJECTED,
        ControlResponse::Invalid { .. } => EXIT_INVALID,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn one(key: &str, value: &str) -> BTreeMap<String, String> {
        BTreeMap::from([(key.to_string(), value.to_string())])
    }

    #[test]
    fn response_kinds_map_to_the_documented_exit_codes() {
        assert_eq!(
            exit_code(&ControlResponse::Status {
                fields: one("a", "b")
            }),
            0
        );
        assert_eq!(
            exit_code(&ControlResponse::Applied {
                class: "live".into(),
                changed: vec![]
            }),
            0
        );
        assert_eq!(exit_code(&ControlResponse::rejected("no")), 2);
        assert_eq!(exit_code(&ControlResponse::invalid("bad")), 4);
    }
}

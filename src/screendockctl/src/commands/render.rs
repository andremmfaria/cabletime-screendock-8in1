//! The text a response prints.

use std::collections::BTreeMap;

use screendock_link::protocol::control::{ControlRequest, ControlResponse};

/// The text a response prints: `(stdout, stderr)`. A `get` of one key prints just the value.
pub(super) fn render(request: &ControlRequest, response: &ControlResponse) -> (String, String) {
    let lines = |map: &BTreeMap<String, String>| {
        map.iter()
            .map(|(k, v)| format!("{k}: {v}\n"))
            .collect::<String>()
    };
    match response {
        ControlResponse::Status { fields } => (lines(fields), String::new()),
        ControlResponse::Values { values } => match request {
            ControlRequest::Get { key: Some(_) } if values.len() == 1 => {
                let value = values.values().next().expect("one value");
                (format!("{value}\n"), String::new())
            }
            _ => (lines(values), String::new()),
        },
        ControlResponse::Applied { class, changed } => {
            let what = if changed.is_empty() {
                "nothing to change".to_string()
            } else {
                changed.join(", ")
            };
            (format!("applied ({class}): {what}\n"), String::new())
        }
        ControlResponse::Rejected {
            reason,
            rolled_back,
        } => {
            let note = if *rolled_back { " (rolled back)" } else { "" };
            (String::new(), format!("rejected{note}: {reason}\n"))
        }
        ControlResponse::Invalid { reason } => (String::new(), format!("invalid: {reason}\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(key: &str, value: &str) -> BTreeMap<String, String> {
        BTreeMap::from([(key.to_string(), value.to_string())])
    }

    #[test]
    fn get_of_one_key_prints_the_bare_value() {
        let request = ControlRequest::Get {
            key: Some("bitrate".into()),
        };
        let response = ControlResponse::Values {
            values: one("bitrate", "4000"),
        };
        assert_eq!(render(&request, &response).0, "4000\n");
        let all = ControlRequest::Get { key: None };
        assert_eq!(render(&all, &response).0, "bitrate: 4000\n");
    }

    #[test]
    fn rejections_and_invalid_requests_print_to_stderr() {
        let request = ControlRequest::Status {};
        let (out, err) = render(
            &request,
            &ControlResponse::Rejected {
                reason: "busy".into(),
                rolled_back: true,
            },
        );
        assert!(out.is_empty());
        assert_eq!(err, "rejected (rolled back): busy\n");
        let (out, err) = render(&request, &ControlResponse::invalid("unknown setting"));
        assert!(out.is_empty());
        assert_eq!(err, "invalid: unknown setting\n");
    }
}

//! Control socket: a Unix stream socket that carries one newline delimited JSON request and one
//! response per connection.
//!
//! The server hands each request to a sink as a [`ControlCall`](crate::ports::control::ControlCall)
//! and writes back the answer. It never interprets a request beyond
//! parsing the wire format, so every policy decision stays with the supervisor. Requests are
//! client data: a line is capped, parsed as JSON only, and nothing in it is used as a path or
//! a format string.

#[cfg(unix)]
mod client;
#[cfg(windows)]
mod pipe;
// Not cfg(windows): its SDDL string formatting is pure and unit tested on every platform; see
// its own doc comment and pipe.rs's use of it.
mod pipe_security;
#[cfg(unix)]
mod server;
pub mod types;

#[cfg(unix)]
use std::path::PathBuf;

#[cfg(windows)]
pub use self::pipe::screendock_pipe_name;
pub use self::types::{ControlServer, UnixControlClient, CLIENT_REPLY_TIMEOUT};
#[cfg(windows)]
pub use self::types::{PipeControlClient, PipeControlServer, PIPE_CLIENT_REPLY_TIMEOUT};
#[cfg(unix)]
use self::types::{RUNTIME_SUBDIR, SOCKET_FILE_NAME};
use crate::utils::config::ControlConfig;

/// The socket path the config selects: the configured path, or the default under
/// `$XDG_RUNTIME_DIR`. `None` when neither is available.
#[cfg(unix)]
pub fn socket_path(config: &ControlConfig) -> Option<PathBuf> {
    if !config.socket.is_empty() {
        return Some(PathBuf::from(&config.socket));
    }
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty())?;
    Some(
        PathBuf::from(runtime)
            .join(RUNTIME_SUBDIR)
            .join(SOCKET_FILE_NAME),
    )
}

/// The named pipe name the config selects: the configured socket field reused as the pipe
/// name (there is no separate `[control]` field for it, since the two platforms never run the
/// same config file), or `"default"` when it is empty.
#[cfg(windows)]
pub fn pipe_name(config: &ControlConfig) -> String {
    if config.socket.is_empty() {
        "default".to_string()
    } else {
        config.socket.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn configured_socket_path_wins() {
        let config = ControlConfig {
            enabled: true,
            socket: "/run/custom.sock".into(),
        };
        assert_eq!(
            socket_path(&config),
            Some(PathBuf::from("/run/custom.sock"))
        );
    }

    #[cfg(windows)]
    #[test]
    fn configured_socket_field_becomes_the_pipe_name_and_empty_falls_back_to_default() {
        let named = ControlConfig {
            enabled: true,
            socket: "custom".into(),
        };
        assert_eq!(pipe_name(&named), "custom");
        let empty = ControlConfig {
            enabled: true,
            socket: String::new(),
        };
        assert_eq!(pipe_name(&empty), "default");
    }
}

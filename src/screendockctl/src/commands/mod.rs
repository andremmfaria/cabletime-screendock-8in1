//! The control client: parses the command line, finds the socket, sends one request and prints
//! the answer.
//!
//! Exit codes: 0 the request succeeded, 2 the daemon rejected it, 3 no daemon answers on the
//! socket, 4 the request was invalid, 1 the client itself failed (no socket path, an unreadable
//! or invalid config file, a protocol error).

mod render;
mod request;
pub(crate) mod types;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{bail, Result};
use clap::Parser;

use screendock_link::adapters::control::{socket_path, UnixControlClient};
use screendock_link::ports::control::{ControlClient, ControlError};
use screendock_link::utils::config::ControlConfig;
use screendock_link::utils::logging::init_logging;

use self::render::render;
use self::request::{exit_code, request_for};
use self::types::{Cli, DEFAULT_LOG_LEVEL, EXIT_UNREACHABLE};
use crate::utils::config::{control_or_default, ConfigLocation};

/// The socket the request goes to: the flag, else the config's `control.socket`, else the
/// default under `$XDG_RUNTIME_DIR`.
fn resolve_socket(flag: Option<PathBuf>, control: &ControlConfig) -> Result<PathBuf> {
    match flag.or_else(|| socket_path(control)) {
        Some(path) => Ok(path),
        None => bail!(
            "no control socket path: set control.socket, pass --socket, or set $XDG_RUNTIME_DIR"
        ),
    }
}

/// Parses the command line and runs the chosen action.
pub fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    // A second init in the same process is a caller bug but not fatal for a CLI.
    let _ = init_logging(DEFAULT_LOG_LEVEL);
    let control = control_or_default(cli.config.as_deref(), &ConfigLocation::current())?;
    let path = resolve_socket(cli.socket, &control)?;
    let request = request_for(&cli.action);
    let response = match UnixControlClient::new(&path).send(&request) {
        Ok(response) => response,
        Err(e @ ControlError::Unreachable { .. }) => {
            eprintln!("{e}");
            return Ok(ExitCode::from(EXIT_UNREACHABLE));
        }
        Err(e) => return Err(e.into()),
    };
    let (out, err) = render(&request, &response);
    print!("{out}");
    eprint!("{err}");
    Ok(ExitCode::from(exit_code(&response)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn the_socket_flag_wins_over_the_configured_socket() {
        let control = ControlConfig {
            enabled: true,
            socket: "/run/configured.sock".into(),
        };
        let path = resolve_socket(Some(PathBuf::from("/run/flag.sock")), &control).unwrap();
        assert_eq!(path, PathBuf::from("/run/flag.sock"));
        let path = resolve_socket(None, &control).unwrap();
        assert_eq!(path, PathBuf::from("/run/configured.sock"));
    }

    #[test]
    fn the_config_flag_is_accepted_after_the_binary_name() {
        let cli = Cli::try_parse_from(["screendockctl", "--config", "/etc/x.toml", "status"])
            .expect("--config before the action parses");
        assert_eq!(cli.config, Some(PathBuf::from("/etc/x.toml")));
        let err = Cli::try_parse_from(["screendockctl", "ctl", "status"])
            .expect_err("the old subcommand word is not an action");
        assert_eq!(err.kind(), ErrorKind::InvalidSubcommand);
    }
}

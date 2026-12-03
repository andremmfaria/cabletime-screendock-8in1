//! Types of the control client: the command line, the requested action and the exit codes.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Control client of the unofficial ScreenDock driver: reads and changes the settings of a
/// running daemon through its control socket.
#[derive(Debug, Parser)]
#[command(name = "screendockctl", version, arg_required_else_help = true)]
pub(super) struct Cli {
    /// Config file path. Defaults to the resolution order in docs/project/reference/dev/configuration.md. Only its
    /// `[control]` section is read; without any config file the default socket is used.
    #[arg(long, global = true, value_name = "PATH")]
    pub(super) config: Option<PathBuf>,
    /// Control socket path, overriding `control.socket` and the default under
    /// `$XDG_RUNTIME_DIR`.
    #[arg(long, global = true, value_name = "PATH")]
    pub(super) socket: Option<PathBuf>,
    #[command(subcommand)]
    pub(super) action: CtlAction,
}

#[derive(Debug, Subcommand)]
pub(super) enum CtlAction {
    /// Print the daemon's state and every setting.
    Status,
    /// Print one setting, or all of them.
    Get {
        /// Setting name, for example `bitrate`. Without it every setting is printed.
        key: Option<String>,
    },
    /// Change one setting of the running daemon.
    Set {
        /// Setting name, for example `bitrate`.
        key: String,
        /// New value, for example `2000` or `1600x900`.
        #[arg(allow_hyphen_values = true)]
        value: String,
    },
    /// Make the daemon re-read its config file and apply the differences.
    Reload,
}

/// Exit status when the daemon rejected the request.
pub(super) const EXIT_REJECTED: u8 = 2;
/// Exit status when no daemon answers on the socket.
pub(super) const EXIT_UNREACHABLE: u8 = 3;
/// Exit status when the request was invalid.
pub(super) const EXIT_INVALID: u8 = 4;

/// Level of the log output when `RUST_LOG` is not set; the client logs only what goes wrong.
pub(super) const DEFAULT_LOG_LEVEL: &str = "warn";

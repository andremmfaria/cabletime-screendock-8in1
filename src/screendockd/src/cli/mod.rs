//! Command line: argument definitions, the subcommand handlers and the composition root that
//! builds adapters and hands them to the core and the app.
//!
//! Subcommands:
//! - `discover`: resolve and print the dock's MI_00/MI_01 hidraw nodes.
//! - `replay`: write-timing test against MI_01.
//! - `isolate`: heartbeat/video/both isolation test.
//! - `capture`: grab N frames from the desktop and write them as PNG files.
//! - `run`: the daemon, heartbeat plus capture, encode and write to the dock.
//! - `bench`: capture plus encode CPU measurement, no dock needed.
//! - `ctl`: read the settings of a running daemon through its control socket.
//!
//! `docs/hardware-validation.md` describes how `replay`, `isolate` and `run` are used on the
//! dock; `docs/daemon.md` describes the daemon itself.
//!
//! This is the application boundary: it uses `anyhow` with context, while the library modules return typed
//! errors. Any failure here exits nonzero.

mod args;
#[cfg(feature = "tools")]
mod bench;
mod capture;
mod ctl;
mod discover;
#[cfg(feature = "tools")]
mod isolate;
#[cfg(feature = "tools")]
mod replay;
mod run;
mod support;
pub mod types;
mod vdisplay;

use std::process::ExitCode;

use anyhow::Result;
use clap::Parser;

use screendock_link::ports::transport::TransportError;
use screendock_link::utils::logging::init_logging;

use self::types::{Cli, Command, EXIT_DOCK_BUSY};

/// Parses the command line, initializes logging and runs the chosen subcommand. The exit code is
/// 0 unless the subcommand reports another one; an error exits with 1, except a dock that another
/// process holds, which exits with [`EXIT_DOCK_BUSY`] so a service manager does not restart it.
pub fn run() -> Result<ExitCode> {
    match dispatch() {
        Err(error) if dock_is_busy(&error) => {
            eprintln!("Error: {error:?}");
            Ok(ExitCode::from(EXIT_DOCK_BUSY))
        }
        other => other,
    }
}

/// True when the error chain holds the transport's refusal to share the dock.
fn dock_is_busy(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        matches!(
            cause.downcast_ref::<TransportError>(),
            Some(TransportError::Busy { .. })
        )
    })
}

fn dispatch() -> Result<ExitCode> {
    let cli = Cli::parse();
    let config = support::load_config(cli.config.as_ref())?;
    // A second init in the same process is a caller bug but not fatal for a CLI.
    let _ = init_logging(&config.daemon.log_level);

    let done = |result: Result<()>| result.map(|()| ExitCode::SUCCESS);
    match cli.command {
        Command::Discover => done(discover::run(&config)),
        #[cfg(feature = "tools")]
        Command::Replay(args) => done(replay::run(args, &config)),
        #[cfg(feature = "tools")]
        Command::Isolate(args) => done(isolate::run(args, &config)),
        Command::Capture(args) => done(capture::run(args, &config)),
        Command::Run(args) => done(run::run(args, &config, cli.config.as_ref())),
        #[cfg(feature = "tools")]
        Command::Bench(args) => done(bench::run(args, &config)),
        Command::Ctl(args) => ctl::run(args, &config),
        Command::Vdisplay(args) => done(vdisplay::run(args, &config)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;
    use std::path::PathBuf;

    #[test]
    fn a_busy_dock_anywhere_in_the_error_chain_is_recognised() {
        let busy: Result<()> = Err(TransportError::Busy {
            path: PathBuf::from("/dev/hidraw3"),
        })
        .context("failed to open MI_00");
        assert!(dock_is_busy(&busy.unwrap_err()));

        let other: Result<()> =
            Err(TransportError::UnexpectedEof { index: 0 }).context("failed to open MI_00");
        assert!(!dock_is_busy(&other.unwrap_err()));
    }

    /// Both shipped units must stop restarting on the status the daemon exits with when the dock
    /// is held, or a refused daemon restarts every two seconds until systemd gives up.
    #[test]
    fn both_shipped_units_stop_restarting_on_the_busy_exit_status() {
        let deploy = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("deploy");
        for unit in ["screendockd.service", "screendockd-system.service"] {
            let text = std::fs::read_to_string(deploy.join(unit)).unwrap();
            let line = format!("RestartPreventExitStatus={EXIT_DOCK_BUSY}");
            assert!(
                text.lines().any(|l| l.trim() == line),
                "{unit} lacks `{line}`"
            );
        }
    }
}

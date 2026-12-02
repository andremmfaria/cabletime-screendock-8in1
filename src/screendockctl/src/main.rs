//! `screendockctl` binary entry point: one request to a running daemon's control socket.

mod commands;
mod utils;

fn main() -> anyhow::Result<std::process::ExitCode> {
    commands::run()
}

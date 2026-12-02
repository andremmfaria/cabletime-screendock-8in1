//! `screendockd` binary entry point; the command line lives in `crate::cli`.

fn main() -> anyhow::Result<std::process::ExitCode> {
    screendockd::cli::run()
}

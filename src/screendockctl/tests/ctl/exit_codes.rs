//! The built binary against no daemon and against a stand-in that answers one request.

use std::path::Path;
use std::process::{Command, Output, Stdio};

fn config() -> String {
    format!(
        "{}/../../config/screendock_cfg.toml",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn ctl(runtime: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_screendockctl"))
        .args(["--config", &config()])
        .args(args)
        .env("XDG_RUNTIME_DIR", runtime)
        .stdin(Stdio::null())
        .output()
        .expect("run screendockctl")
}

#[test]
fn ctl_without_a_daemon_exits_with_code_3() {
    let dir = tempfile::tempdir().unwrap();
    let output = ctl(dir.path(), &["status"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no daemon"));
}

#[test]
fn ctl_with_an_unreadable_explicit_config_exits_with_code_1() {
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_screendockctl"))
        .arg("--config")
        .arg(dir.path().join("absent.toml"))
        .arg("status")
        .env("XDG_RUNTIME_DIR", dir.path())
        .stdin(Stdio::null())
        .output()
        .expect("run screendockctl");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("couldn't read config file"));
}

#[test]
fn ctl_help_lists_the_four_actions() {
    let output = Command::new(env!("CARGO_BIN_EXE_screendockctl"))
        .arg("--help")
        .output()
        .expect("run screendockctl");
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout);
    for action in ["status", "get", "set", "reload"] {
        assert!(text.contains(action), "{action} missing from\n{text}");
    }
}

//! End to end check of the dock lock: a daemon that finds the dock node held by another process
//! refuses to start and exits with the status the shipped units do not restart on.
//!
//! Regular files stand in for the hidraw nodes; the lock is the same `flock` the transport takes
//! on a real node. No display is needed because the nodes are opened before any capture starts.

use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::process::{Command, Stdio};
use std::time::Duration;

use screendockd::cli::types::EXIT_DOCK_BUSY;

use crate::daemon_xvfb::{config, fixture, make_nodes, wait_exit};

fn hold_exclusive(file: &File) {
    // SAFETY: the descriptor is open for the whole call; `flock` reads no memory.
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    assert_eq!(rc, 0, "{}", std::io::Error::last_os_error());
}

#[test]
fn a_daemon_started_while_another_process_holds_the_dock_exits_with_status_69() {
    let dir = tempfile::tempdir().unwrap();
    make_nodes(dir.path());
    let held = File::open(dir.path().join("mi00")).unwrap();
    hold_exclusive(&held);

    let mut child = Command::new(env!("CARGO_BIN_EXE_screendockd"))
        .args([
            "--config",
            &config(),
            "run",
            "--backend",
            "x11",
            "--h264-file",
        ])
        .arg(fixture())
        .arg("--mi00")
        .arg(dir.path().join("mi00"))
        .arg("--mi01")
        .arg(dir.path().join("mi01"))
        .arg("--no-handshake")
        .env("DISPLAY", ":99")
        .env("XDG_RUNTIME_DIR", dir.path())
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn screendockd run");

    let status = wait_exit(&mut child, Duration::from_secs(20));
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();

    assert_eq!(status.code(), Some(i32::from(EXIT_DOCK_BUSY)), "{stderr}");
    assert!(stderr.contains("in use by another process"), "{stderr}");
}

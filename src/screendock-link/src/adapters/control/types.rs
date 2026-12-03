//! Types of the control adapters: the socket server guard and the client.

#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::sync::atomic::AtomicBool;
#[cfg(unix)]
use std::sync::Arc;
#[cfg(unix)]
use std::thread::JoinHandle;
use std::time::Duration;

/// Directory under `$XDG_RUNTIME_DIR` that holds the daemon's runtime files.
pub(super) const RUNTIME_SUBDIR: &str = "screendockd";

/// File name of the control socket inside the runtime directory.
pub(super) const SOCKET_FILE_NAME: &str = "control.sock";

/// Longest socket path a Unix socket address holds (`sun_path` is 108 bytes with the NUL).
/// Only `server.rs` (`cfg(unix)`) reads this, since a Unix socket is the only transport the
/// control server opens.
#[cfg(unix)]
pub(super) const MAX_SOCKET_PATH: usize = 107;

/// Pause between accept attempts, which bounds how long a stop request waits. Only `server.rs`
/// (`cfg(unix)`) reads this.
#[cfg(unix)]
pub(super) const ACCEPT_POLL: Duration = Duration::from_millis(25);

/// Longest the server waits for a client to send its request or take its answer. Only
/// `server.rs` (`cfg(unix)`) reads this.
#[cfg(unix)]
pub(super) const CLIENT_IO_TIMEOUT: Duration = Duration::from_secs(5);

/// Longest the server waits for a client to finish sending after it answered. Only `server.rs`
/// (`cfg(unix)`) reads this.
#[cfg(unix)]
pub(super) const DRAIN_TIMEOUT: Duration = Duration::from_millis(200);

/// Most bytes the server discards from a client after it answered. Only `server.rs`
/// (`cfg(unix)`) reads this.
#[cfg(unix)]
pub(super) const DRAIN_LIMIT: u64 = 1 << 20;

/// Longest the server waits for the daemon to answer a request. Only `server.rs` (`cfg(unix)`)
/// reads this.
#[cfg(unix)]
pub(super) const REPLY_TIMEOUT: Duration = Duration::from_secs(30);

/// How long the client waits for an answer.
pub const CLIENT_REPLY_TIMEOUT: Duration = Duration::from_secs(60);

/// The listening control socket. Dropping it stops the accept thread and removes the socket
/// file.
///
/// Fields are `cfg(unix)` because only `server.rs` (`cfg(unix)`, a Unix stream socket) builds
/// or reads them; the type itself stays unconditional so a crate depending on `screendock-link`
/// keeps the same path even on a platform where no control server implementation exists yet.
#[derive(Debug)]
pub struct ControlServer {
    #[cfg(unix)]
    pub(super) path: PathBuf,
    #[cfg(unix)]
    pub(super) stop: Arc<AtomicBool>,
    #[cfg(unix)]
    pub(super) thread: Option<JoinHandle<()>>,
}

/// Client of a daemon's control socket.
///
/// Fields are `cfg(unix)` for the same reason as [`ControlServer`]'s: only `client.rs`
/// (`cfg(unix)`) builds or reads them.
#[derive(Debug, Clone)]
pub struct UnixControlClient {
    #[cfg(unix)]
    pub(super) path: PathBuf,
    #[cfg(unix)]
    pub(super) timeout: Duration,
}

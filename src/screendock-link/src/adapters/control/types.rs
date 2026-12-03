//! Types of the control adapters: the socket server guard and the client (`cfg(unix)`), and the
//! named pipe server guard and client (`cfg(windows)`).

#[cfg(unix)]
use std::path::PathBuf;
#[cfg(any(unix, windows))]
use std::sync::atomic::AtomicBool;
#[cfg(any(unix, windows))]
use std::sync::Arc;
#[cfg(any(unix, windows))]
use std::thread::JoinHandle;
use std::time::Duration;

/// Directory under `$XDG_RUNTIME_DIR` that holds the daemon's runtime files. Only `mod.rs`'s
/// `cfg(unix)` `socket_path` reads this.
#[cfg(unix)]
pub(super) const RUNTIME_SUBDIR: &str = "screendockd";

/// File name of the control socket inside the runtime directory. Only `mod.rs`'s `cfg(unix)`
/// `socket_path` reads this.
#[cfg(unix)]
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

/// Prefix of the named pipe path a [`PipeControlServer`]/[`PipeControlClient`] pair connects
/// through: the full path is this prefix plus the configured name, e.g.
/// `\\.\pipe\screendock-default`. Only `pipe.rs` (`cfg(windows)`) reads this.
#[cfg(windows)]
pub(super) const PIPE_PATH_PREFIX: &str = r"\\.\pipe\screendock-";

/// How long the pipe server's accept loop waits between polls, bounding how long a stop
/// request waits. Mirrors `server.rs`'s `ACCEPT_POLL`. Only `pipe.rs` (`cfg(windows)`) reads
/// this.
#[cfg(windows)]
pub(super) const PIPE_ACCEPT_POLL: Duration = Duration::from_millis(25);

/// Longest the pipe server waits for a client's request line or for the daemon to answer it.
/// Only `pipe.rs` (`cfg(windows)`) reads this.
#[cfg(windows)]
pub(super) const PIPE_CLIENT_IO_TIMEOUT: Duration = Duration::from_secs(5);

/// Longest the pipe client waits for an answer.
#[cfg(windows)]
pub const PIPE_CLIENT_REPLY_TIMEOUT: Duration = Duration::from_secs(60);

/// The listening named pipe. Dropping it stops the accept thread. A pending `ConnectNamedPipe`
/// is released by the drop connecting a throwaway client to its own pipe, the same trick a
/// synchronous named pipe server needs since (unlike the Unix listener) there is no
/// non-blocking accept to poll with a stop flag alone.
#[derive(Debug)]
#[cfg(windows)]
pub struct PipeControlServer {
    pub(super) name: String,
    pub(super) stop: Arc<AtomicBool>,
    pub(super) thread: Option<JoinHandle<()>>,
}

/// Client of a daemon's named pipe.
#[derive(Debug, Clone)]
#[cfg(windows)]
pub struct PipeControlClient {
    pub(super) name: String,
    pub(super) timeout: Duration,
}

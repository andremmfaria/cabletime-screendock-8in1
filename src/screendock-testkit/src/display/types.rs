//! Types of the display helpers: the screen sizes, the compositor lock and the handles of the
//! X servers the helpers start.

use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::AtomicU32;
use std::sync::Mutex;

use x11rb::protocol::xproto::{Gcontext, Window};
use x11rb::rust_connection::RustConnection;

pub const WIDTH: u16 = 320;
pub const HEIGHT: u16 = 240;

/// Size of the screen the dummy Xorg server is started with.
pub const START_WIDTH: u32 = 1280;
pub const START_HEIGHT: u32 = 720;
/// Largest framebuffer the config declares. RandR accepts a larger one at runtime.
pub const MAX_WIDTH: u32 = 4096;
pub const MAX_HEIGHT: u32 = 2160;

/// Held while a test runs a compositor: sway and a software rendered GNOME Shell are heavy
/// enough that several at once make each other's IPC time out.
pub static COMPOSITOR: Mutex<()> = Mutex::new(());

/// Next display number to try; shared so tests running in parallel never pick the same one.
pub(super) static NEXT_DISPLAY: AtomicU32 = AtomicU32::new(0);

pub struct Xvfb {
    pub(super) child: Child,
    pub display: String,
    /// X servers reset when their last client disconnects; this connection stays open so the
    /// display survives between the readiness probe and the test's own connections.
    pub(super) _keepalive: RustConnection,
}

pub struct Painter {
    pub(super) conn: RustConnection,
    pub(super) root: Window,
    pub(super) gc: Gcontext,
}

pub struct XorgDummy {
    pub(super) child: Child,
    pub display: String,
    pub log: PathBuf,
    pub(super) _dir: tempfile::TempDir,
    pub(super) _keepalive: RustConnection,
}

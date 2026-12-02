//! Types of the daemon's ports: the capture backend, the display server and the supervisor's
//! commands.

use std::sync::mpsc::Sender;

use thiserror::Error;

use screendock_link::ports::frame_source::{CaptureTarget, Frame, Rect};
use screendock_link::protocol::control::{ControlRequest, ControlResponse};

/// Failures from selecting or running a capture backend.
#[derive(Debug, Error)]
pub enum CaptureError {
    /// Neither `$XDG_SESSION_TYPE`, `$WAYLAND_DISPLAY` nor `$DISPLAY` identify a session.
    #[error(
        "no graphical session detected ($XDG_SESSION_TYPE, $WAYLAND_DISPLAY and $DISPLAY are unset)"
    )]
    NoSession,
    /// The selected backend exists but cannot run in this build or session.
    #[error("capture backend {backend} unavailable: {reason}")]
    BackendUnavailable {
        backend: &'static str,
        reason: String,
    },
    /// Connecting to the display server or portal failed.
    #[error("capture connection failed: {0}")]
    Connection(String),
    /// Shared memory setup or the XShm request failed.
    #[error("shared memory capture failed: {0}")]
    Shm(String),
    /// The desktop portal refused or aborted the ScreenCast session.
    #[error("screencast portal error: {0}")]
    Portal(String),
    /// The PipeWire stream failed or ended.
    #[error("pipewire stream error: {0}")]
    Stream(String),
    /// The backend produced a buffer that does not match its stated geometry or format.
    #[error("invalid frame: {0}")]
    InvalidFrame(String),
    /// PNG encoding failed.
    #[error("png encoding failed: {0}")]
    Png(String),
    /// The backend cannot do what was asked while it runs.
    #[error("{0} is not supported by this capture backend")]
    Unsupported(&'static str),
    /// The requested capture area does not fit the source.
    #[error("invalid capture target: {0}")]
    InvalidTarget(String),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}

/// Common interface the encode loop consumes, independent of which backend is active. Object
/// safe, and `Send` so a boxed backend can move into the capture thread.
pub trait CaptureBackend: Send {
    /// Short backend identifier for logs (`"x11-shm"`, `"wayland-portal"`).
    fn name(&self) -> &'static str;

    /// Blocks until the next frame is due and returns it.
    fn next_frame(&mut self) -> Result<Frame, CaptureError>;

    /// Points the running backend at another area and frame rate. Frames after the call
    /// carry the new area's size. Backends that cannot do this keep the default, which
    /// refuses.
    fn retarget(&mut self, _target: CaptureTarget) -> Result<(), CaptureError> {
        Err(CaptureError::Unsupported("retargeting while running"))
    }
}

/// Identifier of an output (a display connector) on the display server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OutputId(pub u32);

/// The display server the session talks to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayServer {
    X11,
    Wayland,
    /// No graphical session was found.
    #[default]
    None,
}

/// One output of the desktop as the display server reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFacts {
    pub id: OutputId,
    pub name: String,
    pub rect: Rect,
    pub primary: bool,
}

/// What the environment offers for creating a virtual monitor. Gathered by an adapter, read by
/// the display policy; holds data only.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayFacts {
    pub server: DisplayServer,
    /// `$XDG_CURRENT_DESKTOP`, for example `ubuntu:GNOME`. Empty when unset.
    pub desktop: String,
    pub outputs: Vec<OutputFacts>,
    /// RandR version as (major, minor) when the X server has the extension.
    pub randr_version: Option<(u32, u32)>,
    /// An output that can take a custom mode, so the monitor can be a real output.
    pub spare_output: Option<OutputId>,
    /// `org.gnome.Mutter.ScreenCast` is on the session bus.
    pub mutter_screencast: bool,
    /// The portal's `AvailableSourceTypes` bit mask, when a portal answered.
    pub portal_source_types: Option<u32>,
    /// A sway IPC socket is reachable.
    pub sway_socket: bool,
}

/// Work for the daemon's supervisor, from the control server or a signal handler.
#[derive(Debug)]
pub enum Command {
    /// A control request; the answer goes back through `reply`.
    Request {
        request: ControlRequest,
        reply: Sender<ControlResponse>,
    },
    /// Re-read the config file (SIGHUP). No answer is sent.
    Reload,
    /// The virtual monitor was changed from outside the daemon, for example in the desktop's
    /// display settings. No answer is sent.
    Display(DisplayEvent),
    /// Stop serving commands and return.
    Shutdown,
}

/// What a watcher saw happen to the virtual monitor that the daemon did not do itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayEvent {
    /// The monitor is somewhere else or has another size. `rect` is where it is now.
    Changed {
        rect: Rect,
        /// The width or height differs from what the daemon expects.
        resized: bool,
        /// The position differs from what the daemon expects.
        moved: bool,
    },
    /// The monitor no longer exists.
    Removed,
}

/// Where a watcher reports what it saw.
pub type DisplayEventSink = Box<dyn Fn(DisplayEvent) + Send + 'static>;

/// How the monitor is provided on X11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum X11Tier {
    /// A real output that takes a custom mode.
    RealOutput(OutputId),
    /// A bare RandR monitor object over an enlarged screen.
    BareMonitor,
}

/// A mechanism that can provide a virtual monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtendBackend {
    X11Randr(X11Tier),
    /// `org.gnome.Mutter.ScreenCast` `RecordVirtual`.
    Mutter,
    /// The desktop portal's virtual source type.
    Portal,
    /// A headless output on a wlroots compositor (sway).
    Wlroots,
}

/// A monitor name that is safe to hand to a display server: printable ASCII, at most
/// [`MonitorName::MAX_LEN`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorName(pub(super) String);

/// What a virtual monitor should look like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorSpec {
    pub name: MonitorName,
    /// Position and size in desktop coordinates.
    pub rect: Rect,
    /// Physical size in millimetres; `None` derives it from 96 dots per inch.
    pub size_mm: Option<(u32, u32)>,
}

/// Errors from virtual displays and the display provider.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum VdisplayError {
    /// The environment cannot provide this kind of monitor.
    #[error("virtual display unsupported: {0}")]
    Unsupported(String),
    /// Connecting to the display server failed.
    #[error("display connection failed: {0}")]
    Connection(String),
    /// The display server refused a request.
    #[error("display request failed: {0}")]
    Request(String),
    /// The recovery state could not be written, read or applied.
    #[error("recovery state failed: {0}")]
    Recovery(String),
}

/// A virtual monitor that exists while the handle does. Dropping the handle removes it and
/// restores what creating it changed.
pub trait VirtualMonitor: Send {
    /// Where the monitor is on the desktop now.
    fn rect(&self) -> Rect;

    /// Changes the monitor to `spec`.
    fn resize(&mut self, spec: &MonitorSpec) -> Result<(), VdisplayError>;

    /// The PipeWire node that carries the monitor's frames, for monitors that live on a
    /// Wayland compositor and are captured through a stream.
    fn pipewire_node(&self) -> Option<u32> {
        None
    }

    /// Starts reporting changes made to the monitor from outside the daemon to `notify`. The
    /// default reports nothing.
    fn follow(&mut self, _notify: DisplayEventSink) {}

    /// Records that the monitor is now at `rect` because something outside the daemon put it
    /// there, so the daemon does not change it back or report it again. The default does
    /// nothing.
    fn observe(&mut self, _rect: Rect) {}
}

/// One way of making virtual monitors.
pub trait VirtualDisplay: Send {
    /// A short name for logs and status.
    fn name(&self) -> &'static str;

    /// Creates the monitor `spec` describes.
    fn create(&self, spec: &MonitorSpec) -> Result<Box<dyn VirtualMonitor>, VdisplayError>;
}

/// Gathers facts about the desktop and builds the display for a policy decision, so the
/// daemon can switch between mirror and extend while it runs.
pub trait DisplayProvider: Send {
    /// What the environment offers right now.
    fn facts(&self) -> Result<DisplayFacts, VdisplayError>;

    /// The display for an extend decision.
    fn virtual_display(
        &self,
        backend: ExtendBackend,
    ) -> Result<Box<dyn VirtualDisplay>, VdisplayError>;

    /// A display that shows an existing output instead of a new monitor.
    fn mirror(&self, anchor: &str) -> Result<Box<dyn VirtualDisplay>, VdisplayError>;
}

//! Types of the pipeline: loop parameters, report and errors, and the state the supervisor and
//! the video loop share.

use std::fmt;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use thiserror::Error;

use crate::core::session::{SessionError, SessionHandle, SessionSettings};
use crate::ports::command::Command;
use crate::ports::encode::{EncodeError, Encoder, EncoderSettings};
use crate::ports::frame_source::{CaptureArea, FrameSource};
use crate::ports::transport::EdidStore;
use crate::protocol::display::DisplayGeometry;
use crate::protocol::framing::ReportId;
use crate::utils::config::X264Preset;
use crate::utils::types::EdidSource;

/// Consecutive failed frames after which the daemon gives up.
pub const DEFAULT_MAX_CONSECUTIVE_ERRORS: u32 = 100;

/// Pause after a failed frame so a broken backend cannot spin the CPU.
pub(super) const SOURCE_RETRY_DELAY: Duration = Duration::from_millis(40);

/// Pause between checks while the session is not armed.
pub(super) const UNARMED_POLL: Duration = Duration::from_millis(20);

/// Consecutive failed video writes after which the session is told to redo the handshake.
pub(super) const WRITE_FAILURES_BEFORE_REHANDSHAKE: u32 = 3;

/// How often the loop logs a progress line.
pub(super) const STATS_INTERVAL: Duration = Duration::from_secs(5);

/// Fatal errors of the video loop.
#[derive(Debug, Error)]
pub enum PipelineError {
    /// A handle was opened for the wrong channel.
    #[error("{what} handle is the {got:?} channel")]
    WrongChannel { what: &'static str, got: ReportId },
    /// The session could not start (for example the first heartbeat write failed).
    #[error("session failed: {0}")]
    Session(#[from] SessionError),
    /// The session ended for good while the daemon ran (the MI_00 reader died).
    #[error("session ended: {0}")]
    SessionEnded(String),
    /// Too many frames in a row failed.
    #[error("{count} consecutive frame failures, last: {last}")]
    TooManyErrors { count: u32, last: String },
}

/// Loop settings.
#[derive(Debug, Clone)]
pub struct PipelineParams {
    pub geometry: DisplayGeometry,
    /// MI_00 session settings: session id, handshake switch and timeouts.
    pub session: SessionSettings,
    /// Stop after this many frames were sent (tests and dry runs); `None` runs until stopped.
    pub max_frames: Option<u64>,
    pub max_consecutive_errors: u32,
    /// Settings the supervisor changes while the loop runs.
    pub pipeline: Arc<PipelineState>,
}

/// Counters from a finished run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PipelineReport {
    pub frames_sent: u64,
    pub messages_sent: u64,
    pub keyframes_sent: u64,
    pub capture_errors: u64,
    pub encode_errors: u64,
    pub write_errors: u64,
    pub heartbeats_sent: u64,
    pub heartbeat_errors: u64,
    /// Times the session became armed (first handshake plus every redo).
    pub handshakes: u64,
    /// Times an armed session was lost and the handshake redone.
    pub session_losses: u64,
    /// Heartbeats the dock sent that the reader saw.
    pub dock_heartbeats_seen: u64,
    pub elapsed: Duration,
}

/// The encoder settings the supervisor can change while the video loop runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineKnobs {
    pub bitrate_kbps: u32,
    pub vbv_buffer_ms: u32,
    pub keyframe_interval: u32,
    /// Encoded picture size and orientation; also the size in every video header.
    pub geometry: DisplayGeometry,
    pub fps: u32,
    pub preset: X264Preset,
    pub tune_zerolatency: bool,
    /// The part of the source that is captured.
    pub area: CaptureArea,
}

/// Builds an encoder for a set of settings. The video loop calls it when a change needs a new
/// encoder.
#[derive(Clone)]
pub struct EncoderBuilder(pub(super) Arc<BuildFn>);

pub(super) type BuildFn =
    dyn Fn(EncoderSettings) -> Result<Box<dyn Encoder>, EncodeError> + Send + Sync;

impl fmt::Debug for EncoderBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EncoderBuilder")
    }
}

/// The encoder the video loop runs: the one it was started with until a rebuild replaces it.
pub(super) struct EncoderSlot<'a> {
    pub(super) base: &'a mut dyn Encoder,
    pub(super) replacement: Option<Box<dyn Encoder>>,
}

/// What a change to the running pipeline works on.
pub(super) struct LoopParts<'a, 's> {
    pub(super) slot: &'a mut EncoderSlot<'s>,
    pub(super) capture: &'a mut dyn FrameSource,
    pub(super) session: &'a SessionHandle,
    pub(super) pipeline: &'a PipelineState,
    pub(super) cycle_timeout: Duration,
}

#[derive(Debug)]
pub(super) struct PipelineShared {
    pub(super) published: PipelineKnobs,
    pub(super) applied: PipelineKnobs,
    pub(super) version: u64,
    pub(super) applied_version: u64,
    pub(super) failure: Option<(u64, String)>,
    /// Run the dock cycle for `version` even when the picture size did not change.
    pub(super) force_cycle: bool,
}

/// Hand-over between the supervisor and the video loop. The supervisor publishes new knobs
/// and waits; the loop applies them at a frame boundary and reports the result.
#[derive(Debug)]
pub struct PipelineState {
    pub(super) shared: Mutex<PipelineShared>,
    pub(super) done: Condvar,
    pub(super) live_rate: bool,
    pub(super) builder: Option<EncoderBuilder>,
    /// The session the video loop runs against, for the verify stage.
    pub(super) session: Mutex<Option<SessionHandle>>,
    /// Video messages written so far.
    pub(super) written: AtomicU64,
    /// What is known about the dock's panel, and where it is cached.
    pub(super) display: Mutex<DisplayState>,
    /// What the video loop saw of the size of a captured stream.
    pub(super) stream: Mutex<StreamWatch>,
    /// Where a changed stream size is reported; `None` follows nothing.
    pub(super) events: Mutex<Option<std::sync::mpsc::Sender<Command>>>,
}

/// Frames in a row at another size before a stream counts as renegotiated.
pub(super) const STREAM_MISMATCH_FRAMES: u32 = 5;

/// How long after a change of the capture area the frames still at the old size are
/// ignored, because the stream has not renegotiated yet.
pub(super) const STREAM_SETTLE: Duration = Duration::from_secs(1);

/// The video loop's count of frames whose size differs from the one asked of the stream.
#[derive(Debug)]
pub(super) struct StreamWatch {
    /// The capture area the counts belong to.
    pub(super) area: CaptureArea,
    /// When that area became the one in use.
    pub(super) since: std::time::Instant,
    /// Frames in a row at a size other than the area's.
    pub(super) mismatched: u32,
    /// The size already reported, so one renegotiation is reported once.
    pub(super) reported: Option<(u32, u32)>,
    pub(super) settle: Duration,
}

/// The dock's EDID as the pipeline state tracks it.
#[derive(Debug)]
pub(super) struct DisplayState {
    pub(super) store: Option<Arc<dyn EdidStore>>,
    pub(super) prefer: EdidSource,
    pub(super) fallback: (u16, u16),
    pub(super) cached: Option<Vec<u8>>,
    pub(super) dock: Option<Vec<u8>>,
}

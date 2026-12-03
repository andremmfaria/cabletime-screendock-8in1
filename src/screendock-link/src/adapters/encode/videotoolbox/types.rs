//! Types of the VideoToolbox encoder adapter: the pure config (built and tested on every
//! platform) and the live encoder handle (`cfg(target_os = "macos")` only). The parameter set
//! cache is shared with every other native encoder adapter; see
//! `adapters::encode::common::types::ParameterSetCache`.

#[cfg(target_os = "macos")]
use std::sync::{Arc, Mutex};

#[cfg(target_os = "macos")]
use objc2_core_foundation::CFRetained;
#[cfg(target_os = "macos")]
use objc2_video_toolbox::VTCompressionSession;

pub use crate::adapters::encode::common::types::ParameterSetCache;

/// The VideoToolbox session properties and timing derived from
/// [`EncoderSettings`](crate::ports::encode::EncoderSettings): low latency ("real time")
/// constant bit rate, no frame reordering (the H.264 encoder never inserts B-frames unless
/// asked to, and reordering would break the single-NAL-per-message protocol this crate uses),
/// and one keyframe interval taken directly from the caller's own clock so forced keyframes
/// stay in step with the session's own cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VtEncoderConfig {
    /// Picture width in pixels.
    pub width: u32,
    /// Picture height in pixels.
    pub height: u32,
    /// Numerator of the frame rate.
    pub frame_rate_num: u32,
    /// Denominator of the frame rate; always 1 for the integer frame rates this crate uses.
    pub frame_rate_den: u32,
    /// `kVTCompressionPropertyKey_AverageBitRate`, in bits per second.
    pub bitrate_bps: u32,
    /// `kVTCompressionPropertyKey_MaxKeyFrameInterval`: pictures from one keyframe to the next.
    pub gop_size: u32,
    /// `kVTCompressionPropertyKey_RealTime`.
    pub low_latency: bool,
}

/// A live VideoToolbox compression session bound to one input/output pair, implementing
/// [`Encoder`](crate::ports::encode::Encoder). Built once by
/// [`VideoToolboxEncoder::new`](super::encoder::VideoToolboxEncoder::new); every later call
/// reuses the same session.
#[cfg(target_os = "macos")]
pub struct VideoToolboxEncoder {
    pub(super) session: CFRetained<VTCompressionSession>,
    pub(super) config: VtEncoderConfig,
    pub(super) cache: ParameterSetCache,
    pub(super) force_keyframe: bool,
    pub(super) pts: i64,
    /// Compressed messages the output callback has produced, drained by `encode` after each
    /// `encode_frame` call and by `flush` after forcing the session to emit every pending
    /// sample. Shared with the callback (which runs on a VideoToolbox-owned thread) through a
    /// `Mutex`.
    pub(super) pending: Arc<Mutex<super::encoder::Pending>>,
    /// Set once [`flush`](super::encoder::VideoToolboxEncoder::flush) has forced the session to
    /// complete and invalidated it, so a second call (including the one `Drop` makes) does not
    /// resend `complete_frames`/`invalidate` to an already torn down session.
    pub(super) flushed: bool,
}

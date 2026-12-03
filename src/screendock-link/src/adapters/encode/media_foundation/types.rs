//! Types of the Media Foundation encoder adapter: the pure config (built and tested on every
//! platform) and the live encoder handle (`cfg(windows)` only). The parameter set cache is
//! shared with every other native encoder adapter; see
//! `adapters::encode::common::types::ParameterSetCache`.

#[cfg(windows)]
use windows::Win32::Media::MediaFoundation::IMFTransform;

pub use crate::adapters::encode::common::types::ParameterSetCache;

/// The Media Foundation attributes and codec properties derived from
/// [`EncoderSettings`](crate::ports::encode::EncoderSettings): low
/// latency constant bit rate, no B-frames (the H.264 encoder MFT never inserts them unless
/// asked to), one GOP length taken directly from the keyframe clock so the caller's forced
/// keyframes stay in step with the encoder's own cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MfEncoderConfig {
    /// Picture width in pixels.
    pub width: u32,
    /// Picture height in pixels.
    pub height: u32,
    /// Numerator of the frame rate.
    pub frame_rate_num: u32,
    /// Denominator of the frame rate; always 1 for the integer frame rates this crate uses.
    pub frame_rate_den: u32,
    /// `CODECAPI_AVEncCommonMeanBitRate`, in bits per second.
    pub mean_bitrate: u32,
    /// `CODECAPI_AVEncCommonMaxBitRate`, in bits per second; equal to `mean_bitrate` under CBR.
    pub max_bitrate: u32,
    /// `CODECAPI_AVEncMPVGOPSize`: pictures from one keyframe to the next.
    pub gop_size: u32,
    /// `CODECAPI_AVEncCommonLowLatency` / `CODECAPI_AVLowLatencyMode`.
    pub low_latency: bool,
    /// One sample's duration in 100-nanosecond units, Media Foundation's native time unit.
    pub sample_duration_100ns: i64,
}

/// A live H.264 MFT bound to one input/output stream pair, implementing
/// [`Encoder`](crate::ports::encode::Encoder). Built once by
/// [`MediaFoundationEncoder::new`](super::encoder::MediaFoundationEncoder::new); every later
/// call reuses the same transform.
#[cfg(windows)]
pub struct MediaFoundationEncoder {
    pub(super) transform: IMFTransform,
    pub(super) config: MfEncoderConfig,
    pub(super) input_stream_id: u32,
    pub(super) output_stream_id: u32,
    pub(super) output_provides_samples: bool,
    pub(super) output_buffer_size: u32,
    pub(super) cache: ParameterSetCache,
    pub(super) force_keyframe: bool,
    pub(super) pts_100ns: i64,
    /// Set once [`flush`](super::encoder::MediaFoundationEncoder::flush) has sent the
    /// end-of-stream and drain messages, so a second call (including the one `Drop` makes)
    /// does not resend them to an already-drained transform.
    pub(super) drained: bool,
}

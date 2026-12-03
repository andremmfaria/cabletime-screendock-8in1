//! Types of the shared encoder logic: the parameter set cache. Platform-specific config types
//! (`MfEncoderConfig`, `VtEncoderConfig`) stay in their own modules, since their fields differ
//! per platform; only the logic that is byte-for-byte identical lives here.

/// Caches the most recently seen SPS and PPS NAL units (start code included) so a keyframe
/// packet that lacks them can still be bundled correctly by
/// [`messages_from_packet`](crate::adapters::encode::messages_from_packet). Both the Media
/// Foundation H.264 encoder MFT and VideoToolbox's compression session are documented to repeat
/// the sequence header on (most) keyframes, but neither guarantees it on every one; this cache
/// makes the dock stream correct either way.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParameterSetCache {
    pub(super) sps: Option<Vec<u8>>,
    pub(super) pps: Option<Vec<u8>>,
}

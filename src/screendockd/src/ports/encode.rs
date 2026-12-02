//! Encode port: the [`Encoder`] trait, the [`VideoMessage`] unit the dock's video channel
//! carries, the settings every encoder takes and the error type.
//!
//! Implementations live in `adapters::encode`.

pub use super::types::{
    EncodeError, Encoder, EncoderSettings, RateSettings, VideoMessage, DEFAULT_FPS,
};
use crate::protocol::annexb::contains_idr;
use crate::protocol::display::DisplayGeometry;
use crate::utils::config::EncodeConfig;

impl VideoMessage {
    /// Wraps message bytes, detecting whether they hold an IDR slice.
    pub fn new(bytes: Vec<u8>) -> Self {
        let keyframe = contains_idr(&bytes);
        Self { bytes, keyframe }
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// True when the message bundles an IDR slice.
    pub fn is_keyframe(&self) -> bool {
        self.keyframe
    }
}

impl EncoderSettings {
    /// Builds settings from the validated geometry, the encode section and the frame rate. A
    /// rate of zero (pacing disabled) becomes [`DEFAULT_FPS`].
    pub fn from_parts(encode: &EncodeConfig, fps: u32, geometry: DisplayGeometry) -> Self {
        Self {
            geometry,
            fps: if fps == 0 { DEFAULT_FPS } else { fps },
            keyframe_interval: encode.keyframe_interval.max(1),
            bitrate_kbps: encode.bitrate_kbps.max(1),
            preset: encode.preset,
            zerolatency: encode.tune_zerolatency,
            vbv_buffer_ms: encode.vbv_buffer_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::display::Orientation;

    #[test]
    fn encoder_settings_take_the_frame_rate_from_the_argument_not_the_config() {
        let geometry = DisplayGeometry::new(1280, 720, Orientation::Landscape).unwrap();
        let encode = EncodeConfig::default();
        assert_eq!(EncoderSettings::from_parts(&encode, 40, geometry).fps, 40);
        assert_eq!(
            EncoderSettings::from_parts(&encode, 0, geometry).fps,
            DEFAULT_FPS
        );
    }
}

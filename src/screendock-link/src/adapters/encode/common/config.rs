//! Maps [`EncoderSettings`] onto [`EncoderTuning`], the handful of values every native platform
//! encoder (Media Foundation, VideoToolbox) configures the same way: low latency constant bit
//! rate (mean and max bit rate equal, since CBR has no separate peak), the GOP length taken
//! from the caller's keyframe interval clamped to at least one picture, and low latency always
//! requested. Pure arithmetic, no platform encoder calls, so it is exercised by unit tests on
//! every platform. Each platform's own config module (`media_foundation::config`,
//! `videotoolbox::config`) wraps this with the fields that only make sense on that platform.

use crate::ports::encode::EncoderSettings;

/// The platform-neutral tuning derived from [`EncoderSettings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncoderTuning {
    /// Picture width in pixels.
    pub width: u32,
    /// Picture height in pixels.
    pub height: u32,
    /// Numerator of the frame rate.
    pub frame_rate_num: u32,
    /// Denominator of the frame rate; always 1 for the integer frame rates this crate uses.
    pub frame_rate_den: u32,
    /// Target (and, under CBR, maximum) bit rate, in bits per second.
    pub bitrate_bps: u32,
    /// Pictures from one keyframe to the next, clamped to at least one picture.
    pub gop_size: u32,
    /// Whether low latency encoding was requested; always `true` for this crate's encoders.
    pub low_latency: bool,
}

/// Builds the low-latency CBR tuning this crate always asks a native encoder for.
pub fn settings_to_tuning(settings: &EncoderSettings) -> EncoderTuning {
    EncoderTuning {
        width: settings.geometry.width().0,
        height: settings.geometry.height().0,
        frame_rate_num: settings.fps.max(1),
        frame_rate_den: 1,
        bitrate_bps: settings.bitrate_kbps.saturating_mul(1000),
        gop_size: settings.keyframe_interval.max(1),
        low_latency: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::display::{DisplayGeometry, Orientation};
    use crate::utils::config::X264Preset;

    fn settings(fps: u32, bitrate_kbps: u32, keyframe_interval: u32) -> EncoderSettings {
        EncoderSettings {
            geometry: DisplayGeometry::new(640, 360, Orientation::Landscape).unwrap(),
            fps,
            keyframe_interval,
            bitrate_kbps,
            preset: X264Preset::Ultrafast,
            zerolatency: true,
            vbv_buffer_ms: 0,
        }
    }

    #[test]
    fn bitrate_is_converted_to_bits_per_second() {
        let tuning = settings_to_tuning(&settings(30, 1500, 30));
        assert_eq!(tuning.bitrate_bps, 1_500_000);
    }

    #[test]
    fn geometry_and_gop_follow_the_settings() {
        let tuning = settings_to_tuning(&settings(25, 2000, 50));
        assert_eq!((tuning.width, tuning.height), (640, 360));
        assert_eq!(tuning.gop_size, 50);
        assert_eq!((tuning.frame_rate_num, tuning.frame_rate_den), (25, 1));
        assert!(tuning.low_latency);
    }

    #[test]
    fn a_keyframe_interval_of_zero_clamps_to_one_picture() {
        assert_eq!(settings_to_tuning(&settings(30, 1000, 0)).gop_size, 1);
    }
}

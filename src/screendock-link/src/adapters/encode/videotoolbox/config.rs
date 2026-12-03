//! Maps [`EncoderSettings`] onto [`VtEncoderConfig`]. Pure arithmetic, no VideoToolbox calls,
//! so it is exercised by unit tests on every platform. The actual bitrate/GOP/low latency
//! mapping lives once in `adapters::encode::common::config::settings_to_tuning`, shared with
//! the Media Foundation adapter; this module only renames the fields to VideoToolbox's own
//! vocabulary (VideoToolbox has no 100ns-sample-duration concept of its own to add, unlike
//! Media Foundation).

use super::types::VtEncoderConfig;
use crate::adapters::encode::common::config::settings_to_tuning;
use crate::ports::encode::EncoderSettings;

/// Builds the low-latency CBR configuration this crate always asks the encoder for.
pub fn settings_to_vt_config(settings: &EncoderSettings) -> VtEncoderConfig {
    let tuning = settings_to_tuning(settings);
    VtEncoderConfig {
        width: tuning.width,
        height: tuning.height,
        frame_rate_num: tuning.frame_rate_num,
        frame_rate_den: tuning.frame_rate_den,
        bitrate_bps: tuning.bitrate_bps,
        gop_size: tuning.gop_size,
        low_latency: tuning.low_latency,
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
        let config = settings_to_vt_config(&settings(30, 1500, 30));
        assert_eq!(config.bitrate_bps, 1_500_000);
    }

    #[test]
    fn geometry_and_gop_follow_the_settings() {
        let config = settings_to_vt_config(&settings(25, 2000, 50));
        assert_eq!((config.width, config.height), (640, 360));
        assert_eq!(config.gop_size, 50);
        assert_eq!((config.frame_rate_num, config.frame_rate_den), (25, 1));
        assert!(config.low_latency);
    }

    #[test]
    fn a_keyframe_interval_of_zero_clamps_to_one_picture() {
        assert_eq!(settings_to_vt_config(&settings(30, 1000, 0)).gop_size, 1);
    }
}

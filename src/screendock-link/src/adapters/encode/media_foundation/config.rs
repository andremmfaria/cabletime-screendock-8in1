//! Maps [`EncoderSettings`] onto [`MfEncoderConfig`]. Pure arithmetic, no Media Foundation
//! calls, so it is exercised by unit tests on every platform. The actual bitrate/GOP/low
//! latency mapping lives once in `adapters::encode::common::config::settings_to_tuning`,
//! shared with the VideoToolbox adapter; this module only adds the Media Foundation specific
//! 100ns sample duration on top of it.

use super::types::MfEncoderConfig;
use crate::adapters::encode::common::config::settings_to_tuning;
use crate::ports::encode::EncoderSettings;

/// One sample's duration in 100-nanosecond units at `fps` frames per second (Media Foundation's
/// native time unit is 100ns; one second is 10,000,000 of them).
fn sample_duration_100ns(fps: u32) -> i64 {
    const HNS_PER_SECOND: i64 = 10_000_000;
    HNS_PER_SECOND / i64::from(fps.max(1))
}

/// Builds the low-latency CBR configuration this crate always asks the encoder for: the target
/// and maximum bit rate are equal (CBR has no separate peak), the GOP length is the caller's
/// keyframe interval clamped to at least one picture, and low latency mode is always requested
/// so a sample's output is never held back waiting for lookahead.
pub fn settings_to_mf_config(settings: &EncoderSettings) -> MfEncoderConfig {
    let tuning = settings_to_tuning(settings);
    MfEncoderConfig {
        width: tuning.width,
        height: tuning.height,
        frame_rate_num: tuning.frame_rate_num,
        frame_rate_den: tuning.frame_rate_den,
        mean_bitrate: tuning.bitrate_bps,
        max_bitrate: tuning.bitrate_bps,
        gop_size: tuning.gop_size,
        low_latency: tuning.low_latency,
        sample_duration_100ns: sample_duration_100ns(settings.fps),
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
    fn bitrate_is_converted_to_bits_per_second_and_cbr_has_no_peak() {
        let config = settings_to_mf_config(&settings(30, 1500, 30));
        assert_eq!(config.mean_bitrate, 1_500_000);
        assert_eq!(config.max_bitrate, config.mean_bitrate);
    }

    #[test]
    fn geometry_and_gop_follow_the_settings() {
        let config = settings_to_mf_config(&settings(25, 2000, 50));
        assert_eq!((config.width, config.height), (640, 360));
        assert_eq!(config.gop_size, 50);
        assert_eq!((config.frame_rate_num, config.frame_rate_den), (25, 1));
        assert!(config.low_latency);
    }

    #[test]
    fn a_keyframe_interval_of_zero_clamps_to_one_picture() {
        assert_eq!(settings_to_mf_config(&settings(30, 1000, 0)).gop_size, 1);
    }

    #[test]
    fn sample_duration_follows_the_frame_rate() {
        assert_eq!(
            settings_to_mf_config(&settings(25, 1000, 10)).sample_duration_100ns,
            400_000
        );
        assert_eq!(
            settings_to_mf_config(&settings(50, 1000, 10)).sample_duration_100ns,
            200_000
        );
    }
}

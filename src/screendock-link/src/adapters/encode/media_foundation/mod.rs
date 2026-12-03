//! Windows Media Foundation H.264 encoder (feature `encode-mf`).
//!
//! [`config`], [`nv12`] and [`parameter_sets`] hold pure logic with no Media Foundation calls:
//! mapping [`EncoderSettings`](crate::ports::encode::EncoderSettings) onto the encoder's low
//! latency CBR configuration, converting a captured frame to NV12 (the pixel format the H.264
//! encoder MFT accepts), and making sure a keyframe packet carries its SPS and PPS even when
//! the driver does not repeat them on every IDR. These run their unit tests on every platform,
//! Linux included.
//!
//! [`encoder::MediaFoundationEncoder`] (`cfg(windows)` only) does the real work: `MFStartup`,
//! enumerating `MFT_CATEGORY_VIDEO_ENCODER` transforms (a hardware MFT preferred, the software
//! Microsoft H.264 Video Encoder MFT as the fallback every Windows installation ships),
//! configuring it for low latency CBR, and converting each captured frame to NV12 before
//! `ProcessInput`/`ProcessOutput`. The output is Annex-B, as documented for this MFT; it goes
//! through the same [`messages_from_packet`](super::messages_from_packet) bundling policy every
//! other encoder adapter uses, after [`parameter_sets::ParameterSetCache`] has made sure a
//! keyframe packet carries its parameter sets.
//!
//! This module is built and, for the cfg-free parts, tested on Linux; the Windows-only part is
//! compiled but not run there (same posture as
//! `adapters::transport::hidapi::device_windows`), and needs a `windows-latest` CI run or a real
//! Windows host to prove it decodes.

pub mod config;
#[cfg(windows)]
pub mod encoder;
pub mod nv12;
pub mod parameter_sets;
pub mod types;

pub use self::types::MfEncoderConfig;

#[cfg(windows)]
pub use self::types::MediaFoundationEncoder;

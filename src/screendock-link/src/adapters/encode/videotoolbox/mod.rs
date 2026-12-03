//! macOS VideoToolbox H.264 encoder (feature `encode-vt`).
//!
//! [`config`] and [`avcc`] hold pure logic with no VideoToolbox calls: mapping
//! [`EncoderSettings`](crate::ports::encode::EncoderSettings) onto the session's low latency
//! CBR configuration (shared with the Media Foundation adapter through
//! `adapters::encode::common::config`), and converting VideoToolbox's AVCC output to the
//! Annex-B this crate's protocol speaks. The parameter set cache is shared too, see
//! `adapters::encode::common::types::ParameterSetCache`. These run their unit tests on every
//! platform, Linux included.
//!
//! [`encoder::VideoToolboxEncoder`] (`cfg(target_os = "macos")` only) does the real work:
//! `VTCompressionSessionCreate`, configuring it for low latency CBR, wrapping each NV12-
//! converted frame in a `CVPixelBuffer`, and converting its output to Annex-B before
//! `messages_from_packet` bundling. See `docs/project/decisions.md` D-022 for why this is
//! written against the `objc2-video-toolbox`/`objc2-core-media`/`objc2-core-video` binding
//! crates rather than hand-written `extern` blocks.
//!
//! This module is built and, for the cfg-free parts, tested on Linux; the macOS-only part is
//! compiled but not run there (same posture as
//! `adapters::transport::hidapi::device_macos`), and needs the `macos-encode-vt` CI job or a
//! real Mac host to validate that it actually decodes.

pub mod avcc;
pub mod config;
#[cfg(target_os = "macos")]
pub mod encoder;
pub mod types;

pub use self::types::VtEncoderConfig;

#[cfg(target_os = "macos")]
pub use self::types::VideoToolboxEncoder;

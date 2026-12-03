//! Pure encoder logic shared by every native H.264 encoder adapter (Windows Media Foundation,
//! macOS VideoToolbox, and any future one): mapping the daemon's
//! [`EncoderSettings`](crate::ports::encode::EncoderSettings) onto a neutral tuning
//! ([`config`]), the BGRA/RGBA to NV12 pixel conversion every one of these native encoders
//! wants on its input side ([`nv12`]), and the SPS/PPS cache that makes sure a keyframe packet
//! carries its parameter sets even when the platform encoder does not repeat them on every IDR
//! ([`parameter_sets`], [`types::ParameterSetCache`]).
//!
//! None of this module calls into Media Foundation, VideoToolbox, or any other
//! platform-specific API, so it builds and runs its unit tests on every platform, Linux
//! included. Each platform's own `config.rs` (`media_foundation::config`,
//! `videotoolbox::config`) wraps [`config::settings_to_tuning`] with the handful of fields that
//! only make sense for that platform (Media Foundation's 100ns sample duration, for instance).

pub mod config;
pub mod nv12;
pub mod parameter_sets;
pub mod psnr;
pub mod types;

pub use self::types::ParameterSetCache;
